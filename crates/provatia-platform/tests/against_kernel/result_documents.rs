//! Results as documents of QTI Results Reporting 3.0: that of one attempt,
//! and those of an examination in an archive.

use std::collections::BTreeSet;
use std::io::{Cursor, Read as _};

use provatia_kernel_client::AttemptId;
use provatia_platform::access::Role;
use provatia_qti::xml::{self, Element, Node};
use provatia_service_testing::validate_against_schema;
use reqwest::header::CONTENT_TYPE;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use zip::ZipArchive;

use crate::instance::{Answer, PUBLIC_URL, SendChecked};
use crate::support::{
    Published, drawing_bytes, end, essay_package, essays_written, open_window, package_of,
    respond_to_each, section_scores, taken_attempt, the_attempt, with_document, with_test_parts,
    written_and_drawn,
};

/// The answer to a GET of `path` with `session`.
async fn get(published: &Published, session: &str, path: &str) -> Answer {
    published.instance.get(path, session).await
}

/// The path of the document of `attempt`.
fn path_of(attempt: &impl std::fmt::Display) -> String {
    format!("/v1/attempts/{attempt}/result/document")
}

/// The text of the document of `attempt` that `session` reads, once it is
/// valid against the XSD.
pub(crate) async fn document(published: &Published, session: &str, attempt: &AttemptId) -> String {
    let answer = get(published, session, &path_of(attempt)).await;
    assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
    assert_eq!(answer.headers()[CONTENT_TYPE], "application/xml");
    let text = answer.text().to_owned();
    validate_against_schema("imsqti_resultv3p0_v1p0.xsd", &text);
    text
}

/// The attribute `name` of `element`.
fn attribute<'e>(element: &'e Element, name: &str) -> Option<&'e str> {
    let attribute = element.attribute(None, name)?;
    Some(attribute.value.as_str())
}

/// The elements of `element` named `name`.
fn named<'e>(element: &'e Element, name: &str) -> Vec<&'e Element> {
    let elements = element.elements();
    elements.filter(|held| held.name.local == name).collect()
}

/// The variable `identifier` of `result`: its element, and its values.
fn variable<'e>(result: &'e Element, identifier: &str) -> (&'e Element, Vec<String>) {
    fn values(element: &Element) -> Vec<String> {
        let held = element.content.iter().flat_map(|node| match node {
            Node::Element(element) => values(element),
            Node::Text { text, .. } if text.trim().is_empty() => Vec::new(),
            Node::Text { text, .. } => vec![text.clone()],
        });
        held.collect()
    }
    let held = result
        .elements()
        .find(|held| attribute(held, "identifier") == Some(identifier))
        .unwrap_or_else(|| panic!("the result holds {identifier}"));
    (held, values(held))
}

/// An administrator's staff session of the organisation of `published`.
async fn administrator(published: &Published) -> String {
    published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await
}

/// platform/results-documents#Total and section scores
#[tokio::test]
async fn a_document_names_the_test_and_holds_each_outcome_as_it_is_declared() {
    let published = Published::of_package(&section_scores(), 1).await;
    let entry_token = published.started(published.entry()).await;
    let (token, attempt) = taken_attempt(&published, &entry_token).await;
    end(&token, &attempt).await;
    let session = administrator(&published).await;

    let text = document(&published, &session, &AttemptId::from(attempt.clone())).await;
    let root = xml::parse(&text).expect("a document");
    let context = named(&root, "context")[0];
    let record = published.entries().await[0]["candidate_record"].clone();
    assert_eq!(attribute(context, "sourcedId"), record.as_str());
    let identified = named(context, "sessionIdentifier")[0];
    assert_eq!(attribute(identified, "sourceID"), Some(PUBLIC_URL));
    assert_eq!(attribute(identified, "identifier"), Some(attempt.as_str()));
    let result = named(&root, "testResult")[0];
    assert_eq!(attribute(result, "identifier"), Some("examination-mars"));
    let declared = |identifier: &str| {
        let (element, values) = variable(result, identifier);
        let attributes = [
            "cardinality",
            "baseType",
            "normalMaximum",
            "view",
            "interpretation",
        ];
        (attributes.map(|name| attribute(element, name)), values)
    };
    let of = |maximum, view, label| [Some("single"), Some("float"), Some(maximum), view, label];
    assert_eq!(
        declared("SCORE"),
        (
            of("550", Some("candidate"), Some("Total")),
            vec!["412".to_owned()]
        )
    );
    assert_eq!(
        declared("TIU"),
        (
            of("175", Some("candidate"), Some("Tes Intelegensia Umum")),
            vec!["115".to_owned()]
        )
    );
    assert_eq!(
        declared("RAW"),
        (of("110", None, None), vec!["1".to_owned()])
    );
}

