//! The memory that an instance takes for the content clients send it, for the
//! tests of attempts, and for the responses of candidates, counted by the
//! allocator of this process, which therefore runs one test. The clients run
//! in the process too, and their requests count with it.

use std::time::Duration;

use axum::Json;
use axum::body::Body;
use axum::routing::{get, post};
use futures_util::StreamExt;
use futures_util::future::join_all;
use peak_alloc::PeakAlloc;
use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::support::adaptive::{
    adaptive_package, adaptive_section, adaptive_tenant, delivery_request,
};
use crate::support::documents::{
    ESSAY, ITEM_TYPE, essay_of_texts, essays, item, item_ref, package, section, section_ref,
    stimulus, test,
};
use crate::support::{CandidateAttempt, Tenant};

#[path = "kernel/support/mod.rs"]
#[expect(dead_code, unused_imports, reason = "this test uses a part of them")]
mod support;

#[global_allocator]
static ALLOCATOR: PeakAlloc = PeakAlloc;

const MIB: usize = 1024 * 1024;

/// Where the files of an adaptive section are, each as large as may be.
const SECTION_FILES: [(&str, &str); 3] = [
    ("qti-adaptive-settings-ref", "cat/settings"),
    ("qti-usagedata-ref", "cat/usagedata"),
    ("qti-metadata-ref", "cat/metadata.json"),
];

/// kernel/content-repository#Many documents sent at once
/// kernel/content-repository#Many descriptions at once
/// kernel/content-repository#Package of large assets
/// kernel/candidate-session#End of an attempt of long responses
/// kernel/candidate-session#Files over slow lines
/// kernel/adaptive-delivery#Adaptive deliveries created at once
/// kernel/content-repository#Items of many imports
/// kernel/content-repository#Metadata that takes too much memory
/// kernel/content-repository#Item that many sections lead to
/// kernel/content-repository#Large tests kept
/// kernel/content-repository#Large tests asked for at once
#[tokio::test(flavor = "multi_thread")]
async fn an_instance_takes_no_more_memory_than_the_guide_states() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let root = &client.create_root().await;
    let post = async |name: &str, document: String| {
        let path = format!("{name}.xml");
        // One refused once it has waited for its turn is sent again.
        loop {
            let response = client.create_content(root, &path, &document, None).await;
            if response.header("retry-after").is_empty() {
                assert_eq!(response.status, StatusCode::CREATED, "{}", response.text());
                break response.json();
            }
        }
    };
    let describe = async |content: &Value| {
        let id = content["id"].as_str().expect("content has an identifier");
        let path = format!("/v1/content/{id}/versions/1/description");
        loop {
            let described = client.get(&path).await;
            if described.header("retry-after").is_empty() {
                assert_eq!(described.status, StatusCode::OK, "{}", described.text());
                break;
            }
        }
    };
    post("mars", item("mars", "Mars", None)).await;

    // The construct that takes the most memory, up to what a test may take,
    // and a test of as many references as the reader takes.
    let tables = format!(
        "<qti-item-body><div>{}</div>",
        "a<table><tr><td/></tr></table>".repeat(28_000)
    );
    let references: String = (0..33_000)
        .map(|place| item_ref(&format!("r{place}"), "mars.xml"))
        .collect();
    let items = (0..12).map(async |place| {
        let name = format!("item-{place}");
        let document = item(&name, "Mars", None).replace("<qti-item-body>", &tables);
        post(&name, document).await
    });
    let tests = (0..4).map(async |place| {
        let name = format!("test-{place}");
        post(&name, test(&name, &references)).await
    });
    let mut large = Value::Null;
    let peak = peak_of(async {
        let (items, _) = tokio::join!(join_all(items), join_all(tests));
        large = items[0].clone();
    })
    .await;
    assert!(peak < 272 * MIB, "16 documents took {} MiB", peak / MIB);

    let peak = peak_of(join_all((0..12).map(|_| describe(&large)))).await;
    assert!(peak < 128 * MIB, "12 descriptions took {} MiB", peak / MIB);

    // Describing a test reads its items in turn, and holds what it describes
    // of each, neither the item nor its text: one of eight times the items
    // takes little more.
    let content = format!("<qti-item-body><div>{}</div>", "a".repeat(1_200_000));
    let mut described = Vec::new();
    for size in [2, 16] {
        let mut references = String::new();
        for place in 0..size {
            let name = format!("described-{size}-{place}");
            let document = item(&name, "Mars", None).replace("<qti-item-body>", &content);
            post(&name, document).await;
            references.push_str(&item_ref(&format!("r{place}"), &format!("{name}.xml")));
        }
        let name = format!("described-{size}");
        let path = format!("{name}.xml");
        let created = client
            .create_content(root, &path, &test(&name, &references), None)
            .await;
        assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
        described.push(peak_of(describe(&created.json())).await);
    }
    assert!(
        described[1] < 2 * described[0],
        "describing 2 and 16 items took {} and {} MiB",
        described[0] / MIB,
        described[1] / MIB
    );

    // Three assets of 90 MB, in an archive of less than 1 MB.
    let files = provatia_service_testing::content::edited(
        "imsmanifest.xml",
        "</resources>",
        r#"<resource identifier="videos" type="webcontent"><file href="0.mp4"/><file href="1.mp4"/><file href="2.mp4"/></resource></resources>"#,
    );
    let videos = (0..3_u8).map(|video| (format!("{video}.mp4"), vec![video; 90_000_000]));
    let archive = provatia_service_testing::content::archive(
        &files.into_iter().chain(videos).collect::<Vec<_>>(),
    );
    let peak = peak_of(async {
        let import = client.import_archive(archive).await;
        assert_eq!(import.status, StatusCode::CREATED, "{}", import.text());
    })
    .await;
    assert!(peak < 72 * MIB, "three assets took {} MiB", peak / MIB);

    descriptions_of_many_extensions_take_no_more().await;
    ends_of_long_responses_take_no_more().await;
    files_over_slow_lines_take_no_more().await;
    adaptive_deliveries_created_at_once_take_no_more().await;
    exports_of_many_imports_take_no_more().await;
    an_item_behind_many_sections_takes_no_more().await;
    large_tests_take_no_more().await;
}

