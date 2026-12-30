//! The statements that requests on content send, and the locks that an import
//! holds, for a package and a test of one document and of twenty, and the
//! rows that lists of content and changes of topics read.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use provatia_service_testing::LoggedStatement;
use reqwest::StatusCode;
use serde_json::json;

use crate::support::documents::{
    FRAGMENT_TYPE, ITEM_TYPE, SECTION_TYPE, STIMULUS_TYPE, TEMPLATE_TYPE, TEST_TYPE, half_credit,
    item, item_ref, moons, package, section, section_ref, stimulus, test, with_parts,
};
use crate::support::{
    CANDIDATE, CandidateAttempt, SCOPES, Tenant, TenantClient, assert_constant,
    hold_after_insertion, rows_passed_over, server_process, waiting_for,
};

/// The sizes compared: the number of section documents of a test.
const SIZES: [usize; 2] = [1, 20];

/// The choice item `identifier`, which presents the stimulus `number` of a
/// package of [`package_of`], includes its fragment `number`, is scored by
/// its template `number`, and also asks a portable custom interaction,
/// whose module its root holds.
fn item_with_parts(identifier: &str, number: usize) -> String {
    let presented = format!("../stimuli/{number}.xml");
    let item = item(identifier, "Red planet", Some(&presented))
        .replace(
            "<qti-outcome-declaration",
            r#"<qti-response-declaration identifier="GRAPH" cardinality="single" base-type="integer"/>
  <qti-outcome-declaration"#,
        )
        .replace(
            "</qti-item-body>",
            r#"<qti-portable-custom-interaction response-identifier="GRAPH" custom-interaction-type-identifier="urn:fdc:example.org:pci:graph" module="graph">
      <qti-interaction-modules><qti-interaction-module id="graph" primary-path="modules/graph"/></qti-interaction-modules>
      <qti-interaction-markup><div class="graph"/></qti-interaction-markup>
    </qti-portable-custom-interaction>
  </qti-item-body>"#,
        );
    with_parts(
        &item,
        &format!("../fragments/{number}.xml"),
        &format!("../rptemplates/{number}.xml"),
    )
}

/// References to the `size` section documents of a package of [`package_of`].
fn section_refs(size: usize) -> String {
    (1..=size)
        .map(|number| section_ref(&format!("D{number}"), &format!("sections/{number}.xml")))
        .collect()
}

/// The files of a package of the test `name` of `size` section documents,
/// each of one item of [`item_with_parts`], with as many assets.
fn package_of(name: &str, size: usize) -> Vec<(String, Vec<u8>)> {
    let mut resources = vec![(
        TEST_TYPE,
        "test.xml".to_owned(),
        test(name, &section_refs(size)),
    )];
    for number in 1..=size {
        let identifier = format!("{name}-{number}");
        resources.extend([
            (
                SECTION_TYPE,
                format!("sections/{number}.xml"),
                section(
                    &identifier,
                    "Planets",
                    &item_ref(&format!("I{number}"), &format!("../items/{number}.xml")),
                ),
            ),
            (
                ITEM_TYPE,
                format!("items/{number}.xml"),
                item_with_parts(&identifier, number),
            ),
            (
                STIMULUS_TYPE,
                format!("stimuli/{number}.xml"),
                stimulus(&identifier, "The red planet"),
            ),
            (FRAGMENT_TYPE, format!("fragments/{number}.xml"), moons()),
            (
                TEMPLATE_TYPE,
                format!("rptemplates/{number}.xml"),
                half_credit(),
            ),
            (
                "webcontent",
                format!("notes/{number}.txt"),
                format!("The notes of {identifier}."),
            ),
        ]);
    }
    resources.extend([(
        "webcontent",
        "modules/graph.js".to_owned(),
        "define([], function () { return {}; });".to_owned(),
    )]);
    package(&resources)
}

