//! Quick Replies / Snippets triggered by typing `/shortcut` in the composer.

use serde::{Deserialize, Serialize};

/// A user-configured reusable reply snippet.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuickReply {
    /// Trigger word without leading `/` (e.g. `"pix"`, `"horario"`).
    pub shortcut: String,
    /// Short human-readable title shown in the autocomplete popover.
    pub title: String,
    /// Full message text inserted when selected.
    pub body: String,
}

impl QuickReply {
    /// Creates a normalized snippet; trims whitespace and strips any leading `/`.
    pub fn new(shortcut: &str, title: &str, body: &str) -> Option<Self> {
        let shortcut = normalize_shortcut(shortcut);
        let body = body.trim().to_owned();
        if shortcut.is_empty() || body.is_empty() {
            return None;
        }
        let title = title.trim();
        Some(Self {
            title: if title.is_empty() {
                shortcut.clone()
            } else {
                title.to_owned()
            },
            shortcut,
            body,
        })
    }
}

/// Normalizes a shortcut by stripping leading `/` and whitespace, lowercasing.
pub fn normalize_shortcut(raw: &str) -> String {
    raw.trim()
        .trim_start_matches('/')
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_lowercase()
}

/// If the composer text is currently a slash-command query (starts with `/` and
/// contains no newlines or spaces), returns the query after `/`.
pub fn active_query(composer: &str) -> Option<&str> {
    let rest = composer.strip_prefix('/')?;
    if rest.contains(char::is_whitespace) {
        return None;
    }
    Some(rest)
}

/// Returns matching quick replies for `query` (accent- and case-insensitive).
pub fn matching<'a>(replies: &'a [QuickReply], query: &str) -> Vec<&'a QuickReply> {
    let needle = crate::util::search_key(query);
    if needle.is_empty() {
        return replies.iter().collect();
    }
    replies
        .iter()
        .filter(|reply| {
            crate::util::search_key(&reply.shortcut).contains(&needle)
                || crate::util::search_key(&reply.title).contains(&needle)
                || crate::util::search_key(&reply.body).contains(&needle)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_and_matches_quick_replies_accent_insensitively() {
        let replies = vec![
            QuickReply::new("/pix", "Chave PIX", "Minha chave PIX é pix@exemplo.com").unwrap(),
            QuickReply::new("horário", "Horário de atendimento", "Atendemos das 9h às 18h.").unwrap(),
        ];
        assert_eq!(replies[0].shortcut, "pix");
        assert_eq!(active_query("/pi"), Some("pi"));
        assert_eq!(active_query("/"), Some(""));
        assert_eq!(active_query("/pix oi"), None);
        assert_eq!(active_query("ola /pix"), None);

        let hits = matching(&replies, "horario");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].title, "Horário de atendimento");

        let all = matching(&replies, "");
        assert_eq!(all.len(), 2);
    }

    #[test]
    fn empty_shortcut_or_body_is_rejected() {
        assert!(QuickReply::new("/", "T", "Body").is_none());
        assert!(QuickReply::new("pix", "T", "   ").is_none());
    }
}