/// Describes an item of 40,000 custom operators twelve times at once. Each
/// is described with the title and the path of its document.
async fn descriptions_of_many_extensions_take_no_more() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let mars = item("mars", &"M".repeat(1_024), None);
    let (before, _) = mars
        .split_once("<qti-response-processing")
        .expect("the item scores its response");
    let document = format!(
        r#"{before}<qti-response-processing><qti-set-outcome-value identifier="SCORE"><qti-sum>{}</qti-sum></qti-set-outcome-value></qti-response-processing></qti-assessment-item>"#,
        "<qti-custom-operator/>".repeat(40_000)
    );
    let created = client
        .create_each(&client.create_root().await, [("mars.xml", document)])
        .await;
    let path = &format!("/v1/content/{}/versions/1/description", created[0]);
    let descriptions = (0..12).map(async |_| {
        // One refused once it has waited for its turn is sent again.
        loop {
            let described = client.get(path).await;
            if described.header("retry-after").is_empty() {
                assert_eq!(described.status, StatusCode::OK, "{}", described.text());
                break;
            }
        }
    });
    let peak = peak_of(join_all(descriptions)).await;
    assert!(peak < 128 * MIB, "12 descriptions took {} MiB", peak / MIB);
}

/// Exports an item of each of 24 imports, whose manifests describe another
/// item in 4 MB, and then those others.
async fn exports_of_many_imports_take_no_more() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let metadata = format!(
        r#"<metadata><lom xmlns="http://ltsc.ieee.org/xsd/LOM"><a>{}</a></lom></metadata>"#,
        "a".repeat(4_000_000)
    );
    let (mut described, mut plain) = (Vec::new(), Vec::new());
    for import in 0..24 {
        let names = [format!("described-{import}"), format!("plain-{import}")];
        let resources =
            names.map(|name| (ITEM_TYPE, format!("{name}.xml"), item(&name, "Mars", None)));
        let mut files = package(&resources);
        let (_, manifest) = &mut files[0];
        let start = format!(r#"href="described-{import}.xml">"#);
        let text = String::from_utf8_lossy(manifest);
        *manifest = text
            .replacen(&start, &format!("{start}{metadata}"), 1)
            .into_bytes();
        let archive = provatia_service_testing::content::archive(&files);
        let import = client.import_archive(archive).await;
        assert_eq!(import.status, StatusCode::CREATED, "{}", import.text());
        let import = import.json();
        let version = |place: usize| json!({ "item": import["items"][place]["id"], "version": 1 });
        described.push(version(0));
        plain.push(version(1));
    }
    for (items, status, most) in [
        (plain, StatusCode::OK, 48),
        (described, StatusCode::UNPROCESSABLE_ENTITY, 160),
    ] {
        let peak = peak_of(async {
            let body = json!({ "items": items });
            let export = client.post_json("/v1/exports", &body, None).await;
            assert_eq!(export.status, status, "{}", export.text());
        })
        .await;
        assert!(peak < most * MIB, "an export took {} MiB", peak / MIB);
    }
}

