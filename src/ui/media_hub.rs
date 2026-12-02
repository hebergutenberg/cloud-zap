//! WhatsApp Web-style Global Media Hub ("Mídia"):
//! Mídias | Documentos | Links across ALL conversations in the local encrypted archive.

use crate::app::App;
use crate::backend::Command;
use crate::model::{Action, Content, Message, Page};
use egui::{
    Align2, Color32, ColorImage, CornerRadius, Margin, Rect, Sense, Stroke, TextureHandle,
    TextureOptions, Vec2,
};
use std::collections::HashMap;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum MediaHubTab {
    #[default]
    Media,
    Documents,
    Links,
}

pub struct MediaHubUiState {
    pub tab: MediaHubTab,
    pub search: String,
    pub loading: bool,
    thumbs: HashMap<String, Option<TextureHandle>>,
}

impl Default for MediaHubUiState {
    fn default() -> Self {
        Self {
            tab: MediaHubTab::Media,
            search: String::new(),
            loading: false,
            thumbs: HashMap::new(),
        }
    }
}

fn format_hub_time(ts: i64) -> String {
    use whatsapp_rust::chrono::{Local, TimeZone};
    let Some(dt) = Local.timestamp_opt(ts, 0).single() else {
        return String::new();
    };
    let now = Local::now();
    if dt.date_naive() == now.date_naive() {
        format!("Hoje às {}", dt.format("%H:%M"))
    } else {
        dt.format("%d/%m/%Y às %H:%M").to_string()
    }
}

fn format_bytes(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else if bytes > 0 {
        format!("{bytes} B")
    } else {
        String::new()
    }
}

fn domain_of(url: &str) -> String {
    let without_scheme = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url);
    without_scheme
        .split('/')
        .next()
        .unwrap_or(without_scheme)
        .trim_start_matches("www.")
        .to_owned()
}

