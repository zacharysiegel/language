use crate::zonos::transcript_language::TranscriptLanguageKind;

/// One piece of a spoken number, in the order spoken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumberPartKind {
    /// A value added to the current group of hundreds, tens and units.
    Additive(u64),
    /// A hundred, multiplying the units or teens before it.
    Hundred,
    /// A thousand, multiplying the group before it.
    Thousand,
    /// A million, multiplying the group before it.
    Million,
    /// German "und", which joins a unit to the tens after it.
    Joining,
    /// A number that takes no other part: zero, or digits of a thousand or more.
    Whole(u64),
}

/// A word that is a number, or part of one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NumberWord {
    pub parts: Vec<NumberPartKind>,
    /// A word for one that is also the indefinite article (un, uma, ein, один), which alone stays a word.
    pub is_cardinal_one: bool,
}

/// The value built so far from the parts of consecutive number words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NumberRun {
    total: u64,
    group: u64,
    awaiting_tens: bool,
    closed: bool,
}

const THOUSAND: u64 = 1_000;
const MILLION: u64 = 1_000_000;

const PORTUGUESE_NUMBER_WORDS: &[(&str, NumberPartKind)] = &[
    ("zero", NumberPartKind::Whole(0)),
    ("dois", NumberPartKind::Additive(2)),
    ("duas", NumberPartKind::Additive(2)),
    ("tres", NumberPartKind::Additive(3)),
    ("quatro", NumberPartKind::Additive(4)),
    ("cinco", NumberPartKind::Additive(5)),
    ("seis", NumberPartKind::Additive(6)),
    ("sete", NumberPartKind::Additive(7)),
    ("oito", NumberPartKind::Additive(8)),
    ("nove", NumberPartKind::Additive(9)),
    ("dez", NumberPartKind::Additive(10)),
    ("onze", NumberPartKind::Additive(11)),
    ("doze", NumberPartKind::Additive(12)),
    ("treze", NumberPartKind::Additive(13)),
    ("catorze", NumberPartKind::Additive(14)),
    ("quatorze", NumberPartKind::Additive(14)),
    ("quinze", NumberPartKind::Additive(15)),
    ("dezesseis", NumberPartKind::Additive(16)),
    ("dezasseis", NumberPartKind::Additive(16)),
    ("dezessete", NumberPartKind::Additive(17)),
    ("dezassete", NumberPartKind::Additive(17)),
    ("dezoito", NumberPartKind::Additive(18)),
    ("dezenove", NumberPartKind::Additive(19)),
    ("dezanove", NumberPartKind::Additive(19)),
    ("vinte", NumberPartKind::Additive(20)),
    ("trinta", NumberPartKind::Additive(30)),
    ("quarenta", NumberPartKind::Additive(40)),
    ("cinquenta", NumberPartKind::Additive(50)),
    ("sessenta", NumberPartKind::Additive(60)),
    ("setenta", NumberPartKind::Additive(70)),
    ("oitenta", NumberPartKind::Additive(80)),
    ("noventa", NumberPartKind::Additive(90)),
    ("cem", NumberPartKind::Hundred),
    ("cento", NumberPartKind::Hundred),
    ("duzentos", NumberPartKind::Additive(200)),
    ("duzentas", NumberPartKind::Additive(200)),
    ("trezentos", NumberPartKind::Additive(300)),
    ("trezentas", NumberPartKind::Additive(300)),
    ("quatrocentos", NumberPartKind::Additive(400)),
    ("quatrocentas", NumberPartKind::Additive(400)),
    ("quinhentos", NumberPartKind::Additive(500)),
    ("quinhentas", NumberPartKind::Additive(500)),
    ("seiscentos", NumberPartKind::Additive(600)),
    ("seiscentas", NumberPartKind::Additive(600)),
    ("setecentos", NumberPartKind::Additive(700)),
    ("setecentas", NumberPartKind::Additive(700)),
    ("oitocentos", NumberPartKind::Additive(800)),
    ("oitocentas", NumberPartKind::Additive(800)),
    ("novecentos", NumberPartKind::Additive(900)),
    ("novecentas", NumberPartKind::Additive(900)),
    ("mil", NumberPartKind::Thousand),
    ("milhao", NumberPartKind::Million),
    ("milhoes", NumberPartKind::Million),
    ("primeiro", NumberPartKind::Additive(1)),
    ("primeira", NumberPartKind::Additive(1)),
    ("primeiros", NumberPartKind::Additive(1)),
    ("primeiras", NumberPartKind::Additive(1)),
];
const PORTUGUESE_CARDINAL_ONES: &[&str] = &["um", "uma"];

