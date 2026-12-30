//! The test templates, listed and read as the release brings them, and what
//! does not fill one, refused before the kernel is asked.

use std::slice;

use provatia_authoring::templates::TEMPLATES;
use provatia_platform::access::Role;
use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::instance::Instance;
use crate::support::signed_in;

/// What ends the label of a score that is an estimate.
const ESTIMATE: &str = ", perkiraan simulasi (simulation estimate)";

/// platform/test-templates#Sections of a template
#[tokio::test]
async fn an_author_lists_the_templates_and_reads_the_sections_of_one() {
    let (instance, session) = signed_in(&[Role::Author]).await;

    let listed = instance.get("/v1/test-templates", &session).await;
    assert_eq!(listed.status(), StatusCode::OK, "{}", listed.text());
    let listed: Value = listed.json();
    let listed = listed["templates"].as_array().expect("the templates");
    let offered = TEMPLATES
        .iter()
        .map(|template| template.summary.id.as_str());
    let identifiers = listed.iter().map(|template| template["id"].clone());
    assert_eq!(
        identifiers.collect::<Vec<_>>(),
        offered.map(Value::from).collect::<Vec<_>>()
    );
    let first = &listed[0];
    assert_eq!(first["name"]["id"], "Kompetensi dasar CPNS");
    assert_eq!(first["parts"], Value::Null);

    let path = "/v1/test-templates/civil-service-basic-competence";
    let template = instance.get(path, &session).await;
    assert_eq!(template.status(), StatusCode::OK, "{}", template.text());
    let template: Value = template.json();
    assert_eq!(template["name"], first["name"]);
    let parts = template["parts"].as_array().expect("the test parts");
    assert_eq!(parts.len(), 1);
    assert_eq!(parts[0]["time_limit_seconds"], 100 * 60);
    let sections = parts[0]["sections"].as_array().expect("the sections");
    let sections = sections.iter().map(|section| {
        ["qti_identifier", "question_count", "points"].map(|member| section[member].clone())
    });
    assert_eq!(
        sections.collect::<Vec<_>>(),
        [
            [json!("TWK"), json!(30), json!(150.0)],
            [json!("TIU"), json!(35), json!(175.0)],
            [json!("TKP"), json!(45), json!(225.0)],
        ]
    );

    let unknown = instance
        .get("/v1/test-templates/driving-licence", &session)
        .await;
    assert_eq!(unknown.status(), StatusCode::NOT_FOUND);
    assert_eq!(unknown.json::<Value>()["code"], "not_found");
}

/// platform/test-templates#Score that is an estimate
#[tokio::test]
async fn a_template_names_the_scores_that_are_estimates_of_the_simulation() {
    let (instance, session) = signed_in(&[Role::Author]).await;
    let path = "/v1/test-templates/workplace-english-listening-and-reading";

    let template: Value = instance.get(path, &session).await.json();

    let estimates = template["estimated_scores"].as_array();
    let estimates = estimates.expect("the scores").iter();
    let names = estimates.filter_map(|label| label.as_str()?.strip_suffix(ESTIMATE));
    assert_eq!(
        names.collect::<Vec<_>>(),
        [
            "Total",
            "Total, CEFR",
            "Listening",
            "Listening, CEFR",
            "Reading",
            "Reading, CEFR"
        ]
    );
}

/// Stores a question set that presents 5 of its 20 items in the organisation
/// of `instance`, and one in another organisation, and returns both.
async fn sets_of_two_organizations(instance: &Instance) -> [&'static str; 2] {
    let other = instance.database.store_organization("Southfield").await;
    let sets = [
        "sec_00000000000000000000000007",
        "sec_00000000000000000000000008",
    ];
    let items = vec![json!({ "item": "itm_01m92pkxq2ebc9va3d6mefk9v4" }); 20];
    sqlx::query(
        "INSERT INTO question_sets (organization_id, section_id, version, qti_identifier,
                                    question_set, item_versions, answer_points)
         SELECT organization_id, CASE organization_id WHEN $4 THEN $2 ELSE $1 END, 1, 'RATIOS',
                $3, array_fill(1, ARRAY[20]), '[]'
         FROM organizations",
    )
    .bind(sets[0])
    .bind(sets[1])
    .bind(json!({ "title": "Ratios", "select": 5, "items": items }))
    .bind(other.uuid())
    .execute(&instance.database.pool)
    .await
    .expect("the question sets");
    sets
}

