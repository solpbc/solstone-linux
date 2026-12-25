// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Keep the bridge address reserved even if the app exits while GTK is stopped.
//! The bridge owns the listener internally. Only duplicate a socket in this
//! process, and check the duplicate itself (descriptor numbers can be reused).
use std::{
    io::{self, IoSlice},
    mem::MaybeUninit,
    net::{Ipv4Addr, TcpListener},
    os::{fd::AsFd, unix::net::UnixStream},
};

use rustix::{
    net::{
        SendAncillaryBuffer, SendAncillaryMessage, SendFlags, sendmsg, sockopt::socket_acceptconn,
    },
    process::{getpid, pidfd_getfd, pidfd_open},
};

pub(super) fn listener(port: u16) -> io::Result<TcpListener> {
    let pid = pidfd_open(getpid(), rustix::process::PidfdFlags::empty())?;
    let address = (Ipv4Addr::LOCALHOST, port).into();
    for entry in std::fs::read_dir("/proc/self/fd")? {
        let entry = entry?;
        let Ok(number) = entry.file_name().to_string_lossy().parse() else {
            continue;
        };
        if !std::fs::read_link(entry.path())
            .is_ok_and(|link| link.as_os_str().as_encoded_bytes().starts_with(b"socket:"))
        {
            continue;
        }
        let Ok(fd) = pidfd_getfd(&pid, number, rustix::process::PidfdGetfdFlags::empty()) else {
            continue;
        };
        if socket_acceptconn(&fd).unwrap_or(false) {
            let candidate = TcpListener::from(fd);
            if candidate.local_addr().ok() == Some(address) {
                return Ok(candidate);
            }
        }
    }
    Err(io::ErrorKind::AddrNotAvailable.into())
}

// Transfer after exec. Neither the shell launcher nor its helper commands
// inherit the listener, and the viewer receives both descriptors close-on-exec.
pub(super) fn reserve(channel: &UnixStream, socket: TcpListener) -> io::Result<UnixStream> {
    let (events, peer) = UnixStream::pair()?;
    events.set_nonblocking(true)?;
    let fds = [socket.as_fd(), peer.as_fd()];
    let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(2))];
    let mut control = SendAncillaryBuffer::new(&mut space);
    if !control.push(SendAncillaryMessage::ScmRights(&fds))
        || sendmsg(
            channel,
            &[IoSlice::new(b"R")],
            &mut control,
            SendFlags::NOSIGNAL,
        )? != 1
    {
        return Err(io::ErrorKind::BrokenPipe.into());
    }
    Ok(events)
}

#[cfg(all(test, feature = "full-tests"))]
mod tests {
    use super::*;

    #[test]
    fn reservation_holds_only_the_chosen_port_until_release() {
        use std::os::fd::AsRawFd;

        let bind = || TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let first = bind();
        let second = bind();
        let address = first.local_addr().unwrap();
        // Another process may immediately claim a released port. Count our
        // references to the original kernel sockets instead of rebinding.
        let identity = |socket: &TcpListener| {
            std::fs::read_link(format!("/proc/self/fd/{}", socket.as_raw_fd())).unwrap()
        };
        let references = |socket: &std::path::Path| {
            std::fs::read_dir("/proc/self/fd")
                .unwrap()
                .filter_map(|entry| std::fs::read_link(entry.ok()?.path()).ok())
                .filter(|link| link == socket)
                .count()
        };
        let chosen = identity(&first);
        let unrelated = identity(&second);
        let guard = listener(address.port()).unwrap();
        assert_eq!(identity(&guard), chosen);
        drop((first, second));
        assert_eq!(references(&unrelated), 0);
        assert_eq!(references(&chosen), 1);
        assert_eq!(
            TcpListener::bind(address).unwrap_err().kind(),
            io::ErrorKind::AddrInUse
        );
        drop(guard);
        assert_eq!(references(&chosen), 0);
        assert_eq!(references(&unrelated), 0);
    }
}
