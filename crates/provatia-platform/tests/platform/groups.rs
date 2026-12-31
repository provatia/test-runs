//! Groups of candidate records, under names unique within an organisation,
//! and the list of candidate records filtered by group, by the start of the
//! name or of the reference, and by the whole of the reference.

use provatia_platform::access::Role;
use provatia_platform::candidates::groups::{self, GroupName, Member, StorageError};
use provatia_service::transactions::Transaction;
use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::instance::{Instance, wait_for_locks};
use crate::support::{audit_trail, signed_in, transaction_of_the_organization};

/// The identifier of the candidate record of `name` and `reference`.
async fn record(instance: &Instance, session: &str, name: &str, reference: &str) -> String {
    let created = instance
        .post(
            "/v1/candidate-records",
            session,
            &json!({ "name": name, "reference": reference }),
        )
        .await;
    assert_eq!(created.status(), StatusCode::CREATED);
    created.json::<Value>()["id"]
        .as_str()
        .expect("an identifier")
        .to_owned()
}

/// The identifier of the group `name`.
async fn group(instance: &Instance, session: &str, name: &str) -> String {
    let created = instance
        .post("/v1/groups", session, &json!({ "name": name }))
        .await;
    assert_eq!(created.status(), StatusCode::CREATED, "{}", created.text());
    created.json::<Value>()["id"]
        .as_str()
        .expect("an identifier")
        .to_owned()
}

/// The references of the candidate records `/v1/candidate-records?query`
/// lists.
async fn listed(instance: &Instance, session: &str, query: &str) -> Vec<String> {
    let answer = instance
        .get(&format!("/v1/candidate-records?{query}"), session)
        .await;
    assert_eq!(answer.status(), StatusCode::OK, "{query}");
    answer.json::<Value>()["data"]
        .as_array()
        .expect("a page")
        .iter()
        .map(|record| {
            record["reference"]
                .as_str()
                .expect("a reference")
                .to_owned()
        })
        .collect()
}

/// platform/candidates#Candidate in two groups
#[tokio::test]
async fn a_record_in_two_groups_is_listed_with_the_members_of_either() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let budi = record(&instance, &session, "Budi Santoso", "2027-0042").await;
    let ani = record(&instance, &session, "Ani Wulandari", "2027-0041").await;
    let year = group(&instance, &session, "Year 12").await;
    let resit = group(&instance, &session, "Resit").await;

    for (group, members) in [(&year, json!([budi, ani])), (&resit, json!([budi]))] {
        let added = instance
            .post(
                &format!("/v1/groups/{group}/members"),
                &session,
                &json!({ "candidate_records": members }),
            )
            .await;
        assert_eq!(added.status(), StatusCode::OK, "{}", added.text());
    }
    let repeated = instance
        .post(
            &format!("/v1/groups/{resit}/members"),
            &session,
            &json!({ "candidate_records": [budi] }),
        )
        .await;

    assert_eq!(repeated.json::<Value>()["added"], json!([]));
    let mut year_members = listed(&instance, &session, &format!("group={year}")).await;
    year_members.sort();
    assert_eq!(year_members, ["2027-0041", "2027-0042"]);
    assert_eq!(
        listed(&instance, &session, &format!("group={resit}")).await,
        ["2027-0042"]
    );
    let actions: Vec<String> = audit_trail(&instance)
        .await
        .into_iter()
        .map(|(_, action, _)| action)
        .filter(|action| action.starts_with("group."))
        .collect();
    assert_eq!(
        actions,
        [
            "group.create",
            "group.create",
            "group.add_members",
            "group.add_members"
        ],
        "a repeat that adds no member leaves no record"
    );
}

