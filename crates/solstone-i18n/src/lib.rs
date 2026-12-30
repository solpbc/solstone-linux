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
#[cfg(test)]
mod meta_parser;
#[cfg(feature = "pseudo-locale")]
pub mod pseudo;

pub use locales::SUPPORTED_LOCALES;

pub use generated::Value;

const ENGLISH: &str = "en-US";
static LOCALE: OnceLock<String> = OnceLock::new();

const CONTRACTS_DATA: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/contracts.tsv"));

const fn slice_cmp(data: &[u8], start: usize, end: usize, target: &[u8]) -> core::cmp::Ordering {
    let len = end - start;
    let min_len = if len < target.len() {
        len
    } else {
        target.len()
    };
    let mut i = 0;
    while i < min_len {
        let a = data[start + i];
        let b = target[i];
        if a < b {
            return core::cmp::Ordering::Less;
        }
        if a > b {
            return core::cmp::Ordering::Greater;
        }
        i += 1;
    }
    if len < target.len() {
        core::cmp::Ordering::Less
    } else if len > target.len() {
        core::cmp::Ordering::Greater
    } else {
        core::cmp::Ordering::Equal
    }
}

const fn slice_eq(data: &[u8], start: usize, end: usize, target: &[u8]) -> bool {
    matches!(
        slice_cmp(data, start, end, target),
        core::cmp::Ordering::Equal
    )
}

const fn bytes_eq(a: &[u8], b: &[u8]) -> bool {
    slice_eq(a, 0, a.len(), b)
}

pub(crate) const fn find_contract_range(id: &str) -> Option<(usize, usize)> {
    let data = CONTRACTS_DATA;
    let target = id.as_bytes();
    let mut lo = 0;
    let mut hi = data.len();
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let mut line_start = mid;
        while line_start > lo && data[line_start - 1] != b'\n' {
            line_start -= 1;
        }
        let mut id_end = line_start;
        while id_end < hi && data[id_end] != b'\t' && data[id_end] != b'\n' {
            id_end += 1;
        }
        let mut line_end = id_end;
        while line_end < hi && data[line_end] != b'\n' {
            line_end += 1;
        }
        match slice_cmp(data, line_start, id_end, target) {
            core::cmp::Ordering::Equal => {
                let args_start = if id_end < line_end && data[id_end] == b'\t' {
                    id_end + 1
                } else {
                    line_end
                };
                return Some((args_start, line_end));
            }
            core::cmp::Ordering::Less => {
                lo = if line_end < hi { line_end + 1 } else { hi };
            }
            core::cmp::Ordering::Greater => {
                hi = line_start;
            }
        }
    }
    None
}

const fn check_text_contract(id: &str) -> Result<(), &'static str> {
    let Some((args_start, args_end)) = find_contract_range(id) else {
        return Err("unknown catalog message id in text!()");
    };
    if args_start < args_end {
        return Err(
            "text!() called on a catalog message that requires arguments; use message!(), cardinal(), or render()",
        );
    }
    Ok(())
}

const fn check_message_contract(id: &str, supplied: &[&str]) -> Result<(), &'static str> {
    let Some((args_start, args_end)) = find_contract_range(id) else {
        return Err("unknown catalog message id in message!()");
    };

    let mut i = 0;
    while i < supplied.len() {
        let mut j = i + 1;
        while j < supplied.len() {
            if bytes_eq(supplied[i].as_bytes(), supplied[j].as_bytes()) {
                return Err("duplicate argument passed to message!()");
            }
            j += 1;
        }
        i += 1;
    }

    let data = CONTRACTS_DATA;

    let mut pos = args_start;
    while pos < args_end {
        let mut item_end = pos;
        while item_end < args_end && data[item_end] != b',' {
            item_end += 1;
        }
        if item_end < pos + 3 || data[item_end - 2] != b':' {
            panic!("malformed contract entry in OUT_DIR/contracts.tsv");
        }
        if data[item_end - 1] != b's' {
            return Err(
                "message!() only supplies string arguments; use solstone_i18n::cardinal or solstone_i18n::render for typed or plural messages",
            );
        }
        pos = if item_end < args_end {
            item_end + 1
        } else {
            args_end
        };
    }

    let mut s = 0;
    while s < supplied.len() {
        let mut found = false;
        let mut pos = args_start;
        while pos < args_end {
            let mut item_end = pos;
            while item_end < args_end && data[item_end] != b',' {
                item_end += 1;
            }
            if slice_eq(data, pos, item_end - 2, supplied[s].as_bytes()) {
                found = true;
                break;
            }
            pos = if item_end < args_end {
                item_end + 1
            } else {
                args_end
            };
        }
        if !found {
            return Err("unknown or extra argument passed to message!()");
        }
        s += 1;
    }

    let mut pos = args_start;
    while pos < args_end {
        let mut item_end = pos;
        while item_end < args_end && data[item_end] != b',' {
            item_end += 1;
        }
        let mut found = false;
        let mut s = 0;
        while s < supplied.len() {
            if slice_eq(data, pos, item_end - 2, supplied[s].as_bytes()) {
                found = true;
                break;
            }
            s += 1;
        }
        if !found {
            return Err("missing required argument in message!()");
        }
        pos = if item_end < args_end {
            item_end + 1
        } else {
            args_end
        };
    }

    Ok(())
}

