//! Extra keyboard-first power transforms & helpers for `text_shapes`:
//! line/list tools, SHA-256, UUID/ULID inspector, Cron explainer, cURL -> JSON,
//! CSV/TSV -> Markdown/JSON tables, secret redaction, URL path/cURL/defang/refang,
//! image border trimming, WSL path conversion, editor launch, and file hash/meta.

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use base64::Engine;
use sha2::{Digest, Sha256};

use super::line_ending;
use crate::i18n::t;

/// Maximum file size hashed by `file_sha256_hex` (64 MB) so background hashing
/// stays responsive even on accidentally selected huge installers.
const MAX_HASH_FILE_BYTES: u64 = 64 * 1024 * 1024;

// ----- Lines & Lists ----------------------------------------------------------

pub(super) fn numbered_list(text: &str) -> String {
    let sep = line_ending(text);
    let mut n = 0usize;
    text.lines()
        .filter_map(|l| {
            let trimmed = l.trim();
            if trimmed.is_empty() {
                return None;
            }
            n += 1;
            let clean = trimmed
                .strip_prefix("- ")
                .or_else(|| trimmed.strip_prefix("* "))
                .or_else(|| trimmed.strip_prefix("• "))
                .unwrap_or_else(|| strip_leading_number(trimmed));
            Some(format!("{n}. {clean}"))
        })
        .collect::<Vec<_>>()
        .join(sep)
}

fn strip_leading_number(s: &str) -> &str {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i > 0 && i + 1 < bytes.len() && matches!(bytes[i], b'.' | b')') && bytes[i + 1] == b' ' {
        &s[i + 2..]
    } else {
        s
    }
}

pub(super) fn join_comma(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

pub(super) fn quote_lines(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|l| serde_json::to_string(l).unwrap_or_else(|_| format!("\"{l}\"")))
        .collect::<Vec<_>>()
        .join(", ")
}

pub(super) fn reverse_lines(text: &str) -> String {
    let sep = line_ending(text);
    let mut lines: Vec<&str> = text.lines().collect();
    lines.reverse();
    lines.join(sep)
}

/// Counts occurrences of each non-empty trimmed line, sorted by descending
/// frequency (ties broken by first-seen order).
pub(super) fn count_duplicates(text: &str) -> String {
    let sep = line_ending(text);
    let mut order: Vec<&str> = Vec::new();
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let entry = counts.entry(line).or_insert_with(|| {
            order.push(line);
            0
        });
        *entry += 1;
    }
    order.sort_by(|a, b| counts[b].cmp(&counts[a]));
    order
        .into_iter()
        .map(|line| format!("{}× {line}", counts[line]))
        .collect::<Vec<_>>()
        .join(sep)
}

// ----- Hashing & IDs ----------------------------------------------------------

pub(super) fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut hex = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{b:02x}");
    }
    hex
}

/// Inspects a canonical UUID (`8-4-4-4-12`) or 26-char Crockford Base32 ULID,
/// returning version + UTC timestamp (for UUIDv7 / ULID).
pub(super) fn inspect_uuid_or_ulid(text: &str) -> Option<String> {
    let s = text.trim();
    if s.len() == 36 {
        let bytes = s.as_bytes();
        let dashes =
            bytes[8] == b'-' && bytes[13] == b'-' && bytes[18] == b'-' && bytes[23] == b'-';
        if dashes {
            let hex: String = s.chars().filter(|&c| c != '-').collect();
            if hex.len() == 32 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                let version = u8::from_str_radix(&hex[12..13], 16).ok()?;
                let variant_nib = u8::from_str_radix(&hex[16..17], 16).ok()?;
                let variant = if (variant_nib & 0x8) == 0 {
                    "NCS"
                } else if (variant_nib & 0xC) == 0x8 {
                    "RFC 4122"
                } else if (variant_nib & 0xE) == 0xC {
                    "Microsoft"
                } else {
                    "Reserved"
                };
                if version == 7 {
                    let ms = i64::from_str_radix(&hex[0..12], 16).ok()?;
                    if let Some(dt) = chrono::DateTime::from_timestamp_millis(ms) {
                        return Some(format!(
                            "UUID v7 ({variant}) · {}",
                            dt.format("%Y-%m-%d %H:%M:%S.%3f UTC")
                        ));
                    }
                }
                if (1..=8).contains(&version) {
                    return Some(format!("UUID v{version} ({variant})"));
                }
            }
        }
    }
    // 26-char Crockford Base32 ULID (first char must be 0..=7 so timestamp fits 48 bits).
    if s.len() == 26 && s.is_ascii() {
        let first = s.as_bytes()[0];
        if (b'0'..=b'7').contains(&first) && s.bytes().all(|b| crockford_val(b).is_some()) {
            let mut ts: u64 = 0;
            for &b in &s.as_bytes()[..10] {
                ts = (ts << 5) | u64::from(crockford_val(b)?);
            }
            if let Some(dt) = chrono::DateTime::from_timestamp_millis(ts as i64) {
                let year = dt.format("%Y").to_string().parse::<i32>().unwrap_or(0);
                if (1970..=2200).contains(&year) {
                    return Some(format!("ULID · {}", dt.format("%Y-%m-%d %H:%M:%S.%3f UTC")));
                }
            }
        }
    }
    None
}

