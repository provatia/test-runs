//! Starting attempts, and the activity trail.

use std::sync::Arc;

use provatia_service_testing::wait_for_locks;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::rescoring::{reader, rescore_accepted, revise_item};
use crate::results::supply;
use crate::schedules::schedule_of;
use crate::support::documents::{
    ESSAY, ITEM_TYPE, QTI, TEST_TYPE, essays, item, item_package, item_ref, package,
    processed_item_of, test, timed_planets,
};
use crate::support::operations::EVERY_SCOPE;
use crate::support::{
    CANDIDATE, CandidateAttempt, Tenant, choice, kernel_time, lock_table_against_changes, time_left,
};

/// The scopes of the tenant that starts attempts.
pub(crate) const SCOPES: [&str; 3] = ["content:write", "deliveries:write", "attempts:write"];

/// A tenant that may import content, create deliveries, and start
/// attempts, with a delivery of the planets test; returns the delivery's
/// identifier.
pub(crate) async fn delivery() -> (Tenant, String) {
    let tenant = Tenant::new(&SCOPES).await;
    let (_, id) = tenant.client.deliver_planets().await;
    (tenant, id)
}

/// The attempts of `delivery` that a client of `tenant` lists, which a
/// refused start leaves as they were.
pub(crate) async fn attempts(tenant: &Tenant, delivery: &str) -> Vec<Value> {
    let reader = tenant.client_with(&["attempts:read"]).await;
    let listed = reader
        .get(&format!("/v1/deliveries/{delivery}/attempts"))
        .await;
    assert_eq!(listed.status, StatusCode::OK, "{}", listed.text());
    listed.json()["data"]
        .as_array()
        .expect("a page of attempts")
        .clone()
}

/// The attempt of `delivery` that `tenant` starts with the body `body`.
async fn started(tenant: Tenant, delivery: String, body: &Value) -> CandidateAttempt {
    let started = tenant
        .client
        .post_json(&format!("/v1/deliveries/{delivery}/attempts"), body, None)
        .await;
    assert_eq!(started.status, StatusCode::CREATED, "{}", started.text());
    let started = started.json();
    CandidateAttempt {
        tenant: Arc::new(tenant),
        delivery,
        id: started["attempt"]["id"]
            .as_str()
            .expect("the attempt has an identifier")
            .to_owned(),
        token: started["candidate_session_token"]["token"]
            .as_str()
            .expect("a candidate session token is issued")
            .to_owned(),
    }
}

/// An item that declares the context variable `COHORT` and whose response
/// processing sets its outcomes `ENVIRONMENT` and `GROUP` to the environment
/// identifier and to `COHORT`.
fn context_item() -> String {
    processed_item_of(
        "context-reader",
        r#"<qti-context-declaration identifier="COHORT" cardinality="single" base-type="string"/>
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>
  <qti-outcome-declaration identifier="ENVIRONMENT" cardinality="single" base-type="string"/>
  <qti-outcome-declaration identifier="GROUP" cardinality="single" base-type="string"/>"#,
        r#"<qti-choice-interaction response-identifier="RESPONSE" max-choices="1">
      <qti-simple-choice identifier="ChoiceA">Venus</qti-simple-choice>
      <qti-simple-choice identifier="ChoiceB">Mars</qti-simple-choice>
    </qti-choice-interaction>"#,
        r#"<qti-set-outcome-value identifier="ENVIRONMENT">
      <qti-field-value field-identifier="environmentIdentifier"><qti-variable identifier="QTI_CONTEXT"/></qti-field-value>
    </qti-set-outcome-value>
    <qti-set-outcome-value identifier="GROUP"><qti-variable identifier="COHORT"/></qti-set-outcome-value>"#,
    )
}

/// A package of a test of [`context_item`] alone.
fn context_package() -> Vec<(String, Vec<u8>)> {
    package(&[
        (
            TEST_TYPE,
            "test.xml".to_owned(),
            test("context", &item_ref("I1", "items/item.xml")),
        ),
        (ITEM_TYPE, "items/item.xml".to_owned(), context_item()),
    ])
}

/// services/api-conventions#Location of what a request created
#[tokio::test]
async fn a_started_attempt_is_answered_with_the_path_that_reads_it() {
    let tenant = Tenant::new(&[&SCOPES[..], &["attempts:read"]].concat()).await;
    let (_, delivery) = tenant.client.deliver_planets().await;
    let started = tenant.client.post_attempt(&delivery, CANDIDATE, None).await;
    assert_eq!(started.status, StatusCode::CREATED);
    let attempt = started.json()["attempt"]["id"].clone();
    let location = started.header("location");
    assert_eq!(
        json!(location),
        json!(format!("/v1/attempts/{}", attempt.as_str().unwrap_or("")))
    );
    assert_eq!(tenant.client.get(location).await.json()["id"], attempt);
}

