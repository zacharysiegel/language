use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use shared::AppError;

use crate::audio_encoding;
use crate::speech_engine::{self, ResolvedUtterance, VoiceProfile, ZonosSpeech};
use crate::work_pool;
use crate::zonos::run_on_trim;
use crate::zonos::speech_recognition;
use crate::zonos::transcript_match::{self, SHORT_TEXT_WORD_LIMIT, TranscriptComparison};
use crate::zonos::wav_file::{self, MonoPcmAudio};
use crate::zonos::zonos_client::{ZonosClient, ZonosGeneration};
use crate::zonos::zonos_models::{self, ZonosFiles};
use crate::zonos::zonos_server::{self, ZonosServer};
use crate::zonos::zonos_voices::{self, ZonosVoice};

/* Each attempt has its own seed, so a clip whose speech recognition does not match its text is generated again differently. */
const PERSONA_VOICE_ATTEMPT_LIMIT: usize = 6;
const FALLBACK_VOICE_ATTEMPT_LIMIT: usize = 3;
/* Each cut after an accepted recording of a short text costs one more recognition round. */
const ACCEPTED_RECORDING_TRIM_LIMIT: usize = 2;
const ENCODING_WORKER_COUNT: usize = 6;
const UNCHECKED_DIRECTORY_NAME: &str = ".unchecked";
/* A clip key fixes every attempt's seed, so a clip that failed every attempt fails again; its marker here keeps later builds from repeating them. */
const UNVOICED_DIRECTORY_NAME: &str = ".unvoiced";
/// Appended with a line per accepted clip (clip key, attempt, seed, whether trimmed, character error proportion, spoken text, transcript, voice id).
const RECOGNITION_CHECKS_FILE_NAME: &str = ".recognition_checks.tsv";
const ACCEPTED_RECORDING_SUFFIX: &str = "accepted";
const REPORTED_FAILURE_LIMIT: usize = 10;
/* ZONOS3-Mini misreads a word written with a typographic apostrophe (п’ять, aujourd’hui) far more often than one written with the ASCII apostrophe. */
const TYPOGRAPHIC_APOSTROPHES: [char; 2] = ['\u{2019}', '\u{02BC}'];

/// What the next check round recognizes for a clip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NextRecordingKind {
    /// A recording generated with the attempt's seed.
    Generated,
    /// A rejected recording cut before the sound that followed its last pause.
    TrimmedRunOn,
    /// An accepted recording of a short text cut before the sound that followed its last pause, which replaces the
    /// accepted one only when recognition hears it at least as well.
    TrimmedAfterAcceptance,
}

/// How a check round leaves a clip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CheckOutcomeKind {
    Accepted,
    Rejected,
    Rechecked,
}

#[derive(Debug, Clone, PartialEq)]
struct CheckedTranscript {
    transcript: String,
    character_error_proportion: f64,
}

struct PendingClip<'a> {
    clip_key: &'a str,
    file_name: &'a str,
    zonos: &'static ZonosSpeech,
    spoken_text: String,
    is_short_text: bool,
    voice_order: Vec<VoiceProfile>,
    voice_index: usize,
    /// Counts every generation of the clip, across its voices, so each has its own seed.
    attempt: usize,
    attempts_with_voice: usize,
    next_recording: NextRecordingKind,
    is_trimmed: bool,
    accepted_trim_count: usize,
    accepted_before_trim: Option<CheckedTranscript>,
    last_check: CheckedTranscript,
    last_transcript_was_longer: bool,
}

impl PendingClip<'_> {
    fn unchecked_wav_path(&self, unchecked_directory: &Path) -> PathBuf {
        unchecked_directory.join(format!("{}.wav", self.clip_key))
    }

    fn accepted_wav_path(&self, unchecked_directory: &Path) -> PathBuf {
        unchecked_directory.join(format!("{}.{ACCEPTED_RECORDING_SUFFIX}.wav", self.clip_key))
    }

    fn seed(&self) -> u32 {
        clip_seed(self.clip_key, self.attempt)
    }

    fn voice_id(&self) -> &'static str {
        self.voice_order[self.voice_index].voice_id
    }

    fn attempt_limit_with_voice(&self) -> usize {
        if self.voice_index == 0 { PERSONA_VOICE_ATTEMPT_LIMIT } else { FALLBACK_VOICE_ATTEMPT_LIMIT }
    }
}

