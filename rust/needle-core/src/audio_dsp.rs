use std::f32::consts::TAU;

/// 3-band energy levels & beat impulse output consumed by Metal shaders.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct AudioLevels {
    pub bass: f32,
    pub mid: f32,
    pub treble: f32,
    pub overall: f32,
    pub beat_strength: f32,
    pub beat_count: u64,
    pub is_silent: bool,
}

impl Default for AudioLevels {
    fn default() -> Self {
        Self {
            bass: 0.0,
            mid: 0.0,
            treble: 0.0,
            overall: 0.0,
            beat_strength: 0.0,
            beat_count: 0,
            is_silent: true,
        }
    }
}

/// Real-time pure-Rust 3-band crossover + onset beat follower.
#[derive(Debug, Clone)]
pub struct BeatAnalyzer {
    lp_bass: f32,
    lp_mid: f32,
    bass_env: f32,
    mid_env: f32,
    treble_env: f32,
    bass_avg: f32,
    beat_strength: f32,
    beat_count: u64,
    cooldown_secs: f32,
    silent_secs: f32,
}

impl Default for BeatAnalyzer {
    fn default() -> Self {
        Self {
            lp_bass: 0.0,
            lp_mid: 0.0,
            bass_env: 0.0,
            mid_env: 0.0,
            treble_env: 0.0,
            bass_avg: 0.02,
            beat_strength: 0.0,
            beat_count: 0,
            cooldown_secs: 0.0,
            silent_secs: 1.0,
        }
    }
}

impl BeatAnalyzer {
    pub fn process_mono(&mut self, samples: &[f32], sample_rate: f32) -> AudioLevels {
        if samples.is_empty() || sample_rate <= 100.0 {
            return self.current_levels();
        }
        let dt_block = samples.len() as f32 / sample_rate;
        let alpha_bass = (TAU * 180.0 / sample_rate).clamp(0.005, 0.4);
        let alpha_mid = (TAU * 2200.0 / sample_rate).clamp(0.02, 0.8);

        let mut sum_b = 0.0_f32;
        let mut sum_m = 0.0_f32;
        let mut sum_t = 0.0_f32;

        for &x in samples {
            let s = if x.is_finite() { x } else { 0.0 };
            self.lp_bass += alpha_bass * (s - self.lp_bass);
            self.lp_mid += alpha_mid * (s - self.lp_mid);
            let b = self.lp_bass;
            let m = self.lp_mid - self.lp_bass;
            let t = s - self.lp_mid;
            sum_b += b * b;
            sum_m += m * m;
            sum_t += t * t;
        }

        let n = samples.len() as f32;
        let rms_b = (sum_b / n).sqrt();
        let rms_m = (sum_m / n).sqrt();
        let rms_t = (sum_t / n).sqrt();

        let smooth = |prev: f32, target: f32, gain: f32| -> f32 {
            let scaled = (target * gain).clamp(0.0, 1.0);
            if scaled > prev {
                prev + 0.45 * (scaled - prev)
            } else {
                prev + 0.16 * (scaled - prev)
            }
        };

        self.bass_env = smooth(self.bass_env, rms_b, 4.2);
        self.mid_env = smooth(self.mid_env, rms_m, 4.8);
        self.treble_env = smooth(self.treble_env, rms_t, 5.5);

        self.bass_avg = self.bass_avg * 0.94 + self.bass_env * 0.06;
        self.cooldown_secs = (self.cooldown_secs - dt_block).max(0.0);
        self.beat_strength = (self.beat_strength - dt_block * 2.6).max(0.0);

        if self.bass_env > (self.bass_avg * 1.38 + 0.07) && self.cooldown_secs <= 0.0 {
            self.beat_count = self.beat_count.saturating_add(1);
            self.beat_strength = ((self.bass_env - self.bass_avg) * 3.0).clamp(0.45, 1.0);
            self.cooldown_secs = 0.22;
        }

        let overall =
            (self.bass_env * 0.45 + self.mid_env * 0.35 + self.treble_env * 0.20).clamp(0.0, 1.0);
        if overall < 0.015 {
            self.silent_secs += dt_block;
        } else {
            self.silent_secs = 0.0;
        }

        self.current_levels()
    }

    pub fn decay(&mut self, dt_secs: f32) -> AudioLevels {
        let factor = (1.0 - dt_secs.clamp(0.0, 0.5) * 4.0).clamp(0.0, 1.0);
        self.bass_env *= factor;
        self.mid_env *= factor;
        self.treble_env *= factor;
        self.beat_strength *= factor;
        self.silent_secs += dt_secs.max(0.0);
        self.current_levels()
    }

    pub fn current_levels(&self) -> AudioLevels {
        let overall =
            (self.bass_env * 0.45 + self.mid_env * 0.35 + self.treble_env * 0.20).clamp(0.0, 1.0);
        AudioLevels {
            bass: self.bass_env,
            mid: self.mid_env,
            treble: self.treble_env,
            overall,
            beat_strength: self.beat_strength,
            beat_count: self.beat_count,
            is_silent: self.silent_secs > 0.65,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beat_analyzer_detects_low_frequency_pulse() {
        let mut analyzer = BeatAnalyzer::default();
        let sr = 48_000.0;
        let pulse: Vec<f32> = (0..1024)
            .map(|i| 0.85 * (TAU * 75.0 * (i as f32 / sr)).sin())
            .collect();
        let levels = analyzer.process_mono(&pulse, sr);
        assert!(levels.bass > levels.treble);
        assert!(!levels.is_silent);
        assert!(levels.beat_count >= 1);
    }
}
