//! The search the window shows: asking for it when the text, the filters or
//! the history change, showing only the newest answer, and folding the weaker
//! matches (D74).

use super::selection::Marks;
use super::*;

pub(super) const QUERY_DEBOUNCE: Duration = Duration::from_millis(180);

/// While indexing, re-rank at most this often instead of after every vector.
pub(super) const RESEARCH_EVERY: Duration = Duration::from_millis(400);

/// Whether the link between the strong and the weaker matches is open, so
/// the weaker ones show below it. It starts closed for every search text,
/// however few the strong matches are. A click opens or closes it, and
/// that choice holds while the search text stays the same.
#[derive(Default)]
pub(super) struct WeakerLink {
    /// The search text it is open for; `None` while it is closed.
    open_for: Option<String>,
}

impl WeakerLink {
    /// New results `hits` for `query`: the ones to show, and the weaker
    /// ones that wait under the closed link. Another search text closes
    /// it, also when the one it was opened for comes back later.
    fn fold(&mut self, query: &str, hits: Vec<Hit>) -> (Vec<Hit>, Vec<Hit>) {
        if self.is_open(query) {
            return (hits, Vec::new());
        }
        self.open_for = None;
        hits.into_iter().partition(|h| !h.weak)
    }

    fn is_open(&self, query: &str) -> bool {
        self.open_for.as_deref() == Some(query)
    }

    /// The user opens the link for `query`, or closes it.
    fn choose(&mut self, query: &str, open: bool) {
        self.open_for = open.then(|| query.to_string());
    }
}

/// What a list shows and what is selected in it: the search, the filters
/// and the selection (`App::list`). The popup starts with a fresh one each
/// time it opens, while the full window's own waits aside
/// (`App::main_list`).
pub(super) struct ListState {
    /// The search text, as typed.
    pub(super) query: String,
    cached_raw: String,
    cached_parsed: search::ParsedQuery,
    cached_words: Vec<String>,
    /// The vector the search model gave for a search text, with that text.
    pub(super) query_vec: Option<(String, Arc<Embedding>)>,
    pub(super) filter: Filter,
    /// Only items carrying this tag are listed.
    pub(super) tag_filter: Option<String>,
    /// Only items copied from these programs are listed, by
    /// `search::program_key`; all when empty.
    pub(super) program_filter: Vec<String>,
    /// For which search text the weaker matches are open below their link.
    weaker_link: WeakerLink,
    pub(super) selected: Option<u64>,
    /// The item the app selected by itself for the results: until another
    /// is picked, a better ranking that comes later moves the selection to
    /// the best match.
    pub(super) auto_selected: Option<u64>,
    /// Items selected together with the selected one, in the full window:
    /// Ctrl+click, Shift+click, Shift+arrows or Ctrl+A. Fewer than two
    /// shown means one item is selected (see `App::group`).
    pub(super) marked: Marks,
    /// Where a Shift range starts.
    pub(super) anchor: Option<u64>,
    /// The words the results on show were searched for.
    shown_words: String,
}

impl ListState {
    /// The newest copies: no search, no filter, nothing selected yet.
    pub(super) fn fresh() -> Self {
        Self {
            query: String::new(),
            cached_raw: String::new(),
            cached_parsed: search::ParsedQuery::default(),
            cached_words: Vec::new(),
            query_vec: None,
            filter: Filter::All,
            tag_filter: None,
            program_filter: Vec::new(),
            weaker_link: WeakerLink::default(),
            selected: None,
            auto_selected: None,
            marked: Marks::default(),
            anchor: None,
            shown_words: String::new(),
        }
    }

    /// Re-parses inline filters and normalized words only when `query` changed.
    pub(super) fn sync_query(&mut self) {
        if self.cached_raw != self.query {
            self.cached_raw.clone_from(&self.query);
            self.cached_parsed = search::parse_query(&self.query);
            self.cached_words = search::normalize(&self.cached_parsed.text)
                .split_whitespace()
                .map(str::to_string)
                .collect();
        }
    }

