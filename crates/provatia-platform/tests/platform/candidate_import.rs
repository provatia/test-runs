//! The import of candidate records from comma-separated values: the records
//! and groups it creates and changes, and the files it refuses whole.

use std::collections::HashMap;

use provatia_platform::access::Role;
use provatia_platform::candidates::{self, NewCandidateRecord, groups};
use provatia_service::transactions::Transaction;
use reqwest::header::{CONTENT_TYPE, IF_MATCH};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::{Answer, Instance, SendChecked, wait_for_locks};
use crate::support::{audit_trail, signed_in, transaction_of_the_organization};

/// The line that names the columns of a file.
const COLUMNS: &str = "reference,name,groups\r\n";

/// The answer to an import of the file `file`.
async fn import(instance: &Instance, session: &str, file: impl Into<Vec<u8>>) -> Answer {
    import_with(instance, session, "", file).await
}

/// The answer to an import of the file `file` with the query `query`.
async fn import_with(
    instance: &Instance,
    session: &str,
    query: &str,
    file: impl Into<Vec<u8>>,
) -> Answer {
    import_on(instance, session, query, None, file).await
}

/// As [`import_with`], with `If-Match: tag` when `tag` is given.
async fn import_on(
    instance: &Instance,
    session: &str,
    query: &str,
    tag: Option<&str>,
    file: impl Into<Vec<u8>>,
) -> Answer {
    let path = format!("/v1/candidate-records/import{query}");
    let mut request = instance
        .with_session(Method::POST, &path, session)
        .header(CONTENT_TYPE, "text/csv; charset=utf-8");
    if let Some(tag) = tag {
        request = request.header(IF_MATCH, tag);
    }
    request.body(file.into()).send_checked().await
}

/// The path of the entry of the list at `path` whose `member` is `text`.
async fn path_of(
    instance: &Instance,
    session: &str,
    path: &str,
    (member, text): (&str, &str),
) -> String {
    let listed = listed(instance, session, path).await;
    let entry = listed.iter().find(|entry| entry[member] == text);
    let id = entry.and_then(|entry| entry["id"].as_str());
    format!("{path}/{}", id.expect("the entry"))
}

/// The `data` of the JSON answer to a `GET` of `path`.
async fn listed(instance: &Instance, session: &str, path: &str) -> Vec<Value> {
    let answer = instance.get(path, session).await;
    assert_eq!(answer.status(), StatusCode::OK, "{path}");
    answer.json::<Value>()["data"]
        .as_array()
        .expect("a page")
        .clone()
}

/// The references of the members of the group `name`, sorted.
async fn members(instance: &Instance, session: &str, name: &str) -> Vec<String> {
    let groups = listed(instance, session, "/v1/groups").await;
    let group = groups
        .iter()
        .find(|group| group["name"] == name)
        .and_then(|group| group["id"].as_str())
        .expect("the group");
    let path = format!("/v1/candidate-records?group={group}");
    let mut references: Vec<String> = listed(instance, session, &path)
        .await
        .iter()
        .map(|record| {
            record["reference"]
                .as_str()
                .expect("a reference")
                .to_owned()
        })
        .collect();
    references.sort();
    references
}

/// The action of each audit record of candidate records and groups, and the
/// type of each event, sorted.
async fn recorded(instance: &Instance) -> (Vec<String>, Vec<String>) {
    let mut actions: Vec<String> = audit_trail(instance)
        .await
        .into_iter()
        .map(|(_, action, _)| action)
        .filter(|action| action.starts_with("candidate.") || action.starts_with("group."))
        .collect();
    actions.sort();
    let events = sqlx::query_scalar("SELECT type FROM events ORDER BY type")
        .fetch_all(&instance.database.pool)
        .await
        .expect("the events");
    (actions, events)
}

