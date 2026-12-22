// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Shared visibility-parked poll driver for GTK4 window background loops.
//!
//! Parks polling when the window is unmapped or minimized, cancels any already-armed
//! timer immediately on `shown: true -> false` so zero timers fire while hidden, wakes
//! immediately on `false -> true` for catch-up, re-hooks `Toplevel::state` if the
//! underlying surface changes across unmap/remap, keeps `first_poll` active for
//! offscreen frame captures, and cleans up on `destroy` without double-removing timers.

use gtk::{glib, prelude::*};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

pub(crate) fn should_emit_visibility_wake(was_shown: bool, shown: bool) -> bool {
    !was_shown && shown
}

pub(crate) fn should_poll_now(first_poll: bool, shown: bool) -> bool {
    first_poll || shown
}

#[derive(Debug, PartialEq, Eq)]
enum VisibilityAction<T> {
    None,
    CancelTimer(Option<T>),
    Remapped { should_wake: bool },
}

#[derive(Debug, PartialEq, Eq)]
enum ArmResult<T> {
    Armed { displaced: Option<T> },
    Rejected(T),
}

/// Pure, display-free state machine backing `PollParkDriver`.
pub(crate) struct PollParkCore<T> {
    shown: bool,
    parked: bool,
    destroyed: bool,
    timer: Option<T>,
}

impl<T> PollParkCore<T> {
    pub(crate) fn new(initial_shown: bool) -> Self {
        Self {
            shown: initial_shown,
            parked: false,
            destroyed: false,
            timer: None,
        }
    }

    #[cfg(test)]
    pub(crate) fn is_shown(&self) -> bool {
        self.shown
    }

    pub(crate) fn is_destroyed(&self) -> bool {
        self.destroyed
    }

    pub(crate) fn set_parked(&mut self, parked: bool) {
        self.parked = parked;
    }

    fn on_visibility_change(&mut self, now_shown: bool) -> VisibilityAction<T> {
        let prev = self.shown;
        self.shown = now_shown;
        if prev && !now_shown {
            VisibilityAction::CancelTimer(self.timer.take())
        } else if should_emit_visibility_wake(prev, now_shown) {
            VisibilityAction::Remapped {
                should_wake: self.parked && !self.destroyed,
            }
        } else {
            VisibilityAction::None
        }
    }

    fn arm_timer(&mut self, timer: T) -> ArmResult<T> {
        if self.destroyed || !self.shown {
            return ArmResult::Rejected(timer);
        }
        ArmResult::Armed {
            displaced: self.timer.replace(timer),
        }
    }

    fn take_timer(&mut self) -> Option<T> {
        self.timer.take()
    }

    fn on_destroy(&mut self) -> Option<T> {
        self.destroyed = true;
        self.timer.take()
    }

    #[cfg(test)]
    fn has_timer(&self) -> bool {
        self.timer.is_some()
    }
}

/// Shared visibility-parked poll driver wired to a GTK4 `ApplicationWindow`.
#[derive(Clone)]
pub(crate) struct PollParkDriver {
    window: gtk::ApplicationWindow,
    core: Rc<RefCell<PollParkCore<glib::SourceId>>>,
    wake: Rc<tokio::sync::Notify>,
    on_remap: Rc<dyn Fn()>,
}

impl PollParkDriver {
    pub(crate) fn attach(
        window: &gtk::ApplicationWindow,
        wake: Rc<tokio::sync::Notify>,
        on_remap: impl Fn() + 'static,
        on_destroy: impl Fn() + 'static,
    ) -> Self {
        let initial_shown = crate::sun_bg::shown(window);
        let core = Rc::new(RefCell::new(PollParkCore::new(initial_shown)));
        let hooked_surface: Rc<RefCell<Option<glib::WeakRef<gtk::gdk::Surface>>>> =
            Rc::new(RefCell::new(None));
        let on_remap: Rc<dyn Fn()> = Rc::new(on_remap);

        let driver = Self {
            window: window.clone(),
            core: Rc::clone(&core),
            wake: Rc::clone(&wake),
            on_remap: Rc::clone(&on_remap),
        };

        let hook_toplevel_visibility = {
            let hooked_surface = Rc::clone(&hooked_surface);
            let driver = driver.clone();
            Rc::new(move |window: &gtk::ApplicationWindow| {
                let Some(surface) = window.surface() else {
                    return;
                };
                let already_hooked = hooked_surface
                    .borrow()
                    .as_ref()
                    .and_then(glib::WeakRef::upgrade)
                    .is_some_and(|prev| prev == surface);
                if already_hooked {
                    return;
                }
                let Ok(toplevel) = surface.clone().downcast::<gtk::gdk::Toplevel>() else {
                    return;
                };
                *hooked_surface.borrow_mut() = Some(surface.downgrade());
                let driver = driver.clone();
                toplevel.connect_state_notify(move |_| {
                    let _ = driver.sync_visibility();
                });
            })
        };

        hook_toplevel_visibility(window);
        {
            let hook_toplevel_visibility = Rc::clone(&hook_toplevel_visibility);
            let driver = driver.clone();
            window.connect_map(move |window| {
                hook_toplevel_visibility(window);
                let _ = driver.sync_visibility();
            });
        }
        {
            let driver = driver.clone();
            window.connect_unmap(move |_| {
                let _ = driver.sync_visibility();
            });
        }
        {
            let core = Rc::clone(&core);
            let wake = Rc::clone(&wake);
            window.connect_destroy(move |_| {
                let timer = core.borrow_mut().on_destroy();
                on_destroy();
                if let Some(id) = timer {
                    id.remove();
                }
                wake.notify_one();
            });
        }

        driver
    }

