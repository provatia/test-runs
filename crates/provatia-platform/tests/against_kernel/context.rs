//! The context of an examination's attempts: the entry's room as the
//! environment identifier and values of context variables, given to the
//! kernel with each attempt an admission starts, and corrected once the
//! kernel has refused them.

use std::fmt::Write as _;

use provatia_kernel_client::{AttemptId, QtiValue, RoleView};
use provatia_platform::id::EntryId;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use provatia_kernel_testing::recording::RecordingProxy;
use provatia_platform::access::Role;

use crate::instance::Answer;
use crate::support::{
    Published, examination_with_entries, import_package, left, open_window, overtaken_by,
    package_of, publish, signed_in, with_test, with_test_parts,
};

/// The files of a package of a test of one item, which declares the context
/// variable `COHORT` and whose response processing sets its outcomes `ROOM`
/// to the environment identifier and `GROUP` to `COHORT`.
pub(crate) fn context_package() -> Vec<(String, Vec<u8>)> {
    let item = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="context-reader" title="Context" adaptive="false" time-dependent="false">
  <qti-context-declaration identifier="COHORT" cardinality="single" base-type="string"/>
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>
  <qti-outcome-declaration identifier="ROOM" cardinality="single" base-type="string"/>
  <qti-outcome-declaration identifier="GROUP" cardinality="single" base-type="string"/>
  <qti-item-body>
    <qti-choice-interaction response-identifier="RESPONSE" max-choices="1">
      <qti-simple-choice identifier="ChoiceA">Venus</qti-simple-choice>
      <qti-simple-choice identifier="ChoiceB">Mars</qti-simple-choice>
    </qti-choice-interaction>
  </qti-item-body>
  <qti-response-processing>
    <qti-set-outcome-value identifier="ROOM">
      <qti-field-value field-identifier="environmentIdentifier"><qti-variable identifier="QTI_CONTEXT"/></qti-field-value>
    </qti-set-outcome-value>
    <qti-set-outcome-value identifier="GROUP"><qti-variable identifier="COHORT"/></qti-set-outcome-value>
  </qti-response-processing>
</qti-assessment-item>"#;
    package_of(
        "context",
        &[("items/context.xml".to_owned(), item.to_owned())],
    )
}

/// The same package, whose item neither declares nor reads `COHORT`.
fn package_without_context() -> Vec<(String, Vec<u8>)> {
    let declared =
        r#"<qti-context-declaration identifier="COHORT" cardinality="single" base-type="string"/>"#;
    let read = r#"<qti-set-outcome-value identifier="GROUP"><qti-variable identifier="COHORT"/></qti-set-outcome-value>"#;
    context_package()
        .into_iter()
        .map(|(path, content)| {
            let text = String::from_utf8(content).expect("a document");
            let text = text.replace(declared, "").replace(read, "");
            assert!(!text.contains("COHORT"), "{path}");
            (path, text.into_bytes())
        })
        .collect()
}

/// platform/staff-interface/questions#Preview of content that declares no context
#[tokio::test]
async fn a_description_says_whether_the_test_or_its_item_declares_a_context() {
    let (instance, author, _) = signed_in(&[Role::Author]).await;
    for (package, declares) in [
        (context_package(), true),
        (package_without_context(), false),
    ] {
        let imported: Value = import_package(&instance, &author, &package).await.json();
        let content = imported["content"].as_array().expect("the content");
        assert_eq!(content.len(), 2, "the test and its item");
        for version in content {
            let path = format!(
                "/v1/content/{}/versions/{}/description",
                version["id"].as_str().expect("an identifier"),
                version["version"]
            );
            let description = instance.read(&path, &author).await;
            assert_eq!(description["declares_context"], declares, "{version}");
        }
    }
}

/// The value of a context variable that is the string `text`.
fn string(text: &str) -> Value {
    json!({ "base": { "string": text } })
}

