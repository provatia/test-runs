//! The tenant's content: packages imported, content listed, tests, and the
//! description of a test version.

use provatia_kernel_client::{
    ContentKind, ContentObject, ContentQuery, ItemToPlace, ListOrder, ListQuery, ProblemCode,
    QtiIdentifier, SectionId, SectionToPlace, TestId, TestQuery,
};

use crate::support::{candidate, client, deliver_planets, import_examination, planets_test};

#[tokio::test]
async fn a_test_version_is_described_with_its_score_maximum() {
    let client = client();
    let delivery = client
        .get_delivery(&deliver_planets().await)
        .await
        .expect("the delivery");
    let description = client
        .describe_content_version(&delivery.test, delivery.test_version)
        .await
        .expect("a description");
    let score = description.outcome("SCORE").expect("a SCORE outcome");
    assert_eq!(score.maximum, Some(3.0));
    assert_eq!(description.adaptive_sections, []);
    assert_eq!(description.context_variables, []);
    assert!(!description.shows_solutions(), "the test does not say so");
    let structure = description.structure.expect("a test's structure");
    let references: Vec<&str> = structure.parts[0].sections[0]
        .item_references
        .iter()
        .map(QtiIdentifier::as_str)
        .collect();
    assert_eq!(references, ["I1", "I2", "I3"]);
}

#[tokio::test]
async fn a_test_is_found_by_its_title_and_read_as_of_its_latest_version() {
    let client = client();
    let test = planets_test().await;
    let page = client
        .list_tests(&TestQuery {
            title: Some("planets"),
            ..TestQuery::default()
        })
        .await
        .expect("a page of tests");
    assert!(page.data.iter().any(|listed| listed.id == test), "{page:?}");
    assert!(
        page.data
            .iter()
            .all(|listed| listed.title.to_lowercase().contains("planets")),
        "{page:?}"
    );
    let read = client.get_content(&test).await.expect("the test");
    let delivered = client
        .get_delivery(&deliver_planets().await)
        .await
        .expect("a delivery of the latest version");
    assert_eq!(read.version, delivered.test_version);
}

#[tokio::test]
async fn a_package_is_imported_once_for_its_key_and_its_items_listed() {
    let client = client();
    let key = candidate("import").as_str().to_owned();
    let import = import_examination(&client, &key).await;
    let again = import_examination(&client, &key).await;
    assert_eq!(import.tests.len(), 1);
    assert_eq!(import.items.len(), 4);
    assert_eq!(
        again.tests[0].id, import.tests[0].id,
        "a repeat imports nothing"
    );
    assert_eq!(again.tests[0].version, import.tests[0].version);

    let essays = client
        .list_content(&ContentQuery {
            kind: Some(ContentKind::Item),
            qti_identifier: Some("examination-essay"),
            ..ContentQuery::default()
        })
        .await
        .expect("a list of items");
    assert!(!essays.data.is_empty(), "the essay is listed");
    assert!(
        essays
            .data
            .iter()
            .all(|item| item.kind == ContentKind::Item && item.title == "Red planet, essay"),
        "only items of the identifier are listed"
    );

    let essay = &essays.data[0];
    let read = client.get_content(&essay.id).await.expect("the essay");
    assert_eq!(
        (read.id, read.qti_identifier, read.title),
        (
            essay.id.clone(),
            "examination-essay".to_owned(),
            "Red planet, essay".to_owned(),
        )
    );
    let referring = client
        .list_references(&essay.id, &ListQuery::default())
        .await
        .expect("what refers to the essay");
    assert!(
        referring
            .data
            .iter()
            .any(|test| test.id.as_str() == import.tests[0].id.as_str()
                && test.kind == ContentKind::Test
                && !test.referenced_versions.is_empty()),
        "{referring:?}"
    );
    // The other tests import the essay into the same tenant, each time as
    // its next version.
    assert!(
        read.version >= essay.version,
        "the version is the latest: {} after {}",
        read.version,
        essay.version
    );
}

#[tokio::test]
async fn a_root_is_created_once_for_its_key_holding_the_items_named() {
    let client = client();
    let import = import_examination(&client, candidate("import").as_str()).await;
    let key = candidate("root").as_str().to_owned();
    let [first, second] = [&import.items[0], &import.items[1]];
    let items = [
        ItemToPlace {
            item: first.id.clone(),
            version: Some(first.version),
        },
        ItemToPlace {
            item: second.id.clone(),
            version: None,
        },
    ];
    let root = client.create_root(&items, &[], &key).await.expect("a root");
    let placed: Vec<_> = root.items.iter().map(|placed| &placed.item).collect();
    assert_eq!(placed, [&first.id, &second.id]);
    assert_eq!(root.items[0].version, first.version);
    let path = &root.items[0].path;
    let (directory, within) = path.split_once('/').expect("a directory");
    assert!(
        directory.starts_with("rot_"),
        "{path} names the root that stored the item"
    );
    assert_eq!(within, first.path);
    let again = client
        .create_root(&items, &[], &key)
        .await
        .expect("the root");
    assert_eq!(again, root, "a repeat creates nothing");
}

/// A document of the QTI element `element`, whose opening tag goes on with
/// `attributes`, that holds `content`.
fn document(element: &str, attributes: &str, content: &str) -> String {
    format!(
        r#"<{element} xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" {attributes}>{content}</{element}>"#
    )
}

