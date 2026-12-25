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

/// Cards `heights` tall stacked in `cols` columns `card_w` wide, each in
/// the shortest column so far, the leftmost of equals: where each goes from
/// the top left.
fn stack(heights: &[f32], cols: usize, card_w: f32, gap: f32) -> Vec<Rect> {
    let mut tops = vec![0.0f32; cols.max(1)];
    heights
        .iter()
        .map(|&h| {
            let col = (0..tops.len())
                .min_by(|&a, &b| tops[a].total_cmp(&tops[b]))
                .unwrap_or(0);
            let place = Rect::from_min_size(
                Pos2::new(col as f32 * (card_w + gap), tops[col]),
                Vec2::new(card_w, h),
            );
            tops[col] += h + gap;
            place
        })
        .collect()
}

/// How long a frame may spend measuring cards (see `CardHeights`).
const MEASURE_TIME: Duration = Duration::from_millis(4);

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
/// nothing. A new layout, such as each new width while the window is
/// resized, measures the cards again in the results' order for as long as
/// a frame may (`MEASURE_TIME`); until its turn, a card keeps the height
/// it had in an earlier layout. Heights are kept for one item each, and
/// those of items no longer in the history are dropped.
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

    /// The height of `it`'s card, with the meaning chip when `by_meaning`,
    /// and whether it is up to date: as measured for this layout; or
    /// measured now by `measure` before `deadline`; or else, until a later
    /// frame, its height in an earlier layout, or `stand_in` when it has
    /// none.
    fn height(
        &mut self,
        it: &Item,
        by_meaning: bool,
        deadline: Instant,
        stand_in: f32,
        measure: impl FnOnce() -> f32,
    ) -> (f32, bool) {
        let rows = rows_below(it, by_meaning);
        let known = self
            .by_item
            .get(&it.id)
            .filter(|m| m.rows == rows)
            .map(|m| (m.generation, m.height));
        if let Some((generation, height)) = known {
            if generation == self.generation {
                return (height, true);
            }
        }
        if Instant::now() >= deadline {
            return (known.map_or(stand_in, |(_, height)| height), false);
        }
        let height = measure();
        let generation = self.generation;
        self.by_item.insert(
            it.id,
            Measured {
                generation,
                rows,
                height,
            },
        );
        self.measured_rev = self.measured_rev.wrapping_add(1);
        (height, true)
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
}

#[derive(Default)]
pub(crate) struct GridLayoutCache {
    key: Option<GridLayoutKey>,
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
    /// The height of each result's card when cards are as tall as their
    /// content, `card_w` wide, `same` tall when they are all the same.
    fn fitted_heights(&mut self, ui: &Ui, card_w: f32, same: f32) -> Vec<f32> {
        self.grid.heights.start(CardLayout {
            width: card_w,
            compact: self.cfg.density == Density::Compact,
            rtl: i18n::rtl(),
            pixels_per_point: ui.pixels_per_point(),
        });
        let deadline = Instant::now() + MEASURE_TIME;
        let mut behind = false;
        let heights = self
            .results
            .iter()
            .map(|hit| match self.library.get(hit.id) {
                Some(it) => {
                    let by_meaning = hit.by_meaning;
                    let measure = || fitted_height(ui, it, by_meaning, card_w, same);
                    let (height, current) = self
                        .grid
                        .heights
                        .height(it, by_meaning, deadline, same, measure);
                    behind |= !current;
                    height
                }
                None => same,
            })
            .collect();
        self.grid.heights.forget_gone(&self.library);
        // The cards not measured in time are measured in the next frames.
        if behind {
            ui.ctx().request_repaint();
        }
        heights
    }

