use icu_normalizer::{ComposingNormalizerBorrowed, DecomposingNormalizerBorrowed};

use crate::zonos::transcript_language::{LetterNameKind, TranscriptLanguageKind};
use crate::zonos::transcript_numbers::{self, NumberPartKind, NumberRun, NumberWord};

/// Characters that join the letters of one word, which a transcript may write differently or leave out.
const WORD_JOINING_CHARACTERS: [char; 4] = ['\'', '\u{2019}', '\u{02BC}', '\u{00B4}'];
const STRESS_MARK: char = shared::course::stress_mark::STRESS_MARK;
const HYPHENS: [char; 3] = ['-', '\u{2010}', '\u{2011}'];
/* Whisper writes "1.000" and "1 000" for a thousand; a separator before exactly three digits joins them. */
const DIGIT_GROUP_SEPARATORS: [char; 4] = ['.', ',', '\u{00A0}', '\u{202F}'];
const DIGIT_GROUP_LENGTH: usize = 3;
const LIGATURES: [(char, &str); 4] = [('œ', "oe"), ('Œ', "OE"), ('æ', "ae"), ('Æ', "AE")];
/* A single capital I, V or X is more often a letter or a word than a numeral. */
const ROMAN_NUMERAL_MINIMUM_LENGTH: usize = 2;
const ROMAN_NUMERAL_VALUES: [(&str, u64); 13] = [
    ("M", 1000),
    ("CM", 900),
    ("D", 500),
    ("CD", 400),
    ("C", 100),
    ("XC", 90),
    ("L", 50),
    ("XL", 40),
    ("X", 10),
    ("IX", 9),
    ("V", 5),
    ("IV", 4),
    ("I", 1),
];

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
    /// The normalized transcript is longer than the normalized spoken text, or adds a word to a short text.
    pub heard_more_than_spoken: bool,
}

/// What separates a word from the one before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum BoundaryKind {
    /// Nothing: digits followed by letters, as in "1er".
    Attached,
    Hyphen,
    Space,
    Punctuation,
}

#[derive(Debug, Clone, PartialEq)]
struct RawWord {
    text: String,
    boundary_before: BoundaryKind,
}

/// A word as the comparison sees it, with a number in digits however it is written.
#[derive(Debug, Clone, PartialEq, Eq)]
enum ComparedWord {
    Word(String),
    Number(String),
}

impl ComparedWord {
    fn compared_text(&self) -> &str {
        match self {
            ComparedWord::Word(text) | ComparedWord::Number(text) => text,
        }
    }
}

/* Numbers are compared as values and must agree exactly, because a wrong number is a single character apart in digits; a short text may not gain a word at its end, which is speech run on past the text. */
pub fn compare_transcript(spoken_text: &str, transcript: &str, language: TranscriptLanguageKind, tolerance: &TranscriptTolerance) -> TranscriptComparison {
    let expected_words: Vec<ComparedWord> = compared_words(spoken_text, language);
    let heard_words: Vec<ComparedWord> = compared_words(transcript, language);
    let expected: Vec<char> = joined_text(&expected_words).chars().collect();
    let heard: Vec<char> = joined_text(&heard_words).chars().collect();
    let character_error_proportion: f64 = edit_distance(&expected, &heard) as f64 / expected.len().max(1) as f64;
    let is_short_text: bool = spoken_text.split_whitespace().count() <= SHORT_TEXT_WORD_LIMIT;
    let numbers_agree: bool = numbers_other_than_one(&expected_words) == numbers_other_than_one(&heard_words);
    let heard_an_added_word: bool = is_short_text && adds_a_word_at_the_end(&expected_words, &heard_words);

    let maximum: f64 = if is_short_text {
        tolerance.maximum_short_text_character_error_proportion
    } else {
        tolerance.maximum_sentence_character_error_proportion
    };

    TranscriptComparison {
        character_error_proportion,
        matches: !heard.is_empty() && character_error_proportion <= maximum && numbers_agree && !heard_an_added_word,
        heard_more_than_spoken: heard.len() > expected.len() || heard_an_added_word,
    }
}

