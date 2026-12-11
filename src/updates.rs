//! Self-update from GitHub releases, through fastframe-update.
//!
//! The crate checks for a newer release, refuses package-managed copies,
//! downloads and verifies the update against the publisher signature, and
//! hands it to a helper that installs it and rolls back if it does not start.
//! ZapFast keeps its names, its key, its proxy and its interface.

pub use fastframe_update::{
    CHECK_INTERVAL, DownloadState, Installation, Kind, Prepared, Release, Source, Unsupported,
    Updater,
};
use fastframe_update::{MacConfig, ReqwestTransport, UpdateConfig};

/// Cloud Zap's releases, detached from upstream ZapFast.
pub const CONFIG: UpdateConfig = UpdateConfig {
    legacy_names: &[],
    macos: MacConfig {
        bundle_ids: &["com.cloudzap.cloudzap"],
        executable_names: &[],
        legacy_bundle_names: &[],
    },
    publisher_key: None,
    additional_publisher_keys: &[],
    ..UpdateConfig::new(
        "hebergutenberg/cloud-zap",
        "Cloud Zap",
        "cloud-zap",
        env!("CARGO_PKG_VERSION"),
    )
};

/// An updater on the proxy-aware reqwest client.
pub fn updater() -> anyhow::Result<Updater> {
    let mut builder = reqwest::blocking::Client::builder();
    if let Some(proxy) = crate::proxy::reqwest_proxy() {
        builder = builder.proxy(proxy);
    }
    Ok(Updater::new(CONFIG, ReqwestTransport::new(builder)?))
}

/// Information about the latest GitHub release for direct 1-click updates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitHubReleaseInfo {
    pub tag: String,
    pub version: String,
    pub installer_url: Option<String>,
    pub html_url: String,
}

/// Parses a `vX.Y.Z` or `X.Y.Z` version string into `(major, minor, patch)`.
pub fn parse_semver(raw: &str) -> Option<(u32, u32, u32)> {
    let clean = raw.trim().trim_start_matches(['v', 'V']);
    let core = clean.split('-').next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

/// Returns `true` if `latest` is strictly newer than `current`.
pub fn is_newer_version(current: &str, latest: &str) -> bool {
    match (parse_semver(current), parse_semver(latest)) {
        (Some(c), Some(l)) => l > c,
        _ => false,
    }
}

/// Checks GitHub Releases (`hebergutenberg/cloud-zap`) for a newer version.
pub fn check_github_latest() -> Result<Option<GitHubReleaseInfo>, String> {
    let mut builder = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(12))
        .user_agent(concat!("CloudZap/", env!("CARGO_PKG_VERSION")));
    if let Some(proxy) = crate::proxy::reqwest_proxy() {
        builder = builder.proxy(proxy);
    }
    let client = builder
        .build()
        .map_err(|e| format!("Falha ao criar cliente HTTP: {e}"))?;
    let resp = client
        .get("https://api.github.com/repos/hebergutenberg/cloud-zap/releases/latest")
        .header("Accept", "application/vnd.github+json")
        .send()
        .map_err(|e| format!("Erro de rede ao verificar atualizações: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("GitHub retornou HTTP {}", resp.status()));
    }
    let raw = resp
        .text()
        .map_err(|e| format!("Falha ao ler resposta do GitHub: {e}"))?;
    let json: serde_json::Value =
        serde_json::from_str(&raw).map_err(|e| format!("JSON inválido do GitHub: {e}"))?;
    let tag = json
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_owned();
    let version = tag.trim_start_matches(['v', 'V']).to_owned();
    if !is_newer_version(env!("CARGO_PKG_VERSION"), &version) {
        return Ok(None);
    }
    let html_url = json
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or("https://github.com/hebergutenberg/cloud-zap/releases/latest")
        .to_owned();
    let installer_url = json
        .get("assets")
        .and_then(|v| v.as_array())
        .and_then(|assets| {
            assets.iter().find_map(|a| {
                let name = a.get("name")?.as_str()?;
                if name.eq_ignore_ascii_case("CloudZap-Setup.exe") {
                    a.get("browser_download_url")?.as_str().map(str::to_owned)
                } else {
                    None
                }
            })
        });
    Ok(Some(GitHubReleaseInfo {
        tag,
        version,
        installer_url,
        html_url,
    }))
}

/// Downloads `CloudZap-Setup.exe` to `%TEMP%` and launches it in silent update mode
/// (`/SILENT /CLOSEAPPLICATIONS /RESTARTAPPLICATIONS`).
pub fn download_and_launch_installer(info: &GitHubReleaseInfo) -> Result<(), String> {
    let url = info
        .installer_url
        .as_deref()
        .ok_or_else(|| "Instalador CloudZap-Setup.exe não encontrado nesta release".to_owned())?;
    let mut builder = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(180))
        .user_agent(concat!("CloudZap/", env!("CARGO_PKG_VERSION")));
    if let Some(proxy) = crate::proxy::reqwest_proxy() {
        builder = builder.proxy(proxy);
    }
    let client = builder
        .build()
        .map_err(|e| format!("Falha ao criar cliente HTTP: {e}"))?;
    let mut resp = client
        .get(url)
        .send()
        .map_err(|e| format!("Falha ao baixar instalador: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Download retornou HTTP {}", resp.status()));
    }
    let dest = std::env::temp_dir().join(format!("CloudZap-Setup-{}.exe", info.version));
    let mut file =
        std::fs::File::create(&dest).map_err(|e| format!("Falha ao salvar instalador: {e}"))?;
    std::io::copy(&mut resp, &mut file)
        .map_err(|e| format!("Falha ao gravar instalador: {e}"))?;
    drop(file);

    #[cfg(target_os = "windows")]
    {
        std::process::Command::new(&dest)
            .args([
                "/SILENT",
                "/CLOSEAPPLICATIONS",
                "/RESTARTAPPLICATIONS",
            ])
            .spawn()
            .map_err(|e| format!("Falha ao iniciar o instalador: {e}"))?;
        // Exit immediately so the tray/background handler does not intercept WM_CLOSE
        // and lock `cloud-zap.exe` while Inno Setup overwrites the binary.
        std::thread::sleep(std::time::Duration::from_millis(350));
        std::process::exit(0);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cloud_zap_updater_is_detached_from_upstream_zapfast() {
        CONFIG.validate().unwrap();
        assert_eq!(CONFIG.current_version, env!("CARGO_PKG_VERSION"));
        assert_eq!(CONFIG.slug, "cloud-zap");
        assert_ne!(CONFIG.repository, "crmne/zapfast");
        assert_eq!(CONFIG.app_name, "Cloud Zap");
    }

    #[test]
    fn the_updater_starts_on_github() {
        assert!(updater().unwrap().source().is_github());
    }
}
