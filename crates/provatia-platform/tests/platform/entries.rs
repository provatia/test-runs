//! The entries of an examination without a kernel: candidate records and
//! groups entered, and who reads what of them.

use provatia_platform::access::Role;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::examinations::{algebra, draft, invalid_fields, published};
use crate::growth::logged;
use crate::instance::{Instance, PUBLIC_URL, SendChecked, wait_for_locks};
use crate::support::{KERNEL, published_entries, signed_in};

/// platform/entries#Candidate added twice
#[tokio::test]
async fn a_candidate_record_entered_twice_has_one_entry_listed_with_its_name() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let examination: Value = instance
        .post("/v1/examinations", &session, &algebra(&json!({})))
        .await
        .json();
    let record: Value = instance
        .post(
            "/v1/candidate-records",
            &session,
            &json!({ "name": "Budi Santoso", "reference": "2027-0042" }),
        )
        .await
        .json();
    let entries = format!(
        "/v1/examinations/{}/entries",
        examination["id"].as_str().expect("an identifier")
    );
    let enter = json!({ "candidate_records": [record["id"]] });

    let first: Value = instance.post(&entries, &session, &enter).await.json();
    let second: Value = instance.post(&entries, &session, &enter).await.json();

    assert_eq!(first["added"].as_array().map(Vec::len), Some(1), "{first}");
    assert_eq!(first["added"][0]["state"], "absent");
    assert_eq!(second["added"], json!([]));
    let listed: Value = instance.get(&entries, &session).await.json();
    let listed = listed["data"].as_array().expect("a page of entries");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0]["candidate_record"], record["id"]);
    assert_eq!(listed[0]["name"], "Budi Santoso");
    assert_eq!(listed[0]["reference"], "2027-0042");
}

/// platform/entries#Withdrawn candidate added again
#[tokio::test]
async fn an_addition_says_whose_entry_stays_withdrawn() {
    let (instance, organization, examination, entries) = published_entries(KERNEL, 2).await;
    let session = instance
        .staff_session(organization, "ani@example.org", &[Role::Invigilator])
        .await;
    let path = format!("/v1/examinations/{examination}/entries");
    let listed = instance.read(&path, &session).await;
    let records: Vec<&Value> = (listed["data"].as_array().expect("the entries").iter())
        .map(|entry| &entry["candidate_record"])
        .collect();
    let withdrawal = format!("{path}/{}/withdrawal", entries[0].0);
    let withdrawn = instance.post(&withdrawal, &session, &json!({})).await;
    assert_eq!(withdrawn.status(), StatusCode::OK, "{}", withdrawn.text());

    let again = json!({ "candidate_records": records });
    let answer: Value = instance.post(&path, &session, &again).await.json();

    assert_eq!(answer["added"], json!([]), "{answer}");
    assert_eq!(answer["withdrawn"], 1, "{answer}");
}

/// platform/entries#Withdrawn twice for different reasons
#[tokio::test]
async fn an_entry_withdrawn_again_for_another_reason_is_refused_and_keeps_the_first() {
    let (instance, organization, examination, entries) = published_entries(KERNEL, 1).await;
    let session = instance
        .staff_session(organization, "ani@example.org", &[Role::Invigilator])
        .await;
    let path = format!(
        "/v1/examinations/{examination}/entries/{}/withdrawal",
        entries[0].0
    );
    let withdraw = async |body: Value| instance.post(&path, &session, &body).await;
    let first = json!({ "reason": "Telephone found" });

    for body in [first.clone(), first, json!({})] {
        let withdrawn = withdraw(body).await;
        assert_eq!(withdrawn.status(), StatusCode::OK, "{}", withdrawn.text());
    }
    let refused = withdraw(json!({ "reason": "Another person sat it" })).await;

    assert_eq!(refused.status(), StatusCode::CONFLICT);
    assert_eq!(refused.json::<Value>()["code"], "entry_withdrawn");
    let kept: Vec<Option<String>> = sqlx::query_scalar("SELECT reason FROM entry_withdrawals")
        .fetch_all(&instance.database.pool)
        .await
        .expect("the withdrawals");
    assert_eq!(kept, [Some("Telephone found".to_owned())]);
}