/// platform/results-documents#Attempt in progress
#[tokio::test]
async fn an_attempt_in_progress_has_no_document() {
    let published = Published::with_entries(1).await;
    let entry_token = published.started(published.entry()).await;
    let (_, attempt) = taken_attempt(&published, &entry_token).await;
    let session = administrator(&published).await;
    for path in [path_of(&attempt), format!("/v1/attempts/{attempt}/result")] {
        let refused = get(&published, &session, &path).await;
        assert_eq!(refused.status(), StatusCode::NOT_FOUND, "{path}");
        assert_eq!(refused.json::<Value>()["code"], "not_found");
    }
}

/// An item of `declarations` and the interaction `body`, scored 1 when it is
/// answered right.
fn item(identifier: &str, declarations: &str, body: &str) -> (String, String) {
    (
        format!("items/{identifier}.xml"),
        format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="{identifier}" title="{identifier}" adaptive="false" time-dependent="false">
  {declarations}
  <qti-item-body>{body}</qti-item-body>
  <qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct.xml"/>
</qti-assessment-item>"#
        ),
    )
}

/// The declaration of a response of `cardinality` whose right answer is
/// `right`, and of its score.
fn answered(cardinality: &str, right: &[&str]) -> String {
    let right = right.join("</qti-value><qti-value>");
    format!(
        r#"<qti-response-declaration identifier="RESPONSE" cardinality="{cardinality}" base-type="identifier"><qti-correct-response><qti-value>{right}</qti-value></qti-correct-response></qti-response-declaration>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float" normal-maximum="1"/>"#
    )
}

/// The options `A` and `B`.
const OPTIONS: &str = r#"<qti-simple-choice identifier="A">One</qti-simple-choice><qti-simple-choice identifier="B">Two</qti-simple-choice>"#;

/// A package of a test of an ordered and a single choice, `I1` and `I2`, and
/// of `I3`, which draws a number and is presented twice.
fn algebra() -> Vec<(String, Vec<u8>)> {
    let choice = |most| {
        format!(
            r#"<qti-choice-interaction response-identifier="RESPONSE" max-choices="{most}">{OPTIONS}</qti-choice-interaction>"#
        )
    };
    let order = format!(
        r#"<qti-order-interaction response-identifier="RESPONSE">{OPTIONS}</qti-order-interaction>"#
    );
    let drawn = format!(
        r#"{}
  <qti-template-declaration identifier="N" cardinality="single" base-type="integer"/>
  <qti-template-processing><qti-set-template-value identifier="N"><qti-base-value base-type="integer">7</qti-base-value></qti-set-template-value></qti-template-processing>"#,
        answered("multiple", &["A", "B"])
    );
    let files = package_of(
        "algebra-1",
        &[
            item("order", &answered("ordered", &["B", "A"]), &order),
            item("choice", &answered("single", &["B"]), &choice(1)),
            item("drawn", &drawn, &choice(2)),
        ],
    );
    with_test_parts(
        &files,
        r#"<qti-test-part identifier="P" navigation-mode="nonlinear" submission-mode="individual">
    <qti-assessment-section identifier="S" title="Questions" visible="true">
      <qti-assessment-item-ref identifier="I1" href="items/order.xml"/>
      <qti-assessment-item-ref identifier="I2" href="items/choice.xml"/>
    </qti-assessment-section>
    <qti-assessment-section identifier="T" title="Drawn" visible="true">
      <qti-selection select="2" with-replacement="true"/>
      <qti-assessment-item-ref identifier="I3" href="items/drawn.xml"/>
    </qti-assessment-section>
  </qti-test-part>"#,
    )
}