const SPANISH_NUMBER_WORDS: &[(&str, NumberPartKind)] = &[
    ("cero", NumberPartKind::Whole(0)),
    ("dos", NumberPartKind::Additive(2)),
    ("tres", NumberPartKind::Additive(3)),
    ("cuatro", NumberPartKind::Additive(4)),
    ("cinco", NumberPartKind::Additive(5)),
    ("seis", NumberPartKind::Additive(6)),
    ("siete", NumberPartKind::Additive(7)),
    ("ocho", NumberPartKind::Additive(8)),
    ("nueve", NumberPartKind::Additive(9)),
    ("diez", NumberPartKind::Additive(10)),
    ("once", NumberPartKind::Additive(11)),
    ("doce", NumberPartKind::Additive(12)),
    ("trece", NumberPartKind::Additive(13)),
    ("catorce", NumberPartKind::Additive(14)),
    ("quince", NumberPartKind::Additive(15)),
    ("dieciseis", NumberPartKind::Additive(16)),
    ("diecisiete", NumberPartKind::Additive(17)),
    ("dieciocho", NumberPartKind::Additive(18)),
    ("diecinueve", NumberPartKind::Additive(19)),
    ("veinte", NumberPartKind::Additive(20)),
    ("veintiuno", NumberPartKind::Additive(21)),
    ("veintiun", NumberPartKind::Additive(21)),
    ("veintiuna", NumberPartKind::Additive(21)),
    ("veintidos", NumberPartKind::Additive(22)),
    ("veintitres", NumberPartKind::Additive(23)),
    ("veinticuatro", NumberPartKind::Additive(24)),
    ("veinticinco", NumberPartKind::Additive(25)),
    ("veintiseis", NumberPartKind::Additive(26)),
    ("veintisiete", NumberPartKind::Additive(27)),
    ("veintiocho", NumberPartKind::Additive(28)),
    ("veintinueve", NumberPartKind::Additive(29)),
    ("treinta", NumberPartKind::Additive(30)),
    ("cuarenta", NumberPartKind::Additive(40)),
    ("cincuenta", NumberPartKind::Additive(50)),
    ("sesenta", NumberPartKind::Additive(60)),
    ("setenta", NumberPartKind::Additive(70)),
    ("ochenta", NumberPartKind::Additive(80)),
    ("noventa", NumberPartKind::Additive(90)),
    ("cien", NumberPartKind::Hundred),
    ("ciento", NumberPartKind::Hundred),
    ("doscientos", NumberPartKind::Additive(200)),
    ("doscientas", NumberPartKind::Additive(200)),
    ("trescientos", NumberPartKind::Additive(300)),
    ("trescientas", NumberPartKind::Additive(300)),
    ("cuatrocientos", NumberPartKind::Additive(400)),
    ("cuatrocientas", NumberPartKind::Additive(400)),
    ("quinientos", NumberPartKind::Additive(500)),
    ("quinientas", NumberPartKind::Additive(500)),
    ("seiscientos", NumberPartKind::Additive(600)),
    ("seiscientas", NumberPartKind::Additive(600)),
    ("setecientos", NumberPartKind::Additive(700)),
    ("setecientas", NumberPartKind::Additive(700)),
    ("ochocientos", NumberPartKind::Additive(800)),
    ("ochocientas", NumberPartKind::Additive(800)),
    ("novecientos", NumberPartKind::Additive(900)),
    ("novecientas", NumberPartKind::Additive(900)),
    ("mil", NumberPartKind::Thousand),
    ("millon", NumberPartKind::Million),
    ("millones", NumberPartKind::Million),
    ("primero", NumberPartKind::Additive(1)),
    ("primera", NumberPartKind::Additive(1)),
    ("primer", NumberPartKind::Additive(1)),
];
const SPANISH_CARDINAL_ONES: &[&str] = &["un", "una", "uno"];

const FRENCH_NUMBER_WORDS: &[(&str, NumberPartKind)] = &[
    ("zero", NumberPartKind::Whole(0)),
    ("deux", NumberPartKind::Additive(2)),
    ("trois", NumberPartKind::Additive(3)),
    ("quatre", NumberPartKind::Additive(4)),
    ("cinq", NumberPartKind::Additive(5)),
    ("six", NumberPartKind::Additive(6)),
    ("sept", NumberPartKind::Additive(7)),
    ("huit", NumberPartKind::Additive(8)),
    ("neuf", NumberPartKind::Additive(9)),
    ("dix", NumberPartKind::Additive(10)),
    ("onze", NumberPartKind::Additive(11)),
    ("douze", NumberPartKind::Additive(12)),
    ("treize", NumberPartKind::Additive(13)),
    ("quatorze", NumberPartKind::Additive(14)),
    ("quinze", NumberPartKind::Additive(15)),
    ("seize", NumberPartKind::Additive(16)),
    ("vingt", NumberPartKind::Additive(20)),
    ("vingts", NumberPartKind::Additive(20)),
    ("trente", NumberPartKind::Additive(30)),
    ("quarante", NumberPartKind::Additive(40)),
    ("cinquante", NumberPartKind::Additive(50)),
    ("soixante", NumberPartKind::Additive(60)),
    ("cent", NumberPartKind::Hundred),
    ("cents", NumberPartKind::Hundred),
    ("mille", NumberPartKind::Thousand),
    ("mil", NumberPartKind::Thousand),
    ("million", NumberPartKind::Million),
    ("millions", NumberPartKind::Million),
    ("premier", NumberPartKind::Additive(1)),
    ("premiere", NumberPartKind::Additive(1)),
    ("premiers", NumberPartKind::Additive(1)),
    ("premieres", NumberPartKind::Additive(1)),
    ("unieme", NumberPartKind::Additive(1)),
    ("deuxieme", NumberPartKind::Additive(2)),
    ("troisieme", NumberPartKind::Additive(3)),
    ("quatrieme", NumberPartKind::Additive(4)),
    ("cinquieme", NumberPartKind::Additive(5)),
    ("sixieme", NumberPartKind::Additive(6)),
    ("septieme", NumberPartKind::Additive(7)),
    ("huitieme", NumberPartKind::Additive(8)),
    ("neuvieme", NumberPartKind::Additive(9)),
    ("dixieme", NumberPartKind::Additive(10)),
    ("onzieme", NumberPartKind::Additive(11)),
    ("douzieme", NumberPartKind::Additive(12)),
    ("treizieme", NumberPartKind::Additive(13)),
    ("quatorzieme", NumberPartKind::Additive(14)),
    ("quinzieme", NumberPartKind::Additive(15)),
    ("seizieme", NumberPartKind::Additive(16)),
    ("vingtieme", NumberPartKind::Additive(20)),
    ("trentieme", NumberPartKind::Additive(30)),
    ("quarantieme", NumberPartKind::Additive(40)),
    ("cinquantieme", NumberPartKind::Additive(50)),
    ("soixantieme", NumberPartKind::Additive(60)),
    ("centieme", NumberPartKind::Hundred),
    ("millieme", NumberPartKind::Thousand),
];
const FRENCH_CARDINAL_ONES: &[&str] = &["un", "une"];