/// Creates a test that leads through each of 40 sections, in a root of its
/// own, to one item that names a stimulus 1,000 times.
async fn an_item_behind_many_sections_takes_no_more() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let named: Vec<String> = (0..1_000)
        .map(|number| {
            format!(r#"<qti-assessment-stimulus-ref identifier="M{number}" href="moons.xml"/>"#)
        })
        .collect();
    let named = named.concat();
    let named =
        item("mars", "Mars", None).replace("<qti-item-body>", &format!("{named}<qti-item-body>"));
    let documents = [
        ("moons.xml", stimulus("moons", "Moons")),
        ("mars.xml", named),
    ];
    let created = client
        .create_each(&client.create_root().await, documents)
        .await;
    let place = async |placed: Value| {
        let root = client.post_json("/v1/roots", &placed, None).await;
        assert_eq!(root.status, StatusCode::CREATED, "{}", root.text());
        root.json()
    };
    let path = |held: &Value| held["path"].as_str().expect("a path").to_owned();
    let mut sections = Vec::new();
    for number in 0..40 {
        let root = place(json!({ "items": [{ "item": created[1] }] })).await;
        let references = item_ref(&format!("Q{number}"), &path(&root["items"][0]));
        let document = section(&format!("set{number}"), "Set", &references);
        let root = root["id"].as_str().expect("the root's identifier");
        let stored = client.create_each(root, [("set.xml", document)]).await;
        sections.push(json!({ "section": stored[0] }));
    }
    let root = place(json!({ "sections": sections })).await;
    let held = root["sections"].as_array().expect("the sections placed");
    let references: String = held
        .iter()
        .enumerate()
        .map(|(number, held)| section_ref(&format!("R{number}"), &path(held)))
        .collect();
    let document = test("planets", &references);
    let root = root["id"].as_str().expect("the root's identifier");
    let peak = peak_of(async {
        let test = client
            .create_content(root, "test.xml", &document, None)
            .await;
        assert_eq!(test.status, StatusCode::CREATED, "{}", test.text());
    })
    .await;
    assert!(
        peak < 8 * MIB,
        "a test of 40 sections took {} MiB",
        peak / MIB
    );
}

/// Delivers three tests, each of which takes nearly all that one may, so that
/// the instance keeps one of them, and starts an attempt of each at once, for
/// which it reads the others.
async fn large_tests_take_no_more() {
    let tenant = Tenant::new(&[
        "content:read",
        "content:write",
        "deliveries:write",
        "attempts:write",
    ])
    .await;
    let client = &tenant.client;
    let tables = format!(
        "<qti-item-body><div>{}</div>",
        "a<table><tr><td/></tr></table>".repeat(28_000)
    );
    let mut tests = Vec::new();
    for number in 0..3 {
        let name = format!("mars-{number}");
        let large = item(&name, "Mars", None).replace("<qti-item-body>", &tables);
        let test = test(&format!("planets-{number}"), &item_ref("Q1", "mars.xml"));
        let documents = [("mars.xml", large), ("test.xml", test)];
        let created = client
            .create_each(&client.create_root().await, documents)
            .await;
        tests.push(created[1].clone());
    }
    let before = ALLOCATOR.current_usage();
    let mut deliveries = Vec::new();
    for test in &tests {
        deliveries.push(client.deliver_test(test).await);
    }
    let kept = ALLOCATOR.current_usage().saturating_sub(before);
    assert!(kept < 128 * MIB, "the tests kept take {} MiB", kept / MIB);
    let starts = deliveries.iter().map(async |delivery| {
        let candidate = &json!({ "candidate": "ada" });
        // One refused once it has waited for room is sent again.
        loop {
            let started = client.post_attempt_with(delivery, candidate, None).await;
            if started.header("retry-after").is_empty() {
                assert_eq!(started.status, StatusCode::CREATED, "{}", started.text());
                break;
            }
        }
    });
    let peak = peak_of(join_all(starts)).await;
    assert!(peak < 128 * MIB, "reading tests took {} MiB", peak / MIB);
}

/// The ends of attempts whose responses are nearly as long as they may be:
/// texts, and as many values as are counted the same.
async fn ends_of_long_responses_take_no_more() {
    let written = CandidateAttempt::start_of_package(&essays(ESSAY, 3)).await;
    let listed = CandidateAttempt::start_of_package(&essays(&essay_of_texts(), 1)).await;
    written.write_essays(&[2_000_000, 2_000_000, 190_000]).await;
    listed.view().await;
    let saved = listed.write_texts("I1", 27_000).await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    for attempt in [&written, &listed] {
        let peak = peak_of(async {
            let ended = attempt.end().await;
            assert_eq!(ended.status, StatusCode::OK, "{}", ended.text());
        })
        .await;
        assert!(peak < 32 * MIB, "ending took {} MiB", peak / MIB);
    }
}