/* A clip no voice speaks recognizably gets no zonos recording, and the apps play another engine's recording of it. */
/// Synthesizes each clip, keeping it only when a speech recognition transcript matches its spoken text, in the
/// persona's voice or else the first fallback voice that passes.
pub fn synthesize_clips(clips: &[(String, ResolvedUtterance)], audio_directory: &Path, models_directory: &Path) -> Result<(), AppError> {
    let unvoiced_directory: PathBuf = audio_directory.join(UNVOICED_DIRECTORY_NAME);
    let pending_clips: Vec<PendingClip> = prepare_clips(clips, &unvoiced_directory)?;

    if pending_clips.is_empty() {
        return Ok(());
    }

    let files: ZonosFiles = zonos_models::ensure_zonos_files(models_directory)?;
    let voices: BTreeMap<String, ZonosVoice> = zonos_voices::ensure_zonos_voices(models_directory, &distinct_voice_ids(&pending_clips))?;
    let languages: Vec<&ZonosSpeech> = distinct_languages(&pending_clips);
    let server: ZonosServer = ZonosServer::start(&files, &languages)?;

    let synthesis_result: Result<Vec<PendingClip>, AppError> = synthesize_checked_clips(&server, &files, &voices, pending_clips, audio_directory);

    server.stop()?;

    let unvoiced_clips: Vec<PendingClip> = synthesis_result?;

    record_unvoiced_clips(&unvoiced_clips, &unvoiced_directory)
}

fn prepare_clips<'a>(clips: &'a [(String, ResolvedUtterance)], unvoiced_directory: &Path) -> Result<Vec<PendingClip<'a>>, AppError> {
    let mut pending_clips: Vec<PendingClip> = Vec::with_capacity(clips.len());
    let mut previously_unvoiced_count: usize = 0;

    for (file_name, utterance) in clips {
        let clip_key: &str = Path::new(file_name).file_stem().and_then(|stem| stem.to_str()).unwrap_or(file_name);

        if unvoiced_directory.join(clip_key).exists() {
            previously_unvoiced_count += 1;
            continue;
        }

        pending_clips.push(pending_clip(clip_key, file_name, utterance)?);
    }

    if previously_unvoiced_count > 0 {
        log::info!("skipping clips no ZONOS voice spoke recognizably in an earlier build; [clips={previously_unvoiced_count}]");
    }

    Ok(pending_clips)
}

fn pending_clip<'a>(clip_key: &'a str, file_name: &'a str, utterance: &'a ResolvedUtterance) -> Result<PendingClip<'a>, AppError> {
    let Some(zonos) = &utterance.language.zonos
    else {
        return Err(AppError::from(format!("ZONOS has no voices for the language; [language={}]", utterance.language.language_tag)));
    };

    Ok(PendingClip {
        clip_key,
        file_name,
        zonos,
        spoken_text: zonos_spoken_text(utterance),
        is_short_text: utterance.text.split_whitespace().count() <= SHORT_TEXT_WORD_LIMIT,
        voice_order: zonos.voice_order_for(utterance.persona),
        voice_index: 0,
        attempt: 0,
        attempts_with_voice: 0,
        next_recording: NextRecordingKind::Generated,
        is_trimmed: false,
        accepted_trim_count: 0,
        accepted_before_trim: None,
        last_check: CheckedTranscript {
            transcript: String::new(),
            character_error_proportion: 0.0,
        },
        last_transcript_was_longer: false,
    })
}

fn zonos_spoken_text(utterance: &ResolvedUtterance) -> String {
    speech_engine::spoken_text_for(utterance.language, &utterance.text).replace(TYPOGRAPHIC_APOSTROPHES, "'")
}

fn distinct_voice_ids(pending_clips: &[PendingClip]) -> BTreeSet<&'static str> {
    pending_clips.iter().flat_map(|clip| clip.voice_order.iter().map(|profile| profile.voice_id)).collect()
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

