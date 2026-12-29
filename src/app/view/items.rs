//! How an item is described: titles, subtitles and highlighted search terms.

use super::*;
use crate::app::programs::Program;

pub(crate) fn looks_like_code(s: &str) -> bool {
    let sample: String = s.chars().take(2000).collect();
    let symbols = sample
        .chars()
        .filter(|c| "{}();=<>[]_/\\".contains(*c))
        .count();
    looks_like_sql(&sample)
        || looks_like_json(&sample)
        || (sample.lines().count() > 1 && symbols * 20 > sample.len().max(1))
}

/// JSON with names: it opens with a bracket, a name in quotes follows, and
/// a colon after it. Long names and values leave it few symbols.
fn looks_like_json(sample: &str) -> bool {
    let Some(inside) = sample.trim_start().strip_prefix(['{', '[']) else {
        return false;
    };
    let inside = inside.trim_start_matches(|c: char| c.is_whitespace() || "[{".contains(c));
    inside.starts_with('"') && (sample.contains("\":") || sample.contains("\" :"))
}

/// An SQL statement, often one line: a statement word in capitals first and
/// one of its clauses in capitals later, so a sentence that starts with
/// "Select" doesn't count.
fn looks_like_sql(sample: &str) -> bool {
    let text = sample.trim_start();
    let statements = [
        "SELECT ",
        "INSERT INTO ",
        "UPDATE ",
        "DELETE FROM ",
        "CREATE TABLE ",
        "WITH ",
    ];
    let clauses = [" FROM ", " WHERE ", " SET ", " VALUES", " JOIN ", " AS ("];
    statements.iter().any(|s| text.starts_with(s)) && clauses.iter().any(|c| text.contains(c))
}

/// A text item that looks like code.
pub(in crate::app) fn is_code(it: &Item) -> bool {
    it.kind == Kind::Text && looks_like_code(&it.text.chars().take(600).collect::<String>())
}

/// The icon for an item: code gets its own, other items their kind's.
pub(super) fn item_icon(it: &Item) -> Icon {
    if is_code(it) {
        Icon::Code
    } else {
        icons::kind(it.kind)
    }
}

/// The color for an item: code gets its own, other items their kind's.
pub(super) fn item_color(it: &Item) -> Color32 {
    if is_code(it) {
        CODE
    } else {
        kind_color(it.kind)
    }
}

// ----- time --------------------------------------------------------------------

// Stored times are UTC seconds; `i18n::local` shows each in the user's zone.

/// `text` with every occurrence of the query terms highlighted, cut to
/// `max_rows`. Hits are drawn in `hit`, the strong text colour, which reads on
/// the accent tint even where the rest of the line is gray.
pub(super) fn highlighted(
    text: &str,
    terms: &[String],
    font: FontId,
    color: Color32,
    // The found words' color and background.
    hit: (Color32, Color32),
    max_width: f32,
    max_rows: usize,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    let plain = TextFormat {
        font_id: font.clone(),
        color,
        ..Default::default()
    };
    let hl = TextFormat {
        font_id: font,
        color: hit.0,
        background: hit.1,
        ..Default::default()
    };
    let mut pos = 0;
    for (a, b) in crate::search::find_words(text, terms) {
        job.append(&text[pos..a], 0.0, plain.clone());
        job.append(&text[a..b], 0.0, hl.clone());
        pos = b;
    }
    job.append(&text[pos..], 0.0, plain);
    job.wrap = TextWrapping {
        max_width,
        max_rows,
        break_anywhere: max_rows == 1,
        overflow_character: Some('…'),
    };
    job
}

/// Domain of a URL, e.g. `huggingface.co`.
pub(in crate::app) fn domain(url: &str) -> &str {
    let rest = url.trim().split("://").nth(1).unwrap_or(url.trim());
    rest.split(['/', '?', '#'])
        .next()
        .unwrap_or(rest)
        .trim_start_matches("www.")
}

