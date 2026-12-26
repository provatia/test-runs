//! The documents of score reports read back as a PDF reader reads them:
//! the text of each structure element in the order of the structure tree,
//! the text of a marked-content sequence being its replacement text where
//! it has one (ISO 32000-1, 14.9.4), and otherwise its glyphs through the
//! `ToUnicode` map of their font (9.10.3). They draw with the fonts that
//! `fonts/fetch-fonts.sh` fetches.

use std::collections::HashMap;

use hayro_syntax::Pdf;
use hayro_syntax::content::ops::TypedInstruction;
use hayro_syntax::object::{Dict, Name, Object, Stream};
use qrcode::{Color, EcLevel, QrCode};
use serde_json::json;
use time::OffsetDateTime;
use uuid::Uuid;

use super::fonts::FONT_FILES;
use super::request::{DocumentRequest, Printed, ReportLanguage, time_zone};
use super::{
    MARGIN, PAGE_HEIGHT, QR_SIDE, QUIET_ZONE, Report, ReportFonts, bottom, laid_out, render,
    squares_of,
};
use crate::results::candidate::{CandidateOutcome, MAX_OUTCOMES_READ};
use crate::score_reports::Held;

/// The directory the fonts are fetched to.
const FONTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/fonts/fetched");

/// The address of the lookup page of the report of these tests.
const PAGE: &str = "https://ujian.example.org/reports/7K3M9QX2T4HW8RNC";

/// The address of the report keys of its organisation.
const KEYS: &str = "https://ujian.example.org/v1/report-keys/org_0190a7e2a1b47c3d8e9f0a1b2c3d4e5f";

/// What a document prints in `language`, in the time zone a browser names
/// `zone`, of a report issued a minute after its attempt completed.
fn printed_in(language: ReportLanguage, zone: &str) -> Printed {
    let (time_zone, zone) = time_zone(&json!(zone)).expect(zone);
    let request = DocumentRequest {
        language,
        time_zone,
        zone,
    };
    let completed_at = held().completed_at;
    request.printed(completed_at, completed_at + time::Duration::MINUTE)
}

/// What a document prints in Indonesian, in the time zone `Asia/Jakarta`.
fn indonesian() -> Printed {
    printed_in(ReportLanguage::Indonesian, "Asia/Jakarta")
}

/// A report of an examination with a Japanese title, of a candidate with
/// a Korean name, issued by an organisation with an Arabic name.
fn held() -> Held {
    Held {
        organization_name: "مدرسة النور الدولية".to_owned(),
        examination: Uuid::nil().into(),
        examination_title: "日本語能力試験 模擬試験 第3回".to_owned(),
        name: "김민준".to_owned(),
        reference: "2027-0042".to_owned(),
        entry_number: 4817,
        // 2027-03-14T17:30:00Z.
        completed_at: OffsetDateTime::from_unix_timestamp(1_805_045_400).expect("a time"),
        outcomes: vec![
            CandidateOutcome {
                identifier: "SCORE".to_owned(),
                label: Some("Total".to_owned()),
                value: Some(json!({ "base": { "float": 1234.5 } })),
                maximum: Some(1500.0),
            },
            CandidateOutcome {
                identifier: "PASS".to_owned(),
                label: None,
                value: Some(json!({ "base": { "boolean": true } })),
                maximum: None,
            },
        ],
    }
}

/// The document of `held`, its QR code holding its statement where
/// `statement_in_qr_code` says so.
async fn rendered(held: &Held, statement_in_qr_code: bool) -> Vec<u8> {
    let fonts = ReportFonts::read(FONTS.as_ref())
        .await
        .unwrap_or_else(|error| panic!("{error}"));
    let qr_code = if statement_in_qr_code {
        format!("{PAGE}#eyJhbGciOiJFZERTQSJ9.e30.c2lnbmF0dXJl")
    } else {
        PAGE.to_owned()
    };
    let report = Report {
        number: "7K3M9QX2T4HW8RNC",
        held,
        page: PAGE,
        keys: KEYS,
        qr_code: &qr_code,
        statement_in_qr_code,
    };
    render(&fonts, &report, &indonesian()).expect("the document is written")
}