/// platform/candidates#New and existing rows
#[tokio::test]
async fn an_import_changes_the_records_it_finds_and_creates_the_others_with_their_groups() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    import(
        &instance,
        &session,
        format!("{COLUMNS}2027-0042,Budi Santoso,Year 11\r\n"),
    )
    .await;

    let answer = import(
        &instance,
        &session,
        format!(
            "{COLUMNS}2027-0042,Budi Santoso,Year 12\r\n2027-0043,Citra Dewi,Year 12;Resit\r\n"
        ),
    )
    .await;

    assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
    assert_eq!(
        answer.json::<Value>(),
        json!({
            "created": 1, "changed": 1, "regrouped": 1,
            "unchanged": 0, "renamed": [], "score_reports": 0,
        })
    );
    let mut records: Vec<(Value, Value)> = listed(&instance, &session, "/v1/candidate-records")
        .await
        .iter()
        .map(|record| (record["reference"].clone(), record["name"].clone()))
        .collect();
    records.sort_by_key(|(reference, _)| reference.to_string());
    assert_eq!(
        records,
        [
            (json!("2027-0042"), json!("Budi Santoso")),
            (json!("2027-0043"), json!("Citra Dewi")),
        ]
    );
    assert_eq!(
        members(&instance, &session, "Year 12").await,
        ["2027-0042", "2027-0043"]
    );
    assert_eq!(members(&instance, &session, "Resit").await, ["2027-0043"]);
    assert_eq!(
        members(&instance, &session, "Year 11").await,
        Vec::<String>::new()
    );
    let (actions, events) = recorded(&instance).await;
    assert_eq!(
        actions,
        [
            "candidate.create",
            "candidate.create",
            "group.add_members",
            "group.add_members",
            "group.add_members",
            "group.create",
            "group.create",
            "group.create",
            "group.remove_members",
        ]
    );
    assert_eq!(events, ["candidate.created", "candidate.created"]);
}

/// platform/candidates#File without groups
#[tokio::test]
async fn a_file_without_groups_leaves_every_record_in_its_groups() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    import(
        &instance,
        &session,
        format!("{COLUMNS}2027-0042,Budi Santoso,Year 11\r\n"),
    )
    .await;

    let answer = import(
        &instance,
        &session,
        "reference,name\r\n2027-0042,Budi Santoso\r\n2027-0043,Citra Dewi\r\n",
    )
    .await;

    assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
    assert_eq!(
        answer.json::<Value>(),
        json!({
            "created": 1, "changed": 0, "regrouped": 0,
            "unchanged": 1, "renamed": [], "score_reports": 0,
        })
    );
    assert_eq!(members(&instance, &session, "Year 11").await, ["2027-0042"]);
}

/// platform/api-conventions#Blank beside a reference in a list
#[tokio::test]
async fn a_blank_beside_a_reference_a_name_or_a_group_makes_no_other_of_it() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let held = format!("{COLUMNS}C-1,Ani Wulandari,Twin\r\nC-2,Budi Santoso,\r\n");
    import(&instance, &session, held).await;

    let answer = import(
        &instance,
        &session,
        format!(
            "{COLUMNS}C-1 ,Ani Wulandari ,Twin\u{200B}\r\n\u{A0}C-2,\u{FEFF}Budi Santoso, Twin\r\n"
        ),
    )
    .await;

    assert_eq!(
        answer.json::<Value>(),
        json!({
            "created": 0, "changed": 1, "regrouped": 1,
            "unchanged": 1, "renamed": [], "score_reports": 0,
        })
    );
    assert_eq!(members(&instance, &session, "Twin").await, ["C-1", "C-2"]);
    assert_eq!(listed(&instance, &session, "/v1/groups").await.len(), 1);
}