fn load_thumb(
    ui_state: &mut MediaHubUiState,
    ctx: &egui::Context,
    key: &str,
    path: &Path,
) -> Option<TextureHandle> {
    if let Some(cached) = ui_state.thumbs.get(key) {
        return cached.clone();
    }
    let decoded = (|| {
        let bytes = std::fs::read(path).ok()?;
        let img = image::load_from_memory(&bytes).ok()?;
        let thumb = img.thumbnail(240, 240).to_rgba8();
        let (w, h) = (thumb.width() as usize, thumb.height() as usize);
        let color = ColorImage::from_rgba_unmultiplied([w, h], &thumb.into_raw());
        Some(ctx.load_texture(
            format!("media-hub-thumb-{key}"),
            color,
            TextureOptions::LINEAR,
        ))
    })();
    ui_state.thumbs.insert(key.to_owned(), decoded.clone());
    decoded
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;

    egui::Frame::NONE
        .fill(palette.panel)
        .inner_margin(Margin {
            left: 20,
            right: 20,
            top: 38,
            bottom: 14,
        })
        .show(ui, |ui| {
            // ================= HEADER BAR (EXACT WHATSAPP WEB STYLE) =================
            let subtitle = match app.media_hub_ui.tab {
                MediaHubTab::Media => "Mídias de todas as conversas",
                MediaHubTab::Documents => "Documentos de todas as conversas",
                MediaHubTab::Links => "Links de todas as conversas",
            };

            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new("Mídia")
                            .strong()
                            .size(19.0)
                            .color(palette.text),
                    );
                    ui.label(
                        egui::RichText::new(subtitle)
                            .size(12.0)
                            .color(palette.secondary),
                    );
                });

                ui.add_space(36.0);

                // Centered 3 tabs: Mídias | Documentos | Links
                for (tab, label) in [
                    (MediaHubTab::Media, "Mídias"),
                    (MediaHubTab::Documents, "Documentos"),
                    (MediaHubTab::Links, "Links"),
                ] {
                    let active = app.media_hub_ui.tab == tab;
                    let (tab_rect, resp) =
                        ui.allocate_exact_size(Vec2::new(108.0, 38.0), Sense::click());
                    if active {
                        ui.painter().rect_filled(
                            tab_rect,
                            CornerRadius::same(8),
                            palette.surface_active,
                        );
                        let underline = Rect::from_min_max(
                            egui::pos2(tab_rect.left() + 12.0, tab_rect.bottom() - 2.5),
                            egui::pos2(tab_rect.right() - 12.0, tab_rect.bottom()),
                        );
                        ui.painter()
                            .rect_filled(underline, CornerRadius::same(2), palette.accent);
                    } else if resp.hovered() {
                        ui.painter().rect_filled(
                            tab_rect,
                            CornerRadius::same(8),
                            palette.surface_hover,
                        );
                    }
                    ui.painter().text(
                        tab_rect.center(),
                        Align2::CENTER_CENTER,
                        label,
                        egui::FontId::proportional(13.5),
                        if active { palette.text } else { palette.secondary },
                    );
                    if resp
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        app.media_hub_ui.tab = tab;
                    }
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .button("✕")
                        .on_hover_text("Voltar para Conversas")
                        .clicked()
                    {
                        app.actions.push(Action::Open(Page::Chats));
                    }
                    if ui
                        .button("🔄")
                        .on_hover_text("Atualizar Mídias, Documentos e Links")
                        .clicked()
                    {
                        app.media_hub_ui.loading = true;
                        app.backend.send(Command::LoadMediaHub);
                    }
                    ui.add(
                        egui::TextEdit::singleline(&mut app.media_hub_ui.search)
                            .hint_text("Pesquisar...")
                            .desired_width(200.0),
                    );
                });
            });

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(8.0);

            if app.media_hub_ui.loading && app.media_hub_items.is_empty() {
                ui.vertical_centered(|ui| {
                    ui.add_space(80.0);
                    ui.label(
                        egui::RichText::new("Carregando mídias, documentos e links...")
                            .size(14.5)
                            .color(palette.secondary),
                    );
                });
                return;
            }

            let needle = app.media_hub_ui.search.trim().to_lowercase();
            let items: Vec<Message> = app.media_hub_items.clone();

            match app.media_hub_ui.tab {
                MediaHubTab::Media => draw_media_grid(app, ui, &items, &needle),
                MediaHubTab::Documents => draw_documents_table(app, ui, &items, &needle),
                MediaHubTab::Links => draw_links_table(app, ui, &items, &needle),
            }
        });
}

fn chat_display_name(app: &App, chat_id: &str) -> String {
    app.chat(chat_id)
        .map(|c| c.name.clone())
        .unwrap_or_else(|| chat_id.split('@').next().unwrap_or(chat_id).to_owned())
}