/* German writes a number below a million as one word, so a word is split into these. */
const GERMAN_NUMBER_MORPHEMES: &[(&str, NumberPartKind)] = &[
    ("null", NumberPartKind::Whole(0)),
    ("ein", NumberPartKind::Additive(1)),
    ("eins", NumberPartKind::Additive(1)),
    ("zwei", NumberPartKind::Additive(2)),
    ("zwo", NumberPartKind::Additive(2)),
    ("drei", NumberPartKind::Additive(3)),
    ("vier", NumberPartKind::Additive(4)),
    ("fünf", NumberPartKind::Additive(5)),
    ("sechs", NumberPartKind::Additive(6)),
    ("sieben", NumberPartKind::Additive(7)),
    ("acht", NumberPartKind::Additive(8)),
    ("neun", NumberPartKind::Additive(9)),
    ("zehn", NumberPartKind::Additive(10)),
    ("elf", NumberPartKind::Additive(11)),
    ("zwölf", NumberPartKind::Additive(12)),
    ("dreizehn", NumberPartKind::Additive(13)),
    ("vierzehn", NumberPartKind::Additive(14)),
    ("fünfzehn", NumberPartKind::Additive(15)),
    ("sechzehn", NumberPartKind::Additive(16)),
    ("siebzehn", NumberPartKind::Additive(17)),
    ("achtzehn", NumberPartKind::Additive(18)),
    ("neunzehn", NumberPartKind::Additive(19)),
    ("zwanzig", NumberPartKind::Additive(20)),
    ("dreißig", NumberPartKind::Additive(30)),
    ("vierzig", NumberPartKind::Additive(40)),
    ("fünfzig", NumberPartKind::Additive(50)),
    ("sechzig", NumberPartKind::Additive(60)),
    ("siebzig", NumberPartKind::Additive(70)),
    ("achtzig", NumberPartKind::Additive(80)),
    ("neunzig", NumberPartKind::Additive(90)),
    ("hundert", NumberPartKind::Hundred),
    ("tausend", NumberPartKind::Thousand),
    ("million", NumberPartKind::Million),
    ("millionen", NumberPartKind::Million),
    ("und", NumberPartKind::Joining),
];
const GERMAN_CARDINAL_ONES: &[&str] = &["ein"];
const GERMAN_ADJECTIVE_ENDINGS: &[&str] = &["en", "er", "es", "em", "e"];
const GERMAN_IRREGULAR_ORDINAL_STEMS: &[(&str, u64)] = &[("erst", 1), ("dritt", 3), ("siebt", 7)];

const RUSSIAN_NUMBER_WORDS: &[(&str, NumberPartKind)] = &[
    ("ноль", NumberPartKind::Whole(0)),
    ("нуль", NumberPartKind::Whole(0)),
    ("два", NumberPartKind::Additive(2)),
    ("две", NumberPartKind::Additive(2)),
    ("двух", NumberPartKind::Additive(2)),
    ("двум", NumberPartKind::Additive(2)),
    ("двумя", NumberPartKind::Additive(2)),
    ("три", NumberPartKind::Additive(3)),
    ("трех", NumberPartKind::Additive(3)),
    ("трем", NumberPartKind::Additive(3)),
    ("тремя", NumberPartKind::Additive(3)),
    ("четыре", NumberPartKind::Additive(4)),
    ("четырех", NumberPartKind::Additive(4)),
    ("четырем", NumberPartKind::Additive(4)),
    ("четырьмя", NumberPartKind::Additive(4)),
    ("семь", NumberPartKind::Additive(7)),
    ("семи", NumberPartKind::Additive(7)),
    ("семью", NumberPartKind::Additive(7)),
    ("восемь", NumberPartKind::Additive(8)),
    ("восемью", NumberPartKind::Additive(8)),
    ("сорок", NumberPartKind::Additive(40)),
    ("сорока", NumberPartKind::Additive(40)),
    ("пятьдесят", NumberPartKind::Additive(50)),
    ("шестьдесят", NumberPartKind::Additive(60)),
    ("семьдесят", NumberPartKind::Additive(70)),
    ("восемьдесят", NumberPartKind::Additive(80)),
    ("девяносто", NumberPartKind::Additive(90)),
    ("девяноста", NumberPartKind::Additive(90)),
    ("сто", NumberPartKind::Hundred),
    ("ста", NumberPartKind::Hundred),
    ("двести", NumberPartKind::Additive(200)),
    ("двухсот", NumberPartKind::Additive(200)),
    ("триста", NumberPartKind::Additive(300)),
    ("трехсот", NumberPartKind::Additive(300)),
    ("четыреста", NumberPartKind::Additive(400)),
    ("четырехсот", NumberPartKind::Additive(400)),
    ("пятьсот", NumberPartKind::Additive(500)),
    ("пятисот", NumberPartKind::Additive(500)),
    ("шестьсот", NumberPartKind::Additive(600)),
    ("шестисот", NumberPartKind::Additive(600)),
    ("семьсот", NumberPartKind::Additive(700)),
    ("семисот", NumberPartKind::Additive(700)),
    ("восемьсот", NumberPartKind::Additive(800)),
    ("восьмисот", NumberPartKind::Additive(800)),
    ("девятьсот", NumberPartKind::Additive(900)),
    ("девятисот", NumberPartKind::Additive(900)),
    ("тысяча", NumberPartKind::Thousand),
    ("тысячи", NumberPartKind::Thousand),
    ("тысячу", NumberPartKind::Thousand),
    ("тысяч", NumberPartKind::Thousand),
    ("тысячей", NumberPartKind::Thousand),
    ("тысячам", NumberPartKind::Thousand),
    ("тысячами", NumberPartKind::Thousand),
    ("тысячах", NumberPartKind::Thousand),
    ("миллион", NumberPartKind::Million),
    ("миллиона", NumberPartKind::Million),
    ("миллионов", NumberPartKind::Million),
];
const RUSSIAN_CARDINAL_ONES: &[&str] = &["один", "одна", "одно", "одного", "одной", "одному", "одним", "одном", "одну", "одни"];

