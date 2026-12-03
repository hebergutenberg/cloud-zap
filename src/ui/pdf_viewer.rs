//! In-app native PDF viewer modal overlay.

use crate::pdf::{PdfEvent, PdfReq, PdfWorker};
use crate::theme::Palette;
use egui::{Color32, ColorImage, CornerRadius, Key, Rect, Sense, Stroke, TextureHandle, TextureOptions, Vec2};
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;

const MAX_CACHED_PAGES: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PdfStatus {
    Loading,
    Ready,
    EngineMissing,
    DownloadingEngine,
    Failed(String),
}

pub enum PdfViewerAction {
    Close,
    OpenExternal(PathBuf),
    SaveAs(PathBuf),
}

pub struct PdfViewerState {
    pub path: PathBuf,
    pub title: String,
    pub generation: u64,
    pub page_sizes: Vec<(f32, f32)>,
    pub current_page: usize,
    pub zoom: f32,
    pub status: PdfStatus,
    worker: PdfWorker,
    /// Cached textures keyed by `(page_index, render_width_bucket)`.
    cache: HashMap<(usize, u32), TextureHandle>,
    cache_order: VecDeque<(usize, u32)>,
    pending_render: Option<(usize, u32)>,
}

/// Strips the leading hex cache-id prefix (e.g. `A5294BD7...-nome.pdf` -> `nome.pdf`).
fn clean_pdf_title(path: &std::path::Path) -> String {
    let raw = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("Documento.pdf");
    if let Some((prefix, rest)) = raw.split_once('-') {
        if prefix.len() >= 16
            && prefix.chars().all(|c| c.is_ascii_hexdigit())
            && !rest.trim().is_empty()
        {
            return rest.to_owned();
        }
    }
    raw.to_owned()
}

impl PdfViewerState {
    pub fn open(path: PathBuf, repaint: Arc<dyn Fn() + Send + Sync>) -> Self {
        let title = clean_pdf_title(&path);
        let worker = PdfWorker::start(repaint);
        let generation = 1;
        worker.send(PdfReq::Open {
            path: path.clone(),
            generation,
        });
        Self {
            path,
            title,
            generation,
            page_sizes: Vec::new(),
            current_page: 0,
            zoom: 1.0,
            status: PdfStatus::Loading,
            worker,
            cache: HashMap::new(),
            cache_order: VecDeque::new(),
            pending_render: None,
        }
    }

    pub fn open_new(&mut self, path: PathBuf) {
        self.title = clean_pdf_title(&path);
        self.path = path.clone();
        self.generation = self.generation.wrapping_add(1).max(1);
        self.page_sizes.clear();
        self.current_page = 0;
        self.zoom = 1.0;
        self.status = PdfStatus::Loading;
        self.cache.clear();
        self.cache_order.clear();
        self.pending_render = None;
        self.worker.send(PdfReq::Open {
            path,
            generation: self.generation,
        });
    }

    pub fn close(&mut self) {
        self.worker.send(PdfReq::Close);
    }

    fn poll(&mut self, ctx: &egui::Context) {
        while let Some(ev) = self.worker.try_recv() {
            match ev {
                PdfEvent::Opened {
                    generation,
                    page_sizes,
                } if generation == self.generation => {
                    self.page_sizes = page_sizes;
                    self.current_page = 0;
                    self.status = PdfStatus::Ready;
                    self.pending_render = None;
                }
                PdfEvent::PageRendered {
                    generation,
                    page,
                    image,
                } if generation == self.generation => {
                    let key = (page, image.width);
                    let color_image = ColorImage::from_rgba_unmultiplied(
                        [image.width as usize, image.height as usize],
                        &image.rgba,
                    );
                    let tex = ctx.load_texture(
                        format!("pdf-{}-{}-{}", self.generation, page, image.width),
                        color_image,
                        TextureOptions::LINEAR,
                    );
                    self.insert_cache(key, tex);
                    if self.pending_render == Some(key) {
                        self.pending_render = None;
                    }
                }
                PdfEvent::EngineMissing { generation } if generation == self.generation => {
                    self.status = PdfStatus::EngineMissing;
                }
                PdfEvent::Failed { generation, reason } if generation == self.generation => {
                    self.status = PdfStatus::Failed(reason);
                }
                PdfEvent::EngineInstalled { generation } if generation == self.generation => {
                    self.worker.send(PdfReq::Rebind);
                    self.status = PdfStatus::Loading;
                    self.worker.send(PdfReq::Open {
                        path: self.path.clone(),
                        generation: self.generation,
                    });
                }
                PdfEvent::EngineInstallFailed { generation, reason }
                    if generation == self.generation =>
                {
                    self.status = PdfStatus::Failed(format!(
                        "Falha ao baixar motor PDF: {reason}"
                    ));
                }
                _ => {}
            }
        }
    }

