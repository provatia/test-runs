//! What a candidate reads above the questions of a section.

use quick_xml::escape::escape;

use super::element::{Element, element, line};
use crate::estimates::is_placeholder;
use crate::format_sheet::{FormatSheet, Part, Scoring, Section};

/// What a value is called, in Indonesian and in English.
type Name = (&'static str, &'static str);

/// The directions of `section` of `part` of `sheet`, in Indonesian and in
/// English: where a candidate may begin the test which edition it follows, on
/// a page of instructions what the part after it is, which values that they
/// meet there are the simulation's estimates, and what the sheet tells them
/// of the real test; none where there is nothing of these.
pub(super) fn directions(sheet: &FormatSheet, part: &Part, section: &Section) -> Option<Element> {
    let estimates = of_section(section).into_iter().chain(of_part(sheet, part));
    let estimates = estimates.filter_map(|(is_estimated, name)| is_estimated.then_some(name));
    let (indonesian, english): (Vec<_>, Vec<_>) = estimates.unzip();
    let estimates = (!indonesian.is_empty()).then(|| {
        [
            format!(
                "Penyelenggara tes aslinya tidak mengumumkan dengan pasti {}. Di sini dipakai perkiraan.",
                listed(&indonesian, "dan")
            ),
            format!(
                "The owner of the real test does not state precisely {}. This test uses estimates.",
                listed(&english, "and")
            ),
        ]
    });
    let told = section.told.iter().map(|of| [of.id.clone(), of.en.clone()]);
    let next = section.is_instructions().then(|| following(sheet, part));
    let edition = sheet.edition.as_ref();
    let edition = edition.filter(|_| begins(sheet, part, section)).map(|of| {
        [
            format!("Simulasi ini mengikuti {}.", of.id),
            format!("This simulation follows {}.", of.en),
        ]
    });
    let paragraphs: Vec<Element> = edition
        .into_iter()
        .chain(next.flatten())
        .chain(estimates)
        .chain(told)
        .flat_map(in_both_languages)
        .collect();
    (!paragraphs.is_empty()).then(|| {
        element(
            r#"qti-rubric-block use="instructions" view="candidate""#,
            [element("qti-content-body", paragraphs)],
        )
    })
}

