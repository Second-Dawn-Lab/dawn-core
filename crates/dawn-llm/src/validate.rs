//! The model's answer is never trusted: it is cleaned (only the text, nothing around it) and checked. A rejected answer
//! means the caller keeps the fast translation.

/// What the answer is checked against.
pub struct Expect<'a> {
    /// The language the answer must be in (`de`, `ja`, ...).
    pub lang: &'a str,
    /// The text the answer replaces (the fast translation, or the text being rewritten); sets the allowed length.
    pub reference: &'a str,
    /// The text the answer translates or rewrites (what it starts with is not taken for a label the model added).
    pub source: &'a str,
    /// Glossary targets that must be present (as written or inflected).
    pub terms: &'a [String],
    /// The answer is a translation: it must be in `lang`, whatever the text it answers reads like. A rewrite (not a
    /// translation) may stay in the language the text really has, which can differ from the one it was taken for.
    pub translation: bool,
    /// Bounds of the answer's length compared to the reference (a "Shorter" rewrite allows much less).
    pub min_ratio: f32,
    pub max_ratio: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Reject {
    Empty,
    TooLong,
    TooShort,
    WrongLanguage,
    MissingTerm(String),
    /// A repetition loop, or far longer than the text it answers.
    Degenerate,
    /// A rewrite that must keep the meaning changed it (a noun became singular, content words came or went).
    ChangedMeaning,
}

impl Reject {
    /// A stable code for the UI ("too-long"): what went wrong decides what the message says.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Empty => "rejected-empty",
            Self::TooLong => "rejected-too-long",
            Self::TooShort => "rejected-too-short",
            Self::WrongLanguage => "rejected-wrong-language",
            Self::MissingTerm(_) => "rejected-missing-term",
            Self::Degenerate => "rejected-degenerate",
            Self::ChangedMeaning => "rejected-changed-meaning",
        }
    }
}

/// Texts of fewer words than this are short: a correct answer can be a large multiple of them, and statistics cannot
/// tell their language.
pub const SHORT_WORDS: usize = 8;

/// Extra characters an answer may have beyond the ratio, for texts that rewrite to something longer ("i and me go zoo" is
/// 15 characters, "He and I go to the zoo." is 23). About six words.
const EXTRA_CHARS: f32 = 50.0;

/// Everyday words that belong to one Latin-script language: a word that another of these languages also has ("in", "a",
/// "die", "es", "que") is left out, so a hit speaks for one language only.
const EVERYDAY_WORDS: &[(&str, &str)] = &[
    ("en", "the and you your is are was were will would with for this that have has of to my we they not be can please thank how what at by from but when she he their there which"),
    ("de", "der das und ist nicht ich sie wir ein eine einen mit für auf den dem zu von werde wird dein deine ihr ihre sind bin auch wie danke bitte dir mir bis"),
    ("fr", "le les est je vous nous une des pour avec pas dans votre merci suis sont et au cette vos bonjour très"),
    ("es", "el los las estoy soy usted gracias muy pero cómo qué hola una del al"),
    ("it", "il gli sono che grazie nella della questo anche sei ciao perché è di ho"),
    ("pt", "você não obrigado obrigada também estou sou isso muito olá uma tudo"),
    ("nl", "het een ik niet zijn voor met van bedankt jij ook naar dank je"),
    ("pl", "nie jest się czy dziękuję jestem będę proszę dla twój"),
    ("tr", "bir ve bu için değil teşekkür ben sen çok ederim"),
];

/// How many of `words` are everyday words of the language `lang`.
fn everyday_hits(words: &[String], lang: &str) -> usize {
    let Some((_, list)) = EVERYDAY_WORDS.iter().find(|(l, _)| *l == lang) else { return 0 };
    words.iter().filter(|w| list.split(' ').any(|x| x == w.as_str())).count()
}

/// The other Latin-script language `text` plainly is, when the answer should be in `lang`. This works on short sentences,
/// where statistics cannot tell languages apart: most of a sentence's small words give its language away.
fn other_language(text: &str, lang: &str) -> Option<&'static str> {
    let words = plain_words(text);
    if !EVERYDAY_WORDS.iter().any(|(l, _)| *l == lang) {
        return None;
    }
    let own = everyday_hits(&words, lang);
    EVERYDAY_WORDS
        .iter()
        .filter(|(l, _)| *l != lang)
        .map(|(l, _)| (*l, everyday_hits(&words, l)))
        .filter(|(_, hits)| {
            // Nothing of the wanted language and clearly something of another, or far more of the other one.
            let plainly = *hits >= 2 && *hits * 100 >= words.len() * 30;
            plainly && (own == 0 || (*hits >= 4 && *hits >= own * 3))
        })
        .max_by_key(|(_, hits)| *hits)
        .map(|(l, _)| l)
}

