const FRAMES_PER_SECOND: u32 = 100;
const SILENT_MEAN_SQUARE: f64 = 1e-12;

/// When a frame counts as sound rather than silence.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VoicedFrameThreshold {
    /// Below the level of the loudest frame of the audio.
    pub silence_below_peak_decibels: f64,
    /// A frame quieter than this, in dB relative to full scale, is silence however quiet the rest is.
    pub silence_floor_dbfs: f64,
}

/// The number of samples in one of the 10 ms frames that `voiced_frames` judges.
pub fn frame_sample_count(sample_rate: u32) -> usize {
    (sample_rate / FRAMES_PER_SECOND).max(1) as usize
}

pub fn frame_count_for_seconds(seconds: f64) -> usize {
    (seconds * f64::from(FRAMES_PER_SECOND)).round() as usize
}

/// Whether each 10 ms frame of `samples`, full scale at 1.0, holds sound under `threshold`.
pub fn voiced_frames(samples: &[f32], sample_rate: u32, threshold: VoicedFrameThreshold) -> Vec<bool> {
    let frame_levels: Vec<f64> = samples.chunks(frame_sample_count(sample_rate)).map(frame_level_dbfs).collect();
    let peak_level: f64 = frame_levels.iter().copied().fold(f64::NEG_INFINITY, f64::max);

    frame_levels
        .iter()
        .map(|level| *level >= peak_level - threshold.silence_below_peak_decibels && *level >= threshold.silence_floor_dbfs)
        .collect()
}

fn frame_level_dbfs(frame: &[f32]) -> f64 {
    let mean_square: f64 = frame.iter().map(|sample| f64::from(*sample).powi(2)).sum::<f64>() / frame.len() as f64;

    10.0 * (mean_square + SILENT_MEAN_SQUARE).log10()
}

#[cfg(test)]
mod tests {
    use super::*;

    const THRESHOLD: VoicedFrameThreshold = VoicedFrameThreshold {
        silence_below_peak_decibels: 40.0,
        silence_floor_dbfs: -60.0,
    };

    const SAMPLE_RATE: u32 = 1_000;

    fn frames_of_amplitudes(frame_amplitudes: &[f32]) -> Vec<f32> {
        frame_amplitudes
            .iter()
            .flat_map(|amplitude| (0..frame_sample_count(SAMPLE_RATE)).map(move |index| if index % 2 == 0 { *amplitude } else { -*amplitude }))
            .collect()
    }

    #[test]
    fn voiced_frames_calls_a_frame_far_below_the_loudest_frame_silent() {
        let samples: Vec<f32> = frames_of_amplitudes(&[0.5, 0.004, 0.006]);

        assert_eq!(voiced_frames(&samples, SAMPLE_RATE, THRESHOLD), vec![true, false, true]);
    }

    #[test]
    fn voiced_frames_calls_a_frame_below_the_floor_silent_in_quiet_audio() {
        let samples: Vec<f32> = frames_of_amplitudes(&[0.01, 0.002, 0.0005]);

        assert_eq!(voiced_frames(&samples, SAMPLE_RATE, THRESHOLD), vec![true, true, false]);
    }
}
