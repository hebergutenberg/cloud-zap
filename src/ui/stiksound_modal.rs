//! Native Pro Tools Modal (Redesigned, strictly clipped, zero horizontal overflow):
//! 1. StikSound + MyInstants Studio (1:1 512x512 Sticker + 5s/10s Sound creator)
//! 2. Zap Direto (Open WhatsApp chat with any phone number without saving contact)
//! 3. Gerador de Cobrança PIX (Official Banco Central EMV BR Code + formatted card)
//! 4. Editor Visual de Temas (Create/edit custom themes with live chat preview)

use crate::app::App;
use crate::backend::Command;
use crate::model::{Action, ChatId, Page};
use crate::stiksound::{
    MyInstantsItem, STIKSOUND_CHANNELS, STIKSOUND_SAMPLE_RATE, build_stiksound_mp4,
    crop_square_sticker, decode_and_trim_audio_pcm, download_myinstants_audio,
    generate_pix_brcode, normalize_phone_to_jid, search_myinstants,
};
use egui::{
    Color32, ColorImage, CornerRadius, Key, Margin, Rect, Sense, Stroke, TextureHandle,
    TextureOptions, Vec2,
};
use image::DynamicImage;
use std::num::NonZero;
use std::sync::mpsc;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProToolTab {
    #[default]
    StikSound,
    TelegramPack,
    DirectChat,
    PixGenerator,
    ThemeEditor,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StikSoundFormat {
    /// Standard Meta 1:1 MP4 video (512x512 H.264 + AAC) — preserves full square frame.
    #[default]
    VideoSquare,
    /// Meta round video note (`ptv_message`, 512x512 H.264 + AAC).
    VideoNote,
}

pub enum BgResult {
    MyInstantsResults(Result<Vec<MyInstantsItem>, String>),
    AudioDownloaded(Result<(String, Vec<u8>), String>),
    Mp4Built {
        chat: Option<ChatId>,
        format: StikSoundFormat,
        save_dialog: bool,
        result: Result<(Vec<u8>, u32), String>,
    },
}

pub struct ProToolsState {
    pub open: bool,
    pub tab: ProToolTab,

    // --- Tab 1: StikSound + MyInstants ---
    pub source_image: Option<DynamicImage>,
    pub source_image_name: String,
    pub pan_x: f32,
    pub pan_y: f32,
    pub sticker_png: Option<Vec<u8>>,
    pub sticker_rgba: Option<(u32, u32, Vec<u8>)>,
    pub preview_tex: Option<TextureHandle>,
    pub preview_dirty: bool,
    pub max_duration_secs: u8, // 5 or 10
    pub output_format: StikSoundFormat,
    pub building_mp4: bool,
    pub myinstants_query: String,
    pub myinstants_url: String,
    pub myinstants_results: Vec<MyInstantsItem>,
    pub searching_myinstants: bool,
    pub downloading_audio: bool,
    pub audio_name: Option<String>,
    pub audio_bytes: Option<Vec<u8>>,
    pub preview_audio: Option<(crate::audio::Output, rodio::Player)>,
    pub status_msg: Option<String>,
    bg_tx: mpsc::Sender<BgResult>,
    bg_rx: mpsc::Receiver<BgResult>,

    // --- Tab 2: Zap Direto ---
    pub direct_phone: String,
    pub direct_initial_msg: String,

    // --- Tab 3: Cobrança PIX ---
    pub pix_key: String,
    pub pix_name: String,
    pub pix_city: String,
    pub pix_amount: String,
    pub pix_description: String,
    pub pix_generated: Option<String>,

    // --- Tab 4: Editor Visual de Temas ---
    pub theme_name: String,
    pub theme_dark: bool,
    pub theme_window: [u8; 3],
    pub theme_panel: [u8; 3],
    pub theme_accent: [u8; 3],
    pub theme_chat: [u8; 3],
    pub theme_bubble_in: [u8; 3],
    pub theme_bubble_out: [u8; 3],
    pub theme_text: [u8; 3],

    // --- Tab 5: Telegram Pack ---
    pub sched_text: String,
    pub sched_custom_mins: String,
    pub sched_recurrence: crate::telegram_pack::Recurrence,
    pub new_folder_name: String,
    pub new_folder_icon: String,
    pub new_folder_direct: bool,
    pub new_folder_groups: bool,
    pub new_folder_unread: bool,
    pub new_folder_no_muted: bool,
    pub note_chat: Option<ChatId>,
    pub note_draft: String,

    // --- Popups leves: Calendário (Pular para Data) & Espiar Conversa ---
    pub date_picker_open: bool,
    pub date_filter: String,
    pub peek_chat: Option<ChatId>,
    /// Optional sender filter inside group chat search (`None` = all, `Some("__me__")` = You, `Some(jid)` = member).
    pub search_member_filter: Option<String>,
    /// When true in the Forward dialog, re-sends text/cached media without the "Forwarded" badge or caption.
    pub forward_clean: bool,
}

impl Default for ProToolsState {
    fn default() -> Self {
        let (bg_tx, bg_rx) = mpsc::channel();
        Self {
            open: false,
            tab: ProToolTab::StikSound,
            source_image: None,
            source_image_name: String::new(),
            pan_x: 0.0,
            pan_y: 0.0,
            sticker_png: None,
            sticker_rgba: None,
            preview_tex: None,
            preview_dirty: false,
            max_duration_secs: 10,
            output_format: StikSoundFormat::VideoSquare,
            building_mp4: false,
            myinstants_query: String::new(),
            myinstants_url: String::new(),
            myinstants_results: Vec::new(),
            searching_myinstants: false,
            downloading_audio: false,
            audio_name: None,
            audio_bytes: None,
            preview_audio: None,
            status_msg: None,
            bg_tx,
            bg_rx,
            direct_phone: String::new(),
            direct_initial_msg: String::new(),
            pix_key: String::new(),
            pix_name: String::new(),
            pix_city: "SAO PAULO".to_owned(),
            pix_amount: String::new(),
            pix_description: String::new(),
            pix_generated: None,
            theme_name: "Meu Tema Cloud Zap".to_owned(),
            theme_dark: true,
            theme_window: [0x0b, 0x12, 0x20],
            theme_panel: [0x10, 0x19, 0x29],
            theme_accent: [0x38, 0xbd, 0xf8],
            theme_chat: [0x09, 0x0f, 0x1c],
            theme_bubble_in: [0x16, 0x22, 0x38],
            theme_bubble_out: [0x03, 0x69, 0xa1],
            theme_text: [0xf1, 0xf5, 0xf9],
            sched_text: String::new(),
            sched_custom_mins: "30".to_owned(),
            sched_recurrence: crate::telegram_pack::Recurrence::Once,
            new_folder_name: String::new(),
            new_folder_icon: "📁".to_owned(),
            new_folder_direct: true,
            new_folder_groups: true,
            new_folder_unread: false,
            new_folder_no_muted: false,
            note_chat: None,
            note_draft: String::new(),
            date_picker_open: false,
            date_filter: String::new(),
            peek_chat: None,
            search_member_filter: None,
            forward_clean: false,
        }
    }
}

impl ProToolsState {
    pub fn open_tab(&mut self, tab: ProToolTab) {
        self.open = true;
        self.tab = tab;
    }

    pub fn stop_audio_preview(&mut self) {
        if let Some((_, player)) = self.preview_audio.take() {
            player.stop();
        }
    }

    pub fn is_preview_playing(&mut self) -> bool {
        if let Some((_, player)) = &self.preview_audio {
            if player.empty() {
                self.preview_audio = None;
                return false;
            }
            return true;
        }
        false
    }

    pub fn play_audio_preview(&mut self) {
        self.stop_audio_preview();
        let Some(bytes) = &self.audio_bytes else {
            return;
        };
        let (pcm, secs) = match decode_and_trim_audio_pcm(bytes, self.max_duration_secs) {
            Ok(v) => v,
            Err(err) => {
                self.status_msg = Some(err);
                return;
            }
        };
        let output = match crate::audio::open_output(None) {
            Ok(out) => out,
            Err(err) => {
                self.status_msg = Some(format!("Não foi possível abrir o dispositivo de áudio: {err}"));
                return;
            }
        };
        let player = rodio::Player::connect_new(output.mixer());
        let samples_f32: Vec<f32> = pcm.into_iter().map(|s| (s as f32) / 32768.0).collect();
        let channels = NonZero::new(STIKSOUND_CHANNELS).expect("2 channels");
        let rate = NonZero::new(STIKSOUND_SAMPLE_RATE).expect("44.1 kHz");
        let buffer = rodio::buffer::SamplesBuffer::new(channels, rate, samples_f32);
        player.append(buffer);
        player.play();
        self.preview_audio = Some((output, player));
        self.status_msg = Some(format!("▶ Tocando prévia ({secs:.1}s)..."));
    }

    fn poll(&mut self, ctx: &egui::Context) -> Option<BgResult> {
        let mut ready_mp4 = None;
        while let Ok(res) = self.bg_rx.try_recv() {
            match res {
                BgResult::MyInstantsResults(Ok(list)) => {
                    self.searching_myinstants = false;
                    self.status_msg = Some(format!(
                        "{} som(ns) encontrado(s) no MyInstants.",
                        list.len()
                    ));
                    self.myinstants_results = list;
                }
                BgResult::MyInstantsResults(Err(err)) => {
                    self.searching_myinstants = false;
                    self.status_msg = Some(err);
                }
                BgResult::AudioDownloaded(Ok((title, bytes))) => {
                    self.stop_audio_preview();
                    self.downloading_audio = false;
                    self.status_msg = Some(format!(
                        "✔ Som \"{}\" pronto ({:.1} KB).",
                        title,
                        bytes.len() as f32 / 1024.0
                    ));
                    self.audio_name = Some(format!("{title}.mp3"));
                    self.audio_bytes = Some(bytes);
                }
                BgResult::AudioDownloaded(Err(err)) => {
                    self.downloading_audio = false;
                    self.status_msg = Some(err);
                }
                mp4 @ BgResult::Mp4Built { .. } => {
                    self.building_mp4 = false;
                    ready_mp4 = Some(mp4);
                }
            }
        }

        if self.preview_dirty {
            self.preview_dirty = false;
            if let Some(img) = &self.source_image {
                if let Ok((png, w, h, rgba)) = crop_square_sticker(img, self.pan_x, self.pan_y) {
                    let color_img =
                        ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
                    self.preview_tex = Some(ctx.load_texture(
                        "stiksound-preview",
                        color_img,
                        TextureOptions::LINEAR,
                    ));
                    self.sticker_png = Some(png);
                    self.sticker_rgba = Some((w, h, rgba));
                }
            }
        }
        ready_mp4
    }
}

fn pick_sticker_image(app: &mut App) {
    if let Some(path) = rfd::FileDialog::new()
        .add_filter("Imagens", &["png", "jpg", "jpeg", "webp", "gif"])
        .pick_file()
    {
        // Enforce safe image bounds (<= 8000x8000 px, <= 256 MiB alloc) per StikSound #6
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(8000);
        limits.max_image_height = Some(8000);
        limits.max_alloc = Some(256 * 1024 * 1024);

        let loaded = image::ImageReader::open(&path)
            .map_err(|e| e.to_string())
            .and_then(|mut r| {
                r.limits(limits);
                r.decode().map_err(|e| e.to_string())
            });
        match loaded {
            Ok(img) => {
                app.pro_tools.source_image_name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("sticker.png")
                    .to_owned();
                app.pro_tools.source_image = Some(img);
                app.pro_tools.pan_x = 0.0;
                app.pro_tools.pan_y = 0.0;
                app.pro_tools.preview_dirty = true;
            }
            Err(e) => {
                app.pro_tools.status_msg = Some(format!("Imagem recusada ou inválida: {e}"));
            }
        }
    }
}

pub fn show(app: &mut App, ctx: &egui::Context) {
    show_date_picker(app, ctx);
    show_peek_modal(app, ctx);
    if !app.pro_tools.open {
        return;
    }
    let ready_mp4 = app.pro_tools.poll(ctx);

    let mut close = false;
    if let Some(BgResult::Mp4Built {
        chat,
        format,
        save_dialog,
        result,
    }) = ready_mp4
    {
        match result {
            Ok((mp4_bytes, secs)) => {
                if save_dialog {
                    if let Some(dest) = rfd::FileDialog::new()
                        .set_file_name("stiksound-512x512.mp4")
                        .save_file()
                    {
                        if std::fs::write(&dest, &mp4_bytes).is_ok() {
                            app.toast("StikSound MP4 512×512 salvo com sucesso!");
                            app.pro_tools.status_msg = Some(format!(
                                "✔ MP4 salvo ({:.1} KB, {secs}s).",
                                mp4_bytes.len() as f32 / 1024.0
                            ));
                        }
                    }
                } else if let Some(chat) = chat {
                    let dir = app.dirs.cache.join("stiksound");
                    let _ = std::fs::create_dir_all(&dir);
                    let ts = crate::util::now();
                    let mp4_path = dir.join(format!("stiksound-{ts}.mp4"));
                    if std::fs::write(&mp4_path, &mp4_bytes).is_ok() {
                        match format {
                            StikSoundFormat::VideoSquare => {
                                app.backend.send(Command::SendFiles {
                                    chat,
                                    paths: vec![mp4_path],
                                    documents: false,
                                    view_once: false,
                                    caption: None,
                                    mentions: Vec::new(),
                                    quoting: None,
                                });
                                app.toast("StikSound (MP4 1:1) enviado na conversa!");
                            }
                            StikSoundFormat::VideoNote => {
                                app.backend.send(Command::SendVideoNote {
                                    chat,
                                    path: mp4_path,
                                    quoting: None,
                                });
                                app.toast("StikSound (Nota de Vídeo PTV) enviado na conversa!");
                            }
                        }
                        close = true;
                    } else {
                        app.pro_tools.status_msg =
                            Some("Erro ao salvar MP4 temporário para envio.".to_owned());
                    }
                }
            }
            Err(err) => {
                app.pro_tools.status_msg = Some(format!("Erro ao gerar MP4: {err}"));
            }
        }
    }

    ctx.input(|i| {
        if i.key_pressed(Key::Escape) {
            close = true;
        }
    });

    let palette = app.palette;
    let screen = ctx.content_rect();

    egui::Area::new(egui::Id::new("cloud_zap_pro_tools_modal"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (bg_rect, bg_resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter()
                .rect_filled(bg_rect, 0.0, Color32::from_black_alpha(185));

            let panel_size = Vec2::new(
                (screen.width() - 64.0).clamp(560.0, 780.0),
                (screen.height() - 64.0).clamp(470.0, 545.0),
            );
            let panel_rect = Rect::from_center_size(screen.center(), panel_size);

            if bg_resp.clicked() {
                if let Some(pos) = bg_resp.interact_pointer_pos() {
                    if !panel_rect.contains(pos) {
                        close = true;
                    }
                }
            }

            ui.painter()
                .rect_filled(panel_rect, CornerRadius::same(16), palette.window);
            ui.painter().rect_stroke(
                panel_rect,
                CornerRadius::same(16),
                Stroke::new(1.0, palette.outline),
                egui::StrokeKind::Inside,
            );

            let inner = panel_rect.shrink(18.0);
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
            child.set_clip_rect(inner);
            child.set_max_width(inner.width());

            // Top bar: segmented pill tabs on left + clean "✕" button on right
            child.horizontal(|ui| {
                egui::Frame::NONE
                    .fill(palette.surface)
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(6, 4))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui.selectable_value(
                            &mut app.pro_tools.tab,
                            ProToolTab::StikSound,
                            "🎵 StikSound",
                        );
                        ui.selectable_value(
                            &mut app.pro_tools.tab,
                            ProToolTab::TelegramPack,
                            "⏰ Agendar & Notas",
                        );
                        ui.selectable_value(
                            &mut app.pro_tools.tab,
                            ProToolTab::DirectChat,
                            "📱 Zap Direto",
                        );
                        ui.selectable_value(
                            &mut app.pro_tools.tab,
                            ProToolTab::PixGenerator,
                            "💠 Cobrança PIX",
                        );
                        ui.selectable_value(
                            &mut app.pro_tools.tab,
                            ProToolTab::ThemeEditor,
                            "🎨 Criar Tema",
                        );
                    });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(egui::Button::new("  ✕  ").corner_radius(CornerRadius::same(8)))
                        .on_hover_text("Fechar (Esc)")
                        .clicked()
                    {
                        close = true;
                    }
                });
            });

            child.add_space(10.0);

            match app.pro_tools.tab {
                ProToolTab::StikSound => show_stiksound_tab(app, &mut child, ctx, &mut close),
                ProToolTab::TelegramPack => show_telegram_pack_tab(app, &mut child, &mut close),
                ProToolTab::DirectChat => show_direct_chat_tab(app, &mut child, &mut close),
                ProToolTab::PixGenerator => show_pix_tab(app, &mut child, &mut close),
                ProToolTab::ThemeEditor => show_theme_editor_tab(app, &mut child, &mut close),
            }
        });

    if close {
        app.pro_tools.stop_audio_preview();
        app.pro_tools.open = false;
    }
}

