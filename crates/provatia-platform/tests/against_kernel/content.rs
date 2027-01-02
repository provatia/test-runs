//! The item bank: packages imported through the kernel, refused with its
//! diagnostics, and the content listed, read, and described, by a staff
//! member whose roles give the scope.

use std::fmt::Write as _;
use std::time::Duration;

use provatia_kernel_client::{ImportQuery, ItemId};
use provatia_kernel_testing::recording::RecordingProxy;
use provatia_platform::access::Role;
use provatia_platform::content::deletion::lock_test;
use provatia_platform::database::organization_transaction;
use provatia_platform::id::{ExaminationId, OrganizationId};
use reqwest::header::CONTENT_TYPE;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use uuid::Uuid;

use crate::blind_marking::spoken_package;
use crate::instance::{Answer, Instance, PUBLIC_URL, SendChecked, wait_for_locks};
use crate::questions::created;
use crate::support::questions_of_each_kind::marked_kinds;
use crate::support::{
    Published, Unserved, examination_members, import_package, kernel, numbered_package,
    open_window, package_of, refuse_the_overtaken, signed_in, signed_in_to, timed_package,
    with_test_parts, within, work_due,
};

/// The answer to an import of the planets package with `session`.
async fn import_planets(instance: &Instance, session: &str) -> Answer {
    import_package(
        instance,
        session,
        &provatia_service_testing::content::files(),
    )
    .await
}

/// The answer to a deletion of the content object `content` with
/// `session`.
async fn delete(instance: &Instance, session: &str, content: &str) -> Answer {
    instance
        .delete(&format!("/v1/content/{content}"), session)
        .await
}

/// The answer to an export of `body` with `session`.
async fn export(instance: &Instance, session: &str, body: &Value) -> Answer {
    instance.post("/v1/exports", session, body).await
}

/// The number of audit records of `action`, and of events of `kind`.
async fn recorded(instance: &Instance, action: &str, kind: &str) -> (i64, i64) {
    let records: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_records WHERE action = $1")
        .bind(action)
        .fetch_one(&instance.database.pool)
        .await
        .expect("the audit records");
    let events: i64 = sqlx::query_scalar("SELECT count(*) FROM events WHERE type = $1")
        .bind(kind)
        .fetch_one(&instance.database.pool)
        .await
        .expect("the events");
    (records, events)
}

/// The identifiers of the content objects of `kind` the item bank lists.
async fn listed(instance: &Instance, session: &str, kind: &str) -> Vec<String> {
    instance
        .read(&format!("/v1/content?kind={kind}"), session)
        .await["data"]
        .as_array()
        .expect("a page of content")
        .iter()
        .map(|content| content["id"].as_str().expect("an identifier").to_owned())
        .collect()
}

/// platform/item-bank#Package of three items and a test
#[tokio::test]
async fn the_planets_package_is_imported_and_its_test_listed() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;

    let imported = import_planets(&instance, &session).await;
    assert_eq!(imported.status(), StatusCode::CREATED);
    let imported: Value = imported.json();
    let content = imported["content"]
        .as_array()
        .expect("the content imported");
    let kinds: Vec<&str> = content
        .iter()
        .map(|content| content["kind"].as_str().expect("a kind"))
        .collect();
    assert_eq!(kinds, ["test", "item", "item", "item"]);
    let identifiers: Vec<&str> = content
        .iter()
        .map(|content| {
            content["qti_identifier"]
                .as_str()
                .expect("a QTI identifier")
        })
        .collect();
    assert_eq!(
        identifiers,
        ["planets", "red-planet", "largest-planet", "morning-star"]
    );
    assert!(
        content
            .iter()
            .all(|content| content["version"] == 1 && content["title"].is_string()),
        "{imported}"
    );

    let tests: Value = instance.get("/v1/content?kind=test", &session).await.json();
    let listed = tests["data"].as_array().expect("a page of tests");
    assert_eq!(listed.len(), 1, "{tests}");
    assert_eq!(listed[0]["qti_identifier"], "planets");
    assert_eq!(listed[0]["id"], content[0]["id"]);

    assert_eq!(
        recorded(&instance, "content.import", "content.versioned").await,
        (1, 4)
    );
}

/// The answer to an import, with `session` and the idempotency key `key`,
/// of the package of `files`.
async fn import_once(
    instance: &Instance,
    session: &str,
    key: &str,
    files: &[(String, Vec<u8>)],
) -> Answer {
    instance
        .with_session(Method::POST, "/v1/packages?new_versions=true", session)
        .header(CONTENT_TYPE, "application/zip")
        .header("Idempotency-Key", key)
        .body(provatia_service_testing::content::archive(files))
        .send_checked()
        .await
}

#[tokio::test]
async fn an_import_repeated_with_its_key_answers_the_first_and_another_package_is_refused() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let planets = provatia_service_testing::content::files();

    let first = import_once(&instance, &session, "import-1", &planets).await;
    let records = recorded(&instance, "content.import", "content.versioned").await;
    let repeated = import_once(&instance, &session, "import-1", &planets).await;
    let other = import_once(
        &instance,
        &session,
        "import-1",
        &provatia_service_testing::content::package_files("examination"),
    )
    .await;

    assert_eq!(first.status(), StatusCode::CREATED);
    assert_eq!(repeated.status(), StatusCode::CREATED);
    assert_eq!(repeated.json::<Value>(), first.json::<Value>());
    assert_eq!(
        recorded(&instance, "content.import", "content.versioned").await,
        records,
        "a repeat records nothing"
    );
    assert_eq!(other.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(other.json::<Value>()["code"], "idempotency_key_reused");
}

/// The number, whether it was unchanged, and the version brought back of each
/// content object that the import of `files` answers with.
async fn numbered(
    instance: &Instance,
    session: &str,
    files: &[(String, Vec<u8>)],
) -> Vec<(u64, bool, Option<u64>)> {
    let imported = import_package(instance, session, files).await;
    assert_eq!(
        imported.status(),
        StatusCode::CREATED,
        "{}",
        imported.text()
    );
    imported.json::<Value>()["content"]
        .as_array()
        .expect("the content imported")
        .iter()
        .map(|content| {
            (
                content["version"].as_u64().expect("a version"),
                content["unchanged"].as_bool().expect("a truth value"),
                content["restored_version"].as_u64(),
            )
        })
        .collect()
}

