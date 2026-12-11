//! Hybrid message translation engine (local/offline-compatible + online providers).
//!
//! Supports:
//! - Google Translate public endpoint (zero setup / no API key)
//! - DeepL API (Free & Pro)
//! - LibreTranslate (public or self-hosted local server)
//! - OpenAI-compatible APIs (OpenAI, Gemini OpenAI-compat, local Ollama, Groq, etc.)
//! - Offline Argos OPUS-MT / CTranslate2 model directory management under
//!   `<state_dir>/translation-models/` with automatic 2-hop English pivoting.

use crate::paths::AppDirs;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Duration;

/// Supported languages for translation (default target: `pt`).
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

pub fn lang_label(code: &str) -> &'static str {
    SUPPORTED_LANGS
        .iter()
        .find(|l| l.code.eq_ignore_ascii_case(code))
        .map(|l| l.label)
        .unwrap_or("Idioma")
}

/// Active translation backend provider.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TranslationProvider {
    /// Google Translate public endpoint (no API key required).
    #[default]
    GoogleFree,
    /// OpenRouter (API key only — automatic `openrouter/free` + fallback routing).
    OpenRouter,
    /// DeepL API (`api-free.deepl.com` for `:fx` keys, `api.deepl.com` otherwise).
    DeepL,
    /// LibreTranslate (cloud or local self-hosted instance).
    LibreTranslate,
    /// OpenAI-compatible chat completions (OpenAI, Ollama, Gemini, Groq, etc.).
    OpenAiCompatible,
}

impl TranslationProvider {
    pub const ALL: [Self; 5] = [
        Self::GoogleFree,
        Self::OpenRouter,
        Self::DeepL,
        Self::LibreTranslate,
        Self::OpenAiCompatible,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::GoogleFree => "Google Tradutor (sem chave)",
            Self::OpenRouter => "OpenRouter (Só chave API)",
            Self::DeepL => "DeepL API",
            Self::LibreTranslate => "LibreTranslate / Servidor Local",
            Self::OpenAiCompatible => "OpenAI / Ollama / Gemini (Compatível)",
        }
    }
}

/// Runtime configuration passed to `translate_text`.
#[derive(Clone, Debug)]
pub struct TranslationConfig {
    pub provider: TranslationProvider,
    pub api_url: String,
    pub api_key: String,
    pub model: String,
}

/// Output of a successful translation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TranslationResult {
    pub source_lang: String,
    pub target_lang: String,
    pub translated_text: String,
}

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