/* Recognition spells words that sound alike in either spelling ("où" and "ou", "ё" and "е"), so both sides drop the accents of Latin letters the language does not keep, and use е; numbers become digits, which Whisper writes for them, and a letter and its names one name. */
/// Lowercase words separated by single spaces, without punctuation, stress marks or the accents the language does not keep.
pub fn normalized_for_comparison(text: &str, language: TranscriptLanguageKind) -> String {
    joined_text(&compared_words(text, language))
}

fn joined_text(words: &[ComparedWord]) -> String {
    words.iter().map(ComparedWord::compared_text).collect::<Vec<&str>>().join(" ")
}

fn compared_words(text: &str, language: TranscriptLanguageKind) -> Vec<ComparedWord> {
    let text_without_symbols: String = language.currency_symbols().iter().fold(text.to_string(), |text, symbol| text.replace(symbol, " "));
    let folded_text: String = folded_letters(&text_without_symbols, language);
    let raw_words: Vec<RawWord> = split_into_words(&folded_text);
    let lowercase_words: Vec<RawWord> = raw_words.into_iter().map(|raw_word| with_roman_numeral_as_digits(raw_word, language)).map(lowercase).collect();
    let words_without_ordinal_endings: Vec<RawWord> = without_ordinal_endings(lowercase_words, language);
    let numbered_words: Vec<ComparedWord> = with_numbers_as_values(&words_without_ordinal_endings, language);
    let words_without_currency: Vec<ComparedWord> = numbered_words
        .into_iter()
        .filter(|word| !matches!(word, ComparedWord::Word(text) if language.currency_words().contains(&text.as_str())))
        .collect();
    let words_with_times: Vec<ComparedWord> = with_clock_times_in_one_order(with_hour_abbreviations_spelled_out(words_without_currency, language), language);

    with_letters_in_one_spelling(with_adjacent_numbers_joined(words_with_times), language)
}

/* A Cyrillic letter such as й or ї decomposes into a base and a mark too, so only marks on Latin letters and the combining acute stress mark go. */
fn folded_letters(text: &str, language: TranscriptLanguageKind) -> String {
    let decomposed_text: String = DecomposingNormalizerBorrowed::new_nfd().normalize(text).into_owned();
    let mut kept_text: String = String::with_capacity(decomposed_text.len());
    let mut base: char = ' ';

    for character in decomposed_text.chars() {
        let is_combining_mark: bool = ('\u{0300}'..='\u{036F}').contains(&character);

        if !is_combining_mark {
            base = character;
            kept_text.push(character);
            continue;
        }

        let is_dropped_mark: bool = character == STRESS_MARK || (base.is_ascii_alphabetic() && !language.keeps_mark(base, character));

        if !is_dropped_mark {
            kept_text.push(character);
        }
    }

    let composed_text: String = ComposingNormalizerBorrowed::new_nfc().normalize(&kept_text).into_owned();
    let without_ligatures: String = LIGATURES.iter().fold(composed_text, |text, (ligature, letters)| text.replace(*ligature, letters));

    without_ligatures.replace('ё', "е").replace('Ё', "Е")
}

fn split_into_words(text: &str) -> Vec<RawWord> {
    let characters: Vec<char> = text.chars().collect();
    let mut words: Vec<RawWord> = Vec::new();
    let mut current_word: String = String::new();
    let mut current_boundary: BoundaryKind = BoundaryKind::Punctuation;
    let mut pending_boundary: BoundaryKind = BoundaryKind::Punctuation;

    for (index, character) in characters.iter().enumerate() {
        if WORD_JOINING_CHARACTERS.contains(character) || separates_digit_groups(&characters, index, &current_word) {
            continue;
        }

        if !character.is_alphanumeric() {
            push_word(&mut words, &mut current_word, current_boundary);
            pending_boundary = pending_boundary.max(boundary_kind_of(*character));
            continue;
        }

        let changes_between_digits_and_letters: bool = current_word.chars().last().is_some_and(|last| last.is_ascii_digit() != character.is_ascii_digit());

        if changes_between_digits_and_letters {
            push_word(&mut words, &mut current_word, current_boundary);
            pending_boundary = BoundaryKind::Attached;
        }

        if current_word.is_empty() {
            current_boundary = pending_boundary;
            pending_boundary = BoundaryKind::Attached;
        }

        current_word.push(*character);
    }

    push_word(&mut words, &mut current_word, current_boundary);

    words
}

