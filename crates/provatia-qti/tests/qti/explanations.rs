//! An item as one version of it asked, explained by the version that scores
//! the answer.

use provatia_qti::content::BodyPart;
use provatia_qti::pnp::PnpDocument;
use provatia_qti::{AssessmentItem, AssetHref, View};

use crate::support;

/// The item whose body is `body`, with `after` behind it, which is adaptive,
/// so that feedback may ask.
fn item(body: &str, after: &str) -> AssessmentItem {
    let document = format!(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="mars" title="Mars" adaptive="true" time-dependent="false"><qti-response-declaration identifier="RED" cardinality="single" base-type="identifier"/><qti-response-declaration identifier="MOONS" cardinality="single" base-type="integer"/><qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier"/><qti-item-body>{body}</qti-item-body>{after}</qti-assessment-item>"#
    );
    AssessmentItem::read(&document).expect("the item reads")
}

/// The question that asks which planet is red, one option of which reads
/// `option`, with `explained` as its inline feedback.
fn choice(option: &str, explained: &str) -> String {
    format!(
        r#"<qti-choice-interaction response-identifier="RED"><qti-prompt>Which planet is red?</qti-prompt><qti-simple-choice identifier="A">{option}<qti-feedback-inline outcome-identifier="FEEDBACK" identifier="A" show-hide="show">{explained}</qti-feedback-inline></qti-simple-choice><qti-simple-choice identifier="B">Venus</qti-simple-choice></qti-choice-interaction>"#
    )
}

/// The item with the lines `added` of its document before those that begin
/// with `place`.
fn with(item: &AssessmentItem, place: &str, added: &str) -> AssessmentItem {
    let document = item.to_xml().replacen(place, &format!("{added}{place}"), 1);
    AssessmentItem::read(&document).expect("the item reads")
}

/// The explanation `content`.
fn explanation(content: &str) -> String {
    format!(
        r#"<qti-feedback-block outcome-identifier="FEEDBACK" identifier="A" show-hide="show"><qti-content-body><p>{content}</p></qti-content-body></qti-feedback-block>"#
    )
}

/// The guide `content` for scorers.
fn guide(content: &str) -> String {
    format!(
        r#"<qti-rubric-block use="scoring" view="scorer"><qti-content-body><p>{content}</p></qti-content-body></qti-rubric-block>"#
    )
}

/// The modal feedback `content`.
fn modal(content: &str) -> String {
    format!(
        r#"<qti-modal-feedback outcome-identifier="FEEDBACK" identifier="A" show-hide="show"><qti-content-body>{content}</qti-content-body></qti-modal-feedback>"#
    )
}

/// `asked` explained by `scored`, each file named with its version.
fn explained(asked: AssessmentItem, scored: AssessmentItem) -> AssessmentItem {
    let named = |version: &'static str| {
        move |reference: AssetHref<'_>| format!("{version}/{}", reference.href)
    };
    asked.explained_by(scored, named("asked"), named("scored"))
}

/// qti/content-inspection#Explanation corrected
#[test]
fn an_explanation_stands_where_the_scoring_version_has_it() {
    let version = |words: &str| {
        let body = [
            guide(&format!("Guide {words}")),
            choice("Mars", &format!("Inline {words}")),
            explanation(&format!("Block {words}")),
        ];
        item(&body.concat(), &modal(&format!("Modal {words}")))
    };
    let shown = explained(version("old"), version("new"));
    assert_eq!(shown.to_xml(), version("new").to_xml());
    assert_eq!(
        explained(version("old"), version("new").view(View::Scorer)).to_xml(),
        version("new").view(View::Scorer).to_xml()
    );
}

/// qti/content-inspection#Picture corrected at the same path
#[test]
fn a_picture_of_the_question_is_the_one_that_the_candidate_saw() {
    let picture = r#"<img src="mars.png" alt="Mars"/>"#;
    let version = || {
        let body = format!(
            "<p>{picture}</p>{}{}",
            choice("Mars", ""),
            explanation(picture)
        );
        item(&body, &modal(picture))
    };
    let shown = explained(version(), version()).to_xml();
    let named: Vec<&str> = shown
        .split("src=\"")
        .skip(1)
        .map(|rest| &rest[..10])
        .collect();
    assert_eq!(named, ["asked/mars", "scored/mar", "scored/mar"], "{shown}");
}

