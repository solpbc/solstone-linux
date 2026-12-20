// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! First open in the existing deck. No source or application service starts here.

use std::path::Path;

use gtk::prelude::*;
use solstone_i18n::text;
use solstone_linux::source_intake::IntakeFile;

const DISMISSED: &str = "welcome-dismissed";

fn has_choices(bytes: &[u8]) -> bool {
    // A new service records both inputs off before the first window opens.
    // Older versions with no desktop key already have active inputs.
    let Ok(map) = serde_json::from_slice::<serde_json::Map<String, serde_json::Value>>(bytes)
    else {
        return true;
    };
    map.get("desktop_capture") != Some(&serde_json::Value::Bool(false))
        || map
            .keys()
            .any(|k| !matches!(k.as_str(), "config_version" | "stream" | "desktop_capture"))
}

fn has_history(intake: &IntakeFile) -> bool {
    match intake {
        IntakeFile::Missing => false,
        IntakeFile::Refused => true,
        IntakeFile::Rows(rows) => [
            &rows.audio,
            &rows.screen,
            &rows.browsers,
            &rows.terminal,
            &rows.obsidian,
            &rows.folders,
            &rows.imports,
            &rows.screenshots,
        ]
        .iter()
        .any(|r| r.total > 0 || r.last.is_some()),
    }
}

pub fn eligible(config: &solstone_linux::config::Config, intake: &IntakeFile) -> bool {
    let dir = config.state_dir();
    if dir.join(DISMISSED).try_exists().unwrap_or(true)
        || solstone_linux::pending_link::default_path().exists()
        || !solstone_linux::local_journal::app_pairing_is_absent()
        || has_history(intake)
        || solstone_linux::screenshots::configured_on_disk(&dir)
        || solstone_linux::folders::configured_on_disk(&dir)
        || solstone_linux::obsidian::configured_on_disk(&config.base_dir)
        || solstone_linux::obsidian::discovery_dismissed(&dir)
    {
        return false;
    }
    match std::fs::read(config.config_path()) {
        Ok(bytes) => !has_choices(&bytes),
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
    }
}

fn dismiss(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    match std::fs::File::create_new(dir.join(DISMISSED)) {
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        other => other.map(drop),
    }
}

#[derive(Clone, Copy)]
pub enum Destination {
    Home,
    Create,
    Connect,
}

pub fn action(caption: &str, destination: Destination) -> gtk::Button {
    let button = gtk::Button::with_label(caption);
    button.set_height_request(44);
    button.add_css_class("sol-action");
    match destination {
        Destination::Home => button.add_css_class("sol-primary"),
        Destination::Create => {}
        Destination::Connect => {
            button.remove_css_class("sol-action");
            button.add_css_class("flat");
            button.add_css_class("sol-ink");
        }
    }
    button.connect_clicked(move |_| match destination {
        Destination::Home => crate::deck::show_home(),
        Destination::Create | Destination::Connect => crate::ui::open_setup(destination),
    });
    button
}

pub fn journal_actions() -> gtk::Box {
    let actions = gtk::Box::new(gtk::Orientation::Vertical, 2);
    actions.set_halign(gtk::Align::Center);
    actions.append(&action(text!("linux.welcome.create"), Destination::Create));
    actions.append(&action(
        text!("linux.welcome.existing"),
        Destination::Connect,
    ));
    actions
}

pub fn history_notice() -> gtk::Box {
    let notice = gtk::Box::new(gtk::Orientation::Vertical, 8);
    notice.append(&crate::deck::note_label(Some(text!("linux.welcome.range"))));
    notice.append(&journal_button());
    notice
}

pub fn journal_button() -> gtk::Button {
    let button = gtk::Button::with_label(text!("linux.window.yourjournal.vc43fd4d5"));
    button.add_css_class("sol-action");
    button.set_halign(gtk::Align::Start);
    button.connect_clicked(|_| crate::deck::show_journal());
    button
}

#[derive(Debug, PartialEq)]
pub enum Waiting {
    Count(i64),
    SomeWaiting,
    ImportsOnly(i64),
    Unknown,
}

impl Waiting {
    pub fn from_snapshot(count: Option<i64>, sources: &[String]) -> Self {
        match count {
            Some(n) if n > 0 || (n == 0 && sources.is_empty()) => Self::Count(n),
            _ if !sources.is_empty() => Self::SomeWaiting,
            _ => Self::Unknown,
        }
    }

