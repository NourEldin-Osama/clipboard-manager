//! The details pane and the tag editor.

use super::*;

/// Shows a file or folder in the system's file manager.
pub(crate) fn reveal(p: &std::path::Path) -> std::io::Result<()> {
    #[cfg(windows)]
    let started = {
        use std::os::windows::process::CommandExt;
        let norm = p.display().to_string().replace('/', "\\");
        let norm_path = std::path::Path::new(&norm);
        if !norm_path.exists() {
            return Err(std::io::Error::new(std::io::ErrorKind::NotFound, norm));
        }
        let safe = norm.replace('"', "");
        if norm_path.is_dir() {
            std::process::Command::new("explorer")
                .raw_arg(format!("\"{safe}\""))
                .spawn()
        } else {
            std::process::Command::new("explorer")
                .raw_arg(format!("/select,\"{safe}\""))
                .spawn()
        }
    };
    #[cfg(target_os = "macos")]
    let started = std::process::Command::new("open").arg("-R").arg(p).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let started = {
        let dir = if p.is_dir() {
            p
        } else {
            p.parent().unwrap_or(p)
        };
        std::process::Command::new("xdg-open").arg(dir).spawn()
    };
    started.map(|_| ())
}

/// How much of the window's width the details pane takes when it first
/// shows: most clips are short, so the list beside it gets the most room.
const DETAILS_SHARE: f32 = 0.42;

/// The details pane's first width stays in this range: wide enough for its
/// actions row, narrow enough to leave the list most of a wide window.
const DETAILS_FIRST_WIDTH: std::ops::RangeInclusive<f32> = 400.0..=560.0;

/// What the list beside the details keeps at least, also in a window too
/// narrow for both.
const LIST_LEAST_WIDTH: f32 = 320.0;

/// The details pane's name in egui, which keeps the pane's width under it.
const PANE_NAME: &str = "details-pane";

/// Between two tags' pills, across and down.
const TAG_GAP: f32 = 6.0;

/// A tag's remove button in its pill: how big it looks and its cross, the
/// gap before it, and how far past its edge it takes clicks, so its target
/// is 24 points across.
const TAG_REMOVE_BUTTON: f32 = 18.0;
const TAG_REMOVE_CROSS: f32 = 8.0;
const TAG_REMOVE_GAP: f32 = 2.0;
const TAG_REMOVE_REACH: f32 = 3.0;

