//! What a later version of an item changes, and the options that its scoring
//! names and an earlier one lacks.

use std::collections::BTreeSet;

use provatia_qti::ItemChange::{self, Explanation, Files, Guide, Key, Scoring, Text};
use provatia_qti::{AssessmentItem, AssetHref};

/// An item with each part that a version may change.
const RED: &str = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="red" title="Red" label="Easy" tool-name="Editor" adaptive="true" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier">
    <qti-correct-response><qti-value>A</qti-value></qti-correct-response>
    <qti-mapping><qti-map-entry map-key="A" mapped-value="1"/></qti-mapping>
  </qti-response-declaration>
  <qti-response-declaration identifier="WHY" cardinality="single" base-type="string"/>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier"/>
  <qti-item-body>
    <qti-rubric-block use="scoring" view="scorer" data-catalog-idref="guide"><qti-content-body><p>One point.</p><img src="model.png" alt="Model"/></qti-content-body></qti-rubric-block>
    <p>Which planet is red? <img src="planets.png" alt="Planets"/></p>
    <qti-choice-interaction response-identifier="RESPONSE">
      <qti-simple-choice identifier="A">Mars</qti-simple-choice>
      <qti-simple-choice identifier="B">Venus</qti-simple-choice>
    </qti-choice-interaction>
    <qti-feedback-block outcome-identifier="FEEDBACK" identifier="given" show-hide="show"><qti-content-body><p>Iron rusts.</p><img src="iron.png" alt="Iron"/></qti-content-body></qti-feedback-block>
    <qti-feedback-block outcome-identifier="FEEDBACK" identifier="again" show-hide="show"><qti-content-body><p>Why is that?</p><qti-extended-text-interaction response-identifier="WHY"/></qti-content-body></qti-feedback-block>
  </qti-item-body>
  <qti-catalog-info><qti-catalog id="guide"><qti-card support="spoken"><qti-html-content>Spoken guide</qti-html-content></qti-card></qti-catalog></qti-catalog-info>
  <qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/map_response.xml"/>
  <qti-modal-feedback outcome-identifier="FEEDBACK" identifier="given" show-hide="show"><qti-content-body>Well done.</qti-content-body></qti-modal-feedback>
</qti-assessment-item>"#;

fn read(document: &str) -> AssessmentItem {
    AssessmentItem::read(document).unwrap_or_else(|error| panic!("{document}: {error}"))
}

/// What the version of [`RED`] with each of `replaced` changes, whose file
/// `anew` holds other bytes.
fn changes(replaced: &[(&str, &str)], anew: &str) -> Vec<ItemChange> {
    let mut later = RED.to_owned();
    for (earlier, now) in replaced {
        assert_eq!(later.matches(earlier).count(), 1, "{earlier}");
        later = later.replace(earlier, now);
    }
    // A file is told by its bytes: those of `mars.png` are those of
    // `planets.png`.
    let bytes = |reference: AssetHref<'_>| reference.href.replace("mars.png", "planets.png");
    let bytes_now = |reference: AssetHref<'_>| {
        let is_anew = reference.href == anew;
        format!(
            "{}{}",
            bytes(reference),
            if is_anew { ", anew" } else { "" }
        )
    };
    let found = read(RED).changes_to(&read(&later), bytes, bytes_now);
    found.into_iter().collect()
}

