use std::time::Duration;

use reqwest::blocking::{Client, Response};
use serde::Serialize;
use shared::AppError;

const REQUEST_TIMEOUT: Duration = Duration::from_secs(600);
const READINESS_TIMEOUT: Duration = Duration::from_secs(5);

/* Zyphra's generation registry defaults, sent explicitly so that another server default cannot change a clip. No speaking rate is sent: a fixed rate made recognition errors several times more frequent and makes a short text run on into its filler sentence. */
const TEMPERATURE: f64 = 0.75;
const TOP_K: u32 = 80;
const TOP_P: f64 = 0.69;
const MIN_P: f64 = 0.0;
const REPETITION_PENALTY: f64 = 2.4;
const REPETITION_WINDOW: u32 = 96;
const REPETITION_CODEBOOKS: u32 = 6;

#[derive(Debug, Clone, PartialEq)]
pub struct ZonosGeneration<'a> {
    pub text: &'a str,
    pub language_code: &'a str,
    pub seed: u32,
    /// A float32 `[192]` speaker embedding in NumPy's `.npy` format, base64-encoded.
    pub speaker_embedding_base64: &'a str,
}

#[derive(Serialize)]
struct GenerateSerialIn<'a> {
    text: &'a str,
    language: &'a str,
    stream: bool,
    format: &'static str,
    seed: u32,
    speaker_mode: &'static str,
    speaker_embedding_base64: &'a str,
    temperature: f64,
    topk: u32,
    top_p: f64,
    min_p: f64,
    repetition_penalty: f64,
    repetition_window: u32,
    repetition_codebooks: u32,
    laci: bool,
    short_text: &'static str,
}

impl<'a> From<&ZonosGeneration<'a>> for GenerateSerialIn<'a> {
    fn from(generation: &ZonosGeneration<'a>) -> GenerateSerialIn<'a> {
        GenerateSerialIn {
            text: generation.text,
            language: generation.language_code,
            stream: false,
            format: "wav",
            seed: generation.seed,
            speaker_mode: "embedding",
            speaker_embedding_base64: generation.speaker_embedding_base64,
            temperature: TEMPERATURE,
            topk: TOP_K,
            top_p: TOP_P,
            min_p: MIN_P,
            repetition_penalty: REPETITION_PENALTY,
            repetition_window: REPETITION_WINDOW,
            repetition_codebooks: REPETITION_CODEBOOKS,
            /* LACI regenerates a skip, a stall or an early end, and speaks a one- or two-word text before a filler sentence that the server cuts off. */
            laci: true,
            short_text: "auto",
        }
    }
}

/// Requests speech from a `zonos3-server`.
pub struct ZonosClient {
    client: Client,
    base_url: String,
}

impl ZonosClient {
    pub fn create(base_url: &str) -> Result<ZonosClient, AppError> {
        let client: Client = Client::builder().timeout(REQUEST_TIMEOUT).build().map_err(request_failure)?;

        Ok(ZonosClient {
            client,
            base_url: base_url.to_string(),
        })
    }

    pub fn is_ready(&self) -> bool {
        let response: Result<Response, reqwest::Error> =
            self.client.get(format!("{}/v2/capabilities", self.base_url)).timeout(READINESS_TIMEOUT).send();

        response.is_ok_and(|response| response.status().is_success())
    }

    /// A 16-bit mono WAV file.
    pub fn generate_wav(&self, generation: &ZonosGeneration) -> Result<Vec<u8>, AppError> {
        let request_body: GenerateSerialIn = GenerateSerialIn::from(generation);
        let response: Response = self
            .client
            .post(format!("{}/v2/generate", self.base_url))
            .json(&request_body)
            .send()
            .map_err(request_failure)?;
        let status: reqwest::StatusCode = response.status();
        let body: Vec<u8> = response.bytes().map_err(request_failure)?.to_vec();

        if !status.is_success() {
            return Err(AppError::from(format!(
                "the ZONOS server refused a generation; [status={status} detail={}]",
                String::from_utf8_lossy(&body),
            )));
        }

        Ok(body)
    }
}

fn request_failure(error: reqwest::Error) -> AppError {
    AppError::from(format!("ZONOS server request failed; [detail={error}]"))
}
