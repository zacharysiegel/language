/// The language of a recognition transcript, which decides how numbers, letter names and accents are compared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TranscriptLanguageKind {
    Portuguese,
    Spanish,
    French,
    German,
    Russian,
    Ukrainian,
}

/// A letter's name in the language, or a name of several words whose first word is already a letter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LetterNameKind {
    Word(&'static str, &'static str),
    Phrase(&'static str, &'static str, &'static str),
}

const COMBINING_DIAERESIS: char = '\u{0308}';
const COMBINING_TILDE: char = '\u{0303}';

/* Whisper writes a letter spelled aloud as the letter, and the course text writes its name; both sides turn the name into the letter. */
const PORTUGUESE_LETTER_NAMES: &[LetterNameKind] = &[
    LetterNameKind::Word("be", "b"),
    LetterNameKind::Word("ce", "c"),
    LetterNameKind::Word("de", "d"),
    LetterNameKind::Word("efe", "f"),
    LetterNameKind::Word("ge", "g"),
    LetterNameKind::Word("aga", "h"),
    LetterNameKind::Word("jota", "j"),
    LetterNameKind::Word("ca", "k"),
    LetterNameKind::Word("ele", "l"),
    LetterNameKind::Word("eme", "m"),
    LetterNameKind::Word("ene", "n"),
    LetterNameKind::Word("pe", "p"),
    LetterNameKind::Word("que", "q"),
    LetterNameKind::Word("erre", "r"),
    LetterNameKind::Word("esse", "s"),
    LetterNameKind::Word("te", "t"),
    LetterNameKind::Word("ve", "v"),
    LetterNameKind::Word("dablio", "w"),
    LetterNameKind::Word("xis", "x"),
    LetterNameKind::Word("ipsilon", "y"),
    LetterNameKind::Word("ze", "z"),
];

const SPANISH_LETTER_NAMES: &[LetterNameKind] = &[
    LetterNameKind::Word("be", "b"),
    LetterNameKind::Word("ce", "c"),
    LetterNameKind::Word("de", "d"),
    LetterNameKind::Word("efe", "f"),
    LetterNameKind::Word("ge", "g"),
    LetterNameKind::Word("hache", "h"),
    LetterNameKind::Word("jota", "j"),
    LetterNameKind::Word("ka", "k"),
    LetterNameKind::Word("ele", "l"),
    LetterNameKind::Word("eme", "m"),
    LetterNameKind::Word("ene", "n"),
    LetterNameKind::Word("eñe", "ñ"),
    LetterNameKind::Word("pe", "p"),
    LetterNameKind::Word("cu", "q"),
    LetterNameKind::Word("erre", "r"),
    LetterNameKind::Word("ere", "r"),
    LetterNameKind::Word("ese", "s"),
    LetterNameKind::Word("te", "t"),
    LetterNameKind::Word("uve", "v"),
    LetterNameKind::Word("ve", "v"),
    LetterNameKind::Word("equis", "x"),
    LetterNameKind::Word("ye", "y"),
    LetterNameKind::Word("zeta", "z"),
    LetterNameKind::Phrase("v", "chica", "v"),
    LetterNameKind::Phrase("v", "corta", "v"),
    LetterNameKind::Phrase("b", "grande", "b"),
    LetterNameKind::Phrase("b", "larga", "b"),
    LetterNameKind::Phrase("doble", "u", "w"),
    LetterNameKind::Phrase("doble", "v", "w"),
    LetterNameKind::Phrase("v", "doble", "w"),
    LetterNameKind::Phrase("i", "griega", "y"),
    LetterNameKind::Phrase("y", "griega", "y"),
    LetterNameKind::Phrase("i", "latina", "i"),
    LetterNameKind::Phrase("doble", "r", "rr"),
];

