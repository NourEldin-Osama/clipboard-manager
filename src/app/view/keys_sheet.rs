//! The sheet of every key: F1 opens it over the full window or the popup;
//! F1, Esc, its cross or a click beside it closes it. The keys stand on
//! cards by what they are for, all in one view in a wide window, and
//! typing leaves the ones with those words.

use super::*;
use theme::symbols;

/// What a key does, in a few words, then its keys.
type KeyRow = (String, String);

/// The keys for one thing, on a card of their own.
struct KeyGroup {
    icon: Icon,
    color: Color32,
    title: String,
    rows: Vec<KeyRow>,
}

/// Every key that works in this window, by what it is for, leaving out the
/// ones turned off in Settings. What works in every program comes first.
fn key_groups(c: &Config, in_popup: bool) -> Vec<KeyGroup> {
    let k = &c.keys;
    let fixed = |what: String, keys: &str| (what, keys.to_string());
    let mut everywhere = vec![(t!("keys-open-popup"), c.popup_hotkey.clone())];
    if cfg!(windows) && c.win_v {
        everywhere.push((t!("keys-open-popup"), "Win+V".into()));
    }
    everywhere.extend([
        (t!("keys-open-window"), c.window_hotkey.clone()),
        (t!("keys-skip-next"), c.ignore_next_hotkey.clone()),
        (t!("keys-paste-next"), c.paste_order_hotkey.clone()),
    ]);
    let paste = vec![
        (t!("keys-paste"), k.paste.clone()),
        (t!("keys-paste-plain"), k.paste_plain.clone()),
        (t!("keys-copy-only"), k.copy_only.clone()),
        (t!("keys-quick-paste"), t!("quick-paste-keys")),
    ];
    let mut item = vec![
        (t!("keys-pin"), k.pin.clone()),
        fixed(t!("keys-name"), "F2"),
    ];
    // The popup has neither the grid, nor tags, nor views; it keeps one
    // item selected at a time, and full screen takes the full window.
    if !in_popup {
        item.push((t!("keys-tag"), k.tag.clone()));
        item.push((t!("keys-details"), k.details.clone()));
    }
    item.extend([
        fixed(t!("keys-menu"), "Shift+F10"),
        (t!("keys-delete"), k.delete.clone()),
        fixed(t!("keys-delete-alone"), "Delete"),
        fixed(t!("keys-undo-delete"), "Ctrl+Z"),
    ]);
    if !in_popup {
        item.push(fixed(t!("keys-full-screen"), "F11"));
    }
    let mut moving = vec![fixed(t!("keys-move"), "Up+Down")];
    if in_popup {
        moving.push(fixed(t!("keys-kinds"), "Left+Right"));
    } else {
        let click = t!("keys-click");
        moving.extend([
            fixed(t!("keys-move-grid"), "Left+Right"),
            (t!("keys-select-one"), format!("Ctrl+{click}")),
            (t!("keys-select-up-to"), format!("Shift+{click}")),
            fixed(t!("keys-select-next"), "Shift+Up+Down"),
            fixed(t!("keys-select-all"), "Ctrl+A"),
        ]);
    }
    let mut window = vec![fixed(t!("keys-new-text"), "Ctrl+N")];
    if !in_popup {
        window.push((t!("keys-view"), k.view.clone()));
    }
    window.extend([
        fixed(t!("keys-close-messages"), messages::CLOSE_ALL_KEYS),
        fixed(t!("keys-back"), "Escape"),
        fixed(t!("keys-this-sheet"), "F1"),
    ]);
    [
        (
            Icon::Globe,
            symbols::BLUE,
            t!("keys-group-everywhere"),
            everywhere,
        ),
        (
            Icon::Clipboard,
            symbols::GREEN,
            t!("keys-group-paste"),
            paste,
        ),
        (Icon::Edit, symbols::AMBER, t!("keys-group-item"), item),
        (Icon::Check, symbols::TEAL, t!("keys-group-move"), moving),
        (
            Icon::AppGeneric,
            symbols::VIOLET,
            t!("keys-group-window"),
            window,
        ),
    ]
    .into_iter()
    .map(|(icon, color, title, mut rows)| {
        rows.retain(|(_, keys)| !keys.trim().is_empty());
        KeyGroup {
            icon,
            color,
            title,
            rows,
        }
    })
    .filter(|group| !group.rows.is_empty())
    .collect()
}

