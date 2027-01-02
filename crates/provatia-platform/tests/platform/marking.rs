//! The marking settings of an examination, and what there is to mark,
//! counted, without a kernel: marks, whose values a kernel checks and
//! receives, are tested against one.

use provatia_kernel_client::{AttemptId, QtiValue};
use provatia_platform::access::Role;
use provatia_platform::examinations::entries;
use provatia_platform::id::{EntryId, ExaminationId, MarkId, ResponseToMarkId, StaffMemberId};
use provatia_platform::marking::marks::{self, Mark};
use provatia_platform::marking::outcome_values::{OutcomeRanges, OutcomeValues};
use provatia_platform::marking::{self, NewResponse, TakenFor, settlements};
use provatia_platform::records::StaffActor;
use provatia_service_testing::database_now;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::instance::staff_operations::identifier_of_none;
use crate::instance::{Answer, Instance, SendChecked, wait_for_locks};
use crate::support::{
    KERNEL, published_entries, signed_in, staff_member_id, transaction_of_the_organization,
};

/// The answer to the creation of an examination with the marking settings
/// `marking`.
async fn create(instance: &Instance, session: &str, marking: &Value) -> Answer {
    instance
        .post(
            "/v1/examinations",
            session,
            &json!({
                "title": "Planets, February",
                "test": "tst_01m92pkxq2ebc9va3d6mefk9v4",
                "test_version": 2,
                "opens_at": "2027-02-11T08:00:00Z",
                "closes_at": "2027-02-11T12:00:00Z",
                "attempt_limit": 1,
                "marking": marking,
            }),
        )
        .await
}

/// Creates `count` responses to mark of the item `ESSAY`, each of an attempt
/// of its own of `entry`, gives them `states`, in order, the others
/// awaiting a first mark, and returns them. Responses come from attempts in
/// a kernel, which this suite runs without.
pub(crate) async fn essays(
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
        "UPDATE responses
         SET state = given.state, scores_due_at = CASE given.state WHEN 'settling' THEN now() END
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

/// Gives each of `responses` a mark of the staff member `marker`, named by
/// their identifier. A mark is recorded once a kernel, which this suite runs
/// without, gives the item.
pub(crate) async fn give_marks(instance: &Instance, marker: &str, responses: &[ResponseToMarkId]) {
    let values: OutcomeValues = [(
        "SCORE".to_owned(),
        QtiValue(json!({ "base": { "float": 4.0 } })),
    )]
    .into();
    let marked_at = database_now(&instance.database.pool).await;
    let (mut transaction, organization) = transaction_of_the_organization(instance).await;
    for response in responses {
        marks::insert(
            &mut transaction,
            organization,
            &Mark {
                id: MarkId::generate(),
                response: *response,
                marked_by: StaffActor::StaffMember(marker.parse().expect("an identifier")),
                values: values.clone(),
                ranges: OutcomeRanges::new(),
                comment: None,
                comment_shown: false,
                marked_at,
                replaced_at: None,
                other_ranges: None,
            },
        )
        .await
        .expect("the mark");
    }
    transaction.commit().await.expect("the marks stored");
}

/// The counts of the responses of an item as a marker reads them: those they
/// can give a first mark, a second, and an adjudication, those that await
/// another's mark, and those marked.
pub(crate) fn counts([first, second, adjudication, others, marked]: [u32; 5]) -> Value {
    json!({
        "awaiting_first_mark": first,
        "awaiting_second_mark": second,
        "awaiting_adjudication": adjudication,
        "awaiting_others": others,
        "marked": marked,
    })
}

/// platform/marking#Two markers without a resolution
/// platform/marking#One marker with a tolerance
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
        assert_eq!(named, fields, "{marking}");
    }
    let created = create(
        &instance,
        &session,
        &json!({ "markers": 2, "tolerance": 0.5, "resolution": "mean" }),
    )
    .await;
    assert_eq!(created.status(), StatusCode::CREATED);
    assert_eq!(
        created.json::<Value>()["marking"],
        json!({ "markers": 2, "tolerance": 0.5, "resolution": "mean" })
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

    let to_mark = instance.read("/v1/examinations-to-mark", &marker).await;

    let listed = to_mark["data"].as_array().expect("the list");
    assert_eq!(listed.len(), 1, "{to_mark}");
    assert_eq!(listed[0]["title"], "Planets, January");
    assert_eq!(listed[0]["responses"], counts([18, 0, 0, 0, 0]));
}