/// platform/item-bank#Package with one changed question
#[tokio::test]
async fn an_import_tells_what_was_here_and_what_it_brought_back() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let planets = provatia_service_testing::content::files();
    let revised = provatia_service_testing::content::edited(
        "items/item-2.xml",
        "title=",
        r#"data-revised="1" title="#,
    );
    let mut imported = Vec::new();
    for package in [&planets, &revised, &revised, &planets] {
        imported.push(numbered(&instance, &session, package).await);
    }

    // The test, and its three items.
    let new = |version| (version, false, None);
    let here = |version| (version, true, None);
    let back = |version| (version, false, Some(1));
    assert_eq!(
        imported,
        [
            [new(1), new(1), new(1), new(1)],
            [new(2), here(1), new(2), here(1)],
            [here(2), here(1), here(2), here(1)],
            [new(3), here(1), back(3), here(1)],
        ]
    );
    assert_eq!(
        recorded(&instance, "content.import", "content.versioned").await,
        (4, 8),
        "an event for each version stored"
    );
}

/// platform/item-bank#Package of 129 MiB
#[tokio::test]
async fn a_package_longer_than_128_mib_is_refused_as_too_large() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;

    // The longer is still being sent when it is refused, and its answer
    // reaches a client that goes on sending.
    for mebibytes in [129, 255] {
        let refused = instance
            .with_session(Method::POST, "/v1/packages", &session)
            .header(CONTENT_TYPE, "application/zip")
            .body(vec![0; mebibytes * 1024 * 1024])
            .send_checked()
            .await;

        assert_eq!(refused.status(), StatusCode::PAYLOAD_TOO_LARGE);
        assert_eq!(refused.json::<Value>()["code"], "body_too_large");
    }
}

/// platform/item-bank#Item with an undeclared response
#[tokio::test]
async fn a_package_with_an_undeclared_response_is_refused_at_the_interaction() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let files = provatia_service_testing::content::edited(
        "items/item-2.xml",
        r#"<qti-choice-interaction response-identifier="RESPONSE""#,
        r#"<qti-choice-interaction response-identifier="RESPONSE_2""#,
    );

    let refused = import_package(&instance, &session, &files).await;

    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let problem: Value = refused.json();
    assert_eq!(problem["code"], "invalid_content", "{problem}");
    let errors = problem["errors"].as_array().expect("the diagnostics");
    assert!(
        errors
            .iter()
            .any(|error| error["file"] == "items/item-2.xml"
                && error["line"] == 14
                && error["column"] == 7
                && error["detail"]
                    .as_str()
                    .is_some_and(|detail| detail.contains("RESPONSE_2"))),
        "{problem}"
    );
    let content = instance.read("/v1/content", &session).await;
    assert_eq!(content["data"], json!([]), "the item bank is unchanged");
}

/// platform/item-bank#Items whose score is never set
#[tokio::test]
async fn a_package_is_refused_for_each_rule_that_never_sets_the_score() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let template = r#"<qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct.xml"/>"#;
    let counted = r#"<qti-response-processing><qti-set-outcome-value identifier="SCORE"><qti-container-size><qti-variable identifier="RESPONSE"/></qti-container-size></qti-set-outcome-value></qti-response-processing>"#;
    let mut files = provatia_service_testing::content::files();
    for (path, bytes) in &mut files {
        if path.starts_with("items/") {
            let item = std::str::from_utf8(bytes).expect("an item is text");
            *bytes = item.replace(template, counted).into_bytes();
        }
    }

    let refused = import_package(&instance, &session, &files).await;

    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let told = |file, line| {
        json!({
            "file": file,
            "line": line,
            "column": 28,
            "detail": "qti-set-outcome-value gives SCORE a value of type single integer, and SCORE is of type single float; write it with base-type=\"float\", or put qti-integer-to-float around it",
        })
    };
    assert_eq!(
        refused.json::<Value>()["errors"],
        json!([
            told("items/item-1.xml", 23),
            told("items/item-2.xml", 22),
            told("items/item-3.xml", 22),
        ])
    );
    let content = instance.read("/v1/content", &session).await;
    assert_eq!(content["data"], json!([]), "the item bank is unchanged");
}

/// platform/item-bank#Questions of two sellers
/// platform/item-bank#Prefix that no identifier begins with
#[tokio::test]
async fn questions_of_another_seller_are_stored_beside_those_with_their_identifiers() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let holding = |title: &str| {
        let item = format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="q1" title="{title}" time-dependent="false"><qti-item-body><p>{title}</p></qti-item-body></qti-assessment-item>"#
        );
        package_of("trial", &[("q1.xml".to_owned(), item)])
    };
    let import = async |query: &str, title: &str| {
        let path = format!("/v1/packages{query}");
        let request = instance.with_session(Method::POST, &path, &session);
        let request = request.header(CONTENT_TYPE, "application/zip");
        let package = provatia_service_testing::content::archive(&holding(title));
        request.body(package).send_checked().await
    };
    assert_eq!(import("", "Red planet").await.status(), StatusCode::CREATED);
    let held = instance.read("/v1/content", &session).await;

    let refused = import("", "First king").await;
    assert_eq!(refused.status(), StatusCode::CONFLICT, "{}", refused.text());
    let refused: Value = refused.json();
    assert_eq!(refused["code"], "qti_identifier_in_use");
    let named = &refused["identifiers_in_use"]["documents"];
    assert_eq!(
        named[0]["file"], "test.xml",
        "the test, and then its question"
    );
    let titles = [&named[1]["title"], &named[1]["content_title"]];
    assert_eq!(titles, ["First king", "Red planet"]);
    assert_eq!(named[1]["version"], 1);
    let refused = import("?identifier_prefix=2nd-", "First king").await;
    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let refused: Value = refused.json();
    assert_eq!(refused["errors"][0]["field"], "identifier_prefix");
    assert_eq!(instance.read("/v1/content", &session).await, held);

    let apart = import("?identifier_prefix=kings-", "First king").await;
    assert_eq!(apart.status(), StatusCode::CREATED, "{}", apart.text());
    let items = instance.read("/v1/content?kind=item", &session).await;
    let items = items["data"].as_array().expect("a page of questions");
    let items: Vec<_> = (items.iter())
        .map(|item| json!([item["qti_identifier"], item["title"], item["version"]]))
        .collect();
    let expected = [
        json!(["kings-q1", "First king", 1]),
        json!(["q1", "Red planet", 1]),
    ];
    assert_eq!(items, expected);
}

