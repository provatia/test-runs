//! Marks that their marker changes, against a kernel: what the result, its
//! marks, and its history hold afterwards, when a mark stands, two requests at
//! once, a kernel that is gone or refuses the change, and every reader of a
//! result whose two marks no longer agree.

use std::time::Duration;

use provatia_kernel_client::ResultStatus;
use provatia_kernel_testing::recording::RecordingProxy;
use provatia_platform::access::Role;
use provatia_platform::id::{EntryId, ResponseToMarkId};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::cohort_scores::{PU_STD, computed, standardised};
use crate::instance::{Answer, SendChecked};
use crate::marking_races::unheard;
use crate::rescoring::rescore_essay;
use crate::result_documents::{document, exported};
use crate::score_board::{board_once, with_board};
use crate::score_reports::with_reports;
use crate::support::{
    Published, essay_package, essays_written, essays_written_through, marked_by_one, open_window,
    the_attempt, with_test, within, work_due, write_essay_and_end,
};
use crate::two_markers::{
    SCORE, essay_of_two_markers, result, send_due, state, take_adjudication, take_and_mark,
};

/// The response `marker` takes next and gives `score`.
async fn marked(published: &Published, marker: &str, score: u8) -> String {
    let given = take_and_mark(published, marker, &json!(score)).await;
    assert_eq!(given.status(), StatusCode::CREATED, "{}", given.text());
    let given: Value = given.json();
    given["response"]
        .as_str()
        .expect("an identifier")
        .to_owned()
}

/// The answer to `marker` changing their mark for `response` to `score`.
async fn change(published: &Published, marker: &str, response: &str, score: u8) -> Answer {
    published
        .change_mark(marker, response, &json!({ "SCORE": score }))
        .await
}

/// The staff session of an administrator.
async fn administrator(published: &Published) -> String {
    published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await
}

/// Where `response` stands, and its marks: the score of each, whether its
/// marker replaced it, and why the kernel refused it, as `session` reads them.
async fn marks_of(published: &Published, session: &str, response: &str) -> Value {
    let path = format!("/v1/responses/{response}/marks");
    let held = published.instance.read(&path, session).await;
    let marks = held["marks"].as_array().expect("the marks").iter();
    let marks = marks.map(|mark| {
        let is_replaced = mark["replaced_at"].is_string();
        json!([mark["values"]["SCORE"], is_replaced, mark["refused"]])
    });
    json!([held["state"], marks.collect::<Vec<_>>()])
}

/// platform/marking#Wrong key
#[tokio::test]
async fn a_changed_mark_gives_the_result_its_score_and_the_one_before_stays_on_record() {
    let (published, ani) = marked_by_one(1).await;
    let dewi = administrator(&published).await;
    let response = marked(&published, &ani, 3).await;

    let changed = change(&published, &ani, &response, 5).await;

    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    let changed: Value = changed.json();
    assert_eq!(changed["values"], json!({ "SCORE": 5.0 }));
    assert_eq!(
        result(&published).await,
        (ResultStatus::Final, 3, Some(5.0))
    );
    let path = format!("/v1/responses/{response}/marks");
    let held = published.instance.read(&path, &dewi).await;
    assert_eq!(held["state"], "settled");
    let [three, five] = &held["marks"].as_array().expect("the marks")[..] else {
        panic!("{held}");
    };
    assert_eq!(three["values"], json!({ "SCORE": 3.0 }));
    assert_eq!(three["replaced_at"], five["marked_at"]);
    assert_eq!(
        (&five["id"], &five["values"]),
        (&changed["id"], &changed["values"])
    );
    assert!(five.get("replaced_at").is_none(), "{five}");
    let path = format!("/v1/attempts/{}/result", the_attempt(&published).await);
    let read = published.instance.read(&path, &dewi).await;
    let revisions = read["revisions"].as_array().expect("the revisions").iter();
    let kinds: Vec<&Value> = revisions.map(|revision| &revision["kind"]).collect();
    assert_eq!(kinds, ["completion", "mark", "mark"]);
    let recorded: Vec<(String, String)> = sqlx::query_as(
        "SELECT action, email_address FROM audit_records
         JOIN staff_members ON staff_member_id = actor_id
         WHERE resource = $1 ORDER BY audit_record_id",
    )
    .bind(&response)
    .fetch_all(&published.instance.database.pool)
    .await
    .expect("the audit records");
    let of_ani = |action: &str| (action.to_owned(), "ani@example.org".to_owned());
    assert_eq!(
        recorded,
        [
            of_ani("response.take"),
            of_ani("mark.record"),
            of_ani("mark.change")
        ]
    );
}

/// platform/marking#First of two marks changed
#[tokio::test]
async fn a_first_mark_changed_before_the_second_is_the_one_that_counts_with_it() {
    let (published, [first, second]) = essay_of_two_markers(SCORE, 0.0, "higher").await;
    let response = marked(&published, &first, 2).await;
    let taken = published.take(&second).await;
    assert_eq!(taken.status(), StatusCode::CREATED, "{}", taken.text());

    let changed = change(&published, &first, &response, 4).await;

    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    assert_eq!(state(&published).await, "awaiting_second");
    // The change has not ended the reservation of the second marker.
    let given = published
        .mark(&second, &response, &json!({ "SCORE": 4 }))
        .await;
    assert_eq!(given.status(), StatusCode::CREATED, "{}", given.text());
    assert_eq!(
        result(&published).await,
        (ResultStatus::Final, 2, Some(4.0))
    );
}

