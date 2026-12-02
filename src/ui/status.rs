//! WhatsApp-original 2-pane Status / Stories experience:
//! - Left column: "Meu Status" + "RECENTES" + "VISUALIZADOS" with real contact
//!   profile avatars (`widgets::avatar`) and segmented status rings.
//! - Right canvas: 9:16 vertical Story frame with segmented progress bars,
//!   real photo/video rendering (instant embedded JPEG thumbnail + automatic
//!   HD media download from WhatsApp CDN), clickable URLs, quick emoji
//!   reactions (`❤️ 😂 😮 😢 🙏 👏`), and "Responder ao status..." bar.

use crate::app::App;
use crate::archive::StatusItem;
use crate::backend::Command;
use crate::model::{Action, Content};
use egui::{
    Align2, Color32, ColorImage, CornerRadius, Key, Margin, Rect, Sense, Stroke, TextureHandle,
    TextureOptions, Vec2,
};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const PHOTO_STORY_DURATION_SECS: f32 = 5.5;
const DOWNLOAD_RETRY_COOLDOWN: Duration = Duration::from_secs(8);

/// UI state for the WhatsApp-style Status / Stories page.
pub struct StatusUiState {
    /// Currently selected contact and story index: `(sender_jid, item_index)`.
    pub viewing: Option<(String, usize)>,
    /// Whether the "+ Publicar Status" composer drawer is open.
    pub composing: bool,
    /// Draft text / caption for publishing a new Status.
    pub draft_text: String,
    /// Selected photo/video files to publish to Status (`status@broadcast`).
    pub draft_media: Vec<PathBuf>,
    /// Reply text typed in the bottom "Digite uma resposta..." bar.
    pub reply_text: String,
    /// Automatically play videos and advance stories (photos after 5.5s, videos on end).
    pub autoplay_videos: bool,
    /// Whether the currently open photo/text story timer is paused.
    pub story_paused: bool,
    /// Elapsed time accumulated for the currently open photo/text story.
    story_elapsed: f32,
    /// Timestamp of the last frame tick for the photo/text story timer.
    story_last_tick: Option<Instant>,
    /// Status ID that the photo/text timer is currently tracking.
    story_timer_id: Option<String>,
    /// Last Status ID that was auto-started so pausing manually doesn't re-trigger autoplay.
    last_autoplayed_id: Option<String>,
    /// Status ID whose video was actively playing (used to detect `self.session = None` on end).
    video_was_playing_id: Option<String>,
    /// Last Status ID that auto-advanced on video end.
    auto_advanced_id: Option<String>,
    /// Decoded GPU textures for Status photos/thumbnails keyed by `(status_id, is_hd)`.
    textures: HashMap<(String, bool), TextureHandle>,
    /// Low-res blurred ambient background textures keyed by `status_id`.
    blur_textures: HashMap<String, TextureHandle>,
    /// Status IDs for which we requested an HD CDN download, with timestamp for automatic retry
    /// if the client was still connecting or a transient CDN error occurred.
    download_requested: HashMap<String, Instant>,
}

impl Default for StatusUiState {
    fn default() -> Self {
        Self {
            viewing: None,
            composing: false,
            draft_text: String::new(),
            draft_media: Vec::new(),
            reply_text: String::new(),
            autoplay_videos: true,
            story_paused: false,
            story_elapsed: 0.0,
            story_last_tick: None,
            story_timer_id: None,
            last_autoplayed_id: None,
            video_was_playing_id: None,
            auto_advanced_id: None,
            textures: HashMap::new(),
            blur_textures: HashMap::new(),
            download_requested: HashMap::new(),
        }
    }
}

fn format_status_time(ts: i64) -> String {
    use whatsapp_rust::chrono::{Local, TimeZone};
    let Some(dt) = Local.timestamp_opt(ts, 0).single() else {
        return String::new();
    };
    let now = Local::now();
    let time_str = dt.format("%H:%M").to_string();
    if dt.date_naive() == now.date_naive() {
        format!("Hoje às {time_str}")
    } else {
        format!("Ontem às {time_str}")
    }
}

/// Computes `(draw_rect, uv_rect)` for rendering a texture of `tex_size` inside `target`:
/// - `fill = true` (`Cover`): fills 100% of `target` edge-to-edge with centered UV crop (zero black bars).
/// - `fill = false` (`Contain`): fits the whole image inside `target` preserving aspect ratio.
fn media_layout(target: Rect, tex_size: Vec2, fill: bool) -> (Rect, Rect) {
    let full_uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    if tex_size.x <= 0.0 || tex_size.y <= 0.0 || target.width() <= 0.0 || target.height() <= 0.0 {
        return (target, full_uv);
    }
    let tex_aspect = tex_size.x / tex_size.y;
    let box_aspect = target.width() / target.height();
    if fill {
        if tex_aspect > box_aspect {
            // Texture is wider than box -> crop left/right equally in UV
            let visible_u = (box_aspect / tex_aspect).clamp(0.1, 1.0);
            let pad = (1.0 - visible_u) * 0.5;
            (
                target,
                Rect::from_min_max(egui::pos2(pad, 0.0), egui::pos2(1.0 - pad, 1.0)),
            )
        } else {
            // Texture is taller than box -> crop top/bottom equally in UV
            let visible_v = (tex_aspect / box_aspect).clamp(0.1, 1.0);
            let pad = (1.0 - visible_v) * 0.5;
            (
                target,
                Rect::from_min_max(egui::pos2(0.0, pad), egui::pos2(1.0, 1.0 - pad)),
            )
        }
    } else {
        let (draw_w, draw_h) = if box_aspect > tex_aspect {
            (target.height() * tex_aspect, target.height())
        } else {
            (target.width(), target.width() / tex_aspect)
        };
        (
            Rect::from_center_size(target.center(), Vec2::new(draw_w, draw_h)),
            full_uv,
        )
    }
}

fn is_download_in_flight(app: &App, id: &str) -> bool {
    app.status_ui
        .download_requested
        .get(id)
        .is_some_and(|at| at.elapsed() < DOWNLOAD_RETRY_COOLDOWN)
}

fn prefetch_status_media(app: &mut App, item: &StatusItem) {
    let has_file = item.media_path.as_ref().is_some_and(|p| p.is_file());
    if !has_file && !item.raw.is_empty() && !is_download_in_flight(app, &item.id) {
        app.status_ui
            .download_requested
            .insert(item.id.clone(), Instant::now());
        app.backend
            .send(Command::DownloadStatusMedia(item.id.clone()));
    }
}

fn status_caption_or_text(content: &Content) -> (bool, bool, String) {
    match content {
        Content::Text { text, .. } => (false, false, text.clone()),
        Content::Image { caption, .. } => (
            true,
            false,
            caption.clone().unwrap_or_default(),
        ),
        Content::Video { caption, .. } => (
            false,
            true,
            caption.clone().unwrap_or_default(),
        ),
        _ => (false, false, String::new()),
    }
}