/// Jump-to-Date popup opened by clicking any date chip inside a conversation.
fn show_date_picker(app: &mut App, ctx: &egui::Context) {
    if !app.pro_tools.date_picker_open {
        return;
    }
    let Some(chat_id) = app.open_chat.clone() else {
        app.pro_tools.date_picker_open = false;
        return;
    };
    let mut close = false;
    ctx.input(|i| {
        if i.key_pressed(Key::Escape) {
            close = true;
        }
    });

    // Collect distinct days (newest first) with first message id & message count.
    let mut days: Vec<(String, String, usize)> = Vec::new();
    if let Some(conv) = app.conversations.get(&chat_id) {
        let mut last_key = None;
        for msg in &conv.messages {
            let key = crate::util::day_key(msg.timestamp);
            if last_key != Some(key) {
                last_key = Some(key);
                let label = crate::util::day_label(app.locale, msg.timestamp);
                days.push((label, msg.id.clone(), 1));
            } else if let Some(last) = days.last_mut() {
                last.2 += 1;
            }
        }
    }
    days.reverse();

    let palette = app.palette;
    let screen = ctx.content_rect();
    egui::Area::new(egui::Id::new("cloud_zap_date_picker"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (bg, bg_resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter()
                .rect_filled(bg, 0.0, Color32::from_black_alpha(150));
            let panel_rect = Rect::from_center_size(screen.center(), Vec2::new(340.0, 380.0));
            if bg_resp.clicked()
                && bg_resp
                    .interact_pointer_pos()
                    .is_some_and(|p| !panel_rect.contains(p))
            {
                close = true;
            }
            ui.painter()
                .rect_filled(panel_rect, CornerRadius::same(14), palette.window);
            ui.painter().rect_stroke(
                panel_rect,
                CornerRadius::same(14),
                Stroke::new(1.0, palette.outline),
                egui::StrokeKind::Inside,
            );
            let inner = panel_rect.shrink(14.0);
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
            child.set_clip_rect(inner);
            child.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("📅 Pular para Data")
                        .strong()
                        .size(14.0)
                        .color(palette.text),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("✕").clicked() {
                        close = true;
                    }
                });
            });
            child.add_space(6.0);
            child.add(
                egui::TextEdit::singleline(&mut app.pro_tools.date_filter)
                    .hint_text("Filtrar data (ex.: novembro, ontem, 28)...")
                    .desired_width(inner.width()),
            );
            child.add_space(8.0);
            let q = app.pro_tools.date_filter.trim().to_lowercase();
            egui::ScrollArea::vertical()
                .id_salt("date_picker_list")
                .max_height(280.0)
                .show(&mut child, |ui| {
                    if days.is_empty() {
                        ui.label(
                            egui::RichText::new("Nenhuma data carregada nesta conversa.")
                                .color(palette.secondary),
                        );
                    }
                    for (label, first_id, count) in &days {
                        if !q.is_empty() && !label.to_lowercase().contains(&q) {
                            continue;
                        }
                        if ui
                            .add_sized(
                                Vec2::new(inner.width() - 8.0, 28.0),
                                egui::Button::new(format!("{label}  ({count} msg)")),
                            )
                            .clicked()
                        {
                            app.actions.push(Action::OpenMessage {
                                chat: chat_id.clone(),
                                message: first_id.clone(),
                            });
                            close = true;
                        }
                    }
                });
        });

    if close {
        app.pro_tools.date_picker_open = false;
    }
}