/// platform/item-bank#Tests only
#[tokio::test]
async fn content_of_the_kind_test_lists_the_tests_with_their_versions() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    for (test, items) in [("first", 1..=15), ("second", 16..=30)] {
        let imported = import_package(&instance, &session, &numbered_package(test, items)).await;
        assert_eq!(
            imported.status(),
            StatusCode::CREATED,
            "{}",
            imported.text()
        );
    }
    let second = provatia_service_testing::content::revised(numbered_package("second", 16..=30));
    let revised = import_package(&instance, &session, &second).await;
    assert_eq!(revised.status(), StatusCode::CREATED, "{}", revised.text());

    let tests = instance.read("/v1/content?kind=test", &session).await;
    let items = instance.read("/v1/content?kind=item", &session).await;

    let listed: Vec<(&str, &str, u64)> = tests["data"]
        .as_array()
        .expect("a page of tests")
        .iter()
        .map(|test| {
            (
                test["kind"].as_str().expect("a kind"),
                test["qti_identifier"].as_str().expect("a QTI identifier"),
                test["version"].as_u64().expect("a version"),
            )
        })
        .collect();
    assert_eq!(listed, [("test", "second", 2), ("test", "first", 1)]);
    assert_eq!(items["data"].as_array().map(Vec::len), Some(30));
}

/// platform/item-bank#Content object by its identifier
#[tokio::test]
async fn a_content_object_is_read_by_its_identifier_as_the_list_shows_it() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let first = numbered_package("first", 1..=3);
    let revised = provatia_service_testing::content::revised(first.clone());
    for package in [&first, &revised] {
        let imported = import_package(&instance, &session, package).await;
        assert_eq!(
            imported.status(),
            StatusCode::CREATED,
            "{}",
            imported.text()
        );
    }
    let page = instance.read("/v1/content", &session).await;
    let listed = page["data"].as_array().expect("a page of content");
    assert_eq!(listed.len(), 4, "{page}");
    let first = instance.read("/v1/content?limit=3", &session).await;
    assert_eq!(first["data"].as_array(), Some(&listed[..3].to_vec()));
    let cursor = first["next_cursor"].as_str().expect("another page");
    let last = instance
        .read(&format!("/v1/content?cursor={cursor}"), &session)
        .await;
    assert_eq!(last["data"].as_array(), Some(&listed[3..].to_vec()));

    for content in listed {
        let id = content["id"].as_str().expect("an identifier");
        let found = instance.read(&format!("/v1/content/{id}"), &session).await;
        let mut shown = content.clone();
        // What a kind of question is found by, which the list alone gives.
        let shown_members = shown.as_object_mut().expect("a content object");
        shown_members.remove("question_kinds");
        assert_eq!(found, shown);
        assert_eq!(found["version"], 2, "{found}");
    }
    for missing in [
        "itm_01m92q79rwft48nwwxbdjt2j29",
        "dlv_01m92q79rwft48nwwxbdjt2j29",
    ] {
        let refused = instance
            .get(&format!("/v1/content/{missing}"), &session)
            .await;
        assert_eq!(refused.status(), StatusCode::NOT_FOUND, "{missing}");
        assert_eq!(refused.json::<Value>()["code"], "not_found", "{missing}");
    }
}

/// platform/item-bank#Essay item
#[tokio::test]
async fn an_essay_items_description_lists_its_score_as_scored_by_a_person() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let files = provatia_service_testing::content::package_files("examination");
    let imported = import_package(&instance, &session, &files).await;
    assert_eq!(
        imported.status(),
        StatusCode::CREATED,
        "{}",
        imported.text()
    );
    let items = instance
        .read("/v1/content?kind=item&title=es%C2%ADsay", &session)
        .await;
    let essay = items["data"][0]["id"].as_str().expect("the essay");

    let document = instance
        .get(&format!("/v1/content/{essay}/versions/1"), &session)
        .await;
    let description = instance
        .read(
            &format!("/v1/content/{essay}/versions/1/description"),
            &session,
        )
        .await;

    assert_eq!(document.status(), StatusCode::OK);
    assert_eq!(document.content_type(), "application/xml");
    assert_eq!(
        document.text().as_bytes(),
        files
            .iter()
            .find(|(path, _)| path == "items/essay.xml")
            .map(|(_, bytes)| bytes.as_slice())
            .expect("the package holds the essay")
    );
    assert_eq!(description["title"], "Red planet, essay");
    assert_eq!(
        description["outcomes"],
        json!([{ "identifier": "SCORE", "minimum": 0.0, "maximum": 5.0, "external_scored": "human" }])
    );
    assert_eq!(description["question_kinds"], json!(["essay"]));
}