    pub(super) fn parsed_query(&mut self) -> &search::ParsedQuery {
        self.sync_query();
        &self.cached_parsed
    }

    pub(super) fn search_terms(&mut self) -> &[String] {
        self.sync_query();
        &self.cached_words
    }

    /// The vector for the search text, once the one that came is for the
    /// text as it is now.
    fn vector(&mut self) -> Option<Arc<Embedding>> {
        self.sync_query();
        let (text, vector) = self.query_vec.as_ref()?;
        (text.trim() == self.cached_parsed.text.trim()).then(|| vector.clone())
    }

    /// Results for the search text as it is now show. Says whether that
    /// ends a search whose selection is still the app's own.
    fn ends_own_search(&mut self) -> bool {
        let words = self.parsed_query().text.clone();
        let before = std::mem::replace(&mut self.shown_words, words);
        let is_end = !before.is_empty() && self.shown_words.is_empty();
        is_end && self.selected == self.auto_selected
    }

    /// New `results` show: the selection stays on an item still listed.
    /// When it left the list, or while a search's selection is still the
    /// app's own, `best` gets it, also when a ranking by meaning comes after
    /// the one by words. Says whether the selection moved.
    fn follow_results(&mut self, results: &[Hit], best: Option<u64>) -> bool {
        let still_there = self
            .selected
            .is_some_and(|id| results.iter().any(|h| h.id == id));
        let searching = !self.query.trim().is_empty();
        let untouched = searching && self.selected.is_some() && self.selected == self.auto_selected;
        if still_there && !untouched {
            return false;
        }
        let moved = best != self.selected;
        self.selected = best;
        self.auto_selected = best;
        moved
    }
}

/// The first of `results` below the pinned items at their top, or the first
/// of all when every one is pinned.
fn first_below_pinned(results: &[Hit], is_pinned: impl Fn(u64) -> bool) -> Option<u64> {
    let ids = || results.iter().map(|hit| hit.id);
    ids().find(|&id| !is_pinned(id)).or_else(|| ids().next())
}

impl App {
    pub(super) fn refresh_results(&mut self) {
        self.list.sync_query();
        // Ask the model for a query vector once typing pauses.
        if let Some(t) = self.query_changed {
            if t.elapsed() >= QUERY_DEBOUNCE {
                self.query_changed = None;
                let text = self.list.cached_parsed.text.clone();
                if self.ready_key().is_some()
                    && self.cfg.search_mode != SearchMode::Keyword
                    && !text.is_empty()
                {
                    self.query_seq += 1;
                    self.worker.query(self.query_seq, text);
                }
            }
        }
        if self.research_pending && self.last_search.elapsed() >= RESEARCH_EVERY {
            self.research_pending = false;
            self.dirty = true;
        }
        if self.dirty {
            self.dirty = false;
            self.last_search = Instant::now();
            let has_text = !self.list.cached_parsed.text.is_empty();
            let query = search::Query {
                text: self.list.query.clone(),
                vector: self.list.vector(),
                mode: self.cfg.search_mode,
                filter: self.list.filter,
                tag: self.list.tag_filter.clone(),
                programs: self.list.program_filter.clone(),
                min_similarity: self.cfg.min_similarity,
                image_vectors: matches!(self.backend, BackendState::Ready { images: true, .. }),
                sort: self.sort(),
                // While searching, the best matches lead even when pinned items
                // don't match as well.
                pinned_first: self.cfg.pinned_first && !has_text,
            };
            self.search_seq += 1;
            self.searching = true;
            self.searcher
                .search(self.search_seq, self.library.snapshot(), query);
        }
        // Looked for after sending, so results from before a change never show.
        if let Some(hits) = self.searcher.results_for(self.search_seq) {
            self.show_results(hits);
        }
    }

    /// Before a key acts on the selected item, the list must match what was
    /// just typed: waits for the search still running, if any.
    pub(super) fn finish_search(&mut self) {
        self.refresh_results();
        if self.searching {
            let waited = self
                .searcher
                .wait_for(self.search_seq, Duration::from_secs(3));
            match waited {
                Some(hits) => self.show_results(hits),
                // Act on the list as shown. Without this, a search that crashed
                // would make every key wait again.
                None => self.searching = false,
            }
        }
    }

