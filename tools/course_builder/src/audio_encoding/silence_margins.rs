use std::ops::Range;

use crate::audio_encoding::speech_frames::{self, VoicedFrameThreshold};

/* Lower than the 40 dB a listener hears as the edge of speech, so a soft onset or a fading final consonant stays inside the span. */
const SPEECH_THRESHOLD: VoicedFrameThreshold = VoicedFrameThreshold {
    silence_below_peak_decibels: 50.0,
    silence_floor_dbfs: -70.0,
};
const LEADING_MARGIN_SECONDS: f64 = 0.10;
const TRAILING_MARGIN_SECONDS: f64 = 0.15;
const EDGE_FADE_SECONDS: f64 = 0.01;
/* A sound this short at either end, this far from the rest, is a click or a breath, not speech. */
const STRAY_SOUND_MAXIMUM_SECONDS: f64 = 0.06;
const STRAY_SOUND_MINIMUM_GAP_SECONDS: f64 = 0.25;

/// A clip with `LEADING_MARGIN_SECONDS` before its speech and `TRAILING_MARGIN_SECONDS` after it.
#[derive(Debug, Clone, PartialEq)]
pub struct FramedSpeech {
    pub samples: Vec<f32>,
    pub speech: Range<usize>,
}

/// The samples from the first to the last frame of speech, or `None` when `samples` hold no sound.
pub fn speech_span(samples: &[f32], sample_rate: u32) -> Option<Range<usize>> {
    let voiced_frames: Vec<bool> = speech_frames::voiced_frames(samples, sample_rate, SPEECH_THRESHOLD);
    let sound_runs: Vec<Range<usize>> = sound_runs(&voiced_frames);
    let speech_runs: &[Range<usize>] = without_stray_edge_sounds(&sound_runs);
    let first_run: &Range<usize> = speech_runs.first()?;
    let last_run: &Range<usize> = speech_runs.last()?;
    let frame_samples: usize = speech_frames::frame_sample_count(sample_rate);

    Some(first_run.start * frame_samples..(last_run.end * frame_samples).min(samples.len()))
}

/// `samples` cut to `speech` and its margins; a margin the recording lacks is silence.
pub fn with_silence_margins(samples: &[f32], sample_rate: u32, speech: Range<usize>) -> FramedSpeech {
    let leading_margin: usize = seconds_to_samples(LEADING_MARGIN_SECONDS, sample_rate);
    let trailing_margin: usize = seconds_to_samples(TRAILING_MARGIN_SECONDS, sample_rate);
    let kept_start: usize = speech.start.saturating_sub(leading_margin);
    let kept_end: usize = (speech.end + trailing_margin).min(samples.len());
    let leading_padding: usize = leading_margin - (speech.start - kept_start);
    let trailing_padding: usize = trailing_margin - (kept_end - speech.end);

    let mut framed_samples: Vec<f32> = Vec::with_capacity(leading_padding + (kept_end - kept_start) + trailing_padding);

    framed_samples.resize(leading_padding, 0.0);
    framed_samples.extend_from_slice(&samples[kept_start..kept_end]);
    framed_samples.resize(framed_samples.len() + trailing_padding, 0.0);
    fade_edges(&mut framed_samples, seconds_to_samples(EDGE_FADE_SECONDS, sample_rate));

    FramedSpeech {
        samples: framed_samples,
        speech: leading_margin..leading_margin + (speech.end - speech.start),
    }
}

fn seconds_to_samples(seconds: f64, sample_rate: u32) -> usize {
    (seconds * f64::from(sample_rate)).round() as usize
}

fn sound_runs(voiced_frames: &[bool]) -> Vec<Range<usize>> {
    let mut runs: Vec<Range<usize>> = Vec::new();
    let mut run_start: Option<usize> = None;

    for (frame_index, voiced) in voiced_frames.iter().enumerate() {
        match (run_start, *voiced) {
            (None, true) => run_start = Some(frame_index),
            (Some(start), false) => {
                runs.push(start..frame_index);
                run_start = None;
            },
            _ => {},
        }
    }

    if let Some(start) = run_start {
        runs.push(start..voiced_frames.len());
    }

    runs
}