const RUSSIAN_ORDINAL_ENDINGS: &[&str] = &["ый", "ой", "ая", "ое", "ого", "ому", "ым", "ом", "ую", "ые", "ых", "ыми"];
const RUSSIAN_SOFT_ORDINAL_ENDINGS: &[&str] = &["ий", "ья", "ье", "ьего", "ьему", "ьим", "ьем", "ью", "ьи", "ьих", "ьими"];
const RUSSIAN_CARDINAL_AND_ORDINAL_ENDINGS: &[&str] =
    &["ь", "и", "ью", "ый", "ой", "ая", "ое", "ого", "ому", "ым", "ом", "ую", "ые", "ых", "ыми"];
const RUSSIAN_NUMBER_STEMS: &[(&str, NumberPartKind, &[&str])] = &[
    ("перв", NumberPartKind::Additive(1), RUSSIAN_ORDINAL_ENDINGS),
    ("втор", NumberPartKind::Additive(2), RUSSIAN_ORDINAL_ENDINGS),
    ("трет", NumberPartKind::Additive(3), RUSSIAN_SOFT_ORDINAL_ENDINGS),
    ("четверт", NumberPartKind::Additive(4), RUSSIAN_ORDINAL_ENDINGS),
    ("пят", NumberPartKind::Additive(5), RUSSIAN_CARDINAL_AND_ORDINAL_ENDINGS),
    ("шест", NumberPartKind::Additive(6), RUSSIAN_CARDINAL_AND_ORDINAL_ENDINGS),
    ("седьм", NumberPartKind::Additive(7), RUSSIAN_ORDINAL_ENDINGS),
    ("восьм", NumberPartKind::Additive(8), RUSSIAN_CARDINAL_AND_ORDINAL_ENDINGS),
    ("девят", NumberPartKind::Additive(9), RUSSIAN_CARDINAL_AND_ORDINAL_ENDINGS),
    ("десят", NumberPartKind::Additive(10), RUSSIAN_CARDINAL_AND_ORDINAL_ENDINGS),
    ("одиннадцат", NumberPartKind::Additive(11), RUSSIAN_CARDINAL_AND_ORDINAL_ENDINGS),
    ("двенадцат", NumberPartKind::Additive(12), RUSSIAN_CARDINAL_AND_ORDINAL_ENDINGS),
    ("тринадцат", NumberPartKind::Additive(13), RUSSIAN_CARDINAL_AND_ORDINAL_ENDINGS),
    ("четырнадцат", NumberPartKind::Additive(14), RUSSIAN_CARDINAL_AND_ORDINAL_ENDINGS),
    ("пятнадцат", NumberPartKind::Additive(15), RUSSIAN_CARDINAL_AND_ORDINAL_ENDINGS),
    ("шестнадцат", NumberPartKind::Additive(16), RUSSIAN_CARDINAL_AND_ORDINAL_ENDINGS),
    ("семнадцат", NumberPartKind::Additive(17), RUSSIAN_CARDINAL_AND_ORDINAL_ENDINGS),
    ("восемнадцат", NumberPartKind::Additive(18), RUSSIAN_CARDINAL_AND_ORDINAL_ENDINGS),
    ("девятнадцат", NumberPartKind::Additive(19), RUSSIAN_CARDINAL_AND_ORDINAL_ENDINGS),
    ("двадцат", NumberPartKind::Additive(20), RUSSIAN_CARDINAL_AND_ORDINAL_ENDINGS),
    ("тридцат", NumberPartKind::Additive(30), RUSSIAN_CARDINAL_AND_ORDINAL_ENDINGS),
    ("сороков", NumberPartKind::Additive(40), RUSSIAN_ORDINAL_ENDINGS),
    ("пятидесят", NumberPartKind::Additive(50), RUSSIAN_CARDINAL_AND_ORDINAL_ENDINGS),
    ("шестидесят", NumberPartKind::Additive(60), RUSSIAN_CARDINAL_AND_ORDINAL_ENDINGS),
    ("семидесят", NumberPartKind::Additive(70), RUSSIAN_CARDINAL_AND_ORDINAL_ENDINGS),
    ("восьмидесят", NumberPartKind::Additive(80), RUSSIAN_CARDINAL_AND_ORDINAL_ENDINGS),
    ("девяност", NumberPartKind::Additive(90), RUSSIAN_ORDINAL_ENDINGS),
    ("сот", NumberPartKind::Hundred, RUSSIAN_ORDINAL_ENDINGS),
    ("тысячн", NumberPartKind::Thousand, RUSSIAN_ORDINAL_ENDINGS),
];