/// kernel/attempts#New attempt
/// kernel/attempts#Unknown candidate identifier
#[tokio::test]
async fn a_new_attempt_is_in_progress_with_no_item_presented_and_a_token_of_its_tenant() {
    let (tenant, delivery) = delivery().await;
    let response = tenant.client.post_attempt(&delivery, CANDIDATE, None).await;
    assert_eq!(response.status, StatusCode::CREATED);
    let started = response.json();
    let attempt = &started["attempt"];
    assert_eq!(
        (
            &attempt["delivery"],
            &attempt["candidate"],
            &attempt["state"],
            &attempt["items_presented"]
        ),
        (
            &json!(delivery),
            &json!(CANDIDATE),
            &json!("in_progress"),
            &json!(0)
        ),
        "no item is presented before the candidate asks for one"
    );
    let token = started["candidate_session_token"]["token"]
        .as_str()
        .expect("a candidate session token is issued");
    assert!(
        token.starts_with(&format!("{}_", tenant.client.tenant())),
        "the candidate session token begins with the tenant: {token}"
    );
    let listed = attempts(&tenant, &delivery).await;
    let ids: Vec<&Value> = listed.iter().map(|listed| &listed["id"]).collect();
    assert_eq!(ids, [&attempt["id"]]);
}

/// What the runtime keeps of each item before it is presented never
/// changes, so it is stored once, in the item's plan row, beside the item
/// key, whose reference it does not repeat, and the attempt record that
/// every change writes holds only the test-level part.
#[tokio::test]
async fn the_item_instances_are_stored_with_the_plan_and_not_in_the_record() {
    let attempt = CandidateAttempt::start().await;
    let database = attempt.tenant.database();
    let instances: Vec<Value> =
        sqlx::query_scalar("SELECT instance FROM attempt_plans ORDER BY plan_index")
            .fetch_all(&database)
            .await
            .expect("the plan is read");
    assert_eq!(
        instances.len(),
        3,
        "each of the planets test's items has one"
    );
    for instance in &instances {
        let fields: Vec<&String> = instance["state"]
            .as_object()
            .expect("a plan row holds the runtime's instance part")
            .keys()
            .collect();
        assert_eq!(fields, ["seed"]);
    }
    let test_session: Value = sqlx::query_scalar("SELECT test_session FROM attempts")
        .fetch_one(&database)
        .await
        .expect("the record is read");
    let record: Vec<&String> = test_session["state"]
        .as_object()
        .expect("the record holds the runtime's test-level part")
        .keys()
        .collect();
    assert_eq!(
        record,
        [
            "clock",
            "context",
            "given",
            "outcomes",
            "planLength",
            "position",
            "processed",
            "random",
            "state",
            "suspended",
            "testDurationMilliseconds",
            "testGrantedMilliseconds",
            "testPart"
        ]
    );
}

/// The plan's indexes are the runtime's item positions, so a plan whose
/// order is not the test's is not used.
#[tokio::test]
async fn an_attempt_whose_stored_plan_is_out_of_order_is_not_restored() {
    let attempt = CandidateAttempt::start().await;
    // No kernel stores a plan out of order, so only the database makes one,
    // in three steps, since a plan names each item key once at every step.
    for (from, to) in [("I1", "I0"), ("I2", "I1"), ("I0", "I2")] {
        sqlx::query("UPDATE attempt_plans SET item_key = $2 WHERE item_key = $1")
            .bind(from)
            .bind(to)
            .execute(&attempt.tenant.database())
            .await
            .expect("the plan is reordered");
    }
    let response = attempt.item().await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::INTERNAL_SERVER_ERROR, json!("internal_error"))
    );
}

/// The delivery holds its test's plan, so starting an attempt reads no test
/// document.
#[tokio::test]
async fn an_attempt_start_reads_no_test_document_the_instance_holds() {
    let tenant = Tenant::logging_statements(&SCOPES).await;
    let (_, delivery) = tenant.client.deliver_planets().await;
    for candidate in ["candidate-1", "candidate-2"] {
        tenant.client.start_attempt(&delivery, candidate).await;
    }
    let statements = tenant
        .statements_once(|statements| {
            statements
                .iter()
                .filter(|statement| statement.message.contains("INSERT INTO attempt_plans"))
                .count()
                == 2
        })
        .await;
    let test_reads = statements
        .iter()
        .filter(|statement| {
            statement
                .message
                .contains("SELECT version, root_id, path, memory, document FROM content_versions")
        })
        .count();
    assert_eq!(
        test_reads, 1,
        "the test document is read once, when the delivery is created"
    );
}