fn draw_media_grid(app: &mut App, ui: &mut egui::Ui, items: &[Message], needle: &str) {
    let palette = app.palette;
    let ctx = ui.ctx().clone();

    let media_items: Vec<&Message> = items
        .iter()
        .filter(|m| matches!(m.content, Content::Image { .. } | Content::Video { .. }))
        .filter(|m| {
            if needle.is_empty() {
                return true;
            }
            let chat_name = chat_display_name(app, &m.chat).to_lowercase();
            let summary = m.content.summary().to_lowercase();
            chat_name.contains(needle) || summary.contains(needle)
        })
        .collect();

    if media_items.is_empty() {
        ui.vertical_centered(|ui| {
            ui.add_space(80.0);
            ui.label(
                egui::RichText::new("Nenhuma foto ou vídeo encontrado.")
                    .size(14.5)
                    .color(palette.secondary),
            );
        });
        return;
    }

    egui::ScrollArea::vertical()
        .id_salt("media_hub_grid")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let avail_w = ui.available_width().max(240.0);
            let tile_w = 176.0_f32;
            let gap = 10.0_f32;
            let cols = ((avail_w + gap) / (tile_w + gap)).floor().max(2.0) as usize;
            let cell_w = ((avail_w - gap * (cols.saturating_sub(1) as f32)) / (cols as f32))
                .clamp(140.0, 220.0);
            let cell_h = cell_w * 0.92;

            for chunk in media_items.chunks(cols) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for msg in chunk {
                        let (rect, resp) =
                            ui.allocate_exact_size(Vec2::new(cell_w, cell_h), Sense::click());
                        ui.painter().rect_filled(
                            rect,
                            CornerRadius::same(10),
                            palette.surface,
                        );

                        let (is_video, path_opt) = match &msg.content {
                            Content::Image { media, .. } => (false, media.path.as_deref()),
                            Content::Video { media, .. } => (true, media.path.as_deref()),
                            _ => (false, None),
                        };

                        let thumb_rect = Rect::from_min_max(
                            rect.min,
                            egui::pos2(rect.right(), rect.bottom() - 40.0),
                        );

                        let mut drew_img = false;
                        if !is_video {
                            if let Some(p) = path_opt {
                                if let Some(tex) =
                                    load_thumb(&mut app.media_hub_ui, &ctx, &msg.id, p)
                                {
                                    ui.painter().image(
                                        tex.id(),
                                        thumb_rect,
                                        Rect::from_min_max(
                                            egui::pos2(0.0, 0.0),
                                            egui::pos2(1.0, 1.0),
                                        ),
                                        Color32::WHITE,
                                    );
                                    drew_img = true;
                                }
                            }
                        }

                        if !drew_img {
                            ui.painter().rect_filled(
                                thumb_rect,
                                CornerRadius {
                                    nw: 10,
                                    ne: 10,
                                    sw: 0,
                                    se: 0,
                                },
                                Color32::from_rgb(20, 29, 40),
                            );
                            ui.painter().text(
                                thumb_rect.center(),
                                Align2::CENTER_CENTER,
                                if is_video { "🎬 Vídeo" } else { "📷 Foto" },
                                egui::FontId::proportional(14.0),
                                Color32::from_white_alpha(200),
                            );
                        }

                        if is_video {
                            let badge = Rect::from_min_size(
                                egui::pos2(rect.left() + 8.0, rect.top() + 8.0),
                                Vec2::new(56.0, 20.0),
                            );
                            ui.painter().rect_filled(
                                badge,
                                CornerRadius::same(10),
                                Color32::from_black_alpha(170),
                            );
                            ui.painter().text(
                                badge.center(),
                                Align2::CENTER_CENTER,
                                "▶ Vídeo",
                                egui::FontId::proportional(10.5),
                                Color32::WHITE,
                            );
                        }

                        let cname = chat_display_name(app, &msg.chat);
                        let cname_short: String = cname.chars().take(20).collect();
                        ui.painter().text(
                            egui::pos2(rect.left() + 8.0, rect.bottom() - 25.0),
                            Align2::LEFT_CENTER,
                            cname_short,
                            egui::FontId::proportional(11.5),
                            palette.text,
                        );
                        ui.painter().text(
                            egui::pos2(rect.left() + 8.0, rect.bottom() - 10.0),
                            Align2::LEFT_CENTER,
                            format_hub_time(msg.timestamp),
                            egui::FontId::proportional(10.0),
                            palette.secondary,
                        );

                        ui.painter().rect_stroke(
                            rect,
                            CornerRadius::same(10),
                            Stroke::new(
                                1.0,
                                if resp.hovered() {
                                    palette.accent
                                } else {
                                    palette.outline
                                },
                            ),
                            egui::StrokeKind::Inside,
                        );

                        if resp
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text("Abrir conversa desta mídia")
                            .clicked()
                        {
                            app.actions.push(Action::Open(Page::Chats));
                            app.actions.push(Action::OpenChat(msg.chat.clone()));
                        }
                    }
                });
                ui.add_space(gap);
            }
        });
}

