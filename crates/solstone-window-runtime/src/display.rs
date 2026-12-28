// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Desktop settings are exchanged only after the unprivileged handoff.
//! Never copy an authority file wholesale. It can cover other sessions.
use super::channel::Role;
use super::{channel, invalid, require};
use rustix::fs::{Mode, OFlags, open};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

const ALLOWED: &[&str] = &[
    "LANG",
    "LC_ALL",
    "LC_MESSAGES",
    "LC_CTYPE",
    "XDG_SESSION_TYPE",
    "XDG_CURRENT_DESKTOP",
    "GTK_THEME",
];
const ROOT: &str = "/opt/solstone-webkit";
const MAGIC: &[u8] = b"MIT-MAGIC-COOKIE-1";
const LIMIT: usize = 32768;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Settings {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    probe: bool,
    journal: Option<BTreeMap<String, String>>,
    screen: Option<u8>,
    cookie: Option<[u8; 16]>,
    locale: BTreeMap<String, String>,
}

fn display(value: &str) -> io::Result<(u8, Option<u8>)> {
    let input = value.strip_prefix(':').ok_or_else(invalid)?;
    let (number, screen) = match input.split_once('.') {
        Some((n, s)) if s.len() == 1 && s.as_bytes()[0].is_ascii_digit() => {
            (n, Some(s.as_bytes()[0] - b'0'))
        }
        Some(_) => return Err(invalid()),
        None => (input, None),
    };
    require((1..=2).contains(&number.len()) && number.bytes().all(|b| b.is_ascii_digit()))?;
    Ok((number.parse().map_err(|_| invalid())?, screen))
}

fn plain(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && !s.contains("..")
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_.@:-".contains(&c))
}

fn cookie(mut bytes: &[u8], number: u8) -> io::Result<Option<[u8; 16]>> {
    fn field<'a>(buf: &mut &'a [u8]) -> io::Result<&'a [u8]> {
        let mut len = [0; 2];
        buf.read_exact(&mut len)?;
        let (field, rest) = buf
            .split_at_checked(u16::from_be_bytes(len) as usize)
            .ok_or_else(invalid)?;
        *buf = rest;
        Ok(field)
    }
    let wanted = number.to_string();
    let mut fallback = None;
    while !bytes.is_empty() {
        let mut family = [0; 2];
        bytes.read_exact(&mut family)?;
        let _addr = field(&mut bytes)?;
        let target = field(&mut bytes)?;
        let name = field(&mut bytes)?;
        let data = field(&mut bytes)?;
        if matches!(u16::from_be_bytes(family), 256 | 65535) && name == MAGIC && data.len() == 16 {
            let value = Some(data.try_into().map_err(|_| invalid())?);
            if target == wanted.as_bytes() {
                return Ok(value);
            }
            if target.is_empty() && fallback.is_none() {
                fallback = value;
            }
        }
    }
    Ok(fallback)
}

fn authority(number: u8, data: &[u8; 16]) -> Vec<u8> {
    let mut bytes = vec![255, 255];
    for field in [
        b"".as_slice(),
        number.to_string().as_bytes(),
        MAGIC,
        data.as_slice(),
    ] {
        bytes.extend_from_slice(&(field.len() as u16).to_be_bytes());
        bytes.extend_from_slice(field);
    }
    bytes
}