/// Read-only peek popup showing recent messages of a chat without opening it
/// or sending read receipts.
fn show_peek_modal(app: &mut App, ctx: &egui::Context) {
    let Some(chat_id) = app.pro_tools.peek_chat.clone() else {
        return;
    };
    let mut close = false;
    ctx.input(|i| {
        if i.key_pressed(Key::Escape) {
            close = true;
        }
    });

    let title = app
        .chats
        .iter()
        .find(|c| c.id == chat_id)
        .map(|c| app.chat_title(c))
        .unwrap_or_else(|| chat_id.clone());

    let recent: Vec<(bool, String, String)> = app
        .conversations
        .get(&chat_id)
        .map(|conv| {
            conv.messages
                .iter()
                .rev()
                .take(15)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .map(|m| {
                    let body = match &m.content {
                        crate::model::Content::Text { text, .. } => text.clone(),
                        crate::model::Content::Image { caption, .. } => caption
                            .as_deref()
                            .map(|c| format!("🖼 Foto: {c}"))
                            .unwrap_or_else(|| "🖼 Foto".to_owned()),
                        crate::model::Content::Video { caption, .. } => caption
                            .as_deref()
                            .map(|c| format!("🎬 Vídeo: {c}"))
                            .unwrap_or_else(|| "🎬 Vídeo".to_owned()),
                        crate::model::Content::Audio { .. } => "🎤 Áudio".to_owned(),
                        crate::model::Content::Document { .. } => "📄 Documento".to_owned(),
                        crate::model::Content::Sticker { .. } => "✨ Figurinha".to_owned(),
                        crate::model::Content::Revoked => "🗑 Mensagem apagada".to_owned(),
                        _ => "Mensagem".to_owned(),
                    };
                    let time = crate::telegram_pack::format_local_schedule(m.timestamp);
                    (m.from_me, time, body)
                })
                .collect()
        })
        .unwrap_or_default();

    let palette = app.palette;
    let screen = ctx.content_rect();
    egui::Area::new(egui::Id::new("cloud_zap_peek_modal"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (bg, bg_resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter()
                .rect_filled(bg, 0.0, Color32::from_black_alpha(150));
            let panel_rect = Rect::from_center_size(screen.center(), Vec2::new(460.0, 420.0));
            if bg_resp.clicked()
                && bg_resp
                    .interact_pointer_pos()
                    .is_some_and(|p| !panel_rect.contains(p))
            {
                close = true;
            }
            ui.painter()
                .rect_filled(panel_rect, CornerRadius::same(14), palette.window);
            ui.painter().rect_stroke(
                panel_rect,
                CornerRadius::same(14),
                Stroke::new(1.0, palette.outline),
                egui::StrokeKind::Inside,
            );
            let inner = panel_rect.shrink(14.0);
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
            child.set_clip_rect(inner);
            child.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!("👁 Espiando: {title}"))
                        .strong()
                        .size(14.0)
                        .color(palette.text),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("✕").clicked() {
                        close = true;
                    }
                    if ui.small_button("Abrir conversa").clicked() {
                        app.actions.push(Action::Open(Page::Chats));
                        app.actions.push(Action::OpenChat(chat_id.clone()));
                        close = true;
                    }
                });
            });
            child.label(
                egui::RichText::new("Modo somente leitura — nenhuma confirmação de leitura é enviada.")
                    .size(11.0)
                    .color(palette.secondary),
            );
            child.add_space(8.0);
            egui::ScrollArea::vertical()
                .id_salt("peek_messages_scroll")
                .stick_to_bottom(true)
                .max_height(335.0)
                .show(&mut child, |ui| {
                    if recent.is_empty() {
                        ui.label(
                            egui::RichText::new(
                                "Histórico local ainda não carregado em memória para esta conversa. Clique em \"Abrir conversa\" para carregar.",
                            )
                            .color(palette.secondary),
                        );
                    } else {
                        for (from_me, time, body) in &recent {
                            let bg_bubble = if *from_me {
                                palette.surface_hover
                            } else {
                                palette.surface
                            };
                            egui::Frame::NONE
                                .fill(bg_bubble)
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::symmetric(10, 6))
                                .show(ui, |ui| {
                                    ui.set_width(inner.width() - 28.0);
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "{} • {}",
                                            if *from_me { "Você" } else { &title },
                                            time
                                        ))
                                        .size(10.5)
                                        .color(palette.accent),
                                    );
                                    ui.label(
                                        egui::RichText::new(body)
                                            .size(12.5)
                                            .color(palette.text),
                                    );
                                });
                            ui.add_space(4.0);
                        }
                    }
                });
        });

    if close {
        app.pro_tools.peek_chat = None;
    }
}

