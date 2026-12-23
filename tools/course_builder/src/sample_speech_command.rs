use std::fs;
use std::path::{Path, PathBuf};

use shared::AppError;

use crate::audio_plan::AudioPlan;
use crate::audio_synthesis;
use crate::speech_engine::{self, PersonaKind, SpeechEngineKind};
use crate::workspace::WorkspacePaths;

const SAMPLES_FILE_NAME: &str = "samples.tsv";
const SAMPLE_PERSONAS: [PersonaKind; 6] = [
    PersonaKind::Narrator,
    PersonaKind::FemaleSpeaker(0),
    PersonaKind::MaleSpeaker(0),
    PersonaKind::FemaleSpeaker(1),
    PersonaKind::MaleSpeaker(1),
    PersonaKind::FemaleSpeaker(2),
];

/// Synthesizes each text with `engine` into `<output_directory>/<engine code>/`, by the narrator and the speakers in turn.
pub fn run_sample_speech(
    paths: &WorkspacePaths,
    engine: SpeechEngineKind,
    language_tag: &str,
    texts: &[String],
    output_directory: &Path,
) -> Result<bool, AppError> {
    speech_engine::speech_language(language_tag)?;

    let mut plan: AudioPlan = AudioPlan::new();
    let mut sample_lines: Vec<String> = Vec::with_capacity(texts.len());

    for (text_index, text) in texts.iter().enumerate() {
        let persona: PersonaKind = SAMPLE_PERSONAS[text_index % SAMPLE_PERSONAS.len()];
        let clip_key: String = plan.clip_key_for(language_tag, text, persona);

        sample_lines.push(format!("{clip_key}\t{}\t{text}", persona.key()));
    }

    let engine_directory: PathBuf = output_directory.join(engine.code());

    audio_synthesis::synthesize_missing_engine_audio(&plan, &engine_directory, &paths.models_directory, engine)?;

    let samples_path: PathBuf = engine_directory.join(SAMPLES_FILE_NAME);

    fs::write(&samples_path, sample_lines.join("\n") + "\n")?;
    log::info!("synthesized the samples; [engine={} samples={}]", engine.code(), samples_path.display());

    Ok(true)
}
