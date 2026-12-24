use std::fs;
use std::io::Write;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Output, Stdio};

use shared::AppError;

use crate::audio_encoding::loudness_normalization::{self, LoudnessMeasurement};
use crate::audio_encoding::silence_margins::{self, FramedSpeech};

pub const AUDIO_FILE_EXTENSION: &str = "m4a";
pub const PARTIAL_FILE_EXTENSION: &str = "m4a.part";

const OUTPUT_SAMPLE_RATE: u32 = 24_000;
const OUTPUT_BIT_RATE: &str = "48k";
const SAMPLE_BYTES: usize = 4;
const ENCODING_OVERSHOOT_MARGIN_DECIBELS: f64 = 0.2;
const ENCODING_ROUND_LIMIT: usize = 4;

fn output_arguments(command: &mut Command, partial_path: &Path) {
    command
        .args(["-ac", "1", "-ar", &OUTPUT_SAMPLE_RATE.to_string(), "-c:a", "aac", "-b:a", OUTPUT_BIT_RATE])
        .args(["-movflags", "+faststart", "-f", "mp4"])
        .arg(partial_path);
}

/// Encodes the speech of an audio file into `destination`, as `encode_samples` does.
pub fn encode_file(input_path: &Path, destination: &Path) -> Result<(), AppError> {
    let samples: Vec<f32> = decode_mono_samples(input_path, OUTPUT_SAMPLE_RATE)?;

    encode_samples(&samples, OUTPUT_SAMPLE_RATE, destination)
}

fn decode_mono_samples(input_path: &Path, sample_rate: u32) -> Result<Vec<f32>, AppError> {
    let output: Output = Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(input_path)
        .args(["-f", "f32le", "-ac", "1", "-ar", &sample_rate.to_string(), "pipe:1"])
        .stderr(Stdio::inherit())
        .output()?;

    if !output.status.success() {
        return Err(AppError::from(format!("ffmpeg could not decode a clip; [status={} input={}]", output.status, input_path.display())));
    }

    let samples: Vec<f32> = output
        .stdout
        .chunks_exact(SAMPLE_BYTES)
        .map(|sample_bytes| f32::from_le_bytes([sample_bytes[0], sample_bytes[1], sample_bytes[2], sample_bytes[3]]))
        .collect();

    Ok(samples)
}

/// Encodes mono 32-bit float samples into `destination`, which only appears once the encode has finished, with the
/// silence around the speech cut to fixed margins and the speech at a fixed loudness.
pub fn encode_samples(samples: &[f32], sample_rate: u32, destination: &Path) -> Result<(), AppError> {
    let finished_samples: Vec<f32> = finished_speech(samples, sample_rate)?;
    let partial_path: PathBuf = destination.with_extension(PARTIAL_FILE_EXTENSION);

    let mut gain_decibels: f64 = 0.0;

    for _ in 0..ENCODING_ROUND_LIMIT {
        encode_into(&loudness_normalization::with_gain(&finished_samples, gain_decibels), sample_rate, &partial_path)?;

        let encoded_true_peak_excess: f64 = encoded_true_peak_excess(&partial_path)?;

        if encoded_true_peak_excess <= 0.0 {
            break;
        }

        gain_decibels -= encoded_true_peak_excess + ENCODING_OVERSHOOT_MARGIN_DECIBELS;
    }

    fs::rename(&partial_path, destination)?;

    Ok(())
}

fn encode_into(samples: &[f32], sample_rate: u32, partial_path: &Path) -> Result<(), AppError> {
    let mut command: Command = Command::new("ffmpeg");

    command
        .args(["-v", "error", "-y", "-f", "f32le", "-ar"])
        .arg(sample_rate.to_string())
        .args(["-ac", "1", "-i", "pipe:0"]);
    output_arguments(&mut command, partial_path);

    let mut child: Child = command.stdin(Stdio::piped()).spawn()?;
    let sample_bytes: Vec<u8> = samples.iter().flat_map(|sample| sample.to_le_bytes()).collect();

    if let Some(mut standard_input) = child.stdin.take() {
        standard_input.write_all(&sample_bytes)?;
    }

    let status: ExitStatus = child.wait()?;

    if !status.success() {
        // The partial file may not exist when ffmpeg failed before writing.
        let _ = fs::remove_file(partial_path);

        return Err(AppError::from(format!("ffmpeg exited unsuccessfully; [status={status}]")));
    }

    Ok(())
}

/* AAC encoding raises some peaks by a few decibels, so the ceiling is checked again on the encoded clip. */
fn encoded_true_peak_excess(encoded_path: &Path) -> Result<f64, AppError> {
    let decoded_samples: Vec<f32> = decode_mono_samples(encoded_path, OUTPUT_SAMPLE_RATE)?;
    let measurement: LoudnessMeasurement = loudness_normalization::measure_loudness(&decoded_samples, OUTPUT_SAMPLE_RATE)?;

    Ok(measurement.true_peak_dbtp - loudness_normalization::TRUE_PEAK_CEILING_DBTP)
}

fn finished_speech(samples: &[f32], sample_rate: u32) -> Result<Vec<f32>, AppError> {
    let Some(speech) = silence_margins::speech_span(samples, sample_rate)
    else {
        return Ok(samples.to_vec());
    };

    let framed_speech: FramedSpeech = silence_margins::with_silence_margins(samples, sample_rate, speech);
    let framed_range: Range<usize> = framed_speech.speech.clone();

    loudness_normalization::normalized(&framed_speech.samples, framed_range, sample_rate)
}