/// The outcomes `ROOM` and `GROUP` of the attempt of `entry`, entered and
/// admitted, once its candidate has answered and ended it.
async fn outcomes_of(published: &Published, entry: EntryId) -> [Option<QtiValue>; 2] {
    let entry_token = published.enter(entry).await;
    let admitted = published.admit(entry).await;
    assert_eq!(admitted.status(), StatusCode::OK, "{}", admitted.text());
    let access: Value = published
        .as_candidate(Method::POST, "/v1/entry/attempts", &entry_token)
        .await
        .json();
    let token = access["candidate_session_token"].as_str().expect("a token");
    let attempt = access["attempt"].as_str().expect("an attempt");
    let as_candidate = async |method: Method, path: &[&str], body: Option<Value>| {
        let path = [&["v1", "attempts", attempt], path].concat();
        provatia_kernel_testing::send_as_candidate(token, method, &path, body).await
    };
    let item = as_candidate(Method::GET, &["item"], None).await;
    as_candidate(
        Method::POST,
        &["items", "I1", "responses"],
        Some(json!({
            "save": "choice-1",
            "revision": item["revision"],
            "responses": { "RESPONSE": { "base": { "identifier": "ChoiceB" } } },
        })),
    )
    .await;
    as_candidate(Method::POST, &["end"], None).await;
    let read = published
        .kernel
        .get_result_item(&AttemptId::from(attempt.to_owned()), "I1", RoleView::Scorer)
        .await
        .expect("the item's result");
    ["ROOM", "GROUP"].map(|outcome| read.outcomes.get(outcome).cloned())
}

/// platform/attempt-settings#Room read as the environment identifier
/// platform/attempt-settings#Context variable of an examination
#[tokio::test]
async fn an_attempt_starts_with_the_entrys_room_and_the_values_the_examination_states_then() {
    // An administrator, whom no assignment bounds to a room.
    let published = Published::by_administrator((&context_package(), 2), &open_window()).await;
    let stated = published
        .change(&json!({ "context_values": { "COHORT": string("B2") } }))
        .await;
    assert_eq!(stated.status(), StatusCode::OK, "{}", stated.text());
    let stated: Value = stated.json();
    assert_eq!(stated["context_values"], json!({ "COHORT": string("B2") }));
    let roomed = change_entry(
        &published,
        published.codes[0].0,
        &json!({ "room": "lab-3" }),
    )
    .await;
    assert_eq!(roomed.status(), StatusCode::OK, "{}", roomed.text());

    let first = outcomes_of(&published, published.codes[0].0).await;
    let changed = published
        .change(&json!({ "context_values": { "COHORT": string("C1") } }))
        .await;
    assert_eq!(changed.status(), StatusCode::OK);
    let second = outcomes_of(&published, published.codes[1].0).await;

    let held = |text: &str| Some(QtiValue(string(text)));
    let without_room = Some(QtiValue(json!({ "base": null })));
    assert_eq!(first, [held("lab-3"), held("B2")]);
    assert_eq!(second, [without_room, held("C1")]);
}

/// The fields `answer` names, refusing with 422 and `invalid_request`.
pub(crate) fn invalid_fields(answer: &Answer) -> Vec<String> {
    assert_eq!(
        answer.status(),
        StatusCode::UNPROCESSABLE_ENTITY,
        "{}",
        answer.text()
    );
    let problem: Value = answer.json();
    assert_eq!(problem["code"], "invalid_request", "{problem}");
    problem["errors"]
        .as_array()
        .expect("the invalid fields")
        .iter()
        .map(|error| error["field"].as_str().expect("a field").to_owned())
        .collect()
}

/// platform/attempt-settings#Value the test does not declare
#[tokio::test]
async fn a_context_value_the_test_does_not_take_is_refused_naming_it() {
    let published = Published::of_package(&context_package(), 1).await;

    let refused = published
        .change(&json!({
            "context_values": {
                "COHRT": string("B2"),
                "COHORT": { "base": { "integer": 2 } },
                "QTI_CONTEXT": string("B2"),
            },
        }))
        .await;

    assert_eq!(
        invalid_fields(&refused),
        [
            "/context_values/COHORT",
            "/context_values/COHRT",
            "/context_values/QTI_CONTEXT"
        ]
    );
    assert_eq!(published.read().await.get("context_values"), None);
}

