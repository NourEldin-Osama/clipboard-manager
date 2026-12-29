//! Ctrl+V in any program pastes the newest copy cleaned, as the app's own
//! paste does (D130). The app holds Ctrl+V only while the newest copy is a
//! text the settings change. The first press gives Ctrl+V back to Windows,
//! puts the cleaned text on the clipboard and presses Ctrl+V again, so every
//! later press is the program's own and pastes the cleaned text too.

use super::*;

/// A longer text pastes as it was copied: cleaning it would hold the window
/// up for a moment at every copy.
const LONGEST_BYTES: usize = 1024 * 1024;

/// The newest copy, as another program put it on the clipboard, and as the
/// settings clean it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct CleanCopy {
    copied: String,
    cleaned: String,
}

impl CleanCopy {
    /// How the settings clean a new copy. None when they change nothing, for
    /// code, where a `#` or a space at the start means something, and for a
    /// copy with formatting that only has spaces around it: it keeps its
    /// formatting instead.
    fn of(cfg: &Config, content: &Captured, is_formatted: bool) -> Option<Self> {
        let Captured::Text(copied) = content else {
            return None;
        };
        if !cfg.clean_ctrl_v || copied.len() > LONGEST_BYTES || is_only_code(copied) {
            return None;
        }
        let text = copied.as_str().into();
        let item = Item::new(0, text_kind(copied), Origin::Clipboard, text);
        let cleaned = copied_text(cfg, &item)?;
        let has_marks = cleaned.trim() != copied.trim();
        (has_marks || !is_formatted).then(|| Self {
            copied: copied.clone(),
            cleaned,
        })
    }
}

/// Whether a text is code from its first line to its last. Markdown with
/// code in it is not.
fn is_only_code(text: &str) -> bool {
    let is_markdown = |line: &str| {
        let starts = ["```", "~~~", "## ", "### "];
        starts.iter().any(|start| line.starts_with(start))
            || line.contains("](http")
            || has_bold(line)
    };
    if text.lines().map(str::trim_start).any(is_markdown) {
        return false;
    }
    match crate::code_colors::language_label(text) {
        // A plain list with dashes reads as YAML too: names with values tell
        // them apart.
        Some("YAML") => text.lines().filter(|line| is_name_and_value(line)).count() > 1,
        language => language.is_some(),
    }
}

/// Words between two pairs of stars, as Markdown writes bold.
fn has_bold(line: &str) -> bool {
    let mut parts = line.split("**");
    let (_, bold, after) = (parts.next(), parts.next(), parts.next());
    after.is_some() && bold.is_some_and(|words| !words.is_empty() && words.trim() == words)
}

/// A line such as `name: value` or `name:`, with one word as the name.
fn is_name_and_value(line: &str) -> bool {
    let line = line.trim().trim_start_matches("- ");
    line.split_once(':').is_some_and(|(name, value)| {
        let is_word = |c: char| c.is_ascii_alphanumeric() || "_-.".contains(c);
        !name.is_empty() && name.chars().all(is_word) && !value.starts_with("//")
    })
}

impl App {
    /// A new copy is on the clipboard: Ctrl+V pastes it cleaned when the
    /// settings change it, and is the other programs' own otherwise.
    pub(super) fn clean_next_paste(&mut self, content: &Captured, is_formatted: bool) {
        self.leave_ctrl_v();
        let copy = CleanCopy::of(&self.cfg, content, is_formatted);
        if copy.is_some() && self.hold_ctrl_v(true) {
            self.clean_copy = copy;
        }
    }

    /// Gives Ctrl+V back to the other programs, and returns the copy it was
    /// held for.
    pub(super) fn leave_ctrl_v(&mut self) -> Option<CleanCopy> {
        let copy = self.clean_copy.take()?;
        self.hold_ctrl_v(false);
        Some(copy)
    }

