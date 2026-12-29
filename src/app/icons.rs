//! Icons: SVGs from Fluent UI System Icons and Material Symbols (chosen per
//! icon, see assets/icons/LICENSES.md), rasterised at the exact pixel size they
//! are drawn at and tinted. They are drawn into a rect, so they sit exactly on
//! its centre in a row of buttons, unlike font glyphs. The logos of server
//! types (assets/logos) are drawn the same way; those in colour keep it.

use eframe::egui::load::{SizeHint, TexturePoll};
use eframe::egui::{Painter, Pos2, Rect, TextureOptions, Ui};

use super::view::{self, menus, pill_room, radius, size, ICON_GAP};
use crate::config::ServerKind;
use crate::store::Kind;

use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Icon {
    Grid,
    List,
    Detail,
    Copy,
    Open,
    Delete,
    Pin,
    PinFilled,
    Pause,
    Play,
    Refresh,
    Eye,
    EyeOff,
    Add,
    Settings,
    Back,
    Check,
    Edit,
    General,
    Search,
    Clipboard,
    Keyboard,
    Palette,
    Lock,
    Close,
    Dropdown,
    Text,
    Code,
    Link,
    Image,
    Folder,
    File,
    Save,
    Browser,
    Info,
    Tag,
    Reset,
    Warning,
    Time,
    Language,
    Server,
    /// A program that has no icon of its own.
    AppGeneric,
    FullScreen,
    /// A result found by its meaning alone.
    Sparkle,
    // The actions in the menu beside Copy.
    Broom,
    BroomSparkle,
    Spacebar,
    TextLineSpacing,
    TextClearFormatting,
    CodeOff,
    Eraser,
    TextNumberFormat,
    NumberSymbol,
    NumberRow,
    LayerDiagonal,
    TextSortAscending,
    ArrowSort,
    TextNumberListLtr,
    /// The same for right to left (see `in_reading_direction`).
    TextNumberListRtl,
    Comma,
    TextQuote,
    TextContinuous,
    TextCaseTitle,
    TextCaseUppercase,
    TextCaseLowercase,
    TextChangeCase,
    TextUnderline,
    Subtract,
    Braces,
    BracesVariable,
    ArrowMinimize,
    DocumentYml,
    CodeBlock,
    Table,
    WindowConsole,
    SlashForward,
    Key,
    LockOpen,
    Fingerprint,
    CalendarClock,
    LinkMultiple,
    Mail,
    LinkDismiss,
    TextPercent,
    Globe,
    Markdown,
    Shield,
    Incognito,
    QrCode,
    CopyAdd,
    ScanText,
    ImageGlobe,
    ResizeImage,
    RotateRight,
    Crop,
    LocationOff,
    FolderOpen,
    Rename,
    BarcodeScanner,
    Merge,
    /// A plain filled circle (status light), not an icon.
    Dot,
}

/// The icon for an item kind (and its filter).
pub(super) fn kind(k: Kind) -> Icon {
    match k {
        Kind::Text => Icon::Text,
        Kind::Link => Icon::Link,
        Kind::Image => Icon::Image,
        Kind::Files => Icon::Folder,
    }
}

pub(super) fn view_icon(v: ViewMode) -> Icon {
    match v {
        ViewMode::Grid => Icon::Grid,
        ViewMode::List => Icon::List,
        ViewMode::Detail => Icon::Detail,
    }
}

macro_rules! svg {
    ($name:literal) => {
        (
            concat!("bytes://icons/", $name, ".svg"),
            include_bytes!(concat!("../../assets/icons/", $name, ".svg")) as &[u8],
        )
    };
}

macro_rules! logo {
    ($name:literal) => {
        (
            concat!("bytes://logos/", $name, ".svg"),
            include_bytes!(concat!("../../assets/logos/", $name, ".svg")) as &[u8],
        )
    };
}