/// The details pane on the reading-end side of `ui`, beside the list or
/// the grid, with `add` in it. One panel in every view, so it keeps one
/// width; the user can drag its edge, and a double click on the edge gives
/// the pane its first width again, as in VS Code.
pub(super) fn details_panel<R>(
    ui: &mut Ui,
    add: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<R> {
    let panel = if i18n::rtl() {
        egui::Panel::left(PANE_NAME)
    } else {
        egui::Panel::right(PANE_NAME)
    };
    // egui names the edge after the panel, and keeps the width the user
    // dragged to under the panel's name until it is removed.
    let pane = ui.scope_id().with(PANE_NAME);
    let edge = ui.ctx().read_response(pane.with("__resize"));
    if edge.is_some_and(|edge| edge.double_clicked()) {
        ui.ctx().data_mut(|d| d.remove::<egui::PanelState>(pane));
    }
    let (least, most) = (*DETAILS_FIRST_WIDTH.start(), *DETAILS_FIRST_WIDTH.end());
    let window_width = ui.available_width();
    let room = (window_width - LIST_LEAST_WIDTH).max(0.0);
    let first = (window_width * DETAILS_SHARE).clamp(least, most).min(room);
    let fill = ui.visuals().extreme_bg_color;
    panel
        .resizable(true)
        .show_separator_line(false)
        .size_range(least.min(room)..=room)
        .default_size(first)
        .frame(
            Frame::new()
                .inner_margin(Margin::same(space::LARGE as i8))
                .fill(fill),
        )
        .show(ui, |ui| {
            // egui sizes a side panel by what it holds: the pane keeps its
            // width whatever it shows.
            ui.set_min_width(ui.available_width());
            add(ui)
        })
}

/// The least room the content keeps, in a very short window.
const LEAST_CONTENT_HEIGHT: f32 = 48.0;

/// The room for the content's scroll bar in the pane's margin, beside the
/// content: as wide as the bar under the pointer, and a little more.
const SCROLL_BAR_ROOM: f32 = 12.0;

/// The pane's actions row at its top, in one place from item to item;
/// under it the content in a scroll area as tall as the content, up to the
/// room the rest leaves; and right under that what `under` adds (the facts
/// and the tags), so they stay in sight however long the content is. Only
/// the content scrolls. The height of `under` is the last frame's; when it
/// changes, egui lays the frame out again.
fn actions_over_content<T>(
    ui: &mut Ui,
    state: &mut T,
    actions: impl FnOnce(&mut Ui, &mut T),
    content: impl FnOnce(&mut Ui, &mut T),
    under: impl FnOnce(&mut Ui, &mut T),
) {
    actions(ui, state);
    // A gap of 12 under the row, with the one egui leaves after it.
    ui.add_space(space::MEDIUM - ui.spacing().item_spacing.y);
    // What goes under the content, with the gaps around it.
    let height_id = ui.scope_id().with("details-under-height");
    let under_height = ui
        .ctx()
        .data(|d| d.get_temp::<f32>(height_id))
        .unwrap_or_default();
    let room = (ui.available_height() - under_height).max(LEAST_CONTENT_HEIGHT);
    // The scroll bar floats in the pane's margin, beside the content, so it
    // never covers the text: Arabic lines start at the content's edge.
    let width = ui.available_width();
    let at = ui.cursor().min;
    let area = Rect::from_min_size(at, Vec2::new(width + SCROLL_BAR_ROOM, room));
    let mut scroll = ui.new_child(egui::UiBuilder::new().max_rect(area).layout(*ui.layout()));
    egui::ScrollArea::vertical()
        .auto_shrink([false, true])
        .content_margin(Margin {
            left: 0,
            right: SCROLL_BAR_ROOM as i8,
            top: 0,
            bottom: 0,
        })
        .show(&mut scroll, |ui| content(ui, state));
    let shown = Rect::from_min_size(at, Vec2::new(width, scroll.min_rect().height().min(room)));
    ui.advance_cursor_after_rect(shown);
    ui.add_space(space::SMALL);
    ui.scope(|ui| under(ui, state));
    let used = ui.cursor().top() - shown.bottom();
    if (used - under_height).abs() > 0.5 {
        ui.ctx().data_mut(|d| d.insert_temp(height_id, used));
        ui.ctx()
            .request_discard("the details' facts or tags changed height");
    }
}

/// The row of the pane's actions: Back first when `back`, while the
/// details cover the list, then what `add` adds. It is as tall as the
/// buttons from the start, so Back sits on their line. Back's response,
/// when it shows.
fn actions_row(ui: &mut Ui, back: bool, add: impl FnOnce(&mut Ui)) -> Option<egui::Response> {
    row_of(ui, BUTTON_HEIGHT, |ui| {
        let back = back.then(|| {
            let size = Vec2::splat(BACK_BUTTON);
            icon_button_ex(
                ui,
                Icon::Back,
                &t!("details-close"),
                size,
                BACK_ARROW,
                None,
                None,
            )
        });
        add(ui);
        back
    })
}

/// Between two facts of the details, and on a list row's second line.
pub(super) const FACTS_DOT: &str = "·";

/// Facts one after another in reading order, a dot between each two. Each
/// fact is a label of its own, in its own direction, so in Arabic a name
/// and the number of the next fact don't run together. In a wrapped row a
/// fact that doesn't fit starts the next line whole, and no dot starts or
/// ends a line.
fn facts_line(ui: &mut Ui, facts: &[String], color: Color32) {
    let font = FontId::proportional(size::SMALL);
    let dot_width = ui
        .fonts_mut(|f| f.layout_no_wrap(FACTS_DOT.into(), font, color))
        .size()
        .x;
    for (n, fact) in facts.iter().enumerate() {
        if n > 0 {
            let font = FontId::proportional(size::SMALL);
            let fact_width = line_galley(ui, fact, font, color).size().x;
            let needed = dot_width + ui.spacing().item_spacing.x + fact_width;
            if ui.available_size_before_wrap().x < needed {
                ui.end_row();
            } else {
                lbl(ui, FACTS_DOT, size::SMALL, color);
            }
        }
        lbl(ui, fact, size::SMALL, color);
    }
}

/// How big the details show a text: short ones larger, so they read first.
fn content_size(text: &str) -> f32 {
    let (chars, lines) = (text.chars().count(), text.lines().count());
    if chars <= 60 && lines <= 2 {
        size::TITLE
    } else if chars <= 160 && lines <= 4 {
        size::LARGE
    } else {
        size::BODY
    }
}

/// Returns the screen rect of the first byte range in `galley` containing a
/// highlighted background, for auto-scrolling the details pane to a search hit.
fn first_hit_rect(rect: Rect, galley: &egui::Galley) -> Option<Rect> {
    let section = galley
        .job
        .sections
        .iter()
        .find(|s| s.format.background != Color32::TRANSPARENT)?;
    let start_byte = section.byte_range.start.0;
    let char_idx = galley.job.text.get(..start_byte)?.chars().count();
    let ccursor = egui::text::CCursor::new(char_idx);
    let pos = galley.pos_from_cursor(ccursor);
    Some(pos.translate(rect.min.to_vec2()))
}

/// An item's text to read: Arabic wrapped in reading order (not
/// selectable; copy takes all of it) on the side its first letter reads
/// from; other text in lines of about 70 characters on the left, as
/// left-to-right text reads, in Arabic too.
fn reading_text(ui: &mut Ui, text: &str, terms: &[String]) -> Option<Rect> {
    let text_size = content_size(text);
    // The pane's main content, in the strongest text color.
    let color = ui.visuals().strong_text_color();
    let hit = theme::search_hit(ui.visuals().dark_mode);
    if bidi::has_rtl(text) {
        if terms.is_empty() {
            bidi::content(ui, text, FontId::proportional(text_size), color);
            return None;
        }
        return bidi::content_highlighted(
            ui,
            text,
            terms,
            FontId::proportional(text_size),
            color,
            hit,
        );
    }
    let room = ui.available_rect_before_wrap();
    let width = room.width().min(text_size * READING_WIDTH);
    let lines = Rect::from_min_size(room.min, Vec2::new(width, room.height()));
    let builder = egui::UiBuilder::new()
        .max_rect(lines)
        .layout(Layout::top_down(Align::Min));
    ui.scope_builder(builder, |ui| {
        if terms.is_empty() {
            ui.add(
                egui::Label::new(
                    RichText::new(text)
                        .size(text_size)
                        .color(color)
                        .line_height(Some(text_size * 1.6)),
                )
                .selectable(true)
                .wrap(),
            );
            return None;
        }
        let mut job = highlighted(
            text,
            terms,
            FontId::proportional(text_size),
            color,
            (color, hit),
            width,
            usize::MAX,
        );
        for s in &mut job.sections {
            s.format.line_height = Some(text_size * 1.6);
        }
        let galley = ui.fonts_mut(|f| f.layout_job(job.clone()));
        let resp = ui.add(egui::Label::new(job).selectable(true).wrap());
        first_hit_rect(resp.rect, &galley)
    })
    .inner
}

/// How tall the field behind a small picture is at least.
const LEAST_PICTURE_FIELD: f32 = 96.0;

/// How tall the actions at the pane's top are.
pub(super) const BUTTON_HEIGHT: f32 = 34.0;

/// The main button's word is cut no shorter than this.
const LEAST_LABEL: f32 = 60.0;

/// What was picked on the main button or in the menu beside it.
#[derive(Clone, Debug)]
pub(super) enum PutBack {
    AsItIs(Paste),
    Action(MenuAction),
    Combined(Vec<ClipTransform>),
    SavePreset(String, Vec<ClipTransform>),
    DeletePreset(usize),
}

/// Cached live preview computed once whenever the Combine selection or
/// Markdown marks change, avoiding per-frame allocations and line/char scans.
#[derive(Clone)]
struct CombinePreview {
    lines: usize,
    chars: usize,
    snippet: String,
}

/// Persisted Copy ▾ dropdown state: live type-to-filter query, Combine-mode
/// selection + cached preview, and inline Save Preset input.
#[derive(Clone, Default)]
struct CombineState {
    item_id: u64,
    filter: String,
    active: bool,
    selected: Vec<ClipTransform>,
    saving_preset: bool,
    preset_name: String,
    cached_for: Vec<ClipTransform>,
    cached_marks: Option<crate::markdown::Marks>,
    cached_preview: Option<Option<CombinePreview>>,
}

impl CombineState {
    fn fresh(item_id: u64) -> Self {
        Self {
            item_id,
            ..Default::default()
        }
    }

    fn clear_selection(&mut self) {
        self.selected.clear();
        self.saving_preset = false;
        self.preset_name.clear();
        self.cached_for.clear();
        self.cached_preview = None;
    }

    /// Toggles `tr`, automatically replacing any mutually exclusive transform
    /// in the same `conflict_group()` (e.g. UPPERCASE vs lowercase, Tidy vs
    /// Minify JSON, bullet list vs on one line).
    fn toggle(&mut self, tr: ClipTransform) {
        if let Some(pos) = self.selected.iter().position(|&x| x == tr) {
            self.selected.remove(pos);
        } else {
            if let Some(group) = tr.conflict_group() {
                self.selected.retain(|x| x.conflict_group() != Some(group));
            }
            self.selected.push(tr);
        }
        self.cached_preview = None;
    }

    /// Returns the cached combined preview metadata, recomputing only when
    /// selection or Markdown marks changed instead of every 60 fps frame.
    fn preview_for(
        &mut self,
        text: &str,
        marks: &crate::markdown::Marks,
    ) -> Option<&CombinePreview> {
        let stale = self.cached_preview.is_none()
            || self.cached_for != self.selected
            || self.cached_marks != Some(*marks);
        if stale {
            self.cached_for = self.selected.clone();
            self.cached_marks = Some(*marks);
            self.cached_preview = Some(apply_chain(text, &self.selected, marks).map(|out| {
                let lines = out.lines().count().max(1);
                let chars = out.chars().count();
                let snippet = out.lines().take(2).collect::<Vec<_>>().join(" ↵ ");
                CombinePreview {
                    lines,
                    chars,
                    snippet,
                }
            }));
        }
        self.cached_preview.as_ref().and_then(|o| o.as_ref())
    }
}

/// The details' main button: the main way to put the item back, with its
/// key, and an arrow to the other ways, saved presets, type-to-filter palette
/// and grouped contextual actions (`shapes`) with expressive per-action icons.
#[allow(clippy::too_many_arguments)]
pub(super) fn main_button(
    ui: &mut Ui,
    item: &Item,
    ways: &[CopyWay],
    shapes: &[TextShape],
    presets: &[crate::config::CombinePreset],
    can_append: bool,
    marks: &crate::markdown::Marks,
    reserved: f32,
) -> Option<PutBack> {
    let (main, others) = ways.split_first()?;
    let height = BUTTON_HEIGHT;
    let has_menu = !others.is_empty() || !shapes.is_empty();
    let arrow_id = egui::Id::unique("details-more-ways");
    let popup_id = arrow_id.with("menu-popup");
    let state_id = arrow_id.with("combine-state");
    // Consume Ctrl+Enter BEFORE interacting with the main button, arrow button,
    // or any menu row/pill: egui treats Enter as a click on whichever widget
    // currently has keyboard focus (ignoring Ctrl), which would otherwise
    // toggle a focused Combine checkbox before submitting.
    let saved_combine = if has_menu {
        ui.ctx()
            .data(|d| d.get_temp::<CombineState>(state_id))
            .unwrap_or_default()
    } else {
        CombineState::default()
    };
    let ctrl_enter_confirm = has_menu
        && egui::Popup::is_id_open(ui.ctx(), popup_id)
        && saved_combine.item_id == item.id
        && saved_combine.active
        && !saved_combine.saving_preset
        && !saved_combine.selected.is_empty()
        && ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::Enter));
    let arrow_w = if has_menu { 30.0 } else { 0.0 };
    let key_color = theme::button_keys();
    let keys = ui.fonts_mut(|f| {
        f.layout_no_wrap(
            main.keys.clone(),
            FontId::proportional(size::SMALL),
            key_color,
        )
    });
    let gap = ui.spacing().item_spacing.x;
    let room = ui.available_width() - reserved - gap - 8.0 - 28.0 - arrow_w;
    // In a row short of room the key goes first; its tip still names it.
    let keys_w = if main.keys.trim().is_empty() || room - keys.size().x - 10.0 < LEAST_LABEL {
        0.0
    } else {
        keys.size().x + 10.0
    };
    let font = FontId::proportional(size::BODY);
    let room = (room - keys_w).max(LEAST_LABEL);
    let label = one_line(ui, &main.text, &[], font, Color32::WHITE, room);
    let main_w = 14.0 + label.size().x + keys_w + 14.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(main_w + arrow_w, height), Sense::hover());
    // Laid out left to right, then mirrored for Arabic.
    let part = |x: f32, w: f32| {
        flip(
            rect,
            Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(w, height)),
        )
    };
    let main_rect = part(rect.left(), main_w);
    let arrow_rect = part(rect.left() + main_w, arrow_w);
    // Each part rounds only its outer corners.
    let (start, end) = (
        CornerRadius {
            nw: radius::MEDIUM,
            sw: radius::MEDIUM,
            ne: 0,
            se: 0,
        },
        CornerRadius {
            nw: 0,
            sw: 0,
            ne: radius::MEDIUM,
            se: radius::MEDIUM,
        },
    );
    let (main_round, arrow_round) = match (has_menu, i18n::rtl()) {
        (false, _) => (CornerRadius::same(radius::MEDIUM), CornerRadius::ZERO),
        (true, false) => (start, end),
        (true, true) => (end, start),
    };
    let p = ui.painter();
    p.rect_filled(
        rect,
        CornerRadius::same(radius::MEDIUM),
        button_fill(accent()),
    );
    let resp = ui.interact(
        main_rect,
        egui::Id::unique("details-main-button"),
        Sense::click(),
    );
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &main.text));
    let lit = |resp: &egui::Response, round: CornerRadius, at: Rect| {
        if resp.hovered() {
            let pressed = resp.is_pointer_button_down_on();
            let shade = theme::lit(pressed);
            ui.painter().rect_filled(at, round, shade);
        }
    };
    lit(&resp, main_round, main_rect);
    let at = |x: f32, size: Vec2| {
        flip(
            rect,
            Rect::from_min_size(Pos2::new(x, rect.center().y - size.y / 2.0), size),
        )
        .min
    };
    let label_size = label.size();
    ui.painter()
        .galley(at(rect.left() + 14.0, label_size), label, Color32::WHITE);
    if keys_w > 0.0 {
        let x = rect.left() + 14.0 + label_size.x + 10.0;
        ui.painter().galley(at(x, keys.size()), keys, key_color);
    }
    let mut chosen = tip(resp, &hint(&main.text, &main.keys))
        .clicked()
        .then_some(PutBack::AsItIs(main.paste));
    if has_menu {
        let more = t!("details-more-ways");
        let arrow = ui.interact(arrow_rect, arrow_id, Sense::click());
        arrow.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &more));
        lit(&arrow, arrow_round, arrow_rect);
        // A thin line between the two parts.
        let edge = if i18n::rtl() {
            arrow_rect.right()
        } else {
            arrow_rect.left()
        };
        ui.painter().rect_filled(
            Rect::from_center_size(
                Pos2::new(edge, rect.center().y),
                Vec2::new(1.0, height - 14.0),
            ),
            CornerRadius::ZERO,
            theme::on_button(70),
        );
        icons::paint(
            ui.painter(),
            Rect::from_center_size(arrow_rect.center(), Vec2::splat(14.0)),
            Icon::Dropdown,
            Color32::WHITE,
        );
        let arrow = tip(arrow, &more);
        let opened = arrow.clicked();
        // Up from the popup's button at its bottom, whatever its height, so
        // it never covers the keys under it.
        let is_low = rect.center().y > ui.ctx().content_rect().center().y;
        let side = if is_low {
            egui::RectAlign::TOP_START
        } else {
            egui::RectAlign::BOTTOM_START
        };
        let combinable_count = shapes
            .iter()
            .filter(|s| matches!(s.action, MenuAction::Transform(tr) if tr.combinable()))
            .count();
        let can_combine = combinable_count >= 2;
        let mut combine = if opened {
            CombineState::fresh(item.id)
        } else if saved_combine.item_id == item.id {
            saved_combine
        } else {
            CombineState::fresh(item.id)
        };
        egui::Popup::menu(&arrow)
            .id(popup_id)
            .align(side)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                let min_w = if can_combine { 280.0 } else { 248.0 };
                let max_w = ui.ctx().content_rect().width().min(380.0).max(min_w);
                let ways_iter = others.iter().map(|w| (w.text.as_str(), w.keys.as_str()));
                let names_iter = shapes.iter().map(|s| (s.name.as_str(), s.preview.as_str()));
                let width = (menu_width(ui, ways_iter.chain(names_iter)) + space::LARGE)
                    .clamp(min_w, max_w);
                ui.set_width(width);
                ui.spacing_mut().item_spacing.y = menus::ROW_GAP;
                let mut close_now = false;
                let shift_held = ui.input(|i| i.modifiers.shift);
                let dark = ui.visuals().dark_mode;
                let weak = ui.visuals().weak_text_color();

                // Command-palette type-to-filter input when the menu has 6+ entries.
                let show_filter = others.len() + shapes.len() >= 6;
                let filter_id = arrow.id.with("menu-filter");
                let mut filter_enter = false;
                if show_filter {
                    let filter_focused = ui.memory(|m| m.has_focus(filter_id));
                    filter_enter = !combine.active
                        && !combine.filter.trim().is_empty()
                        && filter_focused
                        && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Enter));
                    row(ui, |ui| {
                        let clear_w = if combine.filter.is_empty() {
                            0.0
                        } else {
                            SMALL_CLOSE_BUTTON + space::TINY
                        };
                        let field_w = (width - clear_w - space::SMALL).max(120.0);
                        let f = ui.add(
                            Field::singleline(&mut combine.filter)
                                .id(filter_id)
                                .hint_text(txt(&t!("menu-filter-hint"), size::SMALL, None))
                                .desired_width(field_w)
                                .font(FontId::proportional(size::SMALL)),
                        );
                        set_name(&f, &t!("menu-filter-hint"));
                        if opened {
                            f.request_focus();
                        }
                        if !combine.filter.is_empty()
                            && icon_button_ex(
                                ui,
                                Icon::Close,
                                &t!("search-clear"),
                                Vec2::splat(SMALL_CLOSE_BUTTON),
                                SMALL_CLOSE_CROSS,
                                None,
                                None,
                            )
                            .clicked()
                        {
                            combine.filter.clear();
                        }
                    });
                    ui.add_space(space::TINY);
                }

                // Top Combine toggle header when 2+ combinable transforms apply.
                if can_combine {
                    let toggle_label = t!("combine-toggle");
                    let toggle_fg = text_shade(accent(), dark);
                    let toggle_job = pill_job(&toggle_label, size::SMALL, toggle_fg, None);
                    let toggle_w = icons::pill_width(ui, toggle_job.clone());
                    let hint_lbl = if combine.active {
                        t!("combine-select-hint")
                    } else {
                        t!("combine-shift-hint")
                    };
                    let hint_room = (width - toggle_w - space::LARGE - space::MEDIUM).max(40.0);
                    row(ui, |ui| {
                        ui.add_space(space::SMALL);
                        cut_line(ui, &hint_lbl, hint_room, size::SMALL, weak, Sense::hover());
                        far(ui, |ui| {
                            let icon = if combine.active {
                                Icon::Check
                            } else {
                                Icon::Sparkle
                            };
                            let pill_resp =
                                icons::pill(ui, icon, toggle_job, accent(), combine.active);
                            let edge = if combine.active {
                                chosen_edge(accent())
                            } else {
                                line_color(dark)
                            };
                            ui.painter().rect_stroke(
                                pill_resp.rect,
                                CornerRadius::same(radius::ROUND),
                                Stroke::new(1.0, edge),
                                egui::StrokeKind::Inside,
                            );
                            if pill_resp.clicked() {
                                combine.active = !combine.active;
                                if !combine.active {
                                    combine.clear_selection();
                                }
                            }
                        });
                    });
                    divider(ui);
                }

                let query = combine.filter.trim().to_lowercase();
                let matches_query = |name: &str, preview: &str, group_lbl: &str| -> bool {
                    if query.is_empty() {
                        return true;
                    }
                    name.to_lowercase().contains(&query)
                        || preview.to_lowercase().contains(&query)
                        || group_lbl.to_lowercase().contains(&query)
                };

                // Dynamic max height so the menu never clips inside a short popup.
                let viewport_h = ui.ctx().content_rect().height();
                let filter_extra = if show_filter { 34.0 } else { 0.0 };
                let overhead = filter_extra
                    + if combine.active {
                        if combine.selected.is_empty() {
                            152.0
                        } else if combine.saving_preset {
                            252.0
                        } else {
                            218.0
                        }
                    } else {
                        88.0
                    };
                let scroll_max_h = (viewport_h - overhead).clamp(110.0, 300.0);
                let mut first_filtered_action: Option<PutBack> = None;

                // Scrollable body of copy ways, saved presets + grouped contextual actions.
                egui::ScrollArea::vertical()
                    .id_salt(arrow.id.with("menu-scroll"))
                    .max_height(scroll_max_h)
                    .min_scrolled_height(0.0)
                    .show(ui, |ui| {
                        ui.set_width(width);
                        ui.spacing_mut().item_spacing.y = menus::ROW_GAP;
                        let mut showed_top_section = false;
                        if !combine.active {
                            for way in others {
                                if !matches_query(&way.text, &way.keys, "") {
                                    continue;
                                }
                                showed_top_section = true;
                                if first_filtered_action.is_none() {
                                    first_filtered_action = Some(PutBack::AsItIs(way.paste));
                                }
                                let way_color = theme::paste_way_color(way.paste);
                                if action_menu_row(
                                    ui,
                                    way.paste.icon(),
                                    &way.text,
                                    &way.keys,
                                    way_color,
                                    dark,
                                    true,
                                )
                                .clicked()
                                {
                                    chosen = Some(PutBack::AsItIs(way.paste));
                                    close_now = true;
                                }
                            }
                            if can_append {
                                let append_lbl = t!("item-append-newest");
                                if matches_query(&append_lbl, "", "") {
                                    showed_top_section = true;
                                    if first_filtered_action.is_none() {
                                        first_filtered_action =
                                            Some(PutBack::Action(MenuAction::AppendToNewest));
                                    }
                                    if action_menu_row(
                                        ui,
                                        MenuAction::AppendToNewest.icon(),
                                        &append_lbl,
                                        "",
                                        theme::action_color(MenuAction::AppendToNewest),
                                        dark,
                                        false,
                                    )
                                    .clicked()
                                    {
                                        chosen = Some(PutBack::Action(MenuAction::AppendToNewest));
                                        close_now = true;
                                    }
                                }
                            }
                            // Saved Combine presets (text/link items only).
                            if matches!(item.kind, Kind::Text | Kind::Link) && !presets.is_empty() {
                                let preset_group_lbl = t!("group-presets");
                                let mut header_drawn = false;
                                for (idx, preset) in presets.iter().enumerate() {
                                    let trs: Vec<ClipTransform> = preset
                                        .transforms
                                        .iter()
                                        .filter_map(|id| ClipTransform::from_stable_id(id))
                                        .collect();
                                    if trs.is_empty()
                                        || !matches_query(&preset.name, "", &preset_group_lbl)
                                    {
                                        continue;
                                    }
                                    if !header_drawn {
                                        if showed_top_section {
                                            divider(ui);
                                        }
                                        row(ui, |ui| {
                                            ui.add_space(menus::TEXT_START);
                                            title_lbl(ui, &preset_group_lbl, size::SMALL, weak);
                                        });
                                        header_drawn = true;
                                        showed_top_section = true;
                                    }
                                    if first_filtered_action.is_none() {
                                        first_filtered_action =
                                            Some(PutBack::Combined(trs.clone()));
                                    }
                                    let steps_lbl = t!("preset-steps", count = trs.len());
                                    let row_resp = row(ui, |ui| {
                                        let row_w =
                                            (width - SMALL_CLOSE_BUTTON - space::TINY).max(120.0);
                                        let clicked = ui
                                            .allocate_ui(
                                                Vec2::new(row_w, menus::ROW + space::TINY / 2.0),
                                                |ui| {
                                                    action_menu_row(
                                                        ui,
                                                        Icon::Sparkle,
                                                        &preset.name,
                                                        &steps_lbl,
                                                        AMBER,
                                                        dark,
                                                        false,
                                                    )
                                                    .clicked()
                                                },
                                            )
                                            .inner;
                                        let del = icon_button_ex(
                                            ui,
                                            Icon::Close,
                                            &t!("preset-delete"),
                                            Vec2::splat(SMALL_CLOSE_BUTTON),
                                            SMALL_CLOSE_CROSS,
                                            None,
                                            None,
                                        )
                                        .clicked();
                                        (clicked, del)
                                    });
                                    if row_resp.1 {
                                        chosen = Some(PutBack::DeletePreset(idx));
                                    } else if row_resp.0 {
                                        chosen = Some(PutBack::Combined(trs));
                                        close_now = true;
                                    }
                                }
                            }
                            if showed_top_section && !shapes.is_empty() {
                                divider(ui);
                            }
                        }
                        let mut last_group: Option<ShapeGroup> = None;
                        let mut any_shown = showed_top_section;
                        for shape in shapes {
                            let combinable_tr = match shape.action {
                                MenuAction::Transform(tr) if tr.combinable() => Some(tr),
                                _ => None,
                            };
                            if combine.active && combinable_tr.is_none() {
                                continue;
                            }
                            let group_lbl = shape.group.label();
                            if !matches_query(&shape.name, &shape.preview, &group_lbl) {
                                continue;
                            }
                            any_shown = true;
                            let act_color = theme::action_color(shape.action);
                            if last_group != Some(shape.group) {
                                if last_group.is_some() {
                                    divider(ui);
                                }
                                row(ui, |ui| {
                                    ui.add_space(menus::TEXT_START);
                                    title_lbl(ui, &group_lbl, size::SMALL, weak);
                                });
                                last_group = Some(shape.group);
                            }
                            if combine.active {
                                if let Some(tr) = combinable_tr {
                                    let picked = combine.selected.contains(&tr);
                                    if combine_row(
                                        ui,
                                        tr,
                                        &shape.name,
                                        &shape.preview,
                                        picked,
                                        act_color,
                                        dark,
                                    )
                                    .clicked()
                                    {
                                        combine.toggle(tr);
                                    }
                                    continue;
                                }
                            }
                            if first_filtered_action.is_none() {
                                first_filtered_action = Some(PutBack::Action(shape.action));
                            }
                            if action_menu_row(
                                ui,
                                shape.action.icon(),
                                &shape.name,
                                &shape.preview,
                                act_color,
                                dark,
                                false,
                            )
                            .clicked()
                            {
                                if can_combine && shift_held {
                                    if let Some(tr) = combinable_tr {
                                        combine.active = true;
                                        combine.toggle(tr);
                                        continue;
                                    }
                                }
                                chosen = Some(PutBack::Action(shape.action));
                                close_now = true;
                            }
                        }
                        if !any_shown && !query.is_empty() {
                            row(ui, |ui| {
                                ui.add_space(menus::TEXT_START);
                                lbl(ui, &t!("menu-filter-empty"), size::SMALL, weak);
                            });
                        }
                    });
                if filter_enter && chosen.is_none() {
                    if let Some(first) = first_filtered_action {
                        chosen = Some(first);
                        close_now = true;
                    }
                }

                // Live preview footer when Combine mode is active.
                if combine.active {
                    divider(ui);
                    let count = combine.selected.len();
                    let has_valid_preview = if count > 0 {
                        let preview = combine.preview_for(&item.text, marks);
                        let valid = preview.is_some();
                        let frame_bg = chosen_pill(accent(), dark);
                        Frame::new()
                            .fill(frame_bg)
                            .stroke(Stroke::new(1.0, chosen_edge(accent())))
                            .corner_radius(CornerRadius::same(radius::MEDIUM))
                            .inner_margin(Margin::symmetric(space::SMALL as i8, space::TINY as i8))
                            .show(ui, |ui| {
                                ui.set_width((width - space::LARGE).max(120.0));
                                if let Some(preview) = preview {
                                    row(ui, |ui| {
                                        title_lbl(
                                            ui,
                                            &t!("combine-live-preview"),
                                            size::SMALL,
                                            text_shade(accent(), dark),
                                        );
                                        far(ui, |ui| {
                                            let stats = t!(
                                                "combine-stats",
                                                lines =
                                                    t!("item-shape-lines", count = preview.lines),
                                                chars =
                                                    t!("details-characters", count = preview.chars)
                                            );
                                            lbl(ui, &stats, size::SMALL, weak);
                                        });
                                    });
                                    let room = ui.available_width();
                                    cut_line(
                                        ui,
                                        &preview.snippet,
                                        room,
                                        size::SMALL,
                                        ui.visuals().text_color(),
                                        Sense::hover(),
                                    );
                                } else {
                                    lbl(
                                        ui,
                                        &t!("combine-empty-result"),
                                        size::SMALL,
                                        text_shade(AMBER, dark),
                                    );
                                }
                            });
                        ui.add_space(space::TINY);
                        valid
                    } else {
                        false
                    };
                    let enabled = count > 0 && has_valid_preview;
                    if combine.saving_preset && count >= 2 {
                        let preset_id = arrow.id.with("preset-name");
                        let preset_enter = ui.memory(|m| m.has_focus(preset_id))
                            && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Enter));
                        row(ui, |ui| {
                            let name_w = (width - 96.0).max(100.0);
                            let f = ui.add(
                                Field::singleline(&mut combine.preset_name)
                                    .id(preset_id)
                                    .hint_text(txt(&t!("preset-name-hint"), size::SMALL, None))
                                    .desired_width(name_w)
                                    .font(FontId::proportional(size::SMALL)),
                            );
                            set_name(&f, &t!("preset-name-hint"));
                            let can_save = !combine.preset_name.trim().is_empty();
                            let save_clicked = ui
                                .add_enabled(
                                    can_save,
                                    egui::Button::new(txt(
                                        &t!("details-save"),
                                        size::SMALL,
                                        Some(Color32::WHITE),
                                    ))
                                    .fill(button_fill(accent()))
                                    .corner_radius(CornerRadius::same(radius::MEDIUM)),
                                )
                                .clicked();
                            if can_save && (save_clicked || preset_enter) {
                                chosen = Some(PutBack::SavePreset(
                                    combine.preset_name.trim().to_string(),
                                    combine.selected.clone(),
                                ));
                                combine.saving_preset = false;
                                combine.preset_name.clear();
                            }
                        });
                        ui.add_space(space::TINY);
                    }
                    row(ui, |ui| {
                        let confirm_lbl = if main.paste == Paste::Yes {
                            t!("combine-paste-result", count = count)
                        } else {
                            t!("combine-copy-result", count = count)
                        };
                        let btn = ui.add_enabled(
                            enabled,
                            egui::Button::new(txt(
                                &confirm_lbl,
                                size::CONTROL,
                                Some(Color32::WHITE),
                            ))
                            .fill(button_fill(accent()))
                            .corner_radius(CornerRadius::same(radius::MEDIUM)),
                        );
                        if btn.clicked() || (enabled && ctrl_enter_confirm) {
                            chosen = Some(PutBack::Combined(combine.selected.clone()));
                            combine.active = false;
                            combine.clear_selection();
                            close_now = true;
                        }
                        if count >= 2
                            && has_valid_preview
                            && ui
                                .add(
                                    egui::Button::new(txt(
                                        &t!("combine-save-preset"),
                                        size::CONTROL,
                                        None,
                                    ))
                                    .corner_radius(CornerRadius::same(radius::MEDIUM)),
                                )
                                .clicked()
                        {
                            combine.saving_preset = !combine.saving_preset;
                        }
                        if count > 0
                            && ui
                                .add(
                                    egui::Button::new(txt(
                                        &t!("combine-reset"),
                                        size::CONTROL,
                                        None,
                                    ))
                                    .corner_radius(CornerRadius::same(radius::MEDIUM)),
                                )
                                .clicked()
                        {
                            combine.clear_selection();
                        }
                    });
                }

                ui.ctx().data_mut(|d| d.insert_temp(state_id, combine));
                if close_now {
                    ui.close();
                }
            });
    }
    chosen
}

