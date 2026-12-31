//! The documents of score reports, read back as a PDF reader reads them. They
//! are drawn with the fonts that `fonts/fetch-fonts.sh` fetches.

use qrcode::{Color, EcLevel, QrCode};
use serde_json::json;
use time::OffsetDateTime;
use uuid::Uuid;

use self::read::Read;
use super::fonts::FONT_FILES;
use super::request::{DocumentRequest, Printed, ReportLanguage, time_zone};
use super::{
    Block, Joined, MARGIN, Missing, NotDrawn, PAGE_HEIGHT, Reason, Report, ReportFonts, bottom,
    laid_out, render, render_missing,
};
use crate::results::candidate::{CandidateOutcome, MAX_OUTCOMES_READ};
use crate::score_reports::Held;

#[path = "../../../tests/instance/document.rs"]
mod read;

/// The directory the fonts are fetched to.
const FONTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/fonts/fetched");

/// The address of the lookup page of the report of these tests.
const PAGE: &str = "https://ujian.example.org/reports/7K3M9QX2T4HW8RNC";

/// Its signed statement, as short as one may be.
const STATEMENT: &str = "eyJhbGciOiJFZERTQSJ9.e30.c2lnbmF0dXJl";

/// The address of the report keys of its organisation.
const KEYS: &str = "https://ujian.example.org/v1/report-keys/org_0190a7e2a1b47c3d8e9f0a1b2c3d4e5f";

/// What a document prints in `language`, in the time zone a browser names
/// `zone`, of a report issued a minute after its attempt completed, as another
/// was withdrawn.
fn printed_in(language: ReportLanguage, zone: &str) -> Printed {
    let completed_at = held().completed_at;
    let issued_at = completed_at + time::Duration::MINUTE;
    requested_in(language, zone).printed(completed_at, issued_at, Some(issued_at))
}

/// The request of a document in `language`, in the time zone a browser names
/// `zone`.
fn requested_in(language: ReportLanguage, zone: &str) -> DocumentRequest {
    let (time_zone, zone) = time_zone(&json!(zone)).expect(zone);
    DocumentRequest {
        language,
        time_zone,
        zone,
    }
}

/// What a document prints in Indonesian, in the time zone `Asia/Jakarta`.
fn indonesian() -> Printed {
    printed_in(ReportLanguage::Indonesian, "Asia/Jakarta")
}

/// The request of a document in Indonesian, in that time zone.
fn requested() -> DocumentRequest {
    requested_in(ReportLanguage::Indonesian, "Asia/Jakarta")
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
                minimum: None,
                maximum: Some(1500.0),
                pass_score: None,
                compared_with: None,
            },
            CandidateOutcome {
                identifier: "PASS".to_owned(),
                label: None,
                value: Some(json!({ "base": { "boolean": true } })),
                minimum: None,
                maximum: None,
                pass_score: None,
                compared_with: None,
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
        format!("{PAGE}#{STATEMENT}")
    } else {
        PAGE.to_owned()
    };
    let report = Report {
        number: "7K3M9QX2T4HW8RNC",
        replaces: Some("4HW8RNC7K3M9QX2T"),
        held,
        page: PAGE,
        keys: KEYS,
        qr_code: &qr_code,
        statement_in_qr_code,
    };
    render(&fonts, &report, &indonesian(), None).expect("the document is written")
}

