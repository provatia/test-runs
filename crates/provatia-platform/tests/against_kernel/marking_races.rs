//! Marks of one response given at once, or beside the queue, while the kernel
//! does not get their scores, has lost them or let them go, or its answer is
//! late or lost:
//! each is recorded once, for who gave it, and the kernel comes to hold the
//! score they give.

use std::time::Duration;

use provatia_kernel_client::{ItemResult, ItemVersion, Rescoring, ResultStatus};
use provatia_kernel_testing::recording::RecordingProxy;
use provatia_platform::access::Role;
use provatia_platform::database::organization_transaction;
use provatia_platform::results;
use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::following::attempt_of_no_entry;
use crate::instance::{Answer, wait_for_locks};
use crate::marking::essay_scored_for;
use crate::rescoring::{replacement, rescore, rescore_essay, rescore_with};
use crate::support::{
    Published, attempts, essay_package, essay_worth, essays_written, essays_written_through,
    hold_next_page, marked_by_one, the_attempt, with_test, within,
};
use crate::two_markers::{
    marks_held, recorded, result, send_due, state, take_adjudication, take_and_mark,
};

/// The end of the path the kernel takes a score at.
const SCORES: &str = "/result/scores";

/// What answers a request whose answer is lost.
fn lost() -> Value {
    json!({ "type": "about:blank", "title": "Internal Server Error", "status": 500,
            "code": "internal_error", "detail": "the answer is lost" })
}

/// The answer to `request`, whose scores the kernel does not get, as when it
/// is gone: `proxy`, which `request` reaches it through, answers in its place.
pub(crate) async fn unheard(
    proxy: &RecordingProxy,
    request: impl Future<Output = Answer>,
) -> Answer {
    let scores = proxy.hold_change(SCORES);
    let (answer, ()) = tokio::join!(request, async {
        scores.arrived().await;
        scores.refuse_once(lost());
    });
    answer
}

/// The examination of one written essay, whose marking settings are
/// `marking`, that reaches the kernel through `proxy`.
async fn essay_through(proxy: &RecordingProxy, marking: &Value) -> Published {
    essays_written_through(proxy.url().as_str(), (&essay_package(), 1), marking).await
}

/// A staff session of a marker of `published`.
async fn marker(published: &Published, email_address: &str) -> String {
    published
        .staff_session(email_address, &[Role::Marker])
        .await
}

/// The response `marker` takes next.
async fn taken(published: &Published, marker: &str) -> String {
    let taken = published.take(marker).await;
    assert_eq!(taken.status(), StatusCode::CREATED, "{}", taken.text());
    let taken: Value = taken.json();
    taken["id"].as_str().expect("an identifier").to_owned()
}

/// The kernel has the 4, and its answer is late, and then lost: the mark
/// stands, a 3 sent meanwhile is refused, and the queue, which finds the score
/// in the kernel, adds no revision.
#[tokio::test]
async fn a_mark_whose_answer_is_lost_stands_against_another_value_sent_meanwhile() {
    let proxy = RecordingProxy::start().await;
    let published = essay_through(&proxy, &json!({ "markers": 1 })).await;
    let ani = marker(&published, "ani@example.org").await;
    let response = taken(&published, &ani).await;
    let answer = proxy.hold_answer(SCORES);
    let (four, three) = (json!({ "SCORE": 4 }), json!({ "SCORE": 3 }));

    let (first, meanwhile) = tokio::join!(published.mark(&ani, &response, &four), async {
        answer.arrived().await;
        let meanwhile = published.mark(&ani, &response, &three).await;
        answer.refuse_once(lost());
        meanwhile
    });
    let before = state(&published).await;
    send_due(&published).await;

    assert_eq!(first.status(), StatusCode::CREATED, "{}", first.text());
    assert_eq!(meanwhile.status(), StatusCode::CONFLICT);
    assert_eq!(meanwhile.json::<Value>()["code"], "response_not_reserved");
    assert_eq!(before, "settling");
    assert_eq!(state(&published).await, "settled");
    assert_eq!(marks_held(&published).await, (1, 0));
    assert_eq!(
        result(&published).await,
        (ResultStatus::Final, 2, Some(4.0))
    );
    assert_eq!(
        recorded(&published).await,
        (vec!["ani@example.org".to_owned()], 1, 0)
    );
}

