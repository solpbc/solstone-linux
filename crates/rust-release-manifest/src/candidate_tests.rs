// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use super::*;
use jiff::Timestamp;
use std::ffi::OsStr;
use std::os::unix::fs::PermissionsExt;
use std::process::Output;
use std::sync::OnceLock;

static ARCHIVE: OnceLock<Vec<u8>> = OnceLock::new();

// `git archive` against the real checkout can transiently fail under a
// concurrent git operation on the same clone (an index/ref lock held by a
// sibling `git commit`/`fetch`/`gc`) -- normal in this org's shared-clone
// model, not a rare edge case. The prior version fed `output().unwrap()`'s
// `.stdout` straight into the tar unpacker with no status check: a failed,
// empty-stdout run produced a silently empty/corrupt fixture that every
// test drawing on `fixture()` then built on, surfacing as unrelated
// downstream assertion failures (hash/fork mismatches, missing files) with
// no diagnostic pointing back at the real cause. Retry a few times before
// treating it as a real failure, and fail loudly with the captured stderr
// when retries are exhausted rather than ever using unchecked stdout.
fn archive_head_with_retry(source: &Path) -> Vec<u8> {
    archive_head_with_attempts(source, 5)
}

fn archive_head_with_attempts(source: &Path, attempts: u32) -> Vec<u8> {
    let mut last_stderr = String::new();
    for attempt in 1..=attempts {
        let output = Command::new("git")
            .args(["archive", "--format=tar", "HEAD"])
            .current_dir(source)
            .output()
            .unwrap();
        if output.status.success() && !output.stdout.is_empty() {
            return output.stdout;
        }
        last_stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        if attempt < attempts {
            std::thread::sleep(std::time::Duration::from_millis(200 * attempt as u64));
        }
    }
    panic!(
        "git archive --format=tar HEAD failed in {source:?} after {attempts} attempts: {last_stderr}"
    );
}

fn normalize_fixture_workspace_version(path: &Path) {
    let manifest = fs::read_to_string(path).unwrap();
    let mut section = "";
    let mut replaced = false;
    let mut normalized = String::new();
    for line in manifest.lines() {
        if line.starts_with('[') {
            section = line;
        }
        let line = if section == "[workspace.package]" && line.starts_with("version = ") {
            replaced = true;
            "version = \"1.0.0\""
        } else {
            line
        };
        normalized.push_str(line);
        normalized.push('\n');
    }
    assert!(replaced, "fixture workspace version authority");
    fs::write(path, normalized).unwrap();
}

fn normalize_fixture_lock_versions(path: &Path) {
    let lock = fs::read_to_string(path).unwrap();
    let mut package = "";
    let mut replaced = 0;
    let mut normalized = String::new();
    for line in lock.lines() {
        if let Some(name) = line
            .strip_prefix("name = \"")
            .and_then(|value| value.strip_suffix('"'))
        {
            package = name;
        }
        let line = if line.starts_with("version = ")
            && matches!(
                package,
                "rust-release-manifest"
                    | "solstone-linux"
                    | "solstone-linux-window"
                    | "solstone-terminal"
                    | "solstone-i18n"
            ) {
            replaced += 1;
            "version = \"1.0.0\""
        } else {
            line
        };
        normalized.push_str(line);
        normalized.push('\n');
    }
    assert_eq!(replaced, 5, "fixture workspace lock authorities");
    fs::write(path, normalized).unwrap();
}

fn normalize_fixture_release_helper_dependency(path: &Path) {
    let manifest = fs::read_to_string(path).unwrap();
    let mut replaced = 0;
    let mut normalized = String::new();
    for line in manifest.lines() {
        let line = if line.starts_with("rust-release-manifest = { version = ") {
            replaced += 1;
            "rust-release-manifest = { version = \"1.0.0\", path = \"../rust-release-manifest\" }"
        } else if line.starts_with("solstone-terminal = { version = ") {
            replaced += 1;
            "solstone-terminal = { version = \"1.0.0\", path = \"../solstone-terminal\" }"
        } else {
            line
        };
        normalized.push_str(line);
        normalized.push('\n');
    }
    assert_eq!(replaced, 2, "fixture internal dependency authority");
    fs::write(path, normalized).unwrap();
}

fn normalize_fixture_window_dependency(path: &Path) {
    if !path.exists() {
        return;
    }
    let manifest = fs::read_to_string(path).unwrap();
    let mut replaced = 0;
    let mut normalized = String::new();
    for line in manifest.lines() {
        let line = if line.starts_with("solstone-linux = { version = ") {
            replaced += 1;
            "solstone-linux = { version = \"1.0.0\", path = \"../solstone-linux\" }"
        } else {
            line
        };
        normalized.push_str(line);
        normalized.push('\n');
    }
    assert_eq!(replaced, 1, "fixture window dependency authority");
    fs::write(path, normalized).unwrap();
}

/// Every crate that takes the workspace's string catalog asks for the
/// workspace version, which the fixture moves to 1.0.0.
fn normalize_fixture_i18n_dependency(path: &Path) {
    let manifest = fs::read_to_string(path).unwrap();
    let mut replaced = 0;
    let mut normalized = String::new();
    for line in manifest.lines() {
        let line = if line.starts_with("solstone-i18n = { version = ") {
            replaced += 1;
            "solstone-i18n = { version = \"1.0.0\", path = \"../solstone-i18n\" }"
        } else {
            line
        };
        normalized.push_str(line);
        normalized.push('\n');
    }
    assert_eq!(replaced, 1, "fixture string catalog dependency authority");
    fs::write(path, normalized).unwrap();
}

fn normalize_fixture_release_policy(path: &Path) {
    let policy = fs::read_to_string(path).unwrap();
    let mut section = "";
    let mut replaced = 0;
    let mut normalized = String::new();
    for line in policy.lines() {
        if line.starts_with('[') {
            section = line;
        }
        let line = if line.starts_with("install_command = ") {
            let spec = section
                .trim_matches(['[', ']'])
                .split_once('.')
                .and_then(|(_, id)| proof_spec(id).ok());
            let normalized = match spec {
                Some(spec) => {
                    let artifact = artifact_name(spec.artifact_kind, "1.0.0", spec.arch).unwrap();
                    match spec.artifact_kind {
                        "deb" => format!(
                            "install_command = [\"dpkg\", \"--install\", \"/input/{artifact}\"]"
                        ),
                        "rpm" => format!(
                            "install_command = [\"rpm\", \"--install\", \"/input/{artifact}\"]"
                        ),
                        _ => format!(
                            "install_command = [\"/input/install.sh\", \"--prefix\", \"/proof-root\", \"/input/{artifact}\"]"
                        ),
                    }
                }
                None => line.to_owned(),
            };
            if normalized != line {
                replaced += 1;
            }
            normalized
        } else {
            line.to_owned()
        };
        normalized.push_str(&line);
        normalized.push('\n');
    }
    assert_eq!(replaced, 6, "fixture release proof path authorities");
    fs::write(path, normalized).unwrap();
}

fn staged_baseline(staging: &StagingLayout) -> ExecutableIdentity {
    let member = package_member_evidence(
        &staging
            .deb_lane
            .join("solstone-linux-1.0.0-linux-x86_64.tar.gz"),
        "1.0.0",
    )
    .unwrap();
    ExecutableIdentity {
        sha256: member.sha256,
        bytes: member.bytes,
    }
}

fn stage_proof_runner(staging: &StagingLayout) {
    let runner = staging.proof_runner.join("proof-runner");
    fs::write(
        &runner,
        b"#!/bin/sh\nprintf '%s\\n' 'solstone-proof-runner-entry-v1' >&2\n",
    )
    .unwrap();
    fs::set_permissions(runner, fs::Permissions::from_mode(0o755)).unwrap();
}

pub(super) struct TestRepo {
    _temp: tempfile::TempDir,
    pub root: RepoRoot,
    pub commit: String,
    pub cargo_lock_sha256: String,
    pub cargo_deny_version: String,
    pub exceptions: Vec<String>,
}

pub(super) fn fixture() -> TestRepo {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let archive = ARCHIVE.get_or_init(|| archive_head_with_retry(&source));
    let temp = tempfile::tempdir().unwrap();
    Archive::new(Cursor::new(archive))
        .unpack(temp.path())
        .unwrap();
    normalize_fixture_workspace_version(&temp.path().join("Cargo.toml"));
    normalize_fixture_lock_versions(&temp.path().join("Cargo.lock"));
    normalize_fixture_release_helper_dependency(
        &temp.path().join("crates/solstone-linux/Cargo.toml"),
    );
    normalize_fixture_window_dependency(
        &temp.path().join("crates/solstone-linux-window/Cargo.toml"),
    );
    for krate in [
        "solstone-linux",
        "solstone-linux-window",
        "solstone-terminal",
    ] {
        normalize_fixture_i18n_dependency(
            &temp.path().join("crates").join(krate).join("Cargo.toml"),
        );
    }
    let image_policy = Path::new("packaging/release-policy.toml");
    if !temp.path().join(image_policy).exists() {
        fs::copy(source.join(image_policy), temp.path().join(image_policy)).unwrap();
    }
    normalize_fixture_release_policy(&temp.path().join(image_policy));
    // The fixture publishes its first entry (seq 1, version 1.0.0) against an
    // empty chain, so it starts from an empty head log rather than the
    // repository's own published history.
    fs::write(temp.path().join(TRANSPARENCY_HEAD_LOG), b"").unwrap();
    for args in [
        &["init", "-q"][..],
        // The fixture commits the whole workspace, enough loose objects for
        // `git commit` to start a detached `gc --auto`. That gc keeps writing
        // pack files while the temporary directory is removed, so the removal
        // fails and the fixture is left behind.
        &["config", "gc.auto", "0"][..],
        &["config", "user.email", "release-fixture@invalid.example"][..],
        &["config", "user.name", "Release Fixture"][..],
        &["add", "--all"][..],
        &["commit", "-q", "-m", "fixture"][..],
    ] {
        let mut command = Command::new("git");
        command.args(args).current_dir(temp.path());
        if args.first() == Some(&"commit") {
            command
                .env("GIT_AUTHOR_DATE", "2026-01-01T00:00:00Z")
                .env("GIT_COMMITTER_DATE", "2026-01-01T00:00:00Z");
        }
        assert!(command.status().unwrap().success());
    }
    let root = RepoRoot::validate_path(temp.path()).unwrap();
    let commit = command(root.path(), &["git", "rev-parse", "HEAD"]).unwrap();
    let cargo_lock_sha256 = digest(&fs::read(root.path().join("Cargo.lock")).unwrap());
    let makefile = fs::read_to_string(root.path().join("Makefile")).unwrap();
    let cargo_deny_version = makefile
        .lines()
        .find_map(|line| line.strip_prefix("CARGO_DENY_VERSION := "))
        .unwrap()
        .to_owned();
    let exceptions = ordered_exceptions(&root).unwrap();
    TestRepo {
        _temp: temp,
        root,
        commit,
        cargo_lock_sha256,
        cargo_deny_version,
        exceptions,
    }
}

#[test]
fn archive_head_with_retry_returns_real_tar_bytes() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let bytes = archive_head_with_attempts(&source, 1);
    assert!(!bytes.is_empty());
    // A `ustar` ("tar magic") string sits at offset 257 in a POSIX tar
    // header -- assert real archive framing, not just nonempty stdout.
    assert_eq!(&bytes[257..262], b"ustar");
}

#[test]
fn archive_head_with_retry_fails_loudly_rather_than_returning_bad_bytes() {
    let not_a_repo = tempfile::tempdir().unwrap();
    let result = std::panic::catch_unwind(|| archive_head_with_attempts(not_a_repo.path(), 1));
    let error = *result.unwrap_err().downcast::<String>().unwrap();
    assert!(error.contains("git archive --format=tar HEAD failed"));
    assert!(error.contains("after 1 attempts"));
}

pub(super) fn sha256_fixture() -> TestRepo {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let archive = Command::new("git")
        .args(["archive", "--format=tar", "HEAD"])
        .current_dir(&source)
        .output()
        .unwrap()
        .stdout;
    let temp = tempfile::tempdir().unwrap();
    Archive::new(Cursor::new(archive))
        .unpack(temp.path())
        .unwrap();
    normalize_fixture_workspace_version(&temp.path().join("Cargo.toml"));
    normalize_fixture_lock_versions(&temp.path().join("Cargo.lock"));
    normalize_fixture_release_helper_dependency(
        &temp.path().join("crates/solstone-linux/Cargo.toml"),
    );
    normalize_fixture_window_dependency(
        &temp.path().join("crates/solstone-linux-window/Cargo.toml"),
    );
    for krate in [
        "solstone-linux",
        "solstone-linux-window",
        "solstone-terminal",
    ] {
        normalize_fixture_i18n_dependency(
            &temp.path().join("crates").join(krate).join("Cargo.toml"),
        );
    }
    let image_policy = Path::new("packaging/release-policy.toml");
    if !temp.path().join(image_policy).exists() {
        fs::copy(source.join(image_policy), temp.path().join(image_policy)).unwrap();
    }
    normalize_fixture_release_policy(&temp.path().join(image_policy));
    assert!(
        Command::new("git")
            .args(["init", "-q", "--object-format=sha256"])
            .current_dir(temp.path())
            .status()
            .unwrap()
            .success()
    );
    for args in [
        // No detached `gc --auto`: see `fixture()`.
        &["config", "gc.auto", "0"][..],
        &["config", "user.email", "release-fixture@invalid.example"][..],
        &["config", "user.name", "Release Fixture"][..],
        &["add", "--all"][..],
        &["commit", "-q", "-m", "fixture"][..],
    ] {
        assert!(
            Command::new("git")
                .args(args)
                .current_dir(temp.path())
                .env("GIT_AUTHOR_DATE", "2026-01-01T00:00:00Z")
                .env("GIT_COMMITTER_DATE", "2026-01-01T00:00:00Z")
                .status()
                .unwrap()
                .success()
        );
    }
    let root = RepoRoot::validate_path(temp.path()).unwrap();
    let commit = command(root.path(), &["git", "rev-parse", "HEAD"]).unwrap();
    let cargo_lock_sha256 = digest(&fs::read(root.path().join("Cargo.lock")).unwrap());
    let makefile = fs::read_to_string(root.path().join("Makefile")).unwrap();
    let cargo_deny_version = makefile
        .lines()
        .find_map(|line| line.strip_prefix("CARGO_DENY_VERSION := "))
        .unwrap()
        .into();
    let exceptions = ordered_exceptions(&root).unwrap();
    TestRepo {
        _temp: temp,
        root,
        commit,
        cargo_lock_sha256,
        cargo_deny_version,
        exceptions,
    }
}

