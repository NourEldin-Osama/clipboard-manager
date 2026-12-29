//! The menu beside Copy: a search with Combine beside it, the actions that
//! fit the item, and what the lit one makes of it in a strip under them.
//!
//! One row is lit at a time. The arrow keys and the pointer both move it,
//! and Enter runs it, or ticks it while combining.

use super::details::PutBack;
use super::list_row::{one_line, text_lines};
use super::*;

/// How wide the menu is at least and at most.
const LEAST_WIDTH: f32 = 276.0;
const MOST_WIDTH: f32 = 340.0;

/// How tall its list is at least, however little room the window has, and
/// at most.
const LEAST_LIST: f32 = 120.0;
const MOST_LIST: f32 = 340.0;

/// The popup's search at its top, which a menu that opens upward leaves in
/// sight.
const POPUP_SEARCH: f32 = 46.0;

const GROUP_HEIGHT: f32 = 22.0;
const BUTTON_ROW: f32 = 30.0;

/// The lines of the result in the strip.
const RESULT_LINES: usize = 2;
/// The room beside and above the strip's text, and its symbol.
const RESULT_PAD: Vec2 = Vec2::new(10.0, 7.0);
const RESULT_SYMBOL: f32 = 14.0;
/// The room the count of lines takes beside the last line.
const RESULT_COUNT: f32 = 64.0;

/// One line of the menu.
struct MenuLine {
    group: String,
    icon: Icon,
    color: Color32,
    name: String,
    /// More words the search finds it by, beside its name and its group.
    other_words: String,
    /// A key or a count, at the far end.
    end: String,
    does: PutBack,
    /// The transforms whose result the strip shows; none for a line that
    /// makes no text.
    chain: Vec<ClipTransform>,
    /// Its transform, when Combine can use it with others.
    combinable: Option<ClipTransform>,
    /// Its place among the saved presets, when it is one.
    preset: Option<usize>,
}

impl MenuLine {
    fn has(&self, words: &[String]) -> bool {
        words.is_empty() || matches(words, &[&self.name, &self.group, &self.other_words])
    }
}

/// The lines in order: the other ways to copy, the saved presets, the
/// actions for this item, and adding it to the newest copy last.
fn menu_lines(
    item: &Item,
    ways: &[CopyWay],
    shapes: &[TextShape],
    presets: &[crate::config::CombinePreset],
    can_append: bool,
) -> Vec<MenuLine> {
    let mut lines: Vec<MenuLine> = ways
        .iter()
        .map(|way| {
            // The plain way of a picture is its text: the symbol of the quick
            // button that copies it.
            let is_image_text = item.kind == Kind::Image && way.paste == Paste::Plain;
            let (icon, color) = if is_image_text {
                let action = MenuAction::CopyImageText;
                (action.icon(), theme::action_color(action))
            } else {
                (way.paste.icon(), theme::paste_way_color(way.paste))
            };
            MenuLine {
                group: String::new(),
                icon,
                color,
                name: way.text.clone(),
                other_words: String::new(),
                end: way.keys.clone(),
                does: PutBack::AsItIs(way.paste),
                chain: Vec::new(),
                combinable: None,
                preset: None,
            }
        })
        .collect();
    if matches!(item.kind, Kind::Text | Kind::Link) {
        for (index, preset) in presets.iter().enumerate() {
            let chain: Vec<ClipTransform> = preset
                .transforms
                .iter()
                .filter_map(|id| ClipTransform::from_stable_id(id))
                .collect();
            if chain.is_empty() {
                continue;
            }
            lines.push(MenuLine {
                group: t!("group-presets"),
                icon: Icon::Merge,
                color: accent(),
                name: preset.name.clone(),
                other_words: String::new(),
                end: t!("preset-steps", count = chain.len()),
                does: PutBack::Combined(chain.clone()),
                chain,
                combinable: None,
                preset: Some(index),
            });
        }
    }
    lines.extend(shapes.iter().map(|shape| {
        let transform = match shape.action {
            MenuAction::Transform(transform) => Some(transform),
            _ => None,
        };
        let mut other_words = shape.action.other_words().unwrap_or_default();
        // One that says Paste now is still found by Copy.
        if shape.name.starts_with(&t!("item-paste")) {
            other_words = format!("{other_words} {}", t!("item-copy"));
        }
        MenuLine {
            group: shape.group.label(),
            icon: shape.action.icon(),
            color: theme::action_color(shape.action),
            name: shape.name.clone(),
            other_words,
            end: String::new(),
            does: PutBack::Action(shape.action),
            chain: transform.into_iter().collect(),
            combinable: transform.filter(|transform| transform.combinable()),
            preset: None,
        }
    }));
    if can_append {
        let action = MenuAction::AppendToNewest;
        lines.push(MenuLine {
            group: String::new(),
            icon: action.icon(),
            color: theme::action_color(action),
            name: t!("item-append-newest"),
            other_words: String::new(),
            end: String::new(),
            does: PutBack::Action(action),
            chain: Vec::new(),
            combinable: None,
            preset: None,
        });
    }
    lines
}

/// What some transforms make of the item: its first lines and how many it
/// has. Without lines, they leave nothing.
#[derive(Clone, Debug, PartialEq)]
struct ChainResult {
    chain: Vec<ClipTransform>,
    marks: crate::markdown::Marks,
    first_lines: Vec<String>,
    line_count: usize,
}

