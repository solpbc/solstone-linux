// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use std::time::{Duration, Instant};

use x11rb::{
    connection::Connection,
    protocol::{
        dpms::{self, DPMSMode},
        screensaver,
        xproto::ConnectionExt as _,
    },
    rust_connection::RustConnection,
};

use super::{BackendOutcome, DpmsPower, XActivityOps};

/// How long to wait before retrying a failed X11 connect on the same `(epoch, display)`.
pub const RECONNECT_BACKOFF: Duration = Duration::from_secs(30);

fn map_dpms_mode(mode: DPMSMode) -> Result<DpmsPower, String> {
    match mode {
        DPMSMode::ON => Ok(DpmsPower::On),
        DPMSMode::STANDBY => Ok(DpmsPower::Standby),
        DPMSMode::SUSPEND => Ok(DpmsPower::Suspend),
        DPMSMode::OFF => Ok(DpmsPower::Off),
        _ => Err("unknown DPMS power level".into()),
    }
}

struct Follow<C> {
    connection: Option<C>,
    epoch: Option<u64>,
    display: Option<String>,
    retry_after: Option<Instant>,
}

impl<C> Follow<C> {
    fn new(connection: Option<C>) -> Self {
        Self {
            connection,
            epoch: None,
            display: None,
            retry_after: None,
        }
    }

    fn retarget_with(
        &mut self,
        epoch: u64,
        display: Option<&str>,
        now: Instant,
        connect: impl FnOnce(&str) -> Option<C>,
    ) {
        if self.epoch == Some(epoch) && self.display.as_deref() == display {
            if self.connection.is_some() || display.is_none() {
                return;
            }
            if self.retry_after.is_some_and(|at| now < at) {
                return;
            }
        }
        // Drop any old connection whenever epoch or display changes, or before retry.
        self.connection = None;
        self.epoch = Some(epoch);
        self.display = display.map(str::to_owned);
        if let Some(display) = display {
            self.connection = connect(display);
            self.retry_after = if self.connection.is_some() {
                None
            } else {
                Some(now + RECONNECT_BACKOFF)
            };
        } else {
            self.retry_after = None;
        }
    }
}

pub struct NativeX11 {
    follow: Follow<(RustConnection, usize)>,
}

impl Default for NativeX11 {
    fn default() -> Self {
        Self::new()
    }
}

impl NativeX11 {
    pub fn new() -> Self {
        Self {
            follow: Follow::new(x11rb::connect(None).ok()),
        }
    }

    /// No connection until [`Self::retarget`] names a display.
    pub fn unconnected() -> Self {
        Self {
            follow: Follow::new(None),
        }
    }

    /// Follows the captured session's display. Reconnects when the session or
    /// display changes, and backs off after a failed connect on the same target.
    pub fn retarget(&mut self, epoch: u64, display: Option<&str>) {
        self.follow
            .retarget_with(epoch, display, Instant::now(), |target| {
                let display = target.to_owned();
                crate::desktop_session::within(
                    crate::desktop_session::X_CONNECT_TIMEOUT,
                    move || x11rb::connect(Some(&display)).ok(),
                )
                .flatten()
            });
    }

    fn power_level(&self) -> BackendOutcome<DPMSMode> {
        let Some((connection, _)) = &self.follow.connection else {
            return BackendOutcome::Absent;
        };
        match connection.query_extension(b"DPMS") {
            Ok(cookie) => match cookie.reply() {
                Ok(reply) if !reply.present => return BackendOutcome::Absent,
                Ok(_) => {}
                Err(error) => return BackendOutcome::Broken(error.to_string()),
            },
            Err(error) => return BackendOutcome::Broken(error.to_string()),
        }
        match dpms::info(connection) {
            Ok(cookie) => match cookie.reply() {
                Ok(reply) if reply.state => BackendOutcome::Available(reply.power_level),
                Ok(_) => BackendOutcome::Available(DPMSMode::ON),
                Err(error) => BackendOutcome::Broken(error.to_string()),
            },
            Err(error) => BackendOutcome::Broken(error.to_string()),
        }
    }

    fn idle_ms(&self) -> BackendOutcome<u64> {
        let Some((connection, screen)) = &self.follow.connection else {
            return BackendOutcome::Absent;
        };
        match connection.query_extension(b"MIT-SCREEN-SAVER") {
            Ok(cookie) => match cookie.reply() {
                Ok(reply) if !reply.present => return BackendOutcome::Absent,
                Ok(_) => {}
                Err(error) => return BackendOutcome::Broken(error.to_string()),
            },
            Err(error) => return BackendOutcome::Broken(error.to_string()),
        }
        let root = connection.setup().roots[*screen].root;
        match screensaver::query_info(connection, root) {
            Ok(cookie) => match cookie.reply() {
                Ok(reply) => BackendOutcome::Available(u64::from(reply.ms_since_user_input)),
                Err(error) => BackendOutcome::Broken(error.to_string()),
            },
            Err(error) => BackendOutcome::Broken(error.to_string()),
        }
    }
}