/// platform/score-reports#Report downloaded
/// platform/score-reports#Report read by a screen reader
#[tokio::test]
async fn a_report_in_three_scripts_is_one_tagged_a4_page_whose_text_is_read_in_order() {
    let pdf = rendered(&held(), true).await;

    let read = Read::of(&pdf);
    assert_eq!(read.pages, 1);
    assert_eq!(read.media_box, [0.0, 0.0, 595.28, 841.89]);
    assert_eq!(read.language.as_deref(), Some("id"));
    assert!(read.is_marked);
    let unknown = Some(String::new());
    let expected: Vec<(&str, Option<String>, String)> = vec![
        ("H1", None, "Laporan skor".to_owned()),
        ("P", None, "Nomor laporan: 7K3M 9QX2 T4HW 8RNC".to_owned()),
        ("TH", None, "Diterbitkan oleh".to_owned()),
        ("TD", unknown.clone(), "مدرسة النور الدولية".to_owned()),
        ("TH", None, "Ujian".to_owned()),
        ("TD", unknown.clone(), "日本語能力試験 模擬試験 第3回".to_owned()),
        ("TH", None, "Nama".to_owned()),
        ("TD", unknown.clone(), "김민준".to_owned()),
        ("TH", None, "Nomor pendaftaran".to_owned()),
        ("TD", unknown.clone(), "2027-0042".to_owned()),
        ("TH", None, "Nomor ujian".to_owned()),
        ("TD", None, "4817".to_owned()),
        ("TH", None, "Selesai pada".to_owned()),
        ("TD", None, "15 Maret 2027 (Asia/Jakarta)".to_owned()),
        ("H2", None, "Skor".to_owned()),
        ("TH", unknown.clone(), "Total".to_owned()),
        ("TD", None, "1.234,5 dari 1.500".to_owned()),
        ("TH", None, "Lulus".to_owned()),
        ("TD", None, "Ya".to_owned()),
        (
            "P",
            None,
            "Diterbitkan pada: 15 Maret 2027 pukul 00.31 (Asia/Jakarta)".to_owned(),
        ),
        ("Figure", None, String::new()),
        (
            "P",
            None,
            "Kode QR-nya memuat pernyataan bertanda tangan atas isinya, yang dapat diverifikasi tanpa koneksi atau di halamannya."
                .to_owned(),
        ),
        ("P", None, format!("Halaman laporan: {PAGE}")),
        ("P", None, format!("Kunci yang memverifikasinya: {KEYS}")),
    ];
    let elements: Vec<(&str, Option<String>, String)> = read
        .elements
        .iter()
        .map(|element| {
            (
                element.kind.as_str(),
                element.language.clone(),
                element.text.clone(),
            )
        })
        .collect();
    assert_eq!(elements, expected);
    let figure = read
        .elements
        .iter()
        .find(|element| element.kind == "Figure")
        .expect("a figure");
    assert_eq!(figure.alt.as_deref(), Some("Kode QR laporan ini"));

    // Each script's font, embedded as a subset of the glyphs drawn.
    assert_eq!(read.fonts.len(), FONT_FILES.len(), "{:?}", read.fonts);
    for file in FONT_FILES {
        let name = file.split('.').next().expect("a name");
        let (embedded, bytes) = read
            .fonts
            .iter()
            // A composite font's name ends with its encoding's (9.7.6.1).
            .find(|(embedded, _)| {
                embedded
                    .split_once('+')
                    .is_some_and(|(_, font)| font == name || font.starts_with(&format!("{name}-")))
            })
            .unwrap_or_else(|| panic!("{name} is not embedded: {:?}", read.fonts));
        let tag = embedded.split('+').next().expect("a tag");
        assert!(
            tag.len() == 6 && tag.bytes().all(|byte| byte.is_ascii_uppercase()),
            "{embedded} is named as a subset (14.6.5)"
        );
        let size = std::fs::metadata(format!("{FONTS}/{file}"))
            .expect("the font")
            .len();
        assert!(
            (1..size / 20).contains(&(*bytes as u64)),
            "{name} embeds {bytes} bytes of {size}"
        );
    }
}

