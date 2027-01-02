//! The breaks of an examination: their limit, given to its delivery, and
//! those that may not fit before its end, with the additional time that may
//! not, of which staff learn until its close; the rooms in which
//! somebody may take longer; and the breaks candidates take, as invigilators
//! see them and act on them.

use provatia_platform::access::Role;
use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::chosen_parts::{choosing, subjects};
use crate::instance::Instance;
use crate::interventions::act_with;
use crate::support::{
    Published, examination_with_entries, invigilator_of, open_window, organization_of, publish,
    signed_in, taken_attempt, timed_package, with_test_parts,
};

/// A PNP document that grants breaks, with `supports` besides.
fn granting_breaks(supports: &str) -> String {
    format!(
        r#"<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0">{supports}<environment><breaks>true</breaks></environment></access-for-all-pnp>"#
    )
}

/// The path of a draft of the test of `files` for `entries` candidates,
/// which closes admission at 09:00 and ends at 11:00, and the candidate
/// records entered in it.
async fn draft(
    instance: &Instance,
    session: &str,
    files: &[(String, Vec<u8>)],
    entries: usize,
) -> (String, Vec<String>) {
    let window = json!({
        "opens_at": "2047-01-11T08:00:00Z",
        "closes_at": "2047-01-11T09:00:00Z",
        "ends_at": "2047-01-11T11:00:00Z",
        "break_minutes": 15,
    });
    let examination = examination_with_entries(instance, session, (files, entries), &window).await;
    let path = format!("/v1/examinations/{examination}");
    let listed = instance.read(&format!("{path}/entries"), session).await;
    let records = listed["data"]
        .as_array()
        .expect("the entries")
        .iter()
        .map(|entry| {
            entry["candidate_record"]
                .as_str()
                .expect("a record")
                .to_owned()
        })
        .collect();
    (path, records)
}

/// Makes `change` to what is at `path`.
async fn change(instance: &Instance, session: &str, path: &str, change: &Value) {
    let changed = instance.patch(path, session, change).await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
}

/// Gives the candidate record `record` the PNP document `document`.
async fn give(instance: &Instance, session: &str, record: &str, document: &str) {
    let path = format!("/v1/candidate-records/{record}");
    change(
        instance,
        session,
        &path,
        &json!({ "pnp_document": document }),
    )
    .await;
}

/// platform/attempt-settings#Ten minutes of breaks
#[tokio::test]
async fn the_limit_of_breaks_of_an_examination_is_that_of_its_delivery() {
    let mut members = open_window();
    members["break_minutes"] = json!(10);
    let files = provatia_service_testing::content::files();
    let published = Published::of_members((&files, 1), &members).await;

    let delivered = published
        .kernel
        .get_delivery(&published.delivery)
        .await
        .expect("the delivery");

    assert_eq!(delivered.break_seconds, Some(600));
    assert_eq!(published.read().await["break_minutes"], json!(10));
}

/// platform/attempt-settings#End too early for the breaks
/// platform/attempt-settings#End late enough
/// platform/attempt-settings#Breaks without a limit
#[tokio::test]
async fn a_draft_tells_how_many_may_not_finish_before_its_end_with_their_breaks() {
    let (instance, session, _) = signed_in(&[Role::Administrator]).await;
    let (path, records) = draft(&instance, &session, &timed_package(1..=1, 7_200), 30).await;
    let cut_short = async || instance.read(&path, &session).await["cut_short"].clone();
    assert_eq!(cut_short().await, json!({ "entries": 0 }));

    give(&instance, &session, &records[0], &granting_breaks("")).await;
    assert_eq!(
        cut_short().await,
        json!({ "entries": 1, "finishes_at": "2047-01-11T11:15:00Z" })
    );

    // The hours of their room may end before those of the examination.
    sqlx::query("UPDATE entries SET room = 'Lab 2'")
        .execute(&instance.database.pool)
        .await
        .expect("the room");
    let hours = json!([
        { "name": "Lab 2", "opens_at": "2047-01-11T08:00:00Z", "closes_at": "2047-01-11T08:45:00Z" },
    ]);
    change(&instance, &session, &path, &json!({ "rooms": hours })).await;
    assert_eq!(cut_short().await, json!({ "entries": 0 }));
    change(&instance, &session, &path, &json!({ "rooms": [] })).await;

    // A candidate with more time finishes last, and one whose document
    // refuses breaks takes none.
    let longer =
        "<additional-testing-time><fixed-minutes>30</fixed-minutes></additional-testing-time>";
    give(&instance, &session, &records[1], &granting_breaks(longer)).await;
    let refusing = granting_breaks("").replace("true", "false");
    give(&instance, &session, &records[2], &refusing).await;
    assert_eq!(
        cut_short().await,
        json!({ "entries": 2, "finishes_at": "2047-01-11T11:45:00Z" })
    );

    change(
        &instance,
        &session,
        &path,
        &json!({ "break_minutes": null }),
    )
    .await;
    assert_eq!(cut_short().await, json!({ "entries": 2 }));

    let later = json!({ "break_minutes": 15, "ends_at": "2047-01-11T11:45:00Z" });
    change(&instance, &session, &path, &later).await;
    assert_eq!(cut_short().await, json!({ "entries": 0 }));

    change(
        &instance,
        &session,
        &path,
        &json!({ "ends_at": null, "break_minutes": null }),
    )
    .await;
    assert_eq!(cut_short().await, json!({ "entries": 0 }));
}