/// platform/marking#Everything marked by this marker
/// platform/marking#Counts of each marker
#[tokio::test]
async fn a_marker_is_counted_the_responses_that_they_have_not_marked() {
    let (instance, organization, examination, entered) = published_entries(KERNEL, 1).await;
    let mut sessions = Vec::new();
    for marker in ["ani@example.org", "budi@example.org", "citra@example.org"] {
        sessions.push(
            instance
                .staff_session(organization, marker, &[Role::Marker])
                .await,
        );
    }
    let [ani, budi, citra] = sessions.try_into().expect("three markers");
    let to_mark = async |session| {
        let listed = instance.read("/v1/examinations-to-mark", session).await;
        listed["data"].as_array().expect("the list").clone()
    };
    let progress = async |session| {
        let path = format!("/v1/examinations/{examination}/marking-progress");
        instance.read(&path, session).await["items"][0]["responses"].clone()
    };
    let responses = essays(&instance, entered[0].0, 4, &["awaiting_second"; 4]).await;

    let first = staff_member_id(&instance, "ani@example.org").await;
    give_marks(&instance, &first, &responses).await;
    assert_eq!(to_mark(&ani).await, Vec::<Value>::new());
    let of_budi = to_mark(&budi).await;
    assert_eq!(of_budi.len(), 1, "{of_budi:?}");
    assert_eq!(of_budi[0]["responses"], counts([0, 4, 0, 0, 0]));

    let second = staff_member_id(&instance, "budi@example.org").await;
    give_marks(&instance, &second, &responses[..1]).await;
    // The two marks lie too far apart.
    sqlx::query("UPDATE responses SET state = 'awaiting_adjudication' WHERE response_id = $1")
        .bind(responses[0].uuid())
        .execute(&instance.database.pool)
        .await
        .expect("the state changed");
    assert_eq!(progress(&ani).await, counts([0, 0, 0, 3, 1]));
    assert_eq!(progress(&budi).await, counts([0, 3, 0, 0, 1]));
    assert_eq!(progress(&citra).await, counts([0, 3, 1, 0, 0]));
}