    fn insert_cache(&mut self, key: (usize, u32), tex: TextureHandle) {
        if self.cache.contains_key(&key) {
            self.cache.insert(key, tex);
            return;
        }
        while self.cache_order.len() >= MAX_CACHED_PAGES {
            if let Some(old) = self.cache_order.pop_front() {
                self.cache.remove(&old);
            }
        }
        self.cache_order.push_back(key);
        self.cache.insert(key, tex);
    }
}

pub fn show(
    ctx: &egui::Context,
    state: &mut PdfViewerState,
    theme: &Palette,
    blur_media: bool,
    repaint: Arc<dyn Fn() + Send + Sync>,
) -> Option<PdfViewerAction> {
    state.poll(ctx);

    let mut action: Option<PdfViewerAction> = None;

    // Keyboard shortcuts
    let page_count = state.page_sizes.len();
    ctx.input(|i| {
        if i.key_pressed(Key::Escape) {
            action = Some(PdfViewerAction::Close);
        } else if page_count > 0 {
            if (i.key_pressed(Key::ArrowRight) || i.key_pressed(Key::PageDown))
                && state.current_page + 1 < page_count
            {
                state.current_page += 1;
            }
            if (i.key_pressed(Key::ArrowLeft) || i.key_pressed(Key::PageUp))
                && state.current_page > 0
            {
                state.current_page -= 1;
            }
        }
    });

    let screen = ctx.content_rect();
    egui::Area::new(egui::Id::new("cloud_zap_pdf_viewer_overlay"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (bg_rect, bg_resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter()
                .rect_filled(bg_rect, 0.0, Color32::from_black_alpha(190));

            let panel_size = Vec2::new(
                (screen.width() - 64.0).clamp(480.0, 1120.0),
                (screen.height() - 56.0).clamp(420.0, 920.0),
            );
            let panel_rect = Rect::from_center_size(screen.center(), panel_size);

            if bg_resp.clicked() {
                if let Some(pos) = bg_resp.interact_pointer_pos() {
                    if !panel_rect.contains(pos) {
                        action = Some(PdfViewerAction::Close);
                    }
                }
            }

            ui.painter().rect_filled(panel_rect, CornerRadius::same(14), theme.window);
            ui.painter().rect_stroke(
                panel_rect,
                CornerRadius::same(14),
                Stroke::new(1.0, theme.outline),
                egui::StrokeKind::Inside,
            );

            let inner = panel_rect.shrink(14.0);
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));

            // Top toolbar
            child.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("PDF")
                        .strong()
                        .size(12.0)
                        .color(theme.accent),
                );
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(&state.title)
                        .strong()
                        .size(14.0)
                        .color(theme.text),
                );
                if page_count > 0 {
                    ui.label(
                        egui::RichText::new(format!(
                            "• Página {} de {}",
                            state.current_page + 1,
                            page_count
                        ))
                        .size(12.0)
                        .color(theme.secondary),
                    );
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Fechar").clicked() {
                        action = Some(PdfViewerAction::Close);
                    }
                    if ui.button("Salvar como").clicked() {
                        action = Some(PdfViewerAction::SaveAs(state.path.clone()));
                    }
                    if ui.button("Abrir com outro app").clicked() {
                        action = Some(PdfViewerAction::OpenExternal(state.path.clone()));
                    }

                    ui.separator();
                    if ui.button("+").clicked() {
                        state.zoom = (state.zoom + 0.25).min(3.0);
                    }
                    ui.label(
                        egui::RichText::new(format!("{}%", (state.zoom * 100.0).round() as u32))
                            .size(12.0)
                            .color(theme.secondary),
                    );
                    if ui.button("−").clicked() {
                        state.zoom = (state.zoom - 0.25).max(0.5);
                    }

                    if page_count > 1 {
                        ui.separator();
                        if ui
                            .add_enabled(state.current_page + 1 < page_count, egui::Button::new("Próxima ▶"))
                            .clicked()
                        {
                            state.current_page += 1;
                        }
                        if ui
                            .add_enabled(state.current_page > 0, egui::Button::new("◀ Anterior"))
                            .clicked()
                        {
                            state.current_page -= 1;
                        }
                    }
                });
            });

            child.add_space(8.0);
            child.separator();
            child.add_space(8.0);

            // Body
            match &state.status {
                PdfStatus::Loading => {
                    child.centered_and_justified(|ui| {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label("Abrindo PDF…");
                        });
                    });
                }
                PdfStatus::DownloadingEngine => {
                    child.centered_and_justified(|ui| {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label("Baixando motor PDF (PDFium ~6 MB)…");
                        });
                    });
                }
                PdfStatus::EngineMissing => {
                    child.vertical_centered(|ui| {
                        ui.add_space(64.0);
                        ui.label(
                            egui::RichText::new("Motor PDF nativo ainda não instalado")
                                .strong()
                                .size(16.0)
                                .color(theme.text),
                        );
                        ui.add_space(8.0);
                        ui.label(
                            egui::RichText::new(
                                "O Cloud Zap pode baixar o motor PDFium (~6 MB) uma única vez para visualizar PDFs direto no app.",
                            )
                            .color(theme.secondary),
                        );
                        ui.add_space(16.0);
                        if ui.button("Baixar motor PDF (~6 MB)").clicked() {
                            state.status = PdfStatus::DownloadingEngine;
                            state.worker.download_engine(state.generation, repaint);
                        }
                        ui.add_space(8.0);
                        if ui.button("Abrir com outro app").clicked() {
                            action = Some(PdfViewerAction::OpenExternal(state.path.clone()));
                        }
                    });
                }
                PdfStatus::Failed(reason) => {
                    let msg = reason.clone();
                    child.vertical_centered(|ui| {
                        ui.add_space(64.0);
                        ui.label(
                            egui::RichText::new("Não foi possível exibir o PDF")
                                .strong()
                                .size(15.0)
                                .color(theme.danger),
                        );
                        ui.add_space(6.0);
                        ui.label(egui::RichText::new(msg).color(theme.secondary));
                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            if ui.button("Tentar novamente").clicked() {
                                state.worker.send(PdfReq::Rebind);
                                state.status = PdfStatus::Loading;
                                state.worker.send(PdfReq::Open {
                                    path: state.path.clone(),
                                    generation: state.generation,
                                });
                            }
                            if ui.button("Abrir com outro app").clicked() {
                                action = Some(PdfViewerAction::OpenExternal(state.path.clone()));
                            }
                        });
                    });
                }
                PdfStatus::Ready => {
                    let avail = child.available_size();
                    let target_w = ((avail.x - 32.0).max(240.0) * state.zoom * ctx.pixels_per_point())
                        .round()
                        .clamp(240.0, 3200.0) as u32;
                    // Bucket to 64px to avoid re-rendering on tiny resize jitter.
                    let bucket_w = ((target_w + 31) / 64) * 64;
                    let key = (state.current_page, bucket_w);

                    if !state.cache.contains_key(&key) && state.pending_render != Some(key) {
                        state.pending_render = Some(key);
                        state.worker.send(PdfReq::Render {
                            page: state.current_page,
                            width: bucket_w,
                            generation: state.generation,
                        });
                    }

                    egui::ScrollArea::both()
                        .auto_shrink([false, false])
                        .show(&mut child, |ui| {
                            ui.vertical_centered(|ui| {
                                if let Some(tex) = state.cache.get(&key) {
                                    let display_w = (avail.x - 32.0).max(240.0) * state.zoom;
                                    let tex_size = tex.size_vec2();
                                    let aspect = if tex_size.x > 0.0 {
                                        tex_size.y / tex_size.x
                                    } else {
                                        1.414
                                    };
                                    let size = Vec2::new(display_w, display_w * aspect);
                                    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
                                    if blur_media && !resp.hovered() {
                                        ui.painter().rect_filled(
                                            rect,
                                            CornerRadius::same(8),
                                            theme.panel,
                                        );
                                        ui.painter().text(
                                            rect.center(),
                                            egui::Align2::CENTER_CENTER,
                                            "Modo Privacidade ativo — passe o mouse para ver o PDF",
                                            egui::FontId::proportional(14.0),
                                            theme.secondary,
                                        );
                                    } else {
                                        ui.painter().image(
                                            tex.id(),
                                            rect,
                                            Rect::from_min_max(
                                                egui::pos2(0.0, 0.0),
                                                egui::pos2(1.0, 1.0),
                                            ),
                                            Color32::WHITE,
                                        );
                                    }
                                } else {
                                    ui.add_space(48.0);
                                    ui.spinner();
                                    ui.label("Renderizando página…");
                                }
                            });
                        });
                }
            }
        });

    action
}
