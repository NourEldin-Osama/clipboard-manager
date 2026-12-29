//! The list view and the rows it paints.

pub(super) use super::list_row::*;
use super::*;

/// Room between a row's edge and what it shows. With the list panel's
/// margin, the content lines up 16 points from the window's edge, as the
/// search field, the cards and the status bar do.
pub(super) const ROW_PADDING: f32 = 8.0;

/// In a wide window, List view keeps its rows at most this wide, centred,
/// so the time and the pin stay near the text.
const LIST_MAX_WIDTH: f32 = 900.0;

/// Height of the link between the strong and the weaker matches.
pub(super) const WEAKER_LINE: f32 = 48.0;

/// The room rows keep at the right edge of their scroll area, where the
/// scroll bar's handle floats in every language: the handle's width at
/// rest and a gap.
pub(super) fn handle_room(ui: &Ui) -> f32 {
    ui.spacing().scroll.floating_width + space::TINY
}

/// Where the rows go across a scroll area `full` wide: how far from its
/// start, and how wide. They keep clear of the scroll bar's handle. In List
/// view (`centred`) they are at most `LIST_MAX_WIDTH` wide, in the middle of
/// the area as long as that keeps them clear.
fn rows_across(ui: &Ui, full: f32, centred: bool) -> (f32, f32) {
    let usable = (full - handle_room(ui)).max(0.0);
    let width = if centred {
        usable.min(LIST_MAX_WIDTH)
    } else {
        usable
    };
    (((full - width) / 2.0).min(usable - width), width)
}

/// The link between the strong matches and the `count` weaker ones,
/// across `rect`: it shows them below it, or hides them while `open`.
/// Returns whether it was clicked.
pub(super) fn weaker_line(ui: &Ui, rect: Rect, count: usize, open: bool) -> bool {
    let text = if open {
        t!("list-hide-weaker", count = count)
    } else {
        t!("list-show-weaker", count = count)
    };
    let resp = ui.interact(rect, egui::Id::unique("weaker-link"), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &text));
    let color = ui.visuals().hyperlink_color;
    let font = FontId::proportional(size::BODY);
    let text_w = ui
        .fonts_mut(|f| f.layout_no_wrap(text.clone(), font.clone(), color))
        .size()
        .x;
    let (icon, gap) = (16.0, 6.0);
    // As wide as the results, so it reads as their continuation, but quiet:
    // a link with its arrow at their start, a background only under the
    // pointer.
    let row = rect.shrink2(Vec2::new(0.0, 6.0));
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(
            row,
            CornerRadius::same(radius::MEDIUM),
            ui.visuals().widgets.hovered.weak_bg_fill,
        );
    }
    let content = flip(
        row,
        Rect::from_min_size(
            Pos2::new(row.left() + 16.0, row.center().y - 12.0),
            Vec2::new(icon + gap + text_w, 24.0),
        ),
    );
    let icon_rect = Rect::from_min_size(
        Pos2::new(content.left(), content.center().y - icon / 2.0),
        Vec2::splat(icon),
    );
    // The arrow points down to what it shows, and up while open.
    let icon_rect = flip(content, icon_rect);
    if open {
        icons::paint_turned(p, icon_rect, Icon::Dropdown, color);
    } else {
        icons::paint(p, icon_rect, Icon::Dropdown, color);
    }
    let start = Pos2::new(content.left() + icon + gap, content.center().y);
    let start = flip(content, Rect::from_min_size(start, Vec2::ZERO)).min;
    paint_text(
        ui,
        p,
        start,
        start_anchor(egui::Align::Center),
        &text,
        font,
        color,
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

/// Where the link between the strong and the weaker matches goes, as the
/// list and the grid draw it.
#[derive(Clone, Copy)]
pub(super) struct WeakerLinkPlace {
    /// While the link is open: the index in the results of the first
    /// weaker match, which follows the link. None while they are folded.
    pub(super) first_weak: Option<usize>,
    /// How many weaker matches there are.
    pub(super) count: usize,
}

impl WeakerLinkPlace {
    /// Draws the link across `rect`; when clicked, what it asks for.
    pub(super) fn clicked(self, ui: &Ui, rect: Rect) -> Option<Command> {
        let open = self.first_weak.is_some();
        weaker_line(ui, rect, self.count, open).then_some(if open {
            Command::HideWeaker
        } else {
            Command::ShowWeaker
        })
    }
}

impl App {
    /// The link to the weaker matches, when there are any. Weaker matches
    /// with no strong one before them are all there is, without a link.
    pub(super) fn weaker_link_place(&self) -> Option<WeakerLinkPlace> {
        let first_weak = self
            .results
            .iter()
            .position(|h| h.weak)
            .filter(|&first| first > 0);
        match first_weak {
            Some(first) => Some(WeakerLinkPlace {
                first_weak,
                count: self.results.len() - first,
            }),
            None if !self.weaker.is_empty() => Some(WeakerLinkPlace {
                first_weak: None,
                count: self.weaker.len(),
            }),
            None => None,
        }
    }
}

/// How close a match's meaning is to the best match's, in three steps: one
/// bar below the strong matches, two from there, three near the best.
/// `None` without a meaning score, and for a weaker match: each of them
/// would show the same one bar, which says nothing and takes room.
pub(super) fn relevance_level(hit: &Hit) -> Option<usize> {
    if hit.weak {
        return None;
    }
    let closeness = hit.closeness?;
    Some(if closeness >= 0.75 {
        3
    } else if closeness >= crate::search::CLOSE_TO_BEST {
        2
    } else {
        1
    })
}

/// Three bars ending at `end_x` and standing on `bottom_y`, the first
/// `level` of them lit. Placed left to right, then mirrored in `within`.
pub(super) fn paint_relevance(
    p: &egui::Painter,
    within: Rect,
    end_x: f32,
    bottom_y: f32,
    level: usize,
    lit: Color32,
    unlit: Color32,
) {
    for b in 0..3 {
        let h = 4.0 + b as f32 * 3.0;
        let r = flip(
            within,
            Rect::from_min_size(
                Pos2::new(end_x - 18.0 + b as f32 * 6.0, bottom_y - h),
                Vec2::new(4.0, h),
            ),
        );
        let color = if b < level {
            lit
        } else {
            unlit.gamma_multiply(0.35)
        };
        p.rect_filled(r, CornerRadius::same(radius::SMALL), color);
    }
}

/// The day header that stays at the top of the list while its rows scroll
/// under it, and where it goes: at `top`, or above it while the next day's
/// header pushes it out. None while the top shows a header in its place.
fn pinned_header(lines: &[Line], ys: &[f32], top: f32, header_h: f32) -> Option<(usize, f32)> {
    let is_header = |i: &usize| matches!(lines[*i], Line::Header(..));
    let above = (0..lines.len()).filter(|&i| ys[i] < top).rfind(is_header)?;
    let next = (above + 1..lines.len()).find(is_header);
    Some((above, next.map_or(top, |i| top.min(ys[i] - header_h))))
}

/// A day's header in the list, as small section titles show it, on the
/// side reading starts, and how many rows it has right after.
pub(super) fn paint_header(ui: &Ui, rect: Rect, label: Group, count: usize) {
    let weak = ui.visuals().weak_text_color();
    let rtl = i18n::rtl();
    let label_x = if rtl {
        rect.right() - ROW_PADDING
    } else {
        rect.left() + ROW_PADDING
    };
    let title = section_title(&label.text(), weak).into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        f32::INFINITY,
        FontId::proportional(size::SMALL),
    );
    let y = rect.bottom() - 7.0;
    let title_w = title.size().x;
    let at = start_anchor(egui::Align::Max).anchor_size(Pos2::new(label_x, y), title.size());
    ui.painter().galley(at.min, title, weak);
    // The count right after its label, so the two read together.
    let (count_at, anchor) = if rtl {
        (Pos2::new(label_x - title_w - 6.0, y), Align2::RIGHT_BOTTOM)
    } else {
        (Pos2::new(label_x + title_w + 6.0, y), Align2::LEFT_BOTTOM)
    };
    ui.painter().text(
        count_at,
        anchor,
        count.to_string(),
        FontId::proportional(size::SMALL),
        weak,
    );
}

#[derive(Debug, PartialEq)]
pub(super) enum Line {
    Header(Group, usize),
    Row(usize),
    /// The link between the strong and the weaker matches.
    WeakerLink,
}

/// One row per group, with a header above each run of equal groups that
/// counts its rows. Runs once per frame, so it stays linear.
pub(super) fn with_headers(labels: impl Iterator<Item = Group>) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut header_at = None;
    let mut last = None;
    for (r, label) in labels.enumerate() {
        if last != Some(label) {
            header_at = Some(lines.len());
            lines.push(Line::Header(label, 0));
            last = Some(label);
        }
        if let Some(Line::Header(_, n)) = header_at.map(|i| &mut lines[i]) {
            *n += 1;
        }
        lines.push(Line::Row(r));
    }
    lines
}