/// kernel/attempts#Two starts at once
#[tokio::test]
async fn two_starts_at_once_return_one_attempt_with_two_tokens() {
    let (tenant, delivery) = delivery().await;
    // Both requests have found no attempt to return when the first stores its
    // own: neither may store one while the test holds the table.
    let database = tenant.database();
    let held = lock_table_against_changes(&database, "attempts").await;
    let (first, second, ()) = tokio::join!(
        tenant.client.post_attempt(&delivery, CANDIDATE, None),
        tenant.client.post_attempt(&delivery, CANDIDATE, None),
        async {
            wait_for_locks(&database, 2).await;
            held.rollback().await.expect("the table is released");
        }
    );
    let mut statuses = [first.status, second.status];
    statuses.sort();
    assert_eq!(statuses, [StatusCode::OK, StatusCode::CREATED]);
    let (first, second) = (first.json(), second.json());
    assert_eq!(first["attempt"], second["attempt"]);
    assert_ne!(
        first["candidate_session_token"]["token"],
        second["candidate_session_token"]["token"]
    );
}

/// services/api-conventions#Repeated attempt start
#[tokio::test]
async fn a_second_start_for_the_candidate_returns_the_open_attempt_with_a_new_token() {
    let (tenant, delivery) = delivery().await;
    let first = tenant
        .client
        .post_attempt(&delivery, CANDIDATE, None)
        .await
        .json();
    let again = tenant.client.post_attempt(&delivery, CANDIDATE, None).await;
    assert_eq!(again.status, StatusCode::OK);
    let again = again.json();
    assert_eq!(again["attempt"], first["attempt"]);
    assert_ne!(
        again["candidate_session_token"]["token"],
        first["candidate_session_token"]["token"]
    );

    let other = tenant
        .client
        .post_attempt(&delivery, "candidate-9b21", None)
        .await;
    assert_eq!(other.status, StatusCode::CREATED);
    assert_ne!(other.json()["attempt"]["id"], first["attempt"]["id"]);

    let repeat = tenant
        .client
        .post_attempt(&delivery, "candidate-c4d0", Some("start-c4d0"))
        .await;
    assert_eq!(repeat.status, StatusCode::CREATED);
    let repeated = tenant
        .client
        .post_attempt(&delivery, "candidate-c4d0", Some("start-c4d0"))
        .await;
    assert_eq!(
        (repeated.status, &repeated.json()["attempt"]),
        (StatusCode::OK, &repeat.json()["attempt"])
    );
    assert_ne!(
        repeated.json()["candidate_session_token"]["token"],
        repeat.json()["candidate_session_token"]["token"],
        "a repeated start issues a new candidate session token"
    );
}

/// A second start returns the open attempt and gives it nothing.
///
/// kernel/attempts#Environment identifier
/// kernel/attempts#Declared context variable
#[tokio::test]
async fn the_items_of_an_attempt_read_the_environment_and_context_values_it_started_with() {
    let tenant = Tenant::new(&crate::support::SCOPES).await;
    let (_, delivery) = tenant.client.deliver(&context_package()).await;
    let body = json!({
        "candidate": CANDIDATE,
        "environment_identifier": "lab-3",
        "context_values": { "COHORT": { "base": { "string": "B2" } } }
    });
    let attempt = started(tenant, delivery, &body).await;
    let again = attempt
        .tenant
        .client
        .post_attempt_with(
            &attempt.delivery,
            &json!({
                "candidate": CANDIDATE,
                "environment_identifier": "lab-4",
                "context_values": { "COHORT": { "base": { "string": "C1" } } },
                "preview": true
            }),
            None,
        )
        .await;
    assert_eq!(
        (again.status, &again.json()["attempt"]["id"]),
        (StatusCode::OK, &json!(attempt.id))
    );
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    assert_eq!(
        attempt.save("I1", "save-1", 0, "ChoiceB").await.status,
        StatusCode::OK
    );
    assert_eq!(attempt.submit("I1", 1).await.status, StatusCode::OK);
    assert_eq!(attempt.end().await.status, StatusCode::OK);
    let result = attempt
        .tenant
        .client
        .get(&format!("/v1/attempts/{}/result", attempt.id))
        .await
        .json();
    assert_eq!(
        result["items"][0]["outcomes"],
        json!({
            "ENVIRONMENT": { "base": { "string": "lab-3" } },
            "GROUP": { "base": { "string": "B2" } }
        })
    );
}

