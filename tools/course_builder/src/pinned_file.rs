use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};

use sha2::{Digest, Sha256};
use shared::AppError;

const HASH_BUFFER_BYTES: usize = 1 << 20;

/// A downloaded file whose URL names a fixed revision, so a later upstream change cannot alter it.
pub struct PinnedFile {
    pub relative_path: &'static str,
    pub url: &'static str,
    pub size_bytes: u64,
    pub sha256: &'static str,
}

/// The file's path under `directory`, downloaded first when it is missing or differs from its pin.
pub fn ensure_pinned_file(directory: &Path, pinned_file: &PinnedFile) -> Result<PathBuf, AppError> {
    let destination: PathBuf = directory.join(pinned_file.relative_path);

    if matches_pin(&destination, pinned_file)? {
        return Ok(destination);
    }

    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)?;
    }

    log::info!("downloading a pinned file; [path={} url={}]", pinned_file.relative_path, pinned_file.url);

    let partial_path: PathBuf = destination.with_extension("partial");
    let status: ExitStatus = Command::new("curl")
        .args(["--fail", "--location", "--silent", "--show-error", "--output"])
        .arg(&partial_path)
        .arg(pinned_file.url)
        .status()?;

    if !status.success() {
        return Err(AppError::from(format!("download failed; [url={} status={status}]", pinned_file.url)));
    }

    let downloaded_matches_pin: bool = matches_pin(&partial_path, pinned_file)?;

    if !downloaded_matches_pin {
        fs::remove_file(&partial_path)?;

        return Err(AppError::from(format!("size or checksum mismatch after download; [path={}]", pinned_file.relative_path)));
    }

    fs::rename(&partial_path, &destination)?;

    Ok(destination)
}

fn matches_pin(path: &Path, pinned_file: &PinnedFile) -> Result<bool, AppError> {
    let Ok(metadata) = fs::metadata(path)
    else {
        return Ok(false);
    };

    if metadata.len() != pinned_file.size_bytes {
        return Ok(false);
    }

    let computed_sha256: String = sha256_of_file(path)?;

    Ok(computed_sha256 == pinned_file.sha256)
}

fn sha256_of_file(path: &Path) -> Result<String, AppError> {
    let mut file: File = File::open(path)?;
    let mut hasher: Sha256 = Sha256::new();
    let mut buffer: Vec<u8> = vec![0; HASH_BUFFER_BYTES];

    loop {
        let read_count: usize = match file.read(&mut buffer) {
            Ok(0) => break,
            Ok(read_count) => read_count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(AppError::from(error)),
        };

        hasher.update(&buffer[..read_count]);
    }

    let digest: [u8; 32] = hasher.finalize().into();

    Ok(digest.iter().map(|byte| format!("{byte:02x}")).collect())
}