    pub fn with_imports(self, imports: Option<u64>) -> Self {
        match (self, imports.and_then(|n| i64::try_from(n).ok())) {
            (Self::SomeWaiting, Some(n)) if n > 0 => Self::ImportsOnly(n),
            (sample, _) => sample,
        }
    }

    pub fn label(&self) -> String {
        match *self {
            Self::Count(n) => solstone_i18n::cardinal(
                "linux.welcome.waiting",
                n,
                &[(
                    "formatted",
                    solstone_i18n::Value::String(&crate::format::format_integer(n)),
                )],
            ),
            Self::ImportsOnly(n) => format!(
                "{} · {}\n{}",
                text!("linux.window.import"),
                Self::Count(n).label(),
                text!("linux.welcome.unknown")
            ),
            Self::SomeWaiting => text!("linux.welcome.some").into(),
            Self::Unknown => text!("linux.welcome.unknown").into(),
        }
    }
}

pub struct Welcome {
    pub scroll: gtk::ScrolledWindow,
    content: gtk::Box,
    dir: std::path::PathBuf,
}

impl Welcome {
    pub fn new(dir: std::path::PathBuf) -> Self {
        let scroll = gtk::ScrolledWindow::new();
        scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroll.set_vexpand(true);
        let content = gtk::Box::new(gtk::Orientation::Vertical, 24);
        content.add_css_class("sol-welcome");
        content.set_valign(gtk::Align::Center);
        content.set_halign(gtk::Align::Center);
        content.set_margin_start(4);
        content.set_margin_end(4);
        content.set_margin_bottom(24);
        content.append(&illustration());
        let right = gtk::Box::new(gtk::Orientation::Vertical, 16);
        right.set_valign(gtk::Align::Center);
        let title = gtk::Label::new(Some(text!("linux.welcome.title")));
        title.set_wrap(true);
        title.set_justify(gtk::Justification::Center);
        for class in ["sol-ink", "sol-display", "sol-greet"] {
            title.add_css_class(class);
        }
        right.append(&title);
        let intro = gtk::Label::new(Some(text!("linux.welcome.intro")));
        intro.set_wrap(true);
        intro.set_justify(gtk::Justification::Center);
        intro.set_max_width_chars(38);
        intro.add_css_class("sol-ink");
        right.append(&intro);
        let choices = journal_actions();
        choices.prepend(&action(text!("linux.welcome.begin"), Destination::Home));
        choices.set_spacing(8);
        right.append(&choices);
        content.append(&right);
        scroll.set_child(Some(&content));
        Self {
            scroll,
            content,
            dir,
        }
    }

    pub fn layout(&self, width: i32) {
        self.content.set_orientation(if width >= 800 {
            gtk::Orientation::Horizontal
        } else {
            gtk::Orientation::Vertical
        });
    }

    pub fn leave(&self) {
        if self.scroll.get_visible() {
            if let Err(e) = dismiss(&self.dir) {
                eprintln!("Could not remember welcome dismissal: {e}");
                if let Some(window) = self.scroll.root().and_downcast::<gtk::Window>() {
                    let notice = gtk::MessageDialog::builder()
                        .transient_for(&window)
                        .text(text!("linux.welcome.save"))
                        .buttons(gtk::ButtonsType::Close)
                        .build();
                    notice.connect_response(|dialog, _| dialog.close());
                    notice.present();
                }
            }
            self.scroll.set_visible(false);
        }
    }
}