/// platform/item-bank#Package with a key that names no option
/// platform/item-bank#Question with a calculator
/// platform/item-bank#Grades of an imported question from the lowest bound up
/// platform/item-bank#Imported question with an exact spelling after any
#[tokio::test]
async fn an_import_and_a_description_say_what_will_not_work_in_a_question() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let item = |identifier: &str, key: &str, materials: &str| {
        format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="{identifier}" title="{identifier}" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"><qti-correct-response><qti-value>{key}</qti-value></qti-correct-response></qti-response-declaration>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>{materials}
  <qti-item-body><qti-choice-interaction response-identifier="RESPONSE" max-choices="1"><qti-simple-choice identifier="A">Mars</qti-simple-choice><qti-simple-choice identifier="B">Venus</qti-simple-choice></qti-choice-interaction></qti-item-body>
  <qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct.xml"/>
</qti-assessment-item>"#
        )
    };
    let grades = r#"<qti-outcome-declaration identifier="GRADE" cardinality="single" base-type="identifier"><qti-interpolation-table><qti-interpolation-table-entry source-value="0" target-value="C"/><qti-interpolation-table-entry source-value="50" target-value="A"/></qti-interpolation-table></qti-outcome-declaration>"#;
    let typed = r#"<qti-response-declaration identifier="TYPED" cardinality="single" base-type="string"><qti-mapping><qti-map-entry map-key="York" mapped-value="0.5"/><qti-map-entry map-key="York" mapped-value="1" case-sensitive="true"/></qti-mapping></qti-response-declaration>"#;
    let calculator = "<qti-companion-materials-info><qti-calculator><qti-calculator-type>scientific</qti-calculator-type><qti-description>A scientific calculator</qti-description></qti-calculator></qti-companion-materials-info>";
    let files = package_of(
        "faults",
        &[
            (
                "q1.xml".to_owned(),
                item("q1", "A", &[grades, calculator].concat()).replacen(
                    "  <qti-outcome-declaration",
                    &format!("  {typed}\n  <qti-outcome-declaration"),
                    1,
                ),
            ),
            ("q2.xml".to_owned(), item("q2", "C", "")),
            (
                "q3.xml".to_owned(),
                item("q3", "A</qti-value><qti-value>B", "").replace(
                    r#"cardinality="single" base-type="identifier""#,
                    r#"cardinality="multiple" base-type="identifier""#,
                ),
            ),
        ],
    );
    let imported = import_package(&instance, &session, &files).await;
    assert_eq!(
        imported.status(),
        StatusCode::CREATED,
        "{}",
        imported.text()
    );
    let imported = imported.json::<Value>();
    let said: Vec<_> = imported["content"]
        .as_array()
        .expect("the import lists its content")
        .iter()
        .map(|item| {
            (
                item["qti_identifier"].as_str().expect("an identifier"),
                item.get("key_fault").and_then(Value::as_str),
                &item["companion_materials"],
            )
        })
        .collect();
    assert_eq!(
        said,
        [
            ("faults", None, &json!([])),
            ("q1", None, &json!(["calculator"])),
            ("q2", Some("scores_nobody"), &json!([])),
            ("q3", Some("scores_nobody"), &json!([])),
        ]
    );
    let description = |at: usize| {
        let item = imported["content"][at]["id"].as_str().expect("an item");
        let path = format!("/v1/content/{item}/versions/1/description");
        let (instance, session) = (&instance, &session);
        async move { instance.read(&path, session).await }
    };
    let calculating = description(1).await;
    assert_eq!(
        calculating["outcomes"],
        json!([{ "identifier": "SCORE" }, { "identifier": "GRADE", "unreached_entries": ["50"] }])
    );
    assert_eq!(
        calculating["hidden_entries"],
        json!([{ "variable": "TYPED", "keys": ["York"] }])
    );
    assert_eq!(
        (
            calculating.get("key_fault"),
            &calculating["companion_materials"]
        ),
        (
            None,
            &json!([{ "kind": "calculator", "title": "A scientific calculator" }])
        )
    );
    let keyless = description(2).await;
    assert_eq!(keyless["key_fault"], "scores_nobody");
    assert_eq!(
        keyless["unmatched_keys"],
        json!([{ "variable": "RESPONSE", "values": ["C"], "options": ["A", "B"], "line": 2, "column": 3 }])
    );
    let too_many = description(3).await;
    assert_eq!(
        too_many["unmatched_keys"],
        json!([{ "variable": "RESPONSE", "values": [], "most": 1, "options": ["A", "B"], "line": 2, "column": 3 }])
    );
}

/// platform/item-bank#Test with an item written for another system
#[tokio::test]
async fn a_description_names_each_element_left_to_a_vendor_and_where_it_is() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let item = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="map" title="Map" adaptive="false" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>
  <qti-item-body>
    <qti-custom-interaction response-identifier="RESPONSE"/>
  </qti-item-body>
</qti-assessment-item>"#;
    let files = package_of("maps", &[("map.xml".to_owned(), item.to_owned())]);
    let imported = import_package(&instance, &session, &files).await;
    let imported = imported.json::<Value>();
    let extensions_of = async |kind: &str| {
        let content = imported["content"]
            .as_array()
            .expect("the content imported");
        let of_kind = content.iter().find(|content| content["kind"] == kind);
        let id = of_kind.expect("the package holds one")["id"].as_str();
        let path = format!(
            "/v1/content/{}/versions/1/description",
            id.expect("an identifier")
        );
        instance.read(&path, &session).await["vendor_extensions"].clone()
    };

    assert_eq!(
        extensions_of("item").await,
        json!([{ "kind": "qti-custom-interaction", "line": 4, "column": 5 }])
    );
    assert_eq!(
        extensions_of("test").await,
        json!([{ "kind": "qti-custom-interaction", "title": "Map", "line": 4, "column": 5 }])
    );
}

