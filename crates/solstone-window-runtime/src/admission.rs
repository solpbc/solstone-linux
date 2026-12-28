// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Account-bound admission for an accepted system socket. Only the verifier
//! reads the transfer. It exits before the runtime can become executable by
//! the window account. systemd destroys the private mount on every exit.

use crate::channel::{Role, peer};
use crate::{FLOOR, decimal, invalid, require};
use rustix::fs::{StatVfsMountFlags as Vfs, statvfs};
use rustix::mount::{MountFlags, MountPropagationFlags, mount_change, mount_remount};
use rustix::process::{geteuid, getuid};
use std::fs::{self, File, Permissions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

mod launch;

pub const BASE: &str = "/run/solstone-window-stage";
pub const PROGRAM: &str = "/usr/lib/solstone-windows/v1/service";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Account {
    pub uid: u32,
    pub gid: u32,
}

impl Account {
    fn parse(uid: &str, gid: &str) -> io::Result<Self> {
        let uid = decimal(uid.as_bytes())?;
        let gid = decimal(gid.as_bytes())?;
        for n in [uid, gid] {
            require(n != 65534 && n <= i32::MAX as u32)?;
        }
        Ok(Self { uid, gid })
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Service {
    owner: Account,
    verifier: Account,
    role: Role,
}

impl Service {
    /// These values are literal arguments in the system-owned unit.
    pub fn parse(args: &[String]) -> io::Result<Self> {
        let [role, uid, gid, verify_uid, verify_gid] = args else {
            return Err(invalid());
        };
        let owner = Account::parse(uid, gid)?;
        let verifier = Account::parse(verify_uid, verify_gid)?;
        require(owner.uid >= 1000 && verifier.uid < 1000 && owner.gid != verifier.gid)?;
        let role = match role.as_str() {
            "tile" => Role::Tile,
            "journal" => Role::Journal,
            _ => return Err(invalid()),
        };
        Ok(Self {
            owner,
            verifier,
            role,
        })
    }

    fn state(self) -> PathBuf {
        Path::new("/var/lib/solstone-windows").join(self.owner.uid.to_string())
    }

    fn registered(self, record: &str, passwd: &str) -> bool {
        let matches = |who: Account, name: &str| {
            let uid = who.uid.to_string();
            let gid = who.gid.to_string();
            let mut accounts = passwd
                .lines()
                .filter(|line| line.split(':').nth(2) == Some(uid.as_str()));
            let Some(row) = accounts.next() else {
                return false;
            };
            let fields: Vec<_> = row.split(':').collect();
            accounts.next().is_none() && fields.len() == 7 && fields[0] == name && fields[3] == gid
        };
        let Some((name, _)) = record.split_once(':') else {
            return false;
        };
        !name.is_empty()
            && record
                == format!(
                    "{}:{}:{}:{}:{}\n",
                    name, self.owner.uid, self.owner.gid, self.verifier.uid, self.verifier.gid
                )
            && matches(self.owner, name)
            && matches(self.verifier, "solstone-verify")
    }

    fn client(self) -> io::Result<UnixStream> {
        let input = UnixStream::from(rustix::io::dup(io::stdin())?);
        peer(&input, self.owner.uid)?;
        require(input.local_addr()?.as_pathname() == Some(&self.role.endpoint(self.owner.uid)))?;
        Ok(input)
    }

    /// Called by the system service with the accepted socket as stdin.
    /// On success, stdin remains available exclusively for the dropped host.
    fn admit(self) -> io::Result<u8> {
        require(getuid().is_root() && geteuid().is_root())?;
        drop(self.client()?);
        if rustix::process::getpid().as_raw_nonzero().get() == 1 {
            require(
                rustix::process::getppid().is_none()
                    && rustix::fs::statfs("/proc")?.f_type == rustix::fs::PROC_SUPER_MAGIC
                    && fs::read_link("/proc/self")? == Path::new("1")
                    && private_root(
                        &fs::read_to_string("/proc/self/mountinfo")?,
                        &self.state(),
                        self.role,
                    ),
            )?;
        } else {
            require(fs::read_link("/proc/self/ns/mnt")? != fs::read_link("/proc/1/ns/mnt")?)?;
        }
        let account = self.state().join("account");
        owned(&account, 0, 0o600, false)?;
        require(self.registered(
            &fs::read_to_string(account)?,
            &fs::read_to_string("/etc/passwd")?,
        ))?;
        let base = Path::new(BASE);
        mount_check(base, self.verifier, false)?;
        mount_change(base, MountPropagationFlags::PRIVATE)?;
        let (generation, display) = self.run_verifier()?;
        let tree = base.join("tree");
        owned(&tree, self.verifier.uid, 0o755, true)?;
        fs::set_permissions(base, Permissions::from_mode(0o755))?;
        mount_remount(
            base,
            MountFlags::RDONLY | MountFlags::NOSUID | MountFlags::NODEV,
            "",
        )?;
        mount_check(base, self.verifier, true)?;
        require(tree.metadata()?.dev() == base.metadata()?.dev())?;
        advance(&self.state(), generation, 0)?;
        Ok(display)
    }

    fn run_verifier(self) -> io::Result<(u32, u8)> {
        let role = match self.role {
            Role::Tile => "tile",
            Role::Journal => "journal",
        };
        let uid = self.verifier.uid.to_string();
        let gid = self.verifier.gid.to_string();
        let mut child = Command::new("/usr/bin/timeout")
            .env_clear()
            .args([
                "-k",
                "1",
                "44",
                "/usr/bin/setpriv",
                "--reuid",
                &uid,
                "--regid",
                &gid,
                "--clear-groups",
                "--bounding-set=-all",
                "--no-new-privs",
                PROGRAM,
                "verify",
                role,
                &self.owner.uid.to_string(),
                &self.owner.gid.to_string(),
                &uid,
                &gid,
            ])
            .stdin(Stdio::inherit())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let mut response = [0; 6];
        let mut pipe = child.stdout.take().ok_or_else(invalid)?;
        let mut size = 0;
        while size < response.len() {
            match pipe.read(&mut response[size..]) {
                Ok(0) => break,
                Ok(n) => size += n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(_) => {
                    size = 0;
                    break;
                }
            }
        }
        drop(pipe);
        require(child.wait()?.success())?;
        response_fields(&response[..size])
    }

    /// Only the verifier receives a writable staging directory.
    pub fn verify(self) -> io::Result<()> {
        require(unprivileged(
            &fs::read_to_string("/proc/self/status")?,
            self.verifier,
        ))?;
        let mut input = self.client()?;
        input.set_read_timeout(Some(Duration::from_secs(8)))?;
        let base = Path::new(BASE);
        mount_check(base, self.verifier, false)?;
        let mut display = [0];
        input.read_exact(&mut display)?;
        require(display[0] < 100)?;
        let staged = crate::receive(&mut input, base)?;
        fs::rename(staged.path(), base.join("tree"))?;
        io::stdout().write_all(&staged.generation.to_be_bytes())?;
        io::stdout().write_all(&display)
    }
}

fn unprivileged(status: &str, who: Account) -> bool {
    let field = |name: &str| {
        status
            .lines()
            .find_map(|l| l.strip_prefix(name))
            .map(str::trim)
    };
    let ids = |name: &str, id: u32| {
        field(name).is_some_and(|s| s.split_ascii_whitespace().eq([id.to_string().as_str(); 4]))
    };
    ids("Uid:", who.uid)
        && ids("Gid:", who.gid)
        && field("Groups:") == Some("")
        && field("NoNewPrivs:") == Some("1")
        && ["CapInh:", "CapPrm:", "CapEff:", "CapBnd:", "CapAmb:"]
            .iter()
            .all(|key| field(key) == Some("0000000000000000"))
}

fn owned(path: &Path, uid: u32, mode: u32, directory: bool) -> io::Result<()> {
    let m = path.symlink_metadata()?;
    require(
        m.uid() == uid
            && m.mode() & 0o7777 == mode
            && if directory {
                m.is_dir()
            } else {
                m.is_file() && m.nlink() == 1
            },
    )
}

// With PrivatePIDs the service itself is init. Check the system unit's
// private read-only root and its separate mounts before touching the stage.
fn private_root(mounts: &str, state: &Path, role: Role) -> bool {
    let Some(state) = state.to_str() else {
        return false;
    };
    let entry = |target: &str, source: &str, mode: &str, kind: Option<&str>| {
        let mut rows = mounts
            .lines()
            .filter(|row| row.split_ascii_whitespace().nth(4) == Some(target));
        let Some(row) = rows.next() else {
            return false;
        };
        let mut fields = row.split_ascii_whitespace().skip(3);
        rows.next().is_none()
            && fields.next().is_some_and(|path| path.ends_with(source))
            && fields
                .nth(1)
                .is_some_and(|flags| flags.split(',').next() == Some(mode))
            && kind.is_none_or(|ty| {
                row.split_once(" - ")
                    .and_then(|(_, v)| v.split_ascii_whitespace().next())
                    == Some(ty)
            })
    };
    let root = match role {
        Role::Tile => "/usr/lib/solstone-windows/v1/root",
        Role::Journal => "/usr/lib/solstone-windows/v1/journal",
    };
    entry("/", root, "ro", None)
        && entry("/usr", "/usr", "ro", None)
        && entry("/proc", "/", "rw", Some("proc"))
        && entry(state, state, "rw", None)
}

fn mount_check(path: &Path, verifier: Account, sealed: bool) -> io::Result<()> {
    owned(path, verifier.uid, if sealed { 0o755 } else { 0o700 }, true)?;
    let meta = path.metadata()?;
    require(meta.gid() == verifier.gid && meta.dev() != fs::metadata("/run")?.dev())?;
    let mounts = fs::read_to_string("/proc/self/mountinfo")?;
    let mut rows = mounts
        .lines()
        .filter(|s| s.split_ascii_whitespace().nth(4) == Some(BASE));
    let row = rows.next().ok_or_else(invalid)?;
    require(
        rows.next().is_none()
            && row.split_ascii_whitespace().nth(3) == Some("/")
            && row.contains(" - tmpfs "),
    )?;
    let stats = statvfs(path)?;
    require(
        stats.f_flag.contains(Vfs::NODEV | Vfs::NOSUID)
            && !stats.f_flag.contains(Vfs::NOEXEC)
            && stats.f_flag.contains(Vfs::RDONLY) == sealed
            && stats.f_blocks.saturating_mul(stats.f_frsize) <= 400 * 1024 * 1024,
    )?;
    if !sealed {
        require(path.read_dir()?.next().is_none())?;
    }
    Ok(())
}

fn response_fields(bytes: &[u8]) -> io::Result<(u32, u8)> {
    let (display, bytes) = bytes.split_last().ok_or_else(invalid)?;
    require(*display < 100)?;
    Ok((generation(bytes)?, *display))
}

fn generation(bytes: &[u8]) -> io::Result<u32> {
    let n = u32::from_be_bytes(bytes.try_into().map_err(|_| invalid())?);
    require(n > 0 && n <= i32::MAX as u32)?;
    Ok(n)
}

fn advance(state: &Path, next: u32, uid: u32) -> io::Result<()> {
    require(next >= decimal(FLOOR.trim().as_bytes())? && next <= i32::MAX as u32)?;
    owned(state, uid, 0o700, true)?;
    let dir = File::open(state)?;
    super::generation::acquire(&dir, std::time::Instant::now() + Duration::from_millis(500))?;
    let path = state.join("generation");
    let old = match owned(&path, uid, 0o600, false) {
        Ok(()) => {
            let mut bytes = Vec::new();
            File::open(&path)?.take(5).read_to_end(&mut bytes)?;
            generation(&bytes)?
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => 0,
        Err(e) => return Err(e),
    };
    require(next >= old)?;
    if next != old {
        let mut file = tempfile::NamedTempFile::new_in(state)?;
        file.write_all(&next.to_be_bytes())?;
        file.as_file().sync_all()?;
        file.persist(path)?;
    }
    dir.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn namespace_init_requires_a_private_root_and_separate_state() {
        let valid="451 106 259:1 /usr/lib/solstone-windows/v1/root / ro,relatime shared:378 master:1 - ext4 /dev/root rw
458 451 0:57 / /proc rw,nosuid,nodev,noexec,relatime shared:385 - proc proc rw
474 451 259:1 /usr /usr ro,relatime shared:401 master:1 - ext4 /dev/root rw
499 498 259:1 /var/lib/solstone-windows/1001 /var/lib/solstone-windows/1001 rw,relatime shared:426 master:1 - ext4 /dev/root rw
";
        let state = Path::new("/var/lib/solstone-windows/1001");
        assert!(private_root(valid, state, Role::Tile));
        assert!(!private_root(valid, state, Role::Journal));
        let journal = valid.replace("v1/root", "v1/journal");
        assert!(private_root(&journal, state, Role::Journal));
        assert!(!private_root(&journal, state, Role::Tile));
        for line in valid.lines() {
            assert!(!private_root(&valid.replace(line, ""), state, Role::Tile));
            assert!(!private_root(&format!("{valid}{line}"), state, Role::Tile));
        }
        for invalid in [
            valid.replace("v1/root", "other"),
            valid.replace("1001", "1002"),
            valid.replace("ro,", "rw,"),
            valid.replace("- proc", "- tmpfs"),
        ] {
            assert!(!private_root(&invalid, state, Role::Tile));
        }
    }

    fn parse(line: &str) -> io::Result<Service> {
        Service::parse(
            &line
                .split_whitespace()
                .map(String::from)
                .collect::<Vec<_>>(),
        )
    }

    #[test]
    fn registration_separates_roles_but_shares_the_floor_per_account() {
        let tile = parse("tile 1001 1001 999 988").unwrap();
        let journal = parse("journal 1001 1001 999 988").unwrap();
        let other = parse("journal 1002 1001 999 988").unwrap();
        assert_eq!(tile.state(), journal.state());
        assert_ne!(tile.state(), other.state());
        assert_eq!(
            tile.role.endpoint(tile.owner.uid),
            Path::new("/run/solstone-windows/1001-tile.sock")
        );
        assert_ne!(tile.role.endpoint(1001), journal.role.endpoint(1001));
        for bad in [
            "tile",
            "tile 1001 1001 999 988 extra",
            "other 1001 1001 999 988",
            "tile 1001 1001 0 988",
            "tile 0 1001 999 988",
            "tile 01 1001 999 988",
            "tile 1001 1001 1001 988",
            "tile 1001 1001 999 1001",
            "tile 1001 0 999 988",
            "journal 65534 1001 999 988",
            "journal 1001 1001 -1 988",
            "journal 4294967295 1 999 988",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn registration_tracks_both_local_identities() {
        let service = parse("tile 1001 1002 999 988").unwrap();
        let passwd = "solstone-verify:x:999:988::/nonexistent:/usr/sbin/nologin\nowner:x:1001:1002::/home/owner:/bin/bash\n";
        let record = "owner:1001:1002:999:988\n";
        assert!(service.registered(record, passwd));
        for invalid in [
            String::new(),
            passwd.replace("owner", "new"),
            passwd.replace("1002", "1003"),
            passwd.replace("999", "997"),
            passwd.repeat(2),
        ] {
            assert!(!service.registered(record, &invalid));
        }
        assert!(!service.registered("", passwd));
        assert!(!service.registered(&record.repeat(2), passwd));
    }

    #[test]
    fn verifier_identity_requires_every_drop() {
        let who = Account { uid: 999, gid: 988 };
        let status = "Uid: 999 999 999 999\nGid: 988 988 988 988\nGroups:\nNoNewPrivs: 1\nCapInh: 0000000000000000\nCapEff: 0000000000000000\nCapAmb: 0000000000000000\nCapBnd: 0000000000000000\nCapPrm: 0000000000000000\n";
        assert!(unprivileged(status, who));
        for line in status.lines() {
            assert!(!unprivileged(&status.replace(line, ""), who));
            assert!(!unprivileged(
                &status.replace(line, &format!("{line} 1")),
                who
            ));
        }
        for bad in [
            status.replace("999 999", "999 0"),
            status.replace("988", "0"),
            status.replace("0000000000000000", "0000000000000001"),
            status.replace("Privs: 1", "Privs: 0"),
        ] {
            assert!(!unprivileged(&bad, who));
        }
    }

    #[test]
    fn verifier_has_only_one_display_and_generation() {
        assert_eq!(response_fields(&[0, 0, 0, 4, 99]).unwrap(), (4, 99));
        for bad in [
            &[][..],
            &[0, 0, 0, 4],
            &[0, 0, 0, 0, 1],
            &[0, 0, 0, 4, 100],
            &[0, 0, 0, 4, 42, 1],
        ] {
            assert!(response_fields(bad).is_err());
        }
    }

    #[test]
    fn only_a_single_generation_word_is_accepted() {
        assert_eq!(generation(&[0, 0, 0, 4]).unwrap(), 4);
        for response in [
            &[][..],
            &[0, 0, 3],
            &[0, 0, 0, 0],
            &[0, 0, 0, 4, 0],
            &[128, 0, 0, 0],
        ] {
            assert!(generation(response).is_err());
        }
    }

    #[test]
    fn admission_is_monotonic_and_never_repairs_unknown_state() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("generation");
        let uid = getuid().as_raw();
        let floor = decimal(FLOOR.trim().as_bytes()).unwrap();
        let admit = |n| advance(root.path(), n, uid);
        fs::set_permissions(root.path(), Permissions::from_mode(0o700)).unwrap();
        assert!(admit(floor - 1).is_err());
        assert!(!path.exists());
        admit(floor).unwrap();
        admit(floor).unwrap();
        #[cfg(feature = "full-tests")]
        {
            let held = File::open(root.path()).unwrap();
            held.try_lock().unwrap();
            assert_eq!(
                admit(floor + 1).unwrap_err().kind(),
                io::ErrorKind::TimedOut
            );
            assert_eq!(fs::read(&path).unwrap(), floor.to_be_bytes());
        }
        admit(floor + 1).unwrap();
        assert!(admit(floor).is_err());
        assert_eq!(fs::read(&path).unwrap(), (floor + 1).to_be_bytes());
        fs::write(&path, b"invalid").unwrap();
        assert!(admit(floor + 2).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"invalid");
        fs::remove_file(&path).unwrap();
        symlink("missing", &path).unwrap();
        assert!(admit(floor + 2).is_err());
        assert!(path.is_symlink());
        fs::remove_file(&path).unwrap();
        fs::set_permissions(root.path(), Permissions::from_mode(0o755)).unwrap();
        assert!(admit(floor).is_err());
    }
}
