use shared::AppError;
use shared::course;

use crate::speech_engine::{PersonaKind, VoiceProfile};
use crate::zonos::transcript_language::TranscriptLanguageKind;
use crate::zonos::transcript_match::TranscriptTolerance;

/// The voices one engine has for each persona in one language.
#[derive(Debug, PartialEq)]
pub struct PersonaVoices {
    pub narrator: VoiceProfile,
    pub female_speakers: &'static [VoiceProfile],
    pub male_speakers: &'static [VoiceProfile],
    pub listening_pool: &'static [VoiceProfile],
}

/// What Kokoro needs to speak one target language.
#[derive(Debug, PartialEq)]
pub struct KokoroSpeech {
    /// The eSpeak NG voice that phonemizes the text for Kokoro.
    pub espeak_voice: &'static str,
    pub voices: PersonaVoices,
}

/// What ZONOS3-Mini needs to speak one target language, and to check a recording by speech recognition.
#[derive(Debug, PartialEq)]
pub struct ZonosSpeech {
    /// The code `zonos3-server` takes for the language.
    pub language_code: &'static str,
    /// The code in the name of the runtime's alignment-head file for the language.
    pub alignment_heads_code: &'static str,
    /// The code Whisper takes for the language.
    pub recognition_language_code: &'static str,
    pub transcript_language: TranscriptLanguageKind,
    pub transcript_tolerance: TranscriptTolerance,
    /// Each `voice_id` names a voice of the ZONOS voice registry, and each speed is 1.0: ZONOS3-Mini speaks at the rate it chooses.
    pub voices: PersonaVoices,
    /// The voices that narrate, in order, a clip the narrator's voice does not speak recognizably.
    pub narrator_fallbacks: &'static [VoiceProfile],
}

impl ZonosSpeech {
    /// The persona's voice, then the voices that speak for it, in order, when no recording in the voices before them
    /// passes the recognition check.
    pub fn voice_order_for(&self, persona: PersonaKind) -> Vec<VoiceProfile> {
        match persona {
            PersonaKind::Narrator => std::iter::once(self.voices.narrator).chain(self.narrator_fallbacks.iter().copied()).collect(),
            PersonaKind::FemaleSpeaker(index) => rotated_from(self.voices.female_speakers, index),
            PersonaKind::MaleSpeaker(index) => rotated_from(self.voices.male_speakers, index),
            PersonaKind::ListeningExercise(index) => rotated_from(self.voices.listening_pool, index),
        }
    }
}

fn rotated_from(voices: &[VoiceProfile], start: usize) -> Vec<VoiceProfile> {
    (0..voices.len()).map(|offset| voices[(start + offset) % voices.len()]).collect()
}

/// What the speech engines need to speak one target language.
#[derive(Debug, PartialEq)]
pub struct SpeechLanguage {
    /// The BCP 47 tag a course names as its target language.
    pub language_tag: &'static str,
    /// `None` when Kokoro has no voices for the language.
    pub kokoro: Option<KokoroSpeech>,
    /// `None` when ZONOS has no voices for the language.
    pub zonos: Option<ZonosSpeech>,
    pub macos_voices: PersonaVoices,
    /// Function words that cannot stand alone, each with the short phrase it is spoken in.
    pub isolated_word_phrases: &'static [(&'static str, &'static str)],
}

const fn profile(voice_id: &'static str, speed: f32) -> VoiceProfile {
    VoiceProfile { voice_id, speed }
}


/* Above the errors Whisper makes of its own on correctly spoken sentences (under 0.09 of the characters) and below most skipped or added words; Whisper hears one or two words alone less reliably. */
const ZONOS_TRANSCRIPT_TOLERANCE: TranscriptTolerance = TranscriptTolerance {
    maximum_sentence_character_error_proportion: 0.10,
    maximum_short_text_character_error_proportion: 0.25,
};

/* Whisper makes more errors of its own in Ukrainian, up to about 0.11 of a sentence's characters, often Russian spellings of Ukrainian words. */
const UKRAINIAN_ZONOS_TRANSCRIPT_TOLERANCE: TranscriptTolerance = TranscriptTolerance {
    maximum_sentence_character_error_proportion: 0.12,
    maximum_short_text_character_error_proportion: 0.34,
};