/// What the open menu keeps from frame to frame.
#[derive(Clone, Default)]
pub(super) struct MenuState {
    item_id: u64,
    search: String,
    /// The lit line, by its place among the lines shown.
    lit: usize,
    /// Whether a button or a line had the keyboard in the frame before: the
    /// arrow keys and Enter are then egui's.
    is_on_button: bool,
    is_combining: bool,
    /// The ticked transforms, in the order they were ticked in.
    ticked: Vec<ClipTransform>,
    is_naming_preset: bool,
    preset_name: String,
    /// The strip's result, kept until the lit action or the ticks change.
    result: Option<ChainResult>,
}

impl MenuState {
    pub(super) fn new(item_id: u64) -> Self {
        Self {
            item_id,
            ..Default::default()
        }
    }

    pub(super) fn is_for(&self, item: &Item) -> bool {
        self.item_id == item.id
    }

    /// Whether Ctrl+Enter takes the ticked transforms' result now.
    pub(super) fn takes_confirm(&self) -> bool {
        self.is_combining && !self.is_naming_preset && !self.ticked.is_empty()
    }

    fn clear_ticks(&mut self) {
        self.ticked.clear();
        self.is_naming_preset = false;
        self.preset_name.clear();
    }

    /// Ticks `transform` or takes its tick away. Of transforms that undo
    /// each other, as capital and small letters, the newest tick stays.
    fn toggle(&mut self, transform: ClipTransform) {
        if let Some(place) = self.ticked.iter().position(|&t| t == transform) {
            self.ticked.remove(place);
            return;
        }
        if let Some(group) = transform.conflict_group() {
            self.ticked.retain(|t| t.conflict_group() != Some(group));
        }
        self.ticked.push(transform);
    }

    /// What `chain` makes of `text`, worked out once.
    fn result_of(
        &mut self,
        text: &str,
        chain: &[ClipTransform],
        marks: &crate::markdown::Marks,
    ) -> &ChainResult {
        const LONGEST_LINE: usize = 200;
        let is_known = |kept: &ChainResult| kept.chain.as_slice() == chain && kept.marks == *marks;
        let kept = self.result.take().filter(is_known);
        self.result.insert(kept.unwrap_or_else(|| {
            let whole = apply_chain(text, chain, marks).unwrap_or_default();
            ChainResult {
                chain: chain.to_vec(),
                marks: *marks,
                first_lines: whole
                    .lines()
                    .take(RESULT_LINES)
                    .map(|line| line.chars().take(LONGEST_LINE).collect())
                    .collect(),
                line_count: whole.lines().count(),
            }
        }))
    }
}

/// The menu for one item, drawn inside the popup of the arrow beside Copy.
pub(super) struct CopyMenu<'a> {
    pub(super) item: &'a Item,
    /// The ways to copy after the main one.
    pub(super) ways: &'a [CopyWay],
    pub(super) shapes: &'a [TextShape],
    pub(super) presets: &'a [crate::config::CombinePreset],
    pub(super) can_append: bool,
    pub(super) marks: &'a crate::markdown::Marks,
    /// Whether the menu opened in this frame.
    pub(super) opened: bool,
    /// Whether the main button pastes; it copies otherwise.
    pub(super) pastes: bool,
    /// Whether Ctrl+Enter was pressed for the ticked transforms.
    pub(super) is_confirmed: bool,
    /// The button the menu hangs from, and whether it opens up from it.
    pub(super) button: Rect,
    pub(super) opens_up: bool,
}

