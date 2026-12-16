// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

// Minimal RFC 8259 JSON parser for `i18n/catalog/meta/*.json` sidecars.
// Shared between `build.rs` and `#[cfg(test)]` unit tests so `solstone-i18n`
// validates literal macro contracts at compile time without adding build
// dependencies.

use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, PartialEq)]
enum JsonValue {
    Null,
    Bool(bool),
    Number,
    String(String),
    Array(Vec<JsonValue>),
    Object(Vec<(String, JsonValue)>),
}

struct Parser<'a> {
    input: &'a str,
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            input,
            bytes: input.as_bytes(),
            pos: 0,
        }
    }

    fn skip_ws(&mut self) {
        while let Some(&b) = self.bytes.get(self.pos) {
            if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn parse_root(mut self) -> Result<JsonValue, String> {
        self.skip_ws();
        let value = self.parse_value()?;
        self.skip_ws();
        if self.pos != self.bytes.len() {
            return Err(format!("trailing JSON content at byte {}", self.pos));
        }
        Ok(value)
    }

    fn parse_value(&mut self) -> Result<JsonValue, String> {
        self.skip_ws();
        match self.peek() {
            Some(b'{') => self.parse_object(),
            Some(b'[') => self.parse_array(),
            Some(b'"') => self.parse_string().map(JsonValue::String),
            Some(b't') => self.parse_literal(b"true", JsonValue::Bool(true)),
            Some(b'f') => self.parse_literal(b"false", JsonValue::Bool(false)),
            Some(b'n') => self.parse_literal(b"null", JsonValue::Null),
            Some(b'-' | b'0'..=b'9') => self.parse_number(),
            Some(other) => Err(format!(
                "unexpected byte 0x{other:02x} at offset {}",
                self.pos
            )),
            None => Err("unexpected end of JSON input".to_string()),
        }
    }

    fn parse_literal(&mut self, expected: &[u8], value: JsonValue) -> Result<JsonValue, String> {
        if self.bytes.get(self.pos..self.pos + expected.len()) == Some(expected) {
            self.pos += expected.len();
            Ok(value)
        } else {
            Err(format!("invalid JSON literal at byte {}", self.pos))
        }
    }

    fn parse_number(&mut self) -> Result<JsonValue, String> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => self.pos += 1,
            Some(b'1'..=b'9') => {
                self.pos += 1;
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            _ => return Err(format!("invalid JSON number at byte {start}")),
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(format!("invalid JSON fraction at byte {start}"));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(format!("invalid JSON exponent at byte {start}"));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        Ok(JsonValue::Number)
    }

    fn parse_hex4(&mut self) -> Result<u16, String> {
        let slice = self
            .bytes
            .get(self.pos..self.pos + 4)
            .ok_or_else(|| format!("truncated \\u escape at byte {}", self.pos))?;
        if !slice.iter().all(u8::is_ascii_hexdigit) {
            return Err(format!("invalid hex in \\u escape at byte {}", self.pos));
        }
        let text = std::str::from_utf8(slice)
            .map_err(|_| format!("invalid UTF-8 in \\u escape at byte {}", self.pos))?;
        let unit = u16::from_str_radix(text, 16)
            .map_err(|_| format!("invalid hex in \\u escape {text:?}"))?;
        self.pos += 4;
        Ok(unit)
    }

    fn parse_string(&mut self) -> Result<String, String> {
        if self.peek() != Some(b'"') {
            return Err(format!("expected '\"' at byte {}", self.pos));
        }
        self.pos += 1;
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'"' {
                self.pos += 1;
                return Ok(out);
            }
            if b == b'\\' {
                self.pos += 1;
                let esc = *self
                    .bytes
                    .get(self.pos)
                    .ok_or_else(|| "truncated string escape".to_string())?;
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\u{0008}'),
                    b'f' => out.push('\u{000C}'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let first = self.parse_hex4()?;
                        if (0xD800..=0xDBFF).contains(&first) {
                            if self.bytes.get(self.pos..self.pos + 2) != Some(b"\\u") {
                                return Err(format!(
                                    "unpaired high surrogate \\u{first:04x} at byte {}",
                                    self.pos
                                ));
                            }
                            self.pos += 2;
                            let second = self.parse_hex4()?;
                            if !(0xDC00..=0xDFFF).contains(&second) {
                                return Err(format!(
                                    "invalid low surrogate \\u{second:04x} at byte {}",
                                    self.pos
                                ));
                            }
                            let cp = 0x10000
                                + (((u32::from(first) - 0xD800) << 10)
                                    | (u32::from(second) - 0xDC00));
                            let ch = char::from_u32(cp)
                                .ok_or_else(|| format!("invalid Unicode scalar U+{cp:04X}"))?;
                            out.push(ch);
                        } else if (0xDC00..=0xDFFF).contains(&first) {
                            return Err(format!(
                                "unpaired low surrogate \\u{first:04x} at byte {}",
                                self.pos
                            ));
                        } else {
                            let ch = char::from_u32(u32::from(first))
                                .ok_or_else(|| format!("invalid Unicode scalar \\u{first:04x}"))?;
                            out.push(ch);
                        }
                    }
                    other => {
                        return Err(format!(
                            "invalid escape \\x{other:02x} at byte {}",
                            self.pos
                        ));
                    }
                }
                continue;
            }
            if b < 0x20 {
                return Err(format!(
                    "unescaped control byte 0x{b:02x} in string at offset {}",
                    self.pos
                ));
            }
            if b < 0x80 {
                out.push(char::from(b));
                self.pos += 1;
            } else {
                let ch = self.input[self.pos..]
                    .chars()
                    .next()
                    .ok_or_else(|| "unexpected end of string".to_string())?;
                out.push(ch);
                self.pos += ch.len_utf8();
            }
        }
        Err("unterminated JSON string".to_string())
    }

    fn parse_array(&mut self) -> Result<JsonValue, String> {
        self.pos += 1; // '['
        self.skip_ws();
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonValue::Array(items));
        }
        loop {
            items.push(self.parse_value()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(JsonValue::Array(items));
                }
                _ => return Err(format!("expected ',' or ']' at byte {}", self.pos)),
            }
        }
    }

    fn parse_object(&mut self) -> Result<JsonValue, String> {
        self.pos += 1; // '{'
        self.skip_ws();
        let mut entries = Vec::new();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonValue::Object(entries));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(format!(
                    "expected ':' after key {key:?} at byte {}",
                    self.pos
                ));
            }
            self.pos += 1;
            let value = self.parse_value()?;
            entries.push((key, value));
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(JsonValue::Object(entries));
                }
                _ => return Err(format!("expected ',' or '}}' at byte {}", self.pos)),
            }
        }
    }
}