impl XActivityOps for NativeX11 {
    fn dpms_state(&mut self) -> BackendOutcome<DpmsPower> {
        match self.power_level() {
            BackendOutcome::Available(mode) => match map_dpms_mode(mode) {
                Ok(power) => BackendOutcome::Available(power),
                Err(error) => BackendOutcome::Broken(error),
            },
            BackendOutcome::Absent => BackendOutcome::Absent,
            BackendOutcome::Broken(error) => BackendOutcome::Broken(error),
        }
    }

    fn screensaver_idle_ms(&mut self) -> BackendOutcome<u64> {
        self.idle_ms()
    }

    fn dpms_available(&mut self) -> bool {
        self.extension_available(b"DPMS")
    }

    fn screensaver_available(&mut self) -> bool {
        self.extension_available(b"MIT-SCREEN-SAVER")
    }
}

impl NativeX11 {
    fn extension_available(&self, name: &[u8]) -> bool {
        let Some((connection, _)) = &self.follow.connection else {
            return false;
        };
        connection
            .query_extension(name)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .is_some_and(|reply| reply.present)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dpms_behavior_mapping_supersedes_xset_parser() {
        // tests/test_activity.py::TestIsDpmsActive::test_monitor_on_returns_false
        assert_eq!(map_dpms_mode(DPMSMode::ON), Ok(DpmsPower::On));
        // tests/test_activity.py::TestIsDpmsActive::test_monitor_standby_returns_true
        assert_eq!(map_dpms_mode(DPMSMode::STANDBY), Ok(DpmsPower::Standby));
        // No 1:1 Python ancestor: xset suite omitted Suspend; protocol behavior pins it true.
        assert_eq!(map_dpms_mode(DPMSMode::SUSPEND), Ok(DpmsPower::Suspend));
        // tests/test_activity.py::TestIsDpmsActive::test_monitor_off_returns_true
        assert_eq!(map_dpms_mode(DPMSMode::OFF), Ok(DpmsPower::Off));
    }

    #[test]
    fn retarget_backs_off_failed_connects_and_handles_connected_transitions() {
        let mut follow: Follow<String> = Follow::new(None);
        let t0 = Instant::now();
        let mut attempts = Vec::new();

        // Failed connect on (epoch=1, ":0") backs off for RECONNECT_BACKOFF.
        follow.retarget_with(1, Some(":0"), t0, |d| {
            attempts.push(d.to_owned());
            None
        });
        assert_eq!(attempts, vec![":0"]);
        follow.retarget_with(1, Some(":0"), t0 + Duration::from_secs(5), |d| {
            attempts.push(d.to_owned());
            None
        });
        follow.retarget_with(1, Some(":0"), t0 + Duration::from_secs(29), |d| {
            attempts.push(d.to_owned());
            None
        });
        assert_eq!(attempts.len(), 1);

        // At >= 30 s, retries the same (epoch, display).
        follow.retarget_with(1, Some(":0"), t0 + RECONNECT_BACKOFF, |d| {
            attempts.push(d.to_owned());
            None
        });
        assert_eq!(attempts.len(), 2);

        // Changing display retries immediately without waiting for backoff.
        follow.retarget_with(
            1,
            Some(":1"),
            t0 + RECONNECT_BACKOFF + Duration::from_secs(1),
            |d| {
                attempts.push(d.to_owned());
                None
            },
        );
        assert_eq!(attempts, vec![":0", ":0", ":1"]);

        // Changing epoch retries immediately even for the same display.
        follow.retarget_with(
            2,
            Some(":1"),
            t0 + RECONNECT_BACKOFF + Duration::from_secs(2),
            |d| {
                attempts.push(d.to_owned());
                Some(d.to_owned())
            },
        );
        assert_eq!(attempts.len(), 4);
        assert_eq!(follow.connection.as_deref(), Some(":1"));

        // Connected to (epoch=2, ":1"): same target is a no-op.
        follow.retarget_with(
            2,
            Some(":1"),
            t0 + RECONNECT_BACKOFF + Duration::from_secs(3),
            |d| {
                attempts.push(d.to_owned());
                Some(d.to_owned())
            },
        );
        assert_eq!(attempts.len(), 4);

        // Connected to (epoch=2, ":1"): retarget(2, Some(":0")) drops old and connects immediately.
        follow.retarget_with(
            2,
            Some(":0"),
            t0 + RECONNECT_BACKOFF + Duration::from_secs(4),
            |d| {
                attempts.push(d.to_owned());
                Some(d.to_owned())
            },
        );
        assert_eq!(attempts.len(), 5);
        assert_eq!(follow.connection.as_deref(), Some(":0"));

        // Connected to (epoch=2, ":0"): retarget(2, None) drops connection without arming backoff.
        follow.retarget_with(
            2,
            None,
            t0 + RECONNECT_BACKOFF + Duration::from_secs(5),
            |d| {
                attempts.push(d.to_owned());
                Some(d.to_owned())
            },
        );
        assert_eq!(follow.connection, None);
        assert_eq!(follow.retry_after, None);

        // Subsequent retarget(2, Some(":0")) connects immediately.
        follow.retarget_with(
            2,
            Some(":0"),
            t0 + RECONNECT_BACKOFF + Duration::from_secs(6),
            |d| {
                attempts.push(d.to_owned());
                Some(d.to_owned())
            },
        );
        assert_eq!(attempts.len(), 6);
        assert_eq!(follow.connection.as_deref(), Some(":0"));
    }
}