/// kernel/attempts#Context values that no declaration takes
#[tokio::test]
async fn a_start_with_context_values_its_test_does_not_declare_is_refused_naming_each() {
    let tenant = Tenant::new(&SCOPES).await;
    let (_, delivery) = tenant.client.deliver(&context_package()).await;
    let body = json!({
        "candidate": CANDIDATE,
        "context_values": {
            "COHORT": { "base": { "integer": 2 } },
            "QTI_CONTEXT": { "record": [] },
            "REGION": { "base": { "string": "EU" } }
        }
    });
    let is_refused = async || {
        let refused = tenant
            .client
            .post_attempt_with(&delivery, &body, None)
            .await;
        assert_eq!(
            (refused.status, refused.code()),
            (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request"))
        );
        assert_eq!(
            refused.json()["errors"]
                .as_array()
                .expect("the problem lists the faults")
                .iter()
                .map(|error| error["field"].clone())
                .collect::<Vec<_>>(),
            [
                json!("/context_values/COHORT"),
                json!("/context_values/QTI_CONTEXT"),
                json!("/context_values/REGION")
            ]
        );
    };
    is_refused().await;
    assert_eq!(attempts(&tenant, &delivery).await, Vec::<Value>::new());
    tenant.client.start_attempt(&delivery, CANDIDATE).await;
    is_refused().await;
}

/// The attempts of two candidates, started before and after the rescoring,
/// each with a value that the version of the other does not declare.
///
/// kernel/attempts#Start repeated after a rescoring
#[tokio::test]
async fn a_start_repeated_after_a_rescoring_returns_the_attempt_it_started() {
    let tenant = Tenant::new(&crate::support::SCOPES).await;
    let (_, delivery) = tenant.client.deliver(&context_package()).await;
    let start_of = |candidate: &str, variable: &str| {
        let value = json!({ "base": { "string": "B2" } });
        json!({ "candidate": candidate, "context_values": { variable: value } })
    };
    let before = start_of(CANDIDATE, "COHORT");
    let attempt = started(tenant, delivery, &before).await;
    let reader = reader(&attempt).await;
    let renamed = context_item().replace("COHORT", "REGION");
    let (item, version) = revise_item(&attempt, &reader, "items/item.xml", &renamed).await;
    rescore_accepted(&attempt, &item, version).await;
    let client = &attempt.tenant.client;
    let after = start_of("candidate-9b21", "REGION");
    let (later, _) = client.start_attempt_with(&attempt.delivery, &after).await;
    for (id, body) in [(&attempt.id, &before), (&later, &after)] {
        let again = client
            .post_attempt_with(&attempt.delivery, body, None)
            .await;
        assert_eq!(again.status, StatusCode::OK, "{}", again.text());
        assert_eq!(again.json()["attempt"]["id"], json!(id));
    }
}

/// A package of a test of the parts `physics`, of the item `I1`, and
/// `chemistry`, of the item `I2`, each presented to whoever's context variable
/// `SUBJECTS` holds its identifier.
fn subjects() -> Vec<(String, Vec<u8>)> {
    let part = |subject: &str, reference: &str| {
        format!(
            r#"<qti-test-part identifier="{subject}" navigation-mode="nonlinear" submission-mode="individual">
    <qti-pre-condition>
      <qti-and>
        <qti-not><qti-is-null><qti-variable identifier="SUBJECTS"/></qti-is-null></qti-not>
        <qti-member><qti-base-value base-type="identifier">{subject}</qti-base-value><qti-variable identifier="SUBJECTS"/></qti-member>
      </qti-and>
    </qti-pre-condition>
    <qti-assessment-section identifier="S-{subject}" title="{subject}" visible="true">{}</qti-assessment-section>
  </qti-test-part>"#,
            item_ref(reference, "items/item.xml")
        )
    };
    let test = format!(
        r#"<qti-assessment-test xmlns="{QTI}" identifier="subjects" title="Subjects">
  <qti-context-declaration identifier="SUBJECTS" cardinality="multiple" base-type="identifier"/>
  {}
  {}
</qti-assessment-test>"#,
        part("physics", "I1"),
        part("chemistry", "I2")
    );
    package(&[
        (TEST_TYPE, "test.xml".to_owned(), test),
        (
            ITEM_TYPE,
            "items/item.xml".to_owned(),
            item("planet", "Red planet", None),
        ),
    ])
}

/// The body of a start for a candidate who chose the test parts `subjects`.
fn of_subjects(subjects: &[&str]) -> Value {
    json!({
        "candidate": CANDIDATE,
        "context_values": { "SUBJECTS": { "list": { "identifier": subjects } } },
    })
}

/// The refused start leaves its idempotency key free as well.
///
/// kernel/attempts#Candidate who has chosen no part
#[tokio::test]
async fn a_start_that_would_present_nothing_starts_no_attempt_until_a_part_is_chosen() {
    let tenant = Tenant::new(&SCOPES).await;
    let (_, delivery) = tenant.client.deliver(&subjects()).await;
    let start = async |body: &Value| {
        let key = Some("start-1");
        tenant.client.post_attempt_with(&delivery, body, key).await
    };

    for body in [json!({ "candidate": CANDIDATE }), of_subjects(&[])] {
        let refused = start(&body).await;
        assert_eq!(
            (refused.status, refused.code()),
            (StatusCode::CONFLICT, json!("nothing_presented"))
        );
    }
    assert_eq!(attempts(&tenant, &delivery).await, Vec::<Value>::new());

    let started = start(&of_subjects(&["chemistry"])).await;
    assert_eq!(started.status, StatusCode::CREATED, "{}", started.text());
    assert_eq!(started.json()["attempt"]["position"], "I2");
}

/// kernel/attempts#Chosen part that closed before the start
#[tokio::test]
async fn a_start_after_every_part_its_candidate_chose_has_closed_is_refused() {
    let tenant = Tenant::new(&SCOPES).await;
    let now = kernel_time(&tenant.database()).await;
    let schedule = schedule_of(["physics", "chemistry"], now, [-60, -30, 600]);
    let (_, delivery) = tenant
        .client
        .deliver_with(&subjects(), &json!({ "part_schedule": schedule }))
        .await;
    let start = async |chosen: &[&str]| {
        let body = of_subjects(chosen);
        tenant
            .client
            .post_attempt_with(&delivery, &body, None)
            .await
    };

    let late = start(&["physics"]).await;
    let in_time = start(&["physics", "chemistry"]).await;

    assert_eq!(
        (late.status, late.code()),
        (StatusCode::CONFLICT, json!("nothing_presented"))
    );
    assert_eq!(in_time.status, StatusCode::CREATED, "{}", in_time.text());
    assert_eq!(in_time.json()["attempt"]["position"], "I2");
}

/// kernel/attempts#Preview of a test by an author
/// kernel/events#Preview attempt completes
#[tokio::test]
async fn a_preview_attempt_scores_as_any_other_and_marks_its_result_and_events() {
    let mut results = Vec::new();
    for preview in [true, false] {
        let tenant = Tenant::new(&[
            "content:write",
            "deliveries:write",
            "attempts:write",
            "attempts:read",
            "results:read",
            "events:read",
        ])
        .await;
        let (_, delivery) = tenant.client.deliver_planets().await;
        let body = json!({ "candidate": CANDIDATE, "preview": preview });
        let attempt = started(tenant, delivery, &body).await;
        assert_eq!(attempt.item().await.status, StatusCode::OK);
        let saved = attempt.save("I1", "save-1", 0, "ChoiceB").await;
        assert_eq!(saved.status, StatusCode::OK);
        assert_eq!(attempt.submit("I1", 1).await.status, StatusCode::OK);
        assert_eq!(attempt.end().await.status, StatusCode::OK);

        let client = &attempt.tenant.client;
        let returned = client
            .post_attempt(&attempt.delivery, CANDIDATE, None)
            .await
            .json();
        assert_eq!(
            returned["attempt"]["preview"],
            json!(false),
            "a start without preview after the completed attempt starts an ordinary one"
        );
        let retrieved = client.get(&format!("/v1/attempts/{}", attempt.id)).await;
        assert_eq!(
            retrieved.json()["preview"],
            json!(preview),
            "{}",
            retrieved.text()
        );
        let result = client
            .get(&format!("/v1/attempts/{}/result", attempt.id))
            .await
            .json();
        assert_eq!(result["preview"], json!(preview));
        let events = client
            .events(
                "attempt.started,attempt.completed,result.created,result.finalized",
                |events| events.len() == 5,
            )
            .await;
        let marks: Vec<(&Value, &Value)> = events
            .iter()
            .map(|event| (&event["type"], &event["preview"]))
            .collect();
        assert_eq!(
            marks,
            [
                (&json!("attempt.started"), &json!(preview)),
                (&json!("attempt.completed"), &json!(preview)),
                (&json!("result.created"), &json!(preview)),
                (&json!("result.finalized"), &json!(preview)),
                (&json!("attempt.started"), &json!(false)),
            ]
        );
        let items: Vec<(Value, Value)> = result["items"]
            .as_array()
            .expect("the result lists its items")
            .iter()
            .map(|item| (item["key"].clone(), item["outcomes"].clone()))
            .collect();
        results.push((result["test_outcomes"].clone(), items));
    }
    assert_eq!(
        results[0], results[1],
        "the preview's result holds the outcomes of the same responses in an ordinary attempt"
    );
}

#[tokio::test]
async fn the_events_of_the_scores_given_to_a_preview_are_marked() {
    let tenant = Tenant::new(&EVERY_SCOPE).await;
    let (_, delivery) = tenant.client.deliver(&essays(ESSAY, 1)).await;
    let body = json!({ "candidate": CANDIDATE, "preview": true });
    let attempt = started(tenant, delivery, &body).await;
    attempt.write_essays(&[1]).await;
    assert_eq!(attempt.end().await.status, StatusCode::OK);
    let client = &attempt.tenant.client;
    for points in [2.0, 3.0] {
        let given = json!({ "base": { "float": points } });
        let supplied = supply(client, &attempt, "SCORE", given).await;
        assert_eq!(supplied.status, StatusCode::OK, "{}", supplied.text());
    }
    let types = "result.finalized,result.revised";
    let events = client.events(types, |events| events.len() == 2).await;
    assert!(
        events.iter().all(|event| event["preview"] == json!(true)),
        "{events:?}"
    );
}

/// kernel/attempts#Monitoring an examination
#[tokio::test]
async fn the_attempts_in_progress_of_a_delivery_are_listed_with_their_position_and_time_left() {
    let attempt = CandidateAttempt::start_of_package(&timed_planets(
        r#"<qti-time-limits max-time="1200"/>"#,
        "",
    ))
    .await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    let saved = attempt.save("I1", "save-1", 0, "ChoiceB").await;
    assert_eq!(saved.status, StatusCode::OK);
    let client = &attempt.tenant.client;
    let (other, token) = client
        .start_attempt(&attempt.delivery, "candidate-9b21")
        .await;
    let ended = client
        .send(
            client
                .api
                .request(Method::POST, &format!("/v1/attempts/{other}/end"))
                .bearer_auth(&token),
        )
        .await;
    assert_eq!(ended.status, StatusCode::OK);

    let path = format!("/v1/deliveries/{}/attempts", attempt.delivery);
    let listed = client
        .send(
            client
                .request(Method::GET, &path)
                .query(&[("state", "in_progress")]),
        )
        .await;
    assert_eq!(listed.status, StatusCode::OK, "{}", listed.text());
    let listed = listed.json();
    let data = listed["data"].as_array().expect("a page of attempts");
    assert_eq!(data.len(), 1, "{listed}");
    let monitored = &data[0];
    assert_eq!(
        (
            &monitored["id"],
            &monitored["state"],
            &monitored["position"],
            &monitored["items_presented"],
            &monitored["items_responded"]
        ),
        (
            &json!(attempt.id),
            &json!("in_progress"),
            &json!("I1"),
            &json!(1),
            &json!(1)
        )
    );
    let left = time_left(monitored, "planets").expect("the test's time left is reported");
    assert!((1_100.0..=1_200.0).contains(&left), "{monitored}");

    let retrieved = client.get(&format!("/v1/attempts/{}", attempt.id)).await;
    assert_eq!(retrieved.status, StatusCode::OK);
    let retrieved = retrieved.json();
    assert_eq!(
        (&retrieved["position"], &retrieved["items_responded"]),
        (&json!("I1"), &json!(1))
    );
    let completed = client
        .send(
            client
                .request(Method::GET, &path)
                .query(&[("candidate", "candidate-9b21")]),
        )
        .await
        .json();
    assert_eq!(
        completed["data"]
            .as_array()
            .expect("a page of attempts")
            .iter()
            .map(|attempt| (attempt["id"].clone(), attempt["state"].clone()))
            .collect::<Vec<_>>(),
        [(json!(other), json!("completed"))]
    );
    assert!(
        completed["data"][0].get("position").is_none(),
        "a completed attempt has no position"
    );
}

/// An item counts among those responded to, and as answered, while it holds a
/// response the candidate gave: not while its responses hold defaults they
/// left as they were, also once they have left the item and come back, but
/// once they save a response, that of a default included, until they clear
/// it, whatever they do to the item's other response.
///
/// kernel/candidate-session#Default that the candidate did not choose
/// kernel/candidate-session#Other response cleared
#[tokio::test]
async fn an_item_counts_as_responded_to_once_its_candidate_gives_a_response_and_not_for_its_default()
 {
    let attempt = CandidateAttempt::start_of_package(&item_package(
        r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier">
    <qti-default-value><qti-value>ChoiceA</qti-value></qti-default-value>
  </qti-response-declaration>
  <qti-response-declaration identifier="MOON" cardinality="single" base-type="identifier">
    <qti-default-value><qti-value>Phobos</qti-value></qti-default-value>
  </qti-response-declaration>"#,
        r#"<qti-choice-interaction response-identifier="RESPONSE" max-choices="1">
      <qti-simple-choice identifier="ChoiceA">Venus</qti-simple-choice>
      <qti-simple-choice identifier="ChoiceB">Mars</qti-simple-choice>
    </qti-choice-interaction>
    <qti-choice-interaction response-identifier="MOON" max-choices="1">
      <qti-simple-choice identifier="Phobos">Phobos</qti-simple-choice>
      <qti-simple-choice identifier="Deimos">Deimos</qti-simple-choice>
    </qti-choice-interaction>"#,
    ))
    .await;
    let responded = async || {
        // A view restores the item and writes nothing of what was given.
        let answered = attempt.item().await.json()["moves"]["answered"].clone();
        let observed = attempt
            .tenant
            .client
            .get(&format!("/v1/attempts/{}", attempt.id))
            .await;
        assert_eq!(observed.status, StatusCode::OK, "{}", observed.text());
        let count = observed.json()["items_responded"].clone();
        assert_eq!(
            answered,
            if count == json!(0) {
                json!([])
            } else {
                json!(["I1"])
            }
        );
        count
    };
    let viewed = attempt.item().await;
    assert_eq!(
        viewed.json()["responses"],
        json!({
            "RESPONSE": { "base": { "identifier": "ChoiceA" } },
            "MOON": { "base": { "identifier": "Phobos" } },
        }),
        "the defaults"
    );
    assert_eq!(responded().await, json!(0));
    let cleared = json!({ "base": null });
    let changes = [
        (choice("ChoiceA"), 1),
        (choice("ChoiceB"), 1),
        (choice("ChoiceA"), 1),
        (json!({ "RESPONSE": cleared }), 0),
        (choice("ChoiceA"), 1),
        (json!({ "MOON": cleared }), 1),
        (json!({ "RESPONSE": cleared }), 0),
    ];
    for (revision, (responses, count)) in changes.into_iter().enumerate() {
        let revision = i64::try_from(revision).expect("a few saves");
        let saved = attempt
            .save_responses("I1", &format!("save-{revision}"), revision, &responses)
            .await;
        assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
        assert_eq!(responded().await, json!(count), "after {responses}");
    }
}

/// Observing an attempt needs `attempts:read`, and a list refuses an
/// unknown state and a delivery that does not exist.
#[tokio::test]
async fn observing_attempts_is_refused_without_the_scope_or_with_an_invalid_filter() {
    let (tenant, delivery) = delivery().await;
    let (id, _) = tenant.client.start_attempt(&delivery, CANDIDATE).await;
    for path in [
        format!("/v1/attempts/{id}"),
        format!("/v1/deliveries/{delivery}/attempts"),
    ] {
        let refused = tenant.client.get(&path).await;
        assert_eq!(
            (refused.status, refused.code()),
            (StatusCode::FORBIDDEN, json!("missing_scope")),
            "{path}"
        );
    }
    let reader = tenant.other_tenant(&["attempts:read"]).await;
    let unknown = reader.get(&format!("/v1/attempts/{id}")).await;
    assert_eq!(
        unknown.status,
        StatusCode::NOT_FOUND,
        "another tenant's attempt"
    );

    let observer = Tenant::new(&["content:write", "deliveries:write", "attempts:read"]).await;
    let (_, empty) = observer.client.deliver_planets().await;
    let refused = observer
        .client
        .send(
            observer
                .client
                .request(Method::GET, &format!("/v1/deliveries/{empty}/attempts"))
                .query(&[("state", "paused"), ("candidate", "")]),
        )
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request"))
    );
    assert_eq!(
        refused.json()["errors"]
            .as_array()
            .expect("the problem lists the faults")
            .iter()
            .map(|error| error["field"].clone())
            .collect::<Vec<_>>(),
        [json!("candidate"), json!("state")]
    );
    let missing = observer
        .client
        .get("/v1/deliveries/dlv_00000000000000000000000000/attempts")
        .await;
    assert_eq!(
        (missing.status, missing.code()),
        (StatusCode::NOT_FOUND, json!("not_found"))
    );
}

