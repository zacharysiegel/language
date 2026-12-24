use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use shared::AppError;

use crate::audio_encoding;
use crate::speech_engine::{self, ResolvedUtterance, ZonosSpeech};
use crate::work_pool;
use crate::zonos::run_on_trim;
use crate::zonos::speech_recognition;
use crate::zonos::transcript_match::{self, TranscriptComparison};
use crate::zonos::wav_file::{self, MonoPcmAudio};
use crate::zonos::zonos_client::{ZonosClient, ZonosGeneration};
use crate::zonos::zonos_models::{self, ZonosFiles};
use crate::zonos::zonos_server::{self, ZonosServer};
use crate::zonos::zonos_voices::{self, ZonosVoice};

/* Each attempt has its own seed, so a clip whose speech recognition does not match its text is generated again differently. */
const ATTEMPT_LIMIT: usize = 6;
const ENCODING_WORKER_COUNT: usize = 6;
const UNCHECKED_DIRECTORY_NAME: &str = ".unchecked";
/// Appended with a line per accepted clip (clip key, attempt, seed, whether trimmed, character error proportion, spoken text, transcript).
const RECOGNITION_CHECKS_FILE_NAME: &str = ".recognition_checks.tsv";
const REPORTED_FAILURE_LIMIT: usize = 10;
/* ZONOS3-Mini misreads a word written with a typographic apostrophe (п’ять, aujourd’hui) far more often than one written with the ASCII apostrophe. */
const TYPOGRAPHIC_APOSTROPHES: [char; 2] = ['\u{2019}', '\u{02BC}'];

/// What the next check round recognizes for a clip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NextRecordingKind {
    /// A recording generated with the attempt's seed.
    Generated,
    /// The attempt's recording cut before the sound that followed its last pause.
    TrimmedRunOn,
}

struct PendingClip<'a> {
    clip_key: &'a str,
    file_name: &'a str,
    utterance: &'a ResolvedUtterance,
    zonos: &'static ZonosSpeech,
    spoken_text: String,
    attempt: usize,
    next_recording: NextRecordingKind,
    last_transcript: String,
    last_character_error_proportion: f64,
    last_transcript_was_longer: bool,
}

impl PendingClip<'_> {
    fn unchecked_wav_path(&self, unchecked_directory: &Path) -> PathBuf {
        unchecked_directory.join(format!("{}.wav", self.clip_key))
    }

    fn seed(&self) -> u32 {
        clip_seed(self.clip_key, self.attempt)
    }
}

/// Synthesizes each clip, keeping it only when a speech recognition transcript matches its spoken text.
pub fn synthesize_clips(clips: &[(String, ResolvedUtterance)], audio_directory: &Path, models_directory: &Path) -> Result<(), AppError> {
    if clips.is_empty() {
        return Ok(());
    }

    let pending_clips: Vec<PendingClip> = prepare_clips(clips)?;
    let files: ZonosFiles = zonos_models::ensure_zonos_files(models_directory)?;
    let voices: BTreeMap<String, ZonosVoice> = zonos_voices::ensure_zonos_voices(models_directory, &distinct_voice_ids(&pending_clips))?;
    let languages: Vec<&ZonosSpeech> = distinct_languages(&pending_clips);
    let server: ZonosServer = ZonosServer::start(&files, &languages)?;

    let synthesis_result: Result<(), AppError> = synthesize_checked_clips(&server, &files, &voices, pending_clips, audio_directory);

    server.stop()?;

    synthesis_result
}

