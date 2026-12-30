//! Documents translated with the real engine and the German pack that is already installed:
//!
//! ```text
//! cargo test -p dawn-docs --test with_models -- --ignored --nocapture
//! ```

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use dawn_docs::{translate_document, DocError, Translator};
use dawn_models::{Catalog, ModelStore};
use dawn_translate::{Ct2Engine, Ct2Options, Glossary, GlossaryEntry};

struct Engine(Ct2Engine);

impl Translator for Engine {
    fn translate(&mut self, texts: &[String]) -> Result<Vec<String>, DocError> {
        texts
            .iter()
            .map(|t| {
                self.0
                    .translate_detailed(t, "en", "de", &AtomicBool::new(false))
                    .map(|r| r.text)
                    .map_err(|e| DocError::Translate(e.to_string()))
            })
            .collect()
    }
}

fn engine() -> Engine {
    let store = ModelStore::open_default();
    let catalog = Arc::new(Catalog::bundled());
    assert!(
        store.is_language_installed(&catalog, "de"),
        "install German first"
    );
    Engine(Ct2Engine::new(store, catalog, &Ct2Options::default()))
}

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dawn-docs-it-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn make_zip(path: &Path, parts: &[(&str, &str)]) {
    let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    for (name, data) in parts {
        zip.start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(data.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
}

fn part(path: &Path, name: &str) -> String {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
    let mut s = String::new();
    zip.by_name(name).unwrap().read_to_string(&mut s).unwrap();
    s
}

const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

fn docx(path: &Path) {
    let paragraphs = [
        r#"<w:p><w:r><w:t xml:space="preserve">Please read the </w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t>user manual</w:t></w:r><w:r><w:t xml:space="preserve"> before you start the machine.</w:t></w:r></w:p>"#,
        r#"<w:p><w:r><w:t xml:space="preserve">The </w:t></w:r><w:r><w:rPr><w:i/></w:rPr><w:t>quick</w:t></w:r><w:r><w:t xml:space="preserve"> brown fox jumps over the </w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t>lazy dog</w:t></w:r><w:r><w:t>.</w:t></w:r></w:p>"#,
        r#"<w:p><w:r><w:t>We offer free shipping on all orders over 50 euros.</w:t></w:r></w:p>"#,
        r#"<w:tbl><w:tr><w:tc><w:p><w:r><w:t>Product</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>Price</w:t></w:r></w:p></w:tc></w:tr><w:tr><w:tc><w:p><w:r><w:t>The owl sleeps.</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>12.50</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#,
    ];
    let document = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="{W}"><w:body>{}</w:body></w:document>"#,
        paragraphs.concat()
    );
    make_zip(
        path,
        &[
            (
                "[Content_Types].xml",
                r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"/>"#,
            ),
            ("word/document.xml", &document),
        ],
    );
}

#[test]
#[ignore = "needs the German pack"]
fn docx_translates_and_keeps_bold_and_italic_runs() {
    let dir = temp("docx");
    let (input, output) = (dir.join("a.docx"), dir.join("a (DE).docx"));
    docx(&input);
    let report = translate_document(&input, &output, &mut engine(), &mut |_| {}).unwrap();
    let xml = part(&output, "word/document.xml");
    println!("{report:?}\n{xml}");
    // The result is a well-formed document that still has its bold and italic runs and no marker leaks.
    assert!(
        !xml.contains("{1}") && !xml.contains("{/"),
        "markers must not leak"
    );
    assert_eq!(xml.matches("<w:b/>").count(), 2);
    assert_eq!(xml.matches("<w:i/>").count(), 1);
    assert!(
        xml.contains("Bedienungsanleitung")
            || xml.contains("Handbuch")
            || xml.contains("Benutzerhandbuch"),
        "{xml}"
    );
    assert!(xml.contains("12.50"), "numbers are untouched");
}

#[test]
#[ignore = "needs the German pack"]
fn glossary_terms_appear_in_a_translated_docx() {
    let dir = temp("glossary");
    let (input, output) = (dir.join("a.docx"), dir.join("a (DE).docx"));
    docx(&input);
    let mut eng = engine();
    let mut g = Glossary::default();
    g.entries = vec![GlossaryEntry {
        id: 1,
        from: "en".into(),
        to: "de".into(),
        source: "owl".into(),
        target: "Eule".into(),
        match_case: false,
        whole_word: true,
        enabled: true,
    }];
    eng.0.set_glossary(g);
    translate_document(&input, &output, &mut eng, &mut |_| {}).unwrap();
    let xml = part(&output, "word/document.xml");
    assert!(xml.contains("Eule"), "{xml}");
}

#[test]
#[ignore = "needs the German pack"]
fn pptx_and_xlsx_translate_and_stay_valid() {
    let dir = temp("office");
    let pptx = dir.join("deck.pptx");
    make_zip(
        &pptx,
        &[
            ("ppt/presentation.xml", "<p:presentation xmlns:p=\"p\"/>"),
            ("ppt/slides/slide1.xml", "<p:sld xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\" xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\"><a:p><a:r><a:t>Welcome to our quarterly meeting</a:t></a:r></a:p><a:p><a:r><a:t>Sales grew by 12 percent</a:t></a:r></a:p></p:sld>"),
        ],
    );
    let out = dir.join("deck (DE).pptx");
    translate_document(&pptx, &out, &mut engine(), &mut |_| {}).unwrap();
    let slide = part(&out, "ppt/slides/slide1.xml");
    println!("{slide}");
    assert!(slide.contains("Willkommen"), "{slide}");

    let xlsx = dir.join("book.xlsx");
    make_zip(
        &xlsx,
        &[
            ("xl/workbook.xml", "<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"/>"),
            ("xl/sharedStrings.xml", "<sst xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><si><t>Total amount</t></si><si><t>Customer name</t></si></sst>"),
            ("xl/worksheets/sheet1.xml", "<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData><row><c t=\"s\"><v>0</v></c><c><f>SUM(B2:B9)</f><v>10</v></c></row></sheetData></worksheet>"),
        ],
    );
    let out = dir.join("book (DE).xlsx");
    translate_document(&xlsx, &out, &mut engine(), &mut |_| {}).unwrap();
    let shared = part(&out, "xl/sharedStrings.xml");
    println!("{shared}");
    assert!(!shared.contains("Total amount"));
    assert!(part(&out, "xl/worksheets/sheet1.xml").contains("<f>SUM(B2:B9)</f><v>10</v>"));
}

/// A workbook written by ClosedXML / the .NET OpenXML SDK: every element prefixed `x:`, an empty shared
/// string table, text cells as `t="str"` with a `<x:v>` value (the file that came back unchanged in v0.2.0).
#[test]
#[ignore = "needs the German pack"]
fn a_closedxml_style_workbook_is_translated() {
    let dir = temp("closedxml");
    let ns = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    let shared = format!(r#"<x:sst xmlns:x="{ns}" count="0" uniqueCount="0" />"#);
    let sheet = format!(
        r#"<x:worksheet xmlns:x="{ns}"><x:sheetData><x:row r="1"><x:c r="A1" t="str"><x:v>Customer name</x:v></x:c><x:c r="B1" t="str"><x:v>Delivery date</x:v></x:c></x:row><x:row r="2"><x:c r="A2" t="str"><x:v>Please check the order before shipping.</x:v></x:c><x:c r="B2"><x:v>45000</x:v></x:c><x:c r="C2" t="str"><x:f>A2&amp;"!"</x:f><x:v>Please check the order before shipping.!</x:v></x:c></x:row></x:sheetData></x:worksheet>"#
    );
    let (input, output) = (dir.join("clxml.xlsx"), dir.join("clxml (DE).xlsx"));
    make_zip(
        &input,
        &[
            (
                "xl/workbook.xml",
                &format!(r#"<x:workbook xmlns:x="{ns}"/>"#),
            ),
            ("xl/sharedStrings.xml", &shared),
            ("xl/worksheets/sheet1.xml", &sheet),
        ],
    );
    let report = translate_document(&input, &output, &mut engine(), &mut |_| {}).unwrap();
    let out = part(&output, "xl/worksheets/sheet1.xml");
    println!("{report:?}\n{out}");
    assert!(
        !out.contains("Customer name")
            && !out.contains(">Delivery date<")
            && !out.contains("Please check the order before shipping.</x:v></x:c><x:c r=\"B2\""),
        "text cells are translated: {out}"
    );
    assert!(out.contains("<x:v>45000</x:v>"), "numbers stay");
    assert!(
        out.contains(r#"<x:f>A2&amp;"!"</x:f><x:v>Please check the order before shipping.!</x:v>"#),
        "a formula result stays"
    );
    assert_ne!(
        std::fs::read(&input).unwrap(),
        std::fs::read(&output).unwrap(),
        "the file must not come back unchanged"
    );
}

// --- Translate and edit -------------------------------------------------------------------------------------------

/// Open a generated file as the editor does, translate it with the real model, edit two segments, save, open the
/// result again and check that the edits are in and everything the user did not touch is as translated.
fn edit_round_trip(input: &Path, output: &Path, first: &str, second: &str) {
    let session = dawn_docs::Session::open(input).unwrap();
    let mut translations = session.translate(&mut engine(), &mut |_| {}).unwrap();
    assert!(session.units.len() >= 2, "{:?}", session.units);
    let (untouched_before, last) = (translations[1].clone(), session.units.len() - 1);
    translations[0] = first.to_string();
    translations[last] = second.to_string();
    let report = session.save(&translations, output).unwrap();
    println!("{report:?}");
    let reopened = dawn_docs::Session::open(output).unwrap();
    assert_eq!(reopened.units[0], first);
    assert_eq!(reopened.units[last], second);
    if last > 1 {
        // A translation whose markers the model damaged is written proportionally, so compare the words, not the markers.
        let plain = |t: &str| -> String {
            t.replace("{/", "{")
                .split('{')
                .map(|piece| {
                    piece
                        .trim_start_matches(|c: char| c.is_ascii_digit())
                        .trim_start_matches('}')
                })
                .collect()
        };
        assert_eq!(
            plain(&reopened.units[1])
                .split_whitespace()
                .collect::<Vec<_>>(),
            plain(&untouched_before)
                .split_whitespace()
                .collect::<Vec<_>>(),
            "a segment the user did not edit keeps its translation"
        );
    }
    // The original is untouched.
    assert_eq!(
        dawn_docs::Session::open(input).unwrap().units,
        session.units
    );
}

#[test]
#[ignore = "needs the German pack"]
fn translate_and_edit_a_docx_keeps_two_edits() {
    let dir = temp("edit-docx");
    let (input, output) = (dir.join("a.docx"), dir.join("a (DE).docx"));
    docx(&input);
    // The first paragraph has a bold stretch: its edit keeps the markers, and the bold run holds the bold word.
    edit_round_trip(
        &input,
        &output,
        "{1}Bitte lesen Sie {/1}{2}unbedingt{/2}{3} die Anleitung.{/3}",
        "Die Eule schl\u{e4}ft tief.",
    );
    let xml = part(&output, "word/document.xml");
    assert!(
        xml.contains("<w:rPr><w:b/></w:rPr><w:t>unbedingt</w:t>"),
        "{xml}"
    );
    assert!(xml.contains("12.50"), "numbers are untouched");
}

fn pptx(path: &Path) {
    let a = "http://schemas.openxmlformats.org/drawingml/2006/main";
    let slide = |texts: &[&str]| {
        let paras: String = texts
            .iter()
            .map(|t| format!("<a:p><a:r><a:t>{t}</a:t></a:r></a:p>"))
            .collect();
        format!(
            r#"<p:sld xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="{a}"><p:cSld><p:spTree><p:sp><p:txBody>{paras}</p:txBody></p:sp></p:spTree></p:cSld></p:sld>"#
        )
    };
    make_zip(
        path,
        &[
            (
                "[Content_Types].xml",
                r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"/>"#,
            ),
            (
                "ppt/presentation.xml",
                r#"<p:presentation xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"/>"#,
            ),
            (
                "ppt/slides/slide1.xml",
                &slide(&["Welcome to our company", "We build good machines."]),
            ),
            (
                "ppt/slides/slide2.xml",
                &slide(&["Thank you for your attention."]),
            ),
        ],
    );
}

#[test]
#[ignore = "needs the German pack"]
fn translate_and_edit_a_pptx_keeps_two_edits() {
    let dir = temp("edit-pptx");
    let (input, output) = (dir.join("a.pptx"), dir.join("a (DE).pptx"));
    pptx(&input);
    edit_round_trip(
        &input,
        &output,
        "Herzlich willkommen bei uns",
        "Danke f\u{fc}r Ihre Aufmerksamkeit!",
    );
    assert!(part(&output, "ppt/slides/slide2.xml").contains("Danke f\u{fc}r Ihre Aufmerksamkeit!"));
}

fn xlsx(path: &Path) {
    let ns = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    make_zip(
        path,
        &[
            (
                "[Content_Types].xml",
                r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"/>"#,
            ),
            ("xl/workbook.xml", &format!(r#"<workbook xmlns="{ns}"/>"#)),
            (
                "xl/sharedStrings.xml",
                &format!(
                    r#"<sst xmlns="{ns}"><si><t>Total price</t></si><si><t>Delivery is free of charge.</t></si><si><t>Thank you for your order.</t></si></sst>"#
                ),
            ),
            (
                "xl/worksheets/sheet1.xml",
                &format!(
                    r#"<worksheet xmlns="{ns}"><sheetData><row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1"><v>12.5</v></c></row></sheetData></worksheet>"#
                ),
            ),
        ],
    );
}

#[test]
#[ignore = "needs the German pack"]
fn translate_and_edit_an_xlsx_keeps_two_edits() {
    let dir = temp("edit-xlsx");
    let (input, output) = (dir.join("a.xlsx"), dir.join("a (DE).xlsx"));
    xlsx(&input);
    edit_round_trip(
        &input,
        &output,
        "Gesamtbetrag",
        "Vielen Dank f\u{fc}r Ihre Bestellung.",
    );
    let xml = part(&output, "xl/worksheets/sheet1.xml");
    assert!(xml.contains("12.5"), "numbers are untouched: {xml}");
}