pub(super) struct StubPath {
    _temp: tempfile::TempDir,
    pub bin: PathBuf,
    pub argv: PathBuf,
    pub tripwire: PathBuf,
    pub output: PathBuf,
}

impl StubPath {
    pub fn new(name: &str, output_fixture: Option<&Path>) -> Self {
        let temp = tempfile::tempdir().unwrap();
        let bin = temp.path().join("bin");
        fs::create_dir(&bin).unwrap();
        let argv = temp.path().join("argv");
        let tripwire = temp.path().join("tripwire");
        let output = temp.path().join("output");
        let executable = bin.join(name);
        let fixture = output_fixture.map_or_else(String::new, |path| path.display().to_string());
        fs::write(
            &executable,
            format!(
                "#!/bin/sh\nprintf '%s\\0' \"$PWD\" \"$@\" > \"$ARGV_RECORD\"\n\
                 if [ -n \"$TRIPWIRE\" ]; then printf called > \"$TRIPWIRE\"; fi\n\
                 if [ -n '{fixture}' ]; then cp '{fixture}' \"$STUB_OUTPUT\"; fi\n"
            ),
        )
        .unwrap();
        fs::set_permissions(&executable, fs::Permissions::from_mode(0o755)).unwrap();
        Self {
            _temp: temp,
            bin,
            argv,
            tripwire,
            output,
        }
    }

    pub fn command(&self, name: &str) -> Command {
        let mut command = Command::new(self.bin.join(name));
        command
            .env("ARGV_RECORD", &self.argv)
            .env("TRIPWIRE", &self.tripwire)
            .env("STUB_OUTPUT", &self.output);
        command
    }

    pub fn run(&self, name: &str, args: &[&str]) -> Output {
        retry_on_executable_file_busy(|| self.command(name).args(args).output()).unwrap()
    }
}

#[test]
fn fixture_binds_real_repository_authorities() {
    let repo = fixture();
    assert_eq!(repo.commit.len(), 40);
    assert!(is_sha256(&repo.cargo_lock_sha256));
    assert_eq!(repo.cargo_deny_version, CARGO_DENY_VERSION);
    assert_eq!(repo.exceptions, TEST_EXCEPTIONS);
}

#[test]
fn lane_rejects_carried_source_that_disagrees_with_exported_context() {
    let repo = fixture();
    let temp = tempfile::tempdir().unwrap();
    let context_root = temp.path().join("context");
    fs::create_dir(&context_root).unwrap();
    let context = export_immutable_context(&repo.root, &context_root).unwrap();
    let error = emit_lane_handoff_in(
        &LaneEmitRequest {
            lane: Lane::Deb,
            invocation_id: "d",
            source_commit: &"e".repeat(40),
            source_archive_sha256: &context.archive_sha256,
            expected_cargo_lock_sha256: &context.cargo_lock_sha256,
            version: "1.0.0",
            target: ReleaseArch::X86_64.triple(),
            profile: "release",
            features: Vec::new(),
            image_digest: &format!("sha256:{}", "f".repeat(64)),
            baseline_executable: Path::new("target/release/solstone-linux"),
            artifacts: Vec::new(),
            output: Path::new("unused"),
        },
        &context_root,
    )
    .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("immutable context binding mismatch")
    );
}

#[test]
fn path_stub_records_nul_safe_argv_and_cwd() {
    let stub = StubPath::new("tool", None);
    assert!(stub.run("tool", &["one", "two words"]).status.success());
    let bytes = fs::read(&stub.argv).unwrap();
    let fields = bytes.split(|byte| *byte == 0).collect::<Vec<_>>();
    assert_eq!(fields[1], b"one");
    assert_eq!(fields[2], b"two words");
    assert!(stub.tripwire.exists());
}

#[test]
fn exclusive_lock_loser_mutates_nothing() {
    let repo = fixture();
    fs::create_dir(repo.root.path().join("dist")).unwrap();
    let owner = CandidateLock::acquire(&repo.root).unwrap();
    let before = fs::read_dir(repo.root.path().join("dist")).unwrap().count();
    assert!(CandidateLock::acquire(&repo.root).is_err());
    assert_eq!(
        fs::read_dir(repo.root.path().join("dist")).unwrap().count(),
        before
    );
    drop(owner);
}

#[test]
fn explicit_lock_release_reports_replacement_and_preserves_foreign_file() {
    let repo = fixture();
    let lock = CandidateLock::acquire(&repo.root).unwrap();
    let path = lock.path().to_owned();
    fs::remove_file(&path).unwrap();
    fs::write(&path, b"foreign").unwrap();
    let error = lock.release().unwrap_err();
    assert!(error.to_string().contains("repair:"));
    assert_eq!(fs::read(path).unwrap(), b"foreign");
}

#[test]
fn staging_paths_are_owner_scoped() {
    let repo = fixture();
    let lock = CandidateLock::acquire(&repo.root).unwrap();
    let staging = StagingLayout::create(&repo.root, &lock).unwrap();
    assert!(
        staging.root.starts_with(
            repo.root
                .path()
                .join("dist/.rust-release-candidate-staging")
        )
    );
    for path in [
        &staging.context,
        &staging.deb_lane,
        &staging.rpm_lane,
        &staging.advisory_db,
        &staging.payload,
    ] {
        assert!(path.is_dir());
    }
}

#[test]
fn staging_construction_failure_cleans_only_owned_root_and_reports_residue() {
    let repo = fixture();
    let parent = repo
        .root
        .path()
        .join("dist/.rust-release-candidate-staging");
    fs::create_dir_all(&parent).unwrap();
    let sibling = parent.join("foreign");
    fs::create_dir(&sibling).unwrap();
    fs::write(sibling.join("canary"), b"foreign").unwrap();

    let transaction = TransactionComponent::new("owned-mid-failure").unwrap();
    let owned = parent.join("owned-mid-failure");
    fs::create_dir(&owned).unwrap();
    fs::write(owned.join("lane-rpm"), b"blocks directory creation").unwrap();
    let identity = FileIdentity::from_metadata(&fs::symlink_metadata(&owned).unwrap());
    assert!(
        StagingLayout::initialize_reserved(&repo.root, owned.clone(), transaction, identity)
            .is_err()
    );
    assert!(!owned.exists());
    assert_eq!(fs::read(sibling.join("canary")).unwrap(), b"foreign");
    assert!(!repo.root.path().join("dist/rust").exists());
    assert!(!repo.root.path().join("dist/rust-evidence").exists());

    let transaction = TransactionComponent::new("owned-cleanup-failure").unwrap();
    let residue = parent.join("owned-cleanup-failure");
    fs::create_dir(&residue).unwrap();
    fs::write(residue.join("lane-rpm"), b"blocks directory creation").unwrap();
    fs::set_permissions(&residue, fs::Permissions::from_mode(0o555)).unwrap();
    let identity = FileIdentity::from_metadata(&fs::symlink_metadata(&residue).unwrap());
    let error =
        StagingLayout::initialize_reserved(&repo.root, residue.clone(), transaction, identity)
            .unwrap_err();
    assert!(error.to_string().contains("Permission denied"));
    assert!(error.to_string().contains("repair: inspect only"));
    assert!(
        !error
            .to_string()
            .contains(repo.root.path().to_str().unwrap())
    );
    let residue = fs::read_dir(&parent)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| {
            path.file_name()
                .unwrap()
                .to_string_lossy()
                .contains("quarantine")
        })
        .unwrap();
    fs::set_permissions(&residue, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(residue.exists());
    assert_eq!(fs::read(sibling.join("canary")).unwrap(), b"foreign");
    fs::remove_dir_all(residue).unwrap();
}

#[test]
fn controlled_rollback_removes_only_owned_payload_and_evidence() {
    let repo = fixture();
    let payload = repo.root.path().join("dist/rust");
    let evidence = repo.root.path().join("dist/rust-evidence/1.0.0");
    let proofs = evidence.join("proofs");
    fs::create_dir_all(&payload).unwrap();
    fs::create_dir_all(&proofs).unwrap();
    fs::write(payload.join("candidate"), b"bytes").unwrap();
    fs::write(evidence.join("ledger.json"), b"ledger").unwrap();
    fs::write(proofs.join("debian-amd64.json"), b"proof").unwrap();
    let unowned = repo
        .root
        .path()
        .join("dist/rust-evidence/other/ledger.json");
    fs::create_dir_all(unowned.parent().unwrap()).unwrap();
    fs::write(&unowned, b"retain").unwrap();
    let payload_identity = FileIdentity::from_metadata(&fs::symlink_metadata(&payload).unwrap());
    let evidence_identity = FileIdentity::from_metadata(&fs::symlink_metadata(&evidence).unwrap());
    let error = CleanupPlan::new(vec![
        CleanupEntry {
            path: ReservedPath::Payload,
            expected_type: ExpectedLeaf::Directory,
            expected_identity: payload_identity,
        },
        CleanupEntry {
            path: ReservedPath::EvidenceVersion(VersionComponent::new("1.0.0").unwrap()),
            expected_type: ExpectedLeaf::Directory,
            expected_identity: evidence_identity,
        },
    ])
    .unwrap()
    .finish_error(
        ReservedReleaseBoundary::new(&repo.root),
        Error::new("controlled failure"),
    );
    assert_eq!(error.to_string(), "controlled failure");
    assert!(!payload.exists());
    assert!(!evidence.exists());
    assert_eq!(fs::read(unowned).unwrap(), b"retain");
}

#[test]
fn controlled_rollback_reports_exact_residue() {
    let repo = fixture();
    let payload = repo.root.path().join("dist/rust");
    fs::create_dir_all(&payload).unwrap();
    fs::write(payload.join("owned"), b"owned").unwrap();
    fs::set_permissions(&payload, fs::Permissions::from_mode(0o555)).unwrap();
    let identity = FileIdentity::from_metadata(&fs::symlink_metadata(&payload).unwrap());
    let error = CleanupPlan::new(vec![CleanupEntry {
        path: ReservedPath::Payload,
        expected_type: ExpectedLeaf::Directory,
        expected_identity: identity,
    }])
    .unwrap()
    .finish_error(
        ReservedReleaseBoundary::new(&repo.root),
        Error::new("controlled failure"),
    );
    assert!(error.to_string().starts_with("controlled failure\n"));
    assert!(error.to_string().contains("residual=[dist/.rust."));
    assert!(
        !error
            .to_string()
            .contains(repo.root.path().to_str().unwrap())
    );
    assert!(error.to_string().contains("repair:"));
}

#[test]
fn clean_tree_accepts_an_absent_ignored_candidate_path() {
    let repo = fixture();
    let dist = repo.root.path().join("dist");
    fs::create_dir(&dist).unwrap();
    let payload = dist.join("rust");
    assert!(!payload.exists());
    require_clean_tree(repo.root.path(), &payload).unwrap();
    assert!(!payload.exists());
}

#[test]
fn immutable_context_uses_committed_archive() {
    let repo = fixture();
    fs::write(repo.root.path().join("UNTRACKED_CANARY"), b"ambient").unwrap();
    let destination = tempfile::tempdir().unwrap();
    let context = export_immutable_context(&repo.root, destination.path()).unwrap();
    assert_eq!(context.commit, repo.commit);
    assert_eq!(context.cargo_lock_sha256, repo.cargo_lock_sha256);
    assert!(!destination.path().join("UNTRACKED_CANARY").exists());
}

/// Rewrite one `key = value` line inside one policy table, or with `None`
/// remove it; panics unless exactly one line matched.
pub(super) fn edit_policy_line(text: &str, table: &str, key: &str, line: Option<&str>) -> String {
    let mut section = String::new();
    let mut edited = 0;
    let mut output = String::new();
    for current in text.lines() {
        if current.starts_with('[') {
            section = current.trim_matches(['[', ']']).to_owned();
        }
        if section == table && current.starts_with(&format!("{key} = ")) {
            edited += 1;
            if let Some(line) = line {
                output.push_str(line);
                output.push('\n');
            }
            continue;
        }
        output.push_str(current);
        output.push('\n');
    }
    assert_eq!(edited, 1, "policy line {table}.{key}");
    output
}

/// Copy the pinned x86_64 roles and proof observations into the aarch64
/// tables, as an operator would after observing them on a native host.
pub(super) fn pin_aarch64_policy(text: &str) -> String {
    let mut text = text.to_owned();
    for key in [
        "build_ubuntu",
        "build_fedora",
        "proof_debian",
        "proof_rpm",
        "proof_tar",
    ] {
        let value = policy_line(&text, "x86_64", key);
        text = edit_policy_line(&text, "aarch64", key, Some(&value));
    }
    for (x86, arm) in [
        ("x86_64.debian-amd64", "aarch64.debian-arm64"),
        ("x86_64.rpm-x86_64", "aarch64.rpm-aarch64"),
        ("x86_64.tar-x86_64", "aarch64.tar-aarch64"),
    ] {
        for key in ["image_digest", "os_release", "package_manager_version"] {
            let value = policy_line(&text, x86, key);
            text = edit_policy_line(&text, arm, key, Some(&value));
        }
    }
    text
}