/// The statements of each request on the content of a test of `size`
/// documents, with the request's name.
async fn statements_by_request(
    tenant: &Arc<Tenant>,
    size: usize,
) -> Vec<(&'static str, Vec<LoggedStatement>)> {
    let client = &tenant.client;
    let name = format!("planets-{size}");
    let files = package_of(&name, size);
    let (first, importing) = tenant.statements_of(client.import(&files)).await;
    assert_eq!(first.status, StatusCode::CREATED, "{}", first.text());
    let (second, importing_again) = tenant.statements_of(client.import(&files)).await;
    assert_eq!(second.status, StatusCode::CREATED, "{}", second.text());
    let second = second.json();
    assert_eq!(second["items"][0]["version"], 2, "{second}");
    let root = second["root"].as_str().expect("the import names its root");

    let document = test(&format!("{name}-again"), &section_refs(size));
    let (created, creating) = tenant
        .statements_of(client.create_content(root, "again.xml", &document, None))
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
    let created = created.json();
    assert_eq!(
        created["items"].as_array().map(Vec::len),
        Some(size),
        "{created}"
    );
    let id = created["id"].as_str().expect("a test has an identifier");
    let description = format!("/v1/content/{id}/versions/1/description");
    let (described, describing) = tenant.statements_of(client.get(&description)).await;
    assert_eq!(described.status, StatusCode::OK, "{}", described.text());

    // Another instance has read none of the test.
    let delivery = client.deliver_test(id).await;
    let attempt = CandidateAttempt::start_through(tenant.clone(), &delivery, CANDIDATE).await;
    let other = tenant.serve_again().await;
    let through = TenantClient::new(other.url(), client.credential().to_owned()).await;
    let (_, retrieving) = tenant.statements_of(attempt.through(&through).view()).await;

    let corrected: Vec<(String, Vec<u8>)> = files
        .into_iter()
        .map(|(path, bytes)| {
            if !path.starts_with("items/") {
                return (path, bytes);
            }
            let item = String::from_utf8(bytes).expect("an item is UTF-8");
            let retitled = item.replacen("title=\"", "title=\"Corrected: ", 1);
            (path, retitled.into_bytes())
        })
        .collect();
    let third = client.import(&corrected).await;
    assert_eq!(third.status, StatusCode::CREATED, "{}", third.text());
    let path = format!("/v1/deliveries/{delivery}/corrected-content");
    let (listed, listing) = tenant.statements_of(client.get(&path)).await;
    let listed = listed.json();
    let corrected = listed["data"].as_array().map(Vec::len);
    assert_eq!(corrected, Some(size), "{listed}");
    vec![
        ("the import of a package", importing),
        ("the import of new versions", importing_again),
        ("the creation of a test", creating),
        ("the description of a test", describing),
        ("the first retrieval of an item", retrieving),
        ("the list of what was corrected", listing),
    ]
}

#[tokio::test]
async fn a_request_on_content_sends_as_many_statements_for_twenty_documents_as_for_one() {
    let scopes = [&SCOPES[..], &["deliveries:read"]].concat();
    let tenant = Arc::new(Tenant::logging_statements(&scopes).await);
    let small = statements_by_request(&tenant, SIZES[0]).await;
    let large = statements_by_request(&tenant, SIZES[1]).await;
    for ((request, small), (_, large)) in small.iter().zip(&large) {
        assert_constant(request, small, large);
    }
}