/// A paragraph in Indonesian and the same in English.
pub(super) fn in_both_languages([id, en]: [String; 2]) -> [Element; 2] {
    [("id", id), ("en", en)]
        .map(|(language, text)| line(format!(r#"p xml:lang="{language}""#), escape(text)))
}

/// Whether a candidate may begin the test of `sheet` with `section` of
/// `part`: the first of its part, before which stand only parts that they
/// choose or leave out.
fn begins(sheet: &FormatSheet, part: &Part, section: &Section) -> bool {
    let first = part.sections.first();
    let parts = sheet.parts.iter();
    let mut before = parts.take_while(|of| of.identifier != part.identifier);
    first.is_some_and(|first| first.identifier == section.identifier)
        && before.all(|of| of.chosen.is_some())
}

/// `names` as a sentence lists them, with `and` before the last.
fn listed(names: &[&str], and: &str) -> String {
    match names {
        [first, last] => format!("{first} {and} {last}"),
        [names @ .., last] if !names.is_empty() => format!("{}, {and} {last}", names.join(", ")),
        _ => names.concat(),
    }
}

/// What the part after `part` of `sheet` is: its title, its questions where
/// the sheet has them and not an author, its time, what an answer to them
/// gives, and whether a candidate can go back in it.
fn following(sheet: &FormatSheet, part: &Part) -> Option<[String; 2]> {
    let is_this = |of: &Part| of.identifier == part.identifier;
    let next = sheet.parts.get(sheet.parts.iter().position(is_this)? + 1)?;
    let mut id = format!("Berikutnya: {}", next.title);
    let mut en = format!("Next: {}", next.title);
    let mut say = |of_id: String, of_en: String, is_estimated: bool| {
        id += &of_id;
        en += &of_en;
        if is_estimated {
            id += " (perkiraan)";
            en += " (an estimate)";
        }
    };
    let questions: usize = next.sections.iter().map(Section::numbered_questions).sum();
    if questions > 0 {
        say(
            format!(", {questions} soal"),
            format!(", {questions} questions"),
            next.sections.iter().any(|of| of.questions.is_placeholder),
        );
    }
    if let Some(limit) = &next.time_limit {
        let (minutes, seconds) = (limit.seconds.get() / 60, limit.seconds.get() % 60);
        let [of_id, of_en] = match seconds {
            0 => [String::new(), String::new()],
            _ => [format!(" {seconds} detik"), format!(" {seconds} seconds")],
        };
        say(
            format!(", {minutes} menit{of_id}"),
            format!(", {minutes} minutes{of_en}"),
            limit.is_placeholder,
        );
    }
    let mut given = next.sections.iter().map(points_given);
    let first = given.next().flatten().filter(|_| questions > 0);
    let alike = first.filter(|first| given.all(|of| of.as_ref() == Some(first)));
    if let Some([of_id, of_en]) = alike {
        say(
            format!(". {of_id}"),
            format!(". {of_en}"),
            next.sections.iter().any(|of| of.scoring.is_placeholder),
        );
    }
    let (back_id, back_en) = if next.is_linear() {
        ("Anda tidak bisa kembali", "you cannot go back")
    } else {
        ("Anda bisa kembali", "you can go back")
    };
    Some([
        format!("{id}. Di bagian itu {back_id} ke soal sebelumnya."),
        format!("{en}. In that part {back_en} to an earlier question."),
    ])
}

/// What an answer to a question of `section` gives, where no marker gives it.
fn points_given(section: &Section) -> Option<[String; 2]> {
    let id = |points: &f64| points.to_string().replace('.', ",");
    match &*section.scoring {
        Scoring::Answers {
            correct,
            incorrect,
            unanswered,
        } => Some([
            format!(
                "Jawaban benar bernilai {}, jawaban salah {}, dan soal tanpa jawaban {}",
                id(correct),
                id(incorrect),
                id(unanswered)
            ),
            format!(
                "A right answer gives {correct}, a wrong one {incorrect}, and a question left without an answer {unanswered}"
            ),
        ]),
        Scoring::Weights {
            weights,
            unanswered,
        } => {
            let (most, least) = (weights.first()?, weights.last()?);
            Some([
                format!(
                    "Setiap pilihan bernilai {} sampai {}, dan soal tanpa jawaban {}",
                    id(least),
                    id(most),
                    id(unanswered)
                ),
                format!(
                    "Each option gives {least} to {most}, and a question left without an answer {unanswered}"
                ),
            ])
        }
        _ => None,
    }
}

/// Whether each value of `section` that a candidate meets is a placeholder
/// and the sheet's own: where the section has no questions, an author sets
/// their number, their form, what they share, and their points.
fn of_section(section: &Section) -> [(bool, Name); 8] {
    // Without `..`, a member that a sheet gains is told here or left out here.
    let Section {
        questions,
        question_kinds,
        sharing,
        shuffled,
        scoring,
        question_marks,
        question_minimum_time,
        question_time_limit,
        time_limit,
        identifier: _,
        title: _,
        told: _,
        // Nobody sees that a question has other versions.
        parallel_forms: _,
        // The labels of the scores tell of these.
        maximum: _,
        scale: _,
        conversion: _,
        threshold: _,
    } = section;
    let has_questions = questions.count > 0;
    [
        (
            questions.is_placeholder && has_questions,
            ("jumlah soal", "the number of questions"),
        ),
        (
            question_kinds.iter().any(|kind| kind.is_placeholder) && has_questions,
            ("bentuk soal", "the form of the questions"),
        ),
        (
            sharing.iter().any(|shared| shared.is_placeholder),
            (
                "teks atau rekaman yang dipakai bersama",
                "the texts or recordings that questions share",
            ),
        ),
        (
            is_placeholder(shuffled.as_ref()),
            ("urutan soal", "the order of the questions"),
        ),
        (
            (scoring.is_placeholder && has_questions) || is_placeholder(question_marks.as_ref()),
            ("nilai tiap jawaban", "the points of an answer"),
        ),
        (
            is_placeholder(question_minimum_time.as_ref()),
            (
                "waktu paling cepat untuk meninggalkan soal",
                "how soon you can leave a question",
            ),
        ),
        (
            is_placeholder(question_time_limit.as_ref()),
            ("waktu tiap soal", "the time of each question"),
        ),
        (
            is_placeholder(time_limit.as_ref()),
            (
                "waktu kelompok soal ini",
                "the time of this group of questions",
            ),
        ),
    ]
}

/// The same of `part`, and of `sheet`, whose time all its parts share.
fn of_part(sheet: &FormatSheet, part: &Part) -> [(bool, Name); 6] {
    let Part {
        time_limit,
        minimum_time,
        navigation,
        recording,
        routing,
        identifier: _,
        title: _,
        chosen: _,
        sections: _,
    } = part;
    [
        (
            is_placeholder(recording.as_ref()),
            ("panjang rekaman", "the length of the recording"),
        ),
        (
            is_placeholder(minimum_time.as_ref()),
            (
                "waktu paling cepat untuk menyelesaikan bagian ini",
                "how soon you can leave this part",
            ),
        ),
        (
            is_placeholder(time_limit.as_ref()),
            ("waktu bagian ini", "the time of this part"),
        ),
        (
            is_placeholder(sheet.time_limit.as_ref()),
            ("waktu seluruh tes", "the time of the whole test"),
        ),
        (
            is_placeholder(navigation.as_ref()),
            (
                "boleh tidaknya kembali ke soal sebelumnya",
                "whether you can go back to a question",
            ),
        ),
        (
            is_placeholder(routing.as_ref()),
            ("bagian yang menyusul", "which part follows"),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use crate::package::TEST;
    use crate::test_material::{add_instructions, changed, cited, estimated, written_file};

    /// The line that opens what a candidate reads above the questions of a
    /// section.
    const BLOCK: &str = r#"<qti-rubric-block use="instructions" view="candidate">"#;

    /// What they read where they begin the test.
    const EDITION: [&str; 2] = [
        r#"<p xml:lang="id">Simulasi ini mengikuti Level 1 tahun 2026.</p>"#,
        r#"<p xml:lang="en">This simulation follows Level 1 of 2026.</p>"#,
    ];

    #[test]
    fn a_candidate_reads_the_edition_wherever_they_may_begin_the_test() {
        // programmes/coverage#Edition before a later regulation
        let [id, en] = EDITION;
        assert_eq!(read_above(&changed(json!({}))), [BLOCK, id, en]);
        let chosen = json!({
            "/total": cited(json!({ "rule": "sum" })),
            "/parts/0/chosen": cited(json!({})),
            "/parts/1/chosen": cited(json!({})),
        });
        assert_eq!(read_above(&changed(chosen)), [BLOCK, id, en, BLOCK, id, en]);
    }

    #[test]
    fn a_candidate_reads_above_the_questions_what_is_an_estimate_and_what_the_real_test_does() {
        // programmes/coverage#Time that is an estimate
        // programmes/coverage#Rule of the real test that the simulation cannot hold
        let part_of_its_time = json!({
            "/parts/0/timeLimit": estimated(json!({ "seconds": 2100 })),
            "/parts/0/sections/0/questions": estimated(json!({ "count": 50 })),
            "/parts/0/sections/0/scale": cited(json!({ "minimum": 31, "maximum": 68 })),
            "/parts/0/sections/0/conversion": estimated(json!({ "roundTo": 1 })),
            "/parts/1/sections/0/told": cited(json!([
                { "id": "Tes aslinya <lain>.", "en": "The real test is <another>." },
            ])),
        });
        assert_eq!(
            read_above(&changed(part_of_its_time)),
            [
                BLOCK,
                EDITION[0],
                EDITION[1],
                r#"<p xml:lang="id">Penyelenggara tes aslinya tidak mengumumkan dengan pasti jumlah soal dan waktu bagian ini. Di sini dipakai perkiraan.</p>"#,
                r#"<p xml:lang="en">The owner of the real test does not state precisely the number of questions and the time of this part. This test uses estimates.</p>"#,
                BLOCK,
                r#"<p xml:lang="id">Tes aslinya &lt;lain&gt;.</p>"#,
                r#"<p xml:lang="en">The real test is &lt;another&gt;.</p>"#,
            ]
        );
    }

    #[test]
    fn a_page_of_instructions_says_what_the_part_after_it_is() {
        // programmes/coverage#Page before the next part
        let mut format = changed(json!({
            "/parts/1/title": "Penalaran Kuantitatif",
            "/parts/1/timeLimit": estimated(json!({ "seconds": 2430 })),
            "/parts/1/sections/0/scoring": cited(json!({ "correct": 1.5, "incorrect": -0.5, "unanswered": 0 })),
        }));
        add_instructions(&mut format);
        let page = written_file(&format, "items/BEFORE_READING-01.xml");
        for waits in [
            r#"<p xml:lang="id">Waktu bagian berikutnya berjalan setelah Anda melanjutkan dari halaman ini.</p>"#,
            r#"<p xml:lang="en">The time of the next part runs once you go on from this page.</p>"#,
        ] {
            assert!(page.contains(waits), "{waits}: {page}");
        }
        assert_eq!(
            read_above(&format),
            [
                BLOCK,
                EDITION[0],
                EDITION[1],
                BLOCK,
                r#"<p xml:lang="id">Berikutnya: Penalaran Kuantitatif, 50 soal, 40 menit 30 detik (perkiraan). Jawaban benar bernilai 1,5, jawaban salah -0,5, dan soal tanpa jawaban 0. Di bagian itu Anda bisa kembali ke soal sebelumnya.</p>"#,
                r#"<p xml:lang="en">Next: Penalaran Kuantitatif, 50 questions, 40 minutes 30 seconds (an estimate). A right answer gives 1.5, a wrong one -0.5, and a question left without an answer 0. In that part you can go back to an earlier question.</p>"#,
                BLOCK,
                r#"<p xml:lang="id">Penyelenggara tes aslinya tidak mengumumkan dengan pasti waktu bagian ini. Di sini dipakai perkiraan.</p>"#,
                r#"<p xml:lang="en">The owner of the real test does not state precisely the time of this part. This test uses estimates.</p>"#,
            ]
        );
    }

    /// The lines that the test of `format` has a candidate read above
    /// questions, and those that open each block of them.
    fn read_above(format: &Value) -> Vec<String> {
        let test = written_file(format, TEST);
        let read = test.lines().map(str::trim);
        let read = read.filter(|line| line.starts_with("<p ") || line.contains("rubric-block "));
        read.map(str::to_owned).collect()
    }
}
