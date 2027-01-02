//! Publications refused for the test they offer, those of a test with
//! adaptive sections, and the removal of a delivery no examination names.

use std::collections::BTreeSet;

use provatia_kernel_client::{DeliveryQuery, TestId};
use provatia_kernel_testing::IssuedCredential;
use provatia_kernel_testing::recording::RecordingProxy;
use provatia_platform::access::Role;
use provatia_platform::configuration;
use provatia_platform::examinations::publication;
use provatia_service_testing::http_client;
use provatia_test_cat_engine::{CLIENT_ID, CLIENT_SECRET, TestCatEngine};
use reqwest::header::{COOKIE, ORIGIN};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::cohort_scores::{PU_STD, cohort_package, standardised};
use crate::context::invalid_fields;
use crate::instance::{Answer, Instance, PUBLIC_URL, SECRET_KEY, SendChecked, Served};
use crate::support::{
    EXECUTABLE, OTHER_KEY, Published, Unserved, access_codes, adaptive_package, every_row,
    examination_members, examination_with_entries, from_now, kernel, numbered_package, open_window,
    organization_of, publish, signed_in_to, with_document,
};

/// A draft examination of one entry, of the test of a package, and who
/// prepares it.
pub(crate) struct Draft {
    instance: Instance,
    session: String,
    credential: IssuedCredential,
    examination: String,
}

impl Draft {
    /// The examination it is once published with `body`.
    pub(crate) async fn published_with(self, body: &Value) -> Published {
        let answer = self.publish_with(body).await;
        let signed_in = (self.instance, self.session, self.credential);
        Published::conducted(signed_in, self.examination, &answer).await
    }

    /// The answer of `served` to its publication with `body` and the
    /// idempotency key `key`.
    async fn publish_on(&self, served: &Served, key: &str, body: &Value) -> Answer {
        let path = format!("/v1/examinations/{}/publication", self.examination);
        http_client()
            .post(served.url().join(&path).expect("a path"))
            .header(
                COOKIE,
                format!("__Host-provatia-staff-session={}", self.session),
            )
            .header(ORIGIN, PUBLIC_URL.trim_end_matches('/'))
            .header("Idempotency-Key", key)
            .json(body)
            .send_checked()
            .await
    }

    /// The draft of the test of the package of `files`.
    pub(crate) async fn of(files: &[(String, Vec<u8>)]) -> Self {
        Self::through(provatia_kernel_testing::kernel_url().as_str(), files).await
    }

    /// As [`Self::of`], on an instance that reaches the kernel at
    /// `kernel_url`, as through a proxy.
    pub(crate) async fn through(kernel_url: &str, files: &[(String, Vec<u8>)]) -> Self {
        Self::created(kernel_url, (files, 1)).await
    }

    /// As [`Self::of`], with `entries` entries.
    pub(crate) async fn entering(files: &[(String, Vec<u8>)], entries: usize) -> Self {
        let kernel_url = provatia_kernel_testing::kernel_url();
        Self::created(kernel_url.as_str(), (files, entries)).await
    }

    async fn created(kernel_url: &str, of: (&[(String, Vec<u8>)], usize)) -> Self {
        let roles = &[Role::Author, Role::Invigilator];
        let (instance, session, credential) =
            signed_in_to(Unserved::new(kernel_url).await, roles).await;
        let examination = examination_with_entries(&instance, &session, of, &open_window()).await;
        Self {
            instance,
            session,
            credential,
            examination,
        }
    }

    /// The answer to its publication with `body`.
    pub(crate) async fn publish_with(&self, body: &Value) -> Answer {
        self.instance
            .post(
                &format!("/v1/examinations/{}/publication", self.examination),
                &self.session,
                body,
            )
            .await
    }

    /// The examination, as an invigilator reads it.
    async fn read(&self) -> Value {
        self.instance
            .read(
                &format!("/v1/examinations/{}", self.examination),
                &self.session,
            )
            .await
    }

    /// The deliveries the kernel holds.
    async fn deliveries(&self) -> BTreeSet<String> {
        kernel(&self.credential)
            .list_deliveries(&DeliveryQuery::default())
            .await
            .expect("the tenant's deliveries")
            .data
            .into_iter()
            .map(|delivery| delivery.id.to_string())
            .collect()
    }