/// platform/entries#Wrong candidate entered
#[tokio::test]
async fn an_entry_deleted_from_a_draft_leaves_the_candidate_to_be_entered_again() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let examination = draft(&instance, &session).await;
    let records = records(&instance, &session, 1).await;
    let entries = format!("/v1/examinations/{examination}/entries");
    let enter = async || -> Value {
        let body = json!({ "candidate_records": records });
        let added = instance.post(&entries, &session, &body).await;
        added.json::<Value>()["added"][0]["id"].clone()
    };
    let first = enter().await;
    let first = first.as_str().expect("an entry");
    let entry = format!("{entries}/{first}");
    let withdrawal = format!("{entry}/withdrawal");

    let withdrawn = instance.post(&withdrawal, &session, None).await;
    let deleted = instance.delete(&entry, &session).await;
    let repeated = instance.delete(&entry, &session).await;

    assert_eq!(withdrawn.status(), StatusCode::CONFLICT);
    assert_eq!(
        withdrawn.json::<Value>()["code"],
        "examination_not_published"
    );
    assert_eq!(deleted.status(), StatusCode::NO_CONTENT);
    assert_eq!(repeated.status(), StatusCode::NOT_FOUND);
    let listed: Value = instance.get(&entries, &session).await.json();
    assert_eq!(listed["data"], json!([]));
    let recorded: Vec<String> = sqlx::query_scalar(
        "SELECT action FROM audit_records WHERE resource = $1
         UNION ALL SELECT type FROM events WHERE resource = $1 AND type = 'entry.deleted'",
    )
    .bind(first)
    .fetch_all(&instance.database.pool)
    .await
    .expect("the records");
    assert_eq!(recorded, ["entry.delete", "entry.deleted"]);
    let second = enter().await;
    assert!(second.is_string() && second != first, "{second}");
}

/// The identifiers of `count` new candidate records.
pub(crate) async fn records(instance: &Instance, session: &str, count: usize) -> Vec<Value> {
    let mut records = Vec::with_capacity(count);
    for number in 1..=count {
        let record: Value = instance
            .post(
                "/v1/candidate-records",
                session,
                &json!({
                    "name": format!("Candidate {number}"),
                    "reference": format!("2028-{number:04}"),
                }),
            )
            .await
            .json();
        records.push(record["id"].clone());
    }
    records
}

/// platform/entries#Member added after the group was entered
#[tokio::test]
async fn a_group_enters_the_members_it_has_then_and_none_that_joins_it_later() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let examination = draft(&instance, &session).await;
    let group: Value = instance
        .post("/v1/groups", &session, &json!({ "name": "Year 12" }))
        .await
        .json();
    let records = records(&instance, &session, 31).await;
    let join = async |records: &[Value]| {
        let joined = instance
            .post(
                &format!(
                    "/v1/groups/{}/members",
                    group["id"].as_str().expect("an identifier")
                ),
                &session,
                &json!({ "candidate_records": records }),
            )
            .await;
        assert_eq!(joined.status(), StatusCode::OK);
    };
    let entries = format!("/v1/examinations/{examination}/entries");
    let enter = json!({ "group": group["id"] });
    join(&records[..30]).await;

    let added: Value = instance.post(&entries, &session, &enter).await.json();
    join(&records[30..]).await;

    assert_eq!(added["added"].as_array().map(Vec::len), Some(30));
    let entered = async || {
        let listed: Value = instance.get(&entries, &session).await.json();
        listed["data"].as_array().expect("the entries").clone()
    };
    let before = entered().await;
    assert_eq!(before.len(), 30);
    assert!(
        before
            .iter()
            .all(|entry| records[..30].contains(&entry["candidate_record"]))
    );
    let again: Value = instance.post(&entries, &session, &enter).await.json();
    assert_eq!(again["added"].as_array().map(Vec::len), Some(1));
    assert_eq!(entered().await.len(), 31);
}