/// platform/marking#Last response marked
/// platform/marking#Examination with responses left
#[tokio::test]
async fn an_examination_is_among_those_marked_from_the_last_response_left_to_its_release() {
    let (instance, organization, older, entered) = published_entries(KERNEL, 2).await;
    let ani = instance
        .staff_session(organization, "ani@example.org", &[Role::Marker])
        .await;
    let budi = instance
        .staff_session(organization, "budi@example.org", &[Role::Marker])
        .await;
    let marker = staff_member_id(&instance, "ani@example.org").await;
    let newer = ExaminationId::generate();
    let responses = essays(&instance, entered[0].0, 3, &[]).await;
    // A second examination, with the second entry and the last response.
    let set = async |statement: &'static str| {
        sqlx::query(statement)
            .bind(newer)
            .bind(entered[1].0)
            .bind(responses[2])
            .execute(&instance.database.pool)
            .await
            .unwrap_or_else(|error| panic!("{statement}: {error}"));
    };
    set("WITH copied AS (
             INSERT INTO examinations
             SELECT (jsonb_populate_record(examination, jsonb_build_object(
                 'examination_id', $1::uuid, 'delivery_id', 'dlv_newer'))).*
             FROM examinations AS examination)
         UPDATE entries
         SET state = 'completed',
             examination_id = CASE entry_id WHEN $2 THEN $1 ELSE examination_id END
         WHERE $3::uuid IS NOT NULL")
    .await;
    set("UPDATE responses SET examination_id = $1, entry_id = $2 WHERE response_id = $3").await;
    let listed = async |session, list: &str| {
        let read = instance.read(&format!("/v1/{list}"), session).await;
        let listed = read["data"].as_array().expect("the list").iter();
        let ids: Vec<String> = listed
            .map(|examination| {
                examination["id"]
                    .as_str()
                    .expect("an identifier")
                    .to_owned()
            })
            .collect();
        (ids, read["next_cursor"].as_str().map(str::to_owned))
    };
    let both = async |session| {
        let to_mark = listed(session, "examinations-to-mark").await.0;
        (to_mark, listed(session, "examinations-marked").await.0)
    };
    let (older, newer) = (older.to_string(), newer.to_string());

    give_marks(&instance, &marker, &responses[..1]).await;
    set("UPDATE responses SET state = 'settled'
         WHERE response_id IN (SELECT response_id FROM marks)
           AND ($1::uuid, $2::uuid, $3::uuid) IS NOT NULL")
    .await;
    let with_responses_left = (both(&ani).await, both(&budi).await);
    give_marks(&instance, &marker, &responses[1..]).await;
    set("UPDATE responses SET state = 'settled' WHERE ($1::uuid, $2::uuid, $3::uuid) IS NOT NULL")
        .await;
    let once_marked = (both(&ani).await, both(&budi).await);
    let (first, cursor) = listed(&ani, "examinations-marked?limit=1").await;
    let next = cursor.expect("another page");
    let (second, end) = listed(&ani, &format!("examinations-marked?limit=1&cursor={next}")).await;
    // A release needs the results of a kernel, which this suite runs without.
    set(
        "UPDATE entries SET released_at = now(), released_by = 'assessment_platform'
         WHERE entry_id <> $2 AND ($1::uuid, $3::uuid) IS NOT NULL",
    )
    .await;
    let once_released = both(&ani).await;

    let left = (vec![older.clone(), newer.clone()], Vec::new());
    assert_eq!(with_responses_left, (left.clone(), left));
    let nothing_left = (Vec::new(), vec![newer.clone(), older.clone()]);
    assert_eq!(once_marked, (nothing_left, (Vec::new(), Vec::new())));
    assert_eq!(
        (first, second, end),
        (vec![newer.clone()], vec![older], None)
    );
    assert_eq!(once_released, (Vec::new(), vec![newer]));
}

/// Has the marks of `marker` give `points` each.
async fn worth(instance: &Instance, marker: &str, points: f64) {
    // A mark is given once a kernel, which this suite runs without, gives the item.
    sqlx::query(
        "UPDATE marks SET outcome_values = jsonb_build_object('SCORE',
             jsonb_build_object('base', jsonb_build_object('float', $1)))
         WHERE marked_by_id = $2",
    )
    .bind(points)
    .bind(uuid_of(marker))
    .execute(&instance.database.pool)
    .await
    .expect("the marks changed");
}

/// The staff member `marker` as the tables hold them.
fn uuid_of(marker: &str) -> Uuid {
    let id: StaffMemberId = marker.parse().expect("an identifier");
    id.uuid()
}

/// Has `marker` have returned `responses`.
async fn give_back(instance: &Instance, marker: &str, responses: &[ResponseToMarkId]) {
    let responses: Vec<Uuid> = responses.iter().map(|response| response.uuid()).collect();
    sqlx::query("UPDATE responses SET returned_by = $1 WHERE response_id = ANY($2)")
        .bind([uuid_of(marker)])
        .bind(responses)
        .execute(&instance.database.pool)
        .await
        .expect("the responses returned");
}

