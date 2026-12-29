//! The grid view and the cards it paints.

pub(super) use super::grid_card::*;
use super::*;

/// Between cards, across and down: as far as the cards keep from the
/// window's edge.
pub(crate) const GRID_GAP: f32 = space::LARGE;

/// How many cards fit side by side in `width`, each at least 240 points
/// wide.
fn cards_per_row(width: f32) -> usize {
    ((width + GRID_GAP) / (240.0 + GRID_GAP)).floor().max(1.0) as usize
}

/// How tall a grid section header is (matching the list view).
const GRID_HEADER_H: f32 = 30.0;

/// Cards `heights` tall in rows of `cols` cards `card_w` wide, each row as
/// tall as its tallest card: where each goes from the top left.
fn in_rows(heights: &[f32], cols: usize, card_w: f32, gap: f32) -> Vec<Rect> {
    let mut places = Vec::with_capacity(heights.len());
    let mut top = 0.0;
    for row in heights.chunks(cols.max(1)) {
        let height = row.iter().copied().fold(0.0, f32::max);
        places.extend((0..row.len()).map(|col| {
            let corner = Pos2::new(col as f32 * (card_w + gap), top);
            Rect::from_min_size(corner, Vec2::new(card_w, height))
        }));
        top += height + gap;
    }
    places
}

/// How long a frame may spend measuring cards that don't show yet.
const MEASURE_TIME: Duration = Duration::from_millis(3);

/// How many times a frame may lay the grid out to settle the cards in its
/// view: measuring one moves those after it, which can bring in others.
const LAYOUTS_PER_FRAME: usize = 4;

/// What the fitted heights of cards depend on besides the items: the
/// cards' width, the density, the language and the screen's scale.
#[derive(Clone, Copy, PartialEq)]
struct CardLayout {
    width: f32,
    compact: bool,
    rtl: bool,
    pixels_per_point: f32,
}

/// The fitted heights of cards (D69), kept so that each card is measured
/// once for each layout of the grid: a frame with nothing new measures
/// nothing. The cards in the view are measured before they are drawn, and
/// those within a view's height of it as time allows (`MEASURE_TIME`); a card
/// further away keeps the height it had in an earlier layout, or stands in
/// with the height cards have when they are all the same. Heights are kept
/// for one item each, and those of items no longer in the history are
/// dropped.
#[derive(Default)]
pub(crate) struct CardHeights {
    layout: Option<CardLayout>,
    /// Goes up with each new layout, so a height knows whether it is up to
    /// date.
    generation: u64,
    /// Goes up whenever any item's cached height is inserted or removed.
    measured_rev: u64,
    by_item: HashMap<u64, Measured>,
}

struct Measured {
    generation: u64,
    /// The rows the card had between its content and its footer.
    rows: usize,
    height: f32,
}

impl CardHeights {
    /// Starts a frame with cards laid out as `layout`.
    fn start(&mut self, layout: CardLayout) {
        if self.layout != Some(layout) {
            self.layout = Some(layout);
            self.generation += 1;
        }
    }

    /// The height of `it`'s card, with the meaning chip when `by_meaning`:
    /// as last measured, or `stand_in` when it never was.
    fn height(&self, it: &Item, by_meaning: bool, stand_in: f32) -> f32 {
        let rows = rows_below(it, by_meaning);
        self.by_item
            .get(&it.id)
            .filter(|m| m.rows == rows)
            .map_or(stand_in, |m| m.height)
    }

    /// Whether `it`'s card is measured for this layout.
    fn is_measured(&self, it: &Item, by_meaning: bool) -> bool {
        self.by_item.get(&it.id).is_some_and(|m| {
            m.rows == rows_below(it, by_meaning) && m.generation == self.generation
        })
    }

    /// Keeps the `height` measured for `it`'s card. Says whether it changed.
    fn keep(&mut self, it: &Item, by_meaning: bool, stand_in: f32, height: f32) -> bool {
        let rows = rows_below(it, by_meaning);
        let before = self.height(it, by_meaning, stand_in);
        let generation = self.generation;
        self.by_item.insert(
            it.id,
            Measured {
                generation,
                rows,
                height,
            },
        );
        let changed = (height - before).abs() > 0.01;
        if changed {
            self.measured_rev = self.measured_rev.wrapping_add(1);
        }
        changed
    }

    /// Drops the heights of items no longer in `library`, once there are
    /// more heights than items.
    fn forget_gone(&mut self, library: &Library) {
        if self.by_item.len() > library.items().len() {
            self.by_item.retain(|id, _| library.get(*id).is_some());
        }
    }

    /// Drops the cached fitted height for one item after it is edited inline.
    pub(crate) fn forget_item(&mut self, id: u64) {
        self.by_item.remove(&id);
        self.generation = self.generation.wrapping_add(1);
        self.measured_rev = self.measured_rev.wrapping_add(1);
    }

    fn meta(&self) -> (u64, u64) {
        (self.generation, self.measured_rev)
    }
}

#[derive(Clone, PartialEq, Eq)]
struct GridLayoutKey {
    results_gen: u64,
    width_q: u32,
    card_h_q: u32,
    fit: bool,
    day_headers: bool,
    pinned_first: bool,
    split: usize,
    has_link: bool,
    heights_gen: u64,
    heights_rev: u64,
    /// The day headers go by today's date.
    today: chrono::NaiveDate,
}

#[derive(Default)]
pub(crate) struct GridLayoutCache {
    key: Option<GridLayoutKey>,
    /// The results of each day header.
    runs: Vec<(Group, std::ops::Range<usize>)>,
    headers: Vec<(Group, usize, f32)>,
    places: Vec<Rect>,
    strong_h: f32,
    link_h: f32,
    total: f32,
}

