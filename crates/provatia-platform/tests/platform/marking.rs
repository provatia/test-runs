//! The marking settings of an examination, and what there is to mark,
//! counted, without a kernel: marks, whose values a kernel checks and
//! receives, are tested against one.

use provatia_kernel_client::{AttemptId, KernelUrl, QtiValue};
use provatia_platform::access::Role;
use provatia_platform::examinations::entries;
use provatia_platform::id::{EntryId, ResponseToMarkId, StaffMemberId};
use provatia_platform::kernel::Kernel;
use provatia_platform::marking::marks::{self, NewMark, OutcomeValues};
use provatia_platform::marking::{self, NewResponse, TakenFor, settlements};
use provatia_platform::records::StaffActor;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::instance::staff_operations::identifier_of_none;
use crate::instance::{Answer, Instance, SendChecked, sealing_key, wait_for_locks};
use crate::support::{
    KERNEL, published_entries, signed_in, staff_member_id, transaction_of_the_organization,
};

/// The answer to the creation of an examination with the marking settings
/// `marking`.
async fn create(instance: &Instance, session: &str, marking: &Value) -> Answer {
    instance
        .with_session(Method::POST, "/v1/examinations", session)
        .json(&json!({
            "title": "Planets, February",
            "test": "tst_01m92pkxq2ebc9va3d6mefk9v4",
            "test_version": 2,
            "opens_at": "2027-02-11T08:00:00Z",
            "closes_at": "2027-02-11T12:00:00Z",
            "attempt_limit": 1,
            "marking": marking,
        }))
        .send_checked()
        .await
}

/// The JSON answer to a `GET` of `path` with `session`.
async fn read(instance: &Instance, session: &str, path: &str) -> Value {
    let answer = instance
        .with_session(Method::GET, path, session)
        .send_checked()
        .await;
    assert_eq!(answer.status(), StatusCode::OK, "{path}");
    answer.json()
}

/// Creates `count` responses to mark of the item `ESSAY`, each of an attempt
/// of its own of `entry`, gives them `states`, in order, the others
/// awaiting a first mark, and returns them. Responses come from attempts in
/// a kernel, which this suite runs without.
async fn essays(
    instance: &Instance,
    entry: EntryId,
    count: usize,
    states: &[&str],
) -> Vec<ResponseToMarkId> {
    let (mut transaction, organization) = transaction_of_the_organization(instance).await;
    let entry = entries::load(&mut transaction, entry)
        .await
        .expect("the entry is read")
        .expect("the entry");
    let attempts: Vec<AttemptId> = (0..count)
        .map(|number| AttemptId::from(format!("att_{number}")))
        .collect();
    let outcomes = ["SCORE".to_owned()];
    let responses: Vec<_> = attempts
        .iter()
        .map(|attempt| NewResponse {
            examination: entry.examination,
            entry: entry.id,
            attempt,
            key: "ESSAY",
            title: "Red planet, essay",
            number: Some(3),
            outcomes: &outcomes,
        })
        .collect();
    let created: Vec<ResponseToMarkId> =
        marking::insert(&mut transaction, organization, &responses)
            .await
            .expect("the responses")
            .into_iter()
            .map(|created| created.expect("the attempt has no response of the item"))
            .collect();
    transaction.commit().await.expect("the responses stored");
    let given: Vec<Uuid> = created
        .iter()
        .take(states.len())
        .map(|response| response.uuid())
        .collect();
    sqlx::query(
        "UPDATE responses SET state = given.state
         FROM unnest($1::uuid[], $2::text[]) AS given (response, state)
         WHERE response_id = given.response",
    )
    .bind(given)
    .bind(states)
    .execute(&instance.database.pool)
    .await
    .expect("the states given");
    created
}

