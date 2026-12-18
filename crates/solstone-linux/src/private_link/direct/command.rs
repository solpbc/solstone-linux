// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use super::{ConfirmOutcome, Error, MarkComparison, Session, Slot, State, enroll_in};
use crate::private_link::{
    PrivateStateError, PrivateStateLock, config_persist_error, private_config_paths,
    sanitize_link_authority, save_linked_stream,
};
use solstone_i18n::text;
use spl_core::pairlink::v2::Invitation;
use std::{
    fs::File,
    io::{Read, Write},
    path::Path,
    time::Duration,
};
use tokio::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Held,
    Incomplete,
    Mismatch,
    Interrupted,
    Invalid,
    Unpaired,
    Occupied,
    Incompatible,
    NothingToClear,
    Unfinished,
    Connected,
    AlreadyConfirmed,
    Ended,
    Kept,
    Abandoned,
}

impl Outcome {
    pub(crate) fn render<'a>(self, output: &'a mut dyn Write, errors: &'a mut dyn Write) -> i32 {
        let output = match self {
            Self::AlreadyConfirmed | Self::Connected | Self::Abandoned => output,
            _ => errors,
        };
        let line = |out: &mut dyn Write, s: &str| {
            let _ = writeln!(out, "{s}");
        };
        match self {
            Self::AlreadyConfirmed => {
                line(output, crate::journal_mark::confirm_done());
                return 0;
            }
            Self::Connected => {
                line(output, text!("linux.pair.connected"));
                return 0;
            }
            Self::Incomplete | Self::Held => {
                if self == Self::Incomplete {
                    line(output, text!("linux.pair.incomplete"));
                }
                line(output, crate::journal_mark::held_first_sentence());
                line(output, crate::journal_mark::run_line());
                line(output, text!("linux.pair.restart"));
                line(output, "solstone-linux confirm --start-over");
                return 5;
            }
            Self::Mismatch => line(output, text!("linux.pair.mismatch")),
            Self::Invalid => line(output, text!("linux.pair.invalid")),
            Self::Unpaired => line(output, crate::journal_mark::confirm_unpaired()),
            Self::Interrupted => line(output, text!("linux.pair.interrupted")),
            Self::Occupied => line(output, text!("linux.pair.alreadypaired")),
            Self::Incompatible => line(output, text!("linux.pair.incompatible")),
            Self::NothingToClear => line(output, text!("linux.pair.nothingtoclear")),
            Self::Unfinished => {
                line(output, text!("linux.pair.unfinished"));
                line(output, text!("linux.pair.pending"));
                line(output, crate::journal_mark::run_line());
                line(output, text!("linux.pair.restart"));
                line(output, "solstone-linux confirm --start-over");
                return 5;
            }
            Self::Ended => {
                line(output, text!("linux.pair.ended"));
                line(output, text!("linux.pair.endedbody"));
                line(output, text!("linux.copy.pairagain"));
            }
            Self::Kept => line(output, text!("linux.pair.keep")),
            Self::Abandoned => {
                line(output, text!("linux.pair.cleared"));
                return 0;
            }
        }
        1
    }
}

pub(crate) fn has_keyed_fields(bytes: &[u8]) -> bool {
    struct Key(bool);
    impl<'de> serde::Deserialize<'de> for Key {
        fn deserialize<D: serde::Deserializer<'de>>(
            deserializer: D,
        ) -> std::result::Result<Self, D::Error> {
            struct KeyVisitor;
            impl serde::de::Visitor<'_> for KeyVisitor {
                type Value = Key;
                fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                    f.write_str("a JSON object key")
                }
                fn visit_str<E: serde::de::Error>(
                    self,
                    value: &str,
                ) -> std::result::Result<Self::Value, E> {
                    Ok(Key(matches!(value, "spl2" | "checksum")))
                }
            }
            deserializer.deserialize_str(KeyVisitor)
        }
    }
    struct Probe(bool);
    impl<'de> serde::Deserialize<'de> for Probe {
        fn deserialize<D: serde::Deserializer<'de>>(
            deserializer: D,
        ) -> std::result::Result<Self, D::Error> {
            struct MapVisitor;
            impl<'de> serde::de::Visitor<'de> for MapVisitor {
                type Value = Probe;
                fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                    f.write_str("a JSON object")
                }
                fn visit_map<A: serde::de::MapAccess<'de>>(
                    self,
                    mut map: A,
                ) -> std::result::Result<Self::Value, A::Error> {
                    let mut found = false;
                    while let Some(Key(is_keyed)) = map.next_key::<Key>()? {
                        found |= is_keyed;
                        let _ = map.next_value::<serde::de::IgnoredAny>()?;
                    }
                    Ok(Probe(found))
                }
            }
            deserializer.deserialize_map(MapVisitor)
        }
    }
    serde_json::from_slice::<Probe>(bytes).is_ok_and(|probe| probe.0)
}

