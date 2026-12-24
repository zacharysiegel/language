use shared::voice_source::{self, VoiceSourceAttribution};

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct VoiceSourceAttributionRecord {
    pub derivation_statement: String,
    pub dataset_url: String,
    pub licence_name: String,
    pub licence_url: String,
}

impl From<&VoiceSourceAttribution> for VoiceSourceAttributionRecord {
    fn from(attribution: &VoiceSourceAttribution) -> VoiceSourceAttributionRecord {
        VoiceSourceAttributionRecord {
            derivation_statement: attribution.derivation_statement(),
            dataset_url: attribution.dataset_url.clone(),
            licence_name: attribution.licence_name.clone(),
            licence_url: attribution.licence_url.clone(),
        }
    }
}

#[uniffi::export]
pub fn zonos_voice_attributions() -> Vec<VoiceSourceAttributionRecord> {
    voice_source::zonos_voice_attributions().iter().map(VoiceSourceAttributionRecord::from).collect()
}
