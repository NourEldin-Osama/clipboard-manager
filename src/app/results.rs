//! The search the window shows: asking for it when the text, the filters or
//! the history change, showing only the newest answer, and folding the weaker
//! matches (D74).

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
    pub(super) open_for: Option<String>,
}

impl WeakerLink {
    /// New results `hits` for `query`: the ones to show, and the weaker
    /// ones that wait under the closed link. Another search text closes
    /// it, also when the one it was opened for comes back later.
    pub(super) fn fold(&mut self, query: &str, hits: Vec<Hit>) -> (Vec<Hit>, Vec<Hit>) {
        if self.is_open(query) {
            return (hits, Vec::new());
        }
        self.open_for = None;
        hits.into_iter().partition(|h| !h.weak)
    }

    pub(super) fn is_open(&self, query: &str) -> bool {
        self.open_for.as_deref() == Some(query)
    }

    /// The user opens the link for `query`, or closes it.
    pub(super) fn choose(&mut self, query: &str, open: bool) {
        self.open_for = open.then(|| query.to_string());
    }
}

/// What a list shows and what is selected in it: the search, the filters
/// and the selection. The popup starts with a fresh one each time it opens,
/// while the full window's own waits aside (`App::main_list`).
pub(super) struct ListState {
    pub(super) query: String,
    pub(super) query_vec: Option<(String, Arc<Embedding>)>,
    pub(super) filter: Filter,
    pub(super) tag_filter: Option<String>,
    pub(super) program_filter: Vec<String>,
    pub(super) weaker_link: WeakerLink,
    pub(super) selected: Option<u64>,
    pub(super) auto_selected: Option<u64>,
    pub(super) marked: HashSet<u64>,
    pub(super) anchor: Option<u64>,
}

impl ListState {
    /// The newest copies: no search, no filter, nothing selected yet.
    pub(super) fn fresh() -> Self {
        Self {
            query: String::new(),
            query_vec: None,
            filter: Filter::All,
            tag_filter: None,
            program_filter: Vec::new(),
            weaker_link: WeakerLink::default(),
            selected: None,
            auto_selected: None,
            marked: HashSet::new(),
            anchor: None,
        }
    }
}

