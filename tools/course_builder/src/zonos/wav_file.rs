use shared::AppError;

const RIFF_HEADER_BYTES: usize = 12;
const CHUNK_HEADER_BYTES: usize = 8;
const PCM_FORMAT: u16 = 1;
const BITS_PER_SAMPLE: u16 = 16;

/// Mono 16-bit PCM audio, the WAV format `zonos3-server` answers with.
#[derive(Debug, Clone, PartialEq)]
pub struct MonoPcmAudio {
    pub sample_rate: u32,
    pub samples: Vec<i16>,
}

pub fn parse_mono_pcm_wav(bytes: &[u8]) -> Result<MonoPcmAudio, AppError> {
    let is_wav: bool = bytes.len() >= RIFF_HEADER_BYTES && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE";

    if !is_wav {
        return Err(AppError::from("not a WAV file".to_string()));
    }

    let mut sample_rate: Option<u32> = None;
    let mut offset: usize = RIFF_HEADER_BYTES;

    while offset + CHUNK_HEADER_BYTES <= bytes.len() {
        let chunk_id: &[u8] = &bytes[offset..offset + 4];
        let chunk_length: usize = read_u32(bytes, offset + 4) as usize;
        let chunk_start: usize = offset + CHUNK_HEADER_BYTES;
        let chunk_end: usize = (chunk_start + chunk_length).min(bytes.len());

        match chunk_id {
            b"fmt " => sample_rate = Some(read_mono_pcm_format(&bytes[chunk_start..chunk_end])?),
            b"data" => {
                let Some(sample_rate) = sample_rate
                else {
                    return Err(AppError::from("a WAV file's data precedes its format".to_string()));
                };

                let samples: Vec<i16> = bytes[chunk_start..chunk_end]
                    .chunks_exact(2)
                    .map(|sample_bytes| i16::from_le_bytes([sample_bytes[0], sample_bytes[1]]))
                    .collect();

                return Ok(MonoPcmAudio { sample_rate, samples });
            },
            _ => {},
        }

        offset = chunk_start + chunk_length + chunk_length % 2;
    }

    Err(AppError::from("a WAV file has no data".to_string()))
}

fn read_mono_pcm_format(format_chunk: &[u8]) -> Result<u32, AppError> {
    if format_chunk.len() < 16 {
        return Err(AppError::from("a WAV file's format is truncated".to_string()));
    }

    let audio_format: u16 = read_u16(format_chunk, 0);
    let channel_count: u16 = read_u16(format_chunk, 2);
    let bits_per_sample: u16 = read_u16(format_chunk, 14);

    if audio_format != PCM_FORMAT || channel_count != 1 || bits_per_sample != BITS_PER_SAMPLE {
        return Err(AppError::from(format!(
            "a WAV file is not mono 16-bit PCM; [format={audio_format} channels={channel_count} bits={bits_per_sample}]",
        )));
    }

    Ok(read_u32(format_chunk, 4))
}

pub fn mono_pcm_wav_bytes(audio: &MonoPcmAudio) -> Vec<u8> {
    let data_length: u32 = (audio.samples.len() * 2) as u32;
    let byte_rate: u32 = audio.sample_rate * 2;
    let mut bytes: Vec<u8> = Vec::with_capacity(44 + data_length as usize);

    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_length).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16_u32.to_le_bytes());
    bytes.extend_from_slice(&PCM_FORMAT.to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&audio.sample_rate.to_le_bytes());
    bytes.extend_from_slice(&byte_rate.to_le_bytes());
    bytes.extend_from_slice(&2_u16.to_le_bytes());
    bytes.extend_from_slice(&BITS_PER_SAMPLE.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_length.to_le_bytes());

    for sample in &audio.samples {
        bytes.extend_from_slice(&sample.to_le_bytes());
    }

    bytes
}

fn read_u16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([bytes[offset], bytes[offset + 1], bytes[offset + 2], bytes[offset + 3]])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_mono_pcm_wav_reads_what_mono_pcm_wav_bytes_writes() {
        let audio: MonoPcmAudio = MonoPcmAudio {
            sample_rate: 44_100,
            samples: vec![0, 1, -1, i16::MAX, i16::MIN],
        };

        assert_eq!(parse_mono_pcm_wav(&mono_pcm_wav_bytes(&audio)).unwrap(), audio);
    }
}