fn crockford_val(b: u8) -> Option<u8> {
    let c = b.to_ascii_uppercase();
    Some(match c {
        b'0'..=b'9' => c - b'0',
        b'A'..=b'H' => 10 + (c - b'A'),
        b'J' | b'K' => 18 + (c - b'J'),
        b'M' | b'N' => 20 + (c - b'M'),
        b'P'..=b'T' => 22 + (c - b'P'),
        b'V'..=b'Z' => 27 + (c - b'V'),
        _ => return None,
    })
}

// ----- Cron Expression Explainer ----------------------------------------------

/// Explains a standard 5-field cron expression (`min hour dom month dow`) in
/// readable English/Arabic-friendly form. Returns `None` for non-cron text.
pub(super) fn explain_cron(text: &str) -> Option<String> {
    let s = text.trim();
    if s.contains('\n') || s.len() > 64 {
        return None;
    }
    let parts: Vec<&str> = s.split_whitespace().collect();
    if parts.len() != 5 {
        return None;
    }
    // Every field must use valid cron syntax, and at least one field must
    // contain `*` or `/` so 5 plain numbers like `1 2 3 4 5` don't false-match.
    let has_cron_symbol = parts.iter().any(|p| p.contains(['*', '/']));
    if !has_cron_symbol {
        return None;
    }
    let dow_upper = parts[4].to_ascii_uppercase();
    let dow_norm = normalize_cron_dow(&dow_upper);
    let normalized = [parts[0], parts[1], parts[2], parts[3], dow_norm.as_str()];
    let ranges = [(0u32, 59), (0, 23), (1, 31), (1, 12), (0, 7)];
    for (&field, (min_v, max_v)) in normalized.iter().zip(ranges) {
        if !valid_cron_field(field, min_v, max_v) {
            return None;
        }
    }
    let (min, hour, dom, month, dow) = (
        normalized[0],
        normalized[1],
        normalized[2],
        normalized[3],
        normalized[4],
    );
    if normalized == ["*", "*", "*", "*", "*"] {
        return Some("Every minute".into());
    }
    if let Some(step) = min.strip_prefix("*/") {
        if hour == "*" && dom == "*" && month == "*" && dow == "*" {
            return Some(format!("Every {step} minutes"));
        }
    }
    if let Some(step) = hour.strip_prefix("*/") {
        if min == "0" && dom == "*" && month == "*" && dow == "*" {
            return Some(format!("Every {step} hours"));
        }
    }
    let mut segs: Vec<String> = Vec::new();
    if let (Ok(h), Ok(m)) = (hour.parse::<u32>(), min.parse::<u32>()) {
        segs.push(format!("At {h:02}:{m:02}"));
    } else {
        if min != "*" {
            segs.push(format!("minute {min}"));
        }
        if hour != "*" {
            segs.push(format!("hour {hour}"));
        }
    }
    if dom != "*" && dow != "*" {
        segs.push(format!("on day {dom} of month or {}", format_cron_dow(dow)));
    } else {
        if dom != "*" {
            segs.push(format!("day {dom} of month"));
        }
        if dow != "*" {
            segs.push(format!("on {}", format_cron_dow(dow)));
        }
    }
    if month != "*" {
        segs.push(format!("month {month}"));
    }
    if segs.is_empty() {
        return Some("Every minute".into());
    }
    Some(segs.join(", "))
}

