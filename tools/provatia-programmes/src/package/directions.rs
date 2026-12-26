//! What a candidate reads above the questions of a section.

use quick_xml::escape::escape;

use super::element::{Element, element, line};
use crate::estimates::is_placeholder;
use crate::format_sheet::{FormatSheet, Part, Section};

/// What a value is called, in Indonesian and in English.
type Name = (&'static str, &'static str);

/// The directions of `section` of `part` of `sheet`, in Indonesian and in
/// English: which values that a candidate meets there are the simulation's
/// estimates, and what the sheet tells them of the real test; none where
/// there is neither.
pub(super) fn directions(sheet: &FormatSheet, part: &Part, section: &Section) -> Option<Element> {
    let estimates = of_section(section).into_iter().chain(of_part(sheet, part));
    let estimates = estimates.filter_map(|(is_estimated, name)| is_estimated.then_some(name));
    let (indonesian, english): (Vec<_>, Vec<_>) = estimates.unzip();
    let estimates = (!indonesian.is_empty()).then(|| {
        [
            format!("Perkiraan simulasi: {}.", indonesian.join(", ")),
            format!("Simulation estimate: {}.", english.join(", ")),
        ]
    });
    let told = section.told.iter().map(|of| [of.id.clone(), of.en.clone()]);
    let paragraphs: Vec<Element> = estimates
        .into_iter()
        .chain(told)
        .flat_map(|[id, en]| [("id", id), ("en", en)])
        .map(|(language, text)| line(format!(r#"p xml:lang="{language}""#), escape(text)))
        .collect();
    (!paragraphs.is_empty()).then(|| {
        element(
            r#"qti-rubric-block use="instructions" view="candidate""#,
            [element("qti-content-body", paragraphs)],
        )
    })
}

/// Whether each value of `section` that a candidate meets is a placeholder.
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
    [
        (
            questions.is_placeholder,
            ("jumlah soal", "the number of questions"),
        ),
        (
            question_kinds.iter().any(|kind| kind.is_placeholder),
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
            scoring.is_placeholder || is_placeholder(question_marks.as_ref()),
            ("nilai tiap jawaban", "the points of an answer"),
        ),
        (
            is_placeholder(question_minimum_time.as_ref()),
            (
                "waktu paling cepat untuk meninggalkan soal",
                "the least time of a question",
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
                "the least time of this part",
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
    use serde_json::json;

    use crate::package::TEST;
    use crate::test_material::{changed, cited, estimated, written_file};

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
        let test = written_file(&changed(part_of_its_time), TEST);
        let read = test.lines().map(str::trim);
        let read = read.filter(|line| line.starts_with("<p ") || line.contains("rubric-block "));
        let block = r#"<qti-rubric-block use="instructions" view="candidate">"#;
        assert_eq!(
            read.collect::<Vec<_>>(),
            [
                block,
                r#"<p xml:lang="id">Perkiraan simulasi: jumlah soal, waktu bagian ini.</p>"#,
                r#"<p xml:lang="en">Simulation estimate: the number of questions, the time of this part.</p>"#,
                block,
                r#"<p xml:lang="id">Tes aslinya &lt;lain&gt;.</p>"#,
                r#"<p xml:lang="en">The real test is &lt;another&gt;.</p>"#,
            ]
        );
    }
}