/// Does `text` have more everyday words of `other` than of `lang`? (Enough for a rewrite: one word can tell.)
fn reads_more_like(text: &str, other: &str, lang: &str) -> bool {
    let words = plain_words(text);
    everyday_hits(&words, other) > everyday_hits(&words, lang)
}

fn plain_words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphabetic()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect()
}

fn word_count(text: &str) -> usize {
    text.split_whitespace().count()
}

/// Words a label is made of: what a model puts in front of an answer ("Translation:", "Improved German text:"), in
/// English and in the languages Owl-L translates into. At least one of them must be there ...
const LABEL_WORDS: &[&str] = &[
    // the generic ones
    "translation", "translated", "improved", "polished", "revised", "rewritten", "corrected", "result", "output", "answer",
    "übersetzung", "übersetzt", "traduction", "traducción", "traduzione", "tradução", "vertaling", "tłumaczenie", "çeviri",
    "перевод", "переклад", "překlad", "ترجمة", "الترجمة", "ترجمه", "अनुवाद", "অনুবাদ", "ਅਨੁਵਾਦ",
    // the languages, in English
    "english", "german", "french", "spanish", "italian", "portuguese", "dutch", "polish", "russian", "ukrainian", "czech",
    "turkish", "arabic", "persian", "hebrew", "hindi", "urdu", "bengali", "punjabi", "chinese", "japanese", "korean",
    // ... and in themselves
    "deutsch", "français", "español", "italiano", "português", "nederlands", "polski", "русский", "українська", "čeština",
    "türkçe", "العربية", "فارسی", "עברית", "हिन्दी", "اردو", "বাংলা", "ਪੰਜਾਬੀ",
    // the ways a language is named in a label ("Українською:", "Auf Deutsch:", "Перевод на русский:")
    "englisch", "deutsche", "deutschen", "англійська", "англійською", "українською", "английский", "німецькою", "російською",
];

/// ... and every other word of the label is one of these.
const LABEL_FILLERS: &[&str] = &[
    "the", "a", "here", "here's", "sure", "my", "your", "is", "this", "text", "version", "in", "into", "to", "of", "auf", "ins",
    "die", "der", "das", "hier", "ist", "deine", "la", "le", "voici", "aquí", "está", "ecco", "на", "мовою", "язык", "вот", "ось",
];

/// Languages written without spaces: the whole label.
const LABEL_WHOLE: &[&str] = &["翻訳", "日本語", "日本語訳", "訳", "訳文", "翻译", "译文", "中文", "中文翻译", "번역", "한국어"];

/// Is `label` (what stands before a colon) something a model adds and no part of the text?
fn is_label(label: &str) -> bool {
    let label = label.trim().trim_matches(|c| matches!(c, '*' | '#' | '_' | ' '));
    if label.is_empty() || label.chars().count() > 48 || label.contains(['.', '!', '?', '\n', ',']) {
        return false;
    }
    if LABEL_WHOLE.contains(&label) {
        return true;
    }
    let words: Vec<String> = label
        .split(|c: char| c.is_whitespace() || matches!(c, '(' | ')' | '-' | '*'))
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect();
    !words.is_empty()
        && words.len() <= 5
        && words.iter().any(|w| LABEL_WORDS.contains(&w.as_str()))
        && words.iter().all(|w| LABEL_WORDS.contains(&w.as_str()) || LABEL_FILLERS.contains(&w.as_str()))
}

/// The label in front of `text` and what follows it.
fn split_label(text: &str) -> Option<(&str, &str)> {
    let at = text.find([':', '\u{ff1a}'])?;
    let (label, rest) = text.split_at(at);
    let mut rest = rest.chars();
    rest.next();
    Some((label, rest.as_str()))
}

