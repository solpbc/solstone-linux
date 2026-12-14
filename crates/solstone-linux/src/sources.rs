// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceDescriptor {
    pub index: u32,
    pub name: Option<String>,
    pub monitor_of_sink: Option<u32>,
    pub monitor_of_sink_name: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceSelection {
    pub microphone: Option<SourceDescriptor>,
    pub monitor: Option<SourceDescriptor>,
    pub microphone_matches_default_source: Option<bool>,
    pub monitor_matches_default_sink: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SourceSelectionError {
    MissingMicrophone,
    MissingMonitor,
    MissingBoth,
    OverrideNotFound(String),
    OverrideIsMonitor(String),
    EnumerationFailed(String),
}

impl std::fmt::Display for SourceSelectionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingMicrophone => formatter.write_str("missing microphone source"),
            Self::MissingMonitor => formatter.write_str("missing system monitor source"),
            Self::MissingBoth => {
                formatter.write_str("missing microphone and system monitor sources")
            }
            Self::OverrideNotFound(name) => {
                write!(formatter, "microphone override not found: {name}")
            }
            Self::OverrideIsMonitor(name) => {
                write!(formatter, "microphone override is a monitor source: {name}")
            }
            Self::EnumerationFailed(reason) => {
                write!(formatter, "audio source enumeration failed: {reason}")
            }
        }
    }
}

