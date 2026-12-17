uniffi::setup_scaffolding!();

pub mod audio_dsp;
pub mod error;
pub mod geometry;
pub mod lyrics;
pub mod lyrics_fx;
pub mod now_playing;
pub mod settings;
pub mod state;
pub mod types;
pub mod ytm_rs;

use audio_dsp::{AudioLevels, BeatAnalyzer};
use std::sync::Mutex;
use types::NeedleSettings;

/// Stateful UniFFI engine coordinating island state and audio beat analysis.
#[derive(uniffi::Object)]
pub struct NeedleEngine {
    inner: Mutex<EngineInner>,
}

struct EngineInner {
    island: state::IslandStateMachine,
    beat: BeatAnalyzer,
}

#[uniffi::export]
impl NeedleEngine {
    #[uniffi::constructor]
    pub fn new(initial_settings: NeedleSettings) -> Self {
        let island = state::IslandStateMachine::new(&initial_settings);
        Self {
            inner: Mutex::new(EngineInner {
                island,
                beat: BeatAnalyzer::default(),
            }),
        }
    }

    pub fn update_settings(&self, settings: NeedleSettings) -> state::IslandStateSnapshot {
        let mut g = self.inner.lock().expect("needle engine lock");
        g.island.sync_settings(&settings);
        g.island.snapshot()
    }

    pub fn apply_island_event(&self, event: state::IslandEvent) -> state::IslandStateSnapshot {
        let mut g = self.inner.lock().expect("needle engine lock");
        g.island.apply(event)
    }

    pub fn island_snapshot(&self) -> state::IslandStateSnapshot {
        let g = self.inner.lock().expect("needle engine lock");
        g.island.snapshot()
    }

    pub fn push_audio_samples(&self, mono_samples: Vec<f32>, sample_rate: f32) -> AudioLevels {
        let mut g = self.inner.lock().expect("needle engine lock");
        g.beat.process_mono(&mono_samples, sample_rate)
    }

    pub fn decay_audio(&self, dt_secs: f64) -> AudioLevels {
        let mut g = self.inner.lock().expect("needle engine lock");
        g.beat.decay(dt_secs as f32)
    }
}
