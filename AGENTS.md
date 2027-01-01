# AGENTS.md

Development guidelines for solstone-linux, the solstone app for linux.

## Project Overview

the solstone app takes in the screen and audio you share with it, and all of it goes into your journal. the linux app uses PipeWire and GStreamer and runs as a systemd user service.

This is **not** part of the solstone monorepo. It is a standalone Rust package with its own native release lifecycle.

## Source Layout

```
crates/solstone-linux/src/  Shipping Rust observer, CLI, service, sync, and capture code
crates/solstone-linux-window/src/ Separate GTK4 desktop window
crates/solstone-terminal/src/  Terminal-capture engine and solstone-terminal helper
crates/solstone-vault/src/  Obsidian vault source engine, shared with the Windows app
crates/rust-release-manifest/src/transparency.rs  Minisign checks for release manifests and advisory receipts
transparency-head-log.jsonl Tracked transparency head witness
packaging/                  Native package Containerfile and install notes
scripts/build-release.sh    Non-candidate native package drift helper
scripts/install.sh          Portable archive installer

contrib/                    Reference icons for development fallback
```

## Shipping Rust architecture

The shipping observer is the Rust workspace member under
`crates/solstone-linux/`. Its native CLI owns capture, sync, setup, status, and
the systemd user-service lifecycle. Use the Rust source and tests as the
authority for current product behavior.

Comments in the Rust source that cite `tests/test_*.py` or
`src/solstone_linux/` refer to the pre-1.0 Python implementation preserved in
this repository's git history.

## Commands

```bash
make bootstrap      # Install rustup if needed, then establish pinned tools
make install        # Establish pinned Rust/tools and install the observer
make format         # Format Rust source
make test           # Run locked Rust tests
make check-rust-release-manifest  # Validate release-manifest fixtures offline
make check-transparency-minisign  # Sign with a temporary key and reject tampering
make release-candidate  # Create and locally prove one atomic candidate
make release-images  # Build the local Ubuntu and Fedora release build/proof images
make release-candidate-prove  # Resume only missing package proofs
make release-candidate-recover  # Read-only retained-candidate validation
make publish-release RELEASE_DIR=dist/rust  # Publish the exact retained candidate
make ci             # Host evidence: Rust format, lint, tests, offline policy
make ci-full        # make ci, then the full-tests feature's tests
make audit          # Refresh RustSec data, then check advisories
make update-deps    # Sole unlocked Cargo dependency-update path
make shellcheck     # Check release and installer shell scripts
make install-service  # Install the native systemd user service
make service-restart  # systemctl restart wrapper
make service-status   # systemctl status wrapper
make service-logs     # systemctl log tail wrapper
make uninstall-service  # Remove the native systemd user service
make clean          # Remove build artifacts and caches
make clean-install  # Clean build artifacts, then reinstall the Rust observer
make versions       # Show installed package versions
```

## Rust rebuild

The root Cargo workspace is workspace-only: `crates/solstone-linux/` contains the shipping observer, native CLI, service lifecycle, and Linux video-capture backends. `rust-toolchain.toml` is the compiler authority. Use the canonical Make targets above. For the operator-run native packaging rail and its blocking release validation, see `RELEASING.md`.

## Releasing

The native candidate rail creates portable, Debian, and RPM artifacts plus three
package-bound local proofs. Publication is a separate operator step.

```bash
make release-candidate EXPECTED_RELEASE_COMMIT=<commit> ADVISORY_DESCRIPTOR=<descriptor>
```

`make release` enters the same transaction. The manifest validator, candidate
transaction, Debian/RPM/tar install proofs, and blocking live FLAC checkpoint are
distinct evidence activities. `candidate-proven` and
`retained-candidate-valid` are local evidence, not publication approval. The
individual `scripts/build-release.sh` lanes write only non-candidate drift evidence.
Follow `RELEASING.md` for image and advisory preconditions, stale-lock recovery,
proof resume, read-only recovery, the separate FLAC checkpoint, and publication.

### Target evidence

`x86_64-unknown-linux-gnu` and `aarch64-unknown-linux-gnu` ship. Each is built
and proven natively on a host of its own architecture, never cross-built
(`RELEASING.md`), so each target's evidence comes from its own build rather than
a cross-target drift gate.

| Target triple | Build command | Host / toolchain | Evidence produced | Evidence class |
|---|---|---|---|---|
| `x86_64-unknown-linux-gnu` | `make ci` | Any x86_64 Linux host with the pinned `rust-toolchain.toml` toolchain (rustfmt, clippy) | Formatting, Clippy, the locked Rust test suite, offline license/bans/sources policy | Host gate |
| `x86_64-unknown-linux-gnu` | `make audit` | Same toolchain plus a signed local advisory packet (`BUNDLE`/`RECEIPT`/`PUBKEY`/`LOCATOR`) | Verifies the locked dependency graph against a signed, offline RustSec mirror | Host gate |
| `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu` | `make release-images`, then `make release-candidate EXPECTED_RELEASE_COMMIT=<commit> ADVISORY_DESCRIPTOR=<descriptor>` (`RELEASING.md`) | Podman plus the four locally pinned Ubuntu/Fedora build and proof images of that architecture (`packaging/release-policy.toml`), on a native Linux host of that architecture | Builds `.tar.gz`/`.deb`/`.rpm` from one committed immutable context, then installs and verifies each package's executable path, mode, hash, and version in a separate network-disabled proof container | Shipped-target artifact (build + install half) |
| `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu` | The blocking live FLAC checkpoint (`RELEASING.md` § Blocking live FLAC checkpoint) | A real Linux desktop with the runtime dependencies in `packaging/INSTALL-NOTES`, running the candidate-proven package | Confirms the installed observer produces a genuine, non-silent audio segment on both the microphone and system-audio channels | Shipped-target artifact (smoke half) |

