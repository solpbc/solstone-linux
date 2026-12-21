// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Dev/test-only `en-XA` pseudo-locale engine transforming `en-US` Fluent text
//! nodes before placeholder interpolation. Compiled only under the non-default
//! `pseudo-locale` feature and activated only when explicitly requested via env.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::OnceLock;

use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentArgs, FluentResource, FluentValue};

use crate::Value;

pub const PSEUDO_LOCALE: &str = "en-XA";

/// Fixed product/org marks kept verbatim inside transformed template fragments.
/// Ordered longest-first so `solstone.me` matches before `solstone`.
const FIXED_MARKS: &[&str] = &["solstone.me", "solstone", "sol pbc", "vit"];

const EN_US_FTL: &str = include_str!("generated/en-US.ftl");

static BUNDLE: OnceLock<FluentBundle<FluentResource>> = OnceLock::new();

pub fn requested() -> bool {
    if std::env::var("SOLSTONE_PSEUDO_LOCALE").as_deref() == Ok(PSEUDO_LOCALE) {
        return true;
    }
    for key in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(value) = std::env::var(key) {
            let trimmed = value.trim();
            if trimmed.starts_with("en-XA") || trimmed.starts_with("en_XA") {
                return true;
            }
        }
    }
    false
}

fn is_word_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_' || ch == '-'
}

fn match_fixed_mark(rest: &str, prev: Option<char>) -> Option<&'static str> {
    if prev.is_some_and(is_word_char) {
        return None;
    }
    for &mark in FIXED_MARKS {
        if let Some(after) = rest.strip_prefix(mark) {
            let next = after.chars().next();
            if !next.is_some_and(is_word_char) {
                return Some(mark);
            }
        }
    }
    None
}

fn expand_vowel(ch: char, out: &mut String) {
    match ch {
        'a' => out.push_str("áa"),
        'e' => out.push_str("ée"),
        'i' => out.push_str("íi"),
        'o' => out.push_str("óo"),
        'u' => out.push_str("úu"),
        'A' => out.push_str("Áa"),
        'E' => out.push_str("Ée"),
        'I' => out.push_str("Íi"),
        'O' => out.push_str("Óo"),
        'U' => out.push_str("Úu"),
        other => out.push(other),
    }
}

/// Transform a single Fluent AST `TextElement` before placeholder interpolation.
/// Leading and trailing whitespace stays outside `⟦...⟧`; fragments without any
/// ASCII letter (pure whitespace, digits, punctuation) are returned unchanged.
pub fn transform_fragment(input: &str) -> Cow<'_, str> {
    if !input.chars().any(|c| c.is_ascii_alphabetic()) {
        return Cow::Borrowed(input);
    }
    let lead_end = input
        .find(|c: char| !c.is_whitespace())
        .unwrap_or(input.len());
    let trail_start = input
        .rfind(|c: char| !c.is_whitespace())
        .map_or(lead_end, |idx| {
            idx + input[idx..].chars().next().map_or(0, char::len_utf8)
        });
    let lead = &input[..lead_end];
    let core = &input[lead_end..trail_start];
    let trail = &input[trail_start..];

    let mut out = String::with_capacity(input.len() + core.len() / 2 + 8);
    out.push_str(lead);
    out.push('⟦');

    let mut idx = 0;
    let mut prev: Option<char> = None;
    while idx < core.len() {
        let rest = &core[idx..];
        if let Some(mark) = match_fixed_mark(rest, prev) {
            out.push_str(mark);
            prev = mark.chars().last();
            idx += mark.len();
            continue;
        }
        let ch = rest.chars().next().expect("idx < core.len()");
        expand_vowel(ch, &mut out);
        prev = Some(ch);
        idx += ch.len_utf8();
    }

    out.push('⟧');
    out.push_str(trail);
    Cow::Owned(out)
}

