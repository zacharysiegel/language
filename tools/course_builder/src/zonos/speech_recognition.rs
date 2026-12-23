use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::thread;

use shared::AppError;

const RECOGNITION_PROGRAM: &str = "whisper-cli";
const FILES_PER_RECOGNITION_PROCESS: usize = 300;
const RECOGNITION_PROCESS_COUNT: usize = 2;
const TRANSCRIPT_EXTENSION: &str = "txt";
/* Recognition otherwise writes numbers in digits, which no spoken text contains. */
const TOKENS_WITH_DIGITS_PATTERN: &str = ".*[0-9].*";

/// The transcript of each WAV file in `wav_paths`, in order, by Whisper through whisper.cpp.
pub fn transcribe_wav_files(model_path: &Path, recognition_language_code: &str, wav_paths: &[PathBuf]) -> Result<Vec<String>, AppError> {
    let chunks: Vec<&[PathBuf]> = wav_paths.chunks(FILES_PER_RECOGNITION_PROCESS).collect();
    let chunk_results: Vec<Result<Vec<String>, String>> = thread::scope(|scope| {
        let mut chunk_results: Vec<Result<Vec<String>, String>> = Vec::with_capacity(chunks.len());

        for chunk_group in chunks.chunks(RECOGNITION_PROCESS_COUNT) {
            // AppError is not Send, so each thread reports its failure as text.
            let chunk_threads: Vec<thread::ScopedJoinHandle<'_, Result<Vec<String>, String>>> = chunk_group
                .iter()
                .map(|chunk| {
                    let chunk: &[PathBuf] = chunk;

                    scope.spawn(move || transcribe_chunk(model_path, recognition_language_code, chunk).map_err(|error| error.to_string()))
                })
                .collect();

            for chunk_thread in chunk_threads {
                chunk_results.push(chunk_thread.join().unwrap_or_else(|_| Err("a recognition thread panicked".to_string())));
            }
        }

        chunk_results
    });

    let mut transcripts: Vec<String> = Vec::with_capacity(wav_paths.len());

    for chunk_result in chunk_results {
        transcripts.extend(chunk_result.map_err(AppError::from)?);
    }

    Ok(transcripts)
}

fn transcribe_chunk(model_path: &Path, recognition_language_code: &str, wav_paths: &[PathBuf]) -> Result<Vec<String>, AppError> {
    let output: Output = run_recognition(model_path, recognition_language_code, wav_paths)?;

    if !output.status.success() {
        return Err(AppError::from(format!(
            "speech recognition exited unsuccessfully; [status={} detail={}]",
            output.status,
            String::from_utf8_lossy(&output.stderr).lines().last().unwrap_or_default(),
        )));
    }

    wav_paths.iter().map(|wav_path| take_transcript(wav_path)).collect()
}

/* Greedy decoding, because a beam search costs several times the time for the same transcript of a clean clip. */
fn run_recognition(model_path: &Path, recognition_language_code: &str, wav_paths: &[PathBuf]) -> Result<Output, AppError> {
    let output_result: std::io::Result<Output> = Command::new(RECOGNITION_PROGRAM)
        .arg("--model")
        .arg(model_path)
        .args(["--language", recognition_language_code])
        .args(["--no-timestamps", "--no-prints", "--output-txt"])
        .args(["--beam-size", "1", "--best-of", "1"])
        .args(["--suppress-regex", TOKENS_WITH_DIGITS_PATTERN])
        .args(wav_paths)
        .output();

    match output_result {
        Ok(output) => Ok(output),
        Err(error) if error.kind() == ErrorKind::NotFound => {
            Err(AppError::from(format!("{RECOGNITION_PROGRAM} is not installed; run: brew install whisper-cpp")))
        },
        Err(error) => Err(AppError::from(error)),
    }
}

/* whisper-cli writes each transcript beside its input, with the extension appended. */
fn take_transcript(wav_path: &Path) -> Result<String, AppError> {
    let transcript_path: PathBuf = PathBuf::from(format!("{}.{TRANSCRIPT_EXTENSION}", wav_path.display()));
    let transcript: String = fs::read_to_string(&transcript_path)?;

    fs::remove_file(&transcript_path)?;

    Ok(transcript.trim().to_string())
}
