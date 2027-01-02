//! Candidate records, created, retrieved, and listed with the candidate
//! identifier of their attempts in the kernel; a reference unique within
//! its organisation, and no name or reference a spreadsheet reads as a
//! formula.

use provatia_platform::access::Role;
use reqwest::header::LOCATION;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::examinations::invalid_fields;
use crate::instance::{Answer, Instance, SendChecked};
use crate::support::{KERNEL, audit_trail, published_entries, signed_in, staff_member_id};

/// The answer to the creation of the candidate record of Budi Santoso.
async fn create_budi(instance: &Instance, session: &str) -> Answer {
    create(instance, session, "Budi Santoso", "2027-0042").await
}

/// The answer to the creation of the candidate record of `name` and
/// `reference`.
async fn create(instance: &Instance, session: &str, name: &str, reference: &str) -> Answer {
    instance
        .post(
            "/v1/candidate-records",
            session,
            &json!({ "name": name, "reference": reference }),
        )
        .await
}

/// A PNP document that magnifies all content to `zoom_amount`.
fn magnified(zoom_amount: &str) -> String {
    format!(
        r#"<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0"><magnification><all-content zoom-amount="{zoom_amount}"/></magnification></access-for-all-pnp>"#
    )
}

/// platform/candidates#Hyphen inside a reference
/// services/api-conventions#Location of what a request created
#[tokio::test]
async fn a_candidate_record_is_retrieved_and_listed_with_a_random_candidate_identifier() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;

    let created = create_budi(&instance, &session).await;
    assert_eq!(created.status(), StatusCode::CREATED);
    let location = created.headers()[LOCATION]
        .to_str()
        .expect("a path")
        .to_owned();
    let created: Value = created.json();
    let id = created["id"].as_str().expect("an identifier");
    assert!(id.starts_with("cnd_"), "{created}");
    assert_eq!(location, format!("/v1/candidate-records/{id}"));

    let retrieved = instance.read(&location, &session).await;
    let listed = instance.read("/v1/candidate-records", &session).await;
    assert_eq!(retrieved, created);
    let as_listed = json!({
        "id": id,
        "name": created["name"],
        "reference": created["reference"],
        "has_pnp_document": false,
        "has_photo": false,
    });
    assert_eq!(listed["data"], json!([as_listed]));

    let candidate = created["candidate"]
        .as_str()
        .expect("a candidate identifier");
    assert_eq!(candidate.len(), 32);
    assert!(
        candidate.bytes().all(|byte| byte.is_ascii_hexdigit()),
        "{candidate}"
    );
    // The same candidate in another organisation, whose identifier would be
    // the same if it were derived from the name or the reference.
    let (other, session) = signed_in(&[Role::Invigilator]).await;
    let elsewhere: Value = create_budi(&other, &session).await.json();
    assert_ne!(elsewhere["candidate"], json!(candidate));
}

/// platform/candidates#Reference in use
#[tokio::test]
async fn a_reference_another_record_of_the_organization_has_is_refused() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    assert_eq!(
        create_budi(&instance, &session).await.status(),
        StatusCode::CREATED
    );

    let refused = create(&instance, &session, "Budi Hartono", "2027-0042").await;

    assert_eq!(refused.status(), StatusCode::CONFLICT);
    assert_eq!(refused.json::<Value>()["code"], "reference_in_use");
    let created: Vec<_> = audit_trail(&instance)
        .await
        .into_iter()
        .filter(|(_, action, _)| action == "candidate.create")
        .collect();
    assert_eq!(created.len(), 1, "a refusal leaves no record");
    let events: i64 =
        sqlx::query_scalar("SELECT count(*) FROM events WHERE type = 'candidate.created'")
            .fetch_one(&instance.database.pool)
            .await
            .expect("the events");
    assert_eq!(events, 1, "a refusal leaves no event");
    let listed = instance.read("/v1/candidate-records", &session).await;
    assert_eq!(listed["data"].as_array().map(Vec::len), Some(1));
}

