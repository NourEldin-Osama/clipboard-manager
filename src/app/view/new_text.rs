//! A text the user writes in the app itself, such as a reply they send every
//! day: a small window asks for its name and its words. It joins the history
//! pinned, so it always stays.

use eframe::egui::text_edit::TextEditState;

use super::*;

/// How wide the window's content is at most, and the room it keeps from the
/// edges of the app's window.
const DIALOG_WIDTH: f32 = 460.0;
const WINDOW_ROOM: f32 = 48.0;

/// How tall the title's row and the button's row are.
const BAR_HEIGHT: f32 = CLOSE_BUTTON;

/// How much of the app's window the rows around the text take: a longer
/// text scrolls in what is left.
const AROUND_TEXT: f32 = 300.0;
const LEAST_TEXT_HEIGHT: f32 = 80.0;

/// How many lines the empty text field shows, where they fit.
const TEXT_ROWS: usize = 6;

const PIN_ICON: f32 = 14.0;

pub(super) const SAVE_KEYS: &str = "Ctrl+Enter";

/// The window that asks for a new text. Closing it keeps the words for the
/// next time it opens, until they are saved.
#[derive(Default)]
pub(in crate::app) struct NewText {
    pub(super) is_open: bool,
    name: String,
    text: String,
    /// The first empty field takes the keyboard in the next frame.
    focus: bool,
}

/// What the window's buttons and keys ask for.
#[derive(Clone, Copy, PartialEq)]
enum Answer {
    Close,
    Save,
}

/// The box of one of the window's fields: an edge of its own, as the dark
/// theme's field is as dark as the window, and the accent's edge while the
/// field `id` has the keyboard.
pub(super) fn field_box(ui: &Ui, id: egui::Id) -> Frame {
    let v = ui.visuals();
    let edge = if ui.memory(|m| m.has_focus(id)) {
        v.selection.stroke
    } else {
        Stroke::new(1.0, line_color(v.dark_mode))
    };
    Frame::new()
        .fill(theme::search_fill(v.dark_mode))
        .stroke(edge)
        .corner_radius(CornerRadius::same(radius::MEDIUM))
        .inner_margin(Margin::symmetric(space::SMALL as i8, space::TINY as i8))
}

fn name_field() -> egui::Id {
    egui::Id::unique("new-text-name")
}

fn text_field() -> egui::Id {
    egui::Id::unique("new-text")
}

impl NewText {
    /// Spaces alone are nothing to paste.
    fn has_text(&self) -> bool {
        !self.text.trim().is_empty()
    }

    fn show(&mut self, ui: &mut Ui, text_height: f32) -> Option<Answer> {
        let mut answer = None;
        let strong = ui.visuals().strong_text_color();
        let weak = ui.visuals().weak_text_color();
        row_of(ui, BAR_HEIGHT, |ui| {
            title_lbl(ui, &t!("new-text-title"), size::LARGE, strong);
            far(ui, |ui| {
                let size = Vec2::splat(CLOSE_BUTTON);
                let tip = hint(&t!("new-text-close"), "Esc");
                if icon_button_ex(ui, Icon::Close, &tip, size, CLOSE_CROSS, None, None).clicked() {
                    answer = Some(Answer::Close);
                }
            });
        });
        ui.add_space(space::MEDIUM);
        // Read before the fields are drawn, so Ctrl+Enter adds no line.
        let saves = ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::Enter));
        row(ui, |ui| {
            lbl(ui, &t!("item-name"), size::CONTROL, strong);
        });
        let name = field_box(ui, name_field())
            .show(ui, |ui| {
                ui.add(
                    Field::singleline(&mut self.name)
                        .id(name_field())
                        .frame(Frame::NONE)
                        .hint_text(txt(&t!("item-name-hint"), size::BODY, None))
                        .align(start_anchor(Align::Center))
                        .desired_width(ui.available_width())
                        .font(FontId::proportional(size::BODY)),
                )
            })
            .inner;
        set_name(&name, &t!("item-name"));
        // Enter goes on from the name to the text.
        let goes_on = name.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        ui.add_space(space::SMALL);
        row(ui, |ui| {
            lbl(ui, &t!("new-text-text"), size::CONTROL, strong);
        });
        let font = FontId::proportional(size::BODY);
        let row_height = ui.fonts_mut(|f| f.row_height(&font));
        let rows_that_fit = ((text_height - space::MEDIUM) / row_height).floor() as usize;
        // The box stays still around a long text, which scrolls inside it.
        field_box(ui, text_field()).show(ui, |ui| {
            egui::ScrollArea::vertical()
                .max_height(text_height)
                .show(ui, |ui| {
                    let text = ui.add(
                        Field::multiline(&mut self.text)
                            .id(text_field())
                            .frame(Frame::NONE)
                            .desired_width(ui.available_width())
                            .desired_rows(TEXT_ROWS.min(rows_that_fit))
                            .font(font),
                    );
                    set_name(&text, &t!("new-text-text"));
                });
        });
        if std::mem::take(&mut self.focus) {
            let first = if self.name.is_empty() {
                name_field()
            } else {
                text_field()
            };
            ui.memory_mut(|m| m.request_focus(first));
        } else if goes_on {
            ui.memory_mut(|m| m.request_focus(text_field()));
        }
        ui.add_space(space::LARGE);
        let has_text = self.has_text();
        row_of(ui, BAR_HEIGHT, |ui| {
            let (place, _) = ui.allocate_exact_size(Vec2::splat(PIN_ICON), Sense::hover());
            let pin = pin_color(accent(), ui.visuals().dark_mode);
            icons::paint(ui.painter(), place, Icon::PinFilled, pin);
            lbl(ui, &t!("new-text-pinned"), size::SMALL, weak);
            far(ui, |ui| {
                let button = ui
                    .add_enabled_ui(has_text, |ui| primary_button(ui, &t!("details-save")))
                    .inner;
                if tip(button, &hint(&t!("details-save"), SAVE_KEYS)).clicked() {
                    answer = Some(Answer::Save);
                }
            });
        });
        if saves && has_text {
            answer = Some(Answer::Save);
        }
        answer
    }
}

