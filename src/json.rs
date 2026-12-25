//! JSON text laid out to read: a line for each value, two spaces deeper in
//! each bracket. Only the space between the values changes, so the names
//! keep their order and the numbers and texts stay letter for letter.

/// `text` laid out to read, or None when it is not a JSON object or list.
pub fn tidy(text: &str) -> Option<String> {
    let text = text.trim();
    if !text.starts_with(['{', '[']) {
        return None;
    }
    serde_json::from_str::<serde::de::IgnoredAny>(text).ok()?;
    let mut tidied = String::with_capacity(text.len() * 2);
    let mut depth = 0;
    let mut letters = text.chars().peekable();
    while let Some(letter) = letters.next() {
        match letter {
            letter if letter.is_ascii_whitespace() => {}
            '{' | '[' => {
                tidied.push(letter);
                while letters.next_if(char::is_ascii_whitespace).is_some() {}
                // Empty brackets stay on one line.
                if let Some(end) = letters.next_if(|next| matches!(next, '}' | ']')) {
                    tidied.push(end);
                } else {
                    depth += 1;
                    new_line(&mut tidied, depth);
                }
            }
            '}' | ']' => {
                depth -= 1;
                new_line(&mut tidied, depth);
                tidied.push(letter);
            }
            ',' => {
                tidied.push(letter);
                new_line(&mut tidied, depth);
            }
            ':' => tidied.push_str(": "),
            '"' => {
                tidied.push(letter);
                push_string(&mut tidied, &mut letters);
            }
            _ => tidied.push(letter),
        }
    }
    Some(tidied)
}

/// The rest of a string whose opening quote was read, as it is written.
fn push_string(tidied: &mut String, letters: &mut impl Iterator<Item = char>) {
    while let Some(letter) = letters.next() {
        tidied.push(letter);
        match letter {
            '"' => return,
            // The letter after it is the string's own, a quote too.
            '\\' => tidied.extend(letters.next()),
            _ => {}
        }
    }
}

fn new_line(tidied: &mut String, depth: usize) {
    tidied.push('\n');
    tidied.extend(std::iter::repeat_n("  ", depth));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lays_json_out_without_changing_its_values() {
        let text = r#" {"name":"orders, \"new\" {api}","big":12345678901234567890.10,
            "b":[1, 2,{"x":null}],"a":{ },"none":[]} "#;
        let expected = r#"{
  "name": "orders, \"new\" {api}",
  "big": 12345678901234567890.10,
  "b": [
    1,
    2,
    {
      "x": null
    }
  ],
  "a": {},
  "none": []
}"#;
        assert_eq!(tidy(text).as_deref(), Some(expected));
        assert_eq!(tidy(expected).as_deref(), Some(expected), "as it was");
    }

    #[test]
    fn leaves_everything_else_alone() {
        for text in [
            "",
            "Hello",
            "12",
            "\"a\"",
            "{ x }",
            "[1, 2",
            "{\"a\":1} and more",
        ] {
            assert_eq!(tidy(text), None, "{text:?}");
        }
    }
}