impl CopyMenu<'_> {
    /// Draws the menu and gives what was picked, closing it when done.
    pub(super) fn show(&self, ui: &mut Ui, state: &mut MenuState) -> Option<PutBack> {
        let lines = menu_lines(
            self.item,
            self.ways,
            self.shapes,
            self.presets,
            self.can_append,
        );
        let can_combine = lines.iter().filter(|l| l.combinable.is_some()).count() >= 2;
        let names = lines.iter().map(|l| (l.name.as_str(), l.end.as_str()));
        let width = menu_width(ui, names).clamp(LEAST_WIDTH, MOST_WIDTH);
        ui.set_width(width);
        ui.spacing_mut().item_spacing.y = 0.0;

        // The search has the keyboard, so its arrow keys and Enter are taken
        // before it is drawn.
        let takes_keys = !state.is_naming_preset && !std::mem::take(&mut state.is_on_button);
        let pressed = |ui: &mut Ui, key: Key| {
            takes_keys && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key))
        };
        let is_down = pressed(ui, Key::ArrowDown);
        let is_up = pressed(ui, Key::ArrowUp);
        let is_enter = pressed(ui, Key::Enter);

        let search_id = ui.scope_id().with("search");
        self.top_row(ui, state, search_id, width, can_combine);
        ui.add_space(space::SMALL);

        let words = search_words(&state.search);
        let shown: Vec<(usize, &MenuLine)> = lines
            .iter()
            .enumerate()
            .filter(|(_, line)| !state.is_combining || line.combinable.is_some())
            .filter(|(_, line)| line.has(&words))
            .collect();
        let last = shown.len().saturating_sub(1);
        state.lit = state.lit.min(last);
        if is_down {
            state.lit = if state.lit == last { 0 } else { state.lit + 1 };
        }
        if is_up {
            state.lit = state.lit.checked_sub(1).unwrap_or(last);
        }

        let mut chosen = None;
        let mut picked = is_enter.then_some(state.lit);
        let most = self.list_room(ui, state);
        steady_list(ui, search_id.with("list"), self.opened, most, |ui| {
            // Room for the scroll bar beside the rows.
            ui.set_width(width - space::SMALL);
            ui.spacing_mut().item_spacing.y = 0.0;
            if shown.is_empty() {
                nothing_matches(ui, width - space::SMALL, &t!("menu-filter-empty"));
            }
            let mut group: Option<&str> = None;
            for (place, (index, line)) in shown.iter().enumerate() {
                let top = ui.cursor().top();
                if group != Some(line.group.as_str()) {
                    start_group(ui, &line.group, group.is_none());
                    group = Some(&line.group);
                }
                let is_ticked = state.is_combining.then(|| {
                    let is_in = |t: ClipTransform| state.ticked.contains(&t);
                    line.combinable.is_some_and(is_in)
                });
                let row = menu_row(ui, row_id(*index), line, place == state.lit, is_ticked);
                if (is_down || is_up) && place == state.lit {
                    // With its group's name, when it is the group's first.
                    ui.scroll_to_rect(row.rect.with_min_y(top), None);
                }
                let is_moved_over = row.hovered() && ui.input(|i| i.pointer.delta() != Vec2::ZERO);
                if (is_moved_over || row.gained_focus()) && place != state.lit {
                    state.lit = place;
                    ui.ctx().request_repaint();
                }
                state.is_on_button |= row.has_focus();
                if row.clicked() {
                    picked = Some(place);
                }
                if let Some(preset) = line.preset {
                    let delete = delete_preset(ui, row.rect);
                    state.is_on_button |= delete.has_focus();
                    if delete.clicked() {
                        chosen = Some(PutBack::DeletePreset(preset));
                        picked = None;
                    }
                }
            }
        });

        if let Some((_, line)) = picked.and_then(|place| shown.get(place)) {
            let is_shift = ui.input(|i| i.modifiers.shift);
            match line.combinable {
                Some(transform) if state.is_combining || (is_shift && can_combine) => {
                    if !state.is_combining {
                        state.is_combining = true;
                        // The lines Combine can't use go: the lit one moves up.
                        state.lit = shown
                            .iter()
                            .filter_map(|(_, line)| line.combinable)
                            .position(|t| t == transform)
                            .unwrap_or_default();
                    }
                    state.toggle(transform);
                }
                _ => {
                    chosen = Some(line.does.clone());
                    ui.close();
                }
            }
        }

        // Nothing in a picture's menu makes text.
        if lines.iter().all(|line| line.chain.is_empty()) {
            return chosen;
        }
        ui.add_space(space::SMALL);
        let chain = match shown.get(state.lit) {
            _ if !state.ticked.is_empty() => state.ticked.clone(),
            Some((_, line)) => line.chain.clone(),
            None => Vec::new(),
        };
        let is_empty = self.result(ui, state, &chain, width);
        if state.is_combining {
            ui.add_space(space::SMALL);
            let is_ready = !state.ticked.is_empty() && !is_empty;
            chosen = self.combine_buttons(ui, state, is_ready, width).or(chosen);
        }
        chosen
    }

    /// How tall the list may get: the window's room on the menu's side of
    /// the button, without what is over and under the list.
    fn list_room(&self, ui: &Ui, state: &MenuState) -> f32 {
        const SEARCH_AND_RESULT: f32 = 98.0;
        const EDGES: f32 = 40.0;
        const BUTTONS: f32 = 50.0;
        const PRESET_NAME: f32 = 40.0;
        let window = ui.ctx().content_rect();
        let room = if self.opens_up {
            self.button.top() - window.top() - POPUP_SEARCH
        } else {
            window.bottom() - self.button.bottom()
        };
        let buttons = if state.is_combining { BUTTONS } else { 0.0 };
        let name = if state.is_naming_preset {
            PRESET_NAME
        } else {
            0.0
        };
        (room - SEARCH_AND_RESULT - EDGES - buttons - name).clamp(LEAST_LIST, MOST_LIST)
    }

    /// The search, and Combine at its far end.
    fn top_row(
        &self,
        ui: &mut Ui,
        state: &mut MenuState,
        search_id: egui::Id,
        width: f32,
        can_combine: bool,
    ) {
        let shade = if state.is_combining {
            text_shade(accent(), ui.visuals().dark_mode)
        } else {
            ui.visuals().text_color()
        };
        let job = pill_job(&t!("combine-toggle"), size::SMALL, shade, None);
        let pill_width = if can_combine {
            icons::pill_width(ui, job.clone()) + space::SMALL
        } else {
            0.0
        };
        row(ui, |ui| {
            let before = state.search.clone();
            let field = menu_search(
                ui,
                &mut state.search,
                search_id,
                &t!("menu-filter-hint"),
                width - pill_width,
            );
            if self.opened {
                field.request_focus();
            }
            if state.search != before {
                state.lit = 0;
            }
            if !can_combine {
                return;
            }
            let icon = if state.is_combining {
                Icon::Check
            } else {
                Icon::Merge
            };
            let pill = icons::pill(ui, icon, job, accent(), state.is_combining);
            let pill = tip(pill, &t!("combine-toggle-hint"));
            state.is_on_button |= pill.has_focus();
            if pill.clicked() {
                state.is_combining = !state.is_combining;
                state.lit = 0;
                state.clear_ticks();
            }
        });
    }

    /// The strip with what `chain` makes of the item, always as tall, so the
    /// menu never moves. Gives whether it makes nothing.
    fn result(
        &self,
        ui: &mut Ui,
        state: &mut MenuState,
        chain: &[ClipTransform],
        width: f32,
    ) -> bool {
        let result = state.result_of(&self.item.text, chain, self.marks);
        let font = FontId::proportional(size::SMALL);
        let line_height = ui.fonts_mut(|f| f.row_height(&font)) + 1.0;
        let height = line_height * RESULT_LINES as f32 + RESULT_PAD.y * 2.0;
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
        let (text, weak) = (ui.visuals().text_color(), ui.visuals().weak_text_color());
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(radius::MEDIUM),
            note_fill(ui.visuals().dark_mode),
        );
        let eye = Rect::from_center_size(
            Pos2::new(
                rect.left() + RESULT_PAD.x + RESULT_SYMBOL / 2.0,
                rect.top() + RESULT_PAD.y + line_height / 2.0,
            ),
            Vec2::splat(RESULT_SYMBOL),
        );
        icons::paint(ui.painter(), flip(rect, eye), Icon::Eye, weak);

        let inset = RESULT_PAD.x + RESULT_SYMBOL + space::SMALL;
        let room = width - inset - RESULT_PAD.x;
        let has_more = result.line_count > RESULT_LINES;
        let words = result.first_lines.join("\n");
        let galleys = match result.first_lines.as_slice() {
            [] => {
                let words = if chain.is_empty() {
                    t!("menu-no-result")
                } else {
                    t!("combine-empty-result")
                };
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &words));
                text_lines(ui, &words, &[], font.clone(), weak, room, RESULT_LINES)
            }
            // A single line may go on in the second.
            [only] => text_lines(ui, only, &[], font.clone(), text, room, RESULT_LINES),
            lines => lines
                .iter()
                .enumerate()
                .map(|(index, line)| {
                    let has_count = has_more && index + 1 == RESULT_LINES;
                    let room = room - if has_count { RESULT_COUNT } else { 0.0 };
                    one_line(ui, line, &[], font.clone(), text, room)
                })
                .collect(),
        };
        if !words.is_empty() {
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &words));
        }
        // A result reads from its own side in both languages, so code keeps
        // its indentation; the app's own words read from the app's side.
        let from_right = if result.first_lines.is_empty() {
            i18n::rtl()
        } else {
            result.first_lines.iter().any(|line| bidi::has_rtl(line))
        };
        if has_more {
            // At the end of the last line, never over it.
            let count = t!("item-shape-lines", count = result.line_count);
            let count = one_line(ui, &count, &[], font, weak, RESULT_COUNT);
            let x = if from_right {
                rect.left() + RESULT_PAD.x
            } else {
                rect.right() - RESULT_PAD.x - count.size().x
            };
            let y = rect.bottom() - RESULT_PAD.y - count.size().y;
            ui.painter().galley(Pos2::new(x, y), count, weak);
        }
        // The symbol is at the app's reading start.
        let (before, after) = if i18n::rtl() {
            (RESULT_PAD.x, inset)
        } else {
            (inset, RESULT_PAD.x)
        };
        let mut y = rect.top() + RESULT_PAD.y;
        for galley in galleys {
            let size = galley.size();
            let x = if from_right {
                rect.right() - after - size.x
            } else {
                rect.left() + before
            };
            ui.painter().galley(Pos2::new(x, y), galley, text);
            y += size.y + 1.0;
        }
        result.first_lines.is_empty()
    }

    /// Copy the result, keep the ticked transforms as a preset, or start
    /// over.
    fn combine_buttons(
        &self,
        ui: &mut Ui,
        state: &mut MenuState,
        is_ready: bool,
        width: f32,
    ) -> Option<PutBack> {
        let mut chosen = None;
        let count = state.ticked.len();
        let can_save = count >= 2 && is_ready;
        state.is_naming_preset &= can_save;
        let mut saves = false;
        let name_id = ui.scope_id().with("preset-name");
        if state.is_naming_preset {
            saves = ui.memory(|m| m.has_focus(name_id))
                && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Enter));
            let hint = t!("preset-name-hint");
            menu_field(
                ui,
                Icon::Save,
                &mut state.preset_name,
                name_id,
                &hint,
                width,
            );
            ui.add_space(space::SMALL);
        }
        row_of(ui, BUTTON_ROW, |ui| {
            ui.spacing_mut().item_spacing.x = space::SMALL;
            ui.spacing_mut().button_padding = Vec2::new(space::MEDIUM, space::SMALL);
            let round = CornerRadius::same(radius::MEDIUM);
            let label = if self.pastes {
                t!("combine-paste-result", count = count)
            } else {
                t!("combine-copy-result", count = count)
            };
            let take = egui::Button::new(txt(&label, size::CONTROL, Some(Color32::WHITE)))
                .fill(button_fill(accent()))
                .corner_radius(round);
            let take = ui.add_enabled(is_ready, take);
            state.is_on_button |= take.has_focus();
            if take.clicked() || (is_ready && self.is_confirmed) {
                chosen = Some(PutBack::Combined(state.ticked.clone()));
                ui.close();
            }
            if can_save {
                let save = txt(&t!("combine-save-preset"), size::CONTROL, None);
                let save = ui.add(egui::Button::new(save).corner_radius(round));
                state.is_on_button |= save.has_focus();
                if save.clicked() && state.is_naming_preset {
                    saves = true;
                } else if save.clicked() {
                    state.is_naming_preset = true;
                    ui.memory_mut(|m| m.request_focus(name_id));
                }
            }
            if count > 0 {
                far(ui, |ui| {
                    let side = Vec2::splat(BUTTON_ROW);
                    let label = t!("combine-reset");
                    let reset =
                        icon_button_ex(ui, Icon::Reset, &label, side, menus::ICON, None, None);
                    state.is_on_button |= reset.has_focus();
                    if reset.clicked() {
                        state.clear_ticks();
                    }
                });
            }
        });
        let name = state.preset_name.trim().to_string();
        if saves && !name.is_empty() {
            chosen = Some(PutBack::SavePreset(name, state.ticked.clone()));
            state.is_naming_preset = false;
            state.preset_name.clear();
        }
        chosen
    }
}