/// An examination with an entry of `count` essays, the session of its
/// administrator, and four markers, in order of identifier.
async fn essays_to_compare(
    count: usize,
) -> (Instance, String, String, [String; 4], Vec<ResponseToMarkId>) {
    let (instance, organization, examination, entered) = published_entries(KERNEL, 1).await;
    let administrator = instance
        .staff_session(organization, "dewi@example.org", &[Role::Administrator])
        .await;
    let mut markers = Vec::new();
    for marker in ["ani", "budi", "citra", "eka"] {
        let marker = format!("{marker}@example.org");
        instance
            .staff_session(organization, &marker, &[Role::Marker])
            .await;
        markers.push(staff_member_id(&instance, &marker).await);
    }
    markers.sort();
    let markers = markers.try_into().expect("four markers");
    let responses = essays(&instance, entered[0].0, count, &vec!["settled"; count]).await;
    let path = format!("/v1/examinations/{examination}/markers/comparison");
    (instance, administrator, path, markers, responses)
}

/// platform/marking#Marker stricter than another
#[tokio::test]
async fn the_markers_of_an_item_are_compared_by_their_means_and_what_they_returned() {
    let (instance, administrator, path, markers, responses) = essays_to_compare(48).await;
    let [first, second, third, fourth] = &markers;
    give_marks(&instance, first, &responses[..24]).await;
    let of_one = instance.read(&path, &administrator).await;
    give_marks(&instance, second, &responses[24..44]).await;
    worth(&instance, second, 2.0).await;
    // The last of these they have marked since.
    give_back(&instance, second, &responses[..2]).await;
    give_back(&instance, second, &responses[24..25]).await;
    give_marks(&instance, third, &responses[44..46]).await;
    worth(&instance, third, 5.0).await;
    give_back(&instance, fourth, &responses[46..]).await;

    let of_four = instance.read(&path, &administrator).await;

    sqlx::query("UPDATE marks SET replaced_at = now() WHERE marked_by_id <> $1")
        .bind(uuid_of(first))
        .execute(&instance.database.pool)
        .await
        .expect("the marks replaced");
    sqlx::query("UPDATE responses SET returned_by = '{}'")
        .execute(&instance.database.pool)
        .await
        .expect("nothing returned");
    let once_replaced = instance.read(&path, &administrator).await;
    let nothing = json!({ "markers_of_each": 1, "items": [] });
    assert_eq!((&of_one, &once_replaced), (&nothing, &nothing));
    let row = |marker: &str, [marks, returned]: [u32; 2], means: Value| json!({ "marker": marker, "marks": marks, "decided": 0, "returned": returned, "means": means });
    assert_eq!(
        of_four,
        json!({ "markers_of_each": 1, "items": [{
            "item": "ESSAY",
            "number": 3,
            "title": "Red planet, essay",
            "means": { "SCORE": 146.0 / 46.0 },
            "markers": [
                row(first, [24, 0], json!({ "SCORE": 4.0 })),
                row(second, [20, 2], json!({ "SCORE": 2.0 })),
                row(third, [2, 0], json!({})),
                row(fourth, [0, 2], json!({})),
            ],
        }] })
    );
}

/// platform/examinations#Examination whose responses are all marked
#[tokio::test]
async fn an_examination_says_that_it_is_marked_to_who_compares_its_markers() {
    let (instance, organization, examination, entered) = published_entries(KERNEL, 1).await;
    let administrator = instance
        .staff_session(organization, "dewi@example.org", &[Role::Administrator])
        .await;
    let coordinator = instance
        .staff_session(organization, "eka@example.org", &[Role::Coordinator])
        .await;
    let marker = staff_member_id(&instance, "dewi@example.org").await;
    let responses = essays(&instance, entered[0].0, 2, &["settled"; 2]).await;
    let path = format!("/v1/examinations/{examination}");
    let told = async || {
        let read = instance.read(&path, &administrator).await;
        [&read["responses_to_mark"], &read["marked"]].map(Clone::clone)
    };

    let before = told().await;
    give_marks(&instance, &marker, &responses).await;
    let after = told().await;
    let of_coordinator = instance.read(&path, &coordinator).await;
    let listed = instance.read("/v1/examinations", &administrator).await;
    sqlx::query("UPDATE marks SET replaced_at = now()")
        .execute(&instance.database.pool)
        .await
        .expect("the marks let go");

    assert_eq!(before, [json!(0), json!(false)]);
    assert_eq!(after, [json!(0), json!(true)]);
    assert_eq!(told().await, before);
    assert_eq!(of_coordinator.get("marked"), None);
    assert_eq!(listed["data"][0].get("marked"), None);
}

