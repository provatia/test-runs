//! Previews of a test version and of an item version, taken as a candidate
//! would in the kernel, with a context and with CAT engine credentials, and
//! their removal when ended or left open.

use std::time::Duration;

use provatia_kernel_client::{
    ContentId, ContentQuery, CreateDelivery, DeliveryId, DeliveryQuery, EventQuery, EventType,
    EventWait,
};
use provatia_kernel_testing::recording::RecordingProxy;
use provatia_kernel_testing::{IssuedCredential, move_to_item, send_as_candidate};
use provatia_platform::access::Role;
use provatia_platform::id::PreviewId;
use provatia_service_testing::http_client;
use provatia_test_cat_engine::{CLIENT_ID, CLIENT_SECRET, TestCatEngine};
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::context::subjects_package;
use crate::instance::{Answer, Instance};
use crate::passages::{rivers, write};
use crate::questions::{created, red_planet, test_of};
use crate::support::{
    Unserved, adaptive_package, import_package, kernel, package_of, signed_in, signed_in_to,
    within, work_due,
};

/// The answer to a start of the preview `body` asks for, with `session`.
async fn start(instance: &Instance, session: &str, body: &Value) -> Answer {
    instance.post("/v1/previews", session, body).await
}

/// The preview `body` asks for, started with `session`, which must
/// succeed: its identifier, its attempt, and the attempt's candidate
/// session token.
async fn started(instance: &Instance, session: &str, body: &Value) -> (String, String, String) {
    let answer = start(instance, session, body).await;
    assert_eq!(answer.status(), StatusCode::CREATED, "{}", answer.text());
    let access: Value = answer.json();
    let text = |name: &str| access[name].as_str().expect("a member").to_owned();
    (text("id"), text("attempt"), text("candidate_session_token"))
}

/// The identifiers of the content of `kind` an import of `files` stored,
/// in the order of the import's answer.
async fn imported(
    instance: &Instance,
    session: &str,
    files: &[(String, Vec<u8>)],
    kind: &str,
) -> Vec<String> {
    let answer = import_package(instance, session, files).await;
    assert_eq!(answer.status(), StatusCode::CREATED, "{}", answer.text());
    answer.json::<Value>()["content"]
        .as_array()
        .expect("the content imported")
        .iter()
        .filter(|content| content["kind"] == kind)
        .map(|content| content["id"].as_str().expect("an identifier").to_owned())
        .collect()
}

/// Saves `choice` as the response of the item `key` and moves on, as the
/// candidate of `attempt`, holding `token`, does.
async fn answer(token: &str, attempt: &str, key: &str, choice: &str) -> Value {
    let item = move_to_item(token, attempt, key).await;
    send_as_candidate(
        token,
        Method::POST,
        &["v1", "attempts", attempt, "items", key, "responses"],
        Some(json!({
            "save": format!("save-{key}"),
            "revision": item["revision"],
            "responses": { "RESPONSE": { "base": { "identifier": choice } } },
        })),
    )
    .await;
    item
}

/// The deliveries and the tests of one item that the kernel, asked with
/// `credential`, holds for `preview`, whose name they bear.
async fn held(credential: &IssuedCredential, preview: &str) -> (Vec<DeliveryId>, Vec<ContentId>) {
    let client = kernel(credential);
    let name = format!("preview-{preview}");
    let deliveries = client
        .list_deliveries(&DeliveryQuery::default())
        .await
        .expect("the deliveries");
    let tests = client
        .list_content(&ContentQuery {
            qti_identifier: Some(&name),
            ..ContentQuery::default()
        })
        .await
        .expect("the tests");
    let deliveries = deliveries.data.into_iter();
    (
        deliveries
            .filter(|delivery| delivery.title == name)
            .map(|delivery| delivery.id)
            .collect(),
        tests.data.into_iter().map(|test| test.id).collect(),
    )
}

/// The answer to ending `preview`.
async fn end(instance: &Instance, session: &str, preview: &str) -> Answer {
    let path = format!("/v1/previews/{preview}/end");
    instance.post(&path, session, None).await
}