/// The queue sends the scores of a mark while the request that gave it still
/// does: the kernel takes them once, and the response is settled once.
#[tokio::test]
async fn scores_that_a_request_and_the_queue_send_at_once_are_taken_once() {
    let proxy = RecordingProxy::start().await;
    let published = essay_through(&proxy, &json!({ "markers": 1 })).await;
    let ani = marker(&published, "ani@example.org").await;
    let response = taken(&published, &ani).await;
    let slower = proxy.hold(SCORES);
    let values = json!({ "SCORE": 4 });

    let (marked, ()) = tokio::join!(published.mark(&ani, &response, &values), async {
        slower.arrived().await;
        send_due(&published).await;
        slower.release();
    });

    assert_eq!(marked.status(), StatusCode::CREATED, "{}", marked.text());
    assert_eq!(state(&published).await, "settled");
    assert_eq!(
        result(&published).await,
        (ResultStatus::Final, 2, Some(4.0))
    );
    assert_eq!(
        recorded(&published).await,
        (vec!["ani@example.org".to_owned()], 1, 0)
    );
}

/// The later of the two finds what the earlier did, and the log says that the
/// result is final. The follower, which would wait for the same lock, reads no
/// event meanwhile.
#[tokio::test]
async fn the_log_tells_of_a_result_that_is_marked_as_a_rescoring_ends() {
    let proxy = RecordingProxy::start().await;
    let published = essay_through(&proxy, &json!({ "markers": 1 })).await;
    let pool = &published.instance.database.pool;
    let ani = marker(&published, "ani@example.org").await;
    let response = taken(&published, &ani).await;
    sqlx::query(
        "INSERT INTO rescorings (organization_id, rescoring_id, examination_id, content_id, version,
                                 reason, actor, actor_id, kernel_key, asked_at)
         SELECT organization_id, gen_random_uuid(), examination_id, 'itm_1', 2, 'Wrong key', 'staff_member',
                gen_random_uuid(), 'rescoring', now()
         FROM examinations",
    )
    .execute(pool)
    .await
    .expect("a rescoring");
    let page = hold_next_page(&proxy).await;
    // Ends the read that waits, so that the next is held back.
    attempt_of_no_entry(&published).await;
    page.arrived().await;
    let answer = proxy.hold_answer(SCORES);

    let values = json!({ "SCORE": 4 });
    let (marked, ()) = tokio::join!(published.mark(&ani, &response, &values), async {
        answer.arrived().await;
        let organization = published.organization().await;
        let mut ending = organization_transaction(pool, organization)
            .await
            .expect("a transaction");
        for statement in [
            "SELECT FROM examinations FOR NO KEY UPDATE",
            "DELETE FROM rescorings",
        ] {
            sqlx::query(statement)
                .execute(&mut *ending)
                .await
                .expect(statement);
        }
        answer.release();
        wait_for_locks(pool, 1).await;
        let examination = published.examination.parse().expect("an identifier");
        results::resume(&mut ending, examination)
            .await
            .expect("what waited goes on");
        ending.commit().await.expect("the rescoring ends");
    });

    assert_eq!(marked.status(), StatusCode::CREATED, "{}", marked.text());
    assert_eq!(
        published.told_of_results().await,
        [json!(["result.finalized", 1, 2])]
    );
}