/* Ukrainian words are compared without their apostrophe (п’ять as пять). */
const UKRAINIAN_NUMBER_WORDS: &[(&str, NumberPartKind)] = &[
    ("нуль", NumberPartKind::Whole(0)),
    ("два", NumberPartKind::Additive(2)),
    ("дві", NumberPartKind::Additive(2)),
    ("двох", NumberPartKind::Additive(2)),
    ("двом", NumberPartKind::Additive(2)),
    ("двома", NumberPartKind::Additive(2)),
    ("три", NumberPartKind::Additive(3)),
    ("трьох", NumberPartKind::Additive(3)),
    ("трьом", NumberPartKind::Additive(3)),
    ("трьома", NumberPartKind::Additive(3)),
    ("чотири", NumberPartKind::Additive(4)),
    ("чотирьох", NumberPartKind::Additive(4)),
    ("чотирьом", NumberPartKind::Additive(4)),
    ("чотирма", NumberPartKind::Additive(4)),
    ("шість", NumberPartKind::Additive(6)),
    ("шести", NumberPartKind::Additive(6)),
    ("шістьох", NumberPartKind::Additive(6)),
    ("шістьом", NumberPartKind::Additive(6)),
    ("шістьма", NumberPartKind::Additive(6)),
    ("сім", NumberPartKind::Additive(7)),
    ("семи", NumberPartKind::Additive(7)),
    ("сімох", NumberPartKind::Additive(7)),
    ("сімом", NumberPartKind::Additive(7)),
    ("вісім", NumberPartKind::Additive(8)),
    ("восьми", NumberPartKind::Additive(8)),
    ("вісьмох", NumberPartKind::Additive(8)),
    ("вісьмом", NumberPartKind::Additive(8)),
    ("вісьмома", NumberPartKind::Additive(8)),
    ("сорок", NumberPartKind::Additive(40)),
    ("сорока", NumberPartKind::Additive(40)),
    ("пятдесят", NumberPartKind::Additive(50)),
    ("пятдесяти", NumberPartKind::Additive(50)),
    ("пятдесятьох", NumberPartKind::Additive(50)),
    ("шістдесят", NumberPartKind::Additive(60)),
    ("шістдесяти", NumberPartKind::Additive(60)),
    ("сімдесят", NumberPartKind::Additive(70)),
    ("сімдесяти", NumberPartKind::Additive(70)),
    ("вісімдесят", NumberPartKind::Additive(80)),
    ("вісімдесяти", NumberPartKind::Additive(80)),
    ("девяносто", NumberPartKind::Additive(90)),
    ("девяноста", NumberPartKind::Additive(90)),
    ("сто", NumberPartKind::Hundred),
    ("ста", NumberPartKind::Hundred),
    ("двісті", NumberPartKind::Additive(200)),
    ("двохсот", NumberPartKind::Additive(200)),
    ("триста", NumberPartKind::Additive(300)),
    ("трьохсот", NumberPartKind::Additive(300)),
    ("чотириста", NumberPartKind::Additive(400)),
    ("чотирьохсот", NumberPartKind::Additive(400)),
    ("пятсот", NumberPartKind::Additive(500)),
    ("пятисот", NumberPartKind::Additive(500)),
    ("шістсот", NumberPartKind::Additive(600)),
    ("шестисот", NumberPartKind::Additive(600)),
    ("сімсот", NumberPartKind::Additive(700)),
    ("семисот", NumberPartKind::Additive(700)),
    ("вісімсот", NumberPartKind::Additive(800)),
    ("восьмисот", NumberPartKind::Additive(800)),
    ("девятсот", NumberPartKind::Additive(900)),
    ("девятисот", NumberPartKind::Additive(900)),
    ("тисяча", NumberPartKind::Thousand),
    ("тисячі", NumberPartKind::Thousand),
    ("тисячу", NumberPartKind::Thousand),
    ("тисяч", NumberPartKind::Thousand),
    ("тисячею", NumberPartKind::Thousand),
    ("тисячам", NumberPartKind::Thousand),
    ("тисячами", NumberPartKind::Thousand),
    ("мільйон", NumberPartKind::Million),
    ("мільйона", NumberPartKind::Million),
    ("мільйонів", NumberPartKind::Million),
];
const UKRAINIAN_CARDINAL_ONES: &[&str] = &["один", "одна", "одне", "одного", "одній", "одному", "одним", "одну", "одні", "однієї"];

