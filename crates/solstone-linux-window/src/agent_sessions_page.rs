// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Source settings section for desktop-detected coding-agent sources
//! (`Claude Code` and `Codex`).

use std::cell::Cell;
use std::rc::Rc;

use gtk::glib;
use gtk::prelude::*;
use solstone_i18n::{message, text};
use solstone_linux::shell_model::{AgentSessionId, AgentSessionSourceStatus, AgentSessionsStatus};

use crate::deck::note_label;

pub struct AgentSessionsSection {
    pub root: gtk::Box,
    trouble: gtk::Label,
    recovery_actions: gtk::Box,
    retry_button: gtk::Button,
    turn_off_button: gtk::Button,
    progress: gtk::Label,
    paused_note: gtk::Label,
    waiting: gtk::Label,
    breath: gtk::Label,
    warning: gtk::Label,
    setup_box: gtk::Box,
    keep_on_button: gtk::Button,
    import_once_button: gtk::Button,
    current_id: Cell<AgentSessionId>,
}

fn action_button(label: &str, primary: bool) -> gtk::Button {
    let button = gtk::Button::with_label(label);
    button.add_css_class("sol-action");
    if primary {
        button.add_css_class("sol-primary");
    }
    button.set_halign(gtk::Align::Start);
    button
}

fn ink_label(label: gtk::Label) -> gtk::Label {
    label.remove_css_class("sol-faint");
    label.add_css_class("sol-ink");
    label
}

impl AgentSessionsSection {
    pub fn new() -> Rc<Self> {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
        root.set_visible(false);

        let trouble = ink_label(note_label(None));
        trouble.add_css_class("sol-attn");
        trouble.set_visible(false);
        root.append(&trouble);

        let recovery_actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        recovery_actions.set_visible(false);
        let retry_button = action_button(text!("linux.copy.tryagain"), true);
        let turn_off_button = action_button(text!("linux.agents.turnoff"), false);
        recovery_actions.append(&retry_button);
        recovery_actions.append(&turn_off_button);
        root.append(&recovery_actions);

        let progress = note_label(None);
        progress.set_visible(false);
        root.append(&progress);

        let paused_note = note_label(Some(text!("linux.agents.paused")));
        paused_note.set_visible(false);
        root.append(&paused_note);

        let waiting = note_label(None);
        waiting.set_visible(false);
        root.append(&waiting);

        let breath = ink_label(note_label(None));
        breath.set_visible(true);
        root.append(&breath);

        let warning_card = gtk::Box::new(gtk::Orientation::Vertical, 4);
        warning_card.add_css_class("sol-remote-card");
        let warning = note_label(None);
        warning.set_visible(true);
        warning_card.append(&warning);
        root.append(&warning_card);

        let setup_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
        let choice_helper = note_label(Some(text!("linux.agents.choicehelper")));
        choice_helper.add_css_class("sol-quiet");
        choice_helper.set_visible(true);
        let setup_actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let keep_on_button = action_button(text!("linux.agents.keepon"), true);
        let import_once_button = action_button(text!("linux.agents.importonce"), false);
        setup_actions.append(&keep_on_button);
        setup_actions.append(&import_once_button);
        setup_box.append(&choice_helper);
        setup_box.append(&setup_actions);
        root.append(&setup_box);

        let footer = note_label(Some(text!("linux.agents.staysinjournal")));
        footer.add_css_class("sol-quiet");
        footer.set_margin_top(6);
        footer.set_visible(true);
        root.append(&footer);

        let section = Rc::new(Self {
            root,
            trouble,
            recovery_actions,
            retry_button,
            turn_off_button,
            progress,
            paused_note,
            waiting,
            breath,
            warning,
            setup_box,
            keep_on_button,
            import_once_button,
            current_id: Cell::new(AgentSessionId::ClaudeCode),
        });

        let weak = Rc::downgrade(&section);
        section.keep_on_button.connect_clicked(move |_| {
            if let Some(sec) = weak.upgrade() {
                dispatch_action(sec.current_id.get(), "on");
            }
        });
        let weak = Rc::downgrade(&section);
        section.import_once_button.connect_clicked(move |_| {
            if let Some(sec) = weak.upgrade() {
                dispatch_action(sec.current_id.get(), "once");
            }
        });
        let weak = Rc::downgrade(&section);
        section.retry_button.connect_clicked(move |_| {
            if let Some(sec) = weak.upgrade() {
                dispatch_action(sec.current_id.get(), "on");
            }
        });
        let weak = Rc::downgrade(&section);
        section.turn_off_button.connect_clicked(move |_| {
            if let Some(sec) = weak.upgrade() {
                dispatch_action(sec.current_id.get(), "off");
            }
        });

        section
    }

    pub fn update(
        &self,
        id: AgentSessionId,
        status: AgentSessionSourceStatus,
        app_paused: bool,
        service_answering: bool,
        local_busy: bool,
        local_error: bool,
    ) {
        self.current_id.set(id);
        let agent = id.display_name();
        let busy = status.busy || local_busy;
        let errored = status.error || local_error;
        let interactive = service_answering && !busy;

        if errored {
            self.trouble
                .set_text(&message!("linux.agents.trouble", "agent" => agent));
            self.trouble.set_visible(true);
            self.recovery_actions.set_visible(status.enabled);
            self.progress.set_visible(false);
            self.paused_note.set_visible(false);
        } else {
            self.trouble.set_visible(false);
            self.recovery_actions.set_visible(false);
            if busy && !app_paused {
                let key_text = if status.enabled {
                    message!("linux.agents.checkingdetail", "agent" => agent)
                } else {
                    message!("linux.agents.importingdetail", "agent" => agent)
                };
                self.progress.set_text(&key_text);
                self.progress.set_visible(true);
            } else {
                self.progress.set_visible(false);
            }
            self.paused_note
                .set_visible((status.enabled || status.busy || status.pending > 0) && app_paused);
        }

        if status.pending > 0 {
            let display = status.pending.to_string();
            self.waiting.set_text(&message!(
                "linux.agents.waiting",
                "count" => status.pending,
                "display" => display.as_str()
            ));
            self.waiting.set_visible(true);
        } else {
            self.waiting.set_visible(false);
        }

        self.breath.set_text(match id {
            AgentSessionId::ClaudeCode => text!("linux.agents.claudecodebreath"),
            AgentSessionId::Codex => text!("linux.agents.codexbreath"),
        });
        self.warning
            .set_text(&message!("linux.agents.automationwarning", "agent" => agent));

        self.setup_box.set_visible(!status.enabled);

        self.retry_button.set_sensitive(interactive);
        self.retry_button.set_visible(status.enabled);
        if !status.enabled && (status.busy || status.pending > 0) {
            self.recovery_actions.set_visible(true);
        }
        self.turn_off_button
            .set_sensitive(service_answering && !local_busy);
        self.keep_on_button.set_sensitive(interactive);
        self.import_once_button.set_sensitive(interactive);
    }
}

pub fn dispatch_action(id: AgentSessionId, action: &'static str) {
    if !crate::deck::begin_agent_session_action(id) {
        return;
    }
    glib::MainContext::default().spawn_local(async move {
        let result = crate::dbus_session::run_with_client(|client| async move {
            client.agent_sessions_set(id.slug(), action).await
        })
        .await;
        match result
            .ok()
            .and_then(|raw| serde_json::from_str::<AgentSessionsStatus>(&raw).ok())
        {
            Some(status) => crate::deck::finish_agent_session_action(id, status),
            None => crate::deck::fail_agent_session_action(id),
        }
    });
}