/// Returns once the queue, whose work for previews is made due at once
/// rather than a minute after its last run, has removed every preview but
/// `left` of them.
async fn removed_by_the_queue(instance: &Instance, left: i64) {
    within(Duration::from_secs(120), || async {
        work_due(instance, "previews").await;
        let held: i64 = sqlx::query_scalar("SELECT count(*) FROM previews")
            .fetch_one(&instance.database.pool)
            .await
            .expect("the previews");
        held == left
    })
    .await;
}

/// The JSON answer of the kernel to a GET of `path` with `credential`.
async fn kernel_get(credential: &IssuedCredential, path: &str) -> Value {
    http_client()
        .get(
            provatia_kernel_testing::kernel_url()
                .join(path)
                .expect("a URL"),
        )
        .header(AUTHORIZATION, format!("Bearer {}", credential.secret))
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .expect("the kernel answers")
        .error_for_status()
        .expect("the kernel serves the request")
        .json()
        .await
        .expect("a JSON answer")
}

/// platform/item-bank#Preview of a test
#[tokio::test]
async fn a_preview_of_a_test_version_is_taken_as_a_candidate_would_and_no_examination_lists_it() {
    let (instance, session, credential) = signed_in(&[Role::Author, Role::Invigilator]).await;
    let files = provatia_service_testing::content::files();
    imported(&instance, &session, &files, "test").await;
    let files = provatia_service_testing::content::revised(files);
    let test = imported(&instance, &session, &files, "test")
        .await
        .remove(0);

    let (_, attempt, token) = started(
        &instance,
        &session,
        &json!({ "test": test, "test_version": 2 }),
    )
    .await;
    for key in ["I1", "I2", "I3"] {
        let item = answer(&token, &attempt, key, "ChoiceB").await;
        assert!(
            item["markup"]
                .as_str()
                .is_some_and(|markup| markup.contains("qti-choice-interaction")),
            "{item}"
        );
    }
    send_as_candidate(
        &token,
        Method::POST,
        &["v1", "attempts", &attempt, "end"],
        None,
    )
    .await;

    let preview_attempt = kernel_get(&credential, &format!("/v1/attempts/{attempt}")).await;
    assert_eq!(preview_attempt["preview"], true);
    // The tenant's log ends with the attempt's completion, so the follower
    // has read it once its position is where the log ends.
    let read = kernel(&credential)
        .read_events(&EventQuery {
            after: None,
            types: &[EventType::AttemptCompleted],
            wait: EventWait::MAX,
        })
        .await
        .expect("the events");
    assert!(
        read.data.iter().any(|event| {
            event
                .resource
                .id
                .as_ref()
                .is_some_and(|id| id.as_str() == attempt)
        }),
        "the attempt's completion is in the log"
    );
    let end = read.position;
    within(Duration::from_secs(30), || async {
        let followed: Option<String> = sqlx::query_scalar("SELECT position FROM kernel_positions")
            .fetch_optional(&instance.database.pool)
            .await
            .expect("the follower's position");
        followed.as_deref() == Some(end.as_str())
    })
    .await;
    let examinations: Value = instance.get("/v1/examinations", &session).await.json();
    assert_eq!(examinations["data"], json!([]));
    let responses: i64 = sqlx::query_scalar("SELECT count(*) FROM responses")
        .fetch_one(&instance.database.pool)
        .await
        .expect("the responses to mark");
    assert_eq!(responses, 0);
}

/// A member that cannot be read is the one fault of its request: whether the
/// request names enough is not known.
#[tokio::test]
async fn a_member_that_cannot_be_read_is_not_also_said_to_be_missing() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    for path in ["/v1/previews", "/v1/exports"] {
        let answer = instance
            .post(
                path,
                &session,
                &json!({ "test": "mars", "test_version": 1 }),
            )
            .await;
        assert_eq!(answer.status(), StatusCode::UNPROCESSABLE_ENTITY, "{path}");
        let refused: Value = answer.json();
        let fields: Vec<_> = refused["errors"]
            .as_array()
            .expect("the faults")
            .iter()
            .map(|fault| &fault["field"])
            .collect();
        assert_eq!(fields, ["/test"], "{path}");
    }
}

