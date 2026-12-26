//! Who marks an examination, against a kernel: its responses are given to the
//! markers an administrator chose and to administrators, to no other marker,
//! and to every marker again once the choice is taken back.

use std::time::Duration;

use provatia_platform::access::Role;
use provatia_platform::id::FileId;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::{Answer, SendChecked};
use crate::support::{
    Published, access_codes, marked_by_one, publish, within, write_essay_and_end,
};

/// The staff member of `session`, by their identifier.
async fn member(published: &Published, session: &str) -> Value {
    published.instance.read("/v1/me", session).await["id"].clone()
}

/// Has `administrator` choose `markers` for the examination.
async fn choose(published: &Published, administrator: &str, markers: &[&Value]) {
    let path = format!("/v1/examinations/{}/markers", published.examination);
    let tag = published.instance.tag_of(&path, administrator).await;
    let body = json!({ "markers": markers });
    let chosen = published
        .instance
        .replace((Method::PUT, &path), administrator, tag.as_deref(), &body)
        .await;
    assert_eq!(chosen.status(), StatusCode::OK, "{}", chosen.text());
}

/// The code of the refusal `answer` of whoever is not chosen.
fn refusal(answer: &Answer) -> Value {
    answer.json_with(StatusCode::FORBIDDEN)["code"].clone()
}

/// The response that `marker` takes next.
async fn taken(published: &Published, marker: &str) -> String {
    let taken = published.take(marker).await.json_with(StatusCode::CREATED);
    taken["id"].as_str().expect("an identifier").to_owned()
}

/// platform/marking#Teacher of the subject
/// platform/marking#Choice taken back
#[tokio::test]
async fn responses_are_given_to_the_chosen_and_to_administrators_until_nobody_is_chosen() {
    let (published, rudi) = marked_by_one(3).await;
    let dewi = published
        .staff_session("dewi@example.org", &[Role::Marker])
        .await;
    let administrator = published
        .staff_session("citra@example.org", &[Role::Administrator])
        .await;
    choose(
        &published,
        &administrator,
        &[&member(&published, &dewi).await],
    )
    .await;

    let instance = &published.instance;
    let to_mark = instance.read("/v1/examinations-to-mark", &rudi).await;
    let progress = format!(
        "/v1/examinations/{}/marking-progress",
        published.examination
    );
    assert_eq!(to_mark["data"], json!([]));
    assert_eq!(
        refusal(&instance.get(&progress, &rudi).await),
        "not_assigned"
    );
    assert_eq!(refusal(&published.take(&rudi).await), "not_assigned");
    let given = [
        taken(&published, &dewi).await,
        taken(&published, &administrator).await,
    ];
    assert_ne!(given[0], given[1]);

    choose(&published, &administrator, &[]).await;

    assert!(!given.contains(&taken(&published, &rudi).await));
}

/// platform/marking#Program chosen
#[tokio::test]
async fn a_program_chosen_alone_is_given_the_responses_of_that_examination() {
    let (mut published, ani) = marked_by_one(1).await;
    let administrator = published
        .staff_session("citra@example.org", &[Role::Administrator])
        .await;
    let issued = published
        .instance
        .platform_credential(&administrator, &["marks:write"])
        .await;
    let program = issued["platform_credential"]["id"].clone();
    let record = published.entries().await[0]["candidate_record"].clone();
    let other = published
        .another_examination("Planets, February", &[&record])
        .await;
    let open = publish(&published.instance, &published.session, &other).await;
    assert_eq!(open.status(), StatusCode::OK, "{}", open.text());
    let codes = access_codes(&published.instance, &published.session, &other).await;
    let first = std::mem::replace(&mut published.examination, other);
    published.codes = codes;
    let token = published.started(published.entry()).await;
    write_essay_and_end(&published, &token).await;
    within(Duration::from_secs(30), async || {
        published.responses().await == 2
    })
    .await;

    let elsewhere = published.take(&ani).await;
    published.examination = first;
    choose(&published, &administrator, &[&program]).await;
    let by_ani = published.take(&ani).await;
    let next = format!(
        "/v1/examinations/{}/items/ESSAY/next-response",
        published.examination
    );
    let by_program = published
        .instance
        .request(Method::POST, &next)
        .bearer_auth(issued["secret"].as_str().expect("a secret"))
        .send_checked()
        .await;

    assert_eq!(elsewhere.status(), StatusCode::CREATED);
    assert_eq!(refusal(&by_ani), "not_assigned");
    assert_eq!(
        by_program.status(),
        StatusCode::CREATED,
        "{}",
        by_program.text()
    );
}