/// The clips that no voice spoke recognizably.
fn synthesize_checked_clips<'a>(
    server: &ZonosServer,
    files: &ZonosFiles,
    voices: &BTreeMap<String, ZonosVoice>,
    mut pending_clips: Vec<PendingClip<'a>>,
    audio_directory: &Path,
) -> Result<Vec<PendingClip<'a>>, AppError> {
    let unchecked_directory: PathBuf = audio_directory.join(UNCHECKED_DIRECTORY_NAME);

    recreate_directory(&unchecked_directory)?;

    let mut unvoiced_clips: Vec<PendingClip> = Vec::new();
    let mut round: usize = 0;

    while !pending_clips.is_empty() {
        round += 1;

        let clips_to_generate: Vec<&PendingClip> =
            pending_clips.iter().filter(|clip| clip.next_recording == NextRecordingKind::Generated).collect();

        generate_unchecked_recordings(server, voices, &clips_to_generate, &unchecked_directory)?;

        let transcripts: Vec<String> = recognize_unchecked_recordings(files, &pending_clips, &unchecked_directory)?;
        let mut accepted_clips: Vec<PendingClip> = Vec::new();
        let mut next_pending_clips: Vec<PendingClip> = Vec::new();
        let mut rejected_count: usize = 0;

        for (clip, transcript) in pending_clips.into_iter().zip(transcripts) {
            let (judged_clip, outcome): (PendingClip, CheckOutcomeKind) = judge_clip(clip, transcript, &unchecked_directory)?;

            match outcome {
                CheckOutcomeKind::Accepted => accepted_clips.push(judged_clip),
                CheckOutcomeKind::Rechecked => next_pending_clips.push(judged_clip),
                CheckOutcomeKind::Rejected => {
                    rejected_count += 1;

                    let retried_clip: Option<PendingClip> = plan_retry(judged_clip, &unchecked_directory, &mut unvoiced_clips)?;

                    next_pending_clips.extend(retried_clip);
                },
            }
        }

        encode_accepted_recordings(&accepted_clips, &unchecked_directory, audio_directory)?;
        append_recognition_checks(&accepted_clips, audio_directory)?;
        log::info!("checked ZONOS recordings; [round={round} accepted={} rejected={rejected_count}]", accepted_clips.len());

        pending_clips = next_pending_clips;
    }

    fs::remove_dir_all(&unchecked_directory)?;

    Ok(unvoiced_clips)
}

fn judge_clip<'a>(mut clip: PendingClip<'a>, transcript: String, unchecked_directory: &Path) -> Result<(PendingClip<'a>, CheckOutcomeKind), AppError> {
    let comparison: TranscriptComparison =
        transcript_match::compare_transcript(&clip.spoken_text, &transcript, clip.zonos.transcript_language, &clip.zonos.transcript_tolerance);
    let check: CheckedTranscript = CheckedTranscript {
        transcript,
        character_error_proportion: comparison.character_error_proportion,
    };

    if clip.next_recording == NextRecordingKind::TrimmedAfterAcceptance {
        return settle_trim_after_acceptance(clip, check, comparison.matches, unchecked_directory);
    }

    clip.last_check = check;
    clip.last_transcript_was_longer = comparison.heard_more_than_spoken;

    if !comparison.matches {
        return Ok((clip, CheckOutcomeKind::Rejected));
    }

    trim_accepted_short_text(clip, unchecked_directory)
}

