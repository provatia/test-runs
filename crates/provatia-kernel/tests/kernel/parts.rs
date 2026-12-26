//! The parts of roots: documents created through the API, read with the
//! fragments they include and the templates they name, resolved by path
//! within their root.

use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::support::documents::{MOONS, item, item_ref, package_with_parts, test, with_parts};
use crate::support::{CandidateAttempt, SCOPES, Tenant};

/// An attempt at a test of `moons`, an item created through the API in the
/// root of an import of [`package_with_parts`].
async fn attempt_in_an_imported_root(tenant: Tenant, moons: &str) -> CandidateAttempt {
    CandidateAttempt::start_of_test(tenant, async |tenant| {
        let client = &tenant.client;
        let import = client.import(&package_with_parts()).await;
        assert_eq!(import.status, StatusCode::CREATED, "{}", import.text());
        let root = import.json()["root"]
            .as_str()
            .expect("the import names its root")
            .to_owned();
        let created = client
            .create_content(&root, "api/moons.xml", moons, None)
            .await;
        assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
        let stored = client
            .get(&format!(
                "/v1/content/{}/versions/1",
                created.json()["id"]
                    .as_str()
                    .expect("the item has an identifier")
            ))
            .await;
        assert_eq!(stored.text(), moons, "the item is stored as submitted");
        let test = client
            .create_content(
                &root,
                "api/test.xml",
                &test("moons", &item_ref("I1", "moons.xml")),
                None,
            )
            .await;
        assert_eq!(test.status, StatusCode::CREATED, "{}", test.text());
        test.json()["id"]
            .as_str()
            .expect("the test has an identifier")
            .to_owned()
    })
    .await
}

/// The outcomes of the item of `attempt`, opened, answered right, and ended.
async fn outcomes_when_right(attempt: &CandidateAttempt) -> Value {
    attempt.item().await;
    attempt.save("I1", "save-1", 0, "ChoiceB").await;
    attempt.submit("I1", 1).await;
    attempt.end().await;
    let result = attempt
        .tenant
        .client
        .get(&format!("/v1/attempts/{}/result", attempt.id))
        .await
        .json();
    result["items"][0]["outcomes"].clone()
}

/// kernel/content-repository#Item created through the API in an imported root
#[tokio::test]
async fn an_item_created_in_an_imported_root_is_read_with_the_parts_of_the_root() {
    let tenant = Tenant::new(&SCOPES).await;
    let moons = with_parts(
        &item("moons", "Moons", None),
        "../fragments/moons.xml",
        "../rptemplates/half-credit.xml",
    );
    let attempt = attempt_in_an_imported_root(tenant, &moons).await;

    let view = attempt.item().await.json();
    let markup = view["markup"].as_str().expect("the view holds the markup");
    assert!(markup.contains(MOONS), "{markup}");
    assert_eq!(
        outcomes_when_right(&attempt).await,
        json!({ "SCORE": { "base": { "float": 0.5 } } }),
        "the template of the root scores the item"
    );
}

/// kernel/content-repository#Item with rules of its own that locates a template
#[tokio::test]
async fn an_item_is_scored_by_its_own_rules_and_not_by_the_template_it_locates() {
    let tenant = Tenant::new(&SCOPES).await;
    let own = with_parts(
        &item("moons", "Moons", None),
        "../fragments/moons.xml",
        "../rptemplates/half-credit.xml",
    )
    .replace(
        r#"half-credit.xml"/>"#,
        r#"half-credit.xml">
    <qti-set-outcome-value identifier="SCORE"><qti-base-value base-type="float">2</qti-base-value></qti-set-outcome-value>
  </qti-response-processing>"#,
    );
    let attempt = attempt_in_an_imported_root(tenant, &own).await;
    assert_eq!(
        outcomes_when_right(&attempt).await,
        json!({ "SCORE": { "base": { "float": 2.0 } } }),
    );
}

