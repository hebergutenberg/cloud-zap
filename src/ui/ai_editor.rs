//! AyuGram-inspired floating AI Editor modal (`Traduzir` | `Estilo` | `Corrigir`).

use crate::app::App;
use crate::model::Action;
use crate::theme;
use crate::translation::{AiEditorTab, BUILTIN_STYLES, CustomAiStyle, SUPPORTED_LANGS, lang_label};
use egui::{Align, CornerRadius, Frame, Layout, Margin, RichText, Stroke};

#[derive(Clone, Debug, Default)]
pub struct AiEditorState {
    pub open: bool,
    pub tab: AiEditorTab,
    pub selected_style_id: Option<String>,
    pub emojify: bool,
    pub target_lang: String,
    pub original_text: String,
    pub result_text: Option<String>,
    pub error_text: Option<String>,
    pub loading: bool,
    pub creating_custom: bool,
    pub new_style_name: String,
    pub new_style_prompt: String,
}

impl AiEditorState {
    pub fn open_with(&mut self, draft: String, default_lang: &str) {
        self.open = true;
        self.original_text = draft;
        self.result_text = None;
        self.error_text = None;
        self.loading = false;
        self.creating_custom = false;
        if self.target_lang.is_empty() {
            self.target_lang = default_lang.to_owned();
        }
    }

    pub fn selected_style_prompt(&self, custom: &[CustomAiStyle]) -> Option<String> {
        let id = self.selected_style_id.as_deref()?;
        if let Some(idx_str) = id.strip_prefix("custom:") {
            let idx: usize = idx_str.parse().ok()?;
            return custom.get(idx).map(|s| s.prompt.clone());
        }
        BUILTIN_STYLES
            .iter()
            .find(|s| s.id == id)
            .map(|s| s.prompt.to_owned())
    }
}