    /// Cards in as many columns as fit, like a pinboard.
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
        let card_h = if compact { 150.0 } else { 210.0 };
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
        let heights_vec: Option<Vec<f32>> = if fit {
            Some(self.fitted_heights(ui, card_w, card_h))
        } else {
            None
        };
        let (heights_gen, heights_rev) = self.grid.heights.meta();
        let layout_key = GridLayoutKey {
            results_gen: self.results_gen,
            width_q: (width * 2.0).round() as u32,
            card_h_q: (card_h * 2.0).round() as u32,
            fit,
            day_headers,
            pinned_first,
            split,
            has_link: link.is_some(),
            heights_gen,
            heights_rev,
        };
        if self.grid.layout_cache.key.as_ref() != Some(&layout_key) {
            let heights_owned;
            let heights: &[f32] = match &heights_vec {
                Some(h) => h.as_slice(),
                None => {
                    heights_owned = vec![card_h; self.results.len()];
                    heights_owned.as_slice()
                }
            };
            let bottom =
                |places: &[Rect]| places.iter().map(|p| p.bottom() + gap).fold(0.0, f32::max);
            let mut headers: Vec<(Group, usize, f32)> = Vec::new();
            let (places, strong_h, link_h, total) = if day_headers {
                let runs = group_runs(self.results.iter().map(|h| {
                    self.library
                        .get(h.id)
                        .map_or(Group::Older, |it| Group::of(it, pinned_first))
                }));
                let mut places = Vec::with_capacity(self.results.len());
                let mut y = 0.0;
                for (group, range) in runs {
                    headers.push((group, range.len(), y));
                    y += GRID_HEADER_H;
                    let group_places = stack(&heights[range], cols, card_w, gap);
                    places.extend(
                        group_places
                            .into_iter()
                            .map(|p| p.translate(Vec2::new(0.0, y))),
                    );
                    y = bottom(&places);
                }
                let total = y;
                (places, total, 0.0, total)
            } else {
                let mut places = stack(&heights[..split], cols, card_w, gap);
                let strong_h = bottom(&places);
                let link_h = if link.is_some() { WEAKER_LINE } else { 0.0 };
                let below = Vec2::new(0.0, strong_h + link_h);
                places.extend(
                    stack(&heights[split..], cols, card_w, gap)
                        .into_iter()
                        .map(|p| p.translate(below)),
                );
                let total = bottom(&places).max(strong_h + link_h);
                (places, strong_h, link_h, total)
            };
            self.grid.layout_cache = GridLayoutCache {
                key: Some(layout_key),
                headers,
                places,
                strong_h,
                link_h,
                total,
            };
        }
        let placing = self.placing_anchor();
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
        let card_places = || {
            self.results
                .iter()
                .zip(places)
                .map(|(hit, place)| (hit.id, place.top(), place.bottom()))
        };
        if placing {
            let anchor = self.view_anchor;
            let view = ui.available_height();
            if let Some(offset) = anchored_offset(anchor, card_places(), view, total) {
                sa = sa.vertical_scroll_offset(offset);
            }
        }
        let (off, view_h) = self.list_view;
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
        // The hover buttons' tips name their keys.
        let keys = self.cfg.keys.clone();
        let quick_way = quick_copy_way(&keys, self.win.previous.load(Ordering::SeqCst));
        // While an item's menu is open, the cards under it stay calm.
        let menu_open = self.item_menu.as_ref().is_some_and(|m| !m.in_popup);
        let frame = ui.ctx().cumulative_pass_nr();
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
        let (code_colors, color_code) = (&mut self.code_colors, self.cfg.code_colors);
        let out = sa.show_viewport(ui, |ui, viewport| {
            ui.set_height(total);
            let origin = ui.max_rect().min;
            for &(group, count, header_y) in headers {
                if header_y + GRID_HEADER_H >= viewport.min.y && header_y <= viewport.max.y {
                    let hrect = Rect::from_min_size(
                        Pos2::new(origin.x, origin.y + header_y),
                        Vec2::new(width, GRID_HEADER_H),
                    );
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
                let thumb = thumb_for(it, thumbs, loader, (&mut *seen, frame));
                let resp = ui.interact(rect, egui::Id::unique(("card", it.id)), Sense::CLICK);
                let chosen = Some(it.id) == selected;
                // Selected alone or together with others.
                let lit = chosen || marked.contains(&it.id);
                let program = it.program.as_deref().and_then(|p| programs.get(p));
                set_item_widget_info(&resp, it, program, hit.by_meaning, lit);
                let hot = !menu_open && ui.rect_contains_pointer(rect);
                let relevance = relevance_level(hit);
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
                );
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
    fn cards_stack_in_the_shortest_column() {
        let places = stack(&[100.0, 50.0, 80.0, 30.0], 2, 200.0, 10.0);
        let at = |i: usize| (places[i].left(), places[i].top());
        assert_eq!(at(0), (0.0, 0.0));
        assert_eq!(at(1), (210.0, 0.0));
        // The second column ends at 60, the first at 110.
        assert_eq!(at(2), (210.0, 60.0));
        assert_eq!(at(3), (0.0, 110.0));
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
                for (it, width, same) in samples.iter().chain(&tagged).flat_map(|it| {
                    [240.0, 300.0, 370.0, 494.0]
                        .into_iter()
                        .flat_map(move |width| [150.0, 210.0].map(|same| (it, width, same)))
                }) {
                    let case = format!("{:?} at {width} by {same}, scale {scale}", it.text);
                    let tagged = !it.tags.is_empty();
                    let height = fitted_height(ui, it, false, width, same);
                    assert!(height <= same * 1.6, "{case}: {height}");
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
                    let tallest = Rect::from_min_size(Pos2::ZERO, Vec2::new(width, same * 1.6));
                    let (capped, _) = card_text(
                        ui,
                        it,
                        &[],
                        inner_of(card_body(tallest, usize::from(tagged))),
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
        let later = Instant::now() + Duration::from_secs(600);
        heights.start(layout(300.0));
        assert_eq!(
            heights.height(&it, false, later, 210.0, || 84.0),
            (84.0, true)
        );
        // The next frame with nothing new measures nothing.
        heights.start(layout(300.0));
        let not_again = || -> f32 { panic!("measured again") };
        assert_eq!(
            heights.height(&it, false, later, 210.0, not_again),
            (84.0, true)
        );
        // Another width measures again; out of time, the height of the
        // earlier width stands in.
        heights.start(layout(280.0));
        let no_time = Instant::now();
        assert_eq!(
            heights.height(&it, false, no_time, 210.0, not_again),
            (84.0, false)
        );
        assert_eq!(
            heights.height(&it, false, later, 210.0, || 106.0),
            (106.0, true)
        );
        // Tags add their row: measured again, and until then the card is as
        // tall as cards of one height.
        it.tags = vec!["work".into()];
        assert_eq!(
            heights.height(&it, false, no_time, 210.0, not_again),
            (210.0, false)
        );
        assert_eq!(
            heights.height(&it, false, later, 210.0, || 134.0),
            (134.0, true)
        );
        // So does the meaning chip, in a search that finds the item by meaning.
        assert_eq!(
            heights.height(&it, true, no_time, 210.0, not_again),
            (210.0, false)
        );
        assert_eq!(
            heights.height(&it, true, later, 210.0, || 162.0),
            (162.0, true)
        );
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
    fn image_card_draws_ocr_match_strip_during_search() {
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
        assert!(
            has_ocr_text,
            "expected OCR match snippet strip on image card"
        );
    }
}