/// platform/attempt-settings#Every waiting entry admitted with a refused context
/// platform/attempt-settings#Context corrected after a refusal
#[tokio::test]
async fn entries_whose_settings_the_kernel_refuses_start_no_attempt_until_they_are_corrected() {
    let published = Published::of_package(&context_package(), 3).await;
    let mut tokens = Vec::new();
    for (entry, _) in &published.codes {
        tokens.push(published.enter(*entry).await);
    }
    // The context is checked as staff give it, so none the kernel refuses
    // is given through the API: it is written as one the test no longer
    // declared would stand.
    sqlx::query("UPDATE examinations SET context_values = $1")
        .bind(json!({ "COHRT": string("B2") }).to_string())
        .execute(&published.instance.database.pool)
        .await
        .expect("the context values");
    let every = published
        .instance
        .post(
            &format!("/v1/examinations/{}/admission", published.examination),
            &published.session,
            None,
        )
        .await
        .json_with(StatusCode::OK);

    let mut refusals = Vec::new();
    for token in &tokens {
        refusals.push(published.start(token).await);
    }

    assert_eq!(every, json!({ "admitted": 3, "not_admitted": [] }));
    for refused in refusals {
        assert_eq!(refused.status(), StatusCode::CONFLICT, "{}", refused.text());
        let problem: Value = refused.json();
        assert_eq!(problem["code"], "examination_settings_refused", "{problem}");
        assert_eq!(problem["errors"][0]["field"], "/context_values/COHRT");
    }
    let listed = published.entries().await;
    assert!(
        listed
            .iter()
            .all(|entry| entry["state"] == "admitted" && entry["attempt_count"] == 0),
        "{listed:?}"
    );
    assert_eq!(published.attempts(None).await, []);

    let corrected = published
        .change(&json!({ "context_values": { "COHRT": null, "COHORT": string("B2") } }))
        .await;
    assert_eq!(corrected.status(), StatusCode::OK, "{}", corrected.text());
    let started = published.start(&tokens[0]).await;
    assert_eq!(started.status(), StatusCode::OK, "{}", started.text());
    assert_eq!(published.attempts(None).await.len(), 1);
}

/// A closed examination starts no attempt, so its context does not change.
#[tokio::test]
async fn the_context_of_a_closed_examination_does_not_change() {
    let published = Published::of_package(&context_package(), 1).await;
    published
        .instance
        .post(
            &format!("/v1/examinations/{}/close", published.examination),
            &published.session,
            None,
        )
        .await;
    let refused = published
        .change(&json!({ "context_values": { "COHORT": string("B2") } }))
        .await;
    assert_eq!(refused.status(), StatusCode::CONFLICT);
    assert_eq!(refused.json::<Value>()["code"], "examination_closed");
}

/// The answer to the change `patch` of `entry`.
async fn change_entry(published: &Published, entry: EntryId, patch: &Value) -> Answer {
    published
        .instance
        .patch(
            &format!("/v1/examinations/{}/entries/{entry}", published.examination),
            &published.session,
            patch,
        )
        .await
}

/// The entry `entry` once its context values are changed to `values`.
async fn entry_context(published: &Published, entry: EntryId, values: &Value) -> Value {
    let changed = change_entry(published, entry, &json!({ "context_values": values })).await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    changed.json()
}

/// platform/entries#Variable the test does not declare
#[tokio::test]
async fn an_entrys_value_of_a_variable_the_test_does_not_declare_is_refused() {
    let published = Published::of_package(&context_package(), 1).await;
    let entry = published.entry();

    let refused = change_entry(
        &published,
        entry,
        &json!({ "context_values": { "COHORT": string("C1"), "SUBJECT": string("physics") } }),
    )
    .await;

    assert_eq!(invalid_fields(&refused), ["/context_values/SUBJECT"]);
    let listed = published.entries().await;
    assert_eq!(listed[0].get("context_values"), None, "{listed:?}");
}

/// platform/entries#Context of an entry too long
#[tokio::test]
async fn an_entry_takes_context_values_of_4096_bytes_and_100_values_at_most() {
    let published = Published::of_package(&subjects_package(), 1).await;
    let entry = published.entry();
    let subjects = json!({ "SUBJECTS": { "list": { "identifier": ["physics", "biology"] } } });
    let long = json!({ "S": { "base": { "string": "a".repeat(4_096 - 28 + 1) } } });
    let many = json!({ "FIELDS": { "record": vec![json!({}); 100 - 2] } });

    let stated = entry_context(&published, entry, &subjects).await;
    let refused = [
        change_entry(&published, entry, &json!({ "context_values": long })).await,
        change_entry(&published, entry, &json!({ "context_values": many })).await,
    ];

    assert_eq!(stated["context_values"], subjects);
    for refused in refused {
        assert_eq!(invalid_fields(&refused), ["/context_values"]);
    }
    let audited: i64 =
        sqlx::query_scalar("SELECT count(*) FROM audit_records WHERE action = 'entry.set_context'")
            .fetch_one(&published.instance.database.pool)
            .await
            .expect("the audit records");
    assert_eq!(audited, 1);
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let closed = change_entry(&published, entry, &json!({ "context_values": null })).await;
    assert_eq!(closed.status(), StatusCode::CONFLICT);
    assert_eq!(closed.json::<Value>()["code"], "examination_closed");
}

