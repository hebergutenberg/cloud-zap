//! Native Communities navigation page.

use crate::app::App;
use crate::model::{Action, ChatKind, Page};
use egui::{CornerRadius, Sense, Stroke, Vec2};

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;

    egui::Frame::NONE
        .inner_margin(egui::Margin {
            left: 20,
            right: 20,
            top: 38,
            bottom: 16,
        })
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Comunidades")
                        .strong()
                        .size(20.0)
                        .color(palette.text),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Voltar para Conversas").clicked() {
                        app.actions.push(Action::Open(Page::Chats));
                    }
                });
            });

            ui.add_space(12.0);
            ui.separator();
            ui.add_space(12.0);

            let groups: Vec<_> = app
                .chats
                .iter()
                .filter(|c| matches!(c.kind, ChatKind::Group))
                .cloned()
                .collect();

            if groups.is_empty() {
                ui.vertical_centered(|ui| {
                    ui.add_space(64.0);
                    ui.label(
                        egui::RichText::new("Nenhuma comunidade ou grupo encontrado")
                            .strong()
                            .size(16.0)
                            .color(palette.text),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(
                            "Suas comunidades e grupos vinculados aparecerão organizados aqui assim que forem sincronizados.",
                        )
                        .color(palette.secondary),
                    );
                });
                return;
            }

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for chat in &groups {
                        let (rect, resp) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width().min(640.0), 56.0),
                            Sense::click(),
                        );
                        let fill = if resp.hovered() {
                            palette.surface_hover
                        } else {
                            palette.surface
                        };
                        ui.painter().rect_filled(rect, CornerRadius::same(10), fill);
                        ui.painter().rect_stroke(
                            rect,
                            CornerRadius::same(10),
                            Stroke::new(1.0, palette.outline),
                            egui::StrokeKind::Inside,
                        );

                        ui.painter().text(
                            egui::pos2(rect.left() + 16.0, rect.top() + 20.0),
                            egui::Align2::LEFT_CENTER,
                            &chat.name,
                            egui::FontId::proportional(14.0),
                            palette.text,
                        );
                        let sub = if chat.unread > 0 {
                            format!("{} não lida(s)", chat.unread)
                        } else {
                            "Grupo / Comunidade".to_string()
                        };
                        ui.painter().text(
                            egui::pos2(rect.left() + 16.0, rect.top() + 39.0),
                            egui::Align2::LEFT_CENTER,
                            sub,
                            egui::FontId::proportional(12.0),
                            palette.secondary,
                        );

                        if resp.clicked() {
                            app.actions.push(Action::Open(Page::Chats));
                            app.actions.push(Action::OpenChat(chat.id.clone()));
                        }
                        ui.add_space(6.0);
                    }
                });
        });
}