/// qti/content-inspection#One part changed
/// qti/content-inspection#Feedback that asks changed
/// qti/content-inspection#Card of a guide
#[test]
fn each_part_that_a_version_changes_is_told_alone() {
    let cases: [(&str, &str, ItemChange); 14] = [
        ("<qti-value>A<", "<qti-value>B<", Key),
        (r#"mapped-value="1""#, r#"mapped-value="2""#, Scoring),
        (
            "<qti-mapping>",
            r#"<qti-mapping default-value="-1">"#,
            Scoring,
        ),
        ("map_response.xml", "match_correct.xml", Scoring),
        ("Which planet is red?", "Which planet is NOT red?", Text),
        (">Venus<", ">Saturn<", Text),
        (r#"alt="Planets""#, r#"alt="Two planets""#, Text),
        ("Why is that?", "Why?", Text),
        ("Iron rusts.", "It is red.", Explanation),
        (r#"alt="Iron""#, r#"alt="Rust""#, Explanation),
        ("Well done.", "Right.", Explanation),
        ("One point.", "Two points.", Guide),
        (r#"alt="Model""#, r#"alt="Answer""#, Guide),
        ("Spoken guide", "The guide, spoken", Explanation),
    ];
    for (earlier, now, change) in cases {
        assert_eq!(changes(&[(earlier, now)], ""), [change], "{now}");
    }
    for (file, change) in [
        ("planets.png", Files),
        ("iron.png", Explanation),
        ("model.png", Guide),
    ] {
        assert_eq!(changes(&[], file), [change], "{file}");
    }
}

/// Each part is from where it begins to where it ends.
///
/// qti/content-inspection#Part added or taken out
#[test]
fn each_part_that_one_of_two_versions_lacks_is_told_alone() {
    let added = [
        (
            "<qti-map-entry",
            r#"<qti-map-entry map-key="B" mapped-value="-1"/>"#,
        ),
        (
            r#"<qti-outcome-declaration identifier="SCORE""#,
            r#"<qti-outcome-declaration identifier="LEVEL" cardinality="single" base-type="float"/>"#,
        ),
        (
            "<qti-item-body>",
            r#"<qti-assessment-stimulus-ref identifier="passage" href="p.xml"/>"#,
        ),
        ("<p>Which", r#"<audio src="red.mp3" controls="controls"/>"#),
    ];
    let whole = added.iter().fold(RED.to_owned(), |whole, (place, part)| {
        whole.replace(place, &format!("{part}{place}"))
    });
    let cases: [(&str, &str, &[ItemChange]); 14] = [
        ("<qti-correct-response>", "</qti-correct-response>", &[Key]),
        (r#"<qti-map-entry map-key="B""#, "/>", &[Scoring]),
        (
            r#"<qti-outcome-declaration identifier="LEVEL""#,
            "/>",
            &[Scoring],
        ),
        ("<qti-response-processing", "/>", &[Scoring]),
        ("Which planet", "?", &[Text]),
        (
            r#"<qti-simple-choice identifier="B">"#,
            "</qti-simple-choice>",
            &[Text],
        ),
        ("<qti-assessment-stimulus-ref", "/>", &[Text]),
        (r#"<img src="planets.png""#, "/>", &[Text, Files]),
        ("<audio", "/>", &[Text, Files]),
        (
            r#"<qti-feedback-block outcome-identifier="FEEDBACK" identifier="given""#,
            "</qti-feedback-block>",
            &[Explanation],
        ),
        (r#"<img src="iron.png""#, "/>", &[Explanation]),
        (
            "<qti-modal-feedback",
            "</qti-modal-feedback>",
            &[Explanation],
        ),
        ("<qti-rubric-block", "</qti-rubric-block>", &[Guide]),
        (r#"<img src="model.png""#, "/>", &[Guide]),
    ];
    let told = |earlier: &str, later: &str| -> Vec<ItemChange> {
        let file = |reference: AssetHref<'_>| reference.href.to_owned();
        let found = read(earlier).changes_to(&read(later), file, file);
        found.into_iter().collect()
    };
    for (begins, ends, changes) in cases {
        let (before, part) = whole.split_once(begins).expect(begins);
        let (_, after) = part.split_once(ends).expect(ends);
        let without = format!("{before}{after}");
        assert_eq!(told(&whole, &without), changes, "{begins} taken out");
        assert_eq!(told(&without, &whole), changes, "{begins} added");
        let rescored = without.replace(r#"mapped-value="1""#, r#"mapped-value="2""#);
        let both: BTreeSet<ItemChange> = changes.iter().copied().chain([Scoring]).collect();
        let both = Vec::from_iter(both);
        assert_eq!(told(&whole, &rescored), both, "{begins} and a mapping");
    }
}

/// qti/content-inspection#Another title
/// qti/content-inspection#Picture of another name
#[test]
fn a_title_a_label_and_the_name_of_a_file_change_nothing() {
    for replaced in [
        (r#"title="Red""#, r#"title="Colours""#),
        (r#"label="Easy""#, r#"label="Hard""#),
        (r#"tool-name="Editor""#, r#"tool-name="Another""#),
        ("planets.png", "mars.png"),
    ] {
        assert_eq!(changes(&[replaced], ""), [], "{replaced:?}");
    }
}

#[test]
fn several_parts_and_a_block_moved_are_told() {
    let reworded = [(">Venus<", ">Saturn<"), ("<qti-value>A<", "<qti-value>B<")];
    assert_eq!(changes(&reworded, "iron.png"), [Key, Text, Explanation]);

    let explained = RED;
    let start = explained.find("<qti-feedback-block").expect("the block");
    let end = explained[start..]
        .find("</qti-feedback-block>")
        .expect("its end");
    let block = &explained[start..start + end + "</qti-feedback-block>".len()];
    let question = "<p>Which planet";
    let before = format!("{block}{question}");
    assert_eq!(
        changes(&[(block, ""), (question, &before)], ""),
        [Explanation]
    );
}

/// Another template draws other values, and with them another question.
#[test]
fn another_template_is_another_scoring_and_another_text() {
    let after = r#"base-type="identifier"/>
  <qti-item-body>"#;
    let templated = r#"base-type="identifier"/>
  <qti-template-declaration identifier="N" cardinality="single" base-type="integer"/>
  <qti-item-body>"#;
    assert_eq!(changes(&[(after, templated)], ""), [Scoring, Text]);
}

/// qti/content-inspection#Right answer added
/// qti/content-inspection#Wrong answer added
/// qti/content-inspection#Entry for no option
#[test]
fn an_option_that_only_the_later_version_offers_is_told_where_its_scoring_names_it() {
    let given = read(RED);
    let option = r#"<qti-simple-choice identifier="B">Venus</qti-simple-choice>"#;
    let added = format!(r#"{option}<qti-simple-choice identifier="D">Pluto</qti-simple-choice>"#);
    let entry = r#"<qti-map-entry map-key="A" mapped-value="1"/>"#;
    let mapped = |value: &str| {
        let added = format!(r#"<qti-map-entry map-key="D" mapped-value="{value}"/>"#);
        format!("{entry}{added}")
    };
    let (rewards, costs) = (mapped("1"), mapped("-1"));
    let cases: [(&str, &str, &[&str]); 4] = [
        ("<qti-value>A<", "<qti-value>D<", &["D"]),
        ("<qti-value>A<", "<qti-value>B<", &[]),
        (entry, &rewards, &["D"]),
        (entry, &costs, &[]),
    ];
    for (earlier, now, missing) in cases {
        let later = RED.replace(option, &added).replace(earlier, now);
        let later = read(&later);
        let expected: BTreeSet<String> = missing.iter().map(ToString::to_string).collect();
        assert_eq!(later.options_missing_in(&given), expected, "{now}");
        assert_eq!(later.options_missing_in(&later), BTreeSet::new(), "{now}");
    }
    // `D`, which neither offers, was worth a point before.
    let given = read(&RED.replace(entry, &rewards));
    let later = read(
        &RED.replace(entry, &rewards)
            .replace("<qti-value>A<", "<qti-value>B<"),
    );
    assert_eq!(later.options_missing_in(&given), BTreeSet::new());
}