/// platform/entries#Entry's value over the examination's
#[tokio::test]
async fn an_entrys_value_takes_the_place_of_the_examinations_in_its_attempt_alone() {
    let published = Published::of_package(&context_package(), 2).await;
    let stated = published
        .change(&json!({ "context_values": { "COHORT": string("B2") } }))
        .await;
    assert_eq!(stated.status(), StatusCode::OK);
    let [first, second] = [0, 1].map(|position| published.codes[position].0);
    entry_context(&published, first, &json!({ "COHORT": string("C1") })).await;

    let read = [
        outcomes_of(&published, first).await,
        outcomes_of(&published, second).await,
    ];

    let group = |text: &str| Some(QtiValue(string(text)));
    assert_eq!(read.map(|[_, group]| group), [group("C1"), group("B2")]);
}

/// The files of a package of a test of a test part for each of `physics`,
/// `chemistry`, and `biology`, of one item each, which a candidate is
/// presented when the context variable `SUBJECTS` holds its identifier.
pub(crate) fn subjects_package() -> Vec<(String, Vec<u8>)> {
    let item = |subject: &str| {
        format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="{subject}" title="{subject}" adaptive="false" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>
  <qti-item-body>
    <qti-choice-interaction response-identifier="RESPONSE" max-choices="1">
      <qti-simple-choice identifier="A">Yes</qti-simple-choice>
      <qti-simple-choice identifier="B">No</qti-simple-choice>
    </qti-choice-interaction>
  </qti-item-body>
</qti-assessment-item>"#
        )
    };
    let subjects = ["physics", "chemistry", "biology"];
    let items: Vec<(String, String)> = subjects
        .iter()
        .map(|subject| (format!("items/{subject}.xml"), item(subject)))
        .collect();
    let mut parts = String::new();
    for (index, subject) in subjects.iter().enumerate() {
        let number = index + 1;
        write!(
            parts,
            r#"<qti-test-part identifier="{subject}" navigation-mode="nonlinear" submission-mode="individual">
    <qti-pre-condition>
      <qti-and>
        <qti-not><qti-is-null><qti-variable identifier="SUBJECTS"/></qti-is-null></qti-not>
        <qti-member><qti-base-value base-type="identifier">{subject}</qti-base-value><qti-variable identifier="SUBJECTS"/></qti-member>
      </qti-and>
    </qti-pre-condition>
    <qti-assessment-section identifier="S{number}" title="{subject}" visible="true"><qti-assessment-item-ref identifier="I{number}" href="items/{subject}.xml"/></qti-assessment-section>
  </qti-test-part>"#
        )
        .expect("a string is written to");
    }
    let declared = with_test_parts(&package_of("subjects", &items), &parts);
    with_test(&declared, |test| {
        let declaration = r#"<qti-context-declaration identifier="SUBJECTS" cardinality="multiple" base-type="identifier"/>"#;
        test.replacen(
            "<qti-test-part",
            &format!("{declaration}\n  <qti-test-part"),
            1,
        )
    })
}

/// platform/entries#Subjects a candidate chose
/// platform/attempt-settings#Subject misspelt
#[tokio::test]
async fn a_candidate_is_presented_the_test_parts_of_the_subjects_their_entry_names() {
    let published = Published::of_package(&subjects_package(), 1).await;
    let entry = published.entry();
    let subjects = json!({ "SUBJECTS": { "list": { "identifier": ["physics", "biology"] } } });
    let changed = entry_context(&published, entry, &subjects).await;
    assert_eq!(changed["context_values"], subjects);
    let misspelt = json!({ "SUBJECTS": { "list": { "identifier": ["physics", "biologi"] } } });
    let refused = change_entry(&published, entry, &json!({ "context_values": misspelt })).await;
    assert_eq!(invalid_fields(&refused), ["/context_values/SUBJECTS"]);
    assert_eq!(
        refused.json::<Value>()["errors"][0]["detail"],
        "names biologi, and takes the identifiers of these test parts alone: physics, chemistry, biology"
    );
    assert_eq!(published.entries().await[0]["context_values"], subjects);

    let entry_token = published.enter(entry).await;
    assert_eq!(published.admit(entry).await.status(), StatusCode::OK);
    let access: Value = published.start(&entry_token).await.json();
    let token = access["candidate_session_token"].as_str().expect("a token");
    let attempt = access["attempt"].as_str().expect("an attempt");
    let move_on = async |from: &str| {
        provatia_kernel_testing::send_as_candidate(
            token,
            Method::POST,
            &["v1", "attempts", attempt, "moves"],
            Some(json!({ "save": format!("from-{from}"), "from": from, "move": "end_test_part" })),
        )
        .await
    };

    let first = provatia_kernel_testing::send_as_candidate(
        token,
        Method::GET,
        &["v1", "attempts", attempt, "item"],
        None,
    )
    .await;
    let second = move_on("I1").await;
    let last = move_on("I3").await;

    assert_eq!(first["position"], "I1");
    assert_eq!(second["position"], "I3", "{second}");
    assert_eq!(last["state"], "completed", "{last}");
}