/// The logo of a server type: its loader URI and bytes, and whether it is in
/// colour. The others are white, tinted like the icons; another server gets
/// Fluent's server icon.
fn logo_source(kind: ServerKind) -> ((&'static str, &'static [u8]), bool) {
    match kind {
        ServerKind::LlamaCpp => (logo!("llamacpp"), true),
        ServerKind::Ollama => (logo!("ollama"), false),
        ServerKind::LmStudio => (logo!("lmstudio"), false),
        ServerKind::Vllm => (logo!("vllm"), true),
        ServerKind::Unsloth => (logo!("unsloth"), true),
        ServerKind::OpenRouter => (logo!("openrouter"), false),
        ServerKind::Other => (svg!("server"), false),
    }
}

/// The SVG behind an icon: its loader URI and bytes.
fn source(icon: Icon) -> Option<(&'static str, &'static [u8])> {
    Some(match icon {
        Icon::Grid => svg!("grid"),
        Icon::List => svg!("list"),
        Icon::Detail => svg!("detail"),
        Icon::Copy => svg!("copy"),
        Icon::Open => svg!("open"),
        Icon::Delete => svg!("delete"),
        Icon::Pin => svg!("pin"),
        Icon::PinFilled => svg!("pin_filled"),
        Icon::Pause => svg!("pause"),
        Icon::Play => svg!("play"),
        Icon::Refresh => svg!("refresh"),
        Icon::Eye => svg!("eye"),
        Icon::EyeOff => svg!("eye_off"),
        Icon::Add => svg!("add"),
        Icon::Settings => svg!("settings"),
        Icon::Back => svg!("back"),
        Icon::Check => svg!("check"),
        Icon::Edit => svg!("edit"),
        Icon::General => svg!("general"),
        Icon::Search => svg!("search"),
        Icon::Clipboard => svg!("clipboard"),
        Icon::Keyboard => svg!("keyboard"),
        Icon::Palette => svg!("palette"),
        Icon::Lock => svg!("lock"),
        Icon::Close => svg!("close"),
        Icon::Dropdown => svg!("dropdown"),
        Icon::Text => svg!("text"),
        Icon::Code => svg!("code"),
        Icon::Link => svg!("link"),
        Icon::Image => svg!("image"),
        Icon::Folder => svg!("folder"),
        Icon::File => svg!("file"),
        Icon::Save => svg!("save"),
        Icon::Browser => svg!("browser"),
        Icon::Info => svg!("info"),
        Icon::Tag => svg!("tag"),
        Icon::Reset => svg!("reset"),
        Icon::Warning => svg!("warning"),
        Icon::Time => svg!("time"),
        Icon::Language => svg!("language"),
        Icon::Server => svg!("server"),
        Icon::AppGeneric => svg!("app_generic"),
        Icon::FullScreen => svg!("full_screen"),
        Icon::Sparkle => svg!("sparkle"),
        Icon::Broom => svg!("broom"),
        Icon::BroomSparkle => svg!("broom_sparkle"),
        Icon::Spacebar => svg!("spacebar"),
        Icon::TextLineSpacing => svg!("text_line_spacing"),
        Icon::TextClearFormatting => svg!("text_clear_formatting"),
        Icon::CodeOff => svg!("code_off"),
        Icon::Eraser => svg!("eraser"),
        Icon::TextNumberFormat => svg!("text_number_format"),
        Icon::NumberSymbol => svg!("number_symbol"),
        Icon::NumberRow => svg!("number_row"),
        Icon::LayerDiagonal => svg!("layer_diagonal"),
        Icon::TextSortAscending => svg!("text_sort_ascending"),
        Icon::ArrowSort => svg!("arrow_sort"),
        Icon::TextNumberListLtr => svg!("text_number_list_ltr"),
        Icon::TextNumberListRtl => svg!("text_number_list_rtl"),
        Icon::Comma => svg!("comma"),
        Icon::TextQuote => svg!("text_quote"),
        Icon::TextContinuous => svg!("text_continuous"),
        Icon::TextCaseTitle => svg!("text_case_title"),
        Icon::TextCaseUppercase => svg!("text_case_uppercase"),
        Icon::TextCaseLowercase => svg!("text_case_lowercase"),
        Icon::TextChangeCase => svg!("text_change_case"),
        Icon::TextUnderline => svg!("text_underline"),
        Icon::Subtract => svg!("subtract"),
        Icon::Braces => svg!("braces"),
        Icon::BracesVariable => svg!("braces_variable"),
        Icon::ArrowMinimize => svg!("arrow_minimize"),
        Icon::DocumentYml => svg!("document_yml"),
        Icon::CodeBlock => svg!("code_block"),
        Icon::Table => svg!("table"),
        Icon::WindowConsole => svg!("window_console"),
        Icon::SlashForward => svg!("slash_forward"),
        Icon::Key => svg!("key"),
        Icon::LockOpen => svg!("lock_open"),
        Icon::Fingerprint => svg!("fingerprint"),
        Icon::CalendarClock => svg!("calendar_clock"),
        Icon::LinkMultiple => svg!("link_multiple"),
        Icon::Mail => svg!("mail"),
        Icon::LinkDismiss => svg!("link_dismiss"),
        Icon::TextPercent => svg!("text_percent"),
        Icon::Globe => svg!("globe"),
        Icon::Markdown => svg!("markdown"),
        Icon::Shield => svg!("shield"),
        Icon::Incognito => svg!("incognito"),
        Icon::QrCode => svg!("qr_code"),
        Icon::CopyAdd => svg!("copy_add"),
        Icon::ScanText => svg!("scan_text"),
        Icon::ImageGlobe => svg!("image_globe"),
        Icon::ResizeImage => svg!("resize_image"),
        Icon::RotateRight => svg!("rotate_right"),
        Icon::Crop => svg!("crop"),
        Icon::LocationOff => svg!("location_off"),
        Icon::FolderOpen => svg!("folder_open"),
        Icon::Rename => svg!("rename"),
        Icon::BarcodeScanner => svg!("barcode_scanner"),
        Icon::Merge => svg!("merge"),
        Icon::Dot => return None,
    })
}

