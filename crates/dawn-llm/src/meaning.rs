//! Did a polish change what the text says? The other checks ([`crate::validate`]) see length, language and glossary; a
//! sentence such as "Як вам вечірка минулої ночі?" ("How was the party last night?") for "How did you sleep last night?"
//! passes them all.
//!
//! The app translates the fast translation and the polished one back into the source's language with the fast engine and
//! asks [`kept`]: a word of the source that the fast translation still carried but the polished one lost means the polish
//! is not shown. Synonyms are lost words too ("bill" for "invoice"): the fast translation stays then, which did carry it.
//!
//! The source is what counts, not the fast translation. A source word the fast engine only copied through ("softwar
//! devllper" comes out as "Softwar Devllper") is a typo or a word it does not know: a polish may replace it.

/// Languages written without spaces between words: compared by pairs of characters.
const UNSPACED: [&str; 3] = ["ja", "zh", "th"];

/// English words that carry no meaning of their own.
const ENGLISH_STOP: &[&str] = &[
    "the", "and", "but", "for", "with", "from", "are", "was", "were", "been", "being", "does", "did", "have", "has", "had",
    "will", "would", "can", "could", "should", "may", "might", "must", "you", "she", "they", "him", "her", "them", "your",
    "his", "its", "our", "their", "this", "that", "these", "those", "there", "here", "not", "then", "than", "when", "what",
    "who", "how", "why", "which", "about", "into", "over", "out", "very", "just", "also", "please",
];

/// Words that turn a sentence around, whatever they are about ("n't" is read as "not").
const NEGATIONS: [&str; 7] = ["not", "no", "never", "nobody", "nothing", "none", "without"];

const NUMBER_WORDS: [&str; 13] = [
    "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve",
];

/// English forms that a grammar fix swaps for one another.
const FORMS: &[(&str, &str)] = &[
    ("goes", "go"), ("went", "go"), ("gone", "go"), ("going", "go"), ("bought", "buy"), ("buyed", "buy"), ("came", "come"),
    ("saw", "see"), ("seen", "see"), ("took", "take"), ("taken", "take"), ("made", "make"), ("said", "say"), ("got", "get"),
    ("gave", "give"), ("given", "give"), ("ate", "eat"), ("eaten", "eat"), ("ran", "run"), ("wrote", "write"),
    ("written", "write"), ("brought", "bring"), ("thought", "think"), ("told", "tell"), ("sent", "send"), ("paid", "pay"),
    ("found", "find"), ("knew", "know"), ("known", "know"), ("met", "meet"), ("slept", "sleep"), ("lost", "lose"),
    ("men", "man"), ("women", "woman"), ("children", "child"), ("loaf", "loaves"),
];

/// The words of `text` that carry meaning, in the language `lang`.
fn content(text: &str, lang: &str) -> Vec<String> {
    if UNSPACED.contains(&lang) {
        let chars: Vec<char> = text.chars().filter(|c| c.is_alphanumeric()).collect();
        return chars.windows(2).map(|w| w.iter().collect()).collect();
    }
    let english = lang == "en";
    let text = if english { text.replace('%', " percent ").replace("n't", " not").replace("n\u{2019}t", " not") } else { text.to_string() };
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .filter(|w| !(english && NEGATIONS.contains(&w.as_str())))
        .map(|w| FORMS.iter().find(|(form, _)| english && *form == w).map_or(w, |(_, base)| (*base).to_string()))
        .map(|w| match NUMBER_WORDS.iter().position(|n| english && *n == w) {
            Some(n) => n.to_string(),
            None => w,
        })
        .filter(|w| {
            let n = w.chars().count();
            w.chars().any(char::is_numeric) || if english { n >= 3 && !ENGLISH_STOP.contains(&w.as_str()) } else { n >= 4 }
        })
        .collect()
}

/// The letters of `text` in runs, lowercased (the words as written).
fn words(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase)
}

