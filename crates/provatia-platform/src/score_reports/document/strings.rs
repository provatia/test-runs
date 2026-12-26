//! The strings of the document of a score report in each language the
//! platform prints it in, with the glossary's words: the same as the
//! candidate pages' report (`packages/candidate-interface/src/locales/`),
//! and the dates and numbers written as `Intl.DateTimeFormat` with
//! `dateStyle: "long"`, `timeStyle: "short"`, and `hourCycle: "h23"`, and
//! `Intl.NumberFormat`, write them in that language. The tests of this module
//! compare the words with those pages, and the dates with what Chromium
//! wrote.

use jiff::ZonedDateTime;

use super::request::ReportLanguage;

/// The words of one language, and how it writes numbers.
#[derive(Debug)]
pub(super) struct Words {
    /// The heading, and with the number the document's title.
    pub(super) title: &'static str,
    /// The label of each value.
    pub(super) number: &'static str,
    pub(super) organization: &'static str,
    pub(super) examination: &'static str,
    pub(super) name: &'static str,
    pub(super) reference: &'static str,
    pub(super) entry_number: &'static str,
    pub(super) completed: &'static str,
    pub(super) issued: &'static str,
    /// The heading of the outcomes.
    pub(super) scores: &'static str,
    /// The labels of an outcome to which the test gives none: of the score,
    /// and of whether the candidate passed.
    pub(super) score: &'static str,
    pub(super) passed: &'static str,
    /// A value with its maximum, where `{value}` and `{maximum}` stand
    /// once each: `{value} of {maximum}`.
    pub(super) value_of_maximum: &'static str,
    /// A value that is true or false.
    pub(super) yes: &'static str,
    pub(super) no: &'static str,
    /// The description of the QR code.
    pub(super) qr_code: &'static str,
    /// How the report is verified where its QR code holds its signed
    /// statement, and where it does not.
    pub(super) verified: &'static str,
    pub(super) verified_on_page: &'static str,
    /// The labels of the addresses of its lookup page and of the
    /// organisation's report keys.
    pub(super) page: &'static str,
    pub(super) keys: &'static str,
    /// What stands between the whole part of a number and its fraction.
    pub(super) decimal_separator: &'static str,
    /// What stands between the groups of three digits of a number.
    pub(super) group_separator: &'static str,
    /// The months, from January.
    months: [&'static str; 12],
}

const ENGLISH: Words = Words {
    title: "Score report",
    number: "Report number",
    organization: "Issued by",
    examination: "Examination",
    name: "Name",
    reference: "Reference",
    entry_number: "Entry number",
    completed: "Completed on",
    issued: "Issued on",
    scores: "Scores",
    score: "Score",
    passed: "Passed",
    value_of_maximum: "{value} of {maximum}",
    yes: "Yes",
    no: "No",
    qr_code: "QR code of this report",
    verified: "Its QR code holds a signed statement of what it shows, which a reader verifies without a connection, or on its page.",
    verified_on_page: "It is verified on its page, which its QR code opens.",
    page: "Report page",
    keys: "Keys that verify it",
    decimal_separator: ".",
    group_separator: ",",
    months: [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ],
};

const INDONESIAN: Words = Words {
    title: "Laporan skor",
    number: "Nomor laporan",
    organization: "Diterbitkan oleh",
    examination: "Ujian",
    name: "Nama",
    reference: "Nomor pendaftaran",
    entry_number: "Nomor ujian",
    completed: "Selesai pada",
    issued: "Diterbitkan pada",
    scores: "Skor",
    score: "Skor",
    passed: "Lulus",
    value_of_maximum: "{value} dari {maximum}",
    yes: "Ya",
    no: "Tidak",
    qr_code: "Kode QR laporan ini",
    verified: "Kode QR-nya memuat pernyataan bertanda tangan atas isinya, yang dapat diverifikasi tanpa koneksi atau di halamannya.",
    verified_on_page: "Laporan ini diverifikasi di halamannya, yang dibuka oleh kode QR-nya.",
    page: "Halaman laporan",
    keys: "Kunci yang memverifikasinya",
    decimal_separator: ",",
    group_separator: ".",
    months: [
        "Januari",
        "Februari",
        "Maret",
        "April",
        "Mei",
        "Juni",
        "Juli",
        "Agustus",
        "September",
        "Oktober",
        "November",
        "Desember",
    ],
};

/// The words of `language`.
pub(super) const fn of(language: ReportLanguage) -> &'static Words {
    match language {
        ReportLanguage::English => &ENGLISH,
        ReportLanguage::Indonesian => &INDONESIAN,
    }
}

/// The day of `zoned`, and its time where `with_time` holds, as the
/// candidate pages of `language` write them.
pub(super) fn date(language: ReportLanguage, zoned: &ZonedDateTime, with_time: bool) -> String {
    let words = of(language);
    let month = words.months[usize::from(zoned.month().unsigned_abs()) - 1];
    let (day, year) = (zoned.day(), zoned.year());
    let (hour, minute) = (zoned.hour(), zoned.minute());
    match (language, with_time) {
        (ReportLanguage::English, false) => format!("{month} {day}, {year}"),
        (ReportLanguage::English, true) => {
            format!("{month} {day}, {year} at {hour:02}:{minute:02}")
        }
        (ReportLanguage::Indonesian, false) => format!("{day} {month} {year}"),
        (ReportLanguage::Indonesian, true) => {
            format!("{day} {month} {year} pukul {hour:02}.{minute:02}")
        }
    }
}

#[cfg(test)]
mod tests {
    use jiff::Timestamp;

    use super::*;

    /// The page of a report and its document say the same, in each language.
    #[test]
    fn the_document_uses_the_words_of_the_candidate_pages() {
        let pages =
            include_str!("../../../../../packages/candidate-interface/src/locales/report.ts");
        let (english, indonesian) = pages.split_once("\n  id: {").expect("both languages");
        for (words, page) in [(&ENGLISH, english), (&INDONESIAN, indonesian)] {
            for said in [
                words.title,
                words.number,
                words.organization,
                words.examination,
                words.name,
                words.reference,
                words.entry_number,
                words.completed,
                words.issued,
                words.scores,
                words.qr_code,
                words.verified,
                words.verified_on_page,
                words.page,
                words.keys,
            ] {
                assert!(page.contains(&format!("\"{said}\",")), "{said}");
            }
        }
    }

    // What Chromium's Intl.DateTimeFormat wrote of 2027-03-14T17:30:00Z in
    // `Asia/Jakarta`, with the options of the module's comment.
    #[test]
    fn dates_are_written_as_the_candidate_pages_write_them() {
        let zoned = "2027-03-14T17:30:00Z"
            .parse::<Timestamp>()
            .expect("a time")
            .in_tz("Asia/Jakarta")
            .expect("a zone");
        let written = [
            (ReportLanguage::English, false, "March 15, 2027"),
            (ReportLanguage::English, true, "March 15, 2027 at 00:30"),
            (ReportLanguage::Indonesian, false, "15 Maret 2027"),
            (
                ReportLanguage::Indonesian,
                true,
                "15 Maret 2027 pukul 00.30",
            ),
        ];
        for (language, with_time, expected) in written {
            assert_eq!(date(language, &zoned, with_time), expected);
        }
    }
}