fn show_stiksound_tab(
    app: &mut App,
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    close: &mut bool,
) {
    let palette = app.palette;
    let total_w = ui.available_width();
    let gap = 14.0;
    let left_w = ((total_w - gap) * 0.43).floor();
    let right_w = (total_w - gap - left_w).floor();

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;

        // Left Card: 1:1 Image Dropzone
        ui.allocate_ui_with_layout(
            Vec2::new(left_w, 345.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                egui::Frame::NONE
                    .fill(palette.panel)
                    .corner_radius(CornerRadius::same(12))
                    .stroke(Stroke::new(1.0, palette.outline))
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_width(left_w - 24.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("1. Imagem 1:1 (512×512)")
                                    .strong()
                                    .size(13.0)
                                    .color(palette.text),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.small_button("📁 Trocar").clicked() {
                                        pick_sticker_image(app);
                                    }
                                },
                            );
                        });
                        ui.add_space(8.0);

                        let drop_side = (left_w - 28.0).min(215.0);
                        ui.vertical_centered(|ui| {
                            let (rect, resp) =
                                ui.allocate_exact_size(Vec2::splat(drop_side), Sense::click());
                            let fill = if resp.hovered() {
                                palette.surface_hover
                            } else {
                                palette.surface
                            };
                            ui.painter().rect_filled(rect, CornerRadius::same(12), fill);
                            ui.painter().rect_stroke(
                                rect,
                                CornerRadius::same(12),
                                Stroke::new(
                                    1.2,
                                    if resp.hovered() {
                                        palette.accent
                                    } else {
                                        palette.outline
                                    },
                                ),
                                egui::StrokeKind::Inside,
                            );
                            if let Some(tex) = &app.pro_tools.preview_tex {
                                ui.painter().image(
                                    tex.id(),
                                    rect.shrink(4.0),
                                    Rect::from_min_max(
                                        egui::pos2(0.0, 0.0),
                                        egui::pos2(1.0, 1.0),
                                    ),
                                    Color32::WHITE,
                                );
                            } else {
                                ui.painter().text(
                                    rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    "Clique aqui para escolher\nPNG • JPG • WebP • GIF\n(512×512 1:1)",
                                    egui::FontId::proportional(12.5),
                                    palette.secondary,
                                );
                            }
                            if resp
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .clicked()
                            {
                                pick_sticker_image(app);
                            }
                        });

                        if app.pro_tools.source_image.is_some() {
                            ui.add_space(8.0);
                            let mut changed = false;
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new("X:").size(11.5));
                                changed |= ui
                                    .add(
                                        egui::Slider::new(&mut app.pro_tools.pan_x, -1.0..=1.0)
                                            .show_value(false),
                                    )
                                    .changed();
                                ui.label(egui::RichText::new("Y:").size(11.5));
                                changed |= ui
                                    .add(
                                        egui::Slider::new(&mut app.pro_tools.pan_y, -1.0..=1.0)
                                            .show_value(false),
                                    )
                                    .changed();
                            });
                            if changed {
                                app.pro_tools.preview_dirty = true;
                            }
                        }
                    });
            },
        );

        // Right Card: MyInstants & Audio
        ui.allocate_ui_with_layout(
            Vec2::new(right_w, 345.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                egui::Frame::NONE
                    .fill(palette.panel)
                    .corner_radius(CornerRadius::same(12))
                    .stroke(Stroke::new(1.0, palette.outline))
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        let inner_w = right_w - 24.0;
                        ui.set_width(inner_w);

                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("2. Som")
                                    .strong()
                                    .size(13.0)
                                    .color(palette.text),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.small_button("📁 Local").clicked() {
                                        if let Some(path) = rfd::FileDialog::new()
                                            .add_filter(
                                                "Áudio",
                                                &["mp3", "wav", "ogg", "m4a", "aac"],
                                            )
                                            .pick_file()
                                        {
                                            if let Ok(bytes) = std::fs::read(&path) {
                                                let name = path
                                                    .file_name()
                                                    .and_then(|n| n.to_str())
                                                    .unwrap_or("som.mp3")
                                                    .to_owned();
                                                app.pro_tools.status_msg = Some(format!(
                                                    "✔ Áudio local \"{}\" carregado ({:.1} KB).",
                                                    name,
                                                    bytes.len() as f32 / 1024.0
                                                ));
                                                app.pro_tools.audio_name = Some(name);
                                                app.pro_tools.audio_bytes = Some(bytes);
                                            }
                                        }
                                    }
                                    ui.selectable_value(
                                        &mut app.pro_tools.max_duration_secs,
                                        10,
                                        "10s",
                                    );
                                    ui.selectable_value(
                                        &mut app.pro_tools.max_duration_secs,
                                        5,
                                        "5s",
                                    );
                                },
                            );
                        });

                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            let input_w = (inner_w - 76.0).max(120.0);
                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut app.pro_tools.myinstants_query)
                                    .hint_text("Buscar no MyInstants (ex.: cavalo, pare)...")
                                    .desired_width(input_w),
                            );
                            let enter =
                                resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                            let can_search = !app.pro_tools.searching_myinstants
                                && !app.pro_tools.myinstants_query.trim().is_empty();
                            if ui
                                .add_enabled(can_search, egui::Button::new("Buscar"))
                                .clicked()
                                || (enter && can_search)
                            {
                                app.pro_tools.searching_myinstants = true;
                                let q = app.pro_tools.myinstants_query.clone();
                                let tx = app.pro_tools.bg_tx.clone();
                                let repaint_ctx = ctx.clone();
                                std::thread::spawn(move || {
                                    let _ =
                                        tx.send(BgResult::MyInstantsResults(search_myinstants(&q)));
                                    repaint_ctx.request_repaint();
                                });
                            }
                        });

                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            let input_w = (inner_w - 76.0).max(120.0);
                            ui.add(
                                egui::TextEdit::singleline(&mut app.pro_tools.myinstants_url)
                                    .hint_text("Ou cole link https://www.myinstants.com/...")
                                    .desired_width(input_w),
                            );
                            let can_dl = !app.pro_tools.downloading_audio
                                && !app.pro_tools.myinstants_url.trim().is_empty();
                            if ui
                                .add_enabled(can_dl, egui::Button::new("Baixar"))
                                .clicked()
                            {
                                app.pro_tools.downloading_audio = true;
                                let url = app.pro_tools.myinstants_url.clone();
                                let tx = app.pro_tools.bg_tx.clone();
                                let repaint_ctx = ctx.clone();
                                std::thread::spawn(move || {
                                    let _ = tx.send(BgResult::AudioDownloaded(
                                        download_myinstants_audio(&url),
                                    ));
                                    repaint_ctx.request_repaint();
                                });
                            }
                        });

                        ui.add_space(8.0);
                        // Results list box
                        egui::Frame::NONE
                            .fill(palette.surface)
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::same(8))
                            .show(ui, |ui| {
                                ui.set_width(inner_w - 16.0);
                                ui.set_min_height(150.0);
                                if app.pro_tools.searching_myinstants {
                                    ui.horizontal(|ui| {
                                        ui.spinner();
                                        ui.label("Buscando no MyInstants Brasil...");
                                    });
                                } else if app.pro_tools.myinstants_results.is_empty() {
                                    ui.vertical_centered(|ui| {
                                        ui.add_space(45.0);
                                        ui.label(
                                            egui::RichText::new(
                                                "Digite um meme acima (ex.: \"cavalo\", \"ratinho\", \"pare\")\npara listar sons direto do MyInstants Brasil.",
                                            )
                                            .size(12.0)
                                            .color(palette.secondary),
                                        );
                                    });
                                } else {
                                    egui::ScrollArea::vertical()
                                        .id_salt("myinstants_results_scroll")
                                        .max_height(150.0)
                                        .show(ui, |ui| {
                                            for item in app.pro_tools.myinstants_results.clone() {
                                                ui.horizontal(|ui| {
                                                    if ui.small_button("▶ Usar").clicked() {
                                                        app.pro_tools.downloading_audio = true;
                                                        let url = item.mp3_url.clone();
                                                        let tx = app.pro_tools.bg_tx.clone();
                                                        let repaint_ctx = ctx.clone();
                                                        std::thread::spawn(move || {
                                                            let _ = tx.send(
                                                                BgResult::AudioDownloaded(
                                                                    download_myinstants_audio(&url),
                                                                ),
                                                            );
                                                            repaint_ctx.request_repaint();
                                                        });
                                                    }
                                                    ui.label(
                                                        egui::RichText::new(&item.title)
                                                            .size(12.5)
                                                            .color(palette.text),
                                                    );
                                                });
                                            }
                                        });
                                }
                            });

                        if let Some(name) = app.pro_tools.audio_name.clone() {
                            ui.add_space(6.0);
                            let playing = app.pro_tools.is_preview_playing();
                            if playing {
                                ctx.request_repaint_after(std::time::Duration::from_millis(200));
                            }
                            ui.horizontal(|ui| {
                                let preview_label = if playing { "⏹ Parar" } else { "▶ Ouvir" };
                                if ui.small_button(preview_label).clicked() {
                                    if playing {
                                        app.pro_tools.stop_audio_preview();
                                    } else {
                                        app.pro_tools.play_audio_preview();
                                    }
                                }
                                ui.label(
                                    egui::RichText::new(format!(
                                        "✔ {} (máx. {}s)",
                                        name, app.pro_tools.max_duration_secs
                                    ))
                                    .strong()
                                    .size(12.0)
                                    .color(palette.accent),
                                );
                            });
                        }
                    });
            },
        );
    });

    ui.add_space(10.0);

    // Bottom action bar inside a clean surface strip (2 tidy rows: Meta format selector + actions)
    egui::Frame::NONE
        .fill(palette.surface)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(total_w - 24.0);
            let has_chat = app.open_chat.is_some();
            let has_img = app.pro_tools.sticker_png.is_some() && app.pro_tools.sticker_rgba.is_some();
            let has_aud = app.pro_tools.audio_bytes.is_some();
            let busy = app.pro_tools.building_mp4;

            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Formato Meta:")
                        .strong()
                        .size(12.0)
                        .color(palette.text),
                );
                ui.selectable_value(
                    &mut app.pro_tools.output_format,
                    StikSoundFormat::VideoSquare,
                    "🎬 Vídeo 1:1 (512×512)",
                )
                .on_hover_text("Envia 1 único vídeo MP4 (H.264 + AAC) quadrado preservando a imagem inteira.");
                ui.selectable_value(
                    &mut app.pro_tools.output_format,
                    StikSoundFormat::VideoNote,
                    "⭕ Nota de Vídeo (PTV)",
                )
                .on_hover_text("Envia como bolha circular oficial de Nota de Vídeo do WhatsApp com áudio.");

                if busy {
                    ui.spinner();
                    ui.label(
                        egui::RichText::new("Gerando MP4 H.264 + AAC...")
                            .size(11.5)
                            .color(palette.accent),
                    );
                } else if let Some(status) = &app.pro_tools.status_msg {
                    ui.label(
                        egui::RichText::new(status)
                            .size(11.5)
                            .color(palette.secondary),
                    );
                }
            });

            ui.add_space(6.0);

            ui.horizontal(|ui| {
                let send_label = match app.pro_tools.output_format {
                    StikSoundFormat::VideoSquare => "🚀 Enviar Vídeo 1:1 com Som",
                    StikSoundFormat::VideoNote => "🚀 Enviar Nota de Vídeo (PTV)",
                };
                if ui
                    .add_enabled(
                        !busy && has_chat && has_img && has_aud,
                        egui::Button::new(send_label),
                    )
                    .clicked()
                {
                    if let (Some(chat), Some((w, h, rgba)), Some(aud_bytes)) = (
                        app.open_chat.clone(),
                        app.pro_tools.sticker_rgba.clone(),
                        app.pro_tools.audio_bytes.clone(),
                    ) {
                        app.pro_tools.stop_audio_preview();
                        app.pro_tools.building_mp4 = true;
                        let max_secs = app.pro_tools.max_duration_secs;
                        let format = app.pro_tools.output_format;
                        let tx = app.pro_tools.bg_tx.clone();
                        let repaint_ctx = ctx.clone();
                        std::thread::spawn(move || {
                            let result = build_stiksound_mp4(&rgba, w, h, &aud_bytes, max_secs);
                            let _ = tx.send(BgResult::Mp4Built {
                                chat: Some(chat),
                                format,
                                save_dialog: false,
                                result,
                            });
                            repaint_ctx.request_repaint();
                        });
                    }
                }

                if ui
                    .add_enabled(
                        !busy && has_chat && has_img,
                        egui::Button::new("Só Figurinha"),
                    )
                    .clicked()
                {
                    if let (Some(chat), Some(webp)) =
                        (app.open_chat.clone(), app.pro_tools.sticker_png.clone())
                    {
                        let dir = app.dirs.cache.join("stiksound");
                        let _ = std::fs::create_dir_all(&dir);
                        let ts = crate::util::now();
                        let webp_path = dir.join(format!("sticker-{ts}.webp"));
                        if std::fs::write(&webp_path, &webp).is_ok() {
                            app.backend.send(Command::SendSticker {
                                chat,
                                path: webp_path,
                                quoting: None,
                            });
                            app.toast("Figurinha 512×512 enviada!");
                            *close = true;
                        }
                    }
                }

                if has_img && has_aud {
                    if ui
                        .add_enabled(!busy, egui::Button::new("💾 Salvar .mp4"))
                        .clicked()
                    {
                        if let (Some((w, h, rgba)), Some(aud_bytes)) = (
                            app.pro_tools.sticker_rgba.clone(),
                            app.pro_tools.audio_bytes.clone(),
                        ) {
                            app.pro_tools.stop_audio_preview();
                            app.pro_tools.building_mp4 = true;
                            let max_secs = app.pro_tools.max_duration_secs;
                            let format = app.pro_tools.output_format;
                            let tx = app.pro_tools.bg_tx.clone();
                            let repaint_ctx = ctx.clone();
                            std::thread::spawn(move || {
                                let result = build_stiksound_mp4(&rgba, w, h, &aud_bytes, max_secs);
                                let _ = tx.send(BgResult::Mp4Built {
                                    chat: None,
                                    format,
                                    save_dialog: true,
                                    result,
                                });
                                repaint_ctx.request_repaint();
                            });
                        }
                    }
                } else if ui
                    .add_enabled(!busy && has_img, egui::Button::new("💾 Salvar .webp"))
                    .clicked()
                {
                    if let Some(webp) = &app.pro_tools.sticker_png {
                        if let Some(dest) = rfd::FileDialog::new()
                            .set_file_name("figurinha-512x512.webp")
                            .save_file()
                        {
                            let _ = std::fs::write(dest, webp);
                            app.toast("Figurinha WebP 512×512 salva com sucesso!");
                        }
                    }
                }
            });
        });
}

