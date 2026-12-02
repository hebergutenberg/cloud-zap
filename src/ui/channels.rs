//! Native WhatsApp Channels (`@newsletter`) navigation page.

use crate::app::App;
use crate::model::{Action, Page};
use egui::{Align2, Color32, CornerRadius, Margin, Rect, Sense, Stroke, Vec2};

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;

    egui::Frame::NONE
        .inner_margin(Margin {
            left: 20,
            right: 20,
            top: 38,
            bottom: 16,
        })
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Canais")
                        .strong()
                        .size(20.0)
                        .color(palette.text),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Voltar para Conversas").clicked() {
                        app.actions.push(Action::Open(Page::Chats));
                    }
                    ui.add_space(8.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut app.channels_search)
                            .hint_text("Pesquisar canais...")
                            .desired_width(220.0),
                    );
                });
            });

            ui.add_space(6.0);
            ui.label(
                egui::RichText::new("Canais do WhatsApp que você segue")
                    .size(12.5)
                    .color(palette.secondary),
            );
            ui.add_space(10.0);
            ui.separator();
            ui.add_space(10.0);

            let needle = app.channels_search.trim().to_lowercase();
            let mut channels: Vec<_> = app
                .chats
                .iter()
                .filter(|c| c.is_channel())
                .filter(|c| needle.is_empty() || c.name.to_lowercase().contains(&needle))
                .cloned()
                .collect();
            channels.sort_by(|a, b| {
                b.unread
                    .cmp(&a.unread)
                    .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            });

            if channels.is_empty() {
                ui.vertical_centered(|ui| {
                    ui.add_space(72.0);
                    ui.label(
                        egui::RichText::new(if needle.is_empty() {
                            "Nenhum canal seguido encontrado"
                        } else {
                            "Nenhum canal encontrado para esta pesquisa"
                        })
                        .strong()
                        .size(16.0)
                        .color(palette.text),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(
                            "Os canais que você segue no WhatsApp aparecem aqui automaticamente assim que forem sincronizados.",
                        )
                        .color(palette.secondary),
                    );
                });
                return;
            }

            egui::ScrollArea::vertical()
                .id_salt("whatsapp_channels_list")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let row_w = ui.available_width().min(780.0);
                    for chat in &channels {
                        let (rect, resp) =
                            ui.allocate_exact_size(Vec2::new(row_w, 66.0), Sense::click());
                        let fill = if resp.hovered() {
                            palette.surface_hover
                        } else {
                            palette.surface
                        };
                        ui.painter().rect_filled(rect, CornerRadius::same(12), fill);
                        ui.painter().rect_stroke(
                            rect,
                            CornerRadius::same(12),
                            Stroke::new(1.0, palette.outline),
                            egui::StrokeKind::Inside,
                        );

                        // Channel avatar
                        let av_rect = Rect::from_center_size(
                            egui::pos2(rect.left() + 34.0, rect.center().y),
                            Vec2::splat(42.0),
                        );
                        let picture = app.avatar(&chat.id);
                        let mut av_ui = ui.new_child(egui::UiBuilder::new().max_rect(av_rect));
                        super::widgets::avatar(
                            &mut av_ui,
                            &palette,
                            &chat.name,
                            &chat.id,
                            42.0,
                            picture.as_deref(),
                        );

                        // Channel name
                        ui.painter().text(
                            egui::pos2(rect.left() + 68.0, rect.top() + 23.0),
                            Align2::LEFT_CENTER,
                            &chat.name,
                            egui::FontId::proportional(14.5),
                            palette.text,
                        );

                        // Last post summary
                        let preview = chat
                            .last
                            .as_ref()
                            .map(|m| {
                                let s = m.summary.as_str();
                                let clipped: String = s.chars().take(72).collect();
                                if s.chars().count() > 72 {
                                    format!("{clipped}…")
                                } else {
                                    clipped
                                }
                            })
                            .unwrap_or_else(|| "Canal seguido".to_owned());

                        ui.painter().text(
                            egui::pos2(rect.left() + 68.0, rect.top() + 45.0),
                            Align2::LEFT_CENTER,
                            preview,
                            egui::FontId::proportional(12.0),
                            palette.secondary,
                        );

                        // Unread count pill on right
                        if chat.unread > 0 {
                            let pill_rect = Rect::from_center_size(
                                egui::pos2(rect.right() - 28.0, rect.center().y),
                                Vec2::new(34.0, 22.0),
                            );
                            ui.painter().rect_filled(
                                pill_rect,
                                CornerRadius::same(11),
                                palette.accent,
                            );
                            ui.painter().text(
                                pill_rect.center(),
                                Align2::CENTER_CENTER,
                                format!("{}", chat.unread),
                                egui::FontId::proportional(11.5),
                                Color32::WHITE,
                            );
                        }

                        if resp
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            app.actions.push(Action::Open(Page::Chats));
                            app.actions.push(Action::OpenChat(chat.id.clone()));
                        }
                        ui.add_space(6.0);
                    }
                });
        });
}
