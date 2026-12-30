//! What a request sends to the database and to the kernel, at two sizes of
//! the collection it reads or writes, as `docs/platform.md` states it.

use std::time::Duration;

use provatia_kernel_testing::recording::RecordingProxy;
use provatia_platform::access::Role;
use provatia_platform::candidates::erasures;
use provatia_platform::cohort_scoring;
use provatia_platform::kernel::Tenant;
use provatia_platform::score_reports;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::assembled_tests::imported_items;
use crate::candidate_exports::{document, exported};
use crate::cohort_scores::{
    PU_STD, cohort_package, computation_at_work, standardised, standardised_to,
};
use crate::corrected_scoring::KEYS;
use crate::exchanged_questions::exchange;
use crate::instance::{Answer, PlatformDatabase, SendChecked, Served};
use crate::pass_marks::scored_package;
use crate::result_of_attempt::score;
use crate::score_board::{board, started, with_board};
use crate::support::{
    EXECUTABLE, Published, Unserved, attempts, end, essay_package, examination_of, hold_next_page,
    import_package, numbered_package, open_window, package_of, publish, taken_attempt, the_attempt,
    timed_package, with_test, within, work_done, write_essay_and_end,
};
use crate::tests_from_templates::{WITH_PAGES, filled, made};

/// The entries of an examination compared with one: a page of a list.
const MANY: usize = 100;

/// What an operation sent: its statements, as
/// [`PlatformDatabase::statements_of`] gives them, and its requests to the
/// kernel, sorted, each with its identifiers and its cursor left out.
#[derive(Debug, PartialEq, Eq)]
struct Cost {
    statements: Vec<String>,
    requests: Vec<String>,
}

/// A published examination whose instance's statements and requests to the
/// kernel are read.
struct Counted {
    proxy: RecordingProxy,
    published: Published,
    /// The entry token of each entry entered, in the order of its code.
    entry_tokens: Vec<String>,
}

impl Counted {
    /// An examination of the planets test with `entries` entries, published.
    async fn with_entries(entries: usize) -> Self {
        Self::of_package(&provatia_service_testing::content::files(), entries).await
    }

    /// An examination of the test of the package of `files` with `entries`
    /// entries, published.
    async fn of_package(files: &[(String, Vec<u8>)], entries: usize) -> Self {
        Self::of_members(files, entries, &open_window()).await
    }

    /// As [`Self::of_package`], the examination created with `members`.
    async fn of_members(files: &[(String, Vec<u8>)], entries: usize, members: &Value) -> Self {
        let roles = [Role::Author, Role::Invigilator];
        Self::as_staff((files, entries), members, &roles).await
    }

    /// As [`Self::of_members`], created and conducted by staff with `roles`.
    async fn as_staff(
        content: (&[(String, Vec<u8>)], usize),
        members: &Value,
        roles: &[Role],
    ) -> Self {
        let proxy = RecordingProxy::start().await;
        let database = PlatformDatabase::create_logged().await;
        let instance = Unserved::on(database, proxy.url().as_str());
        let published = Published::as_staff(instance, content, members, roles).await;
        Self {
            proxy,
            published,
            entry_tokens: Vec::new(),
        }
    }

    /// As [`Self::with_entries`], with every entry waiting.
    async fn waiting(entries: usize) -> Self {
        let mut counted = Self::with_entries(entries).await;
        for (entry, _) in &counted.published.codes {
            let token = counted.published.enter(*entry).await;
            counted.entry_tokens.push(token);
        }
        counted
    }

    /// As [`Self::waiting`], with every entry admitted and its attempt
    /// started.
    async fn admitted(entries: usize) -> Self {
        let counted = Self::waiting(entries).await;
        let admitted = counted.published.act("admission").await;
        let report: Value = admitted.json();
        assert_eq!(report["admitted"], entries, "{report}");
        counted.start_each().await;
        counted
    }

    /// Starts the attempt of each admitted entry, as its candidate.
    async fn start_each(&self) {
        for token in &self.entry_tokens {
            let started = self.published.start(token).await;
            assert_eq!(started.status(), StatusCode::OK, "{}", started.text());
        }
    }

    /// The organisation with its tenant in the kernel, the requests to which
    /// are read, as the worker of another instance reaches both.
    async fn tenant(&self) -> Tenant {
        let organization = self.published.organization().await;
        let database = &self.published.instance.database;
        database
            .tenant(organization, self.proxy.url().as_str())
            .await
    }

    /// What `operation` returns, and what it sends.
    async fn cost_of<T>(&self, operation: impl Future<Output = T>) -> (T, Cost) {
        let before = self.proxy.recorded().len();
        let (returned, statements) = self
            .published
            .instance
            .database
            .statements_of(operation)
            .await;
        let requests = self.requests_since(before);
        (
            returned,
            Cost {
                statements,
                requests,
            },
        )
    }

    /// The answer to `request`, which must succeed, and what it sent: the
    /// number of its statements, as [`PlatformDatabase::count_of`] counts
    /// them, and its requests to the kernel.
    async fn count_of(
        &self,
        request: impl Future<Output = Answer>,
    ) -> (Answer, (usize, Vec<String>)) {
        let before = self.proxy.recorded().len();
        let (answer, statements) = self.published.instance.database.count_of(request).await;
        assert!(answer.status().is_success(), "{}", answer.text());
        (answer, (statements, self.requests_since(before)))
    }

    /// The requests that reached the kernel after the first `before`, as a
    /// [`Cost`] holds them.
    fn requests_since(&self, before: usize) -> Vec<String> {
        let mut requests: Vec<String> = self.proxy.recorded()[before..]
            .iter()
            // The follower's waiting read is no request's.
            .filter(|request| request.path != "/v1/events")
            .map(|request| {
                let segments = request.path.split('/').map(|segment| {
                    // An identifier is a prefix, `_`, and 26 symbols.
                    match segment.split_once('_') {
                        Some((prefix, random)) if random.len() == 26 => prefix,
                        _ => segment,
                    }
                });
                let path = segments.collect::<Vec<_>>().join("/");
                format!("{} {path}", request.method)
            })
            .collect();
        requests.sort_unstable();
        requests
    }
}

#[tokio::test]
async fn an_observation_sends_the_same_for_one_open_attempt_as_for_a_hundred() {
    let mut sent = Vec::new();
    for entries in [1, MANY] {
        let counted = Counted::admitted(entries).await;
        let (observed, cost) = counted.cost_of(counted.published.observe()).await;
        let observed = observed["data"].as_array().expect("the entries").clone();
        assert_eq!(observed.len(), entries);
        for entry in &observed {
            assert_eq!(entry["attempt"]["state"], "in_progress", "{entry}");
        }
        sent.push(cost);
    }
    assert_eq!(sent[0], sent[1]);
    assert_eq!(
        sent[0].requests, ["GET /v1/deliveries/dlv/attempts"; 2],
        "a page of the attempts in progress, and one of those suspended"
    );
}

/// What a room's screen reads of an examination of `entries` open attempts:
/// its counts, and a page of those who write.
async fn room_read(entries: usize) -> (Value, Cost) {
    let counted = Counted::admitted(entries).await;
    let published = &counted.published;
    let path = format!("/v1/examinations/{}/observation", published.examination);
    let reads = async {
        let counts = published
            .instance
            .read(&format!("{path}/counts"), &published.session)
            .await;
        published
            .instance
            .read(&format!("{path}?standing=writing"), &published.session)
            .await;
        counts
    };
    counted.cost_of(reads).await
}

#[tokio::test]
async fn the_counts_of_an_observation_and_a_page_of_one_standing_send_the_same_for_one_as_for_a_hundred()
 {
    let (one, of_one) = room_read(1).await;
    let (many, of_many) = room_read(MANY).await;

    assert_eq!(
        (one["writing"].clone(), many["writing"].clone()),
        (json!(1), json!(MANY))
    );
    assert_eq!(of_one, of_many);
    assert_eq!(
        of_one.requests, ["GET /v1/deliveries/dlv/attempts"; 2],
        "one reading of the attempts in progress and of those suspended, for both"
    );
}

/// Three statements authenticate the request, and eight answer it: the
/// roles, the entry, what the invigilator's assignments cover, the end of the
/// examination, the record, and the credential, in one transaction. Since when
/// it waits is read of an entry that waits.
#[tokio::test]
async fn an_observation_of_one_entry_sends_11_statements_and_asks_for_its_attempt_alone() {
    let counted = Counted::admitted(3).await;
    let published = &counted.published;
    let path = format!(
        "/v1/examinations/{}/entries/{}/observation",
        published.examination,
        published.entry()
    );
    let (_, cost) = counted
        .cost_of(published.instance.read(&path, &published.session))
        .await;
    assert_eq!(cost.statements.len(), 11, "{:#?}", cost.statements);
    assert_eq!(cost.requests, ["GET /v1/attempts/att"]);
}

