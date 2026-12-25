//! Keyword, semantic and hybrid ranking over the in-memory history, on a
//! thread of its own (`Searcher`).

use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::config::{SearchMode, SortOrder};
use crate::embed::Embedding;
use crate::i18n::t;
use crate::store::{Item, Kind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    All,
    Text,
    Links,
    Images,
    Files,
    Pinned,
}

impl Filter {
    pub const ALL: [Filter; 6] = [
        Filter::All,
        Filter::Text,
        Filter::Links,
        Filter::Images,
        Filter::Files,
        Filter::Pinned,
    ];

    /// Its name in the interface language.
    pub fn label(self) -> String {
        match self {
            Filter::All => t!("filter-all"),
            Filter::Text => t!("filter-text"),
            Filter::Links => t!("filter-links"),
            Filter::Images => t!("filter-images"),
            Filter::Files => t!("filter-files"),
            Filter::Pinned => t!("filter-pinned"),
        }
    }

    pub fn accepts(self, it: &Item) -> bool {
        match self {
            Filter::All => true,
            Filter::Text => it.kind == Kind::Text,
            Filter::Links => it.kind == Kind::Link,
            Filter::Images => it.kind == Kind::Image,
            Filter::Files => it.kind == Kind::Files,
            Filter::Pinned => it.pinned,
        }
    }
}

/// The name the program filter knows an item's program by: its file name in
/// lower case, as in `code.exe`, or an empty name when it has none (an
/// imported file, or a copy whose program wasn't found).
pub fn program_key(it: &Item) -> String {
    it.app.as_deref().unwrap_or_default().to_lowercase()
}

/// Whether `it` came from one of `programs` (by `program_key`). Every item
/// does when `programs` is empty.
pub fn from_programs(programs: &[String], it: &Item) -> bool {
    programs.is_empty() || {
        let key = program_key(it);
        programs.contains(&key)
    }
}

/// One search result. By id, not by position: the history can change while
/// the search runs.
#[derive(Clone, Debug)]
pub struct Hit {
    pub id: u64,
    /// How close its meaning is to the best match's: 0 at the typical item's
    /// score, 1 at the best. The relevance bars show it.
    pub closeness: Option<f32>,
    /// It doesn't contain all the words, and its meaning isn't close to the
    /// best match's. Sorted by best match, weaker matches come last and the
    /// list folds them into one line.
    pub weak: bool,
    /// Smart search found it by its meaning alone: it contains none of the
    /// words. Its card and row say so.
    pub by_meaning: bool,
}

/// A result while ranking: `idx` points into the items searched.
struct Ranked {
    idx: usize,
    keyword: f32,
    relevance: Option<f32>,
    closeness: Option<f32>,
    /// Contains all the words, or its meaning is close to the best match's.
    strong: bool,
}

/// Contiguous dense embeddings aligned with `Snapshot::items` for cache-friendly scanning.
pub struct DenseIndex {
    pub dims: usize,
    pub data: Vec<f32>,
    /// Row offset into `data` (in multiples of `dims`) per item slot; `u32::MAX` when absent.
    pub slots: Vec<u32>,
}

impl DenseIndex {
    #[inline]
    pub fn get(&self, item_idx: usize) -> Option<&[f32]> {
        let slot = *self.slots.get(item_idx)?;
        if slot == u32::MAX || self.dims == 0 {
            return None;
        }
        let start = (slot as usize) * self.dims;
        self.data.get(start..start + self.dims)
    }
}

/// What a search reads. Built once per library state by `Library::snapshot` and
/// shared via `Arc<Snapshot>` so keystrokes copy only a pointer.
pub struct Snapshot {
    pub items: Vec<Arc<Item>>,
    /// Each item's normalized searchable text (`normalize`), aligned with `items`.
    pub lower_by_idx: Vec<Arc<str>>,
    /// Dense embeddings sharing the common dimension, packed contiguously.
    pub dense: DenseIndex,
    /// Multi-vector or mismatched-dimension embeddings keyed by item index.
    pub other_embeddings: HashMap<usize, Arc<Embedding>>,
}

impl Snapshot {
    pub fn from_parts(
        items: Vec<Arc<Item>>,
        lower: &HashMap<u64, Arc<str>>,
        embeddings: &HashMap<u64, Arc<Embedding>>,
    ) -> Self {
        let lower_by_idx = items
            .iter()
            .map(|it| {
                lower
                    .get(&it.id)
                    .cloned()
                    .unwrap_or_else(|| normalize(&it.searchable_text()).into())
            })
            .collect();
        let dims = items
            .iter()
            .find_map(|it| match embeddings.get(&it.id)?.as_ref() {
                Embedding::Dense(v) if !v.is_empty() => Some(v.len()),
                _ => None,
            })
            .unwrap_or(0);
        let mut slots = vec![u32::MAX; items.len()];
        let mut data = Vec::new();
        let mut other_embeddings = HashMap::new();
        let mut next_slot = 0u32;
        if dims > 0 {
            data.reserve(embeddings.len().saturating_mul(dims));
        }
        for (idx, it) in items.iter().enumerate() {
            let Some(emb) = embeddings.get(&it.id) else {
                continue;
            };
            match emb.as_ref() {
                Embedding::Dense(v) if dims > 0 && v.len() == dims && next_slot < u32::MAX => {
                    slots[idx] = next_slot;
                    next_slot += 1;
                    data.extend_from_slice(v);
                }
                _ => {
                    other_embeddings.insert(idx, Arc::clone(emb));
                }
            }
        }
        Self {
            items,
            lower_by_idx,
            dense: DenseIndex { dims, data, slots },
            other_embeddings,
        }
    }
}

#[derive(Clone)]
pub struct Query {
    pub text: String,
    pub vector: Option<Arc<Embedding>>,
    pub mode: SearchMode,
    pub filter: Filter,
    /// Only items with this tag. Applied before results are cut to the best
    /// matches, so tagged items further down are not lost.
    pub tag: Option<String>,
    /// Only items copied from these programs, by `program_key`. Empty: from
    /// every program. Applied before results are cut, as the tag is.
    pub programs: Vec<String>,
    pub min_similarity: f32,
    /// Image items carry image vectors (not OCR-text vectors).
    pub image_vectors: bool,
    pub sort: SortOrder,
    /// Pinned items first, whatever the sort order.
    pub pinned_first: bool,
}

/// Text as keyword search compares it, the searched text and the query
/// alike: in lower case, the Arabic letters people type in more than one
/// way in one form (أ إ آ ٱ as ا, ى and ئ as ي, ة as ه, ؤ as و), and without
/// the Arabic diacritics and the tatweel.
pub fn normalize(text: &str) -> String {
    // Most text is plain English, which this does quicker.
    if text.is_ascii() {
        return text.to_ascii_lowercase();
    }
    let mut normalized = String::with_capacity(text.len());
    for c in text.chars() {
        push_normalized(c, &mut normalized);
    }
    normalized
}

/// Adds `c` to `out` as `normalize` writes it: nothing for a mark it
/// leaves out.
fn push_normalized(c: char, out: &mut String) {
    match c {
        'أ' | 'إ' | 'آ' | 'ٱ' => out.push('ا'),
        'ى' | 'ئ' => out.push('ي'),
        'ة' => out.push('ه'),
        'ؤ' => out.push('و'),
        // The tatweel, the diacritics, and the hamza and madda written as
        // marks after a letter, as in a decomposed أ.
        '\u{0640}' | '\u{064B}'..='\u{0655}' | '\u{0670}' => {}
        // Lower-casing a whole text writes a Greek capital sigma at a
        // word's end as the final form, but one letter at a time it can't
        // tell: both forms count as the same letter.
        'ς' => out.push('σ'),
        c => out.extend(c.to_lowercase()),
    }
}

/// An inline filter extracted from the query text (`is:img`, `@code`, `#work`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InlineFilter {
    Kind(Filter),
    Tag(String),
    App(String),
}

/// A query split into free-text search terms and inline filters.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ParsedQuery {
    pub text: String,
    pub filter: Option<Filter>,
    pub tag: Option<String>,
    pub app: Option<String>,
    /// Raw tokens removed as filters, in order, for UI pills and removal.
    pub tokens: Vec<(InlineFilter, String)>,
}