/// A list that gives an entry what it has already writes none.
#[tokio::test]
async fn a_list_that_changes_nothing_writes_no_entry() {
    let (instance, session, examination) = logged(1).await;
    let entries = format!("/v1/examinations/{examination}/entries");
    let listed: Value = instance.get(&entries, &session).await.json();
    let list = json!({ "candidates": [
        { "reference": listed["data"][0]["reference"], "room": "Lab 2" },
    ] });
    let import = format!("{entries}/import");
    let writes = async || {
        let sent = instance.post(&import, &session, &list);
        let (answer, statements) = instance.database.statements_of(sent).await;
        assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
        let written = statements
            .iter()
            .filter(|sql| sql.contains("UPDATE entries"));
        written.count()
    };

    assert_eq!(writes().await, 1);
    assert_eq!(writes().await, 0);
}

/// platform/api-conventions#Number copied from a web page
#[tokio::test]
async fn a_number_with_a_character_that_is_not_seen_is_that_of_the_candidate_it_looks_like() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let examination = draft(&instance, &session).await;
    let import = format!("/v1/examinations/{examination}/entries/import");
    let taken = async |reference: &str| {
        let list = json!({ "candidates": [{ "reference": reference, "name": "Budi Santoso" }] });
        let taken = instance.post(&import, &session, &list).await;
        let taken = taken.json_with(StatusCode::OK);
        ["entered", "registered", "unchanged"].map(|count| taken[count].as_i64())
    };

    assert_eq!(taken("8002").await, [Some(1), Some(1), Some(0)]);
    for copied in ["80\u{200B}02", "\u{202A}8\u{200D}002\u{202C}"] {
        assert_eq!(
            taken(copied).await,
            [Some(0), Some(0), Some(1)],
            "{copied:?}"
        );
    }

    // U+200B in its middle, and U+200E.
    for copied in ["80%E2%80%8B02", "80%E2%80%8E02"] {
        for path in [
            format!("/v1/candidate-records?reference={copied}"),
            format!("/v1/candidate-records?starts_with={copied}"),
            format!("/v1/examinations/{examination}/entries?reference={copied}"),
        ] {
            let found = instance.read(&path, &session).await;
            assert_eq!(found["data"][0]["reference"], "8002", "{path}: {found}");
        }
    }
}

/// Each list has looked for the candidate record before either creates it.
///
/// platform/entries#New candidate in two lists at once
#[tokio::test]
async fn two_lists_that_name_a_new_candidate_at_once_are_both_taken() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let one = draft(&instance, &session).await;
    let other = draft(&instance, &session).await;
    let list = json!({ "candidates": [{ "reference": "2027-0042", "name": "Budi Santoso" }] });
    let give = async |examination: &str| {
        let path = format!("/v1/examinations/{examination}/entries/import");
        let taken = instance.post(&path, &session, &list).await;
        let taken = taken.json_with(StatusCode::OK);
        ["entered", "registered"].map(|count| taken[count].as_i64())
    };
    let pool = &instance.database.pool;
    let mut held = pool.begin().await.expect("a transaction");
    sqlx::query("LOCK TABLE audit_records IN EXCLUSIVE MODE")
        .execute(&mut *held)
        .await
        .expect("the audit trail held");

    let (one, other, ()) = tokio::join!(give(&one), give(&other), async {
        wait_for_locks(pool, 2).await;
        held.commit().await.expect("the audit trail is let go");
    });

    let mut taken = [one, other];
    taken.sort_unstable();
    assert_eq!(taken, [[Some(1), Some(0)], [Some(1), Some(1)]]);
}

/// platform/entries#Candidate added on the day
/// platform/entries#Link of a new code
#[tokio::test]
async fn an_entry_added_to_a_published_examination_is_answered_with_its_code_once() {
    let (instance, session, examination) = published().await;
    let records = records(&instance, &session, 1).await;
    let add = async || -> Value {
        instance
            .with_session(
                Method::POST,
                &format!("/v1/examinations/{examination}/entries"),
                &session,
            )
            .header("Idempotency-Key", "add-on-the-day")
            .json(&json!({ "candidate_records": records }))
            .send_checked()
            .await
            .json()
    };

    let added = add().await;
    let repeated = add().await;

    let entry = &added["added"][0];
    assert!(entry["entry_number"].is_i64(), "{added}");
    assert_eq!(repeated["added"][0]["id"], entry["id"]);
    assert_eq!(repeated["added"][0]["entry_number"], entry["entry_number"]);
    assert_eq!(repeated["added"][0].get("access_code"), None, "{repeated}");
    assert_eq!(repeated["added"][0].get("entry_url"), None, "{repeated}");
    let link = entry["entry_url"].as_str().expect("the link");
    let code = link.strip_prefix(&format!("{PUBLIC_URL}candidate/#"));
    assert_eq!(code, entry["access_code"].as_str(), "{added}");
    let entered = instance.enter(&entry["access_code"]).await;
    assert_eq!(entered.status(), StatusCode::CREATED, "{}", entered.text());
    let entered: Value = entered.json();
    assert_eq!(entered["candidate_entry"]["state"], "waiting");
    assert_eq!(entered["candidate_entry"]["name"], "Candidate 1");
}

