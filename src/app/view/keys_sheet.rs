//! The sheet of every key: F1 opens it over the full window or the popup;
//! F1, Esc, its Close button or a click beside it closes it.

use super::*;

/// What a key does, then its keys.
type KeyRow = (String, String);

impl App {
    /// Every key that works in this window, by where it works, leaving out
    /// the ones turned off in Settings.
    fn key_groups(&self, in_popup: bool) -> Vec<(String, Vec<KeyRow>)> {
        let c = &self.cfg;
        let k = &c.keys;
        let mut list: Vec<KeyRow> = vec![(t!("settings-shortcut-move"), "Up+Down".into())];
        // The popup has neither the grid, nor tags, nor views.
        if !in_popup {
            list.push((t!("settings-shortcut-move-grid"), "Left+Right".into()));
        }
        list.extend([
            (t!("settings-shortcut-paste"), k.paste.clone()),
            (t!("settings-shortcut-paste-plain"), k.paste_plain.clone()),
            (t!("settings-shortcut-copy-only"), k.copy_only.clone()),
            (t!("settings-shortcut-quick-paste"), t!("quick-paste-keys")),
            (t!("settings-shortcut-pin"), k.pin.clone()),
        ]);
        if !in_popup {
            list.push((t!("settings-shortcut-tag"), k.tag.clone()));
            list.push((t!("settings-shortcut-details"), k.details.clone()));
        }
        list.push((t!("settings-shortcut-delete"), k.delete.clone()));
        list.push((t!("settings-shortcut-delete-plain"), "Delete".into()));
        list.push((t!("settings-shortcut-undo-delete"), "Ctrl+Z".into()));
        // The popup keeps one item selected at a time.
        if !in_popup {
            list.extend(select_rows());
            list.push((t!("settings-shortcut-view"), k.view.clone()));
        }
        list.push((t!("settings-shortcut-menu"), "Shift+F10".into()));
        // Full screen takes the full window, which the popup isn't.
        if !in_popup {
            list.push((t!("settings-shortcut-full-screen"), "F11".into()));
        }
        list.extend([
            (t!("settings-shortcut-escape"), "Escape".into()),
            (t!("settings-shortcut-keys"), "F1".into()),
        ]);
        let mut everywhere = vec![(t!("settings-shortcut-popup"), c.popup_hotkey.clone())];
        if cfg!(windows) && c.win_v {
            everywhere.push((t!("settings-shortcut-popup"), "Win+V".into()));
        }
        everywhere.extend([
            (t!("settings-shortcut-window"), c.window_hotkey.clone()),
            (t!("settings-shortcut-ignore"), c.ignore_next_hotkey.clone()),
        ]);
        [
            (t!("settings-shortcuts-local"), list),
            (t!("settings-shortcuts-global"), everywhere),
        ]
        .into_iter()
        .map(|(title, rows)| {
            let rows = rows.into_iter().filter(|(_, keys)| !keys.trim().is_empty());
            (title, rows.collect())
        })
        .collect()
    }

    /// Draws the sheet while it is open over this window.
    pub(super) fn keys_sheet(&mut self, ctx: &egui::Context, in_popup: bool) {
        if self.keys_sheet != Some(in_popup) {
            return;
        }
        if sheet(ctx, &self.key_groups(in_popup), in_popup) {
            self.keys_sheet = None;
        }
    }
}

/// The keys that select several items, for the sheet and Settings.
pub(crate) fn select_rows() -> [KeyRow; 4] {
    let click = t!("keys-click");
    [
        (
            t!("settings-shortcut-select-one-more"),
            format!("Ctrl+{click}"),
        ),
        (
            t!("settings-shortcut-select-in-a-row"),
            format!("Shift+{click}"),
        ),
        (
            t!("settings-shortcut-select-in-a-row"),
            "Shift+Up+Down".into(),
        ),
        (t!("settings-shortcut-select-all"), "Ctrl+A".into()),
    ]
}

/// The keys' column is as wide as the widest keys, and at most this share
/// of a row.
const KEYS_SHARE: f32 = 0.45;

/// The room the sheet keeps from the popup's edges: the popup is small, so
/// less than from the full window's.
const POPUP_ROOM: f32 = space::LARGE;

/// The sheet of the keys in `groups` over the window, or the popup when
/// `in_popup`; whether it was closed.
fn sheet(ctx: &egui::Context, groups: &[(String, Vec<KeyRow>)], in_popup: bool) -> bool {
    let title = t!("keys-sheet-title");
    let close = t!("keys-sheet-close");
    let window_room = if in_popup {
        POPUP_ROOM
    } else {
        super::whats_new::WINDOW_ROOM
    };
    let response = super::whats_new::sheet_with(
        ctx,
        "keys-sheet",
        &title,
        (&close, "F1"),
        window_room,
        i18n::rtl(),
        |ui| {
            // Every gap is set here.
            ui.spacing_mut().item_spacing.y = 0.0;
            let weak = ui.visuals().weak_text_color();
            let start = if i18n::rtl() { Align::Max } else { Align::Min };
            let all_keys = groups.iter().flat_map(|(_, rows)| rows.iter());
            let keys_column = keys_column_width(ui, all_keys.map(|(_, keys)| keys.as_str()));
            let shown = groups.iter().filter(|(_, rows)| !rows.is_empty());
            for (n, (title, rows)) in shown.enumerate() {
                if n > 0 {
                    ui.add_space(space::LARGE);
                }
                ui.with_layout(Layout::top_down(start), |ui| {
                    ui.label(section_title(title, weak));
                });
                for (what, keys) in rows {
                    ui.add_space(space::SMALL);
                    key_row(ui, what, keys, keys_column);
                }
            }
        },
    );
    let (_, clicked) = response.inner;
    clicked || response.should_close()
}

