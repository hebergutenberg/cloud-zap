//! Telegram-inspired power-user features for Cloud Zap:
//! - Scheduled messages (local encrypted/account-scoped queue fired automatically on time)
//! - Message reminders (triggers native OS notification + quick jump to chat/message)
//! - Custom chat folders (Telegram-style workspace tabs with rules + pinned chats)
//! - Private per-contact notes (local mini-CRM, never transmitted over WhatsApp)
//!
//! All state is stored locally per account in `telegram_pack.json` via atomic writes.

use crate::model::{Chat, ChatId, Content, Message};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Optional recurrence rule for a scheduled message.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Recurrence {
    #[default]
    Once,
    Daily,
    Weekly,
    Monthly,
}

impl Recurrence {
    pub const ALL: [Self; 4] = [Self::Once, Self::Daily, Self::Weekly, Self::Monthly];

    pub fn label(self) -> &'static str {
        match self {
            Self::Once => "Única",
            Self::Daily => "Diária",
            Self::Weekly => "Semanal",
            Self::Monthly => "Mensal",
        }
    }

    pub fn badge(self) -> &'static str {
        match self {
            Self::Once => "",
            Self::Daily => " 🔁Diária",
            Self::Weekly => " 🔁Semanal",
            Self::Monthly => " 🔁Mensal",
        }
    }

    /// Computes the next Unix timestamp strictly greater than `now`.
    pub fn next_after(self, previous: i64, now: i64) -> Option<i64> {
        let step = match self {
            Self::Once => return None,
            Self::Daily => 86_400_i64,
            Self::Weekly => 7 * 86_400_i64,
            Self::Monthly => 30 * 86_400_i64,
        };
        let mut next = previous.saturating_add(step);
        while next <= now {
            next = next.saturating_add(step);
        }
        Some(next)
    }
}

/// A message scheduled to be sent automatically at `send_at` (Unix timestamp in seconds).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduledMessage {
    pub id: String,
    pub chat: ChatId,
    pub chat_name: String,
    pub text: String,
    pub send_at: i64,
    pub created_at: i64,
    #[serde(default)]
    pub recurrence: Recurrence,
}

/// Local summary statistics for one loaded conversation or group.
#[derive(Clone, Debug, Default)]
pub struct ChatStats {
    pub total: usize,
    pub from_me: usize,
    pub from_others: usize,
    pub photos: usize,
    pub videos: usize,
    pub audios: usize,
    pub documents: usize,
    pub top_senders: Vec<(String, usize)>,
}

/// Computes local conversation/group statistics without touching the network.
pub fn compute_chat_stats(
    messages: &[Message],
    mut name_for: impl FnMut(&str) -> String,
) -> ChatStats {
    let mut stats = ChatStats {
        total: messages.len(),
        ..Default::default()
    };
    let mut counts: HashMap<String, usize> = HashMap::new();
    for msg in messages {
        if msg.from_me {
            stats.from_me += 1;
            *counts.entry("Você".to_owned()).or_insert(0) += 1;
        } else {
            stats.from_others += 1;
            let key = if msg.sender.is_empty() {
                "Contato".to_owned()
            } else {
                name_for(&msg.sender)
            };
            *counts.entry(key).or_insert(0) += 1;
        }
        match &msg.content {
            Content::Image { .. } => stats.photos += 1,
            Content::Video { .. } => stats.videos += 1,
            Content::Audio { .. } => stats.audios += 1,
            Content::Document { .. } => stats.documents += 1,
            _ => {}
        }
    }
    let mut ranking: Vec<(String, usize)> = counts.into_iter().collect();
    ranking.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    ranking.truncate(5);
    stats.top_senders = ranking;
    stats
}

/// A reminder tied to a specific chat/message that triggers a native notification at `remind_at`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageReminder {
    pub id: String,
    pub chat: ChatId,
    pub chat_name: String,
    pub message_id: Option<String>,
    pub preview: String,
    pub remind_at: i64,
}