fn status_list_subtitle(content: &Content) -> String {
    match content {
        Content::Text { text, .. } => text.chars().take(42).collect(),
        Content::Image { caption, .. } => caption
            .as_deref()
            .filter(|c| !c.is_empty())
            .map(|c| format!("📷 {}", c.chars().take(36).collect::<String>()))
            .unwrap_or_else(|| "📷 Foto".to_owned()),
        Content::Video { caption, .. } => caption
            .as_deref()
            .filter(|c| !c.is_empty())
            .map(|c| format!("🎬 {}", c.chars().take(36).collect::<String>()))
            .unwrap_or_else(|| "🎬 Vídeo".to_owned()),
        _ => "Atualização de Status".to_owned(),
    }
}

fn extract_first_url(text: &str) -> Option<String> {
    for word in text.split_whitespace() {
        let trimmed = word.trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']' | ',' | ';'));
        if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
            return Some(trimmed.to_owned());
        }
    }
    None
}

fn decode_texture(
    ctx: &egui::Context,
    key: &(String, bool),
    bytes: &[u8],
) -> Option<TextureHandle> {
    let img = image::load_from_memory(bytes).ok()?;
    let rgba = img.to_rgba8();
    let (w, h) = (rgba.width() as usize, rgba.height() as usize);
    let color_img = ColorImage::from_rgba_unmultiplied([w, h], &rgba.into_raw());
    Some(ctx.load_texture(
        format!("status-media-{}-{}", key.0, key.1),
        color_img,
        TextureOptions::LINEAR,
    ))
}

fn resolve_blur_texture(
    app: &mut App,
    ctx: &egui::Context,
    item: &StatusItem,
) -> Option<TextureHandle> {
    if let Some(tex) = app.status_ui.blur_textures.get(&item.id) {
        return Some(tex.clone());
    }
    let bytes_owned;
    let bytes: &[u8] = if let Some(thumb) = &item.thumbnail {
        thumb.as_slice()
    } else if let Some(path) = &item.media_path {
        bytes_owned = std::fs::read(path).ok()?;
        bytes_owned.as_slice()
    } else {
        return None;
    };
    let img = image::load_from_memory(bytes).ok()?;
    let tiny = img.resize_exact(24, 24, image::imageops::FilterType::Triangle);
    let rgba = tiny.to_rgba8();
    let color_img = ColorImage::from_rgba_unmultiplied([24, 24], &rgba.into_raw());
    let tex = ctx.load_texture(
        format!("status-blur-{}", item.id),
        color_img,
        TextureOptions::LINEAR,
    );
    app.status_ui.blur_textures.insert(item.id.clone(), tex.clone());
    Some(tex)
}