/// platform/candidates#Number of somebody else
/// platform/candidates#Names replaced on purpose
#[tokio::test]
async fn a_row_that_names_somebody_else_is_refused_unless_names_are_replaced() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let rows = "2027-0041,Ani Wulandari,\r\n2027-0042,Budi Santoso,\r\n";
    import(&instance, &session, format!("{COLUMNS}{rows}")).await;
    let first = recorded(&instance).await;
    let next_year = "2027-0041,Ani Wulandari,\r\n2027-0042,Siti Aminah,\r\n";
    let next_year = format!("{COLUMNS}{next_year}");

    let refused = import(&instance, &session, next_year.clone()).await;

    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let problem: Value = refused.json();
    assert_eq!(problem["code"], "invalid_request");
    let place = &problem["errors"][0];
    assert_eq!(
        (&place["row"], &place["column_name"]),
        (&json!(2), &json!("name"))
    );
    assert_eq!(recorded(&instance).await, first);

    let replaced = import_with(&instance, &session, "?replace_names=true", next_year).await;

    assert_eq!(
        replaced.json::<Value>(),
        json!({
            "created": 0,
            "changed": 1,
            "regrouped": 0,
            "unchanged": 1,
            "renamed": [{ "reference": "2027-0042", "name": "Budi Santoso" }],
            "score_reports": 0,
        })
    );
    let names: Vec<Value> = listed(&instance, &session, "/v1/candidate-records")
        .await
        .iter()
        .map(|record| record["name"].clone())
        .collect();
    assert_eq!(names, ["Ani Wulandari", "Siti Aminah"]);
    let (actions, events) = recorded(&instance).await;
    assert_eq!(
        actions,
        ["candidate.create", "candidate.create", "candidate.update"]
    );
    assert_eq!(
        events,
        [
            "candidate.changed",
            "candidate.created",
            "candidate.created"
        ]
    );
}

/// platform/candidates#Preview of an import
#[tokio::test]
async fn a_preview_answers_as_the_import_does_and_changes_nothing() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    import(
        &instance,
        &session,
        format!("{COLUMNS}2027-0042,Budi Santoso,Year 12\r\n"),
    )
    .await;
    let before = recorded(&instance).await;
    let file = format!("{COLUMNS}2027-0042,Budi Santosa,Resit\r\n2027-0043,Citra Dewi,\r\n");

    let preview = "?preview=true&replace_names=true";
    let previewed = import_with(&instance, &session, preview, file.clone()).await;

    assert_eq!(previewed.status(), StatusCode::OK, "{}", previewed.text());
    assert_eq!(recorded(&instance).await, before);
    assert_eq!(members(&instance, &session, "Year 12").await, ["2027-0042"]);
    let imported = import_with(&instance, &session, "?replace_names=true", file).await;
    assert_eq!(imported.json::<Value>(), previewed.json::<Value>());
}