/// The rows of `groups` that have `words` in what they do, their keys or
/// their group's title. A letter beside other words is a key's own name
/// first: "ctrl l" finds Ctrl+L and not every row with an L in it.
fn with_words(groups: Vec<KeyGroup>, words: &[String]) -> Vec<KeyGroup> {
    let is_letter = |word: &String| word.chars().count() == 1;
    let (letters, longer): (Vec<String>, Vec<String>) = words.iter().cloned().partition(is_letter);
    let has_letter_key = |keys: &str| {
        let is_a_key = |letter: &String| keys.split('+').any(|key| key.to_lowercase() == *letter);
        letters.iter().all(is_a_key)
    };
    let finds = |group: &KeyGroup, (what, keys): &KeyRow, by_key: bool| {
        let names = keys.replace('+', " ");
        let texts = [what.as_str(), &names, &group.title];
        if by_key {
            has_letter_key(keys) && matches(&longer, &texts)
        } else {
            matches(words, &texts)
        }
    };
    let has_both = !letters.is_empty() && !longer.is_empty();
    let has_row = |group: &KeyGroup| group.rows.iter().any(|row| finds(group, row, true));
    let by_key = has_both && groups.iter().any(has_row);
    let mut found = groups;
    for group in &mut found {
        let rows = std::mem::take(&mut group.rows);
        let kept = rows.into_iter().filter(|row| finds(group, row, by_key));
        group.rows = kept.collect();
    }
    found.retain(|group| !group.rows.is_empty());
    found
}

/// What a click in the sheet asks for.
#[derive(Clone, Copy, PartialEq)]
enum Asked {
    Close,
    /// Settings, where the keys that can change are changed.
    Change,
}

impl App {
    /// Draws the sheet while it is open over this window.
    pub(super) fn keys_sheet(&mut self, ctx: &egui::Context, in_popup: bool) {
        if self.keys_sheet != Some(in_popup) {
            return;
        }
        match sheet(ctx, key_groups(&self.cfg, in_popup), in_popup) {
            None => {}
            Some(Asked::Close) => self.keys_sheet = None,
            Some(Asked::Change) => {
                self.keys_sheet = None;
                self.open_settings(SettingsPage::Shortcuts);
            }
        }
    }

    /// Esc in the sheet: it empties the search first, then closes the sheet.
    pub(super) fn leave_keys_sheet(&mut self, ctx: &egui::Context) {
        let search = ctx.data(|d| d.get_temp::<String>(search_id()));
        if search.is_some_and(|search| !search.is_empty()) {
            ctx.data_mut(|d| d.insert_temp(search_id(), String::new()));
        } else {
            self.keys_sheet = None;
        }
    }
}

/// The keys that select several items, for Settings.
pub(crate) fn select_rows() -> [KeyRow; 4] {
    let click = t!("keys-click");
    [
        (
            t!("settings-shortcut-select-one-more"),
            format!("Ctrl+{click}"),
        ),
        (
            t!("settings-shortcut-select-up-to"),
            format!("Shift+{click}"),
        ),
        (t!("settings-shortcut-select-next"), "Shift+Up+Down".into()),
        (t!("settings-shortcut-select-all"), "Ctrl+A".into()),
    ]
}

fn search_id() -> egui::Id {
    egui::Id::unique("keys-sheet-search")
}

/// The room the sheet keeps from the popup's edges: the popup is small, so
/// less than from the full window's.
const POPUP_ROOM: f32 = space::MEDIUM;

/// Up to three columns of cards, as many as fit at this width, each at most
/// this wide, or wider when it is the only one, so its card is as wide as
/// the title's row over it. And the gap between two cards.
const MOST_COLUMNS: usize = 3;
const COLUMN_LEAST: f32 = 290.0;
const COLUMN_MOST: f32 = 350.0;
const ONLY_COLUMN_MOST: f32 = 460.0;
const CARD_GAP: f32 = space::MEDIUM;