#[tokio::test]
async fn the_observations_of_one_moment_share_one_reading_of_the_kernel() {
    let counted = Counted::admitted(1).await;
    let published = &counted.published;
    let (_, alone) = counted.cost_of(published.observe()).await;
    // The reading of the observation before may answer none of these.
    published.act("suspension").await;
    let (_, together) = counted
        .cost_of(futures_util::future::join_all(
            (0..5).map(|_| published.observe()),
        ))
        .await;
    assert_eq!(together.requests, alone.requests);
}

#[tokio::test]
async fn a_close_sends_the_same_for_one_waiting_entry_as_for_a_hundred() {
    let mut sent = Vec::new();
    for entries in [1, MANY] {
        let counted = Counted::waiting(entries).await;
        let (closed, cost) = counted.cost_of(counted.published.close()).await;
        assert_eq!(closed.status(), StatusCode::OK);
        for entry in counted.published.entries().await {
            assert_eq!(entry["state"], "refused");
        }
        sent.push(cost);
    }
    assert_eq!(sent[0], sent[1]);
}

/// The statements, in transactions, and the requests to the kernel of each
/// request of a candidate, from the access code to the end page, in an
/// examination of `entries` entries that wait.
async fn candidates_requests(entries: usize) -> Vec<(&'static str, usize, Vec<String>)> {
    let counted = Counted::with_entries(entries).await;
    let published = &counted.published;
    let mut sent = Vec::new();
    // It makes the instance read the test, which it then keeps.
    let (_, cost) = counted.count_of(entered(published)).await;
    sent.push(("first access code", cost));
    for (entry, _) in &published.codes[1..] {
        published.enter(*entry).await;
    }
    let (entered, cost) = counted.count_of(entered(published)).await;
    sent.push(("access code", cost));
    let entered: Value = entered.json();
    let token = entered["entry_token"].as_str().expect("an entry token");
    let follow = |path| published.as_candidate(Method::GET, path, token);
    sent.push(("entry", counted.count_of(follow("/v1/entry")).await.1));
    let wait = follow("/v1/entry?seen=waiting&wait=1");
    sent.push(("entry after a wait", counted.count_of(wait).await.1));
    published.act("admission").await;
    let (started, cost) = counted.count_of(published.start(token)).await;
    sent.push(("start", cost));
    sent.push((
        "entry with its attempt",
        counted.count_of(follow("/v1/entry")).await.1,
    ));
    let reissued = "/v1/entry/candidate-session-tokens";
    let (reissued, cost) = counted
        .count_of(published.as_candidate(Method::POST, reissued, token))
        .await;
    sent.push(("session token", cost));
    let (started, reissued): (Value, Value) = (started.json(), reissued.json());
    let session = reissued["candidate_session_token"]
        .as_str()
        .expect("a token");
    end(session, started["attempt"].as_str().expect("an attempt")).await;
    within(Duration::from_secs(60), || async {
        let read: Value = follow("/v1/entry").await.json();
        read["state"] == "completed"
    })
    .await;
    let ended = follow("/v1/entry?seen=admitted&wait=1");
    sent.push(("end page", counted.count_of(ended).await.1));
    sent.into_iter()
        .map(|(request, (statements, requests))| (request, statements, requests))
        .collect()
}

/// As [`candidates_requests`], the requests of a candidate after their
/// attempt, in an examination of `entries` entries whose candidates read
/// their score and responses and keep or cancel their result, which is
/// released as it is kept, with a score report: the result to choose, the
/// choice, the results, a review, and the report and its document.
async fn chosen_requests(entries: usize) -> Vec<(&'static str, usize, Vec<String>)> {
    let mut members = open_window();
    members["admitted_by"] = json!("automatic");
    members["results_released"] = json!("at_completion");
    members["candidates_read"] = json!("score_and_responses");
    members["candidates_may_cancel"] = json!(true);
    members["score_reports"] = json!(true);
    let files = provatia_service_testing::content::files();
    let counted = Counted::as_staff((&files, entries), &members, &[Role::Administrator]).await;
    let published = &counted.published;
    let token = published.enter(published.codes[0].0).await;
    let (session, attempt) = taken_attempt(published, &token).await;
    end(&session, &attempt).await;
    let candidate = |method, path| published.as_candidate(method, path, &token);
    within(Duration::from_secs(60), || async {
        let read: Value = candidate(Method::GET, "/v1/entry").await.json();
        read["state"] == "completed"
    })
    .await;
    let mut sent = Vec::new();
    let to_choose = candidate(Method::GET, "/v1/entry/choice");
    sent.push(("result to choose", counted.count_of(to_choose).await.1));
    let chosen = format!("/v1/entry/attempts/{attempt}/choice");
    let kept = published
        .instance
        .request(Method::POST, &chosen)
        .bearer_auth(&token)
        .json(&json!({ "choice": "kept" }))
        .send_checked();
    sent.push(("choice", counted.count_of(kept).await.1));
    // The queue issues the report, and a count puts the queue off.
    let deadline = tokio::time::Instant::now() + Duration::from_secs(60);
    let number = loop {
        let read: Value = candidate(Method::GET, "/v1/entry/results").await.json();
        if let Some(number) = read["results"][0]["report_number"].as_str() {
            break number.to_owned();
        }
        assert!(tokio::time::Instant::now() < deadline, "{read}");
        tokio::time::sleep(Duration::from_millis(250)).await;
    };
    let results = candidate(Method::GET, "/v1/entry/results");
    sent.push(("results", counted.count_of(results).await.1));
    let review = format!("/v1/entry/attempts/{attempt}/candidate-session-tokens");
    let review = published.as_candidate(Method::POST, &review, &token);
    sent.push(("review", counted.count_of(review).await.1));
    let document = format!("/v1/entry/reports/{number}/document");
    let document = published
        .instance
        .request(Method::POST, &document)
        .bearer_auth(&token)
        .json(&json!({ "language": "en", "time_zone": "Europe/London" }))
        .send_checked();
    sent.push(("report's document", counted.count_of(document).await.1));
    sent.into_iter()
        .map(|(request, (statements, requests))| (request, statements, requests))
        .collect()
}

/// An instance that starts lists the organisations, claims the queue, and
/// makes the reader of its follower within its first seconds.
#[tokio::test]
async fn an_instance_that_answers_no_request_counts_no_statement() {
    let counted = Counted::with_entries(1).await;
    let database = &counted.published.instance.database;
    let ((), sent) = database
        .count_of(async {
            let kernel = provatia_kernel_testing::kernel_url();
            let _served = Served::start(database, EXECUTABLE, kernel.as_str(), &[]).await;
            tokio::time::sleep(Duration::from_secs(5)).await;
        })
        .await;
    assert_eq!(sent, 0);
}

/// A computation of cohort scores at work as a count begins, which the
/// kernel answers a second later.
#[tokio::test]
async fn work_begun_before_a_count_is_no_part_of_it() {
    let database = PlatformDatabase::create_logged().await;
    let (_proxy, published, at_work) = computation_at_work(database).await;
    let database = &published.instance.database;
    let (((), sent), ()) = tokio::join!(
        database.count_of(tokio::time::sleep(Duration::from_secs(5))),
        async {
            tokio::time::sleep(Duration::from_secs(1)).await;
            at_work.release();
        }
    );
    assert_eq!(sent, 0);
}

/// The answer to the access code of the first entry of `published`.
async fn entered(published: &Published) -> Answer {
    published.instance.enter(&published.codes[0].1).await
}

/// Each request of a candidate sends as many statements, and as many
/// requests to the kernel, in an examination of a hundred entries as in one
/// of one, and no more than counted here: a waiting request reads the entry
/// once more when woken or when its wait elapses.
#[tokio::test]
async fn a_candidates_requests_send_as_many_statements_for_a_hundred_entries_as_for_one() {
    let mut one = candidates_requests(1).await;
    one.extend(chosen_requests(1).await);
    let mut many = candidates_requests(MANY).await;
    many.extend(chosen_requests(MANY).await);
    assert_eq!(one, many);
    let counts: Vec<(&str, usize, usize)> = many
        .iter()
        .map(|(request, statements, requests)| (*request, *statements, requests.len()))
        .collect();
    assert_eq!(
        counts,
        [
            ("first access code", 19, 2),
            ("access code", 18, 0),
            ("entry", 7, 0),
            ("entry after a wait", 14, 0),
            ("start", 23, 1),
            ("entry with its attempt", 7, 0),
            ("session token", 10, 2),
            ("end page", 8, 0),
            ("result to choose", 8, 1),
            ("choice", 25, 2),
            ("results", 9, 1),
            ("review", 8, 1),
            ("report's document", 5, 0),
        ]
    );
}

