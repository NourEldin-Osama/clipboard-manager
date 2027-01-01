//! The small window of the items waiting to be pasted in order. It stays
//! over the other programs and never takes the keyboard, so the text cursor
//! stays in the field the next item goes to.

use super::list_row::one_line;
use super::note::{corner, find_own_window, is_made, keep_quiet, quiet_builder};
use super::*;
use crate::app::paste_order::PasteOrder;

const WIDTH: f32 = 324.0;
const MARGIN: f32 = space::MEDIUM;
const HEADER: f32 = 32.0;
const ROW: f32 = 32.0;
const FOOTER: f32 = 36.0;

/// More items than this scroll.
const MOST_ROWS: usize = 8;

/// How wide the place of a row's number or check is.
const NUMBER_ROOM: f32 = 28.0;
const CHECK: f32 = 14.0;

/// How big the round badge under the next item's number is.
const NEXT_BADGE: f32 = 20.0;

/// How big the symbol before an item's name is, and how strong it stays on
/// an item already pasted.
const SYMBOL: f32 = 16.0;
const PASTED_SYMBOL: f32 = 0.6;

fn window_id() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("paste-order")
}

fn window_size(items: usize) -> Vec2 {
    let rows = items.min(MOST_ROWS) as f32 * ROW;
    Vec2::new(WIDTH, HEADER + rows + FOOTER + 2.0 * MARGIN)
}

/// What tells one waiting item from another: a small picture of a picture,
/// a color itself, or the symbol of the item's kind in its color.
enum Symbol {
    Picture(TextureHandle),
    Swatch(Color32),
    Icon(Icon, Color32),
}

impl Symbol {
    fn of(it: &Item, thumb: Option<TextureHandle>) -> Self {
        let is_text = it.kind == Kind::Text;
        if let Some(thumb) = thumb {
            Self::Picture(thumb)
        } else if let Some(color) = is_text.then(|| color_in(&it.text)).flatten() {
            Self::Swatch(color)
        } else if let Some(path) = is_text.then(|| path_in(&it.text)).flatten() {
            Self::Icon(grid::path_icon(path), kind_color(Kind::Files))
        } else {
            Self::Icon(item_icon(it), kind_color(it.kind))
        }
    }

    /// Paints it in `at`, `strength` strong.
    fn paint(&self, ui: &Ui, p: &egui::Painter, at: Rect, strength: f32) {
        let v = ui.visuals();
        let corner = CornerRadius::same(radius::SMALL);
        match self {
            Self::Picture(texture) => {
                // Its middle, as on a row.
                let size = texture.resolution_vec2();
                let part = Vec2::splat(size.min_elem()) / size;
                let middle = Rect::from_center_size(Pos2::new(0.5, 0.5), part);
                egui::Image::new((texture.id(), at.size()))
                    .uv(middle)
                    .tint(Color32::WHITE.gamma_multiply(strength))
                    .corner_radius(corner)
                    .paint_at(ui, at);
                let edge = Stroke::new(1.0, line_color(v.dark_mode));
                p.rect_stroke(at, corner, edge, egui::StrokeKind::Inside);
            }
            Self::Swatch(color) => {
                p.rect_filled(at.shrink(1.0), corner, color.gamma_multiply(strength));
            }
            Self::Icon(icon, color) => {
                let shade = text_shade(*color, v.dark_mode).gamma_multiply(strength);
                icons::paint(p, at, *icon, shade);
            }
        }
    }
}

/// What a click in the window asked for.
enum Asked {
    Close,
    Paste(usize),
}

impl App {
    /// The room the note leaves above the window, which has its corner of
    /// the screen first.
    pub(super) fn room_for_order(&self) -> f32 {
        let order = self.order.as_ref().filter(|order| !order.is_moved);
        order.map_or(0.0, |order| window_size(order.ids.len()).y + space::MEDIUM)
    }

    /// As with the note, the hidden main window keeps drawing until this
    /// one is made.
    pub(super) fn order_window_logic(&self, ctx: &egui::Context) {
        if self.order.is_some() && !is_made(ctx, window_id()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
            ctx.request_repaint();
        }
    }