/// A PNP document that multiplies every maximum time by `factor`.
pub(crate) fn multiplying(factor: f64) -> String {
    format!(
        r#"<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0"><additional-testing-time><time-multiplier>{factor}</time-multiplier></additional-testing-time></access-for-all-pnp>"#
    )
}

/// platform/attempt-settings#End too early for additional time
#[tokio::test]
async fn a_draft_counts_a_candidate_who_loses_additional_time_at_its_end() {
    let (instance, session, _) = signed_in(&[Role::Administrator]).await;
    let (path, records) = draft(&instance, &session, &timed_package(1..=1, 7_200), 30).await;
    give(&instance, &session, &records[0], &multiplying(2.0)).await;

    assert_eq!(
        instance.read(&path, &session).await["cut_short"],
        json!({ "entries": 1, "finishes_at": "2047-01-11T13:00:00Z" })
    );
}

/// platform/attempt-settings#More time given after the publication
/// platform/entries#End before the time of a published examination is over
#[tokio::test]
async fn more_time_given_after_the_publication_is_told_until_the_end_is_late_enough() {
    let (instance, session, _) = signed_in(&[Role::Administrator]).await;
    let (path, records) = draft(&instance, &session, &timed_package(1..=1, 7_200), 2).await;
    let examination = path.rsplit('/').next().expect("an identifier");
    let published = publish(&instance, &session, examination).await;
    assert_eq!(published.status(), StatusCode::OK, "{}", published.text());
    let of_record = format!("/v1/candidate-records/{}/additional-times", records[0]);
    let told = async || {
        let cut_short = instance.read(&path, &session).await["cut_short"].clone();
        let listed = instance.read(&of_record, &session).await;
        let times = listed["data"].as_array().expect("the additional times");
        let ends: Vec<_> = (times.iter())
            .map(|time| (&time["examination"], &time["cut_short_at"]))
            .collect();
        json!([cut_short, ends])
    };
    assert_eq!(told().await, json!([{ "entries": 0 }, []]));

    give(&instance, &session, &records[0], &multiplying(1.5)).await;
    assert_eq!(
        told().await,
        json!([
            { "entries": 1, "finishes_at": "2047-01-11T12:00:00Z" },
            [[examination, "2047-01-11T11:00:00Z"]],
        ])
    );

    let later = json!({ "ends_at": "2047-01-11T12:00:00Z" });
    change(&instance, &session, &path, &later).await;
    assert_eq!(told().await, json!([{ "entries": 0 }, []]));
}