fn normalize_cron_dow(s: &str) -> String {
    s.replace("SUN", "0")
        .replace("MON", "1")
        .replace("TUE", "2")
        .replace("WED", "3")
        .replace("THU", "4")
        .replace("FRI", "5")
        .replace("SAT", "6")
}

fn format_cron_dow(dow: &str) -> String {
    match dow {
        "1-5" => "Mon–Fri".to_string(),
        "0,6" | "6,0" | "6-7" => "Sat–Sun".to_string(),
        "0" | "7" => "Sunday".to_string(),
        "1" => "Monday".to_string(),
        "2" => "Tuesday".to_string(),
        "3" => "Wednesday".to_string(),
        "4" => "Thursday".to_string(),
        "5" => "Friday".to_string(),
        "6" => "Saturday".to_string(),
        other => format!("weekday {other}"),
    }
}

fn valid_cron_field(field: &str, min_v: u32, max_v: u32) -> bool {
    if field.is_empty() {
        return false;
    }
    for part in field.split(',') {
        if part.is_empty() {
            return false;
        }
        let (base, step) = match part.split_once('/') {
            Some((b, st)) => (b, Some(st)),
            None => (part, None),
        };
        if let Some(st) = step {
            let Ok(v) = st.parse::<u32>() else {
                return false;
            };
            if v == 0 || v > max_v {
                return false;
            }
        }
        if base == "*" {
            continue;
        }
        if let Some((a, b)) = base.split_once('-') {
            let (Ok(va), Ok(vb)) = (a.parse::<u32>(), b.parse::<u32>()) else {
                return false;
            };
            if va < min_v || vb > max_v || va > vb {
                return false;
            }
        } else {
            let Ok(v) = base.parse::<u32>() else {
                return false;
            };
            if v < min_v || v > max_v {
                return false;
            }
        }
    }
    true
}

// ----- cURL -> JSON -----------------------------------------------------------