fn prepare_clips(clips: &[(String, ResolvedUtterance)]) -> Result<Vec<PendingClip<'_>>, AppError> {
    clips
        .iter()
        .map(|(file_name, utterance)| {
            let Some(zonos) = &utterance.language.zonos
            else {
                return Err(AppError::from(format!("ZONOS has no voices for the language; [language={}]", utterance.language.language_tag)));
            };

            Ok(PendingClip {
                clip_key: Path::new(file_name).file_stem().and_then(|stem| stem.to_str()).unwrap_or(file_name),
                file_name,
                utterance,
                zonos,
                spoken_text: zonos_spoken_text(utterance),
                attempt: 0,
                next_recording: NextRecordingKind::Generated,
                last_transcript: String::new(),
                last_character_error_proportion: 0.0,
                last_transcript_was_longer: false,
            })
        })
        .collect()
}

fn zonos_spoken_text(utterance: &ResolvedUtterance) -> String {
    speech_engine::spoken_text_for(utterance.language, &utterance.text).replace(TYPOGRAPHIC_APOSTROPHES, "'")
}

fn distinct_voice_ids<'a>(pending_clips: &[PendingClip<'a>]) -> BTreeSet<&'static str> {
    pending_clips.iter().map(|clip| clip.utterance.profile.voice_id).collect()
}

fn distinct_languages(pending_clips: &[PendingClip]) -> Vec<&'static ZonosSpeech> {
    let mut languages: Vec<&'static ZonosSpeech> = Vec::new();

    for clip in pending_clips {
        if !languages.iter().any(|language| language.language_code == clip.zonos.language_code) {
            languages.push(clip.zonos);
        }
    }

    languages
}

/* A clip key fixes every attempt's seed, so the same key reproduces the same recording. */
fn clip_seed(clip_key: &str, attempt: usize) -> u32 {
    let digest: [u8; 32] = Sha256::digest(format!("{clip_key}/{attempt}").as_bytes()).into();

    u32::from_be_bytes([digest[0], digest[1], digest[2], digest[3]]) & 0x7FFF_FFFF
}

fn synthesize_checked_clips(
    server: &ZonosServer,
    files: &ZonosFiles,
    voices: &BTreeMap<String, ZonosVoice>,
    mut pending_clips: Vec<PendingClip>,
    audio_directory: &Path,
) -> Result<(), AppError> {
    let unchecked_directory: PathBuf = audio_directory.join(UNCHECKED_DIRECTORY_NAME);

    recreate_directory(&unchecked_directory)?;

    let mut failed_clips: Vec<PendingClip> = Vec::new();
    let mut round: usize = 0;

    while !pending_clips.is_empty() {
        round += 1;

        let clips_to_generate: Vec<&PendingClip> =
            pending_clips.iter().filter(|clip| clip.next_recording == NextRecordingKind::Generated).collect();

        generate_unchecked_recordings(server, voices, &clips_to_generate, &unchecked_directory)?;

        let transcripts: Vec<String> = recognize_unchecked_recordings(files, &pending_clips, &unchecked_directory)?;
        let (accepted_clips, rejected_clips): (Vec<PendingClip>, Vec<PendingClip>) = judge_transcripts(pending_clips, transcripts);

        encode_accepted_recordings(&accepted_clips, &unchecked_directory, audio_directory)?;
        append_recognition_checks(&accepted_clips, audio_directory)?;
        log::info!(
            "checked ZONOS recordings; [round={round} accepted={} rejected={}]",
            accepted_clips.len(),
            rejected_clips.len(),
        );

        pending_clips = Vec::with_capacity(rejected_clips.len());

        for rejected_clip in rejected_clips {
            let retried_clip: Option<PendingClip> = plan_retry(rejected_clip, &unchecked_directory, &mut failed_clips)?;

            pending_clips.extend(retried_clip);
        }
    }

    fs::remove_dir_all(&unchecked_directory)?;

    if failed_clips.is_empty() {
        return Ok(());
    }

    for clip in failed_clips.iter().take(REPORTED_FAILURE_LIMIT) {
        log::error!(
            "no ZONOS recording matched its text; [text={} heard={} character_error_proportion={:.2}]",
            clip.spoken_text,
            clip.last_transcript,
            clip.last_character_error_proportion,
        );
    }

    Err(AppError::from(format!(
        "ZONOS recordings failed the speech recognition check; [clips={} attempts={ATTEMPT_LIMIT}]",
        failed_clips.len(),
    )))
}