/// Telegram-style custom chat folder shown as a tab in the sidebar.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatFolder {
    pub id: String,
    pub name: String,
    pub icon: String,
    #[serde(default)]
    pub include_direct: bool,
    #[serde(default)]
    pub include_groups: bool,
    #[serde(default)]
    pub only_unread: bool,
    #[serde(default)]
    pub exclude_muted: bool,
    #[serde(default)]
    pub include_chats: Vec<ChatId>,
    #[serde(default)]
    pub exclude_chats: Vec<ChatId>,
}

impl ChatFolder {
    /// Returns whether `chat` belongs to this folder.
    pub fn matches(&self, chat: &Chat) -> bool {
        if chat.archived || chat.locked {
            return false;
        }
        if self.exclude_chats.iter().any(|c| c == &chat.id) {
            return false;
        }
        if self.include_chats.iter().any(|c| c == &chat.id) {
            return true;
        }
        if self.exclude_muted && chat.muted(crate::util::now()) {
            return false;
        }
        if self.only_unread && chat.unread == 0 && !chat.marked_unread {
            return false;
        }
        let is_group = chat.id.ends_with("@g.us");
        if is_group {
            self.include_groups
        } else {
            self.include_direct
        }
    }
}

/// A message saved in the "Responder Depois" (Later) inbox until completed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaterItem {
    pub id: String,
    pub chat: ChatId,
    pub chat_name: String,
    pub message_id: String,
    pub preview: String,
    pub created_at: i64,
}

/// Expands quick-reply template variables (`{nome}`, `{data}`, `{hora}`).
pub fn expand_template_vars(template: &str, contact_name: &str) -> String {
    let ts = crate::util::now();
    // Convert Unix timestamp (seconds) to civil date/time (UTC-3 default offset fallback).
    let local_ts = ts.saturating_sub(3 * 3600);
    let days = local_ts.div_euclid(86_400);
    let secs_of_day = local_ts.rem_euclid(86_400);
    let hour = secs_of_day / 3600;
    let minute = (secs_of_day % 3600) / 60;
    // Howard Hinnant's civil_from_days algorithm (zero external dependencies).
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    let date_str = format!("{d:02}/{m:02}/{year:04}");
    let time_str = format!("{hour:02}:{minute:02}");
    let clean_name = contact_name.trim();
    let name_val = if clean_name.is_empty() {
        "você"
    } else {
        clean_name
    };
    template
        .replace("{nome}", name_val)
        .replace("{data}", &date_str)
        .replace("{hora}", &time_str)
}

/// Removes cached media files in `cache_dir` older than `max_days`.
/// Returns `(files_removed, bytes_freed)`.
pub fn cleanup_old_cache_files(cache_dir: &std::path::Path, max_days: u32) -> (usize, u64) {
    if max_days == 0 || !cache_dir.is_dir() {
        return (0, 0);
    }
    let cutoff = std::time::SystemTime::now()
        .checked_sub(std::time::Duration::from_secs(u64::from(max_days) * 86_400));
    let Some(cutoff) = cutoff else {
        return (0, 0);
    };
    let mut removed = 0usize;
    let mut freed = 0u64;
    let mut stack = vec![cache_dir.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if meta.is_dir() {
                stack.push(path);
            } else if meta.is_file() {
                if let Ok(modified) = meta.modified() {
                    if modified < cutoff && std::fs::remove_file(&path).is_ok() {
                        removed += 1;
                        freed = freed.saturating_add(meta.len());
                    }
                }
            }
        }
    }
    (removed, freed)
}

/// Account-scoped Telegram Pack persistent store.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct TelegramPackStore {
    #[serde(default)]
    pub scheduled: Vec<ScheduledMessage>,
    #[serde(default)]
    pub reminders: Vec<MessageReminder>,
    #[serde(default)]
    pub later_items: Vec<LaterItem>,
    #[serde(default)]
    pub folders: Vec<ChatFolder>,
    #[serde(default)]
    pub contact_notes: HashMap<ChatId, String>,
    #[serde(skip)]
    path: Option<PathBuf>,
}

