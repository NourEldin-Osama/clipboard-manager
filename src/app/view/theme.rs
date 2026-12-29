//! Colours, fonts and the egui style.

use super::*;

/// The accent colours; `accent_name` names them in the same order.
pub(crate) const ACCENTS: [Color32; 5] = [
    Color32::from_rgb(88, 101, 242),
    Color32::from_rgb(14, 140, 214),
    Color32::from_rgb(16, 160, 110),
    Color32::from_rgb(214, 128, 10),
    Color32::from_rgb(220, 60, 120),
];

pub(crate) fn accent_name(index: usize) -> String {
    match index {
        0 => t!("accent-indigo"),
        1 => t!("accent-sky"),
        2 => t!("accent-emerald"),
        3 => t!("accent-amber"),
        _ => t!("accent-rose"),
    }
}

pub(super) static ACCENT: AtomicUsize = AtomicUsize::new(0);

pub(crate) fn set_accent(i: usize) {
    ACCENT.store(i.min(ACCENTS.len() - 1), Ordering::Relaxed);
}

pub(crate) fn accent() -> Color32 {
    ACCENTS[ACCENT.load(Ordering::Relaxed)]
}

pub(crate) const GREEN: Color32 = Color32::from_rgb(34, 160, 90);

pub(crate) const AMBER: Color32 = Color32::from_rgb(214, 140, 20);

pub(crate) const RED: Color32 = Color32::from_rgb(214, 60, 60);

/// Corner sizes (D62): every rounded thing takes one of these.
pub(crate) mod radius {
    /// Small parts: key caps, badges, thin bars.
    pub(crate) const SMALL: u8 = 4;
    /// Buttons, rows, fields and their highlights.
    pub(crate) const MEDIUM: u8 = 8;
    /// Cards and panels.
    pub(crate) const LARGE: u8 = 12;
    /// Pills, chips and switches: fully round ends.
    pub(crate) const ROUND: u8 = 255;
}

/// Gaps between things (D62), in steps of 4 points.
pub(crate) mod space {
    pub(crate) const TINY: f32 = 4.0;
    pub(crate) const SMALL: f32 = 8.0;
    pub(crate) const MEDIUM: f32 = 12.0;
    pub(crate) const LARGE: f32 = 16.0;
    pub(crate) const HUGE: f32 = 24.0;
    /// Above the message of an empty list or details pane.
    pub(crate) const EMPTY_PAGE: f32 = 64.0;
}

/// Menus (D62): how tall a row is and the gap between rows, the icon at a
/// row's start (its size, and where its middle is from the row's start),
/// and where a row's text starts, after an icon or without one.
pub(crate) mod menus {
    use super::space;
    pub(crate) const ROW: f32 = 30.0;
    pub(crate) const ROW_GAP: f32 = 2.0;
    pub(crate) const ICON: f32 = 16.0;
    pub(crate) const ICON_MIDDLE: f32 = 18.0;
    pub(crate) const TEXT_AFTER_ICON: f32 = ICON_MIDDLE + ICON / 2.0 + space::SMALL;
    pub(crate) const TEXT_START: f32 = 10.0;
}

/// The room in a pill beside and above its text (D62): a control's pill,
/// as a filter, and a small one, as a chip or a tag. Pills have round ends.
pub(crate) mod pill_room {
    use eframe::egui::Vec2;
    pub(crate) const CONTROL: Vec2 = Vec2::new(10.0, 5.0);
    pub(crate) const SMALL: Vec2 = Vec2::new(8.0, 3.0);
}

/// Between an icon and its text in a pill, a chip or a button.
pub(crate) const ICON_GAP: f32 = 6.0;

/// Close buttons and their crosses: a sheet's or a dialog's beside its
/// title, and a small one inside a field.
pub(crate) const CLOSE_BUTTON: f32 = 36.0;
pub(crate) const CLOSE_CROSS: f32 = 18.0;
pub(crate) const SMALL_CLOSE_BUTTON: f32 = 26.0;
pub(crate) const SMALL_CLOSE_CROSS: f32 = 11.0;

/// A Back button and its arrow, the same in every place.
pub(crate) const BACK_BUTTON: f32 = 30.0;
pub(crate) const BACK_ARROW: f32 = 20.0;

/// The icon above the message of an empty list.
pub(crate) const EMPTY_ICON: f32 = 40.0;

/// egui's gaps between items, across and down, and the room inside its
/// buttons.
const ITEM_GAP: Vec2 = Vec2::new(space::SMALL, 6.0);
const BUTTON_PADDING: Vec2 = Vec2::new(10.0, 5.0);

/// Laid over a filled button: lighter under the pointer, darker while it
/// is pressed.
pub(crate) fn lit(pressed: bool) -> Color32 {
    if pressed {
        Color32::from_black_alpha(26)
    } else {
        Color32::from_white_alpha(28)
    }
}

/// Arrows and dividers drawn on a filled button.
pub(crate) fn on_button(alpha: u8) -> Color32 {
    Color32::from_white_alpha(alpha)
}

/// The keys named on a filled button: white as its word, since the fill is
/// only as dark as white text needs (`button_fill`); the smaller size keeps
/// them quieter than the word.
pub(crate) fn button_keys() -> Color32 {
    Color32::WHITE
}

/// A key cap's face and edge.
pub(crate) fn key_cap(dark: bool) -> (Color32, Color32) {
    if dark {
        (Color32::from_gray(48), Color32::from_gray(70))
    } else {
        (Color32::WHITE, Color32::from_gray(210))
    }
}

/// The search field's fill.
pub(crate) fn search_fill(dark: bool) -> Color32 {
    if dark {
        Color32::from_gray(22)
    } else {
        Color32::WHITE
    }
}

/// A card's shadow, deeper under the pointer.
fn card_shadow(dark: bool, hot: bool) -> Color32 {
    Color32::from_black_alpha(match (dark, hot) {
        (true, _) => 90,
        (false, true) => 34,
        (false, false) => 20,
    })
}

/// The surface of a card, in the grid and in Settings: the content's fill,
/// a soft shadow, deeper under the pointer, and the edge of the dark theme
/// (`card_edge`). The edge takes its room in the light theme too, unseen,
/// so what a card holds sits in the same place in both themes.
pub(crate) fn card_frame(v: &egui::Visuals, hot: bool) -> egui::Frame {
    let edge = card_edge(v).unwrap_or(Color32::TRANSPARENT);
    egui::Frame::new()
        .fill(v.extreme_bg_color)
        .stroke(Stroke::new(1.0, edge))
        .corner_radius(CornerRadius::same(radius::LARGE))
        .shadow(egui::Shadow {
            offset: [0, 2],
            blur: if hot { 14 } else { 8 },
            spread: 0,
            color: card_shadow(v.dark_mode, hot),
        })
}

/// The faint neutral tint behind a note in a settings card: a little darker
/// than the card in the light theme, a little lighter in the dark one.
pub(crate) fn note_fill(dark: bool) -> Color32 {
    if dark {
        Color32::from_white_alpha(12)
    } else {
        Color32::from_black_alpha(12)
    }
}

/// The faint amber tint behind a warning in a settings card, where its
/// icon takes the amber's text shade.
pub(crate) fn warning_fill(dark: bool) -> Color32 {
    AMBER.gamma_multiply(if dark { 0.14 } else { 0.10 })
}

/// The track behind a setting's choices, and the face of the chosen one
/// on it. Both stay where `text_shade` keeps colored text readable.
pub(crate) fn choice_track(dark: bool) -> (Color32, Color32) {
    if dark {
        (Color32::from_gray(40), Color32::from_gray(58))
    } else {
        (Color32::from_gray(236), Color32::WHITE)
    }
}

/// The outline of a switch while it is off, so its track stands out from
/// the card, and of an unchecked checkbox: the rows' gray, faded until it
/// is about 3 to 1 on a light card (#949494 on white), the least for a
/// control's edge. The dark theme's lighter gray stays above that.
pub(crate) fn switch_edge(v: &egui::Visuals) -> Color32 {
    v.weak_text_color().gamma_multiply(0.69)
}

/// The tint of a chosen chip, such as a filter: stronger in dark, where a
/// faint tint is lost on the dark panel.
pub(crate) fn chosen_pill(color: Color32, dark: bool) -> Color32 {
    color.gamma_multiply(if dark { 0.26 } else { 0.13 })
}

/// The tint behind a tag's chip, the By meaning chip and a kind's tile on a
/// list row: stronger in dark, where a faint tint is lost.
pub(crate) fn chip_fill(color: Color32, dark: bool) -> Color32 {
    color.gamma_multiply(if dark { 0.3 } else { 0.13 })
}

/// The faint tint behind a chip of a kind, state or status, and behind an
/// error: the same in both themes.
pub(crate) fn faint_tint(color: Color32) -> Color32 {
    color.gamma_multiply(0.14)
}

/// The tint of the selected row in the list.
pub(crate) fn selected_row(accent: Color32, dark: bool) -> Color32 {
    accent.gamma_multiply(if dark { 0.24 } else { 0.12 })
}

/// The fill of a chip on a row or card that is tinted, as the selected one
/// is: in light `ground`, the row's or card's own color, which reads as
/// raised; in dark the chip's `resting` tint over it, with `chip_edge`.
pub(crate) fn chip_on_tint(ground: Color32, resting: Color32, dark: bool) -> Color32 {
    if dark {
        ground.blend(resting)
    } else {
        ground
    }
}

/// The thin edge of a chip by its `text` color, when it is `edged`: on a
/// tinted row or card in dark, where the chip keeps its own fill.
pub(crate) fn chip_edge(text: Color32, edged: bool) -> Stroke {
    if edged {
        Stroke::new(1.0, text.gamma_multiply(0.6))
    } else {
        Stroke::NONE
    }
}

/// The tint of the chosen page in Settings and of the chosen server type:
/// the same in both themes.
pub(crate) fn chosen_page(accent: Color32) -> Color32 {
    accent.gamma_multiply(0.13)
}