pub const BRAZILIAN_PORTUGUESE: SpeechLanguage = SpeechLanguage {
    language_tag: course::BRAZILIAN_PORTUGUESE_LANGUAGE_TAG,
    kokoro: Some(KokoroSpeech {
        espeak_voice: "pt-br",
        voices: PersonaVoices {
            narrator: profile("pf_dora", 0.95),
            female_speakers: &[profile("pf_dora", 1.0), profile("pf_dora", 1.1), profile("pf_dora", 0.9)],
            male_speakers: &[profile("pm_alex", 1.0), profile("pm_santa", 1.0), profile("pm_alex", 1.1), profile("pm_santa", 0.9)],
            listening_pool: &[
                profile("pf_dora", 1.0),
                profile("pm_alex", 1.0),
                profile("pm_santa", 1.0),
                profile("pf_dora", 0.9),
                profile("pm_alex", 0.9),
                profile("pm_santa", 0.9),
            ],
        },
    }),
    zonos: Some(ZonosSpeech {
        language_code: "pt_br",
        alignment_heads_code: "pt",
        recognition_language_code: "pt",
        transcript_language: TranscriptLanguageKind::Portuguese,
        transcript_tolerance: ZONOS_TRANSCRIPT_TOLERANCE,
        voices: PersonaVoices {
            narrator: profile("pt_br_female_1", 1.0),
            female_speakers: &[profile("pt_br_female_1", 1.0), profile("pt_br_female_2", 1.0), profile("pt_br_female_3", 1.0)],
            male_speakers: &[profile("pt_br_male_1", 1.0), profile("pt_br_male_2", 1.0)],
            listening_pool: &[
                profile("pt_br_female_1", 1.0),
                profile("pt_br_male_1", 1.0),
                profile("pt_br_female_2", 1.0),
                profile("pt_br_male_2", 1.0),
                profile("pt_br_female_3", 1.0),
            ],
        },
        narrator_fallbacks: &[profile("pt_br_male_2", 1.0)],
    }),
    macos_voices: PersonaVoices {
        narrator: profile("Luciana", 1.0),
        female_speakers: &[
            profile("Luciana", 1.0),
            profile("Flo (Portuguese (Brazil))", 1.0),
            profile("Sandy (Portuguese (Brazil))", 1.0),
            profile("Shelley (Portuguese (Brazil))", 1.0),
        ],
        male_speakers: &[
            profile("Reed (Portuguese (Brazil))", 1.0),
            profile("Eddy (Portuguese (Brazil))", 1.0),
            profile("Rocko (Portuguese (Brazil))", 1.0),
        ],
        listening_pool: &[
            profile("Luciana", 1.0),
            profile("Flo (Portuguese (Brazil))", 1.0),
            profile("Sandy (Portuguese (Brazil))", 1.0),
            profile("Shelley (Portuguese (Brazil))", 1.0),
            profile("Reed (Portuguese (Brazil))", 1.0),
            profile("Eddy (Portuguese (Brazil))", 1.0),
            profile("Rocko (Portuguese (Brazil))", 1.0),
        ],
    },
    isolated_word_phrases: &[
        ("o", "o livro"),
        ("a", "a casa"),
        ("os", "os livros"),
        ("as", "as casas"),
        ("e", "e eu"),
        ("é", "é bom"),
        ("à", "à casa"),
        ("às", "às casas"),
        ("de", "de casa"),
        ("do", "do livro"),
        ("da", "da casa"),
        ("no", "no livro"),
        ("na", "na casa"),
        ("em", "em casa"),
        ("ao", "ao livro"),
        ("um", "um livro"),
        ("uns", "uns livros"),
    ],
};