/// platform/item-bank#Structure returned
#[tokio::test]
async fn an_imported_tests_description_gives_its_test_parts_and_sections() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let section = |identifier: &str, numbers: std::ops::RangeInclusive<u32>| {
        let references = numbers.fold(String::new(), |mut references, number| {
            let _ = write!(
                references,
                r#"<qti-assessment-item-ref identifier="I{number}" href="items/q{number}.xml"/>"#
            );
            references
        });
        format!(
            r#"<qti-assessment-section identifier="{identifier}" title="{identifier}" visible="true">{references}</qti-assessment-section>"#
        )
    };
    let part = format!(
        r#"<qti-test-part identifier="SKD" navigation-mode="nonlinear" submission-mode="individual"><qti-time-limits max-time="6000"/>{}{}{}</qti-test-part>"#,
        section("TWK", 1..=30),
        section("TIU", 31..=65),
        section("TKP", 66..=110),
    );
    let files = with_test_parts(&numbered_package("skd", 1..=110), &part);
    let imported = import_package(&instance, &session, &files).await;
    assert_eq!(
        imported.status(),
        StatusCode::CREATED,
        "{}",
        imported.text()
    );
    let test = imported.json::<Value>()["content"]
        .as_array()
        .expect("the content imported")
        .iter()
        .find(|content| content["kind"] == "test")
        .expect("the package holds a test")["id"]
        .clone();
    let test = test.as_str().expect("an identifier");
    let description = instance
        .read(
            &format!("/v1/content/{test}/versions/1/description"),
            &session,
        )
        .await;
    let section = |identifier: &str, questions: u32| {
        json!({
            "depth": 0,
            "identifier": identifier,
            "title": identifier,
            "time_limits": {},
            "questions": questions,
            "questions_given": questions,
        })
    };
    assert_eq!(
        description["structure"],
        json!({
            "time_limits": {},
            "parts": [{
                "identifier": "SKD",
                "title": "TWK, TIU, TKP",
                "navigation_mode": "nonlinear",
                "submission_mode": "individual",
                "time_limits": { "maximum_seconds": 6000.0 },
                "questions": 110,
                "questions_given": 110,
                "sections": [section("TWK", 30), section("TIU", 35), section("TKP", 45)],
            }],
        })
    );
}

/// platform/item-bank#Item with a portable custom interaction
#[tokio::test]
async fn an_item_with_a_portable_custom_interaction_asks_a_question_of_another_kind() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let imported = import_package(
        &instance,
        &session,
        &provatia_service_testing::content::package_files("portable"),
    )
    .await;
    assert_eq!(
        imported.status(),
        StatusCode::CREATED,
        "{}",
        imported.text()
    );
    let items = instance
        .read("/v1/content?kind=item&title=moon", &session)
        .await;
    let moon = items["data"][0]["id"].as_str().expect("the item");

    let description = instance
        .read(
            &format!("/v1/content/{moon}/versions/1/description"),
            &session,
        )
        .await;

    assert_eq!(description["question_kinds"], json!(["other"]));
}

#[tokio::test]
async fn a_version_the_item_bank_does_not_hold_is_not_found() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let imported: Value = import_planets(&instance, &session).await.json();
    let test = imported["content"][0]["id"].as_str().expect("the test");

    for path in [
        format!("/v1/content/{test}/versions/2"),
        format!("/v1/content/{test}/versions/0/description"),
        format!("/v1/content/{test}/versions/one"),
        "/v1/content/dlv_01m92q79rwft48nwwxbdjt2j29/versions/1".to_owned(),
        "/v1/content/itm_01m92q79rwft48nwwxbdjt2j29/versions/1/description".to_owned(),
    ] {
        let answer = instance.get(&path, &session).await;
        assert_eq!(
            (answer.status(), answer.json::<Value>()["code"].clone()),
            (StatusCode::NOT_FOUND, json!("not_found")),
            "{path}"
        );
    }
}

/// platform/item-bank#Item created by another client
#[tokio::test]
async fn content_another_client_of_the_tenant_imported_is_in_the_item_bank() {
    let (instance, session, credential) = signed_in(&[Role::Author]).await;

    kernel(&credential)
        .import_package(
            provatia_service_testing::content::archive(&provatia_service_testing::content::files()),
            &ImportQuery::default(),
            "another-client-1",
        )
        .await
        .expect("the kernel imports the package");
    let items = instance.read("/v1/content?kind=item", &session).await;

    let identifiers: Vec<&str> = items["data"]
        .as_array()
        .expect("a page of items")
        .iter()
        .map(|item| item["qti_identifier"].as_str().expect("a QTI identifier"))
        .collect();
    assert_eq!(
        identifiers,
        ["morning-star", "largest-planet", "red-planet"]
    );
}

/// platform/item-bank#Export of a test version
/// platform/audit#Content package exported
#[tokio::test]
async fn an_exported_test_version_imported_elsewhere_creates_the_test_and_its_items() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let imported: Value = import_planets(&instance, &session).await.json();
    let test = imported["content"][0]["id"].as_str().expect("the test");
    let author = instance.read("/v1/me", &session).await;
    let (elsewhere, elsewhere_session, _) = signed_in(&[Role::Author]).await;

    let exported = export(
        &instance,
        &session,
        &json!({ "test": test, "test_version": 1 }),
    )
    .await;
    let refused = export(
        &instance,
        &session,
        &json!({ "test": test, "test_version": 2 }),
    )
    .await;
    let reimported = elsewhere
        .with_session(Method::POST, "/v1/packages", &elsewhere_session)
        .header(CONTENT_TYPE, "application/zip")
        .body(exported.body().to_vec())
        .send_checked()
        .await;

    assert_eq!(exported.status(), StatusCode::OK);
    assert_eq!(exported.content_type(), "application/zip");
    assert_eq!(
        reimported.status(),
        StatusCode::CREATED,
        "{}",
        reimported.text()
    );
    let created: Vec<(String, String)> = reimported.json::<Value>()["content"]
        .as_array()
        .expect("the content imported")
        .iter()
        .map(|content| {
            (
                content["kind"].as_str().expect("a kind").to_owned(),
                content["qti_identifier"]
                    .as_str()
                    .expect("a QTI identifier")
                    .to_owned(),
            )
        })
        .collect();
    assert_eq!(
        created,
        [
            ("test", "planets"),
            ("item", "red-planet"),
            ("item", "largest-planet"),
            ("item", "morning-star"),
        ]
        .map(|(kind, identifier)| (kind.to_owned(), identifier.to_owned()))
    );
    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        refused.json::<Value>()["errors"][0]["field"],
        "/test_version"
    );
    let records: Vec<(String, String)> = sqlx::query_as(
        "SELECT actor_id::text, resource FROM audit_records WHERE action = 'content.export'",
    )
    .fetch_all(&instance.database.pool)
    .await
    .expect("the audit records");
    let author = author["id"]
        .as_str()
        .expect("an identifier")
        .parse::<provatia_platform::id::StaffMemberId>()
        .expect("a staff member's identifier");
    assert_eq!(
        records,
        [(author.uuid().to_string(), format!("{test}/versions/1"))]
    );
}