/// platform/test-templates#Section left empty
/// platform/test-templates#Page named in a request
/// platform/test-templates#Set that presents five of twenty
#[tokio::test]
async fn what_leaves_a_template_unfilled_is_refused_by_its_place() {
    let (instance, session) = signed_in(&[Role::Author]).await;
    let [ours, theirs] = sets_of_two_organizations(&instance).await;
    let question = json!({ "item": "itm_01m92pkxq2ebc9va3d6mefk9v4" });
    let set = |set: &str| json!({ "question_set": set });
    let section = |identifier: &str, questions: &[Value]| json!({ "qti_identifier": identifier, "questions": questions });
    let filled = |identifier: &str| section(identifier, slice::from_ref(&question));
    // TWK and TKP filled, and `others` after them.
    let civil = |others: &[Value]| {
        let sections = [&[filled("TWK"), filled("TKP")], others].concat();
        ("civil-service-basic-competence", sections)
    };
    let subtests = ["VERBAL", "KUANTITATIF", "MASALAH", "PETUNJUK_MASALAH"];
    let english = [
        "LISTENING1",
        "LISTENING2",
        "LISTENING3",
        "LISTENING4",
        "READING",
        "WRITING",
    ];

    for ((template, sections), field, told) in [
        (civil(&[]), "/sections", "TIU, which asks for 175 points"),
        (
            civil(&[section("TIU", &[])]),
            "/sections/2/questions",
            "TIU, which asks for 175 points",
        ),
        (
            civil(&[filled("TIU"), filled("TWK")]),
            "/sections/3/qti_identifier",
            "another section",
        ),
        (
            civil(&[filled("TIU"), filled("PU")]),
            "/sections/3/qti_identifier",
            "TWK, TIU, TKP",
        ),
        (
            civil(&vec![filled("TIU"); 99]),
            "/sections",
            "must be an array of 1 to 100 objects",
        ),
        (
            civil(&[section("TIU", &[question.clone(), set(ours)])]),
            "/sections/2/questions/1",
            "presents 5 of 20",
        ),
        (
            civil(&[section("TIU", &[set(theirs)])]),
            "/sections/2/questions/0",
            "no question set of the item bank",
        ),
        (
            civil(&[section("TIU", &[set(ours), set(ours)])]),
            "/sections/2/questions/1/question_set",
            "a test holds a set once",
        ),
        (
            (
                "scholarship-scholastic-aptitude",
                subtests.map(filled).to_vec(),
            ),
            "/sections/3/qti_identifier",
            "that asks for questions: VERBAL, KUANTITATIF, MASALAH",
        ),
        (
            ("english-for-university", english.map(filled).to_vec()),
            "/sections/5/questions",
            "2 questions, one for each place of WRITING, and holds 1",
        ),
    ] {
        let path = format!("/v1/test-templates/{template}/tests");
        let answer = instance
            .post(
                &path,
                &session,
                &json!({ "title": "Tryout", "sections": sections }),
            )
            .await;
        assert_eq!(
            answer.status(),
            StatusCode::UNPROCESSABLE_ENTITY,
            "{}",
            answer.text()
        );
        let problem: Value = answer.json();
        let errors = problem["errors"].as_array().expect("the invalid fields");
        let [error] = errors.as_slice() else {
            panic!("one field is refused: {problem}");
        };
        assert_eq!(error["field"], field, "{problem}");
        let detail = error["detail"].as_str().expect("a detail");
        assert!(detail.contains(told), "{detail}");
    }
}