    /// Runs the removal of deliveries no examination names, as the queue
    /// does.
    async fn remove_due(&self) {
        let organization = organization_of(&self.instance).await;
        let url = provatia_kernel_testing::kernel_url();
        let tenant = self.instance.database.tenant(organization, url.as_str());
        publication::remove_due(&tenant.await)
            .await
            .expect("the deliveries are removed");
    }

    /// The publications asked of the kernel and not settled.
    async fn unsettled(&self) -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM publications")
            .fetch_one(&self.instance.database.pool)
            .await
            .expect("the publications")
    }

    /// Makes each publication one asked for 26 hours ago, which no test may
    /// wait for.
    async fn pass_a_day(&self) {
        sqlx::query("UPDATE publications SET due_at = due_at - interval '26 hours'")
            .execute(&self.instance.database.pool)
            .await
            .expect("the publications asked for earlier");
    }

    /// The audit records and the events of a publication.
    async fn recorded(&self) -> (i64, i64) {
        sqlx::query_as(
            "SELECT (SELECT count(*) FROM audit_records WHERE action = 'examination.publish'),
                    (SELECT count(*) FROM events WHERE type = 'examination.published')",
        )
        .fetch_one(&self.instance.database.pool)
        .await
        .expect("the records")
    }
}

/// The body of a publication with the credentials of `engine`, whose
/// client has the secret `secret`.
pub(crate) fn credentials(engine: &TestCatEngine, secret: &str) -> Value {
    json!({ "cat_engine_credentials": [{
        "engine": engine.url().as_str(),
        "client_id": CLIENT_ID,
        "client_secret": secret,
        "token_endpoint": engine.token_url().as_str(),
    }] })
}

/// platform/examinations#Test with a vendor-defined interaction
/// platform/events#Refused publication
#[tokio::test]
async fn a_test_with_a_vendor_defined_interaction_is_refused_naming_its_item() {
    let files = numbered_package("vendor", 1..=2);
    let files = with_document(&files, "items/q2.xml", |item| {
        let (before, rest) = item.split_once("<qti-item-body>").expect("a body");
        let (_, after) = rest.split_once("</qti-item-body>").expect("its end");
        format!(
            r#"{before}<qti-item-body><qti-custom-interaction response-identifier="RESPONSE" xmlns:v="urn:example:vendor"><v:canvas width="400"/></qti-custom-interaction></qti-item-body>{after}"#
        )
    });
    let draft = Draft::of(&files).await;

    let refused = publish(&draft.instance, &draft.session, &draft.examination).await;

    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let problem: Value = refused.json();
    assert_eq!(problem["code"], "content_not_deliverable", "{problem}");
    let error = &problem["errors"][0];
    assert_eq!(error["file"], "items/q2.xml", "{problem}");
    assert!(
        error["detail"].as_str().is_some_and(
            |detail| detail.contains("q2") && detail.contains("qti-custom-interaction")
        ),
        "{problem}"
    );
    assert_eq!(draft.read().await["state"], "draft");
    assert_eq!(draft.recorded().await, (0, 0));
    assert_eq!(draft.unsettled().await, 0);
}

/// platform/examinations#Version never stored
/// platform/examinations#Version deleted after the draft was made
#[tokio::test]
async fn a_test_version_that_the_item_bank_lacks_is_refused_by_its_name() {
    let draft = Draft::of(&cohort_package(PU_STD)).await;
    let test = draft.read().await["test"].clone();
    let never_stored = json!({ "id": test, "version": 7 });
    let mut members = examination_members(&never_stored, &open_window());
    members["cohort_scores"] = json!([standardised(500.0)]);

    let created = draft
        .instance
        .post("/v1/examinations", &draft.session, &members)
        .await;

    assert_eq!(invalid_fields(&created), ["/test_version"]);
    let listed = draft
        .instance
        .read("/v1/examinations", &draft.session)
        .await;
    assert_eq!(listed["data"].as_array().map(Vec::len), Some(1), "{listed}");

    let test = TestId::from(test.as_str().expect("the test").to_owned());
    kernel(&draft.credential)
        .delete_content(&test)
        .await
        .expect("the kernel deletes the test");

    let refused = publish(&draft.instance, &draft.session, &draft.examination).await;

    assert_eq!(invalid_fields(&refused), ["/test_version"]);
    assert_eq!(draft.read().await["state"], "draft");
    assert_eq!(draft.unsettled().await, 0);
}