    pub(crate) fn is_destroyed(&self) -> bool {
        self.core.borrow().is_destroyed()
    }

    pub(crate) fn sync_visibility(&self) -> bool {
        let now_shown = crate::sun_bg::shown(&self.window);
        let action = self.core.borrow_mut().on_visibility_change(now_shown);
        match action {
            VisibilityAction::None => {}
            VisibilityAction::CancelTimer(timer) => {
                if let Some(id) = timer {
                    id.remove();
                }
            }
            VisibilityAction::Remapped { should_wake } => {
                (self.on_remap)();
                if should_wake {
                    self.wake.notify_one();
                }
            }
        }
        now_shown
    }

    /// Parks until the window becomes visible (or is destroyed), except when `first_poll`
    /// is true (preserving offscreen frame capture). Returns `false` if destroyed.
    pub(crate) async fn wait_until_pollable(&self, first_poll: bool) -> bool {
        if self.is_destroyed() {
            return false;
        }
        if !should_poll_now(first_poll, self.sync_visibility()) {
            while !self.sync_visibility() {
                if self.is_destroyed() {
                    return false;
                }
                self.core.borrow_mut().set_parked(true);
                self.wake.notified().await;
                self.core.borrow_mut().set_parked(false);
            }
            if self.is_destroyed() {
                return false;
            }
        }
        true
    }

    /// Waits for `delay` while visible, or parks indefinitely with zero timers armed if
    /// hidden/minimized. Wakes immediately on external `wake` notifications, remap, or destroy.
    /// Returns `false` if destroyed.
    pub(crate) async fn wait_next(&self, delay: Duration) -> bool {
        if self.is_destroyed() {
            return false;
        }
        if !self.sync_visibility() {
            return true;
        }
        let wake_timer = Rc::clone(&self.wake);
        let core_timer = Rc::clone(&self.core);
        let fired = Rc::new(Cell::new(false));
        let fired_cb = Rc::clone(&fired);
        let id = glib::timeout_add_local_once(delay, move || {
            fired_cb.set(true);
            let _ = core_timer.borrow_mut().take_timer();
            wake_timer.notify_one();
        });
        match self.core.borrow_mut().arm_timer(id) {
            ArmResult::Rejected(rejected) => {
                rejected.remove();
                return !self.is_destroyed();
            }
            ArmResult::Armed { displaced } => {
                if let Some(old) = displaced {
                    old.remove();
                }
            }
        }
        self.core.borrow_mut().set_parked(true);
        self.wake.notified().await;
        self.core.borrow_mut().set_parked(false);
        if let Some(pending) = self.core.borrow_mut().take_timer()
            && !fired.get()
        {
            pending.remove();
        }
        !self.is_destroyed()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, PartialEq, Eq)]
    struct FakeTimer(u32);

    #[test]
    fn poll_park_core_cancels_armed_timer_on_hide_wakes_on_remap_and_guards_destroy() {
        assert!(!should_emit_visibility_wake(false, false));
        assert!(should_emit_visibility_wake(false, true));
        assert!(!should_emit_visibility_wake(true, true));
        assert!(!should_emit_visibility_wake(true, false));

        // first_poll runs even when initially unmapped (offscreen SOLSTONE_FRAME_PNG).
        assert!(should_poll_now(true, false));
        assert!(should_poll_now(true, true));
        assert!(!should_poll_now(false, false));
        assert!(should_poll_now(false, true));

        // Visible with armed timer -> hiding immediately cancels the armed timer (0 timers armed).
        let mut core = PollParkCore::new(true);
        core.set_parked(true);
        assert_eq!(
            core.arm_timer(FakeTimer(1)),
            ArmResult::Armed { displaced: None }
        );
        assert!(core.has_timer());

        assert_eq!(
            core.on_visibility_change(false),
            VisibilityAction::CancelTimer(Some(FakeTimer(1)))
        );
        assert!(!core.has_timer());
        assert!(!core.is_shown());

        // Arming a timer while hidden refuses immediately so zero timers sit armed while hidden.
        assert_eq!(
            core.arm_timer(FakeTimer(2)),
            ArmResult::Rejected(FakeTimer(2))
        );
        assert!(!core.has_timer());

        // Remap while parked emits an immediate wake.
        assert_eq!(
            core.on_visibility_change(true),
            VisibilityAction::Remapped { should_wake: true }
        );
        assert!(core.is_shown());

        // Remap while not parked (mid-await) still reports Remapped so callers can invalidate
        // caches, without sending a spurious wake.
        assert_eq!(
            core.on_visibility_change(false),
            VisibilityAction::CancelTimer(None)
        );
        core.set_parked(false);
        assert_eq!(
            core.on_visibility_change(true),
            VisibilityAction::Remapped { should_wake: false }
        );

        // Destroy takes the timer once (preventing double-remove) and rejects subsequent timers.
        assert_eq!(
            core.arm_timer(FakeTimer(3)),
            ArmResult::Armed { displaced: None }
        );
        assert_eq!(
            core.arm_timer(FakeTimer(4)),
            ArmResult::Armed {
                displaced: Some(FakeTimer(3))
            }
        );
        assert_eq!(core.on_destroy(), Some(FakeTimer(4)));
        assert!(core.is_destroyed());
        assert!(!core.has_timer());
        assert_eq!(core.on_destroy(), None);
        assert_eq!(core.take_timer(), None);
        assert_eq!(
            core.arm_timer(FakeTimer(5)),
            ArmResult::Rejected(FakeTimer(5))
        );
        assert_eq!(
            core.on_visibility_change(false),
            VisibilityAction::CancelTimer(None)
        );
        assert_eq!(
            core.on_visibility_change(true),
            VisibilityAction::Remapped { should_wake: false }
        );
    }
}