/// Parses a `curl ...` command into a structured pretty JSON object containing
/// `method`, `url`, `headers`, and optional `body`. Returns `None` if an
/// unsupported flag (such as `-F`/`--form` or `-T`/`--upload-file`) is used so
/// it never silently drops important request parts.
pub(super) fn curl_to_json(text: &str) -> Option<String> {
    let trimmed = text.trim();
    if !(trimmed.starts_with("curl ")
        || trimmed.starts_with("curl\t")
        || trimmed.starts_with("curl\n"))
    {
        return None;
    }
    let joined = trimmed.replace("\\\r\n", " ").replace("\\\n", " ");
    let tokens = shell_split(&joined);
    if tokens.first().map(String::as_str) != Some("curl") {
        return None;
    }
    let mut method: Option<String> = None;
    let mut url: Option<String> = None;
    let mut headers: Vec<(String, String)> = Vec::new();
    let mut data_parts: Vec<String> = Vec::new();
    let mut get_mode = false;

    let mut i = 1;
    while i < tokens.len() {
        let tok = tokens[i].as_str();
        if matches!(
            tok,
            "-F" | "--form" | "--form-string" | "-T" | "--upload-file"
        ) || tok.starts_with("--form=")
            || tok.starts_with("--upload-file=")
        {
            return None;
        }
        if tok == "-X" || tok == "--request" {
            method = Some(tokens.get(i + 1)?.to_ascii_uppercase());
            i += 2;
        } else if let Some(m) = tok
            .strip_prefix("-X")
            .or_else(|| tok.strip_prefix("--request="))
            .filter(|s| !s.is_empty())
        {
            method = Some(m.to_ascii_uppercase());
            i += 1;
        } else if matches!(tok, "-I" | "--head") {
            method = Some("HEAD".into());
            i += 1;
        } else if matches!(tok, "-G" | "--get") {
            get_mode = true;
            i += 1;
        } else if tok == "-H" || tok == "--header" {
            let h = tokens.get(i + 1)?;
            if let Some((k, v)) = h.split_once(':') {
                headers.push((k.trim().to_string(), v.trim().to_string()));
            }
            i += 2;
        } else if let Some(h) = tok.strip_prefix("--header=") {
            if let Some((k, v)) = h.split_once(':') {
                headers.push((k.trim().to_string(), v.trim().to_string()));
            }
            i += 1;
        } else if matches!(
            tok,
            "-d" | "--data" | "--data-raw" | "--data-binary" | "--data-urlencode"
        ) {
            data_parts.push(tokens.get(i + 1)?.clone());
            i += 2;
        } else if let Some(d) = tok
            .strip_prefix("--data=")
            .or_else(|| tok.strip_prefix("--data-raw="))
            .or_else(|| tok.strip_prefix("--data-binary="))
            .or_else(|| tok.strip_prefix("--data-urlencode="))
        {
            data_parts.push(d.to_string());
            i += 1;
        } else if tok == "--json" {
            data_parts.push(tokens.get(i + 1)?.clone());
            headers.push(("Content-Type".into(), "application/json".into()));
            headers.push(("Accept".into(), "application/json".into()));
            i += 2;
        } else if let Some(d) = tok.strip_prefix("--json=") {
            data_parts.push(d.to_string());
            headers.push(("Content-Type".into(), "application/json".into()));
            headers.push(("Accept".into(), "application/json".into()));
            i += 1;
        } else if tok == "-u" || tok == "--user" {
            let creds = tokens.get(i + 1)?;
            let encoded = base64::engine::general_purpose::STANDARD.encode(creds);
            headers.push(("Authorization".into(), format!("Basic {encoded}")));
            i += 2;
        } else if let Some(creds) = tok.strip_prefix("--user=") {
            let encoded = base64::engine::general_purpose::STANDARD.encode(creds);
            headers.push(("Authorization".into(), format!("Basic {encoded}")));
            i += 1;
        } else if tok == "--url" {
            url = Some(tokens.get(i + 1)?.clone());
            i += 2;
        } else if let Some(u) = tok.strip_prefix("--url=") {
            url = Some(u.to_string());
            i += 1;
        } else if matches!(
            tok,
            "-o" | "--output"
                | "-A"
                | "--user-agent"
                | "-e"
                | "--referer"
                | "-b"
                | "--cookie"
                | "-c"
                | "--cookie-jar"
                | "-x"
                | "--proxy"
                | "--resolve"
                | "--connect-timeout"
                | "-m"
                | "--max-time"
                | "--cacert"
                | "--cert"
                | "--key"
        ) {
            i += 2;
        } else if tok.starts_with("http://") || tok.starts_with("https://") {
            if url.is_none() {
                url = Some(tok.to_string());
            }
            i += 1;
        } else {
            i += 1;
        }
    }
    let mut url = url?;
    let has_data = !data_parts.is_empty();
    let combined_data = has_data.then(|| data_parts.join("&"));
    let body = if get_mode {
        if let Some(q) = combined_data.filter(|q| !q.is_empty()) {
            let joiner = if url.contains('?') { '&' } else { '?' };
            url.push(joiner);
            url.push_str(&q);
        }
        None
    } else {
        combined_data
    };
    let method = method.unwrap_or_else(|| {
        if get_mode {
            "GET"
        } else if has_data {
            "POST"
        } else {
            "GET"
        }
        .into()
    });
    let mut map = serde_json::Map::new();
    map.insert("method".into(), serde_json::Value::String(method));
    map.insert("url".into(), serde_json::Value::String(url));
    if !headers.is_empty() {
        let mut hmap = serde_json::Map::new();
        for (k, v) in headers {
            hmap.insert(k, serde_json::Value::String(v));
        }
        map.insert("headers".into(), serde_json::Value::Object(hmap));
    }
    if let Some(b) = body {
        let parsed =
            serde_json::from_str::<serde_json::Value>(&b).unwrap_or(serde_json::Value::String(b));
        map.insert("body".into(), parsed);
    }
    serde_json::to_string_pretty(&serde_json::Value::Object(map)).ok()
}

fn shell_split(s: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut cur = String::new();
    let mut has_token = false;
    let mut chars = s.chars().peekable();
    let mut in_single = false;
    let mut in_double = false;
    while let Some(c) = chars.next() {
        match c {
            '\'' if !in_double => {
                in_single = !in_single;
                has_token = true;
            }
            '"' if !in_single => {
                in_double = !in_double;
                has_token = true;
            }
            '\\' if in_double => {
                if let Some(&next) = chars.peek() {
                    if matches!(next, '$' | '`' | '"' | '\\' | '\n') {
                        chars.next();
                        if next != '\n' {
                            cur.push(next);
                        }
                    } else {
                        cur.push('\\');
                    }
                } else {
                    cur.push('\\');
                }
                has_token = true;
            }
            '\\' if !in_single => {
                if let Some(next) = chars.next() {
                    cur.push(next);
                }
                has_token = true;
            }
            c if c.is_whitespace() && !in_single && !in_double => {
                if has_token {
                    tokens.push(std::mem::take(&mut cur));
                    has_token = false;
                }
            }
            _ => {
                cur.push(c);
                has_token = true;
            }
        }
    }
    if has_token {
        tokens.push(cur);
    }
    tokens
}