/// platform/examinations#Outcome of text
#[tokio::test]
async fn a_test_with_an_outcome_no_mark_can_score_is_refused_naming_its_item() {
    let files = numbered_package("text", 1..=2);
    let files = with_document(&files, "items/q2.xml", |item| {
        let remark = r#"<qti-outcome-declaration identifier="REMARK" cardinality="single" base-type="string" external-scored="human"/>"#;
        item.replace("<qti-item-body>", &format!("{remark}<qti-item-body>"))
    });
    let draft = Draft::of(&files).await;

    let refused = publish(&draft.instance, &draft.session, &draft.examination).await;

    let problem = refused.json_with(StatusCode::UNPROCESSABLE_ENTITY);
    let errors = problem["errors"].as_array().expect("the errors");
    assert_eq!(errors.len(), 1, "{problem}");
    assert_eq!(errors[0]["field"], "/test");
    let detail = errors[0]["detail"].as_str().expect("a detail");
    assert!(
        detail.contains("q2") && detail.contains("REMARK"),
        "{detail}"
    );
    assert_eq!(draft.read().await["state"], "draft");
    assert_eq!(draft.unsettled().await, 0);
}

/// platform/examinations#Adaptive test published
#[tokio::test]
async fn an_adaptive_test_is_published_with_its_engines_credentials_kept_nowhere() {
    let engine = TestCatEngine::start().await;
    let draft = Draft::of(&adaptive_package(&engine)).await;
    // Served as a process, so that its log is read as an operator reads it.
    let served = Served::start(
        &draft.instance.database,
        EXECUTABLE,
        provatia_kernel_testing::kernel_url().as_str(),
        &[],
    )
    .await;

    let published = draft
        .publish_on(
            &served,
            "publish-adaptive",
            &credentials(&engine, CLIENT_SECRET),
        )
        .await;

    assert_eq!(published.status(), StatusCode::OK, "{}", published.text());
    let published: Value = published.json();
    assert_eq!(published["state"], "published");
    let named = published["delivery"].as_str().expect("a delivery");
    let delivery: Value = http_client()
        .get(
            provatia_kernel_testing::kernel_url()
                .join(&format!("/v1/deliveries/{named}"))
                .expect("a path"),
        )
        .bearer_auth(&draft.credential.secret)
        .send()
        .await
        .expect("the kernel answers")
        .json()
        .await
        .expect("the delivery");
    assert_eq!(delivery["cat_engines"], json!([engine.url().as_str()]));
    let secret = CLIENT_SECRET.to_lowercase();
    let rows = every_row(&draft.instance).await;
    assert!(!rows.contains(&secret));
    assert!(!rows.contains(&base16ct::lower::encode_string(secret.as_bytes())));
    let is_of_publication = |record: &Value| record.to_string().contains("/publication");
    served.logged(is_of_publication).await;
    let log = served.log();
    assert!(!log.iter().any(|line| line.contains(CLIENT_SECRET)));
}

/// services/secrets#Publication repeated across the replacement
#[tokio::test]
async fn a_publication_repeated_once_the_key_is_replaced_is_answered_as_the_first() {
    let draft = Draft::of(&provatia_service_testing::content::files()).await;
    let database = &draft.instance.database;
    let kernel = provatia_kernel_testing::kernel_url();
    let before = Served::start(database, EXECUTABLE, kernel.as_str(), &[]).await;
    let first = draft.publish_on(&before, "publish", &json!({})).await;
    assert_eq!(first.status(), StatusCode::OK, "{}", first.text());
    let keys = [
        (configuration::SECRET_KEY, OTHER_KEY),
        (configuration::SECOND_SECRET_KEY, SECRET_KEY),
    ];
    let replaced = database
        .command(EXECUTABLE, kernel.as_str())
        .arg("replace-key")
        .envs(keys)
        .output()
        .expect("the command ends");
    assert!(replaced.status.success());

    let after = Served::start(database, EXECUTABLE, kernel.as_str(), &keys).await;
    let again = draft.publish_on(&after, "publish", &json!({})).await;

    assert_eq!(again.status(), StatusCode::OK, "{}", again.text());
    assert_eq!(again.json::<Value>(), first.json::<Value>());
}

