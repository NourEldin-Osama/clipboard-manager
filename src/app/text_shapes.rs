//! The other shapes a text can be pasted in: capital or small letters, one
//! line, JSON laid out to read. The item itself stays as it is.

use super::icons::Icon;
use super::*;

/// A change to a text on its way out, for one copy or paste.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ClipTransform {
    Trim,
    StripMarkdown,
    UpperCase,
    LowerCase,
    OneLine,
    TidyJson,
}

impl ClipTransform {
    pub(super) fn icon(self) -> Icon {
        match self {
            ClipTransform::OneLine => Icon::List,
            ClipTransform::TidyJson => Icon::Code,
            _ => Icon::Text,
        }
    }

    /// The text in its new shape; empty when nothing is left of it.
    pub(super) fn apply(self, text: &str, marks: &crate::markdown::Marks) -> String {
        match self {
            ClipTransform::Trim => text.trim().to_string(),
            ClipTransform::StripMarkdown => crate::markdown::plain(text, marks),
            ClipTransform::UpperCase => text.to_uppercase(),
            ClipTransform::LowerCase => text.to_lowercase(),
            ClipTransform::OneLine => one_line(text),
            ClipTransform::TidyJson => crate::json::tidy(text).unwrap_or_default(),
        }
    }
}

/// One shape as the menu beside Paste offers it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct TextShape {
    pub(super) transform: ClipTransform,
    pub(super) name: String,
    /// How the text starts in this shape, or how long it gets.
    pub(super) preview: String,
}

/// The lines of `text` one after the other, without the empty ones.
fn one_line(text: &str) -> String {
    let lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    lines.collect::<Vec<_>>().join(" ")
}

/// The first letters of `text`, on one line.
fn start_of(text: &str) -> String {
    const LETTERS: usize = 12;
    let start: String = text.chars().take(200).collect();
    let start = one_line(&start);
    if start.chars().count() <= LETTERS {
        return start;
    }
    let cut: String = start.chars().take(LETTERS).collect();
    format!("{}…", cut.trim_end())
}

/// The shapes that would change `text`. JSON keeps its letters: other
/// capitals would break it.
fn shapes_of(text: &str) -> Vec<TextShape> {
    let mut shapes = Vec::new();
    let mut offer = |transform: ClipTransform, name: String, preview: String| {
        shapes.push(TextShape {
            transform,
            name,
            preview,
        });
    };
    if let Some(tidied) = crate::json::tidy(text) {
        if tidied != text.trim() {
            let count = tidied.lines().count();
            let preview = t!("item-shape-lines", count = count);
            offer(ClipTransform::TidyJson, t!("item-shape-json"), preview);
        }
    } else {
        let start: String = text.trim_start().chars().take(200).collect();
        if text.chars().any(|c| !c.to_uppercase().eq([c])) {
            let preview = start_of(&start.to_uppercase());
            offer(ClipTransform::UpperCase, t!("item-shape-upper"), preview);
        }
        if text.chars().any(|c| !c.to_lowercase().eq([c])) {
            let preview = start_of(&start.to_lowercase());
            offer(ClipTransform::LowerCase, t!("item-shape-lower"), preview);
        }
    }
    let joined = one_line(text);
    if text.trim().contains('\n') && !joined.is_empty() {
        let preview = start_of(&joined);
        offer(ClipTransform::OneLine, t!("item-shape-one-line"), preview);
    }
    shapes
}

/// A longer text is offered in no other shape: looking for them would hold
/// the window up when it is selected.
const LONGEST_BYTES: usize = 512 * 1024;

impl App {
    /// The shapes the menu beside Paste offers for `it`, kept while it is
    /// the one shown.
    pub(super) fn text_shapes(&mut self, it: &Item) -> Vec<TextShape> {
        if it.kind != Kind::Text || it.text.len() > LONGEST_BYTES {
            return Vec::new();
        }
        let kept = self.shapes.as_ref();
        if let Some((_, shapes)) = kept.filter(|(text, _)| Arc::ptr_eq(text, &it.text)) {
            return shapes.clone();
        }
        let shapes = shapes_of(&it.text);
        self.shapes = Some((it.text.clone(), shapes.clone()));
        shapes
    }

    /// Copies or pastes the text of an item in another shape.
    pub(super) fn copy_transformed(&mut self, id: u64, paste: Paste, transform: ClipTransform) {
        let Some(mut item) = self.library.get(id).cloned() else {
            return;
        };
        let transformed = transform.apply(&item.text, &self.cfg.markdown_marks);
        if transformed.is_empty() {
            return;
        }
        item.text = transformed.into();
        item.formatted = false;
        let flags = self.flags.clone();
        let store = self.library.store().clone();
        self.background.run(move || {
            let result =
                write_clipboard(&flags, || clipboard::copy_item(&item, &store.images, None));
            Done::Copied { id, paste, result }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offered(text: &str) -> Vec<(ClipTransform, String)> {
        let shapes = shapes_of(text).into_iter();
        shapes.map(|s| (s.transform, s.preview)).collect()
    }

    fn applied(transform: ClipTransform, text: &str) -> String {
        transform.apply(text, &crate::markdown::Marks::default())
    }

    #[test]
    fn only_shapes_that_change_the_text_are_offered() {
        use ClipTransform::*;
        let own = |list: &[(ClipTransform, &str)]| -> Vec<(ClipTransform, String)> {
            list.iter().map(|(t, p)| (*t, p.to_string())).collect()
        };
        assert_eq!(
            offered("Can you send me the budget?"),
            own(&[(UpperCase, "CAN YOU SEND…"), (LowerCase, "can you send…")])
        );
        assert_eq!(offered("OK 12"), own(&[(LowerCase, "ok 12")]));
        assert_eq!(offered("صباح الخير"), []);
        assert_eq!(offered("12\n\n  34 "), own(&[(OneLine, "12 34")]));
        // JSON: laid out, or on one line, never in other letters.
        let lines = t!("item-shape-lines", count = 4);
        assert_eq!(offered("{\"a\":1,\"B\":2}"), own(&[(TidyJson, &lines)]));
        let tidied = applied(TidyJson, "{\"a\":1,\"B\":2}");
        assert_eq!(tidied, "{\n  \"a\": 1,\n  \"B\": 2\n}");
        assert_eq!(offered(&tidied), own(&[(OneLine, "{ \"a\": 1, \"B…")]));
    }

    #[test]
    fn a_text_goes_out_in_its_shape() {
        use ClipTransform::*;
        let text = "  First line\r\n\r\n\tSecond Line  ";
        assert_eq!(applied(OneLine, text), "First line Second Line");
        assert_eq!(applied(UpperCase, "Straße é"), "STRASSE É");
        assert_eq!(applied(LowerCase, "ABC"), "abc");
        assert_eq!(applied(TidyJson, "not JSON"), "");
    }
}