const UKRAINIAN_ORDINAL_ENDINGS: &[&str] = &["ий", "а", "е", "ого", "ому", "им", "ім", "у", "і", "их", "ими", "ою", "ій"];
const UKRAINIAN_SOFT_ORDINAL_ENDINGS: &[&str] = &["ій", "я", "є", "ього", "ьому", "ім", "ю", "і", "іх", "іми", "ьою"];
const UKRAINIAN_CARDINAL_AND_ORDINAL_ENDINGS: &[&str] =
    &["ь", "и", "ьох", "ьом", "ьма", "ий", "а", "е", "ого", "ому", "им", "ім", "у", "і", "их", "ими", "ою", "ій"];
/* друг- is left out: other forms of it mean "friend" and "other". */
const UKRAINIAN_NUMBER_STEMS: &[(&str, NumberPartKind, &[&str])] = &[
    ("перш", NumberPartKind::Additive(1), UKRAINIAN_ORDINAL_ENDINGS),
    ("трет", NumberPartKind::Additive(3), UKRAINIAN_SOFT_ORDINAL_ENDINGS),
    ("четверт", NumberPartKind::Additive(4), UKRAINIAN_ORDINAL_ENDINGS),
    ("пят", NumberPartKind::Additive(5), UKRAINIAN_CARDINAL_AND_ORDINAL_ENDINGS),
    ("шост", NumberPartKind::Additive(6), UKRAINIAN_ORDINAL_ENDINGS),
    ("сьом", NumberPartKind::Additive(7), UKRAINIAN_ORDINAL_ENDINGS),
    ("восьм", NumberPartKind::Additive(8), UKRAINIAN_ORDINAL_ENDINGS),
    ("девят", NumberPartKind::Additive(9), UKRAINIAN_CARDINAL_AND_ORDINAL_ENDINGS),
    ("десят", NumberPartKind::Additive(10), UKRAINIAN_CARDINAL_AND_ORDINAL_ENDINGS),
    ("одинадцят", NumberPartKind::Additive(11), UKRAINIAN_CARDINAL_AND_ORDINAL_ENDINGS),
    ("дванадцят", NumberPartKind::Additive(12), UKRAINIAN_CARDINAL_AND_ORDINAL_ENDINGS),
    ("тринадцят", NumberPartKind::Additive(13), UKRAINIAN_CARDINAL_AND_ORDINAL_ENDINGS),
    ("чотирнадцят", NumberPartKind::Additive(14), UKRAINIAN_CARDINAL_AND_ORDINAL_ENDINGS),
    ("пятнадцят", NumberPartKind::Additive(15), UKRAINIAN_CARDINAL_AND_ORDINAL_ENDINGS),
    ("шістнадцят", NumberPartKind::Additive(16), UKRAINIAN_CARDINAL_AND_ORDINAL_ENDINGS),
    ("сімнадцят", NumberPartKind::Additive(17), UKRAINIAN_CARDINAL_AND_ORDINAL_ENDINGS),
    ("вісімнадцят", NumberPartKind::Additive(18), UKRAINIAN_CARDINAL_AND_ORDINAL_ENDINGS),
    ("девятнадцят", NumberPartKind::Additive(19), UKRAINIAN_CARDINAL_AND_ORDINAL_ENDINGS),
    ("двадцят", NumberPartKind::Additive(20), UKRAINIAN_CARDINAL_AND_ORDINAL_ENDINGS),
    ("тридцят", NumberPartKind::Additive(30), UKRAINIAN_CARDINAL_AND_ORDINAL_ENDINGS),
    ("сороков", NumberPartKind::Additive(40), UKRAINIAN_ORDINAL_ENDINGS),
    ("пятдесят", NumberPartKind::Additive(50), UKRAINIAN_ORDINAL_ENDINGS),
    ("шістдесят", NumberPartKind::Additive(60), UKRAINIAN_ORDINAL_ENDINGS),
    ("сімдесят", NumberPartKind::Additive(70), UKRAINIAN_ORDINAL_ENDINGS),
    ("вісімдесят", NumberPartKind::Additive(80), UKRAINIAN_ORDINAL_ENDINGS),
    ("девяност", NumberPartKind::Additive(90), UKRAINIAN_ORDINAL_ENDINGS),
    ("сот", NumberPartKind::Hundred, UKRAINIAN_ORDINAL_ENDINGS),
    ("тисячн", NumberPartKind::Thousand, UKRAINIAN_ORDINAL_ENDINGS),
];

/// The number `word` (lowercase, compared form) names in `language`, or `None` when it names none.
pub fn number_word(language: TranscriptLanguageKind, word: &str) -> Option<NumberWord> {
    let cardinal_ones: &[&str] = cardinal_ones(language);

    if cardinal_ones.contains(&word) {
        return Some(NumberWord {
            parts: vec![NumberPartKind::Additive(1)],
            is_cardinal_one: true,
        });
    }

    let parts: Vec<NumberPartKind> = match language {
        TranscriptLanguageKind::German => german_number_parts(word)?,
        TranscriptLanguageKind::Russian => vec![slavic_number_part(RUSSIAN_NUMBER_WORDS, RUSSIAN_NUMBER_STEMS, word)?],
        TranscriptLanguageKind::Ukrainian => vec![slavic_number_part(UKRAINIAN_NUMBER_WORDS, UKRAINIAN_NUMBER_STEMS, word)?],
        TranscriptLanguageKind::Portuguese => vec![listed_number_part(PORTUGUESE_NUMBER_WORDS, word)?],
        TranscriptLanguageKind::Spanish => vec![listed_number_part(SPANISH_NUMBER_WORDS, word)?],
        TranscriptLanguageKind::French => vec![listed_number_part(FRENCH_NUMBER_WORDS, word)?],
    };

    Some(NumberWord {
        parts,
        is_cardinal_one: false,
    })
}

