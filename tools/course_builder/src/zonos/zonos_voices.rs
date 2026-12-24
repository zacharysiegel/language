use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Output};
use std::sync::LazyLock;

use base64::Engine;
use serde::Deserialize;
use shared::AppError;

use crate::pinned_file::{self, PinnedFile};
use crate::zonos::zonos_models::{self, SpeakerEncoderFiles};

static VOICE_REGISTRY: LazyLock<ZonosVoiceRegistrySerial> =
    LazyLock::new(|| serde_json::from_str(VOICE_REGISTRY_JSON).expect("the committed ZONOS voice registry parses"));

const VOICE_REGISTRY_JSON: &str = shared::voice_source::ZONOS_VOICE_SOURCES_JSON;
const VOICES_DIRECTORY: &str = "zonos/voices";
const REFERENCE_ARCHIVES_DIRECTORY: &str = "zonos/reference_archives";
const EXTRACTION_DIRECTORY_NAME: &str = ".extraction";

/// The committed record of where each ZONOS voice's reference recording comes from and under what licence.
#[derive(Debug, Deserialize)]
struct ZonosVoiceRegistrySerial {
    archives: Vec<ReferenceArchiveSerial>,
    voices: Vec<ZonosVoiceSourceSerial>,
}

#[derive(Debug, Deserialize)]
struct ReferenceArchiveSerial {
    archive_id: String,
    url: String,
    size_bytes: u64,
    sha256: String,
    /// SPDX identifier of the recordings' licence.
    licence: String,
    attribution: String,
}

/* The registry also records each voice's language, gender and reference transcript for its readers. */
#[derive(Debug, Deserialize)]
struct ZonosVoiceSourceSerial {
    voice_id: String,
    archive_id: String,
    /// The reference recording's path inside the archive.
    member: String,
}

/// A speaker embedding encoded from a reference recording, ready for a generation request.
#[derive(Debug, Clone, PartialEq)]
pub struct ZonosVoice {
    pub speaker_embedding_base64: String,
}

/// The voices of `voice_ids`, encoded first from their reference recordings when `models/` lacks them.
pub fn ensure_zonos_voices(models_directory: &Path, voice_ids: &BTreeSet<&str>) -> Result<BTreeMap<String, ZonosVoice>, AppError> {
    let voice_sources: Vec<&'static ZonosVoiceSourceSerial> = voice_ids.iter().map(|voice_id| voice_source(voice_id)).collect::<Result<_, _>>()?;
    let missing_sources: Vec<&'static ZonosVoiceSourceSerial> = voice_sources
        .iter()
        .copied()
        .filter(|voice_source| !is_encoded(models_directory, &voice_source.voice_id))
        .collect();

    if !missing_sources.is_empty() {
        encode_voices(models_directory, &missing_sources)?;
    }

    voice_sources
        .iter()
        .map(|voice_source| Ok((voice_source.voice_id.clone(), read_voice(models_directory, &voice_source.voice_id)?)))
        .collect()
}

/// Encodes every voice of the registry again from its reference recording.
pub fn encode_every_zonos_voice(models_directory: &Path) -> Result<(), AppError> {
    let voice_sources: Vec<&'static ZonosVoiceSourceSerial> = VOICE_REGISTRY.voices.iter().collect();

    encode_voices(models_directory, &voice_sources)?;
    log::info!("encoded the ZONOS voices; [voices={}]", voice_sources.len());

    Ok(())
}

fn voice_source(voice_id: &str) -> Result<&'static ZonosVoiceSourceSerial, AppError> {
    VOICE_REGISTRY
        .voices
        .iter()
        .find(|voice_source| voice_source.voice_id == voice_id)
        .ok_or_else(|| AppError::from(format!("the ZONOS voice registry has no such voice; [voice_id={voice_id}]")))
}

fn reference_archive(archive_id: &str) -> Result<&'static ReferenceArchiveSerial, AppError> {
    VOICE_REGISTRY
        .archives
        .iter()
        .find(|archive| archive.archive_id == archive_id)
        .ok_or_else(|| AppError::from(format!("the ZONOS voice registry has no such archive; [archive_id={archive_id}]")))
}

fn voices_directory(models_directory: &Path) -> PathBuf {
    models_directory.join(VOICES_DIRECTORY)
}

fn embedding_path(models_directory: &Path, voice_id: &str) -> PathBuf {
    voices_directory(models_directory).join(format!("{voice_id}.npy"))
}

fn reference_path(models_directory: &Path, voice_id: &str) -> PathBuf {
    voices_directory(models_directory).join(format!("{voice_id}.wav"))
}

fn is_encoded(models_directory: &Path, voice_id: &str) -> bool {
    embedding_path(models_directory, voice_id).exists()
}

fn read_voice(models_directory: &Path, voice_id: &str) -> Result<ZonosVoice, AppError> {
    let embedding_bytes: Vec<u8> = fs::read(embedding_path(models_directory, voice_id))?;

    Ok(ZonosVoice {
        speaker_embedding_base64: base64::engine::general_purpose::STANDARD.encode(embedding_bytes),
    })
}

