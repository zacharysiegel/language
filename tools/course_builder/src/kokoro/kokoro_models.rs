use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};

use shared::AppError;

use crate::pinned_file::{self, PinnedFile};

const KOKORO_VOICES_DIRECTORY: &str = "voices";
const ONNX_RUNTIME_DIRECTORY: &str = "onnxruntime";
const ONNX_RUNTIME_LIBRARY_PATH: &str = "onnxruntime/onnxruntime-osx-arm64-1.30.0/lib/libonnxruntime.dylib";
const ONNX_RUNTIME_ARCHIVE_NAME: &str = "onnxruntime.tgz";

const MODEL_FILES: [PinnedFile<'static>; 8] = [
    PinnedFile {
        relative_path: "config.json",
        url: "https://huggingface.co/hexgrad/Kokoro-82M/resolve/f3ff3571791e39611d31c381e3a41a3af07b4987/config.json",
        size_bytes: 2_351,
        sha256: "5abb01e2403b072bf03d04fde160443e209d7a0dad49a423be15196b9b43c17f",
    },
    PinnedFile {
        relative_path: "model.onnx",
        url: "https://huggingface.co/onnx-community/Kokoro-82M-v1.0-ONNX/resolve/1939ad2a8e416c0acfeecc08a694d14ef25f2231/onnx/model.onnx",
        size_bytes: 325_532_232,
        sha256: "8fbea51ea711f2af382e88c833d9e288c6dc82ce5e98421ea61c058ce21a34cb",
    },
    PinnedFile {
        relative_path: "voices/pf_dora.bin",
        url: "https://huggingface.co/onnx-community/Kokoro-82M-v1.0-ONNX/resolve/1939ad2a8e416c0acfeecc08a694d14ef25f2231/voices/pf_dora.bin",
        size_bytes: 522_240,
        sha256: "3da7b5b2d91847ebf5646f57631af6ececae3c29a89cd300f06edf9aa6cfe9ee",
    },
    PinnedFile {
        relative_path: "voices/pm_alex.bin",
        url: "https://huggingface.co/onnx-community/Kokoro-82M-v1.0-ONNX/resolve/1939ad2a8e416c0acfeecc08a694d14ef25f2231/voices/pm_alex.bin",
        size_bytes: 522_240,
        sha256: "0175c753f59c54e7fd5a995bedef0c5ff2fb67e0043dd3dcb2ae74ec2acbeb2a",
    },
    PinnedFile {
        relative_path: "voices/pm_santa.bin",
        url: "https://huggingface.co/onnx-community/Kokoro-82M-v1.0-ONNX/resolve/1939ad2a8e416c0acfeecc08a694d14ef25f2231/voices/pm_santa.bin",
        size_bytes: 522_240,
        sha256: "8b012db3185778afe2e45a62cbad69db73021774fe68dda634bcc748a982eede",
    },
    PinnedFile {
        relative_path: "voices/ef_dora.bin",
        url: "https://huggingface.co/onnx-community/Kokoro-82M-v1.0-ONNX/resolve/1939ad2a8e416c0acfeecc08a694d14ef25f2231/voices/ef_dora.bin",
        size_bytes: 522_240,
        sha256: "f66ec66bd295acb18372e37008533a9a3228483ccd294e7538d5d9294ac9a532",
    },
    PinnedFile {
        relative_path: "voices/em_alex.bin",
        url: "https://huggingface.co/onnx-community/Kokoro-82M-v1.0-ONNX/resolve/1939ad2a8e416c0acfeecc08a694d14ef25f2231/voices/em_alex.bin",
        size_bytes: 522_240,
        sha256: "27809e9eafdcbcfff90a3016c697568676531de2a2c39cee29c96c7bd6b83e95",
    },
    PinnedFile {
        relative_path: "voices/em_santa.bin",
        url: "https://huggingface.co/onnx-community/Kokoro-82M-v1.0-ONNX/resolve/1939ad2a8e416c0acfeecc08a694d14ef25f2231/voices/em_santa.bin",
        size_bytes: 522_240,
        sha256: "ad43b774e1ca24d05c6161297d8aeb770ac3d29bb95daf516727af5f7d543683",
    },
];

const ONNX_RUNTIME_ARCHIVE: PinnedFile<'static> = PinnedFile {
    relative_path: ONNX_RUNTIME_ARCHIVE_NAME,
    url: "https://github.com/microsoft/onnxruntime/releases/download/v1.30.0/onnxruntime-osx-arm64-1.30.0.tgz",
    size_bytes: 42_373_116,
    sha256: "6ebb5062a934537c352937821f9fe9718e7de1a2db1122a93dd363ffd53a7012",
};

#[derive(Debug, Clone)]
pub struct KokoroFiles {
    pub onnx_runtime_library: PathBuf,
    pub model: PathBuf,
    pub config: PathBuf,
    voices_directory: PathBuf,
}

impl KokoroFiles {
    pub fn voice_path(&self, voice_id: &str) -> PathBuf {
        self.voices_directory.join(format!("{voice_id}.bin"))
    }
}

/// Downloads any missing model file and the ONNX Runtime library, and checks every download against its pinned checksum.
pub fn ensure_kokoro_files(models_directory: &Path) -> Result<KokoroFiles, AppError> {
    fs::create_dir_all(models_directory.join(KOKORO_VOICES_DIRECTORY))?;

    for model_file in &MODEL_FILES {
        pinned_file::ensure_pinned_file(models_directory, model_file)?;
    }

    let library_path: PathBuf = models_directory.join(ONNX_RUNTIME_LIBRARY_PATH);

    if !library_path.exists() {
        pinned_file::ensure_pinned_file(models_directory, &ONNX_RUNTIME_ARCHIVE)?;
        extract_onnx_runtime(models_directory)?;
    }

    Ok(KokoroFiles {
        onnx_runtime_library: library_path,
        model: models_directory.join("model.onnx"),
        config: models_directory.join("config.json"),
        voices_directory: models_directory.join(KOKORO_VOICES_DIRECTORY),
    })
}

fn extract_onnx_runtime(models_directory: &Path) -> Result<(), AppError> {
    let extraction_directory: PathBuf = models_directory.join(ONNX_RUNTIME_DIRECTORY);

    fs::create_dir_all(&extraction_directory)?;

    let status: ExitStatus = Command::new("tar")
        .arg("-xzf")
        .arg(models_directory.join(ONNX_RUNTIME_ARCHIVE_NAME))
        .arg("-C")
        .arg(&extraction_directory)
        .status()?;

    if !status.success() {
        return Err(AppError::from(format!("could not extract the ONNX Runtime archive; [status={status}]")));
    }

    Ok(())
}