/// platform/score-reports#Statement too long for a QR code
#[tokio::test]
async fn a_report_whose_qr_code_holds_no_statement_says_it_is_verified_on_its_page() {
    let pdf = rendered(&held(), false).await;

    let texts: Vec<String> = Read::of(&pdf)
        .elements
        .into_iter()
        .map(|element| element.text)
        .collect();
    assert!(texts.contains(
        &"Laporan ini diverifikasi di halamannya, yang dibuka oleh kode QR-nya.".to_owned()
    ));
    assert!(!texts.iter().any(|text| text.starts_with("Kode QR-nya")));
}

/// platform/score-reports#Report downloaded
#[tokio::test]
async fn a_report_of_the_longest_values_is_set_smaller_to_end_within_its_one_page() {
    let longest = |words: &str, characters: usize| -> String {
        words.repeat(characters).chars().take(characters).collect()
    };
    let mut held = held();
    held.organization_name = longest("Lembaga Pendidikan dan Pelatihan ", 255);
    held.examination_title = longest("日本語能力試験 模擬試験 ", 255);
    held.name = longest("Wiwik Wulandari ", 255);
    held.outcomes = (0..MAX_OUTCOMES_READ)
        .map(|index| CandidateOutcome {
            identifier: format!("PART_{index}"),
            // The label of the total, and the titles of the sections.
            label: Some(longest(
                "Bagian yang panjang ",
                if index == 0 { 100 } else { 200 },
            )),
            value: Some(json!({ "base": { "float": 1_234_567.891 } })),
            maximum: Some(1_234_567.0),
        })
        .collect();
    let fonts = ReportFonts::read(FONTS.as_ref())
        .await
        .unwrap_or_else(|error| panic!("{error}"));
    let report = Report {
        number: "7K3M9QX2T4HW8RNC",
        held: &held,
        page: PAGE,
        keys: KEYS,
        qr_code: PAGE,
        statement_in_qr_code: true,
    };

    for language in ReportLanguage::ALL {
        let request = printed_in(language, "Asia/Jakarta");
        let bottom = bottom(&laid_out(&fonts, &report, &request));
        assert!(
            (MARGIN..=PAGE_HEIGHT - MARGIN).contains(&bottom),
            "{language}: {bottom}"
        );
    }
}

/// Twenty sections titled in as many wide characters as a title may have.
#[tokio::test]
async fn a_report_of_twenty_long_titles_of_wide_characters_ends_within_its_one_page() {
    let wide = |characters: usize| "日本語能力試験".chars().cycle().take(characters).collect();
    let mut held = held();
    held.organization_name = wide(200);
    held.examination_title = wide(200);
    held.name = wide(200);
    held.outcomes = (0..MAX_OUTCOMES_READ)
        .map(|index| CandidateOutcome {
            identifier: format!("PART_{index}"),
            label: Some(wide(200)),
            value: Some(json!({ "base": { "float": 1_234_567.891 } })),
            maximum: Some(1_234_567.0),
        })
        .collect();
    let fonts = ReportFonts::read(FONTS.as_ref())
        .await
        .unwrap_or_else(|error| panic!("{error}"));
    let report = Report {
        number: "7K3M9QX2T4HW8RNC",
        held: &held,
        page: PAGE,
        keys: KEYS,
        qr_code: PAGE,
        statement_in_qr_code: true,
    };

    for language in ReportLanguage::ALL {
        let bottom = bottom(&laid_out(
            &fonts,
            &report,
            &printed_in(language, "Asia/Jakarta"),
        ));
        assert!(
            (MARGIN..=PAGE_HEIGHT - MARGIN).contains(&bottom),
            "{language}: {bottom}"
        );
    }
}

