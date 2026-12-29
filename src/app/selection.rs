//! The selected item and the items marked with it: moving the selection
//! with the keys, and the actions on several items at once.

use super::*;

/// What Copy together puts on the clipboard: the texts, links and file
/// paths of `items`, one after another; with how many there are and how
/// many pictures are left out.
fn texts_together<'a>(items: impl Iterator<Item = &'a Item>) -> (usize, String, usize) {
    let (pictures, texts): (Vec<_>, Vec<_>) = items.partition(|it| it.kind == Kind::Image);
    let texts: Vec<&str> = texts.iter().map(|it| it.text.trim_end()).collect();
    (texts.len(), texts.join("\n"), pictures.len())
}

/// Items selected together, each with its turn: when it was selected.
#[derive(Clone, Debug, Default)]
pub(super) struct Marks(HashMap<u64, usize>);

impl FromIterator<u64> for Marks {
    fn from_iter<T: IntoIterator<Item = u64>>(ids: T) -> Self {
        let turns = ids.into_iter().enumerate();
        Self(turns.map(|(turn, id)| (id, turn)).collect())
    }
}

impl Marks {
    pub(super) fn contains(&self, id: &u64) -> bool {
        self.0.contains_key(id)
    }

    pub(super) fn len(&self) -> usize {
        self.0.len()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn clear(&mut self) {
        self.0.clear();
    }

    /// Selects one more item, after the others, or lets go of it.
    fn toggle(&mut self, id: u64) {
        if self.0.remove(&id).is_none() {
            let last = self.0.values().max();
            let turn = last.map_or(0, |last| last + 1);
            self.0.insert(id, turn);
        }
    }

    fn turn(&self, id: u64) -> Option<usize> {
        self.0.get(&id).copied()
    }
}

impl App {
    /// The items selected together, in list order; empty while only one
    /// item is selected.
    pub(crate) fn group(&self) -> Vec<u64> {
        if self.list.marked.len() < 2 {
            return Vec::new();
        }
        let shown = self.results.iter().map(|h| h.id);
        let group: Vec<u64> = shown.filter(|id| self.list.marked.contains(id)).collect();
        if group.len() < 2 {
            return Vec::new();
        }
        group
    }

    /// The items of `group` in the order they were selected in, as they are
    /// pasted one after another.
    pub(crate) fn group_as_selected(&self) -> Vec<u64> {
        let mut group = self.group();
        group.sort_by_key(|id| self.list.marked.turn(*id));
        group
    }

    /// The place of each item of `group` in that order, from 1; none while
    /// only one item is selected.
    pub(crate) fn paste_places(&self) -> HashMap<u64, usize> {
        let group = self.group_as_selected().into_iter();
        group.zip(1..).collect()
    }

    /// Back to one item selected.
    pub(super) fn clear_marks(&mut self) {
        self.list.marked.clear();
        self.group_tag = None;
    }

    pub(super) fn toggle_mark(&mut self, id: u64) {
        if self.list.marked.is_empty() {
            self.list.marked = self.list.selected.into_iter().collect();
        }
        self.list.marked.toggle(id);
        self.list.selected = Some(id);
        self.list.anchor = Some(id);
    }

    /// Selects every item from where the range starts to `id`, in that order.
    pub(super) fn mark_range(&mut self, id: u64) {
        let from = self.list.anchor.or(self.list.selected).unwrap_or(id);
        let place = |x: u64| self.results.iter().position(|h| h.id == x);
        if let (Some(a), Some(b)) = (place(from), place(id)) {
            let range = self.results[a.min(b)..=a.max(b)].iter().map(|h| h.id);
            self.list.marked = if a <= b {
                range.collect()
            } else {
                range.rev().collect()
            };
        }
        self.list.anchor = Some(from);
        self.list.selected = Some(id);
    }

    /// Ctrl+A: every item shown.
    pub(super) fn mark_all(&mut self) {
        self.list.marked = self.results.iter().map(|h| h.id).collect();
        if self.list.selected.is_none() {
            self.list.selected = self.results.first().map(|h| h.id);
        }
    }