/// platform/candidates#Candidate corrected while a file is looked at
/// platform/candidates#File sent again after a lost answer
#[tokio::test]
async fn a_file_is_taken_as_it_was_looked_at_or_not_at_all() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    let first = "2027-0041,Siti Aminah,Year 12\r\n2027-0043,Citra Dewi,Resit\r\n";
    import(&instance, &session, format!("{COLUMNS}{first}")).await;
    let file =
        format!("{COLUMNS}2027-0041,Siti Aminah,Year 12\r\n2027-0042,Budi Santoso,Year 12\r\n");
    let send = async |query: &str, tag: Option<&str>| {
        let file = file.clone();
        import_on(&instance, &session, query, tag, file).await
    };
    let look = async || {
        let looked = send("?preview=true&replace_names=true", None).await;
        looked.tag().expect("a tag").to_owned()
    };
    let (records, groups) = ("/v1/candidate-records", "/v1/groups");
    let siti = path_of(&instance, &session, records, ("reference", "2027-0041")).await;
    let resit = path_of(&instance, &session, groups, ("name", "Resit")).await;
    let year = path_of(&instance, &session, groups, ("name", "Year 12")).await;
    let id = siti.rsplit('/').next();

    // What a colleague does since the look, and how the file is sent then.
    let renamed = json!({ "name": "Siti Amina" });
    let joined = json!({ "candidate_records": [id] });
    let called = json!({ "name": "Class 12" });
    let entered = json!({ "name": "Budi Santoso", "reference": "2027-0042" });
    let to_resit = format!("{resit}/members");
    for (method, path, body, query) in [
        (Method::PATCH, siti.as_str(), &renamed, ""),
        (Method::POST, &to_resit, &joined, "?replace_names=true"),
        (Method::PATCH, &year, &called, "?replace_names=true"),
        (Method::POST, records, &entered, "?replace_names=true"),
    ] {
        let looked = look().await;
        let changed = if method == Method::PATCH {
            instance.patch(path, &session, body).await
        } else {
            instance.post(path, &session, body).await
        };
        assert!(changed.status().is_success(), "{}", changed.text());
        let before = recorded(&instance).await;

        let refused = send(query, Some(&looked)).await;

        let refused = refused.json_with(StatusCode::PRECONDITION_FAILED);
        assert_eq!(refused["code"], "precondition_failed", "{body}");
        assert_eq!(recorded(&instance).await, before, "{body}");
    }

    let looked = look().await;
    for (changed, unchanged) in [(2, 0), (0, 2)] {
        let taken = send("?replace_names=true", Some(&looked)).await;
        let taken = taken.json_with(StatusCode::OK);
        assert_eq!(taken["changed"], changed);
        assert_eq!(taken["unchanged"], unchanged);
    }
}

/// Inserts in the organisation of `instance` a candidate record of
/// `reference` in the transaction returned, so that a request that creates
/// one waits until the transaction ends.
async fn reference_held(instance: &Instance, reference: &str) -> Transaction {
    let (mut transaction, organization) = transaction_of_the_organization(instance).await;
    candidates::insert(
        &mut transaction,
        organization,
        &NewCandidateRecord {
            name: &"Ani Wulandari".parse().expect("a name"),
            reference: &reference.parse().expect("a reference"),
            pnp_document: None,
        },
    )
    .await
    .expect("the candidate record");
    transaction
}

/// Each import waits for the reference in the middle of its file, so that
/// it holds those it inserted before.
///
/// platform/candidates#Two files at once
#[tokio::test]
async fn two_imports_of_the_same_references_in_opposite_orders_are_both_taken() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let held = reference_held(&instance, "2027-0042").await;
    let row = |reference| format!("{reference},Budi Santoso,\r\n");
    let rows = ["2027-0041", "2027-0042", "2027-0043"].map(row);
    let reversed = ["2027-0043", "2027-0042", "2027-0041"].map(row);

    let (first, second, ()) = tokio::join!(
        import(&instance, &session, format!("{COLUMNS}{}", rows.concat())),
        import(
            &instance,
            &session,
            format!("{COLUMNS}{}", reversed.concat())
        ),
        async {
            wait_for_locks(&instance.database.pool, 2).await;
            held.rollback().await.expect("the reference is free");
        },
    );

    let mut imported = [first, second].map(|imported| {
        let imported = imported.json_with(StatusCode::OK);
        ["created", "unchanged"].map(|count| imported[count].as_i64())
    });
    imported.sort_unstable();
    assert_eq!(imported, [[Some(0), Some(3)], [Some(3), Some(0)]]);
}

#[tokio::test]
async fn an_import_finds_the_group_another_request_creates_meanwhile() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let (mut held, organization) = transaction_of_the_organization(&instance).await;
    let name = "Year 12".parse().expect("a name");
    groups::insert(&mut held, organization, &name)
        .await
        .expect("the group");

    let (imported, ()) = tokio::join!(
        import(
            &instance,
            &session,
            format!("{COLUMNS}2027-0042,Budi Santoso,Year 12\r\n"),
        ),
        async {
            wait_for_locks(&instance.database.pool, 1).await;
            held.commit().await.expect("the group is created");
        },
    );

    assert_eq!(imported.status(), StatusCode::OK, "{}", imported.text());
    assert_eq!(members(&instance, &session, "Year 12").await, ["2027-0042"]);
}

