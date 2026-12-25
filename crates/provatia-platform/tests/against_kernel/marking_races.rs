//! Marks and corrections of one response sent twice, at once, or beside the
//! queue, while the kernel's answer to one of them is late or lost: the
//! response has one score, the kernel's, recorded once for who gave it.

use provatia_kernel_client::{ItemScores, ResultStatus};
use provatia_kernel_testing::recording::RecordingProxy;
use provatia_platform::access::Role;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::corrections::{Marked, UPHELD, one_by_dewi};
use crate::instance::SendChecked;
use crate::marking::essay_scored_for;
use crate::support::{Published, essay_package, essays_written_through, the_attempt};
use crate::two_markers::{
    marks_held, recorded, result, settle, state, take_adjudication, take_and_mark,
};

/// The end of the path the kernel takes a score at.
const SCORES: &str = "/result/scores";

/// What answers a request whose answer is lost.
fn lost() -> Value {
    json!({ "type": "about:blank", "title": "Internal Server Error", "status": 500,
            "code": "internal_error" })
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

/// The kernel has the 4 of the first request, whose answer is late, and
/// then lost: a 3 sent meanwhile changes nothing, and the 4 sent again is
/// recorded once.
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
    let held = marks_held(&published).await;
    let again = published.mark(&ani, &response, &four).await;

    assert!(first.status().is_server_error(), "{}", first.text());
    assert_eq!(meanwhile.status(), StatusCode::CONFLICT);
    assert_eq!(meanwhile.json::<Value>()["code"], "response_scored");
    assert_eq!(held, (0, 1));
    assert_eq!(again.status(), StatusCode::CREATED, "{}", again.text());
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

/// One mark sent twice at once, as by a request its marker did not wait for:
/// the one that ends last is answered as the other recorded it.
#[tokio::test]
async fn a_mark_sent_twice_at_once_is_answered_twice_as_recorded() {
    let proxy = RecordingProxy::start().await;
    let published = essay_through(&proxy, &json!({ "markers": 1 })).await;
    let ani = marker(&published, "ani@example.org").await;
    let response = taken(&published, &ani).await;
    let slower = proxy.hold(SCORES);
    let values = json!({ "SCORE": 4 });

    let (last, first) = tokio::join!(published.mark(&ani, &response, &values), async {
        slower.arrived().await;
        let first = published.mark(&ani, &response, &values).await;
        slower.release();
        first
    });

    assert_eq!(first.status(), StatusCode::CREATED, "{}", first.text());
    assert_eq!(last.status(), StatusCode::CREATED, "{}", last.text());
    assert_eq!(last.json::<Value>(), first.json::<Value>());
    assert_eq!(marks_held(&published).await, (1, 0));
    assert_eq!(
        recorded(&published).await,
        (vec!["ani@example.org".to_owned()], 1, 0)
    );
}

/// The queue records a mark whose commit was lost while its marker sends it
/// again.
#[tokio::test]
async fn a_mark_the_queue_records_as_it_is_sent_again_is_answered_as_recorded() {
    let proxy = RecordingProxy::start().await;
    let published = essay_through(&proxy, &json!({ "markers": 1 })).await;
    let ani = marker(&published, "ani@example.org").await;
    let response = taken(&published, &ani).await;
    let values = json!({ "SCORE": 4 });
    let database = &published.instance.database;
    database.fail_commits_writing("audit_records").await;
    let failed = published.mark(&ani, &response, &values).await;
    database.allow_commits_writing("audit_records").await;
    assert_eq!(failed.status(), StatusCode::INTERNAL_SERVER_ERROR);
    // Of the item to mark, before the mark sent again is pending.
    let asked = proxy.hold("/result");

    let (again, ()) = tokio::join!(published.mark(&ani, &response, &values), async {
        asked.arrived().await;
        settle(&published, 3).await;
        asked.release();
    });

    assert_eq!(again.status(), StatusCode::CREATED, "{}", again.text());
    assert_eq!(again.json::<Value>()["settled"], true);
    assert_eq!(marks_held(&published).await, (1, 0));
    assert_eq!(
        recorded(&published).await,
        (vec!["ani@example.org".to_owned()], 1, 0)
    );
}

/// The adjudicator's answer is lost, and nobody sends the mark again.
#[tokio::test]
async fn an_adjudication_whose_answer_is_lost_is_recorded_by_the_queue() {
    let proxy = RecordingProxy::start().await;
    let marking = json!({ "markers": 2, "tolerance": 1, "resolution": "higher" });
    let published = essay_through(&proxy, &marking).await;
    for (email_address, score) in [("ani@example.org", 1), ("budi@example.org", 5)] {
        let marker = marker(&published, email_address).await;
        take_and_mark(&published, &marker, &json!(score)).await;
    }
    let citra = marker(&published, "citra@example.org").await;
    let taken: Value = take_adjudication(&published, &citra).await.json();
    let response = taken["id"].as_str().expect("an identifier");
    let answer = proxy.hold_answer(SCORES);
    let values = json!({ "SCORE": 2 });

    let (failed, ()) = tokio::join!(published.mark(&citra, response, &values), async {
        answer.arrived().await;
        answer.refuse_once(lost());
    });
    let before = state(&published).await;
    settle(&published, 3).await;

    assert!(failed.status().is_server_error(), "{}", failed.text());
    assert_eq!(before, "awaiting_adjudication");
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

/// A mark of 101 outcomes, one more than a request to the kernel takes: the
/// kernel has the first 100 scores, and stops, and the queue gives it the
/// last, that of the mark that gave the others.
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
    settle(&published, 3).await;

    assert_eq!(cut_off.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(half.awaiting_scores.len(), 1);
    assert_eq!(otherwise.status(), StatusCode::CONFLICT);
    assert_eq!(otherwise.json::<Value>()["code"], "response_scored");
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
async fn essay(published: &Published) -> ItemScores {
    published
        .kernel
        .get_item_scores(&the_attempt(published).await, "ESSAY")
        .await
        .expect("the essay")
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
        let returned = published
            .instance
            .with_session(Method::DELETE, &path, &ani)
            .send_checked()
            .await;
        assert_eq!(returned.status(), StatusCode::NO_CONTENT);
        let first = take_and_mark(&published, &budi, &json!(3)).await;
        assert_eq!(first.status(), StatusCode::CREATED, "{}", first.text());
        assert_eq!(taken(&published, &ani).await, response);
        asked.release();
    });
    let second = published.mark(&ani, &response, &values).await;

    assert_eq!(overtaken.status(), StatusCode::CONFLICT);
    assert_eq!(overtaken.json::<Value>()["code"], "response_not_reserved");
    assert_eq!(second.json::<Value>()["settled"], true);
    assert_eq!(marks_held(&published).await, (2, 0));
    assert_eq!(
        result(&published).await,
        (ResultStatus::Final, 2, Some(4.0))
    );
}

/// The kernel has a correction whose answer is late, and then lost: the same
/// correction sent meanwhile records it, and the first changes nothing.
#[tokio::test]
async fn a_correction_whose_answer_is_lost_is_recorded_once_by_the_one_sent_meanwhile() {
    let proxy = RecordingProxy::start().await;
    let marked = Marked::through(proxy.url().as_str(), 2).await;
    let answer = proxy.hold_answer(SCORES);

    let four = json!(4);
    let (first, (other, same)) = tokio::join!(marked.correct(&four, UPHELD, None), async {
        answer.arrived().await;
        let other = marked
            .correct(&json!(5), "Second appeal upheld", None)
            .await;
        let same = marked.correct(&four, UPHELD, None).await;
        answer.refuse_once(lost());
        (other, same)
    });
    marked.settle(3).await;

    assert!(first.status().is_server_error(), "{}", first.text());
    assert_eq!(other.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(same.status(), StatusCode::CREATED, "{}", same.text());
    assert_eq!(marked.result().await, (3, Some(4.0)));
    assert_eq!(marked.recorded().await, one_by_dewi());
}

/// The queue records a correction whose commit was lost while it is sent
/// again.
#[tokio::test]
async fn a_correction_the_queue_records_as_it_is_sent_again_is_answered_as_recorded() {
    let proxy = RecordingProxy::start().await;
    let marked = Marked::through(proxy.url().as_str(), 2).await;
    let database = &marked.published.instance.database;
    database.fail_commits_writing("audit_records").await;
    let failed = marked.correct(&json!(4), UPHELD, None).await;
    database.allow_commits_writing("audit_records").await;
    assert_eq!(failed.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let asked = proxy.hold(SCORES);

    let four = json!(4);
    let (again, ()) = tokio::join!(marked.correct(&four, UPHELD, None), async {
        asked.arrived().await;
        marked.settle(3).await;
        asked.release();
    });

    assert_eq!(again.status(), StatusCode::CREATED, "{}", again.text());
    assert_eq!(marked.result().await, (3, Some(4.0)));
    assert_eq!(marked.recorded().await, one_by_dewi());
}