/// The end page of a terminated attempt waits up to 55 seconds for the
/// platform to learn who ended it, with one waiting request for its entry,
/// which sends as many statements held 2 seconds as held 1, and nothing to
/// the kernel: 14 in that minute.
#[tokio::test]
async fn an_end_page_sends_as_many_statements_waiting_2_seconds_for_the_end_as_1() {
    let counted = Counted::admitted(1).await;
    let mut sent = Vec::new();
    for wait in [1, 2] {
        let path = format!("/v1/entry?seen=admitted&wait={wait}");
        let waiting = counted
            .published
            .as_candidate(Method::GET, &path, &counted.entry_tokens[0]);
        sent.push(counted.count_of(waiting).await.1);
    }
    assert_eq!(sent[0], sent[1]);
    assert_eq!(sent[0], (14, Vec::new()));
}

/// Closes the examination of `published`, and waits until the attempt of each
/// of its `entries` entries is completed and the right answers are counted,
/// which reads the results and would else be counted with what follows.
async fn close(published: &Published, entries: usize) {
    assert_eq!(published.close().await.status(), StatusCode::OK);
    published
        .completed(i64::try_from(entries).expect("a count"))
        .await;
    work_done(&published.instance, "right_answers").await;
}

/// An examination of `entries` entries, each of which has completed its
/// attempt, closed, with an administrator's staff session.
async fn closed(entries: usize) -> (Counted, String) {
    let counted = Counted::admitted(entries).await;
    let published = &counted.published;
    close(published, entries).await;
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    (counted, administrator)
}

/// What an administrator's GET of `path` below the examination sends, once
/// each of its `entries` entries has completed its attempt.
async fn read_of_completed(entries: usize, path: &str) -> Cost {
    let (counted, administrator) = closed(entries).await;
    let published = &counted.published;
    let path = format!("/v1/examinations/{}/{path}", published.examination);
    let (answer, cost) = counted
        .cost_of(published.instance.get(&path, &administrator))
        .await;
    assert_eq!(answer.status(), StatusCode::OK, "{path}");
    cost
}

#[tokio::test]
async fn a_publication_sends_the_same_for_one_entry_as_for_a_hundred() {
    let mut sent = Vec::new();
    for entries in [1, MANY] {
        let counted = Counted::with_entries(entries).await;
        let published = &counted.published;
        let entered = published.entries().await;
        let records: Vec<&Value> = entered
            .iter()
            .map(|entry| &entry["candidate_record"])
            .collect();
        let draft = published.another_examination("Mars, resit", &records).await;
        let (answer, cost) = counted
            .cost_of(publish(&published.instance, &published.session, &draft))
            .await;
        assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
        sent.push(cost);
    }
    assert_eq!(sent[0], sent[1]);
}

#[tokio::test]
async fn the_settings_of_entries_ask_for_their_tests_description_once() {
    let counted = Counted::of_package(&timed_package(1..=1, 3_600), 2).await;
    let published = &counted.published;
    let mut sent = Vec::new();
    for (entry, _) in &published.codes {
        let path = format!("/v1/examinations/{}/entries/{entry}", published.examination);
        let given = json!({ "additional_seconds": { "timed": 60 } });
        let tag = published.instance.tag_of(&path, &published.session).await;
        let (answer, cost) = counted
            .cost_of(published.instance.patch_tagged(
                &path,
                &published.session,
                tag.as_deref(),
                &given,
            ))
            .await;
        assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
        sent.push(cost.requests);
    }
    assert_eq!(
        sent,
        [
            vec!["GET /v1/content/tst/versions/1/description".to_owned()],
            Vec::new()
        ]
    );
}

/// The first release revokes the tokens of each attempt, which the kernel
/// takes one a request.
#[tokio::test]
async fn a_release_sends_the_same_statements_for_one_entry_as_for_a_hundred() {
    let mut sent = Vec::new();
    for entries in [1, MANY] {
        let (counted, administrator) = closed(entries).await;
        let release = counted.published.release(&administrator, None);
        let (answer, cost) = counted.cost_of(release).await;
        assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
        let revoked = vec!["DELETE /v1/attempts/att/candidate-session-tokens"; entries];
        assert_eq!(
            cost.requests,
            [
                revoked,
                vec!["GET /v1/deliveries/dlv", "PATCH /v1/deliveries/dlv"]
            ]
            .concat()
        );
        sent.push(cost.statements);
    }
    assert_eq!(sent[0], sent[1]);
}

/// A check of the score reports of `entries` released entries, each of
/// whose attempts is completed, sends as many statements, and asks the
/// kernel for the test's description and a page of results. The entries are
/// queued without the queue, so that the instance's worker leaves them to
/// the count.
#[tokio::test]
async fn a_check_of_reports_sends_the_same_for_one_entry_as_for_a_hundred() {
    let mut sent = Vec::new();
    for entries in [1, MANY] {
        let (counted, administrator) = closed(entries).await;
        let published = &counted.published;
        let released = published.release(&administrator, None).await;
        assert_eq!(released.status(), StatusCode::OK, "{}", released.text());
        let pool = &published.instance.database.pool;
        for statement in [
            "UPDATE examinations SET score_reports = true",
            "INSERT INTO due_reports (organization_id, entry_id)
             SELECT organization_id, entry_id FROM entries",
        ] {
            sqlx::query(statement)
                .execute(pool)
                .await
                .expect("the reports are due");
        }
        let tenant = counted.tenant().await;
        let (checked, cost) = counted
            .cost_of(Box::pin(score_reports::settle_each(&tenant)))
            .await;
        checked.expect("the reports are checked");
        let issued: i64 = sqlx::query_scalar("SELECT count(*) FROM score_reports")
            .fetch_one(pool)
            .await
            .expect("the reports");
        assert_eq!(issued, i64::try_from(entries).expect("a count"));
        assert_eq!(
            cost.requests,
            [
                "GET /v1/content/tst/versions/1/description",
                "GET /v1/deliveries/dlv/results"
            ]
        );
        sent.push(cost.statements);
    }
    assert_eq!(sent[0], sent[1]);
}

/// The statements and the requests by which `cost` exceeds `fewer`.
fn exceeding(cost: &Cost, fewer: &Cost) -> (usize, usize) {
    (
        cost.statements.len() - fewer.statements.len(),
        cost.requests.len() - fewer.requests.len(),
    )
}

/// An admission of every waiting entry asks nothing of the kernel, in one
/// transaction; the kernel takes one attempt a request, and each attempt is
/// suspended and resumed in a transaction of its own.
#[tokio::test]
async fn an_act_on_every_attempt_sends_as_much_for_each_however_many_they_are() {
    let mut admissions = Vec::new();
    let mut sent = Vec::new();
    for entries in [1, 3, 5] {
        let counted = Counted::waiting(entries).await;
        let (admitted, cost) = counted.cost_of(counted.published.act("admission")).await;
        assert_eq!(admitted.status(), StatusCode::OK);
        admissions.push(cost);
        counted.start_each().await;
        let mut of_acts = Vec::new();
        for act in ["suspension", "resumption"] {
            let (answer, cost) = counted.cost_of(counted.published.act(act)).await;
            assert_eq!(answer.status(), StatusCode::OK, "{act}");
            of_acts.push(cost);
        }
        sent.push(of_acts);
    }
    assert_eq!(admissions[0], admissions[1]);
    assert_eq!(admissions[1], admissions[2]);
    assert_eq!(admissions[0].requests, [] as [&str; 0]);
    for (act, one) in sent[0].iter().enumerate() {
        let two_more = exceeding(&sent[1][act], one);
        assert_eq!(two_more.1, 2, "one request for each attempt");
        assert_eq!(exceeding(&sent[2][act], &sent[1][act]), two_more);
    }
}

/// What the copy of a candidate record entered in `examinations`
/// examinations sends, and then its erasure.
async fn copied_and_erased(examinations: usize) -> [(usize, Vec<String>); 2] {
    let counted = Counted::as_staff(
        (&provatia_service_testing::content::files(), 1),
        &open_window(),
        &[Role::Administrator],
    )
    .await;
    let published = &counted.published;
    let (instance, session) = (&published.instance, &published.session);
    let record = published.entries().await[0]["candidate_record"].clone();
    for number in 1..examinations {
        let title = format!("Other {number}");
        published.another_examination(&title, &[&record]).await;
    }
    let record = record.as_str().expect("a record");
    let held = document(&exported(published, session, record).await);
    let held = held["examinations"].as_array().map(Vec::len);
    assert_eq!(held, Some(examinations));
    let path = format!("/v1/candidate-records/{record}");
    let (_, copied) = counted
        .count_of(instance.get(&format!("{path}/export"), session))
        .await;
    let (erasure, erased) = counted.count_of(instance.delete(&path, session)).await;
    assert_eq!(erasure.status(), StatusCode::ACCEPTED);
    [copied, erased]
}

#[tokio::test]
async fn a_copy_of_a_candidate_sends_as_much_for_each_entry_and_an_erasure_the_same_for_all() {
    let [copied, erased] = copied_and_erased(1).await;
    let [copied_of_two, _] = copied_and_erased(2).await;
    let [copied_of_three, erased_of_three] = copied_and_erased(3).await;

    assert_eq!(
        copied_of_three.0 - copied_of_two.0,
        copied_of_two.0 - copied.0
    );
    assert_eq!(erased_of_three, erased);
}