fn unpin_aarch64_policy(text: &str) -> String {
    let mut text = text.to_owned();
    for key in [
        "build_ubuntu",
        "build_fedora",
        "proof_debian",
        "proof_rpm",
        "proof_tar",
    ] {
        text = edit_policy_line(
            &text,
            "aarch64",
            key,
            Some(&format!("{key} = \"unpinned\"")),
        );
    }
    for table in [
        "aarch64.debian-arm64",
        "aarch64.rpm-aarch64",
        "aarch64.tar-aarch64",
    ] {
        for key in ["image_digest", "os_release"] {
            text = edit_policy_line(&text, table, key, Some(&format!("{key} = \"unpinned\"")));
        }
    }
    text
}

fn policy_line(text: &str, table: &str, key: &str) -> String {
    let mut section = "";
    text.lines()
        .find(|line| {
            if line.starts_with('[') {
                section = line.trim_matches(['[', ']']);
            }
            section == table && line.starts_with(&format!("{key} = "))
        })
        .unwrap()
        .to_owned()
}

#[test]
fn release_image_policy_is_digest_only_strict_and_immutable() {
    let repo = fixture();
    let destination = tempfile::tempdir().unwrap();
    let context = export_immutable_context(&repo.root, destination.path()).unwrap();
    let expected = ReleaseImages::from_context(&context, ReleaseArch::X86_64).unwrap();
    assert_eq!(expected.arch, ReleaseArch::X86_64);
    fs::write(
        repo.root.path().join("packaging/release-policy.toml"),
        "build_ubuntu = \"ubuntu:latest\"\n",
    )
    .unwrap();
    assert_eq!(
        ReleaseImages::from_context(&context, ReleaseArch::X86_64).unwrap(),
        expected
    );

    let policy = context.path.join("packaging/release-policy.toml");
    let valid = fs::read(&policy).unwrap();
    let text = String::from_utf8(valid.clone()).unwrap();
    let digest_a = format!("sha256:{}", "a".repeat(64));
    let mut invalid = vec![
        String::new(),
        // The pre-architecture flat layout is no longer an exact policy.
        format!(
            "build_ubuntu = \"{digest_a}\"\nbuild_fedora = \"{digest_a}\"\nproof_debian = \"{digest_a}\"\nproof_rpm = \"{digest_a}\"\nproof_tar = \"{digest_a}\"\n"
        ),
        edit_policy_line(
            &text,
            "x86_64",
            "build_ubuntu",
            Some("build_ubuntu = \"ubuntu:22.04\""),
        ),
        edit_policy_line(
            &text,
            "x86_64",
            "build_ubuntu",
            Some("build_ubuntu = \"--image\""),
        ),
        edit_policy_line(&text, "x86_64", "build_fedora", None),
        edit_policy_line(
            &text,
            "x86_64",
            "proof_tar",
            Some(&format!(
                "{}\nunknown = \"{digest_a}\"",
                policy_line(&text, "x86_64", "proof_tar")
            )),
        ),
        // Each architecture carries exactly its own three proof tables.
        text.replace("[x86_64.tar-x86_64]", "[x86_64.tar-aarch64]"),
        text.replace("[aarch64.rpm-aarch64]", "[aarch64.rpm-x86_64]"),
        format!("{text}\n[riscv64]\nbuild_ubuntu = \"{digest_a}\"\n"),
        text.split("[aarch64]").next().unwrap().to_owned(),
    ];
    invalid.push(text.replace(
        "\"dpkg\", \"--install\"",
        "\"dpkg\", \"--root=/proof-root\", \"--install\"",
    ));
    for invalid in invalid {
        fs::write(&policy, invalid).unwrap();
        assert!(ReleaseImages::from_context(&context, ReleaseArch::X86_64).is_err());
    }
    fs::write(&policy, valid).unwrap();
}

#[test]
fn unpinned_architecture_policy_is_refused_by_name() {
    let repo = fixture();
    let destination = tempfile::tempdir().unwrap();
    let context = export_immutable_context(&repo.root, destination.path()).unwrap();
    let policy = context.path.join("packaging/release-policy.toml");
    let text = fs::read_to_string(&policy).unwrap();

    // aarch64 tables left as placeholders, as they are until observed natively.
    fs::write(&policy, unpin_aarch64_policy(&text)).unwrap();
    let error = ReleaseImages::from_context(&context, ReleaseArch::Aarch64).unwrap_err();
    assert!(
        error
            .to_string()
            .starts_with("release policy aarch64 unpinned: "),
        "{error}"
    );
    ReleaseImages::from_context(&context, ReleaseArch::X86_64).unwrap();

    // One remaining placeholder anywhere in the selected tables still refuses.
    let pinned = pin_aarch64_policy(&text);
    for (table, key) in [
        ("aarch64", "proof_rpm"),
        ("aarch64.debian-arm64", "os_release"),
        ("aarch64.tar-aarch64", "image_digest"),
    ] {
        fs::write(
            &policy,
            edit_policy_line(&pinned, table, key, Some(&format!("{key} = \"unpinned\""))),
        )
        .unwrap();
        let error = ReleaseImages::from_context(&context, ReleaseArch::Aarch64).unwrap_err();
        assert!(error.to_string().contains("aarch64 unpinned"), "{error}");
    }
    fs::write(
        &policy,
        edit_policy_line(
            &text,
            "x86_64",
            "build_ubuntu",
            Some("build_ubuntu = \"unpinned\""),
        ),
    )
    .unwrap();
    let error = ReleaseImages::from_context(&context, ReleaseArch::X86_64).unwrap_err();
    assert!(
        error
            .to_string()
            .starts_with("release policy x86_64 unpinned: "),
        "{error}"
    );

    // Once pinned, aarch64 selects its own roles and arm64 proof IDs.
    fs::write(&policy, &pinned).unwrap();
    let selected = ReleaseImages::from_context(&context, ReleaseArch::Aarch64).unwrap();
    assert_eq!(selected.arch, ReleaseArch::Aarch64);
    assert_eq!(
        selected.proof_policies().map(|(id, _, _)| id),
        ["debian-arm64", "rpm-aarch64", "tar-aarch64"]
    );
    assert_eq!(
        selected.debian.install_command.last().unwrap(),
        "/input/solstone-linux_1.0.0-1_arm64.deb"
    );
    assert!(selected.proof_policy("debian-amd64").is_err());
}

#[test]
fn typed_release_authorities_match_parallel_serialized_contracts() {
    let repo = fixture();
    let destination = tempfile::tempdir().unwrap();
    let context = export_immutable_context(&repo.root, destination.path()).unwrap();
    let policy = ReleaseImages::from_context(&context, ReleaseArch::X86_64).unwrap();
    assert_eq!(
        policy.proof_policies().map(|(id, _, image)| (id, image)),
        [
            (
                ReleaseArch::X86_64.proof_specs()[0].id,
                policy.proof_debian.as_str()
            ),
            (
                ReleaseArch::X86_64.proof_specs()[1].id,
                policy.proof_rpm.as_str()
            ),
            (
                ReleaseArch::X86_64.proof_specs()[2].id,
                policy.proof_tar.as_str()
            ),
        ]
    );
    let identity = |byte: char| ImageIdentity {
        configured_reference: format!("sha256:{}", byte.to_string().repeat(64)),
        digest: format!("sha256:{}", byte.to_string().repeat(64)),
    };
    let resolved = ResolvedImages {
        arch: ReleaseArch::X86_64,
        build_ubuntu: identity('a'),
        build_fedora: identity('b'),
        proof_debian: identity('c'),
        proof_rpm: identity('d'),
        proof_tar: identity('e'),
    };
    assert_eq!(
        resolved
            .proof_images()
            .map(|(id, image)| (id, image.digest.as_str())),
        [
            (
                ReleaseArch::X86_64.proof_specs()[0].id,
                resolved.proof_debian.digest.as_str()
            ),
            (
                ReleaseArch::X86_64.proof_specs()[1].id,
                resolved.proof_rpm.digest.as_str()
            ),
            (
                ReleaseArch::X86_64.proof_specs()[2].id,
                resolved.proof_tar.digest.as_str()
            ),
        ]
    );

    for spec in ALL_PROOF_SPECS {
        let name = artifact_name(spec.artifact_kind, "1.0.0", spec.arch).unwrap();
        assert_eq!(
            artifact_kind(&name, Some("1.0.0")).unwrap(),
            spec.artifact_kind
        );
        assert_eq!(artifact_arch(&name).unwrap(), spec.arch);
    }

    let tool_keys = crate::tests::tools().into_keys().collect::<BTreeSet<_>>();
    assert_eq!(
        tool_keys,
        TOOL_SPECS
            .iter()
            .map(|spec| spec.key.to_owned())
            .collect::<BTreeSet<_>>()
    );
    assert_eq!(
        TOOL_SPECS
            .iter()
            .filter(|spec| spec.source == ToolSource::Host)
            .map(|spec| spec.key)
            .collect::<BTreeSet<_>>(),
        BTreeSet::from(["container_engine", "manifest_validator"])
    );
}

#[test]
fn release_image_resolution_rejects_absent_and_mismatched_local_ids() {
    let proof_policy = |image_digest: String| ProofPlatformPolicy {
        image_digest,
        os_release: "Ubuntu 22.04.5 LTS".into(),
        package_manager_version: "dpkg 1".into(),
        install_command: vec!["install".into()],
        version_command: vec!["version".into()],
        executable_path: "/usr/bin/solstone-linux".into(),
        executable_mode: 0o755,
    };
    let images = ReleaseImages {
        arch: ReleaseArch::X86_64,
        build_ubuntu: format!("sha256:{}", "a".repeat(64)),
        build_fedora: format!("sha256:{}", "b".repeat(64)),
        proof_debian: format!("sha256:{}", "a".repeat(64)),
        proof_rpm: format!("sha256:{}", "b".repeat(64)),
        proof_tar: format!("sha256:{}", "a".repeat(64)),
        debian: proof_policy(format!("sha256:{}", "a".repeat(64))),
        rpm: proof_policy(format!("sha256:{}", "b".repeat(64))),
        tar: proof_policy(format!("sha256:{}", "a".repeat(64))),
    };
    let mismatch = format!("#!/bin/sh\nprintf '%s' '{}'\n", image_json('c'));
    let (_bin, processes) = process_bin("#!/bin/sh\nexit 97\n", Some(&mismatch));
    assert!(resolve_release_images(&processes, ContainerEngine::Podman, &images).is_err());
    let (_bin, absent) = process_bin("#!/bin/sh\nexit 97\n", Some("#!/bin/sh\nexit 44\n"));
    assert!(resolve_release_images(&absent, ContainerEngine::Podman, &images).is_err());
}

fn executable(path: &Path, body: &str) {
    fs::write(path, body).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

// Exec'ing a file immediately after writing+chmod'ing it is a documented
// Linux race under heavy concurrent test-thread load (fork/exec churn from
// sibling `#[test]` threads can transiently hold the just-closed inode
// busy) -- reproduced directly running this crate's suite at default
// parallelism, never in isolation. The write is already correct; only a
// fresh executable's first invocation needs this tolerance, so it stays
// confined to the test helpers that immediately run what they just wrote,
// rather than changing production exec behavior in `candidate.rs`.
pub(super) fn retry_on_executable_file_busy<T>(
    mut attempt: impl FnMut() -> std::io::Result<T>,
) -> std::io::Result<T> {
    let mut last = attempt();
    for delay_ms in [20, 60, 150] {
        if !matches!(
            &last,
            Err(error) if error.kind() == std::io::ErrorKind::ExecutableFileBusy
        ) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(delay_ms));
        last = attempt();
    }
    last
}

pub(super) fn retry_on_text_file_busy<T>(mut attempt: impl FnMut() -> Result<T>) -> Result<T> {
    let mut last = attempt();
    for delay_ms in [20, 60, 150] {
        if !matches!(&last, Err(error) if error.to_string().contains("Text file busy")) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(delay_ms));
        last = attempt();
    }
    last
}

pub(super) fn process_bin(
    cargo_body: &str,
    podman_body: Option<&str>,
) -> (tempfile::TempDir, ProcessEnvironment) {
    let temp = tempfile::tempdir().unwrap();
    executable(&temp.path().join("cargo"), cargo_body);
    if let Some(body) = podman_body {
        executable(&temp.path().join("podman"), body);
    }
    let path = format!("{}:/usr/bin:/bin", temp.path().display());
    (temp, ProcessEnvironment::with_path(OsStr::new(&path)))
}

#[test]
fn container_build_failure_reports_sanitized_container_stderr() {
    let script = "#!/bin/sh\nprintf 'error: Rust compiler mismatch:\\texpected 1.97.1 x86_64-unknown-linux-gnu, actual different\\001\\n' >&2\nexit 1\n";
    let (_bin, processes) = process_bin("#!/bin/sh\nexit 97\n", Some(script));
    let error = retry_on_text_file_busy(|| {
        run_success_owned(&processes, Path::new("."), "podman", &["build".to_owned()])
    })
    .unwrap_err()
    .to_string();
    assert!(error.contains(
        "stderr: error: Rust compiler mismatch: expected 1.97.1 x86_64-unknown-linux-gnu, actual different\\x01"
    ));
    assert!(error.contains(
        "repair: inspect the container diagnostic above, correct the reported release input, and retry"
    ));
}

#[test]
fn linker_identity_canonicalizes_vendor_parenthetical_and_fails_closed() {
    let identity = linker_identity_from_line("GNU ld (GNU Binutils for Ubuntu) 2.38").unwrap();
    assert_eq!(identity, "GNU ld 2.38");
    validate_identity("ubuntu_linker", &identity).unwrap();

    let error = linker_identity_from_line("GNU ld GNU Binutils for Ubuntu 2.38")
        .unwrap_err()
        .to_string();
    assert!(error.contains("ld identity mismatch: expected nonempty vendor parenthetical"));
    for malformed in ["GNU ld () 2.38", "GNU ld (GNU (Binutils) Ubuntu) 2.38"] {
        let error = linker_identity_from_line(malformed)
            .unwrap_err()
            .to_string();
        assert!(error.contains("ld identity mismatch: expected nonempty vendor parenthetical"));
        assert!(error.contains("repair: provision GNU ld"));
    }
}

