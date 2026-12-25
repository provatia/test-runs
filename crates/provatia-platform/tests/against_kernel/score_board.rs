//! The score board of an examination whose results are released as each
//! attempt is completed: read without a sign-in, by entry number alone,
//! from the kernel at most once every 5 seconds.

use std::time::Duration;

use provatia_kernel_testing::recording::RecordingProxy;
use provatia_platform::access::Role;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::{Instance, SendChecked};
use crate::release_at_completion::answer;
use crate::support::{
    Published, Unserved, end, essay_package, names_any, open_window, send, signed_in, within,
    write_essay_and_end,
};

/// How soon a release shows on a board read again: the 15 seconds of
/// `specs/platform/score-board` "Values follow the results".
const SHOWN_WITHIN: Duration = Duration::from_secs(15);

/// The members of an examination open now, released at completion, whose
/// candidates read their score, with its score board on.
pub(crate) fn with_board() -> Value {
    let mut members = open_window();
    members["results_released"] = json!("at_completion");
    members["candidates_read"] = json!("score");
    members["admitted_by"] = json!("automatic");
    members["score_board"] = json!(true);
    members
}

/// The answer to a request for the page `page` of the board of
/// `published`, made by nobody who signed in.
pub(crate) async fn board(
    instance: &Instance,
    examination: &str,
    page: u32,
) -> (StatusCode, Value) {
    let answer = instance
        .request(
            Method::GET,
            &format!("/v1/score-boards/{examination}?page={page}"),
        )
        .send_checked()
        .await;
    let status = answer.status();
    (
        status,
        if status == StatusCode::OK {
            answer.json()
        } else {
            Value::Null
        },
    )
}

