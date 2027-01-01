// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Shared transfer-activity tracker for splitting active pulsing `syncing` from
//! calm non-pulsing `waiting` across all upload endpoints.
//!
//! Tracks live in-flight upload guards and a 15-second rolling byte window
//! populated strictly on confirmed 2xx/accepted upload completion.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::delivery_record::DeliveryRecord;

pub const TRANSFER_ACTIVITY_WINDOW_SECS: f64 = 15.0;

type ClockFn = Arc<dyn Fn() -> f64 + Send + Sync>;
type WakeFn = Arc<dyn Fn() + Send + Sync>;

#[derive(Clone, Copy, Debug)]
struct TransferSample {
    at_secs: f64,
    bytes: u64,
}

#[derive(Default)]
struct TrackerState {
    in_flight: usize,
    samples: VecDeque<TransferSample>,
    wakers: Vec<WakeFn>,
}

fn wall_now_secs() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// Thread-safe tracker attached to `UploadClient` and `PrivateLinkCapability`
/// across all upload endpoints (media segments, browser pages, terminal
/// segments, Obsidian, screenshots, folders/photos, imports, Takeout Photos
/// `copy`, and Glow parts/finish).
pub struct TransferActivityTracker {
    clock: ClockFn,
    state: Mutex<TrackerState>,
    deliveries: DeliveryRecord,
}

impl Default for TransferActivityTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for TransferActivityTracker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        f.debug_struct("TransferActivityTracker")
            .field("in_flight", &guard.in_flight)
            .field("samples", &guard.samples.len())
            .finish()
    }
}

impl TransferActivityTracker {
    #[must_use]
    pub fn new() -> Self {
        Self {
            clock: Arc::new(wall_now_secs),
            state: Mutex::new(TrackerState::default()),
            deliveries: DeliveryRecord::default(),
        }
    }

    pub(crate) fn with_clock(clock: ClockFn) -> Self {
        Self {
            clock,
            state: Mutex::new(TrackerState::default()),
            deliveries: DeliveryRecord::default(),
        }
    }

    /// Which journal has accepted something; every upload path shares it here.
    pub(crate) fn deliveries(&self) -> &DeliveryRecord {
        &self.deliveries
    }

    /// Register a wake callback invoked when transfer activity transitions on or
    /// records transferred bytes.
    pub fn register_wake(&self, wake: WakeFn) {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        st.wakers.push(wake);
    }

    fn notify_wakers(wakers: &[WakeFn]) {
        for w in wakers {
            w();
        }
    }

    fn prune_locked(st: &mut TrackerState, now: f64) {
        let cutoff = now - TRANSFER_ACTIVITY_WINDOW_SECS;
        while let Some(front) = st.samples.front() {
            if front.at_secs <= cutoff || front.at_secs > now + 60.0 {
                st.samples.pop_front();
            } else {
                break;
            }
        }
    }

    /// Begin an actual payload upload. The returned RAII guard decrements
    /// `in_flight` on drop without recording any bytes unless
    /// `record_confirmed_bytes` is explicitly called on confirmed 2xx/accepted
    /// upload completion.
    #[must_use]
    pub fn begin(self: &Arc<Self>) -> TransferGuard {
        let wakers = {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            st.in_flight = st.in_flight.saturating_add(1);
            if st.in_flight == 1 {
                st.wakers.clone()
            } else {
                Vec::new()
            }
        };
        if !wakers.is_empty() {
            Self::notify_wakers(&wakers);
        }
        TransferGuard {
            tracker: Arc::clone(self),
            recorded: false,
        }
    }

    /// Record confirmed uploaded payload bytes into the 15-second rolling window.
    pub fn record_bytes(&self, bytes: u64) {
        if bytes == 0 {
            return;
        }
        let now = (self.clock)();
        let wakers = {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            Self::prune_locked(&mut st, now);
            st.samples.push_back(TransferSample {
                at_secs: now,
                bytes,
            });
            st.wakers.clone()
        };
        Self::notify_wakers(&wakers);
    }

    /// True while an upload is currently in flight or confirmed upload bytes
    /// were transferred within the last 15 seconds.
    #[must_use]
    pub fn is_active(&self) -> bool {
        let now = (self.clock)();
        self.is_active_at(now)
    }

    #[must_use]
    pub fn is_active_at(&self, now: f64) -> bool {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        Self::prune_locked(&mut st, now);
        st.in_flight > 0 || st.samples.iter().any(|s| s.bytes > 0)
    }