/// Does the text itself start with "something:" ("Note: ...", "German: ...")? Then a label in the answer may be its
/// translation, and is content.
fn starts_with_a_label(text: &str) -> bool {
    split_label(text.trim_start()).is_some_and(|(label, _)| label.split_whitespace().count() <= 5 && label.chars().count() <= 48 && !label.contains(['.', '!', '?', '\n']))
}

/// Remove a label the model put in front ("Ukrainian: ", "Translation: "). When `source` starts with a label of its own,
/// only a second label in front of the answer's own one is removed.
fn strip_label(answer: &str, source: &str) -> String {
    let Some((label, rest)) = split_label(answer) else { return answer.to_string() };
    let rest = rest.trim_start_matches(['*', '_']).trim();
    if !is_label(label) || rest.is_empty() || (starts_with_a_label(source) && !starts_with_a_label(rest)) {
        return answer.to_string();
    }
    rest.to_string()
}

/// Keep only the text: no reasoning block, code fence, label ("Translation:", "Ukrainian:"), quotes around everything, or
/// trailing notes. With `single_paragraph` only the first paragraph is kept (the sentence being polished is one paragraph).
/// `source` is the text the answer translates or rewrites: what it starts with is never taken for a label of the model.
pub fn clean_output(raw: &str, single_paragraph: bool, source: &str) -> String {
    let mut s = raw.trim().to_string();
    // A reasoning block some models write first.
    if let Some(end) = s.find("</think>") {
        s = s[end + "</think>".len()..].trim().to_string();
    }
    if s.starts_with("```") {
        let inner = s.trim_start_matches('`');
        let inner = inner.split_once('\n').map_or(inner, |(_, rest)| rest);
        s = inner.split("```").next().unwrap_or("").trim().to_string();
    }
    s = strip_label(&s, source);
    if single_paragraph {
        if let Some((first, _)) = s.split_once("\n\n") {
            s = first.trim().to_string();
        }
    }
    // Notes and explanations after the text. The first line is the answer itself, and when the text has lines such as
    // "Note: ..." of its own, their translations are content.
    if !source.lines().any(starts_with_a_label) {
        let kept: Vec<&str> = s
            .lines()
            .enumerate()
            .take_while(|(i, l)| {
                let t = l.trim_start().to_lowercase();
                *i == 0
                    || !(t.starts_with("note:")
                        || t.starts_with("(note")
                        || t.starts_with("explanation")
                        || t.starts_with("changes:")
                        || t.starts_with("*note"))
            })
            .map(|(_, l)| l)
            .collect();
        s = kept.join("\n").trim().to_string();
    }
    // Quotes around the whole answer.
    for (open, close) in [('"', '"'), ('“', '”'), ('«', '»'), ('„', '“'), ('「', '」')]
    {
        let inner_start = open.len_utf8();
        if s.chars().count() > 2
            && s.starts_with(open)
            && s.ends_with(close)
            && s.len() >= inner_start + close.len_utf8()
        {
            let inner = &s[inner_start..s.len() - close.len_utf8()];
            if !inner.contains(open) {
                s = inner.trim().to_string();
                break;
            }
        }
    }
    // A label inside the quotes.
    strip_label(&s, source)
}

/// Does the glossary target appear in the answer, as written or inflected ("Eule" in "Eulen", "Eulen" for "Eule")?
/// A short or non-letter term must appear exactly; a longer one may lose its last letter.
pub fn term_present(output: &str, term: &str) -> bool {
    let out = output.to_lowercase();
    let t = term.trim().to_lowercase();
    if t.is_empty() || out.contains(&t) {
        return true;
    }
    let chars: Vec<char> = t.chars().collect();
    if chars.len() < 5
        || !chars
            .iter()
            .all(|c| c.is_alphabetic() || c.is_whitespace() || *c == '-')
    {
        return false;
    }
    let stem: String = chars[..chars.len() - 1].iter().collect();
    out.contains(&stem)
}

/// 0 to 1: how alike two texts are (edit distance of the lowercased text).
pub fn similarity(a: &str, b: &str) -> f32 {
    let (a, b): (Vec<char>, Vec<char>) = (
        a.to_lowercase().chars().collect(),
        b.to_lowercase().chars().collect(),
    );
    let longest = a.len().max(b.len());
    if longest == 0 {
        return 1.0;
    }
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut cur = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            cur.push(
                (prev[j] + usize::from(ca != cb))
                    .min(prev[j + 1] + 1)
                    .min(cur[j] + 1),
            );
        }
        prev = cur;
    }
    1.0 - prev[b.len()] as f32 / longest as f32
}