/// platform/item-bank#Preview of an item
#[tokio::test]
async fn a_preview_of_an_item_presents_it_as_the_only_item_of_a_test() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let items = imported(
        &instance,
        &session,
        &provatia_service_testing::content::files(),
        "item",
    )
    .await;

    let (_, attempt, token) = started(
        &instance,
        &session,
        &json!({ "item": items[0], "version": 1 }),
    )
    .await;
    let item = answer(&token, &attempt, "I1", "ChoiceB").await;

    assert_eq!(item["moves"]["items"], json!(["I1"]));
    assert!(
        item["markup"]
            .as_str()
            .is_some_and(|markup| markup.contains("qti-choice-interaction")),
        "{item}"
    );
}

/// platform/item-bank#Examination created during a preview
#[tokio::test]
async fn the_test_created_for_a_preview_is_in_no_list() {
    let (instance, session, _) = signed_in(&[Role::Author, Role::Invigilator]).await;
    let items = imported(
        &instance,
        &session,
        &provatia_service_testing::content::files(),
        "item",
    )
    .await;
    let titles = async |path: &str| {
        let listed = instance.get(path, &session).await;
        let listed: Value = listed.json();
        let listed = listed["data"].as_array().expect("a list");
        let titles: Vec<Value> = listed.iter().map(|each| each["title"].clone()).collect();
        titles
    };
    let using = format!("/v1/content/{}/references", items[0]);
    let lists = ["/v1/tests", "/v1/content?kind=test", &using];
    let mut before = Vec::new();
    for path in lists {
        before.push(titles(path).await);
    }

    started(
        &instance,
        &session,
        &json!({ "item": items[0], "version": 1 }),
    )
    .await;

    for (path, before) in lists.into_iter().zip(before) {
        assert!(!before.is_empty(), "{path}");
        assert_eq!(titles(path).await, before, "{path}");
    }
}

/// platform/item-bank#Preview with a context
#[tokio::test]
async fn a_preview_with_a_context_shows_the_value_its_item_prints() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let cohort = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="cohort" title="Cohort" adaptive="false" time-dependent="false">
  <qti-context-declaration identifier="COHORT" cardinality="single" base-type="string"/>
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-template-declaration identifier="SHOWN" cardinality="single" base-type="string"/>
  <qti-template-processing>
    <qti-set-template-value identifier="SHOWN"><qti-variable identifier="COHORT"/></qti-set-template-value>
  </qti-template-processing>
  <qti-item-body>
    <p>Your cohort is <qti-printed-variable identifier="SHOWN"/>.</p>
    <qti-choice-interaction response-identifier="RESPONSE" max-choices="1">
      <qti-simple-choice identifier="A">Yes</qti-simple-choice>
      <qti-simple-choice identifier="B">No</qti-simple-choice>
    </qti-choice-interaction>
  </qti-item-body>
</qti-assessment-item>"#;
    let files = package_of(
        "cohorts",
        &[("items/cohort.xml".to_owned(), cohort.to_owned())],
    );
    let test = imported(&instance, &session, &files, "test")
        .await
        .remove(0);

    let (_, attempt, token) = started(
        &instance,
        &session,
        &json!({
            "test": test, "test_version": 1,
            "context_values": { "COHORT": { "base": { "string": "B2" } } },
        }),
    )
    .await;
    let item = move_to_item(&token, &attempt, "I1").await;

    assert!(
        item["markup"]
            .as_str()
            .is_some_and(|markup| markup.contains("Your cohort is B2.")),
        "{item}"
    );
}

/// platform/item-bank#Preview of a test whose parts are chosen
#[tokio::test]
async fn a_preview_to_which_the_test_would_present_nothing_is_refused() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let test = imported(&instance, &session, &subjects_package(), "test")
        .await
        .remove(0);
    let choosing = |subjects: &[&str]| {
        json!({
            "test": test, "test_version": 1,
            "context_values": { "SUBJECTS": { "list": { "identifier": subjects } } },
        })
    };

    let without = json!({ "test": test, "test_version": 1 });
    let refused = start(&instance, &session, &without).await;

    assert_eq!(refused.conflict(), "nothing_presented");
    let (_, attempt, token) = started(&instance, &session, &choosing(&["chemistry"])).await;
    let path = ["v1", "attempts", &attempt, "item"];
    let first = send_as_candidate(&token, Method::GET, &path, None).await;
    assert_eq!(first["position"], "I2", "{first}");
}

