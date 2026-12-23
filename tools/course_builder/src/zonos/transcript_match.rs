use icu_normalizer::{ComposingNormalizerBorrowed, DecomposingNormalizerBorrowed};

/// Characters that join the letters of one word, which a transcript may write differently or leave out.
const WORD_JOINING_CHARACTERS: [char; 4] = ['\'', '\u{2019}', '\u{02BC}', '\u{00B4}'];
const STRESS_MARK: char = shared::course::stress_mark::STRESS_MARK;

/// How far a recognition transcript of a clip may differ from the text it should speak.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TranscriptTolerance {
    /// Of the normalized characters of the spoken text, for a text of more than `SHORT_TEXT_WORD_LIMIT` words.
    pub maximum_sentence_character_error_proportion: f64,
    /// Of the normalized characters of the spoken text, for a shorter text, which recognition hears with less context.
    pub maximum_short_text_character_error_proportion: f64,
}

/// The most words of a text that `zonos3-server` speaks before a filler sentence and cuts out of it.
pub const SHORT_TEXT_WORD_LIMIT: usize = 2;

#[derive(Debug, Clone, PartialEq)]
pub struct TranscriptComparison {
    pub character_error_proportion: f64,
    pub matches: bool,
    /// The normalized transcript has more characters than the normalized spoken text.
    pub heard_more_than_spoken: bool,
}

pub fn compare_transcript(spoken_text: &str, transcript: &str, tolerance: &TranscriptTolerance) -> TranscriptComparison {
    let expected: Vec<char> = normalized_for_comparison(spoken_text).chars().collect();
    let heard: Vec<char> = normalized_for_comparison(transcript).chars().collect();
    let character_error_proportion: f64 = edit_distance(&expected, &heard) as f64 / expected.len().max(1) as f64;
    let word_count: usize = spoken_text.split_whitespace().count();

    let maximum: f64 = if word_count <= SHORT_TEXT_WORD_LIMIT {
        tolerance.maximum_short_text_character_error_proportion
    } else {
        tolerance.maximum_sentence_character_error_proportion
    };

    TranscriptComparison {
        character_error_proportion,
        matches: !heard.is_empty() && character_error_proportion <= maximum,
        heard_more_than_spoken: heard.len() > expected.len(),
    }
}

/* Recognition spells words that sound alike in either spelling ("où" and "ou", "ё" and "е"), so both sides drop the accents of Latin letters and use е. */
/// Lowercase words separated by single spaces, without punctuation, stress marks or the accents of Latin letters.
pub fn normalized_for_comparison(text: &str) -> String {
    let unaccented_text: String = without_marks_on_latin_letters_and_stress_marks(text);
    let mut spaced_text: String = String::with_capacity(unaccented_text.len());

    for character in unaccented_text.chars().flat_map(char::to_lowercase) {
        if WORD_JOINING_CHARACTERS.contains(&character) {
            continue;
        }

        if character.is_alphanumeric() {
            spaced_text.push(if character == 'ё' { 'е' } else { character });
        } else {
            spaced_text.push(' ');
        }
    }

    spaced_text.split_whitespace().collect::<Vec<&str>>().join(" ")
}

/* A Cyrillic letter such as й or ї decomposes into a base and a mark too, so only marks on Latin letters and the combining acute stress mark go. */
fn without_marks_on_latin_letters_and_stress_marks(text: &str) -> String {
    let decomposed_text: String = DecomposingNormalizerBorrowed::new_nfd().normalize(text).into_owned();
    let mut kept_text: String = String::with_capacity(decomposed_text.len());
    let mut base_is_latin_letter: bool = false;

    for character in decomposed_text.chars() {
        let is_combining_mark: bool = ('\u{0300}'..='\u{036F}').contains(&character);

        if !is_combining_mark {
            base_is_latin_letter = character.is_ascii_alphabetic();
            kept_text.push(character);
            continue;
        }

        if base_is_latin_letter || character == STRESS_MARK {
            continue;
        }

        kept_text.push(character);
    }

    ComposingNormalizerBorrowed::new_nfc().normalize(&kept_text).into_owned()
}

fn edit_distance(expected: &[char], heard: &[char]) -> usize {
    let mut previous_row: Vec<usize> = (0..=heard.len()).collect();

    for (expected_index, expected_character) in expected.iter().enumerate() {
        let mut current_row: Vec<usize> = Vec::with_capacity(heard.len() + 1);

        current_row.push(expected_index + 1);

        for (heard_index, heard_character) in heard.iter().enumerate() {
            let substitution_cost: usize = usize::from(expected_character != heard_character);
            let cost: usize = (previous_row[heard_index + 1] + 1)
                .min(current_row[heard_index] + 1)
                .min(previous_row[heard_index] + substitution_cost);

            current_row.push(cost);
        }

        previous_row = current_row;
    }

    previous_row[heard.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOLERANCE: TranscriptTolerance = TranscriptTolerance {
        maximum_sentence_character_error_proportion: 0.1,
        maximum_short_text_character_error_proportion: 0.3,
    };

    #[test]
    fn normalized_for_comparison_drops_punctuation_case_stress_and_apostrophes() {
        assert_eq!(normalized_for_comparison("Бі\u{0301}ля п’яти\u{0301}, Ёлка!"), "біля пяти елка");
        assert_eq!(normalized_for_comparison("Bien sûr ! Vingt-deux heures, à l’église."), "bien sur vingt deux heures a leglise");
    }

    #[test]
    fn normalized_for_comparison_keeps_cyrillic_letters_that_decompose() {
        assert_eq!(normalized_for_comparison("Його́ ї́жа"), "його їжа");
    }

    #[test]
    fn compare_transcript_accepts_a_transcript_with_other_punctuation() {
        let comparison: TranscriptComparison = compare_transcript("Oi, tudo bem?", " Oi! Tudo bem.", &TOLERANCE);

        assert!(comparison.matches);
        assert_eq!(comparison.character_error_proportion, 0.0);
    }

    #[test]
    fn compare_transcript_rejects_a_sentence_with_a_skipped_word() {
        let comparison: TranscriptComparison = compare_transcript("Eu moro em São Paulo há três anos.", "Eu moro em São Paulo anos.", &TOLERANCE);

        assert!(!comparison.matches);
    }

    #[test]
    fn compare_transcript_rejects_a_short_text_that_ran_on_into_other_words() {
        let comparison: TranscriptComparison = compare_transcript("verde", "Ver de vários pontos.", &TOLERANCE);

        assert!(!comparison.matches);
    }

    #[test]
    fn compare_transcript_rejects_an_empty_transcript() {
        assert!(!compare_transcript("Oi", "", &TOLERANCE).matches);
    }
}