#[test]
fn command_first_line_validates_only_retained_identity() {
    let bin = tempfile::tempdir().unwrap();
    let accepted = bin.path().join("accepted-tool");
    executable(
        &accepted,
        "#!/bin/sh\nprintf '%s\\n' 'gzip 1.10' 'license: https://example.invalid/license'\n",
    );
    let value =
        retry_on_text_file_busy(|| command_first_line(accepted.to_str().unwrap(), &["--version"]))
            .unwrap();
    assert_eq!(value, "gzip 1.10");
    assert!(!value.contains("https://"));

    let rejected = bin.path().join("rejected-tool");
    executable(
        &rejected,
        "#!/bin/sh\nprintf '%s\\n' 'gzip https://example.invalid/license' 'discarded text'\n",
    );
    assert!(
        retry_on_text_file_busy(|| command_first_line(rejected.to_str().unwrap(), &["--version"]))
            .is_err()
    );
}

pub(super) fn git_repo() -> tempfile::TempDir {
    let temp = tempfile::tempdir().unwrap();
    for args in [
        &["init", "-q"][..],
        &["config", "user.email", "advisory@invalid.example"][..],
        &["config", "user.name", "Advisory Fixture"][..],
    ] {
        assert!(
            Command::new("git")
                .args(args)
                .current_dir(temp.path())
                .status()
                .unwrap()
                .success()
        );
    }
    fs::create_dir_all(
        temp.path()
            .join("crates/definitely-absent-solstone-fixture"),
    )
    .unwrap();
    fs::write(
        temp.path()
            .join("crates/definitely-absent-solstone-fixture/RUSTSEC-2099-0003.md"),
        r#"```toml
[advisory]
id = "RUSTSEC-2099-0003"
package = "definitely-absent-solstone-fixture"
date = "2099-01-03"
url = "https://example.invalid/RUSTSEC-2099-0003"

[versions]
patched = []
```
"#,
    )
    .unwrap();
    for args in [
        &["add", "--all"][..],
        &["commit", "-q", "-m", "advisories"][..],
    ] {
        assert!(
            Command::new("git")
                .args(args)
                .current_dir(temp.path())
                .status()
                .unwrap()
                .success()
        );
    }
    temp
}

pub(super) fn descriptor(
    root: &Path,
    db: &Path,
    extra: Option<(&str, Value)>,
    acquired_at: &str,
) -> PathBuf {
    let mut value = serde_json::json!({
        "schema_version": 1,
        "source_id": "rustsec snapshot 1",
        "db_path": db,
        "acquired_at": acquired_at,
    });
    if let Some((key, extra)) = extra {
        value[key] = extra;
    }
    let path = root.join("advisory-descriptor.json");
    fs::write(path.as_path(), serde_json::to_vec(&value).unwrap()).unwrap();
    path
}

pub(super) fn current_time() -> String {
    time::utc_seconds(Timestamp::now())
}

fn cargo_deny_fixture_prerequisite(cargo: &Path) -> Result<()> {
    // A freshly written+chmod'd fixture script can transiently fail to
    // spawn (`ExecutableFileBusy`) under heavy concurrent test load (see
    // `retry_on_text_file_busy` above) -- `.output().ok()` collapsed every
    // spawn error, transient or genuine, into the same "unavailable"
    // sentinel, so the transient case was indistinguishable from a real
    // missing binary and unretryable from outside this function. Retry
    // only that exact kind; a genuinely absent `cargo` fails with
    // `NotFound` identically on every attempt, so this changes nothing for
    // that (already-tested) case.
    let spawned =
        retry_on_executable_file_busy(|| Command::new(cargo).args(["deny", "--version"]).output());
    let actual = spawned
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "unavailable".into());
    let expected = format!("cargo-deny {CARGO_DENY_VERSION}");
    if actual != expected {
        return Err(Error::new(format!(
            "cargo-deny fixture prerequisite mismatch: expected {expected}, actual {actual}\nrepair: install cargo-deny {CARGO_DENY_VERSION}"
        )));
    }
    Ok(())
}

fn require_fixture_dependency(root: &Path, cargo: &Path) -> Result<()> {
    let output = Command::new(cargo)
        .args(["metadata", "--locked", "--offline", "--format-version", "1"])
        .current_dir(root)
        .output()
        .map_err(display_error)?;
    // The offline resolve covers the whole lockfile, including dependencies that
    // never build on this platform, so an unpopulated registry cache fails here
    // rather than at build time. Report that separately from a genuinely absent
    // crate: the two have opposite repairs, and conflating them sends a reader
    // to edit the fixture when the checkout simply was not fetched.
    if !output.status.success() {
        let status = output
            .status
            .code()
            .map_or_else(|| "signal".to_owned(), |code| code.to_string());
        return Err(Error::new(format!(
            "cargo metadata mismatch: expected an offline resolve of the locked graph, actual exit {status}\ncargo: {}\nrepair: run 'cargo fetch --locked' once in this checkout; the offline resolve needs every crate in the lockfile cached, including ones that never build on this platform",
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    let packages = serde_json::from_slice::<Value>(&output.stdout)
        .ok()
        .and_then(|value| value["packages"].as_array().cloned());
    let Some(packages) = packages else {
        return Err(Error::new(
            "cargo metadata mismatch: expected a JSON document carrying a 'packages' array, actual unparseable\nrepair: run 'cargo metadata --locked --offline --format-version 1' in this checkout and inspect its output",
        ));
    };
    if !packages
        .iter()
        .any(|package| package["name"].as_str() == Some("serde_json"))
    {
        return Err(Error::new(
            "cargo-deny fixture dependency mismatch: expected in-graph crate 'serde_json', actual absent\nrepair: repoint the synthetic RUSTSEC-2099 fixture to a stable in-graph crate",
        ));
    }
    Ok(())
}

fn copy_fixture_tree(source: &Path, destination: &Path) {
    fs::create_dir_all(destination).unwrap();
    for entry in fs::read_dir(source).unwrap() {
        let entry = entry.unwrap();
        let target = destination.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_fixture_tree(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

fn materialize_cargo_deny_fixture(kind: Option<&str>) -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    let derived = advisory_db_directory(ADVISORY_URL).unwrap();
    let database = root.path().join(derived);
    fs::create_dir_all(&database).unwrap();
    if let Some(kind) = kind {
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("fixtures/advisory-db")
            .join(kind);
        copy_fixture_tree(&fixture, &database);
    }
    for args in [
        &["init", "-q"][..],
        &["config", "user.email", "advisory-fixture@invalid.example"][..],
        &["config", "user.name", "Advisory Fixture"][..],
        &["add", "--all"][..],
    ] {
        assert!(
            Command::new("git")
                .args(args)
                .current_dir(&database)
                .status()
                .unwrap()
                .success()
        );
    }
    assert!(
        Command::new("git")
            .args([
                "commit",
                "-q",
                "--allow-empty",
                "-m",
                "synthetic advisories"
            ])
            .env("GIT_AUTHOR_DATE", "2020-01-02T03:04:05Z")
            .env("GIT_COMMITTER_DATE", "2020-01-02T03:04:05Z")
            .current_dir(&database)
            .status()
            .unwrap()
            .success()
    );
    root
}

fn real_cargo_deny_advisories(root: &Path, cargo: &Path, db_root: &Path) -> Output {
    let config_path = db_root.join("advisory-deny.toml");
    let policy = fs::read_to_string(root.join("deny.toml")).unwrap();
    fs::write(
        &config_path,
        advisory_config(&policy, db_root, ADVISORY_URL).unwrap(),
    )
    .unwrap();
    Command::new(cargo)
        .args([
            "deny",
            "--locked",
            "--offline",
            "--config",
            config_path.to_str().unwrap(),
            "check",
            "advisories",
        ])
        .current_dir(root)
        .output()
        .unwrap()
}

pub(super) fn cargo_deny_assertions() -> String {
    format!(
        r#"#!/bin/sh
printf '%s\n' "$*" >> "$PWD/cargo-deny-argv"
case " $* " in
  *" deny --locked --offline --config "*" check licenses bans sources "*) ;;
  *" deny --locked --offline --config "*" check advisories "*)
    config="$5"
    grep -F 'db-urls = ["{ADVISORY_URL}"]' "$config" >/dev/null || exit 91
    grep -F 'maximum-db-staleness' "$config" >/dev/null && exit 92
    grep -F 'github.com/RustSec' "$config" >/dev/null && exit 93
    ;;
  *) exit 94 ;;
esac
exit 0
"#
    )
}

#[test]
fn advisory_cohort_is_clean_local_ordered_and_offline() {
    let repo = fixture();
    let lock = CandidateLock::acquire(&repo.root).unwrap();
    let staging = StagingLayout::create(&repo.root, &lock).unwrap();
    let context = export_immutable_context(&repo.root, &staging.context).unwrap();
    let db = git_repo();
    let descriptor = descriptor(&staging.root, db.path(), None, &current_time());
    let (_bin, processes) = process_bin(&cargo_deny_assertions(), None);
    let before = fs::read(repo.root.path().join("deny.toml")).unwrap();
    let cohort = run_advisory_cohort(&context, &staging, &descriptor, &processes).unwrap();
    assert_eq!(cohort.deterministic_gate, "pass");
    assert_eq!(cohort.licenses_bans_sources, "pass");
    assert_eq!(cohort.advisories, "pass");
    assert_eq!(
        fs::read(repo.root.path().join("deny.toml")).unwrap(),
        before
    );
    let calls = fs::read_to_string(context.path.join("cargo-deny-argv")).unwrap();
    let calls = calls.lines().collect::<Vec<_>>();
    assert_eq!(calls.len(), 2);
    assert!(calls[0].ends_with("check licenses bans sources"));
    assert!(calls[1].ends_with("check advisories"));
    let config = fs::read_to_string(staging.root.join("advisory-deny.toml")).unwrap();
    assert!(config.contains("db-path = \""));
    assert!(config.contains(&format!("db-urls = [\"{ADVISORY_URL}\"]")));
    assert!(!config.contains("maximum-db-staleness"));
    assert!(!config.contains("github.com/RustSec"));
    assert!(
        staging
            .advisory_db
            .join("advisory-db-f8e6125c8c7da402")
            .is_dir()
    );
    assert!(
        !serde_json::to_string(&cohort.source_id)
            .unwrap()
            .contains(db.path().to_str().unwrap())
    );
}

#[test]
fn advisory_config_is_accepted_and_fixtures_are_checked_by_real_cargo_deny() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let cargo = Path::new("cargo");

    let missing = cargo_deny_fixture_prerequisite(Path::new(
        "/definitely-absent-solstone-cargo-for-advisory-fixture",
    ))
    .unwrap_err();
    assert_eq!(
        missing.to_string(),
        "cargo-deny fixture prerequisite mismatch: expected cargo-deny 0.20.2, actual unavailable\nrepair: install cargo-deny 0.20.2"
    );
    let wrong = tempfile::tempdir().unwrap();
    let wrong_cargo = wrong.path().join("cargo");
    executable(
        &wrong_cargo,
        "#!/bin/sh\nprintf '%s\\n' 'cargo-deny 0.20.1'\n",
    );
    let wrong = cargo_deny_fixture_prerequisite(&wrong_cargo).unwrap_err();
    assert_eq!(
        wrong.to_string(),
        "cargo-deny fixture prerequisite mismatch: expected cargo-deny 0.20.2, actual cargo-deny 0.20.1\nrepair: install cargo-deny 0.20.2"
    );

    cargo_deny_fixture_prerequisite(cargo).unwrap();
    require_fixture_dependency(&root, cargo).unwrap();

    let present = materialize_cargo_deny_fixture(Some("present"));
    let output = real_cargo_deny_advisories(&root, cargo, present.path());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        !output.status.success(),
        "synthetic vulnerability was not denied"
    );
    assert!(!stderr.contains("failed to deserialize config"), "{stderr}");
    assert!(stderr.contains("error[vulnerability]"), "{stderr}");
    assert!(stderr.contains("RUSTSEC-2099-0001"), "{stderr}");

    let empty = materialize_cargo_deny_fixture(None);
    let output = real_cargo_deny_advisories(&root, cargo, empty.path());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        !output.status.success(),
        "empty advisory database was accepted"
    );
    assert!(
        stderr.contains("failed to load advisory database"),
        "{stderr}"
    );

    let malformed = materialize_cargo_deny_fixture(Some("malformed"));
    let output = real_cargo_deny_advisories(&root, cargo, malformed.path());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(!output.status.success(), "malformed advisory was accepted");
    assert!(stderr.contains("failed to parse advisory"), "{stderr}");
}

#[test]
fn advisory_descriptor_rejects_absent_stale_dirty_and_fabricated_pass() {
    let repo = fixture();
    let lock = CandidateLock::acquire(&repo.root).unwrap();
    let (_bin, processes) = process_bin(&cargo_deny_assertions(), None);
    for case in ["absent", "stale", "dirty", "fabricated"] {
        let staging = StagingLayout::create(&repo.root, &lock).unwrap();
        let context = export_immutable_context(&repo.root, &staging.context).unwrap();
        let db = git_repo();
        let missing = staging.root.join("missing-db");
        let db_path = if case == "absent" {
            missing.as_path()
        } else {
            db.path()
        };
        if case == "dirty" {
            fs::write(db.path().join("DIRTY"), b"dirty").unwrap();
        }
        let acquired = if case == "stale" {
            "2020-01-01T00:00:00Z".to_owned()
        } else {
            current_time()
        };
        let extra =
            (case == "fabricated").then(|| ("deterministic_gate", Value::String("pass".into())));
        let path = descriptor(&staging.root, db_path, extra, &acquired);
        assert!(
            run_advisory_cohort(&context, &staging, &path, &processes).is_err(),
            "accepted {case}"
        );
    }
}

#[test]
fn resume_accepts_aged_identity_matching_advisory_material() {
    let db = git_repo();
    let input = tempfile::tempdir().unwrap();
    let descriptor = descriptor(input.path(), db.path(), None, "2020-01-01T00:00:00Z");
    let processes = ProcessEnvironment::default();
    assert!(validate_advisory_descriptor_identity(&descriptor, &processes).is_err());
    let identity = validate_resume_advisory_identity(&descriptor, &processes).unwrap();
    assert_eq!(identity.source_id, "rustsec snapshot 1");
}

#[test]
fn advisory_paths_and_ambient_git_overrides_fail_closed() {
    let repo = fixture();
    let lock = CandidateLock::acquire(&repo.root).unwrap();
    for db_path in [
        PathBuf::from("relative/db"),
        PathBuf::from("--git-dir=escape"),
    ] {
        let staging = StagingLayout::create(&repo.root, &lock).unwrap();
        let context = export_immutable_context(&repo.root, &staging.context).unwrap();
        let path = descriptor(&staging.root, &db_path, None, &current_time());
        let (bin, processes) = process_bin("#!/bin/sh\nexit 99\n", None);
        let tripwire = staging.root.join("git-tripwire");
        executable(
            &bin.path().join("git"),
            &format!(
                "#!/bin/sh\nprintf called > '{}'\nexit 99\n",
                tripwire.display()
            ),
        );
        assert!(run_advisory_cohort(&context, &staging, &path, &processes).is_err());
        assert!(!tripwire.exists());
    }

    let staging = StagingLayout::create(&repo.root, &lock).unwrap();
    let context = export_immutable_context(&repo.root, &staging.context).unwrap();
    let db = git_repo();
    let path = descriptor(&staging.root, db.path(), None, &current_time());
    let (_bin, processes) = process_bin(&cargo_deny_assertions(), None);
    let processes = processes.with_git_canaries(
        OsStr::new("/forbidden/git-dir"),
        OsStr::new("/forbidden/git-work-tree"),
    );
    run_advisory_cohort(&context, &staging, &path, &processes).unwrap();
}

#[test]
fn advisory_uses_exported_policy_and_lock_and_rechecks_snapshot() {
    let repo = fixture();
    let lock = CandidateLock::acquire(&repo.root).unwrap();
    let staging = StagingLayout::create(&repo.root, &lock).unwrap();
    let context = export_immutable_context(&repo.root, &staging.context).unwrap();
    let expected_lock = digest(&fs::read(context.path.join("Cargo.lock")).unwrap());
    fs::write(repo.root.path().join("Cargo.lock"), b"LIVE LOCK MUTATION").unwrap();
    fs::write(repo.root.path().join("deny.toml"), b"LIVE POLICY MUTATION").unwrap();
    let db = git_repo();
    let path = descriptor(&staging.root, db.path(), None, &current_time());
    let cargo = format!(
        "#!/bin/sh\n[ \"$(sha256sum Cargo.lock | cut -d' ' -f1)\" = '{expected_lock}' ] || exit 91\ncase \" $* \" in *' check licenses bans sources '*) [ \"$5\" = '{}/deny.toml' ] || exit 92;; *' check advisories '*) grep -F '{ADVISORY_URL}' \"$5\" >/dev/null || exit 93;; *) exit 94;; esac\n",
        context.path.display()
    );
    let (_bin, processes) = process_bin(&cargo, None);
    let cohort = run_advisory_cohort(&context, &staging, &path, &processes).unwrap();
    recheck_advisory_cohort(&cohort, &processes, Timestamp::now()).unwrap();
    fs::write(db.path().join("DRIFT"), b"changed").unwrap();
    assert!(recheck_advisory_cohort(&cohort, &processes, Timestamp::now()).is_err());
}

#[test]
fn advisory_policy_failures_and_wrong_materialization_fail_closed() {
    let repo = fixture();
    let lock = CandidateLock::acquire(&repo.root).unwrap();
    for failure in ["licenses", "bans", "sources"] {
        let staging = StagingLayout::create(&repo.root, &lock).unwrap();
        let context = export_immutable_context(&repo.root, &staging.context).unwrap();
        let db = git_repo();
        let path = descriptor(&staging.root, db.path(), None, &current_time());
        let script =
            format!("#!/bin/sh\ncase \" $* \" in *' {failure} '*) exit 97;; esac\nexit 0\n");
        let (_bin, processes) = process_bin(&script, None);
        assert!(run_advisory_cohort(&context, &staging, &path, &processes).is_err());
    }

    let staging = StagingLayout::create(&repo.root, &lock).unwrap();
    let context = export_immutable_context(&repo.root, &staging.context).unwrap();
    fs::create_dir(staging.advisory_db.join("advisory-db-wrong")).unwrap();
    let db = git_repo();
    let path = descriptor(&staging.root, db.path(), None, &current_time());
    let rejecting = format!(
        "#!/bin/sh\nconfig=\"$5\"\ngrep -F '{ADVISORY_URL}' \"$config\" >/dev/null || exit 98\nexit 99\n"
    );
    let (_bin, processes) = process_bin(&rejecting, None);
    assert!(run_advisory_cohort(&context, &staging, &path, &processes).is_err());

    let staging = StagingLayout::create(&repo.root, &lock).unwrap();
    let context = export_immutable_context(&repo.root, &staging.context).unwrap();
    let db = git_repo();
    let path = descriptor(&staging.root, db.path(), None, &current_time());
    let (bin, processes) = process_bin(&cargo_deny_assertions(), None);
    executable(
        &bin.path().join("git"),
        "#!/bin/sh\n/usr/bin/git \"$@\" || exit $?\nif [ \"$1\" = clone ]; then dest=; for arg in \"$@\"; do dest=$arg; done; printf swapped > \"$dest/SWAPPED\"; fi\n",
    );
    assert!(run_advisory_cohort(&context, &staging, &path, &processes).is_err());
}

fn image_json(id: char) -> String {
    format!(
        "[{{\"Id\":\"{}\",\"Os\":\"linux\",\"Architecture\":\"amd64\"}}]",
        id.to_string().repeat(64)
    )
}

pub(super) fn lane_tools(lane: Lane, image_digest: &str) -> LaneNativeTools {
    let image = image_digest.strip_prefix("sha256:").unwrap().to_owned();
    match lane {
        Lane::Deb => LaneNativeTools::Ubuntu(UbuntuLaneTools {
            cargo_deb: "3.7.0".into(),
            dpkg_deb: "dpkg-deb 1.21.1".into(),
            signing_mode: "unsigned".into(),
            ubuntu_cargo: "cargo 1.97.1".into(),
            ubuntu_compiler: "gcc 11.4.0".into(),
            ubuntu_glibc: "glibc 2.35".into(),
            ubuntu_gzip: "gzip 1.10".into(),
            ubuntu_image_digest: image,
            ubuntu_linker: "GNU ld 2.38".into(),
            ubuntu_os: "Ubuntu 22.04".into(),
            ubuntu_rustc: "rustc 1.97.1".into(),
            ubuntu_tar: "GNU tar 1.34".into(),
        }),
        Lane::Rpm => LaneNativeTools::Fedora(FedoraLaneTools {
            cargo_generate_rpm: "0.21.0".into(),
            fedora_image_digest: image,
            fedora_os: "Fedora 42".into(),
            rpm: "RPM 4.20.0".into(),
            signing_mode: "unsigned".into(),
        }),
    }
}

#[test]
fn image_inspection_and_recheck_are_immutable_and_local() {
    let script = format!(
        "#!/bin/sh\ncase \"$*\" in '--version') printf '%s' 'podman version 5.8.3' ;; 'image inspect sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa') printf '%s' '{}' ;; 'image inspect sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb') printf '%s' '{}' ;; *) exit 97;; esac\n",
        image_json('a'),
        image_json('b')
    );
    let (_bin, processes) = process_bin("#!/bin/sh\nexit 97\n", Some(&script));
    let ubuntu = inspect_image(
        &processes,
        ContainerEngine::Podman,
        "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        ReleaseArch::X86_64,
    )
    .unwrap();
    let fedora = inspect_image(
        &processes,
        ContainerEngine::Podman,
        "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
        ReleaseArch::X86_64,
    )
    .unwrap();
    // An amd64 image is never accepted for an aarch64 candidate.
    let error = inspect_image(
        &processes,
        ContainerEngine::Podman,
        "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        ReleaseArch::Aarch64,
    )
    .unwrap_err();
    assert_eq!(
        error.to_string(),
        "image platform mismatch: expected linux/arm64, actual linux/amd64"
    );
    assert_eq!(ubuntu.digest, format!("sha256:{}", "a".repeat(64)));
    assert_eq!(
        observe_container_engine(&processes, ContainerEngine::Podman).unwrap(),
        "podman version 5.8.3"
    );
    recheck_images(
        &processes,
        ContainerEngine::Podman,
        ReleaseArch::X86_64,
        [&ubuntu, &fedora],
    )
    .unwrap();

    let changed = format!("#!/bin/sh\nprintf '%s' '{}'\n", image_json('c'));
    let (_bin, changed_processes) = process_bin("#!/bin/sh\nexit 97\n", Some(&changed));
    assert!(
        recheck_images(
            &changed_processes,
            ContainerEngine::Podman,
            ReleaseArch::X86_64,
            [&ubuntu, &fedora]
        )
        .is_err()
    );
    let (_bin, missing) = process_bin("#!/bin/sh\nexit 97\n", Some("#!/bin/sh\nexit 44\n"));
    assert!(
        inspect_image(
            &missing,
            ContainerEngine::Podman,
            "sha256:cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc",
            ReleaseArch::X86_64,
        )
        .is_err()
    );
}

pub(super) fn lane_fixture(
    root: &Path,
    lane: Lane,
    context: &ImmutableContext,
    invocation: &str,
    image: &str,
    tar_bytes: &[u8],
) -> LaneEvidence {
    let version = "1.0.0";
    let tar_name = format!("solstone-linux-{version}-linux-x86_64.tar.gz");
    fs::write(root.join(&tar_name), tar_bytes).unwrap();
    let package_name = match lane {
        Lane::Deb => format!("solstone-linux_{version}-1_amd64.deb"),
        Lane::Rpm => format!("solstone-linux-{version}-1.x86_64.rpm"),
    };
    fs::write(root.join(&package_name), b"package").unwrap();
    let evidence = LaneEvidence {
        invocation_id: invocation.into(),
        lane,
        source_commit: context.commit.clone(),
        source_archive_sha256: context.archive_sha256.clone(),
        cargo_lock_sha256: context.cargo_lock_sha256.clone(),
        version: version.into(),
        target: ReleaseArch::X86_64.triple().into(),
        profile: "release".into(),
        features: vec![],
        rustc_verbose: "rustc 1.97.1 (abcdef012 2026-06-30)\nbinary: rustc\ncommit-hash: abcdef0123456789abcdef0123456789abcdef01\ncommit-date: 2026-06-30\nhost: x86_64-unknown-linux-gnu\nrelease: 1.97.1\nLLVM version: 18.1.0".into(),
        cargo: "cargo 1.97.1 (abcdef012 2026-06-30)".into(),
        baseline_executable_sha256: "d".repeat(64),
        image_digest: image.into(),
        packaging_tool: match lane {
            Lane::Deb => "cargo-deb 3.7.0",
            Lane::Rpm => "cargo-generate-rpm 0.21.0",
        }
        .into(),
        native_tools: lane_tools(lane, image),
        artifacts: vec![
            artifact(&root.join(&tar_name)).unwrap(),
            artifact(&root.join(&package_name)).unwrap(),
        ],
    };
    fs::write(
        root.join(LANE_EVIDENCE_NAME),
        serde_json::to_vec(&evidence).unwrap(),
    )
    .unwrap();
    evidence
}

fn finalized_lane_fixture(
    output: &Path,
    lane: Lane,
    context: &ImmutableContext,
    image: &str,
) -> LaneEvidence {
    let products = crate::tests::release_fixture();
    let tar = "solstone-linux-1.0.0-linux-x86_64.tar.gz";
    let package = match lane {
        Lane::Deb => "solstone-linux_1.0.0-1_amd64.deb",
        Lane::Rpm => "solstone-linux-1.0.0-1.x86_64.rpm",
    };
    fs::copy(products.path().join(tar), output.join(tar)).unwrap();
    fs::copy(products.path().join(package), output.join(package)).unwrap();
    let mut evidence = lane_fixture(
        output,
        lane,
        context,
        "0123456789abcdef0123456789abcdef",
        image,
        &fs::read(products.path().join(tar)).unwrap(),
    );
    fs::copy(products.path().join(package), output.join(package)).unwrap();
    evidence.artifacts = [tar, package]
        .iter()
        .map(|name| artifact(&output.join(name)).unwrap())
        .collect();
    fs::write(
        output.join(LANE_EVIDENCE_NAME),
        serde_json::to_vec(&evidence).unwrap(),
    )
    .unwrap();
    evidence
}

#[test]
fn finalize_candidate_rolls_back_post_promotion_image_recheck_failure() {
    let repo = fixture();
    let lock = CandidateLock::acquire(&repo.root).unwrap();
    let staging = StagingLayout::create(&repo.root, &lock).unwrap();
    stage_proof_runner(&staging);
    let context = export_immutable_context(&repo.root, &staging.context).unwrap();
    let policy = ReleaseImages::from_root(&context.path, ReleaseArch::X86_64).unwrap();
    let ubuntu = proof_image_identity(&policy.build_ubuntu);
    let fedora = proof_image_identity(&policy.build_fedora);
    let images = ResolvedImages {
        arch: ReleaseArch::X86_64,
        build_ubuntu: ubuntu.clone(),
        build_fedora: fedora.clone(),
        proof_debian: proof_image_identity(&policy.proof_debian),
        proof_rpm: proof_image_identity(&policy.proof_rpm),
        proof_tar: proof_image_identity(&policy.proof_tar),
    };
    let deb = finalized_lane_fixture(&staging.deb_lane, Lane::Deb, &context, &ubuntu.digest);
    let rpm = finalized_lane_fixture(&staging.rpm_lane, Lane::Rpm, &context, &fedora.digest);
    let db = git_repo();
    let descriptor = descriptor(&staging.root, db.path(), None, &current_time());
    let counter = tempfile::tempdir().unwrap();
    let count = counter.path().join("inspect-count");
    let podman = format!(
        "#!/bin/sh\ncount=0\n[ -f '{0}' ] && count=$(cat '{0}')\ncount=$((count+1)); printf '%s' \"$count\" > '{0}'\nid=${{3##*sha256:}}\n[ \"$count\" -ge 3 ] && id={1}\nprintf '[{{\"Id\":\"sha256:%s\",\"Os\":\"linux\",\"Architecture\":\"amd64\"}}]' \"$id\"\n",
        count.display(),
        "c".repeat(64)
    );
    let (_bin, processes) = process_bin(&cargo_deny_assertions(), Some(&podman));
    let cohort = run_advisory_cohort(&context, &staging, &descriptor, &processes).unwrap();
    let sibling = staging.root.parent().unwrap().join("foreign");
    fs::create_dir(&sibling).unwrap();
    fs::write(sibling.join("canary"), b"foreign").unwrap();
    let canary = tempfile::NamedTempFile::new().unwrap();
    fs::write(canary.path(), b"outside allowlist").unwrap();
    let error = match finalize_candidate(FinalizeInput {
        arch: ReleaseArch::X86_64,
        root: &repo.root,
        staging: &staging,
        context: &context,
        version: "1.0.0",
        deb: &deb,
        rpm: &rpm,
        baseline_executable: staged_baseline(&staging),
        cohort: &cohort,
        images: &images,
        engine: ContainerEngine::Podman,
        engine_identity: "podman version 5.8.3".into(),
        processes: &processes,
    }) {
        Ok(_) => panic!("post-promotion image drift was accepted"),
        Err(error) => error,
    };
    let error = finish_candidate_staging_owned::<()>(&repo.root, &staging, Err(error)).unwrap_err();
    assert!(error.to_string().contains("image"));
    assert!(!error.to_string().contains("candidate-proven"));
    assert!(!staging.root.exists());
    assert!(!repo.root.path().join("dist/rust").exists());
    assert!(!repo.root.path().join("dist/rust-evidence/1.0.0").exists());
    assert_eq!(fs::read(canary.path()).unwrap(), b"outside allowlist");
    assert_eq!(fs::read(sibling.join("canary")).unwrap(), b"foreign");
}

#[test]
fn finalize_candidate_rolls_back_post_promotion_ledger_write_failure() {
    let repo = fixture();
    let lock = CandidateLock::acquire(&repo.root).unwrap();
    let staging = StagingLayout::create(&repo.root, &lock).unwrap();
    stage_proof_runner(&staging);
    let context = export_immutable_context(&repo.root, &staging.context).unwrap();
    let policy = ReleaseImages::from_context(&context, ReleaseArch::X86_64).unwrap();
    let images = ResolvedImages {
        arch: ReleaseArch::X86_64,
        build_ubuntu: proof_image_identity(&policy.build_ubuntu),
        build_fedora: proof_image_identity(&policy.build_fedora),
        proof_debian: proof_image_identity(&policy.proof_debian),
        proof_rpm: proof_image_identity(&policy.proof_rpm),
        proof_tar: proof_image_identity(&policy.proof_tar),
    };
    let deb = finalized_lane_fixture(
        &staging.deb_lane,
        Lane::Deb,
        &context,
        &images.build_ubuntu.digest,
    );
    let rpm = finalized_lane_fixture(
        &staging.rpm_lane,
        Lane::Rpm,
        &context,
        &images.build_fedora.digest,
    );
    let db = git_repo();
    let descriptor = descriptor(&staging.root, db.path(), None, &current_time());
    let image_script = "#!/bin/sh\nid=${3##*sha256:}\nprintf '[{\"Id\":\"sha256:%s\",\"Os\":\"linux\",\"Architecture\":\"amd64\"}]' \"$id\"\n";
    let (_bin, processes) = process_bin(&cargo_deny_assertions(), Some(image_script));
    let cohort = run_advisory_cohort(&context, &staging, &descriptor, &processes).unwrap();
    let evidence = repo.root.path().join("dist/rust-evidence/1.0.0");
    fs::create_dir_all(&evidence).unwrap();
    fs::set_permissions(&evidence, fs::Permissions::from_mode(0o555)).unwrap();
    let sibling = staging.root.parent().unwrap().join("foreign");
    fs::create_dir(&sibling).unwrap();
    fs::write(sibling.join("canary"), b"foreign").unwrap();
    let result = finalize_candidate(FinalizeInput {
        arch: ReleaseArch::X86_64,
        root: &repo.root,
        staging: &staging,
        context: &context,
        version: "1.0.0",
        deb: &deb,
        rpm: &rpm,
        baseline_executable: staged_baseline(&staging),
        cohort: &cohort,
        images: &images,
        engine: ContainerEngine::Podman,
        engine_identity: "podman version 5.8.3".into(),
        processes: &processes,
    });
    let error = match result {
        Ok(_) => panic!("read-only ledger directory was accepted"),
        Err(error) => error,
    };
    let error = finish_candidate_staging_owned::<()>(&repo.root, &staging, Err(error)).unwrap_err();
    assert!(!error.to_string().contains("candidate-proven"));
    assert!(!repo.root.path().join("dist/rust").exists());
    assert!(!repo.root.path().join("dist/rust-evidence/1.0.0").exists());
    assert!(!staging.root.exists());
    assert_eq!(fs::read(sibling.join("canary")).unwrap(), b"foreign");
}

#[test]
fn finalize_candidate_rolls_back_promoted_classification_failure() {
    let repo = fixture();
    let lock = CandidateLock::acquire(&repo.root).unwrap();
    let staging = StagingLayout::create(&repo.root, &lock).unwrap();
    stage_proof_runner(&staging);
    let context = export_immutable_context(&repo.root, &staging.context).unwrap();
    let policy = ReleaseImages::from_context(&context, ReleaseArch::X86_64).unwrap();
    let images = ResolvedImages {
        arch: ReleaseArch::X86_64,
        build_ubuntu: proof_image_identity(&policy.build_ubuntu),
        build_fedora: proof_image_identity(&policy.build_fedora),
        proof_debian: proof_image_identity(&policy.proof_debian),
        proof_rpm: proof_image_identity(&policy.proof_rpm),
        proof_tar: proof_image_identity(&policy.proof_tar),
    };
    let deb = finalized_lane_fixture(
        &staging.deb_lane,
        Lane::Deb,
        &context,
        &images.build_ubuntu.digest,
    );
    let rpm = finalized_lane_fixture(
        &staging.rpm_lane,
        Lane::Rpm,
        &context,
        &images.build_fedora.digest,
    );
    let db = git_repo();
    let descriptor = descriptor(&staging.root, db.path(), None, &current_time());
    let counter = tempfile::tempdir().unwrap();
    let count = counter.path().join("count");
    let podman = format!(
        "#!/bin/sh\ncount=0\n[ -f '{count}' ] && count=$(cat '{count}')\ncount=$((count+1)); printf '%s' \"$count\" > '{count}'\n[ \"$count\" = 1 ] && printf corrupt >> '{checksum}'\nid=${{3##*sha256:}}\nprintf '[{{\"Id\":\"sha256:%s\",\"Os\":\"linux\",\"Architecture\":\"amd64\"}}]' \"$id\"\n",
        count = count.display(),
        checksum = staging.payload.join(CHECKSUM_NAME).display(),
    );
    let (_bin, processes) = process_bin(&cargo_deny_assertions(), Some(&podman));
    let cohort = run_advisory_cohort(&context, &staging, &descriptor, &processes).unwrap();
    let sibling = staging
        .root
        .parent()
        .unwrap()
        .join("classification-foreign");
    fs::create_dir(&sibling).unwrap();
    fs::write(sibling.join("canary"), b"foreign").unwrap();
    let result = finalize_candidate(FinalizeInput {
        arch: ReleaseArch::X86_64,
        root: &repo.root,
        staging: &staging,
        context: &context,
        version: "1.0.0",
        deb: &deb,
        rpm: &rpm,
        baseline_executable: staged_baseline(&staging),
        cohort: &cohort,
        images: &images,
        engine: ContainerEngine::Podman,
        engine_identity: "podman version 5.8.3".into(),
        processes: &processes,
    });
    let error = match result {
        Ok(_) => panic!("promoted checksum corruption was accepted"),
        Err(error) => error,
    };
    let error = finish_candidate_staging_owned::<()>(&repo.root, &staging, Err(error)).unwrap_err();
    assert!(!error.to_string().contains("candidate-proven"));
    assert!(!repo.root.path().join("dist/rust").exists());
    assert!(!repo.root.path().join("dist/rust-evidence/1.0.0").exists());
    assert!(!staging.root.exists());
    assert_eq!(fs::read(sibling.join("canary")).unwrap(), b"foreign");
}

#[test]
fn production_finalizer_is_deterministic_for_fixed_lane_bytes_and_evidence() {
    let first = fixture();
    let second = fixture();
    assert_eq!(first.commit, second.commit);
    let first_lock = CandidateLock::acquire(&first.root).unwrap();
    let second_lock = CandidateLock::acquire(&second.root).unwrap();
    let first_staging = StagingLayout::create(&first.root, &first_lock).unwrap();
    let second_staging = StagingLayout::create(&second.root, &second_lock).unwrap();
    stage_proof_runner(&first_staging);
    stage_proof_runner(&second_staging);
    let first_context = export_immutable_context(&first.root, &first_staging.context).unwrap();
    let second_context = export_immutable_context(&second.root, &second_staging.context).unwrap();
    assert_eq!(first_context.commit, second_context.commit);
    assert_eq!(first_context.archive_sha256, second_context.archive_sha256);
    let policy = ReleaseImages::from_context(&first_context, ReleaseArch::X86_64).unwrap();
    let images = ResolvedImages {
        arch: ReleaseArch::X86_64,
        build_ubuntu: proof_image_identity(&policy.build_ubuntu),
        build_fedora: proof_image_identity(&policy.build_fedora),
        proof_debian: proof_image_identity(&policy.proof_debian),
        proof_rpm: proof_image_identity(&policy.proof_rpm),
        proof_tar: proof_image_identity(&policy.proof_tar),
    };
    let templates = tempfile::tempdir().unwrap();
    let deb_template = templates.path().join("deb");
    let rpm_template = templates.path().join("rpm");
    fs::create_dir(&deb_template).unwrap();
    fs::create_dir(&rpm_template).unwrap();
    let mut deb_evidence = finalized_lane_fixture(
        &deb_template,
        Lane::Deb,
        &first_context,
        &images.build_ubuntu.digest,
    );
    let mut rpm_evidence = finalized_lane_fixture(
        &rpm_template,
        Lane::Rpm,
        &first_context,
        &images.build_fedora.digest,
    );
    let products = crate::tests::release_fixture();
    let tar = "solstone-linux-1.0.0-linux-x86_64.tar.gz";
    for (output, evidence, package) in [
        (
            &deb_template,
            &mut deb_evidence,
            "solstone-linux_1.0.0-1_amd64.deb",
        ),
        (
            &rpm_template,
            &mut rpm_evidence,
            "solstone-linux-1.0.0-1.x86_64.rpm",
        ),
    ] {
        for name in [tar, package] {
            fs::copy(products.path().join(name), output.join(name)).unwrap();
        }
        evidence.artifacts = [tar, package]
            .iter()
            .map(|name| artifact(&output.join(name)).unwrap())
            .collect();
        fs::write(
            output.join(LANE_EVIDENCE_NAME),
            serde_json::to_vec(evidence).unwrap(),
        )
        .unwrap();
    }
    let image_script = format!(
        r#"#!/bin/sh
if [ "$1" = image ] && [ "$2" = inspect ]; then
  id=${{3##*sha256:}}
  printf '[{{"Id":"sha256:%s","Os":"linux","Architecture":"amd64"}}]' "$id"
  exit 0
fi
output=; target=; previous=
for argument in "$@"; do
  [ "$previous" = --output ] && output=${{argument#type=local,dest=}}
  [ "$previous" = --target ] && target=$argument
  previous=$argument
done
case "$target" in
  deb) source='{deb}'; native='solstone-linux_1.0.0-1_amd64.deb' ;;
  rpm) source='{rpm}'; native='solstone-linux-1.0.0-1.x86_64.rpm' ;;
  *) exit 91 ;;
esac
/bin/cp "$source/{tar}" "$source/$native" "$output/"
/bin/cp "$source/{evidence}" "$output/{handoff}"
"#,
        deb = deb_template.display(),
        rpm = rpm_template.display(),
        tar = tar,
        evidence = LANE_EVIDENCE_NAME,
        handoff = LANE_HANDOFF,
    );
    let (_bin, processes) = process_bin(&cargo_deny_assertions(), Some(&image_script));
    let db = git_repo();
    let descriptor = descriptor(&first_staging.root, db.path(), None, &current_time());
    let cohort =
        run_advisory_cohort(&first_context, &first_staging, &descriptor, &processes).unwrap();

    let finalize = |repo: &TestRepo, staging: &StagingLayout, context: &ImmutableContext| {
        let deb = build_lane(&lane_request(
            repo,
            context,
            Lane::Deb,
            &staging.deb_lane,
            &processes,
            &images.build_ubuntu,
            &images.build_fedora,
        ))
        .unwrap();
        let rpm = build_lane(&lane_request(
            repo,
            context,
            Lane::Rpm,
            &staging.rpm_lane,
            &processes,
            &images.build_ubuntu,
            &images.build_fedora,
        ))
        .unwrap();
        finalize_candidate(FinalizeInput {
            arch: ReleaseArch::X86_64,
            root: &repo.root,
            staging,
            context,
            version: "1.0.0",
            deb: &deb,
            rpm: &rpm,
            baseline_executable: staged_baseline(staging),
            cohort: &cohort,
            images: &images,
            engine: ContainerEngine::Podman,
            engine_identity: "podman version 5.8.3".into(),
            processes: &processes,
        })
        .unwrap()
    };
    let first_final = finalize(&first, &first_staging, &first_context);
    let second_final = finalize(&second, &second_staging, &second_context);
    let inventory = |root: &Path| {
        fs::read_dir(root)
            .unwrap()
            .map(|entry| {
                let entry = entry.unwrap();
                (entry.file_name(), fs::read(entry.path()).unwrap())
            })
            .collect::<BTreeMap<_, _>>()
    };
    assert_eq!(
        inventory(&first_final.payload_root),
        inventory(&second_final.payload_root)
    );
    assert_eq!(first_final.ledger_bytes, second_final.ledger_bytes);
    assert_eq!(
        fs::read(first_final.payload_root.join(CHECKSUM_NAME)).unwrap(),
        fs::read(second_final.payload_root.join(CHECKSUM_NAME)).unwrap()
    );
    assert_eq!(
        fs::read(
            first_final
                .payload_root
                .join(ReleaseArch::X86_64.manifest_name("1.0.0"))
        )
        .unwrap(),
        fs::read(
            second_final
                .payload_root
                .join(ReleaseArch::X86_64.manifest_name("1.0.0"))
        )
        .unwrap()
    );
}

fn lane_handoff(
    root: &Path,
    lane: Lane,
    context: &ImmutableContext,
    invocation_id: &str,
    image_digest: &str,
    tar_bytes: &[u8],
    rustc_verbose: &str,
) -> LaneEvidence {
    let version = "1.0.0";
    let names = [
        format!("solstone-linux-{version}-linux-x86_64.tar.gz"),
        match lane {
            Lane::Deb => format!("solstone-linux_{version}-1_amd64.deb"),
            Lane::Rpm => format!("solstone-linux-{version}-1.x86_64.rpm"),
        },
    ];
    for (name, bytes) in [
        (names[0].clone(), tar_bytes),
        (names[1].clone(), b"package".as_slice()),
    ] {
        fs::write(root.join(name), bytes).unwrap();
    }
    let evidence = LaneEvidence {
        invocation_id: invocation_id.into(),
        lane,
        source_commit: context.commit.clone(),
        source_archive_sha256: context.archive_sha256.clone(),
        cargo_lock_sha256: context.cargo_lock_sha256.clone(),
        version: version.into(),
        target: ReleaseArch::X86_64.triple().into(),
        profile: "release".into(),
        features: Vec::new(),
        rustc_verbose: rustc_verbose.trim_end().into(),
        cargo: "cargo 1.97.1 (abcdef012 2026-06-30)".into(),
        baseline_executable_sha256: "d".repeat(64),
        image_digest: image_digest.into(),
        packaging_tool: match lane {
            Lane::Deb => "cargo-deb 3.7.0\n",
            Lane::Rpm => "cargo-generate-rpm 0.21.0\n",
        }
        .trim()
        .into(),
        native_tools: lane_tools(lane, image_digest),
        artifacts: names
            .iter()
            .map(|name| artifact(&root.join(name)).unwrap())
            .collect(),
    };
    fs::write(
        root.join(LANE_HANDOFF),
        serde_json::to_vec(&evidence).unwrap(),
    )
    .unwrap();
    evidence
}

fn lane_request<'a>(
    repo: &'a TestRepo,
    context: &'a ImmutableContext,
    lane: Lane,
    output: &'a Path,
    processes: &'a ProcessEnvironment,
    ubuntu: &'a ImageIdentity,
    fedora: &'a ImageIdentity,
) -> LaneRequest<'a> {
    LaneRequest {
        spl2: false,
        arch: ReleaseArch::X86_64,
        repo: &repo.root,
        context,
        lane,
        engine: ContainerEngine::Podman,
        invocation_id: "0123456789abcdef0123456789abcdef",
        version: "1.0.0",
        ubuntu,
        fedora,
        output,
        processes,
    }
}

#[test]
fn containerfile_stages_declare_release_feature_before_using_it() {
    // An ARG does not carry across FROM on every builder (podman 4.9 on the
    // aarch64 producer drops it), so each stage that reads it must declare it.
    let containerfile = fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packaging/Containerfile"),
    )
    .unwrap();
    let mut stage = String::new();
    let mut checked = 0;
    for line in containerfile.lines().chain(["FROM end"]) {
        if line.starts_with("FROM ") {
            if stage.contains("$RELEASE_FEATURE") || stage.contains("${RELEASE_FEATURE") {
                assert!(
                    stage.contains("\nARG RELEASE_FEATURE="),
                    "stage reads RELEASE_FEATURE without declaring it: {stage}"
                );
                checked += 1;
            }
            stage.clear();
        }
        stage.push('\n');
        stage.push_str(line);
    }
    assert_eq!(checked, 3, "baseline, deb-build and rpm-build read it");
}

#[test]
fn lane_build_argv_is_offline_no_pull_and_uses_exported_context() {
    let repo = fixture();
    let lock = CandidateLock::acquire(&repo.root).unwrap();
    let staging = StagingLayout::create(&repo.root, &lock).unwrap();
    let context = export_immutable_context(&repo.root, &staging.context).unwrap();
    let ubuntu = ImageIdentity {
        configured_reference:
            "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into(),
        digest: format!("sha256:{}", "a".repeat(64)),
    };
    let fedora = ImageIdentity {
        configured_reference:
            "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".into(),
        digest: format!("sha256:{}", "b".repeat(64)),
    };
    lane_handoff(
        &staging.deb_lane,
        Lane::Deb,
        &context,
        "0123456789abcdef0123456789abcdef",
        &ubuntu.digest,
        b"same tar",
        "rustc 1.97.1 (abcdef012 2026-06-30)\nbinary: rustc\ncommit-hash: abcdef0123456789abcdef0123456789abcdef01\ncommit-date: 2026-06-30\nhost: x86_64-unknown-linux-gnu\nrelease: 1.97.1\nLLVM version: 18.1.0\n",
    );
    fs::write(
        repo.root.path().join("packaging/Containerfile"),
        b"LIVE CONTAINERFILE MUTATION",
    )
    .unwrap();
    let record = staging.root.join("podman-argv");
    let script = format!(
        r#"#!/bin/sh
printf '%s\0' "$@" > '{}'
pull=0
network=0
last=
file=
next_file=0
for arg in "$@"; do
  [ "$arg" = '--pull=never' ] && pull=1
  [ "$arg" = '--network=none' ] && network=1
  if [ "$next_file" -eq 1 ]; then file="$arg"; next_file=0; fi
  [ "$arg" = '--file' ] && next_file=1
  last="$arg"
done
[ "$pull" -eq 1 ] && [ "$network" -eq 1 ] || exit 90
[ "$last" = '{}' ] || exit 91
[ "$file" = '{}/packaging/Containerfile' ] || exit 92
grep -F 'LIVE CONTAINERFILE MUTATION' "$file" >/dev/null && exit 93
exit 0
"#,
        record.display(),
        context.path.display(),
        context.path.display()
    );
    let (_bin, processes) = process_bin("#!/bin/sh\nexit 97\n", Some(&script));
    let request = lane_request(
        &repo,
        &context,
        Lane::Deb,
        &staging.deb_lane,
        &processes,
        &ubuntu,
        &fedora,
    );
    let mut evidence = retry_on_text_file_busy(|| build_lane(&request)).unwrap();
    let argv = fs::read(record).unwrap();
    assert!(
        argv.split(|b| *b == 0)
            .any(|arg| arg == b"RELEASE_FEATURE=")
    );
    let enabled = LaneRequest {
        spl2: true,
        ..request
    };
    assert!(validate_lane_evidence(&evidence, &enabled).is_err());
    evidence.features.push("spl2".into());
    validate_lane_evidence(&evidence, &enabled).unwrap();
    assert!(validate_lane_evidence(&evidence, &request).is_err());
    evidence.features.push("full-tests".into());
    assert!(validate_lane_evidence(&evidence, &enabled).is_err());
    assert!(
        argv.windows(b"--pull=never".len())
            .any(|window| window == b"--pull=never")
    );
    assert!(
        argv.windows(b"--network=none".len())
            .any(|window| window == b"--network=none")
    );
    for binding in [
        "INVOCATION_ID=0123456789abcdef0123456789abcdef".to_owned(),
        format!("SOURCE_COMMIT={}", context.commit),
        format!("SOURCE_ARCHIVE_SHA256={}", context.archive_sha256),
        format!("CARGO_LOCK_SHA256={}", context.cargo_lock_sha256),
        format!("UBUNTU_TOOL_BASE={}", ubuntu.digest),
        "RELEASE_VERSION=1.0.0".to_owned(),
    ] {
        assert!(
            argv.windows(binding.len())
                .any(|window| window == binding.as_bytes()),
            "missing build binding {binding}"
        );
    }
    let containerfile = fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packaging/Containerfile"),
    )
    .unwrap();
    for consumed in [
        "cargo deb --locked --no-build -p solstone-linux",
        "--invocation-id \"$INVOCATION_ID\"",
        "--source-commit \"$SOURCE_COMMIT\"",
        "--source-archive-sha256 \"$SOURCE_ARCHIVE_SHA256\"",
        "--cargo-lock-sha256 \"$CARGO_LOCK_SHA256\"",
        "--image-digest \"$UBUNTU_TOOL_BASE\"",
    ] {
        assert!(containerfile.contains(consumed), "unconsumed {consumed}");
    }

    let mut live = context.clone();
    live.path = repo.root.path().to_owned();
    let tripwire = staging.root.join("tripwire");
    let script = format!(
        "#!/bin/sh\nprintf called > '{}'\nexit 0\n",
        tripwire.display()
    );
    let (_bin, processes) = process_bin("#!/bin/sh\nexit 97\n", Some(&script));
    let request = lane_request(
        &repo,
        &live,
        Lane::Deb,
        &staging.deb_lane,
        &processes,
        &ubuntu,
        &fedora,
    );
    assert!(build_lane(&request).is_err());
    assert!(!tripwire.exists());
}

#[test]
fn lane_build_rejects_extra_output_and_unsafe_rustc_evidence() {
    for case in ["extra", "secret", "control"] {
        let repo = fixture();
        let lock = CandidateLock::acquire(&repo.root).unwrap();
        let staging = StagingLayout::create(&repo.root, &lock).unwrap();
        let context = export_immutable_context(&repo.root, &staging.context).unwrap();
        let ubuntu = ImageIdentity {
            configured_reference:
                "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into(),
            digest: format!("sha256:{}", "a".repeat(64)),
        };
        let fedora = ImageIdentity {
            configured_reference:
                "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".into(),
            digest: format!("sha256:{}", "b".repeat(64)),
        };
        let rustc = match case {
            "secret" => {
                "rustc 1.97.1 (secret 2026-06-30)\nhost: x86_64-unknown-linux-gnu\nrelease: 1.97.1\n"
            }
            "control" => {
                "rustc 1.97.1 (abcdef012 2026-06-30)\nhost: x86_64-unknown-linux-gnu\nrelease: 1.97.1\0"
            }
            _ => {
                "rustc 1.97.1 (abcdef012 2026-06-30)\nhost: x86_64-unknown-linux-gnu\nrelease: 1.97.1\n"
            }
        };
        lane_handoff(
            &staging.deb_lane,
            Lane::Deb,
            &context,
            "0123456789abcdef0123456789abcdef",
            &ubuntu.digest,
            b"tar",
            rustc,
        );
        if case == "extra" {
            fs::write(staging.deb_lane.join("unexpected-output"), b"canary").unwrap();
        }
        let (_bin, processes) = process_bin("#!/bin/sh\nexit 97\n", Some("#!/bin/sh\nexit 0\n"));
        let request = lane_request(
            &repo,
            &context,
            Lane::Deb,
            &staging.deb_lane,
            &processes,
            &ubuntu,
            &fedora,
        );
        assert!(build_lane(&request).is_err(), "accepted {case}");
    }
}

#[test]
fn lane_build_rejects_malformed_image_digests_before_subprocess() {
    for digest in [
        "sha256:abcd".to_owned(),
        format!("sha256:{}", "A".repeat(64)),
        "not-a-digest".to_owned(),
    ] {
        let repo = fixture();
        let lock = CandidateLock::acquire(&repo.root).unwrap();
        let staging = StagingLayout::create(&repo.root, &lock).unwrap();
        let context = export_immutable_context(&repo.root, &staging.context).unwrap();
        let ubuntu = ImageIdentity {
            configured_reference:
                "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into(),
            digest,
        };
        let fedora = ImageIdentity {
            configured_reference:
                "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".into(),
            digest: format!("sha256:{}", "b".repeat(64)),
        };
        let tripwire = staging.root.join("container-tripwire");
        let script = format!(
            "#!/bin/sh\nprintf called > '{}'\nexit 0\n",
            tripwire.display()
        );
        let (_bin, processes) = process_bin("#!/bin/sh\nexit 97\n", Some(&script));
        let request = lane_request(
            &repo,
            &context,
            Lane::Deb,
            &staging.deb_lane,
            &processes,
            &ubuntu,
            &fedora,
        );
        assert!(build_lane(&request).is_err());
        assert!(!tripwire.exists());
        assert!(fs::read_dir(&staging.deb_lane).unwrap().next().is_none());
    }
}

#[test]
fn production_handoff_rejects_missing_duplicate_unknown_and_byte_drift() {
    let fields = [
        "invocation_id",
        "lane",
        "source_commit",
        "source_archive_sha256",
        "cargo_lock_sha256",
        "version",
        "target",
        "profile",
        "features",
        "rustc_verbose",
        "cargo",
        "baseline_executable_sha256",
        "image_digest",
        "packaging_tool",
        "artifacts",
    ];
    for mutation in fields
        .iter()
        .map(|field| format!("missing:{field}"))
        .chain([
            "duplicate:key".into(),
            "duplicate:artifact".into(),
            "unknown:key".into(),
            "artifact:bytes".into(),
        ])
    {
        let repo = fixture();
        let lock = CandidateLock::acquire(&repo.root).unwrap();
        let staging = StagingLayout::create(&repo.root, &lock).unwrap();
        let context = export_immutable_context(&repo.root, &staging.context).unwrap();
        let ubuntu = ImageIdentity {
            configured_reference:
                "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into(),
            digest: format!("sha256:{}", "a".repeat(64)),
        };
        let fedora = ImageIdentity {
            configured_reference:
                "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".into(),
            digest: format!("sha256:{}", "b".repeat(64)),
        };
        let evidence = lane_handoff(
            &staging.deb_lane,
            Lane::Deb,
            &context,
            "0123456789abcdef0123456789abcdef",
            &ubuntu.digest,
            b"tar",
            "rustc 1.97.1 (abcdef012 2026-06-30)\nhost: x86_64-unknown-linux-gnu\nrelease: 1.97.1\n",
        );
        let handoff = staging.deb_lane.join(LANE_HANDOFF);
        if let Some(field) = mutation.strip_prefix("missing:") {
            let mut value = serde_json::to_value(&evidence).unwrap();
            value.as_object_mut().unwrap().remove(field);
            fs::write(&handoff, serde_json::to_vec(&value).unwrap()).unwrap();
        } else if mutation == "duplicate:key" {
            let original = fs::read_to_string(&handoff).unwrap();
            fs::write(
                &handoff,
                format!(
                    "{{\"invocation_id\":\"ffffffffffffffffffffffffffffffff\",{}",
                    &original[1..]
                ),
            )
            .unwrap();
        } else if mutation == "duplicate:artifact" {
            let mut value = serde_json::to_value(&evidence).unwrap();
            let duplicate = value["artifacts"][0].clone();
            value["artifacts"].as_array_mut().unwrap().push(duplicate);
            fs::write(&handoff, serde_json::to_vec(&value).unwrap()).unwrap();
        } else if mutation == "unknown:key" {
            let mut value = serde_json::to_value(&evidence).unwrap();
            value["unallowlisted"] = Value::Bool(true);
            fs::write(&handoff, serde_json::to_vec(&value).unwrap()).unwrap();
        } else {
            fs::write(
                staging
                    .deb_lane
                    .join("solstone-linux-1.0.0-linux-x86_64.tar.gz"),
                b"changed",
            )
            .unwrap();
        }
        let (_bin, processes) = process_bin("#!/bin/sh\nexit 97\n", Some("#!/bin/sh\nexit 0\n"));
        let request = lane_request(
            &repo,
            &context,
            Lane::Deb,
            &staging.deb_lane,
            &processes,
            &ubuntu,
            &fedora,
        );
        assert!(build_lane(&request).is_err(), "accepted {mutation}");
    }
}

#[test]
fn production_handoff_rejects_stale_swapped_and_crosswired_documents() {
    for mutation in ["invocation_id", "image_digest", "lane"] {
        let repo = fixture();
        let lock = CandidateLock::acquire(&repo.root).unwrap();
        let staging = StagingLayout::create(&repo.root, &lock).unwrap();
        let context = export_immutable_context(&repo.root, &staging.context).unwrap();
        let ubuntu = ImageIdentity {
            configured_reference:
                "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into(),
            digest: format!("sha256:{}", "a".repeat(64)),
        };
        let fedora = ImageIdentity {
            configured_reference:
                "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".into(),
            digest: format!("sha256:{}", "b".repeat(64)),
        };
        let evidence = lane_handoff(
            &staging.deb_lane,
            Lane::Deb,
            &context,
            "0123456789abcdef0123456789abcdef",
            &ubuntu.digest,
            b"tar",
            "rustc 1.97.1 (abcdef012 2026-06-30)\nhost: x86_64-unknown-linux-gnu\nrelease: 1.97.1\n",
        );
        let mut value = serde_json::to_value(evidence).unwrap();
        value[mutation] = match mutation {
            "invocation_id" => Value::String("fedcba9876543210fedcba9876543210".into()),
            "image_digest" => Value::String(format!("sha256:{}", "b".repeat(64))),
            "lane" => Value::String("rpm".into()),
            _ => unreachable!(),
        };
        fs::write(
            staging.deb_lane.join(LANE_HANDOFF),
            serde_json::to_vec(&value).unwrap(),
        )
        .unwrap();
        let (_bin, processes) = process_bin("#!/bin/sh\nexit 97\n", Some("#!/bin/sh\nexit 0\n"));
        let request = lane_request(
            &repo,
            &context,
            Lane::Deb,
            &staging.deb_lane,
            &processes,
            &ubuntu,
            &fedora,
        );
        assert!(build_lane(&request).is_err(), "accepted {mutation}");
    }

    let repo = fixture();
    let lock = CandidateLock::acquire(&repo.root).unwrap();
    let staging = StagingLayout::create(&repo.root, &lock).unwrap();
    let context = export_immutable_context(&repo.root, &staging.context).unwrap();
    let ubuntu = ImageIdentity {
        configured_reference:
            "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into(),
        digest: format!("sha256:{}", "a".repeat(64)),
    };
    let fedora = ImageIdentity {
        configured_reference:
            "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".into(),
        digest: format!("sha256:{}", "b".repeat(64)),
    };
    let rustc =
        "rustc 1.97.1 (abcdef012 2026-06-30)\nhost: x86_64-unknown-linux-gnu\nrelease: 1.97.1\n";
    lane_handoff(
        &staging.deb_lane,
        Lane::Deb,
        &context,
        "0123456789abcdef0123456789abcdef",
        &ubuntu.digest,
        b"tar",
        rustc,
    );
    lane_handoff(
        &staging.rpm_lane,
        Lane::Rpm,
        &context,
        "0123456789abcdef0123456789abcdef",
        &fedora.digest,
        b"tar",
        rustc,
    );
    let deb_document = fs::read(staging.deb_lane.join(LANE_HANDOFF)).unwrap();
    let rpm_document = fs::read(staging.rpm_lane.join(LANE_HANDOFF)).unwrap();
    fs::write(staging.deb_lane.join(LANE_HANDOFF), rpm_document).unwrap();
    fs::write(staging.rpm_lane.join(LANE_HANDOFF), deb_document).unwrap();
    let (_bin, processes) = process_bin("#!/bin/sh\nexit 97\n", Some("#!/bin/sh\nexit 0\n"));
    for (lane, output) in [
        (Lane::Deb, staging.deb_lane.as_path()),
        (Lane::Rpm, staging.rpm_lane.as_path()),
    ] {
        let request = lane_request(&repo, &context, lane, output, &processes, &ubuntu, &fedora);
        assert!(
            build_lane(&request).is_err(),
            "accepted cross-wired {lane:?}"
        );
    }
}

#[test]
fn production_handoff_rejects_every_native_identity_mutation() {
    for (lane, keys) in [
        (
            Lane::Deb,
            &[
                "cargo_deb",
                "dpkg_deb",
                "signing_mode",
                "ubuntu_cargo",
                "ubuntu_compiler",
                "ubuntu_glibc",
                "ubuntu_gzip",
                "ubuntu_image_digest",
                "ubuntu_linker",
                "ubuntu_os",
                "ubuntu_rustc",
                "ubuntu_tar",
            ][..],
        ),
        (
            Lane::Rpm,
            &[
                "cargo_generate_rpm",
                "fedora_image_digest",
                "fedora_os",
                "rpm",
                "signing_mode",
            ][..],
        ),
    ] {
        let repo = fixture();
        let lock = CandidateLock::acquire(&repo.root).unwrap();
        let staging = StagingLayout::create(&repo.root, &lock).unwrap();
        let context = export_immutable_context(&repo.root, &staging.context).unwrap();
        let ubuntu = ImageIdentity {
            configured_reference:
                "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into(),
            digest: format!("sha256:{}", "a".repeat(64)),
        };
        let fedora = ImageIdentity {
            configured_reference:
                "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".into(),
            digest: format!("sha256:{}", "b".repeat(64)),
        };
        let output = match lane {
            Lane::Deb => &staging.deb_lane,
            Lane::Rpm => &staging.rpm_lane,
        };
        let image = match lane {
            Lane::Deb => &ubuntu.digest,
            Lane::Rpm => &fedora.digest,
        };
        let evidence = lane_handoff(
            output,
            lane,
            &context,
            "0123456789abcdef0123456789abcdef",
            image,
            b"tar",
            "rustc 1.97.1 (abcdef012 2026-06-30)\nhost: x86_64-unknown-linux-gnu\nrelease: 1.97.1\n",
        );
        let base = serde_json::to_value(evidence).unwrap();
        let (_bin, processes) = process_bin("#!/bin/sh\nexit 97\n", Some("#!/bin/sh\nexit 0\n"));
        let request = lane_request(&repo, &context, lane, output, &processes, &ubuntu, &fedora);
        for key in keys {
            for mutation in ["missing", "duplicate", "unknown", "wrong"] {
                let mut value = base.clone();
                let bytes = match mutation {
                    "missing" => {
                        value["native_tools"].as_object_mut().unwrap().remove(*key);
                        serde_json::to_vec(&value).unwrap()
                    }
                    "duplicate" => {
                        let text = serde_json::to_string(&value).unwrap();
                        text.replacen(
                            "\"native_tools\":{",
                            &format!("\"native_tools\":{{\"{key}\":\"duplicate\","),
                            1,
                        )
                        .into_bytes()
                    }
                    "unknown" => {
                        value["native_tools"]["unallowlisted_identity"] =
                            Value::String("tool 1.0".into());
                        serde_json::to_vec(&value).unwrap()
                    }
                    "wrong" => {
                        value["native_tools"][*key] = Value::String(if key.ends_with("_digest") {
                            "c".repeat(64)
                        } else {
                            "wrong-tool 1.0".into()
                        });
                        serde_json::to_vec(&value).unwrap()
                    }
                    _ => unreachable!(),
                };
                fs::write(output.join(LANE_HANDOFF), bytes).unwrap();
                assert!(
                    build_lane(&request).is_err(),
                    "accepted {lane:?} {key} {mutation}"
                );
            }
        }
    }
}

#[test]
fn lane_evidence_rejects_stale_swapped_crosswired_and_tar_mismatch() {
    let repo = fixture();
    let lock = CandidateLock::acquire(&repo.root).unwrap();
    let staging = StagingLayout::create(&repo.root, &lock).unwrap();
    let context = export_immutable_context(&repo.root, &staging.context).unwrap();
    let ubuntu = ImageIdentity {
        configured_reference:
            "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into(),
        digest: format!("sha256:{}", "a".repeat(64)),
    };
    let fedora = ImageIdentity {
        configured_reference:
            "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".into(),
        digest: format!("sha256:{}", "b".repeat(64)),
    };
    let invocation = "0123456789abcdef0123456789abcdef";
    let deb = lane_fixture(
        &staging.deb_lane,
        Lane::Deb,
        &context,
        invocation,
        &ubuntu.digest,
        b"deb tar",
    );
    let rpm = lane_fixture(
        &staging.rpm_lane,
        Lane::Rpm,
        &context,
        invocation,
        &fedora.digest,
        b"rpm tar",
    );
    let (_bin, processes) = process_bin("#!/bin/sh\nexit 97\n", Some("#!/bin/sh\nexit 0\n"));

    for field in [
        "invocation_id",
        "source_commit",
        "source_archive_sha256",
        "cargo_lock_sha256",
        "image_digest",
        "lane",
    ] {
        let mut value = serde_json::to_value(&deb).unwrap();
        value[field] = match field {
            "lane" => Value::String("rpm".into()),
            _ => Value::String("f".repeat(64)),
        };
        let mutated: LaneEvidence = serde_json::from_value(value).unwrap();
        let request = lane_request(
            &repo,
            &context,
            Lane::Deb,
            &staging.deb_lane,
            &processes,
            &ubuntu,
            &fedora,
        );
        assert!(
            validate_lane_evidence(&mutated, &request).is_err(),
            "accepted {field}"
        );
    }
    fs::write(
        staging.deb_lane.join(LANE_EVIDENCE_NAME),
        serde_json::to_vec(&deb).unwrap(),
    )
    .unwrap();
    assert!(reconcile_lanes(&deb, &rpm, &staging.deb_lane, &staging.rpm_lane, "1.0.0",).is_err());
}

#[test]
fn manifest_tool_map_is_derived_from_two_lanes_and_host_identity() {
    let repo = fixture();
    let lock = CandidateLock::acquire(&repo.root).unwrap();
    let staging = StagingLayout::create(&repo.root, &lock).unwrap();
    let context = export_immutable_context(&repo.root, &staging.context).unwrap();
    let deb = lane_fixture(
        &staging.deb_lane,
        Lane::Deb,
        &context,
        "0123456789abcdef0123456789abcdef",
        &format!("sha256:{}", "a".repeat(64)),
        b"tar",
    );
    let rpm = lane_fixture(
        &staging.rpm_lane,
        Lane::Rpm,
        &context,
        "0123456789abcdef0123456789abcdef",
        &format!("sha256:{}", "b".repeat(64)),
        b"tar",
    );
    let tools =
        assemble_manifest_native_tools(&repo.root, &deb, &rpm, "podman version 5.8.3".into())
            .unwrap();
    assert_eq!(tools.len(), 18);
    assert_eq!(tools["container_engine"], "podman version 5.8.3");
    assert_eq!(tools["manifest_validator"], env!("CARGO_PKG_VERSION"));
    assert_eq!(tools["ubuntu_image_digest"], "a".repeat(64));
    assert_eq!(tools["fedora_image_digest"], "b".repeat(64));
}
pub const TEST_EXCEPTIONS: [&str; 6] = [
    "RUSTSEC-2026-0194",
    "RUSTSEC-2026-0195",
    "RUSTSEC-2026-0371",
    "RUSTSEC-2026-0370",
    "RUSTSEC-2026-0372",
    "RUSTSEC-2026-0724",
];