/// Offline heuristic language detector supporting all 10 `SUPPORTED_LANGS`.
/// Uses Unicode script ranges for non-Latin scripts and weighted diacritic +
/// stopword scoring for Latin-script languages (`pt`, `en`, `es`, `fr`, `de`, `it`).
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

    let padded = format!(" {} ", trimmed.to_lowercase());
    let mut pt: i32 = 0;
    let mut en: i32 = 0;
    let mut es: i32 = 0;
    let mut fr: i32 = 0;
    let mut de: i32 = 0;
    let mut it: i32 = 0;

    // Strong diacritic signals
    if padded.contains('ã') || padded.contains('õ') || padded.contains("ção") || padded.contains("ções") {
        pt += 4;
    }
    if padded.contains('ñ') || padded.contains('¿') || padded.contains('¡') {
        es += 4;
    }
    if padded.contains('ß') || padded.contains('ä') || padded.contains('ö') || padded.contains('ü') {
        de += 3;
    }
    if padded.contains('œ') || padded.contains("çais") || padded.contains("qu'") || padded.contains("l'") {
        fr += 3;
    }

    const PT_WORDS: &[&str] = &[
        " você ", " voce ", " não ", " nao ", " para ", " obrigado", " obrigada",
        " tudo ", " bom dia", " boa noite", " boa tarde", " estou ", " está ",
        " como ", " também ", " tambem ", " aqui ", " agora ", " muito ", " beleza",
        " valeu", " blz", " mano ", " cara ", " gente ", " porque ", " quando ",
    ];
    const EN_WORDS: &[&str] = &[
        " the ", " and ", " you ", " hello", " thanks", " thank ", " please",
        " with ", " this ", " that ", " have ", " from ", " what ", " where ",
        " how ", " are ", " your ", " will ", " would ", " can ", " just ",
    ];
    const ES_WORDS: &[&str] = &[
        " hola", " gracias", " buenos días", " buenas noches", " buenas tardes",
        " también ", " pero ", " porque ", " estoy ", " tienes ", " quiero ",
        " muy ", " todo ", " cuando ", " donde ", " qué ", " cómo ",
    ];
    const FR_WORDS: &[&str] = &[
        " bonjour", " merci", " salut", " avec ", " pour ", " dans ", " mais ",
        " suis ", " vous ", " nous ", " est-ce ", " c'est ", " très ", " tout ",
        " bien ", " pas ", " les ", " des ",
    ];
    const DE_WORDS: &[&str] = &[
        " hallo", " danke", " bitte", " und ", " nicht ", " ich ", " wir ",
        " sie ", " das ", " ist ", " ein ", " eine ", " mit ", " auf ", " für ",
        " guten ", " wie ", " was ",
    ];
    const IT_WORDS: &[&str] = &[
        " ciao", " grazie", " buongiorno", " buonasera", " perché ", " perche ",
        " sono ", " siamo ", " con ", " per ", " che ", " gli ", " della ",
        " molto ", " tutto ", " bene ", " questo ", " questa ",
    ];

    pt += PT_WORDS.iter().filter(|w| padded.contains(*w)).count() as i32 * 2;
    en += EN_WORDS.iter().filter(|w| padded.contains(*w)).count() as i32 * 2;
    es += ES_WORDS.iter().filter(|w| padded.contains(*w)).count() as i32 * 2;
    fr += FR_WORDS.iter().filter(|w| padded.contains(*w)).count() as i32 * 2;
    de += DE_WORDS.iter().filter(|w| padded.contains(*w)).count() as i32 * 2;
    it += IT_WORDS.iter().filter(|w| padded.contains(*w)).count() as i32 * 2;

    let scores = [("pt", pt), ("en", en), ("es", es), ("fr", fr), ("de", de), ("it", it)];
    let best = scores.iter().max_by_key(|(_, s)| *s).copied().unwrap_or(("en", 0));
    if best.1 > 0 { best.0 } else { "en" }
}

/// Translates `text` into `target_lang` using the configured provider.
pub fn translate_text(
    config: &TranslationConfig,
    text: &str,
    source_hint: Option<&str>,
    target_lang: &str,
) -> Result<TranslationResult, String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err("Mensagem vazia para traduzir".to_owned());
    }
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(12))
        .user_agent("CloudZap/0.2")
        .build()
        .map_err(|e| format!("Falha ao inicializar cliente HTTP: {e}"))?;

    match config.provider {
        TranslationProvider::GoogleFree => {
            translate_google_free(&client, trimmed, source_hint, target_lang)
        }
        TranslationProvider::OpenRouter => {
            translate_openai_compat(&client, config, trimmed, source_hint, target_lang)
        }
        TranslationProvider::DeepL => {
            translate_deepl(&client, config, trimmed, source_hint, target_lang)
        }
        TranslationProvider::LibreTranslate => {
            translate_libretranslate(&client, config, trimmed, source_hint, target_lang)
        }
        TranslationProvider::OpenAiCompatible => {
            translate_openai_compat(&client, config, trimmed, source_hint, target_lang)
        }
    }
}