/// platform/candidates#Name that starts with an equals sign
#[tokio::test]
async fn a_name_or_a_reference_that_starts_as_a_formula_is_refused_naming_it() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;

    let name = create(
        &instance,
        &session,
        r#"=HYPERLINK("https://elsewhere.example")"#,
        "2027-0042",
    )
    .await;
    let reference = create(&instance, &session, "Budi Santoso", "\u{FF0B}62 811 0000").await;

    for (refused, field) in [(name, "/name"), (reference, "/reference")] {
        assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let problem: Value = refused.json();
        assert_eq!(problem["errors"][0]["field"], field, "{problem}");
    }
    assert!(
        audit_trail(&instance)
            .await
            .iter()
            .all(|(_, action, _)| action != "candidate.create"),
        "a refusal leaves no record"
    );
}

/// platform/candidates#Invalid document
#[tokio::test]
async fn a_pnp_document_against_the_profile_is_refused_at_its_place_and_the_earlier_one_kept() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let earlier = magnified("2.0");
    let created = instance
        .post(
            "/v1/candidate-records",
            &session,
            &json!({ "name": "Budi Santoso", "reference": "2027-0042", "pnp_document": earlier }),
        )
        .await;
    assert_eq!(created.status(), StatusCode::CREATED, "{}", created.text());
    let path = format!(
        "/v1/candidate-records/{}",
        created.json::<Value>()["id"]
            .as_str()
            .expect("an identifier")
    );
    let invalid = magnified("large");

    let refused = instance
        .patch(&path, &session, &json!({ "pnp_document": invalid }))
        .await;
    let kept = instance.read(&path, &session).await;
    let removed = instance
        .patch(&path, &session, &json!({ "pnp_document": null }))
        .await;

    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let problem: Value = refused.json();
    let column = invalid.find("zoom-amount").expect("the attribute") + 1;
    assert_eq!(
        (
            &problem["errors"][0]["field"],
            &problem["errors"][0]["line"],
            &problem["errors"][0]["column"]
        ),
        (&json!("/pnp_document"), &json!(1), &json!(column)),
        "{problem}"
    );
    assert_eq!(kept["pnp_document"], json!(earlier));
    assert_eq!(removed.status(), StatusCode::OK);
    assert_eq!(removed.json::<Value>()["pnp_document"], Value::Null);
    let changes: Vec<_> = audit_trail(&instance)
        .await
        .into_iter()
        .filter(|(_, action, _)| action == "candidate.update")
        .collect();
    assert_eq!(changes.len(), 1, "the refusal leaves no record");
    let events: i64 =
        sqlx::query_scalar("SELECT count(*) FROM events WHERE type = 'candidate.changed'")
            .fetch_one(&instance.database.pool)
            .await
            .expect("the events");
    assert_eq!(events, 1, "the refusal leaves no event");
}

/// platform/candidates#Reference corrected
/// platform/candidates#Reference given to another
#[tokio::test]
async fn a_name_and_a_reference_are_corrected_and_a_reference_in_use_is_refused() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let created: Value = create_budi(&instance, &session).await.json();
    let ani = create(&instance, &session, "Ani Wulandari", "2027-0041").await;
    assert_eq!(ani.status(), StatusCode::CREATED);
    let path = format!(
        "/v1/candidate-records/{}",
        created["id"].as_str().expect("an identifier")
    );
    let corrected = json!({ "name": "Budi Hartono", "reference": "2027-0024" });

    let changed = instance.patch(&path, &session, &corrected).await;
    let repeated = instance.patch(&path, &session, &corrected).await;
    let in_use = json!({ "name": "Budi S.", "reference": "2027-0041" });
    let in_use = instance.patch(&path, &session, &in_use).await;
    let formula = instance
        .patch(&path, &session, &json!({ "reference": "=1" }))
        .await;

    let mut expected = created.clone();
    expected["name"] = json!("Budi Hartono");
    expected["reference"] = json!("2027-0024");
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    assert_eq!(changed.json::<Value>(), expected);
    assert_eq!(repeated.json::<Value>(), expected);
    assert_eq!(in_use.status(), StatusCode::CONFLICT);
    assert_eq!(in_use.json::<Value>()["code"], "reference_in_use");
    assert_eq!(formula.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(formula.json::<Value>()["errors"][0]["field"], "/reference");
    assert_eq!(instance.read(&path, &session).await, expected);
    let recorded = audit_trail(&instance)
        .await
        .into_iter()
        .filter(|(_, action, _)| action == "candidate.update")
        .count();
    let events: i64 =
        sqlx::query_scalar("SELECT count(*) FROM events WHERE type = 'candidate.changed'")
            .fetch_one(&instance.database.pool)
            .await
            .expect("the events");
    assert_eq!((recorded, events), (1, 1), "the one change alone");
    let found = instance
        .read("/v1/candidate-records?starts_with=2027-0024", &session)
        .await;
    assert_eq!(found["data"][0]["name"], "Budi Hartono");
}