fn resolve_story_texture(
    app: &mut App,
    ctx: &egui::Context,
    item: &StatusItem,
) -> Option<TextureHandle> {
    // 1. Try full HD downloaded file first
    if let Some(path) = item.media_path.as_ref().filter(|p| p.is_file()) {
        let hd_key = (item.id.clone(), true);
        if !app.status_ui.textures.contains_key(&hd_key) {
            if let Ok(bytes) = std::fs::read(path) {
                if let Some(tex) = decode_texture(ctx, &hd_key, &bytes) {
                    app.status_ui.textures.insert(hd_key.clone(), tex);
                }
            }
        }
        if let Some(tex) = app.status_ui.textures.get(&hd_key) {
            return Some(tex.clone());
        }
    } else if !item.raw.is_empty() && !is_download_in_flight(app, &item.id) {
        // Trigger automatic background download (with retry after cooldown if client was connecting)
        app.status_ui
            .download_requested
            .insert(item.id.clone(), Instant::now());
        app.backend
            .send(Command::DownloadStatusMedia(item.id.clone()));
    }

    // 2. Fallback to instant embedded JPEG thumbnail while HD downloads
    if let Some(thumb) = &item.thumbnail {
        let thumb_key = (item.id.clone(), false);
        if !app.status_ui.textures.contains_key(&thumb_key) {
            if let Some(tex) = decode_texture(ctx, &thumb_key, thumb) {
                app.status_ui.textures.insert(thumb_key.clone(), tex);
            }
        }
        return app.status_ui.textures.get(&thumb_key).cloned();
    }
    None
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;

    // Group statuses by sender_jid (oldest-to-newest inside each author so stories play in chronological order!)
    let mut by_author: BTreeMap<String, Vec<StatusItem>> = BTreeMap::new();
    for item in &app.statuses {
        by_author
            .entry(item.sender_jid.clone())
            .or_default()
            .push(item.clone());
    }
    for list in by_author.values_mut() {
        list.sort_by_key(|s| s.timestamp);
    }

    // Sort authors by their newest status timestamp descending
    let mut recent_authors: Vec<(String, Vec<StatusItem>)> = Vec::new();
    let mut viewed_authors: Vec<(String, Vec<StatusItem>)> = Vec::new();
    for (jid, items) in &by_author {
        if items.iter().any(|s| !s.seen) {
            recent_authors.push((jid.clone(), items.clone()));
        } else {
            viewed_authors.push((jid.clone(), items.clone()));
        }
    }
    recent_authors.sort_by_key(|(_, list)| std::cmp::Reverse(list.last().map(|s| s.timestamp).unwrap_or(0)));
    viewed_authors.sort_by_key(|(_, list)| std::cmp::Reverse(list.last().map(|s| s.timestamp).unwrap_or(0)));

    // Ordered list of all authors (RECENTES first, then VISUALIZADOS) for seamless cross-contact navigation
    let mut ordered_authors: Vec<String> = Vec::with_capacity(recent_authors.len() + viewed_authors.len());
    for (jid, _) in &recent_authors {
        ordered_authors.push(jid.clone());
    }
    for (jid, _) in &viewed_authors {
        ordered_authors.push(jid.clone());
    }

    // Continuous background pre-fetch across ALL contacts in RECENTES (videos first, then photos).
    // Keeps up to 6 concurrent downloads in flight until all recent videos & photos are cached locally.
    let mut pending_videos = 0usize;
    let mut in_flight = 0usize;
    for (_, list) in &recent_authors {
        for item in list {
            let is_media = matches!(
                item.content,
                Content::Video { .. } | Content::Image { .. }
            );
            if is_media && item.media_path.is_none() && !item.raw.is_empty() {
                if matches!(item.content, Content::Video { .. }) {
                    pending_videos += 1;
                }
                if is_download_in_flight(app, &item.id) {
                    in_flight += 1;
                }
            }
        }
    }
    const MAX_CONCURRENT_PREFETCH: usize = 6;
    if in_flight < MAX_CONCURRENT_PREFETCH {
        // Pass 1: prioritize all uncached videos across all recent contacts
        'videos: for (_, list) in &recent_authors {
            for item in list {
                if in_flight >= MAX_CONCURRENT_PREFETCH {
                    break 'videos;
                }
                if matches!(item.content, Content::Video { .. })
                    && item.media_path.is_none()
                    && !item.raw.is_empty()
                    && !is_download_in_flight(app, &item.id)
                {
                    prefetch_status_media(app, item);
                    in_flight += 1;
                }
            }
        }
        // Pass 2: fill remaining slots with uncached photos
        'photos: for (_, list) in &recent_authors {
            for item in list {
                if in_flight >= MAX_CONCURRENT_PREFETCH {
                    break 'photos;
                }
                if matches!(item.content, Content::Image { .. })
                    && item.media_path.is_none()
                    && !item.raw.is_empty()
                    && !is_download_in_flight(app, &item.id)
                {
                    prefetch_status_media(app, item);
                    in_flight += 1;
                }
            }
        }
    }

    let avail = ui.available_rect_before_wrap();
    let top_inset = 34.0;
    let body_rect = Rect::from_min_max(
        egui::pos2(avail.left(), avail.top() + top_inset),
        avail.max,
    );

    let left_w = 320.0_f32.min((body_rect.width() * 0.36).max(260.0));
    let left_rect = Rect::from_min_size(body_rect.min, Vec2::new(left_w, body_rect.height()));
    let right_rect = Rect::from_min_max(
        egui::pos2(left_rect.right() + 1.0, body_rect.top()),
        body_rect.max,
    );

    // Divider line between left Status list and right Story viewer
    ui.painter().rect_filled(
        Rect::from_min_size(
            egui::pos2(left_rect.right(), body_rect.top()),
            Vec2::new(1.0, body_rect.height()),
        ),
        0.0,
        palette.outline,
    );

    // ================= LEFT PANE: WHATSAPP STATUS LIST =================
    let mut left_ui = ui.new_child(egui::UiBuilder::new().max_rect(left_rect));
    left_ui.set_clip_rect(left_rect);
    egui::Frame::NONE
        .fill(palette.panel)
        .inner_margin(Margin::symmetric(14, 12))
        .show(&mut left_ui, |ui| {
            ui.set_width(left_w - 28.0);
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Status")
                        .strong()
                        .size(20.0)
                        .color(palette.text),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .button("🔄")
                        .on_hover_text("Sincronizar Status")
                        .clicked()
                    {
                        app.backend.send(Command::LoadStatuses);
                        app.toast("Atualizando Status...");
                    }
                    if ui
                        .button("+ Publicar")
                        .on_hover_text("Publicar Foto, Vídeo ou Texto nos seus Status")
                        .clicked()
                    {
                        app.status_ui.composing = !app.status_ui.composing;
                    }
                });
            });

            let ghost = !app.active_account_read_receipts();
            ui.label(
                egui::RichText::new(if ghost {
                    "👻 Modo Fantasma ativo (visualização oculta)"
                } else {
                    "✔ Recibos de leitura ativos"
                })
                .size(11.5)
                .color(palette.secondary),
            );
            if pending_videos > 0 {
                ui.label(
                    egui::RichText::new(format!(
                        "⬇ Pré-carregando vídeos em 2º plano ({pending_videos} restante(s))..."
                    ))
                    .size(11.0)
                    .color(palette.accent),
                );
            } else if !recent_authors.is_empty() {
                ui.label(
                    egui::RichText::new("⚡ Vídeos dos Status prontos no cache")
                        .size(11.0)
                        .color(palette.secondary),
                );
            }

            // "+ Publicar Status" drawer
            if app.status_ui.composing {
                ui.add_space(8.0);
                egui::Frame::NONE
                    .fill(palette.surface)
                    .corner_radius(CornerRadius::same(10))
                    .stroke(Stroke::new(1.0, palette.outline))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("Novo Status (24h)")
                                    .strong()
                                    .size(12.5),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.small_button("📷 Foto / Vídeo...").clicked() {
                                        if let Some(files) = rfd::FileDialog::new()
                                            .add_filter(
                                                "Fotos e Vídeos",
                                                &[
                                                    "png", "jpg", "jpeg", "webp", "gif", "mp4",
                                                    "mov", "mkv", "webm",
                                                ],
                                            )
                                            .pick_files()
                                        {
                                            app.status_ui.draft_media.extend(files);
                                        }
                                    }
                                },
                            );
                        });

                        if !app.status_ui.draft_media.is_empty() {
                            ui.add_space(4.0);
                            let mut remove_idx = None;
                            for (i, path) in app.status_ui.draft_media.iter().enumerate() {
                                let name = path
                                    .file_name()
                                    .and_then(|n| n.to_str())
                                    .unwrap_or("midia");
                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new(format!("📎 {name}"))
                                            .size(11.5)
                                            .color(palette.accent),
                                    );
                                    if ui.small_button("✕").clicked() {
                                        remove_idx = Some(i);
                                    }
                                });
                            }
                            if let Some(idx) = remove_idx {
                                app.status_ui.draft_media.remove(idx);
                            }
                        }

                        ui.add_space(4.0);
                        ui.add(
                            egui::TextEdit::multiline(&mut app.status_ui.draft_text)
                                .hint_text("Texto ou legenda do Status...")
                                .desired_rows(2)
                                .desired_width(f32::INFINITY),
                        );
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            let has_text = !app.status_ui.draft_text.trim().is_empty();
                            let has_media = !app.status_ui.draft_media.is_empty();
                            if ui
                                .add_enabled(
                                    has_text || has_media,
                                    egui::Button::new("🚀 Publicar"),
                                )
                                .clicked()
                            {
                                publish_my_status(app);
                            }
                            if ui.button("Cancelar").clicked() {
                                app.status_ui.draft_media.clear();
                                app.status_ui.composing = false;
                            }
                        });
                    });
            }

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(6.0);

            egui::ScrollArea::vertical()
                .id_salt("whatsapp_status_authors_list")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if recent_authors.is_empty() && viewed_authors.is_empty() {
                        ui.add_space(32.0);
                        ui.label(
                            egui::RichText::new("Nenhuma atualização recente.")
                                .color(palette.secondary),
                        );
                    }

                    if !recent_authors.is_empty() {
                        ui.label(
                            egui::RichText::new("RECENTES")
                                .strong()
                                .size(11.5)
                                .color(palette.accent),
                        );
                        ui.add_space(4.0);
                        for (jid, items) in &recent_authors {
                            draw_author_row(app, ui, jid, items, true);
                        }
                        ui.add_space(10.0);
                    }

                    if !viewed_authors.is_empty() {
                        ui.label(
                            egui::RichText::new("VISUALIZADOS")
                                .strong()
                                .size(11.5)
                                .color(palette.secondary),
                        );
                        ui.add_space(4.0);
                        for (jid, items) in &viewed_authors {
                            draw_author_row(app, ui, jid, items, false);
                        }
                    }
                });
        });

    // ================= RIGHT PANE: STORY VIEWER FILLING 100% OF RIGHT AREA =================
    let mut right_ui = ui.new_child(egui::UiBuilder::new().max_rect(right_rect));
    right_ui.set_clip_rect(right_rect);
    if app.status_ui.viewing.is_some() {
        draw_fullscreen_story_viewer(app, &mut right_ui, &by_author, &ordered_authors, right_rect);
    } else {
        right_ui
            .painter()
            .rect_filled(right_rect, 0.0, Color32::from_rgb(11, 16, 23));
        let center = right_rect.center();
        right_ui.painter().circle_stroke(
            egui::pos2(center.x, center.y - 36.0),
            28.0,
            Stroke::new(3.0, palette.accent.gamma_multiply(0.55)),
        );
        right_ui.painter().text(
            egui::pos2(center.x, center.y + 18.0),
            Align2::CENTER_CENTER,
            "Clique em um contato para ver as atualizações de status",
            egui::FontId::proportional(15.0),
            palette.secondary,
        );
    }
}