/// platform/candidates#Group renamed
/// platform/candidates#Group deleted
#[tokio::test]
async fn a_group_is_renamed_and_deleted_and_its_members_stay() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let budi = record(&instance, &session, "Budi Santoso", "2027-0042").await;
    let year = group(&instance, &session, "Yaer 12").await;
    group(&instance, &session, "Resit").await;
    let path = format!("/v1/groups/{year}");
    let members = format!("{path}/members");
    let added = instance
        .post(&members, &session, &json!({ "candidate_records": [budi] }))
        .await;
    assert_eq!(added.status(), StatusCode::OK, "{}", added.text());
    let year_12 = json!({ "name": "Year 12" });

    let in_use = instance
        .patch(&path, &session, &json!({ "name": "Resit" }))
        .await;
    let read = instance.tag_of(&path, &session).await;
    let renamed = instance.patch(&path, &session, &year_12).await;
    let repeated = instance.patch(&path, &session, &year_12).await;
    let stale = instance
        .patch_tagged(&path, &session, read.as_deref(), &json!({ "name": "X" }))
        .await;
    let while_renamed = listed(&instance, &session, &format!("group={year}")).await;
    let deleted = instance.delete(&path, &session).await;
    let again = instance.delete(&path, &session).await;

    assert_eq!(in_use.status(), StatusCode::CONFLICT);
    assert_eq!(in_use.json::<Value>()["code"], "group_name_in_use");
    assert_eq!(renamed.status(), StatusCode::OK, "{}", renamed.text());
    assert_eq!(renamed.json::<Value>()["name"], "Year 12");
    assert_eq!(repeated.json::<Value>()["name"], "Year 12");
    assert_eq!(stale.status(), StatusCode::PRECONDITION_FAILED);
    assert_eq!(while_renamed, ["2027-0042"]);
    assert_eq!(deleted.status(), StatusCode::NO_CONTENT);
    assert_eq!(again.status(), StatusCode::NOT_FOUND);
    assert_eq!(listed(&instance, &session, "").await, ["2027-0042"]);
    let actions: Vec<String> = audit_trail(&instance)
        .await
        .into_iter()
        .map(|(_, action, _)| action)
        .filter(|action| ["group.update", "group.delete"].contains(&action.as_str()))
        .collect();
    assert_eq!(actions, ["group.update", "group.delete"]);
}

/// The records of an addition are locked in the order of their identifiers,
/// whatever the order of their rows, so that a deletion of the same records
/// waits for it, or it for the deletion, and neither for the other.
#[tokio::test]
async fn records_added_to_a_group_are_locked_in_one_order() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    let budi = record(&instance, &session, "Budi Santoso", "2027-0042").await;
    let sari = record(&instance, &session, "Sari Dewi", "2027-0043").await;
    let year = group(&instance, &session, "Year 12").await;
    // Budi's row, written again, stands after Sari's, and a table of two rows
    // is read in the order in which they stand.
    sqlx::raw_sql(
        "UPDATE candidate_records SET name = name WHERE reference = '2027-0042';
         ANALYZE candidate_records",
    )
    .execute(&instance.database.pool)
    .await
    .expect("Budi's row is written again");
    let (mut first, _) = transaction_of_the_organization(&instance).await;
    let (mut second, _) = transaction_of_the_organization(&instance).await;
    let lock = async |transaction: &mut Transaction, reference: &'static str| {
        sqlx::query("SELECT FROM candidate_records WHERE reference = $1 FOR UPDATE NOWAIT")
            .bind(reference)
            .execute(&mut **transaction)
            .await
    };
    lock(&mut first, "2027-0042")
        .await
        .expect("Budi's record is held");
    let path = format!("/v1/groups/{year}/members");
    let both = json!({ "candidate_records": [sari, budi] });

    let (added, ()) = tokio::join!(instance.post(&path, &session, &both), async {
        wait_for_locks(&instance.database.pool, 1).await;
        let later = lock(&mut second, "2027-0043").await;
        first.commit().await.expect("Budi's record is free");
        drop(second);
        later.expect("the addition that waits for Budi's record holds no later one");
    });

    assert_eq!(added.status(), StatusCode::OK, "{}", added.text());
}

/// The addition waits for the deletion, and finds the group gone.
#[tokio::test]
async fn members_added_to_a_group_that_is_being_deleted_are_refused() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let budi = record(&instance, &session, "Budi Santoso", "2027-0042").await;
    let year = group(&instance, &session, "Year 12").await;
    let (mut deleting, _) = transaction_of_the_organization(&instance).await;
    groups::delete(&mut deleting, year.parse().expect("an identifier"))
        .await
        .expect("the group is deleted");
    let path = format!("/v1/groups/{year}/members");

    let budi = json!({ "candidate_records": [budi] });
    let (added, ()) = tokio::join!(instance.post(&path, &session, &budi), async {
        wait_for_locks(&instance.database.pool, 1).await;
        deleting.commit().await.expect("the deletion");
    },);

    assert_eq!(added.status(), StatusCode::NOT_FOUND, "{}", added.text());
}