/// A list is of the cardinality its item declares, and an item that a
/// section presents twice has two results of one identifier.
///
/// platform/results-documents#Response to a choice
/// platform/results-documents#Credential without the content scope
#[tokio::test]
async fn an_item_result_holds_the_answer_the_scores_and_the_values_drawn() {
    let published = Published::of_package(&algebra(), 1).await;
    let entry_token = published.started(published.entry()).await;
    let (token, attempt) = taken_attempt(&published, &entry_token).await;
    for (key, response) in [
        ("I1", json!({ "list": { "identifier": ["B", "A"] } })),
        ("I2", json!({ "base": { "identifier": "B" } })),
        ("I3[2]", json!({ "list": { "identifier": ["A"] } })),
    ] {
        if key == "I3[2]" {
            provatia_kernel_testing::move_to_item(&token, &attempt, "I3[1]").await;
        }
        provatia_kernel_testing::move_to_item(&token, &attempt, key).await;
        respond_to_each(&token, &attempt, key, &json!({ "RESPONSE": response })).await;
    }
    end(&token, &attempt).await;
    let session = administrator(&published).await;
    let attempt = AttemptId::from(attempt);

    let text = document(&published, &session, &attempt).await;

    let root = xml::parse(&text).expect("a document");
    let results = named(&root, "itemResult");
    let placed: Vec<_> = results
        .iter()
        .map(|result| {
            ["identifier", "sequenceIndex", "sessionStatus"].map(|name| attribute(result, name))
        })
        .collect();
    let last = Some("final");
    assert_eq!(
        placed,
        [
            [Some("I1"), Some("1"), last],
            [Some("I2"), Some("2"), last],
            [Some("I3"), Some("3"), last],
            [Some("I3"), Some("4"), last],
        ]
    );
    let held = |place: usize, name: &str| {
        let (element, values) = variable(results[place], name);
        let kind = ["cardinality", "baseType"].map(|name| attribute(element, name));
        (element.name.local.clone(), kind, values.join(" "))
    };
    let a = |kind: &str, cardinality, base_type, values: &str| {
        (
            kind.to_owned(),
            [Some(cardinality), Some(base_type)],
            values.to_owned(),
        )
    };
    let response = |cardinality, values| a("responseVariable", cardinality, "identifier", values);
    assert_eq!(held(0, "RESPONSE"), response("ordered", "B A"));
    assert_eq!(held(1, "RESPONSE"), response("single", "B"));
    assert_eq!(held(3, "RESPONSE"), response("multiple", "A"));
    let score = |value| a("outcomeVariable", "single", "float", value);
    assert_eq!(
        [0, 1, 2, 3].map(|place| held(place, "SCORE")),
        ["1", "1", "0", "0"].map(score)
    );
    assert_eq!(held(1, "numAttempts").2, "1");
    assert!(held(1, "duration").2.parse::<f64>().is_ok());
    assert_eq!(
        held(3, "N"),
        a("templateVariable", "single", "integer", "7")
    );

    let issued = published
        .instance
        .platform_credential(&session, &["results:read"])
        .await;
    let alone = published
        .instance
        .request(Method::GET, &path_of(&attempt))
        .bearer_auth(issued["secret"].as_str().expect("a secret"))
        .send_checked()
        .await;
    assert_eq!(alone.status(), StatusCode::OK, "{}", alone.text());
    validate_against_schema("imsqti_resultv3p0_v1p0.xsd", alone.text());
    let root = xml::parse(alone.text()).expect("a document");
    assert_eq!(named(&root, "testResult").len(), 1);
    assert_eq!(named(&root, "itemResult").len(), 0);
}

/// platform/results-documents#Recorded answer
/// platform/results-documents#Essay not marked yet
#[tokio::test]
async fn a_document_names_a_file_by_its_path_and_an_essay_as_waiting_until_it_is_marked() {
    let published = written_and_drawn().await;
    let attempt = the_attempt(&published).await;
    let session = administrator(&published).await;
    let states = |text: &str| {
        let root = xml::parse(text).expect("a document");
        let state = |name: &str| {
            let results = named(&root, "itemResult").into_iter();
            let mut results =
                results.filter(|result| attribute(result, "identifier") == Some(name));
            let result = results.next().expect("the item's result");
            let status = attribute(result, "sessionStatus").expect("a status");
            (status.to_owned(), variable(result, "SCORE").1.concat())
        };
        let of_test = named(&root, "testResult")[0];
        let datestamp = attribute(of_test, "datestamp").expect("a time").to_owned();
        // The total rests on the drawing, which nobody marks here.
        assert_eq!(variable(of_test, "SCORE").1, [""; 0]);
        (datestamp, ["MOONS", "ESSAY", "DRAWING"].map(state))
    };
    let state = |status: &str, score: &str| (status.to_owned(), score.to_owned());
    let waiting = "pendingExternalScoring";

    let before = document(&published, &session, &attempt).await;

    let (first, of_items) = states(&before);
    assert_eq!(
        of_items,
        [state("final", "0"), state(waiting, ""), state(waiting, "")]
    );
    let root = xml::parse(&before).expect("a document");
    let drawing = named(&root, "itemResult")[2];
    let (_, path) = variable(drawing, "RESPONSE");
    let file = get(&published, &session, path.concat().trim()).await;
    assert_eq!(file.status(), StatusCode::OK, "{path:?}");
    assert_eq!(file.body(), drawing_bytes());

    let marker = published
        .staff_session("budi@example.org", &[Role::Marker])
        .await;
    let taken: Value = published.take_item(&marker, "ESSAY").await.json();
    let response = taken["id"].as_str().expect("an identifier");
    let answer = published
        .mark(&marker, response, &json!({ "SCORE": 4 }))
        .await;
    assert_eq!(answer.status(), StatusCode::CREATED, "{}", answer.text());

    let (second, of_items) = states(&document(&published, &session, &attempt).await);
    assert_eq!(
        of_items,
        [state("final", "0"), state("final", "4"), state(waiting, "")]
    );
    assert!(second > first, "{second} is later than {first}");
}