/// Two marks that do not agree are settled by the change of one, and no third
/// marker is needed.
#[tokio::test]
async fn a_mark_changed_to_agree_settles_a_response_that_awaited_adjudication() {
    let (published, [first, second]) = essay_of_two_markers(SCORE, 0.0, "higher").await;
    let response = marked(&published, &first, 2).await;
    marked(&published, &second, 5).await;
    assert_eq!(state(&published).await, "awaiting_adjudication");

    let changed = change(&published, &first, &response, 5).await;

    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    assert_eq!(state(&published).await, "settled");
    assert_eq!(
        result(&published).await,
        (ResultStatus::Final, 2, Some(5.0))
    );
}

/// platform/marking#Two marks that differ once one is changed
#[tokio::test]
async fn a_settled_response_awaits_adjudication_once_a_changed_mark_differs() {
    let (published, [first, second]) = essay_of_two_markers(SCORE, 1.0, "higher").await;
    let dewi = administrator(&published).await;
    let third = published
        .staff_session("citra@example.org", &[Role::Marker])
        .await;
    let response = marked(&published, &first, 4).await;
    marked(&published, &second, 4).await;
    assert_eq!(
        result(&published).await,
        (ResultStatus::Final, 2, Some(4.0))
    );

    let changed = change(&published, &first, &response, 1).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let early: Value = published.release(&dewi, None).await.json();

    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    assert_eq!(state(&published).await, "awaiting_adjudication");
    assert_eq!(early["released"], json!([]), "{early}");
    assert_eq!(early["not_released"][0]["reason"], "result_not_final");
    let taken: Value = take_adjudication(&published, &third).await.json();
    assert_eq!(taken["id"], response.as_str(), "{taken}");
    let shown: Vec<&Value> = (taken["marks"].as_array().expect("the marks").iter())
        .map(|mark| &mark["values"]["SCORE"])
        .collect();
    assert_eq!(shown, [&json!(4.0), &json!(1.0)]);
    let decided = published
        .mark(&third, &response, &json!({ "SCORE": 3 }))
        .await;
    assert_eq!(decided.status(), StatusCode::CREATED, "{}", decided.text());
    assert_eq!(
        result(&published).await,
        (ResultStatus::Final, 3, Some(3.0))
    );
    let late: Value = published.release(&dewi, None).await.json();
    assert_eq!(late["released"].as_array().map(Vec::len), Some(1), "{late}");
}

/// The adjudicator decides what the two marks gave before: the kernel holds
/// that score already and makes no revision of it, and the result is final
/// again.
#[tokio::test]
async fn an_adjudication_that_gives_the_score_held_before_makes_the_result_final_again() {
    let (published, [first, second]) = essay_of_two_markers(SCORE, 1.0, "higher").await;
    let dewi = administrator(&published).await;
    let third = published
        .staff_session("citra@example.org", &[Role::Marker])
        .await;
    let response = marked(&published, &first, 4).await;
    marked(&published, &second, 4).await;
    let changed = change(&published, &first, &response, 1).await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    let path = format!("/v1/attempts/{}/result", the_attempt(&published).await);
    let status = async || published.instance.read(&path, &dewi).await["status"].clone();
    assert_eq!(status().await, "awaiting_marking");

    take_adjudication(&published, &third).await;
    let decided = published
        .mark(&third, &response, &json!({ "SCORE": 4 }))
        .await;

    assert_eq!(decided.status(), StatusCode::CREATED, "{}", decided.text());
    assert_eq!(state(&published).await, "settled");
    assert_eq!(
        result(&published).await,
        (ResultStatus::Final, 2, Some(4.0))
    );
    assert_eq!(status().await, "final");
}

/// The adjudicator, whose mark alone gives the score, changes it.
#[tokio::test]
async fn an_adjudicator_changes_their_own_mark_and_neither_of_the_two_before_is_changed() {
    let (published, [first, second]) = essay_of_two_markers(SCORE, 1.0, "higher").await;
    let third = published
        .staff_session("citra@example.org", &[Role::Marker])
        .await;
    let response = marked(&published, &first, 2).await;
    marked(&published, &second, 5).await;
    let path = format!("/v1/responses/{response}");
    let tag = published.instance.tag_of(&path, &first).await;
    take_adjudication(&published, &third).await;
    let values = json!({ "SCORE": 4 });
    published.mark(&third, &response, &values).await;

    let changed = change(&published, &third, &response, 3).await;
    let refused = published
        .change_mark_tagged(&first, &response, tag.as_deref(), &values)
        .await;

    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    assert_eq!(refused.conflict(), "mark_stands");
    assert_eq!(
        result(&published).await,
        (ResultStatus::Final, 3, Some(3.0))
    );
}

/// platform/marking#Response taken for adjudication
#[tokio::test]
async fn a_mark_that_a_third_marker_has_been_shown_stands_though_they_return_the_response() {
    let (published, [first, second]) = essay_of_two_markers(SCORE, 1.0, "higher").await;
    let third = published
        .staff_session("citra@example.org", &[Role::Marker])
        .await;
    let response = marked(&published, &first, 2).await;
    marked(&published, &second, 5).await;
    let path = format!("/v1/responses/{response}");
    let tag = published.instance.tag_of(&path, &first).await;
    let five = json!({ "SCORE": 5 });
    let ask = || published.change_mark_tagged(&first, &response, tag.as_deref(), &five);

    let taken: Value = take_adjudication(&published, &third).await.json();
    let refused = ask().await;
    let read = published.instance.get(&path, &first).await;
    let returned = published
        .instance
        .delete(&format!("{path}/reservation"), &third)
        .await;
    let still = ask().await;

    assert_eq!(refused.conflict(), "mark_stands");
    assert_eq!(read.status(), StatusCode::NOT_FOUND);
    assert_eq!(returned.status(), StatusCode::NO_CONTENT);
    assert_eq!(still.conflict(), "mark_stands");
    assert_eq!(
        taken["marks"],
        json!([{ "values": { "SCORE": 2.0 } }, { "values": { "SCORE": 5.0 } }])
    );
    assert_eq!(state(&published).await, "awaiting_adjudication");
}

