// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

mod add_more_page;
mod agent_sessions_page;
mod controller;
mod convert;
mod copy_map;
mod dbus_session;
mod deck;
mod folders_page;
mod format;
mod import_page;
mod journal_setup;
mod logs;
mod mark_card;
mod night;
mod poll_park;
#[cfg(feature = "pseudo-locale")]
mod pseudo_dump;
mod screenshots_page;
mod sun_bg;
mod takeout_photos;
mod ui;
mod welcome;
mod window_keys;

use gtk::gio::prelude::*;

use solstone_linux::config::ConfigPaths;

// A desktop launch can inherit a different XDG_CONFIG_HOME from the
// service. Use the service's settings for both initial paint and refresh.
static WINDOW_PATHS: std::sync::RwLock<ConfigPaths> = std::sync::RwLock::new(ConfigPaths {
    base_dir: None,
    config_dir: None,
});

fn window_paths() -> ConfigPaths {
    WINDOW_PATHS.read().unwrap().clone()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    // The running app converts a screenshot or HEIC/HEIF photo the journal
    // doesn't take directly through here, with the desktop's own imaging. No window opens.
    if args.get(1).map(String::as_str) == Some(solstone_linux::screenshots::CONVERT_ARG) {
        std::process::exit(convert::run(&args[2..]));
    }
    if args.get(1).map(String::as_str) == Some(solstone_linux::import::CONVERT_PHOTO_ARG) {
        std::process::exit(convert::run_photo(&args[2..]));
    }
    if args.get(1).map(String::as_str) == Some(solstone_linux::folders::PREPARE_PHOTO_PREVIEW_ARG) {
        std::process::exit(convert::run_photo_preview(&args[2..]));
    }
    #[cfg(feature = "pseudo-locale")]
    if args.iter().any(|arg| arg == "--pseudo-models") {
        std::process::exit(pseudo_dump::dump_models());
    }

    // Comfortaa is the display face for names and headings. Fontconfig reads
    // this directory on its own; the process does not set an environment variable.
    install_display_face();

    if args.iter().any(|arg| arg == "--version" || arg == "-V") {
        println!("solstone-linux-window {}", env!("CARGO_PKG_VERSION"));
        return;
    }

    if gtk::major_version() < 4 || (gtk::major_version() == 4 && gtk::minor_version() < 6) {
        std::process::exit(78);
    }

    if let Ok(path) = std::env::var("SOLSTONE_FRAME_PNG")
        && !path.is_empty()
    {
        match std::fs::write(format!("{path}.txt"), "main\n") {
            Ok(()) => eprintln!("frame-file armed"),
            Err(error) => eprintln!("frame-file note: {error}"),
        }
    }

    if let Ok(paths) = solstone_linux::terminal::control::window_paths() {
        *WINDOW_PATHS.write().unwrap() = paths;
    }
    let runtime = build_window_runtime().unwrap_or_else(|error| {
        eprintln!("{error}");
        std::process::exit(70);
    });
    let _runtime_context = runtime.enter();

    // GTK reads the desktop's focus token as it starts. A second launch hands over
    // before that, and without the token the open window can't come to the front.
    let _ = gtk::init();
    // A second launch hands its arguments to the window already open, so the panel's
    // "open settings" can bring that window to its settings tab.
    let app = gtk::Application::builder()
        .application_id("org.solpbc.solstone.Window")
        .flags(gtk::gio::ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();

    app.connect_startup(|_| {
        gtk::Widget::set_default_direction(if solstone_i18n::right_to_left() {
            gtk::TextDirection::Rtl
        } else {
            gtk::TextDirection::Ltr
        });
    });
    app.connect_activate(ui::build_ui);
    app.connect_command_line(|app, command_line| {
        app.activate();
        let args = command_line.arguments();
        let source_tile = args.windows(2).skip(1).find_map(|pair| {
            (pair[0].to_str() == Some(solstone_linux::cli::WINDOW_SOURCE_ARG))
                .then(|| pair[1].to_str())
                .flatten()
                .and_then(solstone_linux::shell_model::TileId::from_slug)
        });
        if args
            .iter()
            .skip(1)
            .any(|arg| arg.to_str() == Some(solstone_linux::cli::WINDOW_JOURNAL_ARG))
        {
            deck::show_journal();
        } else if args
            .iter()
            .skip(1)
            .any(|arg| arg.to_str() == Some(solstone_linux::cli::WINDOW_CREATE_JOURNAL_ARG))
        {
            ui::open_setup(welcome::Destination::Create);
        } else if let Some(tile) = source_tile {
            ui::show_source(app, tile);
        } else if args
            .iter()
            .skip(1)
            .any(|arg| arg.to_str() == Some(solstone_linux::cli::WINDOW_SCREEN_ARG))
        {
            ui::show_screen(app);
        } else if args
            .iter()
            .skip(1)
            .any(|arg| arg.to_str() == Some(solstone_linux::cli::WINDOW_SETTINGS_ARG))
        {
            ui::show_settings(app);
        }
        gtk::glib::ExitCode::SUCCESS
    });
    std::process::exit(app.run().into());
}

/// The bundled face is Comfortaa, weight 700 (the name table still says Regular).
fn install_display_face() {
    let Some(dir) = display_face_dir() else {
        return;
    };
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let path = dir.join("Comfortaa-Bold.ttf");
    let bytes: &[u8] = include_bytes!("../assets/Comfortaa-Bold.ttf");
    if std::fs::read(&path).ok().as_deref() != Some(bytes) {
        let _ = std::fs::write(path, bytes);
    }
}

fn display_face_dir() -> Option<std::path::PathBuf> {
    if let Some(data) = std::env::var_os("XDG_DATA_HOME")
        && !data.is_empty()
    {
        return Some(std::path::PathBuf::from(data).join("fonts"));
    }
    let home = std::env::var_os("HOME")?;
    if home.is_empty() {
        return None;
    }
    Some(std::path::PathBuf::from(home).join(".local/share/fonts"))
}

const WINDOW_RUNTIME_WORKERS: usize = 2;

/// Build the window's bounded multi-thread Tokio runtime.
///
/// `multi_thread` is required rather than `current_thread` for two invariants:
/// 1. `main()` enters this runtime while GLib's `app.run()` owns the main thread, so
///    a `current_thread` runtime would never poll Tokio's I/O/timer reactor or `zbus`'s
///    background session-bus reader task.
/// 2. `ui.rs` drives D-Bus calls with `runtime.block_on(...)` from `gio::spawn_blocking`
///    threads while background worker threads service timers and socket I/O.
fn build_window_runtime() -> std::io::Result<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(WINDOW_RUNTIME_WORKERS)
        .enable_all()
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_runtime_uses_two_workers() {
        let runtime = build_window_runtime().unwrap();
        assert_eq!(runtime.metrics().num_workers(), 2);
    }
}