fn storage(_: impl Sized) -> PrivateStateError {
    PrivateStateError::MalformedCredential
}

pub(crate) async fn setup(
    lock: PrivateStateLock,
    link: Invitation,
    state_dir: &Path,
    label: &str,
    stream: Option<&str>,
    mark: Option<&str>,
) -> Result<Outcome, PrivateStateError> {
    crate::journal_mark::prepare_keyed_setup(&lock).await?;
    let root = lock.root().to_owned();
    let mut slot = Slot::with_lock(lock);
    let deadline = Instant::now() + Duration::from_secs(30);
    let staged = match enroll_in(&mut slot, link, label, deadline).await {
        Ok(staged) => staged,
        Err(Error::Occupied) => return Ok(Outcome::Occupied),
        Err(Error::Storage) => return Err(PrivateStateError::MalformedCredential),
        Err(_) => return Ok(Outcome::Interrupted),
    };
    let session = Session::from_snapshot(slot, staged.snapshot)
        .map_err(storage)?
        .ok_or(PrivateStateError::MalformedCredential)?;
    if session.state() != State::Unconfirmed {
        return Err(PrivateStateError::MalformedCredential);
    }
    let paths = private_config_paths(&root);
    sanitize_link_authority(&paths).map_err(config_persist_error)?;
    if let Some(stream) = stream {
        save_linked_stream(&paths, stream).map_err(config_persist_error)?;
    }
    crate::sync_health::forget_paired_journal(state_dir);
    crate::journal_origin::forget_or_warn(&root, "cli-setup");
    finish(session, mark, false).await
}

pub(crate) async fn confirm(
    root: &Path,
    mark: Option<&str>,
    start_over: bool,
) -> Result<Option<Outcome>, PrivateStateError> {
    let Some(bytes) = Slot::probe(root).map_err(storage)? else {
        return Ok(start_over.then_some(Outcome::NothingToClear));
    };
    if !has_keyed_fields(&bytes) {
        serde_json::from_slice::<super::super::Credential>(&bytes).map_err(storage)?;
        return Ok(start_over.then_some(Outcome::NothingToClear));
    }
    let slot = Slot::with_lock(PrivateStateLock::acquire(root)?);
    let snapshot = slot.load().map_err(storage)?;
    if !snapshot.matches_bytes(&bytes) {
        return Err(PrivateStateError::CredentialChanged);
    }
    let Some(session) = Session::from_snapshot(slot, snapshot).map_err(storage)? else {
        return Ok(Some(if start_over {
            Outcome::NothingToClear
        } else {
            Outcome::Unpaired
        }));
    };
    finish(session, mark, start_over).await.map(Some)
}

async fn prompt(message: &str) -> Option<String> {
    use rustix::fs::{Mode, OFlags, open};
    use tokio::signal::unix::{SignalKind, signal};
    let flags = OFlags::RDWR | OFlags::CLOEXEC | OFlags::NONBLOCK;
    let mut tty = File::from(open("/dev/tty", flags, Mode::empty()).ok()?);
    let mut interrupt = signal(SignalKind::interrupt()).ok()?;
    let mut hangup = signal(SignalKind::hangup()).ok()?;
    let (wake, cancel) = std::os::unix::net::UnixStream::pair().ok()?;
    writeln!(tty, "{message}").ok()?;
    let mut reader = tokio::task::spawn_blocking(move || read_answer(tty, cancel));
    tokio::select! {
        biased;
        _ = interrupt.recv() => {}
        _ = hangup.recv() => {}
        result = &mut reader => return result.ok().flatten(),
    }
    drop(wake);
    let _ = reader.await;
    None
}

fn read_answer(mut tty: File, cancel: std::os::unix::net::UnixStream) -> Option<String> {
    use rustix::event::{PollFd, PollFlags, poll};
    let mut line = [0u8; 1025];
    let mut used = 0;
    loop {
        let mut fds = [
            PollFd::new(&tty, PollFlags::IN),
            PollFd::new(&cancel, PollFlags::IN),
        ];
        poll(&mut fds, None).ok()?;
        if !fds[1].revents().is_empty() || !fds[0].revents().contains(PollFlags::IN) {
            return None;
        }
        let n = tty.read(&mut line[used..]).ok()?;
        used += n;
        if n == 0 || used == line.len() {
            return None;
        }
        if let Some(pos) = line[..used].iter().position(|&b| b == b'\n') {
            return Some(std::str::from_utf8(&line[..pos]).ok()?.trim().to_owned());
        }
    }
}

