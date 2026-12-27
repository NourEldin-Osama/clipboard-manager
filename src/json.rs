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
                    if depth > MAX_JSON_DEPTH {
                        return None;
                    }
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

/// `text` compacted to one line, or None when it is not a JSON object or
/// list. Keeps strings, numbers and key order verbatim.
pub fn minify(text: &str) -> Option<String> {
    let text = text.trim();
    if !text.starts_with(['{', '[']) {
        return None;
    }
    serde_json::from_str::<serde::de::IgnoredAny>(text).ok()?;
    let mut out = String::with_capacity(text.len());
    let mut letters = text.chars();
    while let Some(letter) = letters.next() {
        match letter {
            letter if letter.is_ascii_whitespace() => {}
            '"' => {
                out.push(letter);
                push_string(&mut out, &mut letters);
            }
            _ => out.push(letter),
        }
    }
    Some(out)
}

/// `text` converted from a JSON object or array into readable YAML, or None
/// when it is not a JSON object or array. Preserves original key order,
/// duplicate keys, and exact numeric literals without float rounding.
pub fn to_yaml(text: &str) -> Option<String> {
    let trimmed = text.trim();
    if !trimmed.starts_with(['{', '[']) {
        return None;
    }
    serde_json::from_str::<serde::de::IgnoredAny>(trimmed).ok()?;
    let mut parser = JsonScanner::new(trimmed);
    let node = parser.parse_value(0)?;
    let mut out = String::new();
    write_yaml_node(&node, 0, &mut out);
    Some(out.trim_end().to_string())
}

enum JsonNode {
    Null,
    Bool(bool),
    RawNumber(String),
    Str(String),
    Array(Vec<JsonNode>),
    Object(Vec<(String, JsonNode)>),
}

struct JsonScanner<'a> {
    src: &'a str,
    pos: usize,
}

const MAX_JSON_DEPTH: usize = 128;

impl<'a> JsonScanner<'a> {
    fn new(src: &'a str) -> Self {
        Self { src, pos: 0 }
    }

    fn rest(&self) -> &'a str {
        &self.src[self.pos..]
    }

    fn skip_ws(&mut self) {
        while let Some(b) = self.rest().as_bytes().first() {
            if b.is_ascii_whitespace() {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip_ws();
        self.rest().as_bytes().first().copied()
    }

    fn parse_value(&mut self, depth: usize) -> Option<JsonNode> {
        if depth > MAX_JSON_DEPTH {
            return None;
        }
        match self.peek()? {
            b'{' => self.parse_object(depth + 1),
            b'[' => self.parse_array(depth + 1),
            b'"' => Some(JsonNode::Str(self.parse_string()?)),
            b't' => {
                self.pos += 4;
                Some(JsonNode::Bool(true))
            }
            b'f' => {
                self.pos += 5;
                Some(JsonNode::Bool(false))
            }
            b'n' => {
                self.pos += 4;
                Some(JsonNode::Null)
            }
            _ => Some(JsonNode::RawNumber(self.parse_number()?)),
        }
    }

    fn parse_string(&mut self) -> Option<String> {
        self.skip_ws();
        let start = self.pos;
        let bytes = self.src.as_bytes();
        if *bytes.get(self.pos)? != b'"' {
            return None;
        }
        self.pos += 1;
        while self.pos < bytes.len() {
            match bytes[self.pos] {
                b'\\' => self.pos += 2,
                b'"' => {
                    self.pos += 1;
                    return serde_json::from_str::<String>(&self.src[start..self.pos]).ok();
                }
                _ => self.pos += 1,
            }
        }
        None
    }

    fn parse_number(&mut self) -> Option<String> {
        self.skip_ws();
        let start = self.pos;
        let bytes = self.src.as_bytes();
        while self.pos < bytes.len()
            && !matches!(
                bytes[self.pos],
                b',' | b'}' | b']' | b' ' | b'\n' | b'\r' | b'\t'
            )
        {
            self.pos += 1;
        }
        (self.pos > start).then(|| self.src[start..self.pos].to_string())
    }

    fn parse_array(&mut self, depth: usize) -> Option<JsonNode> {
        self.skip_ws();
        self.pos += 1; // '['
        let mut items = Vec::new();
        if self.peek()? == b']' {
            self.pos += 1;
            return Some(JsonNode::Array(items));
        }
        loop {
            items.push(self.parse_value(depth)?);
            match self.peek()? {
                b',' => self.pos += 1,
                b']' => {
                    self.pos += 1;
                    return Some(JsonNode::Array(items));
                }
                _ => return None,
            }
        }
    }

    fn parse_object(&mut self, depth: usize) -> Option<JsonNode> {
        self.skip_ws();
        self.pos += 1; // '{'
        let mut entries = Vec::new();
        if self.peek()? == b'}' {
            self.pos += 1;
            return Some(JsonNode::Object(entries));
        }
        loop {
            let key = self.parse_string()?;
            if self.peek()? != b':' {
                return None;
            }
            self.pos += 1;
            let val = self.parse_value(depth)?;
            entries.push((key, val));
            match self.peek()? {
                b',' => self.pos += 1,
                b'}' => {
                    self.pos += 1;
                    return Some(JsonNode::Object(entries));
                }
                _ => return None,
            }
        }
    }
}

fn write_yaml_node(node: &JsonNode, indent: usize, out: &mut String) {
    let pad = "  ".repeat(indent);
    match node {
        JsonNode::Null => out.push_str("null"),
        JsonNode::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        JsonNode::RawNumber(n) => out.push_str(n),
        JsonNode::Str(s) => write_yaml_string(s, out),
        JsonNode::Array(items) => {
            if items.is_empty() {
                out.push_str("[]");
                return;
            }
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push('\n');
                    out.push_str(&pad);
                }
                out.push_str("- ");
                match item {
                    JsonNode::Object(map) if !map.is_empty() => {
                        write_yaml_object(map, indent + 1, out);
                    }
                    JsonNode::Array(nested) if !nested.is_empty() => {
                        out.push('\n');
                        out.push_str(&"  ".repeat(indent + 1));
                        write_yaml_node(item, indent + 1, out);
                    }
                    _ => write_yaml_node(item, indent + 1, out),
                }
            }
        }
        JsonNode::Object(map) => {
            if map.is_empty() {
                out.push_str("{}");
                return;
            }
            write_yaml_object(map, indent, out);
        }
    }
}

