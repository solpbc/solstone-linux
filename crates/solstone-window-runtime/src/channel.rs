// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The control socket is created only by the unprivileged window host.
//! The system service never receives an application descriptor or command.

use super::{invalid, require};
use rustix::event::{PollFd, PollFlags, poll};
use rustix::net::{
    self, AddressFamily, RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags, ReturnFlags,
    SendAncillaryBuffer, SendAncillaryMessage, SendFlags, SocketAddrUnix, SocketFlags, SocketType,
    sockopt,
};
use rustix::process::getuid;
use std::io::{self, IoSlice, IoSliceMut, Write};
use std::mem::MaybeUninit;
use std::net::Shutdown;
use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Role {
    Journal,
    Tile,
}

impl Role {
    /// This is a routing hint. The connection must still verify its peer and
    /// the service must authorize this account and the signed runtime.
    pub fn registered(self) -> bool {
        use std::os::unix::fs::{FileTypeExt, MetadataExt};
        let uid = getuid().as_raw();
        uid >= 1000
            && self.endpoint(uid).symlink_metadata().is_ok_and(|m| {
                m.file_type().is_socket() && m.uid() == uid && m.mode() & 0o7777 == 0o600
            })
    }

    pub fn endpoint(self, uid: u32) -> PathBuf {
        let name = match self {
            Self::Journal => "journal",
            Self::Tile => "tile",
        };
        format!("/run/solstone-windows/{uid}-{name}.sock").into()
    }
}

pub(crate) fn peer(socket: &UnixStream, uid: u32) -> io::Result<()> {
    // In a descendant PID namespace the kernel reports the outside
    // peer's pid as zero. Keep it a raw pid_t. Only uid is authoritative.
    let credentials =
        nix::sys::socket::getsockopt(socket, nix::sys::socket::sockopt::PeerCredentials)
            .map_err(|e| io::Error::from_raw_os_error(e as i32))?;
    require(
        sockopt::socket_domain(socket)? == AddressFamily::UNIX
            && sockopt::socket_type(socket)? == SocketType::STREAM
            && !sockopt::socket_acceptconn(socket)?
            && credentials.uid() == uid,
    )?;
    socket.peer_addr()?;
    Ok(())
}

struct Transfer {
    socket: UnixStream,
    deadline: Instant,
}

impl Transfer {
    fn wait(&self, flags: PollFlags) -> io::Result<()> {
        let timeout = || io::Error::from(io::ErrorKind::TimedOut);
        let left = self
            .deadline
            .checked_duration_since(Instant::now())
            .ok_or_else(timeout)?;
        let mut fds = [PollFd::new(&self.socket, flags)];
        if poll(&mut fds, Some(&left.try_into().map_err(|_| invalid())?))? == 0 {
            return Err(timeout());
        }
        Ok(())
    }

    fn reply(self, uid: u32) -> io::Result<UnixStream> {
        self.socket.shutdown(Shutdown::Write)?;
        self.wait(PollFlags::IN)?;
        let mut data = [0; 2];
        let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
        let mut control = RecvAncillaryBuffer::new(&mut space);
        let reply = net::recvmsg(
            &self.socket,
            &mut [IoSliceMut::new(&mut data)],
            &mut control,
            RecvFlags::CMSG_CLOEXEC,
        )?;
        require(
            reply.bytes == 1
                && data[0] == b'W'
                && !reply
                    .flags
                    .intersects(ReturnFlags::CTRUNC | ReturnFlags::TRUNC),
        )?;
        let mut messages = control.drain();
        let Some(RecvAncillaryMessage::ScmRights(mut rights)) = messages.next() else {
            return Err(invalid());
        };
        let socket = UnixStream::from(rights.next().ok_or_else(invalid)?);
        require(rights.next().is_none() && messages.next().is_none())?;
        peer(&socket, uid)?;
        Ok(socket)
    }
}