fn push_word(words: &mut Vec<RawWord>, current_word: &mut String, boundary_before: BoundaryKind) {
    if current_word.is_empty() {
        return;
    }

    words.push(RawWord {
        text: std::mem::take(current_word),
        boundary_before,
    });
}

fn boundary_kind_of(separator: char) -> BoundaryKind {
    if HYPHENS.contains(&separator) {
        BoundaryKind::Hyphen
    } else if separator.is_whitespace() {
        BoundaryKind::Space
    } else {
        BoundaryKind::Punctuation
    }
}

fn separates_digit_groups(characters: &[char], index: usize, current_word: &str) -> bool {
    let follows_digits: bool = is_digits(current_word);
    let group_end: usize = index + 1 + DIGIT_GROUP_LENGTH;
    let is_followed_by_a_group: bool = group_end <= characters.len()
        && characters[index + 1..group_end].iter().all(char::is_ascii_digit)
        && characters.get(group_end).is_none_or(|next| !next.is_ascii_digit());

    follows_digits && DIGIT_GROUP_SEPARATORS.contains(&characters[index]) && is_followed_by_a_group
}

fn lowercase(raw_word: RawWord) -> RawWord {
    RawWord {
        text: raw_word.text.to_lowercase(),
        boundary_before: raw_word.boundary_before,
    }
}

/* Whisper writes a century as a Roman numeral ("siglo XIX", "XIXe siècle"), the course text in words. */
fn with_roman_numeral_as_digits(raw_word: RawWord, language: TranscriptLanguageKind) -> RawWord {
    let numeral_length: usize = raw_word.text.find(|character: char| !"IVXLCDM".contains(character)).unwrap_or(raw_word.text.len());
    let (numeral, ending): (&str, &str) = raw_word.text.split_at(numeral_length);
    let has_no_ending_or_an_ordinal_ending: bool = ending.is_empty() || language.ordinal_endings().contains(&ending);
    let value: Option<u64> = if numeral.len() >= ROMAN_NUMERAL_MINIMUM_LENGTH && has_no_ending_or_an_ordinal_ending {
        roman_numeral_value(numeral)
    } else {
        None
    };

    match value {
        Some(value) => RawWord {
            text: value.to_string(),
            boundary_before: raw_word.boundary_before,
        },
        None => raw_word,
    }
}

/// The value of a Roman numeral written in its standard form, or `None` for any other letters.
fn roman_numeral_value(numeral: &str) -> Option<u64> {
    let mut value: u64 = 0;
    let mut remaining: &str = numeral;

    for (symbol, symbol_value) in ROMAN_NUMERAL_VALUES {
        while let Some(rest) = remaining.strip_prefix(symbol) {
            value += symbol_value;
            remaining = rest;
        }
    }

    let is_standard_form: bool = remaining.is_empty() && roman_numeral(value) == numeral;

    is_standard_form.then_some(value)
}

fn roman_numeral(mut value: u64) -> String {
    let mut numeral: String = String::new();

    for (symbol, symbol_value) in ROMAN_NUMERAL_VALUES {
        while value >= symbol_value {
            numeral.push_str(symbol);
            value -= symbol_value;
        }
    }

    numeral
}

fn is_digits(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|character| character.is_ascii_digit())
}

fn without_ordinal_endings(raw_words: Vec<RawWord>, language: TranscriptLanguageKind) -> Vec<RawWord> {
    let mut kept_words: Vec<RawWord> = Vec::with_capacity(raw_words.len());

    for raw_word in raw_words {
        let follows_digits: bool = kept_words.last().is_some_and(|previous: &RawWord| is_digits(&previous.text));
        let is_ordinal_ending: bool = follows_digits
            && matches!(raw_word.boundary_before, BoundaryKind::Attached | BoundaryKind::Hyphen)
            && language.ordinal_endings().contains(&raw_word.text.as_str());

        if !is_ordinal_ending {
            kept_words.push(raw_word);
        }
    }

    kept_words
}