/// The room inside a card, its title's row with the gap under it, and how
/// tall a key's row is.
const CARD_PAD: f32 = space::MEDIUM;
const TITLE_ROW: f32 = 28.0;
const TITLE_GAP: f32 = space::TINY;
const KEY_ROW: f32 = 32.0;

/// How big a group's tile and the symbol in it are.
const GROUP_TILE: f32 = 26.0;
const GROUP_SYMBOL: f32 = 15.0;

/// How wide the search in the title's row is.
const SEARCH_WIDTH: f32 = 230.0;
const POPUP_SEARCH_WIDTH: f32 = 196.0;
const SEARCH_LEAST: f32 = 90.0;

/// How tall a group's card is, its thin edge too, while each of its rows is
/// on one line.
fn card_height(rows: usize) -> f32 {
    2.0 * (CARD_PAD + 1.0) + TITLE_ROW + TITLE_GAP + rows as f32 * KEY_ROW
}

/// How many columns fit in `room`, and how wide each is.
fn columns_in(room: f32) -> (usize, f32) {
    let fits = ((room + CARD_GAP) / (COLUMN_LEAST + CARD_GAP)).floor() as usize;
    let count = fits.clamp(1, MOST_COLUMNS);
    let width = (room - (count - 1) as f32 * CARD_GAP) / count as f32;
    let most = if count == 1 {
        ONLY_COLUMN_MOST
    } else {
        COLUMN_MOST
    };
    (count, width.min(most))
}

/// The groups of each of `count` columns, by their places in `groups`: the
/// way that leaves the tallest column shortest, with the first groups at the
/// top. And how tall that column is.
fn in_columns(groups: &[KeyGroup], count: usize) -> (Vec<Vec<usize>>, f32) {
    let ways = count.pow(groups.len() as u32);
    let mut best = (vec![Vec::new(); count], f32::INFINITY);
    // A few groups in three columns at most: every way is tried.
    for way in 0..ways {
        let mut columns = vec![Vec::new(); count];
        // The way's number in base `count`: a digit for each group's column,
        // the first group's the highest, so earlier ways fill from the start.
        let mut rest = way;
        for group in (0..groups.len()).rev() {
            columns[rest % count].insert(0, group);
            rest /= count;
        }
        let height = |column: &Vec<usize>| {
            let gaps = column.len().saturating_sub(1) as f32 * CARD_GAP;
            let cards = column.iter().map(|&n| card_height(groups[n].rows.len()));
            cards.sum::<f32>() + gaps
        };
        let tallest = columns.iter().map(height).fold(0.0, f32::max);
        if tallest < best.1 {
            best = (columns, tallest);
        }
    }
    best
}

/// The sheet of the keys in `groups` over the window, or the popup when
/// `in_popup`; what was clicked in it.
fn sheet(ctx: &egui::Context, groups: Vec<KeyGroup>, in_popup: bool) -> Option<Asked> {
    use super::whats_new::{handle_room, room_for_content, sheet_with, SheetShape};
    // New when the last frame didn't draw it.
    let seen_id = egui::Id::unique(("keys-sheet-seen", in_popup));
    let pass = ctx.cumulative_pass_nr();
    let seen = ctx.data(|d| d.get_temp::<u64>(seen_id));
    ctx.data_mut(|d| d.insert_temp(seen_id, pass));
    let opened = seen.is_none_or(|seen| seen + 1 < pass);

    let mut shape = SheetShape {
        // The cross, Esc and F1 close it.
        has_close_button: false,
        ..Default::default()
    };
    if in_popup {
        shape.window_room = POPUP_ROOM;
    }
    let handle = handle_room(ctx);
    let (count, width) = columns_in(room_for_content(ctx, shape.window_room) - handle);
    shape.width = count as f32 * (width + CARD_GAP) - CARD_GAP + handle;
    // As tall as every key needs, also while a search leaves a few.
    shape.list_height = in_columns(&groups, count).1 + SHADOW_ROOM;

    let title = t!("keys-sheet-title");
    let close = t!("keys-sheet-close");
    let mut asked = None;
    // The bar gives the words before the cards are drawn.
    let words = std::cell::RefCell::new(Vec::new());
    let bar = |ui: &mut Ui| {
        ui.add_space(space::SMALL);
        let label = t!("keys-sheet-change");
        let job = pill_job(&label, size::SMALL, ui.visuals().text_color(), None);
        let change = icons::pill(ui, Icon::Settings, job, accent(), false);
        if tip(change, &t!("keys-sheet-change-tip")).clicked() {
            asked = Some(Asked::Change);
        }
        ui.add_space(space::SMALL);
        let width = if in_popup {
            POPUP_SEARCH_WIDTH
        } else {
            SEARCH_WIDTH
        };
        let width = width.min(ui.available_width()).max(SEARCH_LEAST);
        let hint = t!("keys-sheet-search");
        let (field, typed) = menu_search_words(ui, search_id(), opened, &hint, width);
        // After an Esc that emptied it, typing goes on there.
        if ui.memory(|m| m.focused()).is_none() {
            field.request_focus();
        }
        *words.borrow_mut() = typed;
    };
    let response = sheet_with(
        ctx,
        "keys-sheet",
        &title,
        (close.as_str(), "F1"),
        shape,
        i18n::rtl(),
        bar,
        |ui| {
            // Every gap is set here.
            ui.spacing_mut().item_spacing.y = 0.0;
            let found = with_words(groups, &words.borrow());
            if found.is_empty() {
                nothing_matches(ui, ui.available_width(), &t!("keys-sheet-nothing"));
            } else {
                key_cards(ui, &found, (count, width));
            }
        },
    );
    let (_, clicked) = response.inner;
    if clicked || response.should_close() {
        asked = Some(Asked::Close);
    }
    asked
}