const ALL: [Icon; 101] = [
    Icon::Refresh,
    Icon::Eye,
    Icon::EyeOff,
    Icon::Grid,
    Icon::List,
    Icon::Detail,
    Icon::Copy,
    Icon::Open,
    Icon::Delete,
    Icon::Pin,
    Icon::PinFilled,
    Icon::Pause,
    Icon::Play,
    Icon::Add,
    Icon::Settings,
    Icon::Back,
    Icon::Check,
    Icon::Edit,
    Icon::General,
    Icon::Search,
    Icon::Clipboard,
    Icon::Keyboard,
    Icon::Palette,
    Icon::Lock,
    Icon::Close,
    Icon::Dropdown,
    Icon::Text,
    Icon::Code,
    Icon::Link,
    Icon::Image,
    Icon::Folder,
    Icon::File,
    Icon::Save,
    Icon::Browser,
    Icon::Info,
    Icon::Tag,
    Icon::Reset,
    Icon::Warning,
    Icon::Time,
    Icon::Language,
    Icon::Server,
    Icon::AppGeneric,
    Icon::FullScreen,
    Icon::Sparkle,
    Icon::Broom,
    Icon::BroomSparkle,
    Icon::Spacebar,
    Icon::TextLineSpacing,
    Icon::TextClearFormatting,
    Icon::CodeOff,
    Icon::Eraser,
    Icon::TextNumberFormat,
    Icon::NumberSymbol,
    Icon::NumberRow,
    Icon::LayerDiagonal,
    Icon::TextSortAscending,
    Icon::ArrowSort,
    Icon::TextNumberListLtr,
    Icon::TextNumberListRtl,
    Icon::Comma,
    Icon::TextQuote,
    Icon::TextContinuous,
    Icon::TextCaseTitle,
    Icon::TextCaseUppercase,
    Icon::TextCaseLowercase,
    Icon::TextChangeCase,
    Icon::TextUnderline,
    Icon::Subtract,
    Icon::Braces,
    Icon::BracesVariable,
    Icon::ArrowMinimize,
    Icon::DocumentYml,
    Icon::CodeBlock,
    Icon::Table,
    Icon::WindowConsole,
    Icon::SlashForward,
    Icon::Key,
    Icon::LockOpen,
    Icon::Fingerprint,
    Icon::CalendarClock,
    Icon::LinkMultiple,
    Icon::Mail,
    Icon::LinkDismiss,
    Icon::TextPercent,
    Icon::Globe,
    Icon::Markdown,
    Icon::Shield,
    Icon::Incognito,
    Icon::QrCode,
    Icon::CopyAdd,
    Icon::ScanText,
    Icon::ImageGlobe,
    Icon::ResizeImage,
    Icon::RotateRight,
    Icon::Crop,
    Icon::LocationOff,
    Icon::FolderOpen,
    Icon::Rename,
    Icon::BarcodeScanner,
    Icon::Merge,
    Icon::Dot,
];