fn show_telegram_pack_tab(app: &mut App, ui: &mut egui::Ui, close: &mut bool) {
    let palette = app.palette;
    let total_w = ui.available_width();
    let gap = 12.0;
    let left_w = ((total_w - gap) * 0.52).floor();
    let right_w = (total_w - gap - left_w).floor();

    egui::ScrollArea::vertical()
        .id_salt("telegram_pack_scroll")
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;

                // Left column: Agendamento de Mensagens + Lembretes
                ui.allocate_ui_with_layout(
                    Vec2::new(left_w, 430.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        egui::Frame::NONE
                            .fill(palette.panel)
                            .corner_radius(CornerRadius::same(12))
                            .stroke(Stroke::new(1.0, palette.outline))
                            .inner_margin(Margin::same(12))
                            .show(ui, |ui| {
                                let inner_w = left_w - 24.0;
                                ui.set_width(inner_w);
                                ui.label(
                                    egui::RichText::new("⏰ Agendar Mensagem")
                                        .strong()
                                        .size(13.0)
                                        .color(palette.text),
                                );
                                let open_chat = app.open_chat.clone();
                                let open_title = open_chat
                                    .as_ref()
                                    .and_then(|id| {
                                        app.chats
                                            .iter()
                                            .find(|c| &c.id == id)
                                            .map(|c| app.chat_title(c))
                                    })
                                    .unwrap_or_else(|| "Nenhuma conversa aberta".to_owned());
                                ui.label(
                                    egui::RichText::new(format!("Destino: {open_title}"))
                                        .size(11.5)
                                        .color(palette.accent),
                                );
                                ui.add_space(4.0);
                                ui.add(
                                    egui::TextEdit::multiline(&mut app.pro_tools.sched_text)
                                        .hint_text("Digite a mensagem para enviar no horário...")
                                        .desired_rows(2)
                                        .desired_width(inner_w),
                                );
                                ui.add_space(6.0);
                                let can_sched = open_chat.is_some()
                                    && !app.pro_tools.sched_text.trim().is_empty();
                                let mut chosen_ts: Option<i64> = None;
                                let now = crate::util::now();
                                ui.horizontal_wrapped(|ui| {
                                    if ui
                                        .add_enabled(can_sched, egui::Button::new("+15 min"))
                                        .clicked()
                                    {
                                        chosen_ts = Some(crate::telegram_pack::in_minutes(now, 15));
                                    }
                                    if ui
                                        .add_enabled(can_sched, egui::Button::new("+1 hora"))
                                        .clicked()
                                    {
                                        chosen_ts = Some(crate::telegram_pack::in_minutes(now, 60));
                                    }
                                    if ui
                                        .add_enabled(can_sched, egui::Button::new("Hoje 18:00"))
                                        .clicked()
                                    {
                                        chosen_ts = Some(crate::telegram_pack::next_at_hour(now, 18));
                                    }
                                    if ui
                                        .add_enabled(can_sched, egui::Button::new("Amanhã 09:00"))
                                        .clicked()
                                    {
                                        chosen_ts =
                                            Some(crate::telegram_pack::tomorrow_at_hour(now, 9));
                                    }
                                });
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new("Repetir:").size(11.5).strong());
                                    for rec in crate::telegram_pack::Recurrence::ALL {
                                        ui.selectable_value(
                                            &mut app.pro_tools.sched_recurrence,
                                            rec,
                                            rec.label(),
                                        );
                                    }
                                });
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new("Ou em (min):").size(11.5));
                                    ui.add(
                                        egui::TextEdit::singleline(
                                            &mut app.pro_tools.sched_custom_mins,
                                        )
                                        .desired_width(48.0),
                                    );
                                    let mins = app
                                        .pro_tools
                                        .sched_custom_mins
                                        .trim()
                                        .parse::<i64>()
                                        .ok()
                                        .filter(|&m| m >= 1 && m <= 43_200);
                                    if ui
                                        .add_enabled(
                                            can_sched && mins.is_some(),
                                            egui::Button::new("Agendar"),
                                        )
                                        .clicked()
                                    {
                                        if let Some(m) = mins {
                                            chosen_ts =
                                                Some(crate::telegram_pack::in_minutes(now, m));
                                        }
                                    }
                                });
                                if let (Some(ts), Some(chat)) = (chosen_ts, open_chat.clone()) {
                                    let text = app.pro_tools.sched_text.trim().to_owned();
                                    let rec = app.pro_tools.sched_recurrence;
                                    app.telegram_pack.schedule_message_with_recurrence(
                                        chat,
                                        open_title.clone(),
                                        text,
                                        ts,
                                        now,
                                        rec,
                                    );
                                    app.pro_tools.sched_text.clear();
                                    let when = crate::telegram_pack::format_local_schedule(ts);
                                    app.toast(format!(
                                        "⏰ Mensagem agendada para {when}{}!",
                                        rec.badge()
                                    ));
                                }

                                ui.add_space(8.0);
                                ui.separator();
                                ui.label(
                                    egui::RichText::new(format!(
                                        "Fila agendada ({}) e Lembretes ({})",
                                        app.telegram_pack.scheduled.len(),
                                        app.telegram_pack.reminders.len()
                                    ))
                                    .strong()
                                    .size(12.0),
                                );
                                let scheduled = app.telegram_pack.scheduled.clone();
                                let reminders = app.telegram_pack.reminders.clone();
                                if scheduled.is_empty() && reminders.is_empty() {
                                    ui.label(
                                        egui::RichText::new(
                                            "Nenhuma mensagem agendada ou lembrete pendente.",
                                        )
                                        .size(11.5)
                                        .color(palette.secondary),
                                    );
                                } else {
                                    egui::ScrollArea::vertical()
                                        .id_salt("sched_queue_scroll")
                                        .max_height(145.0)
                                        .show(ui, |ui| {
                                            for item in &scheduled {
                                                let when = crate::telegram_pack::format_local_schedule(
                                                    item.send_at,
                                                );
                                                ui.horizontal(|ui| {
                                                    if ui
                                                        .small_button("▶")
                                                        .on_hover_text("Enviar agora")
                                                        .clicked()
                                                    {
                                                        app.backend.send(Command::SendText {
                                                            chat: item.chat.clone(),
                                                            text: item.text.clone(),
                                                            mentions: Vec::new(),
                                                            quoting: None,
                                                            preview: None,
                                                        });
                                                        app.telegram_pack.cancel_scheduled(&item.id);
                                                        app.toast("Mensagem enviada agora!");
                                                    }
                                                    if ui
                                                        .small_button("✕")
                                                        .on_hover_text("Cancelar agendamento")
                                                        .clicked()
                                                    {
                                                        app.telegram_pack.cancel_scheduled(&item.id);
                                                    }
                                                    ui.label(
                                                        egui::RichText::new(format!(
                                                            "⏰ [{when}]{} {}: {}",
                                                            item.recurrence.badge(),
                                                            item.chat_name,
                                                            item.text
                                                                .chars()
                                                                .take(32)
                                                                .collect::<String>()
                                                        ))
                                                        .size(11.5),
                                                    );
                                                });
                                            }
                                            for rem in &reminders {
                                                let when = crate::telegram_pack::format_local_schedule(
                                                    rem.remind_at,
                                                );
                                                ui.horizontal(|ui| {
                                                    if ui
                                                        .small_button("Abrir")
                                                        .on_hover_text("Ir para a conversa")
                                                        .clicked()
                                                    {
                                                        app.actions.push(Action::Open(Page::Chats));
                                                        app.actions.push(Action::OpenChat(
                                                            rem.chat.clone(),
                                                        ));
                                                        *close = true;
                                                    }
                                                    if ui
                                                        .small_button("✕")
                                                        .on_hover_text("Remover lembrete")
                                                        .clicked()
                                                    {
                                                        app.telegram_pack.cancel_reminder(&rem.id);
                                                    }
                                                    ui.label(
                                                        egui::RichText::new(format!(
                                                            "⏰ [{when}] {}: {}",
                                                            rem.chat_name,
                                                            rem.preview
                                                                .chars()
                                                                .take(32)
                                                                .collect::<String>()
                                                        ))
                                                        .size(11.5),
                                                    );
                                                });
                                            }
                                        });
                                }
                            });
                    },
                );

                // Right column: Nota Privada do Contato Atual + Acesso rápido a Configurações
                ui.allocate_ui_with_layout(
                    Vec2::new(right_w, 430.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        egui::Frame::NONE
                            .fill(palette.panel)
                            .corner_radius(CornerRadius::same(12))
                            .stroke(Stroke::new(1.0, palette.outline))
                            .inner_margin(Margin::same(12))
                            .show(ui, |ui| {
                                let inner_w = right_w - 24.0;
                                ui.set_width(inner_w);
                                ui.label(
                                    egui::RichText::new("📝 Nota Privada do Contato")
                                        .strong()
                                        .size(13.0)
                                        .color(palette.text),
                                );
                                ui.label(
                                    egui::RichText::new(
                                        "Salva localmente apenas neste computador (nunca enviada ao contato).",
                                    )
                                    .size(11.5)
                                    .color(palette.secondary),
                                );
                                ui.add_space(8.0);
                                if let Some(chat) = app.open_chat.clone() {
                                    if app.pro_tools.note_chat.as_ref() != Some(&chat) {
                                        app.pro_tools.note_chat = Some(chat.clone());
                                        app.pro_tools.note_draft =
                                            app.telegram_pack.note_for(&chat).to_owned();
                                    }
                                    ui.add(
                                        egui::TextEdit::multiline(&mut app.pro_tools.note_draft)
                                            .hint_text("Ex.: endereço, CPF/CNPJ, pedidos, observações importantes...")
                                            .desired_rows(9)
                                            .desired_width(inner_w),
                                    );
                                    ui.add_space(8.0);
                                    ui.horizontal(|ui| {
                                        if ui.button("💾 Salvar nota privada").clicked() {
                                            let body = app.pro_tools.note_draft.clone();
                                            app.telegram_pack.set_note(chat.clone(), body);
                                            app.toast("Nota privada salva localmente!");
                                        }
                                        if !app.pro_tools.note_draft.trim().is_empty()
                                            && ui.small_button("Limpar").clicked()
                                        {
                                            app.pro_tools.note_draft.clear();
                                            app.telegram_pack.set_note(chat, String::new());
                                            app.toast("Nota privada removida.");
                                        }
                                    });
                                } else {
                                    ui.label(
                                        egui::RichText::new(
                                            "Abra uma conversa para visualizar ou editar a nota privada do contato.",
                                        )
                                        .size(12.0)
                                        .color(palette.secondary),
                                    );
                                }

                                ui.add_space(10.0);
                                ui.separator();
                                ui.add_space(6.0);
                                ui.label(
                                    egui::RichText::new("📌 Responder Depois (Later)")
                                        .strong()
                                        .size(12.0)
                                        .color(palette.text),
                                );
                                if app.telegram_pack.later_items.is_empty() {
                                    ui.label(
                                        egui::RichText::new(
                                            "Nenhuma pendência. Clique direito em qualquer mensagem → 📌 Responder depois.",
                                        )
                                        .size(11.5)
                                        .color(palette.secondary),
                                    );
                                } else {
                                    let items = app.telegram_pack.later_items.clone();
                                    for item in items {
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                egui::RichText::new(format!(
                                                    "{}: {}",
                                                    item.chat_name, item.preview
                                                ))
                                                .size(11.5)
                                                .color(palette.text),
                                            );
                                            if ui.small_button("Abrir").clicked() {
                                                app.actions.push(Action::OpenChat(item.chat.clone()));
                                                app.pro_tools.open = false;
                                            }
                                            if ui.small_button("✔").on_hover_text("Concluir").clicked() {
                                                app.actions.push(Action::CompleteLaterItem(item.id.clone()));
                                            }
                                        });
                                    }
                                }

                                ui.add_space(10.0);
                                ui.separator();
                                ui.add_space(6.0);
                                ui.label(
                                    egui::RichText::new("📊 Estatísticas Locais da Conversa")
                                        .strong()
                                        .size(12.0)
                                        .color(palette.text),
                                );
                                if let Some(chat) = app.open_chat.clone() {
                                    if let Some(conv) = app.conversations.get(&chat) {
                                        let stats = crate::telegram_pack::compute_chat_stats(
                                            &conv.messages,
                                            |id| app.display_name(id),
                                        );
                                        ui.label(
                                            egui::RichText::new(format!(
                                                "{} msgs ({} enviadas · {} recebidas)  |  🖼 {}  🎬 {}  🎤 {}  📄 {}",
                                                stats.total,
                                                stats.from_me,
                                                stats.from_others,
                                                stats.photos,
                                                stats.videos,
                                                stats.audios,
                                                stats.documents,
                                            ))
                                            .size(11.5)
                                            .color(palette.secondary),
                                        );
                                        if stats.top_senders.len() > 1 {
                                            let top: Vec<String> = stats
                                                .top_senders
                                                .iter()
                                                .take(3)
                                                .map(|(n, c)| format!("{n} ({c})"))
                                                .collect();
                                            ui.label(
                                                egui::RichText::new(format!(
                                                    "Top ativos: {}",
                                                    top.join(" · ")
                                                ))
                                                .size(11.0)
                                                .color(palette.accent),
                                            );
                                        }
                                    } else {
                                        ui.label(
                                            egui::RichText::new("Carregando mensagens da conversa...")
                                                .size(11.5)
                                                .color(palette.secondary),
                                        );
                                    }
                                }

                                ui.add_space(8.0);
                                ui.separator();
                                ui.add_space(6.0);
                                ui.label(
                                    egui::RichText::new("⚙ Configurações do Cloud Zap")
                                        .strong()
                                        .size(12.0)
                                        .color(palette.text),
                                );
                                ui.label(
                                    egui::RichText::new(
                                        "Pastas da barra lateral, duplo clique, Modo Fantasma e senha de bloqueio ficam em Configurações.",
                                    )
                                    .size(11.5)
                                    .color(palette.secondary),
                                );
                                ui.add_space(6.0);
                                ui.horizontal_wrapped(|ui| {
                                    if ui.small_button("⚙ Abrir Configurações").clicked() {
                                        *close = true;
                                        app.actions.push(Action::Open(Page::Settings));
                                    }
                                    if app.settings.app_lock_hash.is_some() {
                                        if ui.small_button("🔒 Bloquear agora").clicked() {
                                            *close = true;
                                            app.actions.push(Action::LockApp);
                                        }
                                    } else if ui.small_button("🔑 Definir senha do app").clicked() {
                                        *close = true;
                                        app.actions.push(Action::Open(Page::Settings));
                                        app.actions.push(Action::AppLockForm(Some(
                                            crate::app_lock::FormMode::Set,
                                        )));
                                    }
                                });
                            });
                    },
                );
            });
        });
}