fn local_cookie(number: u8, authority: Option<PathBuf>) -> io::Result<Option<[u8; 16]>> {
    let path = authority.or_else(|| std::env::var_os("XAUTHORITY").map(PathBuf::from));
    let optional = path.is_none();
    let path = path
        .or_else(|| std::env::var_os("HOME").map(|v| PathBuf::from(v).join(".Xauthority")))
        .ok_or_else(invalid)?;
    require(path.is_absolute())?;
    let file = match open(
        path,
        OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::NOCTTY,
        Mode::empty(),
    ) {
        Ok(fd) => File::from(fd),
        Err(rustix::io::Errno::NOENT) if optional => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    require(file.metadata()?.is_file())?;
    let mut bytes = Vec::new();
    file.take(65537).read_to_end(&mut bytes)?;
    require(bytes.len() <= 65536)?;
    cookie(&bytes, number)
}

impl Settings {
    fn write(&self, mut output: impl Write) -> io::Result<()> {
        let bytes = serde_json::to_vec(self)?;
        require(bytes.len() <= LIMIT)?;
        output.write_all(&(bytes.len() as u16).to_be_bytes())?;
        output.write_all(&bytes)
    }
    fn read(mut input: impl Read) -> io::Result<Self> {
        let mut len = [0; 2];
        input.read_exact(&mut len)?;
        let len = u16::from_be_bytes(len) as usize;
        require(len <= LIMIT)?;
        let mut data = vec![0; len];
        input.read_exact(&mut data)?;
        let settings: Self = serde_json::from_slice(&data)?;
        require(
            settings.screen.is_none_or(|n| n <= 9)
                && settings
                    .locale
                    .iter()
                    .all(|(k, v)| ALLOWED.contains(&k.as_str()) && plain(v)),
        )?;
        Ok(settings)
    }
}

/// Use the same logged-in desktop chosen by the normal launcher. The caller
/// still owns the single seal line and the eight-second startup deadline.
pub fn tile(wrapper: &Path, command: &Command) -> io::Result<(crate::journal::Host, UnixStream)> {
    let channel = connect(wrapper, command, Role::Tile)?;
    Ok((crate::journal::Host::peer(&channel)?, channel))
}

pub(super) fn connect(wrapper: &Path, command: &Command, role: Role) -> io::Result<UnixStream> {
    let (number, settings) = settings(command, role)?;
    start(wrapper, role, number, settings)
}

fn settings(command: &Command, role: Role) -> io::Result<(u8, Settings)> {
    let env = |name: &str| {
        command
            .get_envs()
            .find(|(key, _)| *key == name)
            .and_then(|(_, v)| v)
    };
    let name = env("DISPLAY")
        .map(|v| v.to_os_string())
        .or_else(|| std::env::var_os("DISPLAY"))
        .ok_or_else(invalid)?;
    let (number, screen) = display(name.to_str().ok_or_else(invalid)?)?;
    let settings = Settings {
        probe: false,
        screen,
        cookie: local_cookie(number, env("XAUTHORITY").map(PathBuf::from))?,
        journal: (role == Role::Journal)
            .then(|| crate::journal::settings(command))
            .transpose()?,
        locale: ALLOWED
            .iter()
            .filter_map(|k| {
                std::env::var(k)
                    .ok()
                    .filter(|v| plain(v))
                    .map(|v| (k.to_string(), v))
            })
            .collect(),
    };
    Ok((number, settings))
}

fn start(wrapper: &Path, role: Role, number: u8, settings: Settings) -> io::Result<UnixStream> {
    let socket = channel::request(wrapper, role, number)?;
    socket.set_write_timeout(Some(Duration::from_secs(1)))?;
    settings.write(&socket)?;
    socket.set_write_timeout(None)?;
    Ok(socket)
}

/// Confirm the same local socket and login the service would use, including
/// the XWayland case. Never prompt for an unusable display or kernel.
pub fn preflight(command: &Command) -> io::Result<()> {
    use rustix::net::{self, AddressFamily, SocketAddrUnix, SocketFlags, SocketType};
    use std::os::unix::fs::{FileTypeExt, MetadataExt};
    use x11rb_protocol::connect::Connect;
    crate::journal::Host::peer(&UnixStream::pair()?.0)?;
    let (number, settings) = settings(command, Role::Journal)?;
    let path = format!("/tmp/.X11-unix/X{number}");
    let dir = fs::symlink_metadata("/tmp/.X11-unix")?;
    let file = fs::symlink_metadata(&path)?;
    require(
        dir.is_dir()
            && dir.uid() == 0
            && dir.mode() & 0o1000 != 0
            && file.dev() == dir.dev()
            && file.file_type().is_socket()
            && (file.uid() == 0 || file.uid() == rustix::process::getuid().as_raw()),
    )?;
    let fd = net::socket_with(
        AddressFamily::UNIX,
        SocketType::STREAM,
        SocketFlags::CLOEXEC | SocketFlags::NONBLOCK,
        None,
    )?;
    net::connect(&fd, &SocketAddrUnix::new(path)?)?;
    let mut socket = UnixStream::from(fd);
    let (name, data) = settings
        .cookie
        .map(|cookie| (MAGIC.to_vec(), cookie.to_vec()))
        .unwrap_or_default();
    let (mut handshake, request) = Connect::with_authorization(name, data);
    socket.write_all(&request)?;
    socket.set_nonblocking(false)?;
    let mut input = Startup {
        socket: &socket,
        deadline: std::time::Instant::now() + Duration::from_secs(1),
    };
    loop {
        let n = input.read(handshake.buffer())?;
        require(n > 0)?;
        if handshake.advance(n) {
            let display = handshake.into_setup().map_err(|_| invalid())?;
            return require(usize::from(settings.screen.unwrap_or_default()) < display.roots.len());
        }
    }
}

/// A registered role must run its own renderer. Success requires the exact
/// response and EOF. Do not leave a stuck probe or its helpers running.
pub fn probe(wrapper: &Path, command: &Command, role: Role) -> io::Result<()> {
    let deadline = std::time::Instant::now() + Duration::from_secs(8);
    let (number, mut settings) = settings(command, role)?;
    settings.probe = true;
    let socket = start(wrapper, role, number, settings)?;
    let host = crate::journal::Host::peer(&socket)?;
    let result = ready(
        Startup {
            socket: &socket,
            deadline,
        },
        role,
    );
    if !host.exited(Duration::ZERO).unwrap_or(false) {
        let _ = host.kill();
    }
    result
}

fn ready(input: impl Read, role: Role) -> io::Result<()> {
    let expected = match role {
        Role::Tile => b"sealed\nready\n".as_slice(),
        Role::Journal => b"ready\n",
    };
    let mut bytes = Vec::new();
    input
        .take(expected.len() as u64 + 1)
        .read_to_end(&mut bytes)?;
    require(bytes == expected)
}

fn libraries(cache: &str) -> io::Result<String> {
    let arch = match std::env::consts::ARCH {
        "x86_64" => "x86-64",
        "aarch64" => "AArch64",
        _ => return Err(invalid()),
    };
    let mut libs = format!("{ROOT}/lib");
    for name in [
        "libjpeg.so.8",
        "libxml2.so.2",
        "libmanette-0.2.so.0",
        "libenchant-2.so.2",
        "libatomic.so.1",
    ] {
        if !cache
            .lines()
            .any(|line| line.split_whitespace().next() == Some(name) && line.contains(arch))
        {
            libs.push_str(&format!(":{ROOT}/fallback/{name}"));
        }
    }
    Ok(libs)
}

struct Startup<'a> {
    socket: &'a UnixStream,
    deadline: std::time::Instant,
}
impl Read for Startup<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let left = self
            .deadline
            .saturating_duration_since(std::time::Instant::now());
        if left.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        self.socket.set_read_timeout(Some(left))?;
        self.socket.read(buffer)
    }
}