pub const MEXICAN_SPANISH: SpeechLanguage = SpeechLanguage {
    language_tag: course::MEXICAN_SPANISH_LANGUAGE_TAG,
    kokoro: Some(KokoroSpeech {
        espeak_voice: "es-419",
        voices: PersonaVoices {
            narrator: profile("ef_dora", 0.95),
            female_speakers: &[profile("ef_dora", 1.0), profile("ef_dora", 1.1), profile("ef_dora", 0.9)],
            male_speakers: &[profile("em_alex", 1.0), profile("em_santa", 1.0), profile("em_alex", 1.1), profile("em_santa", 0.9)],
            listening_pool: &[
                profile("ef_dora", 1.0),
                profile("em_alex", 1.0),
                profile("em_santa", 1.0),
                profile("ef_dora", 0.9),
                profile("em_alex", 0.9),
                profile("em_santa", 0.9),
            ],
        },
    }),
    zonos: Some(ZonosSpeech {
        language_code: "es",
        alignment_heads_code: "es",
        recognition_language_code: "es",
        transcript_language: TranscriptLanguageKind::Spanish,
        transcript_tolerance: ZONOS_TRANSCRIPT_TOLERANCE,
        voices: PersonaVoices {
            narrator: profile("es_419_female_1", 1.0),
            female_speakers: &[profile("es_419_female_1", 1.0), profile("es_419_female_2", 1.0)],
            male_speakers: &[profile("es_419_male_1", 1.0), profile("es_419_male_2", 1.0)],
            listening_pool: &[
                profile("es_419_female_1", 1.0),
                profile("es_419_male_1", 1.0),
                profile("es_419_female_2", 1.0),
                profile("es_419_male_2", 1.0),
            ],
        },
        narrator_fallbacks: &[profile("es_419_female_2", 1.0)],
    }),
    macos_voices: PersonaVoices {
        narrator: profile("Paulina", 1.0),
        female_speakers: &[
            profile("Paulina", 1.0),
            profile("Flo (Spanish (Mexico))", 1.0),
            profile("Sandy (Spanish (Mexico))", 1.0),
            profile("Shelley (Spanish (Mexico))", 1.0),
        ],
        male_speakers: &[
            profile("Reed (Spanish (Mexico))", 1.0),
            profile("Eddy (Spanish (Mexico))", 1.0),
            profile("Rocko (Spanish (Mexico))", 1.0),
        ],
        listening_pool: &[
            profile("Paulina", 1.0),
            profile("Flo (Spanish (Mexico))", 1.0),
            profile("Sandy (Spanish (Mexico))", 1.0),
            profile("Shelley (Spanish (Mexico))", 1.0),
            profile("Reed (Spanish (Mexico))", 1.0),
            profile("Eddy (Spanish (Mexico))", 1.0),
            profile("Rocko (Spanish (Mexico))", 1.0),
        ],
    },
    isolated_word_phrases: &[
        ("y", "y tú"),
        ("o", "o no"),
        ("u", "uno u otro"),
        ("e", "padres e hijos"),
        ("a", "a casa"),
        ("el", "el libro"),
        ("la", "la casa"),
        ("los", "los libros"),
        ("las", "las casas"),
        ("un", "un libro"),
        ("de", "de casa"),
        ("del", "del libro"),
        ("al", "al cine"),
        ("en", "en casa"),
        ("lo", "lo sé"),
        ("me", "me llamo"),
        ("te", "te quiero"),
        ("se", "se llama"),
    ],
};

pub const FRENCH: SpeechLanguage = SpeechLanguage {
    language_tag: course::FRENCH_LANGUAGE_TAG,
    kokoro: None,
    zonos: Some(ZonosSpeech {
        language_code: "fr_fr",
        alignment_heads_code: "fr",
        recognition_language_code: "fr",
        transcript_language: TranscriptLanguageKind::French,
        transcript_tolerance: ZONOS_TRANSCRIPT_TOLERANCE,
        voices: PersonaVoices {
            narrator: profile("fr_fr_female_1", 1.0),
            female_speakers: &[profile("fr_fr_female_1", 1.0), profile("fr_fr_female_2", 1.0), profile("fr_fr_female_3", 1.0)],
            male_speakers: &[profile("fr_fr_male_1", 1.0), profile("fr_fr_male_2", 1.0)],
            listening_pool: &[
                profile("fr_fr_female_1", 1.0),
                profile("fr_fr_male_1", 1.0),
                profile("fr_fr_female_2", 1.0),
                profile("fr_fr_male_2", 1.0),
                profile("fr_fr_female_3", 1.0),
            ],
        },
        narrator_fallbacks: &[profile("fr_fr_male_1", 1.0)],
    }),
    macos_voices: PersonaVoices {
        narrator: profile("Thomas", 1.0),
        female_speakers: &[
            profile("Flo (French (France))", 1.0),
            profile("Sandy (French (France))", 1.0),
            profile("Shelley (French (France))", 1.0),
        ],
        male_speakers: &[
            profile("Thomas", 1.0),
            profile("Jacques", 1.0),
            profile("Eddy (French (France))", 1.0),
            profile("Rocko (French (France))", 1.0),
        ],
        listening_pool: &[
            profile("Thomas", 1.0),
            profile("Flo (French (France))", 1.0),
            profile("Jacques", 1.0),
            profile("Sandy (French (France))", 1.0),
            profile("Eddy (French (France))", 1.0),
            profile("Shelley (French (France))", 1.0),
            profile("Rocko (French (France))", 1.0),
        ],
    },
    isolated_word_phrases: &[
        ("le", "le livre"),
        ("la", "la maison"),
        ("les", "les livres"),
        ("un", "un livre"),
        ("une", "une maison"),
        ("des", "des livres"),
        ("de", "de Paris"),
        ("du", "du pain"),
        ("au", "au café"),
        ("aux", "aux amis"),
        ("à", "à Paris"),
        ("y", "il y a"),
        ("ne", "ne pas"),
    ],
};