/// platform/attempt-settings#Entry that names no part
#[tokio::test]
async fn a_start_of_an_entry_without_a_part_is_refused_until_staff_give_it_one() {
    let published = Published::of_package(&subjects_package(), 1).await;
    let entry = published.entry();
    let entry_token = published.enter(entry).await;
    assert_eq!(published.admit(entry).await.status(), StatusCode::OK);

    let refused = published.start(&entry_token).await;

    assert_eq!(refused.conflict(), "nothing_presented");
    let listed = published.entries().await;
    assert_eq!(listed[0]["state"], "admitted", "{listed:?}");
    assert_eq!(listed[0]["attempt_count"], 0, "{listed:?}");
    let chosen = json!({ "SUBJECTS": { "list": { "identifier": ["chemistry"] } } });
    entry_context(&published, entry, &chosen).await;
    let access = (published.start(&entry_token).await).json_with(StatusCode::OK);
    let token = access["candidate_session_token"].as_str().expect("a token");
    let attempt = access["attempt"].as_str().expect("an attempt");
    let path = ["v1", "attempts", attempt, "item"];
    let first = provatia_kernel_testing::send_as_candidate(token, Method::GET, &path, None).await;
    assert_eq!(first["position"], "I2", "{first}");
}

/// The package of a test of two parts, `P1` of 7,200 seconds and `P2` of
/// 600, of one item each.
pub(crate) fn two_parts() -> Vec<(String, Vec<u8>)> {
    let parts = r#"<qti-test-part identifier="P1" navigation-mode="nonlinear" submission-mode="individual">
    <qti-time-limits max-time="7200"/>
    <qti-assessment-section identifier="S1" title="First" visible="true"><qti-assessment-item-ref identifier="I1" href="items/context.xml"/></qti-assessment-section>
  </qti-test-part>
  <qti-test-part identifier="P2" navigation-mode="nonlinear" submission-mode="individual">
    <qti-time-limits max-time="600"/>
    <qti-assessment-section identifier="S2" title="Second" visible="true"><qti-assessment-item-ref identifier="I2" href="items/context.xml"/></qti-assessment-section>
  </qti-test-part>"#;
    with_test_parts(&context_package(), parts)
}

/// platform/entries#After the start
#[tokio::test]
async fn the_settings_of_an_entry_change_only_until_its_attempt_starts() {
    let published = Published::of_package(&two_parts(), 1).await;
    let entry = published.entry();
    let given = json!({ "additional_seconds": { "P1": 1800, "P2": 300 } });

    let before = change_entry(&published, entry, &given).await;
    published.started(entry).await;
    let after = change_entry(
        &published,
        entry,
        &json!({ "additional_seconds": { "P1": 600 } }),
    )
    .await;
    let context = json!({ "context_values": { "COHORT": string("B2") } });
    let context = change_entry(&published, entry, &context).await;
    let same = change_entry(&published, entry, &given).await;

    assert_eq!(before.status(), StatusCode::OK, "{}", before.text());
    assert_eq!(
        before.json::<Value>()["additional_seconds"],
        json!({ "P1": 1800, "P2": 300 })
    );
    for refused in [after, context] {
        assert_eq!(refused.status(), StatusCode::CONFLICT);
        assert_eq!(refused.json::<Value>()["code"], "attempt_started");
    }
    assert_eq!(same.status(), StatusCode::OK, "the same time is no change");
}