pub fn draw(ctx: &egui::Context, app: &mut App) {
    if !app.ai_editor.open {
        return;
    }
    let palette = app.palette;
    let mut open = app.ai_editor.open;
    let mut close_now = false;

    egui::Window::new("Editor de IA")
        .id(egui::Id::new("cloud_zap_ai_editor_modal"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .fixed_size(egui::vec2(420.0, 440.0))
        .frame(
            Frame::new()
                .fill(palette.surface)
                .stroke(Stroke::new(1.0, palette.accent.gamma_multiply(0.35)))
                .corner_radius(CornerRadius::same(18))
                .inner_margin(Margin::same(16)),
        )
        .show(ctx, |ui| {
            // 1. Top 3-tab segmented pill bar (Traduzir | Estilo | Corrigir)
            Frame::new()
                .fill(palette.panel)
                .corner_radius(CornerRadius::same(24))
                .inner_margin(Margin::same(4))
                .show(ui, |ui| {
                    ui.columns(3, |cols| {
                        let tabs = [
                            (AiEditorTab::Translate, "🌐\nTraduzir"),
                            (AiEditorTab::Style, "✨\nEstilo"),
                            (AiEditorTab::Fix, "🔍\nCorrigir"),
                        ];
                        for (i, (tab, label)) in tabs.into_iter().enumerate() {
                            let active = app.ai_editor.tab == tab;
                            let fill = if active {
                                palette.accent.gamma_multiply(0.24)
                            } else {
                                egui::Color32::TRANSPARENT
                            };
                            let text_color = if active { palette.accent } else { palette.text };
                            let btn = egui::Button::new(
                                RichText::new(label)
                                    .font(theme::medium(12.5))
                                    .color(text_color),
                            )
                            .fill(fill)
                            .stroke(Stroke::NONE)
                            .corner_radius(CornerRadius::same(20))
                            .min_size(egui::vec2(cols[i].available_width(), 44.0));
                            if cols[i].add(btn).clicked() {
                                app.ai_editor.tab = tab;
                                app.ai_editor.result_text = None;
                                app.ai_editor.error_text = None;
                                if matches!(tab, AiEditorTab::Fix | AiEditorTab::Translate)
                                    && !app.ai_editor.original_text.trim().is_empty()
                                {
                                    app.actions.push(Action::RunAiEditor);
                                }
                            }
                        }
                    });
                });

            ui.add_space(10.0);

            // 2. Mode-specific selector bar
            match app.ai_editor.tab {
                AiEditorTab::Style => {
                    Frame::new()
                        .fill(palette.panel)
                        .corner_radius(CornerRadius::same(16))
                        .inner_margin(Margin::symmetric(8, 8))
                        .show(ui, |ui| {
                            egui::ScrollArea::horizontal()
                                .id_salt("ai_editor_styles_scroll")
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        for style in BUILTIN_STYLES {
                                            let selected = app.ai_editor.selected_style_id.as_deref()
                                                == Some(style.id);
                                            let fill = if selected {
                                                palette.accent.gamma_multiply(0.24)
                                            } else {
                                                egui::Color32::TRANSPARENT
                                            };
                                            let btn = egui::Button::new(
                                                RichText::new(format!("{}\n{}", style.emoji, style.label))
                                                    .font(theme::medium(11.5))
                                                    .color(if selected { palette.accent } else { palette.text }),
                                            )
                                            .fill(fill)
                                            .stroke(Stroke::NONE)
                                            .corner_radius(CornerRadius::same(12))
                                            .min_size(egui::vec2(68.0, 46.0));
                                            if ui.add(btn).clicked() {
                                                app.ai_editor.selected_style_id = Some(style.id.to_owned());
                                                app.ai_editor.creating_custom = false;
                                                app.ai_editor.result_text = None;
                                                if !app.ai_editor.original_text.trim().is_empty() {
                                                    app.actions.push(Action::RunAiEditor);
                                                }
                                            }
                                        }
                                        for (idx, custom) in app.settings.custom_ai_styles.iter().enumerate() {
                                            let cid = format!("custom:{idx}");
                                            let selected = app.ai_editor.selected_style_id.as_deref()
                                                == Some(cid.as_str());
                                            let fill = if selected {
                                                palette.accent.gamma_multiply(0.24)
                                            } else {
                                                egui::Color32::TRANSPARENT
                                            };
                                            let btn = egui::Button::new(
                                                RichText::new(format!("⭐\n{}", custom.name))
                                                    .font(theme::medium(11.5))
                                                    .color(if selected { palette.accent } else { palette.text }),
                                            )
                                            .fill(fill)
                                            .stroke(Stroke::NONE)
                                            .corner_radius(CornerRadius::same(12))
                                            .min_size(egui::vec2(68.0, 46.0));
                                            if ui.add(btn).clicked() {
                                                app.ai_editor.selected_style_id = Some(cid);
                                                app.ai_editor.creating_custom = false;
                                                app.ai_editor.result_text = None;
                                                if !app.ai_editor.original_text.trim().is_empty() {
                                                    app.actions.push(Action::RunAiEditor);
                                                }
                                            }
                                        }
                                        // "+ Criar" custom style button
                                        let create_btn = egui::Button::new(
                                            RichText::new("➕\nCriar")
                                                .font(theme::medium(11.5))
                                                .color(palette.accent),
                                        )
                                        .fill(if app.ai_editor.creating_custom {
                                            palette.accent.gamma_multiply(0.2)
                                        } else {
                                            egui::Color32::TRANSPARENT
                                        })
                                        .stroke(Stroke::NONE)
                                        .corner_radius(CornerRadius::same(12))
                                        .min_size(egui::vec2(62.0, 46.0));
                                        if ui.add(create_btn).clicked() {
                                            app.ai_editor.creating_custom = !app.ai_editor.creating_custom;
                                        }
                                    });
                                });
                        });

                    if app.ai_editor.creating_custom {
                        ui.add_space(6.0);
                        Frame::new()
                            .fill(palette.panel)
                            .corner_radius(CornerRadius::same(12))
                            .inner_margin(Margin::same(10))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.add(
                                        egui::TextEdit::singleline(&mut app.ai_editor.new_style_name)
                                            .hint_text("Nome (ex.: Vendas)")
                                            .desired_width(130.0),
                                    );
                                    ui.add(
                                        egui::TextEdit::singleline(&mut app.ai_editor.new_style_prompt)
                                            .hint_text("Instrução para a IA...")
                                            .desired_width(175.0),
                                    );
                                    if ui.button("Salvar").clicked() {
                                        let name = app.ai_editor.new_style_name.trim().to_owned();
                                        let prompt = app.ai_editor.new_style_prompt.trim().to_owned();
                                        if !name.is_empty() && !prompt.is_empty() {
                                            let idx = app.settings.custom_ai_styles.len();
                                            app.settings.custom_ai_styles.push(CustomAiStyle {
                                                name,
                                                prompt,
                                            });
                                            app.mark_settings_dirty();
                                            app.ai_editor.selected_style_id = Some(format!("custom:{idx}"));
                                            app.ai_editor.new_style_name.clear();
                                            app.ai_editor.new_style_prompt.clear();
                                            app.ai_editor.creating_custom = false;
                                        }
                                    }
                                });
                            });
                    }
                }
                AiEditorTab::Translate => {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Traduzir para:")
                                .font(theme::medium(12.5))
                                .color(palette.secondary),
                        );
                        let current = app.ai_editor.target_lang.clone();
                        egui::ComboBox::from_id_salt("ai_editor_target_lang")
                            .selected_text(lang_label(&current))
                            .width(170.0)
                            .show_ui(ui, |ui| {
                                for lang in SUPPORTED_LANGS {
                                    if ui
                                        .selectable_label(lang.code == current, lang.label)
                                        .clicked()
                                    {
                                        app.ai_editor.target_lang = lang.code.to_owned();
                                        app.ai_editor.result_text = None;
                                        if !app.ai_editor.original_text.trim().is_empty() {
                                            app.actions.push(Action::RunAiEditor);
                                        }
                                    }
                                }
                            });
                    });
                }
                AiEditorTab::Fix => {
                    ui.label(
                        RichText::new("Corrige ortografia, acentuação e pontuação mantendo o sentido original.")
                            .font(theme::regular(12.0))
                            .color(palette.secondary),
                    );
                }
            }

            ui.add_space(10.0);

            // 3. Original + emojificar toggle + Result preview card
            Frame::new()
                .fill(palette.panel)
                .corner_radius(CornerRadius::same(16))
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Original")
                                .font(theme::medium(13.0))
                                .color(palette.text),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.checkbox(&mut app.ai_editor.emojify, "emojificar").changed()
                                && !app.ai_editor.original_text.trim().is_empty()
                                && (app.ai_editor.tab != AiEditorTab::Style
                                    || app.ai_editor.selected_style_id.is_some())
                            {
                                app.actions.push(Action::RunAiEditor);
                            }
                        });
                    });
                    ui.add_space(4.0);
                    egui::ScrollArea::vertical()
                        .id_salt("ai_editor_preview_scroll")
                        .max_height(155.0)
                        .show(ui, |ui| {
                            ui.add(
                                egui::TextEdit::multiline(&mut app.ai_editor.original_text)
                                    .hint_text("Digite ou cole o texto aqui...")
                                    .desired_rows(3)
                                    .desired_width(f32::INFINITY)
                                    .frame(Frame::NONE),
                            );
                            if let Some(res) = &app.ai_editor.result_text {
                                ui.add_space(8.0);
                                ui.separator();
                                ui.add_space(6.0);
                                ui.label(
                                    RichText::new("✨ Resultado")
                                        .font(theme::medium(12.5))
                                        .color(palette.accent),
                                );
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(res)
                                            .font(theme::regular(13.5))
                                            .color(palette.text),
                                    )
                                    .wrap(),
                                );
                            }
                            if let Some(err) = &app.ai_editor.error_text {
                                ui.add_space(6.0);
                                ui.label(
                                    RichText::new(err)
                                        .font(theme::regular(12.0))
                                        .color(egui::Color32::from_rgb(248, 113, 113)),
                                );
                            }
                        });
                });

            ui.add_space(12.0);

            // 4. Primary bottom action button
            let has_result = app.ai_editor.result_text.is_some();
            if has_result {
                ui.horizontal(|ui| {
                    let apply_btn = egui::Button::new(
                        RichText::new("Aplicar no compositor")
                            .font(theme::medium(13.5))
                            .color(egui::Color32::WHITE),
                    )
                    .fill(palette.accent)
                    .corner_radius(CornerRadius::same(14))
                    .min_size(egui::vec2(235.0, 40.0));
                    if ui.add(apply_btn).clicked() {
                        if let Some(res) = app.ai_editor.result_text.take() {
                            app.composer = res;
                            app.focus_composer = true;
                        }
                        close_now = true;
                    }
                    let retry_btn = egui::Button::new(
                        RichText::new("Gerar de novo")
                            .font(theme::medium(13.0))
                            .color(palette.text),
                    )
                    .fill(palette.panel)
                    .corner_radius(CornerRadius::same(14))
                    .min_size(egui::vec2(135.0, 40.0));
                    if ui.add(retry_btn).clicked() && !app.ai_editor.loading {
                        app.ai_editor.result_text = None;
                        app.ai_editor.error_text = None;
                        app.actions.push(Action::RunAiEditor);
                    }
                });
            } else {
                let can_run = !app.ai_editor.loading
                    && !app.ai_editor.original_text.trim().is_empty()
                    && (app.ai_editor.tab != AiEditorTab::Style
                        || app.ai_editor.selected_style_id.is_some());
                let cta_text = if app.ai_editor.loading {
                    "Processando com IA..."
                } else {
                    match app.ai_editor.tab {
                        AiEditorTab::Translate => "Traduzir texto",
                        AiEditorTab::Style => {
                            if app.ai_editor.selected_style_id.is_some() {
                                "Aplicar Estilo"
                            } else {
                                "Escolha o Estilo"
                            }
                        }
                        AiEditorTab::Fix => "Corrigir texto",
                    }
                };
                let btn = egui::Button::new(
                    RichText::new(cta_text)
                        .font(theme::medium(13.5))
                        .color(egui::Color32::WHITE),
                )
                .fill(if can_run {
                    palette.accent
                } else {
                    palette.accent.gamma_multiply(0.45)
                })
                .corner_radius(CornerRadius::same(14))
                .min_size(egui::vec2(ui.available_width(), 40.0));
                if ui.add_enabled(can_run, btn).clicked() {
                    app.actions.push(Action::RunAiEditor);
                }
            }
        });

    app.ai_editor.open = open && !close_now;
}