/// The room and the name that start a group; a line above one without a
/// name.
fn start_group(ui: &mut Ui, name: &str, is_first: bool) {
    if name.is_empty() {
        if !is_first {
            ui.add_space(space::TINY);
            divider(ui);
            ui.add_space(space::TINY);
        }
        return;
    }
    if !is_first {
        ui.add_space(space::SMALL);
    }
    let weak = ui.visuals().weak_text_color();
    row_of(ui, GROUP_HEIGHT, |ui| {
        // As tall in the frame that measures the menu as in the ones after.
        ui.set_min_height(GROUP_HEIGHT);
        ui.add_space(menus::TEXT_START);
        lbl(ui, name, size::SMALL, weak);
    });
}

fn row_id(index: usize) -> egui::Id {
    egui::Id::unique(("copy-menu-row", index))
}

/// The cross at the far end of a preset's row.
fn delete_preset(ui: &mut Ui, row: Rect) -> egui::Response {
    let side = Vec2::splat(SMALL_CLOSE_BUTTON);
    let center = Pos2::new(
        row.right() - space::TINY - SMALL_CLOSE_BUTTON / 2.0,
        row.center().y,
    );
    let at = flip(row, Rect::from_center_size(center, side));
    let mut corner = ui.new_child(egui::UiBuilder::new().max_rect(at));
    let label = t!("preset-delete");
    let cross = SMALL_CLOSE_CROSS;
    icon_button_ex(&mut corner, Icon::Close, &label, side, cross, None, None)
}