const FRENCH_LETTER_NAMES: &[LetterNameKind] = &[
    LetterNameKind::Word("be", "b"),
    LetterNameKind::Word("ce", "c"),
    LetterNameKind::Word("de", "d"),
    LetterNameKind::Word("effe", "f"),
    LetterNameKind::Word("ge", "g"),
    LetterNameKind::Word("ache", "h"),
    LetterNameKind::Word("ji", "j"),
    LetterNameKind::Word("ka", "k"),
    LetterNameKind::Word("elle", "l"),
    LetterNameKind::Word("emme", "m"),
    LetterNameKind::Word("enne", "n"),
    LetterNameKind::Word("pe", "p"),
    LetterNameKind::Word("ku", "q"),
    LetterNameKind::Word("erre", "r"),
    LetterNameKind::Word("esse", "s"),
    LetterNameKind::Word("te", "t"),
    LetterNameKind::Word("ve", "v"),
    LetterNameKind::Word("ixe", "x"),
    LetterNameKind::Word("zede", "z"),
    LetterNameKind::Phrase("double", "v", "w"),
    LetterNameKind::Phrase("i", "grec", "y"),
];

const GERMAN_LETTER_NAMES: &[LetterNameKind] = &[
    LetterNameKind::Word("be", "b"),
    LetterNameKind::Word("ce", "c"),
    LetterNameKind::Word("de", "d"),
    LetterNameKind::Word("ef", "f"),
    LetterNameKind::Word("ge", "g"),
    LetterNameKind::Word("ha", "h"),
    LetterNameKind::Word("jot", "j"),
    LetterNameKind::Word("ka", "k"),
    LetterNameKind::Word("el", "l"),
    LetterNameKind::Word("em", "m"),
    LetterNameKind::Word("en", "n"),
    LetterNameKind::Word("pe", "p"),
    LetterNameKind::Word("ku", "q"),
    LetterNameKind::Word("er", "r"),
    LetterNameKind::Word("es", "s"),
    LetterNameKind::Word("te", "t"),
    LetterNameKind::Word("vau", "v"),
    LetterNameKind::Word("we", "w"),
    LetterNameKind::Word("ix", "x"),
    LetterNameKind::Word("ypsilon", "y"),
    LetterNameKind::Word("zett", "z"),
];

const RUSSIAN_LETTER_NAMES: &[LetterNameKind] = &[
    LetterNameKind::Word("бэ", "б"),
    LetterNameKind::Word("вэ", "в"),
    LetterNameKind::Word("гэ", "г"),
    LetterNameKind::Word("дэ", "д"),
    LetterNameKind::Word("жэ", "ж"),
    LetterNameKind::Word("зэ", "з"),
    LetterNameKind::Word("ка", "к"),
    LetterNameKind::Word("эль", "л"),
    LetterNameKind::Word("эл", "л"),
    LetterNameKind::Word("эм", "м"),
    LetterNameKind::Word("эн", "н"),
    LetterNameKind::Word("пэ", "п"),
    LetterNameKind::Word("эр", "р"),
    LetterNameKind::Word("эс", "с"),
    LetterNameKind::Word("тэ", "т"),
    LetterNameKind::Word("эф", "ф"),
    LetterNameKind::Word("ха", "х"),
    LetterNameKind::Word("цэ", "ц"),
    LetterNameKind::Word("че", "ч"),
    LetterNameKind::Word("ша", "ш"),
    LetterNameKind::Word("ща", "щ"),
    LetterNameKind::Phrase("и", "краткое", "й"),
    LetterNameKind::Phrase("твердый", "знак", "ъ"),
    LetterNameKind::Phrase("мягкий", "знак", "ь"),
];

/* The apostrophe of м’який is dropped before names are looked up. */
const UKRAINIAN_LETTER_NAMES: &[LetterNameKind] = &[
    LetterNameKind::Word("бе", "б"),
    LetterNameKind::Word("ве", "в"),
    LetterNameKind::Word("ге", "г"),
    LetterNameKind::Word("ґе", "ґ"),
    LetterNameKind::Word("де", "д"),
    LetterNameKind::Word("же", "ж"),
    LetterNameKind::Word("зе", "з"),
    LetterNameKind::Word("йот", "й"),
    LetterNameKind::Word("ка", "к"),
    LetterNameKind::Word("ел", "л"),
    LetterNameKind::Word("ем", "м"),
    LetterNameKind::Word("ен", "н"),
    LetterNameKind::Word("пе", "п"),
    LetterNameKind::Word("ер", "р"),
    LetterNameKind::Word("ес", "с"),
    LetterNameKind::Word("те", "т"),
    LetterNameKind::Word("еф", "ф"),
    LetterNameKind::Word("ха", "х"),
    LetterNameKind::Word("це", "ц"),
    LetterNameKind::Word("че", "ч"),
    LetterNameKind::Word("ша", "ш"),
    LetterNameKind::Word("ща", "щ"),
    LetterNameKind::Phrase("мякий", "знак", "ь"),
];