/// Installs the SVG loader and hands it the bundled icons.
pub(super) fn register(ctx: &egui::Context) {
    egui_extras::install_image_loaders(ctx);
    for icon in ALL {
        if let Some((uri, bytes)) = source(icon) {
            ctx.include_bytes(uri, bytes);
        }
    }
    for kind in ServerKind::ALL {
        let ((uri, bytes), _) = logo_source(kind);
        ctx.include_bytes(uri, bytes);
    }
}

/// Icons that point somewhere, turned around for right-to-left, and the
/// details pane's, which opens on the left there. Merge's lines come
/// together in reading direction, and lines of a list or a text start at
/// their reading start.
fn mirrored(icon: Icon) -> bool {
    matches!(
        icon,
        Icon::Back | Icon::Detail | Icon::Merge | Icon::List | Icon::TextContinuous
    )
}

/// `icon`, or right to left the one drawn for that direction: a numbered
/// list can't be mirrored, as its digits would turn around too.
fn in_reading_direction(icon: Icon) -> Icon {
    match icon {
        Icon::TextNumberListLtr if i18n::rtl() => Icon::TextNumberListRtl,
        icon => icon,
    }
}

/// The parts of an icon's texture its square shows: all of it, as drawn.
const UPRIGHT: Rect = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
/// Left and right swapped.
const MIRRORED: Rect = Rect::from_min_max(Pos2::new(1.0, 0.0), Pos2::new(0.0, 1.0));
/// Half a turn: left and right, and top and bottom swapped.
const TURNED: Rect = Rect::from_min_max(Pos2::new(1.0, 1.0), Pos2::ZERO);

/// Paints `icon` filling the square at the centre of `rect`, tinted `color`.
pub(super) fn paint(p: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let uv = if mirrored(icon) && i18n::rtl() {
        MIRRORED
    } else {
        UPRIGHT
    };
    paint_with(p, rect, icon, color, uv);
}

/// Paints `icon` as `paint` does, mirrored: Back then points the other way,
/// to what comes next.
pub(super) fn paint_mirrored(p: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let uv = if mirrored(icon) && i18n::rtl() {
        UPRIGHT
    } else {
        MIRRORED
    };
    paint_with(p, rect, icon, color, uv);
}

/// Paints `icon` as `paint` does, turned half a turn: an arrow that points
/// down then points up.
pub(super) fn paint_turned(p: &Painter, rect: Rect, icon: Icon, color: Color32) {
    paint_with(p, rect, icon, color, TURNED);
}

/// A quarter turn: the corners of an icon's texture shown at the top left,
/// top right, bottom right and bottom left of its square. An arrow that
/// points down then points right, or left with `TOWARD_LEFT`.
const TOWARD_RIGHT: [Pos2; 4] = [
    Pos2::new(1.0, 0.0),
    Pos2::new(1.0, 1.0),
    Pos2::new(0.0, 1.0),
    Pos2::new(0.0, 0.0),
];
const TOWARD_LEFT: [Pos2; 4] = [
    Pos2::new(0.0, 1.0),
    Pos2::new(0.0, 0.0),
    Pos2::new(1.0, 0.0),
    Pos2::new(1.0, 1.0),
];