pub(super) fn launch(socket: UnixStream, number: u8, role: Role, legacy: bool) -> io::Result<()> {
    let settings = Settings::read(Startup {
        socket: &socket,
        deadline: std::time::Instant::now() + Duration::from_secs(2),
    })?;
    require(settings.journal.is_some() == (role == Role::Journal))?;
    socket.set_read_timeout(None)?;
    let mut display = format!(":{number}");
    if let Some(screen) = settings.screen {
        display.push_str(&format!(".{screen}"));
    }
    let cache = Command::new("/usr/sbin/ldconfig")
        .env_clear()
        .arg("-p")
        .stdin(Stdio::null())
        .output()?;
    require(cache.status.success())?;
    let libs = libraries(std::str::from_utf8(&cache.stdout).map_err(|_| invalid())?)?;
    let name = match role {
        Role::Tile => "tile",
        Role::Journal => "journal",
    };
    let mut cmd = Command::new(format!("{ROOT}/bin/{name}"));
    cmd.env_clear()
        .env("LANG", "C.UTF-8")
        .envs(settings.locale)
        .env("PATH", "/usr/bin:/bin")
        .env("DISPLAY", display)
        .env("GDK_BACKEND", "x11")
        .env("WEBKIT_GST_DISABLE_GL_SINK", "1")
        .env("LD_LIBRARY_PATH", libs);
    if let Some(journal) = settings.journal {
        crate::journal::configure(&mut cmd, journal)?;
        if legacy {
            fs::create_dir("/tmp/runtime")?;
            std::os::unix::fs::symlink("/run/solstone-filters", "/tmp/runtime/webkitgtk")?;
            cmd.arg("--private-ipc")
                .env("XDG_RUNTIME_DIR", "/tmp/runtime");
        }
    } else {
        fs::create_dir("/tmp/home")?;
        fs::create_dir("/tmp/runtime")?;
        cmd.env("HOME", "/tmp/home")
            .env("XDG_RUNTIME_DIR", "/tmp/runtime")
            .env("LD_PRELOAD", format!("{ROOT}/tile/libsol_block_primary.so"));
    }
    if settings.probe {
        cmd.arg("--service-probe");
    }
    if let Some(data) = settings.cookie {
        let path = "/tmp/.Xauthority";
        File::create_new(path)?.write_all(&authority(number, &data))?;
        cmd.env("XAUTHORITY", path);
    }
    Err(cmd
        .stdin(OwnedFd::from(socket.try_clone()?))
        .stdout(OwnedFd::from(socket))
        .stderr(Stdio::null())
        .exec())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn probe_needs_the_document_after_the_seal_and_nothing_more() {
        for role in [Role::Journal, Role::Tile] {
            for response in [
                "",
                "sealed\n",
                "refused\n",
                "sealed\nready\n!",
                "ready\nextra",
            ] {
                assert!(ready(response.as_bytes(), role).is_err());
            }
        }
        assert!(ready("ready\n".as_bytes(), Role::Journal).is_ok());
        assert!(ready("sealed\nready\n".as_bytes(), Role::Tile).is_ok());
        assert!(ready("ready\n".as_bytes(), Role::Tile).is_err());
        assert!(ready("sealed\nready\n".as_bytes(), Role::Journal).is_err());
        assert!(ready(&mut io::repeat(1), Role::Journal).is_err());
    }

    #[test]
    fn one_local_screen_and_one_cookie() {
        assert_eq!(display(":1.0").unwrap(), (1, Some(0)));
        assert_eq!(display(":99").unwrap(), (99, None));
        for bad in [":100", ":1.10", ":-1", ":1.", ":../", "elsewhere:1", ":+1"] {
            assert!(display(bad).is_err());
        }
        let mut bytes = authority(0, &[1; 16]);
        assert_eq!(cookie(&bytes, 1).unwrap(), None);
        bytes.extend(authority(1, &[2; 16]));
        assert_eq!(cookie(&bytes, 1).unwrap(), Some([2; 16]));
        assert_eq!(cookie(&bytes, 0).unwrap(), Some([1; 16]));
        bytes.pop();
        assert!(cookie(&bytes, 1).is_err());
    }

    #[test]
    fn settings_frame_is_bounded_and_stops_before_commands() {
        let mut settings = Settings {
            probe: false,
            journal: None,
            screen: Some(9),
            cookie: None,
            locale: BTreeMap::new(),
        };
        let encode = |s: &Settings| {
            let mut v = Vec::new();
            s.write(&mut v).unwrap();
            v
        };
        for bad in [vec![], vec![255, 255], vec![0, 2, 1], vec![0, 1, 1]] {
            assert!(Settings::read(bad.as_slice()).is_err());
        }
        for (k, v) in [
            ("LD_PRELOAD", "test"),
            ("LANG", "/dir"),
            ("GTK_THEME", ".."),
        ] {
            settings.locale = BTreeMap::from([(k.to_string(), v.to_string())]);
            assert!(Settings::read(encode(&settings).as_slice()).is_err());
        }
        settings.locale = BTreeMap::from([("LANG".to_owned(), "C.UTF-8".to_owned())]);
        let mut bytes = encode(&settings);
        assert!(!String::from_utf8_lossy(&bytes).contains("probe"));
        settings.probe = true;
        assert!(Settings::read(encode(&settings).as_slice()).unwrap().probe);
        bytes.extend_from_slice(b"show\n");
        let mut rest = bytes.as_slice();
        assert_eq!(Settings::read(&mut rest).unwrap().screen, Some(9));
        assert_eq!(rest, b"show\n");
    }
}
