// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Notice history for the paired journal: settings card projection, local
//! alert persistence, a single shared session D-Bus notifier, history click
//! coordination, and the event-driven subscriber over `solstone-notice-presentation`.

mod click;
mod dbus;
mod engine;
mod store;
#[cfg(test)]
mod tests;

use solstone_notice_presentation::protocol::{OpenPath, parse_open_path};

pub(crate) use click::NoticesHandle;
pub(crate) use engine::{NoticesInputs, start};

pub const NOTICE_HISTORY_ROW: &str = "notice-history";
pub const NOTICE_ALERTS_ROW: &str = "notice-alerts";
pub const NOTICE_HISTORY_STATUS: &str = "notice-history-status";

pub const COPY_OFFLINE: &str = "linux.copy.notreachingyourjournalrightnow";
pub const COPY_UNSUPPORTED: &str = "linux.copy.noticeunsupported";
pub const COPY_API_ONLY: &str = "linux.copy.noticeapionly";
pub const COPY_LOCKED: &str = "linux.copy.noticelocked";
pub const COPY_DENIED: &str = "linux.copy.noticedenied";

pub(crate) const HISTORY_PATH: &str = "/app/notifications/";

/// Where the settings switch sits after the owner moves it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AlertSwitch {
    pub active: bool,
    pub show_off_label: bool,
    pub save_failed: bool,
}

pub fn alert_switch_after_write(saved: bool, requested: bool, wrote: bool) -> AlertSwitch {
    let active = if wrote { requested } else { saved };
    AlertSwitch {
        active,
        show_off_label: !active,
        save_failed: !wrote,
    }
}

/// Which lines the settings card shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeDesk {
    Desktop { service: bool },
    Headless,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoticeCardLines {
    pub show_on: bool,
    pub show_off: bool,
    pub show_portal: bool,
    pub show_unavailable: bool,
    pub show_headless: bool,
    pub switch_sensitive: bool,
}

pub fn notice_desk(display: bool, service: bool) -> NoticeDesk {
    if display {
        NoticeDesk::Desktop { service }
    } else {
        NoticeDesk::Headless
    }
}

pub fn notification_service_present(has_owner: bool, activatable: bool) -> bool {
    has_owner || activatable
}

pub fn notice_card_lines(alerts_on: bool, desk: NoticeDesk) -> NoticeCardLines {
    match desk {
        NoticeDesk::Headless => NoticeCardLines {
            show_on: false,
            show_off: false,
            show_portal: false,
            show_unavailable: false,
            show_headless: true,
            switch_sensitive: false,
        },
        NoticeDesk::Desktop { service: false } => NoticeCardLines {
            show_on: false,
            show_off: false,
            show_portal: false,
            show_unavailable: true,
            show_headless: false,
            switch_sensitive: false,
        },
        NoticeDesk::Desktop { service: true } => NoticeCardLines {
            show_on: alerts_on,
            show_off: !alerts_on,
            show_portal: alerts_on,
            show_unavailable: false,
            show_headless: false,
            switch_sensitive: true,
        },
    }
}

/// Exact notification history routes accepted for browser opens.
pub fn valid_notice_history_path(path: &str) -> bool {
    match parse_open_path(path) {
        OpenPath::HistoryList => path == HISTORY_PATH,
        OpenPath::Notice(_) => true,
        OpenPath::Legacy(_) | OpenPath::Rejected => false,
    }
}