/// platform/marking#Two markers without a resolution
#[tokio::test]
async fn marking_settings_that_do_not_go_together_are_refused_naming_each_member() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    for (marking, fields) in [
        (
            json!({ "markers": 2, "tolerance": 0 }),
            vec!["/marking/resolution"],
        ),
        (
            json!({ "markers": 2 }),
            vec!["/marking/tolerance", "/marking/resolution"],
        ),
        (
            json!({ "markers": 1, "tolerance": 1 }),
            vec!["/marking/tolerance"],
        ),
        (
            json!({ "markers": 2, "tolerance": -0.5, "resolution": "mean" }),
            vec!["/marking/tolerance"],
        ),
        (json!({ "markers": 3 }), vec!["/marking/markers"]),
        (
            json!({ "markers": 1, "adjudicators": 1 }),
            vec!["/marking/adjudicators"],
        ),
        (json!(2), vec!["/marking"]),
    ] {
        let refused = create(&instance, &session, &marking).await;

        assert_eq!(
            refused.status(),
            StatusCode::UNPROCESSABLE_ENTITY,
            "{marking}"
        );
        let problem: Value = refused.json();
        let named: Vec<&Value> = problem["errors"]
            .as_array()
            .expect("the errors")
            .iter()
            .map(|error| &error["field"])
            .collect();
        assert!(
            fields.iter().all(|field| named.contains(&&json!(field))),
            "{marking}: {problem}"
        );
    }
    let created = create(
        &instance,
        &session,
        &json!({ "markers": 2, "tolerance": 0.5, "resolution": "lower" }),
    )
    .await;
    assert_eq!(created.status(), StatusCode::CREATED);
    assert_eq!(
        created.json::<Value>()["marking"],
        json!({ "markers": 2, "tolerance": 0.5, "resolution": "lower" })
    );
}

/// platform/marking#Marker signed in
#[tokio::test]
async fn a_marker_lists_the_examinations_that_have_a_response_to_mark() {
    let (instance, organization, _, entered) = published_entries(KERNEL, 1).await;
    let invigilator = instance
        .staff_session(organization, "rina@example.org", &[Role::Invigilator])
        .await;
    let marker = instance
        .staff_session(organization, "ani@example.org", &[Role::Marker])
        .await;
    let other = create(&instance, &invigilator, &json!({ "markers": 1 })).await;
    assert_eq!(other.status(), StatusCode::CREATED);
    essays(&instance, entered[0].0, 18, &[]).await;

    let to_mark = read(&instance, &marker, "/v1/examinations-to-mark").await;

    let listed = to_mark["data"].as_array().expect("the list");
    assert_eq!(listed.len(), 1, "{to_mark}");
    assert_eq!(listed[0]["title"], "Planets, January");
    assert_eq!(
        listed[0]["responses"],
        json!({
            "awaiting_first_mark": 18,
            "awaiting_second_mark": 0,
            "awaiting_adjudication": 0,
            "settled": 0,
        })
    );
}

/// platform/marking#Marking half done
#[tokio::test]
async fn the_progress_of_an_item_counts_its_responses_by_where_they_stand() {
    let (instance, organization, _, entered) = published_entries(KERNEL, 1).await;
    let marker = instance
        .staff_session(organization, "ani@example.org", &[Role::Marker])
        .await;
    let examination = read(&instance, &marker, "/v1/examinations-to-mark").await["data"].clone();
    assert_eq!(examination, json!([]));
    essays(&instance, entered[0].0, 30, &["settled"; 12]).await;
    let to_mark = read(&instance, &marker, "/v1/examinations-to-mark").await;
    let examination = to_mark["data"][0]["id"].as_str().expect("an identifier");
    let path = format!("/v1/examinations/{examination}/marking-progress");

    let half_done = read(&instance, &marker, &path).await;
    // A mark is recorded once a kernel, which this suite runs without, gives the item.
    sqlx::query(
        "UPDATE responses SET state = CASE WHEN attempt_id < 'att_2' THEN 'awaiting_second'
                                           ELSE 'awaiting_adjudication' END
         WHERE state = 'awaiting_first'",
    )
    .execute(&instance.database.pool)
    .await
    .expect("the states changed");
    let of_two_markers = read(&instance, &marker, &path).await;
    // A mark is recorded once a kernel, which this suite runs without, gives the item.
    sqlx::query("UPDATE responses SET state = 'settled'")
        .execute(&instance.database.pool)
        .await
        .expect("the responses settled");
    let once_settled = read(&instance, &marker, "/v1/examinations-to-mark").await;

    let counts = |first: u32, second: u32, adjudication: u32, settled: u32| {
        json!({ "title": "Planets, January", "items": [{
            "item": "ESSAY",
            "number": 3,
            "title": "Red planet, essay",
            "responses": {
                "awaiting_first_mark": first,
                "awaiting_second_mark": second,
                "awaiting_adjudication": adjudication,
                "settled": settled,
            },
        }] })
    };
    assert_eq!(half_done, counts(18, 0, 0, 12));
    assert_eq!(of_two_markers, counts(0, 8, 10, 12));
    assert_eq!(once_settled, json!({ "data": [] }));
}