/// A contextual action row in the Copy ▾ dropdown: a semantic colored 22×22
/// icon badge, cleanly truncated label, and a soft rounded preview chip (or
/// quiet shortcut label) that never overlaps the title.
fn action_menu_row(
    ui: &mut Ui,
    icon: Icon,
    name: &str,
    preview: &str,
    color: Color32,
    dark: bool,
    is_shortcut: bool,
) -> egui::Response {
    let row_h = menus::ROW + space::TINY / 2.0;
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), row_h), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let v = ui.visuals();
    let active = resp.hovered() || resp.has_focus();
    let round = CornerRadius::same(radius::MEDIUM);
    if resp.is_pointer_button_down_on() {
        ui.painter()
            .rect_filled(rect, round, chosen_pill(color, dark));
    } else if active {
        ui.painter()
            .rect_filled(rect, round, selected_row(color, dark));
    }

    // 22x22 softly tinted expressive icon tile at the reading start.
    let badge_side = menus::ICON + space::TINY + 2.0;
    let badge_rect = flip(
        rect,
        Rect::from_center_size(
            Pos2::new(rect.left() + menus::ICON_MIDDLE, rect.center().y),
            Vec2::splat(badge_side),
        ),
    );
    let shade = tag_shade(color, dark);
    ui.painter().rect_filled(
        badge_rect,
        CornerRadius::same(radius::SMALL),
        faint_tint(color),
    );
    icons::paint(
        ui.painter(),
        Rect::from_center_size(badge_rect.center(), Vec2::splat(14.0)),
        icon,
        shade,
    );

    // Paint preview badge or shortcut at the far end first so the title gets
    // the exact remaining room and never overlaps.
    let preview_reserved = if !preview.is_empty() {
        let max_preview_w = (rect.width() * 0.40).min(126.0);
        let p_font = FontId::proportional(size::SMALL);
        let p_color = v.weak_text_color();
        let g = one_line(ui, preview, &[], p_font, p_color, max_preview_w);
        let g_size = g.size();
        if is_shortcut {
            let text_rect = flip(
                rect,
                Rect::from_min_size(
                    Pos2::new(
                        rect.right() - menus::TEXT_START - g_size.x,
                        rect.center().y - g_size.y / 2.0,
                    ),
                    g_size,
                ),
            );
            ui.painter().galley(text_rect.min, g, p_color);
            g_size.x + space::SMALL
        } else {
            let chip_w = g_size.x + space::SMALL + space::TINY;
            let chip_h = g_size.y + space::TINY;
            let chip_rect = flip(
                rect,
                Rect::from_min_size(
                    Pos2::new(
                        rect.right() - menus::TEXT_START - chip_w,
                        rect.center().y - chip_h / 2.0,
                    ),
                    Vec2::new(chip_w, chip_h),
                ),
            );
            ui.painter().rect_filled(
                chip_rect,
                CornerRadius::same(radius::SMALL),
                note_fill(dark),
            );
            let gx = chip_rect.center().x - g_size.x / 2.0;
            let gy = chip_rect.center().y - g_size.y / 2.0;
            ui.painter().galley(Pos2::new(gx, gy), g, p_color);
            chip_w + space::SMALL
        }
    } else {
        0.0
    };

    let text_start_x = menus::ICON_MIDDLE + badge_side / 2.0 + space::SMALL;
    let title_room = (rect.width() - text_start_x - preview_reserved - menus::TEXT_START).max(40.0);
    let title_color = if active {
        v.strong_text_color()
    } else {
        v.text_color()
    };
    let title_g = one_line(
        ui,
        name,
        &[],
        FontId::proportional(size::BODY),
        title_color,
        title_room,
    );
    let title_size = title_g.size();
    let title_rect = flip(
        rect,
        Rect::from_min_size(
            Pos2::new(
                rect.left() + text_start_x,
                rect.center().y - title_size.y / 2.0,
            ),
            title_size,
        ),
    );
    ui.painter().galley(title_rect.min, title_g, title_color);

    if !preview.is_empty() && !is_shortcut {
        tip(resp, preview)
    } else {
        resp
    }
}

/// One selectable transform row inside Combine mode: semantic-colored checkbox
/// on the reading start, truncated title, and non-overlapping preview chip.
fn combine_row(
    ui: &mut Ui,
    tr: ClipTransform,
    name: &str,
    preview: &str,
    selected: bool,
    color: Color32,
    dark: bool,
) -> egui::Response {
    let row_h = menus::ROW + space::TINY / 2.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), row_h), Sense::hover());
    let resp = ui.interact(rect, egui::Id::unique(("combine-row", tr)), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, selected, name));
    let v = ui.visuals();
    let active = resp.hovered() || resp.has_focus();
    let round = CornerRadius::same(radius::MEDIUM);
    if selected {
        ui.painter()
            .rect_filled(rect, round, chosen_pill(color, dark));
    } else if active {
        ui.painter()
            .rect_filled(rect, round, selected_row(color, dark));
    }
    let shade = tag_shade(color, dark);
    let box_rect = flip(
        rect,
        Rect::from_center_size(
            Pos2::new(rect.left() + menus::ICON_MIDDLE, rect.center().y),
            Vec2::splat(16.0),
        ),
    );
    if selected {
        ui.painter()
            .rect_filled(box_rect, CornerRadius::same(radius::SMALL), color);
        icons::paint(
            ui.painter(),
            box_rect.shrink(2.0),
            Icon::Check,
            Color32::WHITE,
        );
    } else {
        ui.painter().rect_stroke(
            box_rect,
            CornerRadius::same(radius::SMALL),
            Stroke::new(1.4, chosen_edge(color)),
            egui::StrokeKind::Inside,
        );
    }

    let preview_reserved = if !preview.is_empty() {
        let max_preview_w = (rect.width() * 0.38).min(118.0);
        let p_font = FontId::proportional(size::SMALL);
        let p_color = v.weak_text_color();
        let g = one_line(ui, preview, &[], p_font, p_color, max_preview_w);
        let g_size = g.size();
        let chip_w = g_size.x + space::SMALL + space::TINY;
        let chip_h = g_size.y + space::TINY;
        let chip_rect = flip(
            rect,
            Rect::from_min_size(
                Pos2::new(
                    rect.right() - menus::TEXT_START - chip_w,
                    rect.center().y - chip_h / 2.0,
                ),
                Vec2::new(chip_w, chip_h),
            ),
        );
        ui.painter().rect_filled(
            chip_rect,
            CornerRadius::same(radius::SMALL),
            note_fill(dark),
        );
        let gx = chip_rect.center().x - g_size.x / 2.0;
        let gy = chip_rect.center().y - g_size.y / 2.0;
        ui.painter().galley(Pos2::new(gx, gy), g, p_color);
        chip_w + space::SMALL
    } else {
        0.0
    };

    let text_color = if selected {
        shade
    } else if active {
        v.strong_text_color()
    } else {
        v.text_color()
    };
    let title_room =
        (rect.width() - menus::TEXT_AFTER_ICON - preview_reserved - menus::TEXT_START).max(40.0);
    let title_g = one_line(
        ui,
        name,
        &[],
        FontId::proportional(size::BODY),
        text_color,
        title_room,
    );
    let title_size = title_g.size();
    let title_rect = flip(
        rect,
        Rect::from_min_size(
            Pos2::new(
                rect.left() + menus::TEXT_AFTER_ICON,
                rect.center().y - title_size.y / 2.0,
            ),
            title_size,
        ),
    );
    ui.painter().galley(title_rect.min, title_g, text_color);
    resp
}

