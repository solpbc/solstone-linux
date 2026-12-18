// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use solstone_i18n::{message, text};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    os::fd::AsFd,
    path::Path,
    time::Duration,
};

use serde::{Deserialize, Serialize};
use spl_transport::credential::Credential;

use crate::{
    private_file::{
        DurableWriteFault, NoWriteFault, PrivateFileError, atomic_write_bytes_with_fault,
        ensure_private_directory, open_regular_readonly,
    },
    private_link::{
        PrivateIoOperation, PrivateStateError, PrivateTargetKind, RETIRE_REQUEST_TIMEOUT,
        compute_pairing_id, format_spoken_mark, load_credential, read_private_file,
    },
};

pub(crate) const PAIRING_COMMIT_FILENAME: &str = "pairing-commit-pending";

pub(crate) const PAIRING_ANSWER_FILENAME: &str = "pairing-answer.json";
pub(crate) const ANSWER_LOCK_FILENAME: &str = ".solstone-linux.pairing-answer.lock";
pub(crate) const ANSWER_LOCK_ACQUIRE_TIMEOUT: Duration = Duration::from_secs(2);
pub(crate) const JOURNAL_MARK_RECHECK_INTERVAL: Duration = Duration::from_secs(60);

pub(crate) const UNVERIFIED_FILENAME: &str = "pairing-unverified";
pub(crate) fn held_both_sentences() -> &'static str {
    text!("linux.shared.pair.waitingforyoutoconfirmyourjournalsmarknothi")
}
pub(crate) fn held_first_sentence() -> &'static str {
    text!("linux.copy.waitingforyoutoconfirmyourjournalsmark")
}
pub(crate) fn run_line() -> &'static str {
    text!("linux.pair.whenyourereadyrunsolstonelinuxconfirm")
}
pub(crate) fn success_line() -> &'static str {
    text!("linux.copy.thesolstoneappcannowconnecttoyourjournal")
}
pub(crate) fn not_paired() -> &'static str {
    text!("linux.shared.pair.notpaired")
}
// `confirm` can end a pairing that was already sending, so these say nothing about
// what reached that journal.
pub(crate) fn confirm_mismatch_body() -> &'static str {
    text!("linux.journalmark.yousaidthismarkdoesn")
}
pub(crate) fn confirm_cancel_line() -> &'static str {
    text!("linux.journalmark.pairingcancelledgetfreshpairing")
}
pub(crate) fn confirm_mark_mismatch_line() -> &'static str {
    text!("linux.journalmark.markwordsyougavedon")
}
pub(crate) fn mismatch_body() -> &'static str {
    text!("linux.pair.yousaidthismarkdoesntmatchtheoneyourjourna")
}
pub(crate) fn cancel_line() -> &'static str {
    text!("linux.pair.pairingcancellednothingthiscomputerhaskeptwen")
}
pub(crate) fn mark_words_wrong_line() -> &'static str {
    text!("linux.journalmark.markwordsyougavedon2")
}
pub(crate) fn pairing_kept_line() -> &'static str {
    text!("linux.journalmark.notchangedcurrentpairingstays")
}
pub(crate) fn pairing_kept_stopped_line() -> &'static str {
    text!("linux.journalmark.pairingcancelledcurrentpairingstays")
}
pub(crate) fn setup_bad_link_line() -> &'static str {
    text!("linux.journalmark.setupfailedpairinglinkwas")
}
pub(crate) fn link_prompt() -> &'static str {
    text!("linux.journalmark.pastepairinglinkfromjournal")
}
pub(crate) fn journal_row_not_paired() -> &'static str {
    text!("linux.journalmark.journalnotpaired")
}
pub(crate) fn journal_row_waiting() -> &'static str {
    text!("linux.journalmark.journaljournal")
}
pub(crate) fn mark_unavailable_line() -> &'static str {
    text!("linux.journalmark.journalsmarkunavailableright")
}
pub(crate) fn confirm_done() -> &'static str {
    text!("linux.shared.pair.yourjournalsmarkisalreadyconfirmednothingto")
}
pub(crate) fn confirm_unpaired() -> &'static str {
    text!("linux.journalmark.notpairedgetfreshpairing")
}
pub(crate) fn couldnt_verify() -> &'static str {
    text!("linux.shared.pair.couldntverify")
}
pub(crate) fn setup_no_terminal() -> &'static str {
    text!("linux.shared.pair.setupcantaskyouaboutyourjournalsmarkherer")
}
pub(crate) fn confirm_no_terminal() -> &'static str {
    text!("linux.shared.pair.confirmcantaskyouaboutyourjournalsmarkhere")
}
pub(crate) fn mark_usage() -> &'static str {
    text!("linux.shared.pair.givethetwowordsofyourjournalsmarklikemark")
}
pub(crate) fn mark_mismatch_line() -> &'static str {
    text!("linux.pair.themarkwordsyougavedontmatchthejournalsma")
}
pub(crate) fn setup_unverifiable_line() -> &'static str {
    text!("linux.pair.thiscomputercouldntworkoutthejournalsmarks")
}
pub(crate) fn confirm_unverifiable_line() -> &'static str {
    text!("linux.pair.thiscomputercouldntworkoutthejournalsmarks2")
}
#[cfg(not(feature = "spl2"))]
pub(crate) fn mark_help() -> &'static str {
    text!("linux.shared.pair.thetwowordsofthemarkyourjournalsnetworkapp")
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct PairingAnswer {
    pub(crate) confirmed: String,
}

pub(crate) struct AnswerLock {
    _file: File,
}