/// The number written in `digits`.
pub fn digits_number_word(digits: &str) -> Option<NumberWord> {
    let value: u64 = digits.parse().ok()?;
    let part: NumberPartKind = if value == 0 || value >= THOUSAND { NumberPartKind::Whole(value) } else { NumberPartKind::Additive(value) };

    Some(NumberWord {
        parts: vec![part],
        is_cardinal_one: false,
    })
}

fn cardinal_ones(language: TranscriptLanguageKind) -> &'static [&'static str] {
    match language {
        TranscriptLanguageKind::Portuguese => PORTUGUESE_CARDINAL_ONES,
        TranscriptLanguageKind::Spanish => SPANISH_CARDINAL_ONES,
        TranscriptLanguageKind::French => FRENCH_CARDINAL_ONES,
        TranscriptLanguageKind::German => GERMAN_CARDINAL_ONES,
        TranscriptLanguageKind::Russian => RUSSIAN_CARDINAL_ONES,
        TranscriptLanguageKind::Ukrainian => UKRAINIAN_CARDINAL_ONES,
    }
}

fn listed_number_part(number_words: &[(&str, NumberPartKind)], word: &str) -> Option<NumberPartKind> {
    number_words.iter().find(|(listed_word, _)| *listed_word == word).map(|(_, part)| *part)
}

fn slavic_number_part(number_words: &[(&str, NumberPartKind)], number_stems: &[(&str, NumberPartKind, &[&str])], word: &str) -> Option<NumberPartKind> {
    let listed_part: Option<NumberPartKind> = listed_number_part(number_words, word);

    if listed_part.is_some() {
        return listed_part;
    }

    number_stems
        .iter()
        .find(|(stem, _, endings)| word.strip_prefix(stem).is_some_and(|ending| endings.contains(&ending)))
        .map(|(_, part, _)| *part)
}

/* An ordinal is a cardinal followed by "t" (up to nineteen) or "st", then an adjective ending: neunzehnten, zwanzigste. */
fn german_number_parts(word: &str) -> Option<Vec<NumberPartKind>> {
    let cardinal_parts: Option<Vec<NumberPartKind>> = german_cardinal_parts(word);

    if cardinal_parts.is_some() {
        return cardinal_parts;
    }

    let ordinal_stem: &str = GERMAN_ADJECTIVE_ENDINGS.iter().find_map(|ending| word.strip_suffix(ending))?;

    if !ordinal_stem.ends_with('t') {
        return None;
    }

    let irregular_value: Option<u64> = GERMAN_IRREGULAR_ORDINAL_STEMS.iter().find(|(stem, _)| *stem == ordinal_stem).map(|(_, value)| *value);

    if let Some(value) = irregular_value {
        return Some(vec![NumberPartKind::Additive(value)]);
    }

    german_cardinal_parts(ordinal_stem)
        .or_else(|| ordinal_stem.strip_suffix("st").and_then(german_cardinal_parts))
        .or_else(|| ordinal_stem.strip_suffix('t').and_then(german_cardinal_parts))
}

/// The parts of `word` split greedily into the longest German number morphemes, when they make one valid number.
fn german_cardinal_parts(word: &str) -> Option<Vec<NumberPartKind>> {
    let mut parts: Vec<NumberPartKind> = Vec::new();
    let mut remaining: &str = word;

    while !remaining.is_empty() {
        let (morpheme, part): &(&str, NumberPartKind) = GERMAN_NUMBER_MORPHEMES
            .iter()
            .filter(|(morpheme, _)| remaining.starts_with(morpheme))
            .max_by_key(|(morpheme, _)| morpheme.len())?;

        parts.push(*part);
        remaining = &remaining[morpheme.len()..];
    }

    let run: NumberRun = NumberRun::empty().with_parts(&parts, TranscriptLanguageKind::German)?;

    run.value()?;

    Some(parts)
}

impl NumberRun {
    pub fn empty() -> NumberRun {
        NumberRun {
            total: 0,
            group: 0,
            awaiting_tens: false,
            closed: false,
        }
    }

    /// The run continued by `parts`, or `None` when they cannot continue the number it holds.
    pub fn with_parts(self, parts: &[NumberPartKind], language: TranscriptLanguageKind) -> Option<NumberRun> {
        parts.iter().try_fold(self, |run, part| run.with_part(*part, language))
    }

    /// The number the run holds, or `None` when a German "und" still waits for its tens.
    pub fn value(self) -> Option<u64> {
        if self.awaiting_tens {
            return None;
        }

        Some(self.total + self.group)
    }

    fn with_part(self, part: NumberPartKind, language: TranscriptLanguageKind) -> Option<NumberRun> {
        if self.closed {
            return None;
        }

        if self.awaiting_tens {
            return self.with_tens_after_joining(part);
        }

        match part {
            NumberPartKind::Additive(value) => self.with_additive(value, language),
            NumberPartKind::Hundred => self.with_hundred(),
            NumberPartKind::Thousand => self.with_multiplier(THOUSAND),
            NumberPartKind::Million => self.with_multiplier(MILLION),
            NumberPartKind::Joining => self.with_joining(),
            NumberPartKind::Whole(value) => self.with_whole(value),
        }
    }