/// How wide the widest of `keys` is drawn as key caps: the keys' column,
/// so the words beside it have all the room the keys leave.
fn keys_column_width<'a>(ui: &Ui, keys: impl Iterator<Item = &'a str>) -> f32 {
    let colors = (Color32::WHITE, Color32::GRAY);
    keys.map(|keys| shortcut::Caps::new(ui, keys, shortcut::KEYCAPS, colors).width())
        .fold(0.0, f32::max)
}

/// One key: what it does at the reading start, on as many lines as it
/// needs, and its keys from the start of the keys' column, `keys_column`
/// wide, the same place in every row. The words' first line stands on the
/// line the keys' names stand on.
fn key_row(ui: &mut Ui, what: &str, keys: &str, keys_column: f32) {
    let room = ui.available_rect_before_wrap();
    let width = room.width();
    let keys_width = keys_column.min(width * KEYS_SHARE);
    let text_width = (width - keys_width - space::SMALL).max(0.0);
    let visuals = ui.visuals();
    let color = visuals.text_color();
    let cap_colors = (visuals.strong_text_color(), visuals.weak_text_color());
    let dark = visuals.dark_mode;
    let caps = shortcut::Caps::new(ui, keys, shortcut::KEYCAPS, cap_colors);
    let font = FontId::proportional(size::CONTROL);
    let first_line = line_galley(ui, what, font.clone(), color);
    let text_drop = (caps.baseline() - shortcut::baseline(&first_line)).max(0.0);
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
    let keys_start = room.left() + text_width + space::SMALL;
    let keys_place = Rect::from_min_size(
        Pos2::new(keys_start, room.top()),
        Vec2::new(caps.width(), shortcut::KEYCAP_HEIGHT),
    );
    caps.paint(ui.painter(), flip(room, keys_place).min, dark);
    let height = (text_drop + text_height).max(shortcut::KEYCAP_HEIGHT);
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
    /// popup's hints, this sheet, the empty details pane and Settings,
    /// Shortcuts.
    fn check_quick_paste_everywhere() {
        let keys = t!("quick-paste-keys");
        let hints = [(keys.clone(), t!("popup-key-quick"))];
        let what = t!("settings-shortcut-quick-paste");
        let pane_what = t!("details-key-quick");
        let places: [(&str, Draw); 4] = [
            ("popup", &|ui| {
                super::super::popup::paint_key_hints(ui, &hints)
            }),
            ("sheet", &|ui| {
                let column = keys_column_width(ui, std::iter::once(keys.as_str()));
                key_row(ui, &what, &keys, column)
            }),
            ("empty pane", &|ui| {
                super::super::details::key_hint_row(ui, &keys, &pane_what, Color32::GRAY)
            }),
            ("settings", &|ui| shortcut::fixed(ui, &keys)),
        ];
        for (place, draw) in places {
            if let Err(problem) = shortcut::quick_paste_order(&drawn(draw)) {
                panic!("{place}: {problem}");
            }
        }
    }

    /// The sheet in a window too short for all its rows, so that its list
    /// scrolls: nothing a row paints, its words or its key caps, comes
    /// within the scroll handle's width and 4 points of the list's edge,
    /// where the handle floats in every language; Arabic words as laid
    /// out, their letters drawn at most a point further.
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
        let groups = [
            (
                t!("settings-shortcuts-local"),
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
            (
                t!("settings-shortcuts-global"),
                vec![
                    row(t!("settings-shortcut-popup"), "Ctrl+Shift+V"),
                    row(t!("settings-shortcut-window"), "Ctrl+Shift+H"),
                    row(t!("settings-shortcut-ignore"), "Ctrl+Shift+I"),
                ],
            ),
        ];
        let input = || egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 400.0))),
            ..Default::default()
        };
        // The bar shows from the frame after the one that finds the list
        // longer than its place.
        let mut shapes = Vec::new();
        for _ in 0..3 {
            let mut output = ctx.run_ui(input(), |ui| {
                sheet(ui.ctx(), &groups, false);
            });
            output.textures_delta.clear();
            shapes = output.shapes;
        }
        let rtl = i18n::rtl();
        // The list's own shapes are clipped to it, as its first group's
        // title is; the handle floats at its edge.
        let title = bidi::job(&groups[0].0, semibold(size::SMALL), Color32::GRAY).text;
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
        let room = handle.width() + space::TINY;
        // Each part as laid out, a text as its line, and as drawn.
        let rows: Vec<(Rect, Rect)> = shapes
            .iter()
            .filter(|clipped| clipped.clip_rect == list)
            .map(|clipped| {
                let drawn = clipped.shape.visual_bounding_rect();
                match &clipped.shape {
                    egui::Shape::Text(text) => {
                        (text.galley.rect.translate(text.pos.to_vec2()), drawn)
                    }
                    _ => (drawn, drawn),
                }
            })
            .filter(|(_, drawn)| drawn.is_positive())
            .collect();
        assert!(rows.len() > 20, "rtl {rtl}: {rows:?}");
        // The list's reading start lines up with the sheet's title's.
        let sheet_title = bidi::job(
            &t!("keys-sheet-title"),
            semibold(size::LARGE),
            Color32::GRAY,
        )
        .text;
        let text_place = |wanted: &str| {
            shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) if text.galley.text() == wanted => {
                        Some(text.galley.rect.translate(text.pos.to_vec2()))
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("rtl {rtl}: {wanted:?}"))
        };
        let (heading, group) = (text_place(&sheet_title), text_place(&title));
        let start = |r: Rect| if rtl { r.right() } else { r.left() };
        assert!(
            (start(heading) - start(group)).abs() < 1.0,
            "rtl {rtl}: the title at {heading:?}, the list's first title at {group:?}"
        );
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
            let column = keys_column_width(ui, rows.iter().map(|(_, keys)| keys.as_str()));
            for (what, keys) in rows {
                ui.add_space(space::SMALL);
                key_row(ui, what, keys, column);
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
    /// stand on, a long one's first line too, and the keys start at the
    /// same place in every row, the reading start of the keys' column.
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
            // Each row's first cap's reading-start edge.
            let mut starts: Vec<(f32, f32)> = Vec::new();
            for face in &faces {
                let edge = if rtl { face.right() } else { face.left() };
                match starts
                    .iter_mut()
                    .find(|(top, _)| (top - face.top()).abs() < space::SMALL)
                {
                    Some((_, start)) if rtl => *start = start.max(edge),
                    Some((_, start)) => *start = start.min(edge),
                    None => starts.push((face.top(), edge)),
                }
            }
            assert_eq!(starts.len(), rows.len(), "{starts:?}, {at}");
            for (_, start) in &starts {
                assert!((start - starts[0].1).abs() < 0.01, "{starts:?}, {at}");
            }
            // The keys' column is as wide as the widest keys: they end at
            // the rows' far edge, so the words have the rest of the row.
            let far_end = if rtl {
                faces
                    .iter()
                    .map(|f| place.right() - f.left())
                    .fold(0.0, f32::max)
            } else {
                faces
                    .iter()
                    .map(|f| f.right() - place.left())
                    .fold(0.0, f32::max)
            };
            assert!(
                (far_end - place.width()).abs() < 1.0,
                "the keys end {far_end} from the start of rows {place:?}, {at}"
            );
        }
    }

    #[test]
    fn the_sheets_words_stand_on_the_line_of_their_keys() {
        check_rows_line_up();
    }

    #[test]
    fn the_sheets_words_stand_on_the_line_of_their_keys_right_to_left() {
        crate::i18n::passes_in_arabic(
            module_path!(),
            "the_sheets_words_stand_on_the_line_of_their_keys_in_arabic",
        );
    }

    #[test]
    #[ignore = "run in a process of its own by the_sheets_words_stand_on_the_line_of_their_keys_right_to_left"]
    fn the_sheets_words_stand_on_the_line_of_their_keys_in_arabic() {
        if crate::i18n::arabic_run() {
            check_rows_line_up();
        }
    }

    #[test]
    fn the_sheets_rows_keep_clear_of_the_scroll_handle() {
        check_sheet_clear_of_the_handle();
    }

    #[test]
    fn the_sheets_rows_keep_clear_of_the_scroll_handle_right_to_left() {
        crate::i18n::passes_in_arabic(
            module_path!(),
            "the_sheets_rows_keep_clear_of_the_scroll_handle_in_arabic",
        );
    }

    #[test]
    #[ignore = "run in a process of its own by the_sheets_rows_keep_clear_of_the_scroll_handle_right_to_left"]
    fn the_sheets_rows_keep_clear_of_the_scroll_handle_in_arabic() {
        if crate::i18n::arabic_run() {
            check_sheet_clear_of_the_handle();
        }
    }

    #[test]
    fn the_quick_paste_keys_read_in_order_everywhere() {
        check_quick_paste_everywhere();
    }

    #[test]
    fn the_quick_paste_keys_read_in_order_everywhere_right_to_left() {
        crate::i18n::passes_in_arabic(
            module_path!(),
            "the_quick_paste_keys_read_in_order_everywhere_in_arabic",
        );
    }

    #[test]
    #[ignore = "run in a process of its own by the_quick_paste_keys_read_in_order_everywhere_right_to_left"]
    fn the_quick_paste_keys_read_in_order_everywhere_in_arabic() {
        if crate::i18n::arabic_run() {
            check_quick_paste_everywhere();
        }
    }
}
