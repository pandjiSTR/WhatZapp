//! A visual curtain for the chat screen. Replace the item's paint commands
//! before submission so even a transparent wallpaper cannot show through it.
//! Layout, scroll anchoring, hit testing and accessibility stay unchanged.

use crate::{settings::Settings, theme::Palette};
use egui::{Color32, Rect, Shape, Ui, pos2, vec2};

#[derive(Clone, Copy)]
pub(super) enum Mask {
    Off,
    On { hover: bool },
}

impl Mask {
    pub fn from_settings(settings: &Settings) -> Self {
        if settings.screen_privacy {
            Self::On {
                hover: settings.privacy_hover,
            }
        } else {
            Self::Off
        }
    }

    pub fn begin(self, ui: &Ui) -> Option<Paint> {
        let Self::On { hover } = self else {
            return None;
        };
        let layer = ui.layer_id();
        let start = ui
            .ctx()
            .graphics(|g| g.get(layer).map_or(0, |list| list.next_idx().0));
        Some(Paint { start, hover })
    }
}

pub(super) struct Paint {
    start: usize,
    hover: bool,
}

impl Paint {
    // Every item begins and ends on its parent's layer. Leave the slots in
    // place because the selection and RTL code refer to shapes by index.
    fn conceal(self, ui: &Ui, rect: Rect) -> bool {
        if !rect.is_positive()
            || !ui.is_rect_visible(rect)
            || (self.hover && ui.input(|i| i.focused) && ui.rect_contains_pointer(rect))
        {
            return false;
        }
        let layer = ui.layer_id();
        ui.ctx().graphics_mut(|graphics| {
            let list = graphics.entry(layer);
            for i in self.start..list.next_idx().0 {
                list.mutate_shape(egui::layers::ShapeIdx(i), |item| item.shape = Shape::Noop);
            }
        });
        true
    }

    pub fn row(self, ui: &Ui, rect: Rect, palette: &Palette, selected: bool) {
        if !self.conceal(ui, rect) {
            return;
        }
        if selected {
            ui.painter()
                .rect_filled(super::widgets::row_card(rect), 12.0, palette.surface_active);
        }
        let middle = rect.center().y;
        let size = (rect.height() - 12.0).clamp(12.0, 42.0);
        let center = if rect.width() < 90.0 {
            rect.center()
        } else if super::mirror::rtl(ui.ctx()) {
            pos2(rect.right() - 36.0, middle)
        } else {
            pos2(rect.left() + 36.0, middle)
        };
        let paint = ui.painter_at(rect);
        soft(
            &paint,
            Rect::from_center_size(center, egui::Vec2::splat(size)),
            palette.secondary,
        );
        if rect.width() < 90.0 {
            return;
        }
        let room = (rect.width() - 90.0).min(230.0);
        for (dy, fraction) in [(-9.0, 0.54), (10.0, 0.9)] {
            let w = room * fraction;
            let x = if super::mirror::rtl(ui.ctx()) {
                rect.right() - 70.0 - w
            } else {
                rect.left() + 70.0
            };
            soft(
                &paint,
                Rect::from_min_size(pos2(x, middle + dy - 5.0), vec2(w, 10.0)),
                palette.secondary,
            );
        }
    }

    pub fn bubble(self, ui: &Ui, rect: Rect, fill: Color32, ink: Color32) {
        if !self.conceal(ui, rect) {
            return;
        }
        let paint = ui.painter_at(rect);
        paint.rect_filled(rect, 9.0, fill);
        let lines = (rect.height() / 21.0).floor().clamp(1.0, 5.0) as usize;
        for i in 0..lines {
            let y = rect.center().y + (i as f32 - (lines - 1) as f32 / 2.0) * 19.0;
            let w = (rect.width() - 22.0).max(4.0) * if i + 1 == lines { 0.78 } else { 1.0 };
            soft(
                &paint,
                Rect::from_min_size(pos2(rect.left() + 11.0, y - 5.0), vec2(w, 10.0)),
                ink,
            );
        }
    }
}

fn soft(painter: &egui::Painter, rect: Rect, color: Color32) {
    let blur = egui::epaint::Shadow {
        offset: [0, 0],
        blur: 9,
        spread: 0,
        color: color.gamma_multiply(0.35),
    };
    painter.add(blur.as_shape(rect, egui::CornerRadius::from(rect.height() / 2.0)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_privacy_removes_original_paint_even_over_transparent_content() {
        let ctx = egui::Context::default();
        for enabled in [false, true] {
            let settings = Settings {
                screen_privacy: enabled,
                privacy_hover: false,
                ..Default::default()
            };
            let mut out = ctx.run_ui(Default::default(), |ui| {
                let mark = Mask::from_settings(&settings).begin(ui);
                let rect = Rect::from_min_size(pos2(50.0, 50.0), vec2(120.0, 40.0));
                ui.painter().rect_filled(rect, 0.0, Color32::RED);
                if let Some(mark) = mark {
                    mark.bubble(ui, rect, Color32::BLACK, Color32::WHITE);
                }
            });
            out.textures_delta.clear();
            let visible = out
                .shapes
                .iter()
                .any(|s| matches!(&s.shape, Shape::Rect(r) if r.fill == Color32::RED));
            assert_eq!(visible, !enabled);
        }
    }
}