    /// Draws the window while items wait. It is made empty and hidden first,
    /// as the note is. A frame without it closes it.
    pub(super) fn order_window(&mut self, ctx: &egui::Context) {
        let Some(order) = &mut self.order else {
            return;
        };
        let title = t!("order-window-title");
        if !is_made(ctx, window_id()) {
            let hidden = quiet_builder(&title).with_visible(false);
            ctx.show_viewport_deferred(window_id(), hidden, |_, _| {});
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
            ctx.request_repaint();
            return;
        }
        let size = window_size(order.ids.len());
        if order.at.is_none() {
            order.at = corner(ctx, size, 0.0);
        }
        let mut builder = quiet_builder(&title)
            .with_inner_size(size)
            .with_visible(true);
        if let Some(at) = order.at {
            builder = builder.with_position(at);
        }
        // Before it is first drawn: the title bar has to be off by then.
        if order.window_handle.is_none() {
            order.window_handle = find_own_window(&title);
        }
        ctx.show_viewport_immediate(window_id(), builder, |ui, _| self.order_ui(ui));
        let Some(order) = &mut self.order else {
            return;
        };
        if order
            .window_handle
            .is_some_and(|handle| !keep_quiet(handle))
        {
            order.window_handle = None;
        }
    }

    pub(in crate::app) fn order_ui(&mut self, ui: &mut Ui) {
        let Some(order) = &self.order else {
            return;
        };
        let frame = ui.ctx().cumulative_pass_nr();
        let media = &mut self.media;
        let mut items: Vec<(String, Option<Symbol>)> = Vec::with_capacity(order.ids.len());
        for id in &order.ids {
            let Some(it) = self.library.get(*id) else {
                items.push(Default::default());
                continue;
            };
            let seen = (&mut media.thumb_seen, frame);
            let thumb = thumb_for(it, &media.thumbs, &mut media.loader, seen);
            items.push((row_title(it), Some(Symbol::of(it, thumb))));
        }
        let keys = self.cfg.paste_order_hotkey.clone();
        let is_key_used_twice = self.is_order_key_used_twice();
        let mut asked = None;
        let v = ui.visuals().clone();
        let fill = if v.dark_mode {
            v.window_fill
        } else {
            Color32::WHITE
        };
        let card = ui.ctx().content_rect();
        let edge = Stroke::new(1.0, line_color(v.dark_mode));
        let square = CornerRadius::ZERO;
        ui.painter()
            .rect(card, square, fill, edge, egui::StrokeKind::Inside);
        let header = Rect::from_min_size(
            card.min + Vec2::splat(MARGIN),
            Vec2::new(card.width() - 2.0 * MARGIN, HEADER),
        );
        // Dragging the window by its title moves it off what it covers.
        let handle = ui.interact(header, egui::Id::unique("order-title"), Sense::drag());
        self.drag_order_window(ui.ctx(), &handle);
        let Some(order) = &self.order else {
            return;
        };
        let mut content = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(card.shrink(MARGIN))
                .layout(Layout::top_down(Align::Min)),
        );
        let ui = &mut content;
        ui.spacing_mut().item_spacing.y = 0.0;
        row_of(ui, HEADER, |ui| {
            title_lbl(ui, &t!("order-title"), size::BODY, v.strong_text_color());
            ui.add_space(space::TINY);
            let total = order.ids.len();
            let place = (order.next + 1).min(total);
            let count = t!("order-count", place = place, total = total);
            lbl(ui, &count, size::SMALL, v.weak_text_color());
            far(ui, |ui| {
                let size = Vec2::splat(SMALL_CLOSE_BUTTON);
                let close = t!("order-close");
                let cross = SMALL_CLOSE_CROSS;
                if icon_button_ex(ui, Icon::Close, &close, size, cross, None, None).clicked() {
                    asked = Some(Asked::Close);
                }
            });
        });
        let height = items.len().min(MOST_ROWS) as f32 * ROW;
        let scroll_bar_room = if items.len() > MOST_ROWS {
            space::MEDIUM
        } else {
            0.0
        };
        egui::ScrollArea::vertical()
            .max_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_max_width(ui.available_width() - scroll_bar_room);
                for (place, (name, symbol)) in items.iter().enumerate() {
                    let row = order_row(ui, order, place, name, symbol.as_ref());
                    if place == order.next {
                        // The next one and what comes after it stay in view.
                        row.scroll_to_me(Some(Align::Center));
                    }
                    if row.clicked() {
                        asked = Some(Asked::Paste(place));
                    }
                }
            });
        row_of(ui, FOOTER, |ui| {
            let weak = v.weak_text_color();
            if order.waits_for_paste() {
                let amber = text_shade(AMBER, v.dark_mode);
                lbl(ui, &t!("toast-paste-failed"), size::SMALL, amber);
            } else if order.is_done() {
                lbl(ui, &t!("order-done"), size::SMALL, weak);
            } else if order.has_key {
                shortcut::keycaps(ui, &keys, false);
                lbl(ui, &t!("order-next"), size::SMALL, weak);
            } else if keys.trim().is_empty() || is_key_used_twice {
                lbl(ui, &t!("order-click"), size::SMALL, weak);
            } else {
                let taken = t!("order-key-taken", keys = keys.trim());
                lbl(ui, &taken, size::SMALL, weak);
            }
        });
        match asked {
            None => {}
            Some(Asked::Close) => self.end_paste_order(),
            Some(Asked::Paste(place)) => {
                // The window never comes to the front, so the program in
                // front is the one with the text cursor.
                let target = paste::window_in_front();
                if target != paste::NO_WINDOW {
                    self.paste_from_order(place, target);
                }
            }
        }
    }

    /// Moves the window with the pointer. Windows' own moving of a window
    /// would bring it to the front.
    fn drag_order_window(&mut self, ctx: &egui::Context, handle: &egui::Response) {
        let Some(order) = &mut self.order else {
            return;
        };
        if !handle.dragged() {
            order.grip = None;
            return;
        }
        let Some(pointer) = crate::screen::pointer() else {
            return;
        };
        let points = pointer.scale * ctx.zoom_factor();
        let pointer = (pointer.at.to_vec2() / points).to_pos2();
        let Some(at) = order.at else {
            return;
        };
        let grip = *order.grip.get_or_insert(pointer - at);
        order.at = Some(pointer - grip);
        order.is_moved = true;
        ctx.request_repaint();
    }
}

