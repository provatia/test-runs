//! A faulty question of an examination annulled: everyone given it has its
//! points, and their results say who annulled it, when, and why.

use std::time::Duration;

use provatia_kernel_client::{AnnulledItem, Rescoring};
use provatia_platform::access::Role;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::context::invalid_fields;
use crate::instance::{Answer, SendChecked};
use crate::release_at_completion::answer;
use crate::rescoring::{Rescored, rescored_events};
use crate::support::{
    Published, end, essay_package, import_package, open_window, publish, taken_attempt, with_test,
    within,
};

/// The planets package whose question `I2`, `faulty`, is worth 5 points, for
/// the choice `key` alone.
pub(crate) fn faulty(key: &str) -> Vec<(String, Vec<u8>)> {
    let question = format!(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="faulty" title="Oxide" adaptive="false" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier">
    <qti-correct-response><qti-value>{key}</qti-value></qti-correct-response>
    <qti-mapping default-value="0"><qti-map-entry map-key="{key}" mapped-value="5"/></qti-mapping>
  </qti-response-declaration>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float" normal-maximum="5"/>
  <qti-item-body>
    <qti-choice-interaction response-identifier="RESPONSE" max-choices="1">
      <qti-simple-choice identifier="A">Copper</qti-simple-choice>
      <qti-simple-choice identifier="B">Iron</qti-simple-choice>
      <qti-simple-choice identifier="C">Steel</qti-simple-choice>
    </qti-choice-interaction>
  </qti-item-body>
  <qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/map_response.xml"/>
</qti-assessment-item>"#
    );
    let worth_7 = |test: &str| test.replace(r#"normal-maximum="3""#, r#"normal-maximum="7""#);
    let mut files = with_test(&provatia_service_testing::content::files(), worth_7);
    for (path, bytes) in &mut files {
        if path == "items/item-2.xml" {
            *bytes = question.clone().into_bytes();
        }
    }
    files
}

/// An examination of [`faulty`] with the key `B` and `entries` entries, the
/// first of whose candidates have ended their attempts, each having answered the
/// question with that of `choices`, `None` for one who never opened it.
pub(crate) async fn sat(entries: usize, choices: &[Option<&str>]) -> Rescored {
    let mut members = open_window();
    members["candidates_read"] = json!("score");
    members["rank"] = json!({ "outcomes": ["SCORE"], "shown_to_candidates": false });
    let published = Published::of_members((&faulty("B"), entries), &members).await;
    for ((entry, _), choice) in published.codes.iter().zip(choices) {
        let (token, attempt) = started(&published, *entry).await;
        if let Some(choice) = choice {
            answer(&token, &attempt, "I2", choice).await;
        }
        end(&token, &attempt).await;
    }
    let completed = i64::try_from(choices.len()).expect("a count");
    published.completed(completed).await;
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    Rescored {
        published,
        administrator,
    }
}

/// The candidate session token and the attempt of `entry`, whose candidate has
/// started it.
async fn started(published: &Published, entry: provatia_platform::id::EntryId) -> (String, String) {
    let entry_token = published.enter(entry).await;
    assert_eq!(published.admit(entry).await.status(), StatusCode::OK);
    taken_attempt(published, &entry_token).await
}

/// The identifier of the item with the QTI identifier `qti_identifier`.
pub(crate) async fn item_of(rescored: &Rescored, qti_identifier: &str) -> String {
    let content = rescored
        .published
        .instance
        .read("/v1/content?kind=item", &rescored.administrator)
        .await;
    let listed = content["data"].as_array().expect("the items");
    let item = listed
        .iter()
        .find(|item| item["qti_identifier"] == qti_identifier)
        .and_then(|item| item["id"].as_str());
    item.expect("the item").to_owned()
}

/// What annuls `item`.
pub(crate) fn annulment(item: &str) -> Value {
    json!({ "item": item, "annulled": true, "reason": "B and C are both right" })
}

/// The answer to whom annulling `item` reaches.
async fn reach(rescored: &Rescored, item: &str) -> Value {
    let examination = &rescored.published.examination;
    let path = format!("/v1/examinations/{examination}/annulments/{item}");
    let instance = &rescored.published.instance;
    instance.read(&path, &rescored.administrator).await
}

/// Waits until `count` rescorings have ended.
pub(crate) async fn ended(rescored: &Rescored, count: usize) {
    within(Duration::from_secs(30), async || {
        rescored_events(&rescored.published).await.len() == count
    })
    .await;
}

/// The staff member of `rescored`, by their identifier.
pub(crate) async fn asker(rescored: &Rescored) -> Value {
    let instance = &rescored.published.instance;
    let mut member = instance.read("/v1/me", &rescored.administrator).await;
    member["id"].take()
}

/// What the audit trail says was annulled, in order of its name.
async fn audited(rescored: &Rescored) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT resource FROM audit_records
         WHERE action = 'examination.annul_item' AND actor = 'staff_member' ORDER BY resource",
    )
    .fetch_all(&rescored.published.instance.database.pool)
    .await
    .expect("the audit trail")
}