/// The room under the cards, for the shadow of the lowest.
const SHADOW_ROOM: f32 = space::SMALL;

/// `groups` as cards in `count` columns, each `width` wide.
fn key_cards(ui: &mut Ui, groups: &[KeyGroup], (count, width): (usize, f32)) {
    let room = ui.available_rect_before_wrap();
    let mut used = Rect::from_min_size(room.min, Vec2::new(room.width(), 0.0));
    for (place, in_column) in in_columns(groups, count).0.into_iter().enumerate() {
        let left = room.left() + place as f32 * (width + CARD_GAP);
        let column =
            Rect::from_min_size(Pos2::new(left, room.top()), Vec2::new(width, room.height()));
        let mut column = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(flip(room, column))
                .layout(Layout::top_down(Align::Min)),
        );
        for (n, group) in in_column.into_iter().enumerate() {
            if n > 0 {
                column.add_space(CARD_GAP);
            }
            key_card(&mut column, &groups[group]);
        }
        used = used.union(column.min_rect());
    }
    used.max.y += SHADOW_ROOM;
    ui.advance_cursor_after_rect(used);
}

/// One group's card: its symbol and title, then a row for each key, with a
/// thin line between two rows.
fn key_card(ui: &mut Ui, group: &KeyGroup) {
    let v = ui.visuals().clone();
    theme::card_frame(&v, false)
        .inner_margin(Margin::same(CARD_PAD as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            row_of(ui, TITLE_ROW, |ui| {
                let side = Vec2::splat(GROUP_TILE);
                let (tile, _) = ui.allocate_exact_size(side, Sense::hover());
                let round = CornerRadius::same(radius::MEDIUM);
                ui.painter()
                    .rect_filled(tile, round, chip_fill(group.color, v.dark_mode));
                let symbol = Rect::from_center_size(tile.center(), Vec2::splat(GROUP_SYMBOL));
                let shade = text_shade(group.color, v.dark_mode);
                icons::paint(ui.painter(), symbol, group.icon, shade);
                title_lbl(ui, &group.title, size::CONTROL, v.strong_text_color());
            });
            ui.add_space(TITLE_GAP);
            for (n, (what, keys)) in group.rows.iter().enumerate() {
                if n > 0 {
                    let line = ui.available_rect_before_wrap();
                    let faint = line_color(v.dark_mode).gamma_multiply(BETWEEN_ROWS);
                    let edge = Stroke::new(1.0, faint);
                    ui.painter().hline(line.x_range(), line.top(), edge);
                }
                key_row(ui, what, keys);
            }
        });
}

/// How strong the line between two rows is.
const BETWEEN_ROWS: f32 = 0.6;