impl AnswerLock {
    pub(crate) async fn acquire(config_root: &Path) -> Result<Self, PrivateStateError> {
        ensure_private_directory(config_root).map_err(|error| {
            map_private_file(
                error,
                PrivateTargetKind::ConfigDirectory,
                PrivateIoOperation::EnsureDirectory,
            )
        })?;
        let canonical_root =
            fs::canonicalize(config_root).map_err(|source| PrivateStateError::Io {
                operation: PrivateIoOperation::Canonicalize,
                source,
            })?;
        let root_descriptor = rustix::fs::openat(
            rustix::fs::CWD,
            &canonical_root,
            rustix::fs::OFlags::RDONLY
                | rustix::fs::OFlags::CLOEXEC
                | rustix::fs::OFlags::NOFOLLOW
                | rustix::fs::OFlags::DIRECTORY,
            rustix::fs::Mode::empty(),
        )
        .map_err(|source| PrivateStateError::Io {
            operation: PrivateIoOperation::Open,
            source: source.into(),
        })?;
        let descriptor = rustix::fs::openat(
            &root_descriptor,
            ANSWER_LOCK_FILENAME,
            rustix::fs::OFlags::RDWR
                | rustix::fs::OFlags::CLOEXEC
                | rustix::fs::OFlags::NOFOLLOW
                | rustix::fs::OFlags::CREATE,
            rustix::fs::Mode::RUSR | rustix::fs::Mode::WUSR,
        )
        .map_err(|source| PrivateStateError::Io {
            operation: PrivateIoOperation::Open,
            source: source.into(),
        })?;
        let file = File::from(descriptor);
        if !file
            .metadata()
            .map_err(|source| PrivateStateError::Io {
                operation: PrivateIoOperation::Inspect,
                source,
            })?
            .is_file()
        {
            return Err(PrivateStateError::InvalidTarget {
                kind: PrivateTargetKind::Lock,
            });
        }
        rustix::fs::fchmod(&file, rustix::fs::Mode::RUSR | rustix::fs::Mode::WUSR).map_err(
            |source| PrivateStateError::Io {
                operation: PrivateIoOperation::Chmod,
                source: source.into(),
            },
        )?;
        verify_answer_lock(&file)?;

        let deadline = tokio::time::Instant::now() + ANSWER_LOCK_ACQUIRE_TIMEOUT;
        loop {
            match rustix::fs::flock(&file, rustix::fs::FlockOperation::NonBlockingLockExclusive) {
                Ok(()) => return Ok(Self { _file: file }),
                Err(rustix::io::Errno::WOULDBLOCK) => {
                    if tokio::time::Instant::now() >= deadline {
                        return Err(PrivateStateError::Io {
                            operation: PrivateIoOperation::Lock,
                            source: io::Error::new(io::ErrorKind::TimedOut, "answer lock timeout"),
                        });
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
                Err(source) => {
                    return Err(PrivateStateError::Io {
                        operation: PrivateIoOperation::Lock,
                        source: source.into(),
                    });
                }
            }
        }
    }
}

impl Drop for AnswerLock {
    fn drop(&mut self) {
        if let Err(error) = rustix::fs::flock(&self._file, rustix::fs::FlockOperation::Unlock) {
            tracing::error!(%error, "Failed to release answer lock");
        }
    }
}

fn verify_answer_lock(file: &File) -> Result<(), PrivateStateError> {
    let stat = rustix::fs::fstat(file).map_err(|source| PrivateStateError::Io {
        operation: PrivateIoOperation::Inspect,
        source: source.into(),
    })?;
    let expected_mode = rustix::fs::Mode::RUSR | rustix::fs::Mode::WUSR;
    if rustix::fs::FileType::from_raw_mode(stat.st_mode) != rustix::fs::FileType::RegularFile
        || rustix::fs::Mode::from_raw_mode(stat.st_mode) != expected_mode
        || stat.st_uid != rustix::process::geteuid().as_raw()
    {
        return Err(PrivateStateError::InvalidTarget {
            kind: PrivateTargetKind::Lock,
        });
    }
    Ok(())
}

fn map_private_file(
    error: PrivateFileError,
    kind: PrivateTargetKind,
    fallback_operation: PrivateIoOperation,
) -> PrivateStateError {
    match error {
        PrivateFileError::InvalidTarget(_) => PrivateStateError::InvalidTarget { kind },
        PrivateFileError::Io {
            operation, kind, ..
        } => PrivateStateError::Io {
            operation: match operation {
                "open" => PrivateIoOperation::Open,
                "read" => PrivateIoOperation::Read,
                "chmod" => PrivateIoOperation::Chmod,
                "inspect" => PrivateIoOperation::Inspect,
                "create" => PrivateIoOperation::Persist,
                "write" => PrivateIoOperation::Persist,
                "fsync" => PrivateIoOperation::Persist,
                "rename" => PrivateIoOperation::Persist,
                _ => fallback_operation,
            },
            source: io::Error::from(kind),
        },
    }
}

pub(crate) fn read_pairing_answer(
    config_root: &Path,
) -> Result<Option<PairingAnswer>, PrivateStateError> {
    let path = config_root.join(PAIRING_ANSWER_FILENAME);
    let bytes = match read_private_file(&path, PrivateTargetKind::PairingAnswer)? {
        Some(bytes) => bytes,
        None => return Ok(None),
    };
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|_| PrivateStateError::MalformedPairingAnswer)
}

pub(crate) fn write_pairing_answer(
    config_root: &Path,
    confirmed: &str,
) -> Result<(), PrivateStateError> {
    write_pairing_answer_with_fault(config_root, confirmed, &NoWriteFault)?;
    if !confirmed.is_empty() {
        finish_pairing_commit(config_root, confirmed)?;
    }
    Ok(())
}

/// The owner's answer. Going ahead on a pairing with no readable CA is noted, so
/// the next start doesn't ask again.
pub(crate) fn write_pairing_answer_with_fault(
    config_root: &Path,
    confirmed: &str,
    fault: &dyn DurableWriteFault,
) -> Result<(), PrivateStateError> {
    if !confirmed.is_empty()
        && let Ok(Some(credential)) = load_credential(config_root)
        && compute_pairing_id(&credential.client_cert_pem) == confirmed
        && pinned_ca_jid(&credential).is_none()
    {
        atomic_write_bytes_with_fault(
            &config_root.join(UNVERIFIED_FILENAME),
            confirmed.as_bytes(),
            fault,
        )
        .map_err(|error| {
            map_private_file(
                error,
                PrivateTargetKind::PairingAnswer,
                PrivateIoOperation::Persist,
            )
        })?;
    }
    store_answer(config_root, confirmed, fault)
}

pub(crate) fn store_answer(
    config_root: &Path,
    confirmed: &str,
    fault: &dyn DurableWriteFault,
) -> Result<(), PrivateStateError> {
    let answer = PairingAnswer {
        confirmed: confirmed.to_owned(),
    };
    let bytes = serde_json::to_vec(&answer).map_err(|e| PrivateStateError::Io {
        operation: PrivateIoOperation::Persist,
        source: io::Error::new(io::ErrorKind::InvalidData, e),
    })?;
    let path = config_root.join(PAIRING_ANSWER_FILENAME);
    atomic_write_bytes_with_fault(&path, &bytes, fault).map_err(|error| {
        map_private_file(
            error,
            PrivateTargetKind::PairingAnswer,
            PrivateIoOperation::Persist,
        )
    })
}

/// A durable intent fences both credential and answer reads across interrupted commits.
/// Presence, including unreadable or unsafe state, always holds activation.
pub(crate) fn pairing_commit_pending(config_root: &Path) -> bool {
    !matches!(fs::symlink_metadata(config_root.join(PAIRING_COMMIT_FILENAME)),
        Err(error) if error.kind() == io::ErrorKind::NotFound)
}

// A failed legacy replacement can leave the intent durable while the
// verified empty slot is still in place. It must never admit a credential.
#[cfg(feature = "spl2")]
pub(crate) fn interrupted_vacancy(root: &Path) -> bool {
    use crate::private_link::{DiskCredential, read_disk_credential};
    if !matches!(read_disk_credential(root), Ok(DiskCredential::KeyedVacant)) {
        return false;
    }
    let Ok(file) = open_regular_readonly(&root.join(PAIRING_COMMIT_FILENAME)) else {
        return false;
    };
    let mut bytes = Vec::with_capacity(65);
    let Ok(n) = file.take(65).read_to_end(&mut bytes) else {
        return false;
    };
    n == 64
        && bytes
            .iter()
            .all(|&c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
}

#[cfg(feature = "spl2")]
pub(crate) async fn prepare_keyed_setup(
    lock: &crate::private_link::PrivateStateLock,
) -> Result<(), PrivateStateError> {
    let root = lock.root();
    if !pairing_commit_pending(root) {
        return Ok(());
    }
    let _answer = AnswerLock::acquire(root).await?;
    if !interrupted_vacancy(root) {
        return Err(PrivateStateError::PairingCommitUncertain);
    }
    // Only an explicit new keyed ceremony can supersede this stale intent.
    // The checksummed vacancy fences activation until the keyed writer
    // replaces it with an unconfirmed record. Never clear it on startup.
    fs::remove_file(root.join(PAIRING_COMMIT_FILENAME))
        .and_then(|()| File::open(root).and_then(|dir| dir.sync_all()))
        .map_err(|_| PrivateStateError::PairingCommitUncertain)
}

pub(crate) fn begin_pairing_commit(
    config_root: &Path,
    pairing_id: &str,
    fault: &dyn DurableWriteFault,
) -> Result<(), PrivateStateError> {
    atomic_write_bytes_with_fault(
        &config_root.join(PAIRING_COMMIT_FILENAME),
        pairing_id.as_bytes(),
        fault,
    )
    .map_err(|error| {
        map_private_file(
            error,
            PrivateTargetKind::PairingAnswer,
            PrivateIoOperation::Persist,
        )
    })
}

/// Called under AnswerLock, only after a new affirmative answer and both durable writes.
pub(crate) fn finish_pairing_commit(
    config_root: &Path,
    pairing_id: &str,
) -> Result<(), PrivateStateError> {
    finish_pairing_commit_with_fault(config_root, pairing_id, &NoWriteFault)
}

pub(crate) fn finish_pairing_commit_with_fault(
    config_root: &Path,
    pairing_id: &str,
    fault: &dyn DurableWriteFault,
) -> Result<(), PrivateStateError> {
    if !pairing_commit_pending(config_root) {
        return Ok(());
    }
    let credential = load_credential(config_root)?.ok_or(PrivateStateError::CredentialChanged)?;
    let answer = read_pairing_answer(config_root)?;
    if compute_pairing_id(&credential.client_cert_pem) != pairing_id
        || answer.as_ref().map(|a| a.confirmed.as_str()) != Some(pairing_id)
    {
        return Err(PrivateStateError::CredentialChanged);
    }
    let path = config_root.join(PAIRING_COMMIT_FILENAME);
    match open_regular_readonly(&path) {
        Ok(_) => {}
        Err(PrivateFileError::Io {
            kind: io::ErrorKind::NotFound,
            ..
        }) => return Ok(()),
        Err(error) => {
            return Err(map_private_file(
                error,
                PrivateTargetKind::PairingAnswer,
                PrivateIoOperation::Open,
            ));
        }
    }
    fs::remove_file(path).map_err(|source| PrivateStateError::Io {
        operation: PrivateIoOperation::Remove,
        source,
    })?;
    // Both files are durable and yes was explicit. An uncertain unlink can only
    // restore the hold after a crash, never invent a confirmed credential.
    fault
        .before(crate::private_file::DurableWriteStage::DirSync)
        .and_then(|()| File::open(config_root).and_then(|dir| dir.sync_all()))
        .map_err(|_| PrivateStateError::PairingCommitUncertain)
}

pub(crate) fn is_pairing_confirmed(config_root: &Path, pairing_id: &str) -> bool {
    if pairing_id.is_empty() || pairing_commit_pending(config_root) {
        return false;
    }
    #[cfg(feature = "spl2")]
    match crate::private_link::read_disk_credential(config_root) {
        Ok(crate::private_link::DiskCredential::KeyedConfirmed(cred)) => {
            return compute_pairing_id(&cred.client_cert_pem) == pairing_id;
        }
        Ok(
            crate::private_link::DiskCredential::KeyedHeld(_)
            | crate::private_link::DiskCredential::KeyedVacant
            | crate::private_link::DiskCredential::KeyedInvalid,
        )
        | Err(_) => return false,
        Ok(
            crate::private_link::DiskCredential::Absent
            | crate::private_link::DiskCredential::Legacy(_),
        ) => {}
    }
    match read_pairing_answer(config_root) {
        Ok(Some(answer)) => !answer.confirmed.is_empty() && answer.confirmed == pairing_id,
        _ => false,
    }
}

/// The journal id of the CA this pairing pins on every dial, when the stored
/// chain can show it.
pub(crate) fn pinned_ca_jid(credential: &Credential) -> Option<String> {
    spl_transport::tls::pinned_ca_jid(&credential.ca_chain_pem, &credential.ca_fp_prefix)
}

/// The id a stored pairing's mark comes from: the CA it pins, never a claim beside
/// it. Empty when no such CA can be read, which no mark derives from.
pub(crate) fn mark_jid(credential: &Credential) -> String {
    pinned_ca_jid(credential).unwrap_or_default()
}

fn unverified_pairing_accepted(config_root: &Path, pairing_id: &str) -> bool {
    fs::read_to_string(config_root.join(UNVERIFIED_FILENAME))
        .is_ok_and(|text| !pairing_id.is_empty() && text == pairing_id)
}

/// A stored pairing is asked about again if its id isn't its pinned CA's, with the
/// mark that CA gives, or if no such CA can be read and the owner hasn't said to go
/// on without one. The answer goes first, so a stop between the two writes leaves
/// it held, and the next start finishes the job.
fn hold_stored_pairing_that_cant_stand(
    config_root: &Path,
    fault: &dyn DurableWriteFault,
) -> Result<(), PrivateStateError> {
    let Ok(Some(mut credential)) = load_credential(config_root) else {
        return Ok(());
    };
    match pinned_ca_jid(&credential) {
        Some(jid) if jid == credential.instance_id => Ok(()),
        Some(jid) => {
            store_answer(config_root, "", fault)?;
            crate::journal_origin::forget_or_warn(config_root, "ca-mismatch-hold");
            credential.instance_id = jid;
            crate::private_link::persist_credential(config_root, &credential)
        }
        None => {
            let pairing_id = compute_pairing_id(&credential.client_cert_pem);
            if unverified_pairing_accepted(config_root, &pairing_id) {
                Ok(())
            } else {
                store_answer(config_root, "", fault)?;
                crate::journal_origin::forget_or_warn(config_root, "unverified-ca-hold");
                Ok(())
            }
        }
    }
}

pub(crate) fn credential_needs_asking(
    config_root: &Path,
    credential: &Credential,
    pairing_id: &str,
) -> bool {
    match pinned_ca_jid(credential) {
        Some(jid) => jid != credential.instance_id,
        None => !unverified_pairing_accepted(config_root, pairing_id),
    }
}

pub(crate) fn pairing_confirmed_live_on_disk(config_root: &Path, credential: &Credential) -> bool {
    use crate::private_link::{DiskCredential, read_disk_credential};
    let pairing_id = compute_pairing_id(&credential.client_cert_pem);
    let identity_key = crate::private_link::journal_identity_key(credential);
    match read_disk_credential(config_root) {
        #[cfg(feature = "spl2")]
        Ok(DiskCredential::KeyedConfirmed(disk_cred)) => {
            !pairing_commit_pending(config_root)
                && compute_pairing_id(&disk_cred.client_cert_pem) == pairing_id
                && crate::private_link::journal_identity_key(&disk_cred) == identity_key
        }
        Ok(DiskCredential::Legacy(disk_cred)) => {
            compute_pairing_id(&disk_cred.client_cert_pem) == pairing_id
                && crate::private_link::journal_identity_key(&disk_cred) == identity_key
                && is_pairing_confirmed(config_root, &pairing_id)
                && !credential_needs_asking(config_root, &disk_cred, &pairing_id)
        }
        _ => false,
    }
}

pub(crate) fn resolve_journal_window_title(config_root: &Path, credential: &Credential) -> String {
    if !pairing_confirmed_live_on_disk(config_root, credential) {
        return text!("linux.window.yourjournal").to_owned();
    }
    let jid = mark_jid(credential);
    if let Some(spec) = crate::mark_cache::render_spec(&jid)
        && !spec.words[0].is_empty()
        && !spec.words[1].is_empty()
    {
        crate::copy::journal_mark_label(
            &spec.words[0].to_lowercase(),
            &spec.words[1].to_lowercase(),
        )
    } else {
        crate::copy::journal_mark_label(
            crate::copy::CopyKey::MarkUnavailableFirst.as_str(),
            crate::copy::CopyKey::MarkUnavailableSecond.as_str(),
        )
    }
}

fn legacy_credential_held(config_root: &Path, cred: &Credential) -> bool {
    let pairing_id = compute_pairing_id(&cred.client_cert_pem);
    if credential_needs_asking(config_root, cred, &pairing_id) {
        return true;
    }
    match read_pairing_answer(config_root) {
        Ok(Some(answer)) => answer.confirmed != pairing_id,
        Ok(None) => false,
        Err(_) => true,
    }
}

pub(crate) fn journal_mark_held_on_disk(config_root: &Path) -> bool {
    use crate::private_link::{DiskCredential, read_disk_credential};
    if pairing_commit_pending(config_root) {
        return true;
    }
    match read_disk_credential(config_root) {
        #[cfg(feature = "spl2")]
        Ok(DiskCredential::KeyedHeld(_)) => true,
        Ok(DiskCredential::Legacy(cred)) => legacy_credential_held(config_root, &cred),
        _ => false,
    }
}

/// The `journal:` row of `status`: the mark's two words once the owner has
/// confirmed it, never before.
pub(crate) fn journal_status_row(config_root: &Path) -> String {
    use crate::private_link::{DiskCredential, read_disk_credential};
    let render = |cred: &Credential| {
        crate::mark_cache::render_spec(&mark_jid(cred))
            .map(|spec| message!("linux.journalmark.journal", "value1" => spec.words[0], "value2" => spec.words[1]))
            .unwrap_or_else(|| mark_unavailable_line().to_owned())
    };
    let pending = pairing_commit_pending(config_root);
    match read_disk_credential(config_root) {
        Ok(DiskCredential::Legacy(cred)) => {
            if pending || legacy_credential_held(config_root, &cred) {
                if pinned_ca_jid(&cred).is_none() {
                    mark_unavailable_line().to_owned()
                } else {
                    journal_row_waiting().to_owned()
                }
            } else {
                render(&cred)
            }
        }
        Ok(DiskCredential::Absent) => {
            if pending {
                journal_row_waiting().to_owned()
            } else {
                journal_row_not_paired().to_owned()
            }
        }
        #[cfg(feature = "spl2")]
        Ok(DiskCredential::KeyedVacant) => {
            if pending {
                journal_row_waiting().to_owned()
            } else {
                journal_row_not_paired().to_owned()
            }
        }
        #[cfg(feature = "spl2")]
        Ok(DiskCredential::KeyedHeld(_)) => journal_row_waiting().to_owned(),
        #[cfg(feature = "spl2")]
        Ok(DiskCredential::KeyedConfirmed(cred)) => {
            if pending {
                journal_row_waiting().to_owned()
            } else {
                render(&cred)
            }
        }
        #[cfg(feature = "spl2")]
        Ok(DiskCredential::KeyedInvalid) => {
            if pending {
                journal_row_waiting().to_owned()
            } else {
                mark_unavailable_line().to_owned()
            }
        }
        Err(_) => {
            if pending {
                journal_row_waiting().to_owned()
            } else {
                mark_unavailable_line().to_owned()
            }
        }
    }
}

/// Stdin at a terminal never reaches end of input on its own, so the pairing
/// link ends at the first newline, and the owner is asked for it just before
/// the first read. Piped input keeps reading to end of input and skips this.
pub(crate) struct TerminalLinkInput<R, W> {
    input: R,
    prompt_to: Option<W>,
    finished: bool,
}

impl<R: Read, W: Write> TerminalLinkInput<R, W> {
    pub(crate) fn new(input: R, prompt_to: Option<W>) -> Self {
        Self {
            input,
            prompt_to,
            finished: false,
        }
    }
}

impl<R: Read, W: Write> Read for TerminalLinkInput<R, W> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if self.finished || buffer.is_empty() {
            return Ok(0);
        }
        if let Some(mut terminal) = self.prompt_to.take() {
            let _ = terminal.write_all(link_prompt().as_bytes());
            let _ = terminal.flush();
        }
        let read = self.input.read(&mut buffer[..1])?;
        self.finished = read == 0 || buffer[0] == b'\n';
        Ok(read)
    }
}