/// Splits contiguous items with the same `Group` into `(group, start..end)` runs.
fn group_runs(groups: impl Iterator<Item = Group>) -> Vec<(Group, std::ops::Range<usize>)> {
    let mut runs: Vec<(Group, std::ops::Range<usize>)> = Vec::new();
    for (idx, group) in groups.enumerate() {
        match runs.last_mut() {
            Some((g, range)) if *g == group => range.end = idx + 1,
            _ => runs.push((group, idx..idx + 1)),
        }
    }
    runs
}

impl App {
    /// Measures the cards of the results placed between `from` and `to`
    /// that this layout hasn't yet, `card_w` wide and at most `card_h` tall,
    /// until the `deadline`, if any; the next frame goes on from there. Says
    /// whether any height changed.
    fn measure_cards(
        &mut self,
        ui: &Ui,
        (from, to): (f32, f32),
        (card_w, card_h): (f32, f32),
        deadline: Option<Instant>,
    ) -> bool {
        let mut changed = false;
        for (hit, place) in self.results.iter().zip(&self.grid.layout_cache.places) {
            if place.bottom() < from || place.top() > to {
                continue;
            }
            let Some(it) = self.library.get(hit.id) else {
                continue;
            };
            if self.grid.heights.is_measured(it, hit.by_meaning) {
                continue;
            }
            if deadline.is_some_and(|deadline| Instant::now() >= deadline) {
                ui.ctx().request_repaint();
                break;
            }
            let height = fitted_height(ui, it, hit.by_meaning, card_w, card_h);
            changed |= self.grid.heights.keep(it, hit.by_meaning, card_h, height);
        }
        self.grid.heights.forget_gone(&self.library);
        changed
    }

    /// Places every result's card, with the day headers and the link to the
    /// weaker matches, unless they are placed already as `key` says.
    fn place_cards(&mut self, mut key: GridLayoutKey, cards: (usize, f32, f32)) {
        let (cols, card_w, card_h) = cards;
        if key.fit {
            (key.heights_gen, key.heights_rev) = self.grid.heights.meta();
        }
        if self.grid.layout_cache.key.as_ref() == Some(&key) {
            return;
        }
        let gap = GRID_GAP;
        let GridLayoutKey {
            fit,
            day_headers,
            pinned_first,
            split,
            has_link,
            ..
        } = key;
        let heights: Vec<f32> = self
            .results
            .iter()
            .map(|hit| match self.library.get(hit.id).filter(|_| fit) {
                Some(it) => self.grid.heights.height(it, hit.by_meaning, card_h),
                None => card_h,
            })
            .collect();
        let place = |heights: &[f32]| in_rows(heights, cols, card_w, gap);
        let bottom = |places: &[Rect]| places.iter().map(|p| p.bottom() + gap).fold(0.0, f32::max);
        let mut headers: Vec<(Group, usize, f32)> = Vec::new();
        // Whose day it is doesn't change while cards are measured.
        let same_groups = self.grid.layout_cache.key.as_ref().is_some_and(|k| {
            (k.results_gen, k.today, k.pinned_first) == (key.results_gen, key.today, pinned_first)
        });
        let mut runs = std::mem::take(&mut self.grid.layout_cache.runs);
        let (places, strong_h, link_h, total) = if day_headers {
            if !same_groups || runs.is_empty() {
                runs = group_runs(self.results.iter().map(|h| {
                    self.library
                        .get(h.id)
                        .map_or(Group::Older, |it| Group::of(it, pinned_first))
                }));
            }
            let mut places = Vec::with_capacity(self.results.len());
            let mut y = 0.0;
            for (group, range) in &runs {
                headers.push((*group, range.len(), y));
                y += GRID_HEADER_H;
                let group_places = place(&heights[range.clone()]);
                let end = bottom(&group_places);
                places.extend(
                    group_places
                        .into_iter()
                        .map(|p| p.translate(Vec2::new(0.0, y))),
                );
                y += end;
            }
            (places, y, 0.0, y)
        } else {
            runs.clear();
            let mut places = place(&heights[..split]);
            let strong_h = bottom(&places);
            let link_h = if has_link { WEAKER_LINE } else { 0.0 };
            let below = Vec2::new(0.0, strong_h + link_h);
            places.extend(
                place(&heights[split..])
                    .into_iter()
                    .map(|p| p.translate(below)),
            );
            let total = bottom(&places).max(strong_h + link_h);
            (places, strong_h, link_h, total)
        };
        self.grid.layout_cache = GridLayoutCache {
            key: Some(key),
            headers,
            places,
            strong_h,
            link_h,
            total,
            runs,
        };
    }

    /// Where the grid, `view` tall, scrolls to so that the item kept in place
    /// from the view before stays where it was, if it is listed.
    fn anchored_grid(&self, view: f32) -> Option<f32> {
        let cache = &self.grid.layout_cache;
        let places = self
            .results
            .iter()
            .zip(&cache.places)
            .map(|(hit, place)| (hit.id, place.top(), place.bottom()));
        anchored_offset(self.view_anchor, places, view, cache.total)
    }