/// The colour a text is, when the whole text is one: `#rgb`, `#rrggbb`,
/// `#rrggbbaa`, `rgb()`, `rgba()`, `hsl()` or `hsla()`.
pub(in crate::app) fn color_in(text: &str) -> Option<Color32> {
    let text = text.trim();
    if text.len() > 40 || text.contains('\n') {
        return None;
    }
    if let Some(hex) = text.strip_prefix('#') {
        let digit = |i: usize| u8::from_str_radix(hex.get(i..i + 1)?, 16).ok();
        let pair = |i: usize| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok();
        return match hex.len() {
            3 => {
                let (r, g, b) = (digit(0)? * 17, digit(1)? * 17, digit(2)? * 17);
                Some(Color32::from_rgb(r, g, b)) // copied color
            }
            6 => Some(Color32::from_rgb(pair(0)?, pair(2)?, pair(4)?)), // copied color
            8 => {
                let (r, g, b, a) = (pair(0)?, pair(2)?, pair(4)?, pair(6)?);
                Some(Color32::from_rgba_unmultiplied(r, g, b, a)) // copied color
            }
            _ => None,
        };
    }
    let lower = text.to_ascii_lowercase();
    let (name, rest) = lower.split_once('(')?;
    let inside = rest.strip_suffix(')')?;
    let parts: Vec<&str> = inside
        .split([',', ' ', '/'])
        .filter(|part| !part.is_empty())
        .collect();
    if parts.len() < 3 {
        return None;
    }
    let number = |part: &str| part.trim_end_matches('%').parse::<f32>().ok();
    let (a, b, c) = (number(parts[0])?, number(parts[1])?, number(parts[2])?);
    match name.trim() {
        "rgb" | "rgba" if [a, b, c].iter().all(|v| (0.0..=255.0).contains(v)) => {
            Some(Color32::from_rgb(a as u8, b as u8, c as u8)) // copied color
        }
        "hsl" | "hsla" if (0.0..=100.0).contains(&b) && (0.0..=100.0).contains(&c) => {
            let (r, g, bl) = hsl_to_rgb(a, b / 100.0, c / 100.0);
            Some(Color32::from_rgb(r, g, bl)) // copied color
        }
        _ => None,
    }
}

fn hsl_to_rgb(hue: f32, saturation: f32, lightness: f32) -> (u8, u8, u8) {
    let chroma = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
    let sector = hue.rem_euclid(360.0) / 60.0;
    let x = chroma * (1.0 - (sector % 2.0 - 1.0).abs());
    let (r, g, b) = match sector as u32 {
        0 => (chroma, x, 0.0),
        1 => (x, chroma, 0.0),
        2 => (0.0, chroma, x),
        3 => (0.0, x, chroma),
        4 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };
    let m = lightness - chroma / 2.0;
    let channel = |v: f32| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    (channel(r), channel(g), channel(b))
}

/// The colour written the other usual way: a hex colour as `rgb()`, any
/// other as hex.
pub(super) fn color_other_way(text: &str, color: Color32) -> String {
    if text.trim().starts_with('#') {
        format!("rgb({}, {}, {})", color.r(), color.g(), color.b())
    } else {
        format!("#{:02X}{:02X}{:02X}", color.r(), color.g(), color.b())
    }
}

/// The path, when the whole text is one path to a file or folder: on
/// Windows `C:\...` or `\\server\share\...`, elsewhere `/...` too.
/// The file an item was added from, or the file or folder its text names.
pub(super) fn place_of(it: &Item) -> Option<&std::path::Path> {
    it.source
        .as_deref()
        .or_else(|| (it.kind == Kind::Text).then(|| path_in(&it.text)).flatten())
}

pub(in crate::app) fn path_in(text: &str) -> Option<&std::path::Path> {
    let text = text.trim().trim_matches('"');
    if text.len() < 3 || text.contains(['\n', '<', '>', '|', '*', '?']) {
        return None;
    }
    let bytes = text.as_bytes();
    let drive =
        bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && matches!(bytes[2], b'\\' | b'/');
    let share = text.starts_with("\\\\") && text[2..].contains('\\');
    let unix = !cfg!(windows) && text.starts_with('/') && text[1..].contains('/');
    (drive || share || unix).then(|| std::path::Path::new(text))
}

