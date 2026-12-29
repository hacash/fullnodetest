//! Format options, object writer and minimal JSON parser for tests.

use super::ToJSON;

use std::borrow::Cow;

use sys::{Error, ErrorKind, Ret};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JSONBinaryFormat {
    Hex,
    Base64,
}

#[derive(Clone, Debug)]
pub struct JSONFormater {
    pub binary: JSONBinaryFormat,
    pub unit: String,
    /// Diamond lists render as comma-joined CSV when true.
    pub diamond_list_csv: bool,
}

impl Default for JSONFormater {
    fn default() -> Self {
        Self {
            binary: JSONBinaryFormat::Hex,
            unit: String::new(),
            diamond_list_csv: true,
        }
    }
}

/// Incremental JSON object writer mirroring the REAL (c1-ported) `field::Json`
/// the generated `to_json(&self, out: &mut Json)` targets: `new()` opens the
/// object, `field`/`raw_field`/`object_field` append comma-separated members
/// with escaped keys, `finish()` closes it exactly once, `into_string()`
/// yields the text. (The macros emit ONLY this field/raw_field/object_field/
/// finish/with_formater/formater surface — never raw buffer pushes.)
pub struct Json {
    fmt: JSONFormater,
    buf: String,
    closed: bool,
}

impl Default for Json {
    fn default() -> Self {
        Self::new()
    }
}

impl Json {
    pub fn new() -> Self {
        Self {
            fmt: JSONFormater::default(),
            buf: "{".to_owned(),
            closed: false,
        }
    }

    pub fn with_formater(fmt: JSONFormater) -> Self {
        Self {
            fmt,
            buf: "{".to_owned(),
            closed: false,
        }
    }

    pub fn formater(&self) -> &JSONFormater {
        &self.fmt
    }

    /// Append `"key":<to_json_fmt>`.
    pub fn field<T: ToJSON + ?Sized>(&mut self, key: &str, value: &T) -> &mut Self {
        self.key_sep(key);
        self.buf.push_str(&value.to_json_fmt(&self.fmt));
        self
    }

    /// Append `"key":<raw>` where `raw` is already a complete JSON value.
    pub fn raw_field(&mut self, key: &str, raw: &str) -> &mut Self {
        self.key_sep(key);
        self.buf.push_str(raw);
        self
    }

    /// Append `"key":{...}` built by `f` in a child writer sharing this
    /// writer's formatter.
    pub fn object_field(&mut self, key: &str, f: impl FnOnce(&mut Json)) -> &mut Self {
        let mut child = Json::with_formater(self.fmt.clone());
        f(&mut child);
        child.finish();
        let text = child.buf;
        self.raw_field(key, &text)
    }

    fn key_sep(&mut self, key: &str) {
        let content = &self.buf[1..];
        if !content.is_empty() && !self.closed {
            self.buf.push(',');
        }
        self.buf.push('"');
        for ch in key.chars() {
            if ch == '"' || ch == '\\' {
                self.buf.push('\\');
            }
            self.buf.push(ch);
        }
        self.buf.push_str("\":");
    }

    /// Close the object exactly once (drops the trailing comma if any).
    /// Idempotent.
    pub fn finish(&mut self) -> &mut Self {
        if self.closed {
            return self;
        }
        if self.buf.ends_with(',') {
            self.buf.pop();
        }
        self.buf.push('}');
        self.closed = true;
        self
    }

    pub fn into_string(mut self) -> String {
        self.finish();
        self.buf
    }
}

/// serde_json-default recursion limit, mirrored from the old engine.
const MAX_DEPTH: i32 = 128;

/// Split `json` into top-level `(key, raw value)` pairs in document order and
/// reject duplicate keys (the strict part of spec 10 the engine keeps; the
/// macro-generated decoders skip unknown keys themselves).
pub fn json_object_entries(json: &str) -> Ret<Vec<(&str, &str)>> {
    let items = split_bracketed(json, '{', '}')?;
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let (key, value) = split_entry(item)?;
        if out.iter().any(|(k, _): &(&str, &str)| *k == key) {
            return Err(Error::new(
                ErrorKind::Fault,
                format!("JSON field {key} is duplicated"),
            ));
        }
        out.push((key, value));
    }
    Ok(out)
}

/// Split a top-level JSON array into raw element slices (duplicates kept).
pub fn json_split_array(json: &str) -> Ret<Vec<&str>> {
    split_bracketed(json, '[', ']')
}

/// Unsigned decimal from a JSON number or a quoted string (integer text).
pub fn json_expect_uint_text(s: &str) -> Ret<Cow<'_, str>> {
    let s = s.trim();
    let (text, quoted) = if s.starts_with('"') {
        (Cow::Owned(json_expect_quoted_decoded(s)?), true)
    } else {
        (Cow::Borrowed(s), false)
    };
    let bytes = text.as_bytes();
    if bytes.is_empty() || !bytes.iter().all(u8::is_ascii_digit) {
        return Err(Error::new(
            ErrorKind::Fault,
            "json value must be an unsigned decimal integer",
        ));
    }
    if !quoted && bytes.len() > 1 && bytes[0] == b'0' {
        return Err(Error::new(
            ErrorKind::Fault,
            "json number has leading zeros",
        ));
    }
    Ok(text)
}