/// platform/candidates#File with the earlier reference
#[tokio::test]
async fn an_import_with_a_corrected_record_s_earlier_reference_creates_another() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let created: Value = create_budi(&instance, &session).await.json();
    let path = format!(
        "/v1/candidate-records/{}",
        created["id"].as_str().expect("an identifier")
    );
    let changed = instance
        .patch(&path, &session, &json!({ "reference": "2027-0024" }))
        .await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());

    let imported = instance
        .with_session(Method::POST, "/v1/candidate-records/import", &session)
        .header(reqwest::header::CONTENT_TYPE, "text/csv")
        .body("reference,name,groups\r\n2027-0042,Budi Santoso,\r\n")
        .send_checked()
        .await;

    assert_eq!(
        imported.json::<Value>(),
        json!({
            "created": 1, "changed": 0, "regrouped": 0,
            "unchanged": 0, "renamed": [], "score_reports": 0,
        })
    );
}

#[tokio::test]
async fn a_patch_that_leaves_the_pnp_document_as_it_was_records_nothing() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let created: Value = create_budi(&instance, &session).await.json();
    let path = format!(
        "/v1/candidate-records/{}",
        created["id"].as_str().expect("an identifier")
    );
    let document = magnified("2.0");

    let mut recorded = Vec::new();
    for pnp_document in [Value::Null, json!(document), json!(document)] {
        let answer = instance
            .patch(&path, &session, &json!({ "pnp_document": pnp_document }))
            .await;
        assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
        assert_eq!(answer.json::<Value>()["pnp_document"], pnp_document);
        let records = audit_trail(&instance)
            .await
            .into_iter()
            .filter(|(_, action, _)| action == "candidate.update")
            .count();
        let events: i64 =
            sqlx::query_scalar("SELECT count(*) FROM events WHERE type = 'candidate.changed'")
                .fetch_one(&instance.database.pool)
                .await
                .expect("the events");
        recorded.push((records, events));
    }

    assert_eq!(recorded, [(0, 0), (1, 1), (1, 1)]);
    let listed = instance.read("/v1/candidate-records", &session).await;
    assert_eq!(listed["data"][0]["has_pnp_document"], json!(true));
}

/// The access needs that are `stated`, and no other.
fn needs(stated: Value) -> Value {
    let mut needs =
        json!({ "breaks": false, "interface_languages": [], "active": [], "offered": [] });
    let Value::Object(stated) = stated else {
        panic!("needs are stated as an object")
    };
    needs.as_object_mut().expect("an object").extend(stated);
    needs
}