/// One row: a tick box while combining, the action's symbol in its colour,
/// its name, and a key or a count at the far end.
fn menu_row(
    ui: &mut Ui,
    id: egui::Id,
    line: &MenuLine,
    is_lit: bool,
    is_ticked: Option<bool>,
) -> egui::Response {
    const TICK_BOX: f32 = 16.0;
    const SYMBOL: f32 = 18.0;
    let size = Vec2::new(ui.available_width(), menus::ROW + menus::ROW_GAP);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let resp = ui.interact(rect, id, Sense::click());
    resp.widget_info(|| match is_ticked {
        Some(on) => egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, &line.name),
        None => egui::WidgetInfo::labeled(egui::Role::Button, true, &line.name),
    });
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let dark = ui.visuals().dark_mode;
    let (text, weak) = if is_lit {
        (
            ui.visuals().strong_text_color(),
            ui.visuals().weak_text_color(),
        )
    } else {
        (ui.visuals().text_color(), ui.visuals().weak_text_color())
    };
    if is_lit {
        let fill = if resp.is_pointer_button_down_on() {
            chosen_pill(accent(), dark)
        } else {
            selected_row(accent(), dark)
        };
        ui.painter()
            .rect_filled(rect, CornerRadius::same(radius::MEDIUM), fill);
    }
    let square = |middle: f32, side: f32| {
        let center = Pos2::new(rect.left() + middle, rect.center().y);
        flip(rect, Rect::from_center_size(center, Vec2::splat(side)))
    };
    let mut start = menus::TEXT_START;
    if let Some(is_on) = is_ticked {
        let tick = square(start + TICK_BOX / 2.0, TICK_BOX);
        let round = CornerRadius::same(radius::SMALL);
        if is_on {
            ui.painter().rect_filled(tick, round, button_fill(accent()));
            let check = tick.shrink(2.0);
            icons::paint(ui.painter(), check, Icon::Check, Color32::WHITE);
        } else {
            let edge = Stroke::new(1.3, weak);
            ui.painter()
                .rect_stroke(tick, round, edge, egui::StrokeKind::Inside);
        }
        start += TICK_BOX + space::SMALL;
    }
    let shade = theme::symbol_shade(line.color, dark);
    let symbol = square(start + SYMBOL / 2.0, SYMBOL);
    icons::paint(ui.painter(), symbol, line.icon, shade);
    start += SYMBOL + space::SMALL + space::TINY;

    let mut end = menus::TEXT_START;
    if line.preset.is_some() {
        end += SMALL_CLOSE_BUTTON;
    }
    if !line.end.is_empty() {
        let font = FontId::proportional(size::SMALL);
        let keys = one_line(ui, &line.end, &[], font, weak, rect.width() * 0.4);
        let at = Pos2::new(
            rect.right() - end - keys.size().x,
            rect.center().y - keys.size().y / 2.0,
        );
        end += keys.size().x + space::SMALL;
        let at = flip(rect, Rect::from_min_size(at, keys.size()));
        ui.painter().galley(at.min, keys, weak);
    }
    let font = FontId::proportional(size::BODY);
    let name = one_line(ui, &line.name, &[], font, text, rect.width() - start - end);
    let at = Pos2::new(rect.left() + start, rect.center().y - name.size().y / 2.0);
    let at = flip(rect, Rect::from_min_size(at, name.size()));
    ui.painter().galley(at.min, name, text);
    resp
}