fn publish_my_status(app: &mut App) {
    let text = app.status_ui.draft_text.trim().to_owned();
    let has_media = !app.status_ui.draft_media.is_empty();
    let now = crate::util::now();
    if has_media {
        let paths = std::mem::take(&mut app.status_ui.draft_media);
        let first_path = paths.first().cloned();
        let is_video = first_path
            .as_ref()
            .and_then(|p| p.extension())
            .and_then(|e| e.to_str())
            .is_some_and(|e| {
                matches!(
                    e.to_ascii_lowercase().as_str(),
                    "mp4" | "mov" | "mkv" | "webm"
                )
            });
        let caption = (!text.is_empty()).then_some(text.clone());
        app.backend.send(Command::SendFiles {
            chat: "status@broadcast".to_owned(),
            paths,
            documents: false,
            view_once: false,
            caption,
            mentions: Vec::new(),
            quoting: None,
        });
        let label = if is_video {
            if text.is_empty() {
                "🎬 Meu Vídeo".to_owned()
            } else {
                text
            }
        } else if text.is_empty() {
            "📷 Minha Foto".to_owned()
        } else {
            text
        };
        app.statuses.insert(
            0,
            StatusItem {
                id: format!("my-status-{now}"),
                sender_jid: "me@s.whatsapp.net".to_owned(),
                sender_name: Some("Meu Status".to_owned()),
                timestamp: now,
                content: Content::Text {
                    text: label,
                    preview: None,
                },
                seen: true,
                media_path: first_path,
                thumbnail: None,
                raw: Vec::new(),
            },
        );
    } else {
        app.backend.send(Command::SendText {
            chat: "status@broadcast".to_owned(),
            text: text.clone(),
            quoting: None,
            mentions: Vec::new(),
            preview: None,
        });
        app.statuses.insert(
            0,
            StatusItem {
                id: format!("my-status-{now}"),
                sender_jid: "me@s.whatsapp.net".to_owned(),
                sender_name: Some("Meu Status".to_owned()),
                timestamp: now,
                content: Content::Text {
                    text,
                    preview: None,
                },
                seen: true,
                media_path: None,
                thumbnail: None,
                raw: Vec::new(),
            },
        );
    }
    app.status_ui.draft_text.clear();
    app.status_ui.composing = false;
    app.status_ui.viewing = Some(("me@s.whatsapp.net".to_owned(), 0));
    app.toast("Status publicado com sucesso!");
}

fn draw_author_row(
    app: &mut App,
    ui: &mut egui::Ui,
    sender_jid: &str,
    items: &[StatusItem],
    has_unseen: bool,
) {
    let palette = app.palette;
    let is_selected = app
        .status_ui
        .viewing
        .as_ref()
        .is_some_and(|(jid, _)| jid == sender_jid);

    let display_name = app
        .chat(sender_jid)
        .map(|c| c.name.clone())
        .or_else(|| {
            items
                .last()
                .and_then(|s| s.sender_name.clone())
                .filter(|n| !n.is_empty())
        })
        .unwrap_or_else(|| sender_jid.split('@').next().unwrap_or(sender_jid).to_owned());

    let latest = items.last();
    let subtitle = latest
        .map(|s| status_list_subtitle(&s.content))
        .unwrap_or_default();

    let row_w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(row_w, 58.0), Sense::click());
    let fill = if is_selected {
        palette.surface_active
    } else if resp.hovered() {
        palette.surface_hover
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, CornerRadius::same(10), fill);

    // Real contact avatar using Cloud Zap's avatar renderer + segmented ring
    let avatar_center = egui::pos2(rect.left() + 28.0, rect.center().y);
    let avatar_rect = Rect::from_center_size(avatar_center, Vec2::splat(38.0));
    let picture = app.avatar(sender_jid);
    let mut av_ui = ui.new_child(egui::UiBuilder::new().max_rect(avatar_rect));
    super::widgets::avatar(
        &mut av_ui,
        &palette,
        &display_name,
        sender_jid,
        38.0,
        picture.as_deref(),
    );

    // Status ring around avatar (green/accent for unseen, muted outline for viewed)
    let ring_color = if has_unseen {
        palette.accent
    } else {
        palette.outline
    };
    ui.painter()
        .circle_stroke(avatar_center, 21.5, Stroke::new(2.4, ring_color));

    // Name & count badge
    ui.painter().text(
        egui::pos2(rect.left() + 58.0, rect.top() + 19.0),
        Align2::LEFT_CENTER,
        format!("{display_name} ({})", items.len()),
        egui::FontId::proportional(14.0),
        palette.text,
    );
    ui.painter().text(
        egui::pos2(rect.left() + 58.0, rect.top() + 39.0),
        Align2::LEFT_CENTER,
        subtitle,
        egui::FontId::proportional(12.0),
        palette.secondary,
    );

    if resp
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
    {
        app.video.stop();
        let first_unseen = items.iter().position(|s| !s.seen).unwrap_or(0);
        app.status_ui.viewing = Some((sender_jid.to_owned(), first_unseen));
        if let Some(item) = items.get(first_unseen) {
            if !item.seen {
                app.backend.send(Command::MarkStatusSeen(item.id.clone()));
            }
        }
    }
    ui.add_space(2.0);
}