/// platform/questions#Spoken questions of two origins exported
#[tokio::test]
async fn spoken_questions_with_different_modules_are_exported_in_one_package() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let imported = import_package(&instance, &session, &spoken_package()).await;
    assert_eq!(imported.status(), StatusCode::CREATED);
    let [_, spoken] = marked_kinds();
    created(&instance, &session, &spoken).await;
    let items: Vec<Value> = listed(&instance, &session, "item")
        .await
        .iter()
        .map(|item| json!({ "item": item, "version": 1 }))
        .collect();
    assert_eq!(items.len(), 2);

    let exported = export(&instance, &session, &json!({ "items": items })).await;

    assert_eq!(exported.status(), StatusCode::OK, "{}", exported.text());
    let (elsewhere, stranger, _) = signed_in(&[Role::Author]).await;
    let reimported = elsewhere
        .with_session(Method::POST, "/v1/packages", &stranger)
        .header(CONTENT_TYPE, "application/zip")
        .body(exported.body().to_vec())
        .send_checked()
        .await;
    assert_eq!(
        reimported.status(),
        StatusCode::CREATED,
        "{}",
        reimported.text()
    );
}

#[tokio::test]
async fn an_export_of_item_versions_records_each() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    import_planets(&instance, &session).await;
    let items = listed(&instance, &session, "item").await;

    let exported = export(
        &instance,
        &session,
        &json!({ "items": [{ "item": items[0], "version": 1 }, { "item": items[2], "version": 1 }] }),
    )
    .await;
    let mixed = export(
        &instance,
        &session,
        &json!({ "test": "tst_01m92px12yf8qvgv88322cfnjs", "test_version": 1, "items": [] }),
    )
    .await;

    assert_eq!(exported.status(), StatusCode::OK);
    assert_eq!(mixed.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let resources: Vec<String> = sqlx::query_scalar(
        "SELECT resource FROM audit_records WHERE action = 'content.export' ORDER BY recorded_at",
    )
    .fetch_all(&instance.database.pool)
    .await
    .expect("the audit records");
    assert_eq!(
        resources,
        [
            format!("{}/versions/1", items[0]),
            format!("{}/versions/1", items[2])
        ]
    );
}

/// platform/item-bank#Item of a published examination
#[tokio::test]
async fn an_item_of_a_published_examinations_test_is_refused_naming_the_test() {
    let published = Published::with_entries(1).await;
    let (instance, session) = (&published.instance, &published.session);
    let items = listed(instance, session, "item").await;
    let test = &instance
        .get("/v1/content?kind=test", session)
        .await
        .json::<Value>()["data"][0];

    let refused = delete(instance, session, &items[0]).await;

    assert_eq!(refused.status(), StatusCode::CONFLICT);
    let problem: Value = refused.json();
    assert_eq!(problem["code"], "content_in_use", "{problem}");
    assert_eq!(
        problem["referenced_by"],
        json!({
            "examinations": 0,
            "test_versions": [{ "test": test["id"], "title": test["title"], "version": 1 }],
            "content": [],
            "deliveries": [],
        })
    );
    assert_eq!(
        recorded(instance, "content.delete", "content.deleted").await,
        (0, 0)
    );
    let asked: i64 = sqlx::query_scalar("SELECT count(*) FROM content_deletions")
        .fetch_one(&instance.database.pool)
        .await
        .expect("the deletions asked for");
    assert_eq!(asked, 0, "a refused deletion is settled");
}

/// platform/item-bank#Test that examinations offer
#[tokio::test]
async fn a_test_that_examinations_offer_is_refused_stating_how_many() {
    let published = Published::with_entries(1).await;
    let (instance, session) = (&published.instance, &published.session);
    let test = &instance
        .get("/v1/content?kind=test", session)
        .await
        .json::<Value>()["data"][0];
    let draft = instance
        .post(
            "/v1/examinations",
            session,
            &examination_members(test, &open_window()),
        )
        .await
        .json_with(StatusCode::CREATED);

    let refused = delete(instance, session, test["id"].as_str().expect("the test")).await;

    assert_eq!(refused.status(), StatusCode::CONFLICT);
    let title = draft["title"].as_str().expect("the title of the draft");
    assert!(!refused.text().contains(title), "{}", refused.text());
    let problem: Value = refused.json();
    assert_eq!(problem["code"], "content_in_use", "{problem}");
    assert_eq!(
        problem["referenced_by"],
        json!({ "examinations": 2, "test_versions": [], "content": [], "deliveries": [] })
    );
}

/// The change of a draft's test is held open in its transaction, as it
/// stands between its lock of the test and its commit, which no request can
/// be made to wait at; the deletion asked for meanwhile waits for it, and
/// then finds the draft.
///
/// platform/item-bank#Draft given a test as it is deleted
#[tokio::test]
async fn a_test_given_to_a_draft_as_it_is_deleted_is_refused() {
    let (instance, session, _) = signed_in(&[Role::Author, Role::Invigilator]).await;
    let imported: Value = import_planets(&instance, &session).await.json();
    let planets = imported["content"][0]["id"]
        .as_str()
        .expect("the test")
        .to_owned();
    let other: Value = import_package(&instance, &session, &numbered_package("other", 1..=1))
        .await
        .json();
    let other = other["content"]
        .as_array()
        .expect("the content")
        .iter()
        .find(|content| content["kind"] == "test")
        .expect("the other test")
        .clone();
    let draft = instance
        .post(
            "/v1/examinations",
            &session,
            &examination_members(&other, &open_window()),
        )
        .await
        .json_with(StatusCode::CREATED);
    let draft_id: ExaminationId = draft["id"]
        .as_str()
        .expect("the draft")
        .parse()
        .expect("an identifier");
    let organization: Uuid = sqlx::query_scalar("SELECT organization_id FROM organizations")
        .fetch_one(&instance.database.pool)
        .await
        .expect("the organisation");
    let mut changing =
        organization_transaction(&instance.database.pool, OrganizationId::from(organization))
            .await
            .expect("a transaction of the organisation");
    let pending = lock_test(&mut changing, planets.parse().expect("a test"))
        .await
        .expect("the test is locked");
    assert!(!pending, "no deletion of the test is asked for yet");
    sqlx::query("UPDATE examinations SET test_id = $1 WHERE examination_id = $2")
        .bind(&planets)
        .bind(draft_id.uuid())
        .execute(&mut *changing)
        .await
        .expect("the draft given the test");

    let deletion = tokio::spawn({
        let request =
            instance.with_session(Method::DELETE, &format!("/v1/content/{planets}"), &session);
        async move { request.send_checked().await }
    });
    wait_for_locks(&instance.database.pool, 1).await;
    changing.commit().await.expect("the change commits");
    let refused = deletion.await.expect("the deletion is answered");

    assert_eq!(refused.status(), StatusCode::CONFLICT);
    assert_eq!(refused.json::<Value>()["referenced_by"]["examinations"], 1);
}

