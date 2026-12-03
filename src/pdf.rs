//! In-app native PDF rendering via `pdfium-render`.
//!
//! Pdfium is not thread-safe, so a dedicated worker thread owns the library and
//! the currently open document. The UI sends `PdfReq` commands and polls
//! `PdfEvent` responses on each frame. The shared library (`pdfium.dll` on
//! Windows) is bound at runtime from next to the executable, from
//! `<state_dir>/pdfium/`, or from the system library path.

use crate::paths::AppDirs;
use pdfium_render::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

/// Rendered RGBA image for one PDF page.
#[derive(Debug, Clone)]
pub struct RenderedPdfPage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Requests sent from the UI to the PDF worker thread.
#[derive(Debug, Clone)]
pub enum PdfReq {
    /// Load a PDF document. `generation` tags responses so stale renders are dropped.
    Open { path: PathBuf, generation: u64 },
    /// Render a 0-based page at the requested pixel width.
    Render {
        page: usize,
        width: u32,
        generation: u64,
    },
    /// Close the currently open document.
    Close,
    /// Rebind the pdfium shared library (e.g. after downloading it).
    Rebind,
}

/// Events emitted by the PDF worker back to the UI.
#[derive(Debug, Clone)]
pub enum PdfEvent {
    Opened {
        generation: u64,
        page_sizes: Vec<(f32, f32)>,
    },
    PageRendered {
        generation: u64,
        page: usize,
        image: RenderedPdfPage,
    },
    EngineMissing {
        generation: u64,
    },
    Failed {
        generation: u64,
        reason: String,
    },
    EngineInstalled {
        generation: u64,
    },
    EngineInstallFailed {
        generation: u64,
        reason: String,
    },
}

/// Handle to the background PDF rendering thread.
pub struct PdfWorker {
    tx: mpsc::Sender<PdfReq>,
    rx: mpsc::Receiver<PdfEvent>,
    event_tx: mpsc::Sender<PdfEvent>,
}

/// Directory where the on-demand downloaded pdfium library is stored.
pub fn engine_dir() -> PathBuf {
    AppDirs::discover().state.join("pdfium")
}

fn platform_library_name() -> &'static str {
    if cfg!(windows) {
        "pdfium.dll"
    } else if cfg!(target_os = "macos") {
        "libpdfium.dylib"
    } else {
        "libpdfium.so"
    }
}

/// Release asset name at `bblanchon/pdfium-binaries` for the current platform.
pub fn engine_asset() -> Option<&'static str> {
    Some(match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => "pdfium-win-x64.tgz",
        ("windows", "aarch64") => "pdfium-win-arm64.tgz",
        ("macos", "aarch64") => "pdfium-mac-arm64.tgz",
        ("macos", "x86_64") => "pdfium-mac-x64.tgz",
        ("linux", "x86_64") => "pdfium-linux-x64.tgz",
        ("linux", "aarch64") => "pdfium-linux-arm64.tgz",
        _ => return None,
    })
}

