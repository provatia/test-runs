//! A list of candidates given to an examination: who is entered and
//! registered, what each is given, what is refused, and who still lacks what
//! the test needs.

use provatia_platform::access::Role;
use reqwest::{Method, StatusCode};
use serde_json::{Map, Value, json};

use crate::context::{invalid_fields, subjects_package};
use crate::instance::{Answer, Instance};
use crate::support::{
    Published, examination_with_entries, open_window, organization_of, overtaken_by,
    second_stage_package, signed_in, with_test,
};

/// An instance with the session of an administrator, and a draft without
/// entries of the test of `files`.
async fn empty_draft(files: &[(String, Vec<u8>)]) -> (Instance, String, String) {
    let (instance, administrator, _) = signed_in(&[Role::Administrator]).await;
    let draft =
        examination_with_entries(&instance, &administrator, (files, 0), &open_window()).await;
    (instance, administrator, draft)
}

/// The answer to `session` giving `examination` the list `list`.
async fn give(instance: &Instance, session: &str, examination: &str, list: &Value) -> Answer {
    let path = format!("/v1/examinations/{examination}/entries/import");
    instance.post(&path, session, list).await
}

/// The room and the scores from elsewhere of each entry of `examination` that
/// `query` asks for, by the candidate's reference.
async fn held(instance: &Instance, session: &str, examination: &str, query: &str) -> Value {
    let path = format!("/v1/examinations/{examination}/entries{query}");
    let listed = instance.read(&path, session).await;
    let entries = listed["data"].as_array().expect("a page of entries");
    let held: Map<String, Value> = entries
        .iter()
        .map(|entry| {
            let reference = entry["reference"].as_str().expect("a reference");
            let held = json!([entry["room"], entry["outcomes"]["SKD"]]);
            (reference.to_owned(), held)
        })
        .collect();
    held.into()
}

/// The actions of the audit trail of `instance` but those of the sessions,
/// each with how often it stands there.
async fn recorded(instance: &Instance) -> Vec<(String, i64)> {
    sqlx::query_as(
        "SELECT action, count(*) FROM audit_records
         WHERE action IN ('candidate.create', 'entry.add', 'outcome.supply')
            OR action LIKE 'entry.set_%'
         GROUP BY action ORDER BY action",
    )
    .fetch_all(&instance.database.pool)
    .await
    .expect("the audit trail")
}

/// platform/entries#List of those who passed the earlier stage
#[tokio::test]
async fn a_list_enters_and_registers_who_is_missing_and_changes_nothing_the_second_time() {
    let (instance, administrator, draft) = empty_draft(&second_stage_package()).await;
    let ani = json!({ "name": "Ani Wijaya", "reference": "P001" });
    instance
        .post("/v1/candidate-records", &administrator, &ani)
        .await
        .json_with(StatusCode::CREATED);
    let listed = |reference: &str, name: &str, score: f64| {
        json!({
            "reference": reference, "name": name, "room": "Saturday", "outcomes": { "SKD": score },
        })
    };
    let list = json!({ "candidates": [
        listed("P001", "Ani Wijaya", 398.0),
        listed("P002", "Budi Santoso", 377.0),
        listed("P003", "Citra Dewi", 421.5),
    ] });

    let first = give(&instance, &administrator, &draft, &list).await;
    let after_first = recorded(&instance).await;
    let second = give(&instance, &administrator, &draft, &list).await;

    let nothing = json!({
        "entered": 0, "registered": 0, "unchanged": 3, "withdrawn": 0, "released": 0, "changes": [],
    });
    assert_eq!(
        first.json_with(StatusCode::OK),
        json!({ "entered": 3, "registered": 2, "unchanged": 0, "withdrawn": 0, "released": 0, "changes": [] })
    );
    assert_eq!(second.json_with(StatusCode::OK), nothing);
    assert_eq!(
        held(&instance, &administrator, &draft, "").await,
        json!({
            "P001": ["Saturday", 398.0], "P002": ["Saturday", 377.0], "P003": ["Saturday", 421.5],
        })
    );
    let expected = [
        ("candidate.create", 3),
        ("entry.add", 1),
        ("outcome.supply", 3),
    ];
    assert_eq!(
        after_first,
        expected.map(|(action, count)| (action.to_owned(), count))
    );
    assert_eq!(recorded(&instance).await, after_first);

    let moved = json!({ "candidates": [{ "reference": "P002", "room": "Sunday" }] });
    let moved = give(&instance, &administrator, &draft, &moved).await;
    assert_eq!(moved.status(), StatusCode::OK, "{}", moved.text());
    let of_room = ("entry.set_room".to_owned(), 1);
    assert!(recorded(&instance).await.contains(&of_room));
}