/// platform/rescoring#Two right answers found after the release
/// platform/rescoring#Question corrected after it was annulled
/// platform/rescoring#Annulment named
/// platform/rescoring#Last rescoring and the invigilator role
#[tokio::test]
async fn everyone_given_an_annulled_question_has_its_points_until_a_version_scores_it() {
    let rescored = sat(2, &[Some("C"), None]).await;
    let published = &rescored.published;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let released = published.release(&rescored.administrator, None).await;
    assert_eq!(released.status(), StatusCode::OK);
    let item = item_of(&rescored, "faulty").await;
    assert_eq!(rescored.scores().await, [(0.0, 1), (0.0, 1)]);

    let accepted = rescored.rescore_by(&annulment(&item), "annulment").await;
    assert_eq!(
        accepted.status(),
        StatusCode::ACCEPTED,
        "{}",
        accepted.text()
    );
    ended(&rescored, 1).await;

    let recorded = async || -> Vec<Value> {
        let mut events = rescored_events(published).await;
        (events.iter_mut())
            .map(|event| event["accepted_rescorings"].take())
            .collect()
    };
    let annulled = json!({ "item": item, "annulled": true });
    assert_eq!(recorded().await, [json!([annulled])]);
    assert_eq!(rescored.scores().await, [(5.0, 2), (5.0, 2)]);
    assert_eq!(rescored.ranks().await, [1, 1]);
    for (entry, _) in &published.codes {
        let (_, token) = published.entered(*entry).await;
        let read: Value = published
            .as_candidate(Method::GET, "/v1/entry/results", &token)
            .await
            .json();
        let score = &read["results"][0]["outcomes"][0]["value"];
        assert_eq!(*score, json!({ "base": { "float": 5.0 } }));
    }
    let mut last = rescored.examination().await["last_rescoring"].take();
    let mut with = last["rescored_with"][0].take();
    assert!(with["asked_at"].take().is_string());
    assert_eq!(
        with,
        json!({
            "id": item, "kind": "item", "title": "Oxide", "reason": "B and C are both right",
            "asked_at": null, "asked_by": asker(&rescored).await,
        })
    );
    assert_eq!(last["scores_changed"], 2);
    let invigilator = published
        .staff_session("eka@example.org", &[Role::Invigilator])
        .await;
    let path = format!("/v1/examinations/{}", published.examination);
    let read = published.instance.read(&path, &invigilator).await;
    assert_eq!(read["id"], json!(published.examination));
    assert!(read.get("last_rescoring").is_none(), "{read}");
    let rina = asker(&rescored).await;
    for result in rescored.results().await {
        let annulled = &result["revisions"][1]["annulled"][0];
        assert_eq!(
            [
                &annulled["item"],
                &annulled["annulled_by"],
                &annulled["reason"]
            ],
            [&json!(item), &rina, &json!("B and C are both right")]
        );
        assert!(annulled["annulled_at"].is_string(), "{annulled}");
        assert_eq!(
            result["items"][1]["annulled"], true,
            "{}",
            result["items"][1]
        );
    }

    let corrected = rescored.version_in(&faulty("C"), "faulty").await;
    let accepted = rescored.rescore(&corrected, "corrected").await;
    assert_eq!(accepted.status(), StatusCode::ACCEPTED);
    ended(&rescored, 2).await;

    let (_, version) = &corrected;
    let replaced = json!({ "item": item, "version": version });
    assert_eq!(
        recorded().await,
        [json!([annulled]), json!([annulled, replaced])]
    );
    assert_eq!(rescored.scores().await, [(5.0, 3), (0.0, 3)]);
    assert_eq!(rescored.ranks().await, [1, 2]);
    for result in rescored.results().await {
        let revisions = result["revisions"].as_array().expect("its revisions");
        let annulled = revisions
            .iter()
            .map(|revision| revision["annulled"].as_array().map_or(0, Vec::len));
        assert_eq!(annulled.collect::<Vec<_>>(), [0, 1, 0]);
        assert_eq!(result["items"][1]["annulled"], false);
    }
}