/// An item's tags and the most useful detail for its kind, as one line of
/// text: a picture's row on one line shows it after the title, having no
/// second line for its size.
pub(super) fn subtitle(it: &Item) -> String {
    let detail = subtitle_detail(it);
    if it.tags.is_empty() {
        return detail;
    }
    let tags = it
        .tags
        .iter()
        .map(|t| format!("#{t}"))
        .collect::<Vec<_>>()
        .join(" ");
    if detail.is_empty() {
        tags
    } else {
        // Each in its own direction, so a Latin tag keeps its "#" before
        // Arabic text.
        format!("{}  ·  {}", bidi::isolate(&tags), bidi::isolate(&detail))
    }
}

pub(super) fn subtitle_detail(it: &Item) -> String {
    if let Some(content) = content_under_name(it) {
        return content;
    }
    match it.kind {
        Kind::Link => domain(&it.text).to_string(),
        Kind::Text => {
            if let Some(color) = color_in(&it.text) {
                let value = bidi::isolate(&color_other_way(&it.text, color));
                return t!("item-color", value = value);
            }
            if path_in(&it.text).is_some() || it.source.is_some() {
                return row_fact(it).unwrap_or_default();
            }
            let mut lines = it.text.lines().map(str::trim).filter(|l| !l.is_empty());
            lines.next();
            lines
                .next()
                .map(|l| l.chars().take(140).collect())
                .unwrap_or_default()
        }
        Kind::Image | Kind::Files => row_fact(it).unwrap_or_default(),
    }
}

/// The second non-empty trimmed line of `text`, capped to 140 chars, for
/// richer 2-line preview rows in the quick popup. None after a first line
/// without a letter or a digit, such as JSON's bracket: the title already
/// goes on with the next lines there (`Item::content_title`).
pub(super) fn second_non_empty_line(text: &str) -> Option<String> {
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    if !lines.next()?.chars().any(char::is_alphanumeric) {
        return None;
    }
    lines.next().map(|l| l.chars().take(140).collect())
}

/// A match-centered snippet ("Key Word In Context") around the first hit of
/// `terms` in `text`, with leading/trailing `…` and its 1-based line number.
pub(super) fn kwic_snippet(
    text: &str,
    terms: &[String],
    radius_chars: usize,
) -> Option<(String, usize)> {
    let hits = crate::search::find_words(text, terms);
    let &(start, end) = hits.first()?;
    let line_no = text[..start].bytes().filter(|&b| b == b'\n').count() + 1;
    let raw_line_start = text[..start].rfind('\n').map_or(0, |i| i + 1);
    let raw_line_end = text[end..].find('\n').map_or(text.len(), |i| end + i);
    let raw_line = &text[raw_line_start..raw_line_end];
    let trimmed_start_offset = raw_line.len() - raw_line.trim_start().len();
    let line = raw_line.trim();
    if line.is_empty() {
        return None;
    }
    let line_byte_start = raw_line_start + trimmed_start_offset;
    let match_rel_start = start.saturating_sub(line_byte_start).min(line.len());
    let match_rel_end = end.saturating_sub(line_byte_start).min(line.len());

    let char_starts: Vec<usize> = line.char_indices().map(|(i, _)| i).collect();
    let char_count = char_starts.len();
    let byte_to_char = |b: usize| {
        char_starts
            .binary_search(&b)
            .unwrap_or_else(|ins| ins.min(char_count))
    };
    let m_start_c = byte_to_char(match_rel_start);
    let m_end_c = byte_to_char(match_rel_end)
        .max(m_start_c + 1)
        .min(char_count);

    let win_start_c = m_start_c.saturating_sub(radius_chars);
    let win_end_c = (m_end_c + radius_chars * 2).min(char_count);

    let byte_at = |c: usize| {
        if c >= char_count {
            line.len()
        } else {
            char_starts[c]
        }
    };
    let mut s = byte_at(win_start_c);
    let mut e = byte_at(win_end_c);
    if win_start_c > 0 {
        if let Some(space) = line[s..match_rel_start].find(' ') {
            if s + space < match_rel_start {
                s += space + 1;
            }
        }
    }
    if win_end_c < char_count {
        if let Some(space) = line[match_rel_end..e].rfind(' ') {
            if match_rel_end + space >= match_rel_end {
                e = match_rel_end + space;
            }
        }
    }
    let core = line[s..e].trim();
    if core.is_empty() {
        return None;
    }
    let prefix = if win_start_c > 0 || line_no > 1 {
        "…"
    } else {
        ""
    };
    let suffix = if win_end_c < char_count { "…" } else { "" };
    Some((format!("{prefix}{core}{suffix}"), line_no))
}

