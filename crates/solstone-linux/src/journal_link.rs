// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! An opaque journal destination, or a shared space to join. Never decode the
//! destination, and never include either one in diagnostics.

use std::fmt::Write as _;

/// The journal's join screen. The space ref follows, percent-encoded.
const JOIN_PATH: &str = "/app/experiences/?join=";
const SPACE_PREFIX: &str = "at:space/";
const SPACE_COLLECTION: &str = "app.solstone.memory.shared";
const SPACE_MAX: usize = 2048;

pub enum Incoming {
    Other,
    Invalid,
    /// `solstone://journal` (optional trailing `/`): open or focus the journal.
    Journal,
    Open(String),
    /// `solstone://tile/<tile id>`: open that tile in its own window.
    Tile(String),
}

pub fn classify(url: &str) -> Incoming {
    if let Some(journal) = classify_journal(url) {
        return journal;
    }
    let Some((scheme, rest)) = url.split_once(':') else {
        return Incoming::Other;
    };
    if scheme.eq_ignore_ascii_case("solstone") {
        if rest
            .get(..6)
            .is_some_and(|host| host.eq_ignore_ascii_case("//pair"))
        {
            return Incoming::Other;
        }
        if let Some(join) = classify_social(rest) {
            return join;
        }
        if let Some(tile) = classify_tile(rest) {
            return tile;
        }
        let Some((authority, token)) = rest.split_once('#') else {
            return Incoming::Invalid;
        };
        // Some browsers hand the link over with an empty root path: `solstone://open/#…`.
        let address_ok = ["//open", "//open/"]
            .iter()
            .any(|address| authority.eq_ignore_ascii_case(address));
        return if address_ok && valid_token(token) {
            Incoming::Open(format!("/app/open/{token}"))
        } else {
            Incoming::Invalid
        };
    }
    if scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http") {
        return classify_web(scheme, rest);
    }
    Incoming::Other
}

fn classify_web(scheme: &str, rest: &str) -> Incoming {
    let Some(without_slashes) = rest.strip_prefix("//") else {
        return Incoming::Other;
    };
    let (before_fragment, token) = match without_slashes.split_once('#') {
        Some((before, fragment)) => (before, Some(fragment)),
        None => (without_slashes, None),
    };
    let (before_query, query) = match before_fragment.split_once('?') {
        Some((before, q)) => (before, Some(q)),
        None => (before_fragment, None),
    };
    let Some((authority, path)) = before_query.split_once('/') else {
        return Incoming::Other;
    };
    let host = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host_and_port)| host_and_port);
    let host = host.split_once(':').map_or(host, |(h, _)| h);
    if !host.eq_ignore_ascii_case("go.solstone.app") || !(path == "j" || path.starts_with("j/")) {
        return Incoming::Other;
    }
    // A query on the web link carries nothing of ours (chat apps append their own),
    // so it is ignored as long as it contains no control or whitespace bytes.
    let query_ok = query.is_none_or(|q| {
        !q.bytes()
            .any(|b| b.is_ascii_control() || b.is_ascii_whitespace())
    });
    if scheme.eq_ignore_ascii_case("https")
        && authority.eq_ignore_ascii_case("go.solstone.app")
        && path == "j"
        && query_ok
        && let Some(token) = token
        && valid_token(token)
    {
        Incoming::Open(format!("/app/open/{token}"))
    } else {
        Incoming::Invalid
    }
}

/// `solstone://journal` (with optional single trailing `/`) brings the journal forward.
/// Any other input whose trimmed form targets `solstone://` with host `journal` is invalid.
fn classify_journal(url: &str) -> Option<Incoming> {
    if url.eq_ignore_ascii_case("solstone://journal")
        || url.eq_ignore_ascii_case("solstone://journal/")
    {
        return Some(Incoming::Journal);
    }
    let trimmed = url.trim();
    let prefix = trimmed.get(..11)?;
    if !prefix.eq_ignore_ascii_case("solstone://") {
        return None;
    }
    let rest = &trimmed[11..];
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = authority
        .rsplit('@')
        .next()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("");
    host.eq_ignore_ascii_case("journal")
        .then_some(Incoming::Invalid)
}

/// `solstone://tile/<tile id>`, with at most one trailing `/`, and nothing
/// else: no query, no fragment. The id is exact (lowercase). `None` when the
/// authority isn't `tile`.
fn classify_tile(rest: &str) -> Option<Incoming> {
    let authority = rest.strip_prefix("//")?.split(['/', '?', '#']).next()?;
    if !authority.eq_ignore_ascii_case("tile") {
        return None;
    }
    let id = rest[2 + authority.len()..]
        .strip_prefix('/')
        .map(|id| id.strip_suffix('/').unwrap_or(id));
    Some(match id {
        Some(id) if crate::tiles::valid_tile_id(id) => Incoming::Tile(id.to_owned()),
        _ => Incoming::Invalid,
    })
}