/* Whisper often leaves out speech run on past a short text, so a short text is cut at a last pause even when accepted, and the cut is kept when it is heard as well. */
fn trim_accepted_short_text<'a>(mut clip: PendingClip<'a>, unchecked_directory: &Path) -> Result<(PendingClip<'a>, CheckOutcomeKind), AppError> {
    if !clip.is_short_text || clip.accepted_trim_count == ACCEPTED_RECORDING_TRIM_LIMIT {
        return Ok((clip, CheckOutcomeKind::Accepted));
    }

    let wav_path: PathBuf = clip.unchecked_wav_path(unchecked_directory);
    let accepted_bytes: Vec<u8> = fs::read(&wav_path)?;
    let audio: MonoPcmAudio = wav_file::parse_mono_pcm_wav(&accepted_bytes)?;
    let Some(trimmed_audio) = run_on_trim::without_trailing_run_on(&audio, run_on_trim::SHORT_TEXT_MINIMUM_PAUSE_FRAMES)
    else {
        return Ok((clip, CheckOutcomeKind::Accepted));
    };

    fs::write(clip.accepted_wav_path(unchecked_directory), accepted_bytes)?;
    fs::write(&wav_path, wav_file::mono_pcm_wav_bytes(&trimmed_audio))?;

    clip.accepted_before_trim = Some(clip.last_check.clone());
    clip.accepted_trim_count += 1;
    clip.next_recording = NextRecordingKind::TrimmedAfterAcceptance;

    Ok((clip, CheckOutcomeKind::Rechecked))
}

fn settle_trim_after_acceptance<'a>(
    mut clip: PendingClip<'a>,
    trimmed_check: CheckedTranscript,
    trimmed_matches: bool,
    unchecked_directory: &Path,
) -> Result<(PendingClip<'a>, CheckOutcomeKind), AppError> {
    let accepted_check: CheckedTranscript = clip.accepted_before_trim.take().unwrap_or_else(|| clip.last_check.clone());
    let trim_is_heard_as_well: bool = trimmed_matches && trimmed_check.character_error_proportion <= accepted_check.character_error_proportion;

    clip.next_recording = NextRecordingKind::Generated;

    if !trim_is_heard_as_well {
        fs::rename(clip.accepted_wav_path(unchecked_directory), clip.unchecked_wav_path(unchecked_directory))?;
        clip.last_check = accepted_check;

        return Ok((clip, CheckOutcomeKind::Accepted));
    }

    fs::remove_file(clip.accepted_wav_path(unchecked_directory))?;
    clip.last_check = trimmed_check;
    clip.is_trimmed = true;

    trim_accepted_short_text(clip, unchecked_directory)
}

/* A recording heard as longer than its text is usually the text followed by a run-on, so its trimmed form is checked before a new seed is tried. */
/// The clip as the next round should check it, or `None` after the last attempt of its last voice, when it joins `unvoiced_clips`.
fn plan_retry<'a>(
    mut clip: PendingClip<'a>,
    unchecked_directory: &Path,
    unvoiced_clips: &mut Vec<PendingClip<'a>>,
) -> Result<Option<PendingClip<'a>>, AppError> {
    let may_end_in_run_on: bool = clip.next_recording == NextRecordingKind::Generated && clip.last_transcript_was_longer;

    if may_end_in_run_on {
        let minimum_pause_frames: usize =
            if clip.is_short_text { run_on_trim::SHORT_TEXT_MINIMUM_PAUSE_FRAMES } else { run_on_trim::SENTENCE_MINIMUM_PAUSE_FRAMES };
        let trim_outcome: RunOnTrimKind = trim_trailing_run_on(&clip.unchecked_wav_path(unchecked_directory), minimum_pause_frames)?;

        if trim_outcome == RunOnTrimKind::Trimmed {
            clip.next_recording = NextRecordingKind::TrimmedRunOn;
            clip.is_trimmed = true;

            return Ok(Some(clip));
        }
    }

    clip.attempt += 1;
    clip.attempts_with_voice += 1;
    clip.next_recording = NextRecordingKind::Generated;
    clip.is_trimmed = false;

    if clip.attempts_with_voice < clip.attempt_limit_with_voice() {
        return Ok(Some(clip));
    }

    clip.voice_index += 1;
    clip.attempts_with_voice = 0;

    if clip.voice_index == clip.voice_order.len() {
        unvoiced_clips.push(clip);

        return Ok(None);
    }

    log::info!("trying a fallback ZONOS voice; [text={} voice_id={}]", clip.spoken_text, clip.voice_id());

    Ok(Some(clip))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RunOnTrimKind {
    Trimmed,
    NoPauseBeforeAShortEnding,
}