/// Each row's item with where it starts and ends in the list, from the
/// list's `lines`, where they start (`ys`) and the rows' height.
fn row_places<'a>(
    lines: &'a [Line],
    ys: &'a [f32],
    results: &'a [Hit],
    row_h: f32,
) -> impl Iterator<Item = (u64, f32, f32)> + 'a {
    lines
        .iter()
        .zip(ys)
        .filter_map(move |(line, &y)| match line {
            Line::Row(r) => Some((results[*r].id, y, y + row_h)),
            _ => None,
        })
}

/// The item's thumbnail texture, queuing a decode the first time it's seen.
/// `seen` notes the frame it was drawn in (see `thumbs_to_drop`).
pub(super) fn thumb_for(
    it: &Item,
    thumbs: &HashMap<u64, Option<TextureHandle>>,
    loader: &mut ImageLoader,
    seen: (&mut HashMap<u64, u64>, u64),
) -> Option<TextureHandle> {
    small_picture(it, thumbs, loader, Size::Thumb, seen)
}

/// `thumb_for` for the pictures of `size`, kept in `thumbs`.
pub(super) fn small_picture(
    it: &Item,
    thumbs: &HashMap<u64, Option<TextureHandle>>,
    loader: &mut ImageLoader,
    size: Size,
    seen: (&mut HashMap<u64, u64>, u64),
) -> Option<TextureHandle> {
    if it.kind == Kind::Image {
        let (seen, frame) = seen;
        seen.insert(it.id, frame);
    }
    match (it.kind, thumbs.get(&it.id), &it.image) {
        (Kind::Image, Some(t), _) => t.clone(),
        (Kind::Image, None, Some(p)) => {
            loader.request(it.id, p, size);
            None
        }
        _ => None,
    }
}

/// The thumbnails to drop so that `keep` stay: those drawn longest ago
/// first. The ones on screen were drawn last, so they stay.
pub(super) fn thumbs_to_drop(
    seen: &HashMap<u64, u64>,
    ids: impl Iterator<Item = u64>,
    keep: usize,
) -> Vec<u64> {
    let mut by_age: Vec<(u64, u64)> = ids
        .map(|id| (seen.get(&id).copied().unwrap_or(0), id))
        .collect();
    let extra = by_age.len().saturating_sub(keep);
    by_age.sort_unstable();
    by_age.into_iter().take(extra).map(|(_, id)| id).collect()
}

#[derive(Clone, PartialEq, Eq)]
struct ListLayoutKey {
    results_gen: u64,
    in_popup: bool,
    compact: bool,
    day_headers: bool,
    pinned_first: bool,
    link_first_weak: Option<usize>,
    link_count: usize,
    /// The day headers go by today's date.
    today: chrono::NaiveDate,
}

#[derive(Default)]
pub(crate) struct ListLayoutCache {
    key: Option<ListLayoutKey>,
    lines: Vec<Line>,
    ys: Vec<f32>,
    first_unpinned: Option<usize>,
    total: f32,
}