fn number_word_of(text: &str, language: TranscriptLanguageKind) -> Option<NumberWord> {
    if is_digits(text) {
        return transcript_numbers::digits_number_word(text);
    }

    transcript_numbers::number_word(language, text)
}

/* Consecutive number words that make one number become its value; a comma or other punctuation ends a number, so a list of numbers stays a list. */
fn with_numbers_as_values(raw_words: &[RawWord], language: TranscriptLanguageKind) -> Vec<ComparedWord> {
    let number_words: Vec<Option<NumberWord>> = raw_words.iter().map(|raw_word| number_word_of(&raw_word.text, language)).collect();
    let mut compared: Vec<ComparedWord> = Vec::with_capacity(raw_words.len());
    let mut index: usize = 0;

    while index < raw_words.len() {
        let started_run: Option<NumberRun> =
            number_words[index].as_ref().and_then(|number_word| NumberRun::empty().with_parts(&number_word.parts, language));
        let Some(mut run) = started_run
        else {
            compared.push(ComparedWord::Word(raw_words[index].text.clone()));
            index += 1;
            continue;
        };

        let run_start: usize = index;

        index += 1;

        while let Some((continued_run, consumed_word_count)) = continued_number_run(run, raw_words, &number_words, index, language) {
            run = continued_run;
            index += consumed_word_count;
        }

        compared.extend(finished_number_run(run, &raw_words[run_start..index], &number_words[run_start]));
    }

    compared
}

/// The run continued by the number word at `index`, or by a connector and the number word after it, with the count of words used.
fn continued_number_run(
    run: NumberRun,
    raw_words: &[RawWord],
    number_words: &[Option<NumberWord>],
    index: usize,
    language: TranscriptLanguageKind,
) -> Option<(NumberRun, usize)> {
    let continues_without_punctuation =
        |word_index: usize| raw_words.get(word_index).is_some_and(|raw_word| raw_word.boundary_before != BoundaryKind::Punctuation);

    if !continues_without_punctuation(index) {
        return None;
    }

    if let Some(number_word) = &number_words[index] {
        return run.with_parts(&number_word.parts, language).map(|continued_run| (continued_run, 1));
    }

    let is_connector: bool = language.number_connectors().contains(&raw_words[index].text.as_str());
    let next_number_word: &NumberWord = number_words.get(index + 1)?.as_ref()?;

    if !is_connector || !continues_without_punctuation(index + 1) {
        return None;
    }

    let connector_parts: &[NumberPartKind] = if language == TranscriptLanguageKind::German { &[NumberPartKind::Joining] } else { &[] };
    let connected_run: NumberRun = run.with_parts(connector_parts, language)?.with_parts(&next_number_word.parts, language)?;

    Some((connected_run, 2))
}

/* A lone "un", "uma" or "один" is usually the article, and stays a word; lone digits keep a leading zero ("017"). */
fn finished_number_run(run: NumberRun, run_words: &[RawWord], first_number_word: &Option<NumberWord>) -> Vec<ComparedWord> {
    let is_lone_cardinal_one: bool = run_words.len() == 1 && first_number_word.as_ref().is_some_and(|number_word| number_word.is_cardinal_one);
    let lone_digits: Option<&str> = match run_words {
        [only_word] if is_digits(&only_word.text) => Some(&only_word.text),
        _ => None,
    };

    match (run.value(), lone_digits) {
        (Some(_), Some(digits)) => vec![ComparedWord::Number(digits.to_string())],
        (Some(value), None) if !is_lone_cardinal_one => vec![ComparedWord::Number(value.to_string())],
        _ => run_words.iter().map(|raw_word| ComparedWord::Word(raw_word.text.clone())).collect(),
    }
}