/// The tint of a model's row while its settings are open under it.
pub(crate) fn open_row(accent: Color32, dark: bool) -> Color32 {
    accent.gamma_multiply(if dark { 0.14 } else { 0.07 })
}

/// The tint of a shortcut's field while it takes the keys pressed.
pub(crate) fn recording_field(accent: Color32) -> Color32 {
    accent.gamma_multiply(0.10)
}

/// The tint of the search mode's button while it stands out.
pub(crate) fn emphasised_button(accent: Color32) -> Color32 {
    accent.gamma_multiply(0.12)
}

/// The edge of a lit button and of a choice's chosen option.
pub(crate) fn chosen_edge(accent: Color32) -> Color32 {
    accent.gamma_multiply(0.55)
}

/// The tint of the chosen option in a list of options, such as a search
/// mode or a model.
pub(crate) fn chosen_option(accent: Color32, dark: bool) -> Color32 {
    accent.gamma_multiply(if dark { 0.16 } else { 0.10 })
}

/// Laid over the chosen option: faint under the pointer, stronger while it
/// is pressed.
pub(crate) fn chosen_option_lit(accent: Color32, pressed: bool) -> Color32 {
    accent.gamma_multiply(if pressed { 0.12 } else { 0.06 })
}

/// The face of a choice's chosen option, tinted with the accent so the
/// chosen one is the colored one: on the light face in the light theme, on
/// the darker track in dark, where the accent's light shade stays readable.
pub(crate) fn chosen_face(accent: Color32, dark: bool) -> Color32 {
    let (track, face) = choice_track(dark);
    if dark {
        track.blend(accent.gamma_multiply(0.22))
    } else {
        face.blend(accent.gamma_multiply(0.12))
    }
}

/// The background of the words a search found: a saturated amber that
/// reads at a glance, apart from the accent of the selection. Opaque, so it
/// looks the same on every tint it sits on, and the strong text color reads
/// on it at 7 to 1 or more: black on a bright amber, white on a deep one.
pub(crate) fn search_hit(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(122, 78, 0)
    } else {
        Color32::from_rgb(255, 200, 70)
    }
}

/// The status bar's fill while recording is paused: the window's gray with
/// a faint amber tint, opaque as a panel's fill must be.
pub(crate) fn paused_bar(panel: Color32, dark: bool) -> Color32 {
    panel.lerp_to_gamma(AMBER, if dark { 0.12 } else { 0.10 })
}

