//! Local encrypted cache of translated messages in `archive.db`.

use rusqlite::{Connection, OptionalExtension, params};

use super::{Archive, Result};

pub(super) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS message_translations (
    chat_id TEXT NOT NULL,
    message_id TEXT NOT NULL,
    target_lang TEXT NOT NULL,
    source_lang TEXT NOT NULL,
    translated_text TEXT NOT NULL,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (chat_id, message_id, target_lang)
);
";

pub(super) fn init(connection: &Connection) -> Result<()> {
    connection.execute_batch(SCHEMA)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CachedTranslation {
    pub source_lang: String,
    pub target_lang: String,
    pub translated_text: String,
}

impl Archive {
    pub fn get_translation(
        &self,
        chat_id: &str,
        message_id: &str,
        target_lang: &str,
    ) -> Result<Option<CachedTranslation>> {
        self.connection
            .query_row(
                "SELECT source_lang, target_lang, translated_text
                 FROM message_translations
                 WHERE chat_id = ?1 AND message_id = ?2 AND target_lang = ?3",
                params![chat_id, message_id, target_lang],
                |row| {
                    Ok(CachedTranslation {
                        source_lang: row.get(0)?,
                        target_lang: row.get(1)?,
                        translated_text: row.get(2)?,
                    })
                },
            )
            .optional()
    }

    pub fn save_translation(
        &self,
        chat_id: &str,
        message_id: &str,
        source_lang: &str,
        target_lang: &str,
        translated_text: &str,
        now: i64,
    ) -> Result<()> {
        self.connection.execute(
            "INSERT INTO message_translations
                (chat_id, message_id, target_lang, source_lang, translated_text, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(chat_id, message_id, target_lang) DO UPDATE SET
                source_lang = excluded.source_lang,
                translated_text = excluded.translated_text,
                updated_at = excluded.updated_at",
            params![chat_id, message_id, target_lang, source_lang, translated_text, now],
        )?;
        Ok(())
    }

    pub fn invalidate_translations(&self, chat_id: &str, message_id: &str) -> Result<()> {
        self.connection.execute(
            "DELETE FROM message_translations WHERE chat_id = ?1 AND message_id = ?2",
            params![chat_id, message_id],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stores_fetches_and_invalidates_translations() {
        let dir = tempfile::tempdir().unwrap();
        let archive =
            Archive::open_encrypted_for_test(&dir.path().join("archive.db"), &[7u8; 32]).unwrap();
        archive
            .save_translation("c1", "m1", "en", "pt", "Olá mundo", 1000)
            .unwrap();
        let got = archive.get_translation("c1", "m1", "pt").unwrap().unwrap();
        assert_eq!(got.source_lang, "en");
        assert_eq!(got.translated_text, "Olá mundo");

        archive.invalidate_translations("c1", "m1").unwrap();
        assert!(archive.get_translation("c1", "m1", "pt").unwrap().is_none());
    }
}
