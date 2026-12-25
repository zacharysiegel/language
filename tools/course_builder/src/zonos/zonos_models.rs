use std::fs;
use std::path::{Path, PathBuf};

use shared::AppError;

use crate::pinned_file::{self, PinnedFile};

/// Must match `ZONOS_COMMIT` in `scripts/build/build-zonos-runtime.sh`.
pub const ZONOS_RUNTIME_COMMIT: &str = "afa8e4b23138a195817116ac0ae2dc572f5e0131";

const RUNTIME_DIRECTORY: &str = "zonos/runtime";
const RUNTIME_COMMIT_FILE_NAME: &str = "COMMIT";
const RUNTIME_BUILD_DIRECTORY: &str = "source/servers/ggml/build";
const ALIGNMENT_HEADS_DIRECTORY: &str = "source/assets/laci_heads";
const SERVER_PROGRAM_NAME: &str = "zonos3-server";
const SPEAKER_ENCODER_PROGRAM_NAME: &str = "spk-encoder-cli";

/* The edit backbone is the release backbone plus the release text rows, whose pause marker short texts need; plain text runs through the release weights unchanged. */
const BACKBONE: PinnedFile<'static> = PinnedFile {
    relative_path: "zonos/gguf/backbone-ptq-edit.gguf",
    url: "https://huggingface.co/Zyphra/ZONOS3-Mini/resolve/8843977b1f3340c2bd8d7082692809ad5189e33c/gguf/backbone-ptq-edit.gguf",
    size_bytes: 663_491_840,
    sha256: "7e23d261e2cef3cbbbaa33f43fbe683acb393a157ac672f2de04858aef21011f",
};

const DECODER: PinnedFile<'static> = PinnedFile {
    relative_path: "zonos/gguf/zac-keep2.gguf",
    url: "https://huggingface.co/Zyphra/ZONOS3-Mini/resolve/8843977b1f3340c2bd8d7082692809ad5189e33c/gguf/zac-keep2.gguf",
    size_bytes: 452_325_440,
    sha256: "834e5b70b88294afc3c702a478487e0664dcc6b574c16fc6167d72444aabeafd",
};

const SPEAKER_ENCODER: PinnedFile<'static> = PinnedFile {
    relative_path: "zonos/gguf/spk-encoder.gguf",
    url: "https://huggingface.co/Zyphra/ZONOS3-Mini/resolve/8843977b1f3340c2bd8d7082692809ad5189e33c/gguf/spk-encoder.gguf",
    size_bytes: 45_385_728,
    sha256: "9539f340b70be246005403b9c254732e180e85e0b3c57fb1973f0d6bc6c59bdc",
};

const RECOGNITION_MODEL: PinnedFile<'static> = PinnedFile {
    relative_path: "whisper/ggml-large-v3-turbo.bin",
    url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-large-v3-turbo.bin",
    size_bytes: 1_624_555_275,
    sha256: "1fc70f774d38eb169993ac391eea357ef47c88757ef72ee5943879b7e8e2bc69",
};

pub struct SpeakerEncoderFiles {
    pub program: PathBuf,
    pub model: PathBuf,
}

pub struct ZonosFiles {
    pub server_program: PathBuf,
    pub backbone: PathBuf,
    pub decoder: PathBuf,
    pub speaker_encoder: SpeakerEncoderFiles,
    alignment_heads_directory: PathBuf,
    pub recognition_model: PathBuf,
}

impl ZonosFiles {
    pub fn alignment_heads_path(&self, alignment_heads_code: &str) -> PathBuf {
        self.alignment_heads_directory.join(format!("zonos3_mini_heads_{alignment_heads_code}.json"))
    }
}

/// Downloads any missing model file and checks the runtime that `scripts/build/build-zonos-runtime.sh` builds.
pub fn ensure_zonos_files(models_directory: &Path) -> Result<ZonosFiles, AppError> {
    let runtime_directory: PathBuf = built_runtime_directory(models_directory)?;

    Ok(ZonosFiles {
        server_program: runtime_directory.join(RUNTIME_BUILD_DIRECTORY).join(SERVER_PROGRAM_NAME),
        backbone: pinned_file::ensure_pinned_file(models_directory, &BACKBONE)?,
        decoder: pinned_file::ensure_pinned_file(models_directory, &DECODER)?,
        speaker_encoder: ensure_speaker_encoder_files(models_directory)?,
        alignment_heads_directory: runtime_directory.join(ALIGNMENT_HEADS_DIRECTORY),
        recognition_model: pinned_file::ensure_pinned_file(models_directory, &RECOGNITION_MODEL)?,
    })
}

pub fn ensure_speaker_encoder_files(models_directory: &Path) -> Result<SpeakerEncoderFiles, AppError> {
    let runtime_directory: PathBuf = built_runtime_directory(models_directory)?;

    Ok(SpeakerEncoderFiles {
        program: runtime_directory.join(RUNTIME_BUILD_DIRECTORY).join(SPEAKER_ENCODER_PROGRAM_NAME),
        model: pinned_file::ensure_pinned_file(models_directory, &SPEAKER_ENCODER)?,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZonosRuntimeState {
    Built,
    MissingOrStale,
}

pub fn zonos_runtime_state(models_directory: &Path) -> ZonosRuntimeState {
    let runtime_directory: PathBuf = models_directory.join(RUNTIME_DIRECTORY);
    let built_commit: String = fs::read_to_string(runtime_directory.join(RUNTIME_COMMIT_FILE_NAME)).unwrap_or_default();
    let programs_exist: bool = [SERVER_PROGRAM_NAME, SPEAKER_ENCODER_PROGRAM_NAME]
        .iter()
        .all(|program_name| runtime_directory.join(RUNTIME_BUILD_DIRECTORY).join(program_name).exists());

    if built_commit.trim() == ZONOS_RUNTIME_COMMIT && programs_exist {
        return ZonosRuntimeState::Built;
    }

    ZonosRuntimeState::MissingOrStale
}

fn built_runtime_directory(models_directory: &Path) -> Result<PathBuf, AppError> {
    let runtime_directory: PathBuf = models_directory.join(RUNTIME_DIRECTORY);

    if zonos_runtime_state(models_directory) == ZonosRuntimeState::MissingOrStale {
        return Err(AppError::from(format!(
            "the ZONOS runtime is missing or from another commit; run ./scripts/build/build-zonos-runtime.sh; [directory={} commit={ZONOS_RUNTIME_COMMIT}]",
            runtime_directory.display(),
        )));
    }

    Ok(runtime_directory)
}