/// platform/audit#Twice the time for one candidate
/// platform/invigilation#Additional time given twice
#[tokio::test]
async fn who_gave_an_entry_how_much_time_stands_in_the_trail_and_in_its_record() {
    let published = Published::of_package(&two_parts(), 1).await;
    let (instance, entry) = (&published.instance, published.entry());
    let twice = json!({
        "additional_seconds": { "P1": 3_600 },
        "room": "Lab 2",
        "context_values": { "COHORT": string("B2") },
    });
    for given in [twice, json!({ "additional_seconds": { "P1": 600 } })] {
        let changed = change_entry(&published, entry, &given).await;
        assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    }

    let administrator = published
        .staff_session("auditor@example.org", &[Role::Administrator])
        .await;
    let trail = instance
        .read(
            &format!("/v1/audit-records?resource={entry}"),
            &administrator,
        )
        .await;
    let recorded: Vec<Value> = (trail["data"].as_array().expect("the records").iter())
        .map(|record| json!([record["action"], record["changes"]]))
        .collect();
    let of_first = "/additional_seconds/P1";
    assert_eq!(
        recorded,
        [
            json!(["entry.set_context", [{ "field": "/context_values/COHORT" }]]),
            json!(["entry.set_additional_time", [{ "field": of_first, "after": 3_600 }]]),
            json!(["entry.set_room", null]),
            json!([
                "entry.set_additional_time",
                [{ "field": of_first, "before": 3_600, "after": 600 }],
            ]),
        ]
    );
    let path = format!(
        "/v1/examinations/{}/entries/{entry}/record",
        published.examination
    );
    let record = instance.read(&path, &published.session).await;
    let me = instance.read("/v1/me", &published.session).await;
    let timed: Vec<&Value> = (record["happenings"].as_array().expect("happenings").iter())
        .filter(|happening| happening["type"] == "entry.additional_time_set")
        .collect();
    let [first, second] = timed[..] else {
        panic!("two changes: {record}");
    };
    for (happening, former, seconds) in [(first, json!(null), 3_600), (second, json!(3_600), 600)] {
        assert_eq!(happening["actor"], me["id"]);
        assert_eq!(happening["unit"], "P1");
        assert_eq!(happening["former_seconds"], former);
        assert_eq!(happening["seconds"], seconds);
    }
}

/// services/api-conventions#Member of an object removed
#[tokio::test]
async fn the_seconds_of_one_unit_change_and_go_without_those_of_another() {
    let published = Published::of_package(&two_parts(), 1).await;
    let entry = published.entry();
    let mut held = Vec::new();

    for seconds in [
        json!({ "P1": 1800, "P2": 300 }),
        json!({ "P1": 600 }),
        json!({ "P1": null }),
        json!(null),
    ] {
        let change = json!({ "additional_seconds": seconds });
        let changed = change_entry(&published, entry, &change).await;
        assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
        held.push(changed.json::<Value>()["additional_seconds"].clone());
    }

    assert_eq!(
        held,
        [
            json!({ "P1": 1800, "P2": 300 }),
            json!({ "P1": 600, "P2": 300 }),
            json!({ "P2": 300 }),
            json!(null),
        ]
    );
}

/// platform/entries#Unit the test does not hold
/// platform/entries#Section without a time limit
#[tokio::test]
async fn additional_seconds_of_a_unit_whose_time_the_test_does_not_limit_are_refused() {
    let published = Published::of_package(&two_parts(), 1).await;
    let entry = published.entry();

    let refused = change_entry(
        &published,
        entry,
        &json!({ "additional_seconds": { "P1": 1800, "P3": 300, "S1": 300, "context": 300 } }),
    )
    .await;
    let held = change_entry(
        &published,
        entry,
        &json!({ "additional_seconds": { "P2": 60, "I2": 60 } }),
    )
    .await;

    assert_eq!(
        invalid_fields(&refused),
        ["P3", "S1", "context"].map(|unit| format!("/additional_seconds/{unit}"))
    );
    assert_eq!(held.status(), StatusCode::OK, "{}", held.text());
}

/// platform/entries#Unit gone from a changed test
#[tokio::test]
async fn a_draft_whose_entry_names_a_unit_its_new_test_lacks_is_not_published() {
    let (instance, session, _) = signed_in(&[Role::Author, Role::Invigilator]).await;
    let examination =
        examination_with_entries(&instance, &session, (&two_parts(), 1), &open_window()).await;
    let entries = instance
        .read(&format!("/v1/examinations/{examination}/entries"), &session)
        .await;
    let entry = entries["data"][0]["id"].as_str().expect("an entry");
    let given = instance
        .patch(
            &format!("/v1/examinations/{examination}/entries/{entry}"),
            &session,
            &json!({ "additional_seconds": { "P1": 1800 } }),
        )
        .await;
    assert_eq!(given.status(), StatusCode::OK, "{}", given.text());
    let second: Value = import_package(&instance, &session, &context_package())
        .await
        .json();
    assert_eq!(second["content"][0]["version"], 2, "{second}");
    let changed = instance
        .patch(
            &format!("/v1/examinations/{examination}"),
            &session,
            &json!({ "test_version": 2 }),
        )
        .await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());

    let refused = publish(&instance, &session, &examination).await;

    assert_eq!(
        invalid_fields(&refused),
        [format!("/entries/{entry}/additional_seconds/P1")]
    );
    let read = instance
        .read(&format!("/v1/examinations/{examination}"), &session)
        .await;
    assert_eq!(read["state"], "draft");
}