// ----- CSV / TSV -> Markdown Table & JSON -------------------------------------

/// Parses multi-row TSV (tab-separated, e.g. copied from Excel) or CSV text
/// with at least 2 rows and 2 consistent columns.
pub(super) fn parse_delimited_table(text: &str) -> Option<Vec<Vec<String>>> {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    if lines.len() < 2 || lines.len() > 500 {
        return None;
    }
    // Prefer TSV when tabs are present on every line.
    if lines.iter().all(|l| l.contains('\t')) {
        let rows: Vec<Vec<String>> = lines
            .iter()
            .map(|l| l.split('\t').map(|c| c.trim().to_string()).collect())
            .collect();
        let cols = rows[0].len();
        if cols >= 2 && rows.iter().all(|r| r.len() == cols) {
            return Some(rows);
        }
    }
    // Otherwise check CSV: require at least 3 rows so 2-line prose such as
    // `Hello, world\nBye, now` is never misclassified as a CSV table.
    let trimmed = text.trim();
    if lines.len() < 3 || trimmed.starts_with(['{', '[', '<']) || trimmed.contains(';') {
        return None;
    }
    if lines.iter().all(|l| l.contains(',')) {
        let rows: Vec<Vec<String>> = lines.iter().map(|l| parse_csv_row(l)).collect();
        let cols = rows[0].len();
        if (2..=30).contains(&cols) && rows.iter().all(|r| r.len() == cols) {
            return Some(rows);
        }
    }
    None
}

fn parse_csv_row(line: &str) -> Vec<String> {
    let mut cells = Vec::new();
    let mut cur = String::new();
    let mut chars = line.chars().peekable();
    let mut in_quotes = false;
    while let Some(c) = chars.next() {
        match c {
            '"' if in_quotes => {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    cur.push('"');
                } else {
                    in_quotes = false;
                }
            }
            '"' if cur.trim().is_empty() => {
                cur.clear();
                in_quotes = true;
            }
            ',' if !in_quotes => {
                cells.push(std::mem::take(&mut cur).trim().to_string());
            }
            _ => cur.push(c),
        }
    }
    cells.push(cur.trim().to_string());
    cells
}

pub(super) fn table_to_markdown(text: &str) -> Option<String> {
    let rows = parse_delimited_table(text)?;
    let cols = rows[0].len();
    let sep = line_ending(text);
    let fmt_row = |cells: &[String]| {
        let inner = cells
            .iter()
            .map(|c| c.replace('|', "\\|"))
            .collect::<Vec<_>>()
            .join(" | ");
        format!("| {inner} |")
    };
    let mut out = Vec::with_capacity(rows.len() + 1);
    out.push(fmt_row(&rows[0]));
    out.push(format!("| {} |", vec!["---"; cols].join(" | ")));
    for row in &rows[1..] {
        out.push(fmt_row(row));
    }
    Some(out.join(sep))
}

pub(super) fn table_to_json(text: &str) -> Option<String> {
    let rows = parse_delimited_table(text)?;
    if rows.len() < 2 {
        return None;
    }
    let headers = &rows[0];
    let mut objects = Vec::with_capacity(rows.len() - 1);
    for row in &rows[1..] {
        let mut obj = String::from("  {\n");
        for (i, (h, v)) in headers.iter().zip(row.iter()).enumerate() {
            if i > 0 {
                obj.push_str(",\n");
            }
            let k = serde_json::to_string(h).ok()?;
            let val = serde_json::to_string(v).ok()?;
            obj.push_str(&format!("    {k}: {val}"));
        }
        obj.push_str("\n  }");
        objects.push(obj);
    }
    Some(format!("[\n{}\n]", objects.join(",\n")))
}

// ----- Secret Redaction / Masking ---------------------------------------------