/// What it created is left to the queue, so that an author waits once for a
/// kernel that does not answer, and not twice.
#[tokio::test]
async fn a_start_that_the_kernel_refuses_is_answered_before_anything_is_removed() {
    let proxy = RecordingProxy::start().await;
    let instance = Unserved::new(proxy.url().as_str()).await;
    let (instance, session, _) = signed_in_to(instance, &[Role::Author]).await;
    let files = provatia_service_testing::content::files();
    let items = imported(&instance, &session, &files, "item").await;

    let refused = start(
        &instance,
        &session,
        &json!({
            "item": items[0], "version": 1,
            "context_values": { "COHORT": { "base": { "string": "B2" } } },
        }),
    )
    .await;

    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let asked = proxy.recorded();
    assert!(!asked.iter().any(|asked| asked.method == Method::DELETE));
    let left_to_the_queue: bool = sqlx::query_scalar("SELECT ended_at IS NOT NULL FROM previews")
        .fetch_one(&instance.database.pool)
        .await
        .expect("the preview");
    assert!(left_to_the_queue);
}

/// platform/item-bank#Preview of an adaptive test
#[tokio::test]
async fn an_adaptive_test_is_previewed_with_its_engines_credentials_and_refused_without() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let engine = TestCatEngine::start().await;
    let test = imported(&instance, &session, &adaptive_package(&engine), "test")
        .await
        .remove(0);
    let credentials = json!([{
        "engine": engine.url().as_str(),
        "client_id": CLIENT_ID,
        "client_secret": CLIENT_SECRET,
        "token_endpoint": engine.token_url().as_str(),
    }]);

    let (_, attempt, token) = started(
        &instance,
        &session,
        &json!({ "test": test, "test_version": 1, "cat_engine_credentials": credentials }),
    )
    .await;
    let refused = start(
        &instance,
        &session,
        &json!({ "test": test, "test_version": 1 }),
    )
    .await;

    let state = send_as_candidate(
        &token,
        Method::GET,
        &["v1", "attempts", &attempt, "state"],
        None,
    )
    .await;
    let presented = if state["awaiting_stage"] == true {
        let waited = format!(
            "/v1/attempts/{attempt}/state?seen={}&wait=30",
            state["version"]
        );
        http_client()
            .get(
                provatia_kernel_testing::kernel_url()
                    .join(&waited)
                    .expect("a URL"),
            )
            .header(AUTHORIZATION, format!("Bearer {token}"))
            .timeout(Duration::from_secs(40))
            .send()
            .await
            .expect("the kernel answers")
            .json::<Value>()
            .await
            .expect("the state")
    } else {
        state
    };
    let first = presented["position"].as_str().expect("the first item");
    assert!(["A1", "A2", "A3"].contains(&first), "{presented}");
    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let problem: Value = refused.json();
    assert_eq!(problem["code"], "invalid_request", "{problem}");
    assert!(
        problem["errors"]
            .as_array()
            .is_some_and(|errors| errors.iter().any(|error| {
                error["field"]
                    .as_str()
                    .is_some_and(|field| field.starts_with("/cat_engine_credentials"))
                    && error["detail"]
                        .as_str()
                        .is_some_and(|detail| detail.contains(engine.url().as_str()))
            })),
        "{problem}"
    );
}