    /// Wall-clock timestamp (`f64` epoch seconds) until which CLI `status` and
    /// persisted `sync_health.json` readers should consider a transfer active.
    #[must_use]
    pub fn active_transfer_until(&self) -> Option<f64> {
        let now = (self.clock)();
        self.active_transfer_until_at(now)
    }

    #[must_use]
    pub fn active_transfer_until_at(&self, now: f64) -> Option<f64> {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        Self::prune_locked(&mut st, now);
        if st.in_flight > 0 {
            return Some(now + TRANSFER_ACTIVITY_WINDOW_SECS);
        }
        st.samples
            .back()
            .map(|s| s.at_secs + TRANSFER_ACTIVITY_WINDOW_SECS)
    }

    #[must_use]
    pub fn in_flight(&self) -> usize {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .in_flight
    }
}

/// RAII in-flight upload guard. Drops `in_flight` even on error or early return.
pub struct TransferGuard {
    tracker: Arc<TransferActivityTracker>,
    recorded: bool,
}

impl TransferGuard {
    /// Record confirmed uploaded bytes on 2xx/accepted completion.
    pub fn record_confirmed_bytes(&mut self, bytes: u64) {
        if !self.recorded {
            self.recorded = true;
            self.tracker.record_bytes(bytes);
        }
    }
}

impl Drop for TransferGuard {
    fn drop(&mut self) {
        let wakers = {
            let mut st = self.tracker.state.lock().unwrap_or_else(|e| e.into_inner());
            st.in_flight = st.in_flight.saturating_sub(1);
            if st.in_flight == 0 {
                st.wakers.clone()
            } else {
                Vec::new()
            }
        };
        if !wakers.is_empty() {
            TransferActivityTracker::notify_wakers(&wakers);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

    fn make_clock(initial: f64) -> (Arc<AtomicU64>, ClockFn) {
        let bits = Arc::new(AtomicU64::new(initial.to_bits()));
        let cloned = Arc::clone(&bits);
        let clock: ClockFn = Arc::new(move || f64::from_bits(cloned.load(Ordering::Acquire)));
        (bits, clock)
    }

    fn set_clock(bits: &AtomicU64, value: f64) {
        bits.store(value.to_bits(), Ordering::Release);
    }

    #[test]
    fn failed_upload_releases_in_flight_and_records_zero_bytes() {
        let (bits, clock) = make_clock(1000.0);
        let tracker = Arc::new(TransferActivityTracker::with_clock(clock));
        assert!(!tracker.is_active());
        assert_eq!(tracker.active_transfer_until(), None);

        {
            let _guard = tracker.begin();
            assert!(tracker.is_active());
            assert_eq!(tracker.in_flight(), 1);
            assert_eq!(tracker.active_transfer_until(), Some(1015.0));
            // Drop without calling record_confirmed_bytes (simulates 413/409/500/transport error).
        }

        assert_eq!(tracker.in_flight(), 0);
        assert!(!tracker.is_active());
        assert_eq!(tracker.active_transfer_until(), None);

        set_clock(&bits, 1005.0);
        assert!(!tracker.is_active());
    }

    #[test]
    fn confirmed_upload_stays_active_for_fifteen_seconds_then_decays() {
        let (bits, clock) = make_clock(2000.0);
        let tracker = Arc::new(TransferActivityTracker::with_clock(clock));
        let wakes = Arc::new(AtomicUsize::new(0));
        let wakes_clone = Arc::clone(&wakes);
        tracker.register_wake(Arc::new(move || {
            wakes_clone.fetch_add(1, Ordering::AcqRel);
        }));

        {
            let mut guard = tracker.begin();
            assert!(tracker.is_active());
            guard.record_confirmed_bytes(4096);
        }

        assert!(wakes.load(Ordering::Acquire) >= 2);
        assert_eq!(tracker.in_flight(), 0);
        assert!(tracker.is_active());
        assert_eq!(tracker.active_transfer_until(), Some(2015.0));

        set_clock(&bits, 2014.9);
        assert!(tracker.is_active());
        assert_eq!(tracker.active_transfer_until(), Some(2015.0));

        set_clock(&bits, 2015.0);
        assert!(!tracker.is_active());
        assert_eq!(tracker.active_transfer_until(), None);
    }
}