#[tokio::test]
async fn an_export_reads_the_results_of_a_hundred_entries_in_one_request() {
    let path = "results/export";
    let [one, many] = [
        read_of_completed(1, path).await,
        read_of_completed(MANY, path).await,
    ];
    assert_eq!(one.statements, many.statements);
    assert_eq!(one.requests, ["GET /v1/deliveries/dlv/results"]);
    assert_eq!(many.requests, one.requests);
}

/// An export sends the rows of a hundred attempts before it asks for the
/// results of the next: its answer has begun when the kernel fails the
/// second request, and ends without its last chunk.
///
/// platform/results#Kernel gone during an export
#[tokio::test]
async fn an_export_sends_the_rows_of_a_hundred_attempts_before_it_reads_more() {
    let (counted, administrator) = closed(MANY + 1).await;
    let published = &counted.published;
    let path = format!("/v1/examinations/{}/results/export", published.examination);
    let first = counted.proxy.hold("/results");
    let request = published
        .instance
        .with_session(Method::GET, &path, &administrator)
        .send();
    let (answer, ()) = tokio::join!(request, async {
        first.arrived().await;
        let second = counted.proxy.hold("/results");
        first.release();
        second.arrived().await;
        second.refuse(json!({
            "type": "about:blank", "title": "Internal Server Error", "status": 500,
            "code": "internal_error", "detail": "the kernel failed",
        }));
    });
    let mut answer = answer.expect("an answer");
    assert_eq!(answer.status(), StatusCode::OK);
    let mut text = Vec::new();
    let ended = loop {
        match answer.chunk().await {
            Ok(Some(chunk)) => text.extend_from_slice(&chunk),
            ended => break ended,
        }
    };
    assert!(ended.is_err(), "the answer ends without its last chunk");
    let text = String::from_utf8(text).expect("UTF-8");
    assert_eq!(text.lines().count(), 1 + MANY, "{text}");
}

#[tokio::test]
async fn an_export_of_documents_asks_for_each_result_once_and_for_each_description_once() {
    let path = "results/documents";
    let [one, three] = [
        read_of_completed(1, path).await,
        read_of_completed(3, path).await,
    ];
    assert_eq!(one.statements, three.statements);
    let (results, others): (Vec<_>, Vec<_>) = three
        .requests
        .iter()
        .partition(|request| request.ends_with("/result"));
    assert_eq!(results.len(), 3, "{:?}", three.requests);
    let of_one: Vec<_> = one
        .requests
        .iter()
        .filter(|request| !request.ends_with("/result"))
        .collect();
    assert_eq!(others, of_one);
}

/// platform/results-documents#Kernel gone during the export
#[tokio::test]
async fn an_archive_the_kernel_leaves_unfinished_ends_before_its_directory() {
    let (counted, administrator) = closed(2).await;
    let published = &counted.published;
    let path = format!(
        "/v1/examinations/{}/results/documents",
        published.examination
    );
    let first = counted.proxy.hold("/result");
    let request = published
        .instance
        .with_session(Method::GET, &path, &administrator)
        .send();
    let (answer, ()) = tokio::join!(request, async {
        first.arrived().await;
        let second = counted.proxy.hold("/result");
        first.release();
        second.arrived().await;
        second.refuse(json!({
            "type": "about:blank", "title": "Internal Server Error", "status": 500,
            "code": "internal_error", "detail": "the kernel failed",
        }));
    });
    let mut answer = answer.expect("an answer");
    assert_eq!(answer.status(), StatusCode::OK);
    let mut archive = Vec::new();
    let ended = loop {
        match answer.chunk().await {
            Ok(Some(chunk)) => archive.extend_from_slice(&chunk),
            ended => break ended,
        }
    };
    assert!(ended.is_err(), "the answer ends without its last chunk");
    assert!(archive.starts_with(b"PK\x03\x04"), "the first document");
    let directory = b"PK\x01\x02";
    assert!(!archive.windows(4).any(|bytes| bytes == directory));
}

#[tokio::test]
async fn a_page_of_results_sends_the_same_for_one_entry_as_for_a_hundred() {
    let [one, many] = [
        read_of_completed(1, "results").await,
        read_of_completed(MANY, "results").await,
    ];
    assert_eq!(one, many);
    assert_eq!(one.requests, ["GET /v1/deliveries/dlv/results"]);
}

/// What a page of one entry's results, read by an administrator, the first
/// candidate's results, read once the examination is closed, and a
/// computation of the ranks send in an examination of `entries` entries that
/// ranks them by `SCORE`, whose candidates read their rank, once each has
/// completed its attempt.
async fn ranked_costs(entries: usize) -> [Cost; 3] {
    let mut members = open_window();
    members["candidates_read"] = json!("score");
    members["rank"] = json!({ "outcomes": ["SCORE"], "shown_to_candidates": true });
    let mut counted = Counted::of_members(
        &provatia_service_testing::content::files(),
        entries,
        &members,
    )
    .await;
    for (entry, _) in &counted.published.codes {
        let token = counted.published.enter(*entry).await;
        counted.entry_tokens.push(token);
    }
    assert_eq!(
        counted.published.act("admission").await.status(),
        StatusCode::OK
    );
    counted.start_each().await;
    let published = &counted.published;
    close(published, entries).await;
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    let released = published.release(&administrator, None).await;
    assert_eq!(released.status(), StatusCode::OK, "{}", released.text());
    let (_, token) = published.entered(published.codes[0].0).await;
    within(Duration::from_secs(30), || async {
        let read = published
            .as_candidate(Method::GET, "/v1/entry/results", &token)
            .await;
        read.json::<Value>()["rank"]["ranked"] == entries
    })
    .await;

    let page = format!("/v1/examinations/{}/results?limit=1", published.examination);
    let (staff, staff_cost) = counted
        .cost_of(published.instance.get(&page, &administrator))
        .await;
    assert_eq!(staff.status(), StatusCode::OK);
    assert_eq!(staff.json::<Value>()["data"][0]["rank"]["ranked"], entries);
    let (candidate, candidate_cost) = counted
        .cost_of(published.as_candidate(Method::GET, "/v1/entry/results", &token))
        .await;
    assert_eq!(candidate.json::<Value>()["rank"]["ranked"], entries);
    sqlx::query("UPDATE rankings SET due_at = now()")
        .execute(&published.instance.database.pool)
        .await
        .expect("the ranks are due");
    let ((), computation_cost) = counted.cost_of(published.compute_ranks()).await;
    [staff_cost, candidate_cost, computation_cost]
}

/// A rank is kept as results change, so that a read of it asks the kernel for
/// no other entry's result: 101 entries would take a second request of 100.
///
/// platform/performance#Rank read at two sizes
#[tokio::test]
async fn a_rank_is_read_and_computed_by_the_same_for_one_entry_as_for_a_hundred_and_one() {
    let [one, many] = [ranked_costs(1).await, ranked_costs(MANY + 1).await];
    assert_eq!(one, many);
    // The results of the entry's attempt alone; the test's description was
    // kept at the release.
    let [staff, candidate, computation] = one;
    for read in [staff, candidate] {
        assert_eq!(read.requests, ["GET /v1/deliveries/dlv/results"]);
    }
    assert_eq!(computation.requests, [""; 0]);
}

/// The files of a package of a test of `essays` essays, from `I1` on, which
/// declares the score `SCORE`.
fn package_of_essays(essays: usize) -> Vec<(String, Vec<u8>)> {
    let mut files = essay_package().into_iter();
    let essay = files.find(|(path, _)| path == "items/essay.xml");
    let (_, essay) = essay.expect("the essay");
    let essay = String::from_utf8(essay).expect("the essay is UTF-8");
    let items: Vec<_> = (1..=essays)
        .map(|number| {
            let item = essay.replace("examination-essay", &format!("essay-{number}"));
            (format!("items/essay-{number}.xml"), item)
        })
        .collect();
    let declared = r#"<qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/><qti-test-part"#;
    with_test(&package_of("essays", &items), |test| {
        test.replacen("<qti-test-part", declared, 1)
    })
}

/// The candidate of the admitted entry of `entry_token` sees each of the
/// `essays` essays of the test, and ends the attempt.
async fn see_essays_and_end(published: &Published, entry_token: &str, essays: usize) {
    let (token, attempt) = taken_attempt(published, entry_token).await;
    for number in 1..=essays {
        provatia_kernel_testing::move_to_item(&token, &attempt, &format!("I{number}")).await;
    }
    end(&token, &attempt).await;
}