/* A recording heard as longer than its text is usually the text followed by a run-on, so its trimmed form is checked before a new seed is tried. */
/// The clip as the next round should check it, or `None` after its last attempt, when it joins `failed_clips`.
fn plan_retry<'a>(
    mut clip: PendingClip<'a>,
    unchecked_directory: &Path,
    failed_clips: &mut Vec<PendingClip<'a>>,
) -> Result<Option<PendingClip<'a>>, AppError> {
    let may_end_in_run_on: bool = clip.next_recording == NextRecordingKind::Generated && clip.last_transcript_was_longer;

    if may_end_in_run_on {
        let trim_outcome: RunOnTrimKind = trim_trailing_run_on(&clip.unchecked_wav_path(unchecked_directory))?;

        if trim_outcome == RunOnTrimKind::Trimmed {
            clip.next_recording = NextRecordingKind::TrimmedRunOn;

            return Ok(Some(clip));
        }
    }

    clip.attempt += 1;
    clip.next_recording = NextRecordingKind::Generated;

    if clip.attempt == ATTEMPT_LIMIT {
        failed_clips.push(clip);

        return Ok(None);
    }

    Ok(Some(clip))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RunOnTrimKind {
    Trimmed,
    NoPauseBeforeAShortEnding,
}

/// Cuts the recording at `wav_path` in place before a short ending after a pause.
fn trim_trailing_run_on(wav_path: &Path) -> Result<RunOnTrimKind, AppError> {
    let audio: MonoPcmAudio = wav_file::parse_mono_pcm_wav(&fs::read(wav_path)?)?;
    let Some(trimmed_audio) = run_on_trim::without_trailing_run_on(&audio)
    else {
        return Ok(RunOnTrimKind::NoPauseBeforeAShortEnding);
    };

    fs::write(wav_path, wav_file::mono_pcm_wav_bytes(&trimmed_audio))?;

    Ok(RunOnTrimKind::Trimmed)
}

fn recreate_directory(directory: &Path) -> Result<(), AppError> {
    if directory.exists() {
        fs::remove_dir_all(directory)?;
    }

    fs::create_dir_all(directory)?;

    Ok(())
}

fn generate_unchecked_recordings(
    server: &ZonosServer,
    voices: &BTreeMap<String, ZonosVoice>,
    clips_to_generate: &[&PendingClip],
    unchecked_directory: &Path,
) -> Result<(), AppError> {
    work_pool::run_work_pool(
        "zonos synthesis",
        clips_to_generate,
        zonos_server::SERVER_BATCH_SLOTS,
        |clip| format!("{} [{}]", clip.spoken_text, clip.utterance.profile.voice_id),
        || ZonosClient::create(&server.base_url),
        |client, clip| generate_unchecked_recording(client, voices, clip, unchecked_directory),
    )
}

fn generate_unchecked_recording(
    client: &ZonosClient,
    voices: &BTreeMap<String, ZonosVoice>,
    clip: &PendingClip,
    unchecked_directory: &Path,
) -> Result<(), AppError> {
    let voice_id: &str = clip.utterance.profile.voice_id;
    let voice: &ZonosVoice = voices
        .get(voice_id)
        .ok_or_else(|| AppError::from(format!("a ZONOS voice was not loaded; [voice_id={voice_id}]")))?;
    let generation: ZonosGeneration = ZonosGeneration {
        text: &clip.spoken_text,
        language_code: clip.zonos.language_code,
        seed: clip.seed(),
        speaker_embedding_base64: &voice.speaker_embedding_base64,
    };
    let wav_bytes: Vec<u8> = client.generate_wav(&generation)?;

    fs::write(clip.unchecked_wav_path(unchecked_directory), wav_bytes)?;

    Ok(())
}

