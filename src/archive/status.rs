//! WhatsApp Status / Stories persistence in encrypted `archive.db` with 24h auto-purge,
//! embedded JPEG thumbnails, and raw protobuf storage for on-demand HD media download.

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use super::{Archive, Result};

pub const STATUS_TTL_SECS: i64 = 24 * 60 * 60;

pub(super) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS statuses (
    id TEXT PRIMARY KEY,
    sender_jid TEXT NOT NULL,
    sender_name TEXT,
    timestamp INTEGER NOT NULL,
    content_json TEXT NOT NULL,
    seen INTEGER NOT NULL DEFAULT 0,
    media_path TEXT,
    thumbnail BLOB,
    raw BLOB
);
CREATE INDEX IF NOT EXISTS statuses_by_time ON statuses (timestamp DESC);
";

pub(super) fn init(connection: &Connection) -> Result<()> {
    connection.execute_batch(SCHEMA)?;
    for (col, def) in [("thumbnail", "BLOB"), ("raw", "BLOB")] {
        let exists = connection
            .prepare("PRAGMA table_info(statuses)")?
            .query_map([], |row| row.get::<_, String>(1))?
            .any(|name| name.as_deref() == Ok(col));
        if !exists {
            connection.execute_batch(&format!("ALTER TABLE statuses ADD COLUMN {col} {def}"))?;
        }
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StatusItem {
    pub id: String,
    pub sender_jid: String,
    pub sender_name: Option<String>,
    pub timestamp: i64,
    pub content: crate::model::Content,
    pub seen: bool,
    pub media_path: Option<PathBuf>,
    #[serde(default)]
    pub thumbnail: Option<Vec<u8>>,
    #[serde(default)]
    pub raw: Vec<u8>,
}

impl Archive {
    /// Stores or updates a Status item and purges expired items (> 24h).
    pub fn upsert_status(&self, item: &StatusItem, now: i64) -> Result<()> {
        let content_json = serde_json::to_string(&item.content)
            .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
        let path_str = item
            .media_path
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned());
        self.connection.execute(
            "INSERT INTO statuses (id, sender_jid, sender_name, timestamp, content_json, seen, media_path, thumbnail, raw)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(id) DO UPDATE SET
                sender_name = COALESCE(excluded.sender_name, statuses.sender_name),
                content_json = excluded.content_json,
                media_path = COALESCE(excluded.media_path, statuses.media_path),
                thumbnail = COALESCE(excluded.thumbnail, statuses.thumbnail),
                raw = CASE WHEN length(excluded.raw) > 0 THEN excluded.raw ELSE statuses.raw END",
            params![
                item.id,
                item.sender_jid,
                item.sender_name,
                item.timestamp,
                content_json,
                i32::from(item.seen),
                path_str,
                item.thumbnail,
                item.raw,
            ],
        )?;
        self.purge_expired_statuses(now)?;
        Ok(())
    }

    /// Marks a Status item as seen locally.
    pub fn mark_status_seen(&self, id: &str) -> Result<()> {
        self.connection.execute(
            "UPDATE statuses SET seen = 1 WHERE id = ?1",
            params![id],
        )?;
        Ok(())
    }

    /// Stores the downloaded HD image/video path for a Status item.
    pub fn set_status_media_path(&self, id: &str, path: &Path) -> Result<()> {
        let path_str = path.to_string_lossy();
        self.connection.execute(
            "UPDATE statuses SET media_path = ?2 WHERE id = ?1",
            params![id, path_str.as_ref()],
        )?;
        Ok(())
    }

    /// Fetches the raw protobuf bytes of a Status item for media download.
    pub fn status_raw(&self, id: &str) -> Result<Option<Vec<u8>>> {
        self.connection
            .query_row(
                "SELECT raw FROM statuses WHERE id = ?1",
                params![id],
                |row| row.get::<_, Option<Vec<u8>>>(0),
            )
            .optional()
            .map(Option::flatten)
    }

    /// Deletes statuses older than 24 hours.
    pub fn purge_expired_statuses(&self, now: i64) -> Result<usize> {
        let cutoff = now - STATUS_TTL_SECS;
        self.connection.execute(
            "DELETE FROM statuses WHERE timestamp < ?1",
            params![cutoff],
        )
    }

    /// Lists all active statuses (within the last 24h), newest first.
    pub fn active_statuses(&self, now: i64) -> Result<Vec<StatusItem>> {
        let cutoff = now - STATUS_TTL_SECS;
        let mut stmt = self.connection.prepare(
            "SELECT id, sender_jid, sender_name, timestamp, content_json, seen, media_path, thumbnail, raw
             FROM statuses
             WHERE timestamp >= ?1
             ORDER BY timestamp DESC",
        )?;
        let rows = stmt.query_map(params![cutoff], |row| {
            let content_json: String = row.get(4)?;
            let content: crate::model::Content =
                serde_json::from_str(&content_json).unwrap_or(crate::model::Content::Text {
                    text: String::new(),
                    preview: None,
                });
            let media_path: Option<String> = row.get(6)?;
            let thumbnail: Option<Vec<u8>> = row.get(7).ok().flatten();
            let raw: Vec<u8> = row.get::<_, Option<Vec<u8>>>(8).ok().flatten().unwrap_or_default();
            Ok(StatusItem {
                id: row.get(0)?,
                sender_jid: row.get(1)?,
                sender_name: row.get(2)?,
                timestamp: row.get(3)?,
                content,
                seen: row.get::<_, i32>(5)? != 0,
                media_path: media_path.map(PathBuf::from),
                thumbnail,
                raw,
            })
        })?;
        rows.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Content;

    #[test]
    fn statuses_purge_after_24_hours_and_track_seen() {
        let dir = tempfile::tempdir().unwrap();
        let archive =
            Archive::open_encrypted_for_test(&dir.path().join("archive.db"), &[9u8; 32]).unwrap();
        let now = 200_000;

        let expired = StatusItem {
            id: "old".into(),
            sender_jid: "5511999999999@s.whatsapp.net".into(),
            sender_name: Some("Maria".into()),
            timestamp: now - STATUS_TTL_SECS - 10,
            content: Content::Text {
                text: "Antigo".into(),
                preview: None,
            },
            seen: false,
            media_path: None,
            thumbnail: None,
            raw: Vec::new(),
        };
        let fresh = StatusItem {
            id: "new".into(),
            sender_jid: "5511999999999@s.whatsapp.net".into(),
            sender_name: Some("Maria".into()),
            timestamp: now - 60,
            content: Content::Text {
                text: "Bom dia!".into(),
                preview: None,
            },
            seen: false,
            media_path: None,
            thumbnail: Some(vec![1, 2, 3]),
            raw: vec![4, 5, 6],
        };

        archive.upsert_status(&expired, now).unwrap();
        archive.upsert_status(&fresh, now).unwrap();

        let active = archive.active_statuses(now).unwrap();
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].id, "new");
        assert!(!active[0].seen);
        assert_eq!(active[0].thumbnail.as_deref(), Some(&[1, 2, 3][..]));

        archive.mark_status_seen("new").unwrap();
        let active = archive.active_statuses(now).unwrap();
        assert!(active[0].seen);
    }
}