    fn show_results(&mut self, (hits, counts): search::Found) {
        self.searching = false;
        self.filter_counts = Some(counts);
        // Weaker matches wait under their link, unless it was opened for
        // this search text.
        (self.results, self.weaker) = self.list.weaker_link.fold(self.list.query.trim(), hits);
        self.results_gen = self.results_gen.wrapping_add(1);
        // The popup is for pasting what was just copied, so it starts on the
        // newest copy, and goes back there when a search is cleared; the full
        // window starts at its top, and keeps its place.
        let ends_own_search = self.list.ends_own_search();
        let is_popup_browsing = self.main_list.is_some() && self.list.shown_words.is_empty();
        if is_popup_browsing && ends_own_search {
            self.list.selected = None;
        }
        let best = if is_popup_browsing && self.cfg.pinned_first {
            first_below_pinned(&self.results, |id| {
                self.library.get(id).is_some_and(|it| it.pinned)
            })
        } else {
            self.results.first().map(|hit| hit.id)
        };
        // The item whose text, name or tags are being typed is the user's
        // choice: a better match found meanwhile doesn't take its place.
        let is_typing_about_it =
            self.editing_clip.is_some() || self.name_input.is_some() || self.tag_input.is_some();
        if is_typing_about_it {
            self.list.auto_selected = None;
        }
        if self.list.follow_results(&self.results, best) {
            self.scroll_to_selected = true;
        }
    }

    /// Whether the weaker matches of this search wait folded under their
    /// link.
    pub(super) fn weaker_folded(&self) -> bool {
        !self.list.weaker_link.is_open(self.list.query.trim())
    }

    /// Takes removed items out of the list at once, before the next search
    /// confirms it, and drops their thumbnails.
    pub(super) fn drop_removed(&mut self, ids: &[u64]) {
        if ids.is_empty() {
            return;
        }
        let gone: HashSet<u64> = ids.iter().copied().collect();
        self.code_colors.forget(ids);
        self.results.retain(|h| !gone.contains(&h.id));
        self.weaker.retain(|h| !gone.contains(&h.id));
        // With every strong match gone, the weaker ones are all there is.
        if self.results.is_empty() {
            self.results.append(&mut self.weaker);
        }
        for id in ids {
            self.media.thumbs.remove(id);
            self.media.thumb_seen.remove(id);
            self.media.card_pictures.remove(id);
            self.media.card_seen.remove(id);
        }
        self.results_gen = self.results_gen.wrapping_add(1);
        self.dirty = true;
    }

    /// The order in effect: searching and browsing each remember their own.
    /// The popup has no Sort by: it lists the newest copies first, and a
    /// search's best matches first.
    pub(super) fn sort(&self) -> SortOrder {
        let searching = !if self.list.cached_raw == self.list.query {
            self.list.cached_parsed.text.is_empty()
        } else {
            search::parse_query(&self.list.query).text.is_empty()
        };
        if self.main_list.is_some() {
            return if searching {
                SortOrder::BestMatch
            } else {
                SortOrder::Recent
            };
        }
        if !searching {
            match self.cfg.sort {
                SortOrder::BestMatch => SortOrder::Recent,
                s => s,
            }
        } else {
            self.cfg.search_sort
        }
    }

    pub(super) fn set_sort(&mut self, s: SortOrder) {
        if self.list.parsed_query().text.is_empty() {
            self.cfg.sort = s;
        } else {
            self.cfg.search_sort = s;
        }
        self.save_config();
        self.dirty = true;
    }

    pub(super) fn drop_stale_tag_filter(&mut self) {
        if let Some(t) = &self.list.tag_filter {
            if !self.library.any_has_tag(t) {
                self.list.tag_filter = None;
            }
        }
    }