/// Paints `icon` as `paint` does, turned a quarter: an arrow that points
/// down then points to the reading end, right or, in Arabic, left.
pub(super) fn paint_toward_end(p: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let side = rect.width().min(rect.height());
    let square = Rect::from_center_size(rect.center(), Vec2::splat(side));
    let Some((uri, _)) = source(icon) else {
        return paint_shape(p, square, icon, color);
    };
    let Some(texture) = svg_texture(p, square, uri) else {
        return;
    };
    let turn = if i18n::rtl() {
        TOWARD_LEFT
    } else {
        TOWARD_RIGHT
    };
    let corners = [
        square.left_top(),
        square.right_top(),
        square.right_bottom(),
        square.left_bottom(),
    ];
    let mut mesh = egui::Mesh::with_texture(texture);
    for (pos, uv) in corners.into_iter().zip(turn) {
        mesh.vertices.push(egui::epaint::Vertex { pos, uv, color });
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(mesh);
}

fn paint_with(p: &Painter, rect: Rect, icon: Icon, color: Color32, uv: Rect) {
    let icon = in_reading_direction(icon);
    let side = rect.width().min(rect.height());
    let square = Rect::from_center_size(rect.center(), Vec2::splat(side));
    let Some((uri, _)) = source(icon) else {
        return paint_shape(p, square, icon, color);
    };
    paint_svg(p, square, uri, color, uv);
}

/// Paints the logo of a server type filling the square at the centre of
/// `rect`: tinted `color`, unless it is in colour.
pub(super) fn paint_logo(p: &Painter, rect: Rect, kind: ServerKind, color: Color32) {
    let side = rect.width().min(rect.height());
    let square = Rect::from_center_size(rect.center(), Vec2::splat(side));
    let ((uri, _), coloured) = logo_source(kind);
    let tint = if coloured { Color32::WHITE } else { color };
    paint_svg(p, square, uri, tint, UPRIGHT);
}

/// The logo of a server type as an inline widget.
pub(super) fn logo(ui: &mut Ui, kind: ServerKind, size: f32, color: Color32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_logo(ui.painter(), rect, kind, color);
    resp
}

/// Paints the SVG at `uri` into `square`, showing the part `uv` of its
/// texture.
fn paint_svg(p: &Painter, square: Rect, uri: &str, tint: Color32, uv: Rect) {
    if let Some(texture) = svg_texture(p, square, uri) {
        p.image(texture, square, uv, tint);
    }
}

/// The SVG at `uri` as a texture for `square`; none while it loads.
fn svg_texture(p: &Painter, square: Rect, uri: &str) -> Option<egui::TextureId> {
    let ctx = p.ctx();
    // Rasterised at the pixel size it's shown at, so edges stay sharp.
    let px = (square.width() * ctx.pixels_per_point()).round().max(1.0) as u32;
    let hint = SizeHint::Size {
        width: px,
        height: px,
        maintain_aspect_ratio: true,
    };
    match ctx.try_load_texture(uri, TextureOptions::LINEAR, hint) {
        Ok(TexturePoll::Ready { texture }) => Some(texture.id),
        Ok(TexturePoll::Pending { .. }) => {
            ctx.request_repaint();
            None
        }
        Err(e) => {
            log::warn!("icon {uri}: {e}");
            None
        }
    }
}

/// The status light: a plain circle, not an icon.
fn paint_shape(p: &Painter, rect: Rect, _icon: Icon, color: Color32) {
    p.circle_filled(rect.center(), 3.5 * rect.width() / 16.0, color);
}

/// A flat icon button: background only on hover, or `fill` when given.
pub(super) fn icon_button_ex(
    ui: &mut Ui,
    icon: Icon,
    tip: &str,
    size: Vec2,
    glyph: f32,
    fill: Option<Color32>,
    fg: Option<Color32>,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), tip));
    paint_button(ui, rect, &resp, icon, glyph, fill, fg);
    view::tip(resp, tip)
}

/// A small icon button, `size` across, that takes clicks up to `reach`
/// points past its edge, so it is easier to hit than it looks: for a
/// button inside a pill. `id` tells it apart from the others like it.
pub(super) fn reaching_button(
    ui: &mut Ui,
    id: egui::Id,
    (icon, glyph): (Icon, f32),
    tip: &str,
    (size, reach): (f32, f32),
    fg: Option<Color32>,
) -> egui::Response {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let resp = ui.interact(rect.expand(reach), id, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), tip));
    paint_button(ui, rect, &resp, icon, glyph, None, fg);
    view::tip(resp, tip)
}