/// platform/examinations#CAT engine credentials missing
#[tokio::test]
async fn an_adaptive_test_without_credentials_is_refused_naming_its_engine() {
    let engine = TestCatEngine::start().await;
    let draft = Draft::of(&adaptive_package(&engine)).await;

    let refused = publish(&draft.instance, &draft.session, &draft.examination).await;

    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let problem: Value = refused.json();
    assert_eq!(problem["code"], "invalid_request", "{problem}");
    assert_eq!(problem["errors"][0]["field"], "/cat_engine_credentials");
    assert!(
        problem["errors"][0]["detail"]
            .as_str()
            .is_some_and(|detail| detail.contains(engine.url().as_str())),
        "{problem}"
    );
    assert_eq!(draft.read().await["state"], "draft");
    assert_eq!(draft.recorded().await, (0, 0));
}

/// platform/examinations#Publication repeated with other credentials
#[tokio::test]
async fn a_publication_repeated_with_another_secret_names_a_delivery_of_that_secret() {
    let engine = TestCatEngine::start().await;
    let draft = Draft::of(&adaptive_package(&engine)).await;
    let database = &draft.instance.database;
    database.fail_commits_writing("examinations").await;
    let failed = draft
        .publish_with(&credentials(&engine, CLIENT_SECRET))
        .await;
    database.allow_commits_writing("examinations").await;
    assert_eq!(
        failed.status(),
        StatusCode::INTERNAL_SERVER_ERROR,
        "{}",
        failed.text()
    );
    let first = draft.deliveries().await;
    assert_eq!(first.len(), 1);
    // From now on the engine accepts the second secret alone.
    engine.set_client_secret("another-s3cr3t");

    let published = draft
        .publish_with(&credentials(&engine, "another-s3cr3t"))
        .await;

    assert_eq!(published.status(), StatusCode::OK, "{}", published.text());
    let published: Value = published.json();
    assert_eq!(published["state"], "published");
    let named = published["delivery"].as_str().expect("a delivery");
    assert!(!first.contains(named));
    assert_eq!(draft.deliveries().await.len(), 2);
}

/// platform/examinations#Publication repeated with another end
///
/// The kernel creates a delivery whose answer is lost, the draft is
/// changed, and its publication repeated creates another.
#[tokio::test]
async fn a_delivery_no_examination_names_is_deleted_once_no_repeat_can_name_it() {
    let draft = Draft::of(&provatia_service_testing::content::files()).await;
    let database = &draft.instance.database;
    database.fail_commits_writing("examinations").await;
    publish(&draft.instance, &draft.session, &draft.examination).await;
    database.allow_commits_writing("examinations").await;
    let ending = draft
        .instance
        .patch(
            &format!("/v1/examinations/{}", draft.examination),
            &draft.session,
            &json!({ "ends_at": from_now(time::Duration::hours(5)) }),
        )
        .await;
    assert_eq!(ending.status(), StatusCode::OK);
    let published: Value = publish(&draft.instance, &draft.session, &draft.examination)
        .await
        .json();
    let named = published["delivery"].as_str().expect("a delivery");
    assert_eq!(draft.deliveries().await.len(), 2);

    draft.remove_due().await;
    assert_eq!(draft.deliveries().await.len(), 2, "a repeat could name it");
    draft.pass_a_day().await;
    draft.remove_due().await;

    assert_eq!(draft.deliveries().await, BTreeSet::from([named.to_owned()]));
    assert_eq!(draft.unsettled().await, 0);
    assert_eq!(draft.read().await["delivery"], named);
}