/// platform/attempt-settings#Further attempt of a candidate with more time
#[tokio::test]
async fn a_candidate_who_may_start_again_counts_until_no_attempt_is_left_to_them() {
    let (instance, session, _) = signed_in(&[Role::Administrator]).await;
    let (path, records) = draft(&instance, &session, &timed_package(1..=1, 7_200), 1).await;
    give(&instance, &session, &records[0], &multiplying(1.5)).await;

    let mut counted = Vec::new();
    for change in [
        "INSERT INTO entry_attempts
             (organization_id, attempt_id, entry_id, started_at, completed_at)
         SELECT organization_id, 'att_1', entry_id, now(), now() FROM entries;
         UPDATE entries SET state = 'completed', attempt_id = 'att_1'",
        "UPDATE examinations SET attempt_limit = 2",
        "INSERT INTO interventions
             (organization_id, intervention_id, entry_id, attempt_id, kind, actor, actor_id,
              stated_reason, kernel_key, asked_at)
         SELECT organization_id, entry_id, entry_id, attempt_id, 'termination', 'staff_member',
                entry_id, 'A second telephone', 'key', now()
         FROM entries",
        "DELETE FROM interventions;
         INSERT INTO entry_attempts
             (organization_id, attempt_id, entry_id, started_at, completed_at)
         SELECT organization_id, 'att_2', entry_id, now(), now() FROM entries;
         UPDATE entries SET attempt_id = 'att_2'",
    ] {
        sqlx::raw_sql(change)
            .execute(&instance.database.pool)
            .await
            .unwrap_or_else(|error| panic!("{change}: {error}"));
        counted.push(instance.read(&path, &session).await["cut_short"]["entries"].clone());
    }

    assert_eq!(json!(counted), json!([0, 1, 0, 0]));
}

/// The whole test lasts 130 minutes, 10 more than from the close of admission
/// to the end.
///
/// platform/attempt-settings#Additional time of the test parts taken
#[tokio::test]
async fn a_draft_counts_additional_time_by_the_test_parts_each_candidate_takes() {
    let (instance, session, _) = signed_in(&[Role::Administrator]).await;
    let (path, records) = draft(&instance, &session, &subjects(&[]), 4).await;
    for (record, factor) in records.iter().zip([2.0, 1.5]) {
        give(&instance, &session, record, &multiplying(factor)).await;
    }
    let listed = instance.read(&format!("{path}/entries"), &session).await;
    let entry_of = |record: &String| {
        let entries = listed["data"].as_array().expect("the entries");
        let entry = entries
            .iter()
            .find(|entry| entry["candidate_record"] == **record)
            .expect("an entry");
        format!("{path}/entries/{}", entry["id"].as_str().expect("an entry"))
    };
    let of_all = json!({ "context_values": choosing(&["biology"]) });
    change(&instance, &session, &path, &of_all).await;
    // Seconds for a part that the candidate does not take add none, and one
    // who has no more time than others loses none of theirs.
    let elsewhere = json!({ "additional_seconds": { "physics": 36_000 } });
    change(&instance, &session, &entry_of(&records[2]), &elsewhere).await;
    let every_part = json!({ "context_values": choosing(&["physics", "biology"]) });
    change(&instance, &session, &entry_of(&records[3]), &every_part).await;

    let read = instance.read(&path, &session).await;
    let no_choice = json!({ "context_values": choosing(&[]) });
    change(&instance, &session, &entry_of(&records[0]), &no_choice).await;
    let without = instance.read(&path, &session).await;

    assert_eq!(
        read["cut_short"],
        json!({ "entries": 1, "finishes_at": "2047-01-11T11:20:00Z" })
    );
    assert_eq!(without["cut_short"], json!({ "entries": 0 }));
}

/// The time an entry is given takes the place of its candidate's
/// additional time, in each test part it names.
///
/// platform/attempt-settings#Time of the test parts
#[tokio::test]
async fn the_times_of_the_test_parts_together_are_the_time_of_a_test_without_its_own() {
    let part = |number: u32| {
        format!(
            r#"<qti-test-part identifier="P{number}" navigation-mode="linear" submission-mode="individual"><qti-time-limits max-time="3600"/><qti-assessment-section identifier="S{number}" title="Part {number}" visible="true"><qti-assessment-item-ref identifier="I{number}" href="items/q{number}.xml"/></qti-assessment-section></qti-test-part>"#
        )
    };
    let files = with_test_parts(
        &crate::support::numbered_package("parts", 1..=2),
        &[part(1), part(2)].concat(),
    );
    let (instance, session, _) = signed_in(&[Role::Administrator]).await;
    let (path, records) = draft(&instance, &session, &files, 1).await;
    give(&instance, &session, &records[0], &granting_breaks("")).await;

    let read_first = instance.read(&path, &session).await;
    assert_eq!(
        read_first["cut_short"],
        json!({ "entries": 1, "finishes_at": "2047-01-11T11:15:00Z" })
    );

    let entries = instance.read(&format!("{path}/entries"), &session).await;
    let entry = entries["data"][0]["id"].as_str().expect("an entry");
    let own = json!({ "additional_seconds": { "P2": 600 } });
    change(
        &instance,
        &session,
        &format!("{path}/entries/{entry}"),
        &own,
    )
    .await;
    assert_eq!(
        instance.read(&path, &session).await["cut_short"]["finishes_at"],
        "2047-01-11T11:25:00Z"
    );

    let id = path.rsplit('/').next().expect("an identifier");
    let published = publish(&instance, &session, id).await;
    assert_eq!(published.status(), StatusCode::OK, "{}", published.text());
    assert_eq!(
        instance.read(&path, &session).await["cut_short"],
        json!({ "entries": 1, "finishes_at": "2047-01-11T11:25:00Z" })
    );
}