fn bundle() -> &'static FluentBundle<FluentResource> {
    BUNDLE.get_or_init(|| {
        let lang = "en-US".parse().expect("valid langid");
        let mut bundle = FluentBundle::new_concurrent(vec![lang]);
        bundle.set_use_isolating(false);
        let _ = bundle.add_builtins();
        bundle.set_transform(Some(transform_fragment));
        let resource = FluentResource::try_new(EN_US_FTL.to_owned())
            .expect("generated en-US.ftl must parse for pseudo-locale");
        bundle
            .add_resource(resource)
            .expect("generated en-US.ftl must register without duplicates");
        bundle
    })
}

fn hex_message_id(dotted_id: &str) -> String {
    let mut out = String::with_capacity(1 + dotted_id.len() * 2);
    out.push('m');
    for byte in dotted_id.as_bytes() {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}

fn decode_hex_message_id(key: &str) -> Option<String> {
    let hex = key.strip_prefix('m')?;
    if hex.is_empty() || !hex.len().is_multiple_of(2) {
        return None;
    }
    let mut bytes = Vec::with_capacity(hex.len() / 2);
    let raw = hex.as_bytes();
    for pair in raw.chunks_exact(2) {
        let hi = (pair[0] as char).to_digit(16)?;
        let lo = (pair[1] as char).to_digit(16)?;
        bytes.push(((hi << 4) | lo) as u8);
    }
    String::from_utf8(bytes).ok()
}

/// Enumerate every dotted message ID in the compiled `en-US` catalog together
/// with its declared argument names/tags from `OUT_DIR/contracts.tsv`.
pub fn catalog_entries() -> Vec<(String, Vec<(String, char)>)> {
    let text = std::str::from_utf8(crate::CONTRACTS_DATA).expect("contracts.tsv is UTF-8");
    let mut entries = Vec::new();
    for line in text.lines() {
        let (id, raw_args) = match line.split_once('\t') {
            Some((id, args)) => (id, args),
            None => (line, ""),
        };
        let args = if raw_args.is_empty() {
            Vec::new()
        } else {
            raw_args
                .split(',')
                .map(|item| {
                    let (name, tag) = item.split_once(':').expect("contract arg tag");
                    (name.to_owned(), tag.chars().next().expect("tag char"))
                })
                .collect()
        };
        entries.push((id.to_owned(), args));
    }
    entries
}

/// Enumerate every message ID in `generated/en-US.ftl` that contains a plural
/// `i18nCategory` selector.
pub fn plural_catalog_ids() -> Vec<String> {
    let mut ids = Vec::new();
    for line in EN_US_FTL.lines() {
        if let Some((key, rest)) = line.split_once(" = ")
            && rest.contains("$i18nCategory ->")
            && let Some(dotted) = decode_hex_message_id(key)
        {
            ids.push(dotted);
        }
    }
    ids.sort();
    ids
}

/// Look up the first declared cardinal argument name in `contracts.tsv` for `dotted_id`.
/// `i18n-catalog` binds that primary cardinal to `$i18nCategory` and any subsequent
/// cardinal argument `name` to `$i18nCategory-{name}`, regardless of caller arg order.
fn primary_cardinal_arg(dotted_id: &str) -> Option<&'static str> {
    let (args_start, args_end) = crate::find_contract_range(dotted_id)?;
    let raw_args = std::str::from_utf8(&crate::CONTRACTS_DATA[args_start..args_end]).ok()?;
    for item in raw_args.split(',') {
        if let Some((name, tag)) = item.split_once(':')
            && tag == "c"
        {
            return Some(name);
        }
    }
    None
}