/// kernel/attempts#Second attempt by the same candidate
#[tokio::test]
async fn a_candidate_whose_attempt_is_completed_starts_a_new_one() {
    let attempt = CandidateAttempt::start().await;
    assert_eq!(attempt.end().await.status, StatusCode::OK);
    let client = &attempt.tenant.client;
    let second = client
        .post_attempt(&attempt.delivery, CANDIDATE, None)
        .await;
    assert_eq!(second.status, StatusCode::CREATED);
    let second = second.json();
    assert_ne!(second["attempt"]["id"], json!(attempt.id));
    assert_eq!(
        (&second["attempt"]["candidate"], &second["attempt"]["state"]),
        (&json!(CANDIDATE), &json!("in_progress"))
    );
}

/// A start naming no delivery of the tenant, or an identifier of another
/// type, is refused as not found.
#[tokio::test]
async fn an_attempt_of_a_delivery_that_does_not_exist_is_not_found() {
    let (tenant, _) = delivery().await;
    for delivery in [
        "dlv_00000000000000000000000000",
        "att_00000000000000000000000000",
    ] {
        let refused = tenant.client.post_attempt(delivery, CANDIDATE, None).await;
        assert_eq!(
            (refused.status, refused.code()),
            (StatusCode::NOT_FOUND, json!("not_found")),
            "{delivery}"
        );
    }
}