#[cfg(test)]
mod tests {
    use super::super::details::main_button;
    use super::*;
    use crate::app::text_shapes::ShapeGroup;
    use crate::store::Origin;

    /// The main button with its menu, driven by key presses alone.
    struct Bench {
        ctx: egui::Context,
        item: Item,
        ways: Vec<CopyWay>,
        shapes: Vec<TextShape>,
        /// The names and places of the frame before.
        places: std::cell::RefCell<Vec<(String, Rect)>>,
    }

    impl Bench {
        /// `text` with these transforms on offer, and the menu open.
        fn open(text: &str, transforms: &[ClipTransform]) -> Self {
            let way = |text: &str, paste| CopyWay {
                text: text.into(),
                keys: String::new(),
                paste,
            };
            let shape = |&transform: &ClipTransform| TextShape {
                group: ShapeGroup::LinesCase,
                action: MenuAction::Transform(transform),
                name: format!("{transform:?}"),
            };
            let bench = Self {
                ctx: crate::test_ui::window_with_icons(),
                item: Item::new(42, Kind::Text, Origin::Clipboard, text.into()),
                ways: vec![way("Copy", Paste::No), way("Copy plainly", Paste::Plain)],
                shapes: transforms.iter().map(shape).collect(),
                places: Default::default(),
            };
            bench.frame(vec![]);
            let arrow = bench.ctx.read_response(arrow_id()).expect("the arrow");
            bench.click(arrow.rect.center());
            assert!(bench.is_open(), "a click on the arrow opens the menu");
            bench
        }