fn show_direct_chat_tab(app: &mut App, ui: &mut egui::Ui, close: &mut bool) {
    let palette = app.palette;

    egui::Frame::NONE
        .fill(palette.panel)
        .corner_radius(CornerRadius::same(12))
        .stroke(Stroke::new(1.0, palette.outline))
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                egui::RichText::new(
                    "Inicie uma conversa imediatamente digitando apenas o DDD + Número (sem precisar salvar na agenda do celular).",
                )
                .color(palette.secondary),
            );
            ui.add_space(12.0);

            ui.label(egui::RichText::new("Telefone (DDD + Número ou +DDI):").strong());
            ui.add(
                egui::TextEdit::singleline(&mut app.pro_tools.direct_phone)
                    .hint_text("Ex.: 11 99999-8888 ou +55 11 99999-8888")
                    .desired_width(340.0),
            );

            ui.add_space(10.0);
            ui.label(egui::RichText::new("Mensagem inicial (opcional):").strong());
            ui.add(
                egui::TextEdit::multiline(&mut app.pro_tools.direct_initial_msg)
                    .hint_text("Olá! Tudo bem?")
                    .desired_rows(3)
                    .desired_width(520.0),
            );

            ui.add_space(14.0);
            let resolved = normalize_phone_to_jid(&app.pro_tools.direct_phone);
            if let Some(jid) = &resolved {
                ui.label(
                    egui::RichText::new(format!("✔ Destino WhatsApp: {jid}"))
                        .size(12.0)
                        .color(palette.accent),
                );
            }

            ui.add_space(8.0);
            if ui
                .add_enabled(resolved.is_some(), egui::Button::new("📱 Abrir Conversa Agora"))
                .clicked()
            {
                if let Some(jid) = resolved {
                    app.actions.push(Action::Open(Page::Chats));
                    app.actions.push(Action::OpenChat(jid.clone()));
                    let msg = app.pro_tools.direct_initial_msg.trim().to_owned();
                    if !msg.is_empty() {
                        app.backend.send(Command::SendText {
                            chat: jid,
                            text: msg,
                            quoting: None,
                            mentions: Vec::new(),
                            preview: None,
                        });
                        app.pro_tools.direct_initial_msg.clear();
                    }
                    *close = true;
                }
            }
        });
}