/// platform/marking#Result released
#[tokio::test]
async fn a_mark_stands_once_its_result_is_released_or_its_score_corrected() {
    let (published, ani) = marked_by_one(2).await;
    let dewi = administrator(&published).await;
    let mut marks = Vec::new();
    for _ in 0..2 {
        let response = marked(&published, &ani, 3).await;
        let path = format!("/v1/responses/{response}");
        let tag = published.instance.tag_of(&path, &ani).await;
        marks.push((response, tag));
    }
    let five = json!({ "SCORE": 5 });
    let ask = async |(response, tag): &(String, Option<String>)| {
        published
            .change_mark_tagged(&ani, response, tag.as_deref(), &five)
            .await
    };
    let correct = async |response: &str| {
        let correction = json!({ "outcome": "SCORE", "value": 4, "reason": "Rubric misread" });
        let corrected = published
            .instance
            .correct(response, &dewi, &correction)
            .await;
        assert_eq!(
            corrected.status(),
            StatusCode::CREATED,
            "{}",
            corrected.text()
        );
    };
    let [corrected, released] = &marks[..] else {
        panic!("two responses");
    };

    correct(&corrected.0).await;
    let of_corrected = ask(corrected).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let release = published.release(&dewi, None).await;
    assert_eq!(release.status(), StatusCode::OK, "{}", release.text());
    let of_released = ask(released).await;
    let path = format!("/v1/responses/{}", released.0);
    let read = published.instance.get(&path, &ani).await;
    correct(&released.0).await;

    assert_eq!(of_corrected.conflict(), "mark_stands");
    assert_eq!(of_released.conflict(), "mark_stands");
    assert_eq!(read.status(), StatusCode::NOT_FOUND);
    let path = format!(
        "/v1/examinations/{}/marking-progress",
        published.examination
    );
    let progress = published.instance.read(&path, &ani).await;
    assert!(progress.get("last_mark").is_none(), "{progress}");
}

/// platform/marking#Change whose answer was lost
#[tokio::test]
async fn a_change_sent_twice_is_made_once_and_one_made_on_an_older_mark_is_refused() {
    let (published, ani) = marked_by_one(1).await;
    let dewi = administrator(&published).await;
    let response = marked(&published, &ani, 3).await;
    let path = format!("/v1/responses/{response}");
    let tag = published.instance.tag_of(&path, &ani).await;
    let (five, four) = (json!({ "SCORE": 5 }), json!({ "SCORE": 4 }));
    let send = |values| published.change_mark_tagged(&ani, &response, tag.as_deref(), values);

    let first = send(&five).await;
    let again = send(&five).await;
    let older = send(&four).await;
    let tag = published.instance.tag_of(&path, &ani).await;
    let (two, one) = (json!({ "SCORE": 2 }), json!({ "SCORE": 1 }));
    let send = |values| published.change_mark_tagged(&ani, &response, tag.as_deref(), values);
    let (of_two, of_one) = tokio::join!(send(&two), send(&one));

    assert_eq!(first.status(), StatusCode::OK, "{}", first.text());
    assert_eq!(again.status(), StatusCode::OK, "{}", again.text());
    assert_eq!(first.json::<Value>(), again.json::<Value>());
    assert_eq!(older.status(), StatusCode::PRECONDITION_FAILED);
    let (made, refused, score) = if of_two.status() == StatusCode::OK {
        (of_two, of_one, 2.0)
    } else {
        (of_one, of_two, 1.0)
    };
    assert_eq!(made.status(), StatusCode::OK, "{}", made.text());
    assert_eq!(refused.status(), StatusCode::PRECONDITION_FAILED);
    assert_eq!(
        marks_of(&published, &dewi, &response).await,
        json!([
            "settled",
            [[3.0, true, null], [5.0, true, null], [score, false, null]]
        ])
    );
    assert_eq!(
        result(&published).await,
        (ResultStatus::Final, 4, Some(score))
    );
}

/// platform/marking#Marks of an evening
#[tokio::test]
async fn a_marker_is_led_from_each_mark_to_the_one_they_gave_before_it() {
    let (published, ani) = marked_by_one(7).await;
    let budi = published
        .staff_session("budi@example.org", &[Role::Marker])
        .await;
    let mut given = Vec::new();
    for score in [5, 3, 4] {
        given.push(marked(&published, &ani, score).await);
        marked(&published, &budi, 1).await;
    }
    let progress = format!(
        "/v1/examinations/{}/marking-progress",
        published.examination
    );
    let read = async |path: &str| published.instance.read(path, &ani).await;
    // The scores named one after another, from the last mark that `shown`
    // names, each by the response it leads to.
    let walk = async |shown: Value| {
        let mut shown = shown;
        let mut named = Vec::new();
        while let Some(last) = shown.get("last_mark").cloned() {
            let response = last["response"].as_str().expect("an identifier");
            shown = read(&format!("/v1/responses/{response}")).await;
            assert_eq!(shown["own_mark"]["values"], last["values"], "{shown}");
            named.push(last);
        }
        named
    };

    let taken: Value = published.take(&ani).await.json();
    let named = walk(taken).await;
    let from_the_progress = walk(read(&progress).await).await;
    change(&published, &ani, &given[0], 2).await;
    let changed = walk(read(&progress).await).await;

    let of = |place: usize, score: f64| {
        json!({
            "response": given[place], "item": "ESSAY", "number": 3,
            "title": "Red planet, essay", "values": { "SCORE": score },
        })
    };
    assert_eq!(named, [of(2, 4.0), of(1, 3.0), of(0, 5.0)]);
    assert_eq!(from_the_progress, named);
    assert_eq!(changed, [of(0, 2.0), of(2, 4.0), of(1, 3.0)]);
}