pub(crate) fn grandfather_answer_file(config_root: &Path) -> Result<(), PrivateStateError> {
    grandfather_answer_file_with_fault(config_root, None, &NoWriteFault)
}

#[allow(dead_code)]
pub(crate) fn grandfather_answer_file_with_candidate(
    config_root: &Path,
    candidate_pairing_id: Option<&str>,
) -> Result<(), PrivateStateError> {
    grandfather_answer_file_with_fault(config_root, candidate_pairing_id, &NoWriteFault)
}

pub(crate) fn grandfather_answer_file_with_fault(
    config_root: &Path,
    candidate_pairing_id: Option<&str>,
    fault: &dyn DurableWriteFault,
) -> Result<(), PrivateStateError> {
    if pairing_commit_pending(config_root) {
        return Ok(());
    }
    let path = config_root.join(PAIRING_ANSWER_FILENAME);
    match open_regular_readonly(&path) {
        Ok(_) => {}
        Err(PrivateFileError::Io {
            kind: io::ErrorKind::NotFound,
            ..
        }) => {
            let cred = load_credential(config_root)?;
            match cred {
                Some(cred) => {
                    let id = compute_pairing_id(&cred.client_cert_pem);
                    if candidate_pairing_id == Some(id.as_str()) {
                        store_answer(config_root, "", fault)?;
                    } else {
                        store_answer(config_root, &id, fault)?;
                    }
                }
                None => store_answer(config_root, "", fault)?,
            }
        }
        Err(_) => {}
    }
    hold_stored_pairing_that_cant_stand(config_root, fault)
}

pub(crate) fn apply_live_owner_journal_mark_held(
    link: &mut crate::private_link::LinkFactState,
    config_root: &Path,
) {
    use crate::private_link::{DiskCredential, read_disk_credential};
    let pending = pairing_commit_pending(config_root);
    match read_disk_credential(config_root) {
        #[cfg(feature = "spl2")]
        Ok(DiskCredential::KeyedConfirmed(_)) => {
            link.journal_mark_held = pending;
        }
        #[cfg(feature = "spl2")]
        Ok(DiskCredential::KeyedHeld(_)) => {
            link.journal_mark_held = true;
        }
        Ok(DiskCredential::Legacy(cred)) => {
            let pairing_id = compute_pairing_id(&cred.client_cert_pem);
            if is_pairing_confirmed(config_root, &pairing_id) {
                link.journal_mark_held = false;
            } else if pending || legacy_credential_held(config_root, &cred) {
                link.journal_mark_held = true;
            }
        }
        _ if pending => {
            link.journal_mark_held = true;
        }
        _ => {}
    }
}

pub(crate) fn parse_mark_words(mark: &str) -> Option<[String; 2]> {
    let words = mark
        .split(|c: char| c.is_whitespace() || c == '·' || c == '\u{00B7}')
        .filter(|part| !part.is_empty())
        .map(str::to_lowercase)
        .collect::<Vec<_>>();
    if words.len() == 2 {
        Some([words[0].clone(), words[1].clone()])
    } else {
        None
    }
}