/// The words of a text stand in the order of its first letter's direction
/// (UAX #9, P2 and P3), on each of its lines, as a browser sets it with
/// `dir="auto"`.
///
/// platform/score-reports#Report of an examination titled in Arabic
#[tokio::test]
async fn the_words_of_a_text_that_begins_in_arabic_stand_from_right_to_left() {
    let fonts = ReportFonts::read(FONTS.as_ref())
        .await
        .unwrap_or_else(|error| panic!("{error}"));
    let drawn = |text: &str, width: f32| -> Vec<Vec<String>> {
        fonts
            .wrapped(text, 10.0, width)
            .iter()
            .map(|line| {
                let runs = line.runs.iter().map(|run| run.text.trim().to_owned());
                runs.filter(|text| !text.is_empty()).collect()
            })
            .collect()
    };

    assert_eq!(drawn("اختبار TOEFL", 400.0), [["TOEFL", "اختبار"]]);
    assert_eq!(drawn("TOEFL اختبار", 400.0), [["TOEFL", "اختبار"]]);
    // The second line begins with a Latin word, and its text in Arabic.
    let second = "TOEFL اختبار";
    let width = fonts.wrapped(second, 10.0, 400.0)[0].width() + 0.5;
    assert_eq!(
        drawn(&format!("اختبار اختبار {second}"), width),
        [vec!["اختبار اختبار"], vec!["اختبار", "TOEFL"]]
    );
}

#[test]
fn values_are_written_with_the_separators_and_the_words_of_the_request() {
    let request = indonesian();
    let outcome = |value, maximum| CandidateOutcome {
        identifier: "SCORE".to_owned(),
        label: None,
        value,
        maximum,
    };

    for (value, maximum, shown) in [
        (
            Some(json!({ "base": { "float": 1_234_567.891_2 } })),
            None,
            "1.234.567,891",
        ),
        (
            Some(json!({ "base": { "integer": 95 } })),
            Some(150.0),
            "95 dari 150",
        ),
        (Some(json!({ "base": { "float": -0.25 } })), None, "-0,25"),
        (Some(json!({ "base": { "float": -0.0001 } })), None, "0"),
        // 0.5005 times 1000 is the float 500.49999999999994.
        (Some(json!({ "base": { "float": 0.5005 } })), None, "0,501"),
        (
            Some(json!({ "base": { "float": 1e17 } })),
            None,
            "100.000.000.000.000.000",
        ),
        (Some(json!({ "base": { "boolean": false } })), None, "Tidak"),
        (Some(json!({ "base": { "point": [3, 4] } })), None, "3 4"),
        (
            Some(json!({ "base": { "identifier": "{maximum}" } })),
            Some(2.0),
            "{maximum} dari 2",
        ),
        (None, Some(550.0), "– dari 550"),
    ] {
        assert_eq!(
            request.value_of(&outcome(value.clone(), maximum)),
            shown,
            "{value:?}"
        );
    }
}

/// A browser names a zone of the time zone database, or, on a device set to
/// `GMT+7`, its offset.
///
/// platform/score-reports#Report downloaded on a device set to an offset
#[test]
fn a_report_is_dated_in_the_time_zone_that_the_browser_names() {
    for (zone, day) in [
        ("Asia/Jakarta", 15),
        ("+07:00", 15),
        ("Asia/Calcutta", 14),
        ("America/Argentina/ComodRivadavia", 14),
        ("UTC", 14),
        ("Etc/Unknown", 14),
    ] {
        assert_eq!(
            printed_in(ReportLanguage::Indonesian, zone).completed_on,
            format!("{day} Maret 2027 ({zone})")
        );
    }
    for zone in [
        json!(""),
        json!("Mars/Olympus_Mons"),
        json!("Asia/Jakarta (WIB)"),
        // A POSIX time zone, whose name is the holder's own word.
        json!("<LULUS>-7"),
        json!("+07:00 LULUS"),
        json!("Asia/".repeat(20)),
        json!(7),
    ] {
        assert!(time_zone(&zone).is_err(), "{zone}");
    }
}

/// platform/score-reports#Report downloaded
#[test]
fn the_qr_code_is_drawn_at_the_error_correction_level_m() {
    let text = format!("{PAGE}#eyJhbGciOiJFZERTQSJ9.e30.c2lnbmF0dXJl");
    let squares = squares_of(&text, 0.0);
    let code = QrCode::with_error_correction_level(text.as_bytes(), EcLevel::M).expect("a code");
    #[expect(
        clippy::cast_precision_loss,
        reason = "a QR code has at most 177 modules a side"
    )]
    let side = QR_SIDE / (code.width() + 2 * QUIET_ZONE) as f32;
    let mut drawn = vec![Color::Light; code.width() * code.width()];
    for square in &squares {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a module's place is a small whole number"
        )]
        let place = |at: f32| (at / side).round() as usize - QUIET_ZONE;
        let row = place(square.top());
        for column in place(square.left() - MARGIN)..place(square.right() - MARGIN) {
            drawn[row * code.width() + column] = Color::Dark;
        }
    }

    assert_eq!(drawn, code.to_colors());
    let at_q = QrCode::with_error_correction_level(text.as_bytes(), EcLevel::Q).expect("a code");
    assert_ne!(at_q.to_colors(), code.to_colors());
}