/// kernel/attempts#Reconstructing an attempt
#[tokio::test]
async fn the_trail_of_a_completed_attempt_lists_each_view_save_submission_and_the_completion_in_order()
 {
    let attempt = CandidateAttempt::start().await;
    attempt.item().await;
    attempt.save("I1", "save-1", 0, "ChoiceB").await;
    attempt.submit("I1", 1).await;
    attempt.move_from("I1", "next").await;
    attempt.end().await;

    let entries = attempt.trail(50).await;
    let actions: Vec<(&str, Option<&str>, Option<i64>)> = entries
        .iter()
        .map(|entry| {
            (
                entry["kind"].as_str().expect("an entry has a kind"),
                entry["item"].as_str(),
                entry["revision"].as_i64(),
            )
        })
        .collect();
    assert_eq!(
        actions,
        [
            ("item_viewed", Some("I1"), Some(0)),
            ("response_saved", Some("I1"), Some(1)),
            ("item_submitted", Some("I1"), Some(2)),
            ("navigated", Some("I2"), None),
            ("item_viewed", Some("I2"), Some(0)),
            ("attempt_completed", None, None),
        ]
    );
    let sequences: Vec<i64> = entries
        .iter()
        .map(|entry| entry["sequence"].as_i64().expect("an entry has a sequence"))
        .collect();
    assert_eq!(sequences, [1, 2, 3, 4, 5, 6]);
    let times: Vec<OffsetDateTime> = entries
        .iter()
        .map(|entry| {
            let time = entry["occurred_at"].as_str().expect("an entry has a time");
            OffsetDateTime::parse(time, &Rfc3339).expect("the time is RFC 3339")
        })
        .collect();
    assert!(
        times.windows(2).all(|pair| pair[0] <= pair[1]),
        "each entry has the kernel's time, in order"
    );
    assert!(
        entries
            .iter()
            .all(|entry| entry["actor"] == json!({ "kind": "candidate" }))
    );
    assert_eq!(
        attempt.trail(2).await,
        entries,
        "the trail pages by its order"
    );
}

/// kernel/api-conventions#Candidate identifier of 256 characters
#[tokio::test]
async fn a_start_for_a_candidate_identifier_of_256_characters_is_refused() {
    let (tenant, delivery) = delivery().await;
    let path = format!("/v1/deliveries/{delivery}/attempts");
    let start = async |length| {
        let body = json!({ "candidate": "c".repeat(length) });
        tenant.client.post_json(&path, &body, None).await
    };
    let refused = start(256).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request"))
    );
    assert_eq!(refused.json()["errors"][0]["field"], "/candidate");
    assert_eq!(attempts(&tenant, &delivery).await, Vec::<Value>::new());
    assert_eq!(start(255).await.status, StatusCode::CREATED);
}