/// The statements with which the follower applies a page of `completions`
/// completed attempts of an examination with `members`, each with `essays`
/// essays to mark, and its requests to the kernel for them.
async fn page_applied(completions: usize, essays: usize, members: &Value) -> Cost {
    // The first completion has the follower ask for the page that follows it,
    // which the proxy holds until the others are recorded.
    let files = package_of_essays(essays);
    let counted = Counted::of_members(&files, completions + 1, members).await;
    let Counted {
        proxy, published, ..
    } = &counted;
    let mut tokens = Vec::new();
    for (entry, _) in &published.codes {
        tokens.push(published.enter(*entry).await);
        assert_eq!(published.admit(*entry).await.status(), StatusCode::OK);
    }
    let page = hold_next_page(proxy).await;
    see_essays_and_end(published, &tokens[0], essays).await;
    page.arrived().await;
    for token in &tokens[1..] {
        see_essays_and_end(published, token, essays).await;
    }
    // None is due, whether or not the queue's worker has computed those the
    // first completion made due.
    published.compute_ranks().await;
    let before = proxy.recorded().len();
    let responses = i64::try_from((completions + 1) * essays).expect("a count");
    let database = &published.instance.database;
    let ((), mut transactions) = database
        .transactions_of(async {
            page.release();
            within(Duration::from_secs(30), || async {
                published.responses().await == responses
            })
            .await;
        })
        .await;
    let applying = transactions
        .iter()
        .position(|transaction| {
            transaction
                .iter()
                .any(|sql| sql.starts_with("UPDATE kernel_positions"))
        })
        .expect("the page is applied");
    // What follows it is the next read's.
    transactions.truncate(applying + 1);
    Cost {
        statements: transactions.into_iter().flatten().collect(),
        requests: counted.requests_since(before),
    }
}

#[tokio::test]
async fn a_page_of_completions_is_applied_by_the_statements_of_one() {
    const COMPLETIONS: usize = 10;
    let members = open_window();
    let [one, page] = [
        page_applied(1, 1, &members).await,
        page_applied(COMPLETIONS, 1, &members).await,
    ];
    assert_eq!(one.statements, page.statements);
    // For each completion its tokens and its result, which says what it
    // awaits; the essay's description was read for the completion before.
    let of_each = |completions: usize| {
        [
            "DELETE /v1/attempts/att/candidate-session-tokens",
            "GET /v1/attempts/att/result",
        ]
        .map(|request| vec![request; completions])
        .concat()
    };
    assert_eq!(one.requests, of_each(1));
    assert_eq!(page.requests, of_each(COMPLETIONS));
}

/// What an administrator's read of a result sends, whose `essays` essays have
/// a score each, given one after the other, each a revision of it.
async fn scored_result_read(essays: usize) -> Cost {
    let counted = Counted::of_package(&package_of_essays(essays), 1).await;
    let published = &counted.published;
    let entry = published.codes[0].0;
    let token = published.enter(entry).await;
    assert_eq!(published.admit(entry).await.status(), StatusCode::OK);
    see_essays_and_end(published, &token, essays).await;
    published.completed(1).await;
    let attempt = the_attempt(published).await;
    for essay in 1..=essays {
        score(published, &attempt, &format!("I{essay}"), 4.0).await;
    }
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    let path = format!("/v1/attempts/{attempt}/result");
    let read = published.instance.get(&path, &administrator);
    let (read, cost) = counted.cost_of(read).await;
    let read: Value = read.json();
    let revisions = read["revisions"].as_array().map(Vec::len);
    assert_eq!(revisions, Some(essays + 1), "{read}");
    cost
}

/// The kernel gives one revision of a result a request.
#[tokio::test]
async fn a_result_is_read_by_the_same_statements_for_three_scores_as_for_one() {
    let [one, three] = [scored_result_read(1).await, scored_result_read(3).await];
    assert_eq!(one.statements, three.statements);
    let of = |earlier: usize| {
        let mut requests = ["result", "result/answers"].map(str::to_owned).to_vec();
        requests.extend((1..=earlier).map(|number| format!("result/revisions/{number}")));
        requests
            .iter()
            .map(|path| format!("GET /v1/attempts/att/{path}"))
            .collect::<Vec<_>>()
    };
    assert_eq!(one.requests, of(1));
    assert_eq!(three.requests, of(3));
}

/// platform/performance#Attempt of 36 responses to mark
#[tokio::test]
async fn a_completion_with_36_essays_is_applied_by_what_applies_one_with_a_single_essay() {
    let members = open_window();
    let [one, many] = [
        page_applied(1, 1, &members).await,
        page_applied(1, 36, &members).await,
    ];
    assert_eq!(one, many);
}

/// A computation of ranks reads the outcomes kept of every attempt of the
/// examination, which a page of events leaves to the queue.
///
/// platform/performance#Completions in an examination that ranks
#[tokio::test]
async fn a_page_of_completions_reads_the_outcomes_of_no_attempt_where_the_examination_ranks() {
    const COMPLETIONS: usize = 10;
    let mut members = open_window();
    members["rank"] = json!({ "outcomes": ["SCORE"], "shown_to_candidates": false });
    let [one, page] = [
        page_applied(1, 1, &members).await,
        page_applied(COMPLETIONS, 1, &members).await,
    ];
    assert_eq!(one.statements, page.statements);
    assert!(
        page.statements
            .iter()
            .any(|sql| sql.contains("INTO rankings")),
        "the page changes what the ranks depend on"
    );
    let reading: Vec<&String> = page
        .statements
        .iter()
        .filter(|sql| sql.starts_with("SELECT") && sql.contains("numeric_outcomes"))
        .collect();
    assert_eq!(reading, [""; 0]);
}

/// The topics of a test's items, whose scores its candidates read, are asked
/// for together, and so are the points of the question sets of a page.
#[tokio::test]
async fn a_test_of_five_items_is_assembled_by_the_requests_that_assemble_one_of_a_single_item() {
    let counted = Counted::with_entries(1).await;
    let published = &counted.published;
    let files = numbered_package("assembled", 1..=5);
    let (instance, session) = (&published.instance, &published.session);
    let imported: Value = import_package(instance, session, &files).await.json();
    let items: Vec<Value> = imported["content"]
        .as_array()
        .expect("the content imported")
        .iter()
        .filter(|content| content["kind"] == "item")
        .map(|item| json!({ "item": item["id"] }))
        .collect();
    let assembly = |count: usize| {
        json!({
            "title": "Numbers",
            "navigation_mode": "nonlinear",
            "scores_shown": {
                "total_label": "Total",
                "each": "topic",
                "without_topic_label": "Other",
            },
            "parts": [{
                "title": "Numbers",
                "sections": [{ "title": "Numbers", "items": items[..count] }],
            }],
        })
    };
    // The instance keeps the description of each item once it has read it.
    instance
        .post("/v1/tests", session, &assembly(5))
        .await
        .json_with(StatusCode::CREATED);
    let mut sent = Vec::new();
    for count in [1, 5] {
        let assembly = assembly(count);
        let request = instance.post("/v1/tests", session, &assembly);
        let (_, assembled) = counted.count_of(request).await;
        let numbers = json!({ "title": "Numbers", "items": items[..count] });
        instance
            .post("/v1/question-sets", session, &numbers)
            .await
            .json_with(StatusCode::CREATED);
        // A question set more each time.
        let path = "/v1/content?kind=section";
        let (_, listed) = counted.cost_of(instance.read(path, session)).await;
        sent.push((assembled, listed));
    }
    assert_eq!(sent[0], sent[1]);
}

/// A test from a template is made with as many statements for one question
/// and one set as for three of each, and asks the kernel once for each
/// question that is new to the instance.
#[tokio::test]
async fn a_test_from_a_template_sends_the_same_statements_however_many_questions_fill_it() {
    let counted = Counted::with_entries(1).await;
    let published = &counted.published;
    let (instance, session) = (&published.instance, &published.session);
    let points = [20, 5, 5, 4, 4, 4, 4, 4].map(|points| (points, "A"));
    let package = scored_package(&points);
    let items = imported_items(instance, session, &package).await;
    let mut sent = Vec::new();
    for (alone, in_sets) in [(&items[..1], &items[1..2]), (&items[2..5], &items[5..])] {
        let mut questions: Vec<Value> = alone.iter().map(|item| json!({ "item": item })).collect();
        for item in in_sets {
            let stated = json!({ "title": "Kinship", "items": [{ "item": item }] });
            let stored = instance
                .post("/v1/question-sets", session, &stated)
                .await
                .json_with(StatusCode::CREATED);
            questions.push(json!({ "question_set": stored["id"] }));
        }
        let sections = json!([{ "qti_identifier": "ANT", "questions": questions }]);
        let stated = json!({ "title": "Tryout", "sections": sections });
        let request = made(instance, session, "upper-secondary-anthropology", &stated);
        let (_, cost) = counted.cost_of(request).await;
        let described = "GET /v1/content/itm/versions/1/description";
        let asked = cost.requests.iter();
        assert_eq!(
            asked.filter(|asked| **asked == described).count(),
            alone.len()
        );
        sent.push(cost.statements);
    }
    assert_eq!(sent[0], sent[1]);
}