fn looks_like_hex_color(token: &str) -> bool {
    let Some(hex) = token.strip_prefix('#') else {
        return false;
    };
    matches!(hex.len(), 3 | 6 | 8) && hex.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Parses inline filter tokens (`is:*`, `@app`, `#tag`) out of `raw`, leaving
/// remaining words in `ParsedQuery::text`.
pub fn parse_query(raw: &str) -> ParsedQuery {
    let mut parsed = ParsedQuery::default();
    let mut words = Vec::new();
    for token in raw.split_whitespace() {
        let lower = token.to_ascii_lowercase();
        let kind = match lower.as_str() {
            "is:img" | "is:image" | "is:images" => Some(Filter::Images),
            "is:link" | "is:links" | "is:url" => Some(Filter::Links),
            "is:text" => Some(Filter::Text),
            "is:file" | "is:files" => Some(Filter::Files),
            "is:pin" | "is:pinned" => Some(Filter::Pinned),
            _ => None,
        };
        if let Some(f) = kind {
            parsed.filter = Some(f);
            parsed
                .tokens
                .push((InlineFilter::Kind(f), token.to_string()));
            continue;
        }
        if let Some(rest) = token.strip_prefix('@') {
            if !rest.is_empty() && !rest.contains('@') {
                parsed.app = Some(rest.to_string());
                parsed
                    .tokens
                    .push((InlineFilter::App(rest.to_string()), token.to_string()));
                continue;
            }
        }
        if let Some(rest) = token.strip_prefix('#') {
            if !rest.is_empty() && !looks_like_hex_color(token) {
                parsed.tag = Some(rest.to_string());
                parsed
                    .tokens
                    .push((InlineFilter::Tag(rest.to_string()), token.to_string()));
                continue;
            }
        }
        words.push(token);
    }
    parsed.text = words.join(" ");
    parsed
}

/// Removes one whitespace-delimited token matching `token_to_remove` from `raw`.
pub fn strip_inline_token(raw: &str, token_to_remove: &str) -> String {
    let mut removed = false;
    raw.split_whitespace()
        .filter(|tok| {
            if !removed && *tok == token_to_remove {
                removed = true;
                false
            } else {
                true
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn matches_inline_app(it: &Item, query_app: &str) -> bool {
    let needle = normalize(query_app);
    if needle.is_empty() {
        return true;
    }
    let Some(app) = it.app.as_deref() else {
        return false;
    };
    let full = normalize(app);
    let stem = app
        .strip_suffix(".exe")
        .or_else(|| app.strip_suffix(".EXE"))
        .or_else(|| app.strip_suffix(".app"))
        .or_else(|| app.strip_suffix(".APP"))
        .map(normalize);
    full.contains(&needle) || stem.is_some_and(|s| s.contains(&needle))
}

fn matches_inline_tag(it: &Item, query_tag: &str) -> bool {
    let needle = normalize(query_tag);
    if needle.is_empty() {
        return true;
    }
    it.tags.iter().any(|t| normalize(t).contains(&needle))
}

/// Optimal String Alignment (Damerau-Levenshtein) distance bounded by `max_dist`.
/// Uses rolling stack rows for words under 64 chars and exits early once a row exceeds `max_dist`.
fn damerau_levenshtein_bounded(a: &[char], b: &[char], max_dist: usize) -> Option<usize> {
    let (m, n) = (a.len(), b.len());
    if m == 0 {
        return (n <= max_dist).then_some(n);
    }
    if n == 0 {
        return (m <= max_dist).then_some(m);
    }
    if m.abs_diff(n) > max_dist {
        return None;
    }
    const STACK_CAP: usize = 64;
    if n < STACK_CAP {
        let mut prev2 = [0usize; STACK_CAP];
        let mut prev1 = [0usize; STACK_CAP];
        let mut cur = [0usize; STACK_CAP];
        for (j, cell) in prev1.iter_mut().enumerate().take(n + 1) {
            *cell = j;
        }
        for i in 1..=m {
            cur[0] = i;
            let mut row_min = i;
            let ai = a[i - 1];
            for j in 1..=n {
                let bj = b[j - 1];
                let cost = usize::from(ai != bj);
                let mut val = (prev1[j] + 1).min(cur[j - 1] + 1).min(prev1[j - 1] + cost);
                if i > 1 && j > 1 && ai == b[j - 2] && a[i - 2] == bj {
                    val = val.min(prev2[j - 2] + 1);
                }
                cur[j] = val;
                if val < row_min {
                    row_min = val;
                }
            }
            if row_min > max_dist {
                return None;
            }
            std::mem::swap(&mut prev2, &mut prev1);
            std::mem::swap(&mut prev1, &mut cur);
        }
        return (prev1[n] <= max_dist).then_some(prev1[n]);
    }
    let mut prev2 = vec![0usize; n + 1];
    let mut prev1: Vec<usize> = (0..=n).collect();
    let mut cur = vec![0usize; n + 1];
    for i in 1..=m {
        cur[0] = i;
        let mut row_min = i;
        let ai = a[i - 1];
        for j in 1..=n {
            let bj = b[j - 1];
            let cost = usize::from(ai != bj);
            let mut val = (prev1[j] + 1).min(cur[j - 1] + 1).min(prev1[j - 1] + cost);
            if i > 1 && j > 1 && ai == b[j - 2] && a[i - 2] == bj {
                val = val.min(prev2[j - 2] + 1);
            }
            cur[j] = val;
            if val < row_min {
                row_min = val;
            }
        }
        if row_min > max_dist {
            return None;
        }
        std::mem::swap(&mut prev2, &mut prev1);
        std::mem::swap(&mut prev1, &mut cur);
    }
    (prev1[n] <= max_dist).then_some(prev1[n])
}

/// Conservative typo distance threshold between a query term and a word.
fn fuzzy_distance(term: &[char], word: &[char]) -> Option<usize> {
    if term.len() < 4 {
        return None;
    }
    let max_dist = if term.len() >= 7 { 2 } else { 1 };
    if term.len().abs_diff(word.len()) > max_dist {
        return None;
    }
    if term.len() == 4
        && term[0] != word[0]
        && !(word.len() >= 2 && term[0] == word[1] && term[1] == word[0])
    {
        return None;
    }
    damerau_levenshtein_bounded(term, word, max_dist)
}

struct PreparedTerm<'a> {
    raw: &'a str,
    chars_stack: [char; 64],
    chars_overflow: Option<Vec<char>>,
    len: usize,
    ascii: bool,
}

impl<'a> PreparedTerm<'a> {
    fn new(raw: &'a str) -> Self {
        let mut chars_stack = ['\0'; 64];
        let mut len = 0;
        let mut overflow: Option<Vec<char>> = None;
        for c in raw.chars() {
            if let Some(ov) = &mut overflow {
                ov.push(c);
            } else if len < 64 {
                chars_stack[len] = c;
            } else {
                let mut v = Vec::with_capacity(80);
                v.extend_from_slice(&chars_stack);
                v.push(c);
                overflow = Some(v);
            }
            len += 1;
        }
        Self {
            raw,
            chars_stack,
            chars_overflow: overflow,
            len,
            ascii: raw.is_ascii(),
        }
    }

    fn chars(&self) -> &[char] {
        match &self.chars_overflow {
            Some(v) => v.as_slice(),
            None => &self.chars_stack[..self.len],
        }
    }
}

/// Where the searched `words` are in `text`, to highlight them: byte
/// ranges of `text`, in order, joined where they meet. `words` are
/// normalized (`normalize`) and split at spaces, as the query is. A range
/// covers whole characters of `text`, so a diacritic inside a found word
/// is in it. When a word of length >= 4 has no exact match, fuzzy matches
/// are highlighted instead.
pub fn find_words(text: &str, words: &[String]) -> Vec<(usize, usize)> {
    if words.is_empty() {
        return Vec::new();
    }
    // `text` normalized, and for each of its bytes where the character of
    // `text` it came from starts and ends: a dropped mark makes it shorter.
    let mut normalized = String::with_capacity(text.len());
    let mut came_from: Vec<(usize, usize)> = Vec::with_capacity(text.len());
    for (start, c) in text.char_indices() {
        push_normalized(c, &mut normalized);
        came_from.resize(normalized.len(), (start, start + c.len_utf8()));
    }
    let mut found: Vec<(usize, usize)> = Vec::new();
    let mut token_spans: Option<Vec<(usize, usize, Vec<char>)>> = None;
    for word in words.iter().filter(|word| !word.is_empty()) {
        let before = found.len();
        let mut from = 0;
        while let Some(at) = normalized[from..].find(word.as_str()) {
            let first = from + at;
            let last = first + word.len() - 1;
            found.push((came_from[first].0, came_from[last].1));
            from = last + 1;
        }
        if found.len() == before {
            let term_chars: Vec<char> = word.chars().collect();
            if term_chars.len() >= 4 {
                let spans = token_spans.get_or_insert_with(|| {
                    let mut out = Vec::new();
                    let mut start: Option<usize> = None;
                    for (idx, c) in normalized.char_indices() {
                        if c.is_alphanumeric() {
                            start.get_or_insert(idx);
                        } else if let Some(s) = start.take() {
                            out.push((s, idx, normalized[s..idx].chars().collect()));
                        }
                    }
                    if let Some(s) = start {
                        out.push((s, normalized.len(), normalized[s..].chars().collect()));
                    }
                    out
                });
                for (s, e, tok_chars) in spans {
                    if fuzzy_distance(&term_chars, tok_chars).is_some() {
                        found.push((came_from[*s].0, came_from[*e - 1].1));
                    }
                }
            }
        }
    }
    found.sort_unstable();
    let mut joined: Vec<(usize, usize)> = Vec::with_capacity(found.len());
    for (start, end) in found {
        match joined.last_mut() {
            Some(last) if start <= last.1 => last.1 = last.1.max(end),
            _ => joined.push((start, end)),
        }
    }
    joined
}

fn keyword_score_prepared(
    haystack_lower: &str,
    query_lower: &str,
    terms: &[PreparedTerm<'_>],
) -> f32 {
    if terms.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0f32;
    let mut word_stack = ['\0'; 64];
    let mut word_overflow = Vec::new();
    for term in terms {
        if haystack_lower.contains(term.raw) {
            sum += 1.0;
            continue;
        }
        if term.len < 4 {
            continue;
        }
        let max_dist = if term.len >= 7 { 2 } else { 1 };
        let term_chars = term.chars();
        let mut best: Option<usize> = None;
        for word in haystack_lower
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
        {
            if term.ascii && word.is_ascii() && word.len().abs_diff(term.len) > max_dist {
                continue;
            }
            let mut wlen = 0usize;
            let mut use_overflow = false;
            for c in word.chars() {
                if use_overflow {
                    word_overflow.push(c);
                } else if wlen < 64 {
                    word_stack[wlen] = c;
                } else {
                    word_overflow.clear();
                    word_overflow.extend_from_slice(&word_stack);
                    word_overflow.push(c);
                    use_overflow = true;
                }
                wlen += 1;
                if wlen > term.len + max_dist {
                    break;
                }
            }
            if wlen.abs_diff(term.len) > max_dist {
                continue;
            }
            let word_chars = if use_overflow {
                word_overflow.as_slice()
            } else {
                &word_stack[..wlen]
            };
            if let Some(d) = fuzzy_distance(term_chars, word_chars) {
                best = Some(best.map_or(d, |b| b.min(d)));
                if d == 1 {
                    break;
                }
            }
        }
        match best {
            Some(1) => sum += 0.75,
            Some(2) => sum += 0.55,
            _ => {}
        }
    }
    if sum == 0.0 {
        return 0.0;
    }
    let mut s = sum / terms.len() as f32;
    if terms.len() > 1 && haystack_lower.contains(query_lower) {
        s += 1.0;
    }
    s
}

/// Fraction of query terms present (exact = 1.0, fuzzy dist 1 = 0.75, dist 2 = 0.55),
/// plus a bonus for the exact phrase. Both texts are normalized (`normalize`).
/// 0 means no match.
#[cfg(test)]
pub fn keyword_score(haystack_lower: &str, query_lower: &str, terms: &[&str]) -> f32 {
    let prepared: Vec<PreparedTerm<'_>> = terms.iter().map(|t| PreparedTerm::new(t)).collect();
    keyword_score_prepared(haystack_lower, query_lower, &prepared)
}

const SEMANTIC_DEPTH: usize = 200;

/// How close to the best match a meaning match must be to count as strong:
/// this part of the way from the typical item's score to the best one.
/// Strong meaning matches get at least two relevance bars.
pub(crate) const CLOSE_TO_BEST: f32 = 0.5;

/// Where one search's meaning scores sit: the typical item's score and the
/// best one, from every item's score (not only the ones kept). Measured so
/// because each model scores on its own scale: one gives unrelated text
/// 0.1, another 0.7.
#[derive(Clone, Copy, Default)]
struct Scale {
    typical: f32,
    best: f32,
}

impl Scale {
    fn of(scores: &mut [f32]) -> Scale {
        if scores.is_empty() {
            return Scale::default();
        }
        let best = scores.iter().copied().fold(f32::MIN, f32::max);
        let middle = (scores.len() - 1) / 2;
        let typical = *scores.select_nth_unstable_by(middle, f32::total_cmp).1;
        Scale { typical, best }
    }

    /// 0 at the typical score or below, 1 at the best.
    fn closeness(self, score: f32) -> f32 {
        let span = self.best - self.typical;
        if span > f32::EPSILON {
            ((score - self.typical) / span).clamp(0.0, 1.0)
        } else if score >= self.best {
            1.0
        } else {
            0.0
        }
    }
}

/// How many results each kind filter, each tag and each program would show
/// if it were chosen (D96): a kind counts with the tag and programs chosen,
/// a tag with the kind and programs chosen, a program with the kind and tag
/// chosen. Without search text, the results are the whole history.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Counts {
    /// One for each of `Filter::ALL`, in its order.
    pub kinds: [usize; 6],
    /// By tag, lower-cased.
    pub tags: HashMap<String, usize>,
    /// By `program_key`.
    pub programs: HashMap<String, usize>,
    /// The same among the matches shown while the weaker ones are folded
    /// away: a breakdown of the results on screen.
    pub kinds_folded: [usize; 6],
    pub tags_folded: HashMap<String, usize>,
    pub programs_folded: HashMap<String, usize>,
}

impl Counts {
    /// The results filter `f` shows: without its weaker matches while
    /// they are `folded`.
    pub fn kind(&self, f: Filter, folded: bool) -> usize {
        let kinds = if folded {
            &self.kinds_folded
        } else {
            &self.kinds
        };
        Filter::ALL
            .iter()
            .position(|k| *k == f)
            .map_or(0, |i| kinds[i])
    }

    /// The results `tag` shows: without its weaker matches while they are
    /// `folded`.
    pub fn tag(&self, tag: &str, folded: bool) -> usize {
        let tags = if folded {
            &self.tags_folded
        } else {
            &self.tags
        };
        tags.get(&tag.to_lowercase()).copied().unwrap_or(0)
    }

    /// The results from the program `key` (a `program_key`): without its
    /// weaker matches while they are `folded`.
    pub fn program(&self, key: &str, folded: bool) -> usize {
        let programs = if folded {
            &self.programs_folded
        } else {
            &self.programs
        };
        programs.get(key).copied().unwrap_or(0)
    }

    /// Counts `it` where choosing would show it: in each kind when it has
    /// the chosen tag and comes from the chosen programs, in each of its tags
    /// when it is of the chosen kind and from the chosen programs, and in its
    /// program when it is of the chosen kind and has the chosen tag.
    fn add(&mut self, it: &Item, chosen: Chosen, folded: bool) {
        let (kinds, tags, programs) = if folded {
            (
                &mut self.kinds_folded,
                &mut self.tags_folded,
                &mut self.programs_folded,
            )
        } else {
            (&mut self.kinds, &mut self.tags, &mut self.programs)
        };
        if chosen.tag && chosen.program {
            for (n, f) in kinds.iter_mut().zip(Filter::ALL) {
                if f.accepts(it) {
                    *n += 1;
                }
            }
        }
        if chosen.kind && chosen.program {
            for tag in &it.tags {
                *tags.entry(tag.to_lowercase()).or_default() += 1;
            }
        }
        if chosen.kind && chosen.tag {
            *programs.entry(program_key(it)).or_default() += 1;
        }
    }
}

/// Which of the chosen kind, tag and programs an item matches.
#[derive(Clone, Copy)]
struct Chosen {
    kind: bool,
    tag: bool,
    program: bool,
}

impl Chosen {
    fn of(it: &Item, q: &Query) -> Self {
        Chosen {
            kind: q.filter.accepts(it),
            tag: q.tag.as_ref().is_none_or(|t| it.has_tag(t)),
            program: from_programs(&q.programs, it),
        }
    }

    /// It is in the list as the filters are chosen.
    fn all(self) -> bool {
        self.kind && self.tag && self.program
    }
}

struct ScoredCandidate {
    idx: usize,
    chosen: Chosen,
    keyword: f32,
    semantic: Option<f32>,
    is_image_vec: bool,
}

/// Computes both ranked hits and filter counts in a single pass over `s`.
/// Keyword matching and vector dot products run once per candidate instead of twice.
pub fn search_and_counts(s: &Snapshot, q: &Query) -> Found {
    let items = &s.items;
    let parsed = parse_query(&q.text);
    let query = normalize(&parsed.text);
    let query_lower = query.trim();
    let unfiltered = q.filter == Filter::All && q.tag.is_none() && q.programs.is_empty();

    let mut chosen_list: Vec<(usize, Chosen)> = Vec::new();
    for (i, it) in items.iter().enumerate() {
        let inline_ok = parsed.filter.is_none_or(|f| f.accepts(it))
            && parsed
                .tag
                .as_deref()
                .is_none_or(|t| matches_inline_tag(it, t))
            && parsed
                .app
                .as_deref()
                .is_none_or(|a| matches_inline_app(it, a));
        if inline_ok {
            chosen_list.push((i, Chosen::of(it, q)));
        }
    }

    let (ranked_every, ranked_filtered, chosen_every) = if query_lower.is_empty() {
        chosen_list.sort_by(|&(a, _), &(b, _)| {
            (items[b].pinned, items[b].created, items[b].id).cmp(&(
                items[a].pinned,
                items[a].created,
                items[a].id,
            ))
        });
        let every: Vec<Ranked> = chosen_list
            .iter()
            .map(|&(idx, _)| Ranked {
                idx,
                keyword: 0.0,
                relevance: None,
                closeness: None,
                strong: true,
            })
            .collect();
        let chosen_every: Vec<Chosen> = chosen_list.iter().map(|&(_, c)| c).collect();
        let filtered = if unfiltered {
            None
        } else {
            Some(
                chosen_list
                    .iter()
                    .filter(|&&(_, c)| c.all())
                    .map(|&(idx, _)| Ranked {
                        idx,
                        keyword: 0.0,
                        relevance: None,
                        closeness: None,
                        strong: true,
                    })
                    .collect(),
            )
        };
        (every, filtered, chosen_every)
    } else {
        let terms_raw: Vec<&str> = query_lower.split_whitespace().collect();
        let prepared: Vec<PreparedTerm<'_>> =
            terms_raw.iter().map(|t| PreparedTerm::new(t)).collect();
        let want_kw = q.mode != SearchMode::Semantic;
        let query_vec = (q.mode != SearchMode::Keyword)
            .then_some(q.vector.as_deref())
            .flatten();
        let dense_query = query_vec.and_then(|v| match v {
            Embedding::Dense(d) if s.dense.dims == d.len() && !d.is_empty() => Some(d.as_slice()),
            _ => None,
        });

        let mut scored = Vec::with_capacity(chosen_list.len());
        for (idx, chosen) in chosen_list {
            let keyword = if want_kw {
                keyword_score_prepared(&s.lower_by_idx[idx], query_lower, &prepared)
            } else {
                0.0
            };
            let semantic = query_vec.and_then(|v| {
                if let Some(d_row) = s.dense.get(idx) {
                    Some(match dense_query {
                        Some(qd) => crate::embed::dot(qd, d_row),
                        None => v.score(&Embedding::Dense(d_row.to_vec())),
                    })
                } else {
                    s.other_embeddings.get(&idx).map(|e| v.score(e))
                }
            });
            scored.push(ScoredCandidate {
                idx,
                chosen,
                keyword,
                semantic,
                is_image_vec: q.image_vectors && items[idx].kind == Kind::Image,
            });
        }
        // Build `every` and (if filtered) `filtered` reusing the same scores.
        let every = finish_rank_with_min(items, &scored, q.mode, q.min_similarity, false);
        let filtered = (!unfiltered)
            .then(|| finish_rank_with_min(items, &scored, q.mode, q.min_similarity, true));
        let chosen_every: Vec<Chosen> =
            every.iter().map(|r| Chosen::of(&items[r.idx], q)).collect();
        (every, filtered, chosen_every)
    };

    let mut counts = Counts::default();
    for (r, c) in ranked_every.iter().zip(&chosen_every) {
        counts.add(&items[r.idx], *c, false);
    }
    if q.sort != SortOrder::BestMatch {
        counts.kinds_folded = counts.kinds;
        counts.tags_folded = counts.tags.clone();
        counts.programs_folded = counts.programs.clone();
    } else {
        let any_strong = ranked_every
            .iter()
            .zip(&chosen_every)
            .any(|(r, c)| r.strong && c.all());
        for (r, c) in ranked_every.iter().zip(&chosen_every) {
            if r.strong || !any_strong {
                counts.add(&items[r.idx], *c, true);
            }
        }
    }

    let mut ranked = ranked_filtered.unwrap_or(ranked_every);
    order(items, &mut ranked, q.sort, q.pinned_first);
    let fold = q.sort == SortOrder::BestMatch && ranked.iter().any(|r| r.strong);
    let hits = ranked
        .into_iter()
        .map(|r| Hit {
            id: items[r.idx].id,
            closeness: r.closeness,
            weak: fold && !r.strong,
            by_meaning: q.mode == SearchMode::Hybrid && r.keyword == 0.0 && r.closeness.is_some(),
        })
        .collect();
    (hits, counts)
}

fn finish_rank_with_min(
    items: &[Arc<Item>],
    entries: &[ScoredCandidate],
    mode: SearchMode,
    min_similarity: f32,
    only_chosen: bool,
) -> Vec<Ranked> {
    let mut kw: Vec<(usize, f32)> = Vec::new();
    if mode != SearchMode::Semantic {
        for e in entries {
            if (!only_chosen || e.chosen.all()) && e.keyword > 0.0 {
                kw.push((e.idx, e.keyword));
            }
        }
        kw.sort_by(|a, b| {
            b.1.total_cmp(&a.1)
                .then(items[b.0].created.cmp(&items[a.0].created))
        });
    }

    let mut sem_text: Vec<(usize, f32)> = Vec::new();
    let mut sem_image: Vec<(usize, f32)> = Vec::new();
    let mut scales = [Scale::default(); 2];
    if mode != SearchMode::Keyword {
        let (mut all_text, mut all_image) = (Vec::new(), Vec::new());
        for e in entries {
            if only_chosen && !e.chosen.all() {
                continue;
            }
            if let Some(raw) = e.semantic {
                let (all, out) = if e.is_image_vec {
                    (&mut all_image, &mut sem_image)
                } else {
                    (&mut all_text, &mut sem_text)
                };
                all.push(raw);
                if raw >= min_similarity {
                    out.push((e.idx, raw));
                }
            }
        }
        scales = [Scale::of(&mut all_text), Scale::of(&mut all_image)];
        for l in [&mut sem_text, &mut sem_image] {
            l.sort_by(|a, b| b.1.total_cmp(&a.1));
            l.truncate(SEMANTIC_DEPTH);
        }
    }

    let have_meaning = !sem_text.is_empty() || !sem_image.is_empty();
    if mode == SearchMode::Keyword || !have_meaning {
        return kw
            .iter()
            .map(|&(idx, s)| Ranked {
                idx,
                keyword: s,
                relevance: None,
                closeness: None,
                strong: s >= 1.0,
            })
            .collect();
    }

    let mut by_idx: HashMap<usize, Ranked> = HashMap::new();
    for (list, scale) in [(&sem_text, scales[0]), (&sem_image, scales[1])] {
        for &(idx, s) in list {
            let closeness = scale.closeness(s);
            by_idx.insert(
                idx,
                Ranked {
                    idx,
                    keyword: 0.0,
                    relevance: Some(closeness),
                    closeness: Some(closeness),
                    strong: closeness >= CLOSE_TO_BEST,
                },
            );
        }
    }
    if mode == SearchMode::Hybrid {
        let best_kw = kw.first().map(|&(_, s)| s).unwrap_or(1.0).max(1e-6);
        for &(idx, s) in &kw {
            let h = by_idx.entry(idx).or_insert(Ranked {
                idx,
                keyword: 0.0,
                relevance: Some(0.0),
                closeness: None,
                strong: false,
            });
            h.keyword = s;
            h.strong |= s >= 1.0;
            h.relevance = Some(h.relevance.unwrap_or(0.0) + KEYWORD_WEIGHT * s / best_kw);
        }
    }
    let mut v: Vec<Ranked> = by_idx.into_values().collect();
    v.sort_by(|a, b| {
        b.relevance
            .unwrap_or(0.0)
            .total_cmp(&a.relevance.unwrap_or(0.0))
            .then(items[b.idx].created.cmp(&items[a.idx].created))
    });
    v
}

/// The counts behind the filters: from the same search over every kind,
/// tag and program, each result counted where choosing would show it.
#[cfg(test)]
pub fn counts(s: &Snapshot, q: &Query) -> Counts {
    search_and_counts(s, q).1
}

/// The items matching `q`, in the order to show them.
#[cfg(test)]
pub fn search(s: &Snapshot, q: &Query) -> Vec<Hit> {
    search_and_counts(s, q).0
}

/// How much containing all the query words adds to a closeness of 0..1.
const KEYWORD_WEIGHT: f32 = 0.25;

/// Puts `hits` in the chosen order. `BestMatch` keeps the ranking from
/// `rank`, strong matches before weaker ones; pinned items move to the top
/// (keeping their order) when asked.
fn order(items: &[Arc<Item>], hits: &mut [Ranked], sort: SortOrder, pinned_first: bool) {
    let newest = |a: &Ranked, b: &Ranked| {
        (items[b.idx].created, items[b.idx].id).cmp(&(items[a.idx].created, items[a.idx].id))
    };
    match sort {
        SortOrder::BestMatch => hits.sort_by_key(|h| !h.strong),
        SortOrder::Recent => hits.sort_by(newest),
        SortOrder::Oldest => hits.sort_by(|a, b| newest(b, a)),
        SortOrder::AToZ => hits.sort_by_cached_key(|h| {
            (
                items[h.idx].title().to_lowercase(),
                std::cmp::Reverse(items[h.idx].created),
            )
        }),
        SortOrder::MostUsed => hits.sort_by(|a, b| {
            items[b.idx]
                .uses
                .cmp(&items[a.idx].uses)
                .then_with(|| newest(a, b))
        }),
    }
    if pinned_first {
        hits.sort_by_key(|h| !items[h.idx].pinned);
    }
}

/// Runs searches on a thread of its own: with a big history or a slow model
/// a search takes long enough to stall typing. Only the newest request
/// counts; requests still waiting when a newer one comes are skipped.
pub struct Searcher {
    requests: Sender<(u64, Arc<Snapshot>, Query)>,
    results: Receiver<(u64, Found)>,
}

/// A search's results, with the counts behind the filters.
pub type Found = (Vec<Hit>, Counts);

impl Searcher {
    pub fn spawn(wake: impl Fn() + Send + 'static) -> Self {
        let (requests, inbox) = channel::<(u64, Arc<Snapshot>, Query)>();
        let (outbox, results) = channel();
        std::thread::Builder::new()
            .name("search".into())
            .spawn(move || {
                while let Ok(mut request) = inbox.recv() {
                    while let Ok(newer) = inbox.try_recv() {
                        request = newer;
                    }
                    let (seq, snapshot, query) = request;
                    let run = || search_and_counts(&snapshot, &query);
                    match catch_unwind(AssertUnwindSafe(run)) {
                        Ok(found) => {
                            if outbox.send((seq, found)).is_err() {
                                return;
                            }
                            wake();
                        }
                        Err(_) => log::error!("a search crashed; the list keeps the last results"),
                    }
                }
            })
            .expect("spawn search thread");
        Self { requests, results }
    }

    /// Starts search number `seq`; `results_for(seq)` returns its results.
    pub fn search(&self, seq: u64, snapshot: Arc<Snapshot>, query: Query) {
        let _ = self.requests.send((seq, snapshot, query));
    }

    /// The results of search `seq` once they are ready. Results of older
    /// searches are dropped: they may show items deleted since.
    pub fn results_for(&self, seq: u64) -> Option<Found> {
        let mut found = None;
        while let Ok((done, hits)) = self.results.try_recv() {
            if done == seq {
                found = Some(hits);
            }
        }
        found
    }

    /// Like `results_for`, but waits up to `timeout` for them.
    pub fn wait_for(&self, seq: u64, timeout: Duration) -> Option<Found> {
        let deadline = Instant::now() + timeout;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.results.recv_timeout(left) {
                Ok((done, hits)) if done == seq => return Some(hits),
                Ok(_) => continue,
                Err(_) => return None,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{fnv1a, Origin};

    fn item(id: u64, text: &str, created: i64) -> Item {
        Item {
            id,
            kind: Kind::Text,
            origin: Origin::Clipboard,
            text: text.into(),
            image: None,
            width: 0,
            height: 0,
            ocr: None,
            pinned: false,
            created,
            hash: fnv1a(text.as_bytes()),
            source: None,
            tags: Vec::new(),
            uses: 0,
            app: None,
            program: None,
            formatted: false,
            name: None,
        }
    }

    fn snapshot(items: Vec<Item>, embeddings: Vec<(u64, Embedding)>) -> Arc<Snapshot> {
        let emb: HashMap<u64, Arc<Embedding>> = embeddings
            .into_iter()
            .map(|(id, e)| (id, Arc::new(e)))
            .collect();
        Arc::new(Snapshot::from_parts(
            items.into_iter().map(Arc::new).collect(),
            &HashMap::new(),
            &emb,
        ))
    }

    /// In ranking order (BestMatch), nothing pinned first, no limits.
    fn query(text: &str, vector: Option<Embedding>, mode: SearchMode) -> Query {
        Query {
            text: text.into(),
            vector: vector.map(Arc::new),
            mode,
            filter: Filter::All,
            tag: None,
            programs: Vec::new(),
            min_similarity: 0.0,
            image_vectors: false,
            sort: SortOrder::BestMatch,
            pinned_first: false,
        }
    }

    fn ids(hits: &[Hit]) -> Vec<u64> {
        hits.iter().map(|h| h.id).collect()
    }

    #[test]
    fn keyword_and_hybrid() {
        let s = snapshot(
            vec![
                item(1, "invoice for March", 1),
                item(2, "march madness tickets", 2),
                item(3, "hello", 3),
            ],
            vec![
                (1, Embedding::dense(vec![1.0, 0.0], 0)),
                (2, Embedding::dense(vec![0.0, 1.0], 0)),
                (3, Embedding::dense(vec![0.9, 0.1], 0)),
            ],
        );
        let q = |mode| Query {
            min_similarity: 0.5,
            ..query(
                "march invoice",
                Some(Embedding::dense(vec![1.0, 0.0], 0)),
                mode,
            )
        };
        assert_eq!(ids(&search(&s, &q(SearchMode::Keyword))), vec![1, 2]);
        assert_eq!(ids(&search(&s, &q(SearchMode::Semantic))), vec![1, 3]);
        let h = search(&s, &q(SearchMode::Hybrid));
        assert_eq!(h[0].id, 1);
        assert_eq!(h.len(), 3);
    }

    /// Only Smart search says a result came by its meaning alone, and only
    /// for a result that contains none of the words.
    #[test]
    fn smart_search_marks_what_it_found_by_meaning_alone() {
        let s = snapshot(
            vec![
                item(1, "meeting moved to Thursday", 1),
                item(2, "the call with the team is at ten", 2),
                item(3, "grocery list", 3),
            ],
            vec![
                (1, Embedding::dense(vec![1.0, 0.0], 0)),
                (2, Embedding::dense(vec![0.95, 0.05], 0)),
                (3, Embedding::dense(vec![0.0, 1.0], 0)),
            ],
        );
        let q = |mode| query("meeting", Some(Embedding::dense(vec![1.0, 0.0], 0)), mode);
        let by_meaning = |mode| {
            let mut found: Vec<u64> = search(&s, &q(mode))
                .iter()
                .filter(|h| h.by_meaning)
                .map(|h| h.id)
                .collect();
            found.sort();
            found
        };
        // "the call..." has no "meeting" in it; the grocery list is far off
        // but still a result by meaning.
        assert_eq!(by_meaning(SearchMode::Hybrid), [2, 3]);
        assert!(by_meaning(SearchMode::Semantic).is_empty());
        assert!(by_meaning(SearchMode::Keyword).is_empty());
        // Without search text nothing is found by meaning.
        let browse = query(
            "",
            Some(Embedding::dense(vec![1.0, 0.0], 0)),
            SearchMode::Hybrid,
        );
        assert!(search(&s, &browse).iter().all(|h| !h.by_meaning));
    }

    /// The Arabic letters people type in more than one way count as one,
    /// and the diacritics and the tatweel don't count. Other text is only
    /// lower-cased, as before.
    #[test]
    fn normalize_writes_arabic_one_way() {
        assert_eq!(normalize("أ إ آ ٱ ى ئ ة ؤ"), "ا ا ا ا ي ي ه و");
        assert_eq!(normalize("مُحَمَّدٌ"), "محمد");
        assert_eq!(normalize("اجتمـــاع"), "اجتماع");
        assert_eq!(normalize("\u{0627}\u{0654}"), "ا", "أ as alef and a mark");
        for text in ["Invoice for MARCH", "Café RÉSUMÉ, Straße", "#Work 4821"] {
            assert_eq!(normalize(text), text.to_lowercase());
        }
        assert_eq!(normalize("ΟΔΟΣ"), normalize("οδος"), "a final sigma");
    }

    /// Arabic is found however its letters were typed: with or without a
    /// hamza, ى for ي, with or without diacritics or a tatweel.
    #[test]
    fn arabic_is_found_however_it_is_typed() {
        let s = snapshot(
            vec![
                item(1, "موعد الاجتماع غدا", 1),
                item(2, "محضر الإجتماع", 2),
                item(3, "كتاب عربي", 3),
                item(4, "مُحَمَّد علي", 4),
                item(5, "محمد", 5),
                item(6, "Meeting notes", 6),
            ],
            vec![],
        );
        let found = |text: &str| {
            let mut found = ids(&search(&s, &query(text, None, SearchMode::Keyword)));
            found.sort();
            found
        };
        assert_eq!(found("إجتماع"), [1, 2]);
        assert_eq!(found("اجتماع"), [1, 2]);
        assert_eq!(found("اجتمـــاع"), [1, 2]);
        assert_eq!(found("عربى"), [3]);
        assert_eq!(found("محمد"), [4, 5]);
        assert_eq!(found("مُحَمَّد"), [4, 5]);
        assert_eq!(found("MEETING"), [6]);
        assert_eq!(found("meeting notes"), [6]);
    }

    /// The words found are where they are in the text as shown, also
    /// where the text as compared is shorter (diacritics left out) or
    /// longer (İ in lower case takes more bytes).
    #[test]
    fn found_words_are_placed_in_the_text_as_shown() {
        let found = |text: &str, search: &str| -> Vec<String> {
            let words: Vec<String> = normalize(search)
                .split_whitespace()
                .map(String::from)
                .collect();
            find_words(text, &words)
                .into_iter()
                .map(|(start, end)| text[start..end].to_string())
                .collect()
        };
        assert_eq!(
            found("Invoice for March", "MARCH invoice"),
            ["Invoice", "March"]
        );
        assert_eq!(found("İstanbul trip", "trip"), ["trip"]);
        assert_eq!(found("الاجتماع", "إجتماع"), ["اجتماع"]);
        assert_eq!(found("مُحَمَّد علي", "علي"), ["علي"]);
        assert_eq!(found("مُحَمَّد علي", "محمد"), ["مُحَمَّد"]);
        assert_eq!(found("abcdef", "abc cde"), ["abcde"], "overlapping");
        assert!(found("Invoice", " ").is_empty());
    }

    #[test]
    fn modality_gap_does_not_bury_images() {
        let mut items = vec![
            item(1, "some link", 1),
            item(2, "grocery list", 2),
            item(3, "", 3),
        ];
        items[2].kind = Kind::Image;
        // Text-text scores ~0.8, text-image ~0.2: the image is still the best image.
        let s = snapshot(
            items,
            vec![
                (1, Embedding::dense(vec![0.8, 0.6, 0.0], 0)),
                (2, Embedding::dense(vec![0.7, 0.71, 0.0], 0)),
                (3, Embedding::dense(vec![0.2, 0.0, 0.98], 0)),
            ],
        );
        let q = Query {
            image_vectors: true,
            ..query(
                "kitten",
                Some(Embedding::dense(vec![1.0, 0.0, 0.0], 0)),
                SearchMode::Semantic,
            )
        };
        let found = ids(&search(&s, &q));
        assert!(found[..2].contains(&3), "{found:?}");
    }

    /// Smart results come back best first, among the strong matches and again
    /// among the weaker ones.
    #[test]
    fn hybrid_is_ordered_by_relevance() {
        let s = snapshot(
            vec![
                item(1, "time format", 1),
                item(2, "grid view list view time", 2),
                item(3, "clock", 3),
                item(4, "hello", 4),
            ],
            vec![
                (1, Embedding::dense(vec![1.0, 0.0], 0)),
                (2, Embedding::dense(vec![0.3, 0.95], 0)),
                (3, Embedding::dense(vec![0.95, 0.3], 0)),
                (4, Embedding::dense(vec![0.6, 0.8], 0)),
            ],
        );
        let q = query(
            "time",
            Some(Embedding::dense(vec![1.0, 0.0], 0)),
            SearchMode::Hybrid,
        );
        let hits = search(&s, &q);
        // A close meaning match outranks one that merely contains the word;
        // "hello" neither contains it nor means it, so it comes last.
        let found = ids(&hits);
        assert_eq!(found, [1, 3, 2, 4], "{found:?}");
        assert!(hits[3].weak && !hits[2].weak);
    }

    /// An item whose meaning scores `s` against the query vector `[1, 0]`.
    fn scoring(s: f32) -> Embedding {
        Embedding::dense(vec![s, (1.0 - s * s).sqrt()], 0)
    }

    #[test]
    fn smart_puts_close_meaning_above_a_shared_word_on_any_scale() {
        let texts = [
            "meeting room booking",
            "call with the team on thursday at ten",
            "grocery list",
            "invoice 4821",
            "wifi password",
        ];
        let items: Vec<Item> = (1..=5)
            .map(|id| item(id, texts[id as usize - 1], 1))
            .collect();
        // The first only shares the word, its meaning near the typical item's;
        // the second means it. Some models give unrelated text nearly the best
        // score, as the second set does.
        for scores in [[0.35, 0.8, 0.1, 0.2, 0.15], [0.7, 0.79, 0.66, 0.68, 0.67]] {
            let embeddings = (1..=5).map(|id| (id, scoring(scores[id as usize - 1])));
            let s = snapshot(items.clone(), embeddings.collect());
            let q = query(
                "meeting",
                Some(Embedding::dense(vec![1.0, 0.0], 0)),
                SearchMode::Hybrid,
            );
            let found = ids(&search(&s, &q));
            assert_eq!(&found[..2], &[2, 1], "{scores:?}");
        }
    }

    #[test]
    fn weaker_matches_come_last_and_fold() {
        let texts = [
            "youtube video of the talk",
            "conference recording",
            "video call at three",
            "grocery list",
            "invoice 4821",
            "wifi password",
            "dentist on monday",
        ];
        let items: Vec<Item> = (1..=7)
            .map(|id| item(id, texts[id as usize - 1], 1))
            .collect();
        // Each model scores on its own scale: the same split on a low one and
        // on one where even unrelated text scores 0.7.
        for scores in [
            [0.3, 0.9, 0.35, 0.2, 0.15, 0.2, 0.25],
            [0.76, 0.95, 0.77, 0.73, 0.72, 0.73, 0.74],
        ] {
            let embeddings = (1..=7).map(|id| (id, scoring(scores[id as usize - 1])));
            let s = snapshot(items.clone(), embeddings.collect());
            let q = query(
                "youtube video",
                Some(Embedding::dense(vec![1.0, 0.0], 0)),
                SearchMode::Hybrid,
            );
            let hits = search(&s, &q);
            let weak: Vec<bool> = hits.iter().map(|h| h.weak).collect();
            assert_eq!(
                weak,
                [false, false, true, true, true, true, true],
                "{scores:?}"
            );
            let mut strong = ids(&hits)[..2].to_vec();
            strong.sort();
            // Close in meaning, or containing both words; one word isn't enough.
            assert_eq!(strong, [1, 2], "{scores:?}");
        }
    }

    #[test]
    fn closeness_reads_the_same_on_any_scale() {
        let items: Vec<Item> = (1..=5).map(|id| item(id, "note", 1)).collect();
        let closeness = |scores: [f32; 5]| {
            let embeddings = (1..=5).map(|id| (id, scoring(scores[id as usize - 1])));
            let s = snapshot(items.clone(), embeddings.collect());
            let q = query(
                "anything",
                Some(Embedding::dense(vec![1.0, 0.0], 0)),
                SearchMode::Semantic,
            );
            let mut found: Vec<(u64, f32)> = search(&s, &q)
                .iter()
                .map(|h| (h.id, h.closeness.unwrap()))
                .collect();
            found.sort_by_key(|&(id, _)| id);
            found
        };
        // The same scores squeezed into a band near the top, as some models give.
        let low = closeness([0.9, 0.6, 0.3, 0.3, 0.3]);
        let high = closeness([0.95, 0.8, 0.65, 0.65, 0.65]);
        for ((id, a), (_, b)) in low.iter().zip(&high) {
            assert!((a - b).abs() < 1e-3, "item {id}: {a} and {b}");
        }
        assert_eq!(low[0].1, 1.0);
        assert!((low[1].1 - CLOSE_TO_BEST).abs() < 1e-3, "{low:?}");
    }

    #[test]
    fn nothing_folds_outside_best_match_or_without_a_strong_match() {
        let s = snapshot(
            vec![item(1, "video call", 1), item(2, "youtube link", 2)],
            vec![],
        );
        let q = |sort| Query {
            sort,
            ..query("youtube video", None, SearchMode::Keyword)
        };
        // Neither contains both words, so neither is weaker than the other.
        assert!(search(&s, &q(SortOrder::BestMatch)).iter().all(|h| !h.weak));
        let s = snapshot(
            vec![item(1, "youtube video", 1), item(2, "youtube link", 2)],
            vec![],
        );
        let hits = search(&s, &q(SortOrder::BestMatch));
        assert_eq!(
            hits.iter().map(|h| h.weak).collect::<Vec<_>>(),
            [false, true]
        );
        assert!(search(&s, &q(SortOrder::Recent)).iter().all(|h| !h.weak));
    }

    #[test]
    fn sort_orders_and_pinned_switch() {
        let mut items = vec![
            item(1, "banana", 10),
            item(2, "apple", 30),
            item(3, "cherry", 20),
        ];
        items[2].pinned = true;
        items[0].uses = 5;
        let s = snapshot(items, vec![]);
        let order_of = |sort, pinned_first| {
            ids(&search(
                &s,
                &Query {
                    sort,
                    pinned_first,
                    ..query(" ", None, SearchMode::Hybrid)
                },
            ))
        };
        assert_eq!(order_of(SortOrder::Recent, false), vec![2, 3, 1]);
        assert_eq!(order_of(SortOrder::Oldest, false), vec![1, 3, 2]);
        assert_eq!(order_of(SortOrder::AToZ, false), vec![2, 1, 3]);
        assert_eq!(order_of(SortOrder::MostUsed, false), vec![1, 2, 3]);
        assert_eq!(order_of(SortOrder::AToZ, true), vec![3, 2, 1]);
    }

    #[test]
    fn empty_query_lists_pinned_then_newest() {
        let mut items = vec![item(1, "a", 1), item(2, "b", 2), item(3, "c", 3)];
        items[0].pinned = true;
        let s = snapshot(items, vec![]);
        let found = ids(&search(&s, &query(" ", None, SearchMode::Hybrid)));
        assert_eq!(found, vec![1, 3, 2]);
    }

    #[test]
    fn tag_filter_keeps_tagged_items_ranked_low_by_meaning() {
        // 250 items; the only tagged one is the weakest meaning match, below
        // the 200 best that meaning search keeps.
        let mut items: Vec<Item> = (1..=250).map(|id| item(id, "note", id as i64)).collect();
        items[249].tags = vec!["work".into()];
        let embeddings = items
            .iter()
            .map(|it| {
                let s = 1.0 - it.id as f32 / 1000.0;
                (it.id, Embedding::dense(vec![s, (1.0 - s * s).sqrt()], 0))
            })
            .collect();
        let s = snapshot(items, embeddings);
        let q = Query {
            tag: Some("WORK".into()),
            ..query(
                "anything",
                Some(Embedding::dense(vec![1.0, 0.0], 0)),
                SearchMode::Semantic,
            )
        };
        assert_eq!(ids(&search(&s, &q)), vec![250]);
    }

    #[test]
    fn the_program_filter_keeps_the_chosen_programs() {
        let from = |id: u64, app: Option<&str>| {
            let mut it = item(id, "invoice total", id as i64);
            it.app = app.map(String::from);
            it
        };
        let s = snapshot(
            vec![
                from(1, Some("Code.exe")),
                from(2, Some("Teams.exe")),
                from(3, None),
                from(4, Some("CODE.EXE")),
            ],
            vec![],
        );
        let chosen = |programs: &[&str]| {
            let q = Query {
                programs: programs.iter().map(|p| p.to_string()).collect(),
                ..query("", None, SearchMode::Keyword)
            };
            let mut found = ids(&search(&s, &q));
            found.sort();
            found
        };
        assert_eq!(chosen(&[]), vec![1, 2, 3, 4]);
        assert_eq!(chosen(&["code.exe"]), vec![1, 4], "in any case");
        assert_eq!(
            chosen(&["code.exe", ""]),
            vec![1, 3, 4],
            "empty is no program"
        );
        // While searching, each program counts its results, whichever are chosen.
        let q = Query {
            programs: vec!["teams.exe".into()],
            ..query("invoice", None, SearchMode::Keyword)
        };
        let counts = counts(&s, &q);
        for folded in [false, true] {
            assert_eq!(counts.program("code.exe", folded), 2);
            assert_eq!(counts.program("teams.exe", folded), 1);
            assert_eq!(counts.program("", folded), 1);
        }
    }

    /// Three results of "total": a text tagged Work from Outlook, a link
    /// from Chrome, and a text from Teams; and an Outlook text without it.
    fn tagged_history() -> Arc<Snapshot> {
        let from = |id: u64, text: &str, app: &str, kind: Kind, tags: &[&str]| {
            let mut it = item(id, text, id as i64);
            it.app = Some(app.into());
            it.kind = kind;
            it.tags = tags.iter().map(|t| t.to_string()).collect();
            it
        };
        snapshot(
            vec![
                from(1, "lunch menu", "OUTLOOK.EXE", Kind::Text, &[]),
                from(
                    2,
                    "invoice total 1,240",
                    "OUTLOOK.EXE",
                    Kind::Text,
                    &["Work"],
                ),
                from(
                    3,
                    "total on rust-lang.org/learn",
                    "chrome.exe",
                    Kind::Link,
                    &[],
                ),
                from(4, "the total for the trip", "Teams.exe", Kind::Text, &[]),
            ],
            vec![],
        )
    }

    /// Each filter counts what choosing it would show: the kinds with the
    /// tag and programs chosen, the tags with the kind and programs chosen,
    /// the programs with the kind and tag chosen; never with its own.
    #[test]
    fn filters_count_what_choosing_them_would_show() {
        let s = tagged_history();
        let total = query("total", None, SearchMode::Keyword);
        let with = |filter: Filter, tag: Option<&str>, programs: &[&str]| {
            counts(
                &s,
                &Query {
                    filter,
                    tag: tag.map(String::from),
                    programs: programs.iter().map(|p| p.to_string()).collect(),
                    ..total.clone()
                },
            )
        };
        for folded in [false, true] {
            let none = with(Filter::All, None, &[]);
            assert_eq!(none.kind(Filter::All, folded), 3);
            assert_eq!(none.kind(Filter::Links, folded), 1);
            assert_eq!(none.tag("work", folded), 1);
            assert_eq!(none.program("outlook.exe", folded), 1);
            // The tag Work: the kinds count only what has it.
            let work = with(Filter::Links, Some("WORK"), &[]);
            assert_eq!(work.kind(Filter::All, folded), 1);
            assert_eq!(work.kind(Filter::Text, folded), 1);
            assert_eq!(work.kind(Filter::Links, folded), 0, "chosen, still 0");
            // Links: the tag and the programs count only links.
            assert_eq!(work.tag("work", folded), 0);
            assert_eq!(work.program("chrome.exe", folded), 0, "not tagged");
            let links = with(Filter::Links, None, &[]);
            assert_eq!(links.program("chrome.exe", folded), 1);
            assert_eq!(links.program("teams.exe", folded), 0);
            assert_eq!(
                links.kind(Filter::Text, folded),
                2,
                "a kind ignores the kind chosen"
            );
            // Teams: the kinds and the tags count only its copies.
            let teams = with(Filter::All, None, &["teams.exe"]);
            assert_eq!(teams.kind(Filter::All, folded), 1);
            assert_eq!(teams.kind(Filter::Links, folded), 0);
            assert_eq!(teams.tag("work", folded), 0);
            assert_eq!(
                teams.program("outlook.exe", folded),
                1,
                "a program ignores the programs chosen"
            );
        }
    }

    /// Without search text the counts are of the whole history, each with
    /// the other filters chosen.
    #[test]
    fn filters_count_the_history_while_browsing() {
        let s = tagged_history();
        let outlook = Query {
            programs: vec!["outlook.exe".into()],
            sort: SortOrder::Recent,
            ..query("", None, SearchMode::Keyword)
        };
        let counts = counts(&s, &outlook);
        assert_eq!(counts.kind(Filter::All, false), 2);
        assert_eq!(counts.kind(Filter::Text, false), 2);
        assert_eq!(counts.kind(Filter::Links, false), 0);
        assert_eq!(counts.program("chrome.exe", false), 1);
        assert_eq!(counts.program("outlook.exe", false), 2);
        assert_eq!(counts.kind(Filter::All, true), 2, "nothing folds");
    }

    #[test]
    fn folded_counts_leave_out_the_weaker_matches() {
        let mut link = item(4, "rust total", 4);
        link.kind = Kind::Link;
        let items = vec![
            item(1, "invoice total", 1),
            item(2, "invoice", 2),
            item(3, "total", 3),
            link,
        ];
        let s = snapshot(items, vec![]);
        let q = query("invoice total", None, SearchMode::Keyword);
        let counts = counts(&s, &q);
        // One item has both words; the others only one.
        assert_eq!(counts.kind(Filter::All, true), 1);
        assert_eq!(counts.kind(Filter::All, false), 4);
        let shown = search(&s, &q).iter().filter(|h| !h.weak).count();
        assert_eq!(counts.kind(Filter::All, true), shown);
        // Folded, the filters count what is on screen: the link is not.
        assert_eq!(counts.kind(Filter::Links, true), 0);
        assert_eq!(counts.kind(Filter::Text, true), 1);
        let recent = Query {
            sort: SortOrder::Recent,
            ..q.clone()
        };
        let counts = super::counts(&s, &recent);
        assert_eq!(counts.kind(Filter::All, true), 4);
        // A list with only weaker matches doesn't fold: the link alone.
        let links = Query {
            filter: Filter::Links,
            ..q
        };
        assert_eq!(super::counts(&s, &links).kind(Filter::Links, true), 1);
        assert!(search(&s, &links).iter().all(|h| !h.weak));
    }

    #[test]
    fn the_searcher_answers_the_newest_request() {
        let searcher = Searcher::spawn(|| {});
        let s = snapshot(vec![item(1, "alpha", 1), item(2, "beta", 2)], vec![]);
        searcher.search(1, s.clone(), query("alpha", None, SearchMode::Keyword));
        searcher.search(2, s, query("beta", None, SearchMode::Keyword));
        let (hits, counts) = searcher
            .wait_for(2, Duration::from_secs(10))
            .expect("results within 10 s");
        assert_eq!(ids(&hits), vec![2]);
        assert_eq!(counts.kind(Filter::All, true), 1);
        assert!(
            searcher.results_for(1).is_none(),
            "older results never come back"
        );
    }

    #[test]
    fn parse_query_extracts_inline_filters_and_preserves_emails_and_hex() {
        let parsed = parse_query("is:img @code #work timeout");
        assert_eq!(parsed.filter, Some(Filter::Images));
        assert_eq!(parsed.app.as_deref(), Some("code"));
        assert_eq!(parsed.tag.as_deref(), Some("work"));
        assert_eq!(parsed.text, "timeout");
        assert_eq!(parsed.tokens.len(), 3);

        let email = parse_query("contact a@b.com #5865F2");
        assert_eq!(email.filter, None);
        assert_eq!(email.app, None);
        assert_eq!(email.tag, None);
        assert_eq!(email.text, "contact a@b.com #5865F2");

        assert_eq!(
            strip_inline_token("is:img @code timeout", "@code"),
            "is:img timeout"
        );
    }

    #[test]
    fn inline_filters_restrict_search_results() {
        let mut img = item(1, "invoice", 1);
        img.kind = Kind::Image;
        img.app = Some("Code.exe".into());
        img.tags = vec!["Finance".into()];
        let mut txt = item(2, "invoice", 2);
        txt.app = Some("chrome.exe".into());
        let s = snapshot(vec![img, txt], vec![]);
        assert_eq!(
            ids(&search(
                &s,
                &query("is:img @code #fin invoice", None, SearchMode::Keyword)
            )),
            vec![1]
        );
        assert_eq!(
            ids(&search(&s, &query("is:text", None, SearchMode::Keyword))),
            vec![2]
        );
    }

    #[test]
    fn fuzzy_search_matches_typos_and_exact_outranks_fuzzy() {
        let items = vec![
            item(1, "monthly reciept archive", 1),
            item(2, "monthly receipt archive", 2),
            item(3, "connection timeout error", 3),
            item(4, "hello world", 4),
            item(5, "grocery list", 5),
        ];
        let s = snapshot(items, vec![]);
        let hits = search(&s, &query("receipt", None, SearchMode::Keyword));
        assert_eq!(ids(&hits), vec![2, 1], "exact outranks fuzzy");

        let hits = search(&s, &query("conection", None, SearchMode::Keyword));
        assert_eq!(ids(&hits), vec![3]);

        assert_eq!(
            keyword_score("grocery list", "meeting", &["meeting"]),
            0.0,
            "unrelated words must not fuzzy-match"
        );
        assert_eq!(keyword_score("hello world", "time", &["time"]), 0.0);

        let ranges = find_words("Pay receipt now", &["reciept".into()]);
        assert_eq!(ranges, vec![(4, 11)]);

        // Arabic typo (transposed characters)
        assert!(keyword_score(&normalize("الفاتورة"), &normalize("الافتورة"), &["الافتورة"]) > 0.0);
    }

    #[test]
    fn search_and_counts_matches_separate_calls() {
        let mut a = item(1, "invoice receipt alpha", 1);
        a.tags = vec!["work".into()];
        a.app = Some("code.exe".into());
        let mut b = item(2, "https://example.com/invoice", 2);
        b.kind = Kind::Link;
        b.tags = vec!["fin".into()];
        let mut c = item(3, "reciept typo only", 3);
        c.app = Some("notepad.exe".into());
        let d = item(4, "semantic neighbor", 4);
        let s = snapshot(
            vec![a, b, c, d],
            vec![
                (1, Embedding::dense(vec![1.0, 0.0], 0)),
                (2, Embedding::dense(vec![0.8, 0.2], 0)),
                (3, Embedding::dense(vec![0.1, 0.9], 0)),
                (4, Embedding::dense(vec![0.95, 0.05], 0)),
            ],
        );
        let cases = [
            query("invoice", None, SearchMode::Keyword),
            Query {
                filter: Filter::Links,
                ..query("invoice", None, SearchMode::Keyword)
            },
            Query {
                tag: Some("work".into()),
                programs: vec!["code.exe".into()],
                ..query(
                    "invoice",
                    Some(Embedding::dense(vec![1.0, 0.0], 0)),
                    SearchMode::Hybrid,
                )
            },
            query("is:link invoice", None, SearchMode::Keyword),
            query("receipt", None, SearchMode::Keyword),
            query("", None, SearchMode::Keyword),
        ];
        for q in cases {
            let (hits, cnt) = search_and_counts(&s, &q);
            assert_eq!(ids(&hits), ids(&search(&s, &q)));
            assert_eq!(cnt, counts(&s, &q));
        }
    }
}