/* A letter that is also a word ("в", "y") is compared as the letter, so the word is not lengthened to the letter's name. */
const PORTUGUESE_ONE_LETTER_WORDS: &[&str] = &["a", "e", "o"];
const SPANISH_ONE_LETTER_WORDS: &[&str] = &["y", "a", "e", "o", "u"];
const FRENCH_ONE_LETTER_WORDS: &[&str] = &["a", "y"];
const RUSSIAN_ONE_LETTER_WORDS: &[&str] = &["в", "к", "с", "у", "о", "и", "а", "я"];
const UKRAINIAN_ONE_LETTER_WORDS: &[&str] = &["в", "й", "з", "у", "і", "а", "о", "я"];

/* Whisper writes an ordinal number as digits and an ending ("1er", "19-м"), the course text as a word. */
const PORTUGUESE_ORDINAL_ENDINGS: &[&str] = &["o", "a", "os", "as", "º", "ª"];
const SPANISH_ORDINAL_ENDINGS: &[&str] = &["o", "a", "er", "os", "as", "º", "ª"];
const FRENCH_ORDINAL_ENDINGS: &[&str] = &["er", "re", "ere", "e", "es", "eme", "emes", "nd", "nde"];
const RUSSIAN_ORDINAL_ENDINGS: &[&str] = &["й", "я", "е", "го", "му", "м", "х", "ми", "ый", "ой", "ая", "ое", "ые", "ого", "ому", "ом", "ых"];
const UKRAINIAN_ORDINAL_ENDINGS: &[&str] = &["й", "а", "е", "го", "му", "м", "х", "ми", "ий", "ого", "ому", "им", "ій", "их"];

/* Whisper writes a price with a currency symbol or moves the currency word after the amount ("12,90 Euro" for "zwölf Euro neunzig"), so neither side keeps currency words. */
const PORTUGUESE_CURRENCY_WORDS: &[&str] = &["real", "reais", "centavo", "centavos"];
const SPANISH_CURRENCY_WORDS: &[&str] = &["peso", "pesos", "centavo", "centavos", "euro", "euros", "dolar", "dolares"];
const FRENCH_CURRENCY_WORDS: &[&str] = &["euro", "euros", "centime", "centimes"];
const GERMAN_CURRENCY_WORDS: &[&str] = &["euro", "euros", "cent", "cents"];
const RUSSIAN_CURRENCY_WORDS: &[&str] = &[
    "рубль", "рубля", "рублей", "рублю", "рублем", "рубле", "рубли", "рублям", "рублями", "рублях", "копейка", "копейки", "копеек", "копейку",
];
const UKRAINIAN_CURRENCY_WORDS: &[&str] = &["гривня", "гривні", "гривень", "гривню", "гривнею", "гривням", "гривнями", "копійка", "копійки", "копійок", "копійку"];

/* Removed before the text is split into words, where a letter of the symbol would become a word. */
const PORTUGUESE_CURRENCY_SYMBOLS: &[&str] = &["R$"];

/* Whisper writes a time of day as "18 h 30" and "19:30 Uhr", the course text "dix-huit heures trente" and "neunzehn Uhr dreißig". */
const FRENCH_HOUR_ABBREVIATION: (&str, &str) = ("h", "heures");
const GERMAN_CLOCK_WORD: &str = "uhr";

const PORTUGUESE_NUMBER_CONNECTORS: &[&str] = &["e"];
const SPANISH_NUMBER_CONNECTORS: &[&str] = &["y"];
const FRENCH_NUMBER_CONNECTORS: &[&str] = &["et"];
const GERMAN_NUMBER_CONNECTORS: &[&str] = &["und"];