/// platform/candidates#Statements that are no access needs
/// platform/candidates#Document from elsewhere changed
/// platform/candidates#Needs unchanged
/// platform/candidates#Last need removed
/// platform/candidates#Needs in the audit record
#[tokio::test]
async fn access_needs_are_written_into_the_document_and_told_in_no_record() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let created: Value = create_budi(&instance, &session).await.json();
    let path = format!(
        "/v1/candidate-records/{}",
        created["id"].as_str().expect("an identifier")
    );
    let document = r#"<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0"><text-appearance><font-color>#FFFF00</font-color><font-size>18</font-size></text-appearance><environment><medical>insulin pump</medical></environment><activate-at-initialization-set><text-appearance/></activate-at-initialization-set><prohibit-set><captions/></prohibit-set></access-for-all-pnp>"#;
    let held: Value = instance
        .patch(&path, &session, &json!({ "pnp_document": document }))
        .await
        .json();
    let same = instance
        .patch(
            &path,
            &session,
            &json!({ "access_needs": held["access_needs"] }),
        )
        .await;
    let mut more = held["access_needs"].clone();
    more["active"][0]["font_size"] = json!(24);
    more["more_time"] = json!({ "kind": "multiplier", "multiplier": 1.5 });
    let changed = instance
        .patch(&path, &session, &json!({ "access_needs": more }))
        .await;
    more["active"] = json!([]);
    let without_size = instance
        .patch(&path, &session, &json!({ "access_needs": more }))
        .await;
    let removed = instance
        .patch(&path, &session, &json!({ "pnp_document": null }))
        .await;
    let alone = json!({ "access_needs": needs(json!({ "more_time": { "kind": "unlimited" } })) });
    let given = instance.patch(&path, &session, &alone).await;
    let none = instance
        .patch(
            &path,
            &session,
            &json!({ "access_needs": { "more_time": null } }),
        )
        .await;

    let others = json!({
        "stated": ["text-appearance/font-color", "environment/medical"],
        "prohibited": ["captions"],
    });
    assert_eq!(held["other_needs"], others);
    assert_eq!(same.json::<Value>()["pnp_document"], json!(document));
    let changed: Value = changed.json();
    assert_eq!(changed["access_needs"]["active"][0]["font_size"], 24.0);
    assert_eq!(changed["access_needs"]["more_time"], more["more_time"]);
    assert_eq!(changed["other_needs"], others);
    assert!(
        changed["pnp_document"]
            .as_str()
            .is_some_and(|text| text.contains("insulin pump") && text.contains("#FFFF00")),
        "{changed}"
    );
    let without_size: Value = without_size.json();
    assert_eq!(without_size["access_needs"]["active"], json!([]));
    assert!(
        without_size["pnp_document"]
            .as_str()
            .is_some_and(|text| text.contains("#FFFF00") && !text.contains("font-size")),
        "{without_size}"
    );
    assert_eq!(removed.json::<Value>()["access_needs"], needs(json!({})));
    assert_ne!(given.json::<Value>()["pnp_document"], Value::Null);
    assert_eq!(none.json::<Value>()["pnp_document"], Value::Null);

    // The document, its two changes, its removal, a new one, and its end.
    let records = audit_trail(&instance)
        .await
        .into_iter()
        .filter(|(_, action, _)| action == "candidate.update")
        .count();
    assert_eq!(records, 6);
    for rows in [
        "SELECT row_to_json(audit_records)::text FROM audit_records",
        "SELECT row_to_json(events)::text FROM events",
    ] {
        let rows: Vec<String> = sqlx::query_scalar(rows)
            .fetch_all(&instance.database.pool)
            .await
            .expect("the rows");
        assert_ne!(rows, Vec::<String>::new());
        for word in [
            "insulin",
            "medical",
            "font",
            "multiplier",
            "unlimited",
            "captions",
        ] {
            assert!(
                !rows.iter().any(|row| row.contains(word)),
                "{word}: {rows:?}"
            );
        }
    }
}

/// services/api-conventions#One member of an object
#[tokio::test]
async fn a_change_of_one_need_keeps_the_others() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let created: Value = create_budi(&instance, &session).await.json();
    let path = format!(
        "/v1/candidate-records/{}",
        created["id"].as_str().expect("an identifier")
    );
    let half = json!({ "kind": "multiplier", "multiplier": 1.5 });
    let minutes = json!({ "kind": "minutes", "minutes": 30 });
    for (change, held) in [
        (json!({ "more_time": half }), json!({ "more_time": half })),
        (
            json!({ "breaks": true }),
            json!({ "more_time": half, "breaks": true }),
        ),
        (
            json!({ "more_time": minutes }),
            json!({ "more_time": minutes, "breaks": true }),
        ),
        (
            json!({ "more_time": { "minutes": 45 } }),
            json!({ "more_time": { "kind": "minutes", "minutes": 45 }, "breaks": true }),
        ),
        (json!({ "more_time": null }), json!({ "breaks": true })),
    ] {
        let changed = instance
            .patch(&path, &session, &json!({ "access_needs": change }))
            .await;
        assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
        assert_eq!(
            changed.json::<Value>()["access_needs"],
            needs(held),
            "{change}"
        );
    }
}