/// The essay package whose essay has as `SCORE` the sum of what a person gives
/// for `CONTENT` and for `LANGUAGE`.
fn essay_of_two_criteria() -> Vec<(String, Vec<u8>)> {
    let given = |outcome: &str, maximum: u8| {
        format!(
            r#"<qti-outcome-declaration identifier="{outcome}" cardinality="single" base-type="float" external-scored="human" normal-minimum="0" normal-maximum="{maximum}"/>"#
        )
    };
    let sum = r#"<qti-response-processing><qti-set-outcome-value identifier="SCORE"><qti-sum>
      <qti-variable identifier="CONTENT"/><qti-variable identifier="LANGUAGE"/>
    </qti-sum></qti-set-outcome-value></qti-response-processing>"#;
    with_document(&essay_package(), "items/essay.xml", |essay| {
        essay
            .replace(r#" external-scored="human""#, "")
            .replace(
                "<qti-item-body>",
                &format!(
                    "{}{}<qti-item-body>",
                    given("CONTENT", 3),
                    given("LANGUAGE", 2)
                ),
            )
            .replace("</qti-item-body>", &format!("</qti-item-body>{sum}"))
    })
}

/// platform/results#Essay of two criteria
#[tokio::test]
async fn an_essay_of_two_criteria_has_no_score_until_both_are_given() {
    let files = essay_of_two_criteria();
    let published = essays_written(1, &files, &json!({ "markers": 1 })).await;
    let attempt = the_attempt(&published).await;
    let session = administrator(&published).await;
    // Its score in the result, read alone, and in the document.
    let scores = async || {
        let path = format!("/v1/attempts/{attempt}/result");
        let result = published.instance.read(&path, &session).await;
        let items = result["items"].as_array().expect("the items");
        let listed = items.iter().find(|item| item["key"] == "ESSAY");
        let alone = published
            .instance
            .read(&format!("{path}/items/ESSAY"), &session)
            .await;
        let alone = alone["outcomes"].as_array().expect("the outcomes");
        let alone = alone.iter().find(|held| held["identifier"] == "SCORE");
        let text = document(&published, &session, &attempt).await;
        let root = xml::parse(&text).expect("a document");
        let written = named(&root, "itemResult")
            .into_iter()
            .find(|result| attribute(result, "identifier") == Some("ESSAY"))
            .map(|result| variable(result, "SCORE").1.concat());
        json!([
            listed.expect("the essay")["outcomes"].get("SCORE"),
            alone.expect("its score").get("value"),
            written,
        ])
    };

    assert_eq!(scores().await, json!([null, null, ""]));

    let marker = published
        .staff_session("budi@example.org", &[Role::Marker])
        .await;
    let taken: Value = published.take_item(&marker, "ESSAY").await.json();
    let response = taken["id"].as_str().expect("an identifier");
    let given = json!({ "CONTENT": 2, "LANGUAGE": 1 });
    let answer = published.mark(&marker, response, &given).await;
    assert_eq!(answer.status(), StatusCode::CREATED, "{}", answer.text());

    let score = json!({ "base": { "float": 3.0 } });
    assert_eq!(scores().await, json!([score, score, "3"]));
}

/// platform/results-documents#What a receiver learns
#[tokio::test]
async fn a_document_tells_nothing_of_the_candidate_but_the_identifiers() {
    let published = written_and_drawn().await;
    let attempt = the_attempt(&published).await;
    let record = published.entries().await[0]["candidate_record"].clone();
    let record = record.as_str().expect("a candidate record");
    let changed = published
        .instance
        .patch(
            &format!("/v1/candidate-records/{record}"),
            &published.session,
            &json!({
                "name": "Ani Wulandari",
                "reference": "2027-0118",
                "pnp_document": r#"<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0"><additional-testing-time><fixed-minutes>17</fixed-minutes></additional-testing-time></access-for-all-pnp>"#,
            }),
        )
        .await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    let session = administrator(&published).await;

    let text = document(&published, &session, &attempt).await;

    assert!(text.contains(record) && text.contains(attempt.as_str()));
    assert!(
        text.contains("Iron oxide in its dust"),
        "the answer: {text}"
    );
    for untold in [
        "Ani Wulandari",
        "2027-0118",
        "additional",
        "Check the dust",
        "candidateComment",
        "correctResponse",
    ] {
        assert!(!text.contains(untold), "{untold} in {text}");
    }
}

/// The documents of the archive that `session` exports of `published`, by
/// their names.
pub(crate) async fn exported(published: &Published, session: &str) -> Vec<(String, String)> {
    let path = format!(
        "/v1/examinations/{}/results/documents",
        published.examination
    );
    let answer = get(published, session, &path).await;
    assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
    assert_eq!(answer.headers()[CONTENT_TYPE], "application/zip");
    let mut archive = ZipArchive::new(Cursor::new(answer.body())).expect("an archive");
    (0..archive.len())
        .map(|place| {
            let mut file = archive.by_index(place).expect("a file");
            let mut text = String::new();
            file.read_to_string(&mut text).expect("a document");
            (file.name().expect("a name").into_owned(), text)
        })
        .collect()
}

/// platform/results-documents#Cancelled result asked for
/// platform/results-documents#Thirty attempts, one cancelled
/// platform/results-documents#Receiver that has to know who it is
#[tokio::test]
async fn an_archive_holds_the_document_of_each_result_but_a_cancelled_one() {
    const ENTRIES: usize = 30;
    let mut members = open_window();
    members["candidates_may_cancel"] = json!(true);
    let files = provatia_service_testing::content::files();
    let published = Published::by_administrator((&files, ENTRIES), &members).await;
    let mut attempts = Vec::new();
    for (entry, _) in &published.codes {
        let entry_token = published.started(*entry).await;
        let (token, attempt) = taken_attempt(&published, &entry_token).await;
        end(&token, &attempt).await;
        attempts.push((entry_token, attempt));
    }
    published
        .completed(i64::try_from(ENTRIES).expect("a count"))
        .await;
    let (entry_token, cancelled) = &attempts[7];
    let chosen = published
        .instance
        .request(
            Method::POST,
            &format!("/v1/entry/attempts/{cancelled}/choice"),
        )
        .bearer_auth(entry_token)
        .json(&json!({ "choice": "cancelled" }))
        .send_checked()
        .await;
    assert_eq!(chosen.status(), StatusCode::OK, "{}", chosen.text());
    let session = administrator(&published).await;

    let refused = get(&published, &session, &path_of(cancelled)).await;
    assert_eq!(refused.status(), StatusCode::CONFLICT);
    assert_eq!(refused.json::<Value>()["code"], "result_cancelled");

    let documents = exported(&published, &session).await;

    assert_eq!(documents.len(), ENTRIES - 1);
    let identifiers: BTreeSet<String> = documents
        .iter()
        .map(|(name, text)| {
            validate_against_schema("imsqti_resultv3p0_v1p0.xsd", text);
            let root = xml::parse(text).expect("a document");
            let session = named(named(&root, "context")[0], "sessionIdentifier")[0];
            let identifier = attribute(session, "identifier").expect("an identifier");
            assert_eq!(*name, format!("{identifier}.xml"));
            identifier.to_owned()
        })
        .collect();
    let recorded: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_records
         WHERE action = 'examination.export_results' AND resource = $1",
    )
    .bind(&published.examination)
    .fetch_one(&published.instance.database.pool)
    .await
    .expect("the audit trail");
    assert_eq!(recorded, 1);
    let table = format!("/v1/examinations/{}/results/export", published.examination);
    let rows = get(&published, &session, &table)
        .await
        .columns(["attempt_id", "status"]);
    let of_table: BTreeSet<String> = rows
        .into_iter()
        .filter(|[_, status]| status != "cancelled")
        .map(|[attempt, _]| attempt)
        .collect();
    assert_eq!(identifiers, of_table);
}