/// platform/marking#Marks that decided between two
#[tokio::test]
async fn a_mark_that_decided_between_two_is_counted_apart_and_in_no_mean() {
    let (instance, administrator, path, markers, responses) = essays_to_compare(41).await;
    let [first, second, third, _] = &markers;
    give_marks(&instance, first, &responses[..21]).await;
    give_marks(&instance, second, &responses[..21]).await;
    worth(&instance, second, 1.0).await;
    // Those of who decides lie apart from the mark that decides.
    give_marks(&instance, third, &responses[21..]).await;
    worth(&instance, third, 1.0).await;
    sqlx::query("UPDATE marks SET adjudicated = true WHERE response_id = $1")
        .bind(responses[0].uuid())
        .execute(&instance.database.pool)
        .await
        .expect("the marks shown to who decides");
    give_marks(&instance, third, &responses[..1]).await;

    let read = instance.read(&path, &administrator).await;

    let item = &read["items"][0];
    assert_eq!(item["means"], json!({ "SCORE": 125.0 / 62.0 }));
    let of = |marker: &str, marks: u32, decided: u32, means: Value| json!({ "marker": marker, "marks": marks, "decided": decided, "returned": 0, "means": means });
    assert_eq!(
        item["markers"],
        json!([
            of(first, 21, 0, json!({ "SCORE": 4.0 })),
            of(second, 21, 0, json!({ "SCORE": 1.0 })),
            of(third, 20, 1, json!({ "SCORE": 1.0 })),
        ])
    );
}

/// platform/marking#Marking half done
#[tokio::test]
async fn the_progress_of_an_item_counts_its_responses_by_where_they_stand() {
    let (instance, organization, _, entered) = published_entries(KERNEL, 1).await;
    let marker = instance
        .staff_session(organization, "ani@example.org", &[Role::Marker])
        .await;
    let examination = instance.read("/v1/examinations-to-mark", &marker).await["data"].clone();
    assert_eq!(examination, json!([]));
    let states = [["settled"; 8].as_slice(), ["settling"; 4].as_slice()].concat();
    essays(&instance, entered[0].0, 30, &states).await;
    let to_mark = instance.read("/v1/examinations-to-mark", &marker).await;
    let examination = to_mark["data"][0]["id"].as_str().expect("an identifier");
    let path = format!("/v1/examinations/{examination}/marking-progress");

    let half_done = instance.read(&path, &marker).await;
    // A mark is recorded once a kernel, which this suite runs without, gives the item.
    sqlx::query(
        "UPDATE responses SET state = CASE WHEN attempt_id < 'att_2' THEN 'awaiting_second'
                                           ELSE 'awaiting_adjudication' END
         WHERE state = 'awaiting_first'",
    )
    .execute(&instance.database.pool)
    .await
    .expect("the states changed");
    let of_two_markers = instance.read(&path, &marker).await;
    // A mark is recorded once a kernel, which this suite runs without, gives the item.
    sqlx::query("UPDATE responses SET state = 'settled' WHERE state <> 'settling'")
        .execute(&instance.database.pool)
        .await
        .expect("the responses settled");
    let once_settled = instance.read("/v1/examinations-to-mark", &marker).await;

    let progress = |responses| {
        json!({ "title": "Planets, January", "items": [{
            "item": "ESSAY",
            "number": 3,
            "title": "Red planet, essay",
            "responses": responses,
        }] })
    };
    assert_eq!(half_done, progress(counts([18, 0, 0, 0, 12])));
    assert_eq!(of_two_markers, progress(counts([0, 8, 10, 0, 12])));
    assert_eq!(once_settled, json!({ "data": [] }));
}