/// platform/examinations#Draft changed since it was read
#[tokio::test]
async fn a_draft_is_published_as_its_client_read_it_or_not_at_all() {
    let proxy = RecordingProxy::start().await;
    let files = provatia_service_testing::content::files();
    let draft = Draft::through(proxy.url().as_str(), &files).await;
    let path = format!("/v1/examinations/{}", draft.examination);
    let read = async || draft.instance.tag_of(&path, &draft.session).await;
    let renamed = async |title: &str| {
        let change = json!({ "title": title });
        let changed = draft.instance.patch(&path, &draft.session, &change).await;
        assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    };
    let publication = format!("{path}/publication");
    let publish_on = async |tag: Option<String>| {
        let of = (Method::POST, publication.as_str());
        draft
            .instance
            .replace(of, &draft.session, tag.as_deref(), &json!({}))
            .await
    };
    let refused = |answer: Answer| {
        assert_eq!(answer.status(), StatusCode::PRECONDITION_FAILED);
        assert_eq!(answer.json::<Value>()["code"], "precondition_failed");
    };

    let earlier = read().await;
    renamed("Changed before").await;
    refused(publish_on(earlier).await);
    assert_eq!(draft.deliveries().await.len(), 0);

    let held = proxy.hold_change("/deliveries");
    let tag = read().await;
    let (answer, ()) = tokio::join!(publish_on(tag), async {
        held.arrived().await;
        renamed("Changed meanwhile").await;
        held.release();
    });
    refused(answer);
    assert_eq!(draft.read().await["state"], "draft");
    assert_eq!(draft.recorded().await, (0, 0));

    let tag = read().await;
    for _ in 0..2 {
        assert_eq!(publish_on(tag.clone()).await.status(), StatusCode::OK);
    }
    assert_eq!(draft.recorded().await, (1, 1));
}

/// The delivery of a publication a day old is kept while a later one, whose
/// delivery may be among those listed, is at work.
#[tokio::test]
async fn no_delivery_is_deleted_while_a_publication_is_at_work() {
    let draft = Draft::of(&provatia_service_testing::content::files()).await;
    let database = &draft.instance.database;
    database.fail_commits_writing("examinations").await;
    publish(&draft.instance, &draft.session, &draft.examination).await;
    draft.pass_a_day().await;
    publish(&draft.instance, &draft.session, &draft.examination).await;
    database.allow_commits_writing("examinations").await;

    draft.remove_due().await;

    assert_eq!(draft.deliveries().await.len(), 1);
    assert_eq!(draft.unsettled().await, 2);
    let published = publish(&draft.instance, &draft.session, &draft.examination).await;
    assert_eq!(published.status(), StatusCode::OK);
}

/// The number and the reference of every entry of `published`, read a page
/// at a time.
async fn numbers(published: &Published) -> Vec<(String, i64)> {
    let mut read = Vec::new();
    let mut cursor: Option<String> = None;
    loop {
        let query = cursor.as_ref().map_or_else(
            || "?limit=100".to_owned(),
            |cursor| format!("?limit=100&cursor={cursor}"),
        );
        let page = read_page(published, &query).await;
        read.extend(page["data"].as_array().into_iter().flatten().map(|entry| {
            (
                entry["reference"].as_str().expect("a reference").to_owned(),
                entry["entry_number"].as_i64().expect("a number"),
            )
        }));
        match page["next_cursor"].as_str() {
            Some(next) => cursor = Some(next.to_owned()),
            None => return read,
        }
    }
}

/// The page of the entries of `published` that `query` asks for.
async fn read_page(published: &Published, query: &str) -> Value {
    published
        .instance
        .read(
            &format!("/v1/examinations/{}/entries{query}", published.examination),
            &published.session,
        )
        .await
}

