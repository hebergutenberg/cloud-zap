//! Command Palette (`Ctrl+Shift+K`): quick fuzzy navigation across chats and app commands.

use egui::{Align, CornerRadius, Frame, Key, Layout, Margin, Sense, Stroke, Vec2, vec2};

use crate::app::App;
use crate::i18n::gettext;
use crate::model::{Action, Dialog, Page};
use crate::settings::{ThemeChoice, ThemeStyle};
use crate::theme::{self, Icon};

const FIELD_ID: &str = "command-palette-search";

enum Entry {
    Chat {
        id: String,
        title: String,
    },
    Command {
        icon: Icon,
        title: String,
        shortcut: &'static str,
        action: Action,
    },
}

impl Entry {
    fn title(&self) -> &str {
        match self {
            Self::Chat { title, .. } | Self::Command { title, .. } => title,
        }
    }
}

pub fn show(app: &mut App, ctx: &egui::Context) {
    if !app.command_palette_open {
        return;
    }
    let palette = app.palette;
    let locale = app.locale;

    let mut close = ctx.input_mut(|input| super::keys::take_plain(input, Key::Escape));
    let mut move_delta: i32 = 0;
    let mut execute = false;
    ctx.input_mut(|input| {
        if super::keys::take_plain(input, Key::ArrowDown) {
            move_delta += 1;
        }
        if super::keys::take_plain(input, Key::ArrowUp) {
            move_delta -= 1;
        }
        if super::keys::take_plain(input, Key::Enter) {
            execute = true;
        }
    });

    let entries = build_entries(app, &app.command_palette_query);
    if entries.is_empty() {
        app.command_palette_selected = 0;
    } else {
        let len = entries.len() as i32;
        let next = (app.command_palette_selected as i32 + move_delta).rem_euclid(len) as usize;
        app.command_palette_selected = next;
    }

    let screen = ctx.content_rect();
    egui::Area::new(egui::Id::new("command-palette-backdrop"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (rect, response) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter()
                .rect_filled(rect, 0.0, egui::Color32::from_black_alpha(120));
            if response.clicked() {
                close = true;
            }
        });

    let width = (screen.width() - 32.0).clamp(320.0, 560.0);
    let pos = egui::pos2(screen.center().x - width / 2.0, screen.top() + 72.0);
    let mut chosen: Option<Action> = None;

    egui::Area::new(egui::Id::new("command-palette-modal"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            Frame::new()
                .fill(palette.overlay)
                .stroke(Stroke::new(1.0, palette.outline))
                .corner_radius(CornerRadius::same(12))
                .shadow(palette.modal_shadow())
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    ui.set_width(width - 24.0);
                    let mut query = app.command_palette_query.clone();
                    let response = ui.add(
                        egui::TextEdit::singleline(&mut query)
                            .id(egui::Id::new(FIELD_ID))
                            .font(theme::regular(15.0))
                            .text_color(palette.text)
                            .hint_text(gettext(locale, "Type a command or chat name…"))
                            .desired_width(f32::INFINITY),
                    );
                    if app.command_palette_focus {
                        app.command_palette_focus = false;
                        response.request_focus();
                    }
                    if query != app.command_palette_query {
                        app.command_palette_query = query;
                        app.command_palette_selected = 0;
                    }

                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(4.0);

                    egui::ScrollArea::vertical()
                        .id_salt("command-palette-list")
                        .max_height(340.0)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            if entries.is_empty() {
                                ui.add_space(12.0);
                                theme::text(
                                    ui,
                                    gettext(locale, "No matching chats or commands"),
                                    theme::regular(13.5),
                                    palette.secondary,
                                );
                                ui.add_space(12.0);
                                return;
                            }
                            for (index, entry) in entries.iter().enumerate() {
                                let selected = index == app.command_palette_selected;
                                let (rect, resp) = ui.allocate_exact_size(
                                    vec2(ui.available_width(), 36.0),
                                    Sense::click(),
                                );
                                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                                if selected || resp.hovered() {
                                    ui.painter().rect_filled(
                                        rect,
                                        CornerRadius::same(8),
                                        if selected {
                                            palette.surface_active
                                        } else {
                                            palette.surface_hover
                                        },
                                    );
                                }
                                let (icon, shortcut) = match entry {
                                    Entry::Chat { .. } => (Icon::MessageCircle, ""),
                                    Entry::Command { icon, shortcut, .. } => (*icon, *shortcut),
                                };
                                ui.scope_builder(
                                    egui::UiBuilder::new()
                                        .max_rect(rect.shrink2(vec2(10.0, 0.0)))
                                        .layout(Layout::left_to_right(Align::Center)),
                                    |ui| {
                                        theme::paint_icon(
                                            ui,
                                            icon,
                                            egui::Rect::from_center_size(
                                                ui.cursor().left_top() + Vec2::new(8.0, rect.height() / 2.0),
                                                Vec2::splat(16.0),
                                            ),
                                            16.0,
                                            if selected { palette.accent } else { palette.secondary },
                                        );
                                        ui.add_space(22.0);
                                        theme::text(
                                            ui,
                                            entry.title(),
                                            theme::medium(13.5),
                                            palette.text,
                                        );
                                        if !shortcut.is_empty() {
                                            ui.with_layout(
                                                Layout::right_to_left(Align::Center),
                                                |ui| {
                                                    theme::text(
                                                        ui,
                                                        shortcut,
                                                        theme::regular(11.5),
                                                        palette.dim,
                                                    );
                                                },
                                            );
                                        }
                                    },
                                );
                                if resp.clicked() {
                                    chosen = Some(entry_action(entry));
                                }
                            }
                        });
                });
        });

    if execute
        && chosen.is_none()
        && let Some(entry) = entries.get(app.command_palette_selected)
    {
        chosen = Some(entry_action(entry));
    }

    if let Some(action) = chosen {
        app.command_palette_open = false;
        app.command_palette_query.clear();
        app.actions.push(action);
    } else if close {
        app.command_palette_open = false;
        app.command_palette_query.clear();
    }
}

