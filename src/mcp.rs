//! Opt-in local MCP (Model Context Protocol) server for Cloud Zap.
//!
//! Security guarantees:
//! - Disabled by default (`enabled = false`).
//! - Binds strictly to IPv4 loopback (`127.0.0.1:<port>`, default `47823`).
//! - Requires a 32-byte hex Bearer token (`Authorization: Bearer <token>`).
//! - Rejects cross-origin browser requests (`Origin` header) with `403 Forbidden`.
//! - Rejects all requests with `403 Locked` whenever Cloud Zap's App Lock is active.

use serde::{Deserialize, Serialize};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

pub const DEFAULT_MCP_PORT: u16 = 47_823;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct McpConfig {
    pub enabled: bool,
    pub port: u16,
    pub token: String,
}

impl Default for McpConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            port: DEFAULT_MCP_PORT,
            token: generate_token(),
        }
    }
}

/// Generates a cryptographically random 32-byte (64 hex chars) Bearer token.
pub fn generate_token() -> String {
    let mut bytes = [0u8; 32];
    let _ = getrandom::fill(&mut bytes);
    let mut out = String::with_capacity(64);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

/// Loopback-only bind address for the MCP server.
pub fn bind_addr(port: u16) -> SocketAddr {
    SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port)
}

/// Authorization decision for an incoming HTTP request to the local MCP server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuthVerdict {
    Allow,
    Locked,
    ForbiddenOrigin,
    Unauthorized,
}

/// Evaluates App Lock, `Origin` header, and Bearer token in strict order.
pub fn evaluate_request(
    locked: bool,
    origin: Option<&str>,
    authorization: Option<&str>,
    expected_token: &str,
) -> AuthVerdict {
    if locked {
        return AuthVerdict::Locked;
    }
    if let Some(orig) = origin {
        let lower = orig.trim().to_ascii_lowercase();
        let allowed = lower.starts_with("http://127.0.0.1")
            || lower.starts_with("http://localhost")
            || lower.starts_with("https://127.0.0.1")
            || lower.starts_with("https://localhost");
        if !allowed {
            return AuthVerdict::ForbiddenOrigin;
        }
    }
    let Some(header) = authorization else {
        return AuthVerdict::Unauthorized;
    };
    let Some(token) = header.strip_prefix("Bearer ").map(str::trim) else {
        return AuthVerdict::Unauthorized;
    };
    if constant_time_eq(token.as_bytes(), expected_token.as_bytes()) && !expected_token.is_empty() {
        AuthVerdict::Allow
    } else {
        AuthVerdict::Unauthorized
    }
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Generates a ready-to-paste JSON snippet for MCP clients (Claude Desktop, Cursor, Antigravity).
pub fn client_config_json(port: u16, token: &str) -> String {
    serde_json::to_string_pretty(&serde_json::json!({
        "mcpServers": {
            "cloud-zap": {
                "url": format!("http://127.0.0.1:{port}/mcp"),
                "headers": {
                    "Authorization": format!("Bearer {token}")
                }
            }
        }
    }))
    .unwrap_or_default()
}

/// Shared lock state observed by the MCP HTTP listener.
#[derive(Clone, Default)]
pub struct McpLockHandle {
    locked: Arc<AtomicBool>,
}

impl McpLockHandle {
    pub fn set_locked(&self, locked: bool) {
        self.locked.store(locked, Ordering::SeqCst);
    }

    pub fn is_locked(&self) -> bool {
        self.locked.load(Ordering::SeqCst)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_is_disabled_on_loopback_with_64_hex_token() {
        let cfg = McpConfig::default();
        assert!(!cfg.enabled);
        assert_eq!(cfg.port, DEFAULT_MCP_PORT);
        assert_eq!(cfg.token.len(), 64);
        assert!(bind_addr(cfg.port).ip().is_loopback());
    }

    #[test]
    fn enforces_app_lock_origin_and_bearer_token() {
        let token = "a".repeat(64);
        let auth = format!("Bearer {token}");

        assert_eq!(
            evaluate_request(true, None, Some(&auth), &token),
            AuthVerdict::Locked
        );
        assert_eq!(
            evaluate_request(false, Some("https://evil.example"), Some(&auth), &token),
            AuthVerdict::ForbiddenOrigin
        );
        assert_eq!(
            evaluate_request(false, None, None, &token),
            AuthVerdict::Unauthorized
        );
        assert_eq!(
            evaluate_request(false, None, Some("Bearer wrong"), &token),
            AuthVerdict::Unauthorized
        );
        assert_eq!(
            evaluate_request(false, Some("http://127.0.0.1:3000"), Some(&auth), &token),
            AuthVerdict::Allow
        );
        assert_eq!(
            evaluate_request(false, None, Some(&auth), &token),
            AuthVerdict::Allow
        );
    }

    #[test]
    fn generates_valid_client_config_json() {
        let json = client_config_json(47823, "secret-token");
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            parsed["mcpServers"]["cloud-zap"]["url"],
            "http://127.0.0.1:47823/mcp"
        );
        assert_eq!(
            parsed["mcpServers"]["cloud-zap"]["headers"]["Authorization"],
            "Bearer secret-token"
        );
    }
}