impl App {
    /// The list of items; `in_popup` when it is the quick popup's.
    pub(super) fn list(&mut self, ui: &mut Ui, in_popup: bool) {
        if self.results.is_empty() {
            // Until the first results come, show nothing rather than "no matches".
            if !self.searching {
                self.empty_list(ui);
            }
            return;
        }
        let centred = self.cfg.view == ViewMode::List && !in_popup;
        if !in_popup {
            // As wide as the rows, and where they are.
            let (offset, width) = rows_across(ui, ui.available_width(), centred);
            self.checklist_above(ui, offset, width);
        }
        self.list.sync_query();
        // The popup's rows always have two lines, and sit closer together
        // than the window's: eight show whole.
        let compact = !in_popup && self.cfg.density == Density::Compact;
        let row_h = if compact {
            ONE_LINE_ROW
        } else {
            TwoLines::of(in_popup).row
        };
        let header_h = 30.0;
        let searching = !self.list.parsed_query().text.is_empty();
        // The details pane is always beside the list in Detail view, so rows
        // there don't need an "open" button; the popup has its preview pane.
        let can_open = self.cfg.view != ViewMode::Detail && !in_popup;
        let day_headers =
            !searching && !in_popup && self.cfg.group_by_date && self.sort() == SortOrder::Recent;
        let pinned_first = self.cfg.pinned_first;
        let dated = |it: &Item| day_headers && Group::of(it, pinned_first) != Group::Pinned;
        let link = self.weaker_link_place();
        let layout_key = ListLayoutKey {
            results_gen: self.results_gen,
            in_popup,
            compact,
            day_headers,
            pinned_first,
            link_first_weak: link.and_then(|l| l.first_weak),
            link_count: link.map_or(0, |l| l.count),
            today: i18n::local(crate::store::now()).date_naive(),
        };
        if self.list_layout_cache.key.as_ref() != Some(&layout_key) {
            let mut lines: Vec<Line> = Vec::with_capacity(self.results.len() + 8);
            if day_headers {
                lines = with_headers(self.results.iter().map(|h| {
                    self.library
                        .get(h.id)
                        .map_or(Group::Older, |it| Group::of(it, pinned_first))
                }));
            } else {
                lines.extend((0..self.results.len()).map(Line::Row));
            }
            if let Some(link) = link {
                let at = link
                    .first_weak
                    .and_then(|first| lines.iter().position(|l| *l == Line::Row(first)))
                    .unwrap_or(lines.len());
                lines.insert(at, Line::WeakerLink);
            }
            let first_unpinned = (in_popup && !searching && pinned_first)
                .then(|| {
                    self.results
                        .iter()
                        .take_while(|h| self.library.get(h.id).is_some_and(|it| it.pinned))
                        .count()
                })
                .filter(|&n| n > 0 && n < self.results.len());
            let mut ys = Vec::with_capacity(lines.len());
            let mut y = 0.0;
            for l in &lines {
                ys.push(y);
                y += match l {
                    Line::Header(..) => header_h,
                    Line::Row(r) if Some(r + 1) == first_unpinned => {
                        row_h + ROW_GAP + GROUP_END_GAP
                    }
                    Line::Row(_) => row_h + ROW_GAP,
                    Line::WeakerLink => WEAKER_LINE,
                };
            }
            self.list_layout_cache = ListLayoutCache {
                key: Some(layout_key),
                lines,
                ys,
                first_unpinned,
                total: y,
            };
        }
        let placing = !in_popup && self.placing_anchor();
        let lines = &self.list_layout_cache.lines;
        let base_ys = &self.list_layout_cache.ys;
        let mut tall_ys: Option<Vec<f32>> = None;
        let mut total = self.list_layout_cache.total;

        // Scroll places of their own, apart from each other and the grid's.
        let mut sa = egui::ScrollArea::vertical()
            .id_salt(if in_popup { "popup-list" } else { "list" })
            .auto_shrink([false, false]);
        if placing {
            let rows = row_places(lines, base_ys, &self.results, row_h);
            let view = ui.available_height();
            if let Some(offset) = anchored_offset(self.view_anchor, rows, view, total) {
                sa = sa.vertical_scroll_offset(offset);
            }
        }
        let (off, view_h) = if in_popup {
            self.popup.list_view
        } else {
            self.list_view
        };
        let terms = self.list.search_terms().to_vec();
        // Until the list has been drawn once, its height is unknown and every
        // row would seem to be below it: the scroll waits for that frame.
        let scrolling = self.scroll_to_selected && view_h > 0.0;
        if scrolling {
            self.scroll_to_selected = false;
        }
        // The selected row's line and its place in the results, when the
        // list scrolls to it or it is the popup's.
        let selected_row = (scrolling || in_popup)
            .then(|| {
                lines.iter().enumerate().find_map(|(i, l)| match l {
                    Line::Row(r) if Some(self.results[*r].id) == self.list.selected => {
                        Some((i, *r))
                    }
                    _ => None,
                })
            })
            .flatten();
        // The popup's list fades out over its last points while it goes on
        // below (`fade_below`): the selected row stays above the fade.
        let shown_h = if in_popup {
            view_h - FADE_HEIGHT
        } else {
            view_h
        };
        // Where the list scrolls so that the selected row, `h` tall, shows
        // whole, with the lines at `ys`; None while it shows. Past the end,
        // the scroll area stops at the last row.
        let scroll_to = |ys: &[f32], h: f32| {
            let (i, _) = selected_row.filter(|_| scrolling)?;
            let top = ys[i]
                - if i > 0 && matches!(lines[i - 1], Line::Header(..)) {
                    header_h
                } else {
                    0.0
                };
            if top < off {
                Some(top)
            } else if ys[i] + h > off + shown_h {
                Some(ys[i] + h - shown_h)
            } else {
                None
            }
        };
        // Precompute the popup's width and time column for visible rows.
        let popup_across = in_popup.then(|| {
            let (offset, width) = rows_across(ui, ui.available_width(), centred);
            let from = scroll_to(base_ys, row_h).unwrap_or(off);
            let rows = (0..lines.len())
                .filter(|&i| {
                    let in_view = base_ys[i] + row_h >= from && base_ys[i] <= from + view_h;
                    in_view || selected_row.is_some_and(|(line, _)| line == i)
                })
                .filter_map(|i| match lines[i] {
                    Line::Row(r) => self.library.get(self.results[r].id),
                    _ => None,
                });
            let column = time_column(ui, rows.map(|it| (it, dated(it))));
            (offset, width, column)
        });
        // Compact popup rows may expand the selected title to two lines.
        let mut tall = None;
        if compact {
            if let (Some((_, width, column)), Some((i, r))) = (popup_across, selected_row) {
                let hit = &self.results[r];
                let two = self
                    .library
                    .get(hit.id)
                    .is_some_and(|it| popup_title_lines(ui, it, hit, width, column, &terms) > 1);
                if two {
                    let extra = grid::line_height(ui, &FontId::proportional(size::BODY));
                    let mut adjusted = base_ys.clone();
                    for y in &mut adjusted[i + 1..] {
                        *y += extra;
                    }
                    tall_ys = Some(adjusted);
                    total += extra;
                    tall = Some((i, extra));
                }
            }
        }
        let ys: &[f32] = tall_ys.as_deref().unwrap_or(base_ys);
        let first_unpinned = self.list_layout_cache.first_unpinned;
        let selected_h = row_h + tall.map_or(0.0, |(_, extra)| extra);
        if let Some(to) = scroll_to(ys, selected_h) {
            sa = sa.vertical_scroll_offset(to);
        }

        let mut actions = Vec::new();
        // A click on a popup's row selects it, which then shows whole.
        let mut picked = false;
        // A right-click, or Shift+F10 on the selected row, opens a menu.
        let mut open_menu = None;
        let menu_key = self.menu_by_key;
        // After a delete the rows below glide up into the gap.
        let moving = ui.ctx().style_of(ui.ctx().theme()).animation_time > 0.0;
        let glide = if moving && self.glide_until.is_some_and(|t| Instant::now() < t) {
            GLIDE_TIME
        } else {
            0.0
        };
        // The hover buttons' tips name their keys.
        let keys = self.cfg.keys.clone();
        // The hover button pastes, as Enter does, when there is a program
        // to paste into; else it copies.
        let quick_way = quick_copy_way(&keys, self.win.previous.load(Ordering::SeqCst));
        // While an item's menu is open, the rows under it stay calm.
        let menu_open = self
            .item_menu
            .as_ref()
            .is_some_and(|m| m.in_popup == in_popup);
        let frame = ui.ctx().cumulative_pass_nr();
        // The turn of each item selected together with others, from 1.
        let turns: HashMap<u64, usize> = if in_popup {
            HashMap::new()
        } else {
            self.group_as_selected().into_iter().zip(1..).collect()
        };
        let (library, results, thumbs, loader, selected, seen, programs, marked) = (
            &self.library,
            &self.results,
            &self.media.thumbs,
            &mut self.media.loader,
            self.list.selected,
            &mut self.media.thumb_seen,
            &mut self.programs,
            &self.list.marked,
        );
        let out = sa.show_viewport(ui, |ui, viewport| {
            ui.set_height(total);
            let origin = ui.max_rect().min;
            let (offset, width) = match popup_across {
                Some((offset, width, _)) => (offset, width),
                None => rows_across(ui, ui.available_width(), centred),
            };
            let left = origin.x + offset;
            let height = |i: usize| match lines[i] {
                Line::Header(..) => header_h,
                Line::Row(_) => match tall {
                    Some((line, extra)) if line == i => row_h + extra,
                    _ => row_h,
                },
                Line::WeakerLink => WEAKER_LINE,
            };
            let shown = |i: usize| ys[i] + height(i) >= viewport.min.y && ys[i] <= viewport.max.y;
            // The rows shown share one time column, as wide as the widest
            // of their times, so their pins and times line up down the list.
            let time_column = match popup_across {
                Some((_, _, column)) => column,
                None => {
                    let rows_shown =
                        (0..lines.len())
                            .filter(|&i| shown(i))
                            .filter_map(|i| match lines[i] {
                                Line::Row(r) => library.get(results[r].id),
                                _ => None,
                            });
                    time_column(ui, rows_shown.map(|it| (it, dated(it))))
                }
            };
            if let Some(i) = first_unpinned
                .and_then(|n| lines.iter().position(|l| *l == Line::Row(n - 1)))
                .filter(|&i| shown(i))
            {
                let y = origin.y + ys[i] + height(i) + (ROW_GAP + GROUP_END_GAP) / 2.0;
                let x = (left + ROW_PADDING)..=(left + width - ROW_PADDING);
                let color = line_color(ui.visuals().dark_mode);
                ui.painter().hline(x, y, Stroke::new(1.0, color));
            }
            // Only the rows that show glide: one that comes into view is
            // at its place, not on its way from where it last showed.
            let (row_ids, row_tops): (Vec<u64>, Vec<f32>) = lines
                .iter()
                .enumerate()
                .filter(|(i, _)| shown(*i))
                .filter_map(|(i, l)| match l {
                    Line::Row(r) => Some((results[*r].id, ys[i])),
                    Line::Header(..) | Line::WeakerLink => None,
                })
                .unzip();
            let glides = egui::Id::unique(("row-glides", in_popup));
            let on_the_way = motion::glide(ui.ctx(), glides, &row_ids, &row_tops, glide);
            let mut tops = on_the_way.into_iter();
            for (i, l) in lines.iter().enumerate() {
                let h = height(i);
                if !shown(i) {
                    continue;
                }
                let top = match l {
                    Line::Row(_) => tops.next().unwrap_or(ys[i]),
                    Line::Header(..) | Line::WeakerLink => ys[i],
                };
                let rect =
                    Rect::from_min_size(Pos2::new(left, origin.y + top), Vec2::new(width, h));
                match l {
                    Line::Header(label, n) => paint_header(ui, rect, *label, *n),
                    Line::WeakerLink => {
                        if let Some(link) = link {
                            actions.extend(link.clicked(ui, rect));
                        }
                    }
                    Line::Row(r) => {
                        let hit = &results[*r];
                        let Some(it) = library.get(hit.id) else {
                            continue;
                        };
                        let thumb = thumb_for(it, thumbs, loader, (&mut *seen, frame));
                        let program = programs.get_for(it.app.as_deref(), it.program.as_deref());
                        let resp =
                            ui.interact(rect, egui::Id::unique(("row", it.id)), Sense::CLICK);
                        let chosen = Some(it.id) == selected;
                        // Selected alone or together with others.
                        let lit = chosen || (!in_popup && marked.contains(&it.id));
                        set_item_widget_info(&resp, it, program, hit.by_meaning, lit);
                        // The hover buttons act on one item: those selected together
                        // have the bar at the bottom instead.
                        let in_group = !in_popup && marked.len() > 1 && marked.contains(&it.id);
                        let hot = !menu_open && !in_group && ui.rect_contains_pointer(rect);
                        let chip = paint_row(
                            ui,
                            rect,
                            hot,
                            it,
                            hit,
                            thumb,
                            program,
                            lit,
                            compact,
                            &terms,
                            in_popup,
                            (in_popup && *r < 9).then_some(*r + 1),
                            dated(it),
                            day_headers && Group::of(it, pinned_first) == Group::Pinned,
                            time_column,
                            if h > row_h { 2 } else { 1 },
                            can_open,
                            turns.get(&it.id).copied(),
                        );
                        paint_meaning_chip_tip(ui, it.id, chip);
                        picked |= handle_item_clicks(
                            ui,
                            &resp,
                            rect,
                            it.id,
                            chosen,
                            in_popup,
                            false,
                            menu_key,
                            Vec2::new(56.0, rect.height() - 4.0),
                            &mut actions,
                            &mut open_menu,
                        );
                        if hot {
                            let buttons = hover_item_buttons(it, &keys, &quick_way, can_open);
                            let size = HOVER_BUTTON;
                            let last = buttons.len() - 1;
                            let mut x = rect.right() - hover_room(buttons.len()) + space::TINY;
                            // On the row's first line.
                            let y = rect.top() + row_h / 2.0 - size / 2.0;
                            for (i, (icon, tip, action)) in buttons.into_iter().enumerate() {
                                let b = flip(
                                    rect,
                                    Rect::from_min_size(Pos2::new(x, y), Vec2::splat(size)),
                                );
                                if icon_button_at(
                                    ui,
                                    b,
                                    egui::Id::unique(("row-action", it.id, &tip)),
                                    icon,
                                    &tip,
                                )
                                .clicked()
                                {
                                    actions.push(action);
                                }
                                x += size
                                    + HOVER_GAP
                                    + if i + 1 == last { HOVER_APART } else { 0.0 };
                            }
                        }
                    }
                }
            }
            if let Some((Line::Header(label, n), y)) =
                pinned_header(lines, ys, viewport.min.y, header_h).map(|(i, y)| (&lines[i], y))
            {
                let (label, n) = (*label, *n);
                let rect =
                    Rect::from_min_size(Pos2::new(left, origin.y + y), Vec2::new(width, header_h));
                let below = Rect::from_min_max(
                    rect.left_bottom(),
                    rect.right_bottom() + Vec2::new(0.0, 10.0),
                );
                let shadow = egui::Shadow {
                    offset: [0, 1],
                    blur: 8,
                    spread: 0,
                    color: theme::header_shadow(),
                };
                ui.painter()
                    .with_clip_rect(below)
                    .add(shadow.as_shape(rect, CornerRadius::ZERO));
                ui.painter()
                    .rect_filled(rect, CornerRadius::ZERO, ui.visuals().panel_fill);
                // Rows under it don't take its clicks.
                let _ = ui.interact(rect, egui::Id::unique("day-header"), Sense::click());
                paint_header(ui, rect, label, n);
            }
        });
        let view = (out.state.clamped_offset().y, out.inner_rect.height());
        if in_popup {
            // The popup has no status bar: a fade where its list goes on.
            fade_below(ui, &out);
            self.popup.list_view = view;
        } else {
            self.list_view = view;
            let rows = row_places(lines, ys, &self.results, row_h);
            self.view_anchor = anchor_among(rows, self.list.selected, view.0, view.1);
        }
        self.apply_actions(actions);
        if picked {
            self.scroll_to_selected = true;
        }
        self.after_rows(open_menu, in_popup);
        self.item_menu(ui, in_popup);
    }

