use std::ops::Range;

use ebur128::{EbuR128, Mode};
use shared::AppError;

/* ITU-R BS.1770 integrated loudness of the speech, the level the AES recommends for spoken-word streams, and a true-peak ceiling that leaves room for the overshoot of AAC encoding. */
const TARGET_LOUDNESS_LUFS: f64 = -18.0;
pub const TRUE_PEAK_CEILING_DBTP: f64 = -1.5;
const LOUDNESS_TOLERANCE_LU: f64 = 0.2;
const ADJUSTMENT_ROUND_LIMIT: usize = 4;
const LIMITER_LOOKAHEAD_SECONDS: f64 = 0.002;
const LIMITER_RELEASE_SECONDS: f64 = 0.08;
const MILLISECONDS_PER_SECOND: f64 = 1000.0;
const MINIMUM_GATING_BLOCK_MILLISECONDS: u32 = 400;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoudnessMeasurement {
    pub loudness_lufs: f64,
    pub true_peak_dbtp: f64,
}

/* Gated integrated loudness needs one 400 ms block; a shorter clip is measured over its whole length, ungated. */
pub fn measure_loudness(samples: &[f32], sample_rate: u32) -> Result<LoudnessMeasurement, AppError> {
    let duration_milliseconds: u32 = (samples.len() as f64 / f64::from(sample_rate) * MILLISECONDS_PER_SECOND).ceil() as u32;
    let mut analyzer: EbuR128 = EbuR128::new(1, sample_rate, Mode::I | Mode::TRUE_PEAK).map_err(loudness_failure)?;

    analyzer.set_max_window(duration_milliseconds.max(MINIMUM_GATING_BLOCK_MILLISECONDS)).map_err(loudness_failure)?;
    analyzer.add_frames_f32(samples).map_err(loudness_failure)?;

    let gated_loudness: f64 = analyzer.loudness_global().map_err(loudness_failure)?;
    let loudness_lufs: f64 = if gated_loudness.is_finite() {
        gated_loudness
    } else {
        analyzer.loudness_window(duration_milliseconds).map_err(loudness_failure)?
    };
    let true_peak: f64 = analyzer.true_peak(0).map_err(loudness_failure)?;

    Ok(LoudnessMeasurement {
        loudness_lufs,
        true_peak_dbtp: amplitude_to_decibels(true_peak),
    })
}

/// `samples` brought to `TARGET_LOUDNESS_LUFS` over the `speech` range, with peaks limited to `TRUE_PEAK_CEILING_DBTP`.
pub fn normalized(samples: &[f32], speech: Range<usize>, sample_rate: u32) -> Result<Vec<f32>, AppError> {
    let speech_measurement: LoudnessMeasurement = measure_loudness(&samples[speech.clone()], sample_rate)?;

    if !speech_measurement.loudness_lufs.is_finite() {
        return Ok(samples.to_vec());
    }

    let mut gain_decibels: f64 = TARGET_LOUDNESS_LUFS - speech_measurement.loudness_lufs;
    let mut limiter_ceiling_dbtp: f64 = TRUE_PEAK_CEILING_DBTP;
    let mut output: Vec<f32> = Vec::new();

    for _ in 0..ADJUSTMENT_ROUND_LIMIT {
        output = limited(samples, decibels_to_amplitude(gain_decibels), decibels_to_amplitude(limiter_ceiling_dbtp), sample_rate);

        let output_speech: LoudnessMeasurement = measure_loudness(&output[speech.clone()], sample_rate)?;
        let output_true_peak_dbtp: f64 = measure_loudness(&output, sample_rate)?.true_peak_dbtp;
        let loudness_shortfall: f64 = TARGET_LOUDNESS_LUFS - output_speech.loudness_lufs;
        let true_peak_excess: f64 = output_true_peak_dbtp - TRUE_PEAK_CEILING_DBTP;

        if loudness_shortfall.abs() <= LOUDNESS_TOLERANCE_LU && true_peak_excess <= 0.0 {
            return Ok(output);
        }

        gain_decibels += loudness_shortfall;
        limiter_ceiling_dbtp -= true_peak_excess.max(0.0);
    }

    within_true_peak_ceiling(output, sample_rate)
}

/* Limiting lowers the level between the peaks too, so rounds that end short of the target settle for the ceiling. */
fn within_true_peak_ceiling(output: Vec<f32>, sample_rate: u32) -> Result<Vec<f32>, AppError> {
    let true_peak_excess: f64 = measure_loudness(&output, sample_rate)?.true_peak_dbtp - TRUE_PEAK_CEILING_DBTP;

    if true_peak_excess > 0.0 {
        return Ok(with_gain(&output, -true_peak_excess));
    }

    Ok(output)
}