/// A pill that adds something, with a thin outline, so it reads as a button
/// under the facts.
fn outlined_pill(ui: &mut Ui, job: egui::text::LayoutJob) -> egui::Response {
    let pill = icons::pill(ui, Icon::Add, job, accent(), false);
    ui.painter().rect_stroke(
        pill.rect,
        CornerRadius::same(radius::ROUND),
        Stroke::new(1.0, line_color(ui.visuals().dark_mode)),
        egui::StrokeKind::Inside,
    );
    pill
}

fn name_field_id(id: u64) -> egui::Id {
    egui::Id::unique(("item-name", id))
}

/// An item's name as the title over its content, on the side it is written
/// from.
fn name_heading(ui: &mut Ui, name: &str, color: Color32) {
    let font = semibold(size::LARGE);
    if bidi::has_rtl(name) {
        bidi::content(ui, name, font, color);
        return;
    }
    ui.with_layout(Layout::top_down(Align::Min), |ui| {
        let text = RichText::new(name).font(font).color(color);
        ui.add(egui::Label::new(text).wrap());
    });
}

impl App {
    /// Opens the tag field of an item in the details pane.
    pub(super) fn start_tagging(&mut self, id: u64) {
        self.list.selected = Some(id);
        self.tag_input = Some((id, String::new()));
        self.tag_focus = true;
        self.details_open = true;
    }

