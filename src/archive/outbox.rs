//! Persistent encrypted offline outbox backed by SQLCipher `archive.db`.
//! Queued sends survive restarts and drain in FIFO order when reconnected.

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use super::{Archive, Result};

pub(super) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS outbox (
    id TEXT PRIMARY KEY,
    chat_id TEXT NOT NULL,
    kind TEXT NOT NULL,
    payload_json TEXT NOT NULL,
    state TEXT NOT NULL,
    error TEXT,
    created_at INTEGER NOT NULL,
    attempts INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS outbox_by_created ON outbox (created_at, id);
";

pub(super) fn init(connection: &Connection) -> Result<()> {
    connection.execute_batch(SCHEMA)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutboxKind {
    Text,
    Location,
}

impl OutboxKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Location => "location",
        }
    }

    fn from_str(s: &str) -> Self {
        match s {
            "location" => Self::Location,
            _ => Self::Text,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutboxState {
    Queued,
    Sending,
    Uncertain,
    Failed,
}

impl OutboxState {
    fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Sending => "sending",
            Self::Uncertain => "uncertain",
            Self::Failed => "failed",
        }
    }

    fn from_str(s: &str) -> Self {
        match s {
            "sending" => Self::Sending,
            "uncertain" => Self::Uncertain,
            "failed" => Self::Failed,
            _ => Self::Queued,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OutboxEntry {
    pub id: String,
    pub chat_id: String,
    pub kind: OutboxKind,
    pub payload_json: String,
    pub state: OutboxState,
    pub error: Option<String>,
    pub created_at: i64,
    pub attempts: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct QueuedTextPayload {
    pub text: String,
    pub quoting: Option<crate::model::ReplyTarget>,
    pub mentions: Vec<String>,
    pub preview: Option<crate::model::ComposedPreview>,
}

/// Generates a WhatsApp-style unique client message id (`3EB0...`).
pub fn new_outbox_id() -> String {
    let bytes: [u8; 16] = rand::random();
    let hex: String = bytes.iter().map(|b| format!("{b:02X}")).collect();
    format!("3EB0{hex}")
}

fn entry_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<OutboxEntry> {
    let kind: String = row.get(2)?;
    let state: String = row.get(4)?;
    Ok(OutboxEntry {
        id: row.get(0)?,
        chat_id: row.get(1)?,
        kind: OutboxKind::from_str(&kind),
        payload_json: row.get(3)?,
        state: OutboxState::from_str(&state),
        error: row.get(5)?,
        created_at: row.get(6)?,
        attempts: row.get::<_, u32>(7)?,
    })
}

impl Archive {
    /// Inserts or replaces an entry in the persistent offline outbox.
    pub fn enqueue_outbox(&self, entry: &OutboxEntry) -> Result<()> {
        self.connection.execute(
            "INSERT INTO outbox (id, chat_id, kind, payload_json, state, error, created_at, attempts)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(id) DO UPDATE SET
                payload_json = excluded.payload_json,
                state = excluded.state,
                error = excluded.error,
                attempts = excluded.attempts",
            params![
                entry.id,
                entry.chat_id,
                entry.kind.as_str(),
                entry.payload_json,
                entry.state.as_str(),
                entry.error,
                entry.created_at,
                entry.attempts,
            ],
        )?;
        Ok(())
    }

    /// Marks any interrupted `sending` entries from a previous crash/exit as `uncertain`
    /// so they are never silently auto-resent twice on restart.
    pub fn mark_sending_as_uncertain(&self) -> Result<usize> {
        self.connection.execute(
            "UPDATE outbox SET state = 'uncertain' WHERE state = 'sending'",
            [],
        )
    }

    /// Lists all outbox entries in FIFO order (`created_at ASC, id ASC`).
    pub fn outbox_entries(&self) -> Result<Vec<OutboxEntry>> {
        let mut stmt = self.connection.prepare(
            "SELECT id, chat_id, kind, payload_json, state, error, created_at, attempts
             FROM outbox ORDER BY created_at ASC, id ASC",
        )?;
        let rows = stmt
            .query_map([], entry_from_row)?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    /// Lists queued (ready to auto-drain) entries in FIFO order.
    pub fn outbox_queued(&self) -> Result<Vec<OutboxEntry>> {
        let mut stmt = self.connection.prepare(
            "SELECT id, chat_id, kind, payload_json, state, error, created_at, attempts
             FROM outbox WHERE state = 'queued' ORDER BY created_at ASC, id ASC",
        )?;
        let rows = stmt
            .query_map([], entry_from_row)?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    /// Fetches a single outbox entry by id.
    pub fn outbox_entry(&self, id: &str) -> Result<Option<OutboxEntry>> {
        self.connection
            .query_row(
                "SELECT id, chat_id, kind, payload_json, state, error, created_at, attempts
                 FROM outbox WHERE id = ?1",
                params![id],
                entry_from_row,
            )
            .optional()
    }

    /// Updates state, optional error message, and increments attempts when transitioning to Sending.
    pub fn set_outbox_state(
        &self,
        id: &str,
        state: OutboxState,
        error: Option<&str>,
    ) -> Result<bool> {
        let bump = i64::from(state == OutboxState::Sending);
        let rows = self.connection.execute(
            "UPDATE outbox SET state = ?2, error = ?3, attempts = attempts + ?4 WHERE id = ?1",
            params![id, state.as_str(), error, bump],
        )?;
        Ok(rows > 0)
    }

    /// Removes a completed or cancelled outbox entry.
    pub fn remove_outbox(&self, id: &str) -> Result<bool> {
        let rows = self
            .connection
            .execute("DELETE FROM outbox WHERE id = ?1", params![id])?;
        Ok(rows > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outbox_persists_text_entries_in_fifo_order() {
        let archive = Archive::in_memory().unwrap();
        let e1 = OutboxEntry {
            id: "id-1".into(),
            chat_id: "5511999999999@s.whatsapp.net".into(),
            kind: OutboxKind::Text,
            payload_json: serde_json::to_string(&QueuedTextPayload {
                text: "Primeira".into(),
                quoting: None,
                mentions: Vec::new(),
                preview: None,
            })
            .unwrap(),
            state: OutboxState::Queued,
            error: None,
            created_at: 100,
            attempts: 0,
        };
        let e2 = OutboxEntry {
            id: "id-2".into(),
            created_at: 200,
            payload_json: serde_json::to_string(&QueuedTextPayload {
                text: "Segunda".into(),
                quoting: None,
                mentions: Vec::new(),
                preview: None,
            })
            .unwrap(),
            ..e1.clone()
        };
        archive.enqueue_outbox(&e2).unwrap();
        archive.enqueue_outbox(&e1).unwrap();

        let queued = archive.outbox_queued().unwrap();
        assert_eq!(
            queued.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(),
            ["id-1", "id-2"]
        );
        assert!(archive.remove_outbox("id-1").unwrap());
        assert_eq!(archive.outbox_queued().unwrap().len(), 1);
    }

    #[test]
    fn interrupted_sending_entries_become_uncertain_on_restart() {
        let archive = Archive::in_memory().unwrap();
        let sending = OutboxEntry {
            id: "s-1".into(),
            chat_id: "1@s.whatsapp.net".into(),
            kind: OutboxKind::Text,
            payload_json: "{}".into(),
            state: OutboxState::Sending,
            error: None,
            created_at: 10,
            attempts: 1,
        };
        let queued = OutboxEntry {
            id: "q-1".into(),
            state: OutboxState::Queued,
            created_at: 20,
            attempts: 0,
            ..sending.clone()
        };
        archive.enqueue_outbox(&sending).unwrap();
        archive.enqueue_outbox(&queued).unwrap();

        assert_eq!(archive.mark_sending_as_uncertain().unwrap(), 1);
        assert_eq!(
            archive.outbox_entry("s-1").unwrap().unwrap().state,
            OutboxState::Uncertain
        );
        assert_eq!(
            archive.outbox_entry("q-1").unwrap().unwrap().state,
            OutboxState::Queued
        );
    }
}