/// platform/item-bank#Item version replaced at its path
#[tokio::test]
async fn an_item_version_a_later_one_replaced_at_its_path_is_previewed() {
    let (instance, session, credential) = signed_in(&[Role::Author]).await;
    let package = |question: &str| {
        let path = "items/q1.xml".to_owned();
        let item = format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="q1" title="Question 1" adaptive="false" time-dependent="false"><qti-item-body><p>{question}</p></qti-item-body></qti-assessment-item>"#
        );
        package_of("replaced", &[(path, item)])
    };
    let item = imported(&instance, &session, &package("First"), "item")
        .await
        .remove(0);
    let id = ContentId::from(item.clone());
    let stored = kernel(&credential)
        .describe_content_version(&id, 1)
        .await
        .expect("the version");
    let replaced = http_client()
        .post(
            provatia_kernel_testing::kernel_url()
                .join(&format!("/v1/content/{item}/versions"))
                .expect("a URL"),
        )
        .query(&[("root", stored.root.as_str()), ("path", &stored.path)])
        .header(AUTHORIZATION, format!("Bearer {}", credential.secret))
        .header(CONTENT_TYPE, "application/xml")
        .body(String::from_utf8(package("Second").remove(0).1).expect("the item is UTF-8"))
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .expect("the kernel answers");
    assert_eq!(replaced.status(), StatusCode::CREATED);

    for (version, question) in [(1, "First"), (2, "Second")] {
        let (_, attempt, token) = started(
            &instance,
            &session,
            &json!({ "item": item, "version": version }),
        )
        .await;
        let shown = move_to_item(&token, &attempt, "I1").await;
        let markup = shown["markup"].as_str().expect("the item's markup");
        assert!(markup.contains(question), "{markup}");
    }
    let refused = start(&instance, &session, &json!({ "item": item, "version": 3 })).await;
    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(refused.json::<Value>()["errors"][0]["field"], "/version");
}

#[tokio::test]
async fn a_preview_of_a_change_of_no_question_is_refused() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let mut change = red_planet();
    change["version"] = json!(1);
    let previewed = json!({ "item": "itm_01m92q79rwft48nwwxbdjt2j29", "change": change });

    let refused = start(&instance, &session, &previewed).await;

    assert_eq!(
        refused.status(),
        StatusCode::NOT_FOUND,
        "{}",
        refused.text()
    );
}

#[tokio::test]
async fn an_ended_preview_leaves_nothing_in_the_kernel() {
    let (instance, session, credential) = signed_in(&[Role::Author]).await;
    let files = provatia_service_testing::content::files();
    let test = imported(&instance, &session, &files, "test")
        .await
        .remove(0);
    let (preview, _, _) = started(
        &instance,
        &session,
        &json!({ "test": test, "test_version": 1 }),
    )
    .await;
    assert_eq!(held(&credential, &preview).await.0.len(), 1);

    let ended = end(&instance, &session, &preview).await;
    assert_eq!(ended.status(), StatusCode::NO_CONTENT);
    assert_eq!(held(&credential, &preview).await, (vec![], vec![]));

    let again = end(&instance, &session, &preview).await;
    assert_eq!(again.status(), StatusCode::NO_CONTENT);
    let records: i64 =
        sqlx::query_scalar("SELECT count(*) FROM audit_records WHERE action = 'preview.end'")
            .fetch_one(&instance.database.pool)
            .await
            .expect("the audit records");
    assert_eq!(records, 1, "ending a preview twice ends it once");
}

/// Whether the preview `preview` has ended.
async fn has_ended(instance: &Instance, preview: &str) -> bool {
    sqlx::query_scalar("SELECT ended_at IS NOT NULL FROM previews WHERE preview_id = $1")
        .bind(preview.parse::<PreviewId>().expect("a preview").uuid())
        .fetch_one(&instance.database.pool)
        .await
        .expect("the preview")
}

/// platform/item-bank#Question deleted while it is previewed
#[tokio::test]
async fn content_is_deleted_though_it_is_previewed() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let question = created(&instance, &session, &red_planet()).await["id"].clone();
    let files = provatia_service_testing::content::files();
    let test = json!(imported(&instance, &session, &files, "test").await[0]);
    let rivers = rivers("Water ran there.");
    let passage = (write(&instance, &session, "/v1/passages", &rivers, "rivers").await)
        .json_with(StatusCode::CREATED)["id"]
        .clone();
    let mut about_it = red_planet();
    about_it["passage"] = passage.clone();

    for (content, previewed) in [
        (&question, json!({ "item": question, "version": 1 })),
        (&passage, json!({ "question": about_it })),
        (&test, json!({ "test": test, "test_version": 1 })),
    ] {
        let (preview, _, _) = started(&instance, &session, &previewed).await;
        let path = format!("/v1/content/{}", content.as_str().expect("an identifier"));

        let refused = instance.delete(&path, &session).await;

        assert_eq!(refused.status(), StatusCode::CONFLICT);
        assert_eq!(
            refused.json::<Value>()["referenced_by"],
            json!({ "examinations": 0, "test_versions": [], "content": [], "deliveries": [] })
        );
        assert!(has_ended(&instance, &preview).await);
        within(Duration::from_secs(15), || async {
            instance.delete(&path, &session).await.status() == StatusCode::NO_CONTENT
        })
        .await;
    }
}