/// platform/attempt-settings#Twice the time in one room
/// platform/attempt-settings#Breaks in another
/// platform/attempt-settings#Longer times read by the staff of one room
/// platform/attempt-settings#Longer times read by who releases the results
#[tokio::test]
async fn an_examination_tells_in_which_of_its_rooms_somebody_may_take_longer() {
    let (instance, session, _) = signed_in(&[Role::Administrator]).await;
    let (path, records) = draft(&instance, &session, &timed_package(1..=1, 3_600), 3).await;
    let shares = json!({ "from": null, "to": [
        { "room": "Lab 1", "entries": 2 },
        { "room": "Lab 2", "entries": 1 },
    ] });
    let divided = instance.change_rooms(&path, &session, &shares).await;
    assert_eq!(divided.status(), StatusCode::OK, "{}", divided.text());
    let longer = async |session: &str| instance.read(&path, session).await["longer_times"].clone();
    assert_eq!(longer(&session).await, json!([]));

    let twice =
        "<additional-testing-time><time-multiplier>2</time-multiplier></additional-testing-time>";
    let twice = granting_breaks(twice).replace("true", "false");
    give(&instance, &session, &records[2], &twice).await;
    let of_lab_2 = json!({ "room": "Lab 2", "maximum_seconds": 7_200 });
    assert_eq!(longer(&session).await, json!([of_lab_2]));

    give(&instance, &session, &records[0], &granting_breaks("")).await;
    let of_lab_1 = json!({ "room": "Lab 1", "maximum_seconds": 4_500 });
    assert_eq!(longer(&session).await, json!([of_lab_1, of_lab_2]));
    let examination = path.rsplit('/').next().expect("an identifier");
    let sari = invigilator_of(&instance, &session, (examination, "Lab 1")).await;
    assert_eq!(longer(&sari).await, json!([of_lab_1]));
    // Whoever releases the results reads no candidate.
    let roles = &[Role::Results];
    let organization = organization_of(&instance).await;
    let tono = (instance.staff_session(organization, "tono@example.org", roles)).await;
    assert_eq!(longer(&tono).await, Value::Null);

    let unlimited = json!({ "break_minutes": null });
    change(&instance, &session, &path, &unlimited).await;
    assert_eq!(
        longer(&session).await,
        json!([{ "room": "Lab 1" }, of_lab_2])
    );
}

/// A candidate who may take breaks, at their attempt.
struct Away {
    /// Their candidate session token.
    token: String,
    /// Their attempt.
    attempt: String,
}

impl Away {
    /// Asks for the break `save`, and answers with its state.
    async fn leave(&self, save: &str) -> Value {
        let (status, state) = self.ask("break", &json!({ "save": save })).await;
        assert_eq!(status, StatusCode::OK, "{state}");
        state
    }

    /// The status and the code of the answer to a return from the break
    /// `save`.
    async fn come_back(&self, save: &str) -> (StatusCode, Value) {
        let (status, answer) = self.ask("return", &json!({ "break": save })).await;
        (status, answer["code"].clone())
    }

    async fn ask(&self, operation: &str, body: &Value) -> (StatusCode, Value) {
        provatia_kernel_testing::post_as_candidate(
            &self.token,
            &["v1", "attempts", &self.attempt, operation],
            Some(body.clone()),
        )
        .await
    }
}