/// What a named item holds, for the line under its name. None for an item
/// without a name, and where the usual fact says more: a picture's size,
/// how many files there are.
pub(super) fn content_under_name(it: &Item) -> Option<String> {
    it.name.as_ref()?;
    let several_files = it.kind == Kind::Files && it.text.lines().count() > 1;
    if it.kind == Kind::Image || several_files {
        return None;
    }
    Some(content_title(it)).filter(|title| !title.is_empty())
}

/// The one fact a list row's second line gives after the program: what a
/// named item holds, a picture's size, a color written the other usual way,
/// the folder of a file or a path, how many files, or the file a text came
/// from. None for a link, whose title is its address, and for plain text.
pub(super) fn row_fact(it: &Item) -> Option<String> {
    if let Some(content) = content_under_name(it) {
        return Some(content);
    }
    let folder = |path: &std::path::Path| {
        path.parent()
            .map(|p| p.display().to_string())
            .filter(|p| !p.is_empty())
    };
    match it.kind {
        Kind::Link => None,
        // The title is the read text, the file name or "Image": the size
        // is what the second line adds, without repeating the text.
        Kind::Image => Some(format!("{} × {}", it.width, it.height)),
        Kind::Files => match it.text.lines().count() {
            1 => folder(std::path::Path::new(it.text.trim())),
            n => Some(t!("item-files-count", count = n)),
        },
        Kind::Text => {
            if let Some(color) = color_in(&it.text) {
                return Some(color_other_way(&it.text, color));
            }
            if let Some(path) = path_in(&it.text) {
                return folder(path);
            }
            let source = it.source.as_deref()?.file_name()?;
            Some(source.to_string_lossy().into_owned())
        }
    }
}

/// What a screen reader says for an item's row or card: its kind, title,
/// the program it came from, details, whether it is pinned, and when it
/// was copied.
pub(super) fn item_name(it: &Item, program: Option<&Program>) -> String {
    let title = row_title(it);
    // An image with no read text and no file name has the plain title
    // "Image", which its kind already says.
    let first = if it.kind == Kind::Image && title == t!("item-image") {
        it.kind.label()
    } else {
        format!("{}: {}", it.kind.label(), title)
    };
    let mut parts = vec![first];
    if let Some(app) = &it.app {
        parts.push(crate::app::programs::shown_name(app, program));
    }
    let detail = subtitle_detail(it);
    if !detail.trim().is_empty() {
        parts.push(detail);
    }
    if it.pinned {
        parts.push(t!("details-pinned"));
    }
    parts.push(ago(it.created));
    parts.join(", ")
}

/// An item's title in a row: the name the user gave it, or its content's.
pub(in crate::app) fn row_title(it: &Item) -> String {
    match &it.name {
        Some(name) => name.clone(),
        None => content_title(it),
    }
}

/// An item's content as one line: a link without its https:// and www., a
/// file's name, or a text's first line.
pub(super) fn content_title(it: &Item) -> String {
    match it.kind {
        Kind::Link => {
            let t = it.text.trim();
            let shown = t.split("://").nth(1).unwrap_or(t);
            crate::net::readable_url(shown.trim_start_matches("www.")).into_owned()
        }
        Kind::Files => {
            let first = it.text.lines().next().unwrap_or("");
            std::path::Path::new(first)
                .file_name()
                .map(|f| f.to_string_lossy().into_owned())
                .unwrap_or_else(|| first.to_string())
        }
        Kind::Text => match path_in(&it.text) {
            Some(path) => path
                .file_name()
                .map(|f| f.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.display().to_string()),
            None => it.content_title(),
        },
        Kind::Image => it.content_title(),
    }
}

