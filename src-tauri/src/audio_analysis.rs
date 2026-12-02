use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use serde::Serialize;

const ANALYSIS_BLOCK_FRAMES: usize = 512;
const BASS_CUTOFF_HZ: f32 = 180.0;
const MID_CUTOFF_HZ: f32 = 3_500.0;

#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct AudioAnalysisData {
    pub bass: f32,
    pub mid: f32,
    pub treble: f32,
    pub rms: f32,
}

pub struct SharedAudioAnalysis {
    enabled: AtomicBool,
    levels: [AtomicU32; 4],
}

impl Default for SharedAudioAnalysis {
    fn default() -> Self {
        Self {
            enabled: AtomicBool::new(true),
            levels: std::array::from_fn(|_| AtomicU32::new(0.0f32.to_bits())),
        }
    }
}

impl SharedAudioAnalysis {
    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.store(enabled, Ordering::Release);
        if !enabled {
            self.clear();
        }
    }

    fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::Acquire)
    }

    fn publish(&self, levels: AudioAnalysisData) {
        for (stored, value) in
            self.levels
                .iter()
                .zip([levels.bass, levels.mid, levels.treble, levels.rms])
        {
            stored.store(value.to_bits(), Ordering::Release);
        }
    }

    fn clear(&self) {
        self.publish(AudioAnalysisData::default());
    }

    pub fn snapshot(&self) -> AudioAnalysisData {
        if !self.is_enabled() {
            return AudioAnalysisData::default();
        }

        AudioAnalysisData {
            bass: f32::from_bits(self.levels[0].load(Ordering::Acquire)),
            mid: f32::from_bits(self.levels[1].load(Ordering::Acquire)),
            treble: f32::from_bits(self.levels[2].load(Ordering::Acquire)),
            rms: f32::from_bits(self.levels[3].load(Ordering::Acquire)),
        }
    }
}

#[derive(Clone, Copy, Default)]
struct ChannelFilters {
    bass: f32,
    low_mid: f32,
}

pub struct AudioAnalyzer {
    shared: Arc<SharedAudioAnalysis>,
    channels: Vec<ChannelFilters>,
    bass_coefficient: f32,
    mid_coefficient: f32,
    frames_in_block: usize,
    sample_count: usize,
    sum_squares: [f64; 4],
    smoothed: AudioAnalysisData,
    was_enabled: bool,
}

impl AudioAnalyzer {
    pub fn new(sample_rate: u32, channels: u16, shared: Arc<SharedAudioAnalysis>) -> Self {
        let sample_rate = sample_rate.max(1) as f32;
        let channel_count = usize::from(channels.max(1));
        shared.clear();

        Self {
            shared,
            channels: (0..channel_count)
                .map(|_| ChannelFilters::default())
                .collect(),
            bass_coefficient: low_pass_coefficient(BASS_CUTOFF_HZ, sample_rate),
            mid_coefficient: low_pass_coefficient(MID_CUTOFF_HZ, sample_rate),
            frames_in_block: 0,
            sample_count: 0,
            sum_squares: [0.0; 4],
            smoothed: AudioAnalysisData::default(),
            was_enabled: true,
        }
    }

    pub fn process_sample(&mut self, sample: f32, channel_index: usize) {
        if !self.shared.is_enabled() {
            if self.was_enabled {
                self.reset_filters();
                self.was_enabled = false;
            }
            return;
        }

        if !self.was_enabled {
            self.reset_filters();
            self.was_enabled = true;
        }

        let sample = if sample.is_finite() { sample } else { 0.0 };
        let channel = channel_index % self.channels.len();
        let filters = &mut self.channels[channel];
        filters.bass += self.bass_coefficient * (sample - filters.bass);
        filters.low_mid += self.mid_coefficient * (sample - filters.low_mid);

        let bands = [
            filters.bass,
            filters.low_mid - filters.bass,
            sample - filters.low_mid,
            sample,
        ];
        for (sum, band) in self.sum_squares.iter_mut().zip(bands) {
            *sum += f64::from(band) * f64::from(band);
        }
        self.sample_count += 1;

        if channel_index % self.channels.len() == self.channels.len() - 1 {
            self.frames_in_block += 1;
            if self.frames_in_block >= ANALYSIS_BLOCK_FRAMES {
                self.publish_block();
            }
        }
    }