        fn frame(&self, events: Vec<egui::Event>) -> Option<PutBack> {
            let marks = crate::markdown::Marks::default();
            let mut picked = None;
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(480.0, 620.0))),
                events,
                ..Default::default()
            };
            let output = crate::test_ui::frame(&self.ctx, input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let (item, ways, shapes) = (&self.item, &self.ways, &self.shapes);
                    let button = main_button(ui, item, ways, shapes, &[], false, &marks, 0.0);
                    picked = picked.take().or(button);
                });
            });
            *self.places.borrow_mut() = crate::test_ui::spoken(output).1;
            picked
        }

        fn click(&self, at: Pos2) -> Option<PutBack> {
            self.frame(vec![egui::Event::PointerMoved(at)]);
            let button = |pressed| egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            let picked = self.frame(vec![button(true)]);
            let picked = picked.or(self.frame(vec![button(false)]));
            picked.or(self.frame(vec![egui::Event::PointerGone]))
        }

        /// Clicks what a screen reader calls `name`.
        fn click_on(&self, name: &str) -> Option<PutBack> {
            let places = self.places.borrow().clone();
            let place = places.iter().find(|(said, _)| said == name);
            let (_, rect) = place.unwrap_or_else(|| panic!("{name} in {places:?}"));
            self.click(rect.center())
        }

        fn press_with(&self, key: Key, modifiers: egui::Modifiers) -> Option<PutBack> {
            let event = |pressed| egui::Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            };
            let picked = self.frame(vec![event(true)]);
            picked.or(self.frame(vec![event(false)]))
        }

        fn press(&self, key: Key) -> Option<PutBack> {
            self.press_with(key, egui::Modifiers::NONE)
        }

        fn state(&self) -> MenuState {
            let id = arrow_id().with("menu-state");
            self.ctx
                .data(|d| d.get_temp(id))
                .expect("the menu was drawn")
        }

        fn change(&self, change: impl FnOnce(&mut MenuState)) {
            let mut state = self.state();
            change(&mut state);
            let id = arrow_id().with("menu-state");
            self.ctx.data_mut(|d| d.insert_temp(id, state));
        }

        fn is_open(&self) -> bool {
            egui::Popup::is_id_open(&self.ctx, arrow_id().with("menu-popup"))
        }

        fn height(&self) -> f32 {
            let id = arrow_id().with("menu-popup");
            let rect = self.ctx.memory(|m| m.area_rect(id)).expect("the menu");
            rect.height()
        }
    }

    fn arrow_id() -> egui::Id {
        egui::Id::unique("details-more-ways")
    }

    fn picks(picked: Option<PutBack>, transform: ClipTransform) -> bool {
        matches!(picked, Some(PutBack::Action(MenuAction::Transform(t))) if t == transform)
    }

    const LINES: [ClipTransform; 4] = [
        ClipTransform::SortLines,
        ClipTransform::ReverseLines,
        ClipTransform::UpperCase,
        ClipTransform::LowerCase,
    ];

    #[test]
    fn enter_runs_the_lit_action() {
        let bench = Bench::open("b\na\nc", &LINES);
        // The first line is the other way to copy.
        assert_eq!(bench.state().lit, 0);
        bench.press(Key::ArrowDown);
        bench.press(Key::ArrowDown);
        assert!(picks(bench.press(Key::Enter), ClipTransform::ReverseLines));
        assert!(!bench.is_open(), "it closes the menu");
    }

    #[test]
    fn the_arrows_go_round_and_the_menu_keeps_its_height() {
        let bench = Bench::open("b\na\nc", &LINES);
        let height = bench.height();
        bench.press(Key::ArrowUp);
        assert_eq!(bench.state().lit, LINES.len(), "up from the first");
        for _ in 0..=LINES.len() {
            bench.press(Key::ArrowDown);
            assert_eq!(bench.height(), height);
        }
        assert_eq!(bench.state().lit, LINES.len(), "and round again");
    }

    #[test]
    fn enter_runs_the_first_action_found() {
        let bench = Bench::open("b\na\nc", &LINES);
        bench.press(Key::ArrowDown);
        bench.frame(vec![egui::Event::Text("lower".into())]);
        assert_eq!(bench.state().search, "lower", "the search has the keyboard");
        assert!(picks(bench.press(Key::Enter), ClipTransform::LowerCase));
    }

    #[test]
    fn enter_ticks_while_combining_and_ctrl_enter_takes_the_result() {
        let bench = Bench::open("b\na\nc", &LINES);
        bench.change(|state| state.is_combining = true);
        // Only what can be combined is left, so the first line is a transform.
        assert!(bench.press(Key::Enter).is_none());
        bench.press(Key::ArrowDown);
        bench.press(Key::ArrowDown);
        assert!(bench.press(Key::Enter).is_none());
        let ticked = [ClipTransform::SortLines, ClipTransform::UpperCase];
        assert_eq!(bench.state().ticked, ticked);
        bench.frame(vec![]);
        let result = bench.state().result.expect("a result");
        assert_eq!(
            (result.first_lines, result.line_count),
            (vec!["A".into(), "B".into()], 3)
        );
        let picked = bench.press_with(Key::Enter, egui::Modifiers::COMMAND);
        assert!(matches!(picked, Some(PutBack::Combined(t)) if t == ticked));
        assert!(!bench.is_open(), "it closes the menu");
    }

    #[test]
    fn ctrl_enter_leaves_the_row_with_the_keyboard_as_it_is() {
        let bench = Bench::open(
            "  hello  ",
            &[ClipTransform::Trim, ClipTransform::UpperCase],
        );
        let ticked = vec![ClipTransform::Trim, ClipTransform::UpperCase];
        bench.change(|state| {
            state.is_combining = true;
            state.ticked = ticked.clone();
        });
        bench.frame(vec![]);
        // After the other way to copy and Trim.
        let row = row_id(2);
        bench.ctx.memory_mut(|m| m.request_focus(row));
        bench.frame(vec![]);
        assert_eq!(bench.ctx.memory(|m| m.focused()), Some(row));
        let picked = bench.press_with(Key::Enter, egui::Modifiers::COMMAND);
        assert!(matches!(picked, Some(PutBack::Combined(t)) if t == ticked));
    }

    /// Ticks two transforms with the pointer and opens the preset's name.
    fn naming_a_preset() -> Bench {
        let bench = Bench::open("b\na\nc", &LINES);
        bench.click_on(&t!("combine-toggle"));
        bench.click_on("SortLines");
        bench.click_on("UpperCase");
        bench.click_on(&t!("combine-save-preset"));
        assert!(bench.state().is_naming_preset);
        bench.frame(vec![egui::Event::Text("Tidy".into())]);
        assert_eq!(bench.state().preset_name, "Tidy", "it has the keyboard");
        bench
    }

    fn saves(picked: Option<PutBack>) -> bool {
        let ticked = [ClipTransform::SortLines, ClipTransform::UpperCase];
        matches!(picked, Some(PutBack::SavePreset(name, t)) if name == "Tidy" && t == ticked)
    }

    #[test]
    fn a_preset_is_saved_with_enter_or_with_the_button() {
        let bench = naming_a_preset();
        assert!(saves(bench.press(Key::Enter)));
        assert!(!bench.state().is_naming_preset);
        assert!(bench.is_open(), "the menu stays, to copy the result");
        let bench = naming_a_preset();
        assert!(saves(bench.click_on(&t!("combine-save-preset"))));
    }

    #[test]
    fn shift_and_a_click_start_combining() {
        let bench = Bench::open("b\na\nc", &LINES);
        bench.press(Key::ArrowDown);
        bench.press(Key::ArrowDown);
        let shift = egui::Modifiers::SHIFT;
        bench.frame(vec![egui::Event::ModifiersChanged(shift)]);
        assert!(bench.click_on("ReverseLines").is_none());
        let state = bench.state();
        assert!(state.is_combining);
        assert_eq!(state.ticked, [ClipTransform::ReverseLines]);
        assert_eq!(state.lit, 1, "the other way to copy is gone");
    }

    #[test]
    fn a_new_tick_replaces_the_one_it_undoes() {
        let marks = crate::markdown::Marks::default();
        let mut state = MenuState::new(1);
        state.toggle(ClipTransform::UpperCase);
        state.toggle(ClipTransform::LowerCase);
        assert_eq!(state.ticked, [ClipTransform::LowerCase]);
        state.toggle(ClipTransform::Trim);
        let ticked = [ClipTransform::LowerCase, ClipTransform::Trim];
        assert_eq!(state.ticked, ticked);
        let result = state.result_of("  Hello WORLD  ", &ticked, &marks).clone();
        assert_eq!(result.first_lines, ["hello world"]);
        state.toggle(ClipTransform::LowerCase);
        assert_eq!(state.ticked, [ClipTransform::Trim]);
        let result = state.result_of("  Hello WORLD  ", &[ClipTransform::Trim], &marks);
        assert_eq!(result.first_lines, ["Hello WORLD"]);
    }

    /// An action is found by the name it had before: by Copy while it says
    /// Paste, and by the older Arabic names.
    fn check_the_search_finds_old_words() {
        let shape = |transform, name: String| TextShape {
            group: ShapeGroup::FormatConvert,
            action: MenuAction::Transform(transform),
            name,
        };
        let shapes = [
            shape(
                ClipTransform::JsonToYaml,
                t!("item-shape-json-yaml", does = "paste"),
            ),
            shape(ClipTransform::JoinComma, t!("item-shape-join-comma")),
            shape(
                ClipTransform::EscapeJsonString,
                t!("item-shape-escape-json"),
            ),
            shape(
                ClipTransform::UnescapeJsonString,
                t!("item-shape-unescape-json"),
            ),
            shape(
                ClipTransform::UrlWithoutQuery,
                t!("item-shape-url-no-query", does = "paste"),
            ),
        ];
        let item = Item::new(1, Kind::Text, Origin::Clipboard, "a".into());
        let lines = menu_lines(&item, &[], &shapes, &[], false);
        let old_names = [
            t!("item-shape-json-yaml", does = "copy"),
            t!("menu-words-join-comma"),
            t!("menu-words-escape-json"),
            t!("menu-words-unescape-json"),
            t!("menu-words-url-no-query"),
        ];
        for (line, old_name) in lines.iter().zip(&old_names) {
            assert!(line.has(&search_words(old_name)), "{old_name}");
            assert!(line.has(&search_words(&line.name)), "{}", line.name);
        }
        assert!(!lines[1].has(&search_words(&t!("item-copy"))));
    }

    crate::test_ui::arabic_test_pair!(
        the_search_finds_old_words,
        the_search_finds_old_words_right_to_left,
        the_search_finds_old_words_in_arabic,
        check_the_search_finds_old_words
    );

    /// The strip's lines start at the side the result reads from, whatever
    /// the app's language, and the count of lines is never over them.
    fn check_the_result_reads_from_its_own_side() {
        let json = "{\n  \"name\": \"orders\",\n  \"retries\": 3\n}";
        let arabic = "مرحبًا أستاذ\nالاجتماع يوم الخميس\nشكرًا";
        for (text, from_right) in [(json, false), (arabic, true)] {
            let ctx = crate::test_ui::window_with_icons();
            let item = Item::new(1, Kind::Text, Origin::Clipboard, text.into());
            let menu = CopyMenu {
                item: &item,
                ways: &[],
                shapes: &[],
                presets: &[],
                can_append: false,
                marks: &crate::markdown::Marks::default(),
                opened: false,
                pastes: false,
                is_confirmed: false,
                button: Rect::NOTHING,
                opens_up: false,
            };
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 300.0))),
                ..Default::default()
            };
            let output = crate::test_ui::frame(&ctx, input, |ui| {
                let mut state = MenuState::new(1);
                menu.result(ui, &mut state, &[ClipTransform::Trim], LEAST_WIDTH);
            });
            let places: Vec<Rect> = output
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) => Some(text.galley.rect.translate(text.pos.to_vec2())),
                    _ => None,
                })
                .collect();
            let [count, first, second] = places.as_slice() else {
                panic!("the count and two lines: {places:?}");
            };
            let start = |line: &Rect| {
                if from_right {
                    line.right()
                } else {
                    line.left()
                }
            };
            assert!((start(first) - start(second)).abs() < 1.0, "{places:?}");
            assert!(!count.intersects(*second), "{places:?}");
            assert_eq!(
                count.center().x < second.center().x,
                from_right,
                "{places:?}"
            );
        }
    }

    crate::test_ui::arabic_test_pair!(
        the_result_reads_from_its_own_side,
        the_result_reads_from_its_own_side_right_to_left,
        the_result_reads_from_its_own_side_in_arabic,
        check_the_result_reads_from_its_own_side
    );

    fn check_rows_stay_in_the_menu() {
        let ctx = crate::test_ui::window_with_icons();
        let line = |end: &str, preset| MenuLine {
            group: String::new(),
            icon: Icon::Merge,
            color: accent(),
            name: "A preset with a name too long for one row of the menu".into(),
            other_words: String::new(),
            end: end.into(),
            does: PutBack::Combined(vec![]),
            chain: vec![],
            combinable: None,
            preset,
        };
        let lines = [
            line("", None),
            line("Ctrl+Shift+Enter", None),
            line("3", Some(0)),
        ];
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 300.0))),
            ..Default::default()
        };
        let mut rows = Vec::new();
        let output = crate::test_ui::frame(&ctx, input, |ui| {
            ui.set_width(LEAST_WIDTH);
            rows.clear();
            for (index, line) in lines.iter().enumerate() {
                for is_ticked in [None, Some(true)] {
                    let id = row_id(index).with(is_ticked);
                    rows.push(menu_row(ui, id, line, index == 0, is_ticked).rect);
                }
            }
        });
        for row in &rows {
            assert!(row.width() <= LEAST_WIDTH, "{row:?}");
        }
        for clipped in &output.shapes {
            if let egui::Shape::Text(text) = &clipped.shape {
                let place = text.galley.rect.translate(text.pos.to_vec2());
                let row = rows.iter().find(|row| row.contains(place.center()));
                let row = row.expect("a row");
                assert!(
                    row.x_range().contains(place.left()) && row.x_range().contains(place.right()),
                    "{:?} at {place:?} leaves {row:?}",
                    text.galley.text()
                );
            }
        }
    }

    crate::test_ui::arabic_test_pair!(
        rows_stay_in_the_menu,
        rows_stay_in_the_menu_right_to_left,
        rows_stay_in_the_menu_in_arabic,
        check_rows_stay_in_the_menu
    );
}