/// Downloads and unpacks the pdfium shared library into `engine_dir()`.
/// Serialized with a global lock and written atomically via a temp file + rename
/// so Windows Defender or concurrent opens never trigger `os error 32`.
pub fn install_engine() -> Result<(), String> {
    static INSTALL_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = INSTALL_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    let wanted = platform_library_name();
    let dir = engine_dir();
    let out = dir.join(wanted);
    if out.metadata().is_ok_and(|m| m.len() > 100_000) {
        return Ok(());
    }

    let asset = engine_asset().ok_or_else(|| "plataforma não suportada".to_string())?;
    let url = format!(
        "https://github.com/bblanchon/pdfium-binaries/releases/latest/download/{asset}"
    );
    let mut res = ureq::get(&url)
        .header("User-Agent", "CloudZap")
        .call()
        .map_err(|e| e.to_string())?;
    let bytes = res.body_mut().read_to_vec().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let gz = flate2::read::GzDecoder::new(std::io::Cursor::new(bytes));
    let mut archive = tar::Archive::new(gz);
    let tmp = dir.join(format!("{wanted}.tmp.{}", std::process::id()));
    let mut found = false;
    for entry in archive.entries().map_err(|e| e.to_string())? {
        let mut entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path().map_err(|e| e.to_string())?.into_owned();
        if path.file_name().and_then(|n| n.to_str()) == Some(wanted) {
            {
                let mut file = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
                std::io::copy(&mut entry, &mut file).map_err(|e| e.to_string())?;
                let _ = file.sync_all();
            }
            found = true;
            break;
        }
    }
    if !found {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("{wanted} não encontrado no pacote"));
    }

    // Retry atomic rename a few times in case Windows Defender briefly scans the freshly extracted DLL.
    let mut last_err = None;
    for _ in 0..6 {
        match std::fs::rename(&tmp, &out) {
            Ok(()) => return Ok(()),
            Err(e) => {
                if out.metadata().is_ok_and(|m| m.len() > 100_000) {
                    let _ = std::fs::remove_file(&tmp);
                    return Ok(());
                }
                last_err = Some(e);
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
        }
    }
    let _ = std::fs::remove_file(&tmp);
    Err(last_err
        .map(|e| e.to_string())
        .unwrap_or_else(|| "falha ao instalar motor PDF".to_owned()))
}

static PDFIUM_INSTANCE: std::sync::OnceLock<&'static Pdfium> = std::sync::OnceLock::new();

fn bind() -> Option<&'static Pdfium> {
    if let Some(existing) = PDFIUM_INSTANCE.get() {
        return Some(*existing);
    }
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.to_path_buf());
        }
    }
    candidates.push(engine_dir());
    for dir in candidates {
        let name = Pdfium::pdfium_platform_library_name_at_path(&dir);
        match Pdfium::bind_to_library(&name) {
            Ok(bindings) => {
                let lib: &'static Pdfium = Box::leak(Box::new(Pdfium::new(bindings)));
                let _ = PDFIUM_INSTANCE.set(lib);
                return Some(*PDFIUM_INSTANCE.get().unwrap_or(&lib));
            }
            Err(PdfiumError::PdfiumLibraryBindingsAlreadyInitialized) => {
                if let Some(existing) = PDFIUM_INSTANCE.get() {
                    return Some(*existing);
                }
            }
            Err(err) => log::warn!("PDFium bind failed at {}: {err}", name.display()),
        }
    }
    match Pdfium::bind_to_system_library() {
        Ok(bindings) => {
            let lib: &'static Pdfium = Box::leak(Box::new(Pdfium::new(bindings)));
            let _ = PDFIUM_INSTANCE.set(lib);
            Some(*PDFIUM_INSTANCE.get().unwrap_or(&lib))
        }
        Err(_) => PDFIUM_INSTANCE.get().copied(),
    }
}

impl PdfWorker {
    pub fn start(repaint: std::sync::Arc<dyn Fn() + Send + Sync>) -> Self {
        let (tx, rx) = mpsc::channel::<PdfReq>();
        let (event_tx, event_rx) = mpsc::channel::<PdfEvent>();
        let worker_tx = event_tx.clone();
        std::thread::Builder::new()
            .name("cloud-zap-pdf".into())
            .spawn(move || worker_loop(rx, worker_tx, repaint))
            .expect("pdf worker thread");
        Self {
            tx,
            rx: event_rx,
            event_tx,
        }
    }

    pub fn send(&self, req: PdfReq) {
        let _ = self.tx.send(req);
    }

    pub fn try_recv(&self) -> Option<PdfEvent> {
        self.rx.try_recv().ok()
    }

    /// Downloads the PDFium engine on a background thread and emits
    /// `PdfEvent::EngineInstalled` or `PdfEvent::EngineInstallFailed`.
    pub fn download_engine(
        &self,
        generation: u64,
        repaint: std::sync::Arc<dyn Fn() + Send + Sync>,
    ) {
        let tx = self.event_tx.clone();
        std::thread::Builder::new()
            .name("cloud-zap-pdf-dl".into())
            .spawn(move || {
                match install_engine() {
                    Ok(()) => {
                        let _ = tx.send(PdfEvent::EngineInstalled { generation });
                    }
                    Err(reason) => {
                        let _ = tx.send(PdfEvent::EngineInstallFailed { generation, reason });
                    }
                }
                repaint();
            })
            .ok();
    }
}