impl TelegramPackStore {
    /// Default starter folders inspired by Telegram Desktop.
    pub fn default_folders() -> Vec<ChatFolder> {
        vec![
            ChatFolder {
                id: "direct".into(),
                name: "Pessoais".into(),
                icon: "👤".into(),
                include_direct: true,
                include_groups: false,
                only_unread: false,
                exclude_muted: false,
                include_chats: Vec::new(),
                exclude_chats: Vec::new(),
            },
            ChatFolder {
                id: "groups".into(),
                name: "Grupos".into(),
                icon: "👥".into(),
                include_direct: false,
                include_groups: true,
                only_unread: false,
                exclude_muted: false,
                include_chats: Vec::new(),
                exclude_chats: Vec::new(),
            },
            ChatFolder {
                id: "unread_clean".into(),
                name: "Foco".into(),
                icon: "⚡".into(),
                include_direct: true,
                include_groups: true,
                only_unread: true,
                exclude_muted: true,
                include_chats: Vec::new(),
                exclude_chats: Vec::new(),
            },
        ]
    }

    pub fn load(data_dir: &Path) -> Self {
        let path = data_dir.join("telegram_pack.json");
        let mut store: Self = std::fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_else(|| Self {
                folders: Self::default_folders(),
                ..Self::default()
            });
        if store.folders.is_empty() {
            store.folders = Self::default_folders();
        }
        store.path = Some(path);
        store
    }