/// Masks PEM private keys, URL credentials, JWTs, Bearer/Basic auth headers,
/// key=value secrets (`password=`, `AWS_SECRET_ACCESS_KEY=`, `token=`, etc.),
/// known API key prefixes (`sk-`, `sk_live_`, `glpat-`, `ghp_`, `AKIA`, `AIza`,
/// `xox`), credit cards, emails, and phone numbers (without mangling IPv4).
/// Returns `None` when no sensitive pattern is found.
pub(super) fn mask_secrets(text: &str) -> Option<String> {
    static PEM_RE: OnceLock<regex::Regex> = OnceLock::new();
    static URL_CRED_RE: OnceLock<regex::Regex> = OnceLock::new();
    static JWT_RE: OnceLock<regex::Regex> = OnceLock::new();
    static AUTH_RE: OnceLock<regex::Regex> = OnceLock::new();
    static KV_SECRET_RE: OnceLock<regex::Regex> = OnceLock::new();
    static APIKEY_RE: OnceLock<regex::Regex> = OnceLock::new();
    static CARD_RE: OnceLock<regex::Regex> = OnceLock::new();
    static EMAIL_RE: OnceLock<regex::Regex> = OnceLock::new();
    static PHONE_RE: OnceLock<regex::Regex> = OnceLock::new();

    let pem_re = PEM_RE.get_or_init(|| {
        regex::Regex::new(
            r"(?s)-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----.*?-----END [A-Z0-9 ]*PRIVATE KEY-----",
        )
        .expect("valid regex")
    });
    let url_cred_re = URL_CRED_RE.get_or_init(|| {
        regex::Regex::new(r"(?i)\b([a-z][a-z0-9+.-]*://)([^\s:/@]+):([^\s/@]+)@")
            .expect("valid regex")
    });
    let jwt_re = JWT_RE.get_or_init(|| {
        regex::Regex::new(r"\beyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\b")
            .expect("valid regex")
    });
    let auth_re = AUTH_RE.get_or_init(|| {
        regex::Regex::new(r"(?i)\b((?:Bearer|Basic)\s+)[A-Za-z0-9._~+/=-]{8,}")
            .expect("valid regex")
    });
    let kv_secret_re = KV_SECRET_RE.get_or_init(|| {
        regex::Regex::new(
            r#"(?i)\b((?:[A-Z0-9_]*?(?:password|passwd|pwd|secret|api[_-]?key|access[_-]?key|private[_-]?key|client[_-]?secret|auth[_-]?token|refresh[_-]?token|access[_-]?token))\s*[:=]\s*["']?)([^\s"',;}{]+)"#,
        )
        .expect("valid regex")
    });
    let apikey_re = APIKEY_RE.get_or_init(|| {
        regex::Regex::new(
            r"\b(?:sk-(?:proj-|ant-)?[A-Za-z0-9_-]{16,}|(?:sk|rk|pk)_(?:live|test)_[A-Za-z0-9]{12,}|glpat-[A-Za-z0-9_-]{12,}|gh[pousr]_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}|AKIA[0-9A-Z]{16}|AIza[0-9A-Za-z_-]{35}|xox[baprs]-[A-Za-z0-9-]{10,})\b",
        )
        .expect("valid regex")
    });
    let card_re =
        CARD_RE.get_or_init(|| regex::Regex::new(r"\b(?:\d[ -]?){13,19}\b").expect("valid regex"));
    let email_re = EMAIL_RE.get_or_init(|| {
        regex::Regex::new(r"[A-Za-z0-9._%+\-]+@[A-Za-z0-9.\-]+\.[A-Za-z]{2,}").expect("valid regex")
    });
    // Excludes `.` as a separator so IPv4 addresses like `192.168.100.200`
    // are never misread as phone numbers.
    let phone_re = PHONE_RE.get_or_init(|| {
        regex::Regex::new(
            r"(?:\+\d{1,3}[\s-]?(?:\(\d{1,4}\)[\s-]?|\d{1,4}[\s-])\d{2,4}[\s-]?\d{3,4}(?:[\s-]?\d{2,4})?|\b0[15]\d{8,9}\b|\b(?:\(\d{2,4}\)[\s-]?|\d{3}[\s-])\d{3}[\s-]\d{4}\b)",
        )
        .expect("valid regex")
    });

    let s = pem_re.replace_all(text, "[REDACTED_PRIVATE_KEY]");
    let s = url_cred_re.replace_all(&s, "${1}***:***@");
    let s = jwt_re.replace_all(&s, "[REDACTED_JWT]");
    let s = auth_re.replace_all(&s, "${1}***");
    let s = kv_secret_re.replace_all(&s, "${1}***");
    let s = apikey_re.replace_all(&s, "[REDACTED_KEY]");
    let s = card_re.replace_all(&s, |caps: &regex::Captures<'_>| {
        let m = &caps[0];
        let digits = m.bytes().filter(u8::is_ascii_digit).count();
        if (13..=19).contains(&digits) {
            "[REDACTED_CARD]".to_string()
        } else {
            m.to_string()
        }
    });
    let s = email_re.replace_all(&s, "***@***");
    let s = phone_re.replace_all(&s, "[REDACTED_PHONE]");
    (s.as_ref() != text).then(|| s.into_owned())
}