/// platform/marking#Kernel gone once an adjudication is recorded
#[tokio::test]
async fn an_adjudication_the_kernel_does_not_get_is_sent_by_the_queue_and_released_only_then() {
    let proxy = RecordingProxy::start().await;
    let marking = json!({ "markers": 2, "tolerance": 1, "resolution": "higher" });
    let published = essay_through(&proxy, &marking).await;
    for (email_address, score) in [("ani@example.org", 1), ("budi@example.org", 5)] {
        let marker = marker(&published, email_address).await;
        take_and_mark(&published, &marker, &json!(score)).await;
    }
    let citra = marker(&published, "citra@example.org").await;
    let dewi = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let taken: Value = take_adjudication(&published, &citra).await.json();
    let response = taken["id"].as_str().expect("an identifier");
    let values = json!({ "SCORE": 2 });

    let decided = unheard(&proxy, published.mark(&citra, response, &values)).await;
    let before = (state(&published).await, result(&published).await);
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let early: Value = published.release(&dewi, None).await.json();
    send_due(&published).await;
    let late: Value = published.release(&dewi, None).await.json();

    assert_eq!(decided.status(), StatusCode::CREATED, "{}", decided.text());
    assert_eq!(
        before,
        (
            "settling".to_owned(),
            (ResultStatus::PendingExternalScoring, 1, None)
        )
    );
    assert_eq!(early["released"], json!([]), "{early}");
    assert_eq!(early["not_released"][0]["reason"], "result_not_final");
    assert_eq!(late["released"].as_array().map(Vec::len), Some(1), "{late}");
    assert_eq!(state(&published).await, "settled");
    assert_eq!(marks_held(&published).await, (3, 0));
    assert_eq!(
        result(&published).await,
        (ResultStatus::Final, 2, Some(2.0))
    );
    let given = ["ani@example.org", "budi@example.org", "citra@example.org"];
    assert_eq!(
        recorded(&published).await,
        (given.map(str::to_owned).to_vec(), 1, 1)
    );
}

/// The rescoring reaches the result once it is read and before the kernel has
/// the scores that are sent on it: it would take the 4 as one of 10.
#[tokio::test]
async fn a_mark_on_its_way_as_a_rescoring_gives_another_range_scores_nothing() {
    let proxy = RecordingProxy::start().await;
    let published = essay_through(&proxy, &json!({ "markers": 1 })).await;
    let ani = marker(&published, "ani@example.org").await;
    let dewi = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let response = taken(&published, &ani).await;
    let scores = proxy.hold_change(SCORES);
    let four = json!({ "SCORE": 4 });

    let (marked, ()) = tokio::join!(published.mark(&ani, &response, &four), async {
        scores.arrived().await;
        rescore_essay(&published, &dewi, 10).await;
        scores.release();
    });

    assert_eq!(marked.status(), StatusCode::CREATED, "{}", marked.text());
    assert_eq!(
        held(&published, &dewi, &response).await,
        json!(["awaiting_first", [[4.0, out_of(5), out_of(10)]]])
    );
    let (status, _, score) = result(&published).await;
    assert_eq!(
        (status, score),
        (ResultStatus::PendingExternalScoring, None)
    );
    let again = take_and_mark(&published, &ani, &json!(8)).await;
    assert_eq!(again.status(), StatusCode::CREATED, "{}", again.text());
    let (status, _, score) = result(&published).await;
    assert_eq!((status, score), (ResultStatus::Final, Some(8.0)));
    let twice = vec!["ani@example.org".to_owned(); 2];
    assert_eq!(recorded(&published).await, (twice, 1, 0));
}

/// The ranges of an essay of one outcome that is worth `maximum`.
fn out_of(maximum: u32) -> Value {
    json!({ "SCORE": { "minimum": 0.0, "maximum": f64::from(maximum) } })
}

/// Where `response` stands, and its marks: the score of each, the ranges it was
/// given in, and those it waits under, as `session` reads them.
async fn held(published: &Published, session: &str, response: &str) -> Value {
    let path = format!("/v1/responses/{response}/marks");
    let held = published.instance.read(&path, session).await;
    let marks = held["marks"].as_array().expect("the marks").iter();
    let marks = marks.map(|mark| {
        json!([
            mark["values"]["SCORE"],
            mark["ranges"],
            mark["other_ranges"]
        ])
    });
    json!([held["state"], marks.collect::<Vec<_>>()])
}