    /// Asks where to save an image item, and saves it there as PNG.
    pub(super) fn save_image_as(&mut self, it: &Item) {
        if let (Some(src), Some(dst)) = (
            &it.image,
            rfd::FileDialog::new()
                .add_filter("PNG", &["png"])
                .add_filter("JPEG", &["jpg", "jpeg"])
                .add_filter("WebP", &["webp"])
                .set_file_name(format!("clip-{}.png", it.id))
                .save_file(),
        ) {
            let images = &self.library.store().images;
            let res = images.open(it.id, src).and_then(|img| {
                let is_jpg = dst
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "jpg" | "jpeg"));
                if is_jpg {
                    crate::app::text_shapes::flatten_rgba_to_rgb(&img).save(&dst)?;
                } else {
                    img.save(&dst)?;
                }
                Ok(())
            });
            if let Err(e) = res {
                self.set_error(log_error!("error-saving-image", error = e.to_string()));
            }
        }
        self.after_dialog();
    }

    /// Opens an image item in Windows' Photos app: a PNG copy is written in
    /// the background, then Photos opens it.
    #[cfg(windows)]
    pub(super) fn open_in_photos(&mut self, it: &Item) {
        let Some(stored) = it.image.clone() else {
            return;
        };
        let (images, id) = (self.library.store().images.clone(), it.id);
        self.background.run(move || {
            let copy = crate::app::photos::write_copy(&images, id, &stored);
            Done::CopiedForPhotos(copy.map_err(|e| format!("{e:#}")))
        });
    }

    /// Shows a file or folder in the system's file manager.
    pub(in crate::app) fn show_in_folder(&mut self, place: &std::path::Path) {
        if let Err(e) = reveal(place) {
            self.set_error(log_error!("error-opening-folder", error = e.to_string()));
        }
    }

    /// Tag pills with remove buttons, then an input for adding more.
    pub(super) fn tag_editor(&mut self, ui: &mut Ui, it: &Item) {
        let mut remove: Option<String> = None;
        let mut add: Option<String> = None;
        let mut filter: Option<String> = None;
        let mut close_input = false;
        let mut add_name = false;
        row_wrapped(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(TAG_GAP);
            // The remove button at the pill's end, on the left in Arabic.
            let (start, end) = (pill_room::SMALL.x as i8, space::TINY as i8);
            let (left, right) = if i18n::rtl() {
                (end, start)
            } else {
                (start, end)
            };
            for t in &it.tags {
                let c = tag_color(t);
                let shade = tag_shade(c, ui.visuals().dark_mode);
                Frame::new()
                    .fill(chip_fill(c, ui.visuals().dark_mode))
                    .corner_radius(CornerRadius::same(radius::ROUND))
                    .inner_margin(Margin {
                        left,
                        right,
                        top: pill_room::SMALL.y as i8,
                        bottom: pill_room::SMALL.y as i8,
                    })
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.x = TAG_REMOVE_GAP;
                        if tip(
                            ui.add(
                                egui::Label::new(txt(
                                    &t!("tags-chip", tag = t.as_str()),
                                    size::SMALL,
                                    Some(shade),
                                ))
                                .sense(Sense::click()),
                            ),
                            &t!("details-only-this-tag"),
                        )
                        .clicked()
                        {
                            filter = Some(t.clone());
                        }
                        if icons::reaching_button(
                            ui,
                            egui::Id::unique(("remove-tag", it.id, t)),
                            (Icon::Close, TAG_REMOVE_CROSS),
                            &t!("details-remove-tag"),
                            (TAG_REMOVE_BUTTON, TAG_REMOVE_REACH),
                            Some(shade),
                        )
                        .clicked()
                        {
                            remove = Some(t.clone());
                        }
                    });
            }
            let editing = self.tag_input.as_ref().is_some_and(|(id, _)| *id == it.id);
            if editing {
                let known = self.library.all_tags();
                let id = egui::Id::unique(("tag-input", it.id));
                // Read Enter while the field still has focus: egui reports the
                // lost focus a frame later, when the key is no longer "pressed".
                let enter =
                    ui.memory(|m| m.has_focus(id)) && ui.input(|i| i.key_pressed(Key::Enter));
                let (_, text) = self.tag_input.as_mut().unwrap();
                let r = ui.add(
                    Field::singleline(text)
                        .id(id)
                        .hint_text(txt(&t!("details-tag-hint"), size::CONTROL, None))
                        .desired_width(150.0)
                        .font(FontId::proportional(size::CONTROL)),
                );
                set_name(&r, &t!("details-tag-hint"));
                if std::mem::take(&mut self.tag_focus) || enter {
                    r.request_focus();
                }
                // Existing tags that start with what's typed, one click to add.
                let typed = crate::search::normalize(text.trim().trim_start_matches('#'));
                if enter {
                    // Enter adds and keeps the field open for the next tag.
                    add = Some(std::mem::take(text));
                }
                let lost_focus = !enter && r.lost_focus();
                let mut on_suggestion = false;
                let mut suggestions = known
                    .iter()
                    .filter(|(k, _)| {
                        !it.has_tag(k)
                            && (typed.is_empty() || crate::search::normalize(k).starts_with(&typed))
                    })
                    .take(5)
                    .peekable();
                if suggestions.peek().is_some() {
                    for (k, _) in suggestions {
                        let button = ui.add(
                            egui::Button::new(txt(
                                &t!("tags-add-one", tag = k.as_str()),
                                size::SMALL,
                                Some(tag_shade(tag_color(k), ui.visuals().dark_mode)),
                            ))
                            .frame_when_inactive(false),
                        );
                        // egui takes the focus from the field when the mouse
                        // is pressed, before the button's click on release.
                        on_suggestion |= button.contains_pointer();
                        if button.clicked() {
                            add = Some(k.clone());
                            text.clear();
                            self.tag_focus = true;
                        }
                    }
                }
                if lost_focus && !on_suggestion {
                    // Clicking away keeps what was typed and closes the field.
                    add = Some(std::mem::take(text));
                    close_input = true;
                }
            } else {
                let job = pill_job(
                    &if it.tags.is_empty() {
                        t!("details-add-tag")
                    } else {
                        t!("details-tag")
                    },
                    size::SMALL,
                    ui.visuals().weak_text_color(),
                    None,
                );
                let pill = outlined_pill(ui, job);
                if tip(pill, &hint(&t!("details-add-tag-tip"), &self.cfg.keys.tag)).clicked() {
                    self.tag_input = Some((it.id, String::new()));
                    self.tag_focus = true;
                }
            }
            // The name an item has shows over its content; one without says
            // here that it can have one.
            let is_naming = self.name_input.as_ref().is_some_and(|(id, _)| *id == it.id);
            if it.name.is_none() && !is_naming {
                let weak = ui.visuals().weak_text_color();
                let job = pill_job(&t!("details-add-name"), size::SMALL, weak, None);
                let pill = outlined_pill(ui, job);
                add_name = tip(pill, &hint(&t!("details-add-name-tip"), "F2")).clicked();
            }
        });
        if add_name {
            self.start_naming(it.id, false);
        }
        if close_input {
            self.tag_input = None;
        }
        if let Some(t) = remove {
            self.run(Command::RemoveTag(it.id, t));
        }
        if let Some(t) = add {
            self.run(Command::AddTags(it.id, t));
        }
        if let Some(t) = filter {
            self.list.tag_filter = Some(t);
            self.dirty = true;
        }
    }

    /// The selected item in full. `closeable` when it is a side pane in Grid or
    /// List view, which gets a back button.
    pub(super) fn details(&mut self, ui: &mut Ui, closeable: bool) {
        let Some(it) = self
            .list
            .selected
            .and_then(|id| self.library.get(id))
            .cloned()
        else {
            self.empty_details(ui);
            return;
        };
        // At the top what you can do with it, after Back while the details
        // cover the list; under that the copied content, and right under
        // it one line of facts and the tags.
        actions_over_content(
            ui,
            self,
            |ui, app| app.details_actions(ui, &it, closeable),
            |ui, app| app.details_content(ui, &it, false),
            |ui, app| app.facts_and_tags(ui, &it),
        );
    }

    /// The copied content, as its kind shows it. Reused by the quick popup's
    /// live preview pane, `in_popup`.
    pub(super) fn details_content(&mut self, ui: &mut Ui, it: &Item, in_popup: bool) {
        self.name_line(ui, it);
        if self
            .editing_clip
            .as_ref()
            .is_some_and(|(id, _)| *id == it.id)
        {
            self.inline_clip_editor(ui, it.id);
            return;
        }
        let (parsed_text, terms) = {
            self.list.sync_query();
            (
                self.list.parsed_query().text.clone(),
                self.list.search_terms().to_vec(),
            )
        };
        // The popup marks the words found; how many there are stays with the
        // full window.
        if !terms.is_empty() && !in_popup {
            let haystack = match it.kind {
                Kind::Image => it.ocr.as_deref().unwrap_or(""),
                _ => it.text.as_ref(),
            };
            let match_count = crate::search::find_words(haystack, &terms).len();
            if match_count > 0 {
                row(ui, |ui| {
                    icons::chip(
                        ui,
                        Icon::Search,
                        &t!("details-matches", count = match_count),
                        AMBER,
                    );
                });
                ui.add_space(space::TINY);
            }
        }
        let first_hit = match it.kind {
            Kind::Image => self.image_details(ui, it, &terms),
            Kind::Files => {
                // Checked once per item: the pane draws every frame,
                // and a path on an unreachable drive can take seconds.
                if self
                    .media
                    .folders_of
                    .as_ref()
                    .is_none_or(|(id, _)| *id != it.id)
                {
                    let folders = it
                        .text
                        .lines()
                        .map(|l| std::path::Path::new(l).is_dir())
                        .collect();
                    self.media.folders_of = Some((it.id, folders));
                }
                let folders = self
                    .media
                    .folders_of
                    .as_ref()
                    .map(|(_, f)| f.clone())
                    .unwrap_or_default();
                for (index, line) in it.text.lines().enumerate() {
                    let p = PathBuf::from(line);
                    let is_folder = folders.get(index).copied().unwrap_or(false);
                    row(ui, |ui| {
                        icons::glyph(
                            ui,
                            if is_folder { Icon::Folder } else { Icon::File },
                            15.0,
                            ui.visuals().text_color(),
                        );
                        let name = p
                            .file_name()
                            .map(|f| f.to_string_lossy().into_owned())
                            .unwrap_or_else(|| line.to_string());
                        let parent = p
                            .parent()
                            .map(|x| x.display().to_string())
                            .unwrap_or_default();
                        // A long name is cut so its folder still shows; the
                        // folder gets at most half the row.
                        let width_of = |ui: &Ui, text: &str, size: f32| {
                            let font = FontId::proportional(size);
                            ui.fonts_mut(|f| {
                                f.layout_no_wrap(text.to_string(), font, Color32::WHITE)
                            })
                            .size()
                            .x
                        };
                        let gap = ui.spacing().item_spacing.x;
                        let room = ui.available_width();
                        let parent_width = width_of(ui, &parent, size::SMALL).min(room / 2.0);
                        let name_room = (room - parent_width - gap).max(0.0);
                        let name_cut = width_of(ui, &name, size::BODY) > name_room;
                        let link_color = ui.visuals().hyperlink_color;
                        let link =
                            cut_line(ui, &name, name_room, size::BODY, link_color, Sense::click())
                                .on_hover_cursor(egui::CursorIcon::PointingHand);
                        // A cut name shows whole under the pointer instead.
                        let link = if name_cut { link } else { tip(link, line) };
                        if link.clicked() {
                            if let Err(e) = reveal(&p) {
                                self.set_error(log_error!(
                                    "error-opening-folder",
                                    error = e.to_string()
                                ));
                            }
                        }
                        let weak = ui.visuals().weak_text_color();
                        let parent_room = ui.available_width();
                        cut_line(ui, &parent, parent_room, size::SMALL, weak, Sense::hover());
                    });
                }
                None
            }
            Kind::Link => {
                ui.hyperlink_to(
                    RichText::new(crate::net::readable_url(it.text.trim())).size(size::LARGE),
                    it.text.trim(),
                );
                None
            }
            Kind::Text => {
                if let Some(color) = color_in(&it.text) {
                    let other_raw = color_other_way(&it.text, color);
                    let value = bidi::isolate(&other_raw);
                    let line = t!("item-color", value = value.clone());
                    let copy_color = row_wrapped(ui, |ui| {
                        let (swatch, _) = ui.allocate_exact_size(Vec2::splat(48.0), Sense::hover());
                        let edge = ui.visuals().weak_text_color().gamma_multiply(0.3);
                        ui.painter()
                            .rect_filled(swatch, CornerRadius::same(radius::MEDIUM), color);
                        ui.painter().rect_stroke(
                            swatch,
                            CornerRadius::same(radius::MEDIUM),
                            Stroke::new(1.0, edge),
                            egui::StrokeKind::Inside,
                        );
                        lbl(ui, &line, size::BODY, ui.visuals().text_color());
                        let label = t!("details-copy-color", value = value);
                        let job = pill_job(&label, size::SMALL, ui.visuals().text_color(), None);
                        icons::pill(ui, Icon::Copy, job, accent(), false).clicked()
                    });
                    if copy_color {
                        self.run(Command::CopyText(other_raw));
                    }
                    ui.add_space(space::SMALL);
                }
                // Code in its colors once they are ready (D95), plain
                // meanwhile.
                let code = self.detail_text(it).monospace && self.cfg.code_colors;
                let colored = if code { self.code_colors.of(it) } else { None };
                let d = self.detail_text(it);
                if d.monospace {
                    let code_bg = ui.visuals().panel_fill;
                    let lang_label = crate::code_colors::language_label(&it.text);
                    Frame::new()
                        .fill(code_bg)
                        .corner_radius(CornerRadius::same(radius::MEDIUM))
                        .inner_margin(Margin::same(space::MEDIUM as i8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            if let Some(lang) = lang_label {
                                row(ui, |ui| {
                                    icons::chip(ui, Icon::Code, lang, kind_color(Kind::Text));
                                    let lines_text =
                                        t!("details-code-lines", count = it.text.lines().count());
                                    lbl(
                                        ui,
                                        &lines_text,
                                        size::SMALL,
                                        ui.visuals().weak_text_color(),
                                    );
                                });
                                ui.add_space(space::TINY);
                            }
                            let v = ui.visuals();
                            let font = FontId::monospace(size::CONTROL);
                            if !terms.is_empty() {
                                let mut job = highlighted(
                                    &d.shown,
                                    &terms,
                                    font,
                                    v.text_color(),
                                    (v.strong_text_color(), theme::search_hit(v.dark_mode)),
                                    f32::INFINITY,
                                    usize::MAX,
                                );
                                if let Some(colored) = &colored {
                                    color_job(&mut job, colored, v.dark_mode);
                                }
                                let galley = ui.fonts_mut(|f| f.layout_job(job.clone()));
                                let resp = ui.add(egui::Label::new(job).selectable(true));
                                first_hit_rect(resp.rect, &galley)
                            } else {
                                let text: egui::WidgetText = match &colored {
                                    Some(colored) => {
                                        code_job(colored, font, v.text_color(), v.dark_mode).into()
                                    }
                                    None => RichText::new(d.shown.as_str())
                                        .monospace()
                                        .size(size::CONTROL)
                                        .into(),
                                };
                                ui.add(egui::Label::new(text).selectable(true));
                                None
                            }
                        })
                        .inner
                } else {
                    // The text itself, the pane's main content, lined up with
                    // the facts under it; a box around it read as a field.
                    Frame::new()
                        .inner_margin(Margin::symmetric(0, space::TINY as i8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            reading_text(ui, &d.shown, &terms)
                        })
                        .inner
                }
            }
        };
        if terms.is_empty() {
            self.details_scroll_key = None;
        } else if let Some(hit_rect) = first_hit {
            let key = (it.id, parsed_text);
            if self.details_scroll_key.as_ref() != Some(&key) {
                self.details_scroll_key = Some(key);
                ui.scroll_to_rect(hit_rect, Some(egui::Align::Center));
            }
        }
    }

    /// Opens the field that names an item over its content, in the popup's
    /// preview or the details pane.
    pub(super) fn start_naming(&mut self, id: u64, in_popup: bool) {
        let Some(it) = self.library.get(id) else {
            return;
        };
        let name = it.name.clone().unwrap_or_default();
        self.list.selected = Some(id);
        self.tag_input = None;
        self.editing_clip = None;
        self.name_input = Some((id, name));
        self.name_focus = true;
        if !in_popup {
            self.details_open = true;
        }
    }

    /// An item's name over its content, or the field that gives it one.
    fn name_line(&mut self, ui: &mut Ui, it: &Item) {
        let naming = self.name_input.as_ref().is_some_and(|(id, _)| *id == it.id);
        if !naming {
            if let Some(name) = &it.name {
                let color = ui.visuals().strong_text_color();
                name_heading(ui, name, color);
                ui.add_space(space::SMALL);
            }
            return;
        }
        let field_id = name_field_id(it.id);
        // Read Enter while the field still has focus, as the tag field does.
        let enter = ui.memory(|m| m.has_focus(field_id)) && ui.input(|i| i.key_pressed(Key::Enter));
        let Some((_, name)) = self.name_input.as_mut() else {
            return;
        };
        let field = ui.add(
            Field::singleline(name)
                .id(field_id)
                .hint_text(txt(&t!("item-name-hint"), size::BODY, None))
                .align(start_anchor(Align::Center))
                .desired_width(ui.available_width())
                .font(FontId::proportional(size::BODY)),
        );
        set_name(&field, &t!("item-name"));
        if self.name_focus && field.has_focus() {
            // The name it has is selected whole, so typing replaces it. Only
            // now: egui drops the selection of a field without the keyboard.
            self.name_focus = false;
            let whole = egui::text::CCursorRange::select_all_str(name.as_str());
            let mut state =
                egui::text_edit::TextEditState::load(ui.ctx(), field_id).unwrap_or_default();
            state.cursor.set_char_range(Some(whole));
            state.store(ui.ctx(), field_id);
        } else if self.name_focus {
            field.request_focus();
        }
        let weak = ui.visuals().weak_text_color();
        ui.add_space(space::TINY);
        let font = FontId::proportional(size::SMALL);
        bidi::paragraph(ui, &t!("item-name-keys"), font, weak);
        ui.add_space(space::SMALL);
        // Clicking away keeps what was typed, as with tags.
        if enter || field.lost_focus() {
            let name = self.name_input.take().map(|(_, name)| name);
            self.run(Command::Rename(it.id, name.unwrap_or_default()));
            if enter {
                self.focus_search.store(true, Ordering::SeqCst);
            }
        }
    }

    /// Inline multiline editor for editing a text or link clip in place, with
    /// an integrated collapsible Find & Replace (optional Regex) bar.
    fn inline_clip_editor(&mut self, ui: &mut Ui, id: u64) {
        let mut save = None;
        let mut cancel = false;
        let edit_id = egui::Id::unique(("edit-clip", id));
        let ctrl_enter = ui.memory(|m| m.has_focus(edit_id))
            && ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::Enter));
        let ctrl_h = ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::H));
        if ctrl_h {
            self.edit_find.open = !self.edit_find.open;
        }
        let esc = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));
        if let Some((_, buf)) = self.editing_clip.as_mut() {
            // Compact collapsible Find & Replace toolbar (Ctrl+H).
            let dark = ui.visuals().dark_mode;
            row(ui, |ui| {
                let lbl_text = t!("editor-find-replace");
                let fg = if self.edit_find.open {
                    text_shade(accent(), dark)
                } else {
                    ui.visuals().weak_text_color()
                };
                let job = pill_job(&lbl_text, size::SMALL, fg, None);
                if icons::pill(ui, Icon::Search, job, accent(), self.edit_find.open).clicked() {
                    self.edit_find.open = !self.edit_find.open;
                }
            });
            if self.edit_find.open {
                ui.add_space(space::TINY);
                Frame::new()
                    .fill(note_fill(dark))
                    .corner_radius(CornerRadius::same(radius::MEDIUM))
                    .inner_margin(Margin::same(space::SMALL as i8))
                    .show(ui, |ui| {
                        let half = ((ui.available_width() - space::SMALL) / 2.0).max(80.0);
                        row(ui, |ui| {
                            let f1 = ui.add(
                                Field::singleline(&mut self.edit_find.find)
                                    .id(egui::Id::unique(("edit-find", id)))
                                    .hint_text(txt(&t!("editor-find-hint"), size::SMALL, None))
                                    .desired_width(half)
                                    .font(FontId::proportional(size::SMALL)),
                            );
                            set_name(&f1, &t!("editor-find-hint"));
                            let f2 = ui.add(
                                Field::singleline(&mut self.edit_find.replace)
                                    .id(egui::Id::unique(("edit-replace", id)))
                                    .hint_text(txt(&t!("editor-replace-hint"), size::SMALL, None))
                                    .desired_width(half)
                                    .font(FontId::proportional(size::SMALL)),
                            );
                            set_name(&f2, &t!("editor-replace-hint"));
                        });
                        ui.add_space(space::TINY);
                        let key = (
                            self.edit_find.find.clone(),
                            self.edit_find.use_regex,
                            buf.len(),
                            crate::store::fnv1a(buf.as_bytes()),
                        );
                        if self.edit_find.cached_key != key {
                            self.edit_find.cached_key = key;
                            self.edit_find.error = None;
                            self.edit_find.cached_regex = None;
                            self.edit_find.cached_count = if self.edit_find.find.is_empty() {
                                0
                            } else if self.edit_find.use_regex {
                                match regex::Regex::new(&self.edit_find.find) {
                                    Ok(re) => {
                                        let n = re.find_iter(buf).count();
                                        self.edit_find.cached_regex = Some(re);
                                        n
                                    }
                                    Err(e) => {
                                        self.edit_find.error = Some(e.to_string());
                                        0
                                    }
                                }
                            } else {
                                buf.matches(self.edit_find.find.as_str()).count()
                            };
                        }
                        let match_count = self.edit_find.cached_count;
                        row(ui, |ui| {
                            let regex_lbl = t!("editor-regex");
                            let fg = if self.edit_find.use_regex {
                                text_shade(accent(), dark)
                            } else {
                                ui.visuals().text_color()
                            };
                            let job = pill_job(&regex_lbl, size::SMALL, fg, None);
                            if icons::pill(ui, Icon::Code, job, accent(), self.edit_find.use_regex)
                                .clicked()
                            {
                                self.edit_find.use_regex = !self.edit_find.use_regex;
                            }
                            if let Some(err) = &self.edit_find.error {
                                cut_line(
                                    ui,
                                    err,
                                    ui.available_width().min(180.0),
                                    size::SMALL,
                                    text_shade(RED, dark),
                                    Sense::hover(),
                                );
                            } else if !self.edit_find.find.is_empty() {
                                lbl(
                                    ui,
                                    &t!("item-shape-count", count = match_count),
                                    size::SMALL,
                                    ui.visuals().weak_text_color(),
                                );
                            }
                            far(ui, |ui| {
                                let can_replace = match_count > 0 && self.edit_find.error.is_none();
                                if ui
                                    .add_enabled(
                                        can_replace,
                                        egui::Button::new(txt(
                                            &t!("editor-replace-all"),
                                            size::SMALL,
                                            Some(Color32::WHITE),
                                        ))
                                        .fill(button_fill(accent()))
                                        .corner_radius(CornerRadius::same(radius::MEDIUM)),
                                    )
                                    .clicked()
                                {
                                    if self.edit_find.use_regex {
                                        if let Some(re) = &self.edit_find.cached_regex {
                                            *buf = re
                                                .replace_all(buf, self.edit_find.replace.as_str())
                                                .into_owned();
                                        }
                                    } else {
                                        *buf = buf.replace(
                                            self.edit_find.find.as_str(),
                                            self.edit_find.replace.as_str(),
                                        );
                                    }
                                }
                            });
                        });
                    });
                ui.add_space(space::TINY);
            }
            let resp = ui.add(
                Field::multiline(buf)
                    .id(edit_id)
                    .desired_width(ui.available_width())
                    .desired_rows(8)
                    .font(FontId::proportional(size::BODY)),
            );
            set_name(&resp, &t!("details-edit"));
            if std::mem::take(&mut self.edit_focus) {
                resp.request_focus();
            }
            if ctrl_enter {
                save = Some(buf.clone());
            } else if esc {
                if self.edit_find.open {
                    self.edit_find.open = false;
                } else {
                    cancel = true;
                }
            }
            ui.add_space(space::SMALL);
            row(ui, |ui| {
                let save_btn = ui.add(
                    egui::Button::new(txt(
                        &t!("details-save"),
                        size::CONTROL,
                        Some(Color32::WHITE),
                    ))
                    .fill(button_fill(accent()))
                    .corner_radius(CornerRadius::same(radius::MEDIUM)),
                );
                if save_btn.clicked() {
                    save = Some(buf.clone());
                }
                let cancel_btn = ui.add(
                    egui::Button::new(txt(&t!("details-cancel"), size::CONTROL, None))
                        .corner_radius(CornerRadius::same(radius::MEDIUM)),
                );
                if cancel_btn.clicked() {
                    cancel = true;
                }
            });
        }
        if let Some(new_text) = save {
            self.edit_find.open = false;
            self.run(Command::EditText(id, new_text));
            self.focus_search.store(true, Ordering::SeqCst);
        } else if cancel {
            self.edit_find.open = false;
            self.editing_clip = None;
            self.focus_search.store(true, Ordering::SeqCst);
        }
    }

    pub(super) fn put_back(&mut self, ctx: &egui::Context, it: &Item, picked: PutBack) {
        match picked {
            PutBack::AsItIs(paste) => self.run(Command::Copy(it.id, paste)),
            PutBack::Action(action) => self.run_menu_action(ctx, it, action),
            PutBack::Combined(transforms) => {
                let paste = self.default_paste();
                self.run(Command::CopyTransformedChain(it.id, paste, transforms));
            }
            PutBack::SavePreset(name, transforms) => {
                self.run(Command::SaveCombinePreset(name, transforms));
            }
            PutBack::DeletePreset(idx) => {
                self.run(Command::DeleteCombinePreset(idx));
            }
        }
    }

    fn default_paste(&self) -> Paste {
        if paste::exists(self.win.previous.load(Ordering::SeqCst)) {
            Paste::Yes
        } else {
            Paste::No
        }
    }

    /// Whether item `it` can be appended to a different newest text/link clip.
    pub(super) fn can_append_to_newest(&self, it: &Item) -> bool {
        matches!(it.kind, Kind::Text | Kind::Link)
            && self
                .library
                .items()
                .iter()
                .rev()
                .any(|cand| cand.id != it.id && matches!(cand.kind, Kind::Text | Kind::Link))
    }

    /// Executes any contextual action from the quick-pill strip or Copy ▾ menu.
    pub(super) fn run_menu_action(&mut self, ctx: &egui::Context, it: &Item, action: MenuAction) {
        let paste = self.default_paste();
        match action {
            MenuAction::Transform(tr) => self.run(Command::CopyTransformed(it.id, paste, tr)),
            MenuAction::Image(act) => self.run(Command::ImageAction(it.id, paste, act)),
            MenuAction::File(act) => self.run(Command::FileAction(it.id, paste, act)),
            MenuAction::OpenLink => ctx.open_url(egui::OpenUrl::new_tab(it.text.trim())),
            MenuAction::OpenLinkPrivate => self.open_link_private(&it.text),
            MenuAction::ShowQrCode => self.run(Command::ShowQrCode(it.text.to_string())),
            MenuAction::PasteAsKeystrokes => self.run(Command::PasteAsKeystrokes(it.id)),
            MenuAction::AppendToNewest => self.run(Command::AppendToNewest(it.id)),
            MenuAction::CopyImageText => {
                if let Some(text) = image_text(it) {
                    self.run(Command::CopyText(text.to_string()));
                }
            }
        }
    }

    /// In-app scannable QR code modal for links and short snippets.
    pub(super) fn qr_modal_ui(&mut self, ctx: &egui::Context) {
        let Some(qr) = self.qr_modal.as_ref() else {
            return;
        };
        let mut close = false;
        let mut copy_text = None;
        let modal = egui::Modal::new(egui::Id::unique("qr-modal")).show(ctx, |ui| {
            ui.set_width(280.0);
            row(ui, |ui| {
                title_lbl(
                    ui,
                    &t!("qr-modal-title"),
                    size::LARGE,
                    ui.visuals().strong_text_color(),
                );
                far(ui, |ui| {
                    if icon_button_ex(
                        ui,
                        Icon::Close,
                        &t!("whats-new-close"),
                        Vec2::splat(CLOSE_BUTTON),
                        CLOSE_CROSS,
                        None,
                        None,
                    )
                    .clicked()
                    {
                        close = true;
                    }
                });
            });
            ui.add_space(space::SMALL);
            // Crisp black-on-white QR code with 4-module quiet zone so any phone
            // camera scans it reliably in both Light and Dark themes.
            let quiet = 4usize;
            let total_mods = qr.matrix.size + quiet * 2;
            let canvas_side = 228.0;
            let cell = (canvas_side / total_mods as f32).floor().max(2.0);
            let actual_side = cell * total_mods as f32;
            ui.vertical_centered(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(actual_side), Sense::hover());
                ui.painter()
                    .rect_filled(rect, CornerRadius::same(radius::MEDIUM), Color32::WHITE);
                for r in 0..qr.matrix.size {
                    for c in 0..qr.matrix.size {
                        if qr.matrix.get(r, c) {
                            let min = Pos2::new(
                                rect.left() + (c + quiet) as f32 * cell,
                                rect.top() + (r + quiet) as f32 * cell,
                            );
                            ui.painter().rect_filled(
                                Rect::from_min_size(min, Vec2::splat(cell)),
                                CornerRadius::ZERO,
                                Color32::BLACK,
                            );
                        }
                    }
                }
            });
            ui.add_space(space::SMALL);
            cut_line(
                ui,
                &qr.text,
                ui.available_width(),
                size::SMALL,
                ui.visuals().weak_text_color(),
                Sense::hover(),
            );
            ui.add_space(space::SMALL);
            row(ui, |ui| {
                if ui
                    .add(
                        egui::Button::new(txt(
                            &t!("item-copy"),
                            size::CONTROL,
                            Some(Color32::WHITE),
                        ))
                        .fill(button_fill(accent()))
                        .corner_radius(CornerRadius::same(radius::MEDIUM)),
                    )
                    .clicked()
                {
                    copy_text = Some(qr.text.clone());
                }
                far(ui, |ui| {
                    if ui
                        .add(
                            egui::Button::new(txt(&t!("whats-new-close"), size::CONTROL, None))
                                .corner_radius(CornerRadius::same(radius::MEDIUM)),
                        )
                        .clicked()
                    {
                        close = true;
                    }
                });
            });
        });
        if modal.should_close() {
            close = true;
        }
        if let Some(text) = copy_text {
            self.run(Command::CopyText(text));
        }
        if close {
            self.qr_modal = None;
        }
    }

    /// How many of `pills` fit on one row when `single_row` is requested (as
    /// in the narrow 320px quick popup preview).
    fn visible_quick_pills<'a>(
        &self,
        ui: &Ui,
        pills: &'a [QuickPill],
        width: f32,
        single_row: bool,
    ) -> &'a [QuickPill] {
        if single_row && pills.len() >= 2 {
            let fg = ui.visuals().text_color();
            let w0 = icons::pill_width(ui, pill_job(&pills[0].label, size::SMALL, fg, None));
            let w1 = icons::pill_width(ui, pill_job(&pills[1].label, size::SMALL, fg, None));
            if w0 + TAG_GAP + w1 > width {
                return &pills[..1];
            }
        }
        pills
    }

    /// How tall `quick_pills_bar` is for `pills` in a strip `width` wide;
    /// zero when no quick pill applies.
    pub(super) fn quick_pills_height(
        &self,
        ui: &Ui,
        pills: &[QuickPill],
        width: f32,
        single_row: bool,
    ) -> f32 {
        let shown = self.visible_quick_pills(ui, pills, width, single_row);
        if shown.is_empty() {
            return 0.0;
        }
        let text_h = ui.fonts_mut(|f| f.row_height(&FontId::proportional(size::SMALL)));
        let row_h = icons::pill_height(text_h);
        if !single_row && shown.len() >= 2 {
            let fg = ui.visuals().text_color();
            let w0 = icons::pill_width(ui, pill_job(&shown[0].label, size::SMALL, fg, None));
            let w1 = icons::pill_width(ui, pill_job(&shown[1].label, size::SMALL, fg, None));
            if w0 + TAG_GAP + w1 > width {
                return 2.0 * row_h + TAG_GAP;
            }
        }
        row_h
    }

    /// Quick one-click contextual pills (max 2) for `it`, colored by each
    /// pill's semantic `ShapeGroup`.
    pub(super) fn quick_pills_bar(
        &mut self,
        ui: &mut Ui,
        it: &Item,
        pills: &[QuickPill],
        single_row: bool,
    ) {
        let shown = self.visible_quick_pills(ui, pills, ui.available_width(), single_row);
        if shown.is_empty() {
            return;
        }
        let dark = ui.visuals().dark_mode;
        let mut clicked = None;
        row_wrapped(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(TAG_GAP);
            for pill in shown {
                let color = theme::action_color(pill.action);
                let shade = tag_shade(color, dark);
                let job = pill_job(&pill.label, size::SMALL, shade, None);
                let resp = if pill.primary {
                    icons::pill(ui, pill.action.icon(), job, color, true)
                } else {
                    icons::state_pill(ui, pill.action.icon(), job, shade)
                };
                ui.painter().rect_stroke(
                    resp.rect,
                    CornerRadius::same(radius::ROUND),
                    Stroke::new(1.0, chosen_edge(color)),
                    egui::StrokeKind::Inside,
                );
                if resp.clicked() {
                    clicked = Some(pill.action);
                }
            }
        });
        if let Some(action) = clicked {
            self.run_menu_action(ui.ctx(), it, action);
        }
    }

    /// The actions at the pane's top, in one group: Back first when
    /// `closeable`, then the main one, and Delete last.
    fn details_actions(&mut self, ui: &mut Ui, it: &Item, closeable: bool) {
        let back = actions_row(ui, closeable, |ui| {
            let keys = self.cfg.keys.clone();
            let ways = self.ways_to_copy(it);
            // The main button leaves the buttons after it the room they
            // took in the frame before.
            let rest_id = ui.scope_id().with("details-actions");
            let reserved = ui
                .ctx()
                .data(|d| d.get_temp::<f32>(rest_id))
                .unwrap_or_default();
            let actions = self.item_actions(it);
            let marks = self.cfg.markdown_marks;
            let presets = self.cfg.combine_presets.clone();
            let can_append = self.can_append_to_newest(it);
            if let Some(picked) = main_button(
                ui,
                it,
                &ways,
                &actions.shapes,
                &presets,
                can_append,
                &marks,
                reserved,
            ) {
                self.put_back(ui.ctx(), it, picked);
            }
            let rest = ui.scope(|ui| {
                // A pinned item's pin button says what a click does, with
                // the filled pin of the pinned state.
                let pin = if it.pinned {
                    let shade = text_shade(accent(), ui.visuals().dark_mode);
                    let job = pill_job(&t!("details-unpin"), size::CONTROL, shade, None);
                    let r = icons::tinted_button(ui, Icon::PinFilled, job, accent(), BUTTON_HEIGHT);
                    tip(r, &hint(&t!("details-unpin"), &keys.pin))
                } else {
                    let tip = hint(&t!("details-pin-keep"), &keys.pin);
                    let size = Vec2::splat(BUTTON_HEIGHT);
                    icon_button_ex(ui, Icon::Pin, &tip, size, 16.0, None, None)
                };
                if pin.clicked() {
                    self.run(Command::Pin(it.id));
                }
                if matches!(it.kind, Kind::Text | Kind::Link)
                    && icons::icon_button(ui, Icon::Edit, &t!("details-edit")).clicked()
                {
                    self.editing_clip = Some((it.id, it.text.to_string()));
                    self.edit_focus = true;
                }
                if it.kind == Kind::Image {
                    if icons::icon_button(ui, Icon::Save, &t!("details-save-image")).clicked() {
                        self.save_image_as(it);
                    }
                    let full_screen = hint(&t!("details-view-full-screen"), "F11");
                    if icons::icon_button(ui, Icon::FullScreen, &full_screen).clicked() {
                        self.view_full_screen(it.id);
                    }
                    self.photos_button(ui, it);
                }
                if let Some(p) = place_of(it) {
                    if icons::icon_button(ui, Icon::Folder, &t!("details-show-in-folder")).clicked()
                    {
                        self.show_in_folder(p);
                    }
                }
                if it.kind == Kind::Link
                    && icons::icon_button(ui, Icon::Browser, &t!("details-open-in-browser"))
                        .clicked()
                {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(it.text.trim()));
                }
                let delete = hint(&t!("details-delete"), &keys.delete);
                if icons::icon_button(ui, Icon::Delete, &delete).clicked() {
                    self.run(Command::Delete(it.id));
                }
            });
            let rest = rest.response.rect.width();
            if (rest - reserved).abs() > 0.5 {
                ui.ctx().data_mut(|d| d.insert_temp(rest_id, rest));
                ui.ctx()
                    .request_discard("the buttons after Copy changed width");
            }
        });
        if back.is_some_and(|back| back.clicked()) {
            self.details_open = false;
        }
    }

    /// Under the content: one line of facts, then the tags.
    fn facts_and_tags(&mut self, ui: &mut Ui, it: &Item) {
        // When and where it came from first, then how long it is.
        let mut parts = self.meta_parts(it);
        let mut facts = vec![parts.remove(0)];
        if let Some(app) = &it.app {
            // The program's own name once it is known, else its file name.
            let program = self.programs.get_for(Some(app), it.program.as_deref());
            let name = crate::app::programs::shown_name(app, program);
            facts.push(t!("details-copied-from", app = bidi::isolate(&name)));
        }
        facts.extend(parts);
        if it.origin == Origin::Imported {
            facts.push(t!("details-from-files"));
        }
        if it.formatted {
            facts.push(t!("details-formatted"));
        }
        let weak = ui.visuals().weak_text_color();
        let read_failed = it.ocr.is_none() && self.ocr_failed.contains(&it.id);
        let read_again = row_wrapped(ui, |ui| {
            facts_line(ui, &facts, weak);
            read_failed
                && ui
                    .link(txt(&t!("details-read-again"), size::SMALL, None))
                    .clicked()
        });
        if read_again {
            self.run(Command::ReadAgain(it.id));
        }
        let actions = self.item_actions(it);
        self.quick_pills_bar(ui, it, &actions.quick_pills, false);
        ui.add_space(space::SMALL);
        self.tag_editor(ui, it);
    }

    /// The facts about an item, its time first.
    pub(super) fn meta_parts(&mut self, it: &Item) -> Vec<String> {
        let mut parts = vec![when(it.created)];
        match it.kind {
            Kind::Text => {
                let d = self.detail_text(it);
                let (c, w, code) = (d.chars, d.words, d.monospace);
                if code {
                    parts.push(t!("details-code-lines", count = it.text.lines().count()));
                } else {
                    parts.push(t!("details-characters", count = c));
                    parts.push(t!("details-words", count = w));
                }
            }
            Kind::Image => {
                parts.push(t!(
                    "details-image-size",
                    width = it.width,
                    height = it.height
                ));
                match it.ocr.as_deref() {
                    Some(o) if !o.trim().is_empty() => parts.push(t!("details-has-text")),
                    Some(_) => parts.push(t!("details-no-text")),
                    None if self.ocr_failed.contains(&it.id) => {
                        parts.push(t!("details-read-failed"))
                    }
                    None if self.cfg.reads_images() => parts.push(t!("details-reading-text")),
                    None => {}
                }
            }
            Kind::Link => parts.push(domain(&it.text).to_string()),
            Kind::Files => parts.push(t!("item-files-count", count = it.text.lines().count())),
        }
        if let Some(src) = &it.source {
            parts.push(src.display().to_string());
        }
        parts
    }

    pub(super) fn image_details(
        &mut self,
        ui: &mut Ui,
        it: &Item,
        terms: &[String],
    ) -> Option<Rect> {
        match self.preview(it) {
            Preview::Ready(tex) => {
                let size = tex.resolution_vec2();
                let max_h = (ui.available_height() - 140.0).max(220.0);
                let width = ui.available_width();
                let room = width - 2.0 * space::SMALL;
                let scale = (room / size.x).min(max_h / size.y).min(1.0);
                let shown = size * scale;
                // In the middle of a quiet field as wide as the pane, so a
                // narrow or small picture leaves no empty side.
                let height = (shown.y + 2.0 * space::SMALL).max(LEAST_PICTURE_FIELD);
                let field = Vec2::new(width, height);
                let (field, _) = ui.allocate_exact_size(field, Sense::hover());
                let dark = ui.visuals().dark_mode;
                let corners = CornerRadius::same(radius::MEDIUM);
                ui.painter()
                    .rect_filled(field, corners, theme::picture_field(dark));
                let place = Rect::from_center_size(field.center(), shown);
                let corners = CornerRadius::same(radius::SMALL);
                // Large, so in full, in the dark theme too.
                egui::Image::new((tex.id(), shown))
                    .tint(theme::picture_tint(dark, 1.0))
                    .corner_radius(corners)
                    .paint_at(ui, place);
                // The edge of a white picture is hard to see on the field.
                let edge = Stroke::new(1.0, line_color(dark));
                let outside = egui::StrokeKind::Outside;
                ui.painter().rect_stroke(place, corners, edge, outside);
            }
            Preview::Loading => {
                ui.add_space(space::HUGE);
                slow_spinner(ui, 22.0, None);
            }
            Preview::Missing => {
                lbl(
                    ui,
                    &t!("details-image-missing"),
                    size::BODY,
                    ui.visuals().weak_text_color(),
                );
            }
        }
        let mut hit_rect = None;
        if let Some(t) = it.ocr.as_deref().filter(|t| !t.trim().is_empty()) {
            ui.add_space(space::LARGE);
            row(ui, |ui| {
                lbl(
                    ui,
                    &t!("details-text-in-image"),
                    size::SMALL,
                    ui.visuals().weak_text_color(),
                );
                if icon_button_ex(
                    ui,
                    Icon::Copy,
                    &t!("details-copy-text"),
                    Vec2::splat(26.0),
                    13.0,
                    None,
                    None,
                )
                .clicked()
                {
                    self.run(Command::CopyText(t.to_string()));
                }
            });
            let hit = theme::search_hit(ui.visuals().dark_mode);
            let c = ui.visuals().text_color();
            if bidi::has_rtl(t) {
                if terms.is_empty() {
                    bidi::content(ui, t, FontId::proportional(size::BODY), c);
                } else {
                    hit_rect = bidi::content_highlighted(
                        ui,
                        t,
                        terms,
                        FontId::proportional(size::BODY),
                        c,
                        hit,
                    );
                }
            } else {
                // On the left, as left-to-right text reads, in Arabic too.
                hit_rect = ui
                    .with_layout(Layout::top_down(Align::Min), |ui| {
                        if terms.is_empty() {
                            ui.add(
                                egui::Label::new(RichText::new(t).size(size::BODY))
                                    .selectable(true),
                            );
                            None
                        } else {
                            let job = highlighted(
                                t,
                                terms,
                                FontId::proportional(size::BODY),
                                c,
                                (ui.visuals().strong_text_color(), hit),
                                ui.available_width(),
                                usize::MAX,
                            );
                            let galley = ui.fonts_mut(|f| f.layout_job(job.clone()));
                            let resp = ui.add(egui::Label::new(job).selectable(true));
                            first_hit_rect(resp.rect, &galley)
                        }
                    })
                    .inner;
            }
        }
        hit_rect
    }

    /// Open in Photos among the pane's actions, in their plain style.
    #[cfg(windows)]
    fn photos_button(&mut self, ui: &mut Ui, it: &Item) {
        if icons::icon_button(ui, Icon::Image, &t!("details-open-in-photos")).clicked() {
            self.open_in_photos(it);
        }
    }

    /// Only Windows has the Photos app.
    #[cfg(not(windows))]
    fn photos_button(&mut self, _ui: &mut Ui, _it: &Item) {}

    pub(super) fn empty_details(&self, ui: &mut Ui) {
        // A short window scrolls the keys rather than cutting them off.
        egui::ScrollArea::vertical()
            .id_salt("empty-details")
            .auto_shrink([false, true])
            .show(ui, |ui| self.empty_details_keys(ui));
    }

    /// The empty pane's content: what to do, and the few keys that are
    /// enough to start with. F1, the last of them, shows all the others.
    fn empty_details_keys(&self, ui: &mut Ui) {
        ui.add_space(space::EMPTY_PAGE);
        ui.vertical_centered(|ui| {
            let weak = ui.visuals().weak_text_color();
            let open = if self.cfg.popup_hotkey.trim().is_empty() {
                t!("details-key-open-window")
            } else {
                t!("details-key-open")
            };
            let rows = [
                (self.opening_keys().unwrap_or_default(), open),
                (self.cfg.keys.paste.trim(), t!("details-key-paste")),
                ("F1", t!("details-key-all")),
            ];
            let rows: Vec<_> = rows.iter().filter(|(keys, _)| !keys.is_empty()).collect();
            let title = if self.library.items().is_empty() {
                t!("details-keys-to-start", count = rows.len())
            } else {
                t!("details-select-an-item")
            };
            lbl(ui, &title, size::BODY, weak);
            ui.add_space(space::LARGE);
            key_hint_rows(ui, &rows, weak);
        });
    }
}