fn write_yaml_object(map: &[(String, JsonNode)], indent: usize, out: &mut String) {
    let pad = "  ".repeat(indent);
    for (i, (k, v)) in map.iter().enumerate() {
        if i > 0 {
            out.push('\n');
            out.push_str(&pad);
        }
        write_yaml_string(k, out);
        match v {
            JsonNode::Object(child) if !child.is_empty() => {
                out.push_str(":\n");
                out.push_str(&"  ".repeat(indent + 1));
                write_yaml_node(v, indent + 1, out);
            }
            JsonNode::Array(child) if !child.is_empty() => {
                out.push_str(":\n");
                out.push_str(&"  ".repeat(indent + 1));
                write_yaml_node(v, indent + 1, out);
            }
            _ => {
                out.push_str(": ");
                write_yaml_node(v, indent + 1, out);
            }
        }
    }
}

/// Whether a YAML 1.1/1.2 parser could misinterpret `s` as a non-string
/// scalar (bool, null, number, hex/octal/binary/underscore int, date/time,
/// infinity/NaN) or syntax token.
fn yaml_needs_quotes(s: &str) -> bool {
    if s.is_empty()
        || s != s.trim()
        || s.chars().any(char::is_control)
        || s.contains([
            ':', '#', '\n', '\r', '\t', '"', '\'', '{', '}', '[', ']', ',', '\\',
        ])
        || s.starts_with(['-', '?', '*', '&', '!', '|', '>', '%', '@', '`', '+'])
        || matches!(s, "<<" | "=")
    {
        return true;
    }
    let lower = s.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "true"
            | "false"
            | "null"
            | "yes"
            | "no"
            | "on"
            | "off"
            | "y"
            | "n"
            | "~"
            | ".inf"
            | "-.inf"
            | "+.inf"
            | ".nan"
            | "nan"
            | "inf"
    ) {
        return true;
    }
    // Hex, octal, binary, or underscore-separated numbers (e.g. 0x1F, 0o77, 1_000)
    if lower.starts_with("0x") || lower.starts_with("0o") || lower.starts_with("0b") {
        return true;
    }
    let stripped_underscores = s.replace('_', "");
    if stripped_underscores.parse::<f64>().is_ok() {
        return true;
    }
    // ISO-8601 date prefix YYYY-MM-DD
    let bytes = s.as_bytes();
    bytes.len() >= 10
        && bytes[0..4].iter().all(u8::is_ascii_digit)
        && bytes[4] == b'-'
        && bytes[5..7].iter().all(u8::is_ascii_digit)
        && bytes[7] == b'-'
        && bytes[8..10].iter().all(u8::is_ascii_digit)
}

fn write_yaml_string(s: &str, out: &mut String) {
    if yaml_needs_quotes(s) {
        out.push_str(&serde_json::to_string(s).unwrap_or_else(|_| format!("\"{s}\"")));
    } else {
        out.push_str(s);
    }
}

/// Escapes `text` as a JSON string literal (`"..."`).
pub fn escape_string(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_else(|_| format!("\"{text}\""))
}