pub(crate) fn compare_mark_to_credential(
    credential: &Credential,
    mark_words: &[String; 2],
) -> Result<bool, ()> {
    let spec = crate::mark_cache::render_spec(&mark_jid(credential)).ok_or(())?;
    let spec_words = [spec.words[0].to_lowercase(), spec.words[1].to_lowercase()];
    Ok(mark_words == &spec_words)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum QuestionOutcome {
    Confirmed,
    No,
    Cancel,
    WalkedAway,
}

pub(crate) async fn ask_terminal_question<Fd: AsFd>(
    terminal_fd: Fd,
    credential: &Credential,
) -> QuestionOutcome {
    let spoken = format_spoken_mark(&mark_jid(credential));
    let (initial_prompt, ask_line, is_identified) = match spoken {
        Some(spoken) => (
            message!("linux.pair.onemorestepcheckyourjournalsmarkyourjournal", "spoken" => spoken),
            text!("linux.shared.pair.doesthismatchyourjournaltypeyesorno"),
            true,
        ),
        None => (
            text!("linux.pair.onemorestepcheckyourjournalsmarkyourjournal2").to_string(),
            text!("linux.shared.pair.typecontinuetopairanywayorcanceltostop"),
            false,
        ),
    };

    let mut tty_file = match terminal_fd.as_fd().try_clone_to_owned() {
        Ok(fd) => File::from(fd),
        Err(_) => return QuestionOutcome::WalkedAway,
    };

    let (mut wake_tx, wake_rx) = match std::os::unix::net::UnixStream::pair() {
        Ok(pair) => pair,
        Err(_) => return QuestionOutcome::WalkedAway,
    };

    let mut sigint = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::interrupt()).ok();
    let mut sighup = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::hangup()).ok();

    let blocking_handle = tokio::task::spawn_blocking(move || {
        let mut prompt = initial_prompt.as_str();
        let mut line_buf = Vec::new();
        let mut byte_buf = [0u8; 64];

        loop {
            let _ = tty_file.write_all(prompt.as_bytes());
            let _ = tty_file.flush();
            prompt = ask_line;

            let mut line_complete = false;
            while !line_complete {
                let mut poll_fds = [
                    rustix::event::PollFd::new(&tty_file, rustix::event::PollFlags::IN),
                    rustix::event::PollFd::new(&wake_rx, rustix::event::PollFlags::IN),
                ];

                match rustix::event::poll(&mut poll_fds, None) {
                    Ok(_) => {}
                    Err(rustix::io::Errno::INTR) => continue,
                    Err(_) => return QuestionOutcome::WalkedAway,
                }

                if poll_fds[1].revents().intersects(
                    rustix::event::PollFlags::IN
                        | rustix::event::PollFlags::ERR
                        | rustix::event::PollFlags::HUP,
                ) {
                    return QuestionOutcome::WalkedAway;
                }

                if poll_fds[0]
                    .revents()
                    .intersects(rustix::event::PollFlags::ERR | rustix::event::PollFlags::HUP)
                    && !poll_fds[0].revents().contains(rustix::event::PollFlags::IN)
                {
                    return QuestionOutcome::WalkedAway;
                }

                match tty_file.read(&mut byte_buf) {
                    Ok(0) => return QuestionOutcome::WalkedAway,
                    Ok(n) => {
                        for &b in &byte_buf[..n] {
                            if b == b'\n' {
                                line_complete = true;
                                break;
                            } else if b != b'\r' {
                                line_buf.push(b);
                            }
                        }
                    }
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => continue,
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                    Err(_) => return QuestionOutcome::WalkedAway,
                }
            }

            let text = String::from_utf8_lossy(&line_buf).trim().to_lowercase();
            line_buf.clear();

            if is_identified {
                if text == "yes" || text == "y" {
                    return QuestionOutcome::Confirmed;
                }
                if text == "no" || text == "n" {
                    return QuestionOutcome::No;
                }
            } else {
                if text == "continue" {
                    return QuestionOutcome::Confirmed;
                }
                if text == "cancel" {
                    return QuestionOutcome::Cancel;
                }
            }
        }
    });

    tokio::pin!(blocking_handle);

    let outcome = tokio::select! {
        res = &mut blocking_handle => res.unwrap_or(QuestionOutcome::WalkedAway),
        _ = async {
            if let Some(sig) = &mut sigint {
                sig.recv().await;
            } else {
                std::future::pending::<()>().await;
            }
        } => {
            let _ = wake_tx.write_all(b"w");
            let _ = blocking_handle.await;
            QuestionOutcome::WalkedAway
        }
        _ = async {
            if let Some(sig) = &mut sighup {
                sig.recv().await;
            } else {
                std::future::pending::<()>().await;
            }
        } => {
            let _ = wake_tx.write_all(b"w");
            let _ = blocking_handle.await;
            QuestionOutcome::WalkedAway
        }
    };

    outcome
}

pub(crate) async fn retire_client_registration(credential: &Credential) {
    let Ok(certs) = spl_transport::tls::parse_certs(&credential.client_cert_pem) else {
        return;
    };
    let Some(first_cert) = certs.into_iter().next() else {
        return;
    };
    let hex = spl_core::ca::sha256_hex(first_cert.as_ref());
    let path = format!("/app/network/api/clients/sha256:{hex}");
    let client = if !credential.endpoints.is_empty() {
        spl_transport::TransportClient::new(credential.clone(), None)
    } else {
        spl_transport::TransportClient::new_relay_only(credential.clone(), None)
    };
    let Ok(client) = client else {
        return;
    };
    let _ = tokio::time::timeout(
        RETIRE_REQUEST_TIMEOUT,
        client.request(
            "DELETE",
            &path,
            &[],
            &[],
            spl_transport::RequestOptions::default(),
        ),
    )
    .await;
}