#[tokio::test]
async fn a_marker_who_takes_again_keeps_their_reservation_and_has_a_new_one_once_it_lapsed() {
    let (instance, _, _, entered) = published_entries(KERNEL, 1).await;
    essays(&instance, entered[0].0, 1, &[]).await;
    let marker = StaffActor::StaffMember(StaffMemberId::generate());
    let mut reserved = Vec::new();
    for minutes_passed in [0, 20, 20] {
        // A reservation lasts 30 minutes, longer than a test may wait.
        sqlx::query("UPDATE responses SET reserved_at = reserved_at - make_interval(mins => $1)")
            .bind(minutes_passed)
            .execute(&instance.database.pool)
            .await
            .expect("the time passes");
        let (mut transaction, _) = transaction_of_the_organization(&instance).await;
        let examination = entries::load(&mut transaction, entered[0].0)
            .await
            .expect("the entry is read")
            .expect("the entry")
            .examination;
        let held = marking::update_reservation(
            &mut transaction,
            examination,
            "ESSAY",
            marker,
            TakenFor::Mark,
        )
        .await
        .expect("the response is taken")
        .expect("the response");
        transaction.commit().await.expect("the reservation");
        let (_, reserved_at) = held.reservation.expect("the reservation");
        reserved.push(reserved_at);
    }

    // Each is a time of the server's clock, which this one may not agree with.
    assert_eq!(reserved[1], reserved[0] - time::Duration::minutes(20));
    let between = reserved[2] - reserved[0];
    assert!(
        between.is_positive() && between < time::Duration::minutes(1),
        "reserved anew {between} after the first"
    );
}

/// A taken response is shown once the kernel has given its item, which the
/// kernel of this test, reached by no request, does not.
#[tokio::test]
async fn the_key_a_response_was_taken_with_shows_it_to_no_other_marker() {
    let (instance, organization, examination, entered) = published_entries(KERNEL, 1).await;
    essays(&instance, entered[0].0, 1, &[]).await;
    let next = format!("/v1/examinations/{examination}/items/ESSAY/next-response");
    let mut answers = Vec::new();
    for marker in ["ani@example.org", "budi@example.org"] {
        let session = instance
            .staff_session(organization, marker, &[Role::Marker])
            .await;
        for _ in 0..2 {
            let taken = instance
                .with_session(Method::POST, &next, &session)
                .header("Idempotency-Key", "next-1")
                .send_checked()
                .await;
            answers.push(taken.status());
        }
    }
    let (shown, refused) = (
        StatusCode::SERVICE_UNAVAILABLE,
        StatusCode::UNPROCESSABLE_ENTITY,
    );
    assert_eq!(answers, [shown, shown, refused, refused]);
}

#[tokio::test]
async fn a_response_of_an_examination_the_organisation_does_not_have_is_not_found() {
    let (instance, organization, examination, _) = published_entries(KERNEL, 1).await;
    let session = instance
        .staff_session(organization, "ani@example.org", &[Role::Marker])
        .await;
    let mut answers = Vec::new();
    for taken in ["next-response", "next-adjudication"] {
        for examination in [examination.to_string(), identifier_of_none("examination")] {
            let path = format!("/v1/examinations/{examination}/items/ESSAY/{taken}");
            let answer = instance
                .with_session(Method::POST, &path, &session)
                .send_checked()
                .await;
            answers.push((answer.status(), answer.json::<Value>()["code"].clone()));
        }
    }
    let nothing = (StatusCode::CONFLICT, json!("no_response_to_mark"));
    let unknown = (StatusCode::NOT_FOUND, json!("not_found"));
    assert_eq!(
        answers,
        [nothing.clone(), unknown.clone(), nothing, unknown]
    );
}

