//! Privacy Blur helpers for protecting sensitive names, avatars, messages, and media
//! during screen sharing or public viewing (`Ctrl+Shift+P`).

use egui::{Color32, CornerRadius, Rect, Stroke};

use crate::settings::Settings;
use crate::theme::Palette;

/// Returns a redacted stand-in string when Privacy Blur hides names or messages.
pub fn redact(text: &str) -> String {
    let count = text.chars().count().clamp(4, 18);
    "•".repeat(count)
}

/// Whether contact/chat names should currently be masked.
pub fn mask_names(settings: &Settings) -> bool {
    settings.privacy_blur_active && settings.blur_names
}

/// Whether avatars should currently be masked.
pub fn mask_avatars(settings: &Settings) -> bool {
    settings.privacy_blur_active && settings.blur_avatars
}

/// Whether message previews and message text should currently be masked.
pub fn mask_messages(settings: &Settings) -> bool {
    settings.privacy_blur_active && settings.blur_messages
}

/// Whether photos, videos, and document previews should currently be masked.
pub fn mask_media(settings: &Settings) -> bool {
    settings.privacy_blur_active && settings.blur_media
}

/// Whether desktop notification previews must be hidden (explicit setting OR Privacy Blur).
pub fn hide_notification_content(settings: &Settings) -> bool {
    !settings.notification_content || settings.privacy_blur_active
}

/// Paints a soft frosted veil over `rect` unless the pointer is hovering it.
pub fn paint_veil(ui: &egui::Ui, rect: Rect, palette: &Palette, radius: u8, hovered: bool) {
    if hovered {
        return;
    }
    let fill = if palette.dark {
        Color32::from_rgba_unmultiplied(
            palette.surface.r(),
            palette.surface.g(),
            palette.surface.b(),
            238,
        )
    } else {
        Color32::from_rgba_unmultiplied(
            palette.surface.r(),
            palette.surface.g(),
            palette.surface.b(),
            242,
        )
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(radius), fill);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(radius),
        Stroke::new(1.0, palette.outline.gamma_multiply(0.6)),
        egui::StrokeKind::Inside,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn privacy_blur_gates_all_surfaces_and_notifications() {
        let mut settings = Settings::default();
        assert!(!settings.privacy_blur_active);
        assert!(!mask_names(&settings));
        assert!(!mask_avatars(&settings));
        assert!(!mask_messages(&settings));
        assert!(!mask_media(&settings));
        assert!(!hide_notification_content(&settings));

        settings.privacy_blur_active = true;
        assert!(mask_names(&settings));
        assert!(mask_avatars(&settings));
        assert!(mask_messages(&settings));
        assert!(mask_media(&settings));
        assert!(hide_notification_content(&settings));

        settings.blur_names = false;
        assert!(!mask_names(&settings));
        assert!(mask_messages(&settings));
        assert_eq!(redact("Maria Silva"), "•••••••••••");
    }
}