/// platform/entries#Two corrected scores among three
/// platform/entries#Score alone
#[tokio::test]
async fn a_list_says_beforehand_what_it_would_change_and_leaves_what_it_does_not_name() {
    let (instance, administrator, draft) = empty_draft(&second_stage_package()).await;
    let earlier = json!({ "candidates": [
        { "reference": "P001", "name": "Ani", "outcomes": { "SKD": 398 } },
        { "reference": "P002", "name": "Budi", "room": "Saturday", "outcomes": { "SKD": 377 } },
        { "reference": "P003", "name": "Citra" },
    ] });
    let entered = give(&instance, &administrator, &draft, &earlier).await;
    assert_eq!(entered.status(), StatusCode::OK, "{}", entered.text());
    let before = held(&instance, &administrator, &draft, "").await;

    let corrected = |preview: bool| {
        json!({ "preview": preview, "candidates": [
            { "reference": "P001", "outcomes": { "SKD": 398 } },
            { "reference": "P002", "outcomes": { "SKD": 387 } },
            { "reference": "P003", "outcomes": { "SKD": 366 } },
        ] })
    };
    let asked = give(&instance, &administrator, &draft, &corrected(true)).await;
    let meanwhile = held(&instance, &administrator, &draft, "").await;
    let taken = give(&instance, &administrator, &draft, &corrected(false)).await;

    let changes = json!([
        {
            "reference": "P002", "room": "Saturday", "context_values": {},
            "outcomes": { "SKD": 377.0 },
        },
        { "reference": "P003", "room": null, "context_values": {}, "outcomes": {} },
    ]);
    for answer in [asked, taken] {
        assert_eq!(
            answer.json_with(StatusCode::OK),
            json!({
                "entered": 0, "registered": 0, "unchanged": 1, "withdrawn": 0, "released": 0, "changes": changes,
            })
        );
    }
    assert_eq!(meanwhile, before);
    assert_eq!(
        held(&instance, &administrator, &draft, "").await,
        json!({ "P001": [null, 398.0], "P002": ["Saturday", 387.0], "P003": [null, 366.0] })
    );
}

/// platform/entries#List with a score without the scope
/// platform/entries#Two scores that the test does not take
/// platform/entries#Candidate named twice
/// platform/entries#Number of somebody else
#[tokio::test]
async fn a_list_with_a_fault_names_the_place_of_each_and_enters_nobody() {
    let (instance, administrator, draft) = empty_draft(&second_stage_package()).await;
    let organization = organization_of(&instance).await;
    let invigilator = instance
        .staff_session(organization, "budi@example.org", &[Role::Invigilator])
        .await;
    let ani = json!({ "name": "Ani Wijaya", "reference": "P001" });
    instance
        .post("/v1/candidate-records", &administrator, &ani)
        .await
        .json_with(StatusCode::CREATED);
    let named = |reference: &str| json!({ "reference": reference, "name": "Ani Wijaya" });

    let scored = json!({ "candidates": [
        named("P001"), { "reference": "P002", "name": "Dewi", "outcomes": { "SKD": 377 } },
    ] });
    let unscoped = give(&instance, &invigilator, &draft, &scored)
        .await
        .json_with(StatusCode::FORBIDDEN);
    assert_eq!(unscoped["code"], "missing_scope");
    assert!(
        unscoped["detail"]
            .as_str()
            .is_some_and(|detail| detail.contains("results:write")),
        "{unscoped}"
    );

    let given = |reference: &str, score: Value| json!({ "reference": reference, "name": "Dewi", "outcomes": { "SKD": score } });
    let unnamed = json!({ "reference": "P004" });
    let somebody = json!({ "reference": "P001", "name": "Budi Santoso" });
    for (candidates, fields) in [
        (
            json!([named("P001"), named("P002"), named("P001")]),
            vec!["/candidates/2/reference"],
        ),
        (
            json!([
                given("P002", json!(4_000)),
                given("P003", json!(377)),
                given("P004", json!("many")),
            ]),
            vec!["/candidates/0/outcomes/SKD", "/candidates/2/outcomes/SKD"],
        ),
        (
            json!([somebody, unnamed, named("P005")]),
            vec!["/candidates/0/name", "/candidates/1/name"],
        ),
    ] {
        let list = json!({ "candidates": candidates });
        let refused = give(&instance, &administrator, &draft, &list).await;
        assert_eq!(invalid_fields(&refused), fields);
    }
    assert_eq!(held(&instance, &administrator, &draft, "").await, json!({}));
    let kept: Vec<String> = sqlx::query_scalar("SELECT name FROM candidate_records")
        .fetch_all(&instance.database.pool)
        .await
        .expect("the candidate records");
    assert_eq!(kept, ["Ani Wijaya"]);
}