/// A deletion whose answer the kernel has not given, which a test cannot
/// hold open through a request, is stored as the deletion stores it.
///
/// platform/item-bank#Draft given a test as it is deleted
#[tokio::test]
async fn an_examination_is_not_given_a_test_whose_deletion_is_asked_for() {
    let (instance, session, _) = signed_in(&[Role::Author, Role::Invigilator]).await;
    let imported: Value = import_planets(&instance, &session).await.json();
    let planets = imported["content"][0].clone();
    let other: Value = import_package(&instance, &session, &numbered_package("other", 1..=1))
        .await
        .json();
    let other = other["content"]
        .as_array()
        .expect("the content")
        .iter()
        .find(|content| content["kind"] == "test")
        .expect("the other test")
        .clone();
    let draft = instance
        .post(
            "/v1/examinations",
            &session,
            &examination_members(&other, &open_window()),
        )
        .await
        .json_with(StatusCode::CREATED);
    sqlx::query(
        "INSERT INTO content_deletions
           (organization_id, content_id, qti_identifier, actor, actor_id, asked_at)
         SELECT organization_id, $1, 'planets', 'staff_member', staff_member_id, now()
         FROM staff_members",
    )
    .bind(planets["id"].as_str().expect("the test"))
    .execute(&instance.database.pool)
    .await
    .expect("the deletion asked for");

    let created = instance
        .post(
            "/v1/examinations",
            &session,
            &examination_members(&planets, &open_window()),
        )
        .await;
    let changed = instance
        .patch(
            &format!(
                "/v1/examinations/{}",
                draft["id"].as_str().expect("the draft")
            ),
            &session,
            &json!({ "test": planets["id"], "test_version": planets["version"] }),
        )
        .await;

    for refused in [created, changed] {
        assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let problem: Value = refused.json();
        assert_eq!(problem["errors"][0]["field"], "/test", "{problem}");
    }
}

#[tokio::test]
async fn a_test_another_client_delivers_is_refused_naming_the_delivery() {
    let (instance, session, credential) = signed_in(&[Role::Author]).await;
    let imported: Value = import_planets(&instance, &session).await.json();
    let test = imported["content"][0]["id"].as_str().expect("the test");
    let delivery = kernel(&credential)
        .create_delivery(
            &provatia_kernel_client::CreateDelivery::of(
                &provatia_kernel_client::TestId::from(test.to_owned()),
                1,
            ),
            "another-client-delivery",
        )
        .await
        .expect("the kernel creates the delivery");

    let refused = delete(&instance, &session, test).await;

    assert_eq!(refused.status(), StatusCode::CONFLICT);
    assert_eq!(
        refused.json::<Value>()["referenced_by"],
        json!({
            "examinations": 0,
            "test_versions": [],
            "content": [],
            "deliveries": [delivery.id.as_str()],
        })
    );
}

/// platform/item-bank#Unreferenced item
#[tokio::test]
async fn an_item_no_test_references_is_deleted_and_no_longer_listed() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let imported = import_package(&instance, &session, &numbered_package("lonely", 1..=2)).await;
    assert_eq!(
        imported.status(),
        StatusCode::CREATED,
        "{}",
        imported.text()
    );
    let tests = listed(&instance, &session, "test").await;
    let items = listed(&instance, &session, "item").await;

    let referenced = delete(&instance, &session, &items[0]).await;
    let test = delete(&instance, &session, &tests[0]).await;
    let item = delete(&instance, &session, &items[0]).await;
    let again = delete(&instance, &session, &items[0]).await;

    assert_eq!(referenced.status(), StatusCode::CONFLICT);
    assert_eq!(
        (test.status(), item.status(), again.status()),
        (
            StatusCode::NO_CONTENT,
            StatusCode::NO_CONTENT,
            StatusCode::NOT_FOUND
        )
    );
    assert_eq!(
        listed(&instance, &session, "item").await,
        [items[1].clone()]
    );
    assert_eq!(
        recorded(&instance, "content.delete", "content.deleted").await,
        (2, 2)
    );
}

/// What the audit record and the event of the deletion of `content` hold.
async fn named(instance: &Instance, content: &str) -> (Value, Value) {
    sqlx::query_as(
        "SELECT (SELECT changes FROM audit_records
                 WHERE action = 'content.delete' AND resource = $1),
                (SELECT state FROM events
                 WHERE type = 'content.deleted' AND resource = $1)",
    )
    .bind(content)
    .fetch_one(&instance.database.pool)
    .await
    .expect("the record and the event")
}