fn without_stray_edge_sounds(sound_runs: &[Range<usize>]) -> &[Range<usize>] {
    let stray_maximum_frames: usize = speech_frames::frame_count_for_seconds(STRAY_SOUND_MAXIMUM_SECONDS);
    let minimum_gap_frames: usize = speech_frames::frame_count_for_seconds(STRAY_SOUND_MINIMUM_GAP_SECONDS);
    let is_stray = |run: &Range<usize>, gap_frames: usize| run.len() <= stray_maximum_frames && gap_frames >= minimum_gap_frames;
    let mut runs: &[Range<usize>] = sound_runs;

    while runs.len() > 1 && is_stray(&runs[0], runs[1].start - runs[0].end) {
        runs = &runs[1..];
    }

    while runs.len() > 1 && is_stray(&runs[runs.len() - 1], runs[runs.len() - 1].start - runs[runs.len() - 2].end) {
        runs = &runs[..runs.len() - 1];
    }

    runs
}

fn fade_edges(samples: &mut [f32], fade_samples: usize) {
    let fade_length: usize = fade_samples.min(samples.len() / 2);
    let sample_count: usize = samples.len();

    for index in 0..fade_length {
        let gain: f32 = index as f32 / fade_length as f32;

        samples[index] *= gain;
        samples[sample_count - 1 - index] *= gain;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_RATE: u32 = 1_000;
    const SPEECH_AMPLITUDE: f32 = 0.5;

    /// Alternating sound and silence, each given in 10 ms frames.
    fn audio_of(segments: &[(bool, usize)]) -> Vec<f32> {
        segments
            .iter()
            .flat_map(|(voiced, frames)| {
                let amplitude: f32 = if *voiced { SPEECH_AMPLITUDE } else { 0.0 };

                (0..frames * 10).map(move |index| if index % 2 == 0 { amplitude } else { -amplitude })
            })
            .collect()
    }

    #[test]
    fn with_silence_margins_cuts_long_silence_to_the_margins() {
        let samples: Vec<f32> = audio_of(&[(false, 80), (true, 50), (false, 90)]);
        let speech: Range<usize> = speech_span(&samples, SAMPLE_RATE).unwrap();

        let framed: FramedSpeech = with_silence_margins(&samples, SAMPLE_RATE, speech);

        assert_eq!(framed.samples.len(), 100 + 500 + 150);
        assert_eq!(&framed.samples[framed.speech.clone()], &samples[800..1300]);
    }

    #[test]
    fn with_silence_margins_pads_speech_that_starts_and_ends_at_the_clip_edges() {
        let samples: Vec<f32> = audio_of(&[(true, 50)]);
        let speech: Range<usize> = speech_span(&samples, SAMPLE_RATE).unwrap();

        let framed: FramedSpeech = with_silence_margins(&samples, SAMPLE_RATE, speech);

        assert_eq!(framed.speech, 100..600);
        assert_eq!(framed.samples.len(), 750);
        assert!(framed.samples[..100].iter().all(|sample| *sample == 0.0));
    }

    #[test]
    fn speech_span_leaves_out_a_click_far_from_the_speech() {
        let samples: Vec<f32> = audio_of(&[(true, 3), (false, 60), (true, 50), (false, 40), (true, 4)]);

        assert_eq!(speech_span(&samples, SAMPLE_RATE), Some(630..1130));
    }

    #[test]
    fn speech_span_keeps_a_short_sound_close_to_the_speech() {
        let samples: Vec<f32> = audio_of(&[(true, 50), (false, 10), (true, 4)]);

        assert_eq!(speech_span(&samples, SAMPLE_RATE), Some(0..640));
    }

    #[test]
    fn speech_span_is_none_for_silence() {
        assert_eq!(speech_span(&audio_of(&[(false, 50)]), SAMPLE_RATE), None);
    }
}