/// platform/attempt-settings#Subject misspelt in a list
#[tokio::test]
async fn a_list_that_misspells_a_subject_names_who_was_given_it_and_enters_nobody() {
    let (instance, administrator, draft) = empty_draft(&subjects_package()).await;
    let choosing = |reference: &str, subject: &str| {
        json!({
            "reference": reference, "name": "Dewi",
            "context_values": { "SUBJECTS": { "list": { "identifier": [subject] } } },
        })
    };
    let list = json!({ "candidates": [
        choosing("P001", "physics"), choosing("P002", "biologi"),
    ] });

    let refused = give(&instance, &administrator, &draft, &list).await;

    assert_eq!(
        invalid_fields(&refused),
        ["/candidates/1/context_values/SUBJECTS"]
    );
    assert_eq!(held(&instance, &administrator, &draft, "").await, json!({}));
}

/// platform/entries#Another test as a list is taken
#[tokio::test]
async fn a_list_checked_against_a_test_that_the_draft_offers_no_more_enters_nobody() {
    let (instance, administrator, draft) = empty_draft(&subjects_package()).await;
    let choosing = |reference: &str| {
        json!({
            "reference": reference, "name": "Dewi",
            "context_values": { "SUBJECTS": { "list": { "identifier": ["physics"] } } },
        })
    };
    let list = json!({ "candidates": [choosing("P001"), choosing("P002")] });

    let refused = overtaken_by(
        &instance,
        "UPDATE examinations SET test_version = 2",
        give(&instance, &administrator, &draft, &list),
    )
    .await;

    assert_eq!(refused.conflict(), "examination_changed");
    assert_eq!(held(&instance, &administrator, &draft, "").await, json!({}));
}

/// platform/entries#List after the close
#[tokio::test]
async fn a_closed_examination_takes_the_scores_of_a_list_and_no_candidate() {
    let published = Published::by_administrator((&second_stage_package(), 1), &open_window()).await;
    let entries = published.entries().await;
    let reference = entries[0]["reference"].as_str().expect("a reference");
    let closed = published.close().await;
    assert_eq!(closed.status(), StatusCode::OK, "{}", closed.text());
    let give = async |candidate: Value| {
        let list = json!({ "candidates": [candidate] });
        give(
            &published.instance,
            &published.session,
            &published.examination,
            &list,
        )
        .await
    };

    let scored = give(json!({ "reference": reference, "outcomes": { "SKD": 398 } })).await;
    let moved = give(json!({ "reference": reference, "room": "Lab 2" })).await;
    let entered = give(json!({ "reference": "P009", "name": "Eka" })).await;

    assert_eq!(
        scored.json_with(StatusCode::OK)["changes"][0]["outcomes"],
        json!({})
    );
    for refused in [moved, entered] {
        let refused = refused.json_with(StatusCode::CONFLICT);
        assert_eq!(refused["code"], "examination_closed");
    }
}

/// platform/entries#Parts of a candidate who has started
#[tokio::test]
async fn a_list_changes_no_part_of_a_candidate_who_has_started() {
    let published = Published::of_package(&subjects_package(), 1).await;
    let entries = published.entries().await;
    let choosing = |subject: &str| {
        json!({ "candidates": [{
            "reference": entries[0]["reference"],
            "context_values": { "SUBJECTS": { "list": { "identifier": [subject] } } },
        }] })
    };
    let give = async |list: &Value| {
        give(
            &published.instance,
            &published.session,
            &published.examination,
            list,
        )
        .await
    };
    let chosen = give(&choosing("physics")).await;
    assert_eq!(chosen.status(), StatusCode::OK, "{}", chosen.text());
    published.started(published.entry()).await;

    let same = give(&choosing("physics")).await;
    let other = give(&choosing("biology")).await;

    assert_eq!(same.json_with(StatusCode::OK)["unchanged"], 1);
    assert_eq!(invalid_fields(&other), ["/candidates/0/context_values"]);
}

/// The files of [`subjects_package`], whose test needs the score `SKD` too.
fn scored_subjects_package() -> Vec<(String, Vec<u8>)> {
    with_test(&subjects_package(), |test| {
        test.replacen(
            "<qti-test-part",
            r#"<qti-outcome-declaration identifier="SKD" cardinality="single" base-type="float" external-scored="externalMachine"/>
  <qti-test-part"#,
            1,
        )
    })
}

