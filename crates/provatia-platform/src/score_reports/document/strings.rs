//! The strings of the document of a score report in each language the
//! platform prints it in, with the glossary's words: those that its lookup
//! page shows too are the same there
//! (`packages/candidate-interface/src/locales/report.ts`),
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
    /// The heading, and with the number, or with the title of an examination,
    /// the document's title.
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
    /// The `{number}` of the report it took the place of, and the `{day}` that
    /// one was withdrawn.
    pub(super) replaces: &'static str,
    /// The heading of the outcomes.
    pub(super) scores: &'static str,
    /// The labels of an outcome to which the test gives none: of the score,
    /// and of whether the candidate passed.
    pub(super) score: &'static str,
    pub(super) passed: &'static str,
    /// What follows a value: its `{maximum}`, or both ends of a scale that
    /// does not begin at 0, then the `{least}` value that passes, and then
    /// the one or the `{candidates}` that a standardised score compares.
    pub(super) of_maximum: &'static str,
    pub(super) on_scale: &'static str,
    pub(super) to_pass: &'static str,
    pub(super) among_one: &'static str,
    pub(super) among: &'static str,
    /// A value that is true or false.
    pub(super) yes: &'static str,
    pub(super) no: &'static str,
    /// The description of the QR code.
    pub(super) qr_code: &'static str,
    /// How the report is verified where its QR code holds its signed
    /// statement, and where it does not.
    pub(super) verified: &'static str,
    pub(super) verified_on_page: &'static str,
    /// Until when its page answers, which nobody can say as a day: staff may
    /// change the retention, or delete the examination, on any.
    pub(super) kept: &'static str,
    /// The labels of the addresses of its lookup page and of the
    /// organisation's report keys.
    pub(super) page: &'static str,
    pub(super) keys: &'static str,
    /// The heading of the list of those who have no report, and the labels of
    /// their room and of the reason.
    pub(super) missing: &'static str,
    pub(super) room: &'static str,
    pub(super) reason: &'static str,
    /// The reasons.
    pub(super) withdrawn: &'static str,
    pub(super) no_attempt: &'static str,
    pub(super) in_progress: &'static str,
    pub(super) terminated: &'static str,
    pub(super) cancelled: &'static str,
    pub(super) not_final: &'static str,
    pub(super) not_released: &'static str,
    pub(super) not_issued: &'static str,
    pub(super) no_score: &'static str,
    pub(super) not_printable: &'static str,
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
    replaces: "Replaces report {number}, withdrawn on {day}.",
    scores: "Scores",
    score: "Score",
    passed: "Passed",
    of_maximum: " of {maximum}",
    on_scale: " on a scale from {minimum} to {maximum}",
    to_pass: " ({least} to pass)",
    among_one: " among 1 candidate",
    among: " among {candidates} candidates",
    yes: "Yes",
    no: "No",
    qr_code: "QR code of this report",
    verified: "Its QR code holds a signed statement of what it shows, which a reader verifies without a connection, or on its page.",
    verified_on_page: "It is verified on its page, which its QR code opens.",
    kept: "Its page shows it as long as the organisation keeps the examination and the candidate's record. Ask the organisation how long that is.",
    page: "Report page",
    keys: "Keys that verify it",
    missing: "Candidates without a score report",
    room: "Room",
    reason: "Reason",
    withdrawn: "Withdrawn",
    no_attempt: "No attempt",
    in_progress: "Still writing",
    terminated: "Ended for misconduct",
    cancelled: "Cancelled by the candidate",
    not_final: "Not final yet",
    not_released: "Not released",
    not_issued: "Not issued yet",
    no_score: "Has no score",
    not_printable: "Has letters that cannot be printed",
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
    replaces: "Menggantikan laporan {number}, yang ditarik pada {day}.",
    scores: "Skor",
    score: "Skor",
    passed: "Lulus",
    of_maximum: " dari {maximum}",
    on_scale: " pada skala {minimum} sampai {maximum}",
    to_pass: " (batas lulus {least})",
    among_one: " di antara 1 peserta",
    among: " di antara {candidates} peserta",
    yes: "Ya",
    no: "Tidak",
    qr_code: "Kode QR laporan ini",
    verified: "Kode QR-nya memuat pernyataan bertanda tangan atas isinya, yang dapat diverifikasi tanpa koneksi atau di halamannya.",
    verified_on_page: "Laporan ini diverifikasi di halamannya, yang dibuka oleh kode QR-nya.",
    kept: "Halamannya menampilkan laporan ini selama organisasi menyimpan ujian dan data pesertanya. Tanyakan kepada organisasi berapa lama.",
    page: "Halaman laporan",
    keys: "Kunci yang memverifikasinya",
    missing: "Peserta tanpa laporan skor",
    room: "Ruang",
    reason: "Alasan",
    withdrawn: "Dikeluarkan",
    no_attempt: "Tidak mengerjakan",
    in_progress: "Masih mengerjakan",
    terminated: "Dihentikan karena pelanggaran",
    cancelled: "Dibatalkan oleh peserta",
    not_final: "Belum final",
    not_released: "Belum dirilis",
    not_issued: "Belum diterbitkan",
    no_score: "Tidak ada skornya",
    not_printable: "Ada huruf yang tidak bisa dicetak",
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

    /// A document and the lookup page that verifies it name each value alike,
    /// in each language.
    #[test]
    fn the_document_uses_the_words_of_the_lookup_page() {
        let pages =
            include_str!("../../../../../packages/candidate-interface/src/locales/report.ts");
        let (english, indonesian) = pages.split_once("\n  id: {").expect("both languages");
        for (words, page) in [(&ENGLISH, english), (&INDONESIAN, indonesian)] {
            for said in [
                words.number,
                words.organization,
                words.examination,
                words.name,
                words.entry_number,
                words.completed,
                words.issued,
                words.scores,
            ] {
                assert!(page.contains(&format!("\"{said}\",")), "{said}");
            }
            let replaces = words.replaces.replace('{', "${");
            assert!(page.contains(&format!("`{replaces}`,")), "{replaces}");
        }
    }

    /// The list of who has no report calls a state as the staff's list of
    /// results does.
    #[test]
    fn a_reason_is_said_as_the_results_of_the_staff_interface_say_it() {
        for (words, results) in [
            (
                &ENGLISH,
                include_str!(
                    "../../../../../packages/staff-interface/src/locales/examinations/english.ts"
                ),
            ),
            (
                &INDONESIAN,
                include_str!(
                    "../../../../../packages/staff-interface/src/locales/examinations/indonesian.ts"
                ),
            ),
        ] {
            let (_, results) = results.split_once("\n  results: {").expect("the results");
            for (name, said) in [
                ("withdrawn", words.withdrawn),
                ("in_progress", words.in_progress),
                ("terminated", words.terminated),
                ("cancelled", words.cancelled),
                ("notReleased", &format!("{}.", words.not_released)),
            ] {
                assert!(
                    results.contains(&format!("\n      {name}: \"{said}\","))
                        || results.contains(&format!("\n    {name}: \"{said}\",")),
                    "{said}"
                );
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