/// An icon button with the Dropdown arrow turned to point up: it closes
/// what it opened, as a group's arrow does in the list.
pub(super) fn collapse_button(ui: &mut Ui, tip: &str, size: Vec2, glyph: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), tip));
    paint_button_back(ui, rect, &resp, None);
    let v = ui.visuals();
    let color = if resp.hovered() {
        v.strong_text_color()
    } else {
        v.text_color()
    };
    let arrow = Rect::from_center_size(rect.center(), Vec2::splat(glyph));
    paint_turned(ui.painter(), arrow, Icon::Dropdown, color);
    view::tip(resp, tip)
}

pub(super) fn icon_button(ui: &mut Ui, icon: Icon, tip: &str) -> egui::Response {
    icon_button_ex(ui, icon, tip, Vec2::splat(34.0), 16.0, None, None)
}

/// An icon button at a fixed spot, for actions drawn over a row or card.
pub(super) fn icon_button_at(
    ui: &Ui,
    rect: Rect,
    id: egui::Id,
    icon: Icon,
    tip: &str,
) -> egui::Response {
    let resp = ui.interact(rect, id, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), tip));
    paint_button(ui, rect, &resp, icon, 15.0, None, None);
    view::tip(resp, tip)
}

fn paint_button(
    ui: &Ui,
    rect: Rect,
    resp: &egui::Response,
    icon: Icon,
    glyph: f32,
    fill: Option<Color32>,
    fg: Option<Color32>,
) {
    paint_button_back(ui, rect, resp, fill);
    let v = ui.visuals();
    let color = fg.unwrap_or(if resp.hovered() {
        v.strong_text_color()
    } else {
        v.text_color()
    });
    paint(
        ui.painter(),
        Rect::from_center_size(rect.center(), Vec2::splat(glyph)),
        icon,
        color,
    );
}

/// A button's background: its `fill`, if any, lit under the pointer, or
/// with none only under the pointer and while pressed.
fn paint_button_back(ui: &Ui, rect: Rect, resp: &egui::Response, fill: Option<Color32>) {
    let v = ui.visuals();
    let p = ui.painter();
    let pressed = resp.is_pointer_button_down_on();
    match fill {
        Some(f) => {
            p.rect_filled(rect, CornerRadius::same(radius::MEDIUM), f);
            if resp.hovered() {
                p.rect_filled(rect, CornerRadius::same(radius::MEDIUM), view::lit(pressed));
            }
        }
        None if pressed => {
            p.rect_filled(
                rect,
                CornerRadius::same(radius::MEDIUM),
                v.widgets.active.weak_bg_fill,
            );
        }
        None if resp.hovered() => {
            p.rect_filled(
                rect,
                CornerRadius::same(radius::MEDIUM),
                v.widgets.hovered.weak_bg_fill,
            );
        }
        None => {}
    }
}

/// An icon and a label side by side, both centred on the row's midline.
/// Font glyphs can't do this: each font puts its symbols at its own height.
pub(super) fn icon_text_size(
    ui: &Ui,
    text: &egui::WidgetText,
    size: f32,
    icon: f32,
) -> (std::sync::Arc<egui::Galley>, Vec2) {
    let g = text.clone().into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        f32::INFINITY,
        FontId::proportional(size),
    );
    let gap = if g.size().x > 0.0 { ICON_GAP } else { 0.0 };
    let w = icon + gap + g.size().x;
    let size = Vec2::new(w, g.size().y.max(icon));
    (g, size)
}

/// The icon goes on the reading-start side: left, or right in Arabic.
pub(super) fn paint_icon_text(
    p: &Painter,
    rect: Rect,
    icon: Icon,
    icon_size: f32,
    g: std::sync::Arc<egui::Galley>,
    color: Color32,
) {
    let ic = view::flip(
        rect,
        Rect::from_center_size(
            Pos2::new(rect.left() + icon_size / 2.0, rect.center().y),
            Vec2::splat(icon_size),
        ),
    );
    paint(p, ic, icon, color);
    let x = if i18n::rtl() {
        ic.left() - ICON_GAP - g.size().x
    } else {
        ic.right() + ICON_GAP
    };
    p.galley(Pos2::new(x, rect.center().y - g.size().y / 2.0), g, color);
}