/// Words of `source` that the fast translation carried over, and so did not understand. A capitalised one may be a name,
/// which a polish has to keep: it is excused only when the polished one has a word close to it ("Devloper", "developer").
/// When a sentence has such a word, one the engine spelled its own way counts too ("becuase" as "Bekuase"), if it also
/// comes back exactly as typed.
fn copied_through(lang: &str, source: &str, draft: &str, draft_back: &str, polished_back: &str, word: &str) -> bool {
    if UNSPACED.contains(&lang) || word.chars().any(char::is_numeric) {
        return false;
    }
    let close = |a: &str, b: &str| crate::validate::similarity(a, b) >= 0.7;
    let lowercase_in_source = |w: &str| !source.split(|c: char| !c.is_alphanumeric()).any(|s| s.to_lowercase() == w && s.starts_with(char::is_uppercase));
    let copied = words(draft).any(|w| w == word) || {
        let has_copies = words(source).any(|s| s.chars().count() >= 3 && lowercase_in_source(&s) && words(draft).any(|w| w == s));
        has_copies && words(draft).any(|w| close(&w, word)) && words(draft_back).any(|w| w == word)
    };
    copied && (lowercase_in_source(word) || words(polished_back).any(|w| w != word && close(&w, word)))
}

/// The same word, give or take an ending ("meeting" and "meet", "Treffen" and "Treffens").
fn like(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    if a.chars().any(char::is_numeric) || b.chars().any(char::is_numeric) {
        return false;
    }
    let shared = a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count();
    shared >= 4 || (shared >= 3 && a.chars().count().max(b.chars().count()) <= 5)
}

/// Is everything of `source` (in the language `lang`) that the fast translation carried also in the polished one?
/// `draft` is the fast translation; `draft_back` and `polished_back` are it and the polished one translated back into `lang`.
pub fn kept(lang: &str, source: &str, draft: &str, draft_back: &str, polished_back: &str) -> bool {
    let source_text = source;
    let draft_text = draft;
    let (source, draft, polished) = (content(source, lang), content(draft_back, lang), content(polished_back, lang));
    let has = |list: &[String], w: &str| list.iter().any(|x| if UNSPACED.contains(&lang) { x == w } else { like(w, x) });
    let lost = source
        .iter()
        .filter(|w| has(&draft, w) && !has(&polished, w))
        .filter(|w| !copied_through(lang, source_text, draft_text, draft_back, polished_back, w))
        .count();
    // Character pairs break at every small change: a few may go.
    let allowed = if UNSPACED.contains(&lang) { source.len() / 6 } else { 0 };
    // A sentence that was negative stays negative, and the other way round.
    let negated = |text: &str| {
        let text = text.to_lowercase().replace("n't", " not").replace("n\u{2019}t", " not");
        text.split(|c: char| !c.is_alphabetic()).any(|w| NEGATIONS.contains(&w))
    };
    let turned = lang == "en" && negated(draft_back) == negated(source_text) && negated(polished_back) != negated(source_text);
    lost <= allowed && !turned
}

#[cfg(test)]
mod tests {
    use super::*;

    const SLEEP: &str = "Good morning! How did you sleep last night?";

    #[test]
    fn a_polish_that_asks_about_a_party_instead_of_sleep_is_not_kept() {
        let draft = "Good morning, how did you sleep last night?";
        // "Добрий ранок! Як вам вечірка минулої ночі?" translated back.
        assert!(!kept("en", SLEEP, "-", draft, "Good morning! How did you like the party last night?"));
        assert!(kept("en", SLEEP, "-", draft, "Good morning! How did you manage to sleep last night?"));
    }