#[tokio::test]
async fn a_candidate_record_erased_as_it_is_entered_is_refused_by_its_position() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let examination = draft(&instance, &session).await;
    let records = records(&instance, &session, 2).await;
    let pool = &instance.database.pool;
    let mut erasure = pool.begin().await.expect("a transaction");
    sqlx::query("DELETE FROM candidate_records WHERE reference = '2028-0002'")
        .execute(&mut *erasure)
        .await
        .expect("the record erased");
    let entries = format!("/v1/examinations/{examination}/entries");
    let body = json!({ "candidate_records": records });
    let committed = async {
        wait_for_locks(pool, 1).await;
        erasure.commit().await.expect("the erasure");
    };

    let (refused, ()) = tokio::join!(instance.post(&entries, &session, &body), committed);

    assert_eq!(invalid_fields(&refused), ["/candidate_records/1"]);
}

/// platform/entries#Member erased as the group is entered
#[tokio::test]
async fn a_member_erased_as_its_group_is_entered_is_left_out() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let examination = draft(&instance, &session).await;
    let records = records(&instance, &session, 2).await;
    let post = async |path: &str, body: Value| {
        let answer = instance.post(path, &session, &body).await;
        assert!(answer.status().is_success(), "{}", answer.text());
        answer.json::<Value>()
    };
    let group = post("/v1/groups", json!({ "name": "Year 12" })).await["id"].clone();
    let members = format!("/v1/groups/{}/members", group.as_str().expect("a group"));
    post(&members, json!({ "candidate_records": records })).await;
    let pool = &instance.database.pool;
    let mut erasure = pool.begin().await.expect("a transaction");
    sqlx::query("DELETE FROM candidate_records WHERE reference = '2028-0002'")
        .execute(&mut *erasure)
        .await
        .expect("the record erased");
    let entries = format!("/v1/examinations/{examination}/entries");
    let committed = async {
        wait_for_locks(pool, 1).await;
        erasure.commit().await.expect("the erasure");
    };

    let (answer, ()) = tokio::join!(post(&entries, json!({ "group": group })), committed);

    let added = answer["added"].as_array().expect("the entries added");
    assert_eq!(added.len(), 1, "{answer}");
    assert_eq!(added[0]["candidate_record"], records[0]);
}

#[tokio::test]
async fn entries_name_held_candidate_records_or_a_held_group() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let examination = draft(&instance, &session).await;
    let record = "cnd_01m92pkxq2ebc9va3d6mefk9v4";
    let group = "grp_01m92pkxq2ebc9va3d6mefk9v4";
    for (body, field) in [
        (
            json!({ "candidate_records": [record] }),
            "/candidate_records/0",
        ),
        (json!({ "group": group }), "/group"),
        (json!({}), "/candidate_records"),
        (
            json!({ "candidate_records": [record], "group": group }),
            "/group",
        ),
    ] {
        let refused = instance
            .post(
                &format!("/v1/examinations/{examination}/entries"),
                &session,
                &body,
            )
            .await;
        assert_eq!(invalid_fields(&refused), [field], "{body}");
    }
}

