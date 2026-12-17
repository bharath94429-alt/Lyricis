use crate::types::{IslandMode, IslandPage, NeedleSettings};
use serde::{Deserialize, Serialize};

/// Events fed into the Notch Island state machine.
#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum IslandEvent {
    HoverEntered,
    HoverExited,
    Clicked,
    SelectPage { page: IslandPage },
    StepPage { delta: i32 },
    TrackChanged,
    PlaybackStateChanged { is_playing: bool },
    Tick { dt_secs: f64 },
    Collapse,
}

/// Snapshot emitted after each transition for SwiftUI rendering.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct IslandStateSnapshot {
    pub mode: IslandMode,
    pub active_page: IslandPage,
    pub enabled_pages: Vec<IslandPage>,
    pub cover_flip_nonce: u64,
    pub hover_progress: f64,
    pub is_hovering: bool,
    pub is_playing: bool,
}

/// Pure deterministic state reducer for the Notch Island.
#[derive(Debug, Clone)]
pub struct IslandStateMachine {
    snapshot: IslandStateSnapshot,
    hover_dwell_secs: f64,
    hover_trigger_secs: f64,
    expand_on_hover: bool,
    pinned_open: bool,
}

impl IslandStateMachine {
    pub fn new(settings: &NeedleSettings) -> Self {
        Self {
            snapshot: IslandStateSnapshot {
                mode: IslandMode::Closed,
                active_page: IslandPage::Lyrics,
                enabled_pages: vec![IslandPage::Player, IslandPage::Lyrics, IslandPage::Glow],
                cover_flip_nonce: 0,
                hover_progress: 0.0,
                is_hovering: false,
                is_playing: false,
            },
            hover_dwell_secs: 0.0,
            hover_trigger_secs: settings.hover_speed.clamp(0.05, 1.5),
            expand_on_hover: settings.expand_on_hover,
            pinned_open: false,
        }
    }

    pub fn sync_settings(&mut self, settings: &NeedleSettings) {
        self.expand_on_hover = settings.expand_on_hover;
        self.hover_trigger_secs = settings.hover_speed.clamp(0.05, 1.5);
    }

    pub fn snapshot(&self) -> IslandStateSnapshot {
        self.snapshot.clone()
    }

    pub fn apply(&mut self, event: IslandEvent) -> IslandStateSnapshot {
        match event {
            IslandEvent::HoverEntered => {
                self.snapshot.is_hovering = true;
                if matches!(self.snapshot.mode, IslandMode::Closed) {
                    self.snapshot.mode = IslandMode::Peek;
                }
            }
            IslandEvent::HoverExited => {
                self.snapshot.is_hovering = false;
                self.hover_dwell_secs = 0.0;
                self.snapshot.hover_progress = 0.0;
                if !self.pinned_open {
                    self.snapshot.mode = IslandMode::Closed;
                }
            }
            IslandEvent::Clicked => {
                if matches!(self.snapshot.mode, IslandMode::Expanded) {
                    self.pinned_open = false;
                    self.snapshot.mode = if self.snapshot.is_hovering {
                        IslandMode::Peek
                    } else {
                        IslandMode::Closed
                    };
                } else {
                    self.pinned_open = true;
                    self.snapshot.mode = IslandMode::Expanded;
                }
            }
            IslandEvent::Collapse => {
                self.pinned_open = false;
                self.hover_dwell_secs = 0.0;
                self.snapshot.hover_progress = 0.0;
                self.snapshot.mode = IslandMode::Closed;
            }
            IslandEvent::SelectPage { page } => {
                self.snapshot.active_page = page;
                self.pinned_open = true;
                self.snapshot.mode = IslandMode::Expanded;
            }
            IslandEvent::StepPage { delta } => {
                let len = self.snapshot.enabled_pages.len() as i32;
                if len > 0 {
                    let idx = self
                        .snapshot
                        .enabled_pages
                        .iter()
                        .position(|p| *p == self.snapshot.active_page)
                        .unwrap_or(0) as i32;
                    let next_idx = ((idx + delta).rem_euclid(len)) as usize;
                    self.snapshot.active_page = self.snapshot.enabled_pages[next_idx];
                }
            }
            IslandEvent::TrackChanged => {
                self.snapshot.cover_flip_nonce = self.snapshot.cover_flip_nonce.saturating_add(1);
            }
            IslandEvent::PlaybackStateChanged { is_playing } => {
                self.snapshot.is_playing = is_playing;
            }
            IslandEvent::Tick { dt_secs } => {
                let dt = dt_secs.max(0.0);
                if self.snapshot.is_hovering
                    && self.expand_on_hover
                    && matches!(self.snapshot.mode, IslandMode::Peek)
                {
                    self.hover_dwell_secs += dt;
                    self.snapshot.hover_progress =
                        (self.hover_dwell_secs / self.hover_trigger_secs).clamp(0.0, 1.0);
                    if self.hover_dwell_secs >= self.hover_trigger_secs {
                        self.snapshot.mode = IslandMode::Expanded;
                        self.snapshot.hover_progress = 1.0;
                    }
                }
            }
        }
        self.snapshot.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hover_expands_after_configured_speed_and_exits_cleanly() {
        let settings = NeedleSettings {
            hover_speed: 0.30,
            ..Default::default()
        };
        let mut sm = IslandStateMachine::new(&settings);

        let snap = sm.apply(IslandEvent::HoverEntered);
        assert_eq!(snap.mode, IslandMode::Peek);

        let snap = sm.apply(IslandEvent::Tick { dt_secs: 0.15 });
        assert_eq!(snap.mode, IslandMode::Peek);
        assert!((snap.hover_progress - 0.5).abs() < 1e-6);

        let snap = sm.apply(IslandEvent::Tick { dt_secs: 0.20 });
        assert_eq!(snap.mode, IslandMode::Expanded);

        let snap = sm.apply(IslandEvent::HoverExited);
        assert_eq!(snap.mode, IslandMode::Closed);
    }

    #[test]
    fn click_pins_expanded_and_wraps_pages() {
        let mut sm = IslandStateMachine::new(&NeedleSettings::default());
        sm.apply(IslandEvent::Clicked);
        assert_eq!(
            sm.apply(IslandEvent::HoverExited).mode,
            IslandMode::Expanded
        );
        assert_eq!(
            sm.apply(IslandEvent::StepPage { delta: 1 }).active_page,
            IslandPage::Glow
        );
        assert_eq!(
            sm.apply(IslandEvent::StepPage { delta: 1 }).active_page,
            IslandPage::Player
        );
    }
}