/// Attaches the shared ListBoxOption accessibility info for a list row or grid card.
pub(super) fn set_item_widget_info(
    resp: &egui::Response,
    it: &Item,
    program: Option<&Program>,
    by_meaning: bool,
    lit: bool,
) {
    resp.widget_info(|| {
        let mut name = item_name(it, program);
        if by_meaning {
            name = format!("{name}, {}", t!("item-by-meaning"));
        }
        egui::WidgetInfo::selected(egui::Role::ListBoxOption, true, lit, name)
    });
}

/// Paints the `turn` of item `id` over `rect`: which of the items selected
/// together it is, in the order they were selected in and are pasted in. It
/// covers what is there, in the accent with a white number, so the numbers
/// stand under each other and are read first. It grows in when the item
/// joins the selection.
pub(super) fn paint_turn(
    ui: &Ui,
    p: &egui::Painter,
    id: u64,
    rect: Rect,
    turn: Option<usize>,
    corner: CornerRadius,
) {
    let shown = ui.ctx().animate_bool_with_time(
        egui::Id::unique(("turn", id)),
        turn.is_some(),
        ui.style().animation_time,
    );
    let Some(turn) = turn else {
        return;
    };
    let place = rect.shrink(rect.height() * TURN_GROWS_BY * (1.0 - shown));
    p.rect_filled(place, corner, button_fill(accent()).gamma_multiply(shown));
    let white = Color32::WHITE.gamma_multiply(shown);
    // Three digits still fit, and one digit fills a small badge.
    let part = match turn {
        0..=9 if rect.height() < SMALL_TURN => 0.64,
        0..=99 => 0.5,
        _ => 0.36,
    };
    let font = semibold((rect.height() * part).round());
    let digits = line_galley(ui, &turn.to_string(), font, white);
    let at = Align2::CENTER_CENTER.anchor_size(place.center(), digits.size());
    p.galley(at.min, digits, white);
    let tip_id = egui::Id::unique(("turn-tip", id));
    tip(
        ui.interact(rect, tip_id, Sense::hover()),
        &t!("item-turn-tip"),
    );
}

/// A badge smaller than this gives a single digit more of its room.
const SMALL_TURN: f32 = 24.0;

/// How much smaller than its place a turn starts, on each side.
const TURN_GROWS_BY: f32 = 0.15;

/// Adds the hover tooltip region over a row/card's "By meaning" chip.
pub(super) fn paint_meaning_chip_tip(ui: &mut Ui, id: u64, chip: Option<Rect>) {
    if let Some(chip) = chip {
        let tip_id = egui::Id::unique(("meaning-chip", id));
        tip(
            ui.interact(chip, tip_id, Sense::hover()),
            &t!("item-by-meaning-tip"),
        );
    }
}

/// Processes click, Ctrl/Shift selection, double-click copy, and context-menu triggers
/// shared by list rows and grid cards. Returns `true` when a popup row was clicked.
#[allow(clippy::too_many_arguments)]
pub(super) fn handle_item_clicks(
    ui: &Ui,
    resp: &egui::Response,
    rect: Rect,
    id: u64,
    chosen: bool,
    in_popup: bool,
    skip_click: bool,
    menu_key: bool,
    menu_anchor_offset: Vec2,
    actions: &mut Vec<Command>,
    open_menu: &mut Option<(u64, Pos2, bool)>,
) -> bool {
    let mut picked = false;
    if resp.clicked() && !skip_click {
        let mods = ui.input(|i| i.modifiers);
        actions.push(match (in_popup, mods.command, mods.shift) {
            (false, true, _) => Command::ToggleMark(id),
            (false, _, true) => Command::MarkRange(id),
            _ => Command::Select(id),
        });
        picked = in_popup;
    }
    if resp.double_clicked() {
        actions.push(Command::Copy(id, Paste::Yes));
    }
    if resp.secondary_clicked() {
        let at = resp.interact_pointer_pos().unwrap_or(rect.center());
        *open_menu = Some((id, at, false));
    } else if menu_key && chosen {
        let anchor = rect.min + menu_anchor_offset;
        let at = flip(rect, Rect::from_min_size(anchor, Vec2::ZERO)).min;
        *open_menu = Some((id, at, true));
    }
    picked
}