/// The keys of the empty pane and what each does, as two columns in the
/// middle of the pane. In a narrow pane what a key does takes more lines.
fn key_hint_rows(ui: &mut Ui, rows: &[&(&str, String)], color: Color32) {
    let font = FontId::proportional(size::SMALL);
    let widest = |widths: &mut dyn Iterator<Item = f32>| widths.fold(0.0, f32::max);
    let keys_width = widest(
        &mut rows
            .iter()
            .map(|(keys, _)| shortcut::keycaps_width(ui, keys)),
    );
    let text_width = widest(&mut rows.iter().map(|(_, what)| {
        let line = bidi::job(what, font.clone(), color);
        ui.fonts_mut(|f| f.layout_job(line)).size().x.ceil()
    }));
    let gap = space::MEDIUM;
    let pane = ui.available_width();
    let margin = ((pane - keys_width - gap - text_width) / 2.0).max(space::LARGE);
    // Only the first frame after starting can be too narrow for any text.
    let text_width = (pane - 2.0 * margin - keys_width - gap).max(1.0);
    ui.spacing_mut().item_spacing.y = space::TINY;
    for (keys, what) in rows {
        row_of(ui, KEY_HINT_ROW, |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(margin);
            let size = Vec2::new(keys_width, KEY_HINT_ROW);
            ui.allocate_ui_with_layout(size, far_layout(), |ui| {
                ui.set_min_size(size);
                shortcut::keycaps(ui, keys, false);
            });
            ui.add_space(gap);
            ui.allocate_ui(Vec2::new(text_width, KEY_HINT_ROW), |ui| {
                bidi::paragraph(ui, what, font.clone(), color);
            });
        });
    }
}