/* Each archive is downloaded once for all of its voices and removed afterwards, since nothing but encoding reads it. */
fn encode_voices(models_directory: &Path, voice_sources: &[&'static ZonosVoiceSourceSerial]) -> Result<(), AppError> {
    let encoder_files: SpeakerEncoderFiles = zonos_models::ensure_speaker_encoder_files(models_directory)?;
    let mut sources_by_archive: BTreeMap<&str, Vec<&'static ZonosVoiceSourceSerial>> = BTreeMap::new();

    for voice_source in voice_sources {
        sources_by_archive.entry(voice_source.archive_id.as_str()).or_default().push(voice_source);
    }

    fs::create_dir_all(voices_directory(models_directory))?;

    for (archive_id, archive_sources) in sources_by_archive {
        let archive: &'static ReferenceArchiveSerial = reference_archive(archive_id)?;
        let archive_relative_path: String = format!("{REFERENCE_ARCHIVES_DIRECTORY}/{archive_id}.tar.gz");
        let pinned_archive: PinnedFile<'_> = PinnedFile {
            relative_path: &archive_relative_path,
            url: &archive.url,
            size_bytes: archive.size_bytes,
            sha256: &archive.sha256,
        };
        let archive_path: PathBuf = pinned_file::ensure_pinned_file(models_directory, &pinned_archive)?;

        log::info!("encoding ZONOS voices from an archive; [archive_id={archive_id} licence={} attribution={}]", archive.licence, archive.attribution);

        extract_references(models_directory, &archive_path, &archive_sources)?;

        for voice_source in &archive_sources {
            encode_voice(models_directory, &encoder_files, voice_source)?;
        }

        fs::remove_file(&archive_path)?;
    }

    Ok(())
}

fn extract_references(models_directory: &Path, archive_path: &Path, voice_sources: &[&ZonosVoiceSourceSerial]) -> Result<(), AppError> {
    let extraction_directory: PathBuf = voices_directory(models_directory).join(EXTRACTION_DIRECTORY_NAME);

    if extraction_directory.exists() {
        fs::remove_dir_all(&extraction_directory)?;
    }

    fs::create_dir_all(&extraction_directory)?;

    log::info!("extracting reference recordings; [archive={} recordings={}]", archive_path.display(), voice_sources.len());

    let status: ExitStatus = Command::new("tar")
        .arg("-xzf")
        .arg(archive_path)
        .arg("-C")
        .arg(&extraction_directory)
        .args(voice_sources.iter().map(|voice_source| voice_source.member.as_str()))
        .status()?;

    if !status.success() {
        return Err(AppError::from(format!("could not extract reference recordings; [archive={} status={status}]", archive_path.display())));
    }

    for voice_source in voice_sources {
        fs::rename(extraction_directory.join(&voice_source.member), reference_path(models_directory, &voice_source.voice_id))?;
    }

    fs::remove_dir_all(&extraction_directory)?;

    Ok(())
}

fn encode_voice(models_directory: &Path, encoder_files: &SpeakerEncoderFiles, voice_source: &ZonosVoiceSourceSerial) -> Result<(), AppError> {
    let reference: PathBuf = reference_path(models_directory, &voice_source.voice_id);
    let output: Output = Command::new(&encoder_files.program)
        .arg(&encoder_files.model)
        .arg("--audio")
        .arg(&reference)
        .arg(embedding_path(models_directory, &voice_source.voice_id))
        .arg("--gpu")
        .output()?;

    if !output.status.success() {
        return Err(AppError::from(format!(
            "the speaker encoder failed; [voice_id={} status={} detail={}]",
            voice_source.voice_id,
            output.status,
            String::from_utf8_lossy(&output.stderr).lines().last().unwrap_or_default(),
        )));
    }

    log::info!("encoded a ZONOS voice; [voice_id={}]", voice_source.voice_id);

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::speech_engine::{self, LISTENING_PERSONA_COUNT, PersonaKind, VoiceProfile, ZonosSpeech};

    #[test]
    fn every_zonos_voice_a_persona_can_speak_in_is_in_the_registry() {
        for language in speech_engine::SPEECH_LANGUAGES {
            let zonos: &ZonosSpeech = language.zonos.as_ref().unwrap();
            let personas: Vec<PersonaKind> = [PersonaKind::Narrator, PersonaKind::FemaleSpeaker(0), PersonaKind::FemaleSpeaker(1), PersonaKind::MaleSpeaker(0), PersonaKind::MaleSpeaker(1)]
                .into_iter()
                .chain((0..LISTENING_PERSONA_COUNT).map(PersonaKind::ListeningExercise))
                .collect();

            for persona in personas {
                let voice_order: Vec<VoiceProfile> = zonos.voice_order_for(persona);

                for profile in voice_order {
                    assert!(voice_source(profile.voice_id).is_ok(), "{}", profile.voice_id);
                }
            }
        }
    }

    #[test]
    fn every_registry_voice_names_an_archive_of_the_registry() {
        for voice_source in &VOICE_REGISTRY.voices {
            assert!(reference_archive(&voice_source.archive_id).is_ok(), "{}", voice_source.voice_id);
        }
    }
}