/// platform/score-reports#Report downloaded
/// platform/score-reports#Report of an organisation with a retention
/// platform/score-reports#Report read by a screen reader
#[tokio::test]
async fn a_report_in_three_scripts_is_one_tagged_a4_page_whose_text_is_read_in_order() {
    let pdf = rendered(&held(), true).await;

    let read = Read::of(&pdf);
    assert_eq!(read.title, "Laporan skor 7K3M 9QX2 T4HW 8RNC");
    assert_eq!(read.media_box, [0.0, 0.0, 595.28, 841.89]);
    assert_eq!(read.language.as_deref(), Some("id"));
    assert!(read.is_marked);
    let unknown = Some(String::new());
    let expected: Vec<(&str, Option<String>, String)> = vec![
        ("H1", None, "Laporan skor".to_owned()),
        ("P", None, "Nomor laporan: 7K3M 9QX2 T4HW 8RNC".to_owned()),
        (
            "P",
            None,
            "Menggantikan laporan 4HW8 RNC7 K3M9 QX2T, yang ditarik pada 15 Maret 2027 (Asia/Jakarta)."
                .to_owned(),
        ),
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
        (
            "P",
            None,
            "Halamannya menampilkan laporan ini selama organisasi menyimpan ujian dan data pesertanya. Tanyakan kepada organisasi berapa lama."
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

/// Every name and title has as many characters as it may, each as wide as any.
///
/// platform/score-reports#Report downloaded
#[tokio::test]
async fn a_report_of_the_longest_values_is_set_smaller_to_end_within_its_one_page() {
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
            minimum: Some(-1_234_567.0),
            maximum: Some(1_234_567.0),
            pass_score: None,
            compared_with: None,
        })
        .collect();
    let fonts = ReportFonts::read(FONTS.as_ref())
        .await
        .unwrap_or_else(|error| panic!("{error}"));
    let report = Report {
        number: "7K3M9QX2T4HW8RNC",
        replaces: None,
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

/// The values stand in line with those above them where every label is short,
/// and further right beside a long one.
#[tokio::test]
async fn a_long_label_of_a_score_takes_the_room_that_its_value_leaves() {
    let fonts = ReportFonts::read(FONTS.as_ref())
        .await
        .unwrap_or_else(|error| panic!("{error}"));
    // The lines of the first score's label, and how far right of the values of
    // the table above its value stands.
    let set = |label: &str| {
        let mut held = held();
        held.outcomes[0].label = Some(label.to_owned());
        let report = Report {
            number: "7K3M9QX2T4HW8RNC",
            replaces: None,
            held: &held,
            page: PAGE,
            keys: KEYS,
            qr_code: PAGE,
            statement_in_qr_code: false,
        };
        let blocks = laid_out(&fonts, &report, &indonesian());
        let mut tables = blocks.iter().filter_map(|block| match block {
            Block::Table(rows) => Some(&rows[0]),
            _ => None,
        });
        let [above, score] = [(); 2].map(|()| tables.next().expect("two tables"));
        (
            score[0].lines.len(),
            score[1].lines[0].x - above[1].lines[0].x,
        )
    };

    assert_eq!(set("Tes Wawasan"), (1, 0.0));
    let (lines, further) =
        set("Bahasa Indonesia dan Literasi Membaca, perkiraan simulasi (simulation estimate)");
    assert_eq!(lines, 2);
    assert!(further > 0.0, "{further}");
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

/// platform/results-release#Score on a scale from 31 to 68
/// platform/cohort-scoring#Score among two
#[test]
fn values_are_written_with_the_separators_and_the_words_of_the_request() {
    let request = indonesian();
    let outcome = |value, maximum| CandidateOutcome {
        identifier: "SCORE".to_owned(),
        label: None,
        value,
        minimum: None,
        maximum,
        pass_score: None,
        compared_with: None,
    };
    let on_a_scale = CandidateOutcome {
        minimum: Some(31.0),
        ..outcome(Some(json!({ "base": { "float": 31.0 } })), Some(68.0))
    };
    assert_eq!(request.value_of(&on_a_scale), "31 pada skala 31 sampai 68");
    let below = CandidateOutcome {
        pass_score: Some(6.0),
        ..outcome(Some(json!({ "base": { "float": 5.0 } })), Some(10.0))
    };
    assert_eq!(request.value_of(&below), "5 dari 10 (batas lulus 6)");
    let mut among = CandidateOutcome {
        compared_with: Some(1),
        ..outcome(Some(json!({ "base": { "float": 500.0 } })), Some(1000.0))
    };
    assert_eq!(
        request.value_of(&among),
        "500 dari 1.000 di antara 1 peserta"
    );
    among.compared_with = Some(1200);
    assert_eq!(
        request.value_of(&among),
        "500 dari 1.000 di antara 1.200 peserta"
    );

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
#[tokio::test]
async fn the_qr_code_is_drawn_at_the_error_correction_level_m() {
    let pdf = rendered(&held(), true).await;

    let drawn = Read::of(&pdf).code;

    let text = format!("{PAGE}#{STATEMENT}");
    let code = QrCode::with_error_correction_level(&text, EcLevel::M).expect("a code");
    let mut colors = vec![Color::Light; code.width() * code.width()];
    for (row, dark) in drawn {
        colors[row * code.width()..][dark].fill(Color::Dark);
    }
    assert_eq!(colors, code.to_colors());
    let at_q = QrCode::with_error_correction_level(&text, EcLevel::Q).expect("a code");
    assert_ne!(at_q.to_colors(), code.to_colors());
}

/// platform/score-reports#Name in letters that no font has
#[tokio::test]
async fn a_report_with_letters_that_no_font_has_is_not_drawn_and_its_candidate_is_listed() {
    let fonts = ReportFonts::read(FONTS.as_ref())
        .await
        .unwrap_or_else(|error| panic!("{error}"));
    let mut held = held();
    held.name = "\u{1c5a}\u{1c5f} Ani".to_owned();
    let report = Report {
        number: "7K3M9QX2T4HW8RNC",
        replaces: None,
        held: &held,
        page: PAGE,
        keys: KEYS,
        qr_code: PAGE,
        statement_in_qr_code: false,
    };

    let refused = render(&fonts, &report, &indonesian(), None);

    let Err(NotDrawn::Letters(letters)) = refused else {
        panic!("the report is drawn");
    };
    assert_eq!(letters, "\u{1c5a}\u{1c5f}");
    let missing = Missing {
        number: 7,
        name: held.name,
        reference: "0007".to_owned(),
        reason: Reason::NotPrintable,
    };
    let (list, _) =
        render_missing(&fonts, &requested(), ("TKA", None), &[missing]).expect("the list is drawn");
    let texts = Read::of(&list).elements;
    let row = texts[texts.len() - 4..]
        .iter()
        .map(|cell| cell.text.as_str());
    let reason = "Ada huruf yang tidak bisa dicetak";
    assert_eq!(row.collect::<Vec<_>>(), ["7", "–", "0007", reason]);
}

/// The document of the reports of an examination whose texts hold what the
/// syntax of PDF does, of more pages than a section of its table holds: a page
/// that lists who has none among them, which stands first.
#[tokio::test]
async fn documents_joined_are_read_page_by_page_as_each_is_read_alone() {
    let odd = r"12 0 R endobj ) stream (\ >> endstream (1 0 R) \( trailer 日本 اختبار";
    let fonts = ReportFonts::read(FONTS.as_ref())
        .await
        .unwrap_or_else(|error| panic!("{error}"));
    let reports: Vec<Vec<u8>> = ["김민준", odd, "Budi (Beni) \\ Santoso"]
        .iter()
        .map(|name| {
            let mut held = held();
            held.name = (*name).to_owned();
            held.examination_title = odd.to_owned();
            let report = Report {
                number: "7K3M9QX2T4HW8RNC",
                replaces: None,
                held: &held,
                page: PAGE,
                keys: KEYS,
                qr_code: &format!("{PAGE}#{odd}"),
                statement_in_qr_code: true,
            };
            render(&fonts, &report, &indonesian(), Some(odd)).expect("a page")
        })
        .collect();
    let missing = Missing {
        number: 7,
        name: odd.to_owned(),
        reference: "0007".to_owned(),
        reason: Reason::NotReleased,
    };
    let (list, _) =
        render_missing(&fonts, &requested(), (odd, Some(odd)), &[missing]).expect("the list");

    let mut whole = Joined::default();
    let mut written = Vec::new();
    let mut most = 0;
    for index in 0..240 {
        let page = whole.add(&reports[index % 3], false);
        most = most.max(page.len() - reports[index % 3].len().min(page.len()));
        written.extend(page);
        if index == 100 {
            written.extend(whole.add(&list, true));
        }
    }
    written.extend(whole.finish());

    // How many pages there are, a document of one page says of itself alone.
    let counted = |document: &[u8]| {
        let names = document.windows(6).filter(|bytes| bytes == b"NPages");
        names.count()
    };
    assert_eq!((counted(&reports[0]), counted(&written)), (2, 0));
    let read = Read::each(&written);
    assert_eq!(read.len(), 241);
    let alone: Vec<Read> = [&list]
        .into_iter()
        .chain(&reports)
        .map(|one| Read::of(one))
        .collect();
    let expected = [0].into_iter().chain((0..240).map(|index| 1 + index % 3));
    for (page, one) in read.iter().zip(expected) {
        let one = &alone[one];
        assert_eq!(page.elements, one.elements);
        assert_eq!(page.fonts, one.fonts);
        assert_eq!(page.code, one.code);
        assert_eq!(page.title, format!("Laporan skor: {odd}"));
        assert_eq!(
            (page.language.as_deref(), page.is_marked),
            (Some("id"), true)
        );
    }
    // The lines of an object in the table are of 20 bytes.
    assert!(most < 20 * 4_096 + 20 * 60, "{most} bytes beside a page");
}
