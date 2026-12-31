//! The response processing templates of items: those that a package brings,
//! whose rules its import writes into the items that name them, and those
//! that the kernel does not hold.

use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::support::documents::{
    ITEM_TYPE, TEMPLATE_TYPE, half_credit, item, package, package_with_template, scored_by_template,
};
use crate::support::{CandidateAttempt, Tenant};

/// The scopes of the tests that start no attempt.
const SCOPES: [&str; 2] = ["content:read", "content:write"];

/// The one item that `tenant` has.
async fn only_item(tenant: &Tenant) -> Value {
    let listed = tenant.client.get("/v1/content?kind=item").await.json();
    assert_eq!(listed["data"].as_array().map(Vec::len), Some(1), "{listed}");
    listed["data"][0].clone()
}

/// kernel/content-repository#Package with a template
#[tokio::test]
async fn an_item_of_a_package_holds_and_is_scored_by_the_rules_of_the_template_it_names() {
    let files = package_with_template(half_credit());
    let attempt = CandidateAttempt::start_of_package(&files).await;
    let client = &attempt.tenant.client;

    let item = only_item(&attempt.tenant).await;
    let id = item["id"].as_str().expect("the item has an identifier");
    let stored = client.get(&format!("/v1/content/{id}/versions/1")).await;
    let sent = files.iter().find(|(path, _)| path == "items/half.xml");
    let (_, sent) = sent.expect("the package holds the item");
    let sent = std::str::from_utf8(sent).expect("the item is text");
    let (before, reference) = sent
        .split_once("<qti-response-processing")
        .expect("the item names the template");
    let (_, after) = reference.split_once("/>").expect("the reference ends");
    let rules = stored
        .text()
        .strip_prefix(before)
        .and_then(|rest| rest.strip_suffix(after))
        .expect("the rest of the item is stored as sent");
    assert!(
        rules.contains("<qti-set-outcome-value") && !rules.contains("template"),
        "{rules}"
    );

    attempt.item().await;
    attempt.save("I1", "save-1", 0, "ChoiceA").await;
    attempt.submit("I1", 1).await;
    attempt.end().await;
    let result = client
        .get(&format!("/v1/attempts/{}/result", attempt.id))
        .await
        .json();
    assert_eq!(
        result["items"][0]["outcomes"],
        json!({ "SCORE": { "base": { "float": 0.5 } } }),
        "a wrong answer scores half"
    );
}

/// kernel/content-repository#Package with a template imported again
#[tokio::test]
async fn an_item_becomes_a_new_version_when_the_rules_of_its_template_change() {
    let tenant = Tenant::new(&SCOPES).await;
    let of = async |template: String, version: i32| {
        let import = tenant.client.import(&package_with_template(template)).await;
        assert_eq!(import.status, StatusCode::CREATED, "{}", import.text());
        assert_eq!(import.json()["items"][0]["version"], version);
    };
    of(half_credit(), 1).await;
    of(half_credit(), 1).await;
    of(half_credit().replace("0.5", "0.25"), 2).await;
}

/// kernel/content-repository#Item that names a template the kernel does not hold
#[tokio::test]
async fn an_item_sent_alone_that_names_a_template_of_its_own_is_refused() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let import = client.import(&package_with_template(half_credit())).await;
    let root = import.json()["root"]
        .as_str()
        .expect("the import names its root")
        .to_owned();
    let before = client.content().await;
    let other = scored_by_template(
        &item("other", "Blue planet", None),
        "../rptemplates/half-credit.xml",
    );
    let refused = client
        .create_content(&root, "items/other.xml", &other, None)
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_content")),
        "{}",
        refused.text()
    );
    let line = other
        .lines()
        .position(|line| line.contains("<qti-response-processing"))
        .expect("the item names the template");
    let errors = refused.json()["errors"].clone();
    assert_eq!(errors[0]["line"], json!(line + 1), "{errors}");
    assert!(
        errors[0]["detail"].as_str().is_some_and(|detail| {
            detail.contains("https://example.org/rptemplates/half-credit.xml")
        }),
        "{errors}"
    );
    assert_eq!(client.content().await, before, "nothing is stored");
}

/// kernel/content-repository#Item that its template makes invalid
#[tokio::test]
async fn a_package_whose_template_sets_what_its_item_does_not_declare_is_refused() {
    let tenant = Tenant::new(&SCOPES).await;
    let bonus = half_credit().replace("SCORE", "BONUS");
    let refused = tenant.client.import(&package_with_template(bonus)).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_content")),
        "{}",
        refused.text()
    );
    let errors = refused.json()["errors"].clone();
    assert_eq!(errors[0]["file"], "items/half.xml", "{errors}");
    assert!(
        errors[0]["detail"]
            .as_str()
            .is_some_and(|detail| detail.contains("BONUS")),
        "{errors}"
    );
    assert_eq!(tenant.client.content().await, json!({ "data": [] }));
}

/// kernel/content-repository#Package whose items would hold too many rules
#[tokio::test]
async fn a_package_whose_items_would_hold_more_rules_than_a_package_holds_bytes_is_refused() {
    let tenant = Tenant::new(&SCOPES).await;
    let note = "a".repeat(5_000_000);
    let rules = format!(
        r#"<qti-set-outcome-value identifier="NOTE"><qti-base-value base-type="string">{note}</qti-base-value></qti-set-outcome-value></qti-response-processing>"#
    );
    let template = half_credit().replace("</qti-response-processing>", &rules);
    let mut resources = vec![(TEMPLATE_TYPE, "long.xml".to_owned(), template)];
    resources.extend((1..=101).map(|number| {
        let named = item(&format!("q{number}"), "Red planet", None).replace(
            "<qti-item-body>",
            r#"<qti-outcome-declaration identifier="NOTE" cardinality="single" base-type="string"/><qti-item-body>"#,
        );
        let named = scored_by_template(&named, "long.xml");
        (ITEM_TYPE, format!("q{number}.xml"), named)
    }));
    let refused = tenant.client.import(&package(&resources)).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_content")),
        "{}",
        refused.text()
    );
    assert!(
        refused.text().contains("more than the 500000000 bytes"),
        "{}",
        refused.text()
    );
    assert_eq!(tenant.client.content().await, json!({ "data": [] }));
}