/// kernel/content-repository#Package of many documents imported again
#[tokio::test]
async fn an_import_holds_fewer_locks_than_it_has_documents() {
    let tenant = Tenant::new(&["content:write"]).await;
    let files = package_of("planets", 20);
    let first = tenant.client.import(&files).await;
    assert_eq!(first.status, StatusCode::CREATED, "{}", first.text());
    let revised = provatia_service_testing::content::revised(files);
    let database = tenant.database();
    let mut holding = hold_after_insertion(&database, "test_version_items").await;
    let holder = server_process(&mut holding).await;
    let ended = AtomicBool::new(false);
    let (second, locks) = tokio::join!(
        async {
            let second = tenant.client.import(&revised).await;
            ended.store(true, Ordering::SeqCst);
            second
        },
        async {
            let importing = waiting_for(&database, holder, &ended).await;
            // Those of tables depend on the plans that a connection has kept.
            let locks: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM pg_locks WHERE pid = $1 AND locktype <> 'relation'",
            )
            .bind(importing)
            .fetch_one(&database)
            .await
            .expect("the locks are counted");
            holding.commit().await.expect("the import goes on");
            locks
        },
    );
    assert_eq!(second.status, StatusCode::CREATED, "{}", second.text());
    assert_eq!(second.json()["items"][0]["version"], 2);
    assert!((1..20).contains(&locks), "{locks} locks for 20 items");
}

/// An export reads each object once, however many assets hold its bytes,
/// as the assets of the second import of a package hold those of the first.
#[tokio::test]
async fn an_export_reads_the_bytes_that_its_assets_share_once() {
    let tenant = Tenant::counting_object_requests(&SCOPES).await;
    let client = &tenant.client;
    let mut files = package_of("planets", 20);
    for (path, bytes) in &mut files {
        if path == "notes/2.txt" {
            *bytes = b"The notes of planets-1.".to_vec();
        }
    }
    let (imported, stored) = tenant.object_requests_of(client.import(&files)).await;
    assert_eq!(imported.status, StatusCode::CREATED, "{}", imported.text());
    // 19 notes and the module.
    assert_eq!(stored.len(), 20, "{stored:?}");
    let test = imported.json()["tests"][0]["id"].clone();

    let body = json!({ "test": test, "test_version": 1 });
    let exporting = client.post_json("/v1/exports", &body, None);
    let ((exported, read), statements) = tenant
        .statements_of(Box::pin(tenant.object_requests_of(exporting)))
        .await;

    assert_eq!(exported.status, StatusCode::OK);
    let distinct: BTreeSet<&String> = read.iter().collect();
    assert_eq!((read.len(), distinct.len()), (20, 20), "{read:?}");
    assert!(read.iter().all(|request| request.starts_with("GET ")));
    let small = package_of("moons", 1);
    let imported = client.import(&small).await.json();
    let body = json!({ "test": imported["tests"][0]["id"], "test_version": 1 });
    let (_, fewer) = tenant
        .statements_of(client.post_json("/v1/exports", &body, None))
        .await;
    assert_constant("an export", &fewer, &statements);
}

/// Gives the tenant `count` copies of its item, which the API would take
/// longer than a test may to create.
async fn copy_item(tenant: &Tenant, count: i32) {
    for statement in [
        "INSERT INTO content_objects SELECT copy.* FROM content_objects AS copied
         CROSS JOIN generate_series(1, $1) AS number CROSS JOIN LATERAL jsonb_populate_record(copied,
             jsonb_build_object('content_id', gen_random_uuid(), 'qti_identifier', 'copy-' || number)) AS copy
         WHERE copied.qti_identifier = 'q1'",
        "INSERT INTO content_versions
             (tenant_id, content_id, version, root_id, path, title, document, memory, text_bytes,
              external_scored, companion_materials, imported)
         SELECT object.tenant_id, object.content_id, 1, version.root_id,
                'copies/' || object.qti_identifier, object.title, version.document, version.memory,
                version.text_bytes, '{}', '{}', false
         FROM content_objects AS object CROSS JOIN content_versions AS version
         WHERE object.qti_identifier LIKE 'copy-%' AND version.path = 'q1.xml' AND $1 > 0",
    ] {
        sqlx::query(statement)
            .bind(count)
            .execute(&tenant.database())
            .await
            .unwrap_or_else(|error| panic!("{statement}: {error}"));
    }
}