pub const GERMAN: SpeechLanguage = SpeechLanguage {
    language_tag: course::GERMAN_LANGUAGE_TAG,
    kokoro: None,
    zonos: Some(ZonosSpeech {
        language_code: "de",
        alignment_heads_code: "de",
        recognition_language_code: "de",
        transcript_language: TranscriptLanguageKind::German,
        transcript_tolerance: ZONOS_TRANSCRIPT_TOLERANCE,
        voices: PersonaVoices {
            narrator: profile("de_de_female_1", 1.0),
            female_speakers: &[profile("de_de_female_1", 1.0), profile("de_de_female_2", 1.0), profile("de_de_female_3", 1.0)],
            male_speakers: &[profile("de_de_male_1", 1.0), profile("de_de_male_2", 1.0), profile("de_de_male_3", 1.0)],
            listening_pool: &[
                profile("de_de_female_1", 1.0),
                profile("de_de_male_1", 1.0),
                profile("de_de_female_2", 1.0),
                profile("de_de_male_2", 1.0),
                profile("de_de_female_3", 1.0),
                profile("de_de_male_3", 1.0),
            ],
        },
        narrator_fallbacks: &[profile("de_de_male_2", 1.0)],
    }),
    macos_voices: PersonaVoices {
        narrator: profile("Anna", 1.0),
        female_speakers: &[
            profile("Anna", 1.0),
            profile("Flo (German (Germany))", 1.0),
            profile("Sandy (German (Germany))", 1.0),
            profile("Shelley (German (Germany))", 1.0),
        ],
        male_speakers: &[
            profile("Reed (German (Germany))", 1.0),
            profile("Eddy (German (Germany))", 1.0),
            profile("Rocko (German (Germany))", 1.0),
        ],
        listening_pool: &[
            profile("Anna", 1.0),
            profile("Flo (German (Germany))", 1.0),
            profile("Sandy (German (Germany))", 1.0),
            profile("Shelley (German (Germany))", 1.0),
            profile("Reed (German (Germany))", 1.0),
            profile("Eddy (German (Germany))", 1.0),
            profile("Rocko (German (Germany))", 1.0),
        ],
    },
    isolated_word_phrases: &[
        ("der", "der Mann"),
        ("die", "die Frau"),
        ("das", "das Kind"),
        ("den", "den Mann"),
        ("dem", "dem Mann"),
        ("des", "des Mannes"),
        ("ein", "ein Mann"),
        ("eine", "eine Frau"),
        ("einen", "einen Mann"),
        ("einem", "einem Mann"),
        ("einer", "einer Frau"),
        ("eines", "eines Mannes"),
    ],
};

pub const RUSSIAN: SpeechLanguage = SpeechLanguage {
    language_tag: course::RUSSIAN_LANGUAGE_TAG,
    kokoro: None,
    zonos: Some(ZonosSpeech {
        language_code: "ru",
        alignment_heads_code: "ru",
        recognition_language_code: "ru",
        transcript_language: TranscriptLanguageKind::Russian,
        transcript_tolerance: ZONOS_TRANSCRIPT_TOLERANCE,
        voices: PersonaVoices {
            narrator: profile("ru_ru_female_1", 1.0),
            female_speakers: &[profile("ru_ru_female_1", 1.0), profile("ru_ru_female_2", 1.0), profile("ru_ru_female_3", 1.0)],
            male_speakers: &[profile("ru_ru_male_1", 1.0), profile("ru_ru_male_2", 1.0), profile("ru_ru_male_3", 1.0)],
            listening_pool: &[
                profile("ru_ru_female_1", 1.0),
                profile("ru_ru_male_1", 1.0),
                profile("ru_ru_female_2", 1.0),
                profile("ru_ru_male_2", 1.0),
                profile("ru_ru_female_3", 1.0),
                profile("ru_ru_male_3", 1.0),
            ],
        },
        narrator_fallbacks: &[profile("ru_ru_male_2", 1.0)],
    }),
    macos_voices: PersonaVoices {
        narrator: profile("Milena (Enhanced)", 1.0),
        female_speakers: &[profile("Milena (Enhanced)", 1.0), profile("Katya (Enhanced)", 1.0)],
        male_speakers: &[profile("Yuri (Enhanced)", 1.0)],
        listening_pool: &[
            profile("Milena (Enhanced)", 1.0),
            profile("Yuri (Enhanced)", 1.0),
            profile("Katya (Enhanced)", 1.0),
        ],
    },
    isolated_word_phrases: &[
        ("в", "в доме"),
        ("к", "к другу"),
        ("с", "с другом"),
        ("у", "у меня"),
        ("о", "о нём"),
        ("и", "и я"),
        ("а", "а ты"),
    ],
};