fn script_share(text: &str, pred: impl Fn(char) -> bool) -> f32 {
    let letters: Vec<char> = text.chars().filter(|c| c.is_alphabetic()).collect();
    if letters.is_empty() {
        return 0.0;
    }
    letters.iter().filter(|c| pred(**c)).count() as f32 / letters.len() as f32
}

fn is_cjk(c: char) -> bool {
    matches!(c as u32, 0x4E00..=0x9FFF | 0x3400..=0x4DBF | 0x3040..=0x30FF | 0x31F0..=0x31FF | 0xFF66..=0xFF9F)
}

/// Is the text in the language `lang`? Judged by script for non-Latin languages and by a language detector for Latin
/// ones (only a confident "this is another language" is a rejection; short text is not judged).
pub fn is_language(text: &str, lang: &str) -> bool {
    language_ok(text, lang, false)
}

/// `short`: the text is too short for statistics, so a Latin-script answer is accepted for a Latin-script language (the
/// script is still checked, and so is every non-Latin language).
pub fn language_ok(text: &str, lang: &str, short: bool) -> bool {
    match lang {
        "uk" => {
            // Cyrillic, and none of the letters only Russian has (ы э ъ ё): a Russian answer is not Ukrainian.
            script_share(text, |c| matches!(c as u32, 0x0400..=0x052F)) > 0.8
                && !text.chars().any(|c| matches!(c, 'ы' | 'Ы' | 'э' | 'Э' | 'ъ' | 'Ъ' | 'ё' | 'Ё'))
        }
        "ru" => {
            // ... and a Ukrainian answer is not Russian (і ї є ґ).
            script_share(text, |c| matches!(c as u32, 0x0400..=0x052F)) > 0.8
                && text.chars().filter(|c| matches!(c, 'і' | 'І' | 'ї' | 'Ї' | 'є' | 'Є' | 'ґ' | 'Ґ')).count() < 2
        }
        "bg" | "sr" => script_share(text, |c| matches!(c as u32, 0x0400..=0x052F)) > 0.8,
        "zh" => script_share(text, |c| is_cjk(c) && !matches!(c as u32, 0x3040..=0x30FF)) > 0.6,
        "ja" => script_share(text, is_cjk) > 0.6,
        "ko" => {
            script_share(
                text,
                |c| matches!(c as u32, 0xAC00..=0xD7AF | 0x1100..=0x11FF | 0x3130..=0x318F),
            ) > 0.6
        }
        "ar" | "ur" | "fa" => {
            script_share(
                text,
                |c| matches!(c as u32, 0x0600..=0x06FF | 0x0750..=0x077F | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF),
            ) > 0.8
        }
        "hi" | "mr" => script_share(text, |c| matches!(c as u32, 0x0900..=0x097F)) > 0.8,
        "he" => script_share(text, |c| matches!(c as u32, 0x0590..=0x05FF)) > 0.8,
        "el" => script_share(text, |c| matches!(c as u32, 0x0370..=0x03FF)) > 0.8,
        "th" => script_share(text, |c| matches!(c as u32, 0x0E00..=0x0E7F)) > 0.8,
        _ => {
            if script_share(text, |c| {
                c.is_ascii_alphabetic() || ('\u{00C0}'..='\u{024F}').contains(&c)
            }) < 0.85
            {
                return false;
            }
            let Some(want) = latin_lang(lang) else {
                return true;
            };
            if short || text.chars().filter(|c| c.is_alphabetic()).count() < 25 {
                return true;
            }
            match whatlang::detect(text) {
                Some(info) if info.confidence() >= 0.5 && info.lang() != want => false,
                _ => true,
            }
        }
    }
}

fn latin_lang(code: &str) -> Option<whatlang::Lang> {
    use whatlang::Lang::*;
    Some(match code {
        "en" => Eng,
        "de" => Deu,
        "fr" => Fra,
        "es" => Spa,
        "it" => Ita,
        "pt" => Por,
        "nl" => Nld,
        "pl" => Pol,
        "tr" => Tur,
        "cs" => Ces,
        "sv" => Swe,
        "da" => Dan,
        "fi" => Fin,
        "ro" => Ron,
        "hu" => Hun,
        "id" => Ind,
        "vi" => Vie,
        _ => return None,
    })
}

