//! Private per-chat notes stored locally inside the SQLCipher-encrypted archive.
//! Never synchronized to WhatsApp servers.

use rusqlite::{Connection, OptionalExtension, params};

use super::{Archive, Result};

pub(super) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS chat_notes (
    chat_id TEXT PRIMARY KEY,
    body TEXT NOT NULL,
    updated_at INTEGER NOT NULL DEFAULT 0
);
";

pub(super) fn init(connection: &Connection) -> Result<()> {
    connection.execute_batch(SCHEMA)
}

impl Archive {
    /// Returns the private local note for `chat`, or `None` if blank/absent.
    pub fn chat_note(&self, chat: &str) -> Result<Option<String>> {
        self.connection
            .query_row(
                "SELECT body FROM chat_notes WHERE chat_id = ?1",
                params![chat],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map(|opt| opt.filter(|body| !body.trim().is_empty()))
    }

    /// Saves or clears (when empty/whitespace) the private local note for `chat`.
    pub fn set_chat_note(&self, chat: &str, body: &str, updated_at: i64) -> Result<()> {
        if body.trim().is_empty() {
            self.connection.execute(
                "DELETE FROM chat_notes WHERE chat_id = ?1",
                params![chat],
            )?;
        } else {
            self.connection.execute(
                "INSERT INTO chat_notes (chat_id, body, updated_at)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(chat_id) DO UPDATE SET body = excluded.body, updated_at = excluded.updated_at",
                params![chat, body, updated_at],
            )?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::Archive;

    #[test]
    fn private_chat_notes_round_trip_and_clear() {
        let archive = Archive::in_memory().unwrap();
        let chat = "5511999999999@s.whatsapp.net";
        assert_eq!(archive.chat_note(chat).unwrap(), None);

        archive
            .set_chat_note(chat, "Cliente prefere PIX após 14h", 1_700_000_000)
            .unwrap();
        assert_eq!(
            archive.chat_note(chat).unwrap().as_deref(),
            Some("Cliente prefere PIX após 14h")
        );

        archive
            .set_chat_note(chat, "Atualizado: enviar nota fiscal", 1_700_000_100)
            .unwrap();
        assert_eq!(
            archive.chat_note(chat).unwrap().as_deref(),
            Some("Atualizado: enviar nota fiscal")
        );

        archive.set_chat_note(chat, "   ", 1_700_000_200).unwrap();
        assert_eq!(archive.chat_note(chat).unwrap(), None);
    }
}