/// Inner text of exactly one JSON string with basic escapes decoded.
pub fn json_expect_quoted_decoded(s: &str) -> Ret<String> {
    let s = s.trim();
    if !(s.starts_with('"') && s.ends_with('"') && s.len() >= 2) {
        return Err(Error::new(ErrorKind::Fault, "json string must be quoted"));
    }
    let inner = &s[1..s.len() - 1];
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            if (c as u32) < 0x20 {
                return Err(Error::new(
                    ErrorKind::Fault,
                    "json string has unescaped control character",
                ));
            }
            out.push(c);
            continue;
        }
        let Some(esc) = chars.next() else {
            return Err(Error::new(
                ErrorKind::Fault,
                "json string ends with incomplete escape",
            ));
        };
        match esc {
            '"' => out.push('"'),
            '\\' => out.push('\\'),
            '/' => out.push('/'),
            'b' => out.push('\u{0008}'),
            'f' => out.push('\u{000c}'),
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            't' => out.push('\t'),
            _ => {
                return Err(Error::new(
                    ErrorKind::Fault,
                    format!("json string has invalid escape \\{esc}"),
                ))
            }
        }
    }
    Ok(out)
}

/// Split bracketed content by top-level commas (quote aware, depth capped).
fn split_bracketed(json: &str, start: char, end: char) -> Ret<Vec<&str>> {
    let s = json.trim();
    if !s.starts_with(start) || !s.ends_with(end) {
        return Err(Error::new(
            ErrorKind::Fault,
            format!("json root must be wrapped by '{start}' and '{end}'"),
        ));
    }
    let content = &s[1..s.len() - 1];
    let mut items = Vec::new();
    let mut depth = 0i32;
    let mut last = 0usize;
    let mut saw_top_comma = false;
    let mut in_quote = false;
    let mut escaped = false;
    for (i, c) in content.char_indices() {
        if in_quote {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_quote = false;
            }
            continue;
        }
        match c {
            '"' => in_quote = true,
            '{' | '[' => {
                depth += 1;
                if depth > MAX_DEPTH {
                    return Err(Error::new(ErrorKind::Fault, "json nesting is too deep"));
                }
            }
            '}' | ']' => {
                depth -= 1;
                if depth < 0 {
                    return Err(Error::new(ErrorKind::Fault, "json brackets are unbalanced"));
                }
            }
            ',' if depth == 0 => {
                let item = content[last..i].trim();
                if item.is_empty() {
                    return Err(Error::new(ErrorKind::Fault, "json has an empty item"));
                }
                items.push(item);
                last = i + 1;
                saw_top_comma = true;
            }
            _ => {}
        }
    }
    if in_quote {
        return Err(Error::new(ErrorKind::Fault, "json string is not closed"));
    }
    if depth != 0 {
        return Err(Error::new(ErrorKind::Fault, "json brackets are unbalanced"));
    }
    let tail = content[last..].trim();
    if !tail.is_empty() {
        items.push(tail);
    } else if saw_top_comma {
        return Err(Error::new(ErrorKind::Fault, "json has a trailing comma"));
    }
    Ok(items)
}

/// Split one `"key":value` object entry (key unescaped ASCII).
fn split_entry(item: &str) -> Ret<(&str, &str)> {
    let bytes = item.as_bytes();
    if bytes.first() != Some(&b'"') {
        return Err(Error::new(
            ErrorKind::Fault,
            "json object key must be quoted",
        ));
    }
    let mut in_escape = false;
    let mut end = None;
    for (i, c) in item.char_indices().skip(1) {
        if in_escape {
            in_escape = false;
            continue;
        }
        match c {
            '\\' => in_escape = true,
            '"' => {
                end = Some(i);
                break;
            }
            _ => {}
        }
    }
    let Some(end) = end else {
        return Err(Error::new(
            ErrorKind::Fault,
            "json object key is not closed",
        ));
    };
    let key = json_expect_quoted_decoded(&item[..=end])?;
    let rest = item[end + 1..].trim();
    let value = rest
        .strip_prefix(':')
        .map(|v| v.trim())
        .ok_or_else(|| Error::new(ErrorKind::Fault, "json object entry has no colon"))?;
    // The key borrows from the decoded string only when no escapes exist;
    // field names in this codec are plain identifiers, so a fast path keeps
    // the borrowed slice when possible.
    let key_static: &str = if item[1..end].contains('\\') {
        // Leaked keys are not supported: escaped keys never occur in this
        // codec, and the engine rejects them rather than leaking.
        return Err(Error::new(
            ErrorKind::Fault,
            "json object key has unsupported escapes",
        ));
    } else {
        &item[1..end]
    };
    let _ = key;
    Ok((key_static, value))
}
