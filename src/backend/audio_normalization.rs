const TARGET_RMS: f64 = 0.12;
const MAX_GAIN: f64 = 4.0;
const PEAK_CEILING: f64 = 0.95;

/// Returns an RMS normalization gain constrained by the decoded sample peak.
pub fn gain_for_samples(samples: impl Iterator<Item = f32>) -> f32 {
    let mut square_sum = 0.0f64;
    let mut peak = 0.0f64;
    let mut count = 0u64;

    for sample in samples.filter(|sample| sample.is_finite()) {
        let value = f64::from(sample);
        square_sum += value * value;
        peak = peak.max(value.abs());
        count += 1;
    }

    if count == 0 || peak <= f64::EPSILON {
        return 1.0;
    }

    let rms = (square_sum / count as f64).sqrt();
    if rms <= f64::EPSILON {
        return 1.0;
    }

    (TARGET_RMS / rms)
        .min(MAX_GAIN)
        .min(PEAK_CEILING / peak)
        .clamp(0.05, MAX_GAIN) as f32
}

#[cfg(test)]
mod tests {
    use super::gain_for_samples;

    #[test]
    fn normalizes_quieter_tracks_more_than_louder_tracks() {
        let quiet = gain_for_samples(std::iter::repeat_n(0.02, 48_000));
        let loud = gain_for_samples(std::iter::repeat_n(0.5, 48_000));

        assert!(quiet > loud);
        assert!((quiet * 0.02 - 0.08).abs() < 0.001);
        assert!((loud * 0.5 - 0.12).abs() < 0.001);
    }

    #[test]
    fn peak_constraint_prevents_normalization_from_clipping_samples() {
        let gain = gain_for_samples([0.001, -0.001, 0.99].into_iter());
        assert!(gain * 0.99 <= 0.950_001);
    }

    #[test]
    fn silence_and_non_finite_samples_use_unity_gain() {
        assert_eq!(gain_for_samples([0.0, 0.0].into_iter()), 1.0);
        assert_eq!(gain_for_samples([f32::NAN, f32::INFINITY].into_iter()), 1.0);
    }
}