    fn with_additive(self, value: u64, language: TranscriptLanguageKind) -> Option<NumberRun> {
        let tens_and_units: u64 = self.group % 100;
        /* quatre-vingts is four twenties; soixante-dix and quatre-vingt-dix add a teen to sixty or eighty. */
        let is_french_twenties: bool = language == TranscriptLanguageKind::French && tens_and_units == 4 && value == 20;
        let is_french_teen_after_sixty_or_eighty: bool =
            language == TranscriptLanguageKind::French && matches!(tens_and_units, 60 | 80) && (10..20).contains(&value);

        let group: u64 = if is_french_twenties {
            self.group - 4 + 80
        } else if is_french_teen_after_sixty_or_eighty || self.group == 0 || value < lowest_place(self.group) {
            self.group + value
        } else {
            return None;
        };

        Some(self.with_group(group))
    }

    fn with_hundred(self) -> Option<NumberRun> {
        let group: u64 = match self.group {
            0 => 100,
            units_or_teens if units_or_teens < 100 => units_or_teens * 100,
            _ => return None,
        };

        Some(self.with_group(group))
    }

    fn with_multiplier(self, multiplier: u64) -> Option<NumberRun> {
        if self.total % (multiplier * THOUSAND) != 0 {
            return None;
        }

        Some(NumberRun {
            total: self.total + self.group.max(1) * multiplier,
            group: 0,
            awaiting_tens: self.awaiting_tens,
            closed: self.closed,
        })
    }

    fn with_joining(self) -> Option<NumberRun> {
        let units: u64 = self.group % 100;

        if !(1..10).contains(&units) {
            return None;
        }

        Some(NumberRun {
            total: self.total,
            group: self.group,
            awaiting_tens: true,
            closed: self.closed,
        })
    }

    fn with_tens_after_joining(self, part: NumberPartKind) -> Option<NumberRun> {
        let NumberPartKind::Additive(tens) = part
        else {
            return None;
        };

        if !(20..100).contains(&tens) || tens % 10 != 0 {
            return None;
        }

        Some(NumberRun {
            total: self.total,
            group: self.group + tens,
            awaiting_tens: false,
            closed: self.closed,
        })
    }

    fn with_whole(self, value: u64) -> Option<NumberRun> {
        if self != NumberRun::empty() {
            return None;
        }

        Some(NumberRun {
            total: value,
            group: 0,
            awaiting_tens: false,
            closed: true,
        })
    }

    fn with_group(self, group: u64) -> NumberRun {
        NumberRun {
            total: self.total,
            group,
            awaiting_tens: self.awaiting_tens,
            closed: self.closed,
        }
    }
}

/// The largest power of ten that divides `group`, the place below which another part may add to it.
fn lowest_place(group: u64) -> u64 {
    let mut place: u64 = 1;

    while group % (place * 10) == 0 {
        place *= 10;
    }

    place
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value_of(language: TranscriptLanguageKind, words: &[&str]) -> Option<u64> {
        let mut run: NumberRun = NumberRun::empty();

        for word in words {
            run = run.with_parts(&number_word(language, word)?.parts, language)?;
        }

        run.value()
    }

    #[test]
    fn number_runs_add_tens_and_units_and_multiply_hundreds_and_thousands() {
        assert_eq!(value_of(TranscriptLanguageKind::Spanish, &["mil", "novecientos", "ochenta", "nueve"]), Some(1989));
        assert_eq!(value_of(TranscriptLanguageKind::French, &["mille", "neuf", "cent", "soixante"]), Some(1960));
        assert_eq!(value_of(TranscriptLanguageKind::Portuguese, &["dois", "mil"]), Some(2000));
    }

    #[test]
    fn number_runs_reject_a_part_that_cannot_follow() {
        assert_eq!(value_of(TranscriptLanguageKind::Spanish, &["dos", "tres"]), None);
        assert_eq!(value_of(TranscriptLanguageKind::German, &["neunzehn", "neunundachtzig"]), None);
    }

    #[test]
    fn number_runs_read_french_twenties_and_teens_after_sixty() {
        assert_eq!(value_of(TranscriptLanguageKind::French, &["quatre", "vingt", "dix"]), Some(90));
        assert_eq!(value_of(TranscriptLanguageKind::French, &["soixante", "onze"]), Some(71));
    }

    #[test]
    fn number_word_splits_a_german_number_written_as_one_word() {
        assert_eq!(value_of(TranscriptLanguageKind::German, &["neunzehnhundertneunundachtzig"]), Some(1989));
        assert_eq!(value_of(TranscriptLanguageKind::German, &["neunten"]), Some(9));
        assert_eq!(value_of(TranscriptLanguageKind::German, &["dritte"]), Some(3));
        assert_eq!(number_word(TranscriptLanguageKind::German, "achtung"), None);
        assert_eq!(number_word(TranscriptLanguageKind::German, "einen"), None);
    }

    #[test]
    fn number_word_reads_slavic_ordinals_and_cases_by_their_stems() {
        assert_eq!(value_of(TranscriptLanguageKind::Russian, &["девятнадцатом"]), Some(19));
        assert_eq!(value_of(TranscriptLanguageKind::Russian, &["тысяча", "девятьсот", "восемьдесят", "девятом"]), Some(1989));
        assert_eq!(value_of(TranscriptLanguageKind::Ukrainian, &["двадцять", "пятого"]), Some(25));
        assert_eq!(number_word(TranscriptLanguageKind::Russian, "пятница"), None);
    }
}
