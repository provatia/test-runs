//! The content packages the tests import, as their files' paths and bytes.

use std::fmt::Write as _;
use std::ops::RangeInclusive;

use provatia_test_cat_engine::TestCatEngine;

/// The files of the examination package, `content/examination`, with its
/// drawing left out of the test, so that the essay is its one item no
/// machine scores, and its solutions shown in a review that shows any.
pub(crate) fn essay_package() -> Vec<(String, Vec<u8>)> {
    examination_package(&[
        (
            r#"<qti-assessment-item-ref identifier="DRAWING" href="items/drawing.xml"/>"#,
            "",
        ),
        SHOW_SOLUTIONS,
    ])
}

/// As [`essay_package`], whose essay is worth `maximum`, and not 5.
pub(crate) fn essay_worth(maximum: u32) -> Vec<(String, Vec<u8>)> {
    with_document(&essay_package(), "items/essay.xml", |essay| {
        let declared = r#"normal-maximum="5""#;
        assert!(essay.contains(declared), "the essay holds {declared}");
        essay.replace(declared, &format!(r#"normal-maximum="{maximum}""#))
    })
}

/// What in the document of a test of one part is replaced by what for a
/// review to show its solutions.
const SHOW_SOLUTIONS: (&str, &str) = (
    r#"submission-mode="individual">"#,
    r#"submission-mode="individual">
    <qti-item-session-control show-solution="true"/>"#,
);

/// The files of the planets package, its solutions shown in a review that
/// shows any.
pub(crate) fn planets_with_solutions() -> Vec<(String, Vec<u8>)> {
    let (replaced, replacement) = SHOW_SOLUTIONS;
    with_test(&provatia_service_testing::content::files(), |test| {
        test.replace(replaced, replacement)
    })
}

/// The files of the examination package, `content/examination`, with the
/// first text of each of `replacements` in its test replaced by the second.
pub(crate) fn examination_package(replacements: &[(&str, &str)]) -> Vec<(String, Vec<u8>)> {
    with_test(
        &provatia_service_testing::content::package_files("examination"),
        |test| {
            replacements
                .iter()
                .fold(test.to_owned(), |test, (replaced, replacement)| {
                    assert!(test.contains(replaced), "the test holds {replaced}");
                    test.replace(replaced, replacement)
                })
        },
    )
}

/// `files` with the document of their test, `test.xml`, as `edit` writes it
/// from theirs.
pub(crate) fn with_test(
    files: &[(String, Vec<u8>)],
    edit: impl Fn(&str) -> String,
) -> Vec<(String, Vec<u8>)> {
    with_document(files, "test.xml", edit)
}

/// `files` with the document `edited`, as `edit` writes it from theirs.
pub(crate) fn with_document(
    files: &[(String, Vec<u8>)],
    edited: &str,
    edit: impl Fn(&str) -> String,
) -> Vec<(String, Vec<u8>)> {
    files
        .iter()
        .map(|(path, bytes)| {
            let bytes = if path == edited {
                edit(std::str::from_utf8(bytes).expect("a document is UTF-8")).into_bytes()
            } else {
                bytes.clone()
            };
            (path.clone(), bytes)
        })
        .collect()
}

/// The files of the planets package, whose test gives 25 for each correct
/// answer and computes `NILAI_AKHIR`, as a selection of two stages does: 60
/// parts of that `SCORE` over 500, and 40 of the score `SKD` over 550, which
/// comes from elsewhere.
pub(crate) fn second_stage_package() -> Vec<(String, Vec<u8>)> {
    with_test(&provatia_service_testing::content::files(), |test| {
        test.replace(
            "<qti-test-part",
            r#"<qti-outcome-declaration identifier="NILAI_AKHIR" view="candidate" cardinality="single" base-type="float"/>
  <qti-outcome-declaration identifier="SKD" interpretation="Nilai SKD" cardinality="single" base-type="float" external-scored="externalMachine" normal-minimum="0" normal-maximum="550"/>
  <qti-test-part"#,
        )
        .replace("<qti-sum>", r#"<qti-product><qti-base-value base-type="float">25</qti-base-value><qti-sum>"#)
        .replace("</qti-sum>", "</qti-sum></qti-product>")
        .replace(
            "</qti-outcome-processing>",
            r#"<qti-set-outcome-value identifier="NILAI_AKHIR">
      <qti-sum>
        <qti-product><qti-variable identifier="SKD"/><qti-base-value base-type="float">0.07272727272727272</qti-base-value></qti-product>
        <qti-product><qti-variable identifier="SCORE"/><qti-base-value base-type="float">0.12</qti-base-value></qti-product>
      </qti-sum>
    </qti-set-outcome-value>
  </qti-outcome-processing>"#,
        )
    })
}

/// The files of the adaptive package, `content/adaptive`, whose sections
/// `engine` selects, answering each stage at once.
pub(crate) fn adaptive_package(engine: &TestCatEngine) -> Vec<(String, Vec<u8>)> {
    provatia_service_testing::content::package_files("adaptive")
        .into_iter()
        .map(|(path, bytes)| {
            let text = || String::from_utf8(bytes.clone()).expect("the file is UTF-8");
            let edited = match path.as_str() {
                "test.xml" => text().replace("http://127.0.0.1:7310/", engine.url().as_str()),
                "cat/S1.json" => text().replace(r#""held": true"#, r#""held": false"#),
                _ => return (path, bytes),
            };
            assert_ne!(edited.as_bytes(), bytes, "{path} is edited");
            (path, edited.into_bytes())
        })
        .collect()
}

/// `files`, of [`numbered_package`] or [`timed_package`], whose section is
/// `S1`, with a maximum time of `seconds`.
pub(crate) fn sectioned(files: &[(String, Vec<u8>)], seconds: u32) -> Vec<(String, Vec<u8>)> {
    with_test(files, |test| {
        let limit = format!(
            r#"identifier="S1" title="Questions" visible="true"><qti-time-limits max-time="{seconds}"/>"#
        );
        let timed = test.replacen(
            r#"identifier="S" title="Questions" visible="true">"#,
            &limit,
            1,
        );
        assert_ne!(timed, test, "the test has the section S");
        timed
    })
}

/// `files`, of [`numbered_package`], whose test parts are `parts`, written
/// as QTI, in place of its one test part, so that the sections of `parts`
/// refer to its items as `items/q<number>.xml`.
pub(crate) fn with_test_parts(files: &[(String, Vec<u8>)], parts: &str) -> Vec<(String, Vec<u8>)> {
    with_test(files, |test| {
        let start = test
            .find("<qti-test-part")
            .expect("the test has a test part");
        let end =
            test.find("</qti-test-part>").expect("the test part ends") + "</qti-test-part>".len();
        format!("{}{parts}{}", &test[..start], &test[end..])
    })
}

/// The files of a package of the test `test`, whose one section holds the
/// items `items`, numbered, each a choice item at `items/q<number>.xml`.
pub(crate) fn numbered_package(test: &str, items: RangeInclusive<u32>) -> Vec<(String, Vec<u8>)> {
    let items = items
        .map(|number| {
            (
                format!("items/q{number}.xml"),
                format!(
                    r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="q{number}" title="Question {number}" adaptive="false" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-item-body>
    <qti-choice-interaction response-identifier="RESPONSE" max-choices="1">
      <qti-simple-choice identifier="A">Yes</qti-simple-choice>
      <qti-simple-choice identifier="B">No</qti-simple-choice>
    </qti-choice-interaction>
  </qti-item-body>
</qti-assessment-item>"#
                ),
            )
        })
        .collect::<Vec<_>>();
    package_of(test, &items)
}

/// The files of [`numbered_package`] with `items`, whose test has a maximum
/// time of `seconds`.
pub(crate) fn timed_package(items: RangeInclusive<u32>, seconds: u32) -> Vec<(String, Vec<u8>)> {
    with_test(&numbered_package("timed", items), |test| {
        test.replacen(
            "<qti-test-part",
            &format!(r#"<qti-time-limits max-time="{seconds}"/><qti-test-part"#),
            1,
        )
    })
}

/// The files of a package of the test `test`, whose one section holds the
/// items `items`, each a path and its document, in order.
pub(crate) fn package_of(test: &str, items: &[(String, String)]) -> Vec<(String, Vec<u8>)> {
    const QTI: &str = "http://www.imsglobal.org/xsd/imsqtiasi_v3p0";
    let mut references = String::new();
    let mut resources = String::new();
    let mut files = Vec::new();
    for (number, (path, item)) in items.iter().enumerate() {
        let number = number + 1;
        write!(
            references,
            r#"<qti-assessment-item-ref identifier="I{number}" href="{path}"/>"#
        )
        .expect("a string is written to");
        write!(
            resources,
            r#"<resource identifier="item-{number}" type="imsqti_item_xmlv3p0" href="{path}"><file href="{path}"/></resource>"#
        )
        .expect("a string is written to");
        files.push((path.clone(), item.clone().into_bytes()));
    }
    let document = format!(
        r#"<qti-assessment-test xmlns="{QTI}" identifier="{test}" title="Test {test}">
  <qti-test-part identifier="P" navigation-mode="nonlinear" submission-mode="individual">
    <qti-assessment-section identifier="S" title="Questions" visible="true">{references}</qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>"#
    );
    let manifest = format!(
        r#"<manifest xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imscp_v1p1" identifier="{test}-package">
  <metadata><schema>QTI Package</schema><schemaversion>3.0.0</schemaversion></metadata>
  <organizations/>
  <resources><resource identifier="test" type="imsqti_test_xmlv3p0" href="test.xml"><file href="test.xml"/></resource>{resources}</resources>
</manifest>"#
    );
    files.push(("test.xml".to_owned(), document.into_bytes()));
    files.push(("imsmanifest.xml".to_owned(), manifest.into_bytes()));
    files
}

/// The subjects a candidate of [`chosen_subjects`] took: 3 compulsory ones,
/// and the last 2 of 20 to choose from.
pub(crate) const SUBJECTS_TAKEN: [&str; 5] = [
    "SUBJECT_1",
    "SUBJECT_2",
    "SUBJECT_3",
    "SUBJECT_22",
    "SUBJECT_23",
];

/// The test of the examination package, which declares for candidates the
/// scores of 23 subjects, gives those of [`SUBJECTS_TAKEN`], and leaves the
/// others NULL.
pub(crate) fn chosen_subjects() -> Vec<(String, Vec<u8>)> {
    let mut declarations = String::new();
    let mut processing = "<qti-outcome-processing>".to_owned();
    for number in 1..=23 {
        let subject = format!("SUBJECT_{number}");
        let score = if SUBJECTS_TAKEN.contains(&subject.as_str()) {
            r#"<qti-base-value base-type="float">500</qti-base-value>"#
        } else {
            "<qti-null/>"
        };
        write!(
            declarations,
            r#"<qti-outcome-declaration identifier="{subject}" cardinality="single" base-type="float" view="candidate" interpretation="Subject {number}"/>"#
        )
        .expect("a string is written to");
        write!(
            processing,
            r#"<qti-set-outcome-value identifier="{subject}">{score}</qti-set-outcome-value>"#
        )
        .expect("a string is written to");
    }
    let total = r#"normal-maximum="12"/>"#;
    examination_package(&[
        (total, &format!("{total}{declarations}")),
        ("<qti-outcome-processing>", &processing),
    ])
}

/// The test of the examination package, its `SCORE` the sum of the section
/// scores of SKD CPNS, which the test sets, each declared for candidates
/// with its label, besides an outcome declared for no view.
pub(crate) fn section_scores() -> Vec<(String, Vec<u8>)> {
    let declared = |identifier: &str, maximum: u32, read: &str| {
        format!(
            r#"<qti-outcome-declaration identifier="{identifier}" cardinality="single" base-type="float" normal-maximum="{maximum}"{read}/>"#
        )
    };
    let read = |label: &str| format!(r#" view="candidate" interpretation="{label}""#);
    let set = |identifier: &str, value: &str| {
        format!(
            r#"<qti-set-outcome-value identifier="{identifier}">{value}</qti-set-outcome-value>"#
        )
    };
    let constant =
        |value: u32| format!(r#"<qti-base-value base-type="float">{value}</qti-base-value>"#);
    let sections = [
        ("TWK", 150, 95, "Tes Wawasan Kebangsaan"),
        ("TIU", 175, 115, "Tes Intelegensia Umum"),
        ("TKP", 225, 202, "Tes Karakteristik Pribadi"),
    ];
    let declarations: String = sections
        .iter()
        .map(|(identifier, maximum, _, label)| declared(identifier, *maximum, &read(label)))
        .chain([declared("RAW", 110, "")])
        .collect();
    let processing: String = sections
        .iter()
        .map(|(identifier, _, value, _)| set(identifier, &constant(*value)))
        .chain([set("RAW", &constant(1))])
        .collect();
    let total = set(
        "SCORE",
        r#"<qti-sum><qti-variable identifier="TWK"/><qti-variable identifier="TIU"/><qti-variable identifier="TKP"/></qti-sum>"#,
    );
    let summed = r#"<qti-set-outcome-value identifier="SCORE">
      <qti-sum>
        <qti-test-variables variable-identifier="SCORE"/>
      </qti-sum>
    </qti-set-outcome-value>"#;
    examination_package(&[
        (
            r#"normal-maximum="12"/>"#,
            &format!(r#"normal-maximum="550"{}/>{declarations}"#, read("Total")),
        ),
        (summed, &format!("{processing}{total}")),
    ])
}