/// Eight candidates' files of 2 MB at once, which arrive in packets of 1,448
/// bytes, as many as a packet of Ethernet carries over TCP.
async fn files_over_slow_lines_take_no_more() {
    let file = vec![0; 2_000_000];
    let first = CandidateAttempt::presenting(
        r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="file"/>"#,
        r#"<qti-upload-interaction response-identifier="RESPONSE"/>"#,
    )
    .await;
    let database = first.tenant.database();
    let begun = (0..8).map(async |number| {
        let attempt = first.start_for(&format!("candidate-{number}")).await;
        attempt.view().await;
        let named = ("scan.pdf", "application/pdf");
        attempt
            .begin_upload(&database, "I1", ("upload-1", 0), named, b"a")
            .await
    });
    let mut uploads = join_all(begun).await;
    let peak = peak_of(async {
        for packet in file.chunks(1_448) {
            for upload in &mut uploads {
                upload.send(packet).await;
            }
            // The kernel reads each before the next arrives.
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        for answer in join_all(uploads.into_iter().map(|upload| upload.finish(b"a"))).await {
            assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
        }
    })
    .await;
    assert!(peak < 24 * MIB, "eight files took {} MiB", peak / MIB);
}

/// Four deliveries at once, each sending the CAT engine the three files of a
/// section, of 16 MiB each.
async fn adaptive_deliveries_created_at_once_take_no_more() {
    let engine = &draining_engine().await;
    let mut files = adaptive_package(&[adaptive_section("S1", engine, &["Q1", "Q2"])]);
    for (_, document) in files.iter_mut().filter(|(path, _)| path.contains(".xml")) {
        let text = String::from_utf8(document.clone()).expect("the document is text");
        let (named, listed): (String, String) = SECTION_FILES
            .map(|(element, path)| {
                (
                    format!(r#"<{element} identifier="file" href="{path}"/>"#),
                    format!(r#"<file href="{path}"/>"#),
                )
            })
            .into_iter()
            .unzip();
        *document = text
            .replace(
                r#"<qti-adaptive-settings-ref identifier="settings" href="cat/S1.json"/>"#,
                &named,
            )
            .replace(r#"<file href="cat/S1.json"/>"#, &listed)
            .into_bytes();
    }
    files.retain(|(path, _)| path != "cat/S1.json");
    files.extend(SECTION_FILES.map(|(_, path)| {
        let metadata = format!(r#"{{"a":"{}"}}"#, "a".repeat(16 * MIB - 8));
        (path.to_owned(), metadata.into_bytes())
    }));
    let tenant = adaptive_tenant().await;
    let import = tenant.client.import(&files).await;
    assert_eq!(import.status, StatusCode::CREATED, "{}", import.text());
    let test = import.json()["tests"][0]["id"].clone();
    let credentials = json!({
        "engine": engine,
        "client_id": "kernel",
        "client_secret": "secret",
        "token_endpoint": format!("{engine}token"),
    });
    let request = &delivery_request(test.as_str().expect("an identifier"), &[credentials]);
    drop((files, import));
    let creations = (0..4).map(async |_| {
        loop {
            let created = tenant
                .client
                .post_json("/v1/deliveries", request, None)
                .await;
            if created.header("retry-after").is_empty() {
                assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
                break;
            }
        }
    });
    let peak = peak_of(join_all(creations)).await;
    assert!(peak < 192 * MIB, "four deliveries took {} MiB", peak / MIB);
}

/// The URL of a CAT engine that keeps nothing of the sections it creates,
/// so that the memory counted is the kernel's: each has the items `Q1` and
/// `Q2`.
async fn draining_engine() -> String {
    let created = async |body: Body| {
        let mut parts = body.into_data_stream();
        while let Some(part) = parts.next().await {
            part.expect("the section arrives");
        }
        (
            StatusCode::CREATED,
            Json(json!({ "sectionIdentifier": "S" })),
        )
    };
    let token = json!({ "access_token": "token", "token_type": "Bearer", "expires_in": 3600 });
    let pool = json!({ "items": { "itemIdentifiers": ["Q1", "Q2"] } });
    let answer = |value: Value| async move || Json(value.clone());
    let routes = axum::Router::new()
        .route("/token", post(answer(token)))
        .route("/ims/cat/v1p0/sections", post(created))
        .route("/ims/cat/v1p0/sections/S", get(answer(pool)));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a port is free");
    let address = listener.local_addr().expect("the listener has an address");
    tokio::spawn(async move { axum::serve(listener, routes).await });
    format!("http://{address}/")
}

/// The most bytes that `work` held beside those held before it.
async fn peak_of<T>(work: impl Future<Output = T>) -> usize {
    let before = ALLOCATOR.current_usage();
    ALLOCATOR.reset_peak_usage();
    work.await;
    let peak = ALLOCATOR.peak_usage().saturating_sub(before);
    assert!(peak > 0, "nothing the work held was counted");
    peak
}
