//! Ukrainian with the real packs. They install German and Ukrainian into a throwaway store from the bundled catalog (about
//! 570 MB from the commit-pinned Hugging Face urls, the same code path as the app's "Language packs" page):
//!
//! ```text
//! cargo test -p dawn-translate --test ukrainian -- --ignored --nocapture
//! ```

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, OnceLock};

use dawn_models::{Catalog, InstallOptions, ModelStore};
use dawn_translate::{Ct2Engine, Ct2Options};

fn engine() -> &'static Ct2Engine {
    static ENGINE: OnceLock<Ct2Engine> = OnceLock::new();
    ENGINE.get_or_init(|| {
        let root: PathBuf = std::env::temp_dir().join(format!("dawn-uk-store-{}", std::process::id()));
        let store = ModelStore::new(root);
        let catalog = Arc::new(Catalog::bundled());
        let cancel = AtomicBool::new(false);
        for code in ["de", "uk"] {
            store
                .install_language(&catalog, code, &InstallOptions { proxy: None, cancel: &cancel }, &mut |_| {})
                .unwrap_or_else(|e| panic!("could not install {code}: {e}"));
        }
        Ct2Engine::new(store, catalog, &Ct2Options::default())
    })
}

fn go(text: &str, from: &str, to: &str) -> (String, bool) {
    let out = engine().translate_detailed(text, from, to, &AtomicBool::new(false)).unwrap();
    println!("{from}->{to}: {text:?} => {:?} (pivot: {})", out.text, out.pivoted);
    assert!(!out.text.trim().is_empty());
    assert_ne!(out.text, text);
    (out.text, out.pivoted)
}

/// Cyrillic letters, and none that only Russian has.
fn is_ukrainian_script(text: &str) -> bool {
    let letters: Vec<char> = text.chars().filter(|c| c.is_alphabetic()).collect();
    let cyrillic = letters.iter().filter(|c| ('\u{0400}'..='\u{04FF}').contains(*c)).count();
    cyrillic * 10 >= letters.len() * 8 && !text.chars().any(|c| matches!(c, 'ы' | 'э' | 'ъ' | 'ё' | 'Ы' | 'Э' | 'Ъ' | 'Ё'))
}

#[test]
#[ignore = "downloads the packs from Hugging Face"]
fn english_to_ukrainian_is_direct_and_written_in_ukrainian() {
    let (text, pivoted) = go("Good morning! The meeting starts at nine, please don't be late.", "en", "uk");
    assert!(!pivoted);
    assert!(is_ukrainian_script(&text), "{text}");
    let lower = text.to_lowercase();
    assert!(lower.contains("ранку") && lower.contains("зустріч"), "unexpected Ukrainian: {text}");
}

#[test]
#[ignore = "downloads the packs from Hugging Face"]
fn ukrainian_to_english_is_direct() {
    let (text, pivoted) = go("Дякую за ваш лист. Я надішлю вам звіт до п'ятниці.", "uk", "en");
    assert!(!pivoted);
    let lower = text.to_lowercase();
    assert!(lower.contains("thank") && lower.contains("report") && lower.contains("friday"), "unexpected English: {text}");
}

#[test]
#[ignore = "downloads the packs from Hugging Face"]
fn german_and_ukrainian_go_through_english_both_ways() {
    let (uk, pivoted) = go("Ich schicke Ihnen den Bericht bis Freitag.", "de", "uk");
    assert!(pivoted);
    assert!(is_ukrainian_script(&uk), "{uk}");
    let (de, pivoted) = go("Дякую за ваш лист. Я надішлю вам звіт до п'ятниці.", "uk", "de");
    assert!(pivoted);
    assert!(de.contains("Freitag") || de.contains("Bericht"), "unexpected German: {de}");
}

/// The old one-direction model sometimes answered in Russian; the chosen packs must not.
#[test]
#[ignore = "downloads the packs from Hugging Face"]
fn sentences_that_came_out_russian_with_the_small_model_are_ukrainian_now() {
    for sentence in [
        "He said he would call me back, but he never did.",
        "We have been waiting for the bus for twenty minutes.",
        "The shop closes at eight, so we have to hurry.",
        "Can everyone see my screen?",
    ] {
        engine().clear_cache();
        let (text, _) = go(sentence, "en", "uk");
        assert!(is_ukrainian_script(&text), "{text}");
    }
}

#[test]
#[ignore = "downloads the packs from Hugging Face"]
fn several_sentences_and_lines_keep_their_structure() {
    let (text, _) = go("Good morning.\n\nI live at 5 Main St. It is near the station. See you soon!", "en", "uk");
    assert_eq!(text.lines().count(), 3, "{text:?}");
    assert!(is_ukrainian_script(&text));
}