// ----- Link Extra Helpers -----------------------------------------------------

/// Extracts `/path/slug` from a URL, or `None` if it has no path beyond `/`.
pub(super) fn url_path(url: &str) -> Option<String> {
    let trimmed = url.trim();
    let without_scheme = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))?;
    let slash = without_scheme.find('/')?;
    let path_and_rest = &without_scheme[slash..];
    let path = path_and_rest.split(['?', '#']).next().unwrap_or("");
    (!path.is_empty() && path != "/").then(|| path.to_string())
}

/// Single-quoted cURL command so `$`, backticks, and shell variables inside a
/// URL can never expand or execute when pasted into a Unix shell.
pub(super) fn url_to_curl(url: &str) -> String {
    let trimmed = url.trim();
    format!("curl -i '{}'", trimmed.replace('\'', "'\\''"))
}

/// Defangs a URL for safe sharing in security reports (`hxxps://example[.]com/path`).
pub(super) fn url_defang(url: &str) -> String {
    let trimmed = url.trim();
    let (scheme, rest) = if let Some(r) = trimmed.strip_prefix("https://") {
        ("hxxps://", r)
    } else if let Some(r) = trimmed.strip_prefix("http://") {
        ("hxxp://", r)
    } else {
        return trimmed.replace('.', "[.]");
    };
    let split = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (host, tail) = rest.split_at(split);
    format!("{scheme}{}{tail}", host.replace('.', "[.]"))
}

/// Restores a defanged URL (`hxxps://example[.]com/a` -> `https://example.com/a`).
pub(super) fn url_refang(text: &str) -> Option<String> {
    let trimmed = text.trim();
    let has_defang = trimmed.contains("hxxp://")
        || trimmed.contains("hxxps://")
        || trimmed.contains("[.]")
        || trimmed.contains("(.)");
    if !has_defang {
        return None;
    }
    let out = trimmed
        .replace("hxxps://", "https://")
        .replace("hxxp://", "http://")
        .replace("[.]", ".")
        .replace("(.)", ".");
    (out != trimmed && (out.contains("http://") || out.contains("https://"))).then_some(out)
}

// ----- Image Border Trimming --------------------------------------------------

/// Auto-crops uniform transparent or solid outer borders around screenshots.
/// Returns `None` if nothing meaningful can be trimmed.
pub(super) fn trim_image_borders(img: &image::DynamicImage) -> Option<image::RgbaImage> {
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    if w < 4 || h < 4 {
        return None;
    }
    let bg = *rgba.get_pixel(0, 0);
    let is_bg = |p: &image::Rgba<u8>| -> bool {
        if bg[3] <= 8 {
            return p[3] <= 8;
        }
        p[3].abs_diff(bg[3]) <= 12
            && p[0].abs_diff(bg[0]) <= 10
            && p[1].abs_diff(bg[1]) <= 10
            && p[2].abs_diff(bg[2]) <= 10
    };
    let mut top = 0u32;
    while top < h && (0..w).all(|x| is_bg(rgba.get_pixel(x, top))) {
        top += 1;
    }
    if top == h {
        return None; // Completely uniform image.
    }
    let mut bottom = h - 1;
    while bottom > top && (0..w).all(|x| is_bg(rgba.get_pixel(x, bottom))) {
        bottom -= 1;
    }
    let mut left = 0u32;
    while left < w && (top..=bottom).all(|y| is_bg(rgba.get_pixel(left, y))) {
        left += 1;
    }
    let mut right = w - 1;
    while right > left && (top..=bottom).all(|y| is_bg(rgba.get_pixel(right, y))) {
        right -= 1;
    }
    let new_w = right - left + 1;
    let new_h = bottom - top + 1;
    if new_w == w && new_h == h {
        return None;
    }
    Some(image::imageops::crop_imm(&rgba, left, top, new_w, new_h).to_image())
}