/// platform/candidates#More languages than a change states
#[tokio::test]
async fn a_need_is_changed_beside_more_languages_than_a_change_states() {
    let languages = [
        "id", "en", "jv", "su", "ms", "ar", "zh", "ja", "ko", "fr", "de", "es", "pt", "it", "nl",
        "ru", "hi", "bn", "ta", "th", "vi", "tl",
    ];
    let elements = languages
        .map(|language| format!(r#"<language-of-interface xml:lang="{language}"/>"#))
        .concat();
    let document = format!(
        r#"<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0">{elements}</access-for-all-pnp>"#
    );
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let created = instance
        .post(
            "/v1/candidate-records",
            &session,
            &json!({ "name": "Budi Santoso", "reference": "2027-0042", "pnp_document": document }),
        )
        .await
        .json_with(StatusCode::CREATED);
    let path = format!(
        "/v1/candidate-records/{}",
        created["id"].as_str().expect("an identifier")
    );

    let changed = instance
        .patch(
            &path,
            &session,
            &json!({ "access_needs": { "breaks": true } }),
        )
        .await
        .json_with(StatusCode::OK);

    assert_eq!(
        changed["access_needs"],
        needs(json!({ "breaks": true, "interface_languages": languages }))
    );
}

/// platform/candidates#Time of another kind
#[tokio::test]
async fn a_time_takes_the_member_of_its_kind_alone_and_another_kind_takes_its_place() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let created: Value = create_budi(&instance, &session).await.json();
    let path = format!(
        "/v1/candidate-records/{}",
        created["id"].as_str().expect("an identifier")
    );
    let change = async |time: &Value| {
        let change = json!({ "access_needs": { "more_time": time } });
        instance.patch(&path, &session, &change).await
    };
    let half = json!({ "kind": "multiplier", "multiplier": 1.5 });
    assert_eq!(change(&half).await.status(), StatusCode::OK);
    for (time, member) in [
        (json!({ "minutes": 30 }), "minutes"),
        (json!({ "kind": "multiplier", "minutes": 30 }), "minutes"),
        (
            json!({ "kind": "minutes", "minutes": 30, "multiplier": 2 }),
            "multiplier",
        ),
        (json!({ "kind": "unlimited", "minutes": 30 }), "minutes"),
        (json!({ "kind": "minutes" }), "minutes"),
    ] {
        let refused = change(&time).await;
        let field = format!("/access_needs/more_time/{member}");
        assert_eq!(invalid_fields(&refused), [field], "{time}");
    }
    let held = instance.read(&path, &session).await;
    assert_eq!(held["access_needs"]["more_time"], half);

    for time in [
        json!({ "kind": "minutes", "minutes": 30 }),
        json!({ "kind": "unlimited" }),
        half,
    ] {
        let changed = change(&time).await;
        assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
        let changed: Value = changed.json();
        assert_eq!(changed["access_needs"]["more_time"], time);
    }
}

/// platform/candidates#Needs and a document in one change
/// platform/candidates#Screen reader beside reading aloud
#[tokio::test]
async fn access_needs_at_fault_are_refused_at_their_place_and_change_nothing() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let created: Value = create_budi(&instance, &session).await.json();
    let path = format!(
        "/v1/candidate-records/{}",
        created["id"].as_str().expect("an identifier")
    );
    for (change, field) in [
        (
            json!({ "access_needs": needs(json!({ "breaks": true })), "pnp_document": magnified("2.0") }),
            "/access_needs",
        ),
        (
            json!({ "access_needs": needs(json!({ "more_time": { "kind": "multiplier", "multiplier": 0.5 } })) }),
            "/access_needs/more_time/multiplier",
        ),
        (
            json!({ "access_needs": needs(json!({ "active": [{ "support": "text-appearance" }] })) }),
            "/access_needs/active/0/font_size",
        ),
        (
            json!({ "access_needs": needs(json!({ "active": [{ "support": "captions" }], "offered": [{ "support": "captions" }] })) }),
            "/access_needs/offered/0/support",
        ),
        (
            json!({ "access_needs": needs(json!({ "active": [{ "support": "spoken" }], "offered": [{ "support": "screen-reader" }] })) }),
            "/access_needs/offered/0/support",
        ),
        (
            json!({ "access_needs": needs(json!({ "active": [{ "support": "calculator-on-screen" }] })) }),
            "/access_needs/active/0/support",
        ),
        (
            json!({ "access_needs": { "breaks": true, "offered": null } }),
            "/access_needs/offered",
        ),
        (
            json!({ "access_needs": { "breaks": true, "interface_languages": vec!["id"; 21], "active": [], "offered": [] } }),
            "/access_needs/interface_languages",
        ),
    ] {
        let refused = instance.patch(&path, &session, &change).await;
        assert_eq!(
            refused.status(),
            StatusCode::UNPROCESSABLE_ENTITY,
            "{change}"
        );
        assert_eq!(refused.json::<Value>()["errors"][0]["field"], field);
    }
    assert_eq!(
        instance.read(&path, &session).await["pnp_document"],
        Value::Null
    );
}

