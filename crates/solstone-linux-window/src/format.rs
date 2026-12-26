// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use gtk::glib;
use num_format::{Buffer, Locale, SystemLocale, ToFormattedStr};

pub fn wrap_label(label: &gtk::Label) {
    label.set_wrap(true);
    if solstone_i18n::locale() != "ko" {
        return;
    }

    // Word attributes leave Pango free to wrap an oversized word by character.
    label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    let original = label.attributes();
    let update = move |label: &gtk::Label| {
        let attrs = original
            .as_ref()
            .and_then(gtk::pango::AttrList::copy)
            .unwrap_or_default();
        for range in korean_words(&label.text()) {
            let mut word = gtk::pango::AttrInt::new_word();
            word.set_start_index(range.start as u32);
            word.set_end_index(range.end as u32);
            attrs.insert(word);
        }
        label.set_attributes(Some(&attrs));
    };
    update(label);
    label.connect_label_notify(update);
}

fn korean_words(text: &str) -> impl Iterator<Item = std::ops::Range<usize>> {
    let mut start = 0;
    text.split_inclusive(char::is_whitespace)
        .filter_map(move |part| {
            let word = part.trim_end();
            let range = start..start + word.len();
            start += part.len();
            word.contains(|c| matches!(c, '가'..='힣' | '\u{1100}'..='\u{11ff}' | 'ㄱ'..='ㆎ'))
                .then_some(range)
        })
}

pub fn format_integer<T: ToFormattedStr>(n: T) -> String {
    if let Ok(locale) = SystemLocale::default() {
        let mut buf = Buffer::default();
        buf.write_formatted(&n, &locale);
        buf.to_string()
    } else {
        let mut buf = Buffer::default();
        buf.write_formatted(&n, &Locale::en);
        buf.to_string()
    }
}

#[cfg(test)]
pub fn format_timestamp(epoch_secs: f64) -> String {
    if let Ok(dt) = glib::DateTime::from_unix_local(epoch_secs as i64)
        && let Ok(s) = dt.format("%c")
    {
        return s.to_string();
    }
    format_integer(epoch_secs as i64)
}

/// An RFC 3339 time as a date alone in local time, such as `october 20, 2026`.
pub fn format_date(rfc3339: &str) -> Option<String> {
    let moment = glib::DateTime::from_iso8601(rfc3339, None).ok()?;
    Some(date_text(&moment.to_local().ok()?))
}

/// A Unix time as a date alone in local time.
pub fn format_unix_date(epoch_secs: i64) -> Option<String> {
    let local = glib::DateTime::from_unix_local(epoch_secs).ok()?;
    Some(date_text(&local))
}

fn date_text(at: &glib::DateTime) -> String {
    solstone_linux::shell_model::full_date(
        at.year(),
        at.month().unsigned_abs(),
        at.day_of_month().unsigned_abs(),
    )
}

pub fn parse_integer(text: &str) -> Option<i64> {
    let text = text.trim();
    if let Ok(value) = text.parse() {
        return Some(value);
    }
    let locale = SystemLocale::default().ok()?;
    let separator = locale.separator();
    if separator.is_empty() {
        return None;
    }
    let value = text.replace(separator, "").parse::<i64>().ok()?;
    (format_integer(value) == text).then_some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn korean_words_use_byte_offsets_and_keep_counts_with_their_suffix() {
        let text = "🍊  어제의 대화와\n5개월 \u{2068}5\u{2069}개월 ID-123";
        let words: Vec<_> = super::korean_words(text)
            .map(|range| &text[range])
            .collect();
        assert_eq!(
            words,
            ["어제의", "대화와", "5개월", "\u{2068}5\u{2069}개월"]
        );
    }

    #[test]
    fn format_integer_fallback_does_not_panic() {
        let s1 = format_integer(1000);
        assert!(!s1.is_empty());
        let s2 = format_integer(0);
        assert_eq!(s2, "0");
        let s3 = format_integer(-42);
        assert!(s3.contains("42"));
    }

    #[test]
    fn a_date_is_only_a_date() {
        let date = format_date("2026-10-20T12:00:00-07:00").unwrap();
        assert!(date.starts_with("october "), "{date}");
        assert!(date.ends_with(", 2026"), "{date}");
        assert!(!date.contains(':'), "{date}");
        assert_eq!(format_date("not a time"), None);
        assert_eq!(format_date(""), None);
    }

    #[test]
    fn format_timestamp_does_not_panic() {
        let s = format_timestamp(1700000000.0);
        assert!(!s.is_empty());
    }
}