/// What a reader finds in a document of one page.
#[derive(Debug)]
struct Read {
    pages: usize,
    media_box: [f32; 4],
    /// The language of the document (14.9.2.1).
    language: Option<String>,
    /// Whether its catalog says that it is tagged (14.7.1).
    is_marked: bool,
    /// The structure elements, in the order of the structure tree, those
    /// that hold content with their text.
    elements: Vec<Element>,
    /// Each font drawn, by its name, and the bytes of its embedded file.
    fonts: Vec<(String, usize)>,
}

/// A structure element: its type, its language and alternate description
/// where it has them, and the text of the content it holds.
#[derive(Debug)]
struct Element {
    kind: String,
    language: Option<String>,
    alt: Option<String>,
    text: String,
}

impl Read {
    fn of(bytes: &[u8]) -> Self {
        let pdf = Pdf::new(bytes.to_vec()).expect("a PDF document");
        let xref = pdf.xref();
        let catalog: Dict<'_> = xref.get(xref.root_id()).expect("a catalog");
        let page = &pdf.pages()[0];
        let rect = page.media_box();
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a page's size has two decimals"
        )]
        let media_box = [rect.x0, rect.y0, rect.x1, rect.y1].map(|value| value as f32);
        let mut contents = Contents::default();
        let mut operations = page.typed_operations();
        while let Some(operation) = operations.next() {
            contents.apply(page.resources(), operation);
        }
        let mut elements = Vec::new();
        let root: Dict<'_> = catalog.get(b"StructTreeRoot").expect("a structure tree");
        walk(
            &root.get::<Object<'_>>(b"K").expect("kids"),
            &contents.texts,
            &mut elements,
        );
        Self {
            pages: pdf.pages().len(),
            media_box,
            language: catalog
                .get::<hayro_syntax::object::String<'_>>(b"Lang")
                .map(|lang| text_string(lang.as_bytes())),
            is_marked: catalog
                .get::<Dict<'_>>(b"MarkInfo")
                .and_then(|info| info.get::<bool>(b"Marked"))
                .unwrap_or(false),
            elements,
            fonts: contents.fonts.into_values().collect(),
        }
    }
}

/// The structure elements of `kids`, and of theirs, in order, with the
/// text of the marked content each holds by its MCID in `texts`.
fn walk(kids: &Object<'_>, texts: &HashMap<i64, String>, elements: &mut Vec<Element>) {
    match kids {
        Object::Array(array) => {
            for kid in array.iter::<Object<'_>>() {
                walk(&kid, texts, elements);
            }
        }
        Object::Dict(element) if element.contains_key(b"S") => {
            let kind = element
                .get::<Name<'_>>(b"S")
                .expect("a type")
                .as_str()
                .to_owned();
            let string = |key: &[u8]| {
                element
                    .get::<hayro_syntax::object::String<'_>>(key)
                    .map(|text| text_string(text.as_bytes()))
            };
            let index = elements.len();
            elements.push(Element {
                kind,
                language: string(b"Lang"),
                alt: string(b"Alt"),
                text: String::new(),
            });
            let mut held = String::new();
            if let Some(children) = element.get::<Object<'_>>(b"K") {
                let before = elements.len();
                content(&children, texts, &mut held);
                walk_elements(&children, texts, elements);
                // An element that holds only other elements is a group,
                // which a reader does not read as text of its own.
                if elements.len() > before && held.is_empty() {
                    elements.remove(index);
                    return;
                }
            }
            elements[index].text = held;
        }
        _ => {}
    }
}

