use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

pub const EQUALIZER_BAND_COUNT: usize = 10;
pub const EQUALIZER_MIN_GAIN_DB: f32 = -12.0;
pub const EQUALIZER_MAX_GAIN_DB: f32 = 12.0;

const BAND_FREQUENCIES_HZ: [f32; EQUALIZER_BAND_COUNT] = [
    31.25, 62.5, 125.0, 250.0, 500.0, 1_000.0, 2_000.0, 4_000.0, 8_000.0, 16_000.0,
];
const PEAKING_Q: f32 = std::f32::consts::SQRT_2;
const PARAMETER_UPDATE_FRAMES: u32 = 64;
const GAIN_SMOOTHING_SECONDS: f32 = 0.025;
const BYPASS_SMOOTHING_SECONDS: f32 = 0.01;

pub struct EqualizerSettings {
    enabled: AtomicBool,
    gains_db: [AtomicU32; EQUALIZER_BAND_COUNT],
}

impl Default for EqualizerSettings {
    fn default() -> Self {
        Self {
            enabled: AtomicBool::new(false),
            gains_db: std::array::from_fn(|_| AtomicU32::new(0.0f32.to_bits())),
        }
    }
}

impl EqualizerSettings {
    pub fn update(&self, enabled: bool, gains_db: &[f32; EQUALIZER_BAND_COUNT]) {
        for (stored, gain) in self.gains_db.iter().zip(gains_db) {
            stored.store(gain.to_bits(), Ordering::Release);
        }
        self.enabled.store(enabled, Ordering::Release);
    }

    pub fn validate_gains(gains_db: &[f32]) -> Result<[f32; EQUALIZER_BAND_COUNT], String> {
        let gains: [f32; EQUALIZER_BAND_COUNT] = gains_db.try_into().map_err(|_| {
            format!("The equalizer requires exactly {EQUALIZER_BAND_COUNT} band values")
        })?;
        if gains.iter().any(|gain| {
            !gain.is_finite() || !(EQUALIZER_MIN_GAIN_DB..=EQUALIZER_MAX_GAIN_DB).contains(gain)
        }) {
            return Err(format!(
                "Equalizer gains must be finite values between {EQUALIZER_MIN_GAIN_DB} and {EQUALIZER_MAX_GAIN_DB} dB"
            ));
        }
        Ok(gains)
    }
}

#[derive(Clone, Copy, PartialEq)]
struct BiquadCoefficients {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
}

impl BiquadCoefficients {
    const IDENTITY: Self = Self {
        b0: 1.0,
        b1: 0.0,
        b2: 0.0,
        a1: 0.0,
        a2: 0.0,
    };

    fn peaking(frequency_hz: f32, sample_rate: f32, q: f32, gain_db: f32) -> Self {
        if sample_rate <= 0.0 || frequency_hz <= 0.0 || frequency_hz >= sample_rate * 0.49 {
            return Self::IDENTITY;
        }

        let a = 10.0f32.powf(gain_db / 40.0);
        let omega = std::f32::consts::TAU * frequency_hz / sample_rate;
        let sin = omega.sin();
        let cos = omega.cos();
        let alpha = sin / (2.0 * q);
        let a0 = 1.0 + alpha / a;

        Self {
            b0: (1.0 + alpha * a) / a0,
            b1: (-2.0 * cos) / a0,
            b2: (1.0 - alpha * a) / a0,
            a1: (-2.0 * cos) / a0,
            a2: (1.0 - alpha / a) / a0,
        }
    }

    #[cfg(test)]
    fn is_stable(self) -> bool {
        self.a2.abs() < 1.0 && 1.0 + self.a1 + self.a2 > 0.0 && 1.0 - self.a1 + self.a2 > 0.0
    }

    #[cfg(test)]
    fn response_db(self, frequency_hz: f32, sample_rate: f32) -> f32 {
        if self == Self::IDENTITY {
            return 0.0;
        }
        let omega = std::f32::consts::TAU * frequency_hz / sample_rate;
        let cos1 = omega.cos();
        let sin1 = omega.sin();
        let cos2 = (2.0 * omega).cos();
        let sin2 = (2.0 * omega).sin();
        let numerator_real = self.b0 + self.b1 * cos1 + self.b2 * cos2;
        let numerator_imaginary = -self.b1 * sin1 - self.b2 * sin2;
        let denominator_real = 1.0 + self.a1 * cos1 + self.a2 * cos2;
        let denominator_imaginary = -self.a1 * sin1 - self.a2 * sin2;
        let magnitude = ((numerator_real.powi(2) + numerator_imaginary.powi(2))
            / (denominator_real.powi(2) + denominator_imaginary.powi(2)))
        .sqrt();
        20.0 * magnitude.log10()
    }
}