fn translate_google_free(
    client: &reqwest::blocking::Client,
    text: &str,
    source_hint: Option<&str>,
    target_lang: &str,
) -> Result<TranslationResult, String> {
    let sl = source_hint.unwrap_or("auto");
    let resp = client
        .get("https://translate.googleapis.com/translate_a/single")
        .query(&[
            ("client", "gtx"),
            ("sl", sl),
            ("tl", target_lang),
            ("dt", "t"),
            ("q", text),
        ])
        .send()
        .map_err(|e| format!("Erro de rede ao traduzir: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Tradutor retornou HTTP {}", resp.status()));
    }
    let raw = resp
        .text()
        .map_err(|e| format!("Resposta inválida do tradutor: {e}"))?;
    let json: serde_json::Value =
        serde_json::from_str(&raw).map_err(|e| format!("JSON inválido do tradutor: {e}"))?;
    parse_google_free_json(&json, target_lang, text)
}

fn parse_google_free_json(
    json: &serde_json::Value,
    target_lang: &str,
    original: &str,
) -> Result<TranslationResult, String> {
    let segments = json
        .get(0)
        .and_then(|v| v.as_array())
        .ok_or_else(|| "Formato inesperado na resposta de tradução".to_owned())?;
    let mut translated = String::new();
    for seg in segments {
        if let Some(part) = seg.get(0).and_then(|v| v.as_str()) {
            translated.push_str(part);
        }
    }
    if translated.trim().is_empty() {
        return Err("Tradução retornou vazia".to_owned());
    }
    let detected = json
        .get(2)
        .and_then(|v| v.as_str())
        .map(|s| s.split('-').next().unwrap_or(s).to_lowercase())
        .unwrap_or_else(|| detect_language(original).to_owned());
    Ok(TranslationResult {
        source_lang: detected,
        target_lang: target_lang.to_owned(),
        translated_text: translated,
    })
}

fn translate_deepl(
    client: &reqwest::blocking::Client,
    config: &TranslationConfig,
    text: &str,
    source_hint: Option<&str>,
    target_lang: &str,
) -> Result<TranslationResult, String> {
    let key = config.api_key.trim();
    if key.is_empty() {
        return Err("Informe sua chave de API do DeepL em Configurações → Tradução".to_owned());
    }
    let endpoint = if !config.api_url.trim().is_empty() {
        config.api_url.trim().to_owned()
    } else if key.ends_with(":fx") {
        "https://api-free.deepl.com/v2/translate".to_owned()
    } else {
        "https://api.deepl.com/v2/translate".to_owned()
    };
    let target_upper = match target_lang {
        "pt" => "PT-BR".to_owned(),
        "en" => "EN-US".to_owned(),
        other => other.to_uppercase(),
    };
    let mut body = serde_json::json!({
        "text": [text],
        "target_lang": target_upper,
    });
    if let Some(src) = source_hint.filter(|s| !s.is_empty() && *s != "auto") {
        body["source_lang"] = serde_json::Value::String(src.to_uppercase());
    }
    let resp = client
        .post(&endpoint)
        .header("Authorization", format!("DeepL-Auth-Key {key}"))
        .header("Content-Type", "application/json")
        .body(body.to_string())
        .send()
        .map_err(|e| format!("Erro de rede no DeepL: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("DeepL retornou HTTP {}", resp.status()));
    }
    let raw = resp
        .text()
        .map_err(|e| format!("Resposta inválida do DeepL: {e}"))?;
    let json: serde_json::Value =
        serde_json::from_str(&raw).map_err(|e| format!("JSON inválido do DeepL: {e}"))?;
    let first = json
        .get("translations")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.first())
        .ok_or_else(|| "DeepL não retornou tradução".to_owned())?;
    let translated = first
        .get("text")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_owned();
    let detected = first
        .get("detected_source_language")
        .and_then(|v| v.as_str())
        .map(|s| s.to_lowercase())
        .unwrap_or_else(|| detect_language(text).to_owned());
    Ok(TranslationResult {
        source_lang: detected,
        target_lang: target_lang.to_owned(),
        translated_text: translated,
    })
}