fn recognize_unchecked_recordings(files: &ZonosFiles, pending_clips: &[PendingClip], unchecked_directory: &Path) -> Result<Vec<String>, AppError> {
    let mut clip_indexes_by_language: BTreeMap<&str, Vec<usize>> = BTreeMap::new();

    for (clip_index, clip) in pending_clips.iter().enumerate() {
        clip_indexes_by_language.entry(clip.zonos.recognition_language_code).or_default().push(clip_index);
    }

    let mut transcripts: Vec<String> = vec![String::new(); pending_clips.len()];

    for (recognition_language_code, clip_indexes) in clip_indexes_by_language {
        let wav_paths: Vec<PathBuf> = clip_indexes.iter().map(|clip_index| pending_clips[*clip_index].unchecked_wav_path(unchecked_directory)).collect();
        let language_transcripts: Vec<String> =
            speech_recognition::transcribe_wav_files(&files.recognition_model, recognition_language_code, &wav_paths)?;

        for (clip_index, transcript) in clip_indexes.into_iter().zip(language_transcripts) {
            transcripts[clip_index] = transcript;
        }
    }

    Ok(transcripts)
}

fn judge_transcripts<'a>(pending_clips: Vec<PendingClip<'a>>, transcripts: Vec<String>) -> (Vec<PendingClip<'a>>, Vec<PendingClip<'a>>) {
    let mut accepted_clips: Vec<PendingClip> = Vec::new();
    let mut rejected_clips: Vec<PendingClip> = Vec::new();

    for (mut clip, transcript) in pending_clips.into_iter().zip(transcripts) {
        let comparison: TranscriptComparison = transcript_match::compare_transcript(&clip.spoken_text, &transcript, clip.zonos.transcript_language, &clip.zonos.transcript_tolerance);

        clip.last_transcript = transcript;
        clip.last_character_error_proportion = comparison.character_error_proportion;
        clip.last_transcript_was_longer = comparison.heard_more_than_spoken;

        if comparison.matches {
            accepted_clips.push(clip);
        } else {
            rejected_clips.push(clip);
        }
    }

    (accepted_clips, rejected_clips)
}

fn encode_accepted_recordings(accepted_clips: &[PendingClip], unchecked_directory: &Path, audio_directory: &Path) -> Result<(), AppError> {
    work_pool::run_work_pool(
        "zonos encoding",
        accepted_clips,
        ENCODING_WORKER_COUNT,
        |clip| clip.spoken_text.clone(),
        || Ok(()),
        |(), clip| audio_encoding::encode_file(&clip.unchecked_wav_path(unchecked_directory), &audio_directory.join(clip.file_name)),
    )
}

fn append_recognition_checks(accepted_clips: &[PendingClip], audio_directory: &Path) -> Result<(), AppError> {
    let mut checks_file: fs::File = OpenOptions::new().create(true).append(true).open(audio_directory.join(RECOGNITION_CHECKS_FILE_NAME))?;

    for clip in accepted_clips {
        writeln!(
            checks_file,
            "{}\t{}\t{}\t{}\t{:.3}\t{}\t{}",
            clip.clip_key,
            clip.attempt + 1,
            clip.seed(),
            clip.next_recording == NextRecordingKind::TrimmedRunOn,
            clip.last_character_error_proportion,
            clip.spoken_text,
            clip.last_transcript,
        )?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clip_seed_depends_on_the_clip_key_and_the_attempt_only() {
        assert_eq!(clip_seed("0123456789abcdef0123", 0), clip_seed("0123456789abcdef0123", 0));
        assert_ne!(clip_seed("0123456789abcdef0123", 0), clip_seed("0123456789abcdef0123", 1));
        assert_ne!(clip_seed("0123456789abcdef0123", 0), clip_seed("fedcba98765432100123", 0));
    }
}