    /// Pastes the newest copy cleaned when Ctrl+V was pressed. Runs in every
    /// frame, also while the window is hidden.
    pub(super) fn clean_paste_logic(&mut self) {
        let Some(target) = self.hotkey.ids.take_clean_press() else {
            return;
        };
        // First, so the press below reaches the program.
        let copy = self.leave_ctrl_v();
        let flags = self.flags.clone();
        self.background.run_apart(move || {
            // Another copy may have come since: it pastes as it is.
            let copy = copy.filter(|copy| {
                let is_there = |now: String| now == copy.copied;
                clipboard::current_text().is_some_and(is_there)
            });
            if let Some(copy) = copy {
                let written = write_clipboard(&flags, || clipboard::copy_text(&copy.cleaned));
                if written.is_err() {
                    log::warn!("cleaning the copy for Ctrl+V failed: it pastes as it was copied");
                }
            }
            if target != paste::NO_WINDOW && paste::is_out_of_reach(target) {
                return Done::PastedClean { is_blocked: true };
            }
            match paste::press_ctrl_v_again() {
                Ok(()) => Done::PastedClean { is_blocked: false },
                Err(e) => {
                    log::warn!("pressing Ctrl+V for the user failed: {e:#}");
                    Done::PasteFailed
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The settings with both ways to clean on, and Ctrl+V using them.
    fn cleaning() -> Config {
        Config {
            clean_ctrl_v: true,
            trim_copied_text: true,
            remove_copied_markdown: true,
            ..Config::default()
        }
    }

    fn cleaned(cfg: &Config, text: &str, is_formatted: bool) -> Option<String> {
        let content = Captured::Text(text.to_string());
        CleanCopy::of(cfg, &content, is_formatted).map(|copy| copy.cleaned)
    }

    #[test]
    fn ctrl_v_cleans_a_copy_as_the_settings_say() {
        let mut cfg = cleaning();
        let text = "## Plan\r\n- **First** step\r\n";
        assert_eq!(
            cleaned(&cfg, text, false).as_deref(),
            Some("Plan\r\nFirst step")
        );
        assert_eq!(
            cleaned(&cfg, "plain words", false),
            None,
            "nothing to clean"
        );
        cfg.clean_ctrl_v = false;
        assert_eq!(cleaned(&cfg, text, false), None, "the setting is off");
        let nothing_on = Config {
            clean_ctrl_v: true,
            ..Config::default()
        };
        assert_eq!(cleaned(&nothing_on, text, false), None);
    }

    #[test]
    fn a_picture_and_files_paste_as_they_are() {
        let picture = Captured::Image(image::RgbaImage::new(2, 2));
        let files = Captured::Files(vec![PathBuf::from("C:/a b.txt ")]);
        for content in [picture, files] {
            assert_eq!(CleanCopy::of(&cleaning(), &content, false), None);
        }
    }

    /// A paragraph copied from Word ends with a line break: taking it out
    /// would cost the paragraph its formatting.
    #[test]
    fn formatting_goes_only_when_marks_do() {
        let cfg = cleaning();
        assert_eq!(cleaned(&cfg, "A paragraph.\r\n", true), None);
        let trimmed = cleaned(&cfg, "A paragraph.\r\n", false);
        assert_eq!(trimmed.as_deref(), Some("A paragraph."));
        let without_marks = cleaned(&cfg, "A **bold** word", true);
        assert_eq!(without_marks.as_deref(), Some("A bold word"));
    }

    #[test]
    fn code_pastes_as_it_was_copied() {
        let cfg = cleaning();
        let python = "# Reads the file\nimport json\ndef read(path):\n    return None\n";
        let indented = "    let mut total = 0;\n    println!(\"{total}\");\n";
        let yaml = "# The service\nname: web\nports:\n  - 80\n";
        for code in [python, indented, yaml] {
            assert_eq!(cleaned(&cfg, code, false), None, "{code}");
        }
    }

    #[test]
    fn markdown_with_code_in_it_is_cleaned() {
        let cfg = cleaning();
        let answer = "**Run this:**\n```python\nimport json\ndef read():\n    # stays\n```";
        assert_eq!(
            cleaned(&cfg, answer, false).as_deref(),
            Some("Run this:\nimport json\ndef read():\n    # stays")
        );
        let list = "- milk\n- bread\n- eggs";
        assert_eq!(
            cleaned(&cfg, list, false).as_deref(),
            Some("milk\nbread\neggs")
        );
        let titled = "## Setup\nUse `import x` and then `def y`";
        assert_eq!(
            cleaned(&cfg, titled, false).as_deref(),
            Some("Setup\nUse import x and then def y")
        );
    }
}