/// An organization's first test from a template stores the template's page of
/// instructions, and each one after it only asks which item holds it.
#[tokio::test]
async fn a_test_after_the_first_asks_once_for_its_page_of_instructions_and_stores_none() {
    let counted = Counted::with_entries(1).await;
    let (instance, session) = (&counted.published.instance, &counted.published.session);
    let items = imported_items(instance, session, &scored_package(&[(1, "A")])).await;
    let stated = filled(WITH_PAGES, &items[0]);
    let make = || counted.cost_of(made(instance, session, WITH_PAGES, &stated));

    let (_, first) = make().await;
    let (_, next) = make().await;

    let stored = |cost: &Cost| {
        let requests = cost.requests.iter();
        requests.filter(|sent| *sent == "POST /v1/content").count()
    };
    assert_eq!(stored(&first), 2, "the page and the test");
    assert_eq!(
        next.requests,
        [
            "GET /v1/content",
            // As of its latest version, to answer.
            "GET /v1/content/tst",
            "GET /v1/content/tst/versions/1/description",
            "POST /v1/content",
            "POST /v1/roots",
        ]
    );
}

#[tokio::test]
async fn an_exchange_asks_for_each_question_of_the_test_and_of_the_exchange_once() {
    let counted = Counted::with_entries(1).await;
    let published = &counted.published;
    let (instance, session) = (&published.instance, published.session.as_str());
    let mut sent = Vec::new();
    // Each import has two items for each place it exchanges.
    for (name, count, items) in [("one", 1, 1..=2), ("five", 5, 3..=12)] {
        let files = numbered_package(name, items);
        let imported: Value = import_package(instance, session, &files).await.json();
        let content = imported["content"].as_array().expect("the content");
        let of = |kind: &'static str| content.iter().filter(move |held| held["kind"] == kind);
        let test = of("test").next().expect("a test")["id"].as_str();
        let test = test.expect("an identifier");
        let path = format!("/v1/tests/{test}/questions");

        let (read_first, first) = counted.cost_of(instance.read(&path, session)).await;
        let (read_again, again) = counted.cost_of(instance.read(&path, session)).await;
        assert_eq!(read_first, read_again);
        let test_and_document = ["GET /v1/content/tst", "GET /v1/content/tst/versions/1"];
        assert_eq!(again.requests, test_and_document);
        let mut each = vec!["GET /v1/content/itm/versions/1/description"; 2 * count];
        each.extend(test_and_document);
        each.push("GET /v1/content/tst/versions/1/description");
        assert_eq!(first.requests, each);

        let new = of("item").skip(count).enumerate();
        let questions = new
            .map(|(place, item)| json!({ "place": format!("I{}", place + 1), "item": item["id"] }));
        let questions = Value::Array(questions.collect());
        let exchanged = exchange(instance, session, (test, 1), &questions, name);
        let (exchanged, cost) = counted.cost_of(exchanged).await;
        assert_eq!(
            exchanged.status(),
            StatusCode::CREATED,
            "{}",
            exchanged.text()
        );
        assert_eq!(
            cost.requests,
            [
                // As of the version named, as of the one created, whose points
                // are compared, and as of its latest, to answer.
                "GET /v1/content/tst",
                "GET /v1/content/tst",
                "GET /v1/content/tst",
                "GET /v1/content/tst/versions/1",
                "GET /v1/content/tst/versions/2/description",
                "POST /v1/content/tst/versions",
                "POST /v1/roots",
            ]
        );
        sent.push((first.statements, cost.statements));
    }
    assert_eq!(sent[0], sent[1]);
}

/// The queue's work asks the kernel, and records the answer, for each thing
/// that is due, as many times for each however many they are.
#[tokio::test]
async fn queued_work_sends_as_much_for_each_thing_that_is_due() {
    let mut sent = Vec::new();
    for count in [1, 3, 5] {
        let counted = Counted::with_entries(1).await;
        let instance = &counted.published.instance;
        // Erasures accepted 3 minutes ago, which no test may wait for, and
        // which no worker of the instance has asked for before the count.
        sqlx::query(
            "INSERT INTO erasures
                 (organization_id, erasure_id, candidate_record_id, candidate, accepted_at)
             SELECT organization_id, gen_random_uuid(), gen_random_uuid(), gen_random_uuid(),
                    now() - interval '3 minutes'
             FROM organizations, generate_series(1, $1)",
        )
        .bind(count)
        .execute(&instance.database.pool)
        .await
        .expect("the erasures");
        let tenant = counted.tenant().await;
        let (asked, cost) = counted.cost_of(Box::pin(erasures::ask_each(&tenant))).await;
        asked.expect("the erasures are asked for");
        sent.push(cost);
    }
    let two_more = exceeding(&sent[1], &sent[0]);
    assert_eq!(two_more.1, 2, "one request for each erasure");
    assert_eq!(exceeding(&sent[2], &sent[1]), two_more);
}

/// What a computation of `scores` standardised cohort scores sends for an
/// examination of `entries` completed attempts, and the revisions the
/// results then have. The scores are stated only once the examination is
/// closed, and their computation made due without the queue, so that the
/// instance's worker leaves it to the count.
async fn computation_of(entries: usize, scores: usize) -> (Cost, Vec<u32>) {
    let further: Vec<String> = (1..scores).map(|number| format!("STD_{number}")).collect();
    let outcomes: String = further
        .iter()
        .map(|outcome| PU_STD.replace("PU_STD", outcome))
        .collect();
    let mut stated = vec![standardised(500.0)];
    stated.extend(
        further
            .iter()
            .map(|outcome| standardised_to(outcome, 500.0)),
    );
    let stated = Value::from(stated);
    let mut members = open_window();
    members["cohort_scores"] = stated.clone();
    let files = cohort_package(&[PU_STD, &outcomes].concat());
    let counted = Counted::of_members(&files, entries, &members).await;
    let published = &counted.published;
    let pool = &published.instance.database.pool;
    sqlx::query("UPDATE examinations SET cohort_scores = '[]'")
        .execute(pool)
        .await
        .expect("the cohort scores are set aside");
    for (entry, _) in &published.codes {
        published.started(*entry).await;
    }
    close(published, entries).await;
    sqlx::query("UPDATE examinations SET cohort_scores = $1")
        .bind(stated)
        .execute(pool)
        .await
        .expect("the cohort scores are stated");
    sqlx::query(
        "INSERT INTO cohort_computations (organization_id, examination_id, due_at)
         SELECT organization_id, examination_id, now() FROM examinations",
    )
    .execute(pool)
    .await
    .expect("a computation is due");
    let tenant = counted.tenant().await;
    let (computed, mut cost) = counted
        .cost_of(Box::pin(cohort_scoring::compute_due(&tenant)))
        .await;
    computed.expect("the cohort scores are computed");
    // The follower reads each result a score revised, as it follows the
    // kernel's events: its work, which a read of events counts, and not the
    // computation's.
    cost.requests
        .retain(|request| request != "GET /v1/attempts/att/result");
    let mut revisions = Vec::new();
    for attempt in attempts(published).await {
        let result = published.kernel.get_result(&attempt).await;
        revisions.push(result.expect("the result").revision);
    }
    (cost, revisions)
}

/// The requests of `cost` that write scores.
fn writes(cost: &Cost) -> usize {
    let written = |request: &&String| request.ends_with("/result/scores");
    cost.requests.iter().filter(written).count()
}

/// platform/performance#Cohort scores at two sizes
#[tokio::test]
async fn a_computation_of_cohort_scores_sends_one_request_for_each_attempt() {
    let (one, _) = computation_of(1, 1).await;
    let (many, _) = computation_of(MANY, 1).await;
    assert_eq!((writes(&one), writes(&many)), (1, MANY));
    assert_eq!(one.statements, many.statements);
    assert_eq!(
        exceeding(&many, &one),
        (0, MANY / 20 - 1 + MANY - 1),
        "one page of results for each 20 attempts, and one request to score each"
    );
}

/// 23 is the number that TKA states.
///
/// platform/performance#One and several cohort scores
#[tokio::test]
async fn a_computation_of_23_cohort_scores_sends_what_one_of_a_single_score_sends() {
    let (one, revisions_of_one) = computation_of(2, 1).await;
    let (several, revisions_of_several) = computation_of(2, 23).await;
    assert_eq!(writes(&one), 2);
    assert_eq!(one, several);
    assert_eq!(
        (revisions_of_one, revisions_of_several),
        (vec![2, 2], vec![2, 2])
    );
}

/// One more than a request takes.
#[tokio::test]
async fn a_computation_of_101_cohort_scores_sends_two_requests_for_an_attempt() {
    let (cost, revisions) = computation_of(1, 101).await;
    assert_eq!((writes(&cost), revisions), (2, vec![3]));
}