    #[test]
    fn changed_things_numbers_and_days_are_not_kept() {
        let owls = "The owls sleep during the day and hunt at night.";
        assert!(!kept("en", owls, "-", "The owls sleep by day and hunt at night.", "The vultures sleep during the day and hunt at night."));
        let days = "The museum is closed on Mondays and public holidays.";
        assert!(!kept("en", days, "-", "The museum is closed on Mondays and holidays.", "The museum is closed on Tuesdays and holidays."));
        let time = "I have been learning your language for three months.";
        assert!(!kept("en", time, "-", "I've been learning your language for three months.", "I've been learning your language for three years."));
        assert!(kept("en", time, "-", "I've been learning your language for three months.", "For 3 months I have been learning your language."));
        assert!(!kept("de", "Ich schicke den Bericht bis Freitag.", "-", "Ich schicke den Bericht bis Freitag.", "Ich schicke den Vertrag bis Freitag."));
    }

    #[test]
    fn little_words_may_change() {
        let said = "Could you tell me how to get to the station?";
        assert!(kept("en", said, "-", said, "Can you tell me how to get to the station?"));
        let nurse = "She has been working as a nurse here.";
        assert!(kept("en", nurse, "-", nurse, "She is working as a nurse here."));
    }

    #[test]
    fn a_dropped_or_added_not_is_not_kept() {
        let said = "Your application was not successful.";
        assert!(!kept("en", said, "-", "Your application was not successful.", "Your application was successful."));
        assert!(kept("en", said, "-", "Your application wasn't successful.", "Your application was not successful."));
        let yes = "Your application was successful.";
        assert!(!kept("en", yes, "-", yes, "Your application was never successful."));
    }

    #[test]
    fn a_polish_that_fixes_typos_the_fast_translation_copied_is_kept() {
        let source = "hi how are you ? i m softwar devllper";
        let draft = "Hallo, wie geht's dir? Ich bin Softwar Devllper";
        let draft_back = "Hi, how are you? I am Softwar Devllper";
        assert!(kept("en", source, draft, draft_back, "Hi, how are you? I am a software developer."));
        let source = "im ali and i work as softwar devloper";
        let draft = "im ali und ich arbeite als Softwar-Devloper";
        assert!(kept("en", source, draft, "im ali and I work as a Softwar-Devloper", "I'm Ali and I work as a software developer."));
        // Also when the typo was typed with a capital.
        assert!(kept("en", "I am a Devloper.", "Ich bin Devloper.", "I am Devloper.", "I am a developer."));
        // A typo the engine spelled its own way, in a sentence with a copied one.
        let source = "I can't attned the confrence becuase I am sik";
        let draft = "Ich kann nicht die Bekuase der Br\u{fc}der angreifen, ich bin sik";
        assert!(kept("en", source, draft, "I can't attack the becuase of my brothers, I'm sik", "I can't attend the conference because I sik"));
        // A name is copied too, and has to stay.
        assert!(!kept("en", "I am meeting Kerstin today.", "Ich treffe heute Kerstin.", "I'm meeting Kerstin today.", "I'm meeting Christina today."));
    }

    #[test]
    fn a_polish_that_fixes_the_grammar_is_kept() {
        let source = "Yesterday me and him goes to the shop and buyed two loaf of bread.";
        let back = "Yesterday, me and him goes to the shop and buyed two loaves of bread.";
        assert!(kept("en", source, "-", back, "Yesterday he and I went to the shop and bought two loaves of bread."));
        assert!(!kept("en", source, "-", back, "Yesterday he and I went to the school and bought two loaves of bread."));
    }

    #[test]
    fn what_the_fast_translation_had_already_lost_does_not_count() {
        // A garbled draft: the polish may say anything about the words it never had.
        assert!(kept("en", "Please send me the invoice.", "-", "Please send me the in voice thing.", "Please send me the bill."));
        assert!(kept("en", "The profits rose by twelve percent.", "-", "The profits rose by 12%.", "Profits rose by 12 percent."));
    }

    #[test]
    fn languages_without_spaces_are_compared_by_pairs_of_characters() {
        let said = "会議は木曜日の午後に移動しました。";
        assert!(kept("ja", said, "-", said, "会議は木曜日の午後に移動されました。"));
        assert!(!kept("ja", said, "-", said, "会議は金曜日の朝に中止しました。"));
    }
}