    /// What the list says while it has nothing to show. A short window
    /// scrolls it rather than cutting it off.
    pub(super) fn empty_list(&mut self, ui: &mut Ui) {
        egui::ScrollArea::vertical()
            .id_salt("empty-list")
            .auto_shrink([false, true])
            .show(ui, |ui| self.empty_list_content(ui));
    }

    fn empty_list_content(&mut self, ui: &mut Ui) {
        ui.add_space(space::EMPTY_PAGE);
        ui.vertical_centered(|ui| {
            let weak = ui.visuals().weak_text_color();
            let strong = ui.visuals().strong_text_color();
            if self.library.items().is_empty() {
                icons::glyph(ui, Icon::Clipboard, EMPTY_ICON, weak);
                ui.add_space(space::SMALL);
                title_lbl(ui, &t!("list-empty-title"), size::LARGE, strong);
                ui.add_space(space::TINY);
                if self.cfg.checklist.closed {
                    let help = match self.opening_keys() {
                        Some(keys) => t!("list-empty-help", key = keys),
                        None => t!("list-empty-help-no-key"),
                    };
                    ui.label(txt(&help, size::BODY, Some(weak)));
                } else {
                    ui.add_space(space::MEDIUM);
                    ui.scope(|ui| {
                        let room = ui.available_width() - 2.0 * space::SMALL;
                        ui.set_max_width(room.min(460.0));
                        self.checklist(ui);
                    });
                    ui.add_space(space::LARGE);
                }
            } else if !self.list.query.trim().is_empty() {
                icons::glyph(ui, Icon::Search, EMPTY_ICON, weak);
                ui.add_space(space::SMALL);
                let none = t!("list-no-matches", query = self.list.query.trim());
                ui.label(txt(&none, size::BODY, Some(strong)));
                ui.add_space(space::TINY);
                let meaning_off = matches!(self.backend, BackendState::Off);
                match (&self.backend, self.cfg.search_mode) {
                    (BackendState::Off, _) => {
                        lbl(ui, &t!("list-try-other-words"), size::BODY, weak);
                        let clear = t!("list-clear-search");
                        if ui.link(txt(&clear, size::BODY, None)).clicked() {
                            self.clear_search();
                        }
                    }
                    (_, SearchMode::Keyword) => {
                        if ui
                            .link(txt(&t!("list-try-smart"), size::BODY, None))
                            .clicked()
                        {
                            self.cfg.search_mode = SearchMode::Hybrid;
                            self.save_config();
                            self.query_changed = Some(Instant::now() - QUERY_DEBOUNCE);
                            self.dirty = true;
                        }
                    }
                    _ => {
                        lbl(ui, &t!("list-try-other-words"), size::BODY, weak);
                    }
                }
                if self.list.filter != Filter::All
                    && ui
                        .link(txt(&search_all_instead(self.list.filter), size::BODY, None))
                        .clicked()
                {
                    self.list.filter = Filter::All;
                    self.dirty = true;
                }
                self.every_tag_link(ui);
                self.every_program_link(ui);
                // Last: a typing mistake needs other words first.
                if meaning_off {
                    ui.add_space(space::MEDIUM);
                    let set_up = t!("list-set-up-meaning");
                    if ui.link(txt(&set_up, size::BODY, None)).clicked() {
                        self.open_settings(SettingsPage::Search);
                    }
                }
            } else {
                ui.label(txt(&none_yet(self.list.filter), size::BODY, Some(weak)));
                self.every_tag_link(ui);
                self.every_program_link(ui);
            }
        });
    }

    /// The link that leaves the tag filter, under an empty list.
    fn every_tag_link(&mut self, ui: &mut Ui) {
        let Some(tag) = self.list.tag_filter.clone() else {
            return;
        };
        let text = t!("list-search-all-tags", tag = tag);
        if ui.link(txt(&text, size::BODY, None)).clicked() {
            self.list.tag_filter = None;
            self.dirty = true;
        }
    }

    /// The link that leaves the program filter, under an empty list.
    fn every_program_link(&mut self, ui: &mut Ui) {
        if !self.list.program_filter.is_empty()
            && ui
                .link(txt(&t!("list-show-all-programs"), size::BODY, None))
                .clicked()
        {
            self.list.program_filter.clear();
            self.dirty = true;
        }
    }
}

/// The link that leaves a filter which has no matches.
fn search_all_instead(filter: Filter) -> String {
    match filter {
        Filter::Text => t!("list-search-all-not-text"),
        Filter::Links => t!("list-search-all-not-links"),
        Filter::Images => t!("list-search-all-not-images"),
        Filter::Files => t!("list-search-all-not-files"),
        Filter::Pinned | Filter::All => t!("list-search-all-not-pinned"),
    }
}