impl Write for Transfer {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.wait(PollFlags::OUT)?;
        self.socket.write(buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// A returned channel transports the existing window protocol. The caller
/// must still wait for the window to confirm its isolation before use.
pub(super) fn request(wrapper: &Path, role: Role, display: u8) -> io::Result<UnixStream> {
    let uid = getuid().as_raw();
    require(uid != 0)?;
    let deadline = Instant::now() + Duration::from_secs(6);
    let fd = net::socket_with(
        AddressFamily::UNIX,
        SocketType::STREAM,
        SocketFlags::CLOEXEC | SocketFlags::NONBLOCK,
        None,
    )?;
    net::connect(&fd, &SocketAddrUnix::new(role.endpoint(uid))?)?;
    let socket = UnixStream::from(fd);
    peer(&socket, 0)?;
    let mut transfer = Transfer { socket, deadline };
    require(display < 100)?;
    transfer.write_all(&[display])?;
    let generation = super::send(wrapper, &mut transfer)?;
    let window = transfer.reply(uid)?;
    // Before settings or journal data, including on a hidden readiness probe.
    super::generation::record(generation, deadline)
        .map_err(|e| io::Error::other(AccountState(e)))?;
    Ok(window)
}

// An incomplete install can be repaired. A busy or damaged local floor
// cannot, even if the system also lacks a completion marker.
#[derive(Debug)]
struct AccountState(io::Error);
impl std::fmt::Display for AccountState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}
impl std::error::Error for AccountState {}
pub fn account_state_error(error: &io::Error) -> bool {
    error.get_ref().is_some_and(|e| e.is::<AccountState>())
}

/// Run after dropping privilege and closing all setup descriptors. Only this
/// process retains the window end. The caller receives a close-on-exec peer.
pub fn handoff(transport: UnixStream) -> io::Result<UnixStream> {
    let uid = getuid().as_raw();
    require(uid != 0)?;
    peer(&transport, uid)?;
    pass(&transport)
}

fn pass(transport: &UnixStream) -> io::Result<UnixStream> {
    let (window, app) = UnixStream::pair()?;
    let fds = [app.as_fd()];
    let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
    let mut control = SendAncillaryBuffer::new(&mut space);
    require(control.push(SendAncillaryMessage::ScmRights(&fds)))?;
    require(
        net::sendmsg(
            transport,
            &[IoSlice::new(b"W")],
            &mut control,
            SendFlags::NOSIGNAL | SendFlags::DONTWAIT,
        )? == 1,
    )?;
    Ok(window)
}

#[cfg(all(test, feature = "full-tests"))]
mod tests {
    use super::*;
    use std::io::Read;

    fn pair() -> (Transfer, UnixStream) {
        let (socket, server) = UnixStream::pair().unwrap();
        socket.set_nonblocking(true).unwrap();
        (
            Transfer {
                socket,
                deadline: Instant::now() + Duration::from_secs(2),
            },
            server,
        )
    }

    #[test]
    fn return_one_private_connected_window() {
        let (transfer, server) = pair();
        let uid = getuid().as_raw();
        assert!(peer(&server, uid + 1).is_err());
        let mut host = pass(&server).unwrap();
        let mut channel = transfer.reply(uid).unwrap();
        drop(server);
        channel.write_all(b"ping").unwrap();
        let mut bytes = [0; 4];
        host.read_exact(&mut bytes).unwrap();
        assert_eq!(&bytes, b"ping");
        assert!(
            rustix::io::fcntl_getfd(&channel)
                .unwrap()
                .contains(rustix::io::FdFlags::CLOEXEC)
        );
    }

    #[test]
    fn closure_plain_text_and_extra_descriptors_never_admit() {
        let uid = getuid().as_raw();
        for text in [b"".as_slice(), b"W", b"ok"] {
            let (transfer, mut server) = pair();
            server.write_all(text).unwrap();
            drop(server);
            assert!(transfer.reply(uid).is_err());
        }
        for (text, count) in [(b"W".as_slice(), 2), (b"?", 1), (b"W!", 1), (b"W", 3)] {
            let (transfer, server) = pair();
            let (peer, _) = UnixStream::pair().unwrap();
            let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(3))];
            let mut c = SendAncillaryBuffer::new(&mut space);
            let fds = [peer.as_fd(); 3];
            assert!(c.push(SendAncillaryMessage::ScmRights(&fds[..count])));
            net::sendmsg(&server, &[IoSlice::new(text)], &mut c, SendFlags::NOSIGNAL).unwrap();
            assert!(transfer.reply(uid).is_err());
        }
    }

    #[test]
    fn socket_deadline_covers_both_directions() {
        let (mut client, _server) = pair();
        client.deadline = Instant::now() + Duration::from_millis(60);
        let err = client.write_all(&vec![0; 8 * 1024 * 1024]).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::TimedOut);
        let (mut client, _server) = pair();
        client.deadline = Instant::now() + Duration::from_millis(60);
        assert_eq!(
            client.reply(getuid().as_raw()).unwrap_err().kind(),
            io::ErrorKind::TimedOut
        );
    }
}