/// platform/marking#Candidate moved with an essay written
#[tokio::test]
async fn an_essay_awaits_a_mark_only_while_its_result_is_not_given_up() {
    let (instance, organization, examination, entered) = published_entries(KERNEL, 1).await;
    let administrator = instance
        .staff_session(organization, "dewi@example.org", &[Role::Administrator])
        .await;
    essays(&instance, entered[0].0, 1, &[]).await;
    let examination = format!("/v1/examinations/{examination}");
    let next = format!("{examination}/items/ESSAY/next-response");
    let progress = format!("{examination}/marking-progress");
    let mut told = Vec::new();
    for statement in [
        // The attempt, which a kernel would have made.
        "INSERT INTO entry_attempts
             (organization_id, attempt_id, entry_id, started_at, completed_at)
         SELECT organization_id, attempt_id, entry_id, now(), now() FROM responses",
        "UPDATE entries SET state = 'withdrawn'",
        "UPDATE entries SET state = 'completed'",
        "UPDATE entry_attempts SET chosen = 'cancelled'",
    ] {
        sqlx::query(statement)
            .execute(&instance.database.pool)
            .await
            .expect("the change");
        let taken = instance.post(&next, &administrator, None).await.status();
        let mut counted = Vec::new();
        for (path, list) in [
            ("/v1/examinations-to-mark", "data"),
            (progress.as_str(), "items"),
        ] {
            let read = instance.read(path, &administrator).await;
            counted.push(read[list].as_array().expect("a list").len());
        }
        let awaited = instance.read(&examination, &administrator).await;
        told.push((taken, counted, awaited["responses_to_mark"].clone()));
    }

    // The kernel, which this suite runs without, would give the item taken.
    let awaits = (StatusCode::SERVICE_UNAVAILABLE, vec![1, 1], json!(1));
    let given_up = (StatusCode::CONFLICT, vec![0, 0], json!(0));
    assert_eq!(told, [awaits.clone(), given_up.clone(), awaits, given_up]);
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
            let answer = instance.post(&path, &session, None).await;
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
    give_marks(&instance, &ani, &responses).await;

    let deactivated = instance
        .post(
            &format!("/v1/staff-members/{ani}/deactivation"),
            &administrator,
            None,
        )
        .await;

    assert_eq!(deactivated.status(), StatusCode::OK);
    let next = instance.get("/v1/examinations-to-mark", &marker).await;
    assert_eq!(next.status(), StatusCode::UNAUTHORIZED);
    for response in responses {
        let marks = instance
            .read(&format!("/v1/responses/{response}/marks"), &administrator)
            .await;
        assert_eq!(marks["marks"][0]["marked_by"], ani, "{marks}");
        assert_eq!(marks["marks"][0]["values"], json!({ "SCORE": 4.0 }));
    }
}

/// The examination is deleted, and the response with it, once the queue's
/// worker has read the response: the worker, which a panic would end, has
/// nothing left to send.
#[tokio::test]
async fn the_scores_of_an_examination_deleted_meanwhile_are_sent_to_nobody() {
    let (instance, organization, _, entered) = published_entries(KERNEL, 1).await;
    let responses = essays(&instance, entered[0].0, 1, &["settling"]).await;
    // The worker of the instance would send the scores as well.
    let database = instance.into_database();
    let mut deletion = database.pool.begin().await.expect("a transaction opens");
    sqlx::query("LOCK TABLE examinations IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *deletion)
        .await
        .expect("the examinations are locked");
    let tenant = database.tenant(organization, KERNEL).await;

    let (sent, ()) = tokio::join!(settlements::send(&tenant, &responses[0]), async {
        wait_for_locks(&database.pool, 1).await;
        // A deletion held between the worker's reads, as no request of the API
        // holds one.
        sqlx::query("DELETE FROM examinations")
            .execute(&mut *deletion)
            .await
            .expect("the examination is deleted");
        deletion.commit().await.expect("the deletion");
    });

    sent.expect("nothing is left to send");
}