    /// Puts `state` in place of the list's search, filters and selection,
    /// and gives back the ones it replaced.
    pub(super) fn swap_list_state(&mut self, state: ListState) -> ListState {
        let replaced = std::mem::replace(&mut self.list, state);
        self.group_tag = None;
        // A query vector still on its way belongs to the search replaced.
        self.query_seq += 1;
        // A search put back without its vector asks for it at once.
        let needs_vector = !self.list.query.trim().is_empty() && self.list.vector().is_none();
        self.query_changed = needs_vector.then(|| Instant::now() - QUERY_DEBOUNCE);
        self.dirty = true;
        replaced
    }

    /// Leaves out of the program filter the programs no item came from any
    /// more, after a delete: their entries left the menu, so they couldn't
    /// be taken out there.
    pub(super) fn drop_stale_program_filter(&mut self) {
        let before = self.list.program_filter.len();
        let items = self.library.items();
        self.list
            .program_filter
            .retain(|key| items.iter().any(|it| search::program_key(it) == *key));
        if self.list.program_filter.len() != before {
            self.dirty = true;
        }
    }

    /// Opens the weaker matches below their link, while the search text
    /// stays the same.
    pub(super) fn show_weaker(&mut self) {
        self.list.weaker_link.choose(self.list.query.trim(), true);
        self.results.append(&mut self.weaker);
        self.results_gen = self.results_gen.wrapping_add(1);
    }

