use crate::zonos::wav_file::MonoPcmAudio;

const FRAMES_PER_SECOND: u32 = 100;
const SILENCE_BELOW_PEAK_DECIBELS: f64 = 40.0;
const MINIMUM_PAUSE_FRAMES: usize = 15;
const MAXIMUM_RUN_ON_FRAMES: usize = 150;
const KEPT_PAUSE_FRAMES: usize = 5;

/* ZONOS3-Mini sometimes goes on for a second after a short sentence's last word, usually after a pause; a cut there is checked by speech recognition again. */
/// `audio` cut shortly into its last pause, when at most `MAXIMUM_RUN_ON_FRAMES` of sound follow that pause.
pub fn without_trailing_run_on(audio: &MonoPcmAudio) -> Option<MonoPcmAudio> {
    let frame_samples: usize = (audio.sample_rate / FRAMES_PER_SECOND) as usize;
    let voiced_frames: Vec<bool> = voiced_frames(&audio.samples, frame_samples);
    let first_voiced: usize = voiced_frames.iter().position(|voiced| *voiced)?;
    let last_voiced: usize = voiced_frames.iter().rposition(|voiced| *voiced)?;
    let pause_start: usize = last_pause_start(&voiced_frames, first_voiced, last_voiced)?;

    let cut_sample: usize = ((pause_start + KEPT_PAUSE_FRAMES) * frame_samples).min(audio.samples.len());

    Some(MonoPcmAudio {
        sample_rate: audio.sample_rate,
        samples: audio.samples[..cut_sample].to_vec(),
    })
}

fn voiced_frames(samples: &[i16], frame_samples: usize) -> Vec<bool> {
    let frame_levels: Vec<f64> = samples
        .chunks(frame_samples.max(1))
        .map(|frame| {
            let mean_square: f64 = frame.iter().map(|sample| (f64::from(*sample) / f64::from(i16::MAX)).powi(2)).sum::<f64>() / frame.len() as f64;

            10.0 * (mean_square + 1e-12).log10()
        })
        .collect();
    let peak_level: f64 = frame_levels.iter().copied().fold(f64::NEG_INFINITY, f64::max);

    frame_levels.iter().map(|level| *level >= peak_level - SILENCE_BELOW_PEAK_DECIBELS).collect()
}

/// The first frame of the last pause of at least `MINIMUM_PAUSE_FRAMES` inside the sound, when the sound after it is short enough to be a run-on.
fn last_pause_start(voiced_frames: &[bool], first_voiced: usize, last_voiced: usize) -> Option<usize> {
    let mut pause_end: usize = last_voiced;

    while pause_end > first_voiced {
        if voiced_frames[pause_end - 1] {
            pause_end -= 1;
            continue;
        }

        let pause_start: usize = (first_voiced..pause_end).rev().find(|frame| voiced_frames[*frame]).map_or(first_voiced, |frame| frame + 1);
        let pause_is_long_enough: bool = pause_end - pause_start >= MINIMUM_PAUSE_FRAMES;

        if last_voiced + 1 - pause_end > MAXIMUM_RUN_ON_FRAMES {
            return None;
        }

        if pause_is_long_enough {
            return Some(pause_start);
        }

        pause_end = pause_start;
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_RATE: u32 = 1_000;

    fn audio_of(segments: &[(bool, usize)]) -> MonoPcmAudio {
        let frame_samples: usize = (SAMPLE_RATE / FRAMES_PER_SECOND) as usize;
        let samples: Vec<i16> = segments
            .iter()
            .flat_map(|(voiced, frames)| {
                let level: i16 = if *voiced { 8_000 } else { 0 };

                (0..frames * frame_samples).map(move |index| if index % 2 == 0 { level } else { -level })
            })
            .collect();

        MonoPcmAudio {
            sample_rate: SAMPLE_RATE,
            samples,
        }
    }

    #[test]
    fn without_trailing_run_on_cuts_into_a_pause_before_a_short_ending() {
        let audio: MonoPcmAudio = audio_of(&[(false, 20), (true, 100), (false, 30), (true, 60), (false, 10)]);

        let trimmed: MonoPcmAudio = without_trailing_run_on(&audio).unwrap();

        assert_eq!(trimmed.samples.len(), (120 + KEPT_PAUSE_FRAMES) * 10);
    }

    #[test]
    fn without_trailing_run_on_keeps_audio_whose_last_pause_is_followed_by_long_speech() {
        let audio: MonoPcmAudio = audio_of(&[(true, 100), (false, 30), (true, 200)]);

        assert!(without_trailing_run_on(&audio).is_none());
    }

    #[test]
    fn without_trailing_run_on_ignores_a_pause_shorter_than_the_minimum() {
        let audio: MonoPcmAudio = audio_of(&[(true, 100), (false, 5), (true, 60)]);

        assert!(without_trailing_run_on(&audio).is_none());
    }
}