fn translate_libretranslate(
    client: &reqwest::blocking::Client,
    config: &TranslationConfig,
    text: &str,
    source_hint: Option<&str>,
    target_lang: &str,
) -> Result<TranslationResult, String> {
    let endpoint = if config.api_url.trim().is_empty() {
        "https://libretranslate.com/translate"
    } else {
        config.api_url.trim()
    };
    let mut body = serde_json::json!({
        "q": text,
        "source": source_hint.unwrap_or("auto"),
        "target": target_lang,
        "format": "text",
    });
    if !config.api_key.trim().is_empty() {
        body["api_key"] = serde_json::Value::String(config.api_key.trim().to_owned());
    }
    let resp = client
        .post(endpoint)
        .header("Content-Type", "application/json")
        .body(body.to_string())
        .send()
        .map_err(|e| format!("Erro de rede no LibreTranslate: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("LibreTranslate retornou HTTP {}", resp.status()));
    }
    let raw = resp
        .text()
        .map_err(|e| format!("Resposta inválida do LibreTranslate: {e}"))?;
    let json: serde_json::Value =
        serde_json::from_str(&raw).map_err(|e| format!("JSON inválido do LibreTranslate: {e}"))?;
    let translated = json
        .get("translatedText")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "LibreTranslate não retornou translatedText".to_owned())?
        .to_owned();
    let detected = json
        .get("detectedLanguage")
        .and_then(|v| v.get("language"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_lowercase())
        .unwrap_or_else(|| detect_language(text).to_owned());
    Ok(TranslationResult {
        source_lang: detected,
        target_lang: target_lang.to_owned(),
        translated_text: translated,
    })
}

fn translate_openai_compat(
    client: &reqwest::blocking::Client,
    config: &TranslationConfig,
    text: &str,
    source_hint: Option<&str>,
    target_lang: &str,
) -> Result<TranslationResult, String> {
    let is_openrouter = config.provider == TranslationProvider::OpenRouter
        || config.api_key.trim().starts_with("sk-or-")
        || config.api_url.contains("openrouter.ai");
    let endpoint = if is_openrouter {
        "https://openrouter.ai/api/v1/chat/completions"
    } else if config.api_url.trim().is_empty() {
        "http://localhost:11434/v1/chat/completions"
    } else {
        config.api_url.trim()
    };
    let model = if is_openrouter {
        "openrouter/free"
    } else if config.model.trim().is_empty() {
        "qwen2.5:3b"
    } else {
        config.model.trim()
    };
    let target_name = lang_label(target_lang);
    let prompt = format!(
        "Translate the following WhatsApp message naturally into {target_name} ({target_lang}). Return ONLY the translated text, without quotes or explanations."
    );
    let mut body = serde_json::json!({
        "model": model,
        "temperature": 0.1,
        "messages": [
            { "role": "system", "content": prompt },
            { "role": "user", "content": text }
        ]
    });
    if is_openrouter {
        body["models"] = serde_json::json!(["openrouter/free", "openrouter/auto"]);
    }
    let mut req = client
        .post(endpoint)
        .header("Content-Type", "application/json")
        .body(body.to_string());
    if is_openrouter {
        req = req
            .header("HTTP-Referer", "https://github.com/hebergutenberg/cloud-zap")
            .header("X-Title", "Cloud Zap");
    }
    if !config.api_key.trim().is_empty() {
        req = req.header("Authorization", format!("Bearer {}", config.api_key.trim()));
    }
    let resp = req
        .send()
        .map_err(|e| format!("Erro de rede na API de tradução: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("API de tradução retornou HTTP {}", resp.status()));
    }
    let raw = resp
        .text()
        .map_err(|e| format!("Resposta inválida da API de tradução: {e}"))?;
    let json: serde_json::Value =
        serde_json::from_str(&raw).map_err(|e| format!("JSON inválido da API de tradução: {e}"))?;
    let translated = json
        .get("choices")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.first())
        .and_then(|c| c.get("message"))
        .and_then(|m| m.get("content"))
        .and_then(|v| v.as_str())
        .ok_or_else(|| "API não retornou conteúdo traduzido".to_owned())?
        .trim()
        .to_owned();
    let detected = source_hint
        .filter(|s| !s.is_empty() && *s != "auto")
        .unwrap_or_else(|| detect_language(text))
        .to_owned();
    Ok(TranslationResult {
        source_lang: detected,
        target_lang: target_lang.to_owned(),
        translated_text: translated,
    })
}

/// User-created custom style for the AyuGram-style AI Editor.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomAiStyle {
    pub name: String,
    pub prompt: String,
}