/// An examination of a test of 50 minutes with 6 minutes of breaks, each of
/// whose `entries` writes, and the candidate of its first, who may take
/// them.
async fn writing(entries: usize) -> (Published, Away) {
    let mut members = open_window();
    members["break_minutes"] = json!(6);
    let published = Published::of_members((&timed_package(1..=2, 3_000), entries), &members).await;
    let first = published.entry().to_string();
    let record = published
        .entries()
        .await
        .iter()
        .find(|entry| entry["id"] == first)
        .and_then(|entry| entry["candidate_record"].as_str().map(str::to_owned))
        .expect("the first entry's candidate record");
    give(
        &published.instance,
        &published.session,
        &record,
        &granting_breaks(""),
    )
    .await;
    let mut away = None;
    for (entry, _) in &published.codes {
        let entry_token = published.started(*entry).await;
        if away.is_none() {
            let (token, attempt) = taken_attempt(&published, &entry_token).await;
            away = Some(Away { token, attempt });
        }
    }
    (published, away.expect("an entry"))
}

/// What is at `path` below the examination.
async fn below(published: &Published, path: &str) -> Value {
    let path = format!("/v1/examinations/{}/{path}", published.examination);
    published.instance.read(&path, &published.session).await
}

/// The first entry's attempt, as the kernel holds it now.
async fn first_attempt(published: &Published) -> Value {
    let path = format!("entries/{}/observation", published.entry());
    below(published, &path).await["attempt"].clone()
}

/// Carries out the act at `path`, and answers with how many it changed.
async fn changed(published: &Published, path: &str) -> Value {
    let answer = published.act(path).await;
    assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
    answer.json::<Value>()["changed"].clone()
}

/// platform/invigilation#One on a break
#[tokio::test]
async fn an_entry_on_a_break_is_observed_apart_from_those_suspended() {
    let (published, away) = writing(29).await;
    let suspended = published.codes[1].0;
    published
        .act(&format!("entries/{suspended}/suspension"))
        .await;
    away.leave("break-1").await;

    let on_break = below(&published, "observation?standing=on_break").await;
    let held = below(&published, "observation?standing=suspended").await;
    let writing = below(&published, "observation?standing=writing").await;
    let counts = below(&published, "observation/counts").await;

    let ids = |page: &Value| -> Vec<String> {
        let entries = page["data"].as_array().expect("the entries");
        entries
            .iter()
            .map(|entry| entry["id"].as_str().expect("an identifier").to_owned())
            .collect()
    };
    assert_eq!(ids(&on_break), [published.entry().to_string()]);
    assert_eq!(ids(&held), [suspended.to_string()]);
    assert_eq!(ids(&writing).len(), 27);
    let counted = ["writing", "suspended", "on_break"].map(|standing| counts[standing].clone());
    assert_eq!(counted, [json!(27), json!(1), json!(1)]);
    let entry = &on_break["data"][0];
    let attempt = &entry["attempt"];
    assert_eq!(attempt["suspension_reason"], "break");
    assert!(attempt["break"]["started_at"].is_string(), "{attempt}");
    let left = attempt["break"]["seconds_left"].as_f64();
    assert!(
        left.is_some_and(|left| left > 330.0 && left <= 360.0),
        "{attempt}"
    );
    // The grant of breaks shows by a break alone, and no document does.
    let shown = entry.to_string();
    for document in ["pnp_document", "access-for-all-pnp"] {
        assert!(!shown.contains(document), "{entry}");
    }
    assert_eq!(held["data"][0]["attempt"].get("break"), None);
}

/// platform/invigilation#Everyone resumed while one is away
#[tokio::test]
async fn a_resumption_of_everyone_leaves_a_candidate_on_their_break() {
    let (published, away) = writing(29).await;
    // The candidate leaves once the others are suspended one by one, as an
    // invigilator with 28 desks beside theirs does.
    for (entry, _) in &published.codes[1..] {
        published.act(&format!("entries/{entry}/suspension")).await;
    }
    away.leave("break-1").await;

    assert_eq!(changed(&published, "resumption").await, json!(28));

    let counts = below(&published, "observation/counts").await;
    assert_eq!(
        [
            &counts["writing"],
            &counts["suspended"],
            &counts["on_break"]
        ],
        [&json!(28), &json!(0), &json!(1)]
    );
    assert_eq!(away.come_back("break-1").await.0, StatusCode::OK);
}