/// Render a dotted message ID through the transformed `en-US` Fluent bundle.
pub fn render(dotted_id: &str, args: &[(&str, Value<'_>)], strict_dev: bool) -> String {
    let key = hex_message_id(dotted_id);
    let b = bundle();
    let Some(msg) = b.get_message(&key) else {
        if strict_dev {
            panic!("pseudo-locale missing message {dotted_id:?} ({key})");
        }
        return dotted_id.to_owned();
    };
    let Some(pattern) = msg.value() else {
        if strict_dev {
            panic!("pseudo-locale message has no value {dotted_id:?} ({key})");
        }
        return dotted_id.to_owned();
    };
    let primary_cardinal = primary_cardinal_arg(dotted_id);
    let mut f_args = FluentArgs::new();
    let mut seen = BTreeMap::<&str, ()>::new();
    for (name, val) in args {
        if seen.insert(name, ()).is_some() {
            if strict_dev {
                panic!("pseudo-locale duplicate arg {name:?} for {dotted_id:?}");
            }
            return dotted_id.to_owned();
        }
        match val {
            Value::String(s) => f_args.set(*name, FluentValue::from(*s)),
            Value::Boolean(bv) => {
                f_args.set(*name, FluentValue::from(if *bv { "true" } else { "false" }))
            }
            Value::Integer(n) => f_args.set(*name, FluentValue::from(*n)),
            Value::Cardinal(n) => {
                f_args.set(*name, FluentValue::from(*n));
                let category = if n.unsigned_abs() == 1 {
                    "one"
                } else {
                    "other"
                };
                if primary_cardinal.is_none_or(|primary| primary == *name) {
                    f_args.set("i18nCategory", FluentValue::from(category));
                } else {
                    f_args.set(format!("i18nCategory-{name}"), FluentValue::from(category));
                }
            }
        }
    }
    let mut errors = Vec::new();
    let out = b.format_pattern(pattern, Some(&f_args), &mut errors);
    if !errors.is_empty() {
        if strict_dev {
            panic!("pseudo-locale format errors for {dotted_id:?}: {errors:?}");
        }
        return dotted_id.to_owned();
    }
    out.into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_fixed_marks_and_interpolations_and_exercises_plural_branches() {
        let plain = transform_fragment("welcome to solstone and sol pbc (vit, solstone.me).");
        assert!(plain.starts_with('⟦') && plain.ends_with('⟧'), "{plain}");
        assert!(plain.contains("solstone"), "{plain}");
        assert!(plain.contains("sol pbc"), "{plain}");
        assert!(plain.contains("vit"), "{plain}");
        assert!(plain.contains("solstone.me"), "{plain}");
        assert!(plain.contains("wéelcóomée"), "{plain}");
        assert_eq!(transform_fragment(" · \n "), " · \n ");

        let interpolated = render(
            "linux.cli.errorx",
            &[("error", Value::String("PlainValue"))],
            true,
        );
        assert!(interpolated.contains("⟦Éerróor:⟧"), "{interpolated}");
        assert!(interpolated.contains("PlainValue"), "{interpolated}");
        assert!(!interpolated.contains("Pláa"), "{interpolated}");

        let literal = render("linux.doctor.wayland", &[], true);
        assert!(literal.contains('⟦') && literal.contains('⟧'), "{literal}");

        let one = render(
            "linux.welcome.waiting",
            &[
                ("count", Value::Cardinal(1)),
                ("formatted", Value::String("1")),
            ],
            true,
        );
        let many = render(
            "linux.welcome.waiting",
            &[
                ("count", Value::Cardinal(4)),
                ("formatted", Value::String("4")),
            ],
            true,
        );
        assert_ne!(one, many);
        assert!(one.contains('⟦') && many.contains('⟦'));
        assert!(one.contains("1 ") && many.contains("4 "));

        assert!(!plural_catalog_ids().is_empty());

        // Multi-cardinal messages bind `$i18nCategory` by declared contract name,
        // even when the caller passes arguments in reverse order.
        let reversed = render(
            "linux.import.stagedthoughtsdays",
            &[
                ("days", Value::Cardinal(1)),
                ("daysDisplay", Value::String("1")),
                ("thoughts", Value::Cardinal(4)),
                ("thoughtsDisplay", Value::String("4")),
            ],
            true,
        );
        let canonical = render(
            "linux.import.stagedthoughtsdays",
            &[
                ("thoughts", Value::Cardinal(4)),
                ("thoughtsDisplay", Value::String("4")),
                ("days", Value::Cardinal(1)),
                ("daysDisplay", Value::String("1")),
            ],
            true,
        );
        assert_eq!(reversed, canonical, "order-independent multi-cardinal");
        assert!(
            reversed.contains("4 ") && reversed.contains("1 "),
            "{reversed}"
        );
        assert!(reversed.contains("thóoúughts"), "{reversed}");
        assert!(reversed.contains("dáay⟧"), "{reversed}");
    }
}