/// Each request waits for the membership of the record in the middle of
/// its list, so that it holds those it inserted before.
#[tokio::test]
async fn two_requests_that_add_the_same_records_in_opposite_orders_both_succeed() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let ani = record(&instance, &session, "Ani Wulandari", "2027-0041").await;
    let budi = record(&instance, &session, "Budi Santoso", "2027-0042").await;
    let citra = record(&instance, &session, "Citra Lestari", "2027-0043").await;
    let year = group(&instance, &session, "Year 12").await;
    let (mut held, organization) = transaction_of_the_organization(&instance).await;
    let member = Member {
        group: year.parse().expect("an identifier"),
        record: budi.parse().expect("an identifier"),
    };
    groups::insert_members(&mut held, organization, &[member])
        .await
        .expect("the membership");
    let path = format!("/v1/groups/{year}/members");
    let add = async |records: [&String; 3]| {
        let records = json!({ "candidate_records": records });
        instance.post(&path, &session, &records).await
    };

    let (first, second, ()) = tokio::join!(
        add([&ani, &budi, &citra]),
        add([&citra, &budi, &ani]),
        async {
            wait_for_locks(&instance.database.pool, 2).await;
            held.rollback().await.expect("the membership is free");
        },
    );

    let added = [first, second].map(|answer| {
        assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
        answer.json::<Value>()["added"]
            .as_array()
            .map_or(0, Vec::len)
    });
    assert_eq!(added.iter().sum::<usize>(), 3);
}

/// Each transaction waits for the name in the middle of its list, so that
/// it holds those it inserted before.
#[tokio::test]
async fn two_transactions_that_create_the_same_groups_in_opposite_orders_wait_one_way() {
    let (instance, _) = signed_in(&[Role::Invigilator]).await;
    let names: [GroupName; 3] =
        ["Resit", "Year 11", "Year 12"].map(|name| name.parse().expect("a name"));
    let [resit, eleven, twelve] = &names;
    let (mut held, organization) = transaction_of_the_organization(&instance).await;
    groups::insert(&mut held, organization, eleven)
        .await
        .expect("the group");
    let create = async |names: [&GroupName; 3]| {
        let (mut transaction, organization) = transaction_of_the_organization(&instance).await;
        let created = groups::insert_each(&mut transaction, organization, &names).await?;
        transaction.commit().await?;
        Ok::<_, StorageError>(created.len())
    };

    let (first, second, ()) = tokio::join!(
        create([resit, eleven, twelve]),
        create([twelve, eleven, resit]),
        async {
            wait_for_locks(&instance.database.pool, 2).await;
            held.rollback().await.expect("the name is free");
        },
    );

    match (first, second) {
        (Ok(created), Err(refused)) | (Err(refused), Ok(created)) => {
            assert_eq!(created, 3);
            assert!(matches!(refused, StorageError::NameInUse), "{refused:?}");
        }
        both => panic!("one of the two creates the groups: {both:?}"),
    }
}

/// platform/candidates#Search by reference
#[tokio::test]
async fn records_are_listed_by_the_start_of_their_reference_or_name() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    for (name, reference) in [
        ("Budi Santoso", "2027-0042"),
        ("Ani Wulandari", "2027-0041"),
        ("Citra Lestari", "2026-0007"),
    ] {
        record(&instance, &session, name, reference).await;
    }

    let mut by_reference = listed(&instance, &session, "starts_with=2027-00").await;
    by_reference.sort();

    assert_eq!(by_reference, ["2027-0041", "2027-0042"]);
    assert_eq!(
        listed(&instance, &session, "starts_with=cITRA").await,
        ["2026-0007"]
    );
}

/// platform/candidates#One reference among those that begin with it
#[tokio::test]
async fn the_record_of_a_whole_reference_is_listed_alone() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    for reference in ["A10", "a1", "A1"] {
        record(&instance, &session, "Budi Santoso", reference).await;
    }

    for (query, found) in [
        ("reference=A1", ["A1"].as_slice()),
        ("reference=A1&starts_with=budi", &["A1"]),
        ("reference=A1&starts_with=a10", &[]),
        ("reference=A", &[]),
    ] {
        assert_eq!(listed(&instance, &session, query).await, found, "{query}");
    }
}

/// platform/api-conventions#Group named with a combining accent
#[tokio::test]
async fn names_and_references_spelled_with_a_combining_accent_are_the_same() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    group(&instance, &session, "Caf\u{e9}").await;
    let again = instance
        .post("/v1/groups", &session, &json!({ "name": "Cafe\u{301}" }))
        .await;
    assert_eq!(again.status(), StatusCode::CONFLICT, "{}", again.text());
    assert_eq!(again.json::<Value>()["code"], "group_name_in_use");

    record(&instance, &session, "Rene\u{301}e", "e\u{301}-1").await;
    let again = instance
        .post(
            "/v1/candidate-records",
            &session,
            &json!({ "name": "Budi", "reference": "\u{e9}-1" }),
        )
        .await;
    assert_eq!(again.status(), StatusCode::CONFLICT, "{}", again.text());
    for written in ["ren%C3%A9", "rene%CC%81"] {
        assert_eq!(
            listed(&instance, &session, &format!("starts_with={written}")).await,
            ["\u{e9}-1"]
        );
    }
}