/// Top-level tab in the AI Editor modal.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AiEditorTab {
    Translate,
    #[default]
    Style,
    Fix,
}

/// Built-in rewrite style entry.
#[derive(Clone, Copy, Debug)]
pub struct BuiltinStyle {
    pub id: &'static str,
    pub emoji: &'static str,
    pub label: &'static str,
    pub prompt: &'static str,
}

pub const BUILTIN_STYLES: &[BuiltinStyle] = &[
    BuiltinStyle {
        id: "formal",
        emoji: "🤝",
        label: "Formal",
        prompt: "Rewrite the message in a polite, formal, and professional tone.",
    },
    BuiltinStyle {
        id: "short",
        emoji: "🎯",
        label: "Curto",
        prompt: "Rewrite the message to be much shorter, direct, and concise while keeping the core meaning.",
    },
    BuiltinStyle {
        id: "tribal",
        emoji: "🥩",
        label: "Tribal",
        prompt: "Rewrite the message in a playful, primal, caveman/tribal style.",
    },
    BuiltinStyle {
        id: "corp",
        emoji: "💼",
        label: "Corporativo",
        prompt: "Rewrite the message in executive corporate business language.",
    },
    BuiltinStyle {
        id: "biblical",
        emoji: "🕯️",
        label: "Bíblico",
        prompt: "Rewrite the message in a solemn, archaic, biblical-verse style.",
    },
    BuiltinStyle {
        id: "viking",
        emoji: "🪓",
        label: "Viking",
        prompt: "Rewrite the message like a fierce Norse Viking warrior speaking to clanmates.",
    },
    BuiltinStyle {
        id: "zen",
        emoji: "🗿",
        label: "Zen",
        prompt: "Rewrite the message in a calm, philosophical, peaceful Zen master tone.",
    },
    BuiltinStyle {
        id: "voice",
        emoji: "🎙️",
        label: "Voz",
        prompt: "Rewrite the message so it sounds natural, fluid, and engaging as if spoken aloud by a host.",
    },
];