impl TranscriptLanguageKind {
    pub fn letter_names(self) -> &'static [LetterNameKind] {
        match self {
            TranscriptLanguageKind::Portuguese => PORTUGUESE_LETTER_NAMES,
            TranscriptLanguageKind::Spanish => SPANISH_LETTER_NAMES,
            TranscriptLanguageKind::French => FRENCH_LETTER_NAMES,
            TranscriptLanguageKind::German => GERMAN_LETTER_NAMES,
            TranscriptLanguageKind::Russian => RUSSIAN_LETTER_NAMES,
            TranscriptLanguageKind::Ukrainian => UKRAINIAN_LETTER_NAMES,
        }
    }

    pub fn one_letter_words(self) -> &'static [&'static str] {
        match self {
            TranscriptLanguageKind::Portuguese => PORTUGUESE_ONE_LETTER_WORDS,
            TranscriptLanguageKind::Spanish => SPANISH_ONE_LETTER_WORDS,
            TranscriptLanguageKind::French => FRENCH_ONE_LETTER_WORDS,
            TranscriptLanguageKind::German => &[],
            TranscriptLanguageKind::Russian => RUSSIAN_ONE_LETTER_WORDS,
            TranscriptLanguageKind::Ukrainian => UKRAINIAN_ONE_LETTER_WORDS,
        }
    }

    pub fn ordinal_endings(self) -> &'static [&'static str] {
        match self {
            TranscriptLanguageKind::Portuguese => PORTUGUESE_ORDINAL_ENDINGS,
            TranscriptLanguageKind::Spanish => SPANISH_ORDINAL_ENDINGS,
            TranscriptLanguageKind::French => FRENCH_ORDINAL_ENDINGS,
            TranscriptLanguageKind::German => &[],
            TranscriptLanguageKind::Russian => RUSSIAN_ORDINAL_ENDINGS,
            TranscriptLanguageKind::Ukrainian => UKRAINIAN_ORDINAL_ENDINGS,
        }
    }

    pub fn currency_words(self) -> &'static [&'static str] {
        match self {
            TranscriptLanguageKind::Portuguese => PORTUGUESE_CURRENCY_WORDS,
            TranscriptLanguageKind::Spanish => SPANISH_CURRENCY_WORDS,
            TranscriptLanguageKind::French => FRENCH_CURRENCY_WORDS,
            TranscriptLanguageKind::German => GERMAN_CURRENCY_WORDS,
            TranscriptLanguageKind::Russian => RUSSIAN_CURRENCY_WORDS,
            TranscriptLanguageKind::Ukrainian => UKRAINIAN_CURRENCY_WORDS,
        }
    }

    pub fn currency_symbols(self) -> &'static [&'static str] {
        match self {
            TranscriptLanguageKind::Portuguese => PORTUGUESE_CURRENCY_SYMBOLS,
            _ => &[],
        }
    }

    /// Words that join two parts of one number ("treinta y dos", "vingt et un").
    pub fn number_connectors(self) -> &'static [&'static str] {
        match self {
            TranscriptLanguageKind::Portuguese => PORTUGUESE_NUMBER_CONNECTORS,
            TranscriptLanguageKind::Spanish => SPANISH_NUMBER_CONNECTORS,
            TranscriptLanguageKind::French => FRENCH_NUMBER_CONNECTORS,
            TranscriptLanguageKind::German => GERMAN_NUMBER_CONNECTORS,
            TranscriptLanguageKind::Russian | TranscriptLanguageKind::Ukrainian => &[],
        }
    }

    /// An abbreviation written after the hours of a time of day, with the word it stands for.
    pub fn hour_abbreviation(self) -> Option<(&'static str, &'static str)> {
        match self {
            TranscriptLanguageKind::French => Some(FRENCH_HOUR_ABBREVIATION),
            _ => None,
        }
    }

    /// The word a time of day puts between its hours and its minutes.
    pub fn clock_word_between_hours_and_minutes(self) -> Option<&'static str> {
        match self {
            TranscriptLanguageKind::German => Some(GERMAN_CLOCK_WORD),
            _ => None,
        }
    }

    /* Whisper writes these marks reliably, and dropping them would make different words equal (schon and schön, ano and año). */
    /// Whether the comparison keeps `mark` on the Latin letter `base`, which it otherwise drops.
    pub fn keeps_mark(self, base: char, mark: char) -> bool {
        match self {
            TranscriptLanguageKind::German => mark == COMBINING_DIAERESIS && matches!(base.to_ascii_lowercase(), 'a' | 'o' | 'u'),
            TranscriptLanguageKind::Spanish => mark == COMBINING_TILDE && base.to_ascii_lowercase() == 'n',
            _ => false,
        }
    }
}