/// How tall a row of the empty pane's keys is.
const KEY_HINT_ROW: f32 = 28.0;

#[cfg(test)]
mod tests {
    use super::*;

    /// A window `size` big, for one frame at a time.
    fn input(size: Vec2) -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            ..Default::default()
        }
    }

    /// The details pane as it first shows in a window `width` wide, and
    /// the room left beside it for the list.
    fn first_pane(width: f32) -> (Rect, Rect) {
        let ctx = egui::Context::default();
        let (mut pane, mut rest) = (Rect::NOTHING, Rect::NOTHING);
        let mut output = ctx.run_ui(input(Vec2::new(width, 700.0)), |ui| {
            pane = details_panel(ui, |ui| ui.label("Details")).response.rect;
            rest = ui.available_rect_before_wrap();
        });
        // The font atlas upload no renderer takes here.
        output.textures_delta.clear();
        (pane, rest)
    }

    #[test]
    fn the_details_pane_first_takes_400_to_560_points() {
        for width in (720..=2000).step_by(10).map(|w| w as f32) {
            let (pane, rest) = first_pane(width);
            assert!(
                DETAILS_FIRST_WIDTH.contains(&pane.width()),
                "{width}: {pane:?}"
            );
            // At the window's reading end, the list beside it.
            assert_eq!(pane.right(), width, "{width}");
            assert_eq!(rest.right(), pane.left(), "{width}");
        }
        // A window too narrow for both still leaves the list its room.
        let (pane, rest) = first_pane(560.0);
        assert_eq!(rest.width(), LIST_LEAST_WIDTH, "{pane:?}");
    }

    crate::test_ui::arabic_test_pair!(
        a_double_click_on_the_edge_gives_the_pane_its_first_width,
        a_double_click_on_the_edge_gives_the_pane_its_first_width_right_to_left,
        a_double_click_on_the_edge_in_arabic,
        check_double_click_on_the_edge
    );

    /// Drags the edge between the pane and the list towards the list, then
    /// clicks it twice: the pane is as wide as at first again.
    fn check_double_click_on_the_edge() {
        let ctx = egui::Context::default();
        let mut time = 0.0;
        // One frame, 50 ms after the one before, with `events`: where the
        // pane is.
        let mut frame = |events: Vec<egui::Event>| {
            time += 0.05;
            let mut pane = Rect::NOTHING;
            let raw = egui::RawInput {
                time: Some(time),
                events,
                ..input(Vec2::new(1400.0, 700.0))
            };
            let mut output = ctx.run_ui(raw, |ui| {
                pane = details_panel(ui, |ui| ui.label("Details")).response.rect;
            });
            output.textures_delta.clear();
            pane
        };
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        // The edge is on the pane's reading-start side, the list beyond it.
        let edge_of = |pane: Rect| {
            let x = if i18n::rtl() {
                pane.right()
            } else {
                pane.left()
            };
            Pos2::new(x, 300.0)
        };
        let towards_list = Vec2::new(if i18n::rtl() { 1.0 } else { -1.0 }, 0.0);
        let first = frame(vec![]);
        // The edge dragged 150 points towards the list.
        let edge = edge_of(first);
        let to = edge + 150.0 * towards_list;
        frame(vec![egui::Event::PointerMoved(edge)]);
        frame(vec![button(edge, true)]);
        frame(vec![egui::Event::PointerMoved(edge + 50.0 * towards_list)]);
        frame(vec![egui::Event::PointerMoved(to)]);
        frame(vec![button(to, false)]);
        let dragged = frame(vec![]);
        assert_eq!(dragged.width(), first.width() + 150.0, "{first:?}");
        // Then two clicks on it.
        let edge = edge_of(dragged);
        frame(vec![egui::Event::PointerMoved(edge)]);
        frame(vec![button(edge, true)]);
        frame(vec![button(edge, false)]);
        frame(vec![button(edge, true)]);
        frame(vec![button(edge, false)]);
        assert_eq!(frame(vec![]), first);
    }

    /// Where the pane's parts are: the pane, the room inside its margin,
    /// Back when it shows, the main button (a stand-in as tall), where the
    /// content starts and where its last line ends (below the pane when it
    /// doesn't fit), the facts and the tags.
    struct Parts {
        pane: Rect,
        inside: Rect,
        back: Option<Rect>,
        main: Rect,
        content_top: f32,
        content_end: f32,
        facts: Rect,
        tags: Rect,
    }

    /// The pane in a window of the app's first size, with `lines` lines of
    /// content and Back when `back`. With `to_end`, the content is scrolled
    /// to its end.
    fn parts_with(lines: usize, back: bool, to_end: bool) -> Parts {
        let ctx = egui::Context::default();
        let mut parts = Parts {
            pane: Rect::NOTHING,
            inside: Rect::NOTHING,
            back: None,
            main: Rect::NOTHING,
            content_top: 0.0,
            content_end: 0.0,
            facts: Rect::NOTHING,
            tags: Rect::NOTHING,
        };
        let window = Vec2::from(crate::app::WINDOW_SIZE);
        // The height under the content is the last frame's, and a scroll
        // moves the content in the frame after it: the first frames find
        // them.
        for _ in 0..4 {
            let mut output = ctx.run_ui(input(window), |ui| {
                let pane = details_panel(ui, |ui| {
                    parts.inside = ui.max_rect();
                    actions_over_content(
                        ui,
                        &mut parts,
                        |ui, parts| {
                            let size = Vec2::new(120.0, BUTTON_HEIGHT);
                            let shown = actions_row(ui, back, |ui| {
                                parts.main = ui.add_sized(size, egui::Button::new("Copy")).rect;
                            });
                            parts.back = shown.map(|back| back.rect);
                        },
                        |ui, parts| {
                            parts.content_top = ui.cursor().top();
                            for line in 0..lines {
                                ui.label(format!("Line {line}"));
                            }
                            parts.content_end = ui.min_rect().bottom();
                            if to_end {
                                let at_once = egui::style::ScrollAnimation::none();
                                ui.scroll_to_cursor_animation(Some(Align::BOTTOM), at_once);
                            }
                        },
                        |ui, parts| {
                            parts.facts = ui.label("Today, 10:30").rect;
                            ui.add_space(space::SMALL);
                            parts.tags = ui.button("Add a tag").rect;
                        },
                    );
                });
                parts.pane = pane.response.rect;
            });
            output.textures_delta.clear();
        }
        parts
    }

    /// Long content keeps the pane's width, and its scroll bar floats
    /// beside it, in the pane's margin.
    #[test]
    fn the_scroll_bar_floats_beside_the_content() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let (mut content, mut pane) = (Rect::NOTHING, Rect::NOTHING);
        let mut bar = None;
        for _ in 0..3 {
            let mut output = ctx.run_ui(input(Vec2::new(480.0, 600.0)), |ui| {
                // Inside the pane's margin, as its frame sets it.
                pane = ui.max_rect().shrink(20.0);
                ui.scope_builder(egui::UiBuilder::new().max_rect(pane), |ui| {
                    actions_over_content(
                        ui,
                        &mut (),
                        |ui, _| {
                            let _ = ui.button("Copy");
                        },
                        |ui, _| {
                            content = ui.max_rect();
                            for line in 0..300 {
                                ui.label(format!("Line {line}"));
                            }
                        },
                        |ui, _| {
                            ui.label("Today, 10:30");
                        },
                    );
                });
            });
            output.textures_delta.clear();
            let update = output.platform_output.accesskit_update.expect("a tree");
            bar = update
                .nodes
                .iter()
                .find(|(_, node)| node.role() == egui::accesskit::Role::ScrollBar)
                .and_then(|(_, node)| node.bounds());
        }
        let bar = bar.expect("a scroll bar");
        assert_eq!(content.x_range(), pane.x_range());
        assert!(
            bar.x0 as f32 >= content.right(),
            "{bar:?} beside {content:?}"
        );
        assert!(
            bar.x1 as f32 <= pane.right() + 20.0,
            "{bar:?} in the margin"
        );
    }

    /// The facts line in a wrapped row in a window `width` wide, as drawn:
    /// each line of each of its labels, with its text and its place, in
    /// reading order: line by line, each from its reading start.
    fn facts_drawn(ctx: &egui::Context, facts: &[String], width: f32) -> Vec<(String, Rect)> {
        let mut output = ctx.run_ui(input(Vec2::new(width, 300.0)), |ui| {
            row_wrapped(ui, |ui| facts_line(ui, facts, Color32::GRAY));
        });
        output.textures_delta.clear();
        let mut drawn = Vec::new();
        for clipped in &output.shapes {
            let egui::Shape::Text(text) = &clipped.shape else {
                continue;
            };
            // A label that goes on in the next line can leave its first
            // line empty.
            for row in &text.galley.rows {
                if !row.row.glyphs.is_empty() {
                    // From the leftmost mark, which may not be the first.
                    let mut rect = row.rect_without_leading_space();
                    let marks = row.row.glyphs.iter().map(|glyph| glyph.pos.x);
                    let leftmost = marks.fold(f32::INFINITY, f32::min);
                    rect.min.x = row.pos.x + leftmost;
                    drawn.push((row.row.text(), rect.translate(text.pos.to_vec2())));
                }
            }
        }
        let rtl = i18n::rtl();
        drawn.sort_by(|(_, a), (_, b)| {
            if (a.center().y - b.center().y).abs() > 1.0 {
                a.center().y.total_cmp(&b.center().y)
            } else if rtl {
                b.center().x.total_cmp(&a.center().x)
            } else {
                a.center().x.total_cmp(&b.center().x)
            }
        });
        drawn
    }

    /// The facts in the window's language: the time, an Arabic fact with a
    /// Latin name, and two with numbers. In reading order, from the left
    /// in English and from the right in Arabic: on one line, each fact
    /// whole with a dot between each two, so the name and the number never
    /// stand side by side; wrapped onto more lines, still in order, and no
    /// line starts with a dot. In a pane wider than the widest fact, each
    /// fact stays whole on its line, and no line ends with a dot.
    fn check_facts_in_reading_order() {
        let ctx = egui::Context::default();
        add_fonts(&ctx);
        // The fonts apply from the next frame.
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .textures_delta
            .clear();
        let facts = [
            t!("time-today-at", time = "5:31"),
            t!("details-copied-from", app = "Microsoft Teams"),
            t!("details-characters", count = 44),
            t!("details-words", count = 8),
        ];
        let wide = facts_drawn(&ctx, &facts, 800.0);
        let texts: Vec<&str> = wide.iter().map(|(text, _)| text.as_str()).collect();
        assert_eq!(texts.len(), 7, "{texts:?}");
        for (at, mark) in ["5:31", "Microsoft Teams", "44", "8"].iter().enumerate() {
            assert!(texts[2 * at].contains(mark), "{mark} in {texts:?}");
        }
        for at in [1, 3, 5] {
            assert_eq!(texts[at], FACTS_DOT, "{texts:?}");
        }
        let top = wide[0].1.center().y;
        assert!(wide.iter().all(|(_, r)| (r.center().y - top).abs() <= 1.0));

        // A last letter whose dot is drawn apart keeps its room too.
        let facts_ending_in_dots = [
            t!("details-characters", count = 7),
            t!("details-words", count = 1),
            t!("details-has-text"),
        ];
        let drawn = facts_drawn(&ctx, &facts_ending_in_dots, 800.0);
        for pair in drawn.windows(2) {
            let (before, after) = (pair[0].1, pair[1].1);
            let gap = (after.left() - before.right()).max(before.left() - after.right());
            assert!(gap >= space::SMALL - 1.5, "{gap} between {pair:?}");
        }

        let widest = wide.iter().map(|(_, r)| r.width()).fold(0.0, f32::max);
        let mut wrapped_at = 0;
        for width in (120..=400).step_by(4).map(|w| w as f32) {
            let drawn = facts_drawn(&ctx, &facts, width);
            let line_starts: Vec<&str> = drawn
                .iter()
                .enumerate()
                .filter(|(at, (_, r))| {
                    *at == 0 || (r.center().y - drawn[at - 1].1.center().y).abs() > 1.0
                })
                .map(|(_, (text, _))| text.as_str())
                .collect();
            if line_starts.len() > 1 {
                wrapped_at += 1;
            }
            assert!(!line_starts.contains(&FACTS_DOT), "{width}: {drawn:?}");
            if width > widest + 1.0 {
                let whole = drawn.iter().filter(|(text, _)| text != FACTS_DOT);
                assert_eq!(whole.count(), facts.len(), "{width}: {drawn:?}");
                let dots = drawn.len() - facts.len();
                let lines = line_starts.len();
                assert_eq!(dots, facts.len() - lines, "{width}: {drawn:?}");
            }
            let read: String = drawn.iter().map(|(text, _)| text.as_str()).collect();
            let mut from = 0;
            for mark in ["5:31", "Microsoft", "44", "8"] {
                let at = read[from..].find(mark);
                let at = at.unwrap_or_else(|| panic!("{width}: {mark} in {read}"));
                from += at + mark.len();
            }
        }
        assert!(wrapped_at > 0, "the facts wrap in a narrow pane");
    }

    crate::test_ui::arabic_test_pair!(
        the_facts_read_in_order,
        the_facts_read_in_order_right_to_left,
        the_facts_read_in_order_in_arabic,
        check_facts_in_reading_order
    );

    /// The actions row starts the pane, in its first 20 points: Back at
    /// the reading start when it shows, then the main button on its line.
    /// The content starts 12 points under the row, and the facts and tags
    /// come right under it. Long content scrolls under the row: the row,
    /// the facts and the tags keep their places.
    fn check_the_actions_lead_and_stay() {
        let rtl = i18n::rtl();
        // The gap between two parts of a pane, as between the facts and
        // the tags.
        let between = space::SMALL + egui::Style::default().spacing.item_spacing.y;
        for back in [false, true] {
            let short = parts_with(1, back, false);
            let long = parts_with(300, back, false);
            let scrolled = parts_with(300, back, true);
            let (pane, inside, main) = (short.pane, short.inside, short.main);
            let first = short.back.unwrap_or(main);
            assert_eq!(short.back.is_some(), back);
            for part in short.back.iter().chain([&main]) {
                let top = part.top() - pane.top();
                assert!((0.0..=20.0).contains(&top), "{back}: {part:?} in {pane:?}");
            }
            // The row from the reading start, Back first.
            let start = if rtl {
                inside.right() - first.right()
            } else {
                first.left() - inside.left()
            };
            assert!(start.abs() <= 0.5, "{back}: {first:?} in {inside:?}");
            if let Some(back) = short.back {
                let after = if rtl {
                    main.right() < back.left()
                } else {
                    main.left() > back.right()
                };
                assert!(after, "{main:?} after {back:?}");
                assert!((main.center().y - back.center().y).abs() <= 0.5);
            }
            let gap = short.content_top - main.bottom();
            assert!(
                (gap - space::MEDIUM).abs() <= 0.5,
                "{back}: the content starts 12 under the row: {gap}"
            );
            let gap = short.facts.top() - short.content_end;
            assert!(
                (gap - between).abs() <= 0.5,
                "{back}: the facts start right under the content: {gap}"
            );
            assert!(short.tags.top() > short.facts.bottom());
            // Long content runs past the pane's end and scrolls; its facts
            // and tags stay in the pane, under it.
            assert!(
                long.content_end > pane.bottom(),
                "{back}: the content is long"
            );
            assert!(long.facts.top() > main.bottom() && long.tags.bottom() <= pane.bottom());
            assert!(
                scrolled.content_top < long.content_top - 1000.0
                    && scrolled.content_end <= scrolled.facts.top(),
                "{back}: the content scrolls to its end: {} to {}",
                scrolled.content_top,
                scrolled.content_end
            );
            for parts in [&long, &scrolled] {
                assert_eq!(parts.main, main, "{back}: the main button stays");
                assert_eq!(parts.back, short.back, "{back}: Back stays");
            }
            assert_eq!((scrolled.facts, scrolled.tags), (long.facts, long.tags));
        }
    }

    crate::test_ui::arabic_test_pair!(
        the_actions_lead_the_pane_and_stay,
        the_actions_lead_the_pane_and_stay_right_to_left,
        the_actions_lead_the_pane_and_stay_in_arabic,
        check_the_actions_lead_and_stay
    );

    #[test]
    fn combine_state_resolves_conflicts_and_caches_preview() {
        let marks = crate::markdown::Marks::default();
        let mut st = CombineState::fresh(1);
        st.toggle(ClipTransform::UpperCase);
        assert_eq!(st.selected, vec![ClipTransform::UpperCase]);
        // Choosing LowerCase replaces conflicting UpperCase automatically.
        st.toggle(ClipTransform::LowerCase);
        assert_eq!(st.selected, vec![ClipTransform::LowerCase]);
        // Non-conflicting Trim stays alongside LowerCase.
        st.toggle(ClipTransform::Trim);
        assert_eq!(
            st.selected,
            vec![ClipTransform::LowerCase, ClipTransform::Trim]
        );
        let first = st
            .preview_for("  Hello WORLD  ", &marks)
            .map(|p| (p.snippet.clone(), p.lines, p.chars));
        assert_eq!(first, Some(("hello world".to_string(), 1, 11)));
        // Second call returns cached preview without changing output.
        assert_eq!(
            st.preview_for("  Hello WORLD  ", &marks)
                .map(|p| p.snippet.as_str()),
            Some("hello world")
        );
        // Toggling an already selected transform removes it.
        st.toggle(ClipTransform::LowerCase);
        assert_eq!(st.selected, vec![ClipTransform::Trim]);
        assert_eq!(
            st.preview_for("  Hello WORLD  ", &marks)
                .map(|p| p.snippet.as_str()),
            Some("Hello WORLD")
        );
    }

    fn check_action_and_combine_rows_stay_inside_width() {
        let dark = false;
        let width = 280.0;
        let ctx = egui::Context::default();
        add_fonts(&ctx);
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                Vec2::new(width + 40.0, 220.0),
            )),
            ..Default::default()
        };
        ctx.run_ui(raw, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                ui.allocate_ui(Vec2::new(width, 200.0), |ui| {
                    let r1 = action_menu_row(
                        ui,
                        Icon::Code,
                        &t!("item-shape-json-yaml"),
                        "very_long_preview_value_that_must_truncate_cleanly",
                        theme::action_color(MenuAction::Transform(ClipTransform::JsonToYaml)),
                        dark,
                        false,
                    );
                    assert!(
                        r1.rect.width() <= width + 0.5,
                        "action row exceeded width: {:?}",
                        r1.rect
                    );
                    let r2 = combine_row(
                        ui,
                        ClipTransform::DeduplicateLines,
                        &t!("item-shape-dedupe-lines"),
                        &t!("item-shape-lines", count = 1),
                        true,
                        theme::action_color(MenuAction::Transform(ClipTransform::DeduplicateLines)),
                        dark,
                    );
                    assert!(
                        r2.rect.width() <= width + 0.5,
                        "combine row exceeded width: {:?}",
                        r2.rect
                    );
                });
            });
        })
        .textures_delta
        .clear();
    }

    crate::test_ui::arabic_test_pair!(
        action_and_combine_rows_fit_menu_width,
        action_and_combine_rows_fit_menu_width_right_to_left,
        action_and_combine_rows_fit_menu_width_in_arabic,
        check_action_and_combine_rows_stay_inside_width
    );

    #[test]
    fn combine_ctrl_enter_with_focused_row_submits_without_toggling_it() {
        let ctx = egui::Context::default();
        add_fonts(&ctx);
        let item = Item {
            id: 42,
            kind: Kind::Text,
            text: Arc::from("  hello world  "),
            hash: 0,
            created: 0,
            uses: 0,
            pinned: false,
            formatted: false,
            origin: Origin::Clipboard,
            app: None,
            program: None,
            source: None,
            tags: Vec::new(),
            name: None,
            image: None,
            width: 0,
            height: 0,
            ocr: None,
        };
        let ways = vec![CopyWay {
            text: "Copy".into(),
            keys: "Ctrl+C".into(),
            paste: Paste::No,
        }];
        let shapes = vec![
            TextShape {
                group: ShapeGroup::Cleanup,
                action: MenuAction::Transform(ClipTransform::Trim),
                name: "Trim".into(),
                preview: "hello world".into(),
            },
            TextShape {
                group: ShapeGroup::LinesCase,
                action: MenuAction::Transform(ClipTransform::UpperCase),
                name: "UPPER CASE".into(),
                preview: "HELLO WORLD".into(),
            },
        ];
        let marks = crate::markdown::Marks::default();
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(480.0, 420.0));
        // Frame 1: draw once to discover arrow_id and open the popup in Combine
        // mode with both transforms selected.
        let mut arrow_id = None;
        ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let _ = main_button(ui, &item, &ways, &shapes, &[], false, &marks, 0.0);
                    arrow_id = Some(egui::Id::unique("details-more-ways"));
                });
            },
        )
        .textures_delta
        .clear();
        let arrow_id = arrow_id.expect("arrow id");
        let popup_id = arrow_id.with("menu-popup");
        let state_id = arrow_id.with("combine-state");
        egui::Popup::open_id(&ctx, popup_id);
        let mut st = CombineState::fresh(item.id);
        st.active = true;
        st.selected = vec![ClipTransform::Trim, ClipTransform::UpperCase];
        ctx.data_mut(|d| d.insert_temp(state_id, st));

        // Frame 2: render open Combine menu so its rows register as focusable.
        let second_row_id = egui::Id::unique(("combine-row", ClipTransform::UpperCase));
        ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let _ = main_button(ui, &item, &ways, &shapes, &[], false, &marks, 0.0);
                });
            },
        )
        .textures_delta
        .clear();
        assert!(
            egui::Popup::is_id_open(&ctx, popup_id),
            "Combine menu popup should be open"
        );
        // Frame 3: focus the second checkbox row (`UPPER CASE`).
        ctx.memory_mut(|m| m.request_focus(second_row_id));
        ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let _ = main_button(ui, &item, &ways, &shapes, &[], false, &marks, 0.0);
                });
            },
        )
        .textures_delta
        .clear();
        assert_eq!(
            ctx.memory(|m| m.focused()),
            Some(second_row_id),
            "second Combine row should have keyboard focus"
        );

        // Frame 4: press Ctrl+Enter while the second Combine row has keyboard focus.
        let mut picked = None;
        let mut raw = egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        };
        raw.events.push(egui::Event::Key {
            key: Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        });
        ctx.run_ui(raw, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                picked = main_button(ui, &item, &ways, &shapes, &[], false, &marks, 0.0);
            });
        })
        .textures_delta
        .clear();

        match picked {
            Some(PutBack::Combined(selected)) => {
                assert_eq!(
                    selected,
                    vec![ClipTransform::Trim, ClipTransform::UpperCase],
                    "Ctrl+Enter must not toggle the focused Combine row"
                );
            }
            other => panic!("expected Combined([Trim, UpperCase]), got {other:?}"),
        }
        assert!(
            !egui::Popup::is_id_open(&ctx, popup_id),
            "Combine menu popup should close after Ctrl+Enter"
        );
    }
}