/// What an empty filter says.
fn none_yet(filter: Filter) -> String {
    match filter {
        Filter::All => t!("list-none-yet"),
        Filter::Text => t!("list-none-yet-text"),
        Filter::Links => t!("list-none-yet-links"),
        Filter::Images => t!("list-none-yet-images"),
        Filter::Files => t!("list-none-yet-files"),
        Filter::Pinned => t!("list-none-yet-pinned"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::programs::Program;
    use crate::test_ui::{arabic_test_pair, frame, window, window_with_icons};

    #[test]
    fn the_day_at_the_top_keeps_its_header_until_the_next_one_comes() {
        // Today's header, two rows, yesterday's header, a row.
        let lines = [
            Line::Header(Group::Today, 2),
            Line::Row(0),
            Line::Row(1),
            Line::Header(Group::Yesterday, 1),
            Line::Row(2),
        ];
        let ys = [0.0, 30.0, 90.0, 150.0, 180.0];
        // At the very top the header is in its own place.
        assert_eq!(pinned_header(&lines, &ys, 0.0, 30.0), None);
        // Scrolled into today's rows: today's header stays at the top.
        assert_eq!(pinned_header(&lines, &ys, 50.0, 30.0), Some((0, 50.0)));
        // Yesterday's header 20 points below the top pushes it 10 up.
        assert_eq!(pinned_header(&lines, &ys, 130.0, 30.0), Some((0, 120.0)));
        // Past yesterday's header, that one stays.
        assert_eq!(pinned_header(&lines, &ys, 160.0, 30.0), Some((3, 160.0)));
    }

    #[test]
    fn the_thumbnails_drawn_longest_ago_are_dropped_first() {
        // Items 1 to 5, drawn in frames 10 to 50; 6 never drawn.
        let seen: HashMap<u64, u64> = (1..=5).map(|id| (id, id * 10)).collect();
        let mut dropped = thumbs_to_drop(&seen, 1..=6, 3);
        dropped.sort_unstable();
        assert_eq!(dropped, [1, 2, 6]);
        assert!(
            thumbs_to_drop(&seen, 1..=3, 3).is_empty(),
            "nothing over the limit"
        );
    }

    #[test]
    fn headers_count_their_rows() {
        let (today, yesterday) = (Group::Today, Group::Yesterday);
        let lines = with_headers([today, today, yesterday, today].into_iter());
        assert_eq!(
            lines,
            vec![
                Line::Header(today, 2),
                Line::Row(0),
                Line::Row(1),
                Line::Header(yesterday, 1),
                Line::Row(2),
                Line::Header(today, 1),
                Line::Row(3),
            ]
        );
    }

    /// Where a row found by meaning puts its chip: on the second line,
    /// inside the row; a one-line row has no room for it.
    fn row_chip(compact: bool) -> (Option<Rect>, Rect) {
        let ctx = window_with_icons();
        let mut it = Item::new(
            1,
            Kind::Text,
            Origin::Clipboard,
            "The call is at ten".into(),
        );
        it.app = Some("Teams.exe".into());
        let hit = Hit {
            id: 1,
            closeness: Some(0.8),
            weak: false,
            by_meaning: true,
        };
        let row_h = if compact { 40.0 } else { 58.0 };
        let row = Rect::from_min_size(Pos2::new(0.0, 100.0), Vec2::new(600.0, row_h));
        let mut chip = None;
        frame(&ctx, egui::RawInput::default(), |ui| {
            let column = time_column(ui, std::iter::once((&it, false)));
            chip = paint_row(
                ui,
                row,
                false,
                &it,
                &hit,
                None,
                None,
                false,
                compact,
                &[],
                false,
                None,
                false,
                false,
                column,
                1,
                false,
                None,
            );
        });
        (chip, row)
    }

    #[test]
    fn a_row_found_by_meaning_shows_the_chip_on_its_second_line() {
        let (chip, row) = row_chip(false);
        let chip = chip.expect("a chip on a two-line row");
        assert!(row.contains_rect(chip), "{chip:?} in {row:?}");
        assert!(
            chip.top() > row.center().y - 4.0,
            "on the second line: {chip:?}"
        );
        let (chip, _) = row_chip(true);
        assert!(chip.is_none(), "one line has no room for it");
    }

    /// Rows sharing their time column, as the popup draws them (one line,
    /// numbered) and as the list does (two lines): a pinned row copied
    /// now, a pinned one copied over a year ago, whose time is longer, one
    /// copied three days ago, without a pin, and two weaker matches, one
    /// pinned and one not, which show no bars. Their pins, the relevance
    /// bars and the far ends of their times line up, in reading order
    /// bars, pin, time: from the left, or in Arabic from the right.
    fn check_rows_line_up() {
        let ctx = window_with_icons();
        let item = |id: u64, days_ago: i64, pinned: bool| {
            let text = format!("Note {id}\nIts second line");
            let mut it = Item::new(id, Kind::Text, Origin::Clipboard, text.into());
            it.created -= days_ago * 86_400;
            it.pinned = pinned;
            it
        };
        let rows = [
            item(1, 0, true),
            item(2, 400, true),
            item(3, 3, false),
            item(4, 1, true),
            item(5, 30, false),
        ];
        // The last two are weaker matches.
        let weak = |n: usize| n >= 3;
        let rtl = i18n::rtl();
        // Each row's time as drawn, in display order.
        let times: Vec<String> = rows
            .iter()
            .map(|it| row_time(it.created, false))
            .map(|time| match bidi::has_rtl(&time) {
                true => bidi::job(&time, FontId::proportional(size::SMALL), Color32::GRAY).text,
                false => time,
            })
            .collect();
        for (compact, numbered) in [(true, true), (false, false)] {
            let row_h = if compact { 40.0 } else { 58.0 };
            let output = frame(&ctx, egui::RawInput::default(), |ui| {
                let column = time_column(ui, rows.iter().map(|it| (it, false)));
                for (n, it) in rows.iter().enumerate() {
                    let hit = Hit {
                        id: it.id,
                        closeness: Some(if weak(n) { 0.2 } else { 1.0 }),
                        weak: weak(n),
                        by_meaning: false,
                    };
                    let top = 100.0 + (row_h + 2.0) * n as f32;
                    let rect = Rect::from_min_size(Pos2::new(0.0, top), Vec2::new(420.0, row_h));
                    let number = numbered.then_some(n + 1);
                    paint_row(
                        ui,
                        rect,
                        false,
                        it,
                        &hit,
                        None,
                        None,
                        false,
                        compact,
                        &[],
                        numbered,
                        number,
                        false,
                        false,
                        column,
                        1,
                        false,
                        None,
                    );
                }
            });
            // Each row's pin, bars and time, by the row they are in.
            let row_of = |r: Rect| ((r.center().y - 100.0) / (row_h + 2.0)).floor() as usize;
            let count = rows.len();
            let (mut pins, mut bars, mut drawn_times) = (
                vec![None; count],
                vec![Vec::new(); count],
                vec![None; count],
            );
            for clipped in &output.shapes {
                match &clipped.shape {
                    egui::Shape::Rect(shape) if shape.rect.width() == 4.0 => {
                        bars[row_of(shape.rect)].push(shape.rect);
                    }
                    // The pin, the one icon of its size.
                    egui::Shape::Mesh(mesh)
                        if (mesh.calc_bounds().width() - PIN_SIZE).abs() < 0.01 =>
                    {
                        pins[row_of(mesh.calc_bounds())] = Some(mesh.calc_bounds());
                    }
                    egui::Shape::Text(text) => {
                        let at = text.galley.rect.translate(text.pos.to_vec2());
                        if let Some(n) = times.iter().position(|t| t == text.galley.text()) {
                            drawn_times[n] = Some(at);
                        }
                    }
                    _ => {}
                }
            }
            let case = format!("compact {compact}, rtl {rtl}: {times:?}");
            // A pin on each pinned row, all in one place.
            let pinned: Vec<bool> = rows.iter().map(|it| it.pinned).collect();
            let has_pin: Vec<bool> = pins.iter().map(Option::is_some).collect();
            assert_eq!(has_pin, pinned, "{case}: pins {pins:?}");
            let pin = pins[0].expect(&case);
            for other in pins.iter().flatten() {
                assert_eq!(other.x_range(), pin.x_range(), "{case}");
            }
            // Where a rect starts and ends in reading order.
            let along = |r: Rect| {
                if rtl {
                    (-r.right(), -r.left())
                } else {
                    (r.left(), r.right())
                }
            };
            let lefts = |bars: &[Rect]| {
                let mut x: Vec<f32> = bars.iter().map(|bar| bar.left()).collect();
                x.sort_by(f32::total_cmp);
                x
            };
            let first_time = drawn_times[0].expect(&case);
            for (n, (row_bars, time)) in bars.iter().zip(&drawn_times).enumerate() {
                let time = time.expect(&case);
                assert!((along(time).1 - along(first_time).1).abs() <= 0.5, "{case}");
                // In reading order: the bars, the pin's place, the time.
                assert!(along(pin).1 <= along(time).0, "{case}");
                if weak(n) {
                    assert!(row_bars.is_empty(), "{case}: bars on a weaker match");
                    continue;
                }
                assert_eq!(row_bars.len(), 3, "{case}: three bars a row");
                // Bar by bar, each row's under the first's.
                assert_eq!(lefts(row_bars), lefts(&bars[0]), "{case}");
                let bars_end = row_bars
                    .iter()
                    .map(|bar| along(*bar).1)
                    .fold(f32::MIN, f32::max);
                assert!(bars_end <= along(pin).0, "{case}");
            }
        }
    }

    arabic_test_pair!(
        rows_line_up_their_pins_bars_and_times,
        rows_line_up_their_pins_bars_and_times_right_to_left,
        rows_line_up_their_pins_bars_and_times_in_arabic,
        check_rows_line_up
    );

    /// A weaker match's row shows no bars, as the popup draws it (one
    /// line, numbered) and as the list does (two lines), and its title
    /// takes their room, as in the row of a match without a meaning score.
    /// A strong match's row shows its bars.
    #[test]
    fn a_weaker_match_shows_no_bars_on_its_row() {
        let ctx = window();
        let text = format!("{}\nIts second line", "word ".repeat(40));
        let it = Item::new(1, Kind::Text, Origin::Clipboard, text.into());
        for (compact, numbered) in [(true, true), (false, false)] {
            let row_h = if compact { 40.0 } else { 58.0 };
            // How many bars the row shows, and where its title ends.
            let row = |closeness: Option<f32>, weak: bool| {
                let hit = Hit {
                    id: 1,
                    closeness,
                    weak,
                    by_meaning: false,
                };
                let output = frame(&ctx, egui::RawInput::default(), |ui| {
                    let rect = Rect::from_min_size(Pos2::new(0.0, 100.0), Vec2::new(600.0, row_h));
                    let column = time_column(ui, std::iter::once((&it, false)));
                    let number = numbered.then_some(1);
                    paint_row(
                        ui,
                        rect,
                        false,
                        &it,
                        &hit,
                        None,
                        None,
                        false,
                        compact,
                        &[],
                        numbered,
                        number,
                        false,
                        false,
                        column,
                        1,
                        false,
                        None,
                    );
                });
                let mut bars = 0;
                let mut title_end = None;
                for clipped in &output.shapes {
                    match &clipped.shape {
                        egui::Shape::Rect(shape) if shape.rect.width() == 4.0 => bars += 1,
                        egui::Shape::Text(text) if text.galley.text().starts_with("word") => {
                            title_end = Some(text.visual_bounding_rect().right());
                        }
                        _ => {}
                    }
                }
                (bars, title_end.expect("the title"))
            };
            let (strong, strong_end) = row(Some(1.0), false);
            let (weak, weak_end) = row(Some(0.2), true);
            let (plain, plain_end) = row(None, false);
            let case = format!("compact {compact}");
            assert_eq!((strong, weak, plain), (3, 0, 0), "{case}: bars");
            assert_eq!(weak_end, plain_end, "{case}");
            // Further by the bars and the pin's slot before them, give or
            // take a letter the cut takes.
            assert!(
                weak_end > strong_end + 20.0,
                "{case}: {weak_end} {strong_end}"
            );
        }
    }

    /// Closed or open, a screen reader hears the link as a button with the
    /// words it shows.
    #[test]
    fn the_weaker_matches_link_is_a_button_named_by_its_words() {
        for (open, words) in [
            (false, t!("list-show-weaker", count = 14)),
            (true, t!("list-hide-weaker", count = 14)),
        ] {
            let ctx = window();
            let output = frame(&ctx, egui::RawInput::default(), |ui| {
                let rect = Rect::from_min_size(ui.max_rect().min, Vec2::new(400.0, WEAKER_LINE));
                weaker_line(ui, rect, 14, open);
            });
            let update = output.platform_output.accesskit_update.expect("a tree");
            let buttons: Vec<String> = update
                .nodes
                .iter()
                .filter(|(_, node)| node.role() == egui::accesskit::Role::Button)
                .filter_map(|(_, node)| node.label().map(str::to_string))
                .collect();
            assert_eq!(buttons, [words]);
        }
    }

    /// What one row painted: each text with where its laid-out lines go,
    /// each picture or icon, and each plain filled rect.
    struct Painted {
        row: Rect,
        /// The program's own icon, when it has one.
        icon: Option<egui::TextureId>,
        texts: Vec<(String, Rect)>,
        /// The texts cut with "…".
        cut: Vec<String>,
        textures: Vec<(egui::TextureId, Rect)>,
        fills: Vec<Rect>,
        /// The part of each text, picture and fill that shows: what its
        /// painter's clip leaves of it.
        shown: Vec<Rect>,
    }

    impl Painted {
        fn text(&self, words: &str) -> Rect {
            let found = self.texts.iter().find(|(text, _)| text.starts_with(words));
            found
                .unwrap_or_else(|| panic!("{words:?} in {:?}", self.texts))
                .1
        }
    }

    /// `it`'s row as the List view paints it, 600 points wide, with the
    /// program it came from named `program`, with an icon of its own when
    /// asked. `hot` while the pointer is over it.
    fn painted_row(it: &Item, program: Option<(&str, bool)>, hot: bool) -> Painted {
        let ctx = window_with_icons();
        let red = egui::ColorImage::filled([16, 16], Color32::RED);
        let icon = program
            .filter(|(_, own_icon)| *own_icon)
            .map(|_| ctx.load_texture("program", red, Default::default()));
        let program = program.map(|(name, _)| Program {
            name: name.into(),
            icon: icon.clone(),
        });
        let hit = Hit {
            id: it.id,
            closeness: None,
            weak: false,
            by_meaning: false,
        };
        let row = Rect::from_min_size(Pos2::new(0.0, 100.0), Vec2::new(600.0, 58.0));
        let output = frame(&ctx, egui::RawInput::default(), |ui| {
            let column = time_column(ui, std::iter::once((it, false)));
            let (selected, compact, numbered, dated, under_pinned) =
                (false, false, false, false, false);
            paint_row(
                ui,
                row,
                hot,
                it,
                &hit,
                None,
                program.as_ref(),
                selected,
                compact,
                &[],
                numbered,
                None,
                dated,
                under_pinned,
                column,
                1,
                false,
                None,
            );
        });
        let mut painted = Painted {
            row,
            icon: icon.map(|icon| icon.id()),
            texts: Vec::new(),
            cut: Vec::new(),
            textures: Vec::new(),
            fills: Vec::new(),
            shown: Vec::new(),
        };
        for clipped in &output.shapes {
            let at = match &clipped.shape {
                egui::Shape::Text(text) => {
                    let at = text.galley.rect.translate(text.pos.to_vec2());
                    let words = text.galley.text().to_string();
                    // egui cuts left-to-right text itself; Arabic is cut
                    // in its words, as `bidi::lines` does it.
                    if text.galley.elided || words.contains('…') {
                        painted.cut.push(words.clone());
                    }
                    painted.texts.push((words, at));
                    at
                }
                egui::Shape::Mesh(mesh) => {
                    let at = mesh.calc_bounds();
                    painted.textures.push((mesh.texture_id, at));
                    at
                }
                egui::Shape::Rect(shape) => {
                    match &shape.brush {
                        Some(brush) => painted.textures.push((brush.fill_texture_id, shape.rect)),
                        None => painted.fills.push(shape.rect),
                    }
                    shape.rect
                }
                _ => continue,
            };
            let shows = at.intersect(clipped.clip_rect);
            if shows.is_positive() {
                painted.shown.push(shows);
            }
        }
        painted
    }

    /// A fact too long for the line is cut before the tag, which shows whole
    /// however wide the row is, in the popup too.
    fn check_a_tag_keeps_its_room() {
        let ctx = window_with_icons();
        let mut it = Item::new(1, Kind::Text, Origin::Clipboard, "#5865F2".into());
        it.app = Some("Code.exe".into());
        it.tags = vec!["design".into()];
        let hit = Hit {
            id: 1,
            closeness: None,
            weak: false,
            by_meaning: false,
        };
        let program = Program {
            name: "Visual Studio Code".into(),
            icon: None,
        };
        let tag = t!("tags-chip", tag = "design");
        for tenths in 3800..4400 {
            let width = tenths as f32 / 10.0;
            let row = Rect::from_min_size(Pos2::new(0.0, 100.0), Vec2::new(width, 46.0));
            let output = frame(&ctx, egui::RawInput::default(), |ui| {
                let column = time_column(ui, std::iter::once((&it, false)));
                paint_row(
                    ui,
                    row,
                    false,
                    &it,
                    &hit,
                    None,
                    Some(&program),
                    false,
                    false,
                    &[],
                    true,
                    None,
                    false,
                    false,
                    column,
                    1,
                    false,
                    None,
                );
            });
            let shown = output.shapes.iter().any(|clipped| match &clipped.shape {
                egui::Shape::Text(text) => text.galley.text().contains(&tag),
                _ => false,
            });
            assert!(shown, "a row {width} wide shows the tag");
        }
    }

    crate::test_ui::arabic_test_pair!(
        a_tag_keeps_its_room,
        a_tag_keeps_its_room_in_arabic_too,
        a_tag_keeps_its_room_in_arabic,
        check_a_tag_keeps_its_room
    );

    /// A row with two lines names its program on the second: the
    /// program's icon at the text column's reading edge, under the title,
    /// and its name 4 points after it, then a dot and one fact for some
    /// kinds, then the tags as chips 8 points on; nothing on the kind's
    /// tile. A row with nothing to say there keeps one line. From the left,
    /// or in Arabic from the right.
    fn check_second_line() {
        let rtl = i18n::rtl();
        // Where a rect starts and ends in reading order.
        let along = |r: Rect| {
            if rtl {
                (-r.right(), -r.left())
            } else {
                (r.left(), r.right())
            }
        };
        let near = |a: f32, b: f32| (a - b).abs() <= 0.5;
        let from_teams = |kind: Kind, text: &str| {
            let mut it = Item::new(1, kind, Origin::Clipboard, text.into());
            it.app = Some("Teams.exe".into());
            it
        };
        // The texts on the second line, in reading order.
        let second_line = |painted: &Painted, title: Rect| {
            let mut texts: Vec<&(String, Rect)> = painted
                .texts
                .iter()
                .filter(|(_, at)| at.center().y > title.bottom())
                .collect();
            texts.sort_by(|a, b| along(a.1).0.total_cmp(&along(b.1).0));
            texts
                .into_iter()
                .map(|(text, _)| text.clone())
                .collect::<Vec<_>>()
        };

        let note = from_teams(Kind::Text, "Meeting moved to Thursday\nRoom 4B, at 10:30");
        for own_icon in [true, false] {
            let painted = painted_row(&note, Some(("Microsoft Teams", own_icon)), false);
            let case = format!("rtl {rtl}, own icon {own_icon}");
            let title = painted.text("Meeting");
            // Its own icon, or the plain one of a program without its own,
            // 16 points on the second line.
            let icons: Vec<Rect> = painted
                .textures
                .iter()
                .filter(|(id, at)| match painted.icon {
                    Some(own) => *id == own,
                    None => at.width() == PROGRAM_ICON,
                })
                .map(|(_, at)| *at)
                .collect();
            assert_eq!(icons.len(), 1, "{case}: {icons:?}");
            let icon = icons[0];
            assert_eq!(icon.size(), Vec2::splat(PROGRAM_ICON), "{case}");
            assert!(icon.top() > title.center().y, "{case}: {icon:?} {title:?}");
            assert!(
                near(along(icon).0, along(title).0),
                "{case}: {icon:?} {title:?}"
            );
            let name = painted.text("Microsoft Teams");
            assert!(near(along(name).0, along(icon).1 + 4.0), "{case}: {name:?}");
            assert!((name.center().y - icon.center().y).abs() <= 1.0, "{case}");
            // A plain text gives no fact: the name alone.
            assert_eq!(second_line(&painted, title), ["Microsoft Teams"], "{case}");
            // The kind's tile holds its symbol and nothing else.
            let tile = painted
                .fills
                .iter()
                .copied()
                .find(|at| at.size() == Vec2::splat(38.0))
                .expect("the kind's tile");
            let on_tile = |at: &Rect| at.intersects(tile);
            assert_eq!(
                painted.fills.iter().filter(|at| on_tile(at)).count(),
                1,
                "{case}"
            );
            let symbols: Vec<&(egui::TextureId, Rect)> = painted
                .textures
                .iter()
                .filter(|(_, at)| on_tile(at))
                .collect();
            assert_eq!(symbols.len(), 1, "{case}: {symbols:?}");
            assert!(tile.contains_rect(symbols[0].1), "{case}");
        }

        // A link's title is its address: the program alone.
        let link = from_teams(Kind::Link, "https://rust-lang.org/learn");
        let painted = painted_row(&link, Some(("Google Chrome", true)), false);
        let title = painted.text("rust-lang.org");
        assert_eq!(second_line(&painted, title), ["Google Chrome"], "rtl {rtl}");

        // A picture: the program, a dot and its size.
        let mut picture = from_teams(Kind::Image, "");
        (picture.width, picture.height) = (480, 320);
        let painted = painted_row(&picture, Some(("Snipping Tool", true)), false);
        let title = painted.text(&row_title(&picture));
        assert_eq!(
            second_line(&painted, title),
            ["Snipping Tool", "·", "480 × 320"],
            "rtl {rtl}"
        );

        // Tags as chips, 8 points after the text before them.
        let mut tagged = from_teams(Kind::Text, "Invoice 4821: 3 boxes of paper");
        tagged.tags = vec!["work".into()];
        let painted = painted_row(&tagged, Some(("Microsoft Outlook", true)), false);
        let name = painted.text("Microsoft Outlook");
        let words = painted.text("# work");
        let chip = painted
            .fills
            .iter()
            .copied()
            .find(|at| at.contains_rect(words))
            .expect("the tag's chip");
        assert!(
            near(along(chip).0, along(name).1 + 8.0),
            "rtl {rtl}: {chip:?} {name:?}"
        );
        assert!(
            (chip.center().y - name.center().y).abs() <= 1.0,
            "rtl {rtl}"
        );

        // No program and nothing else to say: one line, in the middle.
        let plain = Item::new(
            1,
            Kind::Text,
            Origin::Clipboard,
            "Lunch at noon\nAt the usual place".into(),
        );
        let painted = painted_row(&plain, None, false);
        let title = painted.text("Lunch at noon");
        assert!(
            near(title.center().y, painted.row.center().y),
            "rtl {rtl}: {title:?}"
        );
        assert_eq!(
            second_line(&painted, title),
            Vec::<String>::new(),
            "rtl {rtl}"
        );

        // A long name, fact and tags are cut before the time. Under the
        // pointer they stay as they are and show only up to the hover
        // buttons, so no text moves or is cut anew.
        let mut long = from_teams(
            Kind::Text,
            "C:/Users/Public/Documents/Quarterly reports/2026/Second quarter/summary.pdf",
        );
        long.tags = vec!["finance".into(), "quarterly".into(), "to read".into()];
        let program =
            "Inventory and Order Tracker Desktop for Small and Medium Businesses Worldwide";
        let time = row_time(long.created, false);
        let at_rest = painted_row(&long, Some((program, true)), false);
        for hot in [false, true] {
            let painted = painted_row(&long, Some((program, true)), hot);
            let title = painted.text("summary.pdf");
            let far_end = if hot {
                // The hover buttons' room.
                along(painted.row).1 - hover_room(3)
            } else {
                along(painted.text(&time)).0
            };
            let parts = painted
                .shown
                .iter()
                .filter(|at| at.top() > title.bottom() - 2.0);
            for part in parts {
                assert!(
                    along(*part).1 <= far_end + 0.5,
                    "rtl {rtl}, hot {hot}: {part:?}"
                );
            }
            assert_eq!(painted.cut, [program], "rtl {rtl}, hot {hot}");
            let moved: Vec<&(String, Rect)> = painted
                .texts
                .iter()
                .filter(|text| !at_rest.texts.contains(text))
                .collect();
            assert!(moved.is_empty(), "rtl {rtl}, hot {hot}: {moved:?}");
        }

        // Without tags the name reaches the time. It is Latin, so in Arabic
        // it reads against the window, with its first words at the far
        // end: under the pointer it is cut anew to end before the buttons'
        // fade, so those words stay readable.
        long.tags.clear();
        let at_rest = painted_row(&long, Some((program, true)), false);
        let hovered = painted_row(&long, Some((program, true)), true);
        let resting = at_rest.text("Inventory and Order");
        let name = hovered.text("Inventory and Order");
        let buttons = along(hovered.row).1 - hover_room(3);
        assert!(along(resting).1 > buttons, "rtl {rtl}: {resting:?}");
        if rtl {
            assert!(
                along(name).1 <= buttons - HOVER_FADE + 0.5,
                "{name:?} {buttons}"
            );
            assert!(name.width() < resting.width(), "{name:?} {resting:?}");
        } else {
            assert_eq!(name, resting);
        }
    }

    /// Under the pointer a line that reads the window's way keeps its room,
    /// as its last words go under the hover buttons. One that reads the
    /// other way is cut to what the buttons leave, never below the least.
    #[test]
    fn a_line_against_the_window_is_cut_anew_under_the_pointer() {
        assert!(!i18n::rtl());
        let (room, clear) = (300.0, Some(120.0));
        let arabic =
            "\u{645}\u{648}\u{639}\u{62f} \u{627}\u{644}\u{627}\u{62c}\u{62a}\u{645}\u{627}\u{639}";
        assert_eq!(room_under_pointer("Invoice 4821", room, None), room);
        assert_eq!(room_under_pointer("Invoice 4821", room, clear), room);
        assert_eq!(room_under_pointer(arabic, room, None), room);
        assert_eq!(room_under_pointer(arabic, room, clear), 120.0);
        assert_eq!(room_under_pointer(arabic, room, Some(-20.0)), LEAST_TEXT);
        // Latin first: the line reads left to right, whatever follows.
        let mixed = format!("Invoice {arabic}");
        assert_eq!(room_under_pointer(&mixed, room, clear), room);
    }

    arabic_test_pair!(
        a_rows_second_line_names_its_program,
        a_rows_second_line_names_its_program_right_to_left,
        a_rows_second_line_names_its_program_in_arabic,
        check_second_line
    );

    /// A row selected together with others shows its turn at its start, in
    /// the kind's place, and still its time.
    #[test]
    fn a_row_selected_with_others_shows_its_turn() {
        let ctx = window_with_icons();
        let mut it = Item::new(1, Kind::Text, Origin::Clipboard, "Lunch at noon".into());
        it.app = Some("Teams.exe".into());
        let hit = Hit {
            id: 1,
            closeness: None,
            weak: false,
            by_meaning: false,
        };
        for compact in [false, true] {
            let row_h = if compact { 40.0 } else { 58.0 };
            let row = Rect::from_min_size(Pos2::new(0.0, 100.0), Vec2::new(600.0, row_h));
            let output = frame(&ctx, egui::RawInput::default(), |ui| {
                let column = time_column(ui, std::iter::once((&it, false)));
                paint_row(
                    ui,
                    row,
                    false,
                    &it,
                    &hit,
                    None,
                    None,
                    true,
                    compact,
                    &[],
                    false,
                    None,
                    false,
                    false,
                    column,
                    1,
                    false,
                    Some(3),
                );
            });
            let place = |words: &str| {
                output
                    .shapes
                    .iter()
                    .find_map(|clipped| match &clipped.shape {
                        egui::Shape::Text(text) if text.galley.text() == words => {
                            Some(text.galley.rect.translate(text.pos.to_vec2()))
                        }
                        _ => None,
                    })
            };
            let turn = place("3").expect("the turn");
            assert!(row.contains_rect(turn), "compact {compact}: {turn:?}");
            let title = place("Lunch at noon").expect("the title");
            assert!(turn.right() < title.left(), "compact {compact}: {turn:?}");
            assert!(place(&row_time(it.created, false)).is_some());
        }
    }

    /// The popup names the program only where the fact still fits after it;
    /// else the program's icon stands alone and the fact shows whole.
    #[test]
    fn the_popup_leaves_out_the_program_before_it_cuts_the_fact() {
        let ctx = window_with_icons();
        let mut it = Item::new(1, Kind::Text, Origin::Clipboard, "#5865F2".into());
        it.app = Some("Code.exe".into());
        it.tags = vec!["design".into()];
        let program = Program {
            name: "Visual Studio Code".into(),
            icon: None,
        };
        let second = SecondLine::of_for(&it, Some(&program), false, &[], true).expect("a line");
        for (width, is_named) in [(250.0, false), (500.0, true)] {
            let output = frame(&ctx, egui::RawInput::default(), |ui| {
                let column = Rect::from_min_size(Pos2::new(0.0, 100.0), Vec2::new(width, 46.0));
                second.paint(ui, ui.painter(), LinePlace::at_rest(column), &[], false);
            });
            let shows = |words: &str| {
                output.shapes.iter().any(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) => text.galley.text() == words && !text.galley.elided,
                    _ => false,
                })
            };
            assert_eq!(shows("Visual Studio Code"), is_named, "{width} wide");
            assert!(shows("rgb(88, 101, 242)"), "{width} wide");
        }
    }

    /// A popup's row 410 points wide with a title too long for it: the
    /// title goes on over the time, which stands on the second line, and
    /// ends before the pin of a pinned item. A row with one line alone has
    /// the time beside its title.
    fn check_the_popups_title_goes_over_the_time() {
        let ctx = window_with_icons();
        let rtl = i18n::rtl();
        // Where a rect starts and ends in reading order.
        let along = |r: Rect| {
            if rtl {
                (-r.right(), -r.left())
            } else {
                (r.left(), r.right())
            }
        };
        let row = Rect::from_min_size(Pos2::new(0.0, 100.0), Vec2::new(410.0, 46.0));
        // The title, the time and the pin.
        let painted = |pinned: bool, app: Option<&str>| {
            let text = "word ".repeat(40);
            let mut it = Item::new(1, Kind::Text, Origin::Clipboard, text.into());
            it.pinned = pinned;
            it.app = app.map(str::to_string);
            let hit = Hit {
                id: 1,
                closeness: None,
                weak: false,
                by_meaning: false,
            };
            let output = frame(&ctx, egui::RawInput::default(), |ui| {
                let column = time_column(ui, std::iter::once((&it, false)));
                paint_row(
                    ui,
                    row,
                    false,
                    &it,
                    &hit,
                    None,
                    None,
                    false,
                    false,
                    &[],
                    true,
                    None,
                    false,
                    false,
                    column,
                    1,
                    false,
                    None,
                );
            });
            let time = row_time(it.created, false);
            let time = match bidi::has_rtl(&time) {
                true => bidi::job(&time, FontId::proportional(size::SMALL), Color32::GRAY).text,
                false => time,
            };
            let (mut title, mut time_at, mut pin) = (None, None, None);
            for clipped in &output.shapes {
                match &clipped.shape {
                    egui::Shape::Text(text) => {
                        let at = text.galley.rect.translate(text.pos.to_vec2());
                        if text.galley.text() == time {
                            time_at = Some(at);
                        } else if text.galley.text().starts_with("word") {
                            title = Some(at);
                        }
                    }
                    egui::Shape::Mesh(mesh)
                        if (mesh.calc_bounds().width() - PIN_SIZE).abs() < 0.01 =>
                    {
                        pin = Some(mesh.calc_bounds());
                    }
                    _ => {}
                }
            }
            (title.expect("the title"), time_at.expect("the time"), pin)
        };
        let (title, time, pin) = painted(false, Some("Teams.exe"));
        assert!(pin.is_none(), "rtl {rtl}");
        assert!(
            along(title).1 > along(time).0,
            "rtl {rtl}: {title:?} {time:?}"
        );
        assert!(
            along(title).1 <= along(row).1 - ROW_PADDING + 0.5,
            "rtl {rtl}"
        );
        assert!(
            time.center().y > title.bottom() - 2.0,
            "rtl {rtl}: {time:?}"
        );
        let (title, time, pin) = painted(true, Some("Teams.exe"));
        let pin = pin.expect("a pin");
        assert!(
            along(title).1 <= along(pin).0,
            "rtl {rtl}: {title:?} {pin:?}"
        );
        assert!((along(pin).1 - along(time).1).abs() <= 0.5, "rtl {rtl}");
        let (title, time, _) = painted(false, None);
        assert!(
            along(title).1 <= along(time).0,
            "rtl {rtl}: {title:?} {time:?}"
        );
        assert!(
            (title.center().y - time.center().y).abs() <= 1.0,
            "rtl {rtl}"
        );
    }

    arabic_test_pair!(
        the_popups_title_goes_over_the_time,
        the_popups_title_goes_over_the_time_right_to_left,
        the_popups_title_goes_over_the_time_in_arabic,
        check_the_popups_title_goes_over_the_time
    );

    /// One line names the first of several files and how many there are,
    /// as it gives a picture's size; two lines say how many on the second.
    #[test]
    fn a_one_line_row_of_several_files_says_how_many() {
        let it = Item::new(
            1,
            Kind::Files,
            Origin::Clipboard,
            "C:\\a\\budget.xlsx\nC:\\a\\photo.jpg".into(),
        );
        let count = t!("item-files-count", count = 2);
        assert_eq!(shown_title(&it, true), format!("budget.xlsx · {count}"));
        assert_eq!(shown_title(&it, false), "budget.xlsx");
        let one = Item::new(
            2,
            Kind::Files,
            Origin::Clipboard,
            "C:\\a\\budget.xlsx".into(),
        );
        assert_eq!(shown_title(&one, true), "budget.xlsx");
    }

    /// Whether `fade_below` fades a list of 20 rows, as the popup lays them
    /// out, scrolled to `from_end` points before its end.
    fn fades(from_end: f32) -> bool {
        let ctx = window();
        let total = 20.0 * (42.0 + ROW_GAP);
        let mut faded = false;
        // The scroll area learns its view's height in the first frame.
        for _ in 0..2 {
            let mut view = 0.0;
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 300.0))),
                ..Default::default()
            };
            let output = frame(&ctx, input, |ui| {
                let view_h = ui.available_height();
                let out = egui::ScrollArea::vertical()
                    .vertical_scroll_offset(total - view_h - from_end)
                    .auto_shrink([false, false])
                    .show(ui, |ui| ui.set_height(total));
                view = out.inner_rect.height();
                fade_below(ui, &out);
            });
            assert!(view > 0.0 && view < total, "{view}");
            // The fade: a mesh as tall as `FADE_HEIGHT` at the view's bottom.
            faded = output.shapes.iter().any(|clipped| match &clipped.shape {
                egui::Shape::Mesh(mesh) => {
                    let rect = mesh.calc_bounds();
                    (rect.height() - FADE_HEIGHT).abs() < 0.1 && (rect.bottom() - view).abs() < 0.1
                }
                _ => false,
            });
        }
        faded
    }

    /// The popup's list fades at its bottom while rows go on below, and
    /// not once its last row shows whole, with only the gap after it left
    /// below: there the selected last row sits.
    #[test]
    fn the_popups_fade_ends_at_its_last_row() {
        assert!(fades(40.0));
        assert!(!fades(ROW_GAP));
        assert!(!fades(0.0));
    }

    #[test]
    fn one_big_group_stays_linear() {
        let lines = with_headers(std::iter::repeat_n(Group::Today, 100_000));
        assert_eq!(lines[0], Line::Header(Group::Today, 100_000));
        assert_eq!(lines.len(), 100_001);
    }

    #[test]
    fn popup_second_line_shows_line_two_and_kwic_during_search() {
        let it = Item::new(
            1,
            Kind::Text,
            Origin::Clipboard,
            "fn main() {\n    let timeout = 30;\n    println!(\"{timeout}\");\n}".into(),
        );
        let browse = SecondLine::of_for(&it, None, false, &[], true).expect("second line");
        assert_eq!(browse.fact.as_deref(), Some("let timeout = 30;"));

        let searched =
            SecondLine::of_for(&it, None, false, &["println".into()], true).expect("kwic");
        assert!(
            searched
                .fact
                .as_deref()
                .is_some_and(|f| f.starts_with("L3: ") && f.contains("println")),
            "{:?}",
            searched.fact
        );
    }
}