/// The elements among `kids`.
fn walk_elements(kids: &Object<'_>, texts: &HashMap<i64, String>, elements: &mut Vec<Element>) {
    match kids {
        Object::Array(array) => {
            for kid in array.iter::<Object<'_>>() {
                walk_elements(&kid, texts, elements);
            }
        }
        Object::Dict(_) => walk(kids, texts, elements),
        _ => {}
    }
}

/// Appends to `held` the text of the marked content among `kids`: an MCID,
/// or a marked-content reference (14.7.4.2).
fn content(kids: &Object<'_>, texts: &HashMap<i64, String>, held: &mut String) {
    let mcid = match kids {
        Object::Array(array) => {
            for kid in array.iter::<Object<'_>>() {
                content(&kid, texts, held);
            }
            return;
        }
        Object::Number(number) => Some(number.as_i64()),
        Object::Dict(reference) if !reference.contains_key(b"S") => reference.get::<i64>(b"MCID"),
        _ => None,
    };
    if let Some(text) = mcid.and_then(|mcid| texts.get(&mcid)) {
        held.push_str(text);
    }
}

/// The text of the page's marked content, by MCID, as its operators draw
/// it, and the fonts they draw with.
#[derive(Default)]
struct Contents {
    texts: HashMap<i64, String>,
    fonts: HashMap<String, (String, usize)>,
    /// The `ToUnicode` map of each font, by its resource name, and the bytes
    /// of a code.
    maps: HashMap<String, (usize, HashMap<u32, String>)>,
    font: String,
    /// The marked-content sequences open, innermost last: each one's MCID,
    /// or its parent's, and its replacement text.
    open: Vec<(Option<i64>, Option<String>)>,
}

impl Contents {
    fn apply(
        &mut self,
        resources: &hayro_syntax::page::Resources<'_>,
        operation: TypedInstruction<'_, '_>,
    ) {
        match operation {
            TypedInstruction::TextFont(font) => {
                let name = font.0.as_str().to_owned();
                if !self.maps.contains_key(&name) {
                    let dict = resources.get_font(font.0).expect("a font of the page");
                    self.maps.insert(name.clone(), to_unicode(&dict));
                    self.fonts.insert(name.clone(), embedded(&dict));
                }
                self.font = name;
            }
            TypedInstruction::BeginMarkedContentWithProperties(marked) => {
                let parent = self.open.last().and_then(|(mcid, _)| *mcid);
                let (mcid, actual) = match marked.1 {
                    Object::Dict(properties) => (
                        properties.get::<i64>(b"MCID").or(parent),
                        properties
                            .get::<hayro_syntax::object::String<'_>>(b"ActualText")
                            .map(|text| text_string(text.as_bytes())),
                    ),
                    _ => (parent, None),
                };
                self.open.push((mcid, actual));
            }
            TypedInstruction::BeginMarkedContent(_) => {
                let parent = self.open.last().and_then(|(mcid, _)| *mcid);
                self.open.push((parent, None));
            }
            TypedInstruction::EndMarkedContent(_) => {
                let (mcid, actual) = self.open.pop().expect("an open sequence");
                let replaced = self.open.iter().any(|(_, actual)| actual.is_some());
                if let (Some(mcid), Some(actual), false) = (mcid, actual, replaced) {
                    self.texts.entry(mcid).or_default().push_str(&actual);
                }
            }
            TypedInstruction::ShowText(shown) => self.show(shown.0.as_bytes()),
            TypedInstruction::ShowTexts(shown) => {
                for item in shown.0.iter::<Object<'_>>() {
                    if let Object::String(text) = item {
                        self.show(text.as_bytes());
                    }
                }
            }
            _ => {}
        }
    }

    /// Adds the text of the codes `bytes` to the sequence open, unless a
    /// sequence around it gives its replacement text.
    fn show(&mut self, bytes: &[u8]) {
        if self.open.iter().any(|(_, actual)| actual.is_some()) {
            return;
        }
        let mcid = self
            .open
            .last()
            .and_then(|(mcid, _)| *mcid)
            .expect("text in marked content");
        let (width, map) = &self.maps[&self.font];
        let text: String = bytes
            .chunks(*width)
            .map(|code| {
                let code = code
                    .iter()
                    .fold(0, |code, byte| code << 8 | u32::from(*byte));
                map.get(&code)
                    .cloned()
                    .unwrap_or_else(|| panic!("code {code:x} has no text"))
            })
            .collect();
        self.texts.entry(mcid).or_default().push_str(&text);
    }
}