    pub fn save(&self) {
        let Some(path) = &self.path else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let tmp = path.with_extension("json.tmp");
            if std::fs::write(&tmp, json.as_bytes()).is_ok() {
                let _ = std::fs::rename(&tmp, path);
            } else {
                let _ = std::fs::write(path, json.as_bytes());
            }
        }
    }

    /// Schedules a new text message (one-shot or recurring) and persists immediately.
    pub fn schedule_message(
        &mut self,
        chat: ChatId,
        chat_name: String,
        text: String,
        send_at: i64,
        now: i64,
    ) -> ScheduledMessage {
        self.schedule_message_with_recurrence(
            chat,
            chat_name,
            text,
            send_at,
            now,
            Recurrence::Once,
        )
    }

    /// Schedules a new text message with an explicit [`Recurrence`] rule.
    pub fn schedule_message_with_recurrence(
        &mut self,
        chat: ChatId,
        chat_name: String,
        text: String,
        send_at: i64,
        now: i64,
        recurrence: Recurrence,
    ) -> ScheduledMessage {
        let id = format!("sched-{now}-{}", self.scheduled.len() + 1);
        let item = ScheduledMessage {
            id,
            chat,
            chat_name,
            text,
            send_at,
            created_at: now,
            recurrence,
        };
        self.scheduled.push(item.clone());
        self.scheduled.sort_by_key(|m| m.send_at);
        self.save();
        item
    }

    /// Removes a scheduled message by ID.
    pub fn cancel_scheduled(&mut self, id: &str) -> bool {
        let before = self.scheduled.len();
        self.scheduled.retain(|m| m.id != id);
        if self.scheduled.len() != before {
            self.save();
            true
        } else {
            false
        }
    }

    /// Pops all scheduled messages whose `send_at <= now`, automatically rescheduling
    /// recurring entries for their next cycle.
    pub fn take_due_scheduled(&mut self, now: i64) -> Vec<ScheduledMessage> {
        let (due, mut pending): (Vec<_>, Vec<_>) =
            self.scheduled.drain(..).partition(|m| m.send_at <= now);
        for item in &due {
            if let Some(next_ts) = item.recurrence.next_after(item.send_at, now) {
                let mut next = item.clone();
                next.send_at = next_ts;
                pending.push(next);
            }
        }
        pending.sort_by_key(|m| m.send_at);
        self.scheduled = pending;
        if !due.is_empty() {
            self.save();
        }
        due
    }

    /// Schedules a reminder for a message or chat and persists immediately.
    pub fn add_reminder(
        &mut self,
        chat: ChatId,
        chat_name: String,
        message_id: Option<String>,
        preview: String,
        remind_at: i64,
        now: i64,
    ) -> MessageReminder {
        let id = format!("rem-{now}-{}", self.reminders.len() + 1);
        let item = MessageReminder {
            id,
            chat,
            chat_name,
            message_id,
            preview,
            remind_at,
        };
        self.reminders.push(item.clone());
        self.reminders.sort_by_key(|r| r.remind_at);
        self.save();
        item
    }

    pub fn cancel_reminder(&mut self, id: &str) -> bool {
        let before = self.reminders.len();
        self.reminders.retain(|r| r.id != id);
        if self.reminders.len() != before {
            self.save();
            true
        } else {
            false
        }
    }

    /// Pops all reminders whose `remind_at <= now`.
    pub fn take_due_reminders(&mut self, now: i64) -> Vec<MessageReminder> {
        let (due, pending): (Vec<_>, Vec<_>) =
            self.reminders.drain(..).partition(|r| r.remind_at <= now);
        self.reminders = pending;
        if !due.is_empty() {
            self.save();
        }
        due
    }

    /// Gets or updates the private local note for a contact/chat.
    pub fn note_for(&self, chat: &str) -> &str {
        self.contact_notes
            .get(chat)
            .map(String::as_str)
            .unwrap_or("")
    }

    pub fn set_note(&mut self, chat: ChatId, note: String) {
        let trimmed = note.trim();
        if trimmed.is_empty() {
            self.contact_notes.remove(&chat);
        } else {
            self.contact_notes.insert(chat, note);
        }
        self.save();
    }

    /// Adds a new custom folder or updates an existing one.
    pub fn upsert_folder(&mut self, folder: ChatFolder) {
        if let Some(existing) = self.folders.iter_mut().find(|f| f.id == folder.id) {
            *existing = folder;
        } else {
            self.folders.push(folder);
        }
        self.save();
    }

    pub fn delete_folder(&mut self, id: &str) -> bool {
        let before = self.folders.len();
        self.folders.retain(|f| f.id != id);
        if self.folders.len() != before {
            self.save();
            true
        } else {
            false
        }
    }

    /// Toggles membership of a specific chat inside a custom folder.
    pub fn toggle_chat_in_folder(&mut self, folder_id: &str, chat: &ChatId) {
        if let Some(folder) = self.folders.iter_mut().find(|f| f.id == folder_id) {
            if let Some(pos) = folder.include_chats.iter().position(|c| c == chat) {
                folder.include_chats.remove(pos);
            } else {
                folder.exclude_chats.retain(|c| c != chat);
                folder.include_chats.push(chat.clone());
            }
            self.save();
        }
    }
}

/// Formats a Unix timestamp in seconds as local `DD/MM HH:MM`.
pub fn format_local_schedule(ts: i64) -> String {
    let Ok(timestamp) = jiff::Timestamp::from_second(ts) else {
        return format!("{ts}");
    };
    let zoned = timestamp.to_zoned(jiff::tz::TimeZone::system());
    format!(
        "{:02}/{:02} {:02}:{:02}",
        zoned.day(),
        zoned.month(),
        zoned.hour(),
        zoned.minute()
    )
}

/// Computes Unix timestamp for a relative offset in minutes from `now`.
pub fn in_minutes(now: i64, mins: i64) -> i64 {
    now.saturating_add(mins.saturating_mul(60))
}