fn show_pix_tab(app: &mut App, ui: &mut egui::Ui, close: &mut bool) {
    let palette = app.palette;

    egui::Frame::NONE
        .fill(palette.panel)
        .corner_radius(CornerRadius::same(12))
        .stroke(Stroke::new(1.0, palette.outline))
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                egui::RichText::new(
                    "Gere um código oficial PIX Copia e Cola (padrão EMV Banco Central) e envie direto na conversa aberta.",
                )
                .color(palette.secondary),
            );
            ui.add_space(10.0);

            egui::Grid::new("cloud_zap_pix_grid")
                .num_columns(2)
                .spacing([12.0, 8.0])
                .show(ui, |ui| {
                    ui.label("Chave PIX (CPF/CNPJ/E-mail/+55/EVP):");
                    ui.add(
                        egui::TextEdit::singleline(&mut app.pro_tools.pix_key)
                            .hint_text("Sua chave PIX")
                            .desired_width(300.0),
                    );
                    ui.end_row();

                    ui.label("Nome do Recebedor:");
                    ui.add(
                        egui::TextEdit::singleline(&mut app.pro_tools.pix_name)
                            .hint_text("Ex.: Heber Freitas")
                            .desired_width(300.0),
                    );
                    ui.end_row();

                    ui.label("Cidade:");
                    ui.add(
                        egui::TextEdit::singleline(&mut app.pro_tools.pix_city)
                            .hint_text("Ex.: SAO PAULO")
                            .desired_width(300.0),
                    );
                    ui.end_row();

                    ui.label("Valor em R$ (opcional):");
                    ui.add(
                        egui::TextEdit::singleline(&mut app.pro_tools.pix_amount)
                            .hint_text("Ex.: 49.90")
                            .desired_width(160.0),
                    );
                    ui.end_row();

                    ui.label("Identificador / Descrição (opcional):");
                    ui.add(
                        egui::TextEdit::singleline(&mut app.pro_tools.pix_description)
                            .hint_text("Ex.: Pedido 102")
                            .desired_width(300.0),
                    );
                    ui.end_row();
                });

            let amount = app
                .pro_tools
                .pix_amount
                .trim()
                .replace(',', ".")
                .parse::<f64>()
                .ok();
            app.pro_tools.pix_generated = generate_pix_brcode(
                &app.pro_tools.pix_key,
                &app.pro_tools.pix_name,
                &app.pro_tools.pix_city,
                amount,
                Some(&app.pro_tools.pix_description),
            );

            ui.add_space(10.0);
            if let Some(brcode) = app.pro_tools.pix_generated.clone() {
                ui.label(egui::RichText::new("PIX Copia e Cola (EMV):").strong());
                let mut preview = brcode.clone();
                ui.add(
                    egui::TextEdit::multiline(&mut preview)
                        .desired_rows(2)
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("📋 Copiar PIX Copia e Cola").clicked() {
                        ui.ctx().copy_text(brcode.clone());
                        app.toast("PIX Copia e Cola copiado!");
                    }
                    if let Some(chat) = app.open_chat.clone() {
                        if ui.button("💠 Enviar Cobrança PIX na Conversa").clicked() {
                            let val_line = amount
                                .filter(|a| *a > 0.0)
                                .map(|a| format!("\n💰 *Valor:* R$ {:.2}", a).replace('.', ","))
                                .unwrap_or_default();
                            let msg = format!(
                                "💠 *Pagamento via PIX*\n🔑 *Chave:* {}{}\n\n*PIX Copia e Cola:*\n{}",
                                app.pro_tools.pix_key.trim(),
                                val_line,
                                brcode
                            );
                            app.backend.send(Command::SendText {
                                chat,
                                text: msg,
                                quoting: None,
                                mentions: Vec::new(),
                                preview: None,
                            });
                            app.toast("Cobrança PIX enviada na conversa!");
                            *close = true;
                        }
                    }
                });
            }
        });
}

fn mix_rgb(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        ((a[0] as f32) * (1.0 - t) + (b[0] as f32) * t).round() as u8,
        ((a[1] as f32) * (1.0 - t) + (b[1] as f32) * t).round() as u8,
        ((a[2] as f32) * (1.0 - t) + (b[2] as f32) * t).round() as u8,
    ]
}

fn rgb_hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