/// The import holds its lock on the record it found while it waits for the
/// reference of the one it creates.
#[tokio::test]
async fn a_record_an_import_changes_is_made_a_member_meanwhile() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    import(
        &instance,
        &session,
        format!("{COLUMNS}2027-0042,Budi Santoso,Year 12\r\n2027-0043,Citra Dewi,Resit\r\n"),
    )
    .await;
    let records = listed(&instance, &session, "/v1/candidate-records").await;
    let groups = listed(&instance, &session, "/v1/groups").await;
    let named = |list: &[Value], member: &str, text: &str| {
        list.iter()
            .find(|entry| entry[member] == text)
            .and_then(|entry| entry["id"].as_str())
            .expect("the entry")
            .to_owned()
    };
    let budi = named(&records, "reference", "2027-0042");
    let resit = named(&groups, "name", "Resit");
    let held = reference_held(&instance, "2027-0044").await;

    let (imported, added) = tokio::join!(
        import(
            &instance,
            &session,
            format!("{COLUMNS}2027-0042,Budi Santoso,Year 12;Resit\r\n2027-0044,Dian Hartono,\r\n"),
        ),
        async {
            wait_for_locks(&instance.database.pool, 1).await;
            let added = instance
                .post(
                    &format!("/v1/groups/{resit}/members"),
                    &session,
                    &json!({ "candidate_records": [budi] }),
                )
                .await;
            held.rollback().await.expect("the reference is free");
            added
        },
    );

    assert_eq!(added.status(), StatusCode::OK, "{}", added.text());
    assert_eq!(added.json::<Value>()["added"], json!([budi]));
    assert_eq!(
        imported.json::<Value>(),
        json!({
            "created": 1, "changed": 0, "regrouped": 0,
            "unchanged": 1, "renamed": [], "score_reports": 0,
        })
    );
}

/// platform/candidates#Import that moves a candidate record to another group
#[tokio::test]
async fn a_membership_an_import_changes_is_recorded_with_its_groups_alone() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    import(
        &instance,
        &session,
        format!("{COLUMNS}2027-0042,Budi Santoso,Year 12\r\n2027-0043,Citra Dewi,Year 12\r\n"),
    )
    .await;
    let before = audit_trail(&instance).await;
    let (_, events) = recorded(&instance).await;

    let moved = import(
        &instance,
        &session,
        format!("{COLUMNS}2027-0042,Budi Santoso,Resit\r\n2027-0043,Citra Dewi,Resit\r\n"),
    )
    .await;

    assert_eq!(
        moved.json::<Value>(),
        json!({
            "created": 0, "changed": 2, "regrouped": 2,
            "unchanged": 0, "renamed": [], "score_reports": 0,
        })
    );
    let groups: HashMap<String, String> = listed(&instance, &session, "/v1/groups")
        .await
        .iter()
        .map(|group| {
            let member = |name: &str| group[name].as_str().expect("a text").to_owned();
            (member("id"), member("name"))
        })
        .collect();
    let mut changes: Vec<(String, String)> = audit_trail(&instance)
        .await
        .into_iter()
        .skip(before.len())
        .map(|(_, action, resource)| {
            let name = groups.get(&resource).expect("a group");
            (action, name.clone())
        })
        .collect();
    changes.sort();
    assert_eq!(
        changes,
        [
            ("group.add_members", "Resit"),
            ("group.create", "Resit"),
            ("group.remove_members", "Year 12"),
        ]
        .map(|(action, group)| (action.to_owned(), group.to_owned()))
    );
    assert_eq!(recorded(&instance).await.1, events);
}