pub fn classify_sources(
    sources: &[SourceDescriptor],
    default_sink_name: Option<&str>,
    default_source_name: Option<&str>,
    microphone_override: Option<&str>,
) -> Result<SourceSelection, SourceSelectionError> {
    // The default sink's monitor is the one carrying what the owner actually hears.
    // Enumeration order is not that: a USB microphone that also exposes an output
    // sorts ahead of the real speakers, and its monitor is permanently silent.
    // Fall back to the first monitor only when there is no default sink to match.
    let monitor = default_sink_name
        .and_then(|default| {
            sources.iter().find(|source| {
                source.monitor_of_sink.is_some()
                    && source.monitor_of_sink_name.as_deref() == Some(default)
            })
        })
        .or_else(|| {
            sources
                .iter()
                .find(|source| source.monitor_of_sink.is_some())
        })
        .cloned();
    let microphone = if let Some(name) = microphone_override {
        match sources
            .iter()
            .find(|source| source.name.as_deref() == Some(name))
        {
            None => return Err(SourceSelectionError::OverrideNotFound(name.into())),
            Some(source) if source.monitor_of_sink.is_some() => {
                return Err(SourceSelectionError::OverrideIsMonitor(name.into()));
            }
            Some(source) => Some(source.clone()),
        }
    } else {
        default_source_name
            .and_then(|default| {
                sources.iter().find(|source| {
                    source.monitor_of_sink.is_none() && source.name.as_deref() == Some(default)
                })
            })
            .or_else(|| {
                sources
                    .iter()
                    .find(|source| source.monitor_of_sink.is_none())
            })
            .cloned()
    };
    if microphone.is_none() && monitor.is_none() {
        return Err(SourceSelectionError::MissingBoth);
    }
    let monitor_matches_default_sink = monitor.as_ref().and_then(|monitor| {
        monitor
            .monitor_of_sink_name
            .as_deref()
            .and_then(|name| default_sink_name.map(|default| name == default))
    });
    let microphone_matches_default_source = microphone.as_ref().and_then(|microphone| {
        microphone
            .name
            .as_deref()
            .and_then(|name| default_source_name.map(|default| name == default))
    });
    Ok(SourceSelection {
        microphone,
        monitor,
        microphone_matches_default_source,
        monitor_matches_default_sink,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn microphone(index: u32, name: &str) -> SourceDescriptor {
        SourceDescriptor {
            index,
            name: Some(name.into()),
            monitor_of_sink: None,
            monitor_of_sink_name: None,
        }
    }

    fn monitor(index: u32, name: &str, sink: Option<&str>) -> SourceDescriptor {
        SourceDescriptor {
            index,
            name: Some(name.into()),
            monitor_of_sink: Some(42),
            monitor_of_sink_name: sink.map(Into::into),
        }
    }

    #[test]
    fn selects_first_mic_and_first_monitor_structurally() {
        let sources = vec![
            microphone(1, "mic-1"),
            monitor(2, "monitor-1", Some("sink-1")),
            monitor(3, "monitor-2", Some("sink-2")),
        ];
        let selected = classify_sources(&sources, Some("sink-1"), None, None).unwrap();
        assert_eq!(selected.microphone.as_ref().unwrap().index, 1);
        assert_eq!(selected.monitor.as_ref().unwrap().index, 2);
        assert_eq!(selected.monitor_matches_default_sink, Some(true));
    }

    #[test]
    fn default_sink_monitor_wins_over_enumeration_order() {
        // The shape that silenced system audio in the field: a USB microphone that
        // also exposes an output enumerates first, so its monitor — which nothing
        // ever plays to — was chosen over the default sink's.
        let sources = vec![
            microphone(1, "usb-mic"),
            monitor(2, "usb-mic.monitor", Some("usb-mic-sink")),
            monitor(3, "speakers.monitor", Some("speakers")),
        ];
        let selected = classify_sources(&sources, Some("speakers"), None, None).unwrap();
        assert_eq!(selected.monitor.as_ref().unwrap().index, 3);
        assert_eq!(selected.monitor_matches_default_sink, Some(true));
    }

    #[test]
    fn unmatched_default_sink_falls_back_to_first_monitor() {
        let sources = vec![
            microphone(1, "mic"),
            monitor(2, "a.monitor", Some("sink-a")),
            monitor(3, "b.monitor", Some("sink-b")),
        ];
        let selected = classify_sources(&sources, Some("absent-sink"), None, None).unwrap();
        assert_eq!(selected.monitor.as_ref().unwrap().index, 2);
        assert_eq!(selected.monitor_matches_default_sink, Some(false));
    }

    #[test]
    fn no_default_sink_falls_back_to_first_monitor() {
        let sources = vec![
            microphone(1, "mic"),
            monitor(2, "a.monitor", Some("sink-a")),
            monitor(3, "b.monitor", Some("sink-b")),
        ];
        let selected = classify_sources(&sources, None, None, None).unwrap();
        assert_eq!(selected.monitor.as_ref().unwrap().index, 2);
        assert_eq!(selected.monitor_matches_default_sink, None);
    }

    #[test]
    fn monitor_first_order_does_not_swap_roles() {
        let sources = vec![monitor(2, "monitor", Some("other")), microphone(1, "mic")];
        let selected = classify_sources(&sources, Some("default"), None, None).unwrap();
        assert_eq!(selected.microphone.as_ref().unwrap().index, 1);
        assert_eq!(selected.monitor.as_ref().unwrap().index, 2);
        assert_eq!(selected.monitor_matches_default_sink, Some(false));
    }

    #[test]
    fn missing_legs_are_explicit() {
        let monitor_only = classify_sources(
            &[monitor(2, "monitor", Some("sink"))],
            Some("sink"),
            None,
            None,
        )
        .unwrap();
        assert!(monitor_only.microphone.is_none());
        assert_eq!(monitor_only.monitor.as_ref().unwrap().index, 2);
        assert_eq!(monitor_only.microphone_matches_default_source, None);
        assert_eq!(monitor_only.monitor_matches_default_sink, Some(true));

        let mic_only = classify_sources(&[microphone(1, "mic")], None, Some("mic"), None).unwrap();
        assert_eq!(mic_only.microphone.as_ref().unwrap().index, 1);
        assert!(mic_only.monitor.is_none());
        assert_eq!(mic_only.microphone_matches_default_source, Some(true));
        assert_eq!(mic_only.monitor_matches_default_sink, None);

        assert_eq!(
            classify_sources(&[], None, None, None),
            Err(SourceSelectionError::MissingBoth)
        );
    }

    #[test]
    fn override_selects_exact_non_monitor_name() {
        let sources = vec![
            microphone(1, "mic-1"),
            microphone(4, "mic-2"),
            monitor(2, "monitor", Some("sink")),
        ];
        assert_eq!(
            classify_sources(&sources, Some("sink"), Some("mic-1"), Some("mic-2"))
                .unwrap()
                .microphone
                .as_ref()
                .unwrap()
                .index,
            4
        );
        assert_eq!(
            classify_sources(&sources, None, None, Some("absent")),
            Err(SourceSelectionError::OverrideNotFound("absent".into()))
        );
        assert_eq!(
            classify_sources(&sources, None, None, Some("monitor")),
            Err(SourceSelectionError::OverrideIsMonitor("monitor".into()))
        );
    }

    #[test]
    fn absent_monitor_sink_name_makes_comparison_unknown() {
        let selected = classify_sources(
            &[microphone(1, "mic"), monitor(2, "monitor", None)],
            Some("sink"),
            None,
            None,
        )
        .unwrap();
        assert_eq!(selected.monitor_matches_default_sink, None);
    }

    #[test]
    fn default_source_wins_over_microphone_enumeration_order() {
        let sources = vec![
            microphone(1, "disconnected-analog-input"),
            microphone(2, "active-usb-microphone"),
            monitor(3, "speakers.monitor", Some("speakers")),
        ];
        let selected = classify_sources(
            &sources,
            Some("speakers"),
            Some("active-usb-microphone"),
            None,
        )
        .unwrap();
        assert_eq!(selected.microphone.as_ref().unwrap().index, 2);
        assert_eq!(selected.microphone_matches_default_source, Some(true));
    }

    #[test]
    fn unavailable_default_source_falls_back_to_first_microphone() {
        let sources = vec![
            microphone(1, "available-microphone"),
            monitor(2, "speakers.monitor", Some("speakers")),
        ];
        let selected = classify_sources(
            &sources,
            Some("speakers"),
            Some("unavailable-default"),
            None,
        )
        .unwrap();
        assert_eq!(selected.microphone.as_ref().unwrap().index, 1);
        assert_eq!(selected.microphone_matches_default_source, Some(false));
    }
}