fn object_field<'a>(entries: &'a [(String, JsonValue)], name: &str) -> Option<&'a JsonValue> {
    entries.iter().find(|(k, _)| k == name).map(|(_, v)| v)
}

pub fn parse_linux_meta_contract(
    id: &str,
    json_text: &str,
) -> Result<Option<Vec<(String, &'static str)>>, String> {
    let root = Parser::new(json_text)
        .parse_root()
        .map_err(|e| format!("{id}: {e}"))?;
    let JsonValue::Object(fields) = root else {
        return Err(format!("{id}: metadata root must be a JSON object"));
    };

    let bundles = match object_field(&fields, "bundles") {
        Some(JsonValue::Array(items)) => items,
        _ => return Err(format!("{id}: missing or non-array \"bundles\" field")),
    };
    let mut in_linux_bundle = false;
    for item in bundles {
        let JsonValue::String(bundle_name) = item else {
            return Err(format!("{id}: non-string entry in \"bundles\""));
        };
        if bundle_name == "linux" {
            in_linux_bundle = true;
        }
    }
    if !in_linux_bundle {
        return Ok(None);
    }

    let args_val = match object_field(&fields, "arguments") {
        Some(JsonValue::Array(items)) => items,
        _ => return Err(format!("{id}: missing or non-array \"arguments\" field")),
    };

    let mut args = Vec::with_capacity(args_val.len());
    for item in args_val {
        let JsonValue::Object(arg_fields) = item else {
            return Err(format!("{id}: argument entry must be a JSON object"));
        };
        let name = match object_field(arg_fields, "name") {
            Some(JsonValue::String(s)) if !s.is_empty() => s.clone(),
            _ => return Err(format!("{id}: argument missing non-empty \"name\"")),
        };
        if args.iter().any(|(existing, _)| existing == &name) {
            return Err(format!("{id}: duplicate argument {name:?}"));
        }
        let kind_variant = match object_field(arg_fields, "type") {
            Some(JsonValue::String(t)) => match t.as_str() {
                "string" => "String",
                "cardinal" => "Cardinal",
                "integer" => "Integer",
                "boolean" => "Boolean",
                other => {
                    return Err(format!(
                        "{id}: unrecognized argument type {other:?} for {name:?}"
                    ));
                }
            },
            _ => return Err(format!("{id}: argument {name:?} missing string \"type\"")),
        };
        args.push((name, kind_variant));
    }

    Ok(Some(args))
}