fn draw_documents_table(app: &mut App, ui: &mut egui::Ui, items: &[Message], needle: &str) {
    let palette = app.palette;

    let docs: Vec<&Message> = items
        .iter()
        .filter(|m| matches!(m.content, Content::Document { .. }))
        .filter(|m| {
            if needle.is_empty() {
                return true;
            }
            let chat_name = chat_display_name(app, &m.chat).to_lowercase();
            let summary = m.content.summary().to_lowercase();
            chat_name.contains(needle) || summary.contains(needle)
        })
        .collect();

    if docs.is_empty() {
        ui.vertical_centered(|ui| {
            ui.add_space(80.0);
            ui.label(
                egui::RichText::new("Nenhum documento encontrado.")
                    .size(14.5)
                    .color(palette.secondary),
            );
        });
        return;
    }

    let total_w = ui.available_width();
    let col1 = total_w * 0.44;
    let col2 = total_w * 0.24;

    // Table header
    ui.horizontal(|ui| {
        ui.allocate_ui(Vec2::new(col1, 22.0), |ui| {
            ui.label(
                egui::RichText::new("Documento")
                    .strong()
                    .size(12.0)
                    .color(palette.secondary),
            );
        });
        ui.allocate_ui(Vec2::new(col2, 22.0), |ui| {
            ui.label(
                egui::RichText::new("Detalhes")
                    .strong()
                    .size(12.0)
                    .color(palette.secondary),
            );
        });
        ui.label(
            egui::RichText::new("Enviado por")
                .strong()
                .size(12.0)
                .color(palette.secondary),
        );
    });
    ui.separator();

    egui::ScrollArea::vertical()
        .id_salt("media_hub_docs")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for msg in &docs {
                let Content::Document {
                    file_name,
                    media,
                    pages,
                    ..
                } = &msg.content
                else {
                    continue;
                };
                let (rect, resp) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 56.0), Sense::hover());
                if resp.hovered() {
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(8), palette.surface_hover);
                }

                let cname = chat_display_name(app, &msg.chat);
                let name_clip: String = file_name.chars().take(44).collect();
                ui.painter().text(
                    egui::pos2(rect.left() + 10.0, rect.top() + 20.0),
                    Align2::LEFT_CENTER,
                    format!("📄 {name_clip}"),
                    egui::FontId::proportional(13.5),
                    palette.text,
                );
                let size_str = format_bytes(media.size);
                let page_str = pages
                    .map(|p| format!(" · {p} pág."))
                    .unwrap_or_default();
                ui.painter().text(
                    egui::pos2(rect.left() + 10.0, rect.top() + 39.0),
                    Align2::LEFT_CENTER,
                    format!("{}{}", media.mime, page_str),
                    egui::FontId::proportional(11.0),
                    palette.secondary,
                );

                ui.painter().text(
                    egui::pos2(rect.left() + col1 + 8.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    if size_str.is_empty() { "—" } else { &size_str },
                    egui::FontId::proportional(12.0),
                    palette.secondary,
                );

                let sender_x = rect.left() + col1 + col2 + 8.0;
                let cname_clip: String = cname.chars().take(28).collect();
                ui.painter().text(
                    egui::pos2(sender_x, rect.top() + 20.0),
                    Align2::LEFT_CENTER,
                    cname_clip,
                    egui::FontId::proportional(12.5),
                    palette.text,
                );
                ui.painter().text(
                    egui::pos2(sender_x, rect.top() + 39.0),
                    Align2::LEFT_CENTER,
                    format_hub_time(msg.timestamp),
                    egui::FontId::proportional(11.0),
                    palette.secondary,
                );

                // Action buttons on far right
                let chat_btn = Rect::from_center_size(
                    egui::pos2(rect.right() - 22.0, rect.center().y),
                    Vec2::splat(28.0),
                );
                let chat_resp = ui
                    .interact(
                        chat_btn,
                        egui::Id::new(("mh_doc_chat", &msg.id)),
                        Sense::click(),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text("Ir para a conversa");
                ui.painter().text(
                    chat_btn.center(),
                    Align2::CENTER_CENTER,
                    "💬",
                    egui::FontId::proportional(13.5),
                    if chat_resp.hovered() {
                        palette.accent
                    } else {
                        palette.secondary
                    },
                );
                if chat_resp.clicked() {
                    app.actions.push(Action::Open(Page::Chats));
                    app.actions.push(Action::OpenChat(msg.chat.clone()));
                }

                if let Some(p) = &media.path {
                    let open_btn = Rect::from_center_size(
                        egui::pos2(rect.right() - 56.0, rect.center().y),
                        Vec2::splat(28.0),
                    );
                    let open_resp = ui
                        .interact(
                            open_btn,
                            egui::Id::new(("mh_doc_open", &msg.id)),
                            Sense::click(),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text("Abrir documento");
                    ui.painter().text(
                        open_btn.center(),
                        Align2::CENTER_CENTER,
                        "↗",
                        egui::FontId::proportional(15.0),
                        if open_resp.hovered() {
                            palette.accent
                        } else {
                            palette.text
                        },
                    );
                    if open_resp.clicked() {
                        app.actions.push(Action::OpenFile(p.clone()));
                    }
                }

                ui.painter().line_segment(
                    [
                        egui::pos2(rect.left(), rect.bottom()),
                        egui::pos2(rect.right(), rect.bottom()),
                    ],
                    Stroke::new(0.5, palette.outline),
                );
            }
        });
}