/// Builds the Delete / Pin / Quick-Copy / Open hover button specs for a row or card.
pub(super) fn hover_item_buttons(
    it: &Item,
    keys: &crate::config::Keys,
    quick_way: &(Icon, String, Paste),
    can_open: bool,
) -> Vec<(Icon, String, Command)> {
    let pin = if it.pinned {
        (Icon::PinFilled, hint(&t!("item-unpin"), &keys.pin))
    } else {
        (Icon::Pin, hint(&t!("item-pin"), &keys.pin))
    };
    let mut buttons = vec![
        (
            quick_way.0,
            quick_way.1.clone(),
            Command::Copy(it.id, quick_way.2),
        ),
        (pin.0, pin.1, Command::Pin(it.id)),
    ];
    if can_open {
        buttons.push((Icon::Open, t!("item-open-details"), Command::Open(it.id)));
    }
    buttons.push((
        Icon::Delete,
        hint(&t!("item-delete"), &keys.delete),
        Command::Delete(it.id),
    ));
    buttons
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Origin;

    /// The parts of `text` that `highlighted` marks for `search`.
    fn marked(text: &str, search: &str) -> Vec<String> {
        let hit = (Color32::BLACK, Color32::YELLOW);
        let words = search_words(search);
        let font = FontId::proportional(14.0);
        let job = highlighted(text, &words, font, Color32::GRAY, hit, 500.0, 3);
        job.sections
            .iter()
            .filter(|s| s.format.background == hit.1)
            .map(|s| job.text[s.byte_range.start.0..s.byte_range.end.0].to_string())
            .collect()
    }

    /// Search words are highlighted where they are, in any case, and a
    /// part of a word only as far as it matches. A text whose lower case
    /// takes more bytes, as with İ, is highlighted too.
    #[test]
    fn search_words_are_highlighted_where_they_are() {
        assert_eq!(
            marked("Invoice for March", "march INVOICE"),
            ["Invoice", "March"]
        );
        assert_eq!(marked("Report.pdf", "port"), ["port"]);
        assert_eq!(marked("İstanbul trip", "TRIP"), ["trip"]);
        assert!(marked("Invoice", "").is_empty());
    }

    #[test]
    fn sql_reads_as_code_and_a_sentence_does_not() {
        assert!(looks_like_code(
            "SELECT name, total FROM orders WHERE total > 1000 ORDER BY total DESC;"
        ));
        assert!(looks_like_code("UPDATE users SET name = 'x' WHERE id = 1"));
        assert!(!looks_like_code("Select the items from the list"));
        assert!(!looks_like_code("SELECT YOUR SEAT"));
    }

    #[test]
    fn json_reads_as_code_and_bracketed_words_do_not() {
        // Long names and values: few symbols for its length.
        assert!(looks_like_code(
            "{\n  \"customer_name\": \"International Trading and Contracting\"\n}"
        ));
        assert!(looks_like_code(
            "[\n  {\n    \"description\" : \"Delivery to the main warehouse on Thursday, before noon if possible\"\n  }\n]"
        ));
        assert!(!looks_like_code("[Draft] Notes for the meeting: \"today\""));
        assert!(!looks_like_code("{name}, thank you for your order"));
        assert!(!looks_like_code("[\"To be or not to be\", he said]"));
    }

    /// The buttons over a row or a card: copying first, Delete last.
    #[test]
    fn delete_is_the_last_hover_button() {
        let it = Item::new(1, Kind::Text, Origin::Clipboard, "Lunch".into());
        let keys = crate::config::Config::default().keys;
        let quick_way = quick_copy_way(&keys, 0);
        for can_open in [false, true] {
            let icons: Vec<Icon> = hover_item_buttons(&it, &keys, &quick_way, can_open)
                .into_iter()
                .map(|(icon, ..)| icon)
                .collect();
            assert!(icons.first() == Some(&quick_way.0), "open {can_open}");
            assert!(icons.last() == Some(&Icon::Delete), "open {can_open}");
            assert_eq!(icons.contains(&Icon::Open), can_open);
        }
    }

    #[test]
    fn colours_are_read_in_the_usual_ways() {
        let blurple = Color32::from_rgb(88, 101, 242);
        assert_eq!(color_in("#5865F2"), Some(blurple));
        assert_eq!(color_in(" #fff "), Some(Color32::WHITE));
        assert_eq!(color_in("rgb(88, 101, 242)"), Some(blurple));
        assert_eq!(
            color_in("hsl(0, 100%, 50%)"),
            Some(Color32::from_rgb(255, 0, 0))
        );
        assert_eq!(color_in("#12345"), None);
        assert_eq!(color_in("rgb(300, 0, 0)"), None);
        assert_eq!(color_in("Meeting at #5"), None);
        assert_eq!(color_other_way("#5865F2", blurple), "rgb(88, 101, 242)");
        assert_eq!(color_other_way("rgb(88, 101, 242)", blurple), "#5865F2");
    }

    #[test]
    fn a_path_counts_only_when_it_is_the_whole_text() {
        assert!(path_in(r"C:\Users\Public\report.pdf").is_some());
        assert!(path_in(r#""C:\Program Files\App""#).is_some());
        assert!(path_in(r"\\server\share\notes.txt").is_some());
        assert!(path_in(r"see C:\file.txt").is_none());
        assert!(path_in("C:\\a\nC:\\b").is_none());
        assert!(path_in("https://example.com/a/b").is_none());
    }

    #[test]
    fn an_image_card_says_its_size_once() {
        let mut it = Item::new(1, Kind::Image, Origin::Clipboard, "".into());
        it.width = 420;
        it.height = 90;
        let size = format!("{} × {}", it.width, it.height);
        let name = item_name(&it, None);
        assert_eq!(name.matches("420").count(), 1, "{name}");
        it.ocr = Some("Frame test 007".into());
        let name = item_name(&it, None);
        assert!(
            name.contains("Frame test 007") && name.contains(&size),
            "{name}"
        );
        assert_eq!(name.matches("Frame test 007").count(), 1, "{name}");
    }

    /// A screen reader hears the program an item came from right after
    /// its title: its own name once it has been read, else its file name
    /// tidied.
    #[test]
    fn a_rows_name_says_its_program_after_its_title() {
        let mut it = Item::new(1, Kind::Text, Origin::Clipboard, "Lunch at noon".into());
        it.app = Some("Teams.exe".into());
        let name = item_name(&it, None);
        let (title, program) = (name.find("Lunch at noon"), name.find("Microsoft Teams"));
        assert!(title.is_some() && program > title, "{name}");
        let read = Program {
            name: "Teams (work or school)".into(),
            icon: None,
        };
        let name = item_name(&it, Some(&read));
        let (title, program) = (name.find("Lunch at noon"), name.find("Teams (work"));
        assert!(title.is_some() && program > title, "{name}");
        // Without a program, nothing in its place.
        it.app = None;
        assert!(!item_name(&it, None).contains("Teams"));
    }

    /// The fact a row's second line gives, kind by kind.
    #[test]
    fn a_row_gives_one_fact_for_its_kind() {
        let item = |kind: Kind, text: &str| Item::new(1, kind, Origin::Clipboard, text.into());
        let mut picture = item(Kind::Image, "");
        (picture.width, picture.height) = (480, 320);
        assert_eq!(row_fact(&picture).as_deref(), Some("480 × 320"));
        let color = item(Kind::Text, "#5865F2");
        assert_eq!(row_fact(&color).as_deref(), Some("rgb(88, 101, 242)"));
        // Paths with forward slashes, which every system takes apart.
        let one = item(Kind::Files, "C:/Reports/May.pdf");
        assert_eq!(row_fact(&one).as_deref(), Some("C:/Reports"));
        let several = item(Kind::Files, "C:/Reports/May.pdf\nC:/Reports/June.pdf");
        assert_eq!(row_fact(&several), Some(t!("item-files-count", count = 2)));
        let path = item(Kind::Text, "C:/Users/Public/report.pdf");
        assert_eq!(row_fact(&path).as_deref(), Some("C:/Users/Public"));
        let mut from_file = item(Kind::Text, "Total due on the 15th");
        from_file.source = Some("C:/Notes/invoice.txt".into());
        assert_eq!(row_fact(&from_file).as_deref(), Some("invoice.txt"));
        // A link's title is its address; plain text shows no line of its
        // own there.
        let link = item(Kind::Link, "https://rust-lang.org/learn");
        assert_eq!(row_fact(&link), None);
        assert_eq!(row_fact(&item(Kind::Text, "Lunch\nat noon")), None);
    }

    /// A named item shows its name, then what it holds; a picture and
    /// several files keep the fact that says more than their content does.
    #[test]
    fn a_name_takes_the_title_and_the_content_goes_under_it() {
        let named = |kind: Kind, text: &str| {
            let mut it = Item::new(1, kind, Origin::Clipboard, text.into());
            it.name = Some("Company IBAN".into());
            it
        };
        let text = named(Kind::Text, "SA44 2000 0001 2345\nAl Noor");
        assert_eq!(row_title(&text), "Company IBAN");
        assert_eq!(row_fact(&text).as_deref(), Some("SA44 2000 0001 2345"));
        let spoken = item_name(&text, None);
        assert!(
            spoken.contains("Company IBAN, SA44 2000 0001 2345"),
            "{spoken}"
        );
        let link = named(Kind::Link, "https://www.rust-lang.org/learn");
        assert_eq!(row_fact(&link).as_deref(), Some("rust-lang.org/learn"));
        let mut picture = named(Kind::Image, "");
        (picture.width, picture.height) = (480, 320);
        assert_eq!(row_fact(&picture).as_deref(), Some("480 × 320"));
        let files = named(Kind::Files, "C:/a.pdf\nC:/b.pdf");
        assert_eq!(row_fact(&files), Some(t!("item-files-count", count = 2)));
    }

    #[test]
    fn kwic_snippet_centers_around_deep_and_fuzzy_matches() {
        let mut lines: Vec<String> = (1..=45)
            .map(|i| format!("filler line number {i}"))
            .collect();
        lines[39] =
            "prefix alpha beta connection timeout error gamma delta suffix text here".into();
        let doc = lines.join("\n");
        let (snippet, line_no) = kwic_snippet(&doc, &["timeout".into()], 16).unwrap();
        assert_eq!(line_no, 40);
        assert!(snippet.starts_with('…'), "{snippet}");
        assert!(snippet.contains("timeout"), "{snippet}");

        let (fuzzy, f_line) =
            kwic_snippet("Pay the monthly receipt today", &["reciept".into()], 12).unwrap();
        assert_eq!(f_line, 1);
        assert!(fuzzy.contains("receipt"), "{fuzzy}");

        let (ar, ar_line) = kwic_snippet(
            "السطر الأول\nتفاصيل الفاتورة النهائية",
            &["الفاتوره".into()],
            12,
        )
        .unwrap();
        assert_eq!(ar_line, 2);
        assert!(ar.contains("الفاتورة"), "{ar}");

        assert_eq!(
            second_non_empty_line("fn main() {\n\n    let x = 42;\n}").as_deref(),
            Some("let x = 42;")
        );
        // The title of JSON already shows the line after its bracket.
        assert_eq!(second_non_empty_line("{\n  \"name\": \"orders\"\n}"), None);
    }
}