pub type ContractEntry = (String, Vec<(String, &'static str)>);

pub fn load_linux_contracts(meta_dir: &Path) -> Result<(Vec<PathBuf>, Vec<ContractEntry>), String> {
    let dir_entries = fs::read_dir(meta_dir).map_err(|e| {
        format!(
            "cannot read catalog metadata dir {}: {e}",
            meta_dir.display()
        )
    })?;

    let mut files = Vec::new();
    for entry in dir_entries {
        let entry = entry.map_err(|e| format!("failed reading {}: {e}", meta_dir.display()))?;
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) == Some("json") {
            files.push(path);
        }
    }
    files.sort();
    if files.is_empty() {
        return Err(format!(
            "catalog metadata dir {} contains no .json files",
            meta_dir.display()
        ));
    }

    let mut contracts = Vec::new();
    for path in &files {
        let id = path
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or_else(|| format!("non-UTF-8 metadata filename: {}", path.display()))?;
        let content =
            fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        if let Some(args) = parse_linux_meta_contract(id, &content)? {
            contracts.push((id.to_string(), args));
        }
    }

    if contracts.is_empty() {
        return Err(format!(
            "no \"linux\" bundle contracts found in {}",
            meta_dir.display()
        ));
    }
    contracts.sort_by(|(a, _), (b, _)| a.as_bytes().cmp(b.as_bytes()));
    Ok((files, contracts))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meta_parser_handles_nested_objects_escapes_bundle_filter_and_malformed_input() {
        let valid_cardinal = r#"{
            "description": "Pause with \"quotes\", ellipsis \u2026, and emoji \uD83D\uDE00",
            "bundles": ["linux"],
            "arguments": [
                {"name": "count", "type": "cardinal", "numeric_style": "ungrouped"},
                {"name": "display", "type": "string"}
            ],
            "selector": {"name": "selector_only", "type": "cardinal"},
            "protected_slots": [{"name": "slot_only", "type": "literal", "value": "\"x\""}]
        }"#;

        let root = Parser::new(valid_cardinal)
            .parse_root()
            .expect("valid JSON parses");
        let JsonValue::Object(ref fields) = root else {
            panic!("expected root object");
        };
        assert_eq!(
            object_field(fields, "description"),
            Some(&JsonValue::String(
                "Pause with \"quotes\", ellipsis \u{2026}, and emoji \u{1F600}".to_string()
            ))
        );

        let parsed = parse_linux_meta_contract("linux.test.cardinal", valid_cardinal)
            .expect("valid cardinal metadata")
            .expect("in linux bundle");
        assert_eq!(
            parsed,
            vec![
                ("count".to_string(), "Cardinal"),
                ("display".to_string(), "String"),
            ]
        );

        let all_types = r#"{
            "bundles": ["linux"],
            "arguments": [
                {"name": "s", "type": "string"},
                {"name": "c", "type": "cardinal"},
                {"name": "i", "type": "integer"},
                {"name": "b", "type": "boolean"}
            ]
        }"#;
        let parsed_all = parse_linux_meta_contract("linux.test.types", all_types)
            .expect("all scalar types")
            .expect("in linux bundle");
        assert_eq!(
            parsed_all,
            vec![
                ("s".to_string(), "String"),
                ("c".to_string(), "Cardinal"),
                ("i".to_string(), "Integer"),
                ("b".to_string(), "Boolean"),
            ]
        );

        let other_bundle = r#"{"bundles": ["windows"], "arguments": []}"#;
        assert_eq!(
            parse_linux_meta_contract("windows.only", other_bundle)
                .expect("non-linux bundle parses"),
            None
        );

        for bad in [
            "{",
            "[]",
            r#"{"bundles": ["linux"]}"#,
            r#"{"arguments": []}"#,
            r#"{"bundles": ["linux"], "arguments": [{"name": "x", "type": "float"}]}"#,
            r#"{"bundles": ["linux"], "arguments": [{"name": "x", "type": "string"}, {"name": "x", "type": "string"}]}"#,
            r#"{"bundles": ["linux"], "arguments": [], "description": "\uD800"}"#,
            r#"{"bundles": ["linux"], "arguments": [], "description": "\u+041"}"#,
        ] {
            assert!(
                parse_linux_meta_contract("linux.test.bad", bad).is_err(),
                "expected error for {bad}"
            );
        }

        let empty_dir =
            std::env::temp_dir().join(format!("solstone-i18n-empty-meta-{}", std::process::id()));
        let _ = fs::remove_dir_all(&empty_dir);
        fs::create_dir_all(&empty_dir).expect("create temp dir");
        assert!(load_linux_contracts(&empty_dir).is_err());

        fs::write(empty_dir.join("windows.only.json"), other_bundle).expect("write non-linux meta");
        assert!(load_linux_contracts(&empty_dir).is_err());
        let _ = fs::remove_dir_all(&empty_dir);
    }
}