/// platform/entries#Number read with the entry
#[tokio::test]
async fn an_entry_is_read_with_its_number_wherever_it_is_read() {
    let published = Published::with_entries(1).await;
    let entry = published.codes[0].0;
    let of_examination = |path: &str| format!("/v1/examinations/{}/{path}", published.examination);
    let listed = published
        .instance
        .read(&of_examination("entries"), &published.session)
        .await;
    let number = listed["data"][0]["entry_number"].clone();
    assert!(number.is_i64(), "{listed}");

    let (entered, token) = published.entered(entry).await;
    let admitted: Value = published.admit(entry).await.json();
    let observed = published
        .instance
        .read(&of_examination("observation"), &published.session)
        .await;
    let recorded = published
        .instance
        .read(
            &of_examination(&format!("entries/{entry}/record")),
            &published.session,
        )
        .await;
    let disclosed = published
        .instance
        .read(&of_examination("access-codes"), &published.session)
        .await;
    let started = published.start(&token).await;
    assert_eq!(started.status(), StatusCode::OK, "{}", started.text());
    let followed: Value = published
        .as_candidate(Method::GET, "/v1/entry", &token)
        .await
        .json();
    assert_eq!(published.close().await.status(), StatusCode::OK);
    published.completed(1).await;
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    let results = published
        .instance
        .read(&of_examination("results"), &administrator)
        .await;

    for (read, held) in [
        ("the entry entered", &entered["entry_number"]),
        ("the admission", &admitted["entry_number"]),
        ("the observation", &observed["data"][0]["entry_number"]),
        ("the record", &recorded["entry_number"]),
        ("the access codes", &disclosed["data"][0]["entry_number"]),
        ("the entry followed", &followed["entry_number"]),
        ("the results", &results["data"][0]["entry_number"]),
    ] {
        assert_eq!(held, &number, "{read}");
    }
}

/// platform/entries#Numbers at publication
/// platform/entries#Entry added after the publication
#[tokio::test]
async fn each_entry_is_given_a_number_at_random_that_no_other_of_its_examination_has() {
    let published = Published::of_package(&numbered_package("numbers", 1..=1), 200).await;

    let mut given = numbers(&published).await;
    given.sort();

    assert_eq!(given.len(), 200);
    let held: BTreeSet<i64> = given.iter().map(|(_, number)| *number).collect();
    assert_eq!(held.len(), 200, "no two the same");
    assert!(held.iter().all(|number| (1..=999_999).contains(number)));
    let in_order = given.windows(2).all(|pair| pair[0].1 <= pair[1].1);
    assert!(
        !in_order,
        "the numbers taken in the order of the names increase throughout"
    );

    let record = published
        .instance
        .post(
            "/v1/candidate-records",
            &published.session,
            &json!({ "name": "Candidate late", "reference": "2027-late" }),
        )
        .await
        .json_with(StatusCode::CREATED);
    published
        .instance
        .post(
            &format!("/v1/examinations/{}/entries", published.examination),
            &published.session,
            &json!({ "candidate_records": [record["id"]] }),
        )
        .await
        .json_with(StatusCode::OK);
    let late = numbers(&published)
        .await
        .into_iter()
        .find(|(reference, _)| reference == "2027-late")
        .expect("the entry added");
    assert!(!held.contains(&late.1), "{late:?}");
    let again = numbers(&published).await;
    assert!(again.contains(&late), "a number does not change");
}

/// platform/examinations#Practice test opened before its first sale
#[tokio::test]
async fn an_examination_is_published_before_its_first_candidate_who_enters_with_a_code() {
    let mut published = Published::with_entries(0).await;
    assert_eq!(published.read().await["state"], "published");

    let record = published
        .instance
        .post(
            "/v1/candidate-records",
            &published.session,
            &json!({ "name": "First buyer", "reference": "order-1" }),
        )
        .await
        .json_with(StatusCode::CREATED);
    published
        .instance
        .post(
            &format!("/v1/examinations/{}/entries", published.examination),
            &published.session,
            &json!({ "candidate_records": [record["id"]] }),
        )
        .await
        .json_with(StatusCode::OK);

    published.codes = access_codes(
        &published.instance,
        &published.session,
        &published.examination,
    )
    .await;
    let [(entry, _)] = published.codes[..] else {
        panic!("one entry has a code: {:?}", published.codes);
    };
    let (entered, _) = published.entered(entry).await;
    assert!(entered["entry_number"].is_u64(), "{entered}");
}

/// platform/examinations#Closed without a candidate
#[tokio::test]
async fn an_examination_to_which_nobody_was_added_is_closed() {
    let files = provatia_service_testing::content::files();
    let published = Published::by_administrator((&files, 0), &open_window()).await;

    let closed = published.close().await;

    assert_eq!(closed.status(), StatusCode::OK, "{}", closed.text());
    assert_eq!(published.read().await["state"], "closed");
    for list in ["results", "access-codes"] {
        let read = published
            .instance
            .read(
                &format!("/v1/examinations/{}/{list}", published.examination),
                &published.session,
            )
            .await;
        assert_eq!(read["data"], json!([]), "{list}");
    }
}