    /// Cards in as many columns as fit.
    pub(super) fn grid(&mut self, ui: &mut Ui) {
        if self.results.is_empty() {
            // Until the first results come, show nothing rather than "no matches".
            if !self.searching {
                self.empty_list(ui);
            }
            return;
        }
        self.list.sync_query();
        // As wide as the cards, which leave room for the scroll bar.
        let full = ui.available_width();
        self.checklist_above(ui, 0.0, full - 12.0);
        let compact = self.cfg.density == Density::Compact;
        let gap = GRID_GAP;
        let card_h: f32 = if compact { 150.0 } else { 210.0 };
        // Leave room for the scroll bar so cards don't jump when it appears.
        let width = ui.available_width() - 12.0;
        let cols = cards_per_row(width);
        let card_w = (width - gap * (cols as f32 - 1.0)) / cols as f32;
        self.grid.cols = cols;
        let fit = self.cfg.card_height == CardHeight::Fit;
        let link = self.weaker_link_place();
        let split = link
            .and_then(|link| link.first_weak)
            .unwrap_or(self.results.len());
        let searching = !self.list.parsed_query().text.is_empty();
        let day_headers = !searching
            && link.is_none()
            && self.cfg.group_by_date
            && self.sort() == SortOrder::Recent;
        let pinned_first = self.cfg.pinned_first;
        self.grid.heights.start(CardLayout {
            width: card_w,
            compact,
            rtl: i18n::rtl(),
            pixels_per_point: ui.pixels_per_point(),
        });
        let today = i18n::local(crate::store::now()).date_naive();
        let cards = (cols, card_w, card_h);
        let view = ui.available_height();
        let seen_h = self.list_view.1.max(view);
        let base = GridLayoutKey {
            results_gen: self.results_gen,
            width_q: (width * 2.0).round() as u32,
            card_h_q: (card_h * 2.0).round() as u32,
            fit,
            day_headers,
            pinned_first,
            split,
            has_link: link.is_some(),
            heights_gen: 0,
            heights_rev: 0,
            today,
        };
        self.place_cards(base.clone(), cards);
        // Where the view starts: where it was, or, coming from another view,
        // where the item kept in place puts it.
        let placing = self.placing_anchor();
        let start = |app: &Self| {
            let anchored = placing.then(|| app.anchored_grid(view)).flatten();
            anchored.unwrap_or(app.list_view.0)
        };
        let mut moved = 0.0;
        if fit {
            let seen_from = start(self);
            // The first card in the view stays where it is while cards above
            // it get their own heights.
            let places = &self.grid.layout_cache.places;
            let first = places.iter().position(|p| p.bottom() > seen_from);
            let was = first.map(|i| places[i].top());
            for _ in 0..LAYOUTS_PER_FRAME {
                let from = start(self);
                if !self.measure_cards(ui, (from, from + seen_h), (card_w, card_h), None) {
                    break;
                }
                self.place_cards(base.clone(), cards);
            }
            // The ones around the view, for the next frames, as time allows.
            let deadline = Instant::now() + MEASURE_TIME;
            let from = start(self);
            let near = (from - seen_h, from + 2.0 * seen_h);
            if self.measure_cards(ui, near, (card_w, card_h), Some(deadline)) {
                self.place_cards(base, cards);
            }
            if let (Some(i), Some(was)) = (first, was) {
                moved = self.grid.layout_cache.places[i].top() - was;
            }
        }
        let anchored = placing.then(|| self.anchored_grid(view)).flatten();
        let headers = &self.grid.layout_cache.headers;
        let places = &self.grid.layout_cache.places;
        let strong_h = self.grid.layout_cache.strong_h;
        let link_h = self.grid.layout_cache.link_h;
        let total = self.grid.layout_cache.total;
        // Plain rows step by index; otherwise the arrow keys go by place.
        self.grid.places = if fit || split < self.results.len() || day_headers {
            self.results
                .iter()
                .map(|h| h.id)
                .zip(places.iter().copied())
                .collect()
        } else {
            Vec::new()
        };

        // A scroll place of its own: the list's rows are shorter than cards.
        let mut sa = egui::ScrollArea::vertical()
            .id_salt("grid")
            .auto_shrink([false, false]);
        let (off, view_h) = self.list_view;
        let off = if off > 0.0 { off + moved } else { off };
        if let Some(offset) = anchored {
            sa = sa.vertical_scroll_offset(offset);
        } else if moved.abs() > 0.5 && off > 0.0 {
            sa = sa.vertical_scroll_offset(off);
        }
        let card_places = || {
            self.results
                .iter()
                .zip(places)
                .map(|(hit, place)| (hit.id, place.top(), place.bottom()))
        };
        // Until the grid has been drawn once, its height is unknown: the
        // scroll waits for that frame.
        if self.scroll_to_selected && view_h > 0.0 {
            self.scroll_to_selected = false;
            if let Some(i) = self
                .list
                .selected
                .and_then(|id| self.results.iter().position(|h| h.id == id))
            {
                let place = places[i];
                if place.top() < off {
                    sa = sa.vertical_scroll_offset(place.top());
                } else if place.bottom() > off + view_h {
                    sa = sa.vertical_scroll_offset(place.bottom() + gap - view_h);
                }
            }
        }

        let terms = self.list.search_terms().to_vec();
        let mut actions = Vec::new();
        // A right-click, or Shift+F10 on the selected card, opens a menu.
        let mut open_menu = None;
        let menu_key = self.menu_by_key;
        // After a delete the cards after it glide into the gap.
        let moving = ui.ctx().style_of(ui.ctx().theme()).animation_time > 0.0;
        let glide = if moving && self.glide_until.is_some_and(|t| Instant::now() < t) {
            GLIDE_TIME
        } else {
            0.0
        };
        let turns = self.paste_places();
        // The hover buttons' tips name their keys.
        let keys = self.cfg.keys.clone();
        let quick_way = quick_copy_way(&keys, self.win.previous.load(Ordering::SeqCst));
        // While an item's menu is open, the cards under it stay calm.
        let menu_open = self.item_menu.as_ref().is_some_and(|m| !m.in_popup);
        let frame = ui.ctx().cumulative_pass_nr();
        // The thumbnails of rows, unless a card shows more pixels than they
        // have.
        let shown_px = (card_w - 2.0 * CARD_PADDING) * ui.pixels_per_point();
        let media = &mut self.media;
        let (picture_size, pictures, seen) = if shown_px > crate::images::THUMB_PX as f32 {
            (Size::Card, &media.card_pictures, &mut media.card_seen)
        } else {
            (Size::Thumb, &media.thumbs, &mut media.thumb_seen)
        };
        let (library, results, loader, selected, programs, marked) = (
            &self.library,
            &self.results,
            &mut media.loader,
            self.list.selected,
            &mut self.programs,
            &self.list.marked,
        );
        let (code_colors, color_code) = (&mut self.code_colors, self.cfg.code_colors);
        let out = sa.show_viewport(ui, |ui, viewport| {
            ui.set_height(total);
            let origin = ui.max_rect().min;
            for &(group, count, header_y) in headers {
                if header_y + GRID_HEADER_H >= viewport.min.y && header_y <= viewport.max.y {
                    // Its text starts where the cards do.
                    let hrect = Rect::from_min_size(
                        Pos2::new(origin.x, origin.y + header_y),
                        Vec2::new(width, GRID_HEADER_H),
                    )
                    .expand2(Vec2::new(ROW_PADDING, 0.0));
                    list::paint_header(ui, hrect, group, count);
                }
            }
            let shows =
                |place: &Rect| place.bottom() >= viewport.min.y && place.top() <= viewport.max.y;
            // Cards fill from the reading-start side.
            let corner = |place: &Rect| {
                let x = if i18n::rtl() {
                    (cols as f32 - 1.0) * (card_w + gap) - place.left()
                } else {
                    place.left()
                };
                Pos2::new(x, place.top())
            };
            // Only the cards that show glide: one that comes into view is
            // at its place, not on its way from where it last showed.
            let (card_ids, corners): (Vec<u64>, Vec<Pos2>) = results
                .iter()
                .zip(places)
                .filter(|(_, place)| shows(place))
                .map(|(hit, place)| (hit.id, corner(place)))
                .unzip();
            let glides = egui::Id::unique("card-glides");
            let on_the_way = motion::glide(ui.ctx(), glides, &card_ids, &corners, glide);
            let mut corners = on_the_way.into_iter();
            for (hit, place) in results.iter().zip(places) {
                if !shows(place) {
                    continue;
                }
                let at = corners.next().unwrap_or(corner(place));
                let rect = Rect::from_min_size(
                    Pos2::new(origin.x + at.x, origin.y + at.y + 2.0),
                    place.size(),
                );
                let Some(it) = library.get(hit.id) else {
                    continue;
                };
                let picture_seen = (&mut *seen, frame);
                let thumb = small_picture(it, pictures, loader, picture_size, picture_seen);
                let resp = ui.interact(rect, egui::Id::unique(("card", it.id)), Sense::CLICK);
                let chosen = Some(it.id) == selected;
                // Selected alone or together with others.
                let lit = chosen || marked.contains(&it.id);
                let program = programs.get_for(it.app.as_deref(), it.program.as_deref());
                set_item_widget_info(&resp, it, program, hit.by_meaning, lit);
                // The hover buttons act on one item: those selected together
                // have the bar at the bottom instead.
                let in_group = marked.len() > 1 && marked.contains(&it.id);
                let hot = !menu_open && !in_group && ui.rect_contains_pointer(rect);
                let relevance = relevance_level(hit);
                let dated = day_headers && Group::of(it, pinned_first) != Group::Pinned;
                // Code in its colors once they are ready (D95).
                let colored = (color_code && is_code(it))
                    .then(|| code_colors.of(it))
                    .flatten();
                let colored = colored.as_deref();
                let parts = paint_card_full(
                    ui,
                    rect,
                    hot,
                    it,
                    thumb,
                    program,
                    relevance,
                    lit,
                    &terms,
                    colored,
                    hit.by_meaning,
                    dated,
                );
                paint_card_turn(ui, rect, it.id, turns.get(&it.id).copied());
                paint_meaning_chip_tip(ui, it.id, parts.meaning_chip);
                let mut copied_color = false;
                if let Some((copy_rect, other_value)) = parts.color_copy {
                    let c_resp = ui
                        .interact(
                            copy_rect,
                            egui::Id::unique(("color-copy", it.id)),
                            Sense::click(),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    let tip_label = t!("details-copy-color", value = bidi::isolate(&other_value));
                    if tip(c_resp, &tip_label).clicked() {
                        actions.push(Command::CopyText(other_value));
                        copied_color = true;
                    }
                }
                let _ = handle_item_clicks(
                    ui,
                    &resp,
                    rect,
                    it.id,
                    chosen,
                    false,
                    copied_color,
                    menu_key,
                    Vec2::new(16.0, rect.height() - 8.0),
                    &mut actions,
                    &mut open_menu,
                );
                if hot {
                    let size = 30.0;
                    let y = rect.bottom() - CARD_FOOTER / 2.0 - size / 2.0;
                    let at = |x: f32| {
                        flip(
                            rect,
                            Rect::from_min_size(Pos2::new(x, y), Vec2::splat(size)),
                        )
                    };
                    // Delete, the last one, stays apart at the other end.
                    let xs = [
                        at(rect.right() - 8.0 - 3.0 * size - 8.0),
                        at(rect.right() - 8.0 - 2.0 * size - 4.0),
                        at(rect.right() - 8.0 - size),
                        at(rect.left() + 8.0),
                    ];
                    let buttons = hover_item_buttons(it, &keys, &quick_way, true);
                    for (b, (icon, tip, action)) in xs.into_iter().zip(buttons) {
                        if icon_button_at(
                            ui,
                            b,
                            egui::Id::unique(("card-action", it.id, &tip)),
                            icon,
                            &tip,
                        )
                        .clicked()
                        {
                            actions.push(action);
                        }
                    }
                }
            }
            let link_shown = strong_h <= viewport.max.y && strong_h + link_h >= viewport.min.y;
            if let Some(link) = link.filter(|_| link_shown) {
                let rect = Rect::from_min_size(
                    Pos2::new(origin.x, origin.y + strong_h),
                    Vec2::new(width, link_h),
                );
                actions.extend(link.clicked(ui, rect));
            }
        });
        self.list_view = (out.state.clamped_offset().y, out.inner_rect.height());
        let (offset, view) = self.list_view;
        self.view_anchor = anchor_among(card_places(), self.list.selected, offset, view);
        self.apply_actions(actions);
        self.after_rows(open_menu, false);
        self.item_menu(ui, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_of_cards_is_as_tall_as_its_tallest_card() {
        let places = in_rows(&[100.0, 50.0, 80.0, 30.0, 40.0], 2, 200.0, 10.0);
        let card = |x: f32, y: f32, height: f32| {
            Rect::from_min_size(Pos2::new(x, y), Vec2::new(200.0, height))
        };
        let expected = [
            card(0.0, 0.0, 100.0),
            card(210.0, 0.0, 100.0),
            card(0.0, 110.0, 80.0),
            card(210.0, 110.0, 80.0),
            // The last row has one card, and is as short as it.
            card(0.0, 200.0, 40.0),
        ];
        assert_eq!(places, expected);
    }

    /// Runs `check` in a frame of a window with the app's fonts, at
    /// `scale` pixels per point.
    fn in_window(scale: f32, mut check: impl FnMut(&Ui)) {
        let ctx = crate::test_ui::window();
        ctx.set_pixels_per_point(scale);
        crate::test_ui::frame(&ctx, egui::RawInput::default(), |ui| check(ui));
        assert_eq!(ctx.pixels_per_point(), scale);
    }

    /// How many lines laid-out text has.
    fn rows(lines: &[(Arc<egui::Galley>, bool)]) -> usize {
        lines.iter().map(|(g, _)| g.rows.len()).sum()
    }

    /// A card as tall as its content shows every line the cap allows, with
    /// no room left over, and a one-line card is as tall as one line needs.
    #[test]
    fn a_fitted_card_holds_every_line_the_cap_allows() {
        let text = |id: u64, text: &str| Item::new(id, Kind::Text, Origin::Clipboard, text.into());
        let long = "word ".repeat(400);
        let samples = [
            text(1, "Lunch at noon"),
            text(2, "Call the bank\nPick up the parcel\nBook the flights"),
            text(3, "fn main() {\n    println!(\"Hello, world!\");\n}"),
            text(
                4,
                "Dear team, the new version is out. Please update and tell me what you think.",
            ),
            text(
                5,
                "SELECT name, total FROM orders WHERE total > 1000 ORDER BY total DESC;",
            ),
            text(6, "موعد الاجتماع يوم الخميس الساعة العاشرة والنصف صباحًا"),
            text(7, &long),
        ];
        let tagged: Vec<Item> = samples
            .iter()
            .map(|it| {
                let mut it = it.clone();
                it.tags = vec!["work".into()];
                it
            })
            .collect();
        for scale in [1.0, 1.25, 1.5] {
            in_window(scale, |ui| {
                for (it, width, tallest) in samples.iter().chain(&tagged).flat_map(|it| {
                    [240.0, 300.0, 370.0, 494.0]
                        .into_iter()
                        .flat_map(move |width| [240.0, 336.0].map(|tallest| (it, width, tallest)))
                }) {
                    let case = format!("{:?} at {width} by {tallest}, scale {scale}", it.text);
                    let tagged = !it.tags.is_empty();
                    let height = fitted_height(ui, it, false, width, tallest);
                    assert!(height <= tallest, "{case}: {height}");
                    let card = Rect::from_min_size(Pos2::ZERO, Vec2::new(width, height));
                    let body = card_body(card, usize::from(tagged));
                    let code = is_code(it);
                    let extra = if code {
                        CODE_HEADER_H + space::TINY + 2.0 * CODE_SURFACE_PAD
                    } else {
                        0.0
                    };
                    let inner_of = |b: Rect| {
                        if code {
                            Vec2::new(
                                (b.width() - 2.0 * CODE_SURFACE_PAD).max(40.0),
                                (b.height() - extra)
                                    .max(line_height(ui, &FontId::monospace(size::CONTROL))),
                            )
                        } else {
                            b.size()
                        }
                    };
                    // As the card draws it, all of it, and at the cap.
                    let (shown, _) = card_text(ui, it, &[], inner_of(body), None);
                    let every = Vec2::new(inner_of(body).x, f32::INFINITY);
                    let (all, _) = card_text(ui, it, &[], every, None);
                    let whole = Rect::from_min_size(Pos2::ZERO, Vec2::new(width, tallest));
                    let (capped, _) = card_text(
                        ui,
                        it,
                        &[],
                        inner_of(card_body(whole, usize::from(tagged))),
                        None,
                    );
                    assert_eq!(rows(&shown), rows(&capped), "{case}");
                    if *it.text == *long {
                        assert!(rows(&shown) < rows(&all), "{case}: the long text is cut");
                        assert!(shown[0].0.elided, "{case}: it ends with the cut-off mark");
                    } else {
                        assert_eq!(rows(&shown), rows(&all), "{case}: a line was lost");
                    }
                    // Exactly as tall as its lines (plus header & padding for code).
                    let lines_h: f32 = shown.iter().map(|(g, _)| g.size().y).sum();
                    assert!(
                        (lines_h + extra - body.height()).abs() < 0.01,
                        "{case}: {lines_h} + {extra} vs {}",
                        body.height()
                    );
                }
                let one_line = fitted_height(ui, &samples[0], false, 370.0, 210.0);
                let line = line_height(ui, &FontId::proportional(size::LARGE));
                let expected = CARD_PADDING + line + BELOW_CONTENT + CARD_FOOTER;
                assert!((one_line - expected).abs() < 0.01, "{one_line} {expected}");
            });
        }
    }

    /// The texts `it` is drawn with on a card `height` tall, from the top,
    /// each with the size of its letters.
    fn card_texts(it: &Item, height: f32) -> Vec<(String, f32)> {
        let ctx = crate::test_ui::window();
        let output = crate::test_ui::frame(&ctx, egui::RawInput::default(), |ui| {
            let card = Rect::from_min_size(Pos2::ZERO, Vec2::new(240.0, height));
            paint_card(
                ui,
                card,
                false,
                it,
                None,
                None,
                None,
                false,
                &[],
                None,
                false,
            );
        });
        let texts = output.shapes.iter().filter_map(|clipped| {
            let egui::Shape::Text(text) = &clipped.shape else {
                return None;
            };
            let letters = text.galley.job.sections.first()?.format.font_id.size;
            Some((text.pos.y, text.galley.text().to_string(), letters))
        });
        let mut texts: Vec<_> = texts.collect();
        texts.sort_by(|a, b| a.0.total_cmp(&b.0));
        let texts = texts.into_iter().map(|(_, text, letters)| (text, letters));
        texts.collect()
    }

    /// A short text is drawn larger on a card with room for all of it, and
    /// in its usual size on a card only as tall as it needs. A word too
    /// wide for the card isn't broken to be larger.
    #[test]
    fn a_short_text_uses_the_room_of_its_card() {
        let text = |text: &str| Item::new(1, Kind::Text, Origin::Clipboard, text.into());
        let letters = |it: &Item, height: f32| card_texts(it, height)[0].1;
        let short = text("Can you send me the updated budget before noon?");
        assert_eq!(letters(&short, 210.0), size::TITLE);
        assert_eq!(letters(&short, 104.0), size::LARGE);
        let address = text("a.rather.long.name@orders.example.com");
        assert_eq!(letters(&address, 210.0), size::LARGE);
        let mut named = short.clone();
        named.name = Some("Reminder".into());
        let body = &card_texts(&named, 210.0)[1];
        assert_eq!(body.1, size::BODY, "{body:?}");
    }

    /// Each line of code stays on one row of its card, unless a search
    /// found a word only past the edge; code of one line wraps.
    #[test]
    fn code_keeps_its_lines_on_a_card() {
        let code = "pub fn total(items: &[LineItem], discount: f64) -> f64 {\n    \
                    items.iter().sum()\n}";
        let it = Item::new(1, Kind::Text, Origin::Clipboard, code.into());
        let query = "SELECT name, total FROM orders WHERE total > 1000 ORDER BY total DESC;";
        let one_line = Item::new(2, Kind::Text, Origin::Clipboard, query.into());
        in_window(1.0, |ui| {
            let size = Vec2::new(200.0, 400.0);
            let shown = |it: &Item, term: &str| {
                let terms: Vec<String> = [term].iter().map(|t| t.to_string()).collect();
                let terms = if term.is_empty() { &[][..] } else { &terms[..] };
                rows(&card_text(ui, it, terms, size, None).0)
            };
            assert_eq!(shown(&it, ""), 3);
            assert_eq!(shown(&it, "total"), 3, "in sight");
            assert!(shown(&it, "discount") > 3, "past the edge");
            assert!(shown(&one_line, "") > 1);
        });
    }

    /// A card of files has each name on a row of its own, all of them on a
    /// card as tall as they need, and "…" after the last one that fits on a
    /// shorter card. A path without an extension counts as a folder.
    #[test]
    fn a_card_of_files_has_a_row_for_each_name() {
        let paths = "C:\\Work\\budget.xlsx\nC:\\Work\\photos\nC:\\Work\\notes.txt";
        let it = Item::new(1, Kind::Files, Origin::Clipboard, paths.into());
        let names = |height: f32| {
            let texts = card_texts(&it, height).into_iter();
            texts.map(|(text, _)| text).collect::<Vec<String>>()
        };
        let mut fitted = 0.0;
        in_window(1.0, |ui| {
            fitted = fitted_height(ui, &it, false, 240.0, 210.0)
        });
        assert_eq!(names(fitted)[..3], ["budget.xlsx", "photos", "notes.txt"]);
        assert_eq!(names(fitted - 20.0)[..2], ["budget.xlsx", "photos…"]);
        let icon = |name: &str| path_icon(std::path::Path::new(name));
        assert!(icon("budget.xlsx") == Icon::File && icon("photos") == Icon::Folder);
    }

    /// A link's card says its site once, with the rest of the address
    /// under it, and nothing under a site's first page.
    #[test]
    fn a_link_card_says_its_site_once() {
        let shown = |address: &str| {
            let it = Item::new(1, Kind::Link, Origin::Clipboard, address.into());
            let texts = card_texts(&it, 210.0).into_iter();
            texts.map(|(text, _)| text).collect::<Vec<String>>()
        };
        let page = shown("https://www.rust-lang.org/learn");
        assert_eq!(page[..2], ["rust-lang.org", "/learn"]);
        let first_page = shown("https://www.rust-lang.org/");
        assert_eq!(first_page[0], "rust-lang.org");
        assert_eq!(first_page.len(), page.len() - 1, "{first_page:?}");
    }

    /// A weaker match's card shows no bars, and its program's name takes
    /// their room, as on the card of a match without a meaning score. A
    /// strong match's card shows its bars.
    #[test]
    fn a_weaker_match_shows_no_bars_on_its_card() {
        let ctx = crate::test_ui::window();
        let mut it = Item::new(1, Kind::Text, Origin::Clipboard, "Lunch at noon".into());
        it.app = Some("Inventory and Order Tracker Desktop.exe".into());
        // How many bars the card shows, and its program's name as shown.
        let card = |closeness: Option<f32>, weak: bool| {
            let hit = Hit {
                id: 1,
                closeness,
                weak,
                by_meaning: false,
            };
            let output = crate::test_ui::frame(&ctx, egui::RawInput::default(), |ui| {
                let rect = Rect::from_min_size(Pos2::new(0.0, 100.0), Vec2::new(240.0, 210.0));
                let relevance = relevance_level(&hit);
                paint_card(
                    ui,
                    rect,
                    false,
                    &it,
                    None,
                    None,
                    relevance,
                    false,
                    &[],
                    None,
                    false,
                );
            });
            let mut bars = 0;
            let mut name = None;
            for clipped in &output.shapes {
                match &clipped.shape {
                    egui::Shape::Rect(shape) if shape.rect.width() == 4.0 => bars += 1,
                    egui::Shape::Text(text) if text.galley.text().starts_with("Inventory") => {
                        name = Some(text.galley.text().to_string());
                    }
                    _ => {}
                }
            }
            (bars, name.expect("the program's name"))
        };
        let (strong, strong_name) = card(Some(1.0), false);
        let (weak, weak_name) = card(Some(0.2), true);
        let (plain, plain_name) = card(None, false);
        assert_eq!((strong, weak, plain), (3, 0, 0), "bars");
        assert_eq!(weak_name, plain_name);
        assert!(
            weak_name.chars().count() > strong_name.chars().count(),
            "{weak_name} {strong_name}"
        );
    }

    /// A color's card: a swatch 40 points square at the top of its body,
    /// on the side its value is written from, and its two lines 12 points
    /// beside it, centred on its height. A card as tall as its content is
    /// as tall as that. From the left, or in Arabic a value with no letters
    /// from the right.
    fn check_color_card() {
        let ctx = crate::test_ui::window();
        for value in ["#5865F2", "#123456"] {
            let it = Item::new(1, Kind::Text, Origin::Clipboard, value.into());
            let color = color_in(value).expect("a color");
            let other_way = color_other_way(value, color);
            let rtl = bidi::starts_rtl(value, i18n::rtl());
            for fitted in [false, true] {
                let case = format!("{value}, fitted {fitted}, rtl {rtl}");
                let mut card = Rect::NOTHING;
                let mut expected_body = 0.0;
                let output = crate::test_ui::frame(&ctx, egui::RawInput::default(), |ui| {
                    expected_body = color_content_height(ui);
                    let height = if fitted {
                        fitted_height(ui, &it, false, 300.0, 210.0)
                    } else {
                        210.0
                    };
                    card = Rect::from_min_size(Pos2::new(0.0, 100.0), Vec2::new(300.0, height));
                    paint_card(
                        ui,
                        card,
                        false,
                        &it,
                        None,
                        None,
                        None,
                        false,
                        &[],
                        None,
                        false,
                    );
                });
                let body = card_body(card, 0);
                let mut swatches = Vec::new();
                let (mut value_line, mut other_line) = (None, None);
                for clipped in &output.shapes {
                    match &clipped.shape {
                        egui::Shape::Rect(shape) if shape.fill == color => {
                            swatches.push(shape.rect)
                        }
                        egui::Shape::Text(text) => {
                            let at = text.galley.rect.translate(text.pos.to_vec2());
                            let words = text.galley.text();
                            if words == value {
                                value_line = Some(at);
                            } else if words.contains(&other_way) {
                                other_line = Some(at);
                            }
                        }
                        _ => {}
                    }
                }
                assert_eq!(swatches.len(), 1, "{case}: {swatches:?}");
                let swatch = swatches[0];
                assert_eq!(swatch.width(), body.width(), "{case}");
                assert_eq!(swatch.height(), COLOR_BANNER_H, "{case}");
                assert_eq!(swatch.left_top(), body.left_top(), "{case}");
                let (value_line, other_line) = (value_line.expect(&case), other_line.expect(&case));
                assert!(
                    swatch.contains(value_line.center()),
                    "{case}: value should be centered on banner"
                );
                assert!(other_line.top() >= swatch.bottom(), "{case}");
                if fitted {
                    assert!(
                        (body.height() - expected_body).abs() <= 0.01,
                        "{case}: {} vs {expected_body}",
                        body.height()
                    );
                    assert!(other_line.bottom() <= body.bottom() + 1.0, "{case}");
                }
            }
        }
    }

    crate::test_ui::arabic_test_pair!(
        a_color_card_shows_a_small_swatch,
        a_color_card_shows_a_small_swatch_right_to_left,
        a_color_card_shows_a_small_swatch_in_arabic,
        check_color_card
    );

    /// A card found by meaning shows the chip in a row of its own above its
    /// tags, at the reading start, and its content leaves room for both.
    fn check_meaning_chip() {
        let ctx = crate::test_ui::window_with_icons();
        let mut it = Item::new(1, Kind::Text, Origin::Clipboard, "Lunch at noon".into());
        it.tags = vec!["work".into()];
        let card = Rect::from_min_size(Pos2::new(0.0, 100.0), Vec2::new(300.0, 210.0));
        let mut chip = None;
        let output = crate::test_ui::frame(&ctx, egui::RawInput::default(), |ui| {
            chip = paint_card(
                ui,
                card,
                false,
                &it,
                None,
                None,
                None,
                false,
                &[],
                None,
                true,
            );
        });
        let chip = chip.expect("a chip on a card found by meaning");
        let tags_top = card.bottom() - CARD_FOOTER - TAG_ROW;
        assert!(chip.bottom() <= tags_top, "above the tags: {chip:?}");
        assert!(
            card_body(card, 2).bottom() <= chip.top(),
            "the content ends above it"
        );
        if i18n::rtl() {
            assert!(
                (chip.right() - (card.right() - CARD_PADDING)).abs() < 0.5,
                "{chip:?}"
            );
        } else {
            assert!(
                (chip.left() - (card.left() + CARD_PADDING)).abs() < 0.5,
                "{chip:?}"
            );
        }
        let label = t!("item-by-meaning");
        let drawn = output.shapes.iter().any(|clipped| match &clipped.shape {
            egui::Shape::Text(text) => {
                text.galley.text() == label
                    && chip.contains_rect(text.galley.rect.translate(text.pos.to_vec2()))
            }
            _ => false,
        });
        assert!(drawn, "its words inside it");
        // Without it, no chip.
        crate::test_ui::frame(&ctx, egui::RawInput::default(), |ui| {
            let none = paint_card(
                ui,
                card,
                false,
                &it,
                None,
                None,
                None,
                false,
                &[],
                None,
                false,
            );
            assert!(none.is_none());
        });
    }

    crate::test_ui::arabic_test_pair!(
        a_card_found_by_meaning_shows_the_chip,
        a_card_found_by_meaning_shows_the_chip_in_arabic_too,
        a_card_found_by_meaning_shows_the_chip_in_arabic,
        check_meaning_chip
    );

    #[test]
    fn a_card_is_measured_once_for_each_layout() {
        let mut heights = CardHeights::default();
        let mut it = Item::new(1, Kind::Text, Origin::Clipboard, "Lunch at noon".into());
        let layout = |width: f32| CardLayout {
            width,
            compact: false,
            rtl: false,
            pixels_per_point: 1.0,
        };
        heights.start(layout(300.0));
        // Until it is measured, a card is as tall as cards of one height.
        assert!(!heights.is_measured(&it, false));
        assert_eq!(heights.height(&it, false, 210.0), 210.0);
        assert!(heights.keep(&it, false, 210.0, 84.0));
        assert_eq!(heights.height(&it, false, 210.0), 84.0);
        // The next frame with nothing new measures nothing.
        heights.start(layout(300.0));
        assert!(heights.is_measured(&it, false));
        // At another width the earlier height stands in until the card is
        // measured again.
        heights.start(layout(280.0));
        assert!(!heights.is_measured(&it, false));
        assert_eq!(heights.height(&it, false, 210.0), 84.0);
        assert!(heights.keep(&it, false, 210.0, 106.0));
        assert_eq!(heights.height(&it, false, 210.0), 106.0);
        // Tags add their row, and so does the meaning chip in a search that
        // finds the item by meaning: measured again.
        it.tags = vec!["work".into()];
        assert!(!heights.is_measured(&it, false));
        assert_eq!(heights.height(&it, false, 210.0), 210.0);
        assert!(heights.keep(&it, false, 210.0, 134.0));
        assert!(!heights.is_measured(&it, true));
        assert!(heights.keep(&it, true, 210.0, 162.0));
        // Measured to the same height, nothing after it has to move.
        heights.start(layout(290.0));
        assert!(!heights.keep(&it, true, 210.0, 162.0));
    }

    #[test]
    fn group_runs_splits_contiguous_sections() {
        let runs = group_runs(
            [
                Group::Pinned,
                Group::Pinned,
                Group::Today,
                Group::Older,
                Group::Older,
                Group::Older,
            ]
            .into_iter(),
        );
        assert_eq!(
            runs,
            vec![
                (Group::Pinned, 0..2),
                (Group::Today, 2..3),
                (Group::Older, 3..6),
            ]
        );
    }

    #[test]
    fn text_card_excerpt_centers_on_deep_match() {
        let mut lines: Vec<String> = (1..=30).map(|i| format!("line {i}")).collect();
        lines[24] = "critical timeout reached on port 5432".into();
        let doc = lines.join("\n");
        let excerpt = text_card_excerpt(&doc, &["timeout".into()]);
        assert!(excerpt.starts_with("…\n"), "{excerpt}");
        assert!(excerpt.contains("critical timeout reached"), "{excerpt}");
    }

    #[test]
    fn a_pictures_card_shows_the_text_found_in_it() {
        let ctx = crate::test_ui::window_with_icons();
        let white = egui::ColorImage::filled([64, 48], Color32::WHITE);
        let thumb = ctx.load_texture("ocr-img", white, Default::default());
        let mut it = Item::new(1, Kind::Image, Origin::Clipboard, "".into());
        (it.width, it.height) = (640, 480);
        it.ocr = Some("Monthly Receipt Total $42.00".into());
        let card = Rect::from_min_size(Pos2::ZERO, Vec2::new(280.0, 210.0));
        let output = crate::test_ui::frame(&ctx, egui::RawInput::default(), |ui| {
            paint_card(
                ui,
                card,
                false,
                &it,
                Some(thumb.clone()),
                None,
                None,
                false,
                &["receipt".into()],
                None,
                false,
            );
        });
        let has_ocr_text = output.shapes.iter().any(|c| match &c.shape {
            egui::Shape::Text(t) => t.galley.text().contains("Receipt"),
            _ => false,
        });
        assert!(has_ocr_text, "the words found in the picture");
    }
}