/// What a list of tests sends, by `session` of `counted`.
async fn list_of_tests(counted: &Counted, session: &str) -> Cost {
    let instance = &counted.published.instance;
    let (answer, cost) = counted.cost_of(instance.get("/v1/tests", session)).await;
    assert_eq!(answer.status(), StatusCode::OK);
    cost
}

/// A list of tests asks the kernel for the outline of each version once.
#[tokio::test]
async fn a_list_of_tests_asks_the_kernel_for_its_page_alone_once_each_version_is_outlined() {
    let mut again = Vec::new();
    for tests in [1, 5] {
        let counted = Counted::with_entries(1).await;
        let published = &counted.published;
        for number in 2..=tests {
            let files = numbered_package(&format!("listed-{number}"), 1..=1);
            let imported = import_package(&published.instance, &published.session, &files).await;
            assert_eq!(imported.status(), StatusCode::CREATED);
        }
        let first = list_of_tests(&counted, &published.session).await;
        let outlined = first
            .requests
            .iter()
            .filter(|request| request.starts_with("GET /v1/content/"))
            .count();
        assert_eq!(outlined, tests, "a description of each");
        again.push(list_of_tests(&counted, &published.session).await);
    }
    assert_eq!(again[0].requests, ["GET /v1/content"]);
    assert_eq!(again[0], again[1]);
}

/// The examinations that hold a question are found in one request to the
/// kernel and counted in one statement, however many they are.
#[tokio::test]
async fn the_examinations_of_a_question_cost_the_same_for_one_as_for_five() {
    let mut costs = Vec::new();
    for examinations in [1, 5] {
        let counted = Counted::with_entries(1).await;
        let published = &counted.published;
        let (instance, session) = (&published.instance, published.session.as_str());
        let test = json!({ "id": published.read().await["test"], "version": 1 });
        for _ in 1..examinations {
            let next = examination_of(instance, session, (&test, 0), &open_window()).await;
            publish(instance, session, &next)
                .await
                .json_with(StatusCode::OK);
        }
        let items = instance.read("/v1/content?kind=item", session).await;
        let item = items["data"][0]["id"].as_str().expect("an identifier");
        let path = format!("/v1/content/{item}/examinations");
        let (listed, cost) = counted.cost_of(instance.get(&path, session)).await;
        let listed: Value = listed.json();
        assert_eq!(listed["data"].as_array().map(Vec::len), Some(examinations));
        costs.push(cost);
    }
    assert_eq!(costs[0].requests, ["GET /v1/content/itm/deliveries"]);
    assert_eq!(costs[0], costs[1]);
}

/// An examination read alone names every other that offers its questions.
#[tokio::test]
async fn an_examination_costs_the_same_beside_three_that_share_its_test_as_beside_one() {
    let mut costs = Vec::new();
    for others in [1, 3] {
        let counted = Counted::with_entries(1).await;
        let published = &counted.published;
        let (instance, session) = (&published.instance, published.session.as_str());
        let test = json!({ "id": published.read().await["test"], "version": 1 });
        for _ in 1..others {
            let other = examination_of(instance, session, (&test, 0), &open_window()).await;
            publish(instance, session, &other)
                .await
                .json_with(StatusCode::OK);
        }
        let draft = examination_of(instance, session, (&test, 0), &open_window()).await;
        let path = format!("/v1/examinations/{draft}");
        let (read, cost) = counted.cost_of(instance.get(&path, session)).await;
        let read: Value = read.json();
        assert_eq!(read["shared_items"].as_array().map(Vec::len), Some(others));
        costs.push(cost);
    }
    assert_eq!(costs[0], costs[1]);
}

/// What was corrected since an examination is asked for in one request, and
/// who stored it in one statement, for one question as for two.
#[tokio::test]
async fn what_was_corrected_costs_the_same_for_one_question_as_for_two() {
    let mut costs = Vec::new();
    for corrected in [1, 2] {
        let mut files = provatia_service_testing::content::files();
        let counted = Counted::as_staff((&files, 1), &open_window(), &Role::ALL).await;
        for (path, (wrong, right)) in &KEYS[..corrected] {
            let (_, bytes) = files
                .iter_mut()
                .find(|(name, _)| name == path)
                .expect("the question");
            let document = String::from_utf8(bytes.clone()).expect("the question is UTF-8");
            *bytes = document.replace(wrong, right).into_bytes();
        }
        let published = &counted.published;
        let (instance, session) = (&published.instance, published.session.as_str());
        let imported = import_package(instance, session, &files).await;
        assert_eq!(imported.status(), StatusCode::CREATED);
        let path = format!(
            "/v1/examinations/{}/corrected-content",
            published.examination
        );
        let (listed, cost) = counted.cost_of(instance.get(&path, session)).await;
        let listed: Value = listed.json();
        assert_eq!(listed["data"].as_array().map(Vec::len), Some(corrected));
        costs.push(cost);
    }
    assert_eq!(costs[0], costs[1]);
}

/// A page of what a rescoring changed costs the same for one result as for a
/// hundred. The rows are stored without a rescoring, whose attempts would be
/// a hundred too.
#[tokio::test]
async fn what_a_rescoring_changed_costs_the_same_for_one_result_as_for_a_hundred() {
    let mut costs = Vec::new();
    for changed in [1, MANY] {
        let files = provatia_service_testing::content::files();
        let counted = Counted::as_staff((&files, changed), &open_window(), &Role::ALL).await;
        let published = &counted.published;
        for stored in [
            "INSERT INTO rescoring_comparisons (organization_id, examination_id, held_for, ended_at)
             SELECT organization_id, examination_id, '{}', now() FROM examinations",
            "INSERT INTO rescoring_changes
                 (organization_id, examination_id, position, attempt_id, entry_id, rank_after)
             SELECT organization_id, examination_id, row_number() OVER (),
                    'att_' || lpad((row_number() OVER ())::text, 26, '0'), entry_id, 1
             FROM entries",
        ] {
            sqlx::query(stored)
                .execute(&published.instance.database.pool)
                .await
                .expect("the changes");
        }
        let (instance, session) = (&published.instance, published.session.as_str());
        let path = format!(
            "/v1/examinations/{}/rescoring/changes?limit=100",
            published.examination
        );
        // The description of the test is asked for once, and kept.
        instance.read(&path, session).await;
        let (listed, cost) = counted.cost_of(instance.get(&path, session)).await;
        let listed: Value = listed.json();
        assert_eq!(listed["data"].as_array().map(Vec::len), Some(changed));
        costs.push(cost);
    }
    assert_eq!(costs[0].requests, [] as [String; 0]);
    assert_eq!(costs[0], costs[1]);
}

/// platform/score-board#Statements of a page
#[tokio::test]
async fn a_page_of_the_board_sends_the_same_for_one_entry_as_for_a_hundred() {
    let mut sent = Vec::new();
    for entries in [1, MANY] {
        let proxy = RecordingProxy::start().await;
        let database = PlatformDatabase::create_logged().await;
        let mut instance = Unserved::on(database, proxy.url().as_str());
        instance.test_clock = true;
        let files = provatia_service_testing::content::files();
        let counted = Counted {
            published: Published::as_staff(
                instance,
                (&files, entries),
                &with_board(),
                &[Role::Administrator],
            )
            .await,
            proxy,
            entry_tokens: Vec::new(),
        };
        let published = &counted.published;
        for position in 0..entries {
            let (token, attempt) = started(published, position).await;
            end(&token, &attempt).await;
        }
        // Read from the database: a page read in the last 5 seconds is
        // served as it was, so the board's own page is read once, counted.
        // The instance's clock moves while it follows the kernel's events.
        within(Duration::from_secs(60), || async {
            published.instance.advance(Duration::from_secs(1)).await;
            let released: i64 =
                sqlx::query_scalar("SELECT count(*) FROM entries WHERE released_at IS NOT NULL")
                    .fetch_one(&published.instance.database.pool)
                    .await
                    .expect("the entries");
            usize::try_from(released) == Ok(entries)
        })
        .await;
        // A page read in the last 5 seconds of the instance's clock, which
        // moves only when the test moves it, is served as it was.
        for read in ["anew", "as it was", "anew again"] {
            if read == "anew again" {
                published.instance.advance(Duration::from_secs(5)).await;
            }
            let before = counted.proxy.recorded().len();
            let read = board(&published.instance, &published.examination, 1);
            let ((status, read), statements) = published.instance.database.count_of(read).await;
            assert_eq!(status, StatusCode::OK);
            assert_eq!(read["rows"].as_array().map(Vec::len), Some(entries));
            sent.push((statements, counted.requests_since(before)));
        }
    }
    assert_eq!(sent[..3], sent[3..]);
    let results = vec!["GET /v1/deliveries/dlv/results".to_owned()];
    assert_eq!(
        sent[..3],
        [(8, results.clone()), (0, Vec::new()), (8, results)]
    );
}