/// platform/marking#Mark that a colleague's differs from
/// platform/marking#Response that somebody else marked
#[tokio::test]
async fn a_marker_reads_their_mark_with_its_response_and_no_sign_of_another() {
    let (published, [first, second]) = essay_of_two_markers(SCORE, 1.0, "higher").await;
    let third = published
        .staff_session("citra@example.org", &[Role::Marker])
        .await;
    let response = marked(&published, &first, 2).await;
    let path = format!("/v1/responses/{response}");
    // The kernel's asset URLs hold a grant that each reading draws.
    let read = async || {
        let mut read = published.instance.read(&path, &first).await;
        read["markup"] = json!(null);
        read
    };
    let alone = read().await;
    marked(&published, &second, 5).await;
    assert_eq!(state(&published).await, "awaiting_adjudication");

    let beside = read().await;

    assert_eq!(beside, alone, "nothing tells of the second mark");
    assert_eq!(beside["own_mark"]["values"], json!({ "SCORE": 2.0 }));
    assert_eq!(beside["reservation_ends_at"], Value::Null);
    assert_eq!(
        beside["responses"]["RESPONSE"],
        json!({ "base": { "string": "Iron oxide in its dust" } })
    );
    let of_none = published.instance.get(&path, &third).await;
    assert_eq!(of_none.status(), StatusCode::NOT_FOUND);
    let changed = published
        .change_mark_tagged(&third, &response, Some("*"), &json!({ "SCORE": 5 }))
        .await;
    assert_eq!(changed.status(), StatusCode::NOT_FOUND);
}

/// platform/marking#Results released at completion
#[tokio::test]
async fn a_marker_is_told_that_a_mark_of_a_released_result_stands_at_once() {
    for (released, stands) in [("at_completion", true), ("by_staff", false)] {
        let mut members = open_window();
        members["results_released"] = json!(released);
        members["candidates_read"] = json!("score");
        let published = Published::by_administrator((&essay_package(), 1), &members).await;
        let token = published.started(published.entry()).await;
        write_essay_and_end(&published, &token).await;
        within(Duration::from_secs(30), async || {
            published.responses().await == 1
        })
        .await;
        let ani = published
            .staff_session("ani@example.org", &[Role::Marker])
            .await;

        let taken: Value = published.take(&ani).await.json();
        let response = taken["id"].as_str().expect("an identifier");
        published.mark(&ani, response, &json!({ "SCORE": 3 })).await;
        let changed = published
            .change_mark_tagged(&ani, response, Some("*"), &json!({ "SCORE": 5 }))
            .await;

        assert_eq!(taken["stands_at_once"], stands, "{released}");
        if stands {
            assert_eq!(changed.conflict(), "mark_stands");
        } else {
            assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
        }
    }
}

/// platform/marking#Kernel gone once a mark is changed
#[tokio::test]
async fn a_changed_mark_the_kernel_does_not_get_is_sent_by_the_queue_and_released_only_then() {
    let proxy = RecordingProxy::start().await;
    let content = (&essay_package()[..], 1);
    let marking = json!({ "markers": 1 });
    let published = essays_written_through(proxy.url().as_str(), content, &marking).await;
    let ani = published
        .staff_session("ani@example.org", &[Role::Marker])
        .await;
    let dewi = administrator(&published).await;
    let response = marked(&published, &ani, 3).await;

    let changed = unheard(&proxy, change(&published, &ani, &response, 5)).await;
    let before = (state(&published).await, result(&published).await);
    let meanwhile = change(&published, &ani, &response, 4).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let early: Value = published.release(&dewi, None).await.json();
    send_due(&published).await;
    let late: Value = published.release(&dewi, None).await.json();

    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    assert_eq!(
        before,
        ("settling".to_owned(), (ResultStatus::Final, 2, Some(3.0)))
    );
    assert_eq!(meanwhile.conflict(), "response_not_settled");
    assert_eq!(early["released"], json!([]), "{early}");
    assert_eq!(early["not_released"][0]["reason"], "result_not_final");
    assert_eq!(late["released"].as_array().map(Vec::len), Some(1), "{late}");
    assert_eq!(
        result(&published).await,
        (ResultStatus::Final, 3, Some(5.0))
    );
}

/// The kernel holds the 3 of before, in the range of the version that refuses
/// the 5, and the result is not final.
///
/// platform/marking#Changed mark that a rescoring has put outside the range
#[tokio::test]
async fn a_changed_mark_the_kernel_refuses_leaves_its_response_to_be_marked_again() {
    let proxy = RecordingProxy::start().await;
    let content = (&essay_package()[..], 1);
    let marking = json!({ "markers": 1 });
    let published = essays_written_through(proxy.url().as_str(), content, &marking).await;
    let ani = published
        .staff_session("ani@example.org", &[Role::Marker])
        .await;
    let dewi = administrator(&published).await;
    let response = marked(&published, &ani, 3).await;
    let changed = unheard(&proxy, change(&published, &ani, &response, 5)).await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());

    rescore_essay(&published, &dewi, 4).await;
    send_due(&published).await;

    let refused = "5 exceeds the declared maximum 4";
    let marks = json!([[3.0, true, null], [5.0, false, refused]]);
    assert_eq!(
        marks_of(&published, &dewi, &response).await,
        json!(["awaiting_first", marks])
    );
    let (held, _, score) = result(&published).await;
    assert_eq!((held, score), (ResultStatus::Final, Some(3.0)));
    let path = format!("/v1/attempts/{}/result", the_attempt(&published).await);
    let read = published.instance.read(&path, &dewi).await;
    assert_eq!(read["status"], "awaiting_marking", "{read}");
    let taken: Value = published.take(&ani).await.json();
    assert_eq!(taken["refused_mark"], json!({ "values": { "SCORE": 5.0 } }));
    let anew = published
        .mark(&ani, &response, &json!({ "SCORE": 4 }))
        .await;
    assert_eq!(anew.status(), StatusCode::CREATED, "{}", anew.text());
    let (held, _, score) = result(&published).await;
    assert_eq!((held, score), (ResultStatus::Final, Some(4.0)));
    let read = published.instance.read(&path, &dewi).await;
    assert_eq!(read["status"], "final", "{read}");
}