#[tokio::test]
async fn a_root_holds_a_section_of_another_in_the_version_it_had() {
    let client = client();
    let name = candidate("section").as_str().to_owned();
    let key = |purpose: &str| format!("{name}-{purpose}");
    let import = import_examination(&client, &key("import")).await;
    let mut paths = Vec::new();
    for item in &import.items[..2] {
        paths.push(item.path.clone());
    }
    let section_of = |item: usize| {
        let path = &paths[item];
        document(
            "qti-assessment-section",
            &format!(r#"identifier="{name}" title="Planets" visible="true""#),
            &format!(r#"<qti-assessment-item-ref identifier="I1" href="{path}"/>"#),
        )
    };
    let place = (&import.root, "set.xml");
    let section: ContentObject<SectionId> = client
        .create_content(place, section_of(0), &key("set"))
        .await
        .expect("a section");
    let sections = [SectionToPlace {
        section: section.id.clone(),
        version: None,
    }];

    let root = client
        .create_root(&[], &sections, &key("root"))
        .await
        .expect("a root");
    client
        .create_content_version((&section.id, None), place, section_of(1), &key("later"))
        .await
        .expect("a later version of the section");
    let again = client.create_root(&[], &sections, &key("root")).await;

    assert_eq!(again.expect("the root"), root, "a repeat creates nothing");
    assert_eq!(root.items, []);
    let [placed] = root.sections.as_slice() else {
        panic!("the root holds one section: {root:?}");
    };
    assert_eq!((&placed.section, placed.version), (&section.id, 1));
    let test = document(
        "qti-assessment-test",
        &format!(r#"identifier="{name}-test" title="Planets""#),
        &format!(
            r#"<qti-test-part identifier="P1" navigation-mode="linear" submission-mode="individual"><qti-assessment-section-ref identifier="S1" href="{}"/></qti-test-part>"#,
            placed.path
        ),
    );
    let place = (&root.id, "test.xml");
    let test: ContentObject<TestId> = client
        .create_content(place, test, &key("test"))
        .await
        .expect("a test");
    for version in [1, 2] {
        if version == 2 {
            let document = client.read_content_version(&test.id, 1).await;
            let same = document.expect("the test").expect("a short document");
            let same = String::from_utf8(same).expect("a document is UTF-8");
            let after_first = (&test.id, Some(1));
            client
                .create_content_version(after_first, place, same.clone(), &key("again"))
                .await
                .expect("a later version of the test");
            let refused = client
                .create_content_version(after_first, place, same, &key("stale"))
                .await
                .expect_err("version 2 follows it");
            assert!(refused.is_refused_with(&ProblemCode::StaleVersion));
        }
        let held = client.get_content_as_of(&test.id, version).await;
        let held = held.expect("the version of the test");
        assert_eq!(held.version, version);
        let sections = held.sections.into_iter().flatten();
        let sections: Vec<_> = sections.map(|held| (held.section, held.path)).collect();
        let placed = root.sections.iter();
        let placed: Vec<_> = placed
            .map(|placed| (placed.section.clone(), placed.path.clone()))
            .collect();
        assert_eq!(sections, placed);
        assert_eq!((&held.root, held.path.as_str()), (&root.id, "test.xml"));
        let described = client
            .describe_content_version(&test.id, version)
            .await
            .expect("a description");
        let items: Vec<&str> = (described.items.iter())
            .map(|item| item.qti_identifier.as_str())
            .collect();
        assert_eq!(items, [import.items[0].qti_identifier.as_str()]);
    }
}

#[tokio::test]
async fn an_item_is_given_a_topic_and_found_by_it_and_by_its_kind() {
    let client = client();
    let key = candidate("topic").as_str().to_owned();
    let import = import_examination(&client, &key).await;
    let essay = &import
        .items
        .iter()
        .find(|item| item.qti_identifier == "examination-essay")
        .expect("the essay is imported")
        .id;
    let read = client.get_tagged_content(essay).await.expect("the essay");
    let topic = format!("Planets {key}");
    let given = client
        .change_topic(essay, Some(&topic), &read.tag)
        .await
        .expect("the topic is given");
    assert_eq!(given.value.topic.as_deref(), Some(topic.as_str()));
    let listed = client
        .list_topics(&ListQuery::default())
        .await
        .expect("the topics");
    assert!(listed.data.iter().any(|each| each.topic == topic));

    let found = client
        .list_content(&ContentQuery {
            interactions: &["qti-order-interaction", "qti-extended-text-interaction"],
            topic: Some(&topic.to_uppercase()),
            order: ListOrder::NewestFirst,
            ..ContentQuery::default()
        })
        .await
        .expect("a list of items");
    let [found] = found.data.as_slice() else {
        panic!("one item has the topic: {found:?}");
    };
    let interactions = ["qti-extended-text-interaction".to_owned()];
    assert_eq!(found.interactions.as_deref(), Some(&interactions[..]));
    assert_eq!(found.topic.as_deref(), Some(topic.as_str()));

    let removed = client.change_topic(essay, None, &given.tag).await;
    assert_eq!(removed.expect("the topic is removed").value.topic, None);
}