/// The lists that read a page of the tenant's items or of their topics.
const PAGES: [&str; 5] = [
    "/v1/content?limit=10&order=newest_first",
    "/v1/content?limit=10&kind=item&interactions=qti-choice-interaction&order=newest_first",
    "/v1/content?limit=10&interactions_except=qti-order-interaction",
    "/v1/content?limit=10&topic=ratios",
    "/v1/topics?limit=10",
];

/// A page reads eleven rows of each table at most, and so do a change of a
/// topic and the creation of a test, though the tenant holds 3,000 items,
/// 1,000 of them of a topic each and the others of one. Whether another item
/// has the topic left is read in the order of the table, up to the first that
/// has.
#[tokio::test]
async fn a_list_and_a_change_of_content_read_no_more_of_3000_items_than_they_need() {
    let tenant = Tenant::logging_plans(&SCOPES).await;
    let root = tenant.client.create_root().await;
    let created = tenant
        .client
        .create_content(&root, "q1.xml", &item("q1", "q1", None), None)
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
    let item = format!("/v1/content/{}", created.created_id());
    let ratios = json!({ "topic": "Ratios" });
    let given = tenant.client.merge_patch(&item, &ratios).await;
    assert_eq!(given.status, StatusCode::OK, "{}", given.text());
    copy_item(&tenant, 3_000).await;
    for statement in [
        "INSERT INTO topics SELECT tenant_id, gen_random_uuid(), 'Topic ' || number, 'topic ' || number
         FROM topics CROSS JOIN generate_series(1, 1000) AS number",
        "UPDATE content_objects SET topic_id = topics.topic_id
         FROM topics WHERE content_objects.qti_identifier = replace(topics.key, 'topic ', 'copy-')",
    ] {
        sqlx::query(statement)
            .execute(&tenant.database())
            .await
            .unwrap_or_else(|error| panic!("{statement}: {error}"));
    }
    sqlx::query("ANALYZE")
        .execute(&tenant.database())
        .await
        .expect("the statistics are gathered");
    for path in PAGES {
        let (page, statements) = tenant.statements_of(tenant.client.get(path)).await;
        assert_eq!(
            page.json()["data"].as_array().map(Vec::len),
            Some(10),
            "{path}"
        );
        let passed = rows_passed_over(&statements, 11);
        assert!(passed.is_empty(), "{path}: {}", passed.join("\n\n"));
        let of_one = path.replace("limit=10", "limit=1");
        let (_, for_one) = tenant.statements_of(tenant.client.get(&of_one)).await;
        assert_eq!(statements.len(), for_one.len(), "{path}, and one of one");
    }
    let last = tenant.client.get(PAGES[0]).await.json();
    let last = last["data"].as_array().expect("a page").iter();
    let ids: Vec<&str> = last.filter_map(|item| item["id"].as_str()).collect();
    let named = format!("/v1/content?ids={}", ids.join(","));
    let (page, statements) = tenant.statements_of(tenant.client.get(&named)).await;
    let page = page.json();
    assert_eq!(page["data"].as_array().map(Vec::len), Some(10), "{page}");
    let passed = rows_passed_over(&statements, 11);
    assert!(passed.is_empty(), "{named}: {}", passed.join("\n\n"));
    for topic in [json!({ "topic": "Percentages" }), json!({ "topic": null })] {
        let (given, statements) = tenant
            .statements_of(tenant.client.merge_patch(&item, &topic))
            .await;
        assert_eq!(given.status, StatusCode::OK, "{}", given.text());
        let passed = rows_passed_over(&statements, 11);
        assert!(passed.is_empty(), "{topic}: {}", passed.join("\n\n"));
    }
    let of_one = test("planets", &item_ref("I1", "q1.xml"));
    let (created, statements) = tenant
        .statements_of(
            tenant
                .client
                .create_content(&root, "test.xml", &of_one, None),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
    let passed = rows_passed_over(&statements, 11);
    assert!(passed.is_empty(), "a test: {}", passed.join("\n\n"));
}