/// platform/marking#Essay worth half as much
#[tokio::test]
async fn every_mark_out_of_10_waits_once_the_essay_is_worth_5() {
    let published = essays_written(4, &essay_worth(10), &json!({ "markers": 1 })).await;
    let ani = marker(&published, "ani@example.org").await;
    let dewi = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let mut responses = Vec::new();
    for points in [10, 8, 5, 0] {
        let response = taken(&published, &ani).await;
        let given = published
            .mark(&ani, &response, &json!({ "SCORE": points }))
            .await;
        assert_eq!(given.status(), StatusCode::CREATED, "{}", given.text());
        responses.push((response, f64::from(points)));
    }
    published.final_results(4).await;

    rescore_essay(&published, &dewi, 5).await;

    for (response, points) in &responses {
        assert_eq!(
            held(&published, &dewi, response).await,
            json!(["awaiting_first", [[points, out_of(10), out_of(5)]]])
        );
    }
    published.final_results(0).await;
    let eight = &responses[1].0;
    let taken = async || -> Value { published.take(&ani).await.json() };
    let mut shown = taken().await;
    while shown["id"] != json!(eight) {
        let response = shown["id"].as_str().expect("an identifier");
        let reservation = format!("/v1/responses/{response}/reservation");
        let returned = published.instance.delete(&reservation, &ani).await;
        assert_eq!(returned.status(), StatusCode::NO_CONTENT);
        shown = taken().await;
    }
    let four = published.mark(&ani, eight, &json!({ "SCORE": 4 })).await;
    assert_eq!(four.status(), StatusCode::CREATED, "{}", four.text());
    assert_eq!(
        held(&published, &dewi, eight).await,
        json!([
            "settled",
            [[8.0, out_of(10), out_of(5)], [4.0, out_of(5), null]]
        ])
    );
    published.final_results(1).await;
}

/// platform/marking#Essay worth twice as much
#[tokio::test]
async fn a_mark_out_of_5_waits_once_the_essay_is_worth_10() {
    let (published, dewi) = given_5().await;
    published.final_results(1).await;

    rescore_with(&published, &dewi, &essay_alone(10), "examination-essay").await;

    assert_eq!(state(&published).await, "awaiting_first");
    let (status, _, score) = result(&published).await;
    assert_eq!(
        (status, score),
        (ResultStatus::PendingExternalScoring, None)
    );
}

/// platform/marking#Marker who was shown the earlier range
#[tokio::test]
async fn a_mark_is_held_to_the_range_that_its_marker_was_shown() {
    let (published, ani) = marked_by_one(1).await;
    let dewi = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let response = taken(&published, &ani).await;
    rescore_essay(&published, &dewi, 10).await;

    let marked = published
        .mark(&ani, &response, &json!({ "SCORE": 4 }))
        .await;

    assert_eq!(marked.status(), StatusCode::CREATED, "{}", marked.text());
    assert_eq!(
        held(&published, &dewi, &response).await,
        json!(["awaiting_first", [[4.0, out_of(5), out_of(10)]]])
    );
    let shown: Value = published.take(&ani).await.json();
    assert_eq!(
        json!([shown["outcomes"][0]["maximum"], shown["earlier_mark"]]),
        json!([10.0, { "values": { "SCORE": 4.0 }, "ranges": out_of(5) }])
    );
    let eight = published
        .mark(&ani, &response, &json!({ "SCORE": 8 }))
        .await;
    assert_eq!(eight.status(), StatusCode::CREATED, "{}", eight.text());
    let (status, _, score) = result(&published).await;
    assert_eq!((status, score), (ResultStatus::Final, Some(8.0)));
}

/// platform/marking#Mark that a rescoring let go
#[tokio::test]
async fn a_mark_that_a_rescoring_lets_go_is_shown_to_its_marker_alone_and_given_anew() {
    let (published, ani) = marked_by_one(1).await;
    let budi = marker(&published, "budi@example.org").await;
    let dewi = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let response = taken(&published, &ani).await;
    let marks = format!("/v1/responses/{response}/marks");
    let five = json!({ "values": { "SCORE": 5 }, "comment": "Names iron oxide." });
    let given = published.instance.post(&marks, &ani, &five).await;
    assert_eq!(given.status(), StatusCode::CREATED, "{}", given.text());

    rescore_essay(&published, &dewi, 4).await;

    within(Duration::from_secs(60), async || {
        state(&published).await == "awaiting_first"
    })
    .await;
    assert_eq!(
        held(&published, &dewi, &response).await,
        json!(["awaiting_first", [[5.0, out_of(5), out_of(4)]]])
    );
    let (status, _, score) = result(&published).await;
    assert_eq!(
        (status, score),
        (ResultStatus::PendingExternalScoring, None)
    );
    let shown: Value = published.take(&budi).await.json();
    assert_eq!(
        json!([
            shown["id"],
            shown["outcomes"][0]["maximum"],
            shown["earlier_mark"]
        ]),
        json!([response, 4.0, null])
    );
    let reservation = format!("/v1/responses/{response}/reservation");
    let returned = published.instance.delete(&reservation, &budi).await;
    assert_eq!(returned.status(), StatusCode::NO_CONTENT);
    let shown: Value = published.take(&ani).await.json();
    assert_eq!(
        shown["earlier_mark"],
        json!({ "values": { "SCORE": 5.0 }, "ranges": out_of(5), "comment": "Names iron oxide." })
    );
    let anew = published
        .mark(&ani, &response, &json!({ "SCORE": 4 }))
        .await;
    assert_eq!(anew.status(), StatusCode::CREATED, "{}", anew.text());
    assert_eq!(marks_held(&published).await, (1, 1));
    let (status, _, score) = result(&published).await;
    assert_eq!((status, score), (ResultStatus::Final, Some(4.0)));
}