impl App {
    pub(super) fn refresh_results(&mut self) {
        // Ask the model for a query vector once typing pauses.
        if let Some(t) = self.query_changed {
            if t.elapsed() >= QUERY_DEBOUNCE {
                self.query_changed = None;
                if self.ready_key().is_some()
                    && self.cfg.search_mode != SearchMode::Keyword
                    && !self.query.trim().is_empty()
                {
                    self.query_seq += 1;
                    self.worker
                        .query(self.query_seq, self.query.trim().to_string());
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
            let vector = self
                .query_vec
                .as_ref()
                .filter(|(q, _)| *q == self.query)
                .map(|(_, v)| v.clone());
            let query = search::Query {
                text: self.query.clone(),
                vector,
                mode: self.cfg.search_mode,
                filter: self.filter,
                tag: self.tag_filter.clone(),
                programs: self.program_filter.clone(),
                min_similarity: self.cfg.min_similarity,
                image_vectors: matches!(self.backend, BackendState::Ready { images: true, .. }),
                sort: self.sort(),
                // While searching, the best matches lead even when pinned items
                // don't match as well.
                pinned_first: self.cfg.pinned_first && self.query.trim().is_empty(),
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

    pub(super) fn show_results(&mut self, (hits, counts): search::Found) {
        self.searching = false;
        self.filter_counts = Some(counts);
        // Weaker matches wait under their link, unless it was opened for
        // this search text.
        (self.results, self.weaker) = self.weaker_link.fold(self.query.trim(), hits);
        let still_there = self
            .selected
            .is_some_and(|id| self.results.iter().any(|h| h.id == id));
        // Until another item is picked, the selection follows the best match,
        // also when a ranking by meaning comes after the one by words.
        let searching = !self.query.trim().is_empty();
        let untouched = searching && self.selected.is_some() && self.selected == self.auto_selected;
        if !still_there || untouched {
            let best = self.results.first().map(|h| h.id);
            if best != self.selected {
                self.scroll_to_selected = true;
            }
            self.selected = best;
            self.auto_selected = best;
        }
    }

    /// Whether the weaker matches of this search wait folded under their
    /// link.
    pub(super) fn weaker_folded(&self) -> bool {
        !self.weaker_link.is_open(self.query.trim())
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
            self.thumbs.remove(id);
            self.thumb_seen.remove(id);
        }
        self.dirty = true;
    }

    /// The order in effect: searching and browsing each remember their own.
    /// The popup has no Sort by: it lists the newest copies first, and a
    /// search's best matches first.
    pub(super) fn sort(&self) -> SortOrder {
        let searching = !self.query.trim().is_empty();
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
        if self.query.trim().is_empty() {
            self.cfg.sort = s;
        } else {
            self.cfg.search_sort = s;
        }
        self.save_config();
        self.dirty = true;
    }

    pub(super) fn drop_stale_tag_filter(&mut self) {
        if let Some(t) = &self.tag_filter {
            if !self.library.any_has_tag(t) {
                self.tag_filter = None;
            }
        }
    }

    /// Puts `state` in place of the list's search, filters and selection,
    /// and gives back the ones it replaced.
    pub(super) fn swap_list_state(&mut self, mut state: ListState) -> ListState {
        std::mem::swap(&mut self.query, &mut state.query);
        std::mem::swap(&mut self.query_vec, &mut state.query_vec);
        std::mem::swap(&mut self.filter, &mut state.filter);
        std::mem::swap(&mut self.tag_filter, &mut state.tag_filter);
        std::mem::swap(&mut self.program_filter, &mut state.program_filter);
        std::mem::swap(&mut self.weaker_link, &mut state.weaker_link);
        std::mem::swap(&mut self.selected, &mut state.selected);
        std::mem::swap(&mut self.auto_selected, &mut state.auto_selected);
        std::mem::swap(&mut self.marked, &mut state.marked);
        std::mem::swap(&mut self.anchor, &mut state.anchor);
        self.group_tag = None;
        // A query vector still on its way belongs to the search replaced.
        self.query_seq += 1;
        // A search put back without its vector asks for it at once.
        let has_vector = self
            .query_vec
            .as_ref()
            .is_some_and(|(query, _)| *query == self.query);
        let needs_vector = !self.query.trim().is_empty() && !has_vector;
        self.query_changed = needs_vector.then(|| Instant::now() - QUERY_DEBOUNCE);
        self.dirty = true;
        state
    }

    /// Leaves out of the program filter the programs no item came from any
    /// more, after a delete: their entries left the menu, so they couldn't
    /// be taken out there.
    pub(super) fn drop_stale_program_filter(&mut self) {
        let before = self.program_filter.len();
        let items = self.library.items();
        self.program_filter
            .retain(|key| items.iter().any(|it| search::program_key(it) == *key));
        if self.program_filter.len() != before {
            self.dirty = true;
        }
    }

    /// Opens the weaker matches below their link, while the search text
    /// stays the same.
    pub(super) fn show_weaker(&mut self) {
        self.weaker_link.choose(self.query.trim(), true);
        self.results.append(&mut self.weaker);
    }

    /// Folds the weaker matches back under their link, while the search
    /// text stays the same. A weaker match that was selected gives the
    /// selection to the last strong one, beside the link.
    pub(super) fn hide_weaker(&mut self) {
        self.weaker_link.choose(self.query.trim(), false);
        let (strong, weak): (Vec<Hit>, Vec<Hit>) = std::mem::take(&mut self.results)
            .into_iter()
            .partition(|h| !h.weak);
        (self.results, self.weaker) = (strong, weak);
        let hidden = self
            .selected
            .is_some_and(|id| self.weaker.iter().any(|h| h.id == id));
        if hidden {
            self.selected = self.results.last().map(|h| h.id);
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