#[derive(Clone, Copy, Default)]
struct FilterState {
    z1: f32,
    z2: f32,
}

struct PeakingBand {
    frequency_hz: f32,
    coefficients: BiquadCoefficients,
    states: Vec<FilterState>,
    smoothed_gain_db: f32,
}

impl PeakingBand {
    fn process(&mut self, input: f32, channel: usize) -> f32 {
        let state = &mut self.states[channel];
        let output = self.coefficients.b0 * input + state.z1;
        state.z1 = self.coefficients.b1 * input - self.coefficients.a1 * output + state.z2;
        state.z2 = self.coefficients.b2 * input - self.coefficients.a2 * output;
        if output.is_finite() {
            output
        } else {
            *state = FilterState::default();
            input
        }
    }
}

pub struct EqualizerProcessor {
    settings: Arc<EqualizerSettings>,
    bands: [PeakingBand; EQUALIZER_BAND_COUNT],
    sample_rate: f32,
    wet_mix: f32,
    frames_until_update: u32,
    gain_smoothing: f32,
    bypass_smoothing: f32,
}

impl EqualizerProcessor {
    pub fn new(sample_rate: u32, channels: u16, settings: Arc<EqualizerSettings>) -> Self {
        let rate = sample_rate.max(1) as f32;
        let channel_count = usize::from(channels.max(1));
        Self {
            settings,
            bands: std::array::from_fn(|index| PeakingBand {
                frequency_hz: BAND_FREQUENCIES_HZ[index],
                coefficients: BiquadCoefficients::IDENTITY,
                states: vec![FilterState::default(); channel_count],
                smoothed_gain_db: 0.0,
            }),
            sample_rate: rate,
            wet_mix: 0.0,
            frames_until_update: 0,
            gain_smoothing: 1.0
                - (-(PARAMETER_UPDATE_FRAMES as f32) / (rate * GAIN_SMOOTHING_SECONDS)).exp(),
            bypass_smoothing: 1.0
                - (-(PARAMETER_UPDATE_FRAMES as f32) / (rate * BYPASS_SMOOTHING_SECONDS)).exp(),
        }
    }

    fn update_parameters(&mut self) {
        let target_enabled = self.settings.enabled.load(Ordering::Acquire);
        let target_mix = if target_enabled { 1.0 } else { 0.0 };
        self.wet_mix += (target_mix - self.wet_mix) * self.bypass_smoothing;

        for (index, band) in self.bands.iter_mut().enumerate() {
            let target_gain = f32::from_bits(self.settings.gains_db[index].load(Ordering::Acquire));
            let previous_gain = band.smoothed_gain_db;
            let remaining_gain = target_gain - previous_gain;
            band.smoothed_gain_db = if remaining_gain.abs() < 0.001 {
                target_gain
            } else {
                previous_gain + remaining_gain * self.gain_smoothing
            };
            if (band.smoothed_gain_db - previous_gain).abs() > 0.0001 {
                band.coefficients = BiquadCoefficients::peaking(
                    band.frequency_hz,
                    self.sample_rate,
                    PEAKING_Q,
                    band.smoothed_gain_db,
                );
            }
        }
    }