## File Headers

All `.rs` source files under `crates/` must include this header as the first two
lines:

```rust
// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc
```

Add this header to new `.rs` files under `crates/`. Do not add headers to
markdown, TOML, or config files.

## Runtime Dependencies

Shipping system packages:
- glibc 2.35 or newer
- GTK 4.6 or newer for the separate window; the daemon remains GTK-free
- The journal window runs the bundled WebKitGTK engine in a separate process. See [the distribution requirements](INSTALL.md#system-dependencies).
- libpulse and a PulseAudio-compatible server such as PipeWire Pulse
- GStreamer 1.0 core, base, good, PipeWire, and X11 plugins
- PipeWire and xdg-desktop-portal with ScreenCast support for Wayland screen frames
- xdg-utils for opening links
- a desktop notification service; a StatusNotifier host is what shows the panel icon.
  KDE has one. On GNOME, run `solstone-linux panel-icon` after installing this package

## Data Paths

- Config: `~/.config/solstone-linux/config.json`
- Captures: `~/.local/share/solstone-linux/captures/`
- State: `~/.local/share/solstone-linux/state/`
- Restore token: `~/.config/solstone-linux/restore_token`
- Browser custody: `~/.local/share/solstone-linux/browser/` (pending browser
  periods and durable replay receipts); finished browser periods are segments
  under the `_browser` stream folder
- Browser endpoint: `$XDG_RUNTIME_DIR/solstone-linux/browser-host.sock`
- Obsidian custody: `~/.local/share/solstone-linux/obsidian/` (the table of notes,
  pending changes and finished window files; nothing here names a journal)

## Browser host

The solstone browser extension reaches the app over native messaging. The
browser starts this same binary in host mode, recognised from argv at the top of
`cli::run` before any other startup work; host mode relays whole frames to the
running app's same-user unix socket and holds no journal credential. The app
keeps accepted text in `src/browser/custody.rs` and the sync service delivers
finished periods as the `browser` source. The wire contract and the frame crate
are vendored unchanged under `vendor/` from `solstone-browser`; the pin is
`vendor/contracts/native-browser/adoption.json`, and a test checks every vendored
artifact against the bundle manifest.

Waiting browser pages stay on this computer through re-pairing, unpairing and
mark rejection. They go to the currently paired journal once the owner confirms
its mark. Nothing in the app removes a waiting page. Technical details lists pages
that couldn't go in, and can delete one the journal refused.

The path is compiled and tested in every build but reachable only with the
`browser` feature: without it there is no host mode, no endpoint and no browser
registration. `browser-dev-host` also admits the unpacked development extension;
no release target sets it.

## Testing

Do not write tests that enforce design choices such as copy, casing, punctuation or color.

Run `make test` for the locked Rust suite or `make ci` for host evidence across
Rust formatting, lint, tests, shell scripts, and offline dependency policy.

A new `solstone-linux` test that starts a process, opens a socket, reads host
state or waits on the wall clock goes behind the crate's non-default
`full-tests` feature: `#[cfg(feature = "full-tests")]` on the test or module,
`#![cfg(feature = "full-tests")]` at the top of an integration-test file.
`make ci-full` lints and runs those tests; `make ci` does not.
`solstone-terminal`'s process-spawning and real-timing tests use its own `full-tests` feature.

On a fresh checkout, run `make install` (or `cargo fetch --locked`) before
`make ci`. Parts of the gate resolve the dependency graph offline, and that
resolve covers the whole lockfile, including crates that never build on this
platform, so a cache populated only by building here is not sufficient.

Repository configuration is test-pinned. `Makefile`, `Cargo.toml`,
`.containerignore`, `packaging/`, and `contrib/icons/` all have tests asserting
their contents, and the toolchain policy fails closed on any Cargo invocation it
does not recognise. Run `make ci` after editing any of them: an edit that looks
like housekeeping can break the gate, and removing an entry can violate a policy
the tests hold.

## String catalog

Put app copy, including accessible labels and desktop metadata, in
`i18n/catalog/`. Regenerate the outputs when changing copy. Follow [the catalog instructions](i18n/README.md).

## Brand canon

- **Owner-facing prose says what the app takes in, and lands the journal in the same breath.** In README, INSTALL, onboarding text, settings copy, error messages and package metadata, write "the solstone app takes in what you share with it, and all of it goes into your journal". ⛔ Never describe it as watching, recording, monitoring or tracking the owner. ⛔ **And never as an *observer*, never as *experiencing* anything, and never as *sending* or *syncing* the material** — conveyance and custody verbs belong to the journal, not to the app, and "observer"/"experiences" were retired from owner-facing copy in 2026. ⛔ It is "your journal", never "your solstone journal".
- **Keep code language in code-only contexts.** Internal architecture terms such as `Capture loop`, the capture pipeline, module names, and data-path names are canon-permitted here and must not be renamed just to match branded prose.

## License

AGPL-3.0-only -- Copyright (c) 2026 sol pbc
