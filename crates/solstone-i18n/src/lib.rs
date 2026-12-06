// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Catalog presentation shared by the desktop app and terminal helper.

use fluent_langneg::{NegotiationStrategy, negotiate_languages};
use std::sync::OnceLock;
use unic_langid::LanguageIdentifier;

#[allow(dead_code, clippy::all)]
#[rustfmt::skip]
mod generated;
mod locales;

use locales::SUPPORTED_LOCALES;

pub use generated::Value;

const ENGLISH: &str = "en-US";
static LOCALE: OnceLock<String> = OnceLock::new();

fn parse_locale(value: &str) -> Option<LanguageIdentifier> {
    let base = value.split(['.', '@']).next()?.trim();
    base.replace('_', "-").parse().ok()
}

fn preferred_languages(
    language: Option<&str>,
    lc_all: Option<&str>,
    lc_messages: Option<&str>,
    lang: Option<&str>,
) -> Vec<LanguageIdentifier> {
    let base = [lc_all, lc_messages, lang]
        .into_iter()
        .flatten()
        .find(|value| !value.is_empty())
        .unwrap_or("C");
    let locale_name = base.split(['.', '@']).next().unwrap_or(base);
    if matches!(locale_name, "C" | "POSIX") {
        return Vec::new();
    }
    language
        .into_iter()
        .flat_map(|list| list.split(':'))
        .chain(std::iter::once(base))
        .filter_map(parse_locale)
        .collect()
}

fn negotiate(preferred: &[LanguageIdentifier], supported: &[&str]) -> String {
    let available: Vec<LanguageIdentifier> = supported
        .iter()
        .map(|tag| tag.parse().expect("validated catalog locale"))
        .collect();
    negotiate_languages(preferred, &available, None, NegotiationStrategy::Lookup)
        .first()
        .map_or_else(|| ENGLISH.to_owned(), ToString::to_string)
}

pub fn locale() -> &'static str {
    LOCALE.get_or_init(|| {
        let language = std::env::var("LANGUAGE").ok();
        let lc_all = std::env::var("LC_ALL").ok();
        let lc_messages = std::env::var("LC_MESSAGES").ok();
        let lang = std::env::var("LANG").ok();
        let preferred = preferred_languages(
            language.as_deref(),
            lc_all.as_deref(),
            lc_messages.as_deref(),
            lang.as_deref(),
        );
        negotiate(&preferred, SUPPORTED_LOCALES)
    })
}

fn is_rtl_locale(tag: &str) -> bool {
    tag.parse::<LanguageIdentifier>()
        .is_ok_and(|lang| lang.character_direction() == unic_langid::CharacterDirection::RTL)
}

pub fn right_to_left() -> bool {
    is_rtl_locale(locale())
}