/// platform/rescoring#Candidate who still writes
/// platform/rescoring#Annulment without a reason
/// platform/rescoring#Rescoring without a reason
/// platform/rescoring#Two administrators annul one question
#[tokio::test]
async fn a_question_says_whom_annulling_it_reaches_and_is_annulled_once_with_a_reason() {
    let rescored = sat(4, &[Some("C"), None]).await;
    let published = &rescored.published;
    started(published, published.codes[2].0).await;
    let item = item_of(&rescored, "faulty").await;
    assert_eq!(
        reach(&rescored, &item).await,
        json!({ "candidates": 3, "still_writing": 1, "maximum": 5.0, "leaves_engine_score": false, "compares_candidates": true })
    );

    for (place, without) in [
        json!({ "item": item, "annulled": true }),
        json!({ "item": item, "version": 1 }),
        json!({ "test_version": 1 }),
    ]
    .iter()
    .enumerate()
    {
        let key = format!("without-a-reason-{place}");
        let refused = rescored.rescore_by(without, &key).await;
        assert_eq!(invalid_fields(&refused), ["/reason"], "{without}");
    }
    assert_eq!(rescored.recorded().await, (0, 0));

    let budi = published
        .staff_session("budi@example.org", &[Role::Administrator])
        .await;
    let path = format!("/v1/examinations/{}/rescoring", published.examination);
    let annul = async |session: &str, key: &str| -> Answer {
        published
            .instance
            .with_session(Method::POST, &path, session)
            .header("Idempotency-Key", key)
            .json(&annulment(&item))
            .send_checked()
            .await
    };
    let (one, another) = tokio::join!(
        annul(&rescored.administrator, "one"),
        annul(&budi, "another")
    );
    let mut statuses = [one.status(), another.status()];
    statuses.sort();
    assert_eq!(
        statuses,
        [StatusCode::ACCEPTED, StatusCode::UNPROCESSABLE_ENTITY]
    );
    assert_eq!(
        audited(&rescored).await,
        [published.examination.clone(), item.clone()]
    );
    assert_eq!(reach(&rescored, &item).await["refusal"], "annulled");
}