/// Cuts the recording at `wav_path` in place before a short ending after a pause.
fn trim_trailing_run_on(wav_path: &Path, minimum_pause_frames: usize) -> Result<RunOnTrimKind, AppError> {
    let audio: MonoPcmAudio = wav_file::parse_mono_pcm_wav(&fs::read(wav_path)?)?;
    let Some(trimmed_audio) = run_on_trim::without_trailing_run_on(&audio, minimum_pause_frames)
    else {
        return Ok(RunOnTrimKind::NoPauseBeforeAShortEnding);
    };

    fs::write(wav_path, wav_file::mono_pcm_wav_bytes(&trimmed_audio))?;

    Ok(RunOnTrimKind::Trimmed)
}

fn record_unvoiced_clips(unvoiced_clips: &[PendingClip], unvoiced_directory: &Path) -> Result<(), AppError> {
    if unvoiced_clips.is_empty() {
        return Ok(());
    }

    fs::create_dir_all(unvoiced_directory)?;

    for clip in unvoiced_clips {
        fs::write(unvoiced_directory.join(clip.clip_key), format!("{}\n", clip.spoken_text))?;
    }

    for clip in unvoiced_clips.iter().take(REPORTED_FAILURE_LIMIT) {
        log::warn!(
            "no ZONOS voice spoke a clip recognizably, so it has no zonos recording; [text={} heard={} character_error_proportion={:.2} voices={}]",
            clip.spoken_text,
            clip.last_check.transcript,
            clip.last_check.character_error_proportion,
            clip.voice_order.len(),
        );
    }

    log::warn!("clips left without a zonos recording; [clips={}]", unvoiced_clips.len());

    Ok(())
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
        |clip| format!("{} [{}]", clip.spoken_text, clip.voice_id()),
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
    let voice_id: &str = clip.voice_id();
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
            "{}\t{}\t{}\t{}\t{:.3}\t{}\t{}\t{}",
            clip.clip_key,
            clip.attempt + 1,
            clip.seed(),
            clip.is_trimmed,
            clip.last_check.character_error_proportion,
            clip.spoken_text,
            clip.last_check.transcript,
            clip.voice_id(),
        )?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::speech_engine::{BRAZILIAN_PORTUGUESE, PersonaKind};

    const SAMPLE_RATE: u32 = 1_000;

    fn short_text_utterance() -> ResolvedUtterance {
        ResolvedUtterance {
            language: &BRAZILIAN_PORTUGUESE,
            persona: PersonaKind::MaleSpeaker(0),
            profile: BRAZILIAN_PORTUGUESE.zonos.as_ref().unwrap().voices.male_speakers[0],
            text: "o açúcar".to_string(),
        }
    }

    /// A word, a pause long enough for a run-on, and a short sound after it.
    fn write_recording_with_trailing_sound(path: &Path) -> MonoPcmAudio {
        let samples: Vec<i16> = [(true, 500), (false, 200), (true, 400)]
            .iter()
            .flat_map(|(voiced, sample_count)| (0..*sample_count).map(move |index| if *voiced && index % 2 == 0 { 8_000 } else { 0 }))
            .collect();
        let audio: MonoPcmAudio = MonoPcmAudio {
            sample_rate: SAMPLE_RATE,
            samples,
        };

        fs::write(path, wav_file::mono_pcm_wav_bytes(&audio)).unwrap();

        audio
    }

    fn accepted_and_cut_clip<'a>(utterance: &'a ResolvedUtterance, unchecked_directory: &Path) -> PendingClip<'a> {
        let mut clip: PendingClip = pending_clip("0123456789abcdef0123", "0123456789abcdef0123.m4a", utterance).unwrap();

        write_recording_with_trailing_sound(&clip.unchecked_wav_path(unchecked_directory));
        clip.last_check = CheckedTranscript {
            transcript: "O açúcar".to_string(),
            character_error_proportion: 0.0,
        };

        let (cut_clip, outcome): (PendingClip, CheckOutcomeKind) = trim_accepted_short_text(clip, unchecked_directory).unwrap();

        assert_eq!(outcome, CheckOutcomeKind::Rechecked);

        cut_clip
    }

    #[test]
    fn settle_trim_after_acceptance_restores_the_accepted_recording_when_the_cut_is_heard_worse() {
        let unchecked_directory: tempfile::TempDir = tempfile::tempdir().unwrap();
        let utterance: ResolvedUtterance = short_text_utterance();
        let clip: PendingClip = accepted_and_cut_clip(&utterance, unchecked_directory.path());
        let worse_check: CheckedTranscript = CheckedTranscript {
            transcript: "O".to_string(),
            character_error_proportion: 0.8,
        };

        let (settled_clip, outcome): (PendingClip, CheckOutcomeKind) = settle_trim_after_acceptance(clip, worse_check, false, unchecked_directory.path()).unwrap();
        let settled_audio: MonoPcmAudio = wav_file::parse_mono_pcm_wav(&fs::read(settled_clip.unchecked_wav_path(unchecked_directory.path())).unwrap()).unwrap();

        assert_eq!(outcome, CheckOutcomeKind::Accepted);
        assert_eq!(settled_audio.samples.len(), 1_100);
        assert!(!settled_clip.is_trimmed);
    }

    #[test]
    fn settle_trim_after_acceptance_keeps_the_cut_when_it_is_heard_as_well() {
        let unchecked_directory: tempfile::TempDir = tempfile::tempdir().unwrap();
        let utterance: ResolvedUtterance = short_text_utterance();
        let clip: PendingClip = accepted_and_cut_clip(&utterance, unchecked_directory.path());
        let same_check: CheckedTranscript = CheckedTranscript {
            transcript: "O açúcar".to_string(),
            character_error_proportion: 0.0,
        };

        let (settled_clip, outcome): (PendingClip, CheckOutcomeKind) = settle_trim_after_acceptance(clip, same_check, true, unchecked_directory.path()).unwrap();
        let settled_audio: MonoPcmAudio = wav_file::parse_mono_pcm_wav(&fs::read(settled_clip.unchecked_wav_path(unchecked_directory.path())).unwrap()).unwrap();

        assert_eq!(outcome, CheckOutcomeKind::Accepted);
        assert!(settled_audio.samples.len() < 1_100);
        assert!(settled_clip.is_trimmed);
    }

    fn rejected_without_run_on<'a>(mut clip: PendingClip<'a>, unvoiced_clips: &mut Vec<PendingClip<'a>>) -> Option<PendingClip<'a>> {
        clip.last_transcript_was_longer = false;

        plan_retry(clip, Path::new("/nonexistent"), unvoiced_clips).unwrap()
    }

    #[test]
    fn clip_seed_depends_on_the_clip_key_and_the_attempt_only() {
        assert_eq!(clip_seed("0123456789abcdef0123", 0), clip_seed("0123456789abcdef0123", 0));
        assert_ne!(clip_seed("0123456789abcdef0123", 0), clip_seed("0123456789abcdef0123", 1));
        assert_ne!(clip_seed("0123456789abcdef0123", 0), clip_seed("fedcba98765432100123", 0));
    }

    #[test]
    fn plan_retry_moves_to_the_next_voice_after_the_persona_voice_attempts_then_gives_up_after_the_last_voice() {
        let utterance: ResolvedUtterance = short_text_utterance();
        let mut unvoiced_clips: Vec<PendingClip> = Vec::new();
        let mut clip: PendingClip = pending_clip("0123456789abcdef0123", "0123456789abcdef0123.m4a", &utterance).unwrap();
        let persona_voice_id: &str = clip.voice_id();

        for _ in 0..PERSONA_VOICE_ATTEMPT_LIMIT {
            clip = rejected_without_run_on(clip, &mut unvoiced_clips).unwrap();
        }

        assert_ne!(clip.voice_id(), persona_voice_id);
        assert_eq!(clip.attempt, PERSONA_VOICE_ATTEMPT_LIMIT);

        let mut remaining_clip: Option<PendingClip> = Some(clip);

        while let Some(retried_clip) = remaining_clip {
            remaining_clip = rejected_without_run_on(retried_clip, &mut unvoiced_clips);
        }

        assert_eq!(unvoiced_clips.len(), 1);
    }
}