/// The first page of the board of `examination` once `shown` holds of it,
/// read again for at most [`SHOWN_WITHIN`].
pub(crate) async fn board_once(
    instance: &Instance,
    examination: &str,
    shown: impl Fn(&Value) -> bool,
) -> Value {
    let deadline = tokio::time::Instant::now() + SHOWN_WITHIN;
    loop {
        let (_, read) = board(instance, examination, 1).await;
        if shown(&read) {
            return read;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "the board shows {read}"
        );
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
}

/// The number of `entry` of `published`, as staff read it.
async fn number_of(published: &Published, position: usize) -> Value {
    let entry = published.codes[position].0.to_string();
    published
        .entries()
        .await
        .into_iter()
        .find(|listed| listed["id"] == entry.as_str())
        .map(|listed| listed["entry_number"].clone())
        .expect("the entry")
}

/// The candidate session token and the attempt of the entry at `position`,
/// started.
pub(crate) async fn started(published: &Published, position: usize) -> (String, String) {
    let entry_token = published.enter(published.codes[position].0).await;
    let access: Value = published.start(&entry_token).await.json();
    let text = |member: &str| access[member].as_str().expect("a member").to_owned();
    (text("candidate_session_token"), text("attempt"))
}

/// platform/score-board#Board turned on
/// platform/score-board#Attempt in progress
/// platform/score-board#Answer behind the board
/// platform/score-board#Entry released
/// platform/score-board#Board read by many
/// platform/score-board#Board turned off
/// platform/access#Score board without a scope
/// platform/examinations#Board turned on before the publication
/// platform/examinations#Board turned on after the publication
#[tokio::test]
async fn a_board_shows_each_released_entry_by_its_number_and_no_one_and_goes_when_turned_off() {
    let proxy = RecordingProxy::start().await;
    let instance = Unserved::new(proxy.url().as_str()).await;
    let published = Published::as_staff(
        instance,
        (&provatia_service_testing::content::files(), 2),
        &with_board(),
        &[Role::Administrator],
    )
    .await;
    let examination = published.examination.clone();
    let (status, empty) = board(&published.instance, &examination, 1).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(empty["rows"], json!([]));
    let (first_token, first_attempt) = started(&published, 0).await;
    let (second_token, second_attempt) = started(&published, 1).await;
    answer(&second_token, &second_attempt, "I1", "ChoiceB").await;
    answer(&first_token, &first_attempt, "I1", "ChoiceB").await;
    answer(&first_token, &first_attempt, "I2", "ChoiceC").await;

    end(&first_token, &first_attempt).await;

    let number = number_of(&published, 0).await;
    let shown = board_once(&published.instance, &examination, |read| {
        read["rows"].as_array().is_some_and(|rows| !rows.is_empty())
    })
    .await;
    assert_eq!(shown["title"], "Planets, January");
    assert_eq!(
        shown["rows"],
        json!([{ "number": number, "values": [{ "base": { "float": 2.0 } }] }]),
        "the attempt in progress has no row"
    );
    let text = shown.to_string();
    for named in ["Candidate", "2027-", "T0", "T1", "T2"] {
        assert!(!text.contains(named), "{text} holds {named}");
    }
    for prefix in ["att_", "ent_", "cnd_"] {
        assert!(!names_any(&text, prefix), "{text} names {prefix}");
    }

    let results_read = || {
        let recorded = proxy.recorded();
        let results = recorded
            .iter()
            .filter(|request| request.path.ends_with("/results"));
        results.count()
    };
    let before = results_read();
    assert!(before > 0, "the board shown read the results");
    for _ in 0..50 {
        board(&published.instance, &examination, 1).await;
    }
    let read = results_read() - before;
    assert!(read <= 2, "the results were read {read} times");

    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let path = format!("/v1/examinations/{examination}");
    let again = published
        .instance
        .patch(&path, &administrator, &json!({ "score_board": true }))
        .await;
    assert_eq!(again.status(), StatusCode::OK, "it is on already");
    let off = published
        .instance
        .patch(&path, &administrator, &json!({ "score_board": false }))
        .await;
    assert_eq!(off.status(), StatusCode::OK);
    let on = published
        .instance
        .patch(&path, &administrator, &json!({ "score_board": true }))
        .await;
    assert_eq!(on.status(), StatusCode::CONFLICT);
    assert_eq!(on.json::<Value>()["code"], "examination_published");
    for asked in [
        examination.as_str(),
        "exm_01m92pkxq2ebc9va3d6mefk9v4",
        "planets",
    ] {
        let (status, _) = board(&published.instance, asked, 1).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{asked}");
    }
}

/// platform/score-board#Examination of 250 released entries
#[tokio::test]
async fn a_board_lists_its_entries_100_a_page_in_the_order_of_their_numbers() {
    let published = Published::by_administrator(
        (&provatia_service_testing::content::files(), 250),
        &with_board(),
    )
    .await;
    for position in 0..250 {
        let (token, attempt) = started(&published, position).await;
        end(&token, &attempt).await;
    }
    let examination = published.examination.clone();
    within(Duration::from_secs(120), || async {
        let (_, last) = board(&published.instance, &examination, 3).await;
        last["rows"].as_array().is_some_and(|rows| rows.len() == 50)
    })
    .await;

    let mut numbers = Vec::new();
    for page in 1..=3 {
        let (_, read) = board(&published.instance, &examination, page).await;
        assert_eq!(read["pages"], 3);
        numbers.push(
            read["rows"]
                .as_array()
                .expect("rows")
                .iter()
                .map(|row| row["number"].as_i64().expect("a number"))
                .collect::<Vec<_>>(),
        );
    }

    assert_eq!(
        numbers.iter().map(Vec::len).collect::<Vec<_>>(),
        [100, 100, 50]
    );
    let all: Vec<i64> = numbers.concat();
    let mut sorted = all.clone();
    sorted.sort_unstable();
    assert_eq!(all, sorted);
}

/// Of two entries, the one of the lower number awaits the mark of its essay,
/// and the other, whose candidate never opened it, awaits none.
///
/// platform/score-board#Board after the close
/// platform/score-board#Entry that awaits a mark
#[tokio::test]
async fn a_board_after_the_close_lists_a_result_that_awaits_its_mark_last_until_the_mark() {
    let published = Published::by_administrator((&essay_package(), 2), &with_board()).await;
    let mut numbered = [
        (number_of(&published, 0).await, 0),
        (number_of(&published, 1).await, 1),
    ];
    numbered.sort_by_key(|(number, _)| number.as_i64());
    let [(marked, writes), (settled, ends)] = numbered;
    let entry_token = published.enter(published.codes[writes].0).await;
    write_essay_and_end(&published, &entry_token).await;
    let (token, attempt) = started(&published, ends).await;
    end(&token, &attempt).await;
    let examination = published.examination.clone();
    let numbers = |read: &Value| {
        [
            read["rows"][0]["number"].clone(),
            read["rows"][1]["number"].clone(),
        ]
    };
    let listed = board_once(&published.instance, &examination, |read| {
        numbers(read) == [settled.clone(), marked.clone()]
    })
    .await;
    assert_eq!(listed["awaiting_marking"], 1);

    assert_eq!(published.close().await.status(), StatusCode::OK);
    let closed = board_once(&published.instance, &examination, |read| {
        read["closed"] == true
    })
    .await;
    assert_eq!(closed["rows"][1]["values"], json!([null]));
    published.mark_essays(1).await;
    within(Duration::from_secs(30), || async {
        let (_, read) = board(&published.instance, &examination, 1).await;
        numbers(&read) == [marked.clone(), settled.clone()]
            && read["rows"][0]["values"][0] == json!({ "base": { "float": 4.0 } })
            && read["awaiting_marking"] == 0
    })
    .await;
}

/// platform/examinations#Board of an examination whose candidates read nothing
/// platform/examinations#Board of results released by staff
/// platform/examinations#Board not stated
/// platform/access#Score board turned on by an invigilator
#[tokio::test]
async fn a_board_is_refused_without_a_release_at_completion_and_to_who_may_not_release() {
    let (instance, administrator, _) = signed_in(&[Role::Administrator]).await;
    let test = json!({ "id": "tst_01m92pkxq2ebc9va3d6mefk9v4", "version": 1 });
    let members = |changed: &[(&str, Value)]| {
        let mut members = crate::support::examination_members(&test, &with_board());
        for (member, value) in changed {
            members[*member] = value.clone();
        }
        members
    };
    for changed in [
        ("candidates_read", json!("nothing")),
        ("results_released", json!("by_staff")),
    ] {
        let refused = send(
            &instance,
            &administrator,
            (Method::POST, "/v1/examinations"),
            Some(&members(std::slice::from_ref(&changed))),
            StatusCode::UNPROCESSABLE_ENTITY,
        )
        .await;
        assert_eq!(refused["errors"][0]["field"], "/score_board", "{changed:?}");
    }

    let mut shown = members(&[("candidates_read", json!("score_responses_and_solutions"))]);
    shown["solutions_shown"] = json!("at_completion");
    let refused = send(
        &instance,
        &administrator,
        (Method::POST, "/v1/examinations"),
        Some(&shown),
        StatusCode::UNPROCESSABLE_ENTITY,
    )
    .await;
    assert_eq!(refused["errors"][0]["field"], "/solutions_shown");

    let organization: uuid::Uuid = sqlx::query_scalar("SELECT organization_id FROM organizations")
        .fetch_one(&instance.database.pool)
        .await
        .expect("the organisation");
    let invigilator = instance
        .staff_session(
            organization.into(),
            "citra@example.org",
            &[Role::Invigilator],
        )
        .await;
    let forbidden = send(
        &instance,
        &invigilator,
        (Method::POST, "/v1/examinations"),
        Some(&members(&[])),
        StatusCode::FORBIDDEN,
    )
    .await;
    assert!(
        forbidden["detail"]
            .as_str()
            .is_some_and(|detail| detail.contains("results:release")),
        "{forbidden}"
    );
    let mut unstated = members(&[("results_released", json!("by_staff"))]);
    unstated
        .as_object_mut()
        .map(|members| members.remove("score_board"));
    let created = send(
        &instance,
        &invigilator,
        (Method::POST, "/v1/examinations"),
        Some(&unstated),
        StatusCode::CREATED,
    )
    .await;
    assert_eq!(created["score_board"], false);
    let path = format!(
        "/v1/examinations/{}",
        created["id"].as_str().expect("an id")
    );
    let turned_on = instance
        .patch(&path, &invigilator, &json!({ "score_board": true }))
        .await;
    assert_eq!(turned_on.status(), StatusCode::FORBIDDEN);
}

/// The answer to the choice `choice`, `kept` or `cancelled`, of the result
/// of `attempt`, made with the entry token `entry_token`.
async fn choose(published: &Published, entry_token: &str, attempt: &str, choice: &str) {
    let answer = published
        .instance
        .request(
            Method::POST,
            &format!("/v1/entry/attempts/{attempt}/choice"),
        )
        .bearer_auth(entry_token)
        .json(&json!({ "choice": choice }))
        .send_checked()
        .await;
    assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
}

/// The entry token of the entry at `position`, and its attempt, which its
/// candidate ended with the first item answered rightly where `right`, once
/// the assessment platform has learnt of the completion.
async fn ended(published: &Published, position: usize, right: bool) -> (String, String) {
    let entry_token = published.enter(published.codes[position].0).await;
    let access: Value = published.start(&entry_token).await.json();
    let text = |member: &str| access[member].as_str().expect("a member").to_owned();
    let (token, attempt) = (text("candidate_session_token"), text("attempt"));
    if right {
        answer(&token, &attempt, "I1", "ChoiceB").await;
    }
    end(&token, &attempt).await;
    let completed = || async {
        let entry: Value = published
            .as_candidate(Method::GET, "/v1/entry", &entry_token)
            .await
            .json();
        entry["result_choice"] == "open"
    };
    within(Duration::from_secs(30), completed).await;
    (entry_token, attempt)
}

/// The value the board of `published` shows in the row of the entry at
/// `position`, once `shown` holds of the board.
async fn row_of(published: &Published, position: usize, shown: impl Fn(&Value) -> bool) -> Value {
    let number = number_of(published, position).await;
    let board = board_once(&published.instance, &published.examination, shown).await;
    board["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .find(|row| row["number"] == number)
        .map_or(Value::Null, |row| row["values"][0].clone())
}

/// platform/score-board#Result cancelled at the end
/// platform/score-board#Second attempt before its choice
/// platform/results#Cancelled result
#[tokio::test]
async fn a_board_shows_no_cancelled_result_and_none_whose_choice_is_open() {
    let mut members = with_board();
    members["candidates_may_cancel"] = json!(true);
    members["attempt_limit"] = json!(2);
    let published =
        Published::by_administrator((&provatia_service_testing::content::files(), 3), &members)
            .await;
    for position in 0..3 {
        let (entry_token, attempt) = ended(&published, position, true).await;
        let choice = if position == 2 { "cancelled" } else { "kept" };
        choose(&published, &entry_token, &attempt, choice).await;
    }
    let one = json!({ "base": { "float": 1.0 } });
    let rows =
        |count: usize| move |board: &Value| board["rows"].as_array().map(Vec::len) == Some(count);
    assert_eq!(row_of(&published, 0, rows(2)).await, one);
    assert_eq!(row_of(&published, 2, rows(2)).await, Value::Null);

    let mut second = Vec::new();
    for position in 0..2 {
        second.push(ended(&published, position, false).await);
    }
    // A board that shows the title changed since is read after both ended.
    let title = json!({ "title": "Planets, resit" });
    assert_eq!(published.change(&title).await.status(), StatusCode::OK);
    let read_since = |board: &Value| board["title"] == title["title"];
    for position in 0..2 {
        assert_eq!(
            row_of(&published, position, read_since).await,
            one,
            "before the choice"
        );
    }
    choose(&published, &second[0].0, &second[0].1, "kept").await;
    choose(&published, &second[1].0, &second[1].1, "cancelled").await;

    let zero = json!({ "base": { "float": 0.0 } });
    let kept = row_of(&published, 0, |board| {
        board["rows"][0]["values"][0] == zero || board["rows"][1]["values"][0] == zero
    })
    .await;
    assert_eq!(kept, zero);
    assert_eq!(
        row_of(&published, 1, rows(2)).await,
        one,
        "the second cancelled"
    );
    assert_eq!(row_of(&published, 2, rows(2)).await, Value::Null);
}