fn with_hour_abbreviations_spelled_out(words: Vec<ComparedWord>, language: TranscriptLanguageKind) -> Vec<ComparedWord> {
    let Some((abbreviation, spelled_out)) = language.hour_abbreviation()
    else {
        return words;
    };

    let mut spelled_words: Vec<ComparedWord> = Vec::with_capacity(words.len());

    for word in words {
        let follows_a_number: bool = matches!(spelled_words.last(), Some(ComparedWord::Number(_)));
        let is_abbreviation: bool = matches!(&word, ComparedWord::Word(text) if text == abbreviation);

        if follows_a_number && is_abbreviation {
            spelled_words.push(ComparedWord::Word(spelled_out.to_string()));
        } else {
            spelled_words.push(word);
        }
    }

    spelled_words
}

/// Hours, clock word, minutes in the order hours, minutes, clock word.
fn with_clock_times_in_one_order(mut words: Vec<ComparedWord>, language: TranscriptLanguageKind) -> Vec<ComparedWord> {
    let Some(clock_word) = language.clock_word_between_hours_and_minutes()
    else {
        return words;
    };

    for index in 1..words.len().saturating_sub(1) {
        let is_clock_time: bool = matches!(&words[index - 1], ComparedWord::Number(_))
            && matches!(&words[index], ComparedWord::Word(text) if text == clock_word)
            && matches!(&words[index + 1], ComparedWord::Number(_));

        if is_clock_time {
            words.swap(index, index + 1);
        }
    }

    words
}

/* Whisper writes a telephone number or a price as one group of digits ("4817" for "cuarenta y ocho, diecisiete", "12,90"), so numbers next to each other are compared as one. */
fn with_adjacent_numbers_joined(words: Vec<ComparedWord>) -> Vec<ComparedWord> {
    let mut joined_words: Vec<ComparedWord> = Vec::with_capacity(words.len());

    for word in words {
        match (joined_words.last_mut(), word) {
            (Some(ComparedWord::Number(digits)), ComparedWord::Number(next_digits)) => digits.push_str(&next_digits),
            (_, word) => joined_words.push(word),
        }
    }

    joined_words
}

/* A spelled letter is compared by one name of it, which keeps the length of the spelled text the tolerance applies to. */
fn with_letters_in_one_spelling(words: Vec<ComparedWord>, language: TranscriptLanguageKind) -> Vec<ComparedWord> {
    let letter_names: &[LetterNameKind] = language.letter_names();
    let lettered_words: Vec<ComparedWord> = words.into_iter().map(|word| with_letter_name_as_letter(word, letter_names)).collect();
    let letters: Vec<ComparedWord> = with_letter_name_phrases_as_letters(lettered_words, letter_names);

    letters.into_iter().map(|word| with_letter_as_its_first_name(word, language)).collect()
}

fn with_letter_as_its_first_name(word: ComparedWord, language: TranscriptLanguageKind) -> ComparedWord {
    let ComparedWord::Word(text) = &word
    else {
        return word;
    };

    if language.one_letter_words().contains(&text.as_str()) {
        return word;
    }

    let first_name: Option<&str> = language.letter_names().iter().find_map(|letter_name| match letter_name {
        LetterNameKind::Word(name, letter) if letter == text => Some(*name),
        _ => None,
    });

    first_name.map_or(word, |name| ComparedWord::Word(name.to_string()))
}

fn with_letter_name_as_letter(word: ComparedWord, letter_names: &[LetterNameKind]) -> ComparedWord {
    let ComparedWord::Word(text) = &word
    else {
        return word;
    };

    let letter: Option<&str> = letter_names.iter().find_map(|letter_name| match letter_name {
        LetterNameKind::Word(name, letter) if name == text => Some(*letter),
        _ => None,
    });

    letter.map_or(word, |letter| ComparedWord::Word(letter.to_string()))
}

