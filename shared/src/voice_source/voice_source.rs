use std::sync::LazyLock;

use serde::Deserialize;

/// The committed record of where each ZONOS voice's reference recording comes from and under what licence.
pub const ZONOS_VOICE_SOURCES_JSON: &str = include_str!("zonos_voices.json");

static ZONOS_VOICE_ATTRIBUTIONS: LazyLock<Vec<VoiceSourceAttribution>> =
    LazyLock::new(|| voice_source_attributions(ZONOS_VOICE_SOURCES_JSON).expect("the committed ZONOS voice sources parse"));

/// The credit a dataset's licence requires for voices derived from its recordings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceSourceAttribution {
    /// The dataset's credit line, naming its authors.
    pub attribution: String,
    pub dataset_url: String,
    pub licence_name: String,
    pub licence_url: String,
}

impl VoiceSourceAttribution {
    /// The sentence crediting the dataset for the Zonos voices.
    pub fn derivation_statement(&self) -> String {
        format!("The Zonos voices are derived from recordings in {}.", self.attribution)
    }
}

#[derive(Debug, Deserialize)]
struct VoiceSourcesSerial {
    archives: Vec<VoiceSourceArchiveSerial>,
}

#[derive(Debug, Deserialize)]
struct VoiceSourceArchiveSerial {
    attribution: String,
    dataset_url: String,
    licence_name: String,
    licence_url: String,
}

impl From<VoiceSourceArchiveSerial> for VoiceSourceAttribution {
    fn from(archive: VoiceSourceArchiveSerial) -> VoiceSourceAttribution {
        VoiceSourceAttribution {
            attribution: archive.attribution,
            dataset_url: archive.dataset_url,
            licence_name: archive.licence_name,
            licence_url: archive.licence_url,
        }
    }
}

/// The distinct attributions of the datasets the ZONOS voices were encoded from.
pub fn zonos_voice_attributions() -> &'static [VoiceSourceAttribution] {
    &ZONOS_VOICE_ATTRIBUTIONS
}

fn voice_source_attributions(voice_sources_json: &str) -> Result<Vec<VoiceSourceAttribution>, serde_json::Error> {
    let voice_sources: VoiceSourcesSerial = serde_json::from_str(voice_sources_json)?;
    let mut attributions: Vec<VoiceSourceAttribution> = Vec::new();

    for archive in voice_sources.archives {
        let attribution: VoiceSourceAttribution = VoiceSourceAttribution::from(archive);

        if !attributions.contains(&attribution) {
            attributions.push(attribution);
        }
    }

    Ok(attributions)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zonos_voice_attributions_name_the_licence_and_the_source_of_the_committed_voice_sources() {
        let attributions: &[VoiceSourceAttribution] = zonos_voice_attributions();

        assert_eq!(attributions.len(), 1);
        assert!(attributions[0].attribution.starts_with("FLEURS-R (Ma et al., 2024"));
        assert_eq!(attributions[0].dataset_url, "https://huggingface.co/datasets/google/fleurs-r");
        assert_eq!(attributions[0].licence_name, "Creative Commons Attribution 4.0 International");
        assert_eq!(attributions[0].licence_url, "https://creativecommons.org/licenses/by/4.0/");
    }
}