/// The range is that of the version which a rescoring has put in place since
/// the mark was given.
#[tokio::test]
async fn a_mark_changed_after_a_rescoring_keeps_to_the_range_that_scores_it_now() {
    let (published, ani) = marked_by_one(1).await;
    let dewi = administrator(&published).await;
    let response = marked(&published, &ani, 3).await;
    rescore_essay(&published, &dewi, 4).await;

    let above = change(&published, &ani, &response, 5).await;
    let within_it = change(&published, &ani, &response, 4).await;

    assert_eq!(above.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(above.json::<Value>()["errors"][0]["field"], "/values/SCORE");
    assert_eq!(within_it.status(), StatusCode::OK, "{}", within_it.text());
    let (held, _, score) = result(&published).await;
    assert_eq!((held, score), (ResultStatus::Final, Some(4.0)));
}

/// A third marker takes the response, and is shown the 2, while the change of
/// it still asks the kernel.
#[tokio::test]
async fn a_mark_shown_to_a_third_marker_while_its_change_is_under_way_stands() {
    let proxy = RecordingProxy::start().await;
    let content = (&essay_package()[..], 1);
    let marking = json!({ "markers": 2, "tolerance": 1, "resolution": "higher" });
    let published = essays_written_through(proxy.url().as_str(), content, &marking).await;
    let mut markers = Vec::new();
    for name in ["ani", "budi", "citra"] {
        let email_address = format!("{name}@example.org");
        markers.push(
            published
                .staff_session(&email_address, &[Role::Marker])
                .await,
        );
    }
    let response = marked(&published, &markers[0], 2).await;
    marked(&published, &markers[1], 5).await;
    let path = format!("/v1/responses/{response}");
    let tag = published.instance.tag_of(&path, &markers[0]).await;
    let asked = proxy.hold("/result");
    let five = json!({ "SCORE": 5 });

    let (overtaken, taken) = tokio::join!(
        published.change_mark_tagged(&markers[0], &response, tag.as_deref(), &five),
        async {
            asked.arrived().await;
            let taken = take_adjudication(&published, &markers[2]).await;
            asked.release();
            taken
        }
    );

    assert_eq!(taken.status(), StatusCode::CREATED, "{}", taken.text());
    let shown = taken.json::<Value>()["marks"][0]["values"].clone();
    assert_eq!(shown, json!({ "SCORE": 2.0 }));
    assert_eq!(overtaken.conflict(), "mark_stands");
}

/// A program marks and changes its mark as a person does, and no other
/// credential does.
#[tokio::test]
async fn a_credential_changes_its_own_mark_and_none_of_another() {
    let published = essays_written(1, &essay_package(), &json!({ "markers": 1 })).await;
    let dewi = administrator(&published).await;
    let mut secrets = Vec::new();
    for _ in 0..2 {
        let issued = published
            .instance
            .platform_credential(&dewi, &["marks:write"])
            .await;
        secrets.push(issued["secret"].as_str().expect("a secret").to_owned());
    }
    let ask =
        async |method: Method, path: &str, (secret, tag): (&str, &str), body: Option<Value>| {
            let mut request = published.instance.request(method, path).bearer_auth(secret);
            if let Some(body) = body {
                request = request.json(&body).header("If-Match", tag);
            }
            request.send_checked().await
        };
    let next = format!(
        "/v1/examinations/{}/items/ESSAY/next-response",
        published.examination
    );
    let (first, second) = (secrets[0].as_str(), secrets[1].as_str());
    let taken = ask(Method::POST, &next, (first, ""), None).await;
    let taken: Value = taken.json_with(StatusCode::CREATED);
    let response = format!("/v1/responses/{}", taken["id"].as_str().expect("one"));
    let values = |score: u8| Some(json!({ "values": { "SCORE": score } }));
    let marks = format!("{response}/marks");
    let given = ask(Method::POST, &marks, (first, "*"), values(3)).await;
    assert_eq!(given.status(), StatusCode::CREATED, "{}", given.text());
    let read = ask(Method::GET, &response, (first, ""), None).await;
    let tag = read.headers()["etag"].to_str().expect("a tag").to_owned();
    let own = format!("{response}/own-mark");

    let of_another = ask(Method::PUT, &own, (second, &tag), values(5)).await;
    let changed = ask(Method::PUT, &own, (first, &tag), values(5)).await;

    assert_eq!(of_another.status(), StatusCode::NOT_FOUND);
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    assert_eq!(
        result(&published).await,
        (ResultStatus::Final, 3, Some(5.0))
    );
}

/// The essay package whose test declares `PU_STD` besides its `SCORE`.
fn with_cohort_score() -> Vec<(String, Vec<u8>)> {
    let score = r#"base-type="float" normal-maximum="12"/>"#;
    with_test(&essay_package(), |test| {
        assert!(test.contains(score), "the test declares SCORE");
        test.replace(score, &format!("{score}{PU_STD}"))
    })
}

/// What staff read of a result whose two marks no longer agree: that it awaits
/// a mark, wherever it is read, though the kernel holds the score that they
/// gave before.
///
/// platform/results#Marks that no longer agree
#[tokio::test]
async fn a_result_awaits_marking_for_every_reader_once_a_changed_mark_differs() {
    let mut members = open_window();
    members["candidates_read"] = json!("score");
    members["marking"] = json!({ "markers": 2, "tolerance": 1, "resolution": "higher" });
    members["rank"] = json!({ "outcomes": ["SCORE"], "shown_to_candidates": true });
    members["cohort_scores"] = json!([standardised(500.0)]);
    let published = Published::by_administrator((&with_cohort_score(), 2), &members).await;
    let dewi = published.session.clone();
    for (entry, _) in &published.codes {
        let token = published.started(*entry).await;
        write_essay_and_end(&published, &token).await;
    }
    within(Duration::from_secs(30), async || {
        published.responses().await == 2
    })
    .await;
    let mut markers = Vec::new();
    for name in ["ani", "budi"] {
        let email_address = format!("{name}@example.org");
        markers.push(
            published
                .staff_session(&email_address, &[Role::Marker])
                .await,
        );
    }
    let first = [
        marked(&published, &markers[0], 4).await,
        marked(&published, &markers[0], 3).await,
    ];
    for _ in 0..2 {
        // Each as the first marker gave it, which leaves both settled.
        let taken: Value = published.take(&markers[1]).await.json();
        let response = taken["id"].as_str().expect("an identifier");
        let score = if response == first[0] { 4 } else { 3 };
        let values = json!({ "SCORE": score });
        let given = published.mark(&markers[1], response, &values).await;
        assert_eq!(given.status(), StatusCode::CREATED, "{}", given.text());
    }
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let scored = computed(&published, &dewi).await;
    assert!(
        scored["cohort_scoring"]["last_computation"]["refusal"].is_null(),
        "{scored}"
    );
    published.final_results(2).await;
    published.compute_ranks().await;
    let examination = format!("/v1/examinations/{}", published.examination);
    let results = format!("{examination}/results");
    let export = format!("{results}/export");
    // The status, the scores, and the rank of each result, in the list and in
    // the export.
    let listed = async || {
        let listed = published.instance.read(&results, &dewi).await;
        let mut listed: Vec<Value> = (listed["data"].as_array().expect("the results").iter())
            .map(|entry| {
                let attempt = &entry["attempts"][0];
                let outcomes = attempt["outcomes"].as_array().expect("the outcomes").iter();
                let values: Vec<_> = outcomes.map(|outcome| outcome.get("value")).collect();
                json!([
                    attempt["status"],
                    values.iter().flatten().count(),
                    entry["rank"]["rank"]
                ])
            })
            .collect();
        listed.sort_by_key(ToString::to_string);
        listed
    };
    let rows = async || {
        let exported = published.instance.get(&export, &dewi).await;
        let mut rows = exported.columns(["status", "SCORE", "PU_STD", "rank"]);
        rows.sort_unstable();
        rows
    };
    assert_eq!(
        listed().await,
        [json!(["final", 2, 1]), json!(["final", 2, 2])]
    );
    assert_eq!(
        rows().await.iter().filter(|row| row[0] == "final").count(),
        2
    );

    let changed = change(&published, &markers[0], &first[0], 1).await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    published.compute_ranks().await;

    assert_eq!(
        listed().await,
        [json!(["awaiting_marking", 0, null]), json!(["final", 2, 1])]
    );
    let [awaiting, whole] = &rows().await[..] else {
        panic!("two rows");
    };
    assert_eq!(*awaiting, ["awaiting_marking", "", "", ""]);
    assert_eq!((whole[0].as_str(), whole[1].as_str()), ("final", "3.0"));
    let attempt: String = sqlx::query_scalar(
        "SELECT attempt_id FROM responses WHERE state = 'awaiting_adjudication'",
    )
    .fetch_one(&published.instance.database.pool)
    .await
    .expect("the attempt");
    let path = format!("/v1/attempts/{attempt}/result");
    let read = published.instance.read(&path, &dewi).await;
    assert_eq!(read["status"], "awaiting_marking", "{read}");
    let essay = (read["items"].as_array().expect("the items").iter())
        .find(|item| item["key"] == "ESSAY")
        .expect("the essay");
    assert_eq!(essay["outcomes"].get("SCORE"), None, "{essay}");
    let item = published
        .instance
        .read(&format!("{path}/items/ESSAY"), &dewi)
        .await;
    assert_eq!(item["outcomes"].get("SCORE"), None, "{item}");
    let written = document(&published, &dewi, &attempt.clone().into()).await;
    let archive = exported(&published, &dewi).await;
    let name = format!("{attempt}.xml");
    let of_archive = archive.iter().find(|(path, _)| path.ends_with(&name));
    for text in [&written, &of_archive.expect("its document").1] {
        assert!(
            text.contains(r#"sessionStatus="pendingExternalScoring""#),
            "{text}"
        );
        assert!(!text.contains("<value>4"), "{text}");
    }
    let releasable = published
        .instance
        .read(&format!("{examination}/release"), &dewi)
        .await;
    // The other result awaits its cohort score, which rests on both.
    assert_eq!(releasable["not_final"], 2, "{releasable}");
    work_due(&published.instance, "cohort_scores").await;
    let scoring = published.instance.read(&examination, &dewi).await;
    assert_eq!(scoring["cohort_scoring"]["computing"], true, "{scoring}");
}

/// An examination released at completion releases a result that may be
/// cancelled once its candidate keeps it, whatever it awaits: here one whose
/// changed mark differs from the other.
///
/// platform/results#Result kept while its marks differ
#[tokio::test]
async fn a_result_kept_while_its_marks_differ_shows_no_score_until_it_is_adjudicated() {
    let mut members = with_board();
    for (name, value) in with_reports().as_object().expect("the members") {
        members[name] = value.clone();
    }
    members["candidates_may_cancel"] = json!(true);
    members["marking"] = json!({ "markers": 2, "tolerance": 1, "resolution": "higher" });
    let published = Published::by_administrator((&essay_package(), 1), &members).await;
    let token = published.enter(published.entry()).await;
    write_essay_and_end(&published, &token).await;
    within(Duration::from_secs(30), async || {
        published.responses().await == 1
    })
    .await;
    let mut markers = Vec::new();
    for name in ["ani", "budi", "citra"] {
        let email_address = format!("{name}@example.org");
        markers.push(
            published
                .staff_session(&email_address, &[Role::Marker])
                .await,
        );
    }
    let response = marked(&published, &markers[0], 4).await;
    marked(&published, &markers[1], 4).await;
    published.final_results(1).await;
    let offered = async || -> Value {
        published
            .as_candidate(Method::GET, "/v1/entry/choice", &token)
            .await
            .json()
    };
    assert_eq!(offered().await["status"], "final");
    let changed = change(&published, &markers[0], &response, 1).await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());

    let before = offered().await;
    let attempt = before["attempt"].as_str().expect("the attempt");
    let kept = published
        .instance
        .request(
            Method::POST,
            &format!("/v1/entry/attempts/{attempt}/choice"),
        )
        .bearer_auth(&token)
        .json(&json!({ "choice": "kept" }))
        .send_checked()
        .await;

    assert_eq!(before["status"], "awaiting_marking", "{before}");
    assert_eq!(kept.status(), StatusCode::OK, "{}", kept.text());
    let read = async || -> Value {
        published
            .as_candidate(Method::GET, "/v1/entry/results", &token)
            .await
            .json()
    };
    let results = read().await;
    assert_eq!(
        results["results"][0]["status"], "awaiting_marking",
        "{results}"
    );
    assert_eq!(results["results"][0]["report_absence"], "pending");
    let board = board_once(&published.instance, &published.examination, |board| {
        board["rows"][0].is_object()
    })
    .await;
    assert_eq!(board["awaiting_marking"], 1, "{board}");
    assert_eq!(board["rows"][0]["values"], json!([null]), "{board}");
    let taken = take_adjudication(&published, &markers[2]).await;
    assert_eq!(taken.status(), StatusCode::CREATED, "{}", taken.text());
    let decided = published
        .mark(&markers[2], &response, &json!({ "SCORE": 4 }))
        .await;
    assert_eq!(decided.status(), StatusCode::CREATED, "{}", decided.text());
    let board = board_once(&published.instance, &published.examination, |board| {
        board["awaiting_marking"] == 0
    })
    .await;
    assert_eq!(
        board["rows"][0]["values"],
        json!([{ "base": { "float": 4.0 } }])
    );
    assert_eq!(read().await["results"][0]["status"], "final");
    // The kernel held the 4 before and says nothing of it, and the report is
    // issued all the same.
    within(Duration::from_secs(60), async || {
        read().await["results"][0]["report_number"].is_string()
    })
    .await;
}

/// Each entry with its token, its response, and its attempt, in the order in
/// which `ani` gives them `scores`, of an examination whose creation gives it
/// `members`, conducted by an administrator.
async fn essays_scored(
    content: &[(String, Vec<u8>)],
    members: &Value,
    scores: &[u8],
) -> (Published, String, Vec<(EntryId, String, String, String)>) {
    let published = Published::by_administrator((content, scores.len()), members).await;
    let mut tokens = Vec::new();
    for (entry, _) in &published.codes {
        let token = published.started(*entry).await;
        write_essay_and_end(&published, &token).await;
        tokens.push((*entry, token));
    }
    let written = i64::try_from(scores.len()).expect("a few");
    within(Duration::from_secs(30), async || {
        published.responses().await == written
    })
    .await;
    let ani = published
        .staff_session("ani@example.org", &[Role::Marker])
        .await;
    let mut scored = Vec::new();
    for score in scores {
        let response = marked(&published, &ani, *score).await;
        let id: ResponseToMarkId = response.parse().expect("an identifier");
        let (entry, attempt): (EntryId, String) =
            sqlx::query_as("SELECT entry_id, attempt_id FROM responses WHERE response_id = $1")
                .bind(id)
                .fetch_one(&published.instance.database.pool)
                .await
                .expect("the response");
        let of_entry = tokens.iter().find(|(of, _)| *of == entry);
        let token = of_entry.expect("its candidate").1.clone();
        scored.push((entry, token, response, attempt));
    }
    (published, ani, scored)
}

/// One result is left out of the release, as one under investigation, and its
/// marker then changes their mark: the results that candidates read already
/// keep their cohort scores.
#[tokio::test]
async fn a_released_cohort_score_stays_when_a_mark_of_a_result_left_out_is_changed() {
    let mut members = open_window();
    members["candidates_read"] = json!("score");
    members["marking"] = json!({ "markers": 1 });
    members["rank"] = json!({ "outcomes": ["SCORE"], "shown_to_candidates": true });
    members["cohort_scores"] = json!([standardised(500.0)]);
    let content = with_test(&with_cohort_score(), |test| {
        let declared = r#"identifier="PU_STD""#;
        assert!(test.contains(declared), "the test declares {declared}");
        test.replace(declared, &format!(r#"{declared} view="candidate""#))
    });
    let (published, ani, scored) = essays_scored(&content, &members, &[1, 3, 5]).await;
    let dewi = published.session.clone();
    assert_eq!(published.close().await.status(), StatusCode::OK);
    computed(&published, &dewi).await;
    published.final_results(3).await;
    let release = published
        .release(&dewi, Some(&[scored[0].0, scored[1].0]))
        .await;
    assert_eq!(release.status(), StatusCode::OK, "{}", release.text());
    published.compute_ranks().await;
    let read = async || {
        let mut read = Vec::new();
        for (_, token, _, attempt) in &scored[..2] {
            let results: Value = published
                .as_candidate(Method::GET, "/v1/entry/results", token)
                .await
                .json();
            let of_staff = published
                .instance
                .read(&format!("/v1/attempts/{attempt}/result"), &dewi)
                .await;
            let kinds: Vec<Value> = (of_staff["revisions"].as_array().expect("a list").iter())
                .map(|revision| json!([revision["kind"], revision["reason"], revision["given"]]))
                .collect();
            read.push(json!([results["results"][0], kinds]));
        }
        read
    };
    let before = read().await;

    let changed = change(&published, &ani, &scored[2].2, 1).await;
    computed(&published, &dewi).await;
    published.compute_ranks().await;
    let after = read().await;

    println!("the change: {} {}", changed.status(), changed.text());
    println!(
        "before: {}",
        serde_json::to_string_pretty(&before).expect("a text")
    );
    println!(
        "after: {}",
        serde_json::to_string_pretty(&after).expect("a text")
    );
    assert_eq!(after, before);
}

/// A candidate reads the outcomes and keeps them for good before any release,
/// and the marker then changes the mark they rest on.
#[tokio::test]
async fn a_mark_stands_once_a_candidate_has_kept_the_result_it_gave() {
    for released in ["by_staff", "at_completion"] {
        let mut members = open_window();
        members["candidates_read"] = json!("score");
        members["results_released"] = json!(released);
        members["candidates_may_cancel"] = json!(true);
        members["marking"] = json!({ "markers": 1 });
        let (published, ani, scored) = essays_scored(&essay_package(), &members, &[4]).await;
        published.final_results(1).await;
        let dewi = published.session.clone();
        let (_, token, response, attempt) = &scored[0];
        let offered: Value = published
            .as_candidate(Method::GET, "/v1/entry/choice", token)
            .await
            .json();
        let path = format!("/v1/responses/{response}");
        let own = published.instance.read(&path, &ani).await;
        let keep = async || {
            published
                .instance
                .request(
                    Method::POST,
                    &format!("/v1/entry/attempts/{attempt}/choice"),
                )
                .bearer_auth(token)
                .json(&json!({ "choice": "kept" }))
                .send_checked()
                .await
        };
        // The candidate has read the 4 in both, and in the first chosen by it.
        let (kept, changed) = if released == "by_staff" {
            let kept = keep().await;
            (kept, change(&published, &ani, response, 1).await)
        } else {
            let changed = change(&published, &ani, response, 1).await;
            (keep().await, changed)
        };
        assert_eq!(published.close().await.status(), StatusCode::OK);
        if released == "by_staff" {
            published.release(&dewi, None).await;
        }
        let read: Value = published
            .as_candidate(Method::GET, "/v1/entry/results", token)
            .await
            .json();

        println!("{released}: offered {}", offered["outcomes"]);
        println!("{released}: stands_at_once {}", own["stands_at_once"]);
        println!(
            "{released}: kept {}, changed {}",
            kept.status(),
            changed.status()
        );
        println!("{released}: read {}", read["results"][0]["outcomes"]);
        assert_eq!(
            read["results"][0]["outcomes"], offered["outcomes"],
            "{released}"
        );
    }
}

/// A change of the comment alone gives no score, and the result stays final
/// while the kernel is gone.
#[tokio::test]
async fn a_change_of_the_comment_alone_leaves_the_result_final() {
    let proxy = RecordingProxy::start().await;
    let content = (&essay_package()[..], 1);
    let marking = json!({ "markers": 1 });
    let published = essays_written_through(proxy.url().as_str(), content, &marking).await;
    let ani = published
        .staff_session("ani@example.org", &[Role::Marker])
        .await;
    let dewi = administrator(&published).await;
    let response = marked(&published, &ani, 3).await;
    let path = format!("/v1/responses/{response}");
    let tag = published.instance.tag_of(&path, &ani).await;
    let body = json!({ "values": { "SCORE": 3 }, "comment": "Names rust alone." });
    let own = format!("{path}/own-mark");

    let scores = proxy.hold_change("/result/scores");
    let request = (Method::PUT, own.as_str());
    let commented = published
        .instance
        .replace(request, &ani, tag.as_deref(), &body);
    // Any score that is sent does not reach the kernel.
    let commented = tokio::select! {
        commented = commented => commented,
        () = async {
            scores.arrived().await;
            scores.refuse_once(json!({
                "type": "about:blank", "title": "Internal Server Error", "status": 500,
                "code": "internal_error",
            }));
            std::future::pending::<()>().await;
        } => unreachable!("the request is answered"),
    };
    let stands = state(&published).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let release: Value = published.release(&dewi, None).await.json();

    assert_eq!(commented.status(), StatusCode::OK, "{}", commented.text());
    assert_eq!(stands, "settled", "{release}");
}

/// The adjudicator who comes back to their mark reads the two that they
/// decided between, as they did when they gave it.
#[tokio::test]
async fn an_adjudicator_reads_the_two_marks_again_with_their_own() {
    let (published, [first, second]) = essay_of_two_markers(SCORE, 1.0, "higher").await;
    let third = published
        .staff_session("citra@example.org", &[Role::Marker])
        .await;
    let response = marked(&published, &first, 2).await;
    marked(&published, &second, 5).await;
    let taken: Value = take_adjudication(&published, &third).await.json();
    let values = json!({ "SCORE": 4 });
    published.mark(&third, &response, &values).await;

    let path = format!("/v1/responses/{response}");
    let again = published.instance.read(&path, &third).await;

    assert_eq!(again["own_mark"]["values"], json!({ "SCORE": 4.0 }));
    assert_eq!(again["marks"], taken["marks"]);
}