fn worker_loop(
    rx: mpsc::Receiver<PdfReq>,
    tx: mpsc::Sender<PdfEvent>,
    repaint: std::sync::Arc<dyn Fn() + Send + Sync>,
) {
    let mut pdfium: Option<&'static Pdfium> = None;
    let mut doc: Option<PdfDocument<'static>> = None;
    let mut current_gen = 0u64;

    while let Ok(req) = rx.recv() {
        match req {
            PdfReq::Rebind => {
                doc = None;
                pdfium = None;
            }
            PdfReq::Close => {
                doc = None;
            }
            PdfReq::Open { path, generation } => {
                current_gen = generation;
                doc = None;
                if pdfium.is_none() {
                    pdfium = bind();
                }
                let Some(lib) = pdfium else {
                    let _ = tx.send(PdfEvent::EngineMissing { generation });
                    repaint();
                    continue;
                };
                match lib.load_pdf_from_file(&path, None) {
                    Ok(loaded) => {
                        let page_sizes: Vec<(f32, f32)> = loaded
                            .pages()
                            .iter()
                            .map(|p| (p.width().value, p.height().value))
                            .collect();
                        doc = Some(loaded);
                        let _ = tx.send(PdfEvent::Opened {
                            generation,
                            page_sizes,
                        });
                    }
                    Err(e) => {
                        let _ = tx.send(PdfEvent::Failed {
                            generation,
                            reason: e.to_string(),
                        });
                    }
                }
                repaint();
            }
            PdfReq::Render {
                page,
                width,
                generation,
            } => {
                if generation != current_gen {
                    continue;
                }
                let Some(open) = doc.as_ref() else { continue };
                if let Some(image) = render_page(open, page, width) {
                    let _ = tx.send(PdfEvent::PageRendered {
                        generation,
                        page,
                        image,
                    });
                    repaint();
                }
            }
        }
    }
}

fn render_page(doc: &PdfDocument<'_>, index: usize, width: u32) -> Option<RenderedPdfPage> {
    let page = doc.pages().get(PdfPageIndex::from(index as u16)).ok()?;
    let config = PdfRenderConfig::new()
        .set_target_width(width.clamp(64, 4096) as i32)
        .render_form_data(true)
        .render_annotations(true);
    let bitmap = page.render_with_config(&config).ok()?;
    let rgba = bitmap.as_image().ok()?.to_rgba8();
    Some(RenderedPdfPage {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    })
}

/// Whether a document message is a PDF that the in-app viewer can open.
pub fn is_pdf(mimetype: &str, name: &str) -> bool {
    mimetype.starts_with("application/pdf")
        || Path::new(name)
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_pdf_by_mime_or_extension() {
        assert!(is_pdf("application/pdf", "file.bin"));
        assert!(is_pdf("application/pdf; charset=binary", ""));
        assert!(is_pdf("application/octet-stream", "Contrato.PDF"));
        assert!(is_pdf("", "boleto.pdf"));
        assert!(!is_pdf("image/png", "photo.png"));
        assert!(!is_pdf("text/plain", "notes.txt"));
    }

    #[test]
    fn resolves_engine_asset_and_dir() {
        assert!(engine_asset().is_some());
        assert!(engine_dir().ends_with("pdfium"));
    }

    #[cfg(windows)]
    #[test]
    fn binds_bundled_pdfium_dll_if_present() {
        let dir = Path::new("vendor/pdfium");
        if dir.join("pdfium.dll").is_file() {
            let lib_name = Pdfium::pdfium_platform_library_name_at_path(dir);
            let res = Pdfium::bind_to_library(&lib_name);
            assert!(
                res.is_ok(),
                "Pdfium::bind_to_library({}) failed: {:?}",
                lib_name.display(),
                res.err()
            );
        }
    }
}