/// A rounded tinted label with an icon: kind, state or status. The tint is
/// `color`; the icon and text take its text shade.
pub(super) fn chip(ui: &mut Ui, icon: Icon, text: &str, color: Color32) -> egui::Response {
    let shade = view::text_shade(color, ui.visuals().dark_mode);
    let (g, size) = icon_text_size(
        ui,
        &view::txt(text, size::SMALL, Some(shade)),
        size::SMALL,
        12.0,
    );
    let pad = pill_room::SMALL;
    let (rect, resp) =
        ui.allocate_exact_size(size + pad * 2.0 + Vec2::new(0.0, 2.0), Sense::hover());
    ui.painter().rect_filled(
        rect,
        CornerRadius::same(radius::ROUND),
        view::faint_tint(color),
    );
    paint_icon_text(ui.painter(), rect.shrink2(pad), icon, 12.0, g, shade);
    resp
}

/// The room around a pill's icon and label.
const PILL_PAD: Vec2 = pill_room::CONTROL;

/// How big a pill's icon is.
const PILL_ICON: f32 = 14.0;

/// The height of a pill whose label is `text_height` tall.
pub(super) fn pill_height(text_height: f32) -> f32 {
    text_height.max(PILL_ICON) + PILL_PAD.y * 2.0
}

/// How wide a pill with the label `job` is.
pub(super) fn pill_width(ui: &Ui, job: egui::text::LayoutJob) -> f32 {
    let g = ui.fonts_mut(|f| f.layout_job(job));
    pill_galley_width(&g)
}

fn pill_galley_width(g: &egui::Galley) -> f32 {
    PILL_ICON + ICON_GAP + g.size().x + PILL_PAD.x * 2.0
}

/// A pill button with an icon and a label; tinted while `selected`.
pub(super) fn pill(
    ui: &mut Ui,
    icon: Icon,
    job: egui::text::LayoutJob,
    color: Color32,
    selected: bool,
) -> egui::Response {
    pill_with(ui, icon, job, color, selected, None, 0.0)
}

/// A filter's pill, in a place at least `room` wide: a shorter number leaves
/// the rest of it empty at the pill's end, so the filters after it stay.
/// Its icon has `icon_color`, if any, until it is `selected`.
pub(super) fn filter_pill(
    ui: &mut Ui,
    icon: Icon,
    job: egui::text::LayoutJob,
    color: Color32,
    selected: bool,
    icon_color: Option<Color32>,
    room: f32,
) -> egui::Response {
    let icon_color = icon_color.filter(|_| !selected);
    pill_with(ui, icon, job, color, selected, icon_color, room)
}

/// A pill button whose icon has a color of its own, such as the dot of a
/// state.
pub(super) fn state_pill(
    ui: &mut Ui,
    icon: Icon,
    job: egui::text::LayoutJob,
    icon_color: Color32,
) -> egui::Response {
    pill_with(ui, icon, job, icon_color, false, Some(icon_color), 0.0)
}

