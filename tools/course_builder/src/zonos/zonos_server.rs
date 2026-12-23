use std::fs::File;
use std::net::{Ipv4Addr, SocketAddr, TcpListener};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use shared::AppError;

use crate::speech_engine::ZonosSpeech;
use crate::zonos::zonos_client::ZonosClient;
use crate::zonos::zonos_models::ZonosFiles;

const SERVER_HOST: Ipv4Addr = Ipv4Addr::LOCALHOST;
const SERVER_PORT_RANGE: std::ops::Range<u16> = 4600..4700;
/// Requests the server decodes together; more concurrent requests wait for a slot.
pub const SERVER_BATCH_SLOTS: usize = 8;
const STARTUP_TIMEOUT: Duration = Duration::from_secs(180);
const STARTUP_POLL_INTERVAL: Duration = Duration::from_millis(500);

/// A running `zonos3-server` child process.
pub struct ZonosServer {
    child: Child,
    pub base_url: String,
    pub log_path: PathBuf,
}

impl ZonosServer {
    /* A language's alignment heads let the server guard against skips and stalls and cut a short text out of its filler sentence. */
    pub fn start(files: &ZonosFiles, languages: &[&ZonosSpeech]) -> Result<ZonosServer, AppError> {
        let port: u16 = free_local_port()?;
        let log_path: PathBuf = std::env::temp_dir().join(format!("language-zonos-server-{}.log", std::process::id()));
        let mut command: Command = Command::new(&files.server_program);

        command
            .arg(&files.backbone)
            .arg("--spk-encoder")
            .arg(&files.speaker_encoder.model)
            .arg("--zac")
            .arg(&files.decoder)
            .args(["--host", &SERVER_HOST.to_string(), "--port", &port.to_string()])
            .args(["--batch", &SERVER_BATCH_SLOTS.to_string()]);

        for language in languages {
            let alignment_heads_argument: String =
                format!("{}={}", language.language_code, files.alignment_heads_path(language.alignment_heads_code).display());

            command.args(["--laci-heads", &alignment_heads_argument]);
        }

        let log_file: File = File::create(&log_path)?;
        let child: Child = command.stdout(Stdio::null()).stderr(log_file).spawn()?;
        let mut server: ZonosServer = ZonosServer {
            child,
            base_url: format!("http://{SERVER_HOST}:{port}"),
            log_path,
        };

        server.wait_until_ready()?;
        log::info!("started the ZONOS server; [url={} log={}]", server.base_url, server.log_path.display());

        Ok(server)
    }

    fn wait_until_ready(&mut self) -> Result<(), AppError> {
        let client: ZonosClient = ZonosClient::create(&self.base_url)?;
        let started: Instant = Instant::now();

        loop {
            let ready: bool = client.is_ready();

            if ready {
                return Ok(());
            }

            if let Some(status) = self.child.try_wait()? {
                return Err(AppError::from(format!("the ZONOS server exited at startup; [status={status} log={}]", self.log_path.display())));
            }

            if started.elapsed() > STARTUP_TIMEOUT {
                return Err(AppError::from(format!(
                    "the ZONOS server did not start; [timeout_seconds={} log={}]",
                    STARTUP_TIMEOUT.as_secs(),
                    self.log_path.display(),
                )));
            }

            thread::sleep(STARTUP_POLL_INTERVAL);
        }
    }

    pub fn stop(mut self) -> Result<(), AppError> {
        self.kill_child()
    }

    fn kill_child(&mut self) -> Result<(), AppError> {
        let exited: bool = self.child.try_wait()?.is_some();

        if !exited {
            self.child.kill()?;
            self.child.wait()?;
        }

        Ok(())
    }
}

/* Stops a server left running when synthesis returns early with an error. */
impl Drop for ZonosServer {
    fn drop(&mut self) {
        if let Err(error) = self.kill_child() {
            log::warn!("could not stop the ZONOS server; [detail={error}]");
        }
    }
}

fn free_local_port() -> Result<u16, AppError> {
    for port in SERVER_PORT_RANGE {
        let bound: std::io::Result<TcpListener> = TcpListener::bind(SocketAddr::from((SERVER_HOST, port)));

        if bound.is_ok() {
            return Ok(port);
        }
    }

    Err(AppError::from(format!(
        "no free local port for the ZONOS server; [first={} last={}]",
        SERVER_PORT_RANGE.start,
        SERVER_PORT_RANGE.end - 1,
    )))
}