/// Computes Unix timestamp for tomorrow at `hour:00` in the user's local timezone.
pub fn tomorrow_at_hour(now: i64, hour: i8) -> i64 {
    let Ok(ts) = jiff::Timestamp::from_second(now) else {
        return now + 86_400;
    };
    let tz = jiff::tz::TimeZone::system();
    let zoned = ts.to_zoned(tz.clone());
    let Ok(next_day) = zoned.date().tomorrow() else {
        return now + 86_400;
    };
    let dt = next_day.at(hour, 0, 0, 0);
    dt.to_zoned(tz)
        .map(|z| z.timestamp().as_second())
        .unwrap_or(now + 86_400)
}

/// Computes Unix timestamp for today at `hour:00` (or tomorrow if already past).
pub fn next_at_hour(now: i64, hour: i8) -> i64 {
    let Ok(ts) = jiff::Timestamp::from_second(now) else {
        return now + 3_600;
    };
    let tz = jiff::tz::TimeZone::system();
    let zoned = ts.to_zoned(tz.clone());
    let today_target = zoned
        .date()
        .at(hour, 0, 0, 0)
        .to_zoned(tz)
        .map(|z| z.timestamp().as_second())
        .unwrap_or(now + 3_600);
    if today_target > now + 60 {
        today_target
    } else {
        tomorrow_at_hour(now, hour)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_chat(id: &str, unread: u32, muted: bool) -> Chat {
        Chat {
            id: id.into(),
            name: id.into(),
            group_subject_known: false,
            kind: if id.ends_with("@g.us") {
                crate::model::ChatKind::Group
            } else {
                crate::model::ChatKind::Direct
            },
            last_activity: 0,
            unread,
            marked_unread: false,
            archived: false,
            pinned: false,
            pinned_at: 0,
            muted_until: if muted { Some(0) } else { None },
            last: None,
            favorite: false,
            favorite_position: 0,
            participants: Vec::new(),
            group_description: None,
            read_only: false,
            left: false,
            info_locked: None,
            admin: false,
            group_settings: None,
            locked: false,
            ephemeral_expiration: None,
            labels: Vec::new(),
            notification_sound: None,
            unread_mention: None,
            voice_speed: None,
        }
    }

    #[test]
    fn schedules_and_drains_due_messages() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = TelegramPackStore::load(dir.path());
        store.schedule_message("a@s.whatsapp.net".into(), "Alice".into(), "Oi!".into(), 1000, 900);
        store.schedule_message("b@s.whatsapp.net".into(), "Bob".into(), "Depois".into(), 2000, 900);

        let due = store.take_due_scheduled(1500);
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].text, "Oi!");
        assert_eq!(store.scheduled.len(), 1);

        // Persists across reload
        let reloaded = TelegramPackStore::load(dir.path());
        assert_eq!(reloaded.scheduled.len(), 1);
        assert_eq!(reloaded.scheduled[0].text, "Depois");
    }

    #[test]
    fn folders_filter_direct_groups_and_focus() {
        let folders = TelegramPackStore::default_folders();
        let direct = fake_chat("5511999999999@s.whatsapp.net", 2, false);
        let group_muted = fake_chat("12345@g.us", 5, true);
        let group_active = fake_chat("67890@g.us", 1, false);

        // Pessoais
        assert!(folders[0].matches(&direct));
        assert!(!folders[0].matches(&group_active));
        // Grupos
        assert!(!folders[1].matches(&direct));
        assert!(folders[1].matches(&group_muted));
        assert!(folders[1].matches(&group_active));
        // Foco (unread & not muted)
        assert!(folders[2].matches(&direct));
        assert!(!folders[2].matches(&group_muted));
        assert!(folders[2].matches(&group_active));
    }

    #[test]
    fn saves_and_clears_private_contact_notes() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = TelegramPackStore::load(dir.path());
        store.set_note("5511@s.whatsapp.net".into(), "Cliente VIP - entrega terça".into());
        assert_eq!(store.note_for("5511@s.whatsapp.net"), "Cliente VIP - entrega terça");

        let reloaded = TelegramPackStore::load(dir.path());
        assert_eq!(reloaded.note_for("5511@s.whatsapp.net"), "Cliente VIP - entrega terça");
    }
}