#[tokio::test]
async fn an_import_repeated_changes_and_records_nothing() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let file = format!("{COLUMNS}2027-0042,Budi Santoso,Year 12\r\n2027-0043,Citra Dewi,\r\n");
    import(&instance, &session, file.clone()).await;
    let first = recorded(&instance).await;

    let repeated = import(&instance, &session, file).await;

    assert_eq!(
        repeated.json::<Value>(),
        json!({
            "created": 0, "changed": 0, "regrouped": 0,
            "unchanged": 2, "renamed": [], "score_reports": 0,
        })
    );
    assert_eq!(recorded(&instance).await, first);
}

/// platform/candidates#One invalid row
#[tokio::test]
async fn one_invalid_row_of_200_is_named_and_leaves_every_record_as_it_was() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    import(&instance, &session, format!("{COLUMNS}2027-0001,Ani,\r\n")).await;
    let before = recorded(&instance).await;
    let rows: Vec<String> = (1..=200)
        .map(|number| {
            let name = if number == 57 { "" } else { "Candidate" };
            format!("2027-{number:04},{name},Year 12\r\n")
        })
        .collect();

    let refused = import(&instance, &session, format!("{COLUMNS}{}", rows.concat())).await;

    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let problem: Value = refused.json();
    assert_eq!(problem["code"], "invalid_request");
    assert_eq!(
        problem["errors"],
        json!([{ "row": 57, "column_name": "name", "detail": "must have 1 to 200 characters" }])
    );
    let records = listed(&instance, &session, "/v1/candidate-records").await;
    assert_eq!(records.len(), 1);
    assert_eq!(records[0]["name"], "Ani");
    assert_eq!(recorded(&instance).await, before);
}

/// platform/candidates#Unclosed quote after an invalid row
#[tokio::test]
async fn a_row_with_an_unclosed_quote_is_named_with_the_invalid_rows_before_it() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;

    let refused = import(
        &instance,
        &session,
        format!(
            "{COLUMNS}2027-0041,Ani Wulandari,\r\n2027-0042,,\r\n2027-0043,Citra Dewi,\r\n\
             2027-0044,\"Dian,Resit\r\n2027-0045,,\r\n"
        ),
    )
    .await;

    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let problem: Value = refused.json();
    let named: Vec<(&Value, &Value)> = problem["errors"]
        .as_array()
        .expect("the errors")
        .iter()
        .map(|error| (&error["row"], &error["column_name"]))
        .collect();
    assert_eq!(
        named,
        [(&json!(2), &json!("name")), (&json!(4), &Value::Null)],
        "{problem}"
    );
    assert_eq!(
        listed(&instance, &session, "/v1/candidate-records").await,
        Vec::<Value>::new()
    );
}

/// platform/candidates#File of 10,001 rows
#[tokio::test]
async fn a_file_of_10_000_rows_is_imported_and_one_of_10_001_refused() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let rows = |count: usize| {
        let rows: Vec<String> = (1..=count)
            .map(|number| format!("{number},Candidate {number},Year 12\r\n"))
            .collect();
        format!("{COLUMNS}{}", rows.concat())
    };

    let refused = import(&instance, &session, rows(10_001)).await;
    let imported = import(&instance, &session, rows(10_000)).await;

    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(refused.json::<Value>()["code"], "too_many_rows");
    assert_eq!(imported.status(), StatusCode::OK, "{}", imported.text());
    assert_eq!(imported.json::<Value>()["created"], 10_000);
}

#[tokio::test]
async fn a_file_longer_than_2_mib_or_not_utf_8_is_refused() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;

    let long = import(&instance, &session, vec![b'a'; 2 * 1024 * 1024 + 1]).await;
    let latin = import(
        &instance,
        &session,
        [COLUMNS.as_bytes(), b"2027-0042,Ren\xE9e,\r\n"].concat(),
    )
    .await;

    assert_eq!(long.status(), StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(latin.status(), StatusCode::BAD_REQUEST);
    assert_eq!(latin.json::<Value>()["code"], "malformed_request");
}