/// platform/api-conventions#Group whose name shows nothing
/// platform/candidates#Group whose name starts with a plus sign
/// platform/candidates#Semicolon in the name of a group
#[tokio::test]
async fn a_name_that_shows_nothing_or_misleads_in_a_file_is_refused_and_one_beside_a_blank_in_use()
{
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    group(&instance, &session, "Twin").await;

    let (invalid, in_use) = (
        ("invalid_request", json!("/name")),
        ("group_name_in_use", Value::Null),
    );
    for (name, (code, field)) in [
        ("   ", &invalid),
        ("\u{200B}", &invalid),
        ("+Year 12", &invalid),
        ("Year 12; morning", &invalid),
        // The Greek question mark, which is held as a semicolon.
        ("Year 12\u{37E} morning", &invalid),
        ("Twin ", &in_use),
        ("\u{200B}Twin", &in_use),
        ("Tw\u{AD}in", &in_use),
    ] {
        let refused = instance
            .post("/v1/groups", &session, &json!({ "name": name }))
            .await;
        let refused: Value = refused.json();
        assert_eq!(refused["code"], *code, "{name:?}");
        assert_eq!(refused["errors"][0]["field"], *field, "{name:?}");
    }
}

/// platform/api-conventions#Group named with a no-break space
/// platform/api-conventions#Name in Persian
#[tokio::test]
async fn a_name_is_held_as_a_reader_sees_it() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    group(&instance, &session, "Year 12").await;

    let again = json!({ "name": "Ye\u{200B}ar\u{A0}12" });
    let again = instance.post("/v1/groups", &session, &again).await;

    assert_eq!(again.status(), StatusCode::CONFLICT, "{}", again.text());
    assert_eq!(again.json::<Value>()["code"], "group_name_in_use");
    let persian = "\u{645}\u{6CC}\u{200C}\u{631}\u{648}\u{645}";
    let named = json!({ "name": format!("{persian} \u{2060}") });
    let named = instance.post("/v1/groups", &session, &named).await;
    assert_eq!(named.json::<Value>()["name"], persian);
    // Without the joiner it is written otherwise, and seen so.
    let joined = persian.replace('\u{200C}', "");
    for (name, status) in [
        (persian, StatusCode::CONFLICT),
        (&joined, StatusCode::CREATED),
    ] {
        let other = json!({ "name": name });
        let other = instance.post("/v1/groups", &session, &other).await;
        assert_eq!(other.status(), status, "{name:?}: {}", other.text());
    }
}

#[tokio::test]
async fn a_group_name_in_use_and_an_unknown_record_are_refused() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let year = group(&instance, &session, "Year 12").await;

    let named_twice = instance
        .post("/v1/groups", &session, &json!({ "name": "Year 12" }))
        .await;
    let unknown = instance
        .post(
            &format!("/v1/groups/{year}/members"),
            &session,
            &json!({ "candidate_records": ["cnd_01m92q79rwft48nwwxbdjt2j29"] }),
        )
        .await;
    let unknown_group = instance
        .get(
            "/v1/candidate-records?group=grp_01m92q79rwft48nwwxbdjt2j29",
            &session,
        )
        .await;

    assert_eq!(named_twice.status(), StatusCode::CONFLICT);
    assert_eq!(named_twice.json::<Value>()["code"], "group_name_in_use");
    assert_eq!(unknown.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        unknown.json::<Value>()["errors"][0]["field"],
        "/candidate_records/0"
    );
    assert_eq!(unknown_group.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let created: Vec<_> = audit_trail(&instance)
        .await
        .into_iter()
        .filter(|(_, action, _)| action == "group.create")
        .collect();
    assert_eq!(created.len(), 1, "a refusal leaves no record");
}

#[tokio::test]
async fn a_removed_member_is_no_longer_listed_with_its_group() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let budi = record(&instance, &session, "Budi Santoso", "2027-0042").await;
    let year = group(&instance, &session, "Year 12").await;
    instance
        .post(
            &format!("/v1/groups/{year}/members"),
            &session,
            &json!({ "candidate_records": [budi] }),
        )
        .await;
    let path = format!("/v1/groups/{year}/members/{budi}");

    let removed = instance.delete(&path, &session).await;
    let again = instance.delete(&path, &session).await;

    assert_eq!(removed.status(), StatusCode::NO_CONTENT);
    assert_eq!(again.status(), StatusCode::NOT_FOUND);
    assert_eq!(
        listed(&instance, &session, &format!("group={year}")).await,
        Vec::<String>::new()
    );
}
