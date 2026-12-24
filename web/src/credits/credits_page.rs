use leptos::prelude::*;
use shared::voice_source::{self, VoiceSourceAttribution};

pub const CREDITS_SEGMENT: &str = "credits";

#[component]
pub fn CreditsPage() -> impl IntoView {
    let voice_credits: Vec<_> = voice_source::zonos_voice_attributions().iter().map(voice_credit).collect();

    view! {
        <div class="course-title">
            <h1>"Credits"</h1>
        </div>

        <section class="credits-section">
            <h2>"Voices"</h2>
            {voice_credits}
        </section>
    }
}

fn voice_credit(attribution: &VoiceSourceAttribution) -> impl IntoView + use<> {
    view! {
        <p>{attribution.derivation_statement()}</p>
        <p>
            <a href=attribution.licence_url.clone()>{attribution.licence_name.clone()}</a>
        </p>
        <p>
            <a href=attribution.dataset_url.clone()>{attribution.dataset_url.clone()}</a>
        </p>
    }
}