/// platform/invigilation#Fire alarm during a break
#[tokio::test]
async fn a_resumption_of_everyone_gives_back_the_break_that_their_suspension_took_over() {
    let (published, away) = writing(3).await;
    away.leave("break-1").await;

    assert_eq!(changed(&published, "suspension").await, json!(3));
    let (status, code) = away.come_back("break-1").await;
    assert_eq!(
        (status, code),
        (StatusCode::CONFLICT, json!("attempt_suspended"))
    );
    let held = first_attempt(&published).await;
    assert_eq!(
        (held.get("break"), &held["break_held"]),
        (None, &json!(true))
    );
    let seconds = |attempt: &Value| attempt["remaining_times"][0]["seconds"].as_f64();
    // A second suspension finds everyone suspended.
    assert_eq!(changed(&published, "suspension").await, json!(0));
    // Time that the kernel would count, whose clock the suite cannot move.
    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    let resumed: Value = published.act("resumption").await.json();
    assert_eq!(
        resumed,
        json!({
            "changed": 3,
            "on_break": 1,
            "still_suspended": 0,
            "not_changed": [],
            "closes_at": published.read().await["closes_at"],
        })
    );

    let given_back = first_attempt(&published).await;
    assert_eq!(
        (&given_back["suspension_reason"], &given_back["break_held"]),
        (&json!("break"), &json!(false))
    );
    assert_eq!(seconds(&given_back), seconds(&held));
    let left = given_back["break"]["seconds_left"].as_f64();
    assert!(
        left.is_some_and(|left| left > 358.0),
        "the 2 seconds of the suspension count as no break: {left:?}"
    );
    // A second resumption finds nobody to resume.
    assert_eq!(changed(&published, "resumption").await, json!(0));
    assert_eq!(away.come_back("break-1").await.0, StatusCode::OK);
    assert_eq!(first_attempt(&published).await["state"], "in_progress");
}

/// platform/invigilation#Break of one of those named
#[tokio::test]
async fn a_resumption_that_names_entries_gives_back_the_break_of_one() {
    let (published, away) = writing(2).await;
    away.leave("break-1").await;
    let entries: Vec<String> = (published.codes.iter())
        .map(|(entry, _)| entry.to_string())
        .collect();
    for entry in &entries {
        let held = published.act(&format!("entries/{entry}/suspension")).await;
        assert_eq!(held.status(), StatusCode::OK, "{}", held.text());
    }

    let body = json!({ "entries": entries });
    let resumed = act_with(&published, &published.session, "resumption", &body).await;

    let resumed: Value = resumed.json();
    assert_eq!(
        (&resumed["changed"], &resumed["on_break"]),
        (&json!(2), &json!(1)),
        "{resumed}"
    );
    let given_back = first_attempt(&published).await;
    assert_eq!(given_back["suspension_reason"], "break");
}

/// platform/invigilation#Candidate held after a break
#[tokio::test]
async fn an_invigilator_ends_a_break_or_holds_the_candidate_after_it() {
    let (published, away) = writing(1).await;
    let entry = format!("entries/{}", published.entry());
    let time_left = |attempt: &Value| attempt["remaining_times"][0]["seconds"].as_f64();
    away.leave("break-1").await;
    let at_the_start = time_left(&first_attempt(&published).await);

    let held = published.act(&format!("{entry}/suspension")).await;
    assert_eq!(held.status(), StatusCode::OK);
    let (status, code) = away.come_back("break-1").await;
    assert_eq!(
        (status, code),
        (StatusCode::CONFLICT, json!("attempt_suspended"))
    );
    let attempt = first_attempt(&published).await;
    assert_eq!(attempt["state"], "suspended");
    assert_eq!(
        (attempt.get("break"), &attempt["break_held"]),
        (None, &json!(true))
    );
    assert_eq!(time_left(&attempt), at_the_start);
    published.act(&format!("{entry}/resumption")).await;
    assert_eq!(first_attempt(&published).await["state"], "in_progress");

    away.leave("break-2").await;
    let ended = published.act(&format!("{entry}/resumption")).await;
    assert_eq!(ended.status(), StatusCode::OK);
    assert_eq!(first_attempt(&published).await["state"], "in_progress");
}

/// The breaks a report lists: the entry, the times, and what ended each.
fn reported(report: &Value) -> Vec<&Value> {
    let happenings = report["happenings"].as_array().expect("the happenings");
    happenings
        .iter()
        .filter(|happening| happening["type"] == "break.taken")
        .collect()
}