/// platform/entries#Closed as the rooms change
#[tokio::test]
async fn a_change_of_rooms_the_close_overtakes_is_refused() {
    let (instance, organization, examination, _) = published_entries(KERNEL, 1).await;
    let roles = [Role::Administrator, Role::Invigilator];
    let session = instance
        .staff_session(organization, "rina@example.org", &roles)
        .await;
    let pool = &instance.database.pool;
    sqlx::query("UPDATE entries SET room = 'Lab 2'")
        .execute(pool)
        .await
        .expect("the entry has a room");
    let mut closing = pool.begin().await.expect("a transaction");
    sqlx::query("UPDATE examinations SET state = 'closed'")
        .execute(&mut *closing)
        .await
        .expect("the close");
    let commit = async {
        wait_for_locks(pool, 1).await;
        closing.commit().await.expect("the close");
    };
    let path = format!("/v1/examinations/{examination}");
    let rooms = json!({ "from": "Lab 2", "to": [{ "room": "Lab 3", "entries": 1 }] });

    let (refused, ()) = tokio::join!(instance.change_rooms(&path, &session, &rooms), commit);

    let refused = refused.json_with(StatusCode::CONFLICT);
    assert_eq!(refused["code"], "examination_closed");
    let room: String = sqlx::query_scalar("SELECT room FROM entries")
        .fetch_one(pool)
        .await
        .expect("the entry");
    assert_eq!(room, "Lab 2");
}

/// platform/entries#Entry read without the scope
/// platform/access#Access codes with a read scope
/// platform/examinations#Entries read by a proctoring service
#[tokio::test]
async fn entries_are_listed_in_a_state_and_without_names_to_a_credential_that_reads_no_candidates()
{
    let (instance, organization, examination, entries) = published_entries(KERNEL, 2).await;
    let administrator = instance
        .staff_session(organization, "dewi@example.org", &[Role::Administrator])
        .await;
    let issued = instance
        .platform_credential(&administrator, &["examinations:read"])
        .await;
    let (waiting, code) = &entries[1];
    instance.enter(&code).await;
    let listed = async |query: &str| -> Vec<Value> {
        let answer = instance
            .request(
                Method::GET,
                &format!("/v1/examinations/{examination}/entries{query}"),
            )
            .bearer_auth(issued["secret"].as_str().expect("a secret"))
            .send_checked()
            .await;
        assert_eq!(answer.status(), StatusCode::OK);
        answer.json::<Value>()["data"]
            .as_array()
            .expect("the entries")
            .clone()
    };

    let every = listed("").await;
    let in_state = listed("?state=waiting").await;

    assert_eq!(every.len(), 2);
    for entry in &every {
        assert!(
            entry["candidate_record"]
                .as_str()
                .is_some_and(|record| record.starts_with("cnd_"))
        );
        assert_eq!(entry["attempt_count"], 0);
        for hidden in ["name", "reference", "access_code"] {
            assert_eq!(entry.get(hidden), None);
        }
    }
    assert_eq!(in_state.len(), 1);
    assert_eq!(in_state[0]["id"], waiting.to_string());
    assert_eq!(in_state[0]["state"], "waiting");
}

/// platform/entries#Entry read alone
/// platform/entries#Entry of another organisation
/// platform/entries#Reading an entry
#[tokio::test]
async fn an_entry_is_read_as_its_list_gives_it_and_by_no_other_organisation() {
    let (instance, organization, examination, entries) = published_entries(KERNEL, 2).await;
    let invigilator = instance
        .staff_session(organization, "sari@example.org", &[Role::Invigilator])
        .await;
    let elsewhere = instance.database.store_organization("Southfield").await;
    let other = instance
        .staff_session(elsewhere, "dewi@example.org", &[Role::Administrator])
        .await;
    let (entry, _) = entries[1];
    let path = format!("/v1/examinations/{examination}/entries/{entry}");
    let listed: Value = instance
        .get(
            &format!("/v1/examinations/{examination}/entries"),
            &invigilator,
        )
        .await
        .json();

    let read = instance.get(&path, &invigilator).await;
    let refused = instance.get(&path, &other).await;

    assert_eq!(read.status(), StatusCode::OK, "{}", read.text());
    let read: Value = read.json();
    assert!(read["name"].is_string() && read["reference"].is_string());
    assert_eq!(
        listed["data"]
            .as_array()
            .and_then(|data| data.iter().find(|listed| listed["id"] == read["id"])),
        Some(&read)
    );
    assert_eq!(refused.status(), StatusCode::NOT_FOUND);
    assert_eq!(refused.json::<Value>()["code"], "not_found");
}
