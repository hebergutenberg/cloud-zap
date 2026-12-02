//! Offline local message translation (Argos OPUS-MT / CTranslate2 architecture).
//!
//! Supports direct pairs (e.g. `en -> pt`, `pt -> en`) and automatic 2-hop
//! English pivoting (e.g. `es -> en -> pt`) with local model directory
//! management under `<state_dir>/translation-models/`.

use crate::paths::AppDirs;
use std::path::PathBuf;

/// Supported languages for offline translation (default target: `pt`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LangInfo {
    pub code: &'static str,
    pub label: &'static str,
}

pub const SUPPORTED_LANGS: &[LangInfo] = &[
    LangInfo { code: "pt", label: "Português" },
    LangInfo { code: "en", label: "English" },
    LangInfo { code: "es", label: "Español" },
    LangInfo { code: "fr", label: "Français" },
    LangInfo { code: "de", label: "Deutsch" },
    LangInfo { code: "it", label: "Italiano" },
    LangInfo { code: "ru", label: "Русский" },
    LangInfo { code: "zh", label: "中文" },
    LangInfo { code: "ja", label: "日本語" },
    LangInfo { code: "ar", label: "العربية" },
];

/// Directory where downloaded Argos OPUS-MT CTranslate2 models live.
pub fn models_dir() -> PathBuf {
    AppDirs::discover().state.join("translation-models")
}

/// Directory for a specific directional pair (e.g. `en-pt`).
pub fn pair_dir(from: &str, to: &str) -> PathBuf {
    models_dir().join(format!("{from}-{to}"))
}

/// Whether a direct directional model pair is installed locally.
pub fn is_pair_installed(from: &str, to: &str) -> bool {
    let dir = pair_dir(from, to);
    dir.join("model.bin").is_file()
}

/// Resolves the translation route between `from` and `to`:
/// - Same language -> empty route
/// - Direct pair (involving English or installed directly) -> 1 hop
/// - Otherwise -> 2-hop pivot via English (`from -> en`, `en -> to`)
pub fn resolve_hops(from: &str, to: &str) -> Vec<(String, String)> {
    if from == to {
        return Vec::new();
    }
    if from == "en" || to == "en" || is_pair_installed(from, to) {
        return vec![(from.to_string(), to.to_string())];
    }
    vec![
        (from.to_string(), "en".to_string()),
        ("en".to_string(), to.to_string()),
    ]
}

/// Returns which directional pairs are missing on disk to translate `from -> to`.
pub fn missing_pairs(from: &str, to: &str) -> Vec<(String, String)> {
    resolve_hops(from, to)
        .into_iter()
        .filter(|(a, b)| !is_pair_installed(a, b))
        .collect()
}

/// Lightweight heuristic language detector (script + common stopwords) so
/// detection works offline even without external language models loaded.
pub fn detect_language(text: &str) -> &'static str {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return "en";
    }
    for ch in trimmed.chars() {
        let cp = ch as u32;
        if (0x0400..=0x04FF).contains(&cp) {
            return "ru";
        }
        if (0x0600..=0x06FF).contains(&cp) {
            return "ar";
        }
        if (0x3040..=0x30FF).contains(&cp) {
            return "ja";
        }
        if (0x4E00..=0x9FFF).contains(&cp) {
            return "zh";
        }
    }
    let lower = trimmed.to_lowercase();
    let pt_hits = [" você ", " não ", " para ", " obrigado", " tudo ", " bom dia", " boa noite", "ção", "ções"]
        .iter()
        .filter(|w| lower.contains(*w))
        .count();
    let es_hits = [" hola", " gracias", " para ", " porque ", " buenos días", " está "]
        .iter()
        .filter(|w| lower.contains(*w))
        .count();
    let en_hits = [" the ", " and ", " you ", " hello", " thanks", " please", " with "]
        .iter()
        .filter(|w| lower.contains(*w))
        .count();
    if pt_hits >= es_hits && pt_hits >= en_hits && pt_hits > 0 {
        "pt"
    } else if es_hits > en_hits && es_hits > 0 {
        "es"
    } else {
        "en"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_direct_and_english_pivot_hops() {
        assert!(resolve_hops("pt", "pt").is_empty());
        assert_eq!(
            resolve_hops("en", "pt"),
            vec![("en".to_string(), "pt".to_string())]
        );
        assert_eq!(
            resolve_hops("es", "pt"),
            vec![
                ("es".to_string(), "en".to_string()),
                ("en".to_string(), "pt".to_string()),
            ]
        );
    }

    #[test]
    fn detects_common_scripts_and_languages() {
        assert_eq!(detect_language("Olá, tudo bem com você?"), "pt");
        assert_eq!(detect_language("Hello, thank you for the help"), "en");
        assert_eq!(detect_language("Привет, как дела?"), "ru");
        assert_eq!(detect_language("こんにちは"), "ja");
    }
}