/// `solstone://social/join?space=<space ref>`. `None` when the authority isn't `social`.
fn classify_social(rest: &str) -> Option<Incoming> {
    let authority = rest.strip_prefix("//")?.split(['/', '?', '#']).next()?;
    if !authority.eq_ignore_ascii_case("social") {
        return None;
    }
    let path = rest[2 + authority.len()..]
        .strip_prefix("/join?space=")
        .filter(|value| !value.contains(['&', '#']))
        .and_then(percent_decode)
        .filter(|space| valid_space(space))
        .map(|space| format!("{JOIN_PATH}{}", encode_component(&space)));
    Some(path.map_or(Incoming::Invalid, Incoming::Open))
}

pub fn valid_path(path: &str) -> bool {
    path.strip_prefix("/app/open/").is_some_and(valid_token) || valid_social_join_path(path)
}

/// Whether `path` is a canonical social space join path (`/app/experiences/?join=...`).
pub fn valid_social_join_path(path: &str) -> bool {
    social_join_space_ref(path).is_some()
}

/// Whether `space` is a valid shared-space reference.
pub fn valid_space_ref(space: &str) -> bool {
    valid_space(space)
}

/// Extracts and validates the decoded space reference from a canonical social join path.
pub fn social_join_space_ref(path: &str) -> Option<String> {
    let encoded = path.strip_prefix(JOIN_PATH)?;
    let space = percent_decode(encoded)?;
    (valid_space(&space) && encode_component(&space) == encoded).then_some(space)
}

/// Builds the canonical journal join path for a validated space reference.
pub fn social_join_path(space: &str) -> Option<String> {
    valid_space(space).then(|| format!("{JOIN_PATH}{}", encode_component(space)))
}

/// `at:space/<did>/app.solstone.memory.shared/<record key>`.
fn valid_space(space: &str) -> bool {
    let Some(rest) = space
        .strip_prefix(SPACE_PREFIX)
        .filter(|_| space.len() <= SPACE_MAX)
    else {
        return false;
    };
    let mut parts = rest.split('/');
    matches!(
        (parts.next(), parts.next(), parts.next(), parts.next()),
        (Some(did), Some(SPACE_COLLECTION), Some(key), None) if valid_did(did) && valid_record_key(key)
    )
}

fn valid_did(did: &str) -> bool {
    if let Some(id) = did.strip_prefix("did:plc:") {
        return id.len() == 24 && id.bytes().all(|b| matches!(b, b'a'..=b'z' | b'2'..=b'7'));
    }
    // A port is written `%3A` inside the host.
    did.strip_prefix("did:web:").is_some_and(|host| {
        !host.is_empty()
            && !host.starts_with("%3A")
            && host.split("%3A").all(|piece| {
                piece
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
            })
    })
}

/// atproto record-key syntax: also never `.` or `..`.
fn valid_record_key(key: &str) -> bool {
    (1..=512).contains(&key.len())
        && key != "."
        && key != ".."
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'~' | b':' | b'-'))
}

/// Strict percent-decoding to UTF-8. A stray `%` refuses the whole value.
fn percent_decode(value: &str) -> Option<String> {
    if value.len() > 3 * SPACE_MAX {
        return None;
    }
    let hex = |b: &u8| char::from(*b).to_digit(16);
    let mut bytes = Vec::with_capacity(value.len());
    let mut rest = value.as_bytes();
    while let Some((&byte, tail)) = rest.split_first() {
        rest = tail;
        if byte == b'%' {
            let (high, low) = (hex(rest.first()?)?, hex(rest.get(1)?)?);
            bytes.push((high * 16 + low) as u8);
            rest = &rest[2..];
        } else {
            bytes.push(byte);
        }
    }
    String::from_utf8(bytes).ok()
}

/// `encodeURIComponent`: everything but `A-Z a-z 0-9 - _ . ! ~ * ' ( )` as `%XX`.
fn encode_component(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len() * 3);
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    encoded
}