#[doc(hidden)]
pub const fn __assert_text_contract(id: &str) {
    if let Err(reason) = check_text_contract(id) {
        panic!("{}", reason);
    }
}

#[doc(hidden)]
pub const fn __assert_message_contract(id: &str, supplied: &[&str]) {
    if let Err(reason) = check_message_contract(id, supplied) {
        panic!("{}", reason);
    }
}

fn parse_locale(value: &str) -> Option<LanguageIdentifier> {
    let base = value.split(['.', '@']).next()?.trim();
    let mut tag: LanguageIdentifier = base.replace('_', "-").parse().ok()?;
    // Indonesian is `in` in older Java, Android and system settings.
    if tag.language.as_str() == "in" {
        tag.language = "id".parse().ok()?;
    }
    Some(tag)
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

fn filter_bare_zh_after_non_hans(requested: &[LanguageIdentifier]) -> Vec<LanguageIdentifier> {
    let mut block_bare_zh = false;
    let mut filtered = Vec::with_capacity(requested.len());
    for id in requested {
        if id.language.as_str() == "zh" {
            let is_bare = id.script.is_none() && id.region.is_none();
            if is_bare && block_bare_zh {
                continue;
            }
            let mut maximized = id.clone();
            maximized.maximize();
            if maximized.script.is_some_and(|s| s.as_str() != "Hans") {
                block_bare_zh = true;
            }
        }
        filtered.push(id.clone());
    }
    filtered
}

fn negotiate(preferred: &[LanguageIdentifier], supported: &[&str]) -> String {
    let filtered = filter_bare_zh_after_non_hans(preferred);
    let available: Vec<LanguageIdentifier> = supported
        .iter()
        .map(|tag| tag.parse().expect("validated catalog locale"))
        .collect();
    negotiate_languages(&filtered, &available, None, NegotiationStrategy::Lookup)
        .first()
        .map_or_else(|| ENGLISH.to_owned(), ToString::to_string)
}

pub fn locale() -> &'static str {
    LOCALE.get_or_init(|| {
        #[cfg(feature = "pseudo-locale")]
        if pseudo::requested() {
            return pseudo::PSEUDO_LOCALE.to_owned();
        }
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

fn render_with_fallback(
    locale: &str,
    id: &str,
    args: &[(&str, Value<'_>)],
    strict_dev: bool,
) -> String {
    #[cfg(feature = "pseudo-locale")]
    if locale == pseudo::PSEUDO_LOCALE {
        return pseudo::render(id, args, strict_dev);
    }
    let result =
        match generated::render_dotted_with_options(locale, id, args, is_rtl_locale(locale)) {
            Ok(rendered) => return rendered,
            Err(generated::RenderError::UnknownLocale) => {
                generated::render_dotted_with_options(ENGLISH, id, args, false)
            }
            Err(error) => {
                if strict_dev {
                    panic!("catalog render failed for {id:?} in locale {locale:?}: {error:?}");
                }
                generated::render_dotted_with_options(ENGLISH, id, args, false)
            }
        };
    match result {
        Ok(rendered) => rendered,
        Err(error) => {
            if strict_dev {
                panic!(
                    "catalog render failed for {id:?} in fallback locale {ENGLISH:?} (requested {locale:?}): {error:?}"
                );
            }
            tracing::error!(message_id = id, ?error, "catalog render failed");
            id.to_owned()
        }
    }
}

pub fn render(locale: &str, id: &str, args: &[(&str, Value<'_>)]) -> String {
    render_with_fallback(locale, id, args, cfg!(any(debug_assertions, test)))
}

/// Render a message without dynamic arguments once per call site.
///
/// The message ID and zero-argument contract are checked at compile time:
///
/// ```
/// let label = solstone_i18n::text!("linux.about.now");
/// assert!(!label.is_empty());
/// ```
///
/// ```compile_fail,E0080
/// let _ = solstone_i18n::text!("linux.definitely.missing");
/// ```
#[macro_export]
macro_rules! text {
    ($id:literal) => {{
        const _: () = $crate::__assert_text_contract($id);
        static TEXT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        TEXT.get_or_init(|| $crate::render($crate::locale(), $id, &[]))
            .as_str()
    }};
}

/// Render a message with named string display arguments for the current process locale.
///
/// The message ID, string-only argument types, and exact argument name set are
/// checked at compile time:
///
/// ```
/// let rendered = solstone_i18n::message!("linux.cli.errorx", "error" => "boom");
/// assert!(!rendered.is_empty());
/// ```
///
/// ```compile_fail,E0080
/// let _ = solstone_i18n::message!("linux.agents.waiting", "count" => 2, "display" => "2");
/// ```
///
/// ```compile_fail,E0080
/// let _ = solstone_i18n::message!("linux.cli.errorx", "error" => "boom", "extra" => "nope");
/// ```
#[macro_export]
macro_rules! message {
    ($id:literal, $($arg:literal => $value:expr),+ $(,)?) => {{
        const _: () = $crate::__assert_message_contract($id, &[$($arg),+]);
        $crate::render($crate::locale(), $id, &[
            $(($arg, $crate::Value::String(&$value.to_string()))),+
        ])
    }};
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
    use std::collections::BTreeSet;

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
        for (language_list, lang, expected) in [
            ("zh_TW:zh:en_US", "zh_TW.UTF-8", "en-US"),
            ("zh_HK:zh_TW:zh:en_US", "zh_HK.UTF-8", "en-US"),
            ("zh_MO:zh", "zh_MO.UTF-8", "en-US"),
            ("zh_Hant:zh:de", "zh_TW.UTF-8", "de"),
            ("zh_Hant_CN:zh:fr", "zh_TW.UTF-8", "fr"),
            ("zh_Latn:zh:it", "en_US.UTF-8", "it"),
            ("zh_TW:zh_CN", "zh_TW.UTF-8", "zh-Hans"),
            ("zh_CN:zh:en_US", "zh_CN.UTF-8", "zh-Hans"),
            ("zh_Hans_TW:zh:en_US", "zh_TW.UTF-8", "zh-Hans"),
            ("zh:en_US", "zh_CN.UTF-8", "zh-Hans"),
        ] {
            let preferences = preferred_languages(Some(language_list), None, None, Some(lang));
            assert_eq!(
                negotiate(&preferences, supported),
                expected,
                "{language_list}"
            );
        }
        let with_hant = &["en-US", "zh-Hans", "zh-Hant"];
        let prefs = preferred_languages(Some("zh_TW:zh:en_US"), None, None, Some("zh_TW.UTF-8"));
        assert_eq!(negotiate(&prefs, with_hant), "zh-Hant");
    }

    #[test]
    fn any_portuguese_system_language_reads_brazilian() {
        for lang in [
            "pt_BR.UTF-8",
            "pt_PT.UTF-8",
            "pt_PT@euro",
            "pt_AO.UTF-8",
            "pt_MZ.UTF-8",
            "pt.UTF-8",
        ] {
            let preferences = preferred_languages(None, None, None, Some(lang));
            assert_eq!(
                negotiate(&preferences, SUPPORTED_LOCALES),
                "pt-BR",
                "{lang}"
            );
        }
        for (language_list, lang, expected) in [
            ("pt_PT:pt:en", "pt_PT.UTF-8", "pt-BR"),
            ("pt_PT:en", "pt_PT.UTF-8", "pt-BR"),
            ("de:pt_PT", "pt_PT.UTF-8", "de"),
        ] {
            let preferences = preferred_languages(Some(language_list), None, None, Some(lang));
            assert_eq!(
                negotiate(&preferences, SUPPORTED_LOCALES),
                expected,
                "{language_list}"
            );
        }
    }

    #[test]
    fn indonesian_and_its_old_code_read_indonesian_and_malay_does_not() {
        for (language_list, lang, expected) in [
            (None, "id_ID.UTF-8", "id"),
            (None, "id.UTF-8", "id"),
            (None, "in_ID.UTF-8", "id"),
            (None, "ms_MY.UTF-8", "en-US"),
            (Some("ms_MY:id_ID:en"), "ms_MY.UTF-8", "id"),
        ] {
            let preferences = preferred_languages(language_list, None, None, Some(lang));
            assert_eq!(
                negotiate(&preferences, SUPPORTED_LOCALES),
                expected,
                "{language_list:?} {lang}"
            );
        }
    }

    #[test]
    fn japanese_and_korean_negotiate_to_packaged_locales() {
        for (language_list, lang, expected) in [
            (None, "ja_JP.UTF-8", "ja"),
            (None, "ja.UTF-8", "ja"),
            (None, "ko_KR.UTF-8", "ko"),
            (None, "ko.UTF-8", "ko"),
            (Some("tr_TR:ja_JP:en"), "tr_TR.UTF-8", "ja"),
            (Some("tr_TR:ko_KR:en"), "tr_TR.UTF-8", "ko"),
            (None, "tr_TR.UTF-8", "en-US"),
        ] {
            let preferences = preferred_languages(language_list, None, None, Some(lang));
            assert_eq!(
                negotiate(&preferences, SUPPORTED_LOCALES),
                expected,
                "{language_list:?} {lang}"
            );
        }
    }

    #[test]
    fn marathi_negotiates_to_its_packaged_locale() {
        for (language_list, lang, expected) in [
            (None, "mr_IN.UTF-8", "mr"),
            (None, "mr.UTF-8", "mr"),
            (Some("tr_TR:mr_IN:en"), "tr_TR.UTF-8", "mr"),
            (Some("hi_IN:mr_IN"), "hi_IN.UTF-8", "hi"),
        ] {
            let preferences = preferred_languages(language_list, None, None, Some(lang));
            assert_eq!(
                negotiate(&preferences, SUPPORTED_LOCALES),
                expected,
                "{language_list:?} {lang}"
            );
        }
    }

    #[test]
    fn vietnamese_negotiates_to_its_packaged_locale() {
        for (language_list, lang, expected) in [
            (None, "vi_VN.UTF-8", "vi"),
            (None, "vi.UTF-8", "vi"),
            (Some("tr_TR:vi_VN:en"), "tr_TR.UTF-8", "vi"),
            (Some("fr_FR:vi_VN"), "fr_FR.UTF-8", "fr"),
        ] {
            let preferences = preferred_languages(language_list, None, None, Some(lang));
            assert_eq!(
                negotiate(&preferences, SUPPORTED_LOCALES),
                expected,
                "{language_list:?} {lang}"
            );
        }
    }

    #[test]
    fn omits_bidi_isolation_marks_for_ltr_locales_and_keeps_them_for_rtl() {
        for ltr in [
            "en-US", "es-419", "de", "it", "te", "th", "hi", "my", "zh-Hans", "fr", "pt-BR", "id",
            "ja", "ko", "mr", "vi",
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

    #[test]
    fn compile_time_contract_checks_accept_valid_and_reject_malformed_shapes() {
        assert_eq!(check_text_contract("linux.about.now"), Ok(()));
        assert!(
            check_text_contract("linux.definitely.missing")
                .unwrap_err()
                .contains("unknown catalog message id")
        );
        assert!(
            check_text_contract("linux.cli.errorx")
                .unwrap_err()
                .contains("requires arguments")
        );
        assert!(
            check_text_contract("linux.agents.waiting")
                .unwrap_err()
                .contains("requires arguments")
        );

        assert_eq!(
            check_message_contract("linux.cli.errorx", &["error"]),
            Ok(())
        );
        assert_eq!(
            check_message_contract("linux.about.block", &["app", "journal"]),
            Ok(())
        );
        // Order-independent set matching on multi-arg string messages.
        assert_eq!(
            check_message_contract("linux.about.block", &["journal", "app"]),
            Ok(())
        );

        // Plural/cardinal key rejected by message!().
        assert!(
            check_message_contract("linux.agents.waiting", &["count", "display"])
                .unwrap_err()
                .contains("string arguments")
        );
        // Extra/unknown argument rejected.
        assert!(
            check_message_contract("linux.cli.errorx", &["error", "extra"])
                .unwrap_err()
                .contains("unknown or extra")
        );
        // Missing argument rejected.
        assert!(
            check_message_contract("linux.about.block", &["app"])
                .unwrap_err()
                .contains("missing required")
        );
        // Duplicate arguments rejected even when every required argument is present
        // or when supplied count matches declared count.
        assert!(
            check_message_contract("linux.cli.errorx", &["error", "error"])
                .unwrap_err()
                .contains("duplicate")
        );
        assert!(
            check_message_contract("linux.about.block", &["app", "journal", "app"])
                .unwrap_err()
                .contains("duplicate")
        );
        assert!(
            check_message_contract("linux.about.block", &["app", "app"])
                .unwrap_err()
                .contains("duplicate")
        );
        // Unknown message ID rejected.
        assert!(
            check_message_contract("linux.definitely.missing", &["error"])
                .unwrap_err()
                .contains("unknown catalog message id")
        );
    }

    #[test]
    fn generated_contracts_match_compiled_catalog_independently() {
        let generated_src = include_str!("generated/mod.rs");
        let mut compiled_ids = BTreeSet::new();
        for line in generated_src.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("(\"")
                && let Some((id, tail)) = rest.split_once("\", MessageId::")
                && !tail.is_empty()
            {
                compiled_ids.insert(id);
            }
        }
        assert!(
            !compiled_ids.is_empty(),
            "failed to extract compiled IDS from generated/mod.rs"
        );

        let contracts_text = std::str::from_utf8(CONTRACTS_DATA).expect("contracts.tsv is UTF-8");
        let mut parsed_contracts: Vec<(&str, Vec<(&str, &str)>)> = Vec::new();
        for line in contracts_text.lines() {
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
                        item.split_once(':')
                            .unwrap_or_else(|| panic!("malformed arg {item:?} in {id:?}"))
                    })
                    .collect()
            };
            parsed_contracts.push((id, args));
        }

        let contract_ids: BTreeSet<&str> = parsed_contracts.iter().map(|(id, _)| *id).collect();
        assert_eq!(
            contract_ids, compiled_ids,
            "build.rs contracts.tsv drifted from generated/mod.rs IDS"
        );

        for (id, args) in &parsed_contracts {
            assert!(
                find_contract_range(id).is_some(),
                "binary search failed to locate {id:?}"
            );
            let sample_args: Vec<(&str, Value<'_>)> = args
                .iter()
                .map(|(name, tag)| {
                    let value = match *tag {
                        "s" => Value::String("sample"),
                        "c" => Value::Cardinal(2),
                        "i" => Value::Integer(2),
                        "b" => Value::Boolean(true),
                        other => panic!("unexpected contract arg tag {other:?} for {id:?}"),
                    };
                    (*name, value)
                })
                .collect();
            let rendered = generated::render_dotted_with_options(ENGLISH, id, &sample_args, false)
                .unwrap_or_else(|err| panic!("contract for {id} failed render: {err:?}"));
            assert_ne!(rendered, *id, "contract for {id} resolved to raw key");
        }
        assert!(find_contract_range("").is_none());
        assert!(find_contract_range("0.before.first").is_none());
        assert!(find_contract_range("zzz.after.last").is_none());
        assert!(find_contract_range("linux.about").is_none());
    }

    #[test]
    #[should_panic(expected = "InvalidArgumentType")]
    fn dev_render_panics_on_string_count_for_cardinal_key() {
        let _ = render(
            ENGLISH,
            "linux.agents.waiting",
            &[
                ("count", Value::String("2")),
                ("display", Value::String("2")),
            ],
        );
    }

    #[test]
    #[should_panic(expected = "UnknownArgument")]
    fn dev_cardinal_panics_on_extra_display_argument() {
        let _ = cardinal(
            "linux.window.takeoutphotos.tile.sending",
            2,
            &[
                ("display", Value::String("2")),
                ("doneDisplay", Value::String("1")),
                ("totalDisplay", Value::String("2")),
            ],
        );
    }

    #[test]
    #[should_panic(expected = "MissingArgument")]
    fn dev_render_panics_on_missing_argument() {
        let _ = render(ENGLISH, "linux.cli.errorx", &[]);
    }

    #[test]
    #[should_panic(expected = "DuplicateArgument")]
    fn dev_cardinal_panics_on_duplicate_count_argument() {
        let _ = cardinal(
            "linux.agents.waiting",
            2,
            &[
                ("count", Value::Cardinal(2)),
                ("display", Value::String("2")),
            ],
        );
    }

    #[test]
    #[should_panic(expected = "UnknownMessage")]
    fn dev_render_panics_on_unknown_message_id() {
        let _ = render(ENGLISH, "linux.definitely.missing", &[]);
    }

    #[test]
    #[should_panic(expected = "OutOfRange")]
    fn dev_render_panics_on_out_of_range_cardinal() {
        let _ = render(
            ENGLISH,
            "linux.agents.waiting",
            &[
                ("count", Value::Cardinal(i64::MAX)),
                ("display", Value::String("max")),
            ],
        );
    }

    #[test]
    #[should_panic(expected = "OutOfRange")]
    fn dev_cardinal_panics_on_negative_out_of_range_count() {
        let _ = cardinal(
            "linux.agents.waiting",
            i64::MIN,
            &[("display", Value::String("min"))],
        );
    }

    #[test]
    #[should_panic(expected = "MissingArgument")]
    fn dev_unknown_locale_fallback_still_panics_on_missing_argument() {
        let _ = render("xx-YY", "linux.cli.errorx", &[]);
    }

    #[test]
    #[should_panic(expected = "InvalidArgumentType")]
    fn dev_unknown_locale_fallback_still_panics_on_wrong_argument_type() {
        let _ = render(
            "xx-YY",
            "linux.agents.waiting",
            &[
                ("count", Value::String("2")),
                ("display", Value::String("2")),
            ],
        );
    }

    #[test]
    fn valid_calls_and_unknown_locale_fallback_succeed_without_panicking() {
        let plain = text!("linux.about.now");
        assert_ne!(plain, "linux.about.now");

        let msg = message!("linux.cli.errorx", "error" => "boom");
        assert_ne!(msg, "linux.cli.errorx");

        let singular = cardinal(
            "linux.agents.waiting",
            1,
            &[("display", Value::String("1"))],
        );
        let plural = cardinal(
            "linux.agents.waiting",
            2,
            &[("display", Value::String("2"))],
        );
        assert_ne!(singular, "linux.agents.waiting");
        assert_ne!(plural, "linux.agents.waiting");
        assert_ne!(singular, plural);

        for loc in ["en-US", "de", "fr"] {
            let localized = render(
                loc,
                "linux.agents.waiting",
                &[
                    ("count", Value::Cardinal(2)),
                    ("display", Value::String("2")),
                ],
            );
            assert_ne!(localized, "linux.agents.waiting", "locale {loc}");
        }

        // Unsupported locale falls back cleanly to English without panicking.
        let fallback_plain = render("xx-YY", "linux.about.now", &[]);
        let english_plain = render(ENGLISH, "linux.about.now", &[]);
        assert_eq!(fallback_plain, english_plain);

        let fallback_plural = render(
            "xx-YY",
            "linux.agents.waiting",
            &[
                ("count", Value::Cardinal(2)),
                ("display", Value::String("2")),
            ],
        );
        let english_plural = render(
            ENGLISH,
            "linux.agents.waiting",
            &[
                ("count", Value::Cardinal(2)),
                ("display", Value::String("2")),
            ],
        );
        assert_eq!(fallback_plural, english_plural);
    }

    #[test]
    fn not_presented_phrase_splits_into_two_parts_in_every_locale() {
        for loc in locales::SUPPORTED_LOCALES {
            let phrase = render(loc, "linux.copy.notpresented", &[]);
            let parts: Vec<&str> = phrase.split('·').map(str::trim).collect();
            assert_eq!(parts.len(), 2, "locale {loc}: {phrase:?}");
            assert!(
                parts.iter().all(|part| !part.is_empty()),
                "locale {loc}: {phrase:?}"
            );
            if *loc == ENGLISH {
                assert_eq!(parts, vec!["not", "presented"]);
            }
        }
    }

    #[test]
    fn release_fallback_preserves_existing_owner_visible_behavior() {
        let rtl_fallback = render_with_fallback(
            "ar",
            "linux.cli.errorx",
            &[("error", Value::String("x"))],
            false,
        );
        let english = render(
            ENGLISH,
            "linux.cli.errorx",
            &[("error", Value::String("x"))],
        );
        assert_eq!(rtl_fallback, english);
        assert!(
            !rtl_fallback.contains('\u{2068}') && !rtl_fallback.contains('\u{2069}'),
            "{rtl_fallback:?}"
        );

        let malformed = render_with_fallback(
            ENGLISH,
            "linux.agents.waiting",
            &[
                ("count", Value::String("2")),
                ("display", Value::String("2")),
            ],
            false,
        );
        assert_eq!(malformed, "linux.agents.waiting");
    }
}