pub fn render(locale: &str, id: &str, args: &[(&str, Value<'_>)]) -> String {
    generated::render_dotted_with_options(locale, id, args, is_rtl_locale(locale))
        .or_else(|_| generated::render_dotted_with_options(ENGLISH, id, args, false))
        .unwrap_or_else(|error| {
            tracing::error!(message_id = id, ?error, "catalog render failed");
            id.to_owned()
        })
}

/// Render a message without dynamic arguments once per call site.
#[macro_export]
macro_rules! text {
    ($id:literal) => {{
        static TEXT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        TEXT.get_or_init(|| $crate::render($crate::locale(), $id, &[]))
            .as_str()
    }};
}

/// Render a message with named display arguments for the current process locale.
#[macro_export]
macro_rules! message {
    ($id:literal, $($arg:literal => $value:expr),+ $(,)?) => {
        $crate::render($crate::locale(), $id, &[
            $(($arg, $crate::Value::String(&$value.to_string()))),+
        ])
    };
}

/// The portable profile has a bounded selector. Keep large counts in the
/// high range with the same last six decimal places for plural selection.
pub fn cardinal(id: &str, count: i64, display_args: &[(&str, Value<'_>)]) -> String {
    let within_profile = if count > i64::from(i32::MAX) {
        1_000_000 + count % 1_000_000
    } else {
        count
    };
    let mut args = Vec::with_capacity(display_args.len() + 1);
    args.push(("count", Value::Cardinal(within_profile)));
    args.extend_from_slice(display_args);
    render(locale(), id, &args)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_posix_message_precedence_and_gettext_language_order() {
        let supported = &["en-US", "es-419", "fr"];
        for (language, all, messages, lang, expected) in [
            (Some("de:fr"), None, None, Some("es_MX.UTF-8"), "fr"),
            (None, Some("es_MX.UTF-8"), Some("fr"), None, "es-419"),
            (None, Some(""), Some("es_MX"), Some("fr"), "es-419"),
            (None, None, None, Some("es_MX.UTF-8"), "es-419"),
            (Some("fr"), Some("C"), None, Some("es_MX"), "en-US"),
            (Some("fr"), Some("POSIX"), None, None, "en-US"),
            (None, None, None, Some("de_DE"), "en-US"),
        ] {
            let preferences = preferred_languages(language, all, messages, lang);
            assert_eq!(negotiate(&preferences, supported), expected);
            assert_eq!(negotiate(&preferences, &["en-US"]), "en-US");
        }
    }

    #[test]
    fn negotiates_simplified_chinese_without_capturing_traditional_chinese() {
        let supported = &[
            "en-US", "es-419", "de", "it", "te", "th", "hi", "my", "zh-Hans", "fr",
        ];
        for (lang, expected) in [
            ("zh_Hans.UTF-8", "zh-Hans"),
            ("zh_Hans_CN.UTF-8", "zh-Hans"),
            ("zh_Hans_SG.UTF-8", "zh-Hans"),
            ("zh_Hans_US.UTF-8", "zh-Hans"),
            ("zh_CN.UTF-8", "zh-Hans"),
            ("zh_SG.UTF-8", "zh-Hans"),
            ("zh.UTF-8", "zh-Hans"),
            ("zh_TW.UTF-8", "en-US"),
            ("zh_HK.UTF-8", "en-US"),
            ("zh_MO.UTF-8", "en-US"),
            ("zh_Hant.UTF-8", "en-US"),
            ("zh_Hant_TW.UTF-8", "en-US"),
            ("es_MX.UTF-8", "es-419"),
            ("es_ES.UTF-8", "es-419"),
            ("es.UTF-8", "es-419"),
            ("de_AT.UTF-8", "de"),
            ("it_CH.UTF-8", "it"),
            ("fr_CA.UTF-8", "fr"),
            ("hi_IN.UTF-8", "hi"),
            ("te_IN.UTF-8", "te"),
            ("th_TH.UTF-8", "th"),
            ("my_MM.UTF-8", "my"),
            ("en_GB.UTF-8", "en-US"),
        ] {
            let preferences = preferred_languages(None, None, None, Some(lang));
            assert_eq!(negotiate(&preferences, supported), expected, "{lang}");
        }
    }

    #[test]
    fn omits_bidi_isolation_marks_for_ltr_locales_and_keeps_them_for_rtl() {
        for ltr in [
            "en-US", "es-419", "de", "it", "te", "th", "hi", "my", "zh-Hans", "fr",
        ] {
            assert!(!is_rtl_locale(ltr), "expected LTR for {ltr}");
        }
        for rtl in ["ar", "he", "fa", "ur", "pa-Arab"] {
            assert!(is_rtl_locale(rtl), "expected RTL for {rtl}");
        }
        const ID: &str = "linux.bin.solstoneterminal.executablemustbeabsolute";
        let args = &[("value1", Value::String("/usr/bin/solstone"))];
        let plain = generated::render_dotted_with_options(ENGLISH, ID, args, is_rtl_locale("de"))
            .expect("LTR render");
        assert!(
            !plain.contains('\u{2068}') && !plain.contains('\u{2069}'),
            "{plain:?}"
        );
        let isolated =
            generated::render_dotted_with_options(ENGLISH, ID, args, is_rtl_locale("ar"))
                .expect("RTL render");
        assert!(
            isolated.contains('\u{2068}') && isolated.contains('\u{2069}'),
            "{isolated:?}"
        );
    }
}