/// platform/marking#Taken off while a response is open
#[tokio::test]
async fn a_marker_who_is_left_out_marks_no_more_and_what_they_gave_counts() {
    let (published, rudi) = marked_by_one(3).await;
    let dewi = published
        .staff_session("dewi@example.org", &[Role::Marker])
        .await;
    let administrator = published
        .staff_session("citra@example.org", &[Role::Administrator])
        .await;
    let instance = &published.instance;
    let three = json!({ "SCORE": 3 });
    let mut marked = Vec::new();
    for _ in 0..2 {
        let response = taken(&published, &rudi).await;
        let given = published.mark(&rudi, &response, &three).await;
        assert_eq!(given.status(), StatusCode::CREATED, "{}", given.text());
        marked.push(response);
    }
    let next = format!(
        "/v1/examinations/{}/items/ESSAY/next-response",
        published.examination
    );
    let take = async || {
        instance
            .with_session(Method::POST, &next, &rudi)
            .header("Idempotency-Key", "next-1")
            .send_checked()
            .await
    };
    let held = take().await.json_with(StatusCode::CREATED);
    let held = held["id"].as_str().expect("an identifier");
    let own = format!("/v1/responses/{}", marked[0]);
    let read = instance.tag_of(&own, &rudi).await;
    let four = json!({ "SCORE": 4 });

    choose(
        &published,
        &administrator,
        &[&member(&published, &dewi).await],
    )
    .await;

    let open = format!("/v1/responses/{held}");
    let file = format!("{open}/files/{}", FileId::generate());
    let refused = [
        published.mark(&rudi, held, &three).await,
        published
            .change_mark_tagged(&rudi, &marked[0], read.as_deref(), &four)
            .await,
        take().await,
        instance.get(&open, &rudi).await,
        instance.get(&own, &rudi).await,
        instance.get(&file, &rudi).await,
    ];
    let codes: Vec<Value> = refused.iter().map(refusal).collect();
    assert_eq!(codes, vec![json!("not_assigned"); 6]);
    // The response that they held is the last there is.
    assert_eq!(taken(&published, &dewi).await, held);
    let given = published.mark(&dewi, held, &four).await;
    assert_eq!(given.status(), StatusCode::CREATED, "{}", given.text());
    published.final_results(3).await;
    for response in marked {
        let marks = instance
            .read(&format!("/v1/responses/{response}/marks"), &administrator)
            .await;
        assert_eq!(marks["state"], "settled");
        assert_eq!(marks["marks"][0]["values"], json!({ "SCORE": 3.0 }));
        assert_eq!(marks["marks"].as_array().map(Vec::len), Some(1));
    }
}

/// platform/marking#Only chosen marker deactivated
#[tokio::test]
async fn the_last_chosen_marker_to_leave_opens_the_examination_to_nobody_else() {
    let (published, rudi) = marked_by_one(1).await;
    let dewi = published
        .staff_session("dewi@example.org", &[Role::Marker])
        .await;
    let administrator = published
        .staff_session("citra@example.org", &[Role::Administrator])
        .await;
    let chosen = member(&published, &dewi).await;
    choose(&published, &administrator, &[&chosen]).await;
    let member = chosen.as_str().expect("an identifier");
    let deactivation = format!("/v1/staff-members/{member}/deactivation");
    let gone = published
        .instance
        .post(&deactivation, &administrator, None)
        .await;
    assert_eq!(gone.status(), StatusCode::OK, "{}", gone.text());

    assert_eq!(refusal(&published.take(&rudi).await), "not_assigned");
    taken(&published, &administrator).await;
}