/// platform/rescoring#Answer lost of an annulment
#[tokio::test]
async fn an_annulment_whose_answer_is_lost_is_recorded_for_who_asked() {
    let rescored = sat(1, &[Some("C")]).await;
    let item = item_of(&rescored, "faulty").await;
    rescored.rescore_failing_to_commit(&annulment(&item)).await;
    assert_eq!(audited(&rescored).await, Vec::<String>::new());
    ended(&rescored, 1).await;

    rescored.settle().await;

    assert_eq!(rescored.recorded().await, (0, 0));
    assert_eq!(
        audited(&rescored).await,
        [rescored.published.examination.clone(), item]
    );
    let [recorded, asked] = (rescored.recorded_and_asked("examination.annul_item")).await;
    assert_eq!(recorded, asked);
    let result = rescored.results().await.remove(0);
    let annulled = &result["revisions"][1]["annulled"][0];
    assert_eq!(annulled["annulled_by"], asker(&rescored).await);
}

/// platform/results#Question annulled by another client
#[tokio::test]
async fn an_annulment_by_another_client_is_named_without_a_person() {
    let rescored = sat(1, &[Some("C")]).await;
    let item = item_of(&rescored, "faulty").await;
    let published = &rescored.published;

    let elsewhere = Rescoring::AnnulledItem(AnnulledItem {
        item: item.clone().into(),
        annulled: true,
    });
    let accepted = published
        .kernel
        .rescore_delivery(&published.delivery, &elsewhere, "elsewhere")
        .await;
    accepted.expect("another client annuls the question");
    ended(&rescored, 1).await;

    assert_eq!(rescored.scores().await, [(5.0, 2)]);
    let result = rescored.results().await.remove(0);
    assert_eq!(
        result["revisions"][1]["annulled"],
        json!([{ "item": item }])
    );
}

/// The version of the test holds another of the question, which stays
/// annulled.
#[tokio::test]
async fn an_annulment_is_named_in_the_first_revision_that_holds_it_alone() {
    let rescored = sat(1, &[Some("C")]).await;
    let item = item_of(&rescored, "faulty").await;
    let annulled = rescored.rescore_by(&annulment(&item), "annulment").await;
    assert_eq!(annulled.status(), StatusCode::ACCEPTED);
    ended(&rescored, 1).await;
    rescored.version_in(&faulty("A"), "faulty").await;

    let by_test = json!({ "test_version": 2, "reason": "A is right" });
    let corrected = rescored.rescore_by(&by_test, "corrected").await;

    assert_eq!(
        corrected.status(),
        StatusCode::ACCEPTED,
        "{}",
        corrected.text()
    );
    ended(&rescored, 2).await;
    let result = rescored.results().await.remove(0);
    assert_eq!(result["items"][1]["annulled"], true, "{result}");
    let revisions = result["revisions"].as_array().expect("its revisions");
    let named = revisions.iter().map(|revision| {
        let named = ["annulled", "rescorings"].map(|of| revision[of].as_array().map(Vec::len));
        named.map(|named| named.expect("a list"))
    });
    assert_eq!(named.collect::<Vec<_>>(), [[0, 0], [1, 0], [0, 1]]);
}

/// platform/rescoring#Essay that a person marks
#[tokio::test]
async fn a_question_that_a_person_marks_is_not_annulled() {
    let published = Published::of_package(&essay_package(), 1).await;
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    let rescored = Rescored {
        published,
        administrator,
    };
    let essay = item_of(&rescored, "examination-essay").await;
    assert_eq!(
        reach(&rescored, &essay).await,
        json!({ "candidates": 0, "still_writing": 0, "refusal": "marked", "leaves_engine_score": false, "compares_candidates": false })
    );
    let refused = rescored.rescore_by(&annulment(&essay), "essay").await;
    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(refused.json::<Value>()["errors"][0]["field"], "/item");
    assert_eq!(rescored.recorded().await, (0, 0));
}

/// A session of the results role, and the secret of a program that reads
/// results.
async fn readers_of_results(published: &Published, administrator: &str) -> [String; 2] {
    let role = published
        .staff_session("fitri@example.org", &[Role::Results])
        .await;
    let program: Value = published
        .instance
        .platform_credential(administrator, &["results:read"])
        .await;
    [
        role,
        program["secret"].as_str().expect("a secret").to_owned(),
    ]
}