/// High-contrast text color (white or near-black) for text painted directly
/// on a user-copied color swatch banner.
pub(crate) fn on_swatch(bg: Color32) -> Color32 {
    let channel = |c: u8| {
        let s = f32::from(c) / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    let lum = 0.2126 * channel(bg.r()) + 0.7152 * channel(bg.g()) + 0.0722 * channel(bg.b());
    if lum > 0.179 {
        Color32::from_gray(20)
    } else {
        Color32::WHITE
    }
}

/// Subtle inset surface for syntax-highlighted code inside a grid card.
pub(crate) fn code_card_fill(dark: bool) -> Color32 {
    if dark {
        Color32::from_gray(22)
    } else {
        Color32::from_gray(244)
    }
}

/// The quiet field behind a picture in the details.
pub(crate) fn picture_field(dark: bool) -> Color32 {
    if dark {
        Color32::from_gray(22)
    } else {
        Color32::from_rgb(243, 244, 248)
    }
}

/// Soft accent-tinted pill fill for the active paste-target badge.
pub(crate) fn target_pill_fill(accent: Color32, dark: bool) -> Color32 {
    chosen_pill(accent, dark)
}

/// The tint of a selected grid card: lighter than a selected row's, so the
/// card's gray text stays readable on it.
pub(crate) fn selected_card(accent: Color32, dark: bool) -> Color32 {
    accent.gamma_multiply(if dark { 0.20 } else { 0.05 })
}

/// The line between a menu's groups: a step stronger than the other
/// lines, so it shows on the menu's face.
pub(crate) fn menu_line(dark: bool) -> Color32 {
    Color32::from_gray(if dark { 76 } else { 204 })
}

/// A card's gray in the dark theme with the default Lighter panels.
const LIGHTER_PANELS_CARD: u8 = 30;

/// The gray of the edge around a card of the default Lighter panels:
/// about 3.27 to 1 on it. Every dark card's edge is as strong.
const LIGHTER_PANELS_CARD_EDGE: u8 = 110;

/// The edge around a card in the dark theme, where its shadow doesn't
/// show: the dimmest gray with at least as much contrast with the card as
/// the default edge has with its own card, so the edge is as strong with
/// both Dark panels choices (gray 110 around Lighter's cards, 99 around
/// Darker's gray 10). None in the light theme.
fn card_edge(v: &egui::Visuals) -> Option<Color32> {
    v.dark_mode.then(|| {
        let strength = contrast(
            Color32::from_gray(LIGHTER_PANELS_CARD_EDGE),
            Color32::from_gray(LIGHTER_PANELS_CARD),
        );
        let card = v.extreme_bg_color;
        (card.r()..=u8::MAX)
            .map(Color32::from_gray)
            .find(|edge| contrast(*edge, card) >= strength)
            .unwrap_or(Color32::WHITE)
    })
}

/// How bright a picture in a card or a row is at rest in the dark theme:
/// about 80%, so a bright screenshot doesn't glare among the dark cards.
const RESTING_PICTURE: u8 = 204;

/// How long a picture in a card or a row takes to light up or dim again,
/// in seconds.
pub(crate) const PICTURE_FADE: f32 = 0.12;

/// How a picture is tinted. In the dark theme a picture in a card or a row
/// rests at about 80% of its brightness and shows in full while `lit` is
/// 1: while its card or row is under the pointer or selected, and always
/// where it is shown large, as in the details. In between while it fades.
/// The light theme shows every picture in full.
pub(crate) fn picture_tint(dark: bool, lit: f32) -> Color32 {
    if dark {
        Color32::from_gray(RESTING_PICTURE).lerp_to_gamma(Color32::WHITE, lit)
    } else {
        Color32::WHITE
    }
}

/// A button over a picture: a dark disc that shows on any picture, and on
/// the black around a picture full screen.
pub(crate) const PICTURE_BUTTON: Color32 = Color32::from_black_alpha(150);

/// Laid over a button over a picture under the pointer: lighter, a little
/// less while it is pressed.
pub(crate) fn picture_button_lit(pressed: bool) -> Color32 {
    Color32::from_white_alpha(if pressed { 24 } else { 40 })
}

/// Words on the black around a picture full screen.
pub(crate) const ON_BLACK_TEXT: Color32 = Color32::from_gray(210);

/// The strip of buttons at the foot of a card under the pointer.
pub(crate) fn card_footer(dark: bool) -> Color32 {
    if dark {
        Color32::from_gray(44)
    } else {
        Color32::from_gray(238)
    }
}

/// A menu's shadow: soft and all around, a little lower than the menu,
/// `alpha` dark at its core.
fn menu_shadow(alpha: u8) -> egui::Shadow {
    egui::Shadow {
        offset: [0, 6],
        blur: 18,
        spread: 0,
        color: Color32::from_black_alpha(alpha),
    }
}

/// The shadow under the day header that stays at the top.
pub(crate) fn header_shadow() -> Color32 {
    Color32::from_black_alpha(36)
}

/// The shade over the window while files are dragged over it.
pub(crate) fn drop_shade() -> Color32 {
    Color32::from_black_alpha(160)
}

/// A message's button: near black in the light theme, near white in the
/// dark one, as Sonner's. The fill, then the text.
pub(crate) fn message_button(dark: bool) -> (Color32, Color32) {
    if dark {
        (Color32::from_gray(235), Color32::from_gray(20))
    } else {
        (Color32::from_gray(28), Color32::WHITE)
    }
}

/// A thin progress line's track and fill: the accent on a faint tint of
/// it. A stronger tint looks like a full line in the dark theme.
pub(crate) fn progress_colors(dark: bool) -> (Color32, Color32) {
    let a = accent();
    (a.gamma_multiply(if dark { 0.15 } else { 0.18 }), a)
}

/// The soft line between groups of a menu. egui's own separator uses the
/// outline of things you can't click, which this theme leaves out.
pub(crate) fn line_color(dark_mode: bool) -> Color32 {
    Color32::from_gray(if dark_mode { 60 } else { 222 })
}

/// `color` moved toward black on a light `background`, or toward white on a
/// dark one, just enough for text to read on it: 4.5 to 1, the WCAG AA
/// minimum for normal text.
pub(crate) fn readable(color: Color32, background: Color32) -> Color32 {
    // Above about 0.18, black text has more contrast than white.
    let toward = if luminance(background) > 0.18 {
        Color32::BLACK
    } else {
        Color32::WHITE
    };
    (0..=50)
        .map(|step| color.lerp_to_gamma(toward, step as f32 / 50.0))
        .find(|c| contrast(*c, background) >= 4.5)
        .unwrap_or(toward)
}

/// `color` for text: darker in the light theme, lighter in the dark one.
/// Coloured text also sits on tinted chips, rows and buttons; these grays are
/// as hard to read on as the hardest of them (the tests check each place).
/// Fills, outlines and icons on their own keep the plain colour.
pub(crate) fn text_shade(color: Color32, dark_mode: bool) -> Color32 {
    readable(color, Color32::from_gray(if dark_mode { 62 } else { 220 }))
}

/// The color of a piece of code with `role` (D95), none for plain code,
/// which keeps the text's color. The app's indigo, sky, green, amber and
/// rose and a gray, the same whatever the accent: in the dark theme moved
/// toward white until they read at 4.6 to 1 on a card selected in any
/// accent (the hardest place, so at more than 6 to 1 on the code box), in
/// the light one toward black until they read at 4.8 to 1 on the code box.
pub(crate) fn code_color(role: crate::code_colors::Role, dark_mode: bool) -> Option<Color32> {
    use crate::code_colors::Role;
    let (r, g, b) = match (role, dark_mode) {
        (Role::Text, _) => return None,
        (Role::Keyword, true) => (142, 151, 247),
        (Role::Function, true) => (71, 168, 223),
        (Role::String, true) => (76, 178, 122),
        (Role::Number, true) => (216, 145, 29),
        (Role::Type, true) => (231, 125, 165),
        (Role::Comment, true) => (160, 160, 160),
        (Role::Keyword, false) => (83, 95, 227),
        (Role::Function, false) => (11, 115, 175),
        (Role::String, false) => (27, 125, 70),
        (Role::Number, false) => (150, 98, 14),
        (Role::Type, false) => (194, 53, 106),
        (Role::Comment, false) => (112, 112, 112),
    };
    Some(Color32::from_rgb(r, g, b))
}

/// A tag's text, in its color: the text shade, a step lighter in the dark
/// theme.
pub(crate) fn tag_shade(color: Color32, dark_mode: bool) -> Color32 {
    if dark_mode {
        readable(color, Color32::from_gray(80))
    } else {
        text_shade(color, false)
    }
}

/// A kind's symbol on a popup's row: the text shade of its `color`, 40%
/// darker in the light theme (red, green and blue each times 0.6), so the
/// thin symbols read at the popup's small size. The dark theme keeps the
/// text shade.
pub(crate) fn popup_symbol(color: Color32, dark_mode: bool) -> Color32 {
    let shade = text_shade(color, dark_mode);
    if dark_mode {
        return shade;
    }
    let darker = |value: u8| (f32::from(value) * 0.6).round() as u8;
    Color32::from_rgb(darker(shade.r()), darker(shade.g()), darker(shade.b()))
}

/// The pin of a pinned item on rows and cards: the `accent`, in its text
/// shade in the dark theme, where the plain accent is dim.
pub(crate) fn pin_color(accent: Color32, dark_mode: bool) -> Color32 {
    if dark_mode {
        text_shade(accent, true)
    } else {
        accent
    }
}

/// `color` as the fill behind white text, darkened just enough to read.
pub(crate) fn button_fill(color: Color32) -> Color32 {
    readable(color, Color32::WHITE)
}

/// WCAG relative luminance of an opaque colour.
fn luminance(c: Color32) -> f32 {
    let linear = |v: u8| {
        let v = f32::from(v) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(c.r()) + 0.7152 * linear(c.g()) + 0.0722 * linear(c.b())
}

/// WCAG contrast ratio: 4.5 or more is readable for normal text.
fn contrast(a: Color32, b: Color32) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// A see-through (premultiplied) colour painted over an opaque one.
fn over(top: Color32, under: Color32) -> Color32 {
    let rest = 1.0 - f32::from(top.a()) / 255.0;
    let mix = |t: u8, u: u8| (f32::from(t) + f32::from(u) * rest).round() as u8;
    Color32::from_rgb(
        mix(top.r(), under.r()),
        mix(top.g(), under.g()),
        mix(top.b(), under.b()),
    )
}

pub(crate) fn kind_color(k: Kind) -> Color32 {
    match k {
        Kind::Text => Color32::from_rgb(90, 120, 230),
        Kind::Link => Color32::from_rgb(20, 150, 170),
        Kind::Image => Color32::from_rgb(220, 110, 50),
        Kind::Files => Color32::from_rgb(140, 100, 210),
    }
}

/// The colour of a text that looks like code, so a snippet stands out among
/// the messages. In the filters it is still a text.
pub(crate) const CODE: Color32 = Color32::from_rgb(22, 150, 70);

/// The colours of the symbols in the menu beside Copy and in an item's
/// menu.
pub(super) mod symbols {
    use eframe::egui::Color32;
    pub(crate) const BLUE: Color32 = Color32::from_rgb(37, 99, 235);
    pub(crate) const TEAL: Color32 = Color32::from_rgb(13, 148, 136);
    pub(crate) const GREEN: Color32 = Color32::from_rgb(22, 150, 70);
    pub(crate) const AMBER: Color32 = Color32::from_rgb(214, 125, 0);
    pub(crate) const ORANGE: Color32 = Color32::from_rgb(234, 88, 12);
    pub(crate) const ROSE: Color32 = Color32::from_rgb(225, 29, 90);
    pub(crate) const VIOLET: Color32 = Color32::from_rgb(130, 70, 235);
}

/// The colour of an action's symbol, by what the action does.
pub(crate) fn action_color(action: super::MenuAction) -> Color32 {
    use super::{ClipTransform as T, FileAction as F, ImageAction as I, MenuAction as M};
    use symbols::*;
    match action {
        M::OpenLink => BLUE,
        M::OpenLinkPrivate => VIOLET,
        M::ShowQrCode => TEAL,
        M::PasteAsKeystrokes => GREEN,
        M::AppendToNewest => GREEN,
        M::CopyImageText => BLUE,
        M::Image(action) => match action {
            I::CopyAsFile => AMBER,
            I::CopyBase64DataUrl => BLUE,
            I::CopyMarkdownDataUrl => VIOLET,
            I::CopyCompressedJpeg => ORANGE,
            I::CopyCompressedWebp => GREEN,
            I::CopyResized => BLUE,
            I::CopyRotated90 => TEAL,
            I::CopyTrimmedBorders => AMBER,
            I::CopyStrippedPng => ROSE,
            I::ReadTextAgain => VIOLET,
        },
        M::File(action) => match action {
            F::RevealInExplorer => AMBER,
            F::OpenFile => BLUE,
            F::OpenInEditor => BLUE,
            F::OpenInTerminal => GREEN,
            F::CopyContents => VIOLET,
            F::CopyFileHash => TEAL,
            F::CopyFileMeta => ORANGE,
        },
        M::Transform(transform) => match transform {
            T::Trim => TEAL,
            T::CollapseSpaces => BLUE,
            T::RemoveEmptyLines => AMBER,
            T::StripMarkdown => VIOLET,
            T::StripHtml => ORANGE,
            T::MaskSecrets => ROSE,
            T::NormalizeArabic => GREEN,
            T::RemoveTashkeel => ROSE,
            T::ArabicToLatinDigits => BLUE,
            T::LatinToArabicDigits => BLUE,
            T::OneLine => TEAL,
            T::DeduplicateLines => ROSE,
            T::CountDuplicates => VIOLET,
            T::SortLines => AMBER,
            T::ReverseLines => ORANGE,
            T::BulletList => BLUE,
            T::NumberedList => BLUE,
            T::JoinComma => GREEN,
            T::QuoteLines => GREEN,
            T::TitleCase => VIOLET,
            T::UpperCase => VIOLET,
            T::LowerCase => VIOLET,
            T::CamelCase => TEAL,
            T::SnakeCase => TEAL,
            T::KebabCase => TEAL,
            T::TidyJson => GREEN,
            T::MinifyJson => AMBER,
            T::JsonToYaml => ROSE,
            T::MarkdownCodeBlock => VIOLET,
            T::TableToMarkdown => BLUE,
            T::TableToJson => GREEN,
            T::CurlToJson => ORANGE,
            T::EscapeJsonString => ORANGE,
            T::UnescapeJsonString => ORANGE,
            T::DecodeJwt => AMBER,
            T::DecodeBase64 => VIOLET,
            T::EncodeBase64 => BLUE,
            T::HashSha256 => TEAL,
            T::InspectUuid => TEAL,
            T::UnixTimestampToDate => AMBER,
            T::ExplainCron => AMBER,
            T::ColorToHsl => ROSE,
            T::ExtractUrls => BLUE,
            T::ExtractEmails => ROSE,
            T::CleanUrl => TEAL,
            T::UrlWithoutQuery => ROSE,
            T::UrlDecode => VIOLET,
            T::UrlDomain => BLUE,
            T::UrlPath => AMBER,
            T::UrlToMarkdown => VIOLET,
            T::UrlToHtml => ORANGE,
            T::UrlToCurl => GREEN,
            T::UrlDefang => ROSE,
            T::UrlRefang => BLUE,
            T::UrlQueryToJson => GREEN,
            T::FileFullPaths => BLUE,
            T::FileQuotedPaths => VIOLET,
            T::FileForwardSlashes => ORANGE,
            T::FileWslPath => GREEN,
            T::FileNamesOnly => AMBER,
        },
    }
}

/// `color` for a symbol on its own: 3 to 1 on the menu and on a lit row,
/// the WCAG minimum for graphics, so it stays livelier than text.
pub(crate) fn symbol_shade(color: Color32, dark: bool) -> Color32 {
    let background = Color32::from_gray(if dark { 64 } else { 228 });
    let toward = if dark { Color32::WHITE } else { Color32::BLACK };
    (0..=50)
        .map(|step| color.lerp_to_gamma(toward, step as f32 / 50.0))
        .find(|c| contrast(*c, background) >= 3.0)
        .unwrap_or(toward)
}

/// Expressive icon color for the main copy/paste modes in the `Copy ▾` menu.
pub(crate) fn paste_way_color(paste: super::Paste) -> Color32 {
    match paste {
        super::Paste::Yes => accent(),
        super::Paste::Plain => Color32::from_rgb(20, 150, 170),
        super::Paste::No => Color32::from_rgb(14, 140, 214),
    }
}

/// The tag colours; `with_tag_colors` picks one for each tag.
const TAG_COLORS: [Color32; 8] = [
    Color32::from_rgb(88, 101, 242),
    Color32::from_rgb(14, 140, 214),
    Color32::from_rgb(16, 150, 110),
    Color32::from_rgb(200, 120, 10),
    Color32::from_rgb(210, 60, 120),
    Color32::from_rgb(130, 90, 210),
    Color32::from_rgb(20, 150, 170),
    Color32::from_rgb(200, 80, 50),
];

/// The colour of each tag (in lower case) as its place in `TAG_COLORS`, as
/// the settings keep it.
pub(crate) type TagColors = std::collections::BTreeMap<String, usize>;

/// The colours in use, from the settings (`App::color_new_tags`).
static TAG_COLORS_IN_USE: std::sync::RwLock<TagColors> = std::sync::RwLock::new(TagColors::new());

pub(crate) fn set_tag_colors(colors: TagColors) {
    *TAG_COLORS_IN_USE.write().unwrap_or_else(|e| e.into_inner()) = colors;
}

/// A stable colour per tag, so "#work" looks the same everywhere: the one
/// kept for it, else the one its name asks for.
pub(crate) fn tag_color(tag: &str) -> Color32 {
    let tag = tag.to_lowercase();
    let kept = TAG_COLORS_IN_USE.read().unwrap_or_else(|e| e.into_inner());
    let color = kept.get(&tag).and_then(|&at| TAG_COLORS.get(at));
    color.copied().unwrap_or(TAG_COLORS[wanted_color(&tag)])
}

/// The colour that the name of `tag`, in lower case, asks for.
fn wanted_color(tag: &str) -> usize {
    let hash = crate::store::fnv1a(tag.as_bytes());
    (hash % TAG_COLORS.len() as u64) as usize
}

/// The colours of `tags`, the oldest first, in lower case: a tag in `kept`
/// keeps its own. A new one gets the colour its name asks for, or when
/// another tag has it, the next of those the fewest tags have, so no two
/// tags share one while some are free.
pub(crate) fn with_tag_colors(kept: &TagColors, tags: &[String]) -> TagColors {
    let mut colors: TagColors = tags
        .iter()
        .filter_map(|tag| Some((tag.clone(), *kept.get(tag)?)))
        .filter(|(_, at)| *at < TAG_COLORS.len())
        .collect();
    // First those whose own choice is free, so as few as can be change.
    for only_free in [true, false] {
        for tag in tags {
            if colors.contains_key(tag) {
                continue;
            }
            let uses = |at: usize| colors.values().filter(|&&used| used == at).count();
            let wanted = wanted_color(tag);
            if only_free && uses(wanted) > 0 {
                continue;
            }
            let from_wanted = (0..TAG_COLORS.len()).map(|step| (wanted + step) % TAG_COLORS.len());
            // `min_by_key` gives the first of the least used.
            if let Some(at) = from_wanted.min_by_key(|&at| uses(at)) {
                colors.insert(tag.clone(), at);
            }
        }
    }
    colors
}

/// The colour of a filter: its kind's, else the accent.
pub(super) fn filter_color(f: Filter) -> Color32 {
    match f {
        Filter::All | Filter::Pinned => accent(),
        Filter::Text => kind_color(Kind::Text),
        Filter::Links => kind_color(Kind::Link),
        Filter::Images => kind_color(Kind::Image),
        Filter::Files => kind_color(Kind::Files),
    }
}

/// The colour of a filter's symbol until it is chosen; None is the gray of
/// its words.
pub(super) fn resting_filter_color(f: Filter, dark: bool) -> Option<Color32> {
    match f {
        Filter::All => None,
        Filter::Pinned => Some(pin_color(accent(), dark)),
        kind => Some(text_shade(filter_color(kind), dark)),
    }
}

/// A filter's symbol. Like the others Pinned is outlined, until it is
/// `chosen`: a solid pin reads as already on.
pub(super) fn filter_icon(f: Filter, chosen: bool) -> Icon {
    match f {
        Filter::All => Icon::Clipboard,
        Filter::Text => Icon::Text,
        Filter::Links => Icon::Link,
        Filter::Images => Icon::Image,
        Filter::Files => Icon::Folder,
        Filter::Pinned if chosen => Icon::PinFilled,
        Filter::Pinned => Icon::Pin,
    }
}

pub(crate) fn mode_label(m: SearchMode) -> String {
    match m {
        SearchMode::Hybrid => t!("search-mode-smart"),
        SearchMode::Semantic => t!("search-mode-meaning"),
        SearchMode::Keyword => t!("search-mode-words"),
    }
}

pub(crate) fn mode_help(m: SearchMode) -> String {
    match m {
        SearchMode::Hybrid => t!("search-mode-smart-help"),
        SearchMode::Semantic => t!("search-mode-meaning-help"),
        SearchMode::Keyword => t!("search-mode-words-help"),
    }
}

/// The five text sizes: small text such as times and counts; controls such as
/// buttons and chips; body text in rows and settings; large text in the
/// search field and empty lists; and page titles.
pub(crate) mod size {
    pub(crate) const SMALL: f32 = 12.0;
    pub(crate) const CONTROL: f32 = 13.0;
    pub(crate) const BODY: f32 = 14.0;
    pub(crate) const LARGE: f32 = 16.0;
    pub(crate) const TITLE: f32 = 20.0;
}

/// The widest a line of long text gets, in multiples of its text size:
/// about 70 characters.
pub(crate) const READING_WIDTH: f32 = 35.0;

/// How strong a scroll bar's handle is while the pointer is elsewhere:
/// faint, a little more than half as strong as with the pointer over the
/// list.
const RESTING_SCROLL_HANDLE: f32 = 0.35;

/// The font family of titles: Noto Sans and Noto Sans Arabic in SemiBold.
const SEMIBOLD: &str = "semibold";

/// The SemiBold font in `size`, for titles.
pub(crate) fn semibold(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Name(SEMIBOLD.into()))
}

/// How much larger Arabic is drawn than Latin text of the same size: at one
/// size, Noto Sans Arabic looks smaller than the Noto Sans beside it.
/// egui takes a line's height from its first font, Noto Sans, so lines keep
/// their height, and it centres the taller Arabic face in them: scaled, the
/// Arabic stays centred and its baseline moves a little toward the Latin
/// one, so no vertical offset is needed.
const ARABIC_SCALE: f32 = 1.1;

/// The bundled fonts: Noto Sans (Latin, Greek and Cyrillic) and Noto Sans
/// Arabic, each in Regular and SemiBold, so both scripts look alike in one
/// weight whatever fonts the PC has. egui's own fonts stay after them for
/// symbols and emoji, and code keeps its monospace font.
pub(crate) fn add_fonts(ctx: &egui::Context) {
    ctx.set_fonts(font_definitions());
}

fn font_definitions() -> egui::FontDefinitions {
    use eframe::egui::{FontData, FontDefinitions, FontFamily, FontTweak};
    let mut fonts = FontDefinitions::default();
    let bundled: [(&str, &'static [u8], f32); 4] = [
        (
            "noto-sans",
            include_bytes!("../../../assets/fonts/NotoSans-Regular.ttf"),
            1.0,
        ),
        (
            "noto-sans-semibold",
            include_bytes!("../../../assets/fonts/NotoSans-SemiBold.ttf"),
            1.0,
        ),
        (
            "noto-sans-arabic",
            include_bytes!("../../../assets/fonts/NotoSansArabic-Regular.ttf"),
            ARABIC_SCALE,
        ),
        (
            "noto-sans-arabic-semibold",
            include_bytes!("../../../assets/fonts/NotoSansArabic-SemiBold.ttf"),
            ARABIC_SCALE,
        ),
    ];
    for (name, bytes, scale) in bundled {
        let tweak = FontTweak {
            scale,
            ..FontTweak::default()
        };
        fonts.font_data.insert(
            name.into(),
            std::sync::Arc::new(FontData::from_static(bytes).tweak(tweak)),
        );
    }
    let fallbacks: Vec<String> = fonts.families[&FontFamily::Proportional]
        .iter()
        .filter(|name| *name != "Ubuntu-Light")
        .cloned()
        .collect();
    let family = |first: [&str; 2]| -> Vec<String> {
        first
            .iter()
            .map(|name| name.to_string())
            .chain(fallbacks.iter().cloned())
            .collect()
    };
    fonts.families.insert(
        FontFamily::Proportional,
        family(["noto-sans", "noto-sans-arabic"]),
    );
    fonts.families.insert(
        FontFamily::Name(SEMIBOLD.into()),
        family(["noto-sans-semibold", "noto-sans-arabic-semibold"]),
    );
    if let Some(code) = fonts.families.get_mut(&FontFamily::Monospace) {
        let after_text_fonts = code
            .iter()
            .position(|name| name == "Ubuntu-Light")
            .map_or(code.len(), |at| at + 1);
        code.insert(after_text_fonts, "noto-sans-arabic".into());
    }
    fonts
}

pub(crate) fn style(ctx: &egui::Context, panels: crate::config::DarkPanels) {
    let a = accent();
    ctx.all_styles_mut(|s| {
        use egui::TextStyle;
        // egui's own widgets (text fields, menus, tooltips) in the same sizes.
        s.text_styles = [
            (TextStyle::Small, FontId::proportional(size::SMALL)),
            (TextStyle::Button, FontId::proportional(size::CONTROL)),
            (TextStyle::Body, FontId::proportional(size::BODY)),
            (TextStyle::Monospace, FontId::monospace(size::CONTROL)),
            (TextStyle::Heading, semibold(size::TITLE)),
        ]
        .into();
        s.spacing.item_spacing = ITEM_GAP;
        // Nothing moves when Windows' "Animation effects" is off.
        if !crate::screen::animations_on() {
            s.animation_time = 0.0;
            // A list then jumps to the row asked for, too.
            s.scroll_animation = egui::style::ScrollAnimation::none();
        }
        s.spacing.button_padding = BUTTON_PADDING;
        // A list or a page shows that it goes on: the scroll bar's handle
        // stays faintly in sight while the content is longer than its
        // area, and grows stronger under the pointer. The bar still floats,
        // taking no room from the content.
        s.spacing.scroll.dormant_handle_opacity = RESTING_SCROLL_HANDLE;
        for w in [
            &mut s.visuals.widgets.noninteractive,
            &mut s.visuals.widgets.inactive,
            &mut s.visuals.widgets.hovered,
            &mut s.visuals.widgets.active,
            &mut s.visuals.widgets.open,
        ] {
            w.corner_radius = CornerRadius::same(radius::MEDIUM);
        }
        // Flat controls: no outline until hovered.
        s.visuals.widgets.inactive.bg_stroke = Stroke::NONE;
        s.visuals.widgets.noninteractive.bg_stroke = Stroke::NONE;
        s.visuals.window_corner_radius = CornerRadius::same(radius::LARGE);
        s.visuals.menu_corner_radius = CornerRadius::same(radius::LARGE);
    });
    // Input fields need a visible fill: the content panes are already the
    // lightest (or darkest) tone, so a default field would vanish into them.
    // Gray text is dark (or light) enough to read on every background it
    // sits on: egui's own weak text was about 3 to 1, and readable text
    // needs 4.5 to 1 (WCAG AA). In the dark theme the normal text gets
    // brighter too, to stay apart from the weak text.
    ctx.style_mut_of(egui::Theme::Light, |s| {
        s.visuals.text_edit_bg_color = Some(Color32::from_gray(240));
        s.visuals.weak_text_color = Some(Color32::from_gray(100));
        // Menus float clearly above the white cards under them.
        s.visuals.popup_shadow = menu_shadow(46);
    });
    ctx.style_mut_of(egui::Theme::Dark, |s| {
        // Raised surfaces lighter (D58): the window darkest, panes and cards
        // a step up, menus and tooltips another, each step about twice the
        // light theme's.
        if panels == crate::config::DarkPanels::Lighter {
            s.visuals.panel_fill = Color32::from_gray(18);
            s.visuals.extreme_bg_color = Color32::from_gray(30);
            s.visuals.window_fill = Color32::from_gray(38);
            s.visuals.window_stroke.color = Color32::from_gray(58);
            s.visuals.widgets.noninteractive.bg_fill = Color32::from_gray(18);
            s.visuals.widgets.noninteractive.weak_bg_fill = Color32::from_gray(18);
        }
        s.visuals.text_edit_bg_color = Some(Color32::from_gray(38));
        s.visuals.popup_shadow = menu_shadow(120);
        s.visuals.widgets.noninteractive.fg_stroke.color = Color32::from_gray(200);
        // Gray text reads at 5.5 to 1 or more on the dark surfaces, a step
        // above the least; lighter cards and menus need it lighter.
        let weak = if panels == crate::config::DarkPanels::Lighter {
            176
        } else {
            165
        };
        s.visuals.weak_text_color = Some(Color32::from_gray(weak));
    });
    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        ctx.style_mut_of(theme, |s| accent_visuals(&mut s.visuals, a));
    }
}

/// The accent's parts of egui's own style. Links take the accent's text
/// shade. egui draws selected text, a selected menu entry and a progress
/// bar's label in the selection stroke colour on the selection tint, so that
/// colour is the accent shade that reads on the tint.
fn accent_visuals(v: &mut egui::Visuals, a: Color32) {
    v.hyperlink_color = text_shade(a, v.dark_mode);
    v.selection.bg_fill = a.gamma_multiply(0.35);
    // The tint is hardest to read on over a text field, the background
    // nearest to middle gray in both themes.
    let tint = over(v.selection.bg_fill, v.text_edit_bg_color());
    v.selection.stroke = Stroke::new(1.0, readable(a, tint));
}

pub(crate) fn apply_theme(ctx: &egui::Context, t: Theme) {
    ctx.set_theme(match t {
        Theme::System => egui::ThemePreference::System,
        Theme::Light => egui::ThemePreference::Light,
        Theme::Dark => egui::ThemePreference::Dark,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The keys named on the filled Copy button read at 4.5 to 1 on its
    /// fill, in every accent. (At 225 of 255 white they were at about 3.9.)
    #[test]
    fn the_keys_on_a_filled_button_are_readable() {
        for accent in ACCENTS {
            let fill = button_fill(accent);
            let ratio = contrast(over(button_keys(), fill), fill);
            assert!(ratio >= 4.5, "{accent:?}: {ratio:.2} to 1");
        }
    }

    /// Screen code takes its corner sizes, gaps and colors from this file
    /// (D62): a raw one anywhere else in the window's code fails here.
    #[test]
    fn screen_code_uses_named_sizes_and_colors() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/app");
        let mut found = Vec::new();
        let mut paths = vec![root];
        while let Some(path) = paths.pop() {
            if path.is_dir() {
                for entry in std::fs::read_dir(&path).unwrap() {
                    paths.push(entry.unwrap().path());
                }
                continue;
            }
            if path.extension().is_none_or(|e| e != "rs") || path.ends_with("view/theme.rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            // Tests may use any value: the code ends where its test module
            // starts, not at a `#[cfg(test)]` on a single `use` above it.
            let code = text
                .match_indices("#[cfg(test)]")
                .find(|(at, m)| text[at + m.len()..].trim_start().starts_with("mod "))
                .map_or(text.as_str(), |(at, _)| &text[..at]);
            let lines: Vec<&str> = code.lines().collect();
            for (n, line) in lines.iter().enumerate() {
                let number_in = |call: &str| {
                    line.split(call)
                        .skip(1)
                        .any(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
                };
                let raw = number_in("CornerRadius::same(")
                    || number_in("add_space(")
                    || (line.contains("Color32::from_") && !line.contains("// copied color"));
                if raw {
                    found.push(format!("{}:{}: {}", path.display(), n + 1, line.trim()));
                }
            }
            // A painted rectangle's corners are its second argument, often on
            // a line of its own.
            for call in ["rect_filled(", "rect_stroke("] {
                for n in raw_second_arguments(code, call) {
                    found.push(format!("{}:{}: {}", path.display(), n, lines[n - 1].trim()));
                }
            }
            for n in raw_numbers_in_arguments(code, ".corner_radius(") {
                found.push(format!("{}:{}: {}", path.display(), n, lines[n - 1].trim()));
            }
            // Margins and the gaps between items; no room at all is no size.
            for call in ["Margin::same(", "Margin::symmetric(", "Margin {"] {
                for n in sizes_in_arguments(code, call) {
                    found.push(format!("{}:{}: {}", path.display(), n, lines[n - 1].trim()));
                }
            }
            for n in sizes_set_to(code, "item_spacing") {
                found.push(format!("{}:{}: {}", path.display(), n, lines[n - 1].trim()));
            }
        }
        assert!(
            found.is_empty(),
            "raw sizes or colors:\n{}",
            found.join("\n")
        );
    }

    /// The lines (counted from 1) of the calls to `call` in `code` whose
    /// second argument is a plain number, as in `rect_filled(r, 4.0, color)`.
    /// The arguments may run over several lines.
    fn raw_second_arguments(code: &str, call: &str) -> Vec<usize> {
        let mut found = Vec::new();
        for (at, _) in code.match_indices(call) {
            let rest = &code[at + call.len()..];
            let mut depth = 0;
            let mut second = None;
            for (i, c) in rest.char_indices() {
                match c {
                    '(' | '[' | '{' => depth += 1,
                    ')' | ']' | '}' if depth == 0 => break,
                    ')' | ']' | '}' => depth -= 1,
                    ',' if depth == 0 => {
                        second = Some(&rest[i + 1..]);
                        break;
                    }
                    _ => {}
                }
            }
            let is_number =
                second.is_some_and(|s| s.trim_start().starts_with(|c: char| c.is_ascii_digit()));
            if is_number {
                found.push(code[..at].matches('\n').count() + 1);
            }
        }
        found
    }

    /// The lines (counted from 1) of the calls to `call` in `code` with a
    /// plain number anywhere in their arguments, as in
    /// `corner_radius(if compact { 4.0 } else { 6.0 })`. Digits inside a
    /// name, as in `f32`, or after a dot, as in `pair.0`, don't count.
    fn raw_numbers_in_arguments(code: &str, call: &str) -> Vec<usize> {
        let mut found = Vec::new();
        for (at, _) in code.match_indices(call) {
            let rest = &code[at + call.len()..];
            let mut depth = 0;
            let mut end = rest.len();
            for (i, c) in rest.char_indices() {
                match c {
                    '(' | '[' | '{' => depth += 1,
                    ')' | ']' | '}' if depth == 0 => {
                        end = i;
                        break;
                    }
                    ')' | ']' | '}' => depth -= 1,
                    _ => {}
                }
            }
            let mut previous = ' ';
            let has_number = rest[..end].chars().any(|c| {
                let in_name = previous.is_alphanumeric() || previous == '_' || previous == '.';
                previous = c;
                c.is_ascii_digit() && !in_name
            });
            if has_number {
                found.push(code[..at].matches('\n').count() + 1);
            }
        }
        found
    }

    /// Where the arguments of the call that starts at `rest` end: at its
    /// closing bracket.
    fn arguments_end(rest: &str) -> usize {
        let mut depth = 0;
        for (i, c) in rest.char_indices() {
            match c {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' if depth == 0 => return i,
                ')' | ']' | '}' => depth -= 1,
                _ => {}
            }
        }
        rest.len()
    }

    /// Whether `text` has a plain number other than zero, as `6.0` in
    /// `Vec2::new(6.0, 0.0)`. Digits inside a name, as in `i8`, or after a
    /// dot, as in `pair.0`, don't count.
    fn has_size(text: &str) -> bool {
        let mut previous = ' ';
        let mut number = String::new();
        let mut numbers = Vec::new();
        for c in text.chars() {
            let in_name = previous.is_alphanumeric() || previous == '_' || previous == '.';
            let goes_on = !number.is_empty() && (c.is_ascii_digit() || c == '.');
            if goes_on || (c.is_ascii_digit() && !in_name) {
                number.push(c);
            } else if !number.is_empty() {
                numbers.push(std::mem::take(&mut number));
            }
            previous = c;
        }
        numbers.push(number);
        numbers
            .iter()
            .any(|n| n.chars().any(|c| c.is_ascii_digit() && c != '0'))
    }

    /// The lines (counted from 1) of the calls to `call` in `code` with a
    /// plain number other than zero in their arguments, as in
    /// `Margin::symmetric(12, 0)` or `Margin { left: 8, .. }`.
    fn sizes_in_arguments(code: &str, call: &str) -> Vec<usize> {
        code.match_indices(call)
            .filter(|(at, _)| {
                let rest = &code[at + call.len()..];
                has_size(&rest[..arguments_end(rest)])
            })
            .map(|(at, _)| code[..at].matches('\n').count() + 1)
            .collect()
    }

    /// The lines (counted from 1) where `field` is set to a plain number
    /// other than zero, as in `item_spacing.y = 2.0;`; reading it, as in
    /// `let gap = item_spacing.x;`, doesn't count.
    fn sizes_set_to(code: &str, field: &str) -> Vec<usize> {
        code.match_indices(field)
            .filter(|(at, _)| {
                let rest = &code[at + field.len()..];
                let statement = &rest[..rest.find(';').unwrap_or(rest.len())];
                statement
                    .split_once(" = ")
                    .is_some_and(|(_, value)| has_size(value))
            })
            .map(|(at, _)| code[..at].matches('\n').count() + 1)
            .collect()
    }

    #[test]
    fn a_raw_margin_or_gap_is_found() {
        let code = "f.inner_margin(Margin::same(space::HUGE as i8));\n\
                    f.inner_margin(Margin::symmetric(12, 0));\n\
                    f.inner_margin(Margin {\n    left: space::SMALL as i8,\n    right: 4,\n    ..Default::default()\n});\n\
                    f.inner_margin(Margin::symmetric(side, 0));";
        assert_eq!(
            sizes_in_arguments(code, "Margin::same("),
            Vec::<usize>::new()
        );
        assert_eq!(sizes_in_arguments(code, "Margin::symmetric("), [2]);
        assert_eq!(sizes_in_arguments(code, "Margin {"), [3]);
        let code = "ui.spacing_mut().item_spacing.y = 0.0;\n\
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);\n\
                    let gap = ui.spacing().item_spacing.x;\n\
                    ui.spacing_mut().item_spacing.x = space::SMALL;\n\
                    ui.spacing_mut().item_spacing.y = 2.0;";
        assert_eq!(sizes_set_to(code, "item_spacing"), [2, 5]);
    }

    #[test]
    fn a_raw_corner_size_is_found_over_several_lines() {
        let code = "p.rect_filled(r, CornerRadius::same(radius::SMALL), c);\n\
                    p.rect_filled(\n    Rect::from_min_size(a, b),\n    2.0,\n    c,\n);\n\
                    p.rect_stroke(r, 0.0, s, k);";
        assert_eq!(raw_second_arguments(code, "rect_filled("), [2]);
        assert_eq!(raw_second_arguments(code, "rect_stroke("), [7]);
        let code = "i.corner_radius(radius::SMALL);\n\
                    i.corner_radius(f32::from(radius::SMALL) * pair.0);\n\
                    i.corner_radius(if compact {\n    radius::SMALL\n} else {\n    6.0\n});\n\
                    i.corner_radius(8);";
        assert_eq!(raw_numbers_in_arguments(code, ".corner_radius("), [3, 8]);
    }

    /// `lay_out` in a frame of a window with the fonts `fonts`, at `scale`
    /// pixels per point.
    fn with_fonts<T>(
        fonts: egui::FontDefinitions,
        scale: f32,
        lay_out: impl Fn(&mut egui::Ui) -> T,
    ) -> T {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(scale);
        ctx.set_fonts(fonts);
        // The fonts apply from the next frame; the font atlas uploads no
        // renderer takes here are dropped.
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .textures_delta
            .clear();
        let mut laid = None;
        ctx.run_ui(egui::RawInput::default(), |ui| laid = Some(lay_out(ui)))
            .textures_delta
            .clear();
        laid.expect("one frame")
    }

    /// Arabic is drawn 10% larger. Latin text is laid out exactly as
    /// without that, lines keep their height, and Arabic beside Latin keeps
    /// its baseline or comes nearer to the Latin one.
    #[test]
    fn arabic_is_larger_and_latin_text_does_not_change() {
        // The bundled fonts as they were: none of them tweaked.
        let mut unscaled = font_definitions();
        let bundled = [
            "noto-sans",
            "noto-sans-semibold",
            "noto-sans-arabic",
            "noto-sans-arabic-semibold",
        ];
        for name in bundled {
            let mut data = unscaled.font_data[name].as_ref().clone();
            data.tweak = egui::FontTweak::default();
            unscaled
                .font_data
                .insert(name.into(), std::sync::Arc::new(data));
        }
        let fonts = [
            FontId::proportional(size::SMALL),
            FontId::proportional(size::CONTROL),
            FontId::proportional(size::BODY),
            FontId::proportional(size::LARGE),
            FontId::proportional(size::TITLE),
            semibold(size::TITLE),
            FontId::monospace(size::CONTROL),
        ];
        // For each font: the Latin text's size and where each letter goes,
        // the Arabic text's size, and in a line of both, where the Latin
        // and the Arabic letters stand.
        type Laid = (Vec2, Vec<Pos2>, Vec2, (f32, f32));
        let lay_out = |ui: &mut egui::Ui| -> Vec<Laid> {
            let galley = |text: &str, font: &FontId| {
                ui.fonts_mut(|f| f.layout_no_wrap(text.into(), font.clone(), Color32::WHITE))
            };
            fonts
                .iter()
                .map(|font| {
                    let latin = galley("The quick brown fox jumps over 12 lazy dogs!", font);
                    let arabic = galley("موعد الاجتماع يوم الخميس", font);
                    let both = galley("Hx مرحبًا", font);
                    let glyphs = &both.rows[0].glyphs;
                    let baselines = (glyphs[0].pos.y, glyphs[glyphs.len() - 1].pos.y);
                    let letters = latin.rows[0].glyphs.iter().map(|g| g.pos).collect();
                    (latin.size(), letters, arabic.size(), baselines)
                })
                .collect()
        };
        for scale in [1.0, 1.25, 1.5] {
            let before = with_fonts(unscaled.clone(), scale, lay_out);
            let after = with_fonts(font_definitions(), scale, lay_out);
            for (font, (before, after)) in fonts.iter().zip(before.iter().zip(&after)) {
                let case = format!("{font:?} at {scale}");
                assert_eq!(before.0, after.0, "{case}: the Latin text's size");
                assert_eq!(before.1, after.1, "{case}: the Latin letters");
                // The Arabic words grow by a tenth; its spaces are Latin.
                let wider = after.2.x / before.2.x;
                assert!((1.07..=1.1).contains(&wider), "{case}: {wider}");
                assert_eq!(before.2.y, after.2.y, "{case}: the line's height");
                let (latin, arabic) = (before.3 .0, before.3 .1);
                assert_eq!(after.3 .0, latin, "{case}: the Latin baseline");
                let apart = |at: f32| (at - latin).abs();
                assert!(
                    apart(after.3 .1) <= apart(arabic),
                    "{case}: {before:?} {after:?}"
                );
            }
        }
    }

    /// In the dark theme a picture rests at about 80% of its brightness and
    /// shows in full when lit; the light theme shows it in full.
    #[test]
    fn a_picture_rests_dimmer_only_in_the_dark_theme() {
        assert_eq!(picture_tint(true, 0.0), Color32::from_gray(204));
        assert_eq!(picture_tint(true, 1.0), Color32::WHITE);
        let fading = picture_tint(true, 0.5);
        assert!(fading.r() > 204 && fading.r() < 255, "{fading:?}");
        for lit in [0.0, 0.5, 1.0] {
            assert_eq!(picture_tint(false, lit), Color32::WHITE);
        }
    }

    /// The edge of a card at rest, in the grid and in Settings, is as
    /// strong with both Dark panels choices: its contrast with its own card
    /// is the same within 0.05. The default Lighter panels keep gray 110
    /// around their cards' gray 30.
    #[test]
    fn a_card_edge_has_the_same_contrast_with_both_dark_panels() {
        use crate::config::DarkPanels;
        let edge_on_card = |panels| {
            let ctx = egui::Context::default();
            style(&ctx, panels);
            let v = ctx.style_of(egui::Theme::Dark).visuals.clone();
            (card_frame(&v, false).stroke.color, v.extreme_bg_color)
        };
        let (edge, card) = edge_on_card(DarkPanels::Lighter);
        assert_eq!(edge, Color32::from_gray(110));
        assert_eq!(card, Color32::from_gray(30));
        let lighter = contrast(edge, card);
        let (edge, card) = edge_on_card(DarkPanels::Darker);
        let darker = contrast(edge, card);
        assert!(
            (darker - lighter).abs() <= 0.05,
            "Darker's edge is {darker:.3} to 1, Lighter's {lighter:.3} to 1"
        );
    }

    /// A switch's outline while off reads at 3 to 1 or more on its card in
    /// both themes, with both Dark panels choices: painted on the card at
    /// its edge, and over the switch's track inside it. In the light theme
    /// it is no stronger than that needs: #949494 on white.
    #[test]
    fn a_switch_outline_reads_on_its_card() {
        for (ctx, theme) in styled() {
            let v = ctx.style_of(theme).visuals.clone();
            let card = v.extreme_bg_color;
            let track = v.widgets.inactive.bg_fill;
            assert_eq!(track.a(), 255, "{theme:?}: an opaque track");
            for (place, under) in [("card", card), ("track", track)] {
                let edge = over(switch_edge(&v), under);
                let ratio = contrast(edge, card);
                assert!(
                    ratio >= 3.0,
                    "{theme:?}: on the {place}, {edge:?} is {ratio:.2} to 1 on {card:?}"
                );
            }
            if theme == egui::Theme::Light {
                assert_eq!(over(switch_edge(&v), card), Color32::from_gray(0x94));
            }
        }
    }

    /// A context styled with each dark-panels choice, in each theme.
    fn styled() -> Vec<(egui::Context, egui::Theme)> {
        use crate::config::DarkPanels;
        [DarkPanels::Darker, DarkPanels::Lighter]
            .into_iter()
            .flat_map(|panels| {
                let ctx = egui::Context::default();
                style(&ctx, panels);
                [egui::Theme::Light, egui::Theme::Dark].map(|theme| (ctx.clone(), theme))
            })
            .collect()
    }

    /// Every place gray text sits on, per accent: the plain backgrounds, the
    /// tints of a selected row (`list`, where the popup's numbers are gray
    /// too), a chosen search mode (`mode_option`) and a changed setting
    /// (`card_row`), a gray chip, a note in a settings card, and search
    /// hits. A row under the pointer keeps 4.5 to 1.
    #[test]
    fn gray_text_is_readable_on_every_background() {
        for (ctx, theme) in styled() {
            let v = ctx.style_of(theme).visuals.clone();
            let dark = v.dark_mode;
            let (panel, content, weak) = (v.panel_fill, v.extreme_bg_color, v.weak_text_color());
            let hovered_row = over(v.widgets.hovered.weak_bg_fill.gamma_multiply(0.6), panel);
            for a in ACCENTS {
                let selected_row = over(selected_row(a, dark), panel);
                let backgrounds = [
                    ("panel", panel),
                    ("content", content),
                    ("selected card", over(selected_card(a, dark), content)),
                    ("menu", v.window_fill),
                    ("field", v.text_edit_bg_color()),
                    ("selected row", selected_row),
                    ("selected settings page", over(chosen_page(a), panel)),
                    ("open row", over(open_row(a, dark), content)),
                    (
                        "chosen search mode",
                        over(chosen_option(a, dark), v.window_fill),
                    ),
                    // Also search by meaning's state while it has no color.
                    ("gray chip", over(faint_tint(weak), content)),
                    // "+N tags" on a list row at rest; on a tinted row it
                    // is on the panel's color.
                    ("more tags on a row", over(weak.gamma_multiply(0.12), panel)),
                    ("settings note", over(note_fill(dark), content)),
                    ("settings warning", over(warning_fill(dark), content)),
                    ("status bar while paused", paused_bar(panel, dark)),
                ];
                // Gray text a step above the least in the dark theme, but for
                // the selected row of the darker panels, whose tint is strong.
                let weak_least = if dark { 5.5 } else { 4.5 };
                let has_darker_panels = dark && panel != Color32::from_gray(18);
                for (text, color, least) in
                    [("normal", v.text_color(), 4.5), ("weak", weak, weak_least)]
                {
                    for (place, background) in backgrounds {
                        let ratio = contrast(color, background);
                        let is_strong_tint = has_darker_panels && place == "selected row";
                        let least = if is_strong_tint { 4.5 } else { least };
                        assert!(
                            ratio >= least,
                            "{theme:?}, {a:?}: {text} text on {place} is {ratio:.2} to 1"
                        );
                    }
                }
                // A search hit: the strong text colour on its amber, which
                // covers what is under it.
                assert_eq!(search_hit(dark).a(), 255, "{theme:?}: an opaque hit");
                for (place, under) in [
                    ("list", panel),
                    ("card", content),
                    ("selected row", selected_row),
                    ("selected card", over(selected_card(a, dark), content)),
                ] {
                    let ratio = contrast(v.strong_text_color(), over(search_hit(dark), under));
                    assert!(
                        ratio >= 7.0,
                        "{theme:?}, {a:?}: a search hit in a {place} is {ratio:.2} to 1"
                    );
                }
            }
            assert!(
                contrast(weak, panel) < contrast(v.text_color(), panel),
                "{theme:?}: weak text stays weaker than normal text"
            );
            // A row under the pointer, where the popup's numbers and a list
            // row's second line stay in sight: the least for normal text.
            for (text, color) in [("normal", v.text_color()), ("weak", weak)] {
                let ratio = contrast(color, hovered_row);
                assert!(
                    ratio >= 4.5,
                    "{theme:?}: {text} text on a row under the pointer is {ratio:.2} to 1"
                );
            }
            // Pause recording in the status bar under the pointer.
            let ratio = contrast(v.text_color(), v.widgets.hovered.weak_bg_fill);
            assert!(
                ratio >= 4.5,
                "{theme:?}: a quiet button under the pointer is {ratio:.2} to 1"
            );
            // The status bar's key hints, which stay while recording is
            // paused: each key's name on its cap, and the words on the
            // bar's amber tint.
            let (cap, _) = key_cap(dark);
            assert_eq!(cap.a(), 255, "{theme:?}: an opaque key cap");
            for (place, background) in [
                ("a key's name on its cap", cap),
                (
                    "a key hint's words on the paused status bar",
                    paused_bar(panel, dark),
                ),
            ] {
                let ratio = contrast(v.text_color(), background);
                assert!(ratio >= 4.5, "{theme:?}: {place} is {ratio:.2} to 1");
            }
        }
    }

    /// A list row's tag chips, and its "+N tags", stay pills on every row
    /// state, for every accent: at rest a tint over the panel; under the
    /// pointer or selected the panel's own color in light, and in dark the
    /// same tint with a thin edge. Each chip's fill and the row's differ by
    /// 1.1 to 1 or more, or its edge and the row's by 2.5 to 1, and the
    /// chip's text reads on it at 4.5 to 1 or more.
    #[test]
    fn a_rows_tag_chips_stand_out_on_every_row_state() {
        for (ctx, theme) in styled() {
            let v = ctx.style_of(theme).visuals.clone();
            let (dark, panel, weak) = (v.dark_mode, v.panel_fill, v.weak_text_color());
            let hovered = over(v.widgets.hovered.weak_bg_fill.gamma_multiply(0.6), panel);
            // The chips on a row, each as its text's color and its fill.
            let at_rest: Vec<(Color32, Color32)> = TAG_COLORS
                .iter()
                .map(|c| (tag_shade(*c, dark), over(chip_fill(*c, dark), panel)))
                .chain([(weak, over(weak.gamma_multiply(0.12), panel))])
                .collect();
            let tinted: Vec<(Color32, Color32)> = TAG_COLORS
                .iter()
                .map(|c| (tag_shade(*c, dark), chip_fill(*c, dark)))
                .chain([(weak, weak.gamma_multiply(0.12))])
                .map(|(text, resting)| (text, chip_on_tint(panel, resting, dark)))
                .collect();
            for a in ACCENTS {
                let selected = over(selected_row(a, dark), panel);
                for (state, row, chips, on_tint) in [
                    ("at rest", panel, &at_rest, false),
                    ("under the pointer", hovered, &tinted, true),
                    ("selected", selected, &tinted, true),
                ] {
                    for (text, fill) in chips {
                        let case = format!("{theme:?}, {a:?}, {state}, text {text:?}");
                        let edge = chip_edge(*text, on_tint && dark);
                        let (seen, least) = if edge.width > 0.0 {
                            (over(edge.color, *fill), 2.5)
                        } else {
                            (*fill, 1.1)
                        };
                        let apart = contrast(seen, row);
                        assert!(apart >= least, "{case}: chip and row {apart:.3} to 1");
                        let ratio = contrast(*text, *fill);
                        assert!(ratio >= 4.5, "{case}: text {ratio:.2} to 1");
                    }
                }
            }
        }
    }

    /// A selected grid card's tag chips, and its "+N tags", stand out for
    /// every accent: opaque, and each chip's text reads on it at 4.5 to 1 or
    /// more. In the dark theme a chip keeps its tint, and its edge and the
    /// card differ by 3 to 1 or more. In the light theme the chip is the
    /// card's own color at rest: the card's tint is so faint (5%) that its
    /// white, the lightest a chip can be, differs from it by about 1.06 to 1.
    #[test]
    fn a_selected_cards_tag_chips_stand_out() {
        for (ctx, theme) in styled() {
            let v = ctx.style_of(theme).visuals.clone();
            let (dark, content, weak) = (v.dark_mode, v.extreme_bg_color, v.weak_text_color());
            let chips = TAG_COLORS
                .iter()
                .map(|c| (tag_shade(*c, dark), chip_fill(*c, dark)))
                .chain([(weak, weak.gamma_multiply(0.15))]);
            for (text, resting) in chips {
                let chip = chip_on_tint(content, resting, dark);
                assert_eq!(chip.a(), 255, "{theme:?}: an opaque chip");
                let ratio = contrast(text, chip);
                assert!(ratio >= 4.5, "{theme:?}: text {text:?} {ratio:.2} to 1");
                let edge = chip_edge(text, dark);
                let (seen, least) = if dark {
                    (over(edge.color, chip), 3.0)
                } else {
                    (chip, 1.05)
                };
                for a in ACCENTS {
                    let card = over(selected_card(a, dark), content);
                    let apart = contrast(seen, card);
                    assert!(
                        apart >= least,
                        "{theme:?}, {a:?}: chip {text:?} and card {apart:.3} to 1"
                    );
                }
            }
        }
    }

    #[test]
    fn no_two_tags_share_a_color_while_some_are_free() {
        let names = |tags: &[&str]| tags.iter().map(|t| t.to_string()).collect::<Vec<_>>();
        // Bank and design ask for the same colour: the older keeps it.
        assert_eq!(wanted_color("bank"), wanted_color("design"));
        let first = with_tag_colors(
            &TagColors::new(),
            &names(&["bank", "design", "code", "work"]),
        );
        assert_eq!(first["bank"], wanted_color("bank"));
        assert_eq!(first["code"], wanted_color("code"));
        assert_eq!(first["work"], wanted_color("work"));
        assert_ne!(first["design"], first["bank"]);
        // Up to eight tags each have their own; the ninth shares one, and
        // none that had a colour changes.
        let nine = names(&["bank", "design", "code", "work", "a", "b", "c", "d", "e"]);
        let eight = with_tag_colors(&first, &nine[..8]);
        let different: std::collections::BTreeSet<usize> = eight.values().copied().collect();
        assert_eq!(different.len(), 8, "{eight:?}");
        let all = with_tag_colors(&eight, &nine);
        assert_eq!(all.len(), 9);
        assert!(first.iter().chain(&eight).all(|(tag, at)| all[tag] == *at));
        // A tag that is gone frees its colour for a new one.
        let after = with_tag_colors(&first, &names(&["design", "bank2", "code", "work"]));
        assert!(!after.contains_key("bank"));
        // A colour this version doesn't have is picked again.
        let unknown = TagColors::from([("work".to_string(), 99)]);
        assert_eq!(
            with_tag_colors(&unknown, &names(&["work"]))["work"],
            wanted_color("work")
        );
    }

    /// A scroll bar's handle at rest stays in sight on every surface it
    /// floats over, fainter than under the pointer, and the bar takes no
    /// room from the content.
    #[test]
    fn a_resting_scroll_handle_stays_in_sight() {
        for (ctx, theme) in styled() {
            let style = ctx.style_of(theme);
            let scroll = style.spacing.scroll;
            assert!(scroll.floating, "{theme:?}");
            assert_eq!(scroll.floating_allocated_width, 0.0, "{theme:?}");
            assert!(scroll.dormant_handle_opacity < scroll.active_handle_opacity);
            // egui draws a floating bar's handle in the color of a
            // button's text.
            let v = &style.visuals;
            let handle = v
                .widgets
                .inactive
                .fg_stroke
                .color
                .gamma_multiply(scroll.dormant_handle_opacity);
            for (place, under) in [("panel", v.panel_fill), ("content", v.extreme_bg_color)] {
                let ratio = contrast(over(handle, under), under);
                assert!(ratio >= 1.8, "{theme:?}: on {place}, {ratio:.2} to 1");
            }
        }
    }

    /// Coloured text in its text shade on every background it sits on, as the
    /// chips, pills, rows, menus and setting rows draw them; white text on the
    /// main and delete buttons; egui's selected text. For every accent.
    #[test]
    fn code_reads_on_the_code_box_and_on_cards() {
        use crate::code_colors::Role;
        let roles = [
            Role::Keyword,
            Role::Function,
            Role::String,
            Role::Number,
            Role::Type,
            Role::Comment,
        ];
        for (ctx, theme) in styled() {
            let v = ctx.style_of(theme).visuals.clone();
            let dark = v.dark_mode;
            // The details' code box, a card, and a selected card in each accent.
            let mut grounds = vec![
                ("code box".to_string(), v.panel_fill),
                ("card".to_string(), v.extreme_bg_color),
            ];
            for a in ACCENTS {
                let tint = over(selected_card(a, dark), v.extreme_bg_color);
                grounds.push((format!("card selected in {a:?}"), tint));
            }
            for role in roles {
                let color = code_color(role, dark).expect("a color");
                for (place, ground) in &grounds {
                    let ratio = contrast(color, *ground);
                    assert!(
                        ratio >= 4.5,
                        "{role:?} on the {place} in {theme:?}: {ratio:.2}"
                    );
                }
            }
            assert_eq!(code_color(Role::Text, dark), None);
        }
    }

    /// The symbols in the menu beside Copy and on the quick buttons: 3 to 1,
    /// the WCAG minimum for graphics, wherever they are drawn.
    #[test]
    fn an_actions_symbol_stands_out_wherever_it_is() {
        use symbols::*;
        for (ctx, theme) in styled() {
            let v = ctx.style_of(theme).visuals.clone();
            let dark = v.dark_mode;
            let colors = [BLUE, TEAL, GREEN, AMBER, ORANGE, ROSE, VIOLET];
            for color in colors.into_iter().chain(ACCENTS).chain(TAG_COLORS) {
                let shade = symbol_shade(color, dark);
                for lit_with in ACCENTS {
                    for (place, under) in [
                        ("the menu", v.window_fill),
                        (
                            "the lit row",
                            over(selected_row(lit_with, dark), v.window_fill),
                        ),
                        ("the details", v.extreme_bg_color),
                        ("the popup", v.panel_fill),
                    ] {
                        let ratio = contrast(shade, under);
                        assert!(
                            ratio >= 3.0,
                            "{theme:?}: {color:?} on {place}, {ratio:.2} to 1"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn colored_text_is_readable_on_every_background() {
        for (ctx, theme) in styled() {
            let base = ctx.style_of(theme).visuals.clone();
            let dark = base.dark_mode;
            let (panel, content) = (base.panel_fill, base.extreme_bg_color);
            let paused = paused_bar(panel, dark);
            // (what and where, text colour, background)
            let mut cases: Vec<(String, Color32, Color32)> = Vec::new();
            cases.push((
                "a warning's icon on its tint".to_string(),
                text_shade(AMBER, dark),
                over(warning_fill(dark), content),
            ));
            let kinds = [Kind::Text, Kind::Link, Kind::Image, Kind::Files].map(kind_color);
            for c in kinds.into_iter().chain([CODE]) {
                let text = text_shade(c, dark);
                for (place, background) in [
                    ("chip", over(faint_tint(c), content)),
                    ("card chip", over(chip_fill(c, dark), content)),
                ] {
                    cases.push((format!("{c:?} on {place}"), text, background));
                }
            }
            for c in TAG_COLORS {
                let text = tag_shade(c, dark);
                let mut grounds = vec![
                    ("tag".to_string(), over(chip_fill(c, dark), content)),
                    (
                        "chosen tag filter".to_string(),
                        over(chosen_pill(c, dark), panel),
                    ),
                    // Also a tag's chip on a selected card in light, which is
                    // the card's own color.
                    ("tag suggestion".to_string(), content),
                ];
                // A list row's tag at rest, and in light on a row under the
                // pointer or selected, where its chip is the panel's color.
                grounds.push(("tag on a row".into(), over(chip_fill(c, dark), panel)));
                grounds.push(("tag on a tinted row".into(), panel));
                for (place, background) in grounds {
                    cases.push((format!("{c:?} on {place}"), text, background));
                }
            }
            for a in ACCENTS {
                let mut v = base.clone();
                accent_visuals(&mut v, a);
                let open = over(open_row(a, dark), content);
                let banner = panel.lerp_to_gamma(a, if dark { 0.18 } else { 0.10 });
                let text = text_shade(a, dark);
                for (place, background) in [
                    ("panel", panel),
                    ("content", content),
                    ("menu", v.window_fill),
                    ("selected settings page", over(chosen_page(a), panel)),
                    ("chosen preset", over(a.gamma_multiply(0.13), content)),
                    ("pinned chip", over(faint_tint(a), content)),
                    ("open row", open),
                    ("chosen option", over(a.gamma_multiply(0.14), open)),
                    ("chosen part of a choice", chosen_face(a, dark)),
                    ("chosen filter", over(chosen_pill(a, dark), panel)),
                    ("search mode button", over(a.gamma_multiply(0.12), panel)),
                    (
                        "chosen search mode",
                        over(chosen_option(a, dark), v.window_fill),
                    ),
                    (
                        "shortcut being recorded",
                        over(a.gamma_multiply(0.10), open),
                    ),
                    ("update banner", banner),
                ] {
                    cases.push((format!("{a:?} on {place}"), text, background));
                }
                for (place, background) in [
                    ("card", content),
                    ("update banner", banner),
                    ("status bar while paused", paused),
                ] {
                    cases.push((
                        format!("{a:?} link on {place}"),
                        v.hyperlink_color,
                        background,
                    ));
                }
                for s in [RED, AMBER, GREEN] {
                    let text = text_shade(s, dark);
                    for (place, background) in [
                        ("status bar", panel),
                        ("settings", content),
                        ("chip", over(faint_tint(s), panel)),
                        // The state of search by meaning, in its card.
                        ("chip in a settings card", over(faint_tint(s), content)),
                        ("chip in an open row", over(faint_tint(s), open)),
                        (
                            "shortcut being recorded",
                            over(a.gamma_multiply(0.10), open),
                        ),
                        ("update banner", banner),
                        ("button", v.widgets.inactive.weak_bg_fill),
                        ("status bar while paused", paused),
                        (
                            "chip on the status bar while paused",
                            over(faint_tint(s), paused),
                        ),
                    ] {
                        cases.push((format!("{s:?} on {place}, accent {a:?}"), text, background));
                    }
                }
                for (place, fill) in [
                    ("main button", button_fill(a)),
                    ("delete button", button_fill(RED)),
                    ("resume recording button", button_fill(AMBER)),
                ] {
                    cases.push((
                        format!("white on {place}, accent {a:?}"),
                        Color32::WHITE,
                        fill,
                    ));
                }
                // egui's selected text, selected menu entry and progress label.
                let selected = v.selection.stroke.color;
                for (place, under) in [
                    ("field", v.text_edit_bg_color()),
                    ("menu", v.window_fill),
                    ("content", content),
                ] {
                    let background = over(v.selection.bg_fill, under);
                    cases.push((format!("{a:?} selected in {place}"), selected, background));
                }
                cases.push((format!("{a:?} progress label"), selected, content));
                // The pin of a pinned row or card, in dark.
                if dark {
                    let pin = pin_color(a, dark);
                    let hovered = v.widgets.hovered.weak_bg_fill.gamma_multiply(0.6);
                    for (place, background) in [
                        ("row", panel),
                        ("card", content),
                        ("selected row", over(selected_row(a, dark), panel)),
                        ("selected card", over(selected_card(a, dark), content)),
                        ("row under the pointer", over(hovered, panel)),
                    ] {
                        cases.push((format!("pin {a:?} on {place}"), pin, background));
                    }
                }
            }
            for (case, text, background) in cases {
                let ratio = contrast(text, background);
                assert!(ratio >= 4.5, "{theme:?}: {case} is {ratio:.2} to 1");
            }
        }
    }
}