/// The name and the bytes of the embedded file of the font `font`, of its
/// descendant font where it is composite (9.7).
fn embedded(font: &Dict<'_>) -> (String, usize) {
    let name = font
        .get::<Name<'_>>(b"BaseFont")
        .map_or_else(String::new, |name| name.as_str().to_owned());
    let descriptor = font
        .get::<hayro_syntax::object::Array<'_>>(b"DescendantFonts")
        .and_then(|fonts| fonts.iter::<Dict<'_>>().next())
        .unwrap_or_else(|| font.clone())
        .get::<Dict<'_>>(b"FontDescriptor")
        .expect("a font descriptor");
    let file = [b"FontFile2".as_slice(), b"FontFile3", b"FontFile"]
        .iter()
        .find_map(|key| descriptor.get::<Stream<'_>>(key))
        .expect("an embedded font");
    (name, file.decoded().expect("a decoded font").len())
}

/// The `ToUnicode` map of `font` (9.10.3): the bytes of a code, from its
/// code space, and the text of each code, from its `bfchar` and `bfrange`
/// entries.
fn to_unicode(font: &Dict<'_>) -> (usize, HashMap<u32, String>) {
    let stream = font
        .get::<Stream<'_>>(b"ToUnicode")
        .expect("a ToUnicode map");
    let map = String::from_utf8_lossy(&stream.decoded().expect("a decoded map")).into_owned();
    let hex = |text: &str| -> Vec<u8> {
        (0..text.len())
            .step_by(2)
            .map(|at| u8::from_str_radix(&text[at..at + 2], 16).expect("hexadecimal"))
            .collect()
    };
    let code = |text: &str| {
        hex(text)
            .iter()
            .fold(0, |code, byte| code << 8 | u32::from(*byte))
    };
    let utf16 = |text: &str| {
        let units: Vec<u16> = hex(text)
            .chunks(2)
            .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
            .collect();
        String::from_utf16(&units).expect("UTF-16")
    };
    let strings = |section: &str| -> Vec<Vec<String>> {
        map.split(&format!("begin{section}"))
            .skip(1)
            .flat_map(|block| {
                block
                    .split(&format!("end{section}"))
                    .next()
                    .expect("a block")
                    .lines()
                    .map(|line| {
                        line.split(['<', '>', '[', ']', ' '])
                            .filter(|part| !part.is_empty())
                            .map(str::to_owned)
                            .collect::<Vec<_>>()
                    })
                    .filter(|parts| !parts.is_empty())
                    .collect::<Vec<_>>()
            })
            .collect()
    };
    let width = strings("codespacerange")
        .first()
        .map_or(2, |range| range[0].len() / 2);
    let mut codes = HashMap::new();
    for entry in strings("bfchar") {
        codes.insert(code(&entry[0]), utf16(&entry[1]));
    }
    for entry in strings("bfrange") {
        let (low, high) = (code(&entry[0]), code(&entry[1]));
        for (offset, source) in (low..=high).enumerate() {
            let text = if entry.len() > 3 {
                utf16(&entry[2 + offset])
            } else {
                let first = utf16(&entry[2]);
                let mut units: Vec<u16> = first.encode_utf16().collect();
                let last = units.last_mut().expect("a unit");
                *last += u16::try_from(offset).expect("a small range");
                String::from_utf16(&units).expect("UTF-16")
            };
            codes.insert(source, text);
        }
    }
    (width, codes)
}

/// A text string (7.9.2.2): UTF-16BE after its byte order mark, or
/// otherwise in `PDFDocEncoding`, whose printable ASCII is ASCII.
fn text_string(bytes: &[u8]) -> String {
    match bytes {
        [0xFE, 0xFF, rest @ ..] => {
            let units: Vec<u16> = rest
                .chunks(2)
                .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
                .collect();
            String::from_utf16(&units).expect("UTF-16")
        }
        _ => bytes.iter().map(|byte| char::from(*byte)).collect(),
    }
}