    /// Pins every item of `ids`, or unpins them all when all are pinned.
    pub(super) fn pin_group(&mut self, ids: &[u64]) {
        let pinned = |app: &Self, id: u64| app.library.get(id).is_some_and(|it| it.pinned);
        let pin = ids.iter().any(|&id| !pinned(self, id));
        for &id in ids {
            if pinned(self, id) != pin {
                self.toggle_pin(id);
            }
        }
        if pin {
            let text = t!("toast-pinned-group", count = ids.len());
            self.toast_icon(icons::Icon::PinFilled, text);
        } else {
            let text = t!("toast-unpinned-group", count = ids.len());
            self.toast_icon(icons::Icon::Pin, text);
        }
    }

    pub(super) fn take_items(&mut self, ids: &[u64]) -> Vec<Removed> {
        self.glide();
        let place: HashMap<u64, usize> = self
            .library
            .items()
            .iter()
            .enumerate()
            .map(|(i, it)| (it.id, i))
            .collect();
        let mut ids: Vec<u64> = ids
            .iter()
            .copied()
            .filter(|id| place.contains_key(id))
            .collect();
        ids.sort_by_key(|id| std::cmp::Reverse(place[id]));
        let mut removed = Vec::with_capacity(ids.len());
        for id in ids {
            if let Some(r) = self.library.take(id) {
                self.media.forget_small(id);
                removed.push(r);
            }
        }
        removed
    }

    pub(super) fn delete_group(&mut self, ids: &[u64]) {
        let row = self.results.iter().position(|h| ids.contains(&h.id));
        let removed = self.take_items(ids);
        // All gone already, as after the Undo of files added.
        if removed.is_empty() {
            return;
        }
        self.drop_stale_tag_filter();
        self.drop_stale_program_filter();
        self.drop_removed(ids);
        self.clear_marks();
        // Keep the selection on the row that takes the first one's place.
        if let Some(i) = row {
            let last = self.results.len().saturating_sub(1);
            self.list.selected = self.results.get(i.min(last)).map(|h| h.id);
        }
        let count = removed.len();
        self.keep_for_undo(t!("toast-deleted-group", count = count), removed);
        self.dirty = true;
    }

    /// Puts the texts, links and file paths of `ids` on the clipboard
    /// together, one after another in list order, and maybe pastes them.
    /// Pictures are left out.
    pub(super) fn copy_together(&mut self, ids: &[u64], paste: Paste) {
        // Each cleaned as the user asked.
        let items: Vec<Item> = ids
            .iter()
            .filter_map(|&id| self.library.get(id))
            .map(|it| {
                let mut it = it.clone();
                if let Some(text) = copied_text(&self.cfg, &it) {
                    it.text = text.into();
                }
                it
            })
            .collect();
        let (count, text, pictures) = texts_together(items.iter());
        if count == 0 {
            self.toast(t!("toast-pictures-not-together"));
            return;
        }
        let flags = self.flags.clone();
        self.background.run(move || Done::CopiedTogether {
            count,
            pictures,
            paste,
            result: write_clipboard(&flags, || clipboard::copy_text(&text)),
        });
    }

    /// Adds the tags typed in the bar to every item selected together.
    pub(crate) fn tag_group(&mut self, tags: &str) {
        let group = self.group();
        for &id in &group {
            self.run(Command::AddTags(id, tags.to_string()));
        }
        let tag = tags.trim().trim_start_matches('#');
        let text = t!("toast-tag-added-group", tag = tag, count = group.len());
        let color = view::tag_color(tag);
        self.toast_icon(icons::Icon::Tag, text).icon_color = Some(color);
        self.group_tag = None;
    }

    pub(super) fn move_selection(&mut self, delta: i32) {
        if self.results.is_empty() {
            return;
        }
        let cur = self
            .list
            .selected
            .and_then(|id| self.results.iter().position(|h| h.id == id));
        // Going on from the last result shows the weaker matches below it.
        if delta > 0 && cur == Some(self.results.len() - 1) && !self.weaker.is_empty() {
            self.show_weaker();
        }
        let next = match cur {
            Some(c) => (c as i32 + delta).clamp(0, self.results.len() as i32 - 1) as usize,
            None => 0,
        };
        self.list.selected = Some(self.results[next].id);
        self.scroll_to_selected = true;
    }

    /// With cards placed on their own (`Grid::places`), selects the card
    /// below the selected one, or above it.
    pub(super) fn step_in_column(&mut self, down: bool) {
        let Some(at) = self.selected_place() else {
            return self.move_selection(0);
        };
        let next = card_in_next_row(&self.grid.places, at, down);
        // Going on from the end shows the weaker matches below.
        if next.is_none() && down && !self.weaker.is_empty() {
            self.show_weaker();
        }
        if let Some(id) = next {
            self.list.selected = Some(id);
            self.scroll_to_selected = true;
        }
    }