/// What each request of an administrator that asks the kernel sends, in
/// an examination with one entry, whose attempt is started: the
/// organisation's API credential is read in a transaction the request
/// reads in.
async fn staff_requests_to_the_kernel() -> Vec<(&'static str, usize, Vec<String>)> {
    let counted = Counted::as_staff(
        (&provatia_service_testing::content::files(), 1),
        &open_window(),
        &[Role::Administrator],
    )
    .await;
    let published = &counted.published;
    let token = published.enter(published.codes[0].0).await;
    assert_eq!(
        published.admit(published.codes[0].0).await.status(),
        StatusCode::OK
    );
    let (candidate, attempt) = taken_attempt(published, &token).await;
    let instance = &published.instance;
    let session = &published.session;
    let get = async |path: String| instance.get(&path, session).await;
    let post = async |path: &str, body: Value| instance.post(path, session, &body).await;
    let mut sent = Vec::new();
    let (tests, cost) = counted.count_of(get("/v1/tests".to_owned())).await;
    sent.push(("tests", cost));
    let tests: Value = tests.json();
    let test = tests["data"][0]["id"].as_str().expect("a test").to_owned();
    sent.push((
        "test",
        counted.count_of(get(format!("/v1/tests/{test}"))).await.1,
    ));
    sent.push((
        "content",
        counted.count_of(get("/v1/content".to_owned())).await.1,
    ));
    let object = format!("/v1/content/{test}");
    sent.push((
        "content object",
        counted.count_of(get(object.clone())).await.1,
    ));
    let version = format!("{object}/versions/1");
    sent.push(("version", counted.count_of(get(version.clone())).await.1));
    let description = get(format!("{version}/description"));
    sent.push(("description", counted.count_of(description).await.1));
    let items: Value = get("/v1/content?kind=item".to_owned()).await.json();
    let item = items["data"][0]["id"].as_str().expect("an item");
    // The first reading of a question is recorded, and stands for the second.
    for question in ["question", "question again"] {
        let read = get(format!("/v1/content/{item}/versions/1"));
        sent.push((question, counted.count_of(read).await.1));
    }
    let exported = post("/v1/exports", json!({ "test": test, "test_version": 1 }));
    sent.push(("export", counted.count_of(exported).await.1));
    let started = post("/v1/previews", json!({ "test": test, "test_version": 1 }));
    let (started, cost) = counted.count_of(started).await;
    sent.push(("preview", cost));
    let preview: Value = started.json();
    let preview = preview["id"].as_str().expect("a preview").to_owned();
    let end_of_preview = format!("/v1/previews/{preview}/end");
    let ended = post(&end_of_preview, json!({}));
    sent.push(("end of a preview", counted.count_of(ended).await.1));
    let examination = format!("/v1/examinations/{}", published.examination);
    let record = format!("{examination}/entries/{}/record", published.codes[0].0);
    let annulment = format!("{examination}/annulments/{item}");
    sent.push(("examination", counted.count_of(get(examination)).await.1));
    sent.push(("entry record", counted.count_of(get(record)).await.1));
    sent.push(("annulment", counted.count_of(get(annulment)).await.1));
    // The follower of the kernel's events asks it for what an attempt that
    // the close completed leaves, while the close is counted or after it.
    end(&candidate, &attempt).await;
    published.completed(1).await;
    sent.push(("close", counted.count_of(published.close()).await.1));
    sent.into_iter()
        .map(|(request, (statements, requests))| (request, statements, requests))
        .collect()
}

/// A request of staff that asks the kernel reads the organisation's API
/// credential in a transaction it reads in, not in one of its own.
#[tokio::test]
async fn a_staff_request_to_the_kernel_reads_its_credential_with_its_other_reads() {
    let sent = staff_requests_to_the_kernel().await;
    let counts: Vec<(&str, usize, usize)> = sent
        .iter()
        .map(|(request, statements, requests)| (*request, *statements, requests.len()))
        .collect();
    assert_eq!(
        counts,
        [
            ("tests", 14, 2),
            ("test", 11, 1),
            ("content", 7, 1),
            ("content object", 7, 1),
            ("version", 7, 1),
            ("description", 7, 1),
            ("question", 14, 1),
            ("question again", 12, 1),
            ("export", 12, 1),
            ("preview", 14, 2),
            ("end of a preview", 17, 4),
            ("examination", 18, 0),
            ("entry record", 16, 1),
            ("annulment", 8, 1),
            ("close", 37, 4),
        ],
        "{sent:#?}"
    );
}

/// What two markers send for one response, of whom the second settles it,
/// and an administrator who then corrects its score. Each request asks the
/// kernel for the result and the delivery, since a rescoring may have changed
/// the range of the score, and one that gives the score for the result again,
/// as the follower of the kernel's events does once the result has changed.
#[tokio::test]
async fn a_response_is_taken_marked_and_corrected_with_so_many_statements() {
    let mut members = open_window();
    members["marking"] = json!({ "markers": 2, "tolerance": 1, "resolution": "mean" });
    let counted = Counted::of_members(&essay_package(), 1, &members).await;
    let published = &counted.published;
    let (entry, _) = published.codes[0];
    let token = published.enter(entry).await;
    assert_eq!(published.admit(entry).await.status(), StatusCode::OK);
    write_essay_and_end(published, &token).await;
    within(Duration::from_secs(30), || async {
        published.responses().await == 1
    })
    .await;
    let session = async |email_address, role| published.staff_session(email_address, &[role]).await;
    let first = session("ani@example.org", Role::Marker).await;
    let second = session("budi@example.org", Role::Marker).await;
    let administrator = session("dewi@example.org", Role::Administrator).await;

    let [three, four] = [3, 4].map(|score| json!({ "SCORE": score }));
    let mut sent = Vec::new();
    let (answer, cost) = counted.count_of(published.take(&first)).await;
    sent.push(("take", cost));
    let reserved: Value = answer.json();
    let response = reserved["id"].as_str().expect("an identifier");
    let mark = counted.count_of(published.mark(&first, response, &three));
    sent.push(("first mark", mark.await.1));
    let take = counted.count_of(published.take(&second));
    sent.push(("take by the second", take.await.1));
    let settled = async {
        let marked = published.mark(&second, response, &four).await;
        published.result_read(2).await;
        marked
    };
    sent.push(("second mark", counted.count_of(settled).await.1));
    let correction = json!({ "outcome": "SCORE", "value": 5, "reason": "Appeal upheld" });
    let response = format!("/v1/responses/{response}");
    let instance = &published.instance;
    let read = instance
        .tag_of(&format!("{response}/marks"), &administrator)
        .await;
    let path = format!("{response}/corrections");
    let request = (Method::POST, path.as_str());
    let corrected = async {
        let corrected = instance
            .replace_score(request, &administrator, read.as_deref(), &correction)
            .await;
        published.result_read(3).await;
        corrected
    };
    sent.push(("correction", counted.count_of(corrected).await.1));

    let counts: Vec<(&str, usize, usize)> = sent
        .iter()
        .map(|(request, (statements, requests))| (*request, *statements, requests.len()))
        .collect();
    assert_eq!(
        counts,
        [
            ("take", 21, 3),
            ("first mark", 27, 2),
            ("take by the second", 21, 3),
            ("second mark", 39, 5),
            ("correction", 40, 5),
        ],
        "{sent:#?}"
    );
}

/// A lookup of a score report finds its organisation, and then reads it,
/// and asks the kernel nothing.
#[tokio::test]
async fn a_lookup_of_a_score_report_sends_two_transactions_and_asks_the_kernel_nothing() {
    let proxy = RecordingProxy::start().await;
    let database = PlatformDatabase::create_logged().await;
    let instance = Unserved::on(database, proxy.url().as_str());
    let files = provatia_service_testing::content::files();
    let mut members = with_board();
    members["score_reports"] = json!(true);
    let published =
        Published::as_staff(instance, (&files, 1), &members, &[Role::Administrator]).await;
    let (token, attempt) = started(&published, 0).await;
    end(&token, &attempt).await;
    let results = format!("/v1/examinations/{}/results", published.examination);
    let report = async || published.instance.read(&results, &published.session).await;
    within(Duration::from_secs(60), || async {
        report().await["data"][0]["reports"][0]["state"] == "issued"
    })
    .await;
    let number = report().await["data"][0]["reports"][0]["number"].clone();
    let path = format!("/v1/reports/{}", number.as_str().expect("a report number"));
    let before = proxy.recorded().len();
    let lookup = published
        .instance
        .request(Method::GET, &path)
        .send_checked();
    let (looked_up, statements) = published.instance.database.count_of(lookup).await;
    assert_eq!(looked_up.status(), StatusCode::OK, "{}", looked_up.text());
    assert_eq!(statements, 6);
    assert_eq!(
        proxy.recorded()[before..]
            .iter()
            .filter(|request| request.path != "/v1/events")
            .count(),
        0
    );
}