/// platform/marking#Colleague's mark that a rescoring let go
#[tokio::test]
async fn a_marker_is_not_told_the_score_of_a_colleague_that_a_rescoring_lets_go() {
    let marking = json!({ "markers": 2, "tolerance": 2, "resolution": "higher" });
    let published = essays_written(1, &essay_package(), &marking).await;
    let ani = marker(&published, "ani@example.org").await;
    let budi = marker(&published, "budi@example.org").await;
    let dewi = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let first = take_and_mark(&published, &ani, &json!(3)).await;
    assert_eq!(first.status(), StatusCode::CREATED, "{}", first.text());
    let second = take_and_mark(&published, &budi, &json!(5)).await;
    assert_eq!(second.status(), StatusCode::CREATED, "{}", second.text());

    rescore_essay(&published, &dewi, 4).await;

    within(Duration::from_secs(60), async || {
        state(&published).await == "awaiting_first"
    })
    .await;
    let shown: Value = published.take(&ani).await.json();
    assert_eq!(
        json!([shown["marks"], shown["earlier_mark"]]),
        json!([null, { "values": { "SCORE": 3.0 }, "ranges": out_of(5) }])
    );
}

/// platform/marking#Maximum lowered by mistake and raised again
#[tokio::test]
async fn a_mark_counts_again_in_its_range_and_the_one_given_between_waits() {
    let (published, ani) = marked_by_one(2).await;
    let dewi = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let mark = async |points: u32| {
        let response = taken(&published, &ani).await;
        let given = published
            .mark(&ani, &response, &json!({ "SCORE": points }))
            .await;
        assert_eq!(given.status(), StatusCode::CREATED, "{}", given.text());
        response
    };
    let responses = [mark(5).await, mark(5).await];
    rescore_essay(&published, &dewi, 4).await;
    let five = json!([5.0, out_of(5), out_of(4)]);
    for response in &responses {
        assert_eq!(
            held(&published, &dewi, response).await,
            json!(["awaiting_first", [five]])
        );
    }
    let anew = mark(4).await;

    rescore_essay(&published, &dewi, 5).await;

    published.final_results(2).await;
    for response in &responses {
        let mut marks = vec![json!([5.0, out_of(5), null])];
        if *response == anew {
            marks.push(json!([4.0, out_of(4), out_of(5)]));
        }
        assert_eq!(
            held(&published, &dewi, response).await,
            json!(["settled", marks])
        );
    }
    for attempt in attempts(&published).await {
        let read = published.kernel.get_result_scores(&attempt).await;
        let items = read.expect("the result").items;
        let essay = items.iter().find(|item| item.key == "ESSAY");
        let essay = essay.expect("the essay");
        assert_eq!(essay.outcomes["SCORE"].number(), Some(5.0));
    }
}

/// What the kernel answers of the delivery of `published` between accepting a
/// rescoring with `replacement` and scoring its one attempt with it, which is
/// over too soon for a marker to come before it.
async fn accepted(published: &Published, replacement: &ItemVersion) -> Value {
    let path = format!("/v1/deliveries/{}", published.delivery);
    let url = provatia_kernel_testing::kernel_url().join(&path);
    let read = reqwest::Client::new()
        .get(url.expect("a path"))
        .bearer_auth(&published.api_credential)
        .send()
        .await
        .expect("the kernel answers");
    let mut delivery: Value = read.json().await.expect("the delivery");
    delivery["replacements"] =
        json!([{ "item": replacement.item.as_str(), "version": replacement.version }]);
    for (member, value) in [
        ("status", json!(200)),
        ("code", json!("")),
        ("detail", json!("")),
    ] {
        assert!(delivery.get(member).is_none(), "a delivery has a {member}");
        delivery[member] = value;
    }
    delivery
}