/// Clean and check one answer. `Ok(text)` is safe to show; `Err` means: keep the fast translation.
pub fn check(raw: &str, expect: &Expect, single_paragraph: bool) -> Result<String, Reject> {
    let out = clean_output(raw, single_paragraph, expect.source);
    if out.trim().is_empty() {
        return Err(Reject::Empty);
    }
    let ref_len = expect.reference.chars().count().max(1) as f32;
    let out_len = out.chars().count() as f32;
    if dawn_core::degenerate::find_degeneration(expect.reference, &out).is_some() {
        return Err(Reject::Degenerate);
    }
    // The longest answer: the ratio, or the text plus a few words, whichever is larger (not for "make it shorter").
    let max_len = if expect.max_ratio >= 1.0 {
        (ref_len * expect.max_ratio).max(ref_len + EXTRA_CHARS)
    } else {
        ref_len * expect.max_ratio
    };
    if out_len > max_len {
        return Err(Reject::TooLong);
    }
    // A very short text has no meaningful lower bound.
    if ref_len >= 40.0 && out_len < ref_len * expect.min_ratio {
        return Err(Reject::TooShort);
    }
    let short = word_count(expect.reference) < SHORT_WORDS || word_count(&out) < SHORT_WORDS;
    if !language_ok(&out, expect.lang, short) {
        return Err(Reject::WrongLanguage);
    }
    // Another Latin-script language (English for German). A rewrite of a text that reads like that language is left alone:
    // its language was guessed wrong from a handful of words.
    if let Some(other) = other_language(&out, expect.lang) {
        if expect.translation || !reads_more_like(expect.reference, other, expect.lang) {
            return Err(Reject::WrongLanguage);
        }
    }
    if let Some(missing) = expect.terms.iter().find(|t| !term_present(&out, t)) {
        return Err(Reject::MissingTerm(missing.clone()));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expect<'a>(lang: &'a str, reference: &'a str, terms: &'a [String]) -> Expect<'a> {
        Expect {
            lang,
            source: "",
            reference,
            terms,
            translation: false,
            min_ratio: 0.5,
            max_ratio: 2.0,
        }
    }

    #[test]
    fn a_label_the_model_put_in_front_is_removed() {
        let text = "Thank you for your letter. I will send a report by Friday.";
        for label in [
            "Ukrainian: ", "English: ", "Translation: ", "Übersetzung: ", "Переклад: ", "Перевод: ", "Українською: ",
            "Ukrainian translation: ", "Here is the translation: ", "English (translation): ", "**Translation:** ",
            "Improved English text: ", "Deutsch: ", "العربية: ", "الترجمة: ", "翻訳：", "日本語訳: ", "Translation:\n",
        ] {
            let answer = format!("{label}{text}");
            assert_eq!(clean_output(&answer, true, "Дякую за ваш лист."), text, "{label:?}");
        }
        // Inside quotes, or quotes after it.
        assert_eq!(clean_output("\"Ukrainian: Дякую.\"", true, "Thank you."), "Дякую.");
        assert_eq!(clean_output("Ukrainian: «Дякую.»", true, "Thank you."), "Дякую.");
    }

    #[test]
    fn what_belongs_to_the_text_is_never_taken_for_a_label() {
        // The text starts with a label itself: its translation keeps one, whatever the word.
        for (answer, source) in [
            ("German: the course starts on Monday.", "Deutsch: Der Kurs beginnt am Montag."),
            ("Translation: a difficult art.", "Übersetzen: eine schwierige Kunst."),
            ("The result: we have won.", "Das Ergebnis: Wir haben gewonnen."),
            ("Note: the office is closed.", "Увага: офіс зачинений."),
        ] {
            assert_eq!(clean_output(answer, true, source), answer, "{source}");
        }
        // ... and a second label in front of that one still goes.
        assert_eq!(clean_output("English: Note: the office is closed.", true, "Увага: офіс зачинений."), "Note: the office is closed.");
        // Ordinary sentences with a colon, also with a language or "result" in front of it.
        for answer in [
            "Our results: sales went up.",
            "I speak German: not well, but enough.",
            "He said one thing: go home.",
            "Meeting at 9:00.",
            "English is easy, German: less so.",
            "Warning: hot surface.",
        ] {
            assert_eq!(clean_output(answer, true, "Unsere Zahlen sind gut."), answer);
        }
        // A translated "Note:" is content, on the first line or later, also when the answer is a whole document.
        assert_eq!(clean_output("Note: the office is closed.", true, "Увага: офіс зачинений."), "Note: the office is closed.");
        assert_eq!(clean_output("Agenda.\nNote: bring your badge.", false, "Порядок денний.\nУвага: візьміть перепустку."), "Agenda.\nNote: bring your badge.");
        // Nothing but a label stays as it is (it is then judged like any other answer).
        assert_eq!(clean_output("Ukrainian:", true, "Українська:"), "Ukrainian:");
    }

    #[test]
    fn only_the_text_is_kept() {
        assert_eq!(
            clean_output("Translation: Die Eule schläft.", true, ""),
            "Die Eule schläft."
        );
        assert_eq!(
            clean_output("\"Die Eule schläft.\"", true, ""),
            "Die Eule schläft."
        );
        assert_eq!(
            clean_output("```\nDie Eule schläft.\n```", true, ""),
            "Die Eule schläft."
        );
        assert_eq!(
            clean_output("<think>hmm</think>\nDie Eule schläft.", true, ""),
            "Die Eule schläft."
        );
        assert_eq!(
            clean_output("Die Eule schläft.\n\nNote: I used the formal form.", true, ""),
            "Die Eule schläft."
        );
        assert_eq!(
            clean_output("Die Eule schläft.\nNote: formal.", false, ""),
            "Die Eule schläft."
        );
        assert_eq!(
            clean_output("„Die Eule schläft.“", true, ""),
            "Die Eule schläft."
        );
        // A colon in the sentence itself is not a label.
        assert_eq!(
            clean_output("Achtung: die Eule schläft.", true, ""),
            "Achtung: die Eule schläft."
        );
    }

    #[test]
    fn paragraphs_are_kept_for_documents() {
        assert_eq!(clean_output("Eins.\n\nZwei.", false, ""), "Eins.\n\nZwei.");
    }

    #[test]
    fn empty_too_long_and_too_short_answers_are_rejected() {
        let e = expect("de", "Die Eule schläft am Tag.", &[]);
        assert_eq!(check("  ", &e, true), Err(Reject::Empty));
        assert_eq!(check("Die Eule schläft am Tag und jagt in der Nacht, weil sie ein nachtaktives Tier ist.", &e, true), Err(Reject::TooLong));
        // A tiny text has no lower bound; a longer one does.
        assert!(check("Eule.", &e, true).is_ok());
        let longer = expect(
            "de",
            "Die Eule schläft am Tag und jagt in der Nacht im großen Wald hinter dem Haus.",
            &[],
        );
        assert_eq!(check("Eule.", &longer, true), Err(Reject::TooShort));
        assert_eq!(
            check("Die Eule schläft tagsüber.", &e, true),
            Ok("Die Eule schläft tagsüber.".into())
        );
    }

    #[test]
    fn an_answer_in_the_wrong_language_is_rejected() {
        let e = expect("de", "Die Eule schläft am Tag und jagt nachts.", &[]);
        assert_eq!(
            check(
                "The owl sleeps during the day and hunts at night.",
                &e,
                true
            ),
            Err(Reject::WrongLanguage)
        );
        assert!(check("Die Eule schläft am Tag und jagt in der Nacht.", &e, true).is_ok());
        let ru = expect("ru", "Сова спит днём.", &[]);
        assert_eq!(
            check("Die Eule schläft.", &ru, true),
            Err(Reject::WrongLanguage)
        );
        assert!(check("Сова спит днём.", &ru, true).is_ok());
        let uk = expect("uk", "Сова спить удень.", &[]);
        assert!(check("Сова спить удень, а полює вночі.", &uk, true).is_ok());
        assert_eq!(
            check("Сова спит днём, а охотится ночью.", &uk, true),
            Err(Reject::WrongLanguage)
        );
        assert_eq!(
            check("Сова спит днём, а ночью охотится на мышей.", &ru, true),
            Ok("Сова спит днём, а ночью охотится на мышей.".into())
        );
        assert_eq!(
            check("Сова спить удень і полює вночі, їй подобається ліс.", &ru, true),
            Err(Reject::WrongLanguage)
        );
        let ja = expect("ja", "フクロウは昼間に眠ります。", &[]);
        assert_eq!(
            check("The owl sleeps.", &ja, true),
            Err(Reject::WrongLanguage)
        );
        assert!(check("フクロウは昼は寝ます。", &ja, true).is_ok());
        let zh = expect("zh", "猫头鹰白天睡觉。", &[]);
        assert!(check("猫头鹰白天睡觉。", &zh, true).is_ok());
        let hi = expect("hi", "उल्लू दिन में सोते हैं।", &[]);
        assert!(check("उल्लू दिन में सोता है।", &hi, true).is_ok());
        assert_eq!(
            check("The owls sleep during the day.", &hi, true),
            Err(Reject::WrongLanguage)
        );
    }

    /// A translation into one Latin-script language answered in another one, short sentences included.
    #[test]
    fn a_translation_in_another_latin_script_language_is_rejected() {
        let check_translation = |lang: &str, reference: &str, answer: &str| {
            check(answer, &Expect { lang, source: "", reference, terms: &[], translation: true, min_ratio: 0.4, max_ratio: 2.2 }, true)
        };
        let german = "Vielen Dank für Ihren Brief. Ich werde den Bericht bis Freitag senden.";
        let english = "Thank you for your letter. I will send the report by Friday.";
        let french = "Merci pour votre lettre. Je vais envoyer le rapport avant vendredi.";
        let spanish = "Gracias por su carta. Enviaré el informe antes del viernes.";
        let italian = "Grazie per la lettera. Il rapporto sarà nella tua casella venerdì.";
        for (lang, right) in [("de", german), ("en", english), ("fr", french), ("es", spanish), ("it", italian)] {
            assert_eq!(check_translation(lang, right, right), Ok(right.to_string()), "{lang}");
            for (other, wrong) in [("de", german), ("en", english), ("fr", french), ("es", spanish), ("it", italian)] {
                if other != lang {
                    assert_eq!(check_translation(lang, right, wrong), Err(Reject::WrongLanguage), "{other} for {lang}");
                }
            }
        }
        // One short sentence, and also when the text the length is judged by is the English source itself.
        assert_eq!(check_translation("de", "Thank you for your letter.", "Thank you for your letter."), Err(Reject::WrongLanguage));
        assert_eq!(check_translation("de", "Vielen Dank für Ihren Brief.", "Thank you for your letter."), Err(Reject::WrongLanguage));
        // Names and borrowed words do not make a sentence foreign.
        for answer in ["Ich bin Softwareentwickler bei The Body Shop.", "Hallo, wie geht's dir?", "Das Meeting ist am Freitag."] {
            assert_eq!(check_translation("de", "Ich bin hier.", answer), Ok(answer.to_string()), "{answer}");
        }
    }

    #[test]
    fn a_repetition_loop_is_rejected_before_anything_else() {
        let e = expect(
            "de",
            "Hallo, wie geht's dir? Ich bin Softwareentwickler.",
            &[],
        );
        assert_eq!(
            check(
                &format!("Hallo, wie geht's dir? {}", "n ".repeat(30)),
                &e,
                true
            ),
            Err(Reject::Degenerate)
        );
        assert_eq!(
            check("Ich bin bin bin bin bin Softwareentwickler hier.", &e, true),
            Err(Reject::Degenerate)
        );
        assert!(check("Hallo, wie geht's? Ich bin Softwareentwickler.", &e, true).is_ok());
    }

    #[test]
    fn a_short_text_may_become_much_longer_by_adding_a_few_words() {
        // The reported case: "i and me go zoo" (15 characters) fixed to "He and I go to the zoo." (23).
        let e = Expect {
            source: "",
            lang: "en",
            reference: "i and me go zoo",
            terms: &[],
            translation: false,
            min_ratio: 0.6,
            max_ratio: 1.5,
        };
        assert_eq!(
            check("He and I go to the zoo.", &e, true),
            Ok("He and I go to the zoo.".into())
        );
        assert!(
            check("He and I are going to the big zoo today.", &e, true).is_ok(),
            "six extra words are fine"
        );
        assert!(check("He and I are going to the big zoo today, together with all of our friends and family.", &e, true).is_err(), "far more than a few words");
        // A long text keeps the ratio.
        let long = "I has a dog and a cat and they plays in the garden every day of the week.";
        let e = Expect {
            source: "",
            lang: "en",
            reference: long,
            terms: &[],
            translation: false,
            min_ratio: 0.6,
            max_ratio: 1.5,
        };
        assert_eq!(
            check(&format!("{long} {long} {long}"), &e, true),
            Err(Reject::TooLong),
            "a long text keeps the ratio"
        );
    }

    #[test]
    fn make_it_shorter_never_allows_a_longer_answer_and_tiny_texts_have_no_lower_bound() {
        let shorter = Expect {
            source: "",
            lang: "en",
            reference: "I just wanted to quickly let you know that I cannot come.",
            terms: &[],
            translation: false,
            min_ratio: 0.1,
            max_ratio: 0.95,
        };
        assert_eq!(
            check(
                "I just wanted to quickly let you know that I cannot come today.",
                &shorter,
                true
            ),
            Err(Reject::TooLong)
        );
        let tiny = Expect {
            source: "",
            lang: "en",
            reference: "Hi there you",
            terms: &[],
            translation: false,
            min_ratio: 0.6,
            max_ratio: 1.5,
        };
        assert!(check("Hi.", &tiny, true).is_ok());
    }

    #[test]
    fn a_short_answer_is_not_judged_by_the_language_detector_only_by_its_script() {
        // The language of a short text may itself have been guessed wrong (a "German" label on English words).
        let e = Expect {
            source: "",
            lang: "de",
            reference: "i and me go zoo",
            terms: &[],
            translation: false,
            min_ratio: 0.6,
            max_ratio: 2.0,
        };
        assert!(check("He and I go to the zoo.", &e, true).is_ok());
        // A clear script difference still counts.
        assert_eq!(
            check("Он и я идем в зоопарк.", &e, true),
            Err(Reject::WrongLanguage)
        );
        // A long answer in the wrong language is still found.
        let long = Expect {
            source: "",
            lang: "de",
            reference: "Die Eulen schlafen am Tag und jagen nachts im Wald und in der Scheune.",
            terms: &[],
            translation: false,
            min_ratio: 0.5,
            max_ratio: 2.0,
        };
        assert_eq!(
            check(
                "The owls sleep during the day and hunt at night in the forest and in the barn.",
                &long,
                true
            ),
            Err(Reject::WrongLanguage)
        );
    }

    #[test]
    fn every_rejection_has_its_own_code() {
        let codes: Vec<&str> = [
            Reject::Empty,
            Reject::TooLong,
            Reject::TooShort,
            Reject::WrongLanguage,
            Reject::MissingTerm("x".into()),
            Reject::Degenerate,
            Reject::ChangedMeaning,
        ]
        .iter()
        .map(Reject::code)
        .collect();
        let mut unique = codes.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), codes.len());
        assert!(codes.iter().all(|c| c.starts_with("rejected-")));
    }

    #[test]
    fn short_text_is_not_judged_by_the_detector() {
        let e = expect("de", "Ja.", &[]);
        assert!(check("Ja!", &e, true).is_ok());
    }

    #[test]
    fn a_dropped_glossary_term_is_rejected_but_an_inflected_one_passes() {
        let terms = vec!["Eule".to_string()];
        let e = expect("de", "Die Eulen schlafen am Tag.", &terms);
        assert!(
            check("Die Eulen schlafen tagsüber.", &e, true).is_ok(),
            "plural of the term"
        );
        assert!(check("Die Eule schläft tagsüber.", &e, true).is_ok());
        assert_eq!(
            check("Die Käuze schlafen tagsüber.", &e, true),
            Err(Reject::MissingTerm("Eule".into()))
        );
    }

    #[test]
    fn term_matching_rules() {
        assert!(term_present("Wir sahen zwei Eulen.", "Eule"));
        assert!(term_present("Ich sehe die Eule", "eule"));
        assert!(!term_present("Der Hund bellt", "Katze"));
        // Short terms must match exactly: "Kind" is not found in "Kin".
        assert!(!term_present("Das Kin", "Kind"));
        assert!(term_present("Die Kinder", "Kind"));
        assert!(term_present("プロジェクト", "プロジェクト"));
        assert!(!term_present("プロジェ", "プロジェクト"));
    }
}