impl App {
    /// Opens the window for a new text. The popup is too small for it, and
    /// closes as soon as another window is used: the full window takes it.
    pub(super) fn open_new_text(&mut self, in_popup: bool) {
        self.new_text.is_open = true;
        self.new_text.focus = true;
        if in_popup {
            self.win.show_full();
        }
    }

    /// Draws the window for a new text while it is open.
    pub(super) fn new_text_window(&mut self, ctx: &egui::Context) {
        if !self.new_text.is_open {
            return;
        }
        let window = ctx.content_rect().size();
        let width = (window.x - 2.0 * WINDOW_ROOM).clamp(200.0, DIALOG_WIDTH);
        let text_height = (window.y - AROUND_TEXT).max(LEAST_TEXT_HEIGHT);
        let frame = Frame::popup(&ctx.global_style()).inner_margin(Margin::same(space::HUGE as i8));
        let shown = egui::Modal::new(egui::Id::unique("new-text-window"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(width);
                self.new_text.show(ui, text_height)
            });
        ctx.accesskit_node_builder(shown.response.id, |node| {
            node.set_role(egui::accesskit::Role::Dialog);
            node.set_label(t!("new-text-title"));
        });
        // Esc or a click beside it closes it; the words stay for next time.
        let closes = shown.should_close().then_some(Answer::Close);
        match shown.inner.or(closes) {
            None => return,
            Some(Answer::Close) => self.new_text.is_open = false,
            Some(Answer::Save) => {
                // Not saved: the words stay, and the error says why.
                if !self.save_new_text() {
                    return;
                }
                self.new_text = NewText::default();
                // egui keeps what the fields had for their Undo.
                ctx.data_mut(|data| {
                    data.remove::<TextEditState>(name_field());
                    data.remove::<TextEditState>(text_field());
                });
            }
        }
        self.after_dialog();
    }

    /// Adds the text the user wrote, pinned. The same text already in the
    /// history takes the name and the pin instead, so it is there once.
    /// Returns whether it is in the history now.
    fn save_new_text(&mut self) -> bool {
        let (name, text) = (self.new_text.name.clone(), self.new_text.text.clone());
        let there = self.library.clipboard_text(&text).map(|it| it.id);
        let id = match there {
            Some(id) => {
                if self.library.get(id).is_some_and(|it| !it.pinned) {
                    self.toggle_pin(id);
                }
                if !name.trim().is_empty() {
                    self.rename(id, &name);
                }
                id
            }
            None => {
                let kind = crate::store::text_kind(&text);
                let id = self.library.new_id();
                let mut item = Item::new(id, kind, Origin::Clipboard, text.into());
                item.name = crate::library::clean_name(&name);
                item.pinned = true;
                if !self.add_item(item) {
                    return false;
                }
                id
            }
        };
        // A search or a filter could leave it out of the list.
        self.list = ListState::fresh();
        self.list.selected = Some(id);
        self.scroll_to_selected = true;
        self.dirty = true;
        let toast = self.toast_with(t!("toast-new-text"), Duration::from_secs(3));
        toast.icon = Some(Icon::PinFilled);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_of_spaces_is_not_saved() {
        let mut new = NewText::default();
        assert!(!new.has_text());
        new.text = " \n\t".into();
        assert!(!new.has_text());
        new.text = "Hello,\nthank you.".into();
        assert!(new.has_text());
    }
}