    pub fn process_sample(&mut self, input: f32, channel: usize) -> f32 {
        let channel = channel.min(self.bands[0].states.len() - 1);
        if channel == 0 {
            if self.frames_until_update == 0 {
                self.update_parameters();
                self.frames_until_update = PARAMETER_UPDATE_FRAMES;
            }
            self.frames_until_update -= 1;
        }

        let mut filtered = input;
        for band in &mut self.bands {
            filtered = band.process(filtered, channel);
        }
        input + (filtered - input) * self.wet_mix
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(enabled: bool, gain_index: usize, gain: f32) -> Arc<EqualizerSettings> {
        let settings = Arc::new(EqualizerSettings::default());
        let mut gains = [0.0; EQUALIZER_BAND_COUNT];
        gains[gain_index] = gain;
        settings.update(enabled, &gains);
        settings
    }

    #[test]
    fn peaking_coefficients_are_stable_and_flat_at_zero_gain() {
        for rate in [22_050.0, 44_100.0, 48_000.0, 96_000.0] {
            for frequency in BAND_FREQUENCIES_HZ {
                let coefficients = BiquadCoefficients::peaking(frequency, rate, PEAKING_Q, 0.0);
                assert!(coefficients.is_stable());
                assert!((coefficients.response_db(frequency.min(rate * 0.4), rate)).abs() < 0.001);
            }
        }
    }

    #[test]
    fn peaking_filter_boosts_and_cuts_its_center_frequency() {
        let boost = BiquadCoefficients::peaking(1_000.0, 48_000.0, PEAKING_Q, 6.0);
        let cut = BiquadCoefficients::peaking(1_000.0, 48_000.0, PEAKING_Q, -6.0);
        assert!((boost.response_db(1_000.0, 48_000.0) - 6.0).abs() < 0.01);
        assert!((cut.response_db(1_000.0, 48_000.0) + 6.0).abs() < 0.01);
        assert!(boost.response_db(125.0, 48_000.0) < 1.0);
    }

    #[test]
    fn bypass_is_dry_and_stereo_filter_states_are_independent() {
        let bypass = settings(false, 5, 10.0);
        let mut bypass_processor = EqualizerProcessor::new(48_000, 2, bypass);
        for (index, input) in [0.5, -0.25, 0.125, 0.0].into_iter().enumerate() {
            assert_eq!(bypass_processor.process_sample(input, index % 2), input);
        }

        let enabled = settings(true, 5, 10.0);
        let mut processor = EqualizerProcessor::new(48_000, 2, enabled);
        for frame in 0..2_000 {
            let left = if frame == 0 { 0.5 } else { 0.0 };
            let left = processor.process_sample(left, 0);
            let right = processor.process_sample(0.0, 1);
            assert_eq!(right, 0.0);
            assert!(left.is_finite());
        }
    }

    #[test]
    fn runtime_parameter_updates_are_smoothed_and_applied() {
        let settings = Arc::new(EqualizerSettings::default());
        let mut processor = EqualizerProcessor::new(48_000, 1, Arc::clone(&settings));
        settings.update(true, &[0.0, 0.0, 0.0, 0.0, 0.0, 9.0, 0.0, 0.0, 0.0, 0.0]);

        let mut input_energy = 0.0;
        let mut output_energy = 0.0;
        for frame in 0..12_000 {
            let input = (std::f32::consts::TAU * 1_000.0 * frame as f32 / 48_000.0).sin();
            let output = processor.process_sample(input, 0);
            assert!(output.is_finite());
            if frame >= 6_000 {
                input_energy += input * input;
                output_energy += output * output;
            }
        }
        let gain_ratio = (output_energy / input_energy).sqrt();
        assert!(
            gain_ratio > 1.8,
            "runtime gain update did not boost the selected frequency: {gain_ratio}"
        );
        assert!(
            processor.bands[5].smoothed_gain_db <= 9.0 && processor.bands[5].smoothed_gain_db > 8.5,
            "gain transition did not converge smoothly"
        );
    }

    #[test]
    fn rejects_invalid_band_counts_and_gain_values() {
        assert!(EqualizerSettings::validate_gains(&[0.0; 9]).is_err());
        assert!(
            EqualizerSettings::validate_gains(&[
                f32::NAN,
                0.0,
                0.0,
                0.0,
                0.0,
                0.0,
                0.0,
                0.0,
                0.0,
                0.0
            ])
            .is_err()
        );
        assert!(
            EqualizerSettings::validate_gains(&[12.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0])
                .is_err()
        );
    }

    #[test]
    fn all_sample_rates_keep_filter_coefficients_finite_and_stable() {
        for rate in [22_050, 32_000, 44_100, 48_000, 96_000, 192_000] {
            let params = settings(true, 9, 12.0);
            let mut processor = EqualizerProcessor::new(rate, 2, params);
            for frame in 0..(rate / 10) {
                let input = if frame == 0 { 0.75 } else { 0.0 };
                assert!(processor.process_sample(input, 0).is_finite());
                assert!(processor.process_sample(input, 1).is_finite());
            }
            assert!(
                processor
                    .bands
                    .iter()
                    .all(|band| band.coefficients.is_stable())
            );
        }
    }
}