fn draw_links_table(app: &mut App, ui: &mut egui::Ui, items: &[Message], needle: &str) {
    let palette = app.palette;

    let link_rows: Vec<(&Message, String, String, String)> = items
        .iter()
        .filter_map(|m| {
            let Content::Text { text, preview } = &m.content else {
                return None;
            };
            let url = preview
                .as_ref()
                .map(|p| p.url.clone())
                .or_else(|| m.content.web_links().into_iter().next().map(|(u, _)| u))?;
            let title = preview
                .as_ref()
                .and_then(|p| p.title.clone())
                .filter(|t| !t.trim().is_empty())
                .unwrap_or_else(|| url.clone());
            if !needle.is_empty() {
                let cname = chat_display_name(app, &m.chat).to_lowercase();
                if !url.to_lowercase().contains(needle)
                    && !title.to_lowercase().contains(needle)
                    && !text.to_lowercase().contains(needle)
                    && !cname.contains(needle)
                {
                    return None;
                }
            }
            Some((m, url, title, text.clone()))
        })
        .collect();

    if link_rows.is_empty() {
        ui.vertical_centered(|ui| {
            ui.add_space(80.0);
            ui.label(
                egui::RichText::new("Nenhum link encontrado.")
                    .size(14.5)
                    .color(palette.secondary),
            );
        });
        return;
    }

    let total_w = ui.available_width();
    let col1 = total_w * 0.40;
    let col2 = total_w * 0.30;

    // 3-Column Header matching WhatsApp Web screenshot: Link | Mensagem | Enviado por
    ui.horizontal(|ui| {
        ui.allocate_ui(Vec2::new(col1, 22.0), |ui| {
            ui.label(
                egui::RichText::new("Link")
                    .strong()
                    .size(12.0)
                    .color(palette.secondary),
            );
        });
        ui.allocate_ui(Vec2::new(col2, 22.0), |ui| {
            ui.label(
                egui::RichText::new("Mensagem")
                    .strong()
                    .size(12.0)
                    .color(palette.secondary),
            );
        });
        ui.label(
            egui::RichText::new("Enviado por")
                .strong()
                .size(12.0)
                .color(palette.secondary),
        );
    });
    ui.separator();

    egui::ScrollArea::vertical()
        .id_salt("media_hub_links")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for (msg, url, title, text) in &link_rows {
                let (rect, resp) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 60.0), Sense::hover());
                if resp.hovered() {
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(8), palette.surface_hover);
                }

                // Column 1: Link badge + Title + Domain
                let icon_rect = Rect::from_center_size(
                    egui::pos2(rect.left() + 22.0, rect.center().y),
                    Vec2::splat(34.0),
                );
                ui.painter().rect_filled(
                    icon_rect,
                    CornerRadius::same(8),
                    palette.surface_active,
                );
                ui.painter().text(
                    icon_rect.center(),
                    Align2::CENTER_CENTER,
                    "🔗",
                    egui::FontId::proportional(14.0),
                    palette.text,
                );

                let title_clip: String = title.chars().take(42).collect();
                ui.painter().text(
                    egui::pos2(rect.left() + 48.0, rect.top() + 21.0),
                    Align2::LEFT_CENTER,
                    title_clip,
                    egui::FontId::proportional(13.0),
                    palette.text,
                );
                ui.painter().text(
                    egui::pos2(rect.left() + 48.0, rect.top() + 41.0),
                    Align2::LEFT_CENTER,
                    domain_of(url),
                    egui::FontId::proportional(11.5),
                    palette.secondary,
                );

                // Column 2: Message snippet
                let single_line = text.replace('\n', " ");
                let snippet: String = single_line.chars().take(42).collect();
                let snippet_fmt = if single_line.chars().count() > 42 {
                    format!("\"{snippet}…\"")
                } else {
                    format!("\"{snippet}\"")
                };
                ui.painter().text(
                    egui::pos2(rect.left() + col1 + 8.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    snippet_fmt,
                    egui::FontId::proportional(12.0),
                    palette.secondary,
                );

                // Column 3: Sender / Chat + Timestamp + Actions
                let sender_x = rect.left() + col1 + col2 + 8.0;
                let cname = chat_display_name(app, &msg.chat);
                let av_rect = Rect::from_center_size(
                    egui::pos2(sender_x + 14.0, rect.center().y),
                    Vec2::splat(28.0),
                );
                let picture = app.avatar(&msg.chat);
                let mut av_ui = ui.new_child(egui::UiBuilder::new().max_rect(av_rect));
                super::widgets::avatar(
                    &mut av_ui,
                    &palette,
                    &cname,
                    &msg.chat,
                    28.0,
                    picture.as_deref(),
                );

                let cname_clip: String = cname.chars().take(24).collect();
                ui.painter().text(
                    egui::pos2(sender_x + 36.0, rect.top() + 21.0),
                    Align2::LEFT_CENTER,
                    cname_clip,
                    egui::FontId::proportional(12.5),
                    palette.text,
                );
                ui.painter().text(
                    egui::pos2(sender_x + 36.0, rect.top() + 41.0),
                    Align2::LEFT_CENTER,
                    format_hub_time(msg.timestamp),
                    egui::FontId::proportional(11.0),
                    palette.secondary,
                );

                // Open URL button (↗)
                let open_btn = Rect::from_center_size(
                    egui::pos2(rect.right() - 56.0, rect.center().y),
                    Vec2::splat(28.0),
                );
                let open_resp = ui
                    .interact(
                        open_btn,
                        egui::Id::new(("mh_link_open", &msg.id)),
                        Sense::click(),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(format!("Abrir link: {url}"));
                ui.painter().text(
                    open_btn.center(),
                    Align2::CENTER_CENTER,
                    "↗",
                    egui::FontId::proportional(15.0),
                    if open_resp.hovered() {
                        palette.accent
                    } else {
                        palette.text
                    },
                );
                if open_resp.clicked() {
                    app.actions.push(Action::OpenUrl(url.clone()));
                }

                // Jump to chat button (💬)
                let chat_btn = Rect::from_center_size(
                    egui::pos2(rect.right() - 22.0, rect.center().y),
                    Vec2::splat(28.0),
                );
                let chat_resp = ui
                    .interact(
                        chat_btn,
                        egui::Id::new(("mh_link_chat", &msg.id)),
                        Sense::click(),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text("Ir para a conversa");
                ui.painter().text(
                    chat_btn.center(),
                    Align2::CENTER_CENTER,
                    "💬",
                    egui::FontId::proportional(13.5),
                    if chat_resp.hovered() {
                        palette.accent
                    } else {
                        palette.secondary
                    },
                );
                if chat_resp.clicked() {
                    app.actions.push(Action::Open(Page::Chats));
                    app.actions.push(Action::OpenChat(msg.chat.clone()));
                }

                ui.painter().line_segment(
                    [
                        egui::pos2(rect.left(), rect.bottom()),
                        egui::pos2(rect.right(), rect.bottom()),
                    ],
                    Stroke::new(0.5, palette.outline),
                );
            }
        });
}