fn entry_action(entry: &Entry) -> Action {
    match entry {
        Entry::Chat { id, .. } => Action::OpenChat(id.clone()),
        Entry::Command { action, .. } => action.clone(),
    }
}

fn build_entries(app: &App, query: &str) -> Vec<Entry> {
    let locale = app.locale;
    let needle = crate::util::search_key(query.trim());

    let next_style = if app.settings.theme_style == ThemeStyle::Glass {
        ThemeStyle::Opaque
    } else {
        ThemeStyle::Glass
    };
    let next_theme = if app.palette.dark {
        ThemeChoice::SkyPulseLight
    } else {
        ThemeChoice::SkyPulseDark
    };

    let mut commands = vec![
        Entry::Command {
            icon: Icon::Shield,
            title: gettext(locale, "Toggle Privacy Blur").into_owned(),
            shortcut: "Ctrl+Shift+P",
            action: Action::TogglePrivacyBlur,
        },
        Entry::Command {
            icon: Icon::Settings,
            title: gettext(locale, "Open Settings").into_owned(),
            shortcut: "Ctrl+,",
            action: Action::Open(Page::Settings),
        },
        Entry::Command {
            icon: Icon::Plus,
            title: gettext(locale, "New chat").into_owned(),
            shortcut: "Ctrl+N",
            action: Action::ShowDialog(Dialog::NewChat),
        },
        Entry::Command {
            icon: Icon::PanelLeft,
            title: gettext(locale, "Toggle sidebar").into_owned(),
            shortcut: "Ctrl+B",
            action: Action::ToggleSidebar,
        },
        Entry::Command {
            icon: Icon::Image,
            title: gettext(locale, "Switch Liquid Glass / Opaque").into_owned(),
            shortcut: "",
            action: Action::SetThemeStyle(next_style),
        },
        Entry::Command {
            icon: Icon::Sun,
            title: gettext(locale, "Toggle Dark / Light theme").into_owned(),
            shortcut: "",
            action: Action::SetTheme(next_theme),
        },
        Entry::Command {
            icon: Icon::Phone,
            title: gettext(locale, "Calls").into_owned(),
            shortcut: "Ctrl+Shift+2",
            action: Action::Open(Page::Calls),
        },
        Entry::Command {
            icon: Icon::Star,
            title: gettext(locale, "Starred messages").into_owned(),
            shortcut: "",
            action: Action::ToggleStarred,
        },
    ];
    if app.settings.app_lock_hash.is_some() {
        commands.push(Entry::Command {
            icon: Icon::Lock,
            title: gettext(locale, "Lock Cloud Zap").into_owned(),
            shortcut: "Ctrl+Shift+L",
            action: Action::LockApp,
        });
    }

    let mut results: Vec<Entry> = commands
        .into_iter()
        .filter(|entry| {
            needle.is_empty() || crate::util::search_key(entry.title()).contains(&needle)
        })
        .collect();

    for chat in &app.chats {
        if chat.archived || chat.locked {
            continue;
        }
        let title = app.chat_title(chat);
        if needle.is_empty()
            || crate::util::search_matches(&crate::util::search_key(&title), query.trim())
        {
            results.push(Entry::Chat {
                id: chat.id.clone(),
                title,
            });
            if results.len() >= 25 {
                break;
            }
        }
    }
    results
}