/// platform/item-bank#Version stored since the content was read
/// platform/audit#Question deleted
#[tokio::test]
async fn content_is_deleted_with_the_versions_its_author_read_and_its_record_names_it() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let imported = import_package(&instance, &session, &timed_package(1..=1, 60)).await;
    assert_eq!(imported.status(), StatusCode::CREATED);
    let test = listed(&instance, &session, "test").await.remove(0);
    let path = format!("/v1/content/{test}");
    let deleted = async |tag: Option<String>| {
        instance
            .replace(
                (Method::DELETE, &path),
                &session,
                tag.as_deref(),
                &json!({}),
            )
            .await
    };
    let read = instance.tag_of(&path, &session).await;

    let stored = import_package(&instance, &session, &timed_package(1..=1, 90)).await;
    assert_eq!(stored.status(), StatusCode::CREATED);
    let refused = deleted(read).await;

    assert_eq!(refused.status(), StatusCode::PRECONDITION_FAILED);
    assert_eq!(refused.json::<Value>()["code"], "precondition_failed");
    let held: Value = instance.read(&path, &session).await;
    assert_eq!(held["version"], 2, "{held}");

    let tag = instance.tag_of(&path, &session).await;
    assert_eq!(deleted(tag).await.status(), StatusCode::NO_CONTENT);
    let (record, event) = named(&instance, &test).await;
    let identifier = &held["qti_identifier"];
    assert_eq!(
        record,
        json!([{ "field": "/qti_identifier", "before": identifier }])
    );
    assert_eq!(&event["qti_identifier"], identifier, "{event}");
}

/// The queue records a deletion whose answer was lost with who asked for it,
/// and drops one the kernel did not carry out, whose request was answered
/// with a failure: the content stays.
#[tokio::test]
async fn a_deletion_the_kernel_did_not_answer_is_recorded_when_it_took_effect_and_never_made() {
    let (instance, session, credential) = signed_in(&[Role::Author]).await;
    let imported = import_package(&instance, &session, &numbered_package("numbers", 1..=2)).await;
    assert_eq!(
        imported.status(),
        StatusCode::CREATED,
        "{}",
        imported.text()
    );
    let tests = listed(&instance, &session, "test").await;
    let items = listed(&instance, &session, "item").await;
    assert_eq!(
        delete(&instance, &session, &tests[0]).await.status(),
        StatusCode::NO_CONTENT
    );
    let author: Uuid = sqlx::query_scalar("SELECT staff_member_id FROM staff_members")
        .fetch_one(&instance.database.pool)
        .await
        .expect("the author");
    for item in &items {
        // A deletion asked for 2 minutes ago whose answer was lost, which
        // neither a request nor a test's time can bring.
        sqlx::query(
            "INSERT INTO content_deletions
               (organization_id, content_id, qti_identifier, actor, actor_id, asked_at)
             SELECT organization_id, $1, 'gone', 'staff_member', $2, now() - interval '2 minutes'
             FROM organizations",
        )
        .bind(item)
        .bind(author)
        .execute(&instance.database.pool)
        .await
        .expect("the deletion asked for");
    }
    kernel(&credential)
        .delete_content(&ItemId::from(items[0].clone()))
        .await
        .expect("the kernel deletes the first item");

    within(Duration::from_secs(60), || async {
        work_due(&instance, "content_deletions").await;
        let left: i64 = sqlx::query_scalar("SELECT count(*) FROM content_deletions")
            .fetch_one(&instance.database.pool)
            .await
            .expect("the deletions");
        left == 0
    })
    .await;

    assert_eq!(
        listed(&instance, &session, "item").await,
        [items[1].clone()]
    );
    let recorded: Vec<(String, Option<Uuid>)> = sqlx::query_as(
        "SELECT resource, actor_id FROM audit_records
         WHERE action = 'content.delete' ORDER BY resource",
    )
    .fetch_all(&instance.database.pool)
    .await
    .expect("the audit records");
    let mut deleted = [tests[0].clone(), items[0].clone()];
    deleted.sort();
    assert_eq!(recorded, deleted.map(|content| (content, Some(author))));
    let (record, event) = named(&instance, &items[0]).await;
    assert_eq!(record[0]["before"], "gone", "{record}");
    assert_eq!(event["qti_identifier"], "gone", "{event}");
}

#[tokio::test]
async fn a_deletion_is_recorded_though_one_it_overtakes_is_refused() {
    let proxy = RecordingProxy::start().await;
    let instance = Unserved::new(proxy.url().as_str()).await;
    let (instance, session, _) = signed_in_to(instance, &[Role::Author]).await;
    let imported = import_planets(&instance, &session).await;
    assert_eq!(imported.status(), StatusCode::CREATED);
    let test = listed(&instance, &session, "test").await.remove(0);

    refuse_the_overtaken(&proxy, &test, async || {
        delete(&instance, &session, &test).await
    })
    .await;

    assert_eq!(
        recorded(&instance, "content.delete", "content.deleted").await,
        (1, 1)
    );
}

/// The client leaves once the platform waits for the kernel's answer: a
/// request whose connection closes before the server has begun it is never
/// handled.
#[tokio::test]
async fn an_import_whose_client_left_is_carried_out_and_recorded() {
    let proxy = RecordingProxy::start().await;
    let instance = Unserved::new(proxy.url().as_str()).await;
    let (instance, session, _) = signed_in_to(instance, &[Role::Author]).await;
    let kernel_import = proxy.hold("/packages");
    let archive =
        provatia_service_testing::content::archive(&provatia_service_testing::content::files());
    let address = instance.url().socket_addrs(|| None).expect("an address")[0];
    let mut connection = TcpStream::connect(address).await.expect("a connection");
    let head = format!(
        "POST /v1/packages HTTP/1.1\r\nHost: {address}\r\nOrigin: {}\r\n\
         Cookie: __Host-provatia-staff-session={session}\r\n\
         Content-Type: application/zip\r\nContent-Length: {}\r\n\r\n",
        PUBLIC_URL.trim_end_matches('/'),
        archive.len()
    );
    connection
        .write_all(&[head.as_bytes(), &archive].concat())
        .await
        .expect("the request is sent");
    kernel_import.arrived().await;
    connection.shutdown().await.expect("the client leaves");
    // The server closes the connection once it sees the client gone.
    let mut answer = Vec::new();
    connection
        .read_to_end(&mut answer)
        .await
        .expect("the connection closes");
    assert!(answer.is_empty(), "{}", String::from_utf8_lossy(&answer));
    kernel_import.release();

    within(Duration::from_secs(30), || async {
        recorded(&instance, "content.import", "content.versioned").await == (1, 4)
    })
    .await;
}