/// A break the kernel ended at the limit is written in the database, where
/// the test does not wait a minute for one;
/// `invigilation::breaks` tests how it is read from the trail.
///
/// platform/invigilation#Two breaks in the report
#[tokio::test]
async fn the_record_and_the_report_list_each_break_with_what_ended_it() {
    let (published, away) = writing(2).await;
    let entry = published.entry();
    provatia_kernel_testing::move_to_item(&away.token, &away.attempt, "I2").await;
    away.leave("break-1").await;
    assert_eq!(away.come_back("break-1").await.0, StatusCode::OK);
    let ani = published
        .staff_session("ani@example.org", &[Role::Invigilator])
        .await;
    let ani_id = published.instance.read("/v1/me", &ani).await["id"].clone();
    away.leave("break-2").await;
    let path = format!("/v1/examinations/{}/entries/{entry}", published.examination);
    let ended = published
        .instance
        .post(&format!("{path}/resumption"), &ani, None)
        .await;
    assert_eq!(ended.status(), StatusCode::OK, "{}", ended.text());
    away.leave("break-3").await;
    let held = published.act(&format!("entries/{entry}/suspension")).await;
    assert_eq!(held.status(), StatusCode::OK);
    published.act(&format!("entries/{entry}/resumption")).await;
    away.leave("break-4").await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    published.completed(2).await;
    sqlx::query(
        "INSERT INTO entry_breaks
           (organization_id, entry_id, attempt_id, started_at, ended_at, ended_by)
         SELECT organization_id, entry_id, attempt_id, now(), now() + interval '5 minutes',
                'kernel'
         FROM entry_attempts WHERE attempt_id = $1",
    )
    .bind(&away.attempt)
    .execute(&published.instance.database.pool)
    .await
    .expect("a break the limit ended");

    let rina = published.instance.read("/v1/me", &published.session).await["id"].clone();
    let record = below(&published, &format!("entries/{entry}/record")).await;
    let report = below(&published, "report").await;

    let breaks = reported(&report);
    let ends: Vec<&Value> = breaks.iter().map(|taken| &taken["ended_by"]).collect();
    assert_eq!(
        ends,
        [
            &json!("candidate"),
            &ani_id,
            &rina,
            &json!("assessment_platform"),
            &json!("kernel"),
        ]
    );
    for taken in &breaks {
        assert_eq!(taken["entry"], entry.to_string());
        assert_eq!(taken["actor"], "candidate");
        assert!(taken["occurred_at"].is_string() && taken["ended_at"].is_string());
    }
    let told: Vec<&Value> = record["happenings"]
        .as_array()
        .expect("the record")
        .iter()
        .filter(|happening| happening["reason"] == "break")
        .collect();
    assert_eq!(told[0]["type"], "suspended");
    assert_eq!(told[0]["actor"], "candidate");
    assert_eq!(told[0]["item"], "I2");
    assert_eq!(told[0]["occurred_at"], breaks[0]["occurred_at"]);
    assert_eq!(told[1]["type"], "resumed");
    assert_eq!(told[1]["occurred_at"], breaks[0]["ended_at"]);
    let suspended = record["happenings"]
        .as_array()
        .expect("the record")
        .iter()
        .find(|happening| happening["type"] == "suspended" && happening.get("reason").is_none())
        .expect("the invigilator's suspension");
    assert_eq!(suspended["actor"], rina);
    let incidents = below(&published, "incidents").await;
    assert_eq!(incidents["data"], json!([]), "a break is no incident");
}

/// platform/invigilation#Results exported after a break
#[tokio::test]
async fn no_export_of_results_tells_who_took_a_break() {
    let (published, away) = writing(2).await;
    away.leave("break-1").await;
    assert_eq!(away.come_back("break-1").await.0, StatusCode::OK);
    assert_eq!(published.close().await.status(), StatusCode::OK);
    published.completed(2).await;
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;

    let path = format!("/v1/examinations/{}/results", published.examination);
    let export = published
        .instance
        .get(&format!("{path}/export"), &administrator)
        .await;
    let results = published.instance.read(&path, &administrator).await;

    assert_eq!(export.status(), StatusCode::OK);
    assert_eq!(export.columns(["reference"]).len(), 2);
    for told in [export.text().to_owned(), results.to_string()] {
        assert!(
            !told.contains("break") && !told.contains("suspen"),
            "{told}"
        );
    }
    let of = |row: usize| {
        let mut members: Vec<String> = results["data"][row]
            .as_object()
            .expect("a result")
            .keys()
            .cloned()
            .collect();
        members.sort();
        members
    };
    assert_eq!(of(0), of(1), "{results}");
}