fn valid_token(token: &str) -> bool {
    let (sealed, moment) = token
        .split_once('~')
        .map_or((token, None), |(s, m)| (s, Some(m)));
    !sealed.is_empty()
        && sealed.len() <= 512
        && sealed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        && moment.is_none_or(|m| m.len() == 6 && m.bytes().all(|b| b.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shared_journal_fixture_vector_has_the_same_grammar_verdicts() {
        let vector: serde_json::Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/journal-link-vector.json"
        ))
        .unwrap();
        for row in vector["links"].as_array().unwrap() {
            let token = row["t"].as_str().unwrap();
            let expected = row["app_grammar"].as_bool().unwrap();
            for url in [
                format!("solstone://open#{token}"),
                format!("https://go.solstone.app/j#{token}"),
                format!("https://go.solstone.app/j?utm_source=chatgpt.com#{token}"),
            ] {
                assert_eq!(
                    matches!(classify(&url), Incoming::Open(_)),
                    expected,
                    "{} ({url})",
                    row["id"]
                );
            }
        }
    }

    #[test]
    fn the_shared_space_invite_vector_has_the_same_verdicts_and_journal_paths() {
        let vector: serde_json::Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/journal-link-vector.json"
        ))
        .unwrap();
        let invites = vector["space_invites"]["invites"].as_array().unwrap();
        assert!(invites.len() > 50);
        for row in invites {
            let id = &row["id"];
            assert_eq!(row["app_grammar"].as_bool(), Some(row["path"].is_string()));
            match (classify(row["url"].as_str().unwrap()), row["path"].as_str()) {
                (Incoming::Open(path), Some(expected)) => {
                    assert_eq!(path, expected, "{id}");
                    assert!(valid_path(&path), "{id}");
                }
                (Incoming::Invalid, None) => {}
                _ => panic!("unexpected verdict for {id}"),
            }
        }
    }

    #[test]
    fn a_space_invite_opens_the_join_screen_with_the_encoded_ref() {
        let space = "at:space/did:web:journal.example.com%3A8443/app.solstone.memory.shared/3l~a:b";
        let encoded = "at%3Aspace%2Fdid%3Aweb%3Ajournal.example.com%253A8443%2Fapp.solstone.memory.shared%2F3l~a%3Ab";
        for link in [
            format!("solstone://social/join?space={encoded}"),
            format!("Solstone://Social/join?space={}", space.replace('%', "%25")),
        ] {
            let Incoming::Open(path) = classify(&link) else {
                panic!("valid invite rejected");
            };
            assert_eq!(path, format!("/app/experiences/?join={encoded}"));
            assert!(valid_path(&path));
        }
        for path in [
            "/app/experiences/?join=".to_owned(),
            format!("/app/experiences/?join={space}"),
            format!("/app/experiences/?join={}", encoded.replace("%2F", "%2f")),
            format!("/app/experiences/?join={encoded}&x=1"),
            format!("/app/experiences/?join={encoded}#x"),
            format!("/app/experiences?join={encoded}"),
            format!("/app/experiences/?space={encoded}"),
            format!("/app/open/?join={encoded}"),
        ] {
            assert!(!valid_path(&path), "expected reject: {path}");
        }
        for link in ["solstone://social#abc", "solstone://social/join#abc"] {
            assert!(matches!(classify(link), Incoming::Invalid));
        }
    }

    #[test]
    fn social_join_helpers_round_trip_valid_space_refs_and_reject_others() {
        let space =
            "at:space/did:plc:abcdefghijklmnopqrstuvwx/app.solstone.memory.shared/3lbtb5mvqxk2c";
        assert!(valid_space_ref(space));
        let path = social_join_path(space).unwrap();
        assert!(valid_social_join_path(&path));
        assert_eq!(social_join_space_ref(&path).as_deref(), Some(space));
        assert!(!valid_social_join_path("/app/open/opaque~090020"));
        assert_eq!(social_join_space_ref("/app/open/opaque~090020"), None);
        assert!(!valid_space_ref(
            "at:space/did:plc:short/app.solstone.memory.shared/3l"
        ));
        assert_eq!(social_join_path("not-a-space"), None);
    }

    #[test]
    fn journal_links_keep_the_exact_opaque_target_and_reject_other_url_parts() {
        for prefix in [
            "solstone://open#",
            "solstone://open/#",
            "SOLSTONE://OPEN/#",
            "https://go.solstone.app/j#",
            "HTTPS://GO.SOLSTONE.APP/j#",
            "https://go.solstone.app/j?#",
            "https://go.solstone.app/j?utm_source=chatgpt.com#",
            "https://go.solstone.app/j?a=1&b=2/3@x:4#",
        ] {
            for token in ["Ab_-9", "Ab_-9~090020", "A~256199"] {
                let Incoming::Open(path) = classify(&format!("{prefix}{token}")) else {
                    panic!("valid link rejected: {prefix}{token}");
                };
                assert_eq!(path, format!("/app/open/{token}"));
                assert!(valid_path(&path));
            }
        }
        assert!(valid_token(&"A".repeat(512)));
        for token in [
            "",
            "abc=",
            "abc%2F",
            "abc/",
            "abc#def",
            "abc?x=1",
            "abc~0900",
            "abc~090020~000000",
            "abc~１２３４５６",
            &"A".repeat(513),
        ] {
            for prefix in [
                "solstone://open#",
                "solstone://open/#",
                "https://go.solstone.app/j#",
                "https://go.solstone.app/j?utm_source=chatgpt.com#",
            ] {
                assert!(
                    matches!(classify(&format!("{prefix}{token}")), Incoming::Invalid),
                    "expected invalid: {prefix}{token}"
                );
            }
        }
        for link in [
            "solstone://open",
            "solstone://open//#abc",
            "solstone://open/x#abc",
            "solstone://open?x#abc",
            "solstone://open/?x#abc",
            "solstone://open.evil#abc",
            "solstone://open:99#abc",
            "solstone://user@open#abc",
            "solstone://open/../#abc",
            "https://go.solstone.app/j",
            "https://go.solstone.app/j?utm_source=chatgpt.com",
            "https://go.solstone.app/j/#abc",
            "https://go.solstone.app/j/x#abc",
            "https://go.solstone.app/j/../j#abc",
            "https://go.solstone.app:443/j#abc",
            "https://go.solstone.app:/j#abc",
            "https://user@go.solstone.app/j#abc",
            "https://user:pass@go.solstone.app/j#abc",
            "https://@go.solstone.app/j#abc",
            "https://go.solstone.app/j?bad space#abc",
            "https://go.solstone.app/j?bad\nline#abc",
            "http://go.solstone.app/j#abc",
        ] {
            assert!(
                matches!(classify(link), Incoming::Invalid),
                "expected invalid: {link}"
            );
        }
        for other in [
            "solstone://pair#abc",
            "https://go.solstone.app/p#abc",
            "https://go.solstone.app/p/#abc",
            "https://go.solstone.app/J#abc",
            "https://go.solstone.app/journal#abc",
            "https://go.solstone.app#abc",
            "https://evil.solstone.app/j#abc",
            "https://go.solstone.app.evil/j#abc",
            "https://go.solstone.app@evil.example/j#abc",
            "https://go.solstone.app:443@evil.example/j#abc",
            "https://go.solstone.app./j#abc",
        ] {
            assert!(
                matches!(classify(other), Incoming::Other),
                "expected other: {other}"
            );
        }
        for path in [
            "/",
            "/app/open/abc?x",
            "//other/app/open/abc",
            "/app/open/abc/../",
        ] {
            assert!(!valid_path(path));
        }
    }

    #[test]
    fn tile_links_name_exactly_one_tile() {
        let id = "tl_0123456789abcdef01234567";
        for link in [
            format!("solstone://tile/{id}"),
            format!("solstone://tile/{id}/"),
            format!("SOLSTONE://TILE/{id}"),
        ] {
            assert!(
                matches!(classify(&link), Incoming::Tile(ref t) if t == id),
                "expected a tile: {link}"
            );
        }
        for link in [
            "solstone://tile/".to_owned(),
            "solstone://tile".to_owned(),
            format!("solstone://tile/{id}//"),
            format!("solstone://tile/{id}?x=1"),
            format!("solstone://tile/{id}#x"),
            format!("solstone://tile/{id}/more"),
            "solstone://tile/tl_0123456789ABCDEF01234567".to_owned(),
            "solstone://tile/tl_0123456789abcdef0123456".to_owned(),
            "solstone://tile/../0123456789abcdef01234567".to_owned(),
            format!("solstone://tile/x{id}"),
        ] {
            assert!(
                matches!(classify(&link), Incoming::Invalid),
                "expected invalid: {link}"
            );
        }
        assert!(matches!(
            classify(&format!("solstone://tiles/{id}")),
            Incoming::Invalid
        ));
    }

    #[test]
    fn journal_root_deep_link_grammar_is_strict_ascii() {
        for valid in [
            "solstone://journal",
            "solstone://journal/",
            "SOLSTONE://JOURNAL",
            "SolStone://Journal/",
        ] {
            assert!(
                matches!(classify(valid), Incoming::Journal),
                "expected journal: {valid}"
            );
        }
        for invalid in [
            "solstone://journal/open",
            "solstone://journal/agents",
            "solstone://journal//",
            "solstone://journal?x=1",
            "solstone://journal?",
            "solstone://journal#frag",
            "solstone://journal#",
            "solstone://user@journal",
            "solstone://user:pass@journal",
            "solstone://pair@journal",
            "solstone://journal:443",
            " solstone://journal",
            "solstone://journal ",
            "solstone://journal\n",
            "\u{00A0}solstone://journal",
        ] {
            assert!(
                matches!(classify(invalid), Incoming::Invalid),
                "expected invalid: {invalid}"
            );
        }
        for not_journal in [
            "ſolstone://journal",
            "solſtone://journal",
            " solstone://open#abc",
            " solstone://pair#FRAG",
            "https://go.solstone.app/journal#abc",
        ] {
            assert!(
                matches!(classify(not_journal), Incoming::Other),
                "expected other: {not_journal}"
            );
        }
        assert!(matches!(classify("solstone://journals"), Incoming::Invalid));
    }
}