/// One key: what it does at the reading start, on as many lines as it
/// needs, and its keys at the row's far end, so in a card they end at one
/// place. The words' first line stands on the line the keys' names stand
/// on.
fn key_row(ui: &mut Ui, what: &str, keys: &str) {
    let room = ui.available_rect_before_wrap();
    let width = room.width();
    let visuals = ui.visuals();
    let color = visuals.text_color();
    let cap_colors = (visuals.strong_text_color(), visuals.weak_text_color());
    let dark = visuals.dark_mode;
    let caps = shortcut::Caps::new(ui, keys, shortcut::KEYCAPS, cap_colors);
    let above = (KEY_ROW - shortcut::KEYCAP_HEIGHT) / 2.0;
    let text_width = (width - caps.width() - space::MEDIUM).max(0.0);
    let font = FontId::proportional(size::CONTROL);
    let first_line = line_galley(ui, what, font.clone(), color);
    let text_drop = above + (caps.baseline() - shortcut::baseline(&first_line)).max(0.0);
    // Laid out from the left, then mirrored in Arabic.
    let text_place = Rect::from_min_size(
        room.min + Vec2::new(0.0, text_drop),
        Vec2::new(text_width, room.height().max(0.0)),
    );
    let start = if i18n::rtl() { Align::Max } else { Align::Min };
    let mut words = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(flip(room, text_place))
            .layout(Layout::top_down(start)),
    );
    words.set_width(text_width);
    if bidi::has_rtl(what) {
        bidi::paragraph(&mut words, what, font, color);
    } else {
        let text = RichText::new(what).font(font).color(color);
        words.add(egui::Label::new(text).wrap());
    }
    let text_height = words.min_rect().height();
    let keys_place = Rect::from_min_size(
        Pos2::new(room.right() - caps.width(), room.top() + above),
        Vec2::new(caps.width(), shortcut::KEYCAP_HEIGHT),
    );
    caps.paint(ui.painter(), flip(room, keys_place).min, dark);
    let height = (text_drop + text_height + above).max(KEY_ROW);
    ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Draws one place that shows keys.
    type Draw<'a> = &'a dyn Fn(&mut Ui);

    /// What one frame of `draw` paints in a window 600 points wide, with
    /// the app's fonts.
    fn drawn(draw: Draw) -> Vec<egui::epaint::ClippedShape> {
        let ctx = egui::Context::default();
        add_fonts(&ctx);
        style(&ctx, crate::config::DarkPanels::Lighter);
        // The fonts apply from the next frame.
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .textures_delta
            .clear();
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 400.0))),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| draw(ui));
        output.textures_delta.clear();
        output.shapes
    }

    /// Ctrl+1 to 9 reads in order in every place that shows it: the
    /// popup's hints, this sheet and Settings, Shortcuts.
    fn check_quick_paste_everywhere() {
        let keys = t!("quick-paste-keys");
        let hints = [(keys.clone(), t!("popup-key-quick"))];
        let what = t!("settings-shortcut-quick-paste");
        let places: [(&str, Draw); 3] = [
            ("popup", &|ui| {
                super::super::popup::paint_key_hints(ui, &hints)
            }),
            ("sheet", &|ui| key_row(ui, &what, &keys)),
            ("settings", &|ui| shortcut::fixed(ui, &keys)),
        ];
        for (place, draw) in places {
            if let Err(problem) = shortcut::quick_paste_order(&drawn(draw)) {
                panic!("{place}: {problem}");
            }
        }
    }

    /// In the widest sheet every key shows at once, each on one line, and
    /// the groups fill three columns about as tall as each other, the first
    /// ones at the top.
    fn check_three_columns_show_every_key() {
        let config = Config {
            win_v: true,
            ..Default::default()
        };
        let groups = key_groups(&config, false);
        let (columns, tallest) = in_columns(&groups, MOST_COLUMNS);
        assert_eq!(columns, [vec![0, 4], vec![1, 3], vec![2]]);
        // A window 1280 points wide and 800 tall holds them all.
        assert!(tallest <= 500.0, "{tallest}");
        assert_eq!(columns_in(1121.0).0, MOST_COLUMNS);
        let ctx = crate::test_ui::window();
        crate::test_ui::frame(&ctx, egui::RawInput::default(), |ui| {
            let width = COLUMN_MOST - 2.0 * CARD_PAD;
            let place = Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 4000.0));
            let mut column = ui.new_child(egui::UiBuilder::new().max_rect(place));
            column.spacing_mut().item_spacing.y = 0.0;
            for (what, keys) in groups.iter().flat_map(|group| &group.rows) {
                let top = column.cursor().top();
                key_row(&mut column, what, keys);
                let height = column.cursor().top() - top;
                assert!(height <= KEY_ROW + 2.0, "{what}: {height}");
            }
        });
    }

    crate::test_ui::arabic_test_pair!(
        three_columns_show_every_key,
        three_columns_show_every_key_right_to_left,
        three_columns_show_every_key_in_arabic,
        check_three_columns_show_every_key
    );

    #[test]
    fn the_search_finds_what_a_key_does_its_name_and_its_group() {
        let groups = || key_groups(&Config::default(), false);
        let found = |search: &str| -> Vec<String> {
            let found = with_words(groups(), &search_words(search));
            let rows = found.into_iter().flat_map(|group| group.rows);
            rows.map(|(what, _)| what).collect()
        };
        assert_eq!(found("undo"), ["Undo a delete"]);
        assert_eq!(found("f2"), ["Give it a name"]);
        assert_eq!(found("ctrl l"), ["Switch the view"]);
        // The next word is still being typed.
        assert_eq!(found("switch v"), ["Switch the view"]);
        assert_eq!(found("anywhere record"), ["Don't record the next copy"]);
        assert!(found("nothing like it").is_empty());
        let all: usize = groups().iter().map(|group| group.rows.len()).sum();
        assert_eq!(found("").len(), all);
    }

    #[test]
    fn a_narrow_sheet_has_fewer_columns() {
        assert_eq!(columns_in(250.0), (1, 250.0));
        assert_eq!(columns_in(560.0), (1, ONLY_COLUMN_MOST));
        assert_eq!(columns_in(678.0).0, 2);
        assert_eq!(columns_in(5000.0), (3, COLUMN_MOST));
    }

    /// The sheet in a window too short for all its rows, so that its list
    /// scrolls: nothing a row paints, its words or its key caps, comes
    /// within `space::SMALL` of the scroll handle, which floats at the
    /// list's edge in every language; Arabic words as laid out, their
    /// letters drawn at most a point further. A card's soft shadow may.
    fn check_sheet_clear_of_the_handle() {
        let ctx = egui::Context::default();
        add_fonts(&ctx);
        icons::register(&ctx);
        style(&ctx, crate::config::DarkPanels::Lighter);
        // The scroll bar in its place at once.
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        // The fonts apply from the next frame.
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .textures_delta
            .clear();
        let row = |what: String, keys: &str| (what, keys.to_string());
        let group = |title: String, rows: Vec<KeyRow>| KeyGroup {
            icon: Icon::Edit,
            color: symbols::BLUE,
            title,
            rows,
        };
        let first_title = t!("settings-shortcuts-local");
        let groups = || {
            vec![
                group(
                    first_title.clone(),
                    vec![
                        row(t!("settings-shortcut-move"), "Up+Down"),
                        row(t!("settings-shortcut-move-grid"), "Left+Right"),
                        row(t!("settings-shortcut-paste"), "Enter"),
                        row(t!("settings-shortcut-paste-plain"), "Shift+Enter"),
                        row(t!("settings-shortcut-copy-only"), "Ctrl+C"),
                        (t!("settings-shortcut-quick-paste"), t!("quick-paste-keys")),
                        row(t!("settings-shortcut-pin"), "Ctrl+P"),
                        row(t!("settings-shortcut-tag"), "Ctrl+T"),
                        row(t!("settings-shortcut-details"), "Alt+Enter"),
                        row(t!("settings-shortcut-delete"), "Shift+Delete"),
                        row(t!("settings-shortcut-view"), "Ctrl+L"),
                        row(t!("settings-shortcut-menu"), "Shift+F10"),
                        row(t!("settings-shortcut-escape"), "Escape"),
                        row(t!("settings-shortcut-keys"), "F1"),
                    ],
                ),
                group(
                    t!("settings-shortcuts-global"),
                    vec![
                        row(t!("settings-shortcut-popup"), "Ctrl+Shift+V"),
                        row(t!("settings-shortcut-window"), "Ctrl+Shift+H"),
                        row(t!("settings-shortcut-ignore"), "Ctrl+Shift+I"),
                    ],
                ),
            ]
        };
        let input = || egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 400.0))),
            ..Default::default()
        };
        // The bar shows from the frame after the one that finds the list
        // longer than its place.
        let mut shapes = Vec::new();
        for _ in 0..3 {
            let mut output = ctx.run_ui(input(), |ui| {
                sheet(ui.ctx(), groups(), false);
            });
            output.textures_delta.clear();
            shapes = output.shapes;
        }
        let rtl = i18n::rtl();
        // The list's own shapes are clipped to it, as its first group's
        // title is; the handle floats at its edge.
        let title = bidi::job(&first_title, semibold(size::CONTROL), Color32::GRAY).text;
        let list = shapes
            .iter()
            .find(|clipped| match &clipped.shape {
                egui::Shape::Text(text) => text.galley.text() == title,
                _ => false,
            })
            .map(|clipped| clipped.clip_rect)
            .unwrap_or_else(|| panic!("rtl {rtl}: the list"));
        let handles: Vec<Rect> = shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(shape)
                    if shape.fill.a() > 0
                        && shape.rect.width() < 6.0
                        && shape.rect.height() > 20.0 =>
                {
                    Some(shape.rect)
                }
                _ => None,
            })
            .collect();
        assert_eq!(handles.len(), 1, "rtl {rtl}: {handles:?}");
        let handle = handles[0];
        let room = handle.width() + space::SMALL;
        // Each part as laid out, a text as its line, and as drawn.
        let rows: Vec<(Rect, Rect)> = shapes
            .iter()
            .filter(|clipped| clipped.clip_rect == list)
            // A card is its shadow and its face.
            .flat_map(|clipped| match &clipped.shape {
                egui::Shape::Vec(parts) => parts.as_slice(),
                shape => std::slice::from_ref(shape),
            })
            .filter(|shape| match shape {
                egui::Shape::Rect(shape) => shape.blur_width == 0.0,
                _ => true,
            })
            .map(|shape| {
                let drawn = shape.visual_bounding_rect();
                match shape {
                    egui::Shape::Text(text) => {
                        (text.galley.rect.translate(text.pos.to_vec2()), drawn)
                    }
                    _ => (drawn, drawn),
                }
            })
            .filter(|(_, drawn)| drawn.is_positive())
            .collect();
        assert!(rows.len() > 20, "rtl {rtl}: {rows:?}");
        let end = handle.right() - room;
        for (laid_out, drawn) in rows {
            assert!(
                laid_out.right() <= end + 0.5,
                "rtl {rtl}: {laid_out:?}, the handle {handle:?}"
            );
            // An Arabic letter at its line's reading start can draw a
            // little past the line, here up to 0.62 points.
            assert!(
                drawn.right() <= end + 1.0,
                "rtl {rtl}: {drawn:?}, the handle {handle:?}"
            );
        }
    }

    /// How wide the rows are in `rows_drawn`.
    const ROWS_WIDTH: f32 = 510.0;

    /// The rows' texts and key caps as drawn at `scale` pixels per point:
    /// each text with where its first line stands, each cap's face, and
    /// the rows' place.
    fn rows_drawn(scale: f32, rows: &[(String, String)]) -> (Vec<(String, f32)>, Vec<Rect>, Rect) {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(scale);
        add_fonts(&ctx);
        style(&ctx, crate::config::DarkPanels::Lighter);
        let place = std::cell::Cell::new(Rect::NOTHING);
        let draw = |ui: &mut Ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.set_max_width(ROWS_WIDTH);
            place.set(ui.available_rect_before_wrap());
            for (what, keys) in rows {
                key_row(ui, what, keys);
            }
        };
        // The fonts apply from the next frame.
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| draw(ui));
        output.textures_delta.clear();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| draw(ui));
        output.textures_delta.clear();
        let mut texts = Vec::new();
        let mut faces = Vec::new();
        for clipped in &output.shapes {
            match &clipped.shape {
                egui::Shape::Text(text) => {
                    let base = text.pos.y + shortcut::baseline(&text.galley);
                    texts.push((text.galley.text().to_string(), base));
                }
                // A cap's face and outline; its bottom edge is drawn lower.
                egui::Shape::Rect(shape) if shape.rect.height() > CAP_FACE_LEAST => {
                    faces.push(shape.rect);
                }
                _ => {}
            }
        }
        (texts, faces, place.get())
    }

    /// Smaller than a key cap, taller than anything else a row draws.
    const CAP_FACE_LEAST: f32 = 16.0;

    /// In the sheet each row's words stand on the line its keys' names
    /// stand on, a long one's first line too, and the keys end at the same
    /// place in every row, its far end.
    fn check_rows_line_up() {
        let long = "Paste the selected item as plain text, without its colors, \
                    fonts or pictures, into the program you were in"
            .to_string();
        let rows = [
            (t!("settings-shortcut-paste"), "Enter".to_string()),
            (
                t!("settings-shortcut-copy-only"),
                "Ctrl+Shift+C".to_string(),
            ),
            (long.clone(), "Home".to_string()),
            (t!("settings-shortcut-keys"), "F1".to_string()),
        ];
        let rtl = i18n::rtl();
        for scale in [1.0, 1.25] {
            let at = format!("rtl {rtl}, {scale} pixels per point");
            let (texts, faces, place) = rows_drawn(scale, &rows);
            let base = |text: &str| {
                texts
                    .iter()
                    .find(|(drawn, _)| drawn == text)
                    .map(|(_, base)| *base)
                    .unwrap_or_else(|| panic!("{text:?} in {texts:?}, {at}"))
            };
            // Half a pixel apart at most: egui places a label's text on a
            // whole pixel.
            let near = 0.5 / scale + 0.01;
            for (what, cap) in [
                (rows[0].0.as_str(), "Enter"),
                (rows[1].0.as_str(), "Ctrl"),
                (rows[3].0.as_str(), "F1"),
            ] {
                let (words, keys) = (
                    base(
                        &bidi::job(what, FontId::proportional(size::CONTROL), Color32::WHITE).text,
                    ),
                    base(cap),
                );
                assert!(
                    (words - keys).abs() <= near,
                    "{what:?} at {words}, {cap} at {keys}, {at}"
                );
            }
            let (words, keys) = (base(&long), base("Home"));
            assert!(
                (words - keys).abs() <= near,
                "the long row at {words}, its keys at {keys}, {at}"
            );
            // Each row's last cap's far edge, by the row's top.
            let mut ends: Vec<(f32, f32)> = Vec::new();
            for face in &faces {
                let edge = if rtl { face.left() } else { face.right() };
                match ends
                    .iter_mut()
                    .find(|(top, _)| (top - face.top()).abs() < space::SMALL)
                {
                    Some((_, end)) if rtl => *end = end.min(edge),
                    Some((_, end)) => *end = end.max(edge),
                    None => ends.push((face.top(), edge)),
                }
            }
            assert_eq!(ends.len(), rows.len(), "{ends:?}, {at}");
            let far_end = if rtl { place.left() } else { place.right() };
            for (_, end) in &ends {
                assert!((end - far_end).abs() < 1.0, "{ends:?} in {place:?}, {at}");
            }
        }
    }

    crate::test_ui::arabic_test_pair!(
        the_sheets_words_stand_on_the_line_of_their_keys,
        the_sheets_words_stand_on_the_line_of_their_keys_right_to_left,
        the_sheets_words_stand_on_the_line_of_their_keys_in_arabic,
        check_rows_line_up
    );

    crate::test_ui::arabic_test_pair!(
        the_sheets_rows_keep_clear_of_the_scroll_handle,
        the_sheets_rows_keep_clear_of_the_scroll_handle_right_to_left,
        the_sheets_rows_keep_clear_of_the_scroll_handle_in_arabic,
        check_sheet_clear_of_the_handle
    );

    crate::test_ui::arabic_test_pair!(
        the_quick_paste_keys_read_in_order_everywhere,
        the_quick_paste_keys_read_in_order_everywhere_right_to_left,
        the_quick_paste_keys_read_in_order_everywhere_in_arabic,
        check_quick_paste_everywhere
    );
}