/// Runs the AI Editor operation (`Translate`, `Style`, or `Fix`) on `text`.
pub fn run_ai_editor(
    config: &TranslationConfig,
    text: &str,
    tab: AiEditorTab,
    target_lang: &str,
    style_prompt: Option<&str>,
    emojify: bool,
) -> Result<String, String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err("Digite um texto no compositor primeiro".to_owned());
    }
    if tab == AiEditorTab::Translate {
        let res = translate_text(config, trimmed, None, target_lang)?;
        return Ok(res.translated_text);
    }

    let is_openrouter = config.provider == TranslationProvider::OpenRouter
        || config.api_key.trim().starts_with("sk-or-")
        || config.api_url.contains("openrouter.ai");
    let endpoint = if is_openrouter {
        "https://openrouter.ai/api/v1/chat/completions".to_owned()
    } else if !config.api_url.trim().is_empty()
        && config.provider == TranslationProvider::OpenAiCompatible
    {
        config.api_url.trim().to_owned()
    } else if !config.api_url.trim().is_empty() && config.api_url.contains("chat/completions") {
        config.api_url.trim().to_owned()
    } else {
        "http://localhost:11434/v1/chat/completions".to_owned()
    };
    let model = if is_openrouter {
        "openrouter/free"
    } else if config.model.trim().is_empty() {
        "qwen2.5:3b"
    } else {
        config.model.trim()
    };

    let base_instruction = match tab {
        AiEditorTab::Fix => {
            "Fix spelling, grammar, accentuation, and punctuation of the following WhatsApp message while keeping its original language and meaning."
        }
        AiEditorTab::Style => style_prompt
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("Rewrite the following WhatsApp message clearly and naturally."),
        AiEditorTab::Translate => unreachable!(),
    };
    let emoji_note = if emojify {
        " Also enrich the text naturally with relevant emojis."
    } else {
        ""
    };
    let system_prompt = format!(
        "{base_instruction}{emoji_note} Preserve the original language and any URLs verbatim. Return ONLY the rewritten text, without quotes or explanations."
    );

    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(20))
        .user_agent(concat!("CloudZap/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| format!("Falha ao inicializar cliente HTTP: {e}"))?;

    let mut body = serde_json::json!({
        "model": model,
        "temperature": if tab == AiEditorTab::Fix { 0.1 } else { 0.7 },
        "messages": [
            { "role": "system", "content": system_prompt },
            { "role": "user", "content": trimmed }
        ]
    });
    if is_openrouter {
        body["models"] = serde_json::json!(["openrouter/free", "openrouter/auto"]);
    }
    let mut req = client
        .post(&endpoint)
        .header("Content-Type", "application/json")
        .body(body.to_string());
    if is_openrouter {
        req = req
            .header("HTTP-Referer", "https://github.com/hebergutenberg/cloud-zap")
            .header("X-Title", "Cloud Zap");
    }
    if !config.api_key.trim().is_empty() {
        req = req.header("Authorization", format!("Bearer {}", config.api_key.trim()));
    }
    let resp = req.send().map_err(|_| {
        "Configure um provedor IA (Ollama local, OpenAI, Gemini ou Groq) em Configurações → Motor de tradução".to_owned()
    })?;
    if !resp.status().is_success() {
        return Err(format!("Provedor IA retornou HTTP {}", resp.status()));
    }
    let raw = resp
        .text()
        .map_err(|e| format!("Resposta inválida da IA: {e}"))?;
    let json: serde_json::Value =
        serde_json::from_str(&raw).map_err(|e| format!("JSON inválido da IA: {e}"))?;
    let out = json
        .get("choices")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.first())
        .and_then(|c| c.get("message"))
        .and_then(|m| m.get("content"))
        .and_then(|v| v.as_str())
        .ok_or_else(|| "A IA não retornou texto reescrito".to_owned())?
        .trim()
        .to_owned();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_direct_and_english_pivot_hops() {
        assert_eq!(resolve_hops("pt", "pt"), Vec::<(String, String)>::new());
        assert_eq!(
            resolve_hops("en", "pt"),
            vec![("en".to_string(), "pt".to_string())]
        );
        assert_eq!(
            resolve_hops("es", "pt"),
            vec![
                ("es".to_string(), "en".to_string()),
                ("en".to_string(), "pt".to_string())
            ]
        );
    }

    #[test]
    fn detects_multiple_languages_offline() {
        assert_eq!(detect_language("Olá, tudo bem com você? Obrigado!"), "pt");
        assert_eq!(detect_language("Hello, thank you for your help!"), "en");
        assert_eq!(detect_language("¡Hola! Muchas gracias por todo"), "es");
        assert_eq!(detect_language("Bonjour, merci beaucoup pour votre aide"), "fr");
        assert_eq!(detect_language("Hallo, danke für deine Hilfe!"), "de");
        assert_eq!(detect_language("Ciao, grazie mille per questo!"), "it");
        assert_eq!(detect_language("Привет, как дела?"), "ru");
        assert_eq!(detect_language("こんにちは世界"), "ja");
    }

    #[test]
    fn parses_google_free_response() {
        let json: serde_json::Value = serde_json::json!([
            [["Olá mundo", "Hello world", null, null, 10]],
            null,
            "en"
        ]);
        let res = parse_google_free_json(&json, "pt", "Hello world").unwrap();
        assert_eq!(res.source_lang, "en");
        assert_eq!(res.target_lang, "pt");
        assert_eq!(res.translated_text, "Olá mundo");
    }
}