/// kernel/content-repository#Inclusion that resolves to nothing
#[tokio::test]
async fn a_document_whose_inclusion_or_template_resolves_to_nothing_is_refused() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let before = client.content().await;
    let included = item("q1", "Red planet", None).replace(
        "<qti-item-body>",
        r#"<qti-item-body><xi:include xmlns:xi="http://www.w3.org/2001/XInclude" href="../fragments/absent.xml"/>"#,
    );
    let templated = item("q1", "Red planet", None).replace(
        r#"template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct.xml""#,
        r#"template="https://example.org/rptemplates/half-credit.xml" template-location="../rptemplates/absent.xml""#,
    );
    for (document, href) in [
        (included, "../fragments/absent.xml"),
        (templated, "../rptemplates/absent.xml"),
    ] {
        let response = client
            .create_content(&root, "items/q1.xml", &document, None)
            .await;
        assert_eq!(
            (response.status, response.code()),
            (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_content")),
            "{}",
            response.text()
        );
        let errors = response.json()["errors"].clone();
        assert_eq!(errors[0]["file"], json!("items/q1.xml"), "{errors}");
        assert!(
            errors[0]["detail"]
                .as_str()
                .is_some_and(|detail| detail.contains(href)),
            "the problem names the inclusion: {errors}"
        );
        assert_eq!(client.content().await, before, "nothing is stored");
    }
}

/// An inclusion whose file the root lacks is read as its `xi:fallback`.
#[tokio::test]
async fn an_inclusion_with_a_fallback_resolves_to_its_fallback_where_the_root_holds_nothing() {
    let tenant = Tenant::new(&SCOPES).await;
    let attempt = CandidateAttempt::start_of_test(tenant, async |tenant| {
        let client = &tenant.client;
        let root = client.create_root().await;
        let fallback = item("q1", "Red planet", None).replace(
            "<qti-item-body>",
            r#"<qti-item-body><xi:include xmlns:xi="http://www.w3.org/2001/XInclude" href="absent.xml"><xi:fallback><p>No passage</p></xi:fallback></xi:include>"#,
        );
        let created = client
            .create_content(&root, "items/q1.xml", &fallback, None)
            .await;
        assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
        let test = client
            .create_content(&root,
                "test.xml",
                &test("fallback", &item_ref("I1", "items/q1.xml")),
                None,
            )
            .await;
        assert_eq!(test.status, StatusCode::CREATED, "{}", test.text());
        test.json()["id"]
            .as_str()
            .expect("the test has an identifier")
            .to_owned()
    })
    .await;

    let view = attempt.item().await.json();
    let markup = view["markup"].as_str().expect("the view holds the markup");
    assert!(markup.contains("No passage"), "{markup}");
}

/// kernel/content-repository#Document whose parts are too long
#[tokio::test]
async fn an_item_whose_parts_hold_more_than_16_mib_is_refused() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let mut files = package_with_a_fragment_of_17_mb();
    let half = files
        .iter_mut()
        .find(|(path, _)| path == "items/half.xml")
        .expect("the package holds the item");
    half.1 = item("half", "Red planet", None).into();
    let import = client.import(&files).await;
    assert_eq!(import.status, StatusCode::CREATED, "{}", import.text());
    let import = import.json();
    let root = import["root"].as_str().expect("the import names its root");
    let item = with_parts(
        &item("other", "Red planet", None),
        "../fragments/moons.xml",
        "../rptemplates/half-credit.xml",
    );
    let refused = client
        .create_content(root, "items/other.xml", &item, None)
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_content")),
    );
    assert!(
        refused
            .text()
            .contains("the parts the document includes or names"),
        "{}",
        refused.text()
    );
}

/// kernel/content-repository#Package whose item's parts are too long
#[tokio::test]
async fn a_package_whose_item_s_parts_hold_more_than_16_mib_is_refused() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let mut files = package_with_parts();
    let template = files
        .iter_mut()
        .find(|(path, _)| path == "rptemplates/half-credit.xml")
        .expect("the package holds the template");
    let comment = format!("<!--{}-->", "a".repeat(17_000_000));
    template.1.extend(comment.into_bytes());
    let refused = client.import(&files).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_content")),
        "{}",
        refused.text()
    );
    assert_eq!(
        refused.json()["errors"],
        json!([{
            "file": "items/half.xml",
            "detail": "the parts the document includes or names hold more than 16777216 bytes",
        }])
    );
    assert_eq!(client.content().await, json!({ "data": [] }));
}

/// [`package_with_parts`], its item including a fragment of 17 MB.
fn package_with_a_fragment_of_17_mb() -> Vec<(String, Vec<u8>)> {
    let mut files = package_with_parts();
    let fragment = files
        .iter_mut()
        .find(|(path, _)| path == "fragments/moons.xml")
        .expect("the package holds the fragment");
    let moons = "a".repeat(17_000_000);
    fragment.1 =
        format!("<p xmlns=\"http://www.imsglobal.org/xsd/imsqtiasi_v3p0\">{moons}</p>").into();
    files
}