fn show_theme_editor_tab(app: &mut App, ui: &mut egui::Ui, close: &mut bool) {
    let palette = app.palette;
    let total_w = ui.available_width();
    let gap = 14.0;
    let col_w = ((total_w - gap) * 0.5).floor();

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;

        // Left Card: Color controls
        ui.allocate_ui_with_layout(
            Vec2::new(col_w, 345.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                egui::Frame::NONE
                    .fill(palette.panel)
                    .corner_radius(CornerRadius::same(12))
                    .stroke(Stroke::new(1.0, palette.outline))
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_width(col_w - 24.0);
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Nome:").strong());
                            ui.add(
                                egui::TextEdit::singleline(&mut app.pro_tools.theme_name)
                                    .hint_text("Ex.: PriceDEV Neon")
                                    .desired_width(180.0),
                            );
                        });
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.selectable_value(&mut app.pro_tools.theme_dark, true, "🌙 Escuro");
                            ui.selectable_value(&mut app.pro_tools.theme_dark, false, "☀ Claro");
                            if ui.small_button("Clonar tema atual").clicked() {
                                let p = app.palette;
                                app.pro_tools.theme_dark = p.dark;
                                app.pro_tools.theme_window =
                                    [p.window.r(), p.window.g(), p.window.b()];
                                app.pro_tools.theme_panel =
                                    [p.panel.r(), p.panel.g(), p.panel.b()];
                                app.pro_tools.theme_accent =
                                    [p.accent.r(), p.accent.g(), p.accent.b()];
                                app.pro_tools.theme_chat = [p.chat.r(), p.chat.g(), p.chat.b()];
                                app.pro_tools.theme_bubble_in =
                                    [p.bubble_in.r(), p.bubble_in.g(), p.bubble_in.b()];
                                app.pro_tools.theme_bubble_out =
                                    [p.bubble_out.r(), p.bubble_out.g(), p.bubble_out.b()];
                                app.pro_tools.theme_text = [p.text.r(), p.text.g(), p.text.b()];
                            }
                        });

                        ui.add_space(8.0);
                        egui::Grid::new("cloud_zap_theme_editor_grid")
                            .num_columns(3)
                            .spacing([10.0, 6.0])
                            .show(ui, |ui| {
                                ui.label("Fundo da Janela:");
                                ui.color_edit_button_srgb(&mut app.pro_tools.theme_window);
                                ui.monospace(rgb_hex(app.pro_tools.theme_window));
                                ui.end_row();

                                ui.label("Painel Lateral:");
                                ui.color_edit_button_srgb(&mut app.pro_tools.theme_panel);
                                ui.monospace(rgb_hex(app.pro_tools.theme_panel));
                                ui.end_row();

                                ui.label("Cor de Destaque:");
                                ui.color_edit_button_srgb(&mut app.pro_tools.theme_accent);
                                ui.monospace(rgb_hex(app.pro_tools.theme_accent));
                                ui.end_row();

                                ui.label("Fundo do Chat:");
                                ui.color_edit_button_srgb(&mut app.pro_tools.theme_chat);
                                ui.monospace(rgb_hex(app.pro_tools.theme_chat));
                                ui.end_row();

                                ui.label("Balão Recebido:");
                                ui.color_edit_button_srgb(&mut app.pro_tools.theme_bubble_in);
                                ui.monospace(rgb_hex(app.pro_tools.theme_bubble_in));
                                ui.end_row();

                                ui.label("Balão Enviado:");
                                ui.color_edit_button_srgb(&mut app.pro_tools.theme_bubble_out);
                                ui.monospace(rgb_hex(app.pro_tools.theme_bubble_out));
                                ui.end_row();

                                ui.label("Texto Principal:");
                                ui.color_edit_button_srgb(&mut app.pro_tools.theme_text);
                                ui.monospace(rgb_hex(app.pro_tools.theme_text));
                                ui.end_row();
                            });
                    });
            },
        );

        // Right Card: Live preview
        ui.allocate_ui_with_layout(
            Vec2::new(col_w, 345.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                egui::Frame::NONE
                    .fill(palette.panel)
                    .corner_radius(CornerRadius::same(12))
                    .stroke(Stroke::new(1.0, palette.outline))
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_width(col_w - 24.0);
                        ui.label(egui::RichText::new("Preview em Tempo Real").strong());
                        ui.add_space(8.0);
                        let (preview_rect, _) = ui.allocate_exact_size(
                            Vec2::new(col_w - 24.0, 275.0),
                            Sense::hover(),
                        );

                        let c_win = Color32::from_rgb(
                            app.pro_tools.theme_window[0],
                            app.pro_tools.theme_window[1],
                            app.pro_tools.theme_window[2],
                        );
                        let c_panel = Color32::from_rgb(
                            app.pro_tools.theme_panel[0],
                            app.pro_tools.theme_panel[1],
                            app.pro_tools.theme_panel[2],
                        );
                        let c_accent = Color32::from_rgb(
                            app.pro_tools.theme_accent[0],
                            app.pro_tools.theme_accent[1],
                            app.pro_tools.theme_accent[2],
                        );
                        let c_chat = Color32::from_rgb(
                            app.pro_tools.theme_chat[0],
                            app.pro_tools.theme_chat[1],
                            app.pro_tools.theme_chat[2],
                        );
                        let c_in = Color32::from_rgb(
                            app.pro_tools.theme_bubble_in[0],
                            app.pro_tools.theme_bubble_in[1],
                            app.pro_tools.theme_bubble_in[2],
                        );
                        let c_out = Color32::from_rgb(
                            app.pro_tools.theme_bubble_out[0],
                            app.pro_tools.theme_bubble_out[1],
                            app.pro_tools.theme_bubble_out[2],
                        );
                        let c_txt = Color32::from_rgb(
                            app.pro_tools.theme_text[0],
                            app.pro_tools.theme_text[1],
                            app.pro_tools.theme_text[2],
                        );

                        let painter = ui.painter();
                        painter.rect_filled(preview_rect, CornerRadius::same(10), c_chat);

                        // Mini sidebar
                        let side_rect = Rect::from_min_size(
                            preview_rect.min,
                            Vec2::new(88.0, preview_rect.height()),
                        );
                        painter.rect_filled(side_rect, CornerRadius::same(10), c_panel);
                        painter.circle_filled(
                            egui::pos2(side_rect.left() + 20.0, side_rect.top() + 26.0),
                            9.0,
                            c_accent,
                        );
                        painter.text(
                            egui::pos2(side_rect.left() + 34.0, side_rect.top() + 26.0),
                            egui::Align2::LEFT_CENTER,
                            "Cloud Zap",
                            egui::FontId::proportional(10.5),
                            c_txt,
                        );

                        // Incoming bubble
                        let in_rect = Rect::from_min_size(
                            egui::pos2(side_rect.right() + 12.0, preview_rect.top() + 24.0),
                            Vec2::new(180.0, 42.0),
                        );
                        painter.rect_filled(in_rect, CornerRadius::same(10), c_in);
                        painter.text(
                            egui::pos2(in_rect.left() + 10.0, in_rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            "Olá! Como ficou o novo tema?",
                            egui::FontId::proportional(11.5),
                            c_txt,
                        );

                        // Outgoing bubble
                        let out_rect = Rect::from_min_size(
                            egui::pos2(preview_rect.right() - 196.0, preview_rect.top() + 82.0),
                            Vec2::new(184.0, 42.0),
                        );
                        painter.rect_filled(out_rect, CornerRadius::same(10), c_out);
                        painter.text(
                            egui::pos2(out_rect.left() + 10.0, out_rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            "Ficou incrível no Cloud Zap! ✓✓",
                            egui::FontId::proportional(11.5),
                            c_txt,
                        );

                        // Accent pill
                        let btn_rect = Rect::from_min_size(
                            egui::pos2(side_rect.right() + 12.0, preview_rect.bottom() - 36.0),
                            Vec2::new(130.0, 24.0),
                        );
                        painter.rect_filled(btn_rect, CornerRadius::same(8), c_accent);
                        painter.text(
                            btn_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            &app.pro_tools.theme_name,
                            egui::FontId::proportional(11.0),
                            c_win,
                        );
                    });
            },
        );
    });

    ui.add_space(10.0);
    egui::Frame::NONE
        .fill(palette.surface)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(total_w - 24.0);
            ui.horizontal(|ui| {
                let can_save = !app.pro_tools.theme_name.trim().is_empty();
                if ui
                    .add_enabled(
                        can_save,
                        egui::Button::new("💾 Salvar e Aplicar Tema Agora"),
                    )
                    .clicked()
                {
                    let name = app.pro_tools.theme_name.trim().to_owned();
                    let slug: String = name
                        .to_lowercase()
                        .chars()
                        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                        .collect::<String>()
                        .trim_matches('-')
                        .to_owned();
                    let slug = if slug.is_empty() {
                        "meu-tema".to_owned()
                    } else {
                        slug
                    };
                    let filename = format!("{slug}.json");

                    let win = app.pro_tools.theme_window;
                    let txt = app.pro_tools.theme_text;
                    let acc = app.pro_tools.theme_accent;
                    let surf = mix_rgb(win, txt, 0.10);
                    let surf_hover = mix_rgb(win, txt, 0.16);
                    let surf_active = mix_rgb(win, txt, 0.22);
                    let outline = mix_rgb(win, txt, 0.24);
                    let secondary = mix_rgb(win, txt, 0.72);
                    let dim = mix_rgb(win, txt, 0.54);
                    let acc_hover = mix_rgb(acc, txt, 0.15);

                    let json = serde_json::to_string_pretty(&serde_json::json!({
                        "name": name,
                        "base": if app.pro_tools.theme_dark { "dark" } else { "light" },
                        "colors": {
                            "window": rgb_hex(win),
                            "panel": rgb_hex(app.pro_tools.theme_panel),
                            "surface": rgb_hex(surf),
                            "surface_hover": rgb_hex(surf_hover),
                            "surface_active": rgb_hex(surf_active),
                            "outline": rgb_hex(outline),
                            "text": rgb_hex(txt),
                            "secondary": rgb_hex(secondary),
                            "dim": rgb_hex(dim),
                            "accent": rgb_hex(acc),
                            "accent_hover": rgb_hex(acc_hover),
                            "on_accent": rgb_hex(win),
                            "danger": "#ef4444",
                            "warning": "#f59e0b",
                            "chat": rgb_hex(app.pro_tools.theme_chat),
                            "bubble_in": rgb_hex(app.pro_tools.theme_bubble_in),
                            "bubble_out": rgb_hex(app.pro_tools.theme_bubble_out),
                            "link": rgb_hex(acc),
                            "read": rgb_hex(acc)
                        }
                    }))
                    .unwrap_or_default();

                    let dir = app.dirs.config.join("themes");
                    let _ = std::fs::create_dir_all(&dir);
                    let path = dir.join(&filename);
                    if std::fs::write(&path, json).is_ok() {
                        app.actions.push(Action::ReloadThemes);
                        app.actions.push(Action::SetCustomTheme(filename));
                        app.toast(format!("Tema \"{name}\" salvo e aplicado!"));
                        *close = true;
                    } else {
                        app.toast_error("Não foi possível salvar o arquivo do tema.");
                    }
                }

                if ui.button("📁 Abrir Pasta de Temas").clicked() {
                    app.actions.push(Action::OpenThemesFolder);
                }
            });
        });
}