/// The title of what was corrected last since `published`, as counting its
/// release tells each of `readers`.
async fn titles_told(published: &Published, readers: &[String; 2]) -> [Option<Value>; 2] {
    let [role, program] = readers;
    let path = format!("/v1/examinations/{}/release", published.examination);
    let of_role = published.instance.read(&path, role).await;
    let request = published.instance.request(Method::GET, &path);
    let of_program: Value = request.bearer_auth(program).send_checked().await.json();
    [of_role, of_program].map(|counted| counted["corrected_content"][0].get("title").cloned())
}

/// Those of `listed`, a page of what was corrected since an examination, that
/// are annulled in another.
fn annulled_in_another(listed: &Value) -> Vec<Value> {
    let mut listed = listed["data"].as_array().expect("a page").clone();
    listed.retain(|content| content.get("annulled_in").is_some());
    listed
}

/// platform/rescoring#Question annulled in session A
/// platform/rescoring#Question annulled in both
/// platform/rescoring#Question corrected after it was annulled elsewhere
/// platform/results-release#Key corrected before the release
/// platform/results-release#Question annulled in the other session
/// platform/results-release#Titles that the results role is told
/// platform/examinations#Question annulled in the morning
/// platform/examinations#Annulled question read by an invigilator
#[tokio::test]
async fn a_question_annulled_in_one_session_is_named_in_the_others_until_it_is_there_too() {
    let session_b = sat(1, &[Some("C")]).await;
    let published = &session_b.published;
    let (instance, administrator) = (&published.instance, &session_b.administrator);
    let record = published.entries().await[0]["candidate_record"].clone();
    let session_a = published.another_examination("Session A", &[&record]).await;
    let opened = publish(instance, &published.session, &session_a).await;
    assert_eq!(opened.status(), StatusCode::OK, "{}", opened.text());
    let draft = published.another_examination("Session C", &[&record]).await;
    let item = item_of(&session_b, "faulty").await;
    let read = async |examination: &str, path: &str| -> Value {
        let path = format!("/v1/examinations/{examination}{path}");
        instance.read(&path, administrator).await
    };
    let annulled_there = async |examination: &str| {
        annulled_in_another(&read(examination, "/corrected-content").await)
    };
    let in_session_a = async |read: Value| -> Value {
        let shared = read["shared_items"].as_array().expect("the examinations");
        assert_eq!(shared.len(), 2, "{read}");
        json!(
            ["examination", "items", "annulled", "annulled_titles"].map(|name| shared[0].get(name))
        )
    };
    let invigilator = published
        .staff_session("eka@example.org", &[Role::Invigilator])
        .await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let count = async || read(&published.examination, "/release").await["corrected_content"].take();
    assert_eq!(count().await, json!([]));

    let path = format!("/v1/examinations/{session_a}/rescoring");
    let accepted = instance.post(&path, administrator, &annulment(&item)).await;
    assert_eq!(accepted.status(), StatusCode::ACCEPTED);
    ended(&session_b, 1).await;

    let mut listed = annulled_there(&published.examination).await;
    assert!(listed[0]["corrected_at"].take().is_string());
    assert_eq!(
        listed,
        [json!({
            "id": item, "kind": "item", "title": "Oxide", "version": 1, "corrected_at": null,
            "corrected_by": "Rina Halim", "leaves_engine_score": false, "differences": [],
            "annulled_in": {
                "examination": session_a, "title": "Session A", "reason": "B and C are both right",
            },
        })]
    );
    assert_eq!(session_b.scores().await, [(0.0, 1)]);
    let named = |annulled: bool| {
        json!([{
            "id": item, "kind": "item", "title": "Oxide", "annulled": annulled, "restored": false,
            "was_replaced": false,
        }])
    };
    assert_eq!(count().await, named(true));
    let readers = readers_of_results(published, administrator).await;
    assert_eq!(
        titles_told(published, &readers).await,
        [Some(json!("Oxide")), None]
    );
    assert_eq!(
        in_session_a(read(&draft, "").await).await,
        json!([session_a, 3, 1, ["Oxide"]])
    );
    let told = instance
        .read(&format!("/v1/examinations/{draft}"), &invigilator)
        .await;
    assert_eq!(in_session_a(told).await, json!([session_a, 3, 1, null]));

    // Session C offers the question corrected.
    let imported = import_package(instance, &published.session, &faulty("C")).await;
    let test = imported.json::<Value>()["content"][0].clone();
    assert_eq!(test["kind"], "test", "{test}");
    let corrected = json!({ "test": test["id"], "test_version": test["version"] });
    let path = format!("/v1/examinations/{draft}");
    let changed = instance.patch(&path, administrator, &corrected).await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    let shared = in_session_a(read(&draft, "").await).await;
    assert_eq!(shared[2], 0, "{shared}");
    let opened = publish(instance, &published.session, &draft).await;
    assert_eq!(opened.status(), StatusCode::OK, "{}", opened.text());
    assert_eq!(annulled_there(&draft).await, Vec::<Value>::new());
    assert_eq!(count().await, named(true));

    let annulled = session_b.rescore_by(&annulment(&item), "annulment").await;
    assert_eq!(annulled.status(), StatusCode::ACCEPTED);
    ended(&session_b, 2).await;
    assert_eq!(
        annulled_there(&published.examination).await,
        Vec::<Value>::new()
    );
    assert_eq!(count().await, json!([]));

    let version = session_b.version_in(&faulty("C"), "faulty").await;
    let rescored = session_b.rescore(&version, "corrected").await;
    assert_eq!(rescored.status(), StatusCode::ACCEPTED);
    ended(&session_b, 3).await;
    assert_eq!(count().await, json!([]));
    import_package(instance, &published.session, &faulty("A")).await;
    assert_eq!(count().await, named(false));
    assert_eq!(titles_told(published, &readers).await, [None, None]);
    let released = published.release(administrator, None).await;
    assert_eq!(released.status(), StatusCode::OK);
    assert_eq!(count().await, Value::Null);
}