fn illustration() -> gtk::DrawingArea {
    let art = gtk::DrawingArea::builder()
        .content_width(294)
        .content_height(184)
        .valign(gtk::Align::Center)
        .accessible_role(gtk::AccessibleRole::Presentation)
        .build();
    let scale = art.scale_factor().max(1);
    let mark = crate::sun_bg::render_mark(104 * scale);
    let paper = crate::sun_bg::render_svg(
        include_str!("../assets/welcome.svg"),
        325 * scale,
        187 * scale,
    );
    let start = std::time::Instant::now();
    let reduce = !art.settings().is_gtk_enable_animations();
    if !reduce {
        art.add_tick_callback(move |area, _| {
            area.queue_draw();
            (start.elapsed().as_secs_f64() < 1.6).into()
        });
    }
    art.set_draw_func(move |_, cr, w, h| {
        let ratio = (f64::from(w) / 325.).min(f64::from(h) / 187.);
        cr.translate(
            (f64::from(w) - 325. * ratio) / 2.,
            (f64::from(h) - 187. * ratio) / 2.,
        );
        cr.scale(ratio, ratio);
        let t = if reduce {
            1.6
        } else {
            start.elapsed().as_secs_f64()
        };
        let rise = 12. * (1. - (t / 0.75).min(1.)).powi(2);
        let _ = cr.save();
        cr.scale(1. / f64::from(scale), 1. / f64::from(scale));
        if let Some(sun) = &mark {
            let _ = cr.set_source_surface(
                sun,
                187. * f64::from(scale),
                (19. + rise) * f64::from(scale),
            );
            let _ = cr.paint();
        }
        if let Some(paper) = &paper {
            let _ = cr.set_source_surface(paper, 0., 0.);
            let _ = cr.paint();
        }
        let _ = cr.restore();
        for delay in [0., 0.24, 0.48] {
            let progress = (t - delay) / 1.1;
            if (0.0..1.0).contains(&progress) {
                cr.set_source_rgb(0.87, 0.48, 0.15);
                cr.arc(
                    88. + 100. * progress,
                    100. - 12. * (progress * std::f64::consts::PI).sin(),
                    4.,
                    0.,
                    std::f64::consts::TAU,
                );
                let _ = cr.fill();
            }
        }
    });
    art
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaving_is_local_and_idempotent() {
        let dir = std::env::temp_dir().join(format!("solstone-welcome-{}", std::process::id()));
        dismiss(&dir).unwrap();
        dismiss(&dir).unwrap();
        assert!(dir.join(DISMISSED).exists());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_file(dir.join(DISMISSED)).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn a_startup_file_is_not_an_owner_choice() {
        assert!(!has_choices(
            br#"{"config_version":2,"desktop_capture":false}"#
        ));
        assert!(!has_choices(
            br#"{"config_version":2,"desktop_capture":false,"stream":"laptop"}"#
        ));
        assert!(has_choices(br#"{"config_version":2}"#));
        assert!(has_choices(
            br#"{"config_version":2,"desktop_capture":true}"#
        ));
        assert!(has_choices(
            br#"{"desktop_capture":false,"audio_capture":false}"#
        ));
        assert!(has_choices(
            br#"{"desktop_capture":false,"start_paused":false}"#
        ));
        assert!(has_choices(b"invalid"));
        assert!(has_history(&IntakeFile::Refused));
        assert!(!has_history(&IntakeFile::Missing));
    }

    #[test]
    fn waiting_labels_use_the_catalog_plural() {
        use solstone_i18n::Value;
        for (n, expected) in [
            (0, "0 memories waiting"),
            (1, "1 memory waiting"),
            (3, "3 memories waiting"),
        ] {
            let label = solstone_i18n::render(
                "en-US",
                "linux.welcome.waiting",
                &[
                    ("count", Value::Cardinal(n)),
                    ("formatted", Value::String(&n.to_string())),
                ],
            );
            assert_eq!(label, expected);
        }
        for count in [0, 1, 3] {
            let label = Waiting::Count(count).label();
            assert!(label.contains(&crate::format::format_integer(count)));
            assert!(!label.contains("linux.welcome."));
        }
    }

    #[test]
    fn a_partial_sample_keeps_source_evidence_without_counting_it() {
        let sources = ["import".to_owned()];
        assert_eq!(
            Waiting::from_snapshot(None, &sources).with_imports(Some(3)),
            Waiting::ImportsOnly(3)
        );
        assert_eq!(
            Waiting::from_snapshot(None, &sources).with_imports(Some(0)),
            Waiting::SomeWaiting
        );
        assert_eq!(
            Waiting::from_snapshot(Some(5), &sources).with_imports(Some(3)),
            Waiting::Count(5)
        );
        assert_eq!(Waiting::from_snapshot(None, &[]), Waiting::Unknown);
        assert_eq!(Waiting::from_snapshot(Some(0), &[]), Waiting::Count(0));
        for n in [None, Some(-1), Some(0)] {
            assert_eq!(Waiting::from_snapshot(n, &sources), Waiting::SomeWaiting);
        }
        for n in [1, 3] {
            assert_eq!(Waiting::from_snapshot(Some(n), &sources), Waiting::Count(n));
        }
    }
}