/// platform/staff#Marker deactivated
#[tokio::test]
async fn each_mark_of_a_deactivated_marker_still_names_them() {
    let (instance, organization, _, entered) = published_entries(KERNEL, 1).await;
    let administrator = instance
        .staff_session(organization, "dewi@example.org", &[Role::Administrator])
        .await;
    let marker = instance
        .staff_session(organization, "ani@example.org", &[Role::Marker])
        .await;
    let ani = staff_member_id(&instance, "ani@example.org").await;
    let responses = essays(&instance, entered[0].0, 40, &["settled"; 40]).await;
    let values: OutcomeValues = [(
        "SCORE".to_owned(),
        QtiValue(json!({ "base": { "float": 4.0 } })),
    )]
    .into();
    let (mut transaction, organization) = transaction_of_the_organization(&instance).await;
    for response in &responses {
        marks::insert(
            &mut transaction,
            organization,
            &NewMark {
                response: *response,
                marker: StaffActor::StaffMember(ani.parse().expect("an identifier")),
                values: &values,
                comment: None,
                comment_shown: false,
                pending: false,
            },
        )
        .await
        .expect("the mark");
    }
    transaction.commit().await.expect("the marks stored");

    let deactivated = instance
        .with_session(
            Method::POST,
            &format!("/v1/staff-members/{ani}/deactivation"),
            &administrator,
        )
        .send_checked()
        .await;

    assert_eq!(deactivated.status(), StatusCode::OK);
    let next = instance
        .with_session(Method::GET, "/v1/examinations-to-mark", &marker)
        .send_checked()
        .await;
    assert_eq!(next.status(), StatusCode::UNAUTHORIZED);
    for response in responses {
        let marks = read(
            &instance,
            &administrator,
            &format!("/v1/responses/{response}/marks"),
        )
        .await;
        assert_eq!(marks["marks"][0]["marker"], ani, "{marks}");
        assert_eq!(marks["marks"][0]["values"], json!({ "SCORE": 4.0 }));
    }
}

/// The examination is deleted, and the response with it, once the queue's
/// worker has read the response of a pending mark: the worker, which a panic
/// would end, has nothing left to settle.
#[tokio::test]
async fn a_pending_mark_whose_examination_is_deleted_meanwhile_is_settled_by_nothing() {
    let (instance, organization, _, entered) = published_entries(KERNEL, 1).await;
    let responses = essays(&instance, entered[0].0, 1, &[]).await;
    // The worker of the instance would settle the mark as well.
    let database = instance.into_database();
    // A mark whose request was lost 3 minutes ago, which no request of the API leaves.
    sqlx::query(
        "INSERT INTO marks (organization_id, mark_id, response_id, marker, marker_id,
                            outcome_values, pending, recorded_at)
         VALUES ($1, gen_random_uuid(), $2, 'staff_member', gen_random_uuid(),
                 '{\"SCORE\": {\"base\": {\"float\": 4}}}', true, $3 - interval '3 minutes')",
    )
    .bind(organization.uuid())
    .bind(responses[0].uuid())
    .bind(OffsetDateTime::now_utc())
    .execute(&database.pool)
    .await
    .expect("a mark whose request was lost");
    let mut deletion = database.pool.begin().await.expect("a transaction opens");
    sqlx::query("LOCK TABLE examinations IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *deletion)
        .await
        .expect("the examinations are locked");
    let kernel =
        Kernel::new(KernelUrl::new(KERNEL.parse().expect("a URL")).expect("a kernel's base URL"));
    let key = sealing_key();

    let (settled, ()) = tokio::join!(
        settlements::settle_each(&database.pool, &kernel, &key, organization),
        async {
            wait_for_locks(&database.pool, 1).await;
            // A deletion held between the worker's reads, as no request of the API holds one.
            sqlx::query("DELETE FROM examinations")
                .execute(&mut *deletion)
                .await
                .expect("the examination is deleted");
            deletion.commit().await.expect("the deletion");
        },
    );

    settled.expect("nothing is left to settle");
    let marks: i64 = sqlx::query_scalar("SELECT count(*) FROM marks")
        .fetch_one(&database.pool)
        .await
        .expect("the marks");
    assert_eq!(marks, 0);
}