    /// Folds the weaker matches back under their link, while the search
    /// text stays the same. A weaker match that was selected gives the
    /// selection to the last strong one, beside the link.
    pub(super) fn hide_weaker(&mut self) {
        self.list.weaker_link.choose(self.list.query.trim(), false);
        let (strong, weak): (Vec<Hit>, Vec<Hit>) = std::mem::take(&mut self.results)
            .into_iter()
            .partition(|h| !h.weak);
        (self.results, self.weaker) = (strong, weak);
        self.results_gen = self.results_gen.wrapping_add(1);
        let hidden = self
            .list
            .selected
            .is_some_and(|id| self.weaker.iter().any(|h| h.id == id));
        if hidden {
            self.list.selected = self.results.last().map(|h| h.id);
            self.scroll_to_selected = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Results with `strong` strong matches, then `weak` weaker ones.
    fn hits(strong: usize, weak: usize) -> Vec<Hit> {
        (0..strong + weak)
            .map(|i| Hit {
                id: i as u64,
                closeness: None,
                weak: i >= strong,
                by_meaning: false,
            })
            .collect()
    }

    /// How many results show and how many wait under the link.
    fn shown_and_folded((shown, folded): (Vec<Hit>, Vec<Hit>)) -> (usize, usize) {
        (shown.len(), folded.len())
    }

    /// Two strong matches and 14 weaker ones, fewer strong ones than a row
    /// of 4 cards holds, start closed: the two show, the 14 wait under the
    /// link.
    #[test]
    fn two_strong_and_14_weaker_matches_start_closed() {
        let mut link = WeakerLink::default();
        let (shown, folded) = link.fold("total", hits(2, 14));
        assert!(shown.iter().all(|h| !h.weak) && folded.iter().all(|h| h.weak));
        assert_eq!((shown.len(), folded.len()), (2, 14));
        assert!(!link.is_open("total"));
    }

    /// A list with `query` typed and item `selected` selected by the user.
    fn list(query: &str, selected: Option<u64>) -> ListState {
        ListState {
            query: query.into(),
            selected,
            ..ListState::fresh()
        }
    }

    /// The ids `ids` as results, the best first.
    fn results(ids: &[u64]) -> Vec<Hit> {
        ids.iter()
            .map(|&id| Hit {
                id,
                closeness: None,
                weak: false,
                by_meaning: false,
            })
            .collect()
    }

    /// New results with the ids `ids` show in the full window, where the
    /// first one is the best.
    fn follow(state: &mut ListState, ids: &[u64]) -> bool {
        state.follow_results(&results(ids), ids.first().copied())
    }

    /// The popup starts on the newest copy below the pinned items, so Enter
    /// pastes what was just copied; with every item pinned, on the first.
    #[test]
    fn the_popup_starts_below_the_pinned_items() {
        let history = results(&[1, 2, 9, 8]);
        assert_eq!(first_below_pinned(&history, |id| id < 5), Some(9));
        assert_eq!(first_below_pinned(&history, |_| false), Some(1));
        assert_eq!(first_below_pinned(&history, |_| true), Some(1));
        assert_eq!(first_below_pinned(&[], |_| false), None);
    }

    /// Clearing a search lets go of the app's own pick, not of the user's; a
    /// filter such as #work is no search for words.
    #[test]
    fn clearing_a_search_lets_go_of_the_app_s_own_pick() {
        let mut state = list("invoice #work", Some(3));
        state.auto_selected = Some(3);
        assert!(!state.ends_own_search(), "the search starts");
        state.query = "#work".into();
        assert!(state.ends_own_search());
        assert!(!state.ends_own_search(), "it ended before");

        state.query = "invoice".into();
        assert!(!state.ends_own_search());
        state.selected = Some(4);
        state.query.clear();
        assert!(!state.ends_own_search(), "the user picked it");
    }

    /// While browsing, a new copy at the top takes nothing from the item
    /// the user is on.
    #[test]
    fn a_new_copy_leaves_the_selection_where_it_is() {
        let mut browsing = list("", Some(7));
        assert!(!follow(&mut browsing, &[9, 8, 7]));
        assert_eq!(browsing.selected, Some(7));
    }

    /// The selected item left the list (deleted, filtered out): the first
    /// result is selected, and nothing when the list is empty.
    #[test]
    fn the_first_result_is_selected_when_the_selected_item_left() {
        let mut browsing = list("", Some(7));
        assert!(follow(&mut browsing, &[9, 8]));
        assert_eq!(browsing.selected, Some(9));
        assert!(follow(&mut browsing, &[]));
        assert_eq!(browsing.selected, None);
    }

    /// A search selects its best match. The ranking by meaning comes after
    /// the one by words and may put another item first: the selection goes
    /// there, until the user picks an item.
    #[test]
    fn a_search_s_selection_follows_the_best_match_until_the_user_picks() {
        let mut searching = list("invoice", None);
        assert!(follow(&mut searching, &[3, 4, 5]));
        assert_eq!(searching.selected, Some(3));
        assert!(follow(&mut searching, &[5, 3, 4]));
        assert_eq!(searching.selected, Some(5), "a better ranking came");
        assert!(!follow(&mut searching, &[5, 3, 4]));

        searching.selected = Some(4);
        assert!(!follow(&mut searching, &[3, 5, 4]));
        assert_eq!(searching.selected, Some(4), "the user's pick stays");
    }

    /// The vector that came counts only for the search text it was asked
    /// for: more typing since then searches by words until the new one comes.
    #[test]
    fn a_vector_counts_only_for_its_own_search_text() {
        let vector = Arc::new(Embedding::Dense(vec![1.0]));
        let mut searching = list("invoice", None);
        assert!(searching.vector().is_none());
        searching.query_vec = Some(("invoice".into(), vector));
        assert!(searching.vector().is_some());
        searching.query.push('s');
        assert!(searching.vector().is_none());
    }

    #[test]
    fn the_weaker_matches_link_keeps_the_choice_for_one_search_text() {
        let mut link = WeakerLink::default();
        // A click opens it; more results for the same text show their
        // weaker matches too.
        link.fold("cat", hits(2, 14));
        link.choose("cat", true);
        assert_eq!(shown_and_folded(link.fold("cat", hits(1, 14))), (15, 0));
        // A new search text starts closed, also when the old one comes
        // back.
        assert_eq!(shown_and_folded(link.fold("cats", hits(2, 14))), (2, 14));
        assert_eq!(shown_and_folded(link.fold("cat", hits(2, 14))), (2, 14));
        // A click closes an open link; more results for the same text
        // leave it closed.
        link.choose("cat", true);
        link.choose("cat", false);
        assert_eq!(shown_and_folded(link.fold("cat", hits(2, 14))), (2, 14));
        // The choice is for its own search text only.
        link.choose("dog", true);
        assert!(link.is_open("dog"));
        assert!(!link.is_open("dogs"));
    }
}