// ----- Files & Paths Extras ---------------------------------------------------

/// Converts Windows drive path(s) (`D:\foo\bar`) to WSL paths (`/mnt/d/foo/bar`).
pub(super) fn file_wsl_path(text: &str) -> Option<String> {
    let sep = line_ending(text);
    let mut converted_any = false;
    let lines: Vec<String> = text
        .lines()
        .map(|l| l.trim().trim_matches('"'))
        .filter(|l| !l.is_empty())
        .map(|l| {
            let b = l.as_bytes();
            if b.len() >= 3
                && b[0].is_ascii_alphabetic()
                && b[1] == b':'
                && matches!(b[2], b'\\' | b'/')
            {
                converted_any = true;
                let drive = (b[0] as char).to_ascii_lowercase();
                let rest = l[3..].replace('\\', "/");
                format!("/mnt/{drive}/{rest}")
            } else {
                l.to_string()
            }
        })
        .collect();
    converted_any.then(|| lines.join(sep))
}

/// Detects Cursor, VS Code Insiders, or VS Code once per run (zero disk I/O
/// on UI frames after first probe).
pub(super) fn detected_editor() -> Option<&'static (&'static str, PathBuf)> {
    static EDITOR: OnceLock<Option<(&'static str, PathBuf)>> = OnceLock::new();
    EDITOR
        .get_or_init(|| {
            #[cfg(windows)]
            {
                let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
                let pf = std::env::var_os("ProgramFiles").map(PathBuf::from);
                let candidates: Vec<(&'static str, PathBuf)> = [
                    local
                        .as_ref()
                        .map(|d| ("Cursor", d.join(r"Programs\cursor\Cursor.exe"))),
                    local.as_ref().map(|d| {
                        (
                            "VS Code Insiders",
                            d.join(r"Programs\Microsoft VS Code Insiders\Code - Insiders.exe"),
                        )
                    }),
                    local
                        .as_ref()
                        .map(|d| ("VS Code", d.join(r"Programs\Microsoft VS Code\Code.exe"))),
                    pf.as_ref()
                        .map(|d| ("VS Code", d.join(r"Microsoft VS Code\Code.exe"))),
                ]
                .into_iter()
                .flatten()
                .collect();
                for (name, path) in candidates {
                    if path.is_file() {
                        return Some((name, path));
                    }
                }
            }
            None
        })
        .as_ref()
}

pub(super) fn open_in_editor(path: &Path) -> std::io::Result<()> {
    let Some((_, exe)) = detected_editor() else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            t!("error-no-editor"),
        ));
    };
    let norm = path.display().to_string().replace('/', "\\");
    std::process::Command::new(exe).arg(&norm).spawn()?;
    Ok(())
}

/// Computes lowercase SHA-256 hex digest of a regular file (up to 64 MB) on
/// the background thread.
pub(super) fn file_sha256_hex(path: &Path) -> anyhow::Result<String> {
    let meta = std::fs::metadata(path)?;
    if !meta.is_file() {
        anyhow::bail!("{}", t!("error-not-a-file"));
    }
    if meta.len() > MAX_HASH_FILE_BYTES {
        anyhow::bail!("{}", t!("error-file-too-large-hash"));
    }
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{b:02x}");
    }
    Ok(hex)
}

/// Formats a clean file/folder metadata summary on the background thread.
pub(super) fn file_metadata_summary(path: &Path) -> anyhow::Result<String> {
    let meta = std::fs::metadata(path)?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());
    let size_str = if meta.is_dir() {
        t!("item-meta-folder")
    } else {
        human_bytes(meta.len())
    };
    let modified = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .and_then(|d| chrono::DateTime::from_timestamp(d.as_secs() as i64, 0))
        .map(|dt| dt.format("%Y-%m-%d %H:%M:%S UTC").to_string())
        .unwrap_or_default();
    if modified.is_empty() {
        Ok(format!("{name} · {size_str}\n{}", path.display()))
    } else {
        Ok(format!(
            "{name} · {size_str} · {modified}\n{}",
            path.display()
        ))
    }
}

pub(super) fn human_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut val = bytes as f64;
    let mut idx = 0;
    while val >= 1024.0 && idx < UNITS.len() - 1 {
        val /= 1024.0;
        idx += 1;
    }
    if idx == 0 {
        format!("{bytes} B")
    } else {
        format!("{val:.1} {}", UNITS[idx])
    }
}