pub fn with_gain(samples: &[f32], gain_decibels: f64) -> Vec<f32> {
    let scale: f32 = decibels_to_amplitude(gain_decibels);

    samples.iter().map(|sample| sample * scale).collect()
}

/* The gain envelope is never above the gain any sample needs to stay under the ceiling. */
fn limited(samples: &[f32], gain: f32, ceiling: f32, sample_rate: u32) -> Vec<f32> {
    let amplified_samples: Vec<f32> = samples.iter().map(|sample| sample * gain).collect();
    let required_gains: Vec<f32> = amplified_samples
        .iter()
        .map(|sample| if sample.abs() > ceiling { ceiling / sample.abs() } else { 1.0 })
        .collect();
    let lookahead_samples: usize = ((LIMITER_LOOKAHEAD_SECONDS * f64::from(sample_rate)) as usize).max(1);
    let window_minimum_gains: Vec<f32> = sliding_minimum(&required_gains, lookahead_samples);
    let smoothed_gains: Vec<f32> = centered_mean(&window_minimum_gains, lookahead_samples / 2);
    let release_coefficient: f32 = (1.0 - (-1.0 / (LIMITER_RELEASE_SECONDS * f64::from(sample_rate))).exp()) as f32;

    let mut gain_envelope: f32 = 1.0;
    let mut limited_samples: Vec<f32> = Vec::with_capacity(amplified_samples.len());

    for (sample, smoothed_gain) in amplified_samples.iter().zip(smoothed_gains) {
        let released_gain: f32 = gain_envelope + (1.0 - gain_envelope) * release_coefficient;

        gain_envelope = released_gain.min(smoothed_gain);
        limited_samples.push(sample * gain_envelope);
    }

    limited_samples
}

fn sliding_minimum(values: &[f32], radius: usize) -> Vec<f32> {
    (0..values.len())
        .map(|index| {
            let window: &[f32] = &values[index.saturating_sub(radius)..(index + radius + 1).min(values.len())];

            window.iter().copied().fold(f32::INFINITY, f32::min)
        })
        .collect()
}

fn centered_mean(values: &[f32], radius: usize) -> Vec<f32> {
    (0..values.len())
        .map(|index| {
            let window: &[f32] = &values[index.saturating_sub(radius)..(index + radius + 1).min(values.len())];

            window.iter().sum::<f32>() / window.len() as f32
        })
        .collect()
}

fn decibels_to_amplitude(decibels: f64) -> f32 {
    10.0_f64.powf(decibels / 20.0) as f32
}

fn amplitude_to_decibels(amplitude: f64) -> f64 {
    20.0 * amplitude.log10()
}

fn loudness_failure(error: ebur128::Error) -> AppError {
    AppError::from(format!("loudness measurement failed; [detail={error}]"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_RATE: u32 = 24_000;

    fn sine(frequency: f64, amplitude: f64, seconds: f64) -> Vec<f32> {
        let sample_count: usize = (seconds * f64::from(SAMPLE_RATE)) as usize;

        (0..sample_count)
            .map(|index| (amplitude * (std::f64::consts::TAU * frequency * index as f64 / f64::from(SAMPLE_RATE)).sin()) as f32)
            .collect()
    }

    #[test]
    fn normalized_brings_quiet_speech_to_the_target_loudness() {
        let samples: Vec<f32> = sine(440.0, 0.01, 2.0);

        let output: Vec<f32> = normalized(&samples, 0..samples.len(), SAMPLE_RATE).unwrap();
        let measurement: LoudnessMeasurement = measure_loudness(&output, SAMPLE_RATE).unwrap();

        assert!((measurement.loudness_lufs - TARGET_LOUDNESS_LUFS).abs() <= LOUDNESS_TOLERANCE_LU);
    }

    #[test]
    fn normalized_keeps_sharp_peaks_under_the_true_peak_ceiling() {
        let mut samples: Vec<f32> = sine(300.0, 0.05, 2.0);

        for peak_index in (1_000..samples.len()).step_by(6_000) {
            samples[peak_index] = 0.9;
            samples[peak_index + 1] = -0.9;
        }

        let output: Vec<f32> = normalized(&samples, 0..samples.len(), SAMPLE_RATE).unwrap();
        let measurement: LoudnessMeasurement = measure_loudness(&output, SAMPLE_RATE).unwrap();

        assert!(measurement.true_peak_dbtp <= TRUE_PEAK_CEILING_DBTP + 0.01);
        assert!((measurement.loudness_lufs - TARGET_LOUDNESS_LUFS).abs() <= 1.0);
    }

    #[test]
    fn measure_loudness_measures_a_clip_shorter_than_a_gating_block() {
        let measurement: LoudnessMeasurement = measure_loudness(&sine(1_000.0, 0.1, 0.25), SAMPLE_RATE).unwrap();

        assert!((measurement.loudness_lufs - -23.0).abs() <= 0.3);
    }
}