/// platform/marking#Marker who is faster than the rescoring
#[tokio::test]
async fn a_mark_out_of_the_points_to_come_settles_once_the_rescoring_has_scored_the_response() {
    let proxy = RecordingProxy::start().await;
    let content = (&essay_alone(5)[..], 1);
    let marking = json!({ "markers": 1 });
    let published = essays_written_through(proxy.url().as_str(), content, &marking).await;
    let ani = marker(&published, "ani@example.org").await;
    let stored = replacement(&published, &essay_alone(10), "examination-essay").await;
    let by = ItemVersion {
        item: stored["item"].as_str().expect("the item").to_owned().into(),
        version: serde_json::from_value(stored["version"].clone()).expect("its version"),
    };
    let delivery = proxy.hold(&format!("/deliveries/{}", published.delivery));
    let (shown, ()) = tokio::join!(published.take(&ani), async {
        delivery.arrived().await;
        delivery.refuse(accepted(&published, &by).await);
    });
    let shown: Value = shown.json();
    assert_eq!(shown["outcomes"][0]["maximum"], 10.0, "{shown}");
    let response = shown["id"].as_str().expect("an identifier");

    let given = published.mark(&ani, response, &json!({ "SCORE": 8 })).await;

    assert_eq!(given.status(), StatusCode::CREATED, "{}", given.text());
    assert_eq!(state(&published).await, "settling");
    let (status, _, score) = result(&published).await;
    assert_eq!(
        (status, score),
        (ResultStatus::PendingExternalScoring, None)
    );
    let rescoring = Rescoring::ItemVersion(by);
    let rescored = published
        .kernel
        .rescore_delivery(&published.delivery, &rescoring, "elsewhere")
        .await;
    rescored.expect("the kernel rescores");
    within(Duration::from_secs(30), || async {
        send_due(&published).await;
        state(&published).await == "settled"
    })
    .await;
    let (status, _, score) = result(&published).await;
    assert_eq!((status, score), (ResultStatus::Final, Some(8.0)));
    assert_eq!(marks_held(&published).await, (1, 0));
}

/// The files of the essay package, whose essay is worth `maximum` and goes
/// without its test into a rescoring, since that declares no highest score.
fn essay_alone(maximum: u32) -> Vec<(String, Vec<u8>)> {
    with_test(&essay_worth(maximum), |test| {
        let declared = r#" normal-maximum="12""#;
        assert!(test.contains(declared), "the test holds {declared}");
        test.replace(declared, "")
    })
}

/// An examination of one essay of [`essay_alone`], which a marker has given a
/// 5 that the kernel holds, with the staff session of an administrator.
async fn given_5() -> (Published, String) {
    let published = essays_written(1, &essay_alone(5), &json!({ "markers": 1 })).await;
    let ani = marker(&published, "ani@example.org").await;
    let dewi = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let given = take_and_mark(&published, &ani, &json!(5)).await;
    assert_eq!(given.status(), StatusCode::CREATED, "{}", given.text());
    (published, dewi)
}

/// Has the administrator `dewi` of [`given_5`] put version 1 of the essay back
/// in the place of version 2.
async fn put_back(published: &Published, dewi: &str) {
    let path = format!("/v1/examinations/{}", published.examination);
    let examination = published.instance.read(&path, dewi).await;
    let essay = &examination["replacements"][0];
    assert_eq!(essay["version"], 2, "{examination}");
    let first = json!({ "item": essay["item"], "version": 1, "reason": "Wrong range" });
    rescore(published, dewi, &first).await;
}