/// platform/entries#Another test as an entry is changed
#[tokio::test]
async fn a_change_of_an_entry_checked_against_a_test_the_draft_offers_no_more_is_refused() {
    let (instance, session, _) = signed_in(&[Role::Author, Role::Invigilator]).await;
    let examination =
        examination_with_entries(&instance, &session, (&two_parts(), 1), &open_window()).await;
    let entries = format!("/v1/examinations/{examination}/entries");
    let listed = instance.read(&entries, &session).await;
    let entry = listed["data"][0]["id"].as_str().expect("an entry");
    let entry = format!("{entries}/{entry}");
    let given = json!({ "additional_seconds": { "P1": 1800 } });

    let refused = overtaken_by(
        &instance,
        "UPDATE examinations SET test_version = 2",
        instance.patch(&entry, &session, &given),
    )
    .await;

    assert_eq!(refused.conflict(), "examination_changed");
    let read = instance.read(&entry, &session).await;
    assert_eq!(read.get("additional_seconds"), None, "{read}");
}

/// platform/entries#Accommodation of PPPK
#[tokio::test]
async fn an_entry_gives_each_part_the_additional_time_it_states() {
    let published = Published::of_package(&two_parts(), 1).await;
    let entry = published.entry();
    let given = published
        .instance
        .patch(
            &format!("/v1/examinations/{}/entries/{entry}", published.examination),
            &published.session,
            &json!({ "additional_seconds": { "P1": 1800, "P2": 300 } }),
        )
        .await;
    assert_eq!(given.status(), StatusCode::OK, "{}", given.text());

    let entry_token = published.enter(entry).await;
    assert_eq!(published.admit(entry).await.status(), StatusCode::OK);
    let access: Value = published.start(&entry_token).await.json();
    let token = access["candidate_session_token"].as_str().expect("a token");
    let attempt = access["attempt"].as_str().expect("an attempt");
    let first = provatia_kernel_testing::send_as_candidate(
        token,
        Method::GET,
        &["v1", "attempts", attempt, "item"],
        None,
    )
    .await;
    let second = provatia_kernel_testing::send_as_candidate(
        token,
        Method::POST,
        &["v1", "attempts", attempt, "moves"],
        Some(json!({ "save": "move-1", "from": "I1", "move": "end_test_part" })),
    )
    .await;

    let close = |left: f64, expected: f64| (expected - 60.0..=expected).contains(&left);
    assert!(close(left(&first, "P1"), 9_000.0), "{first}");
    assert!(close(left(&second, "P2"), 900.0), "{second}");
}

/// An entry of an examination of [`two_parts`] on an instance that reaches
/// the kernel through `proxy`, given 1,800 additional seconds for `P1`,
/// admitted, and the entry token its candidate starts with.
async fn admitted_with_time(proxy: &RecordingProxy) -> (Published, EntryId, String) {
    let published = Published::through(proxy.url().as_str(), &two_parts(), 1).await;
    let entry = published.entry();
    let given = change_entry(
        &published,
        entry,
        &json!({ "additional_seconds": { "P1": 1800 } }),
    )
    .await;
    assert_eq!(given.status(), StatusCode::OK, "{}", given.text());
    let entry_token = published.enter(entry).await;
    assert_eq!(published.admit(entry).await.status(), StatusCode::OK);
    (published, entry, entry_token)
}

/// The answer to the change of the additional seconds of `entry` to 600
/// for `P1`.
async fn shortened(published: &Published, entry: EntryId) -> Answer {
    change_entry(
        published,
        entry,
        &json!({ "additional_seconds": { "P1": 600 } }),
    )
    .await
}

/// What the kernel answers a request that it failed.
fn failure() -> Value {
    json!({
        "type": "about:blank", "title": "Internal Server Error", "status": 500,
        "code": "internal_error", "detail": "the kernel failed",
    })
}

/// platform/entries#Change during the start
#[tokio::test]
async fn a_change_of_additional_seconds_while_the_kernel_starts_the_attempt_is_refused() {
    let proxy = RecordingProxy::start().await;
    let (published, entry, entry_token) = admitted_with_time(&proxy).await;
    let held = proxy.hold("/attempts");

    let (started, during) = tokio::join!(published.start(&entry_token), async {
        held.arrived().await;
        let during = shortened(&published, entry).await;
        held.release();
        during
    });

    assert_eq!(during.status(), StatusCode::CONFLICT, "{}", during.text());
    assert_eq!(during.json::<Value>()["code"], "attempt_started");
    assert_eq!(started.status(), StatusCode::OK, "{}", started.text());
    let access: Value = started.json();
    let token = access["candidate_session_token"].as_str().expect("a token");
    let attempt = access["attempt"].as_str().expect("an attempt");
    let item = provatia_kernel_testing::send_as_candidate(
        token,
        Method::GET,
        &["v1", "attempts", attempt, "item"],
        None,
    )
    .await;
    let given = left(&item, "P1");
    assert!((8_940.0..=9_000.0).contains(&given), "{item}");
    let listed = published.entries().await;
    assert_eq!(listed[0]["additional_seconds"], json!({ "P1": 1800 }));
}