/// platform/candidates#Additional testing time that adds none
#[tokio::test]
async fn a_pnp_document_whose_additional_time_adds_none_is_refused() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    for (time, element) in [
        ("<time-multiplier>0.5</time-multiplier>", "time-multiplier"),
        ("<fixed-minutes>-5</fixed-minutes>", "fixed-minutes"),
    ] {
        let document = magnified("2.0").replace(
            "<magnification>",
            &format!("<additional-testing-time>{time}</additional-testing-time><magnification>"),
        );

        let refused = instance.post("/v1/candidate-records", &session, &json!({ "name": "Budi Santoso", "reference": "2027-0042", "pnp_document": document }))
            .await;

        assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY, "{time}");
        let problem: Value = refused.json();
        assert_eq!(problem["errors"][0]["field"], "/pnp_document", "{problem}");
        assert!(refused.text().contains(element), "{problem}");
    }
}

#[tokio::test]
async fn a_pnp_document_longer_than_64_kib_is_refused_naming_the_member() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let long = format!("{}<!--{}-->", magnified("2.0"), "a".repeat(65_536));

    let refused = instance
        .post(
            "/v1/candidate-records",
            &session,
            &json!({ "name": "Budi Santoso", "reference": "2027-0042", "pnp_document": long }),
        )
        .await;

    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        refused.json::<Value>()["errors"][0]["field"],
        "/pnp_document"
    );
}

/// An instance with an examination of two entries, the first in Lab 2 and
/// the second in Lab 3, with the sessions of an administrator and of an
/// invigilator assigned to Lab 2 alone.
async fn two_rooms() -> (Instance, String, String) {
    let (instance, organization, examination, entries) = published_entries(KERNEL, 2).await;
    let administrator = instance
        .staff_session(organization, "rina@example.org", &[Role::Administrator])
        .await;
    let sari = instance
        .staff_session(organization, "sari@example.org", &[Role::Invigilator])
        .await;
    for ((entry, _), room) in entries.iter().zip(["Lab 2", "Lab 3"]) {
        let path = format!("/v1/examinations/{examination}/entries/{entry}");
        let given = instance
            .patch(&path, &administrator, &json!({ "room": room }))
            .await;
        assert_eq!(given.status(), StatusCode::OK, "{}", given.text());
    }
    let member = staff_member_id(&instance, "sari@example.org").await;
    let assigned = instance
        .patch(
            &format!("/v1/staff-members/{member}"),
            &administrator,
            &json!({ "assignments": [{ "examination": examination, "room": "Lab 2" }] }),
        )
        .await;
    assert_eq!(assigned.status(), StatusCode::OK, "{}", assigned.text());
    (instance, administrator, sari)
}

/// An import changes the groups of a candidate record, and tells of a name it
/// does not have, which `specs/platform/assignments` "Operations within the
/// assignments" bounds.
#[tokio::test]
async fn an_import_by_a_room_s_invigilator_changes_no_candidate_record_of_another_room() {
    let (instance, administrator, sari) = two_rooms().await;
    let import = |session: &str, row: &str| {
        instance
            .with_session(Method::POST, "/v1/candidate-records/import", session)
            .header(reqwest::header::CONTENT_TYPE, "text/csv")
            .body(format!("reference,name,groups\r\n{row}\r\n"))
            .send_checked()
    };
    let grouped = import(&administrator, "2027-0043,Budi Santoso,Year 12").await;
    assert_eq!(grouped.status(), StatusCode::OK, "{}", grouped.text());
    let records = async || instance.read("/v1/candidate-records", &administrator).await;
    let before = records().await;

    for row in ["2027-0043,Budi S.,Year 12", "2027-0043,Budi Santoso,"] {
        let refused = import(&sari, row).await;
        assert_eq!(refused.status(), StatusCode::FORBIDDEN, "{row}");
        assert_eq!(refused.json::<Value>()["code"], "not_assigned");
    }

    assert_eq!(records().await, before);
    let accepted = import(&sari, "2027-0042,Budi Santoso,Year 12").await;
    assert_eq!(accepted.status(), StatusCode::OK, "{}", accepted.text());
}