async fn finish(
    session: Session,
    mark: Option<&str>,
    start_over: bool,
) -> Result<Outcome, PrivateStateError> {
    if start_over {
        if session.state() == State::Confirmed {
            return Ok(Outcome::NothingToClear);
        }
        let choice = prompt(&format!(
            "{}\n{}\n[1] {}\n2 {}",
            text!("linux.pair.abandon"),
            text!("linux.pair.abandonbody"),
            text!("linux.pair.keep"),
            text!("linux.pair.restart")
        ))
        .await;
        if choice.as_deref() != Some("2") {
            return Ok(Outcome::Kept);
        }
        session.abandon().map_err(storage)?;
        return Ok(Outcome::Abandoned);
    }
    let session = match session.state() {
        State::Confirmed => return Ok(Outcome::AlreadyConfirmed),
        State::Approved => session,
        State::Unconfirmed => {
            let typed;
            let input = if let Some(mark) = mark {
                mark
            } else {
                typed = prompt(text!("linux.pair.terminal")).await;
                let Some(input) = typed.as_deref() else {
                    return Ok(Outcome::Held);
                };
                input
            };
            match session.decide(input).map_err(storage)? {
                (MarkComparison::Match, approved) => approved,
                (MarkComparison::Mismatch, _) => return Ok(Outcome::Mismatch),
                (MarkComparison::Incomplete, _) => return Ok(Outcome::Incomplete),
            }
        }
    };
    eprintln!("{}", text!("linux.pair.checking"));
    match session.confirm_probe().await {
        ConfirmOutcome::Connected(..) => Ok(Outcome::Connected),
        ConfirmOutcome::Revoked => Ok(Outcome::Ended),
        ConfirmOutcome::Storage => Err(PrivateStateError::MalformedCredential),
        ConfirmOutcome::Retry(_) => Ok(Outcome::Unfinished),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyed_command_separates_clearing_a_pairing_from_keeping_or_missing_it() {
        for (outcome, expected, code) in [
            (Outcome::Abandoned, text!("linux.pair.cleared"), 0),
            (Outcome::Kept, text!("linux.pair.keep"), 1),
            (
                Outcome::NothingToClear,
                text!("linux.pair.nothingtoclear"),
                1,
            ),
            (Outcome::Occupied, text!("linux.pair.alreadypaired"), 1),
            (Outcome::Incompatible, text!("linux.pair.incompatible"), 1),
        ] {
            let (mut out, mut err) = (Vec::new(), Vec::new());
            assert_eq!(outcome.render(&mut out, &mut err), code);
            let (line, empty) = if code == 0 { (out, err) } else { (err, out) };
            assert!(empty.is_empty());
            assert_eq!(String::from_utf8(line).unwrap().trim(), expected);
        }
    }

    #[test]
    fn read_answer_accepts_embedded_newline_in_single_chunk() {
        let (rx, mut tx) = std::io::pipe().unwrap();
        let (_wake, cancel) = std::os::unix::net::UnixStream::pair().unwrap();
        tx.write_all(b"  alpha bravo\nextra bytes").unwrap();
        let answer = read_answer(File::from(std::os::fd::OwnedFd::from(rx)), cancel);
        assert_eq!(answer.as_deref(), Some("alpha bravo"));
        drop(tx);
    }

    #[test]
    fn has_keyed_fields_detects_null_duplicate_and_escaped_keys() {
        assert!(has_keyed_fields(br#"{"spl2":"Vacant","checksum":[]}"#));
        assert!(has_keyed_fields(br#"{"spl2":null}"#));
        assert!(has_keyed_fields(br#"{"checksum":null}"#));
        assert!(has_keyed_fields(br#"{"spl2":null,"spl2":"Vacant"}"#));
        assert!(has_keyed_fields(br#"{"checksum":[1],"checksum":[2]}"#));
        assert!(has_keyed_fields(br#"{"\u0073pl2":null}"#));
        assert!(has_keyed_fields(br#"{"other":1,"\u0063hecksum":false}"#));
        assert!(!has_keyed_fields(br#"{"other":1}"#));
        assert!(!has_keyed_fields(br#"{"nested":{"spl2":true}}"#));
        assert!(!has_keyed_fields(br#"[]"#));
        assert!(!has_keyed_fields(br#"null"#));
        assert!(!has_keyed_fields(br#"{"spl2":"#));
        assert!(!has_keyed_fields(br#"{"spl2":true} trailing"#));
    }
}