/// platform/marking#Version of the mark put back
#[tokio::test]
async fn a_mark_let_go_counts_again_in_the_version_it_was_given_in() {
    let (published, dewi) = given_5().await;
    rescore_with(&published, &dewi, &essay_alone(4), "examination-essay").await;
    within(Duration::from_secs(60), async || {
        state(&published).await == "awaiting_first"
    })
    .await;

    put_back(&published, &dewi).await;

    within(Duration::from_secs(60), async || {
        let (status, _, score) = result(&published).await;
        (status, score) == (ResultStatus::Final, Some(5.0))
    })
    .await;
}

/// A mark of 101 outcomes, one more than a request to the kernel takes: the
/// kernel has the first 100 scores, and stops, and the queue gives it the
/// last.
#[tokio::test]
async fn a_mark_cut_off_between_its_two_requests_is_completed_by_the_queue() {
    let proxy = RecordingProxy::start().await;
    let further: Vec<String> = (1..=100).map(|number| format!("STYLE_{number}")).collect();
    let content = (&essay_scored_for(&further)[..], 1);
    let marking = json!({ "markers": 1 });
    let published = essays_written_through(proxy.url().as_str(), content, &marking).await;
    let ani = marker(&published, "ani@example.org").await;
    let response = taken(&published, &ani).await;
    let each = |value: u8| {
        let mut values = json!({ "SCORE": value });
        for outcome in &further {
            values[outcome] = json!(value);
        }
        values
    };

    proxy.stop_after(SCORES, 1);
    let cut_off = published.mark(&ani, &response, &each(4)).await;
    proxy.restart();
    let half = essay(&published).await;
    let otherwise = published.mark(&ani, &response, &each(3)).await;
    send_due(&published).await;

    assert_eq!(cut_off.status(), StatusCode::CREATED, "{}", cut_off.text());
    assert_eq!(half.awaiting_scores.len(), 1);
    assert_eq!(otherwise.status(), StatusCode::CONFLICT);
    assert_eq!(otherwise.json::<Value>()["code"], "response_not_reserved");
    assert_eq!(state(&published).await, "settled");
    let whole = essay(&published).await;
    assert!(
        whole.awaiting_scores.is_empty(),
        "{:?}",
        whole.awaiting_scores
    );
    let fours = whole
        .outcomes
        .values()
        .filter(|value| value.number() == Some(4.0));
    assert_eq!(fours.count(), 101);
    assert_eq!(marks_held(&published).await, (1, 0));
}

/// The essay as the kernel holds it scored.
async fn essay(published: &Published) -> ItemResult {
    let attempt = the_attempt(published).await;
    let result = published.kernel.get_result(&attempt).await;
    let mut items = result.expect("the result").items.into_iter();
    items.find(|item| item.key == "ESSAY").expect("the essay")
}

/// A first mark waits for the kernel while its marker returns the response,
/// another marker gives the first, and the first marker takes it again for
/// the second: what was a first mark is no second one.
#[tokio::test]
async fn a_first_mark_overtaken_by_another_is_not_recorded_as_the_second() {
    let proxy = RecordingProxy::start().await;
    let marking = json!({ "markers": 2, "tolerance": 1, "resolution": "higher" });
    let published = essay_through(&proxy, &marking).await;
    let ani = marker(&published, "ani@example.org").await;
    let budi = marker(&published, "budi@example.org").await;
    let response = taken(&published, &ani).await;
    let asked = proxy.hold("/result");
    let values = json!({ "SCORE": 4 });

    let (overtaken, ()) = tokio::join!(published.mark(&ani, &response, &values), async {
        asked.arrived().await;
        let path = format!("/v1/responses/{response}/reservation");
        let returned = published.instance.delete(&path, &ani).await;
        assert_eq!(returned.status(), StatusCode::NO_CONTENT);
        let first = take_and_mark(&published, &budi, &json!(3)).await;
        assert_eq!(first.status(), StatusCode::CREATED, "{}", first.text());
        assert_eq!(taken(&published, &ani).await, response);
        asked.release();
    });
    let second = published.mark(&ani, &response, &values).await;

    assert_eq!(overtaken.status(), StatusCode::CONFLICT);
    assert_eq!(overtaken.json::<Value>()["code"], "response_not_reserved");
    assert_eq!(second.status(), StatusCode::CREATED, "{}", second.text());
    assert_eq!(marks_held(&published).await, (2, 0));
    assert_eq!(
        result(&published).await,
        (ResultStatus::Final, 2, Some(4.0))
    );
}