/// platform/rescoring#Question mended after everyone got its points
/// platform/results-release#Question annulled here and then mended
#[tokio::test]
async fn a_question_annulled_here_and_mended_is_listed_as_annulled_and_keeps_nobody_from_a_release()
{
    let session = sat(1, &[Some("C")]).await;
    let published = &session.published;
    let (instance, administrator) = (&published.instance, &session.administrator);
    let item = item_of(&session, "faulty").await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let annulled = session.rescore_by(&annulment(&item), "annulment").await;
    assert_eq!(annulled.status(), StatusCode::ACCEPTED);
    ended(&session, 1).await;
    // Of the question, whether it is annulled here, and how many the release
    // names.
    let said = async || -> Value {
        let [listed, counted] = ["corrected-content", "release"]
            .map(|what| format!("/v1/examinations/{}/{what}", published.examination));
        let listed = instance.read(&listed, administrator).await;
        let mut rows = listed["data"].as_array().expect("a page").iter();
        let row = rows.find(|row| row["id"] == item).expect("the question");
        let counted = instance.read(&counted, administrator).await;
        let named = counted["corrected_content"].as_array().map(Vec::len);
        json!([row["annulled_here"], named])
    };

    let version = session.version_in(&faulty("C"), "faulty").await;
    assert_eq!(said().await, json!([true, 0]));

    let rescored = session.rescore(&version, "corrected").await;
    assert_eq!(rescored.status(), StatusCode::ACCEPTED);
    ended(&session, 2).await;
    assert_eq!(session.scores().await, [(5.0, 3)]);
    import_package(instance, &published.session, &faulty("A")).await;
    assert_eq!(said().await, json!([false, 1]));
}