/// One waiting item: pasted ones checked and gray, the next one lit, each
/// with its number and its symbol. A click pastes it.
fn order_row(
    ui: &mut Ui,
    order: &PasteOrder,
    place: usize,
    name: &str,
    symbol: Option<&Symbol>,
) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW), Sense::click());
    let is_next = place == order.next;
    let is_pasted = place < order.next;
    let v = ui.visuals();
    let fill = if is_next {
        Some(theme::selected_row(accent(), v.dark_mode))
    } else {
        let lit = v.widgets.hovered.weak_bg_fill;
        response.hovered().then_some(lit)
    };
    let p = ui.painter_at(rect);
    if let Some(fill) = fill {
        p.rect_filled(rect, CornerRadius::same(radius::MEDIUM), fill);
    }
    let weak = v.weak_text_color();
    let color = if is_pasted {
        weak
    } else {
        v.strong_text_color()
    };
    // Laid out left to right, then mirrored for Arabic.
    let at = |x: f32, size: Vec2| {
        let y = rect.center().y - size.y / 2.0;
        flip(rect, Rect::from_min_size(Pos2::new(x, y), size))
    };
    let number_middle = rect.left() + NUMBER_ROOM / 2.0;
    let is_only_copied = order.is_only_copied(place);
    if is_pasted {
        let (icon, color) = if is_only_copied {
            (Icon::Copy, AMBER)
        } else {
            (Icon::Check, GREEN)
        };
        let mark = at(number_middle - CHECK / 2.0, Vec2::splat(CHECK));
        icons::paint(&p, mark, icon, text_shade(color, v.dark_mode));
    } else {
        let color = if is_next { Color32::WHITE } else { weak };
        // The next one's number stands out as the numbers of the items
        // selected together do.
        if is_next {
            let badge = at(number_middle - NEXT_BADGE / 2.0, Vec2::splat(NEXT_BADGE));
            let round = CornerRadius::same(radius::ROUND);
            p.rect_filled(badge, round, button_fill(accent()));
        }
        let number = (place + 1).to_string();
        let digits = line_galley(ui, &number, semibold(size::SMALL), color);
        let middle = at(number_middle, Vec2::ZERO).min;
        let digits_at = Align2::CENTER_CENTER.anchor_size(middle, digits.size());
        p.galley(digits_at.min, digits, color);
    }
    if let Some(symbol) = symbol {
        let strength = if is_pasted { PASTED_SYMBOL } else { 1.0 };
        let place = at(rect.left() + NUMBER_ROOM, Vec2::splat(SYMBOL));
        symbol.paint(ui, &p, place, strength);
    }
    let name_start = NUMBER_ROOM + SYMBOL + space::SMALL;
    let room = rect.width() - name_start - space::SMALL;
    let font = FontId::proportional(size::CONTROL);
    let line = one_line(ui, name, &[], font, color, room);
    let text = at(rect.left() + name_start, line.size());
    p.galley(text.min, line, color);
    let spoken = if is_pasted && is_only_copied {
        t!("order-only-copied", name = name)
    } else if is_pasted {
        t!("order-pasted", name = name)
    } else {
        name.to_string()
    };
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), is_next, &spoken)
    });
    response
}