/// platform/item-bank#Previewed question of a test
#[tokio::test]
async fn a_preview_goes_on_while_a_test_holds_its_question() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let question = created(&instance, &session, &red_planet()).await["id"].clone();
    let test = test_of(&instance, &session, &question).await;
    let previewed = json!({ "item": question, "version": 1 });
    let (preview, _, _) = started(&instance, &session, &previewed).await;
    let path = format!("/v1/content/{}", question.as_str().expect("an item"));

    let refused = instance.delete(&path, &session).await;

    assert_eq!(refused.status(), StatusCode::CONFLICT);
    assert_eq!(
        refused.json::<Value>()["referenced_by"]["test_versions"],
        json!([{ "test": test["id"], "title": "Planets", "version": 1 }])
    );
    assert!(!has_ended(&instance, &preview).await);
}

/// platform/item-bank#Preview left open
#[tokio::test]
async fn a_preview_left_open_is_removed_by_the_queue() {
    let (instance, session, credential) = signed_in(&[Role::Author]).await;
    let files = provatia_service_testing::content::files();
    let items = imported(&instance, &session, &files, "item").await;
    let mut previews = Vec::new();
    for item in &items[..2] {
        let (preview, _, _) =
            started(&instance, &session, &json!({ "item": item, "version": 1 })).await;
        previews.push(preview);
    }
    // The kernel refuses the removal of the preview the queue comes to
    // first, for a test it knows by no such identifier: a refusal no request
    // can stage, of a preview older than a test may wait for.
    sqlx::query(
        "UPDATE previews SET started_at = now() - interval '25 hours', test_id = 'no test'
         WHERE preview_id = $1",
    )
    .bind(previews[0].parse::<PreviewId>().expect("a preview").uuid())
    .execute(&instance.database.pool)
    .await
    .expect("the first preview began long ago");
    // A day, which no test may wait for.
    sqlx::query(
        "UPDATE previews SET started_at = now() - interval '24 hours' WHERE test_id IS NULL",
    )
    .execute(&instance.database.pool)
    .await
    .expect("the second preview began a day ago");

    removed_by_the_queue(&instance, 1).await;

    assert_eq!(held(&credential, &previews[1]).await, (vec![], vec![]));
}

#[tokio::test]
async fn a_preview_whose_request_may_still_be_at_work_is_kept() {
    let (instance, session, credential) = signed_in(&[Role::Author]).await;
    let files = provatia_service_testing::content::files();
    let test = imported(&instance, &session, &files, "test")
        .await
        .remove(0);
    let body = json!({ "test": test, "test_version": 1 });
    let (preview, _, _) = started(&instance, &session, &body).await;
    end(&instance, &session, &preview).await;
    // The kernel carries out a creation whose answer the request gave up.
    let test = provatia_kernel_client::TestId::from(test);
    let name = format!("preview-{preview}");
    kernel(&credential)
        .create_delivery(
            &CreateDelivery {
                title: Some(name),
                ..CreateDelivery::of(&test, 1)
            },
            "late-creation",
        )
        .await
        .expect("a delivery");

    // Minutes after its request, which no test may wait for.
    sqlx::query("UPDATE previews SET started_at = now() - interval '3 minutes'")
        .execute(&instance.database.pool)
        .await
        .expect("the preview began before any request at work");
    removed_by_the_queue(&instance, 0).await;

    assert_eq!(held(&credential, &preview).await, (vec![], vec![]));
}
