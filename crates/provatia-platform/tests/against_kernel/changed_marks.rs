//! Marks that their marker changes, against a kernel: what the result, its
//! marks, and its history hold afterwards, when a mark stands, two requests at
//! once, a kernel that is gone or refuses the change, and every reader of a
//! result whose two marks no longer agree.

use provatia_kernel_client::ResultStatus;
use provatia_kernel_testing::recording::RecordingProxy;
use provatia_platform::access::Role;
use provatia_platform::id::{EntryId, ResponseToMarkId};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::cohort_scores::{self, PU_STD, computed, standardised};
use crate::instance::Answer;
use crate::marking_races::unheard;
use crate::rescoring::rescore_essay;
use crate::support::{
    Published, essay_package, essays_written_through, essays_written_under, marked_by_one,
    open_window, the_attempt, with_test, work_done,
};
use crate::two_markers::{
    SCORE, essay_of_two_markers, recorded, result, send_due, state, take_adjudication,
    take_and_mark,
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
/// marker replaced it, and the ranges it waits under, as `session` reads them.
async fn marks_of(published: &Published, session: &str, response: &str) -> Value {
    let path = format!("/v1/responses/{response}/marks");
    let held = published.instance.read(&path, session).await;
    let marks = held["marks"].as_array().expect("the marks").iter();
    let marks = marks.map(|mark| {
        let is_replaced = mark["replaced_at"].is_string();
        json!([mark["values"]["SCORE"], is_replaced, mark["other_ranges"]])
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
    assert_eq!(*five, changed);
    let path = format!("/v1/attempts/{}/result", the_attempt(&published).await);
    let read = published.instance.read(&path, &dewi).await;
    let revisions = read["revisions"].as_array().expect("the revisions").iter();
    let kinds: Vec<&Value> = revisions.map(|revision| &revision["kind"]).collect();
    assert_eq!(kinds, ["completion", "mark", "mark"]);
    let recorded: Vec<String> = sqlx::query_scalar(
        "SELECT action FROM audit_records WHERE resource = $1 ORDER BY audit_record_id",
    )
    .bind(&response)
    .fetch_all(&published.instance.database.pool)
    .await
    .expect("the audit records");
    assert_eq!(recorded, ["response.take", "mark.record", "mark.change"]);
}

/// platform/marking#Comment changed alone
#[tokio::test]
async fn a_change_of_the_comment_alone_leaves_the_score_and_its_result_as_they_are() {
    let (published, ani) = marked_by_one(1).await;
    let response = marked(&published, &ani, 3).await;
    let path = format!("/v1/responses/{response}");
    let tag = published.instance.tag_of(&path, &ani).await;
    let body = json!({ "values": { "SCORE": 3 }, "comment": "Names rust alone." });
    let own = format!("{path}/own-mark");

    let changed = published
        .instance
        .replace((Method::PUT, &own), &ani, tag.as_deref(), &body)
        .await
        .json_with(StatusCode::OK);

    assert_eq!(changed["comment"], "Names rust alone.");
    let read = published.instance.read(&path, &ani).await;
    assert_eq!(read["own_mark"], changed);
    // It is recorded each time that a response is settled.
    let (_, settled, _) = recorded(&published).await;
    assert_eq!((settled, state(&published).await.as_str()), (1, "settled"));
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

/// The marks that `marker` may change, as they list them.
async fn own_marks(published: &Published, marker: &str) -> Vec<Value> {
    let path = format!("/v1/examinations/{}/own-marks", published.examination);
    let listed = published.instance.read(&path, marker).await;
    listed["data"].as_array().expect("the marks").clone()
}

/// platform/marking#Response taken for adjudication
/// platform/marking#Mark of the third marker read again
/// platform/marking#Marks that stand
#[tokio::test]
async fn two_marks_stand_once_a_third_marker_is_shown_them_who_changes_their_own() {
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

    let before = own_marks(&published, &first).await.len();
    let taken: Value = take_adjudication(&published, &third).await.json();
    let listed = own_marks(&published, &first).await;
    let while_taken = ask().await;
    let read = published.instance.get(&path, &first).await;
    let returned = published
        .instance
        .delete(&format!("{path}/reservation"), &third)
        .await;
    let once_returned = ask().await;
    take_adjudication(&published, &third).await;
    let four = json!({ "SCORE": 4 });
    published.mark(&third, &response, &four).await;
    let again = published.instance.read(&path, &third).await;
    let changed = change(&published, &third, &response, 3).await;
    let once_decided = ask().await;

    for refused in [while_taken, once_returned, once_decided] {
        assert_eq!(refused.conflict(), "mark_stands");
    }
    assert_eq!(read.status(), StatusCode::NOT_FOUND);
    assert_eq!((before, listed), (1, Vec::new()));
    assert_eq!(returned.status(), StatusCode::NO_CONTENT);
    let given = |score: f64| {
        let ranges = json!({ "SCORE": { "minimum": 0.0, "maximum": 5.0 } });
        json!({ "values": { "SCORE": score }, "ranges": ranges })
    };
    let two = json!([given(2.0), given(5.0)]);
    assert_eq!(taken["marks"], two);
    assert_eq!(again["own_mark"]["values"], json!({ "SCORE": 4.0 }));
    assert_eq!(again["marks"], two);
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    assert_eq!(
        result(&published).await,
        (ResultStatus::Final, 3, Some(3.0))
    );
}

/// platform/marking#Result released
/// platform/marking#Marks that stand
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
    let once_corrected = own_marks(&published, &ani).await;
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
    let responses: Vec<&Value> = once_corrected
        .iter()
        .map(|mark| &mark["response"])
        .collect();
    assert_eq!(responses, [released.0.as_str()]);
    assert_eq!(own_marks(&published, &ani).await, Vec::<Value>::new());
}

/// Of three results one is left out of the release, as one under
/// investigation. Until then a changed mark has every cohort score computed
/// again, and from then on that of its own result alone.
///
/// platform/marking#Result left out of the first release
#[tokio::test]
async fn a_mark_changed_after_the_release_of_others_moves_none_of_their_cohort_scores() {
    let mut members = open_window();
    members["marking"] = json!({ "markers": 1 });
    members["cohort_scores"] = json!([standardised(500.0)]);
    let published = essays_written_under(&members, (&with_cohort_score(), 3)).await;
    let dewi = published.session.clone();
    let ani = published
        .staff_session("ani@example.org", &[Role::Marker])
        .await;
    let mut last = String::new();
    for score in [1, 3, 5] {
        last = marked(&published, &ani, score).await;
    }
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let scores = async || {
        computed(&published, &dewi).await;
        let results = cohort_scores::results(&published, &dewi).await;
        let mut scores: Vec<f64> = (results.iter())
            .map(|(_, score, _)| score.as_f64().expect("a cohort score"))
            .collect();
        scores.sort_by(f64::total_cmp);
        scores
    };
    let before = scores().await;

    let changed = change(&published, &ani, &last, 3).await;
    let after = scores().await;
    let response: ResponseToMarkId = last.parse().expect("an identifier");
    let others: Vec<EntryId> =
        sqlx::query_scalar("SELECT entry_id FROM responses WHERE response_id <> $1")
            .bind(response)
            .fetch_all(&published.instance.database.pool)
            .await
            .expect("the entries");
    let release = published.release(&dewi, Some(&others)).await;
    let left_out = change(&published, &ani, &last, 5).await;
    let released = scores().await;

    assert_eq!(before, [377.53, 500.0, 622.47]);
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    assert_eq!(after, [358.58, 570.71, 570.71]);
    let release = release.json_with(StatusCode::OK);
    assert_eq!(release["released"].as_array().map(Vec::len), Some(2));
    assert_eq!(left_out.status(), StatusCode::OK, "{}", left_out.text());
    assert_eq!(released, [358.58, 570.71, 782.84]);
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
    let another = sqlx::query(
        "INSERT INTO marks (organization_id, mark_id, response_id, examination_id, marked_by,
                            marked_by_id, outcome_values, outcome_ranges, marked_at)
         SELECT organization_id, gen_random_uuid(), response_id, examination_id, marked_by,
                marked_by_id, outcome_values, outcome_ranges, now()
         FROM marks WHERE counts",
    )
    .execute(&published.instance.database.pool)
    .await;
    let another = another.expect_err("two marks of one marker that count");
    let violated = another.as_database_error().expect("the database's");
    assert_eq!(violated.constraint(), Some("marks_marker"));
}

/// platform/marking#Marks of an evening
/// platform/marking#Own marks of an examination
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
    let listed = own_marks(&published, &ani).await;
    change(&published, &ani, &given[0], 2).await;
    let changed = own_marks(&published, &ani).await;
    let path = format!("/v1/examinations/{}/own-marks", published.examination);
    let first = read(&format!("{path}?limit=2")).await;
    let cursor = first["next_cursor"].as_str().expect("another page");
    let second = read(&format!("{path}?limit=2&cursor={cursor}")).await;

    let of = |place: usize, score: f64, marked_at: &Value| {
        json!({
            "response": given[place], "item": "ESSAY", "number": 3,
            "title": "Red planet, essay", "values": { "SCORE": score }, "marked_at": marked_at,
        })
    };
    let [four, three, five] = &named[..] else {
        panic!("{named:?}");
    };
    assert_eq!(*four, of(2, 4.0, &four["marked_at"]));
    assert_eq!(*three, of(1, 3.0, &three["marked_at"]));
    assert_eq!(*five, of(0, 5.0, &five["marked_at"]));
    assert_eq!(listed, named);
    let own = read(&format!("/v1/responses/{}", given[0])).await["own_mark"].clone();
    let two = of(0, 2.0, &own["marked_at"]);
    assert_eq!(changed, [two.clone(), four.clone(), three.clone()]);
    assert_eq!(first["data"], json!([two, four]));
    assert_eq!(second, json!({ "data": [three] }));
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
    let agreed = change(&published, &first, &response, 5).await;
    assert_eq!(agreed.status(), StatusCode::OK, "{}", agreed.text());
    assert_eq!(
        result(&published).await,
        (ResultStatus::Final, 2, Some(5.0))
    );
}

/// platform/marking#Result that its candidate reads or cancels at once
#[tokio::test]
async fn a_marker_is_told_where_a_mark_stands_as_it_is_recorded() {
    for (released, may_cancel, stands) in [
        ("at_completion", false, true),
        ("by_staff", true, true),
        ("by_staff", false, false),
    ] {
        let mut members = open_window();
        members["results_released"] = json!(released);
        members["candidates_may_cancel"] = json!(may_cancel);
        members["candidates_read"] = json!("score");
        let published = essays_written_under(&members, (&essay_package(), 1)).await;
        let ani = published
            .staff_session("ani@example.org", &[Role::Marker])
            .await;

        let taken: Value = published.take(&ani).await.json();
        let response = taken["id"].as_str().expect("an identifier");
        published.mark(&ani, response, &json!({ "SCORE": 3 })).await;
        let changed = published
            .change_mark_tagged(&ani, response, Some("*"), &json!({ "SCORE": 5 }))
            .await;

        assert_eq!(taken["stands_at_once"], stands, "{released}, {may_cancel}");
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

/// platform/marking#Mark that the kernel is sent after a rescoring
#[tokio::test]
async fn a_changed_mark_the_kernel_did_not_get_before_a_rescoring_waits_as_any_other() {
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

    let out_of_4 = json!({ "SCORE": { "minimum": 0.0, "maximum": 4.0 } });
    let marks = json!([[3.0, true, null], [5.0, false, out_of_4]]);
    assert_eq!(
        marks_of(&published, &dewi, &response).await,
        json!(["awaiting_first", marks])
    );
    let (held, _, score) = result(&published).await;
    assert_eq!((held, score), (ResultStatus::PendingExternalScoring, None));
    let path = format!("/v1/attempts/{}/result", the_attempt(&published).await);
    let read = published.instance.read(&path, &dewi).await;
    assert_eq!(read["status"], "awaiting_marking", "{read}");
    let taken: Value = published.take(&ani).await.json();
    let out_of_5 = json!({ "SCORE": { "minimum": 0.0, "maximum": 5.0 } });
    assert_eq!(
        taken["earlier_mark"],
        json!({ "values": { "SCORE": 5.0 }, "ranges": out_of_5 })
    );
    let anew = published
        .mark(&ani, &response, &json!({ "SCORE": 4 }))
        .await;
    assert_eq!(anew.status(), StatusCode::CREATED, "{}", anew.text());
    let (held, _, score) = result(&published).await;
    assert_eq!((held, score), (ResultStatus::Final, Some(4.0)));
    let read = published.instance.read(&path, &dewi).await;
    assert_eq!(read["status"], "final", "{read}");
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

/// The essay package whose test declares `PU_STD` besides its `SCORE`.
fn with_cohort_score() -> Vec<(String, Vec<u8>)> {
    let score = r#"base-type="float" normal-maximum="12"/>"#;
    with_test(&essay_package(), |test| {
        assert!(test.contains(score), "the test declares SCORE");
        test.replace(score, &format!("{score}{PU_STD}"))
    })
}

/// A closed examination of two essays whose results are final and ranked, and
/// have a cohort score: with its three markers, and the two responses, of which
/// the first two markers gave the first 4 and the second 3.
async fn ranked_and_marked_twice() -> (Published, Vec<String>, [String; 2]) {
    let mut members = open_window();
    members["candidates_read"] = json!("score");
    members["marking"] = json!({ "markers": 2, "tolerance": 1, "resolution": "higher" });
    members["rank"] = json!({ "outcomes": ["SCORE"], "shown_to_candidates": true });
    members["cohort_scores"] = json!([standardised(500.0)]);
    let published = essays_written_under(&members, (&with_cohort_score(), 2)).await;
    let mut markers = Vec::new();
    for name in ["ani", "budi", "citra"] {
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
    let scored = computed(&published, &published.session).await;
    assert!(
        scored["cohort_scoring"]["last_computation"]["refusal"].is_null(),
        "{scored}"
    );
    published.final_results(2).await;
    published.compute_ranks().await;
    (published, markers, first)
}

/// What staff read of a result whose two marks no longer agree: that it awaits
/// a mark, wherever it is read, though the kernel holds the score that they
/// gave before. The other result awaits its cohort score, which rests on both.
///
/// platform/results#Marks that no longer agree
#[tokio::test]
async fn a_result_awaits_marking_for_every_reader_once_a_changed_mark_differs() {
    let (published, markers, first) = ranked_and_marked_twice().await;
    let dewi = published.session.clone();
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
    let both_final = [json!(["final", 2, 1]), json!(["final", 2, 2])];
    assert_eq!(listed().await, both_final);
    assert_eq!(
        rows().await.iter().filter(|row| row[0] == "final").count(),
        2
    );

    let changed = change(&published, &markers[0], &first[0], 1).await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    // No table is written while the computation is tried.
    work_done(&published.instance, "cohort_scores").await;
    published.compute_ranks().await;

    assert_eq!(
        listed().await,
        [
            json!(["awaiting_cohort_scores", 1, null]),
            json!(["awaiting_marking", 0, null])
        ]
    );
    assert_eq!(
        rows().await,
        [
            ["awaiting_cohort_scores", "3.0", "", ""],
            ["awaiting_marking", "", "", ""]
        ]
    );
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
    let answers = published
        .instance
        .get(&format!("{examination}/results/answers"), &dewi)
        .await;
    let of_essay = [attempt, "5".to_owned(), String::new()];
    assert!(
        answers
            .columns(["attempt_id", "maximum", "score"])
            .contains(&of_essay),
        "{}",
        answers.text()
    );
    let releasable = published
        .instance
        .read(&format!("{examination}/release"), &dewi)
        .await;
    assert_eq!(releasable["not_final"], 2, "{releasable}");
    // None is due while it waits for the mark, and the last counts no more.
    let waiting = published.instance.read(&examination, &dewi).await;
    let scoring = &waiting["cohort_scoring"];
    assert_eq!(scoring["computing"], false, "{scoring}");
    assert_eq!(scoring.get("last_computation"), None, "{scoring}");

    // The kernel holds the 4 of before, and makes no revision of it.
    take_adjudication(&published, &markers[2]).await;
    let four = json!({ "SCORE": 4 });
    let decided = published.mark(&markers[2], &first[0], &four).await;
    assert_eq!(decided.status(), StatusCode::CREATED, "{}", decided.text());
    computed(&published, &dewi).await;
    published.compute_ranks().await;
    assert_eq!(listed().await, both_final);
}