fn draw_fullscreen_story_viewer(
    app: &mut App,
    ui: &mut egui::Ui,
    by_author: &BTreeMap<String, Vec<StatusItem>>,
    ordered_authors: &[String],
    viewport: Rect,
) {
    let palette = app.palette;
    let ctx = ui.ctx().clone();

    let Some((sender_jid, raw_idx)) = app.status_ui.viewing.clone() else {
        return;
    };
    let Some(items) = by_author.get(&sender_jid) else {
        app.status_ui.viewing = None;
        return;
    };
    if items.is_empty() {
        app.status_ui.viewing = None;
        return;
    }

    let idx = raw_idx.min(items.len() - 1);
    let current = items[idx].clone();

    let author_pos = ordered_authors.iter().position(|j| j == &sender_jid);
    let has_prev_story = idx > 0 || author_pos.is_some_and(|p| p > 0);
    let has_next_story =
        idx + 1 < items.len() || author_pos.is_some_and(|p| p + 1 < ordered_authors.len());

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Nav {
        Stay,
        Prev,
        Next,
        Close,
    }
    let mut nav = Nav::Stay;

    // Keyboard shortcuts (Esc = Close, â† / â†’ = Prev / Next, Space = Pause/Resume) when not typing
    let typing = ctx.egui_wants_keyboard_input();
    ctx.input(|i| {
        if i.key_pressed(Key::Escape) {
            nav = Nav::Close;
        } else if !typing {
            if i.key_pressed(Key::ArrowRight) && has_next_story {
                nav = Nav::Next;
            } else if i.key_pressed(Key::ArrowLeft) && has_prev_story {
                nav = Nav::Prev;
            }
        }
    });

    // Ensure current + next 2 statuses of this author are pre-fetching immediately
    prefetch_status_media(app, &current);
    for ahead in 1..=2 {
        if let Some(upcoming) = items.get(idx + ahead) {
            prefetch_status_media(app, upcoming);
        }
    }

    let (is_img, is_vid, caption_or_text) = status_caption_or_text(&current.content);
    let has_visual_media =
        is_img || is_vid || current.media_path.is_some() || current.thumbnail.is_some();

    // Autoplay video Statuses as soon as the MP4 file exists on disk
    let valid_media_path = current
        .media_path
        .as_ref()
        .filter(|p| p.is_file())
        .cloned();
    if is_vid && valid_media_path.is_none() && current.media_path.is_some() && !current.raw.is_empty()
    {
        // File was missing on disk -> re-download cleanly instead of triggering missing-file error
        prefetch_status_media(app, &current);
    }
    if is_vid && app.status_ui.autoplay_videos {
        if let Some(path) = &valid_media_path {
            if app.status_ui.last_autoplayed_id.as_deref() != Some(&current.id)
                && app.video.message() != Some(&current.id)
            {
                app.status_ui.last_autoplayed_id = Some(current.id.clone());
                app.video.toggle(&current.id, path);
            }
        }
    }

    let live_video = if is_vid {
        app.video.saw(&current.id);
        let st = app.video.status(&current.id);
        if st.as_ref().is_some_and(|s| {
            matches!(s.state, crate::video::State::Playing | crate::video::State::Loading)
        }) {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
        st
    } else {
        None
    };

    // Progress fraction & auto-advance (live playback fraction for videos; 5.5s timer for photos/text)
    let active_fraction = if is_vid {
        if let Some(status) = &live_video {
            if status.state == crate::video::State::Playing {
                app.status_ui.video_was_playing_id = Some(current.id.clone());
            }
            if app.status_ui.autoplay_videos
                && status.state == crate::video::State::Paused
                && !status.total.is_zero()
                && status.position + Duration::from_millis(120) >= status.total
                && app.status_ui.auto_advanced_id.as_deref() != Some(&current.id)
            {
                app.status_ui.auto_advanced_id = Some(current.id.clone());
                app.status_ui.video_was_playing_id = None;
                nav = if has_next_story { Nav::Next } else { Nav::Close };
            }
            status.fraction().clamp(0.02, 1.0)
        } else {
            // `crate::video::Player::poll` clears `self.session = None` when a video finishes.
            // If this video was just playing, advance automatically to the next Status / next contact!
            if app.status_ui.autoplay_videos
                && app.status_ui.video_was_playing_id.as_deref() == Some(&current.id)
                && app.status_ui.auto_advanced_id.as_deref() != Some(&current.id)
            {
                app.status_ui.auto_advanced_id = Some(current.id.clone());
                app.status_ui.video_was_playing_id = None;
                nav = if has_next_story { Nav::Next } else { Nav::Close };
                1.0
            } else {
                0.02
            }
        }
    } else {
        // Photo / Text story timer (exact WhatsApp Web behavior!)
        let now = Instant::now();
        if app.status_ui.story_timer_id.as_deref() != Some(&current.id) {
            app.status_ui.story_timer_id = Some(current.id.clone());
            app.status_ui.story_elapsed = 0.0;
            app.status_ui.story_last_tick = Some(now);
            app.status_ui.story_paused = false;
        }
        let waiting_hd = is_img && valid_media_path.is_none() && !current.raw.is_empty();
        if app.status_ui.autoplay_videos && !app.status_ui.story_paused && !typing && !waiting_hd {
            if let Some(last) = app.status_ui.story_last_tick {
                app.status_ui.story_elapsed += now.saturating_duration_since(last).as_secs_f32();
            }
            app.status_ui.story_last_tick = Some(now);
            ctx.request_repaint_after(Duration::from_millis(33));
            if app.status_ui.story_elapsed >= PHOTO_STORY_DURATION_SECS {
                nav = if has_next_story { Nav::Next } else { Nav::Close };
            }
        } else {
            app.status_ui.story_last_tick = Some(now);
        }
        (app.status_ui.story_elapsed / PHOTO_STORY_DURATION_SECS).clamp(0.0, 1.0)
    };

    // 1. FULLSCREEN DARK + BLURRED AMBIENT BACKDROP (exact WhatsApp Web look!)
    ui.painter()
        .rect_filled(viewport, 0.0, Color32::from_rgb(10, 14, 19));

    let blur_tex = resolve_blur_texture(app, &ctx, &current);
    if let Some(btex) = &blur_tex {
        let (bg_rect, bg_uv) = media_layout(viewport, btex.size_vec2(), true);
        ui.painter().image(
            btex.id(),
            bg_rect,
            bg_uv,
            Color32::from_rgba_unmultiplied(150, 150, 150, 255),
        );
        ui.painter()
            .rect_filled(viewport, 0.0, Color32::from_black_alpha(125));
    }

    // 2. FULL-HEIGHT EDGE-TO-EDGE 9:16 STAGE (top = 0, bottom = viewport height, zero margins!)
    let stage_h = viewport.height().max(420.0);
    let stage_w = (stage_h * 9.0 / 16.0).clamp(360.0, (viewport.width() - 160.0).max(360.0));
    let stage_rect = Rect::from_center_size(viewport.center(), Vec2::new(stage_w, stage_h));

    ui.painter()
        .rect_filled(stage_rect, 0.0, Color32::from_rgb(14, 20, 28));

    if has_visual_media {
        let active_tex = live_video
            .as_ref()
            .and_then(|s| s.frame.clone())
            .or_else(|| resolve_story_texture(app, &ctx, &current));

        if let Some(tex) = active_tex {
            let tex_sz = tex.size_vec2();
            // Always fit the full image/video inside the right pane without cropping sides or text
            // (4:5 flyers, 1:1 posts, 9:16 stories, and 16:9 videos all show 100% intact over the blurred backdrop!)
            let media_bounds = Rect::from_center_size(
                viewport.center(),
                Vec2::new(
                    (viewport.width() - 112.0).max(stage_w),
                    viewport.height().max(420.0),
                ),
            );
            let (img_rect, uv_rect) = media_layout(media_bounds, tex_sz, false);
            ui.painter()
                .image(tex.id(), img_rect, uv_rect, Color32::WHITE);

            // Click on center of media to toggle play/pause (below top header, above bottom bar)
            let click_rect = Rect::from_min_max(
                egui::pos2(stage_rect.left(), stage_rect.top() + 84.0),
                egui::pos2(stage_rect.right(), stage_rect.bottom() - 88.0),
            );
            let media_click = ui.interact(
                click_rect,
                egui::Id::new("wpp_story_media_click"),
                Sense::click(),
            );

            if is_vid {
                let is_playing = live_video
                    .as_ref()
                    .is_some_and(|s| s.state == crate::video::State::Playing);
                let is_loading = live_video
                    .as_ref()
                    .is_some_and(|s| s.state == crate::video::State::Loading);

                if !is_playing {
                    let play_rect =
                        Rect::from_center_size(stage_rect.center(), Vec2::new(186.0, 44.0));
                    ui.painter().rect_filled(
                        play_rect,
                        CornerRadius::same(22),
                        Color32::from_black_alpha(175),
                    );
                    ui.painter().text(
                        play_rect.center(),
                        Align2::CENTER_CENTER,
                        if is_loading {
                            "⏳ Abrindo vídeo..."
                        } else if current.media_path.is_some() {
                            "▶ Reproduzir Vídeo"
                        } else {
                            "⏳ Baixando Vídeo..."
                        },
                        egui::FontId::proportional(14.0),
                        Color32::WHITE,
                    );
                }
                if media_click.clicked()
                    || (!typing && ctx.input(|i| i.key_pressed(Key::Space)))
                {
                    if let Some(path) = &valid_media_path {
                        app.video.toggle(&current.id, path);
                    } else if !current.raw.is_empty() {
                        app.backend
                            .send(Command::DownloadStatusMedia(current.id.clone()));
                    }
                }
            } else if media_click.clicked()
                || (!typing && ctx.input(|i| i.key_pressed(Key::Space)))
            {
                app.status_ui.story_paused = !app.status_ui.story_paused;
            }
        } else {
            ui.painter().text(
                stage_rect.center(),
                Align2::CENTER_CENTER,
                "⏳ Carregando mídia do Status...",
                egui::FontId::proportional(15.0),
                Color32::from_white_alpha(220),
            );
        }
    } else {
        // Text / Link Status
        ui.painter()
            .rect_filled(stage_rect, 0.0, Color32::from_rgb(15, 76, 117));
        let text_area = Rect::from_min_max(
            egui::pos2(stage_rect.left() + 28.0, stage_rect.top() + 96.0),
            egui::pos2(stage_rect.right() - 28.0, stage_rect.bottom() - 120.0),
        );
        let mut txt_ui = ui.new_child(egui::UiBuilder::new().max_rect(text_area));
        txt_ui.set_clip_rect(text_area);
        txt_ui.centered_and_justified(|ui| {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(caption_or_text.trim())
                        .size(22.0)
                        .color(Color32::WHITE),
                )
                .wrap(),
            );
        });

        if let Some(url) = extract_first_url(&caption_or_text) {
            let link_rect = Rect::from_center_size(
                egui::pos2(stage_rect.center().x, stage_rect.bottom() - 102.0),
                Vec2::new(230.0, 36.0),
            );
            let resp = ui.interact(
                link_rect,
                egui::Id::new("wpp_story_open_url"),
                Sense::click(),
            );
            ui.painter().rect_filled(
                link_rect,
                CornerRadius::same(18),
                if resp.hovered() {
                    palette.accent
                } else {
                    Color32::from_black_alpha(180)
                },
            );
            ui.painter().text(
                link_rect.center(),
                Align2::CENTER_CENTER,
                "🔗 Abrir Link no Navegador",
                egui::FontId::proportional(13.0),
                Color32::WHITE,
            );
            if resp.on_hover_text(&url).clicked() {
                app.actions.push(Action::OpenUrl(url));
            }
        }
    }

    // 3. TOP & BOTTOM SUBTLE SCRIMS INSIDE STAGE (just like WhatsApp Web!)
    let top_scrim = Rect::from_min_size(stage_rect.min, Vec2::new(stage_rect.width(), 82.0));
    ui.painter()
        .rect_filled(top_scrim, 0.0, Color32::from_black_alpha(115));

    let bottom_scrim = Rect::from_min_max(
        egui::pos2(viewport.left(), viewport.bottom() - 84.0),
        viewport.max,
    );
    ui.painter()
        .rect_filled(bottom_scrim, 0.0, Color32::from_black_alpha(125));

    // 4. TOP-RIGHT CLOSE (X) BUTTON USING CRISP VECTOR ICON (left Status list stays visible!)
    let close_rect = Rect::from_center_size(
        egui::pos2(viewport.right() - 28.0, viewport.top() + 28.0),
        Vec2::splat(36.0),
    );
    let close_resp = ui
        .interact(close_rect, egui::Id::new("wpp_story_close"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("Fechar Status (Esc)");
    if close_resp.hovered() {
        ui.painter()
            .circle_filled(close_rect.center(), 18.0, Color32::from_white_alpha(35));
    }
    crate::theme::paint_icon(ui, crate::theme::Icon::X, close_rect, 18.0, Color32::WHITE);
    if close_resp.clicked() {
        nav = Nav::Close;
    }

    // 5. LEFT & RIGHT NAVIGATION ARROWS (crisp vector chevrons, supports cross-contact switching!)
    if has_prev_story {
        let prev_rect = Rect::from_center_size(
            egui::pos2(viewport.left() + 30.0, viewport.center().y),
            Vec2::splat(40.0),
        );
        let resp = ui
            .interact(prev_rect, egui::Id::new("wpp_story_prev"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("Status anterior");
        ui.painter().circle_filled(
            prev_rect.center(),
            20.0,
            if resp.hovered() {
                Color32::from_black_alpha(200)
            } else {
                Color32::from_black_alpha(130)
            },
        );
        crate::theme::paint_icon(
            ui,
            crate::theme::Icon::ChevronLeft,
            prev_rect,
            20.0,
            Color32::WHITE,
        );
        if resp.clicked() {
            nav = Nav::Prev;
        }
    }
    if has_next_story {
        let next_rect = Rect::from_center_size(
            egui::pos2(viewport.right() - 30.0, viewport.center().y),
            Vec2::splat(40.0),
        );
        let resp = ui
            .interact(next_rect, egui::Id::new("wpp_story_next"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("Próximo Status");
        ui.painter().circle_filled(
            next_rect.center(),
            20.0,
            if resp.hovered() {
                Color32::from_black_alpha(200)
            } else {
                Color32::from_black_alpha(130)
            },
        );
        crate::theme::paint_icon(
            ui,
            crate::theme::Icon::ChevronRight,
            next_rect,
            20.0,
            Color32::WHITE,
        );
        if resp.clicked() {
            nav = Nav::Next;
        }
    }
    // 6. SEGMENTED WHITE PROGRESS BARS AT TOP OF 9:16 STAGE
    let bar_y = stage_rect.top() + 14.0;
    let bar_total_w = stage_rect.width() - 28.0;
    let gap = 5.0;
    let seg_w = (bar_total_w - gap * (items.len().saturating_sub(1) as f32))
        / (items.len().max(1) as f32);
    for i in 0..items.len() {
        let x = stage_rect.left() + 14.0 + (i as f32) * (seg_w + gap);
        let seg_rect = Rect::from_min_size(egui::pos2(x, bar_y), Vec2::new(seg_w, 3.0));
        if i < idx {
            ui.painter()
                .rect_filled(seg_rect, CornerRadius::same(2), Color32::WHITE);
        } else if i == idx {
            ui.painter().rect_filled(
                seg_rect,
                CornerRadius::same(2),
                Color32::from_white_alpha(85),
            );
            let fill_rect =
                Rect::from_min_size(seg_rect.min, Vec2::new(seg_w * active_fraction, 3.0));
            ui.painter()
                .rect_filled(fill_rect, CornerRadius::same(2), Color32::WHITE);
        } else {
            ui.painter().rect_filled(
                seg_rect,
                CornerRadius::same(2),
                Color32::from_white_alpha(85),
            );
        }
    }

    // 7. HEADER INSIDE TOP OF 9:16 STAGE: Avatar + Name + "Hoje às HH:MM" + Controls
    let display_name = app
        .chat(&sender_jid)
        .map(|c| c.name.clone())
        .or_else(|| current.sender_name.clone().filter(|n| !n.is_empty()))
        .unwrap_or_else(|| sender_jid.split('@').next().unwrap_or(&sender_jid).to_owned());

    let header_y = bar_y + 12.0;
    let av_rect = Rect::from_min_size(
        egui::pos2(stage_rect.left() + 14.0, header_y),
        Vec2::splat(38.0),
    );
    let picture = app.avatar(&sender_jid);
    let mut av_ui = ui.new_child(egui::UiBuilder::new().max_rect(av_rect));
    super::widgets::avatar(
        &mut av_ui,
        &palette,
        &display_name,
        &sender_jid,
        38.0,
        picture.as_deref(),
    );

    ui.painter().text(
        egui::pos2(av_rect.right() + 10.0, header_y + 11.0),
        Align2::LEFT_CENTER,
        &display_name,
        egui::FontId::proportional(14.5),
        Color32::WHITE,
    );
    let time_label = format_status_time(current.timestamp);
    ui.painter().text(
        egui::pos2(av_rect.right() + 10.0, header_y + 28.0),
        Align2::LEFT_CENTER,
        if time_label.is_empty() {
            format!("Status {} de {}", idx + 1, items.len())
        } else {
            time_label
        },
        egui::FontId::proportional(12.0),
        Color32::from_white_alpha(210),
    );

    // Header right icons (WhatsApp Web style): [⏸/▶] [🔊/🔇] [Auto] [⬇]
    let mut right_cursor = stage_rect.right() - 12.0;

    // ⬇ Download Status button
    let dl_rect = Rect::from_min_size(
        egui::pos2(right_cursor - 30.0, header_y + 5.0),
        Vec2::splat(28.0),
    );
    right_cursor = dl_rect.left() - 6.0;
    let dl_resp = ui
        .interact(dl_rect, egui::Id::new("wpp_story_dl"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("Baixar este Status no PC");
    if dl_resp.hovered() {
        ui.painter()
            .circle_filled(dl_rect.center(), 14.0, Color32::from_white_alpha(35));
    }
    crate::theme::paint_icon(
        ui,
        crate::theme::Icon::Download,
        dl_rect,
        15.0,
        Color32::WHITE,
    );
    if dl_resp.clicked() {
        if let Some(src_path) = &current.media_path {
            let ext = src_path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("jpg");
            let default_name = format!("status-{}.{ext}", current.id);
            if let Some(dest) = rfd::FileDialog::new()
                .set_file_name(&default_name)
                .save_file()
            {
                if std::fs::copy(src_path, &dest).is_ok() {
                    app.toast("Status salvo no computador com sucesso!");
                } else {
                    app.toast_error("Falha ao salvar o arquivo do Status.");
                }
            }
        } else if let Some(thumb) = &current.thumbnail {
            let default_name = format!("status-{}.jpg", current.id);
            if let Some(dest) = rfd::FileDialog::new()
                .set_file_name(&default_name)
                .save_file()
            {
                if std::fs::write(&dest, thumb).is_ok() {
                    app.toast("Imagem do Status salva com sucesso!");
                }
            }
            prefetch_status_media(app, &current);
        } else {
            let (_, _, txt) = status_caption_or_text(&current.content);
            if !txt.is_empty() {
                ui.ctx().copy_text(txt);
                app.toast("Texto do Status copiado para a área de transferência!");
            }
        }
    }

    // ▶ Auto toggle
    let auto_rect = Rect::from_min_size(
        egui::pos2(right_cursor - 48.0, header_y + 6.0),
        Vec2::new(48.0, 26.0),
    );
    right_cursor = auto_rect.left() - 6.0;
    let auto_resp = ui
        .interact(auto_rect, egui::Id::new("wpp_story_auto"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(if app.status_ui.autoplay_videos {
            "Autoplay ligado (clique para desativar)"
        } else {
            "Autoplay desligado (clique para ativar)"
        });
    ui.painter().rect_filled(
        auto_rect,
        CornerRadius::same(13),
        if app.status_ui.autoplay_videos {
            palette.accent.gamma_multiply(0.85)
        } else {
            Color32::from_white_alpha(30)
        },
    );
    ui.painter().text(
        auto_rect.center(),
        Align2::CENTER_CENTER,
        "Auto",
        egui::FontId::proportional(11.0),
        Color32::WHITE,
    );
    if auto_resp.clicked() {
        app.status_ui.autoplay_videos = !app.status_ui.autoplay_videos;
    }

    // Mute/Unmute vector button (for video)
    if is_vid {
        let mute_rect = Rect::from_min_size(
            egui::pos2(right_cursor - 30.0, header_y + 5.0),
            Vec2::splat(28.0),
        );
        right_cursor = mute_rect.left() - 4.0;
        let mute_resp = ui
            .interact(mute_rect, egui::Id::new("wpp_story_mute"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(if app.video.muted() {
                "Ativar som"
            } else {
                "Silenciar"
            });
        if mute_resp.hovered() {
            ui.painter()
                .circle_filled(mute_rect.center(), 14.0, Color32::from_white_alpha(35));
        }
        crate::theme::paint_icon(
            ui,
            if app.video.muted() {
                crate::theme::Icon::VolumeX
            } else {
                crate::theme::Icon::Volume2
            },
            mute_rect,
            15.0,
            Color32::WHITE,
        );
        if mute_resp.clicked() {
            app.video.toggle_mute();
        }
    }

    // Pause/Play vector button
    let pause_rect = Rect::from_min_size(
        egui::pos2(right_cursor - 30.0, header_y + 5.0),
        Vec2::splat(28.0),
    );
    let is_currently_playing = if is_vid {
        live_video
            .as_ref()
            .is_some_and(|s| s.state == crate::video::State::Playing)
    } else {
        !app.status_ui.story_paused
    };
    let pause_resp = ui
        .interact(pause_rect, egui::Id::new("wpp_story_pause"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(if is_currently_playing {
            "Pausar"
        } else {
            "Continuar"
        });
    if pause_resp.hovered() {
        ui.painter()
            .circle_filled(pause_rect.center(), 14.0, Color32::from_white_alpha(35));
    }
    crate::theme::paint_icon(
        ui,
        if is_currently_playing {
            crate::theme::Icon::Pause
        } else {
            crate::theme::Icon::Play
        },
        pause_rect,
        15.0,
        Color32::WHITE,
    );
    if pause_resp.clicked() {
        if is_vid {
            if let Some(path) = &valid_media_path {
                app.video.toggle(&current.id, path);
            }
        } else {
            app.status_ui.story_paused = !app.status_ui.story_paused;
        }
    }
    // 8. WORD-WRAPPED CAPTION ABOVE FLOATING REPLY BAR (when photo/video has caption)
    if has_visual_media && !caption_or_text.trim().is_empty() {
        let text_trimmed = caption_or_text.trim();
        let line_estimate = ((text_trimmed.chars().count() as f32) / 46.0)
            .ceil()
            .clamp(1.0, 4.0);
        let box_h = (line_estimate * 18.0 + 16.0).clamp(38.0, 92.0);
        let cap_w = stage_rect.width().max(480.0).min(viewport.width() - 120.0);
        let cap_rect = Rect::from_center_size(
            egui::pos2(viewport.center().x, viewport.bottom() - 82.0 - box_h * 0.5),
            Vec2::new(cap_w, box_h),
        );
        ui.painter().rect_filled(
            cap_rect,
            CornerRadius::same(10),
            Color32::from_black_alpha(180),
        );
        let inner_cap = cap_rect.shrink2(Vec2::new(12.0, 6.0));
        let mut cap_ui = ui.new_child(egui::UiBuilder::new().max_rect(inner_cap));
        cap_ui.set_clip_rect(inner_cap);
        cap_ui.vertical_centered(|ui| {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(text_trimmed)
                        .size(13.5)
                        .color(Color32::WHITE),
                )
                .wrap(),
            );
        });
    }

    // 9. BOTTOM FLOATING REPLY PILL + QUICK EMOJI REACTIONS (fits cleanly inside right pane!)
    let bar_w = (viewport.width() - 48.0).clamp(440.0, 740.0);
    let reply_bar_rect = Rect::from_center_size(
        egui::pos2(viewport.center().x, viewport.bottom() - 34.0),
        Vec2::new(bar_w, 44.0),
    );
    ui.painter().rect_filled(
        reply_bar_rect,
        CornerRadius::same(22),
        Color32::from_rgba_unmultiplied(32, 44, 51, 232),
    );
    let inner_bar = reply_bar_rect.shrink2(Vec2::new(14.0, 6.0));
    let mut bar_ui = ui.new_child(egui::UiBuilder::new().max_rect(inner_bar));
    bar_ui.set_clip_rect(inner_bar);
    bar_ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let emoji_space = 136.0;
        let input_w = (inner_bar.width() - emoji_space - 66.0).max(120.0);
        let resp = ui.add(
            egui::TextEdit::singleline(&mut app.status_ui.reply_text)
                .hint_text("Digite uma resposta...")
                .frame(egui::Frame::NONE)
                .desired_width(input_w),
        );
        let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        let can_reply = !app.status_ui.reply_text.trim().is_empty();
        if ui
            .add_enabled(can_reply, egui::Button::new("Enviar"))
            .clicked()
            || (enter && can_reply)
        {
            let reply = app.status_ui.reply_text.trim().to_owned();
            app.backend.send(Command::SendText {
                chat: sender_jid.clone(),
                text: reply,
                quoting: None,
                mentions: Vec::new(),
                preview: None,
            });
            app.status_ui.reply_text.clear();
            app.toast(format!("Resposta enviada para {display_name}!"));
        }
        ui.separator();
        for emoji in ["😍", "😂", "😮", "❤️"] {
            if ui.small_button(emoji).clicked() {
                app.backend.send(Command::SendText {
                    chat: sender_jid.clone(),
                    text: format!("{emoji} (Reagiu ao seu Status)"),
                    quoting: None,
                    mentions: Vec::new(),
                    preview: None,
                });
                app.toast(format!("Reação {emoji} enviada para {display_name}!"));
            }
        }
    });

    // 10. APPLY NAVIGATION (including cross-contact next/prev and clean close)
    match nav {
        Nav::Stay => {}
        Nav::Close => {
            app.video.stop();
            app.status_ui.viewing = None;
            app.status_ui.story_timer_id = None;
            app.status_ui.video_was_playing_id = None;
            app.status_ui.last_autoplayed_id = None;
            app.status_ui.auto_advanced_id = None;
        }
        Nav::Next => {
            app.video.stop();
            app.status_ui.story_timer_id = None;
            app.status_ui.video_was_playing_id = None;
            app.status_ui.last_autoplayed_id = None;
            app.status_ui.auto_advanced_id = None;
            if idx + 1 < items.len() {
                let target_idx = idx + 1;
                if let Some(next_item) = items.get(target_idx) {
                    if !next_item.seen {
                        app.backend
                            .send(Command::MarkStatusSeen(next_item.id.clone()));
                    }
                }
                app.status_ui.viewing = Some((sender_jid, target_idx));
            } else if let Some(pos) = author_pos {
                if let Some(next_jid) = ordered_authors.get(pos + 1) {
                    let target_idx = by_author
                        .get(next_jid)
                        .and_then(|list| list.iter().position(|s| !s.seen))
                        .unwrap_or(0);
                    if let Some(next_item) = by_author.get(next_jid).and_then(|l| l.get(target_idx))
                    {
                        if !next_item.seen {
                            app.backend
                                .send(Command::MarkStatusSeen(next_item.id.clone()));
                        }
                    }
                    app.status_ui.viewing = Some((next_jid.clone(), target_idx));
                } else {
                    app.status_ui.viewing = None;
                }
            }
        }
        Nav::Prev => {
            app.video.stop();
            app.status_ui.story_timer_id = None;
            app.status_ui.video_was_playing_id = None;
            app.status_ui.last_autoplayed_id = None;
            app.status_ui.auto_advanced_id = None;
            if idx > 0 {
                app.status_ui.viewing = Some((sender_jid, idx - 1));
            } else if let Some(pos) = author_pos.filter(|&p| p > 0) {
                if let Some(prev_jid) = ordered_authors.get(pos - 1) {
                    let last_idx = by_author
                        .get(prev_jid)
                        .map(|l| l.len().saturating_sub(1))
                        .unwrap_or(0);
                    app.status_ui.viewing = Some((prev_jid.clone(), last_idx));
                }
            }
        }
    }
}