    /// With cards placed on their own, selects the card in the column
    /// `columns` away whose middle is nearest the selected one's.
    pub(super) fn step_across(&mut self, columns: i32) {
        let Some(at) = self.selected_place() else {
            return self.move_selection(0);
        };
        let target = at.left() + columns as f32 * (at.width() + view::GRID_GAP);
        let next = self
            .grid
            .places
            .iter()
            .filter(|(_, p)| (p.left() - target).abs() < 1.0)
            .min_by(|(_, a), (_, b)| {
                let (a, b) = (a.center().y - at.center().y, b.center().y - at.center().y);
                a.abs().total_cmp(&b.abs())
            })
            .map(|(id, _)| *id);
        if let Some(id) = next {
            self.list.selected = Some(id);
            self.scroll_to_selected = true;
        }
    }

    /// Where the selected card was drawn, with cards placed on their own.
    fn selected_place(&self) -> Option<egui::Rect> {
        let id = self.list.selected?;
        self.grid
            .places
            .iter()
            .find(|(i, _)| *i == id)
            .map(|(_, p)| *p)
    }
}

/// The card in the row below the one `at`, or above it unless `down`: the
/// one in its column, or the nearest when that row is shorter, so no row is
/// passed over.
fn card_in_next_row(places: &[(u64, egui::Rect)], at: egui::Rect, down: bool) -> Option<u64> {
    let rows_away = |p: &egui::Rect| {
        if down {
            p.top() - at.top()
        } else {
            at.top() - p.top()
        }
    };
    let columns_away = |p: &egui::Rect| (p.left() - at.left()).abs();
    places
        .iter()
        .filter(|(_, p)| rows_away(p) > 0.0)
        .min_by(|(_, a), (_, b)| {
            rows_away(a)
                .total_cmp(&rows_away(b))
                .then(columns_away(a).total_cmp(&columns_away(b)))
        })
        .map(|(id, _)| *id)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Up and down go to the next row: to the card in the same column, or
    /// to the last one of a shorter row.
    #[test]
    fn up_and_down_pass_over_no_row() {
        let card = |id: u64, column: f32, top: f32| {
            let corner = egui::Pos2::new(column * 250.0, top);
            let size = egui::Vec2::new(240.0, 90.0);
            (id, egui::Rect::from_min_size(corner, size))
        };
        let places = [
            card(1, 0.0, 0.0),
            card(2, 1.0, 0.0),
            card(3, 0.0, 130.0),
            card(4, 1.0, 130.0),
            card(5, 2.0, 130.0),
            card(6, 0.0, 230.0),
        ];
        let step = |from: usize, down: bool| card_in_next_row(&places, places[from].1, down);
        assert_eq!(step(1, true), Some(4));
        assert_eq!(step(4, false), Some(2), "the row above has two cards");
        assert_eq!(step(4, true), Some(6), "the last row has one");
        assert_eq!(step(5, true), None);
        assert_eq!(step(0, false), None);
    }

    #[test]
    fn marks_keep_the_order_they_were_made_in() {
        let mut marks: Marks = [5, 3].into_iter().collect();
        marks.toggle(9);
        marks.toggle(3);
        marks.toggle(1);
        marks.toggle(3);
        let mut ids = vec![1, 3, 5, 9];
        ids.sort_by_key(|id| marks.turn(*id));
        assert_eq!(ids, [5, 9, 1, 3]);
        assert_eq!(marks.len(), 4);
        assert!(!marks.contains(&2));
    }

    #[test]
    fn copy_together_joins_texts_in_order_and_leaves_pictures_out() {
        let item =
            |id: u64, kind: Kind, text: &str| Item::new(id, kind, Origin::Clipboard, text.into());
        let items = [
            item(1, Kind::Text, "first line\n"),
            item(2, Kind::Image, ""),
            item(3, Kind::Link, "https://example.com"),
            item(4, Kind::Files, "C:\\a.txt\nC:\\b.txt"),
        ];
        let joined = "first line\nhttps://example.com\nC:\\a.txt\nC:\\b.txt";
        assert_eq!(texts_together(items.iter()), (3, joined.to_string(), 1));
        assert_eq!(texts_together(items[1..2].iter()), (0, String::new(), 1));
    }
}