#[cfg(test)]
pub(crate) fn sample_credential(instance_id: &str, cert_pem: &str) -> Credential {
    // A well-formed id stands for a pairing with its own readable CA; anything else
    // for one with no CA to read.
    static CA: std::sync::OnceLock<(String, Vec<u8>, String)> = std::sync::OnceLock::new();
    let (ca_pem, ca_pin, ca_jid) = CA.get_or_init(|| {
        let key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).unwrap();
        let mut params = rcgen::CertificateParams::new(Vec::<String>::new()).unwrap();
        params.is_ca = rcgen::IsCa::Ca(rcgen::BasicConstraints::Unconstrained);
        let cert = params.self_signed(&key).unwrap();
        let spki = spl_core::ca::extract_spki_der(cert.der()).unwrap();
        (
            cert.pem(),
            spl_core::ca::sha256(cert.der())[..16].to_vec(),
            spl_core::relay_window::jid_from_spki(&spki).unwrap(),
        )
    });
    let readable = spl_core::mark::mark_from_jid(instance_id).is_ok();
    Credential {
        instance_id: if readable {
            ca_jid.clone()
        } else {
            instance_id.to_string()
        },
        ca_fp_prefix: if readable {
            ca_pin.clone()
        } else {
            vec![0x11, 0x22]
        },
        endpoints: vec![],
        local_endpoints: None,
        client_cert_pem: cert_pem.to_string(),
        client_key_pem: String::new(),
        ca_chain_pem: if readable {
            vec![ca_pem.clone()]
        } else {
            vec![]
        },
        home_label: "home".into(),
        home_attestation: None,
        relay_origin: None,
        device_token: None,
        device_token_expires_at: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn terminal_link_input_stops_at_the_first_newline_and_prompts_once() {
        let mut typed = std::io::Cursor::new(b"link-one\nstill-typing".to_vec());
        let mut prompted = Vec::new();
        let mut line = Vec::new();
        TerminalLinkInput::new(&mut typed, Some(&mut prompted))
            .read_to_end(&mut line)
            .unwrap();
        assert_eq!(line, b"link-one\n");
        assert_eq!(typed.position(), 9, "reads nothing past the newline");
        assert_eq!(prompted, link_prompt().as_bytes());
    }

    #[test]
    fn journal_status_row_follows_the_answer() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        fs::create_dir_all(root).unwrap();
        assert_eq!(journal_status_row(root), journal_row_not_paired());

        let jid = "01234567-89ab-cdef-0123-456789abcdef";
        let mut cred = sample_credential(jid, "cert-pem");
        crate::private_link::persist_credential(root, &cred).unwrap();
        let id = compute_pairing_id(&cred.client_cert_pem);

        write_pairing_answer(root, "").unwrap();
        assert_eq!(journal_status_row(root), journal_row_waiting());

        write_pairing_answer(root, &id).unwrap();
        let spec = spl_core::mark::mark_from_jid(&cred.instance_id)
            .unwrap()
            .to_render_spec();
        let row = journal_status_row(root);
        assert!(row.contains(&spec.words[0]) && row.contains(&spec.words[1]));
        assert_ne!(row, journal_row_waiting());

        cred.instance_id = "invalid-jid".into();
        cred.ca_chain_pem = Vec::new();
        crate::private_link::persist_credential(root, &cred).unwrap();
        assert_eq!(journal_status_row(root), mark_unavailable_line());
        write_pairing_answer(root, &id).unwrap();
        assert_eq!(journal_status_row(root), mark_unavailable_line());
    }

    #[test]
    fn parse_mark_words_variations() {
        assert_eq!(
            parse_mark_words("bramble quokka"),
            Some(["bramble".into(), "quokka".into()])
        );
        assert_eq!(
            parse_mark_words("  BRAMBLE   Quokka  "),
            Some(["bramble".into(), "quokka".into()])
        );
        assert_eq!(
            parse_mark_words("bramble·quokka"),
            Some(["bramble".into(), "quokka".into()])
        );
        assert_eq!(
            parse_mark_words("\tbramble\n\tquokka\r\n"),
            Some(["bramble".into(), "quokka".into()])
        );

        // Hyphen and em-dash are single token -> None
        assert_eq!(parse_mark_words("bramble-quokka"), None);
        assert_eq!(parse_mark_words("bramble—quokka"), None);
        assert_eq!(parse_mark_words(""), None);
        assert_eq!(parse_mark_words("bramble"), None);
        assert_eq!(parse_mark_words("bramble quokka extra"), None);
    }

    #[test]
    fn compare_mark_to_credential_matching() {
        let cred = sample_credential("01234567-89ab-cdef-0123-456789abcdef", "pem");
        let mark = spl_core::mark::mark_from_jid(&cred.instance_id).unwrap();
        let spec = mark.to_render_spec();
        let valid_words = [spec.words[0].to_lowercase(), spec.words[1].to_lowercase()];
        assert_eq!(compare_mark_to_credential(&cred, &valid_words), Ok(true));

        let mismatched_words = ["wrong".to_string(), "word".to_string()];
        assert_eq!(
            compare_mark_to_credential(&cred, &mismatched_words),
            Ok(false)
        );

        let unparseable_cred = sample_credential("not-a-uuid", "pem");
        assert_eq!(
            compare_mark_to_credential(&unparseable_cred, &valid_words),
            Err(())
        );
    }

    #[tokio::test]
    async fn answer_lock_mutual_exclusion() {
        let temp = tempdir().unwrap();
        let root = temp.path().join("cfg");
        let lock1 = AnswerLock::acquire(&root).await.unwrap();

        let start = tokio::time::Instant::now();
        let lock2_res = AnswerLock::acquire(&root).await;
        assert!(matches!(
            lock2_res,
            Err(PrivateStateError::Io {
                operation: PrivateIoOperation::Lock,
                ..
            })
        ));
        assert!(start.elapsed() >= Duration::from_millis(1900));

        drop(lock1);
        let lock3 = AnswerLock::acquire(&root).await.unwrap();
        drop(lock3);
    }

    #[test]
    fn answer_file_read_write_and_serde_reject_unknown() {
        let temp = tempdir().unwrap();
        let root = temp.path().join("cfg");
        fs::create_dir_all(&root).unwrap();

        assert_eq!(read_pairing_answer(&root).unwrap(), None);

        write_pairing_answer(&root, "abc123pairingid").unwrap();
        assert_eq!(
            read_pairing_answer(&root).unwrap(),
            Some(PairingAnswer {
                confirmed: "abc123pairingid".into()
            })
        );

        // Unknown fields rejected
        let path = root.join(PAIRING_ANSWER_FILENAME);
        fs::write(&path, br#"{"confirmed":"abc123pairingid","extra":true}"#).unwrap();
        assert!(matches!(
            read_pairing_answer(&root),
            Err(PrivateStateError::MalformedPairingAnswer)
        ));

        // Malformed JSON rejected
        fs::write(&path, br#"not json"#).unwrap();
        assert!(matches!(
            read_pairing_answer(&root),
            Err(PrivateStateError::MalformedPairingAnswer)
        ));
    }

    #[test]
    fn grandfather_logic() {
        let temp = tempdir().unwrap();
        let root = temp.path().join("cfg");
        fs::create_dir_all(&root).unwrap();

        // Absent credential -> writes empty confirmed
        grandfather_answer_file(&root).unwrap();
        assert_eq!(
            read_pairing_answer(&root).unwrap(),
            Some(PairingAnswer {
                confirmed: "".into()
            })
        );

        // Credential present -> writes pairing_id
        let _ = fs::remove_file(root.join(PAIRING_ANSWER_FILENAME));
        let cred = sample_credential("01234567-89ab-cdef-0123-456789abcdef", "cert-pem-bytes");
        crate::private_link::persist_credential(&root, &cred).unwrap();
        let expected_id = compute_pairing_id(&cred.client_cert_pem);

        grandfather_answer_file(&root).unwrap();
        assert_eq!(
            read_pairing_answer(&root).unwrap(),
            Some(PairingAnswer {
                confirmed: expected_id.clone()
            })
        );

        // Does not overwrite an existing answer file
        write_pairing_answer(&root, "custom").unwrap();
        grandfather_answer_file(&root).unwrap();
        assert_eq!(
            read_pairing_answer(&root).unwrap(),
            Some(PairingAnswer {
                confirmed: "custom".into()
            })
        );
    }

    #[test]
    fn grandfather_candidate_trap_prevents_confirmation() {
        let temp = tempdir().unwrap();
        let root = temp.path().join("cfg");
        fs::create_dir_all(&root).unwrap();

        let cred = sample_credential("01234567-89ab-cdef-0123-456789abcdef", "cand-pem");
        crate::private_link::persist_credential(&root, &cred).unwrap();
        let cand_id = compute_pairing_id(&cred.client_cert_pem);

        // When candidate matches on-disk cred without answer file -> trap writes empty answer
        grandfather_answer_file_with_candidate(&root, Some(&cand_id)).unwrap();
        assert_eq!(
            read_pairing_answer(&root).unwrap(),
            Some(PairingAnswer {
                confirmed: "".into()
            })
        );

        // If a different candidate is passed -> normal grandfathering writes on-disk cred id
        let _ = fs::remove_file(root.join(PAIRING_ANSWER_FILENAME));
        grandfather_answer_file_with_candidate(&root, Some("different-id")).unwrap();
        assert_eq!(
            read_pairing_answer(&root).unwrap(),
            Some(PairingAnswer { confirmed: cand_id })
        );
    }

    #[test]
    fn held_on_disk_verdict() {
        let temp = tempdir().unwrap();
        let root = temp.path().join("cfg");
        fs::create_dir_all(&root).unwrap();

        // No credential -> not held
        assert!(!journal_mark_held_on_disk(&root));

        // Credential present, no answer file -> not held (NotFound before grandfather)
        let cred = sample_credential("01234567-89ab-cdef-0123-456789abcdef", "cert-pem-bytes");
        crate::private_link::persist_credential(&root, &cred).unwrap();
        let expected_id = compute_pairing_id(&cred.client_cert_pem);
        assert!(!journal_mark_held_on_disk(&root));

        // Answer empty -> held
        write_pairing_answer(&root, "").unwrap();
        assert!(journal_mark_held_on_disk(&root));

        // Answer mismatch -> held
        write_pairing_answer(&root, "other-id").unwrap();
        assert!(journal_mark_held_on_disk(&root));

        // Answer matching -> NOT held
        write_pairing_answer(&root, &expected_id).unwrap();
        assert!(!journal_mark_held_on_disk(&root));

        // Answer corrupt -> held
        fs::write(root.join(PAIRING_ANSWER_FILENAME), b"bad json").unwrap();
        assert!(journal_mark_held_on_disk(&root));
    }

    #[tokio::test]
    async fn confirm_no_retires_then_drops_the_credential() {
        let temp = tempdir().unwrap();
        let root = temp.path().join("cfg");
        fs::create_dir_all(&root).unwrap();

        let peer = crate::private_link_test_peer::PrivateLinkPeer::start().await;
        let cred = peer.credential();
        crate::private_link::persist_credential(&root, &cred).unwrap();
        write_pairing_answer(&root, "").unwrap();

        let (mut tty_peer, tty_child) = std::os::unix::net::UnixStream::pair().unwrap();
        tty_peer.write_all(b"no\n").unwrap();

        let mut out = Vec::new();
        let mut err = Vec::new();
        let status =
            crate::cli::confirm_async(&root, None, Some(tty_child.as_fd()), &mut out, &mut err)
                .await;

        assert_eq!(status, 1);
        let hex = spl_core::ca::sha256_hex(peer.client_der());
        let requests = peer.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].method, "DELETE");
        assert_eq!(
            requests[0].path,
            format!("/app/network/api/clients/sha256:{hex}")
        );

        assert!(!root.join("credentials.json").exists());
        assert!(root.join(PAIRING_ANSWER_FILENAME).exists());
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn confirm_mark_mismatch_retires_then_drops_the_credential() {
        let temp = tempdir().unwrap();
        let root = temp.path().join("cfg");
        fs::create_dir_all(&root).unwrap();

        let peer = crate::private_link_test_peer::PrivateLinkPeer::start().await;
        let cred = peer.credential();
        crate::private_link::persist_credential(&root, &cred).unwrap();
        write_pairing_answer(&root, "").unwrap();

        let mut out = Vec::new();
        let mut err = Vec::new();
        let status = crate::cli::confirm_async(
            &root,
            Some("wrong words"),
            None::<std::os::fd::BorrowedFd<'_>>,
            &mut out,
            &mut err,
        )
        .await;

        assert_eq!(status, 1);
        let hex = spl_core::ca::sha256_hex(peer.client_der());
        let requests = peer.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].method, "DELETE");
        assert_eq!(
            requests[0].path,
            format!("/app/network/api/clients/sha256:{hex}")
        );

        assert!(!root.join("credentials.json").exists());
        assert!(root.join(PAIRING_ANSWER_FILENAME).exists());
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn confirm_yes_does_not_confirm_a_replaced_credential() {
        let temp = tempdir().unwrap();
        let root = temp.path().join("cfg");
        fs::create_dir_all(&root).unwrap();

        let cred_y = sample_credential("01234567-89ab-cdef-0123-456789abcdef", "cert-y");
        let cred_z = sample_credential("89abcdef-0123-4567-89ab-cdef01234567", "cert-z");
        crate::private_link::persist_credential(&root, &cred_y).unwrap();
        write_pairing_answer(&root, "unrelated-id").unwrap();

        let (mut tty_peer, tty_child) = std::os::unix::net::UnixStream::pair().unwrap();
        let root_clone = root.clone();
        let cred_z_clone = cred_z.clone();

        let fut1 = async {
            let mut out = Vec::new();
            let mut err = Vec::new();
            let status =
                crate::cli::confirm_async(&root, None, Some(tty_child.as_fd()), &mut out, &mut err)
                    .await;
            (status, out, err)
        };
        let fut2 = tokio::task::spawn_blocking(move || {
            let mut buf = [0u8; 64];
            let _ = tty_peer.read(&mut buf).unwrap();
            crate::private_link::persist_credential(&root_clone, &cred_z_clone).unwrap();
            tty_peer.write_all(b"yes\n").unwrap();
        });

        let ((status, _out, err), res2) = tokio::join!(fut1, fut2);
        res2.unwrap();
        assert_eq!(status, 1);
        let err_str = String::from_utf8(err).unwrap();
        assert_eq!(err_str, format!("{}\n", text!("linux.pair.storage")));
        let answer = read_pairing_answer(&root).unwrap().unwrap();
        assert_eq!(answer.confirmed, "unrelated-id");
    }

    #[tokio::test]
    async fn confirm_no_does_not_delete_a_replaced_credential() {
        let temp = tempdir().unwrap();
        let root = temp.path().join("cfg");
        fs::create_dir_all(&root).unwrap();

        let peer_y = crate::private_link_test_peer::PrivateLinkPeer::start().await;
        let cred_y = peer_y.credential();
        let cred_z = sample_credential("89abcdef-0123-4567-89ab-cdef01234567", "cert-z");

        crate::private_link::persist_credential(&root, &cred_y).unwrap();
        write_pairing_answer(&root, "unrelated-id").unwrap();

        let (mut tty_peer, tty_child) = std::os::unix::net::UnixStream::pair().unwrap();
        let root_clone = root.clone();
        let cred_z_clone = cred_z.clone();

        let fut1 = async {
            let mut out = Vec::new();
            let mut err = Vec::new();
            let status =
                crate::cli::confirm_async(&root, None, Some(tty_child.as_fd()), &mut out, &mut err)
                    .await;
            (status, out, err)
        };
        let fut2 = tokio::task::spawn_blocking(move || {
            let mut buf = [0u8; 64];
            let _ = tty_peer.read(&mut buf).unwrap();
            crate::private_link::persist_credential(&root_clone, &cred_z_clone).unwrap();
            tty_peer.write_all(b"no\n").unwrap();
        });

        let ((status, out, err), res2) = tokio::join!(fut1, fut2);
        res2.unwrap();
        assert_eq!(status, 1);
        assert!(root.join("credentials.json").exists());
        let current_cred = crate::private_link::load_credential(&root)
            .unwrap()
            .unwrap();
        assert_eq!(current_cred.instance_id, cred_z.instance_id);

        let hex = spl_core::ca::sha256_hex(peer_y.client_der());
        let requests = peer_y.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].method, "DELETE");
        assert_eq!(
            requests[0].path,
            format!("/app/network/api/clients/sha256:{hex}")
        );

        let out_str = String::from_utf8(out).unwrap();
        assert!(!out_str.contains(not_paired()));
        assert!(!out_str.contains(mismatch_body()));
        assert!(!out_str.contains(cancel_line()));
        let err_str = String::from_utf8(err).unwrap();
        assert_eq!(err_str, format!("{}\n", text!("linux.pair.storage")));

        peer_y.shutdown().await;
    }

    #[tokio::test]
    async fn confirm_unverifiable_mark_stays_held() {
        let temp = tempdir().unwrap();
        let root = temp.path().join("cfg");
        fs::create_dir_all(&root).unwrap();

        let cred = sample_credential("not-a-valid-uuid", "cert-pem");
        crate::private_link::persist_credential(&root, &cred).unwrap();
        write_pairing_answer(&root, "").unwrap();

        let mut out = Vec::new();
        let mut err = Vec::new();
        let status = crate::cli::confirm_async(
            &root,
            Some("bramble quokka"),
            None::<std::os::fd::BorrowedFd<'_>>,
            &mut out,
            &mut err,
        )
        .await;

        assert_eq!(status, 5);
        let out_str = String::from_utf8(out).unwrap();
        assert!(!out_str.contains("couldn't verify."));
        assert!(out_str.contains(confirm_unverifiable_line()));
        assert!(root.join("credentials.json").exists());
    }

    #[tokio::test]
    async fn confirm_without_terminal_or_mark_changes_nothing() {
        let temp = tempdir().unwrap();
        let root = temp.path().join("cfg");
        fs::create_dir_all(&root).unwrap();

        let cred = sample_credential("01234567-89ab-cdef-0123-456789abcdef", "cert-pem");
        crate::private_link::persist_credential(&root, &cred).unwrap();
        write_pairing_answer(&root, "").unwrap();

        let cred_bytes_before = fs::read(root.join("credentials.json")).unwrap();
        let answer_bytes_before = fs::read(root.join(PAIRING_ANSWER_FILENAME)).unwrap();

        let mut out = Vec::new();
        let mut err = Vec::new();
        let status = crate::cli::confirm_async(
            &root,
            None,
            None::<std::os::fd::BorrowedFd<'_>>,
            &mut out,
            &mut err,
        )
        .await;

        assert_eq!(status, 1);
        let out_str = String::from_utf8(out).unwrap();
        assert_eq!(out_str, format!("{}\n", confirm_no_terminal()));
        assert_eq!(
            fs::read(root.join("credentials.json")).unwrap(),
            cred_bytes_before
        );
        assert_eq!(
            fs::read(root.join(PAIRING_ANSWER_FILENAME)).unwrap(),
            answer_bytes_before
        );
    }

    #[tokio::test]
    async fn confirm_done_and_unpaired_lines() {
        let temp = tempdir().unwrap();
        let root = temp.path().join("cfg");
        fs::create_dir_all(&root).unwrap();

        let mut out = Vec::new();
        let mut err = Vec::new();
        let status = crate::cli::confirm_async(
            &root,
            None,
            None::<std::os::fd::BorrowedFd<'_>>,
            &mut out,
            &mut err,
        )
        .await;
        assert_eq!(status, 1);
        assert_eq!(
            String::from_utf8(out).unwrap(),
            format!("{}\n", confirm_unpaired())
        );

        let cred = sample_credential("01234567-89ab-cdef-0123-456789abcdef", "cert-pem");
        crate::private_link::persist_credential(&root, &cred).unwrap();
        let pairing_id = compute_pairing_id(&cred.client_cert_pem);
        write_pairing_answer(&root, &pairing_id).unwrap();

        let mut out = Vec::new();
        let mut err = Vec::new();
        let status = crate::cli::confirm_async(
            &root,
            None,
            None::<std::os::fd::BorrowedFd<'_>>,
            &mut out,
            &mut err,
        )
        .await;
        assert_eq!(status, 0);
        assert_eq!(
            String::from_utf8(out).unwrap(),
            format!("{}\n", confirm_done())
        );
    }

    #[tokio::test]
    async fn confirm_works_while_app_lock_is_held() {
        let temp = tempdir().unwrap();
        let root = temp.path().join("cfg");
        fs::create_dir_all(&root).unwrap();

        let cred = sample_credential("01234567-89ab-cdef-0123-456789abcdef", "cert-pem");
        crate::private_link::persist_credential(&root, &cred).unwrap();
        write_pairing_answer(&root, "").unwrap();

        let mark = spl_core::mark::mark_from_jid(&cred.instance_id).unwrap();
        let spec = mark.to_render_spec();
        let mark_str = format!("{} {}", spec.words[0], spec.words[1]);

        let _app_lock = crate::private_link::PrivateStateLock::acquire(&root).unwrap();

        let mut out = Vec::new();
        let mut err = Vec::new();
        let status = crate::cli::confirm_async(
            &root,
            Some(&mark_str),
            None::<std::os::fd::BorrowedFd<'_>>,
            &mut out,
            &mut err,
        )
        .await;

        assert_eq!(status, 0);
        let id = compute_pairing_id(&cred.client_cert_pem);
        assert_eq!(
            read_pairing_answer(&root).unwrap(),
            Some(PairingAnswer { confirmed: id })
        );
    }

    #[tokio::test]
    async fn mode_000_answer_then_confirm_yes_ends_confirmed() {
        if rustix::process::geteuid().is_root() {
            return;
        }
        let temp = tempdir().unwrap();
        let root = temp.path().join("cfg");
        fs::create_dir_all(&root).unwrap();

        let cred = sample_credential("01234567-89ab-cdef-0123-456789abcdef", "cert-pem");
        crate::private_link::persist_credential(&root, &cred).unwrap();

        let ans_path = root.join(PAIRING_ANSWER_FILENAME);
        fs::write(&ans_path, b"initial mode 000 bytes").unwrap();
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&ans_path, fs::Permissions::from_mode(0o000)).unwrap();

        let _ = grandfather_answer_file(&root);

        let (mut tty_peer, tty_child) = std::os::unix::net::UnixStream::pair().unwrap();
        tty_peer.write_all(b"yes\n").unwrap();

        let mut out = Vec::new();
        let mut err = Vec::new();
        let status =
            crate::cli::confirm_async(&root, None, Some(tty_child.as_fd()), &mut out, &mut err)
                .await;

        assert_eq!(status, 0);
        let id = compute_pairing_id(&cred.client_cert_pem);
        let ans = read_pairing_answer(&root).unwrap();
        assert_eq!(ans, Some(PairingAnswer { confirmed: id }));
    }

    #[tokio::test]
    async fn confirm_no_reload_none_prints_error() {
        let temp = tempdir().unwrap();
        let root = temp.path().join("cfg");
        fs::create_dir_all(&root).unwrap();

        let peer_y = crate::private_link_test_peer::PrivateLinkPeer::start().await;
        let cred_y = peer_y.credential();

        crate::private_link::persist_credential(&root, &cred_y).unwrap();
        write_pairing_answer(&root, "unrelated-id").unwrap();

        let (mut tty_peer, tty_child) = std::os::unix::net::UnixStream::pair().unwrap();
        let root_clone = root.clone();

        let fut1 = async {
            let mut out = Vec::new();
            let mut err = Vec::new();
            let status =
                crate::cli::confirm_async(&root, None, Some(tty_child.as_fd()), &mut out, &mut err)
                    .await;
            (status, out, err)
        };
        let fut2 = tokio::task::spawn_blocking(move || {
            let mut buf = [0u8; 64];
            let _ = tty_peer.read(&mut buf).unwrap();
            let _ = fs::remove_file(root_clone.join("credentials.json"));
            tty_peer.write_all(b"no\n").unwrap();
        });

        let ((status, out, err), res2) = tokio::join!(fut1, fut2);
        res2.unwrap();
        assert_eq!(status, 1);

        let hex = spl_core::ca::sha256_hex(peer_y.client_der());
        let requests = peer_y.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].method, "DELETE");
        assert_eq!(
            requests[0].path,
            format!("/app/network/api/clients/sha256:{hex}")
        );

        let out_str = String::from_utf8(out).unwrap();
        assert!(!out_str.contains(not_paired()));
        assert!(!out_str.contains(mismatch_body()));
        assert!(!out_str.contains(cancel_line()));
        let err_str = String::from_utf8(err).unwrap();
        assert_eq!(err_str, format!("{}\n", text!("linux.pair.storage")));

        peer_y.shutdown().await;
    }

    #[tokio::test]
    async fn confirm_no_reload_err_prints_error() {
        let temp = tempdir().unwrap();
        let root = temp.path().join("cfg");
        fs::create_dir_all(&root).unwrap();

        let peer_y = crate::private_link_test_peer::PrivateLinkPeer::start().await;
        let cred_y = peer_y.credential();

        crate::private_link::persist_credential(&root, &cred_y).unwrap();
        write_pairing_answer(&root, "unrelated-id").unwrap();

        let (mut tty_peer, tty_child) = std::os::unix::net::UnixStream::pair().unwrap();
        let root_clone = root.clone();

        let fut1 = async {
            let mut out = Vec::new();
            let mut err = Vec::new();
            let status =
                crate::cli::confirm_async(&root, None, Some(tty_child.as_fd()), &mut out, &mut err)
                    .await;
            (status, out, err)
        };
        let fut2 = tokio::task::spawn_blocking(move || {
            let mut buf = [0u8; 64];
            let _ = tty_peer.read(&mut buf).unwrap();
            fs::write(root_clone.join("credentials.json"), b"invalid-json").unwrap();
            tty_peer.write_all(b"no\n").unwrap();
        });

        let ((status, out, err), res2) = tokio::join!(fut1, fut2);
        res2.unwrap();
        assert_eq!(status, 1);

        let out_str = String::from_utf8(out).unwrap();
        assert!(!out_str.contains(not_paired()));
        assert!(!out_str.contains(mismatch_body()));
        assert!(!out_str.contains(cancel_line()));
        let err_str = String::from_utf8(err).unwrap();
        assert_eq!(err_str, format!("{}\n", text!("linux.pair.storage")));

        peer_y.shutdown().await;
    }

    #[tokio::test]
    async fn confirm_no_unlink_failure_prints_error() {
        use std::os::unix::fs::PermissionsExt;
        let temp = tempdir().unwrap();
        let root = temp.path().join("cfg");
        fs::create_dir_all(&root).unwrap();

        let cred_y = sample_credential("89abcdef-0123-4567-89ab-cdef01234567", "cert-y");
        crate::private_link::persist_credential(&root, &cred_y).unwrap();
        let pairing_id = crate::private_link::compute_pairing_id(&cred_y.client_cert_pem);

        fs::set_permissions(&root, fs::Permissions::from_mode(0o555)).unwrap();
        let result = crate::cli::drop_same_pairing(&root, &pairing_id);
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();

        match result {
            Err(PrivateStateError::Io {
                operation: PrivateIoOperation::Remove,
                ..
            }) => {}
            other => panic!("expected Io(Remove, ...), got {:?}", other),
        }
    }

    #[tokio::test]
    async fn confirm_cancel_does_not_delete_a_replaced_credential() {
        let temp = tempdir().unwrap();
        let root = temp.path().join("cfg");
        fs::create_dir_all(&root).unwrap();

        let mut cred_y = sample_credential("invalid-jid", "invalid-cert");
        cred_y.ca_fp_prefix = vec![];
        let cred_z = sample_credential("89abcdef-0123-4567-89ab-cdef01234567", "cert-z");

        crate::private_link::persist_credential(&root, &cred_y).unwrap();
        write_pairing_answer(&root, "unrelated-id").unwrap();

        let (mut tty_peer, tty_child) = std::os::unix::net::UnixStream::pair().unwrap();
        let root_clone = root.clone();
        let cred_z_clone = cred_z.clone();

        let fut1 = async {
            let mut out = Vec::new();
            let mut err = Vec::new();
            let status =
                crate::cli::confirm_async(&root, None, Some(tty_child.as_fd()), &mut out, &mut err)
                    .await;
            (status, out, err)
        };
        let fut2 = tokio::task::spawn_blocking(move || {
            let mut buf = [0u8; 64];
            let _ = tty_peer.read(&mut buf).unwrap();
            crate::private_link::persist_credential(&root_clone, &cred_z_clone).unwrap();
            tty_peer.write_all(b"cancel\n").unwrap();
        });

        let ((status, out, err), res2) = tokio::join!(fut1, fut2);
        res2.unwrap();
        assert_eq!(status, 1);
        assert!(root.join("credentials.json").exists());

        let out_str = String::from_utf8(out).unwrap();
        assert!(!out_str.contains(cancel_line()));
        let err_str = String::from_utf8(err).unwrap();
        assert_eq!(err_str, format!("{}\n", text!("linux.pair.storage")));
    }

    #[tokio::test]
    async fn confirm_mark_mismatch_does_not_delete_a_replaced_credential() {
        let temp = tempdir().unwrap();
        let root = temp.path().join("cfg");
        fs::create_dir_all(&root).unwrap();

        let peer_y = crate::private_link_test_peer::PrivateLinkPeer::start().await;
        let cred_y = peer_y.credential();
        let cred_z = sample_credential("89abcdef-0123-4567-89ab-cdef01234567", "cert-z");

        crate::private_link::persist_credential(&root, &cred_y).unwrap();
        write_pairing_answer(&root, "unrelated-id").unwrap();

        let root_clone = root.clone();
        let cred_z_clone = cred_z.clone();

        peer_y.enqueue_response(200, Vec::new());
        let gate = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        peer_y.gate_queued_response_nonblocking(0, gate.clone());

        let fut1 = async {
            let mut out = Vec::new();
            let mut err = Vec::new();
            let status = crate::cli::confirm_async(
                &root,
                Some("wrong words"),
                None::<std::os::fd::BorrowedFd<'_>>,
                &mut out,
                &mut err,
            )
            .await;
            (status, out, err)
        };
        let fut2 = async {
            while peer_y.requests().is_empty() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            crate::private_link::persist_credential(&root_clone, &cred_z_clone).unwrap();
            gate.store(true, std::sync::atomic::Ordering::Release);
            peer_y.notify_response_gates();
        };

        let ((status, out, err), _) = tokio::join!(fut1, fut2);
        assert_eq!(status, 1);
        assert!(root.join("credentials.json").exists());

        let out_str = String::from_utf8(out).unwrap();
        assert!(!out_str.contains(not_paired()));
        assert!(!out_str.contains(mark_mismatch_line()));
        let err_str = String::from_utf8(err).unwrap();
        assert_eq!(err_str, format!("{}\n", text!("linux.pair.storage")));

        peer_y.shutdown().await;
    }

    #[tokio::test]
    async fn mark_words_permutations_and_mismatch() {
        let temp = tempdir().unwrap();
        let config_root = temp.path().join("config");
        let state_dir = temp.path().join("state");
        fs::create_dir_all(&config_root).unwrap();
        fs::create_dir_all(&state_dir).unwrap();

        let cred = sample_credential("01234567-89ab-cdef-0123-456789abcdef", "cert-pem");
        let mark = spl_core::mark::mark_from_jid(&cred.instance_id).unwrap();
        let spec = mark.to_render_spec();
        let word_a = spec.words[0].to_lowercase();
        let word_b = spec.words[1].to_lowercase();
        assert!(word_a.len() > 1 && word_b.len() > 1);

        struct DirectPairer(spl_transport::credential::Credential);
        impl crate::private_link::Pairer for DirectPairer {
            fn pair<'a>(
                &'a self,
                _link: &'a str,
                _device_label: &'a str,
                _additional_fields: &'a serde_json::Map<String, serde_json::Value>,
            ) -> std::pin::Pin<
                Box<
                    dyn std::future::Future<
                            Output = Result<
                                spl_transport::credential::Credential,
                                crate::private_link::PrivateStateError,
                            >,
                        > + Send
                        + 'a,
                >,
            > {
                let cred = self.0.clone();
                Box::pin(async move { Ok(cred) })
            }
        }

        // 1. "{A} {B}" confirms (exit 0)
        {
            let mut out = Vec::new();
            let mut err = Vec::new();
            let status = crate::cli::dispatch_setup_with_pairer_for_test(
                &DirectPairer(cred.clone()),
                &config_root,
                &state_dir,
                "desktop",
                Some(&format!("{word_a} {word_b}")),
                std::io::Cursor::new(crate::private_link::DIRECT_PAIR_LINK_FOR_TEST.as_bytes()),
                &mut out,
                &mut err,
            )
            .await;
            assert_eq!(status, 0);
        }

        // 2. "{B} {A}" mismatches (exit 1), not usage
        {
            let _ = fs::remove_file(config_root.join("credentials.json"));
            let mut out = Vec::new();
            let mut err = Vec::new();
            let status = crate::cli::dispatch_setup_with_pairer_for_test(
                &DirectPairer(cred.clone()),
                &config_root,
                &state_dir,
                "desktop",
                Some(&format!("{word_b} {word_a}")),
                std::io::Cursor::new(crate::private_link::DIRECT_PAIR_LINK_FOR_TEST.as_bytes()),
                &mut out,
                &mut err,
            )
            .await;
            assert_eq!(status, 1);
            let out_str = String::from_utf8(out).unwrap();
            assert!(out_str.contains(crate::journal_mark::mark_mismatch_line()));
        }

        // 3. Move space off A/B boundary
        {
            let _ = fs::remove_file(config_root.join("credentials.json"));
            let shifted = format!(
                "{} {}{}",
                &word_a[..word_a.len() - 1],
                &word_a[word_a.len() - 1..],
                word_b
            );
            assert!(parse_mark_words(&shifted).is_some());
            let mut out = Vec::new();
            let mut err = Vec::new();
            let status = crate::cli::dispatch_setup_with_pairer_for_test(
                &DirectPairer(cred.clone()),
                &config_root,
                &state_dir,
                "desktop",
                Some(&shifted),
                std::io::Cursor::new(crate::private_link::DIRECT_PAIR_LINK_FOR_TEST.as_bytes()),
                &mut out,
                &mut err,
            )
            .await;
            assert_eq!(status, 1);
            let out_str = String::from_utf8(out).unwrap();
            assert!(out_str.contains(crate::journal_mark::mark_mismatch_line()));
        }
    }

    #[test]
    fn mode_000_answer_at_grandfather_start_is_held_and_unmodified() {
        if rustix::process::geteuid().is_root() {
            return;
        }
        let temp = tempdir().unwrap();
        let root = temp.path().join("cfg");
        fs::create_dir_all(&root).unwrap();

        let cred = sample_credential("01234567-89ab-cdef-0123-456789abcdef", "cert-pem");
        crate::private_link::persist_credential(&root, &cred).unwrap();

        let ans_path = root.join(PAIRING_ANSWER_FILENAME);
        let initial_bytes = b"mode 000 initial answer bytes";
        fs::write(&ans_path, initial_bytes).unwrap();
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&ans_path, fs::Permissions::from_mode(0o000)).unwrap();

        let _ = grandfather_answer_file(&root);

        assert!(journal_mark_held_on_disk(&root));
        fs::set_permissions(&ans_path, fs::Permissions::from_mode(0o600)).unwrap();
        assert_eq!(fs::read(&ans_path).unwrap(), initial_bytes);
    }

    #[test]
    fn grandfather_with_write_fault_fails() {
        struct FailingFault;
        impl DurableWriteFault for FailingFault {
            fn before(&self, _stage: crate::private_file::DurableWriteStage) -> io::Result<()> {
                Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "fault injected",
                ))
            }
        }

        let temp = tempdir().unwrap();
        let root = temp.path().join("cfg");
        fs::create_dir_all(&root).unwrap();

        let cred = sample_credential("01234567-89ab-cdef-0123-456789abcdef", "cert-pem");
        crate::private_link::persist_credential(&root, &cred).unwrap();

        let res = grandfather_answer_file_with_fault(&root, None, &FailingFault);
        assert!(res.is_err());
        assert!(!root.join(PAIRING_ANSWER_FILENAME).exists());
    }

    #[tokio::test]
    async fn setup_retire_outcomes_keep_answer_file_and_different_cred_is_held() {
        let temp = tempdir().unwrap();
        let config_root = temp.path().join("config");
        let state_dir = temp.path().join("state");
        fs::create_dir_all(&config_root).unwrap();
        fs::create_dir_all(&state_dir).unwrap();

        let cred_x = sample_credential("01234567-89ab-cdef-0123-456789abcdef", "cert-x");
        let cred_diff = sample_credential("89abcdef-0123-4567-89ab-cdef01234567", "cert-diff");

        struct FakePairer(spl_transport::credential::Credential);
        impl crate::private_link::Pairer for FakePairer {
            fn pair<'a>(
                &'a self,
                _link: &'a str,
                _device_label: &'a str,
                _additional_fields: &'a serde_json::Map<String, serde_json::Value>,
            ) -> std::pin::Pin<
                Box<
                    dyn std::future::Future<
                            Output = Result<
                                spl_transport::credential::Credential,
                                crate::private_link::PrivateStateError,
                            >,
                        > + Send
                        + 'a,
                >,
            > {
                let cred = self.0.clone();
                Box::pin(async move { Ok(cred) })
            }
        }

        // Run setup that hits MarkMismatch
        let mut out = Vec::new();
        let mut err = Vec::new();
        let _ = crate::cli::dispatch_setup_with_pairer_for_test(
            &FakePairer(cred_x.clone()),
            &config_root,
            &state_dir,
            "desktop",
            Some("wrong words"),
            std::io::Cursor::new(crate::private_link::DIRECT_PAIR_LINK_FOR_TEST.as_bytes()),
            &mut out,
            &mut err,
        )
        .await;

        assert!(config_root.join(PAIRING_ANSWER_FILENAME).exists());
        crate::private_link::persist_credential(&config_root, &cred_diff).unwrap();
        assert!(journal_mark_held_on_disk(&config_root));
    }

    fn fresh_ca_credential(cert_pem: &str) -> Credential {
        let key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).unwrap();
        let mut params = rcgen::CertificateParams::new(Vec::<String>::new()).unwrap();
        params.is_ca = rcgen::IsCa::Ca(rcgen::BasicConstraints::Unconstrained);
        let cert = params.self_signed(&key).unwrap();
        let spki = spl_core::ca::extract_spki_der(cert.der()).unwrap();
        Credential {
            instance_id: spl_core::relay_window::jid_from_spki(&spki).unwrap(),
            ca_fp_prefix: spl_core::ca::sha256(cert.der())[..16].to_vec(),
            endpoints: vec![],
            local_endpoints: None,
            client_cert_pem: cert_pem.to_owned(),
            client_key_pem: String::new(),
            ca_chain_pem: vec![cert.pem()],
            home_label: "home".into(),
            home_attestation: None,
            relay_origin: None,
            device_token: None,
            device_token_expires_at: None,
        }
    }

    #[test]
    fn resolve_journal_window_title_covers_confirmed_held_deleted_corrupt_and_unavailable() {
        let expected_default = text!("linux.window.yourjournal");
        let expected_unavailable = crate::copy::journal_mark_label(
            crate::copy::CopyKey::MarkUnavailableFirst.as_str(),
            crate::copy::CopyKey::MarkUnavailableSecond.as_str(),
        );
        assert!(expected_unavailable.contains('·'));
        assert_ne!(expected_unavailable, mark_unavailable_line());
        assert_ne!(expected_default.to_lowercase(), "solstone");

        let temp_a = tempfile::tempdir().unwrap();
        let cred_a = fresh_ca_credential("cert-a");
        let pairing_a = compute_pairing_id(&cred_a.client_cert_pem);

        // Unpaired (no files on disk).
        assert_eq!(
            resolve_journal_window_title(temp_a.path(), &cred_a),
            expected_default
        );

        // Held / unconfirmed.
        crate::private_link::persist_credential(temp_a.path(), &cred_a).unwrap();
        store_answer(temp_a.path(), "", &NoWriteFault).unwrap();
        assert_eq!(
            resolve_journal_window_title(temp_a.path(), &cred_a),
            expected_default
        );

        // Confirmed with valid pinned CA -> lowercase word1·word2.
        write_pairing_answer(temp_a.path(), &pairing_a).unwrap();
        let title_a = resolve_journal_window_title(temp_a.path(), &cred_a);
        assert!(title_a.contains('·'), "expected middot mark: {title_a}");
        assert_eq!(title_a, title_a.to_lowercase());
        assert_ne!(title_a, "solstone");
        assert_ne!(title_a, expected_default);
        assert_ne!(title_a, expected_unavailable);

        // Pending commit forces pre-confirmation fallback.
        begin_pairing_commit(temp_a.path(), &pairing_a, &NoWriteFault).unwrap();
        assert_eq!(
            resolve_journal_window_title(temp_a.path(), &cred_a),
            expected_default
        );
        finish_pairing_commit_with_fault(temp_a.path(), &pairing_a, &NoWriteFault).unwrap();

        // Distinct pinned CA JID produces a distinct mark.
        let temp_b = tempfile::tempdir().unwrap();
        let cred_b = loop {
            let candidate = fresh_ca_credential("cert-b");
            if crate::mark_cache::render_spec(&candidate.instance_id).map(|spec| spec.words)
                != crate::mark_cache::render_spec(&cred_a.instance_id).map(|spec| spec.words)
            {
                break candidate;
            }
        };
        let pairing_b = compute_pairing_id(&cred_b.client_cert_pem);
        crate::private_link::persist_credential(temp_b.path(), &cred_b).unwrap();
        write_pairing_answer(temp_b.path(), &pairing_b).unwrap();
        let title_b = resolve_journal_window_title(temp_b.path(), &cred_b);
        assert_ne!(title_a, title_b);

        // Disk-replaced pairing never shows the stale pairing's mark.
        crate::private_link::persist_credential(temp_a.path(), &cred_b).unwrap();
        assert_eq!(
            resolve_journal_window_title(temp_a.path(), &cred_a),
            expected_default
        );

        // Deleted credentials.json with intact pairing-answer.json returns "your journal".
        fs::remove_file(
            temp_a
                .path()
                .join(crate::private_link::CREDENTIALS_FILENAME),
        )
        .unwrap();
        assert_eq!(
            resolve_journal_window_title(temp_a.path(), &cred_a),
            expected_default
        );

        // Corrupt / unreadable credentials.json returns "your journal".
        fs::write(
            temp_a
                .path()
                .join(crate::private_link::CREDENTIALS_FILENAME),
            b"{broken",
        )
        .unwrap();
        assert_eq!(
            resolve_journal_window_title(temp_a.path(), &cred_a),
            expected_default
        );

        // CA mismatch (instance_id != pinned CA) is treated as held.
        let temp_mismatch = tempfile::tempdir().unwrap();
        let mut mismatched = cred_a.clone();
        mismatched.instance_id = cred_b.instance_id.clone();
        crate::private_link::persist_credential(temp_mismatch.path(), &mismatched).unwrap();
        write_pairing_answer(temp_mismatch.path(), &pairing_a).unwrap();
        assert_eq!(
            resolve_journal_window_title(temp_mismatch.path(), &mismatched),
            expected_default
        );

        // Unreadable CA: held when unaccepted (store_answer without UNVERIFIED_FILENAME),
        // two-word mark·unavailable once accepted via write_pairing_answer.
        let temp_unverified = tempfile::tempdir().unwrap();
        let unverified = sample_credential("not-a-valid-jid", "unverified-cert");
        let unverified_id = compute_pairing_id(&unverified.client_cert_pem);
        crate::private_link::persist_credential(temp_unverified.path(), &unverified).unwrap();
        store_answer(temp_unverified.path(), &unverified_id, &NoWriteFault).unwrap();
        assert_eq!(
            resolve_journal_window_title(temp_unverified.path(), &unverified),
            expected_default
        );
        write_pairing_answer(temp_unverified.path(), &unverified_id).unwrap();
        assert_eq!(
            resolve_journal_window_title(temp_unverified.path(), &unverified),
            expected_unavailable
        );
    }

    #[test]
    fn hold_stored_pairing_that_cant_stand_wipes_origin_on_mismatch_and_unverified_ca() {
        // CA mismatch branch.
        let temp_mismatch = tempfile::tempdir().unwrap();
        let mut cred = fresh_ca_credential("mismatch-cert");
        let other = fresh_ca_credential("other-cert");
        cred.instance_id = other.instance_id;
        let pairing_id = compute_pairing_id(&cred.client_cert_pem);
        let identity = crate::private_link::journal_identity_key(&cred);
        crate::private_link::persist_credential(temp_mismatch.path(), &cred).unwrap();
        write_pairing_answer(temp_mismatch.path(), &pairing_id).unwrap();
        let prepared = crate::journal_origin::prepare_for_pairing(
            temp_mismatch.path(),
            &pairing_id,
            &identity,
        )
        .unwrap();
        assert!(prepared.data_dir.exists());

        hold_stored_pairing_that_cant_stand(temp_mismatch.path(), &NoWriteFault).unwrap();
        assert_eq!(
            crate::journal_origin::active_store_id_for_test(temp_mismatch.path()),
            None
        );
        assert!(!prepared.data_dir.exists());

        // Unaccepted unreadable CA branch (store_answer without UNVERIFIED_FILENAME).
        let temp_unverified = tempfile::tempdir().unwrap();
        let bad = sample_credential("not-a-jid", "unverified-hold-cert");
        let bad_id = compute_pairing_id(&bad.client_cert_pem);
        let bad_identity = crate::private_link::journal_identity_key(&bad);
        crate::private_link::persist_credential(temp_unverified.path(), &bad).unwrap();
        store_answer(temp_unverified.path(), &bad_id, &NoWriteFault).unwrap();
        let prepared_bad = crate::journal_origin::prepare_for_pairing(
            temp_unverified.path(),
            &bad_id,
            &bad_identity,
        )
        .unwrap();
        assert!(prepared_bad.data_dir.exists());

        hold_stored_pairing_that_cant_stand(temp_unverified.path(), &NoWriteFault).unwrap();
        assert_eq!(
            crate::journal_origin::active_store_id_for_test(temp_unverified.path()),
            None
        );
        assert!(!prepared_bad.data_dir.exists());
    }
}