pub const UKRAINIAN: SpeechLanguage = SpeechLanguage {
    language_tag: course::UKRAINIAN_LANGUAGE_TAG,
    kokoro: None,
    zonos: Some(ZonosSpeech {
        language_code: "uk",
        alignment_heads_code: "uk",
        recognition_language_code: "uk",
        transcript_language: TranscriptLanguageKind::Ukrainian,
        transcript_tolerance: UKRAINIAN_ZONOS_TRANSCRIPT_TOLERANCE,
        voices: PersonaVoices {
            narrator: profile("uk_ua_female_1", 1.0),
            female_speakers: &[profile("uk_ua_female_1", 1.0), profile("uk_ua_female_2", 1.0)],
            male_speakers: &[profile("uk_ua_male_1", 1.0), profile("uk_ua_male_2", 1.0)],
            listening_pool: &[
                profile("uk_ua_female_1", 1.0),
                profile("uk_ua_male_1", 1.0),
                profile("uk_ua_female_2", 1.0),
                profile("uk_ua_male_2", 1.0),
            ],
        },
        narrator_fallbacks: &[profile("uk_ua_female_2", 1.0)],
    }),
    macos_voices: PersonaVoices {
        narrator: profile("Lesya (Enhanced)", 1.0),
        female_speakers: &[profile("Lesya (Enhanced)", 1.0), profile("Lesya", 1.0)],
        male_speakers: &[profile("Lesya (Enhanced)", 1.0)],
        listening_pool: &[profile("Lesya (Enhanced)", 1.0), profile("Lesya", 1.0)],
    },
    isolated_word_phrases: &[
        ("в", "в місті"),
        ("у", "у мене"),
        ("з", "з другом"),
        ("і", "і я"),
        ("й", "вона й він"),
        ("а", "а ти"),
        ("о", "о п'ятій"),
    ],
};

pub const SPEECH_LANGUAGES: [&SpeechLanguage; 6] = [&BRAZILIAN_PORTUGUESE, &MEXICAN_SPANISH, &FRENCH, &GERMAN, &RUSSIAN, &UKRAINIAN];

/// The voices for a course's target language; an error names a language no engine is set up to speak.
pub fn speech_language(language_tag: &str) -> Result<&'static SpeechLanguage, AppError> {
    SPEECH_LANGUAGES
        .into_iter()
        .find(|language| language.language_tag == language_tag)
        .ok_or_else(|| AppError::from(format!("no speech voices are set up for the language; [language={language_tag}]")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voice_order_for_follows_the_narrator_with_its_fallbacks_and_a_speaker_with_the_rest_of_its_list() {
        let zonos: &ZonosSpeech = FRENCH.zonos.as_ref().unwrap();
        let narrator_order: Vec<VoiceProfile> = zonos.voice_order_for(PersonaKind::Narrator);
        let second_female_order: Vec<VoiceProfile> = zonos.voice_order_for(PersonaKind::FemaleSpeaker(1));

        assert_eq!(narrator_order[0], zonos.voices.narrator);
        assert_eq!(&narrator_order[1..], zonos.narrator_fallbacks);
        assert_eq!(second_female_order[0], zonos.voices.female_speakers[1]);
        assert_eq!(second_female_order.len(), zonos.voices.female_speakers.len());
        assert_eq!(second_female_order.last(), zonos.voices.female_speakers.first());
    }
}