fn pill_with(
    ui: &mut Ui,
    icon: Icon,
    job: egui::text::LayoutJob,
    color: Color32,
    selected: bool,
    icon_color: Option<Color32>,
    room: f32,
) -> egui::Response {
    // Its words name it for screen readers (`bidi::read_in_reading_order`
    // puts Arabic back in reading order).
    let name = job.text.clone();
    let g = ui.fonts_mut(|f| f.layout_job(job));
    let size = Vec2::new(pill_galley_width(&g), pill_height(g.size().y));
    let (rect, resp) = if room > 0.0 {
        // The pill at the reading start of its place, tight around its words.
        let place = Vec2::new(size.x.max(room), size.y);
        let (place, whole) = ui.allocate_exact_size(place, Sense::hover());
        let rect = view::flip(place, Rect::from_min_size(place.min, size));
        (
            rect,
            ui.interact(rect, whole.id.with("pill"), Sense::click()),
        )
    } else {
        ui.allocate_exact_size(size, Sense::click())
    };
    resp.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, &name)
    });
    let v = ui.visuals();
    let pressed = resp.is_pointer_button_down_on();
    let round = CornerRadius::same(radius::ROUND);
    if selected {
        let fill = view::chosen_pill(color, v.dark_mode);
        ui.painter().rect_filled(rect, round, fill);
        if pressed {
            let shade = view::chosen_option_lit(color, true);
            ui.painter().rect_filled(rect, round, shade);
        }
    } else if pressed {
        ui.painter()
            .rect_filled(rect, round, v.widgets.active.weak_bg_fill);
    } else if resp.hovered() {
        ui.painter()
            .rect_filled(rect, round, v.widgets.hovered.weak_bg_fill);
    }
    let icon_color = match icon_color {
        Some(c) => c,
        None if selected => view::text_shade(color, v.dark_mode),
        None => v.text_color(),
    };
    paint_icon_text(
        ui.painter(),
        rect.shrink2(PILL_PAD),
        icon,
        PILL_ICON,
        g,
        icon_color,
    );
    resp
}

/// An icon as an inline widget; in a centred row it sits on the midline.
pub(super) fn glyph(ui: &mut Ui, icon: Icon, size: f32, color: Color32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint(ui.painter(), rect, icon, color);
    resp
}

/// A full-width menu entry with an icon.
pub(super) fn menu_item(ui: &mut Ui, icon: Icon, text: &str) -> egui::Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, menus::ROW), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), text));
    let v = ui.visuals();
    if resp.is_pointer_button_down_on() {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(radius::MEDIUM),
            v.widgets.active.weak_bg_fill,
        );
    } else if resp.hovered() {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(radius::MEDIUM),
            v.widgets.hovered.weak_bg_fill,
        );
    }
    let color = if resp.hovered() {
        v.strong_text_color()
    } else {
        v.text_color()
    };
    paint(
        ui.painter(),
        view::flip(
            rect,
            Rect::from_center_size(
                Pos2::new(rect.left() + menus::ICON_MIDDLE, rect.center().y),
                Vec2::splat(menus::ICON),
            ),
        ),
        icon,
        color,
    );
    let at = view::flip(
        rect,
        Rect::from_min_size(
            Pos2::new(rect.left() + menus::TEXT_AFTER_ICON, rect.center().y),
            Vec2::ZERO,
        ),
    )
    .min;
    view::paint_text(
        ui,
        ui.painter(),
        at,
        view::start_anchor(egui::Align::Center),
        text,
        FontId::proportional(size::BODY),
        color,
    );
    resp
}
#[cfg(test)]
mod tests {
    use super::*;

    /// Each icon draws something, all of it white, so tinting gives it the
    /// tint's colour.
    #[test]
    fn every_icon_draws_in_white() {
        for (uri, bytes) in ALL.into_iter().filter_map(source) {
            let image = egui_extras::image::load_svg_bytes(bytes, &Default::default())
                .unwrap_or_else(|e| panic!("{uri}: {e}"));
            let drawn: Vec<&Color32> = image.pixels().iter().filter(|p| p.a() > 0).collect();
            assert!(!drawn.is_empty(), "{uri} draws nothing");
            let white = drawn.iter().all(|p| p.r() == p.g() && p.g() == p.b());
            assert!(white, "{uri} is not white");
        }
    }

    #[test]
    fn every_logo_draws_and_only_those_in_colour_keep_colours() {
        for kind in ServerKind::ALL {
            let ((uri, bytes), coloured) = logo_source(kind);
            let image = egui_extras::image::load_svg_bytes(bytes, &Default::default())
                .unwrap_or_else(|e| panic!("{uri}: {e}"));
            let drawn: Vec<&Color32> = image.pixels().iter().filter(|p| p.a() > 0).collect();
            assert!(!drawn.is_empty(), "{uri} draws nothing");
            // White shapes keep red, green and blue equal at every edge.
            let white = drawn.iter().all(|p| p.r() == p.g() && p.g() == p.b());
            assert_eq!(!white, coloured, "{uri}");
        }
    }
}