fn with_letter_name_phrases_as_letters(words: Vec<ComparedWord>, letter_names: &[LetterNameKind]) -> Vec<ComparedWord> {
    let mut joined_words: Vec<ComparedWord> = Vec::with_capacity(words.len());

    for word in words {
        let phrase_letter: Option<&str> = match (joined_words.last(), &word) {
            (Some(ComparedWord::Word(first)), ComparedWord::Word(second)) => letter_names.iter().find_map(|letter_name| match letter_name {
                LetterNameKind::Phrase(first_word, second_word, letter) if first_word == first && second_word == second => Some(*letter),
                _ => None,
            }),
            _ => None,
        };

        match phrase_letter {
            Some(letter) => {
                joined_words.pop();
                joined_words.push(ComparedWord::Word(letter.to_string()));
            },
            None => joined_words.push(word),
        }
    }

    joined_words
}

/* Whisper writes "1" or the article for one ("uma caixeira" for "macaxeira") interchangeably, so one is left to the character comparison. */
fn numbers_other_than_one(words: &[ComparedWord]) -> Vec<&str> {
    words
        .iter()
        .filter_map(|word| match word {
            ComparedWord::Number(digits) if digits != "1" => Some(digits.as_str()),
            _ => None,
        })
        .collect()
}

/// Whether `heard` has more words than `expected`, which its first words match better than its last, other than by
/// splitting one of its words in two.
fn adds_a_word_at_the_end(expected: &[ComparedWord], heard: &[ComparedWord]) -> bool {
    let unspaced = |words: &[ComparedWord]| words.iter().map(ComparedWord::compared_text).collect::<String>();

    if heard.len() <= expected.len() || unspaced(heard) == unspaced(expected) {
        return false;
    }

    let expected_characters: Vec<char> = joined_text(expected).chars().collect();
    let distance_to = |words: &[ComparedWord]| edit_distance(&expected_characters, &joined_text(words).chars().collect::<Vec<char>>());

    distance_to(&heard[..expected.len()]) < distance_to(&heard[heard.len() - expected.len()..])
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

    fn matches(language: TranscriptLanguageKind, spoken_text: &str, transcript: &str) -> bool {
        compare_transcript(spoken_text, transcript, language, &TOLERANCE).matches
    }

    #[test]
    fn normalized_for_comparison_drops_punctuation_case_stress_and_apostrophes() {
        assert_eq!(normalized_for_comparison("Бі\u{0301}ля м’я\u{0301}са, Ёлка!", TranscriptLanguageKind::Ukrainian), "біля мяса елка");
        assert_eq!(normalized_for_comparison("Bien sûr ! À l’église.", TranscriptLanguageKind::French), "bien sur a leglise");
    }

    #[test]
    fn normalized_for_comparison_keeps_cyrillic_letters_that_decompose() {
        assert_eq!(normalized_for_comparison("Його́ ї́жа", TranscriptLanguageKind::Ukrainian), "його їжа");
    }

    #[test]
    fn normalized_for_comparison_keeps_the_marks_a_language_distinguishes_words_by() {
        assert_ne!(normalized_for_comparison("schön", TranscriptLanguageKind::German), normalized_for_comparison("schon", TranscriptLanguageKind::German));
        assert_ne!(normalized_for_comparison("año", TranscriptLanguageKind::Spanish), normalized_for_comparison("ano", TranscriptLanguageKind::Spanish));
        assert_eq!(normalized_for_comparison("l’œil", TranscriptLanguageKind::French), normalized_for_comparison("l'oeil", TranscriptLanguageKind::French));
    }

    #[test]
    fn compare_transcript_accepts_a_transcript_with_other_punctuation() {
        let comparison: TranscriptComparison = compare_transcript("Oi, tudo bem?", " Oi! Tudo bem.", TranscriptLanguageKind::Portuguese, &TOLERANCE);

        assert!(comparison.matches);
        assert_eq!(comparison.character_error_proportion, 0.0);
    }

    #[test]
    fn compare_transcript_rejects_a_sentence_with_a_skipped_word() {
        assert!(!matches(TranscriptLanguageKind::Portuguese, "Eu moro em São Paulo há três anos.", "Eu moro em São Paulo anos."));
    }

    #[test]
    fn compare_transcript_rejects_a_short_text_that_ran_on_into_another_word() {
        let comparison: TranscriptComparison = compare_transcript("das Frühstück", "Das Frühstück an.", TranscriptLanguageKind::German, &TOLERANCE);

        assert!(!comparison.matches);
        assert!(comparison.heard_more_than_spoken);
    }

    #[test]
    fn compare_transcript_accepts_a_short_text_heard_with_one_word_split_in_two() {
        assert!(matches(TranscriptLanguageKind::Portuguese, "o guarda-chuva", "O guarda chuva."));
    }

    #[test]
    fn compare_transcript_rejects_an_empty_transcript() {
        assert!(!matches(TranscriptLanguageKind::Portuguese, "Oi", ""));
    }

    #[test]
    fn compare_transcript_accepts_numbers_in_words_heard_as_digits_or_roman_numerals() {
        assert!(matches(
            TranscriptLanguageKind::Russian,
            "Дом, построенный в девятнадцатом ве\u{0301}ке, теперь считается памятником архитектуры.",
            "Дом, построенный в XIX веке, теперь считается памятником архитектуры.",
        ));
        assert!(matches(
            TranscriptLanguageKind::German,
            "Am neunten November neunzehnhundertneunundachtzig wurde die Mauer geöffnet.",
            "Am 9. November 1989 wurde die Mauer geöffnet.",
        ));
        assert!(matches(TranscriptLanguageKind::German, "Das macht zwölf Euro neunzig.", "Das macht 12,90 €."));
        assert!(matches(TranscriptLanguageKind::French, "Quatre-vingt-dix euros. Vous payez par carte ?", "90 euros. Vous payez par carte ?"));
        assert!(matches(TranscriptLanguageKind::French, "Au dix-neuvième siècle.", "Au XIXe siècle."));
        assert!(matches(TranscriptLanguageKind::Spanish, "Llegó a finales del siglo diecinueve.", "Llegó a finales del siglo XIX."));
    }

    #[test]
    fn compare_transcript_rejects_a_number_heard_as_another_number() {
        assert!(!matches(
            TranscriptLanguageKind::German,
            "Am neunten November neunzehnhundertneunundachtzig wurde die Mauer geöffnet.",
            "Am neunten November neunzehnneunundachtzig wurde die Mauer geöffnet.",
        ));
    }

    #[test]
    fn compare_transcript_accepts_numbers_in_a_row_heard_as_one_group_of_digits() {
        assert!(matches(TranscriptLanguageKind::Spanish, "¿Mande? ¿Cuarenta y ocho, diecisiete?", "Mande, 4817."));
        assert!(matches(TranscriptLanguageKind::Ukrainian, "Нуль сімнадцять, вісімдесят чотири, п’ятдесят два. Так?", "017-84-52, так?"));
        assert!(matches(TranscriptLanguageKind::Portuguese, "O número é oito, sete, seis, cinco.", "O número é 8, 7, 6, 5."));
    }

    #[test]
    fn compare_transcript_leaves_a_heard_article_for_one_to_the_character_comparison() {
        assert!(matches(
            TranscriptLanguageKind::Portuguese,
            "No mercado, pediu macaxeira e a atendente olhou para ela sem entender.",
            "No mercado, pediu uma caixeira e a atendente olhou para ela sem entender.",
        ));
    }

    #[test]
    fn compare_transcript_accepts_a_short_text_heard_with_a_word_before_it() {
        assert!(matches(TranscriptLanguageKind::Portuguese, "o açúcar", "E o açúcar."));
    }

    #[test]
    fn compare_transcript_accepts_letter_names_heard_as_letters() {
        assert!(matches(TranscriptLanguageKind::Spanish, "Con ve chica. Ve chica, a, ele, e, erre, i, a.", "Con V chica. V chica, A, L, E, R, I, A."));
        assert!(matches(TranscriptLanguageKind::Spanish, "i griega", "Y."));
        assert!(matches(TranscriptLanguageKind::Ukrainian, "Ес, і, ем, апостроф, я.", "С, І, М, Апостроф, Я."));
    }
}
