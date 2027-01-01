// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

pub mod about;
pub mod activity;
pub mod activity_address;
pub mod activity_helper_install;
pub mod activity_helpers;
pub mod activity_live;
pub mod activity_prefs;
pub mod activity_source;
pub mod activity_writer;
mod agent_sessions;
pub mod audio;
pub mod auth_broker;
pub mod automatic;
pub mod bounded_process;
pub mod browser;
pub mod browser_launch;
pub mod capture_stats;
pub mod chunking;
pub mod cli;
pub mod clipboard;
pub mod config;
pub mod control_request;
pub mod copy;
pub mod dbus_client;
pub mod dbus_service;
mod delivery_record;
pub mod desktop_component;
pub mod desktop_session;
pub mod doctor;
pub mod encoding;
pub mod export_transfer;
pub mod folders;
#[cfg(feature = "glow")]
pub mod glow;
pub mod held_social_join;
pub mod import;
mod import_discovery;
pub mod journal_link;
mod journal_mark;
mod journal_origin;
mod journal_viewer;
pub mod local_journal;
mod local_time;
mod mark_cache;
pub mod matching;
mod network_watch;
pub mod night_sky;
pub mod notices;
pub mod observer;
pub mod obsidian;
pub mod panel_icon;
pub mod pause_hold;
pub mod pending_link;
pub mod pipeline;
pub mod positions;
mod private_file;
mod private_link;
#[cfg(feature = "spl2")]
pub use private_link::direct as spl2;
pub use private_link::takeout_photos::PhotosLink;
mod private_link_access;
mod private_link_metadata;
mod private_link_optional;
pub mod recovery;
pub mod restore_token;
pub mod rotation;
pub mod run;
pub mod screenshots;
pub mod segment;
pub mod service;
pub mod session_env;
pub mod shared_sources;
mod shell;
pub mod shell_model;
mod sleep_inhibit;
pub mod source_intake;
pub mod sources;
pub mod sources_catalog;
pub mod streams;
pub mod subscription;
pub mod sun_arc;
pub mod support;
pub mod sync;
pub mod sync_health;
pub mod takeout_photos_model;
pub mod terminal;
pub mod tile_view;
pub mod tiles;
pub mod transfer_activity;
pub mod tray;
pub mod tray_model;
pub mod upload;
pub mod video;
pub mod window_control;
mod windows;

#[cfg(test)]
mod blocking_dbus_policy_tests;
#[cfg(test)]
mod docs_policy_tests;
#[cfg(test)]
mod linked_authority_policy_tests;
#[cfg(test)]
mod observer_contract_tests;
#[cfg(test)]
mod policy_test_support;
#[cfg(test)]
mod private_link_test_peer;
#[cfg(test)]
mod release_installer_tests;
#[cfg(test)]
mod release_rail_tests;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod toolchain_policy_tests;
#[cfg(test)]
mod unsafe_policy_tests;

#[cfg(test)]
mod about_tests;