    fn publish_block(&mut self) {
        if self.sample_count == 0 {
            return;
        }
        let inverse_count = 1.0 / self.sample_count as f64;
        let values = self
            .sum_squares
            .map(|sum| (sum * inverse_count).sqrt() as f32);
        let targets = AudioAnalysisData {
            bass: values[0],
            mid: values[1],
            treble: values[2],
            rms: values[3],
        };
        self.smoothed = AudioAnalysisData {
            bass: smooth(self.smoothed.bass, targets.bass),
            mid: smooth(self.smoothed.mid, targets.mid),
            treble: smooth(self.smoothed.treble, targets.treble),
            rms: smooth(self.smoothed.rms, targets.rms),
        };
        self.shared.publish(self.smoothed);
        self.frames_in_block = 0;
        self.sample_count = 0;
        self.sum_squares = [0.0; 4];
    }

    fn reset_filters(&mut self) {
        self.channels.fill(ChannelFilters::default());
        self.frames_in_block = 0;
        self.sample_count = 0;
        self.sum_squares = [0.0; 4];
        self.smoothed = AudioAnalysisData::default();
    }
}

fn low_pass_coefficient(cutoff_hz: f32, sample_rate: f32) -> f32 {
    1.0 - (-std::f32::consts::TAU * cutoff_hz / sample_rate).exp()
}

fn smooth(previous: f32, target: f32) -> f32 {
    let response = if target > previous { 0.35 } else { 0.14 };
    previous + (target - previous) * response
}

#[cfg(test)]
mod tests {
    use super::*;

    fn analyze_sine(frequency_hz: f32) -> AudioAnalysisData {
        let sample_rate = 48_000;
        let shared = Arc::new(SharedAudioAnalysis::default());
        let mut analyzer = AudioAnalyzer::new(sample_rate, 2, Arc::clone(&shared));
        for frame in 0..(ANALYSIS_BLOCK_FRAMES * 12) {
            let sample = 0.25
                * (std::f32::consts::TAU * frequency_hz * frame as f32 / sample_rate as f32).sin();
            analyzer.process_sample(sample, 0);
            analyzer.process_sample(sample, 1);
        }
        shared.snapshot()
    }

    #[test]
    fn low_and_high_frequencies_activate_distinct_bands() {
        let bass = analyze_sine(90.0);
        let treble = analyze_sine(8_000.0);

        assert!(bass.bass > bass.treble * 4.0, "{bass:?}");
        assert!(treble.treble > treble.bass * 4.0, "{treble:?}");
        assert!(bass.rms > 0.1 && treble.rms > 0.1);
    }

    #[test]
    fn disabling_analysis_clears_and_stops_publishing_levels() {
        let shared = Arc::new(SharedAudioAnalysis::default());
        let mut analyzer = AudioAnalyzer::new(48_000, 2, Arc::clone(&shared));
        for frame in 0..ANALYSIS_BLOCK_FRAMES * 2 {
            let sample = (std::f32::consts::TAU * 90.0 * frame as f32 / 48_000.0).sin();
            analyzer.process_sample(sample, 0);
            analyzer.process_sample(sample, 1);
        }
        assert!(shared.snapshot().rms > 0.0);

        shared.set_enabled(false);
        for frame in 0..ANALYSIS_BLOCK_FRAMES * 2 {
            let sample = (std::f32::consts::TAU * 90.0 * frame as f32 / 48_000.0).sin();
            analyzer.process_sample(sample, 0);
            analyzer.process_sample(sample, 1);
        }
        assert_eq!(shared.snapshot().rms, 0.0);
    }
}