/// qti/content-inspection#Picture corrected at the same path
#[test]
fn every_file_of_the_question_is_the_one_that_the_candidate_was_given() {
    let explanation = explanation(r#"<span data-catalog-idref="signed">Mars</span>"#);
    let item = item(
        &format!("{}{explanation}", choice("Mars", "")),
        r#"<qti-catalog-info><qti-catalog id="signed"><qti-card support="sign-language"><qti-file-href mime-type="video/mp4">mars.mp4</qti-file-href></qti-card></qti-catalog></qti-catalog-info>"#,
    );
    let item = with(
        &item,
        "<qti-item-body>",
        r#"<qti-assessment-stimulus-ref identifier="passage" href="passage.xml"/><qti-companion-materials-info><qti-digital-material><qti-file-href>map.png</qti-file-href></qti-digital-material></qti-companion-materials-info><qti-stylesheet href="mars.css" type="text/css"/>"#,
    );
    let mut files = Vec::new();
    explained(item.clone(), item).rewrite_asset_references(|reference| {
        files.push(reference.href.to_owned());
        reference.href.to_owned()
    });
    files.sort();
    assert_eq!(
        files,
        [
            "asked/map.png",
            "asked/mars.css",
            "asked/passage.xml",
            "scored/mars.mp4"
        ]
    );
}

/// qti/content-inspection#Option reworded
#[test]
fn what_scores_is_that_of_the_scoring_version_beside_another_question() {
    let version = |option: &str, name: &str| {
        let item = item(&choice(option, ""), "");
        let item = with(
            &item,
            "<qti-response-declaration",
            &format!(
                r#"<qti-context-declaration identifier="{name}_CONTEXT" cardinality="single" base-type="integer"/><qti-response-declaration identifier="{name}_RESPONSE" cardinality="single" base-type="integer"/>"#
            ),
        );
        let item = with(
            &item,
            "<qti-outcome-declaration",
            &format!(
                r#"<qti-outcome-declaration identifier="{name}_OUTCOME" cardinality="single" base-type="integer"/>"#
            ),
        );
        let item = with(
            &item,
            "<qti-item-body>",
            &format!(
                r#"<qti-template-declaration identifier="{name}_TEMPLATE" cardinality="single" base-type="integer"/><qti-template-processing><qti-set-template-value identifier="{name}_TEMPLATE"><qti-base-value base-type="integer">1</qti-base-value></qti-set-template-value></qti-template-processing>"#
            ),
        );
        with(
            &item,
            "</qti-assessment-item>",
            &format!(
                r#"<qti-response-processing><qti-set-outcome-value identifier="{name}_OUTCOME"><qti-base-value base-type="integer">1</qti-base-value></qti-set-outcome-value></qti-response-processing>"#
            ),
        )
    };
    let shown = explained(version("Saturn", "OLD"), version("Mars", "NEW"));
    let mut scoring = version("Mars", "NEW");
    scoring.item_body = version("Saturn", "OLD").item_body;
    scoring.retain(
        |part| !matches!(part, BodyPart::FeedbackInline(_)),
        |_| true,
    );
    assert_eq!(shown.to_xml(), scoring.to_xml());
}

/// qti/content-inspection#Option reworded
#[test]
fn blocks_stand_behind_the_questions_that_they_explain() {
    let moons = r#"<p>It has <qti-text-entry-interaction response-identifier="MOONS"/> moons.</p>"#;
    let read = |words: &str| guide(words).replace("scorer", "candidate scorer");
    let old = [
        read("Read old"),
        choice("Saturn", "Inline old"),
        explanation("Red old"),
        guide("Guide old"),
        moons.to_owned(),
        explanation("Moons old"),
    ];
    let new = [
        guide("Guide new"),
        guide("Guide, further"),
        read("Read new"),
        choice("Mars", "Inline new"),
        explanation("Red new"),
        "<p>Go on.</p>".to_owned(),
        explanation("Red, further"),
        moons.to_owned(),
        explanation("Moons new"),
    ];
    let asked_alone = [
        guide("Guide new"),
        guide("Guide, further"),
        read("Read old"),
        choice("Saturn", "").replace(
            r#"<qti-feedback-inline outcome-identifier="FEEDBACK" identifier="A" show-hide="show"></qti-feedback-inline>"#,
            "",
        ),
        explanation("Red new"),
        explanation("Red, further"),
        moons.to_owned(),
        explanation("Moons new"),
    ];
    let shown = explained(
        item(&old.concat(), &modal("Modal old")),
        item(&new.concat(), &modal("Modal new")),
    );
    assert_eq!(
        shown.to_xml(),
        item(&asked_alone.concat(), &modal("Modal new")).to_xml()
    );
}

/// qti/content-inspection#Catalogs of one name
#[test]
fn the_cards_of_each_version_stay_its_own() {
    let version = |option: &str, words: &str| {
        let explanation = explanation(
            r#"<span data-catalog-idref="spoken">Red</span> <ssml:emphasis xmlns:ssml="http://www.w3.org/2001/10/synthesis"><b data-catalog-idref="spoken">Mars</b></ssml:emphasis>"#,
        );
        let picture = r#"<p data-catalog-idref="spoken">Look.</p>"#;
        let body = format!("{picture}{}{explanation}", choice(option, ""));
        let catalog = format!(
            r#"<qti-catalog-info><qti-catalog id="spoken"><qti-card support="spoken"><qti-html-content>{words}</qti-html-content></qti-card></qti-catalog></qti-catalog-info>"#
        );
        item(&body, &catalog)
    };
    let shown = explained(version("Saturn", "Asked."), version("Mars", "Scored."));
    let spoken = "<activate-as-option-set><spoken/></activate-as-option-set>";
    let pnp_document =
        PnpDocument::read(&support::pnp_document(spoken)).expect("the PNP document reads");
    let cards: Vec<(String, bool)> = shown
        .catalog_cards(&pnp_document)
        .into_iter()
        .map(|selected| {
            let is_scored = selected.card.to_xml().contains("Scored.");
            (selected.catalog.to_string(), is_scored)
        })
        .collect();
    assert_eq!(
        cards,
        [
            ("spoken".to_owned(), false),
            ("scored-spoken".to_owned(), true)
        ]
    );
    let shown = shown.to_xml();
    assert_eq!(shown.matches(r#"idref="spoken""#).count(), 1, "{shown}");
    assert_eq!(
        shown.matches(r#"idref="scored-spoken""#).count(),
        2,
        "{shown}"
    );
}

/// qti/content-inspection#Catalogs of one name
#[test]
fn only_the_cards_that_the_explanations_refer_to_come_with_them() {
    let catalog = |id: &str| {
        format!(
            r#"<qti-catalog id="{id}"><qti-card support="spoken"><qti-html-content>Mars.</qti-html-content></qti-card></qti-catalog>"#
        )
    };
    let body = format!(
        r#"<p data-catalog-idref="question">Look.</p>{}{}"#,
        choice("Mars", ""),
        explanation(r#"<span data-catalog-idref="explanation">Red</span>"#)
    );
    let catalogs = ["body", "question", "explanation"].map(catalog).concat();
    let scored = item(
        &body,
        &format!("<qti-catalog-info>{catalogs}</qti-catalog-info>"),
    );
    let scored = scored.to_xml().replace(
        "<qti-item-body>",
        r#"<qti-item-body data-catalog-idref="body">"#,
    );
    let scored = AssessmentItem::read(&scored).expect("the item reads");
    let shown = explained(item(&choice("Saturn", ""), ""), scored);
    let held = shown.catalog_info.expect("the catalogs").catalogs;
    let held: Vec<String> = held.iter().map(|catalog| catalog.id.to_string()).collect();
    assert_eq!(held, ["scored-explanation"]);
}

/// qti/content-inspection#Feedback that asks
#[test]
fn feedback_that_asks_is_a_part_of_the_question() {
    let version = |option: &str, words: &str| {
        let asking = explanation("").replace("<p></p>", &choice(option, ""));
        item(&format!("{asking}{}", explanation(words)), "")
    };
    let shown = explained(version("Saturn", "Old."), version("Jupiter", "New.")).to_xml();
    let holds = ["Saturn", "New.", "Jupiter", "Old."].map(|words| shown.contains(words));
    assert_eq!(holds, [true, true, false, false], "{shown}");
}

/// qti/content-inspection#Explanation taken out
#[test]
fn an_explanation_taken_out_is_shown_no_more() {
    let old = item(
        &format!("{}{}", choice("Mars", "Inline old"), explanation("Old.")),
        &modal("Modal old"),
    );
    let new = item(&choice("Mars", ""), "");
    assert_eq!(explained(old, new.clone()).to_xml(), new.to_xml());
}