/// platform/entries#Start that fails
#[tokio::test]
async fn a_start_the_kernel_fails_lets_the_additional_seconds_change_at_once() {
    let proxy = RecordingProxy::start().await;
    let (published, entry, entry_token) = admitted_with_time(&proxy).await;
    let held = proxy.hold("/attempts");

    let (failed, ()) = tokio::join!(published.start(&entry_token), async {
        held.arrived().await;
        held.refuse(failure());
    });
    let changed = shortened(&published, entry).await;

    assert_eq!(
        failed.status(),
        StatusCode::SERVICE_UNAVAILABLE,
        "{}",
        failed.text()
    );
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    assert_eq!(
        changed.json::<Value>()["additional_seconds"],
        json!({ "P1": 600 })
    );
}

/// platform/entries#Start given up
#[tokio::test]
async fn a_start_given_up_holds_the_additional_seconds_for_60_seconds_at_most() {
    let proxy = RecordingProxy::start().await;
    let (published, entry, entry_token) = admitted_with_time(&proxy).await;
    let pool = &published.instance.database.pool;
    let held = proxy.hold("/attempts");

    // The candidate's browser leaves while the kernel is asked.
    tokio::select! {
        answered = published.start(&entry_token) => {
            panic!("the kernel is asked still: {}", answered.text())
        }
        () = held.arrived() => {}
    }
    let left: f64 = sqlx::query_scalar(
        "SELECT extract(epoch FROM starting_until - now())::double precision FROM entries",
    )
    .fetch_one(pool)
    .await
    .expect("the hold");
    let refused = shortened(&published, entry).await;
    // The 60 seconds passed, which no test may wait for.
    sqlx::query("UPDATE entries SET starting_until = starting_until - interval '60 seconds'")
        .execute(pool)
        .await
        .expect("the hold");
    let accepted = shortened(&published, entry).await;

    assert!((30.0..=60.0).contains(&left), "held for {left} s");

    assert_eq!(refused.status(), StatusCode::CONFLICT, "{}", refused.text());
    assert_eq!(refused.json::<Value>()["code"], "attempt_started");
    assert_eq!(accepted.status(), StatusCode::OK, "{}", accepted.text());
}

/// The kernel gives the attempt it started to the candidate's next start, with
/// the settings the first read.
///
/// platform/entries#Start whose answer is lost
#[tokio::test]
async fn the_settings_of_an_attempt_the_kernel_started_without_telling_do_not_change() {
    let proxy = RecordingProxy::start().await;
    let (published, entry, entry_token) = admitted_with_time(&proxy).await;
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let answer = proxy.hold_answer("/attempts");
    let (failed, ()) = tokio::join!(published.start(&entry_token), async {
        answer.arrived().await;
        answer.refuse(failure());
    });
    assert_eq!(failed.status(), StatusCode::SERVICE_UNAVAILABLE);

    let changed = shortened(&published, entry).await;
    let listed = json!({
        "reference": published.entries().await[0]["reference"],
        "context_values": { "COHORT": string("B2") },
    });
    let path = format!("/v1/examinations/{}/entries/import", published.examination);
    let list = json!({ "candidates": [listed] });
    let given = (published.instance)
        .post(&path, &administrator, &list)
        .await;

    assert_eq!(changed.status(), StatusCode::CONFLICT, "{}", changed.text());
    assert_eq!(changed.json::<Value>()["code"], "attempt_started");
    let given = given.json_with(StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(given["errors"][0]["field"], "/candidates/0/context_values");
    let started = published.start(&entry_token).await;
    let access = started.json_with(StatusCode::OK);
    let token = access["candidate_session_token"].as_str().expect("a token");
    let attempt = access["attempt"].as_str().expect("an attempt");
    let path = ["v1", "attempts", attempt, "item"];
    let item = provatia_kernel_testing::send_as_candidate(token, Method::GET, &path, None).await;
    let left = left(&item, "P1");
    assert!((8_940.0..=9_000.0).contains(&left), "{item}");
}