/// Whether `s` contains a Windows drive or UNC path (e.g. `C:\new\table`,
/// `cd C:\new\table`, or `\\server\share`) whose backslashes should not be
/// misread as JSON string escapes. Requires that the drive letter is not
/// preceded by a letter or digit so `Error:\nline` or `Name:\tNour` still work.
fn contains_windows_path(s: &str) -> bool {
    if s.contains("\\\\") {
        return true;
    }
    let bytes = s.as_bytes();
    for i in 0..bytes.len().saturating_sub(2) {
        if bytes[i].is_ascii_alphabetic()
            && bytes[i + 1] == b':'
            && bytes[i + 2] == b'\\'
            && (i == 0 || !bytes[i - 1].is_ascii_alphanumeric())
        {
            return true;
        }
    }
    false
}

/// Unescapes a JSON string literal (`"hello\\nworld"`) or raw escaped text
/// containing `\\n`, `\\t`, `\\"`, `\\\\`, returning `None` when nothing
/// changes or the escapes are invalid.
pub fn unescape_string(text: &str) -> Option<String> {
    let trimmed = text.trim();
    if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        if let Ok(decoded) = serde_json::from_str::<String>(trimmed) {
            if decoded != trimmed {
                return Some(decoded);
            }
        }
    }
    if contains_windows_path(trimmed) {
        return None;
    }
    if trimmed.contains("\\n")
        || trimmed.contains("\\t")
        || trimmed.contains("\\r")
        || trimmed.contains("\\\"")
        || trimmed.contains("\\u")
    {
        let wrapped = format!(
            "\"{}\"",
            trimmed.replace('"', "\\\"").replace("\\\\\"", "\\\"")
        );
        if let Ok(decoded) = serde_json::from_str::<String>(&wrapped) {
            if decoded != trimmed {
                return Some(decoded);
            }
        }
    }
    None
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

    #[test]
    fn minifies_and_converts_json_to_yaml_and_escapes() {
        let pretty = "{\n  \"name\": \"nour\",\n  \"tags\": [\n    \"api\",\n    \"dev\"\n  ]\n}";
        assert_eq!(
            minify(pretty).as_deref(),
            Some("{\"name\":\"nour\",\"tags\":[\"api\",\"dev\"]}")
        );
        let yaml = to_yaml(pretty).expect("yaml");
        assert!(yaml.contains("name: nour"));
        assert!(yaml.contains("- api"));
        assert_eq!(escape_string("a\n\"b\""), "\"a\\n\\\"b\\\"\"");
        assert_eq!(
            unescape_string("\"a\\n\\\"b\\\"\"").as_deref(),
            Some("a\n\"b\"")
        );
    }

    #[test]
    fn yaml_keeps_key_order_big_integers_and_quotes_ambiguous_strings() {
        let input = r#"{"z":12345678901234567890123,"a":"off","date":"2024-01-01","hex":"0x1F","num":"1_000"}"#;
        let yaml = to_yaml(input).expect("yaml");
        let lines: Vec<&str> = yaml.lines().collect();
        assert_eq!(lines[0], "z: 12345678901234567890123");
        assert_eq!(lines[1], "a: \"off\"");
        assert_eq!(lines[2], "date: \"2024-01-01\"");
        assert_eq!(lines[3], "hex: \"0x1F\"");
        assert_eq!(lines[4], "num: \"1_000\"");
    }

    #[test]
    fn to_yaml_rejects_deeply_nested_json_without_stack_overflow() {
        let deep = format!("{}{}", "[".repeat(5_000), "]".repeat(5_000));
        assert_eq!(to_yaml(&deep), None);
        assert_eq!(tidy(&deep), None);
    }

    #[test]
    fn yaml_quotes_merge_key_equals_and_control_chars() {
        let input = "{\"key\":\"=\",\"<<\":\"merge\",\"ctrl\":\"a\\u0007b\"}";
        let yaml = to_yaml(input).expect("yaml");
        let lines: Vec<&str> = yaml.lines().collect();
        assert_eq!(lines[0], "key: \"=\"");
        assert_eq!(lines[1], "\"<<\": merge");
        assert_eq!(lines[2], "ctrl: \"a\\u0007b\"");
    }

    #[test]
    fn unescape_rejects_embedded_windows_paths_but_allows_colon_escapes() {
        assert_eq!(unescape_string(r"cd C:\new\table"), None);
        assert_eq!(unescape_string(r"C:\new\table"), None);
        assert_eq!(unescape_string(r"\\server\new\table"), None);
        assert_eq!(
            unescape_string(r"Error:\nline two").as_deref(),
            Some("Error:\nline two")
        );
        assert_eq!(
            unescape_string(r"Name:\tNour").as_deref(),
            Some("Name:\tNour")
        );
    }
}