/// platform/entries#Score corrected since a list was looked at
/// platform/entries#List sent again after a lost answer
#[tokio::test]
async fn a_list_is_taken_as_it_was_looked_at_or_not_at_all() {
    let (instance, administrator, draft) = empty_draft(&scored_subjects_package()).await;
    let choosing = |subject: &str| json!({ "SUBJECTS": { "list": { "identifier": [subject] } } });
    let earlier = json!({ "candidates": [
        { "reference": "P001", "name": "Ani", "room": "Lab 1", "context_values": choosing("physics"),
          "outcomes": { "SKD": 350 } },
        { "reference": "P002", "name": "Budi" },
    ] });
    let entered = give(&instance, &administrator, &draft, &earlier).await;
    assert_eq!(entered.status(), StatusCode::OK, "{}", entered.text());
    let entries = format!("/v1/examinations/{draft}/entries");
    let import = format!("{entries}/import");
    let send = async |list: Value, tag: Option<&str>| {
        let request = (Method::POST, import.as_str());
        (instance.replace(request, &administrator, tag, &list)).await
    };

    for (place, (listed, by_colleague)) in [
        (
            json!({ "reference": "P001", "outcomes": { "SKD": 350 } }),
            json!({ "reference": "P001", "outcomes": { "SKD": 450 } }),
        ),
        (
            json!({ "reference": "P001", "room": "Lab 1" }),
            json!({ "reference": "P001", "room": "Lab 2" }),
        ),
        (
            json!({ "reference": "P001", "context_values": choosing("physics") }),
            json!({ "reference": "P001", "context_values": choosing("biology") }),
        ),
        (
            json!({ "reference": "P003", "name": "Citra" }),
            json!({ "reference": "P003", "name": "Citra", "outcomes": { "SKD": 400 } }),
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let list = |preview: bool| {
            let other = json!({ "reference": "P002", "outcomes": { "SKD": place } });
            json!({ "preview": preview, "candidates": [listed, other] })
        };
        let look = async || send(list(true), None).await.tag().map(str::to_owned);
        let looked = look().await;
        let changed = send(json!({ "candidates": [by_colleague] }), None).await;
        assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
        let held = instance.read(&entries, &administrator).await;

        let refused = send(list(false), looked.as_deref()).await;

        let refused = refused.json_with(StatusCode::PRECONDITION_FAILED);
        assert_eq!(refused["code"], "precondition_failed");
        assert_eq!(instance.read(&entries, &administrator).await, held);
        let looked = look().await;
        let taken = send(list(false), looked.as_deref()).await;
        assert_eq!(taken.status(), StatusCode::OK, "{}", taken.text());
        let again = send(list(false), looked.as_deref()).await;
        assert_eq!(again.json_with(StatusCode::OK)["unchanged"], 2);
    }
}

/// platform/access#Who lacks a score, and who chose no part
/// platform/entries#Who still lacks the score of the earlier stage
#[tokio::test]
async fn an_examination_counts_who_lacks_a_score_and_who_takes_how_many_parts() {
    let files = scored_subjects_package();
    let published = Published::by_administrator((&files, 4), &open_window()).await;
    let entries = published.entries().await;
    let candidate = |place: usize, score: Value, subjects: &[&str]| {
        json!({
            "reference": entries[place]["reference"],
            "outcomes": { "SKD": score },
            "context_values": { "SUBJECTS": { "list": { "identifier": subjects } } },
        })
    };
    let list = json!({ "candidates": [
        candidate(0, json!(398), &["physics", "biology"]),
        candidate(1, Value::Null, &["chemistry"]),
    ] });
    let (instance, session) = (&published.instance, &published.session);
    let given = give(instance, session, &published.examination, &list).await;
    assert_eq!(given.status(), StatusCode::OK, "{}", given.text());
    let withdrawn = entries[3]["id"].as_str().expect("an entry");
    let withdrawal = published
        .act(&format!("entries/{withdrawn}/withdrawal"))
        .await;
    assert_eq!(withdrawal.status(), StatusCode::OK, "{}", withdrawal.text());

    let needs = &published.read().await["candidate_needs"];
    let lacking = held(
        instance,
        session,
        &published.examination,
        "?without_outcome=SKD",
    )
    .await;

    assert_eq!(needs["scores"][0]["missing"], 1, "{needs}");
    assert_eq!(needs["every_part_chosen"], true, "{needs}");
    assert_eq!(
        needs["parts_taken"],
        json!([
            { "parts": 2, "entries": 1 },
            { "parts": 1, "entries": 1 },
            { "parts": 0, "entries": 1 },
        ])
    );
    let third = entries[2]["reference"].as_str().expect("a reference");
    assert_eq!(lacking, json!({ third: [null, null] }));
}
