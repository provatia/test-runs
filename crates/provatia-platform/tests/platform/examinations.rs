//! Examinations created as drafts without a kernel:
//! publication, which needs one, is tested against a kernel.

use provatia_platform::access::Role;
use provatia_platform::id::{ExaminationId, TestId};
use provatia_platform::score_reports::keys;
use provatia_service_testing::http_client;
use reqwest::StatusCode;
use reqwest::header::CONTENT_TYPE;
use serde_json::{Value, json};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::instance::{Answer, Instance, sealing_key, wait_for_locks};
use crate::support::{
    KERNEL, audit_trail, published_entries, signed_in, transaction_of_the_organization,
};

/// A test the kernel would hold, which no request of these tests reaches.
const TEST: &str = "tst_01m92pkxq2ebc9va3d6mefk9v4";

/// The members of "Algebra 1, January", changed by `changes`. Its
/// times are far enough ahead for it to be published.
pub(crate) fn algebra(changes: &Value) -> Value {
    let mut examination = json!({
        "title": "Algebra 1, January",
        "test": TEST,
        "test_version": 2,
        "opens_at": "2047-01-11T08:00:00Z",
        "closes_at": "2047-01-11T12:00:00Z",
        "attempt_limit": 1,
    });
    for (name, value) in changes.as_object().expect("members") {
        examination[name] = value.clone();
    }
    examination
}

/// The answer to the creation of "Algebra 1, January", changed by `changes`.
async fn create(instance: &Instance, session: &str, changes: &Value) -> Answer {
    let stated = algebra(changes);
    let path = "/v1/examinations";
    instance.post(path, session, &stated).await
}

/// What `algebra` takes for an examination whose candidates read the
/// solutions as they end their attempt.
fn solved_at_completion() -> Value {
    json!({
        "results_released": "at_completion",
        "candidates_read": "score_responses_and_solutions",
        "solutions_shown": "at_completion",
    })
}

/// The answer to a change of the examination `examination` by `patch`.
async fn patch(instance: &Instance, session: &str, examination: &str, patch: &Value) -> Answer {
    instance
        .patch(&format!("/v1/examinations/{examination}"), session, patch)
        .await
}

/// The identifier of a new draft of "Algebra 1, January".
pub(crate) async fn draft(instance: &Instance, session: &str) -> String {
    let created = create(instance, session, &json!({})).await;
    assert_eq!(created.status(), StatusCode::CREATED);
    created.json::<Value>()["id"]
        .as_str()
        .expect("an identifier")
        .to_owned()
}

/// An instance with a published examination of one entry, an invigilator's
/// staff session, and the examination's identifier.
pub(crate) async fn published() -> (Instance, String, String) {
    let (instance, organization, examination, _) = published_entries(KERNEL, 1).await;
    let session = instance
        .staff_session(organization, "rina@example.org", &[Role::Invigilator])
        .await;
    (instance, session, examination.to_string())
}

/// The examination `examination`, as an invigilator reads it.
async fn read(instance: &Instance, session: &str, examination: &str) -> Value {
    instance
        .get(&format!("/v1/examinations/{examination}"), session)
        .await
        .json()
}

/// The examination `answered`, as the request that created or changed it
/// was answered, as its retrieval answers an invigilator, which lists what
/// its rescorings replaced as well, nothing, and counts its entries, none,
/// in no room.
fn retrieved(mut answered: Value) -> Value {
    answered["replacements"] = json!([]);
    answered["entries"] = json!(0);
    answered["entries_absent"] = json!(0);
    answered["rooms"] = json!([]);
    answered["codes_used"] = json!(false);
    answered["entries_waiting"] = json!(0);
    answered
}

/// The code of the conflict `answer` refuses with.
fn conflict(answer: &Answer) -> String {
    assert_eq!(answer.status(), StatusCode::CONFLICT, "{}", answer.text());
    answer.json::<Value>()["code"]
        .as_str()
        .expect("a code")
        .to_owned()
}

/// The audit records of a change and the events `examination.changed` of
/// the database of `instance`.
async fn changes_recorded(instance: &Instance) -> (usize, i64) {
    let records = audit_trail(instance)
        .await
        .iter()
        .filter(|(_, action, _)| action == "examination.update")
        .count();
    let events =
        sqlx::query_scalar("SELECT count(*) FROM events WHERE type = 'examination.changed'")
            .fetch_one(&instance.database.pool)
            .await
            .expect("the events");
    (records, events)
}

/// The pointers of the invalid fields `answer` names.
pub(crate) fn invalid_fields(answer: &Answer) -> Vec<String> {
    assert_eq!(answer.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let problem: Value = answer.json();
    assert_eq!(problem["code"], "invalid_request");
    problem["errors"]
        .as_array()
        .expect("the invalid fields")
        .iter()
        .map(|error| error["field"].as_str().expect("a field").to_owned())
        .collect()
}

/// platform/examinations#Examination created
/// platform/admission#Admission not stated
/// platform/score-board#Board not stated
#[tokio::test]
async fn an_examination_is_created_as_a_draft_whose_candidates_read_nothing() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;

    let created = create(&instance, &session, &json!({})).await;

    assert_eq!(created.status(), StatusCode::CREATED);
    let created: Value = created.json();
    for (name, value) in [
        ("title", json!("Algebra 1, January")),
        ("test", json!(TEST)),
        ("test_version", json!(2)),
        ("opens_at", json!("2047-01-11T08:00:00Z")),
        ("closes_at", json!("2047-01-11T12:00:00Z")),
        ("attempt_limit", json!(1)),
        ("marking", json!({ "markers": 1 })),
        ("state", json!("draft")),
        ("candidates_read", json!("nothing")),
        ("admitted_by", json!("invigilator")),
        ("device_check", json!("none")),
        ("results_released", json!("by_staff")),
        ("score_board", json!(false)),
        ("score_reports", json!(false)),
        ("marker_comments_shown", json!(false)),
    ] {
        assert_eq!(created[name], value, "{name}");
    }
    assert!(created.get("ends_at").is_none() && created.get("delivery").is_none());
    let id = created["id"].as_str().expect("an identifier");
    assert_eq!(
        read(&instance, &session, id).await,
        retrieved(created.clone())
    );
    let listed: Value = instance.get("/v1/examinations", &session).await.json();
    let as_listed = json!({
        "id": id,
        "title": created["title"],
        "test": created["test"],
        "state": "draft",
        "opens_at": created["opens_at"],
        "closes_at": created["closes_at"],
        "admitted_by": "invigilator",
        "candidates_read": "nothing",
        "codes_used": false,
        "entries_waiting": 0,
    });
    assert_eq!(listed["data"], json!([as_listed]));
}

/// platform/results-release#Released at completion with a standardised score
/// platform/results-release#Cancelling where candidates read nothing
/// platform/ranks#Rank read where candidates read nothing
/// platform/results-release#Solutions where candidates read none
/// platform/results-release#Solutions at completion with a release by staff
/// platform/results-release#Solutions at completion with a second attempt
/// platform/score-board#Board of an examination whose candidates read nothing
/// platform/score-board#Board of results released by staff
/// platform/results-release#Comments where candidates read nothing
/// platform/score-reports#Reports where candidates read nothing
/// platform/safe-exam-browser#Safe Exam Browser without an invigilator
#[tokio::test]
async fn settings_that_do_not_go_together_are_refused_naming_the_member() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    let standardised = json!([{
        "method": "standardised", "source": "SCORE", "mean": 500.0,
        "standard_deviation": 100.0, "target": "PU_STD",
    }]);
    let ranked = json!({ "outcomes": ["SCORE"], "shown_to_candidates": true });
    let solved = |changes: Value| {
        let mut stated = solved_at_completion();
        for (name, value) in changes.as_object().expect("members") {
            stated[name] = value.clone();
        }
        stated
    };
    for (stated, refused) in [
        (
            json!({ "results_released": "at_completion", "cohort_scores": standardised }),
            "/results_released",
        ),
        (
            json!({ "candidates_may_cancel": true }),
            "/candidates_may_cancel",
        ),
        (json!({ "rank": ranked }), "/rank/shown_to_candidates"),
        (
            json!({ "candidates_read": "score", "solutions_shown": "at_close" }),
            "/solutions_shown",
        ),
        (
            solved(json!({ "results_released": "by_staff" })),
            "/solutions_shown",
        ),
        (solved(json!({ "attempt_limit": 2 })), "/solutions_shown"),
        (solved(json!({ "score_board": true })), "/solutions_shown"),
        (
            json!({ "results_released": "at_completion", "score_board": true }),
            "/score_board",
        ),
        (
            json!({ "candidates_read": "score", "score_board": true }),
            "/score_board",
        ),
        (
            json!({ "marker_comments_shown": true }),
            "/marker_comments_shown",
        ),
        (json!({ "score_reports": true }), "/score_reports"),
        (
            json!({ "safe_exam_browser": true, "admitted_by": "automatic" }),
            "/safe_exam_browser",
        ),
        (
            json!({ "browser_exam_keys": ["d".repeat(64)] }),
            "/browser_exam_keys",
        ),
    ] {
        let answer = create(&instance, &session, &stated).await;
        assert_eq!(invalid_fields(&answer), [refused], "{stated}");
    }
}

/// The kernel, which this suite runs without, is not asked about the rank.
///
/// platform/results-release#Candidates who come to read nothing
/// platform/results-release#Rank stated after solutions at completion
/// platform/score-reports#What candidates read changed to nothing
#[tokio::test]
async fn a_change_that_does_not_go_with_a_setting_is_refused_naming_what_it_sets() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    let nothing = json!({ "candidates_read": "nothing" });
    for (stated, change, refused) in [
        (
            json!({ "candidates_read": "score", "marker_comments_shown": true }),
            &nothing,
            "/candidates_read",
        ),
        (
            json!({ "candidates_read": "score", "score_reports": true }),
            &nothing,
            "/candidates_read",
        ),
        (
            solved_at_completion(),
            &json!({ "rank": { "outcomes": ["SCORE"], "shown_to_candidates": false } }),
            "/rank",
        ),
    ] {
        let created = create(&instance, &session, &stated).await;
        assert_eq!(created.status(), StatusCode::CREATED, "{}", created.text());
        let created: Value = created.json();
        let id = created["id"].as_str().expect("an identifier");
        let before = read(&instance, &session, id).await;

        let answer = patch(&instance, &session, id, change).await;

        assert_eq!(invalid_fields(&answer), [refused], "{stated}");
        assert_eq!(read(&instance, &session, id).await, before);
    }
}

/// platform/examinations#Release at completion set by an invigilator
/// platform/access#Cancelling offered by an invigilator
/// platform/access#Score board turned on by an invigilator
/// platform/score-reports#Reports set by an invigilator
#[tokio::test]
async fn what_discloses_results_is_set_by_who_may_release_them_alone() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let stated = json!({ "candidates_read": "score" });
    let draft = create(&instance, &session, &stated).await;
    assert_eq!(draft.status(), StatusCode::CREATED, "{}", draft.text());
    let draft = draft.json::<Value>()["id"].clone();
    let draft = draft.as_str().expect("an identifier");
    for setting in [
        json!({ "results_released": "at_completion" }),
        json!({ "candidates_may_cancel": true }),
        json!({ "results_released": "at_completion", "score_board": true }),
        json!({ "score_reports": true }),
    ] {
        let mut stated = setting.clone();
        stated["candidates_read"] = json!("score");
        for answer in [
            create(&instance, &session, &stated).await,
            patch(&instance, &session, draft, &setting).await,
        ] {
            assert_eq!(answer.status(), StatusCode::FORBIDDEN, "{setting}");
            let problem: Value = answer.json();
            assert_eq!(problem["code"], "missing_scope");
            let detail = problem["detail"].as_str().expect("a detail");
            assert!(detail.contains("results:release"), "{detail}");
        }
    }
    let listed = instance.get("/v1/examinations", &session).await;
    let listed: Value = listed.json();
    assert_eq!(listed["data"].as_array().map(Vec::len), Some(1));
}

/// platform/admission#Start code of an examination
/// platform/admission#Start code setting
#[tokio::test]
async fn an_examination_states_the_minutes_its_start_code_changes_after_until_published() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;

    let created: Value = create(&instance, &session, &json!({ "start_code_minutes": 15 }))
        .await
        .json();
    let id = created["id"].as_str().expect("an identifier");
    let removed = patch(
        &instance,
        &session,
        id,
        &json!({ "start_code_minutes": null }),
    )
    .await;

    assert_eq!(created["start_code_minutes"], 15);
    assert_eq!(removed.status(), StatusCode::OK, "{}", removed.text());
    assert_eq!(removed.json::<Value>().get("start_code_minutes"), None);
}

/// A list reads no context values, which may take 6 MB an examination to
/// read: it lists one whose values would not read at all.
#[tokio::test]
async fn a_list_of_examinations_reads_no_context_values() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let created = create(&instance, &session, &json!({})).await;
    assert_eq!(created.status(), StatusCode::CREATED);
    sqlx::query("UPDATE examinations SET context_values = 'unread'")
        .execute(&instance.database.pool)
        .await
        .expect("values that do not read");
    let listed = instance.get("/v1/examinations", &session).await;
    assert_eq!(listed.status(), StatusCode::OK, "{}", listed.text());
    assert_eq!(
        listed.json::<Value>()["data"].as_array().map(Vec::len),
        Some(1)
    );
}

/// platform/examinations#Window that closes before it opens
/// platform/examinations#End before the end of admission
/// platform/attempt-settings#Warning out of range
/// platform/attempt-settings#Examination that activates a support
/// platform/attempt-settings#Supports document too long
/// platform/admission#Period out of range
/// platform/ranks#Six outcomes of a rank
/// platform/safe-exam-browser#Key that is not a hash
/// services/api-conventions#Validation failure
#[tokio::test]
async fn a_creation_is_refused_naming_each_member_outside_its_bounds() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let within = json!({ "title": "a".repeat(200), "attempt_limit": 10, "time_warning_minutes": 60, "break_minutes": 1440, "start_code_minutes": 120 });
    let created = create(&instance, &session, &within).await;
    assert_eq!(created.status(), StatusCode::CREATED);
    for (changes, refused) in [
        (
            json!({ "closes_at": "2047-01-11T07:00:00Z" }),
            &["/closes_at"][..],
        ),
        (json!({ "ends_at": "2047-01-11T11:30:00Z" }), &["/ends_at"]),
        (json!({ "title": "a".repeat(201) }), &["/title"]),
        (json!({ "attempt_limit": 11 }), &["/attempt_limit"]),
        (
            json!({ "time_warning_minutes": 61 }),
            &["/time_warning_minutes"],
        ),
        (
            json!({ "time_warning_minutes": 0 }),
            &["/time_warning_minutes"],
        ),
        (json!({ "break_minutes": -1 }), &["/break_minutes"]),
        (json!({ "break_minutes": 1441 }), &["/break_minutes"]),
        (json!({ "start_code_minutes": 4 }), &["/start_code_minutes"]),
        (
            json!({ "start_code_minutes": 121 }),
            &["/start_code_minutes"],
        ),
        (json!({ "part_schedule": [] }), &["/part_schedule"]),
        (
            json!({ "part_schedule": [
                { "test_part": "math", "opens_at": "2047-01-11T08:30:00+07:00", "closes_at": "2047-01-11T01:30:00Z" },
            ] }),
            &["/part_schedule/0/closes_at"],
        ),
        (
            json!({ "part_schedule": [
                { "test_part": "math", "opens_at": "2047-01-11T08:30:00+07:00", "closes_at": "2047-01-11T09:25:00+07:00" },
                { "test_part": "english", "opens_at": "2047-01-11T09:20:00+07:00", "closes_at": "2047-01-11T09:55:00+07:00" },
            ] }),
            &["/part_schedule/1/opens_at"],
        ),
        (
            json!({ "room_hours": [
                { "room": "Lab 2", "opens_at": "2047-01-11T08:00:00Z", "closes_at": "2047-01-11T08:30:00Z" },
                { "room": "Lab 2", "opens_at": "2047-01-11T09:00:00Z", "closes_at": "2047-01-11T09:30:00Z" },
            ] }),
            &["/room_hours/1/room"],
        ),
        (
            json!({ "room_hours": [
                { "room": "Lab 2", "opens_at": "2047-01-11T09:00:00Z", "closes_at": "2047-01-11T09:00:00Z" },
            ] }),
            &["/room_hours/0/closes_at"],
        ),
        (
            json!({ "room_hours": [
                { "room": "Lab 2", "opens_at": "2047-01-11T07:59:59Z", "closes_at": "2047-01-11T09:00:00Z" },
                { "room": "Lab 3", "opens_at": "2047-01-11T08:00:00Z", "closes_at": "2047-01-11T12:00:01Z" },
            ] }),
            &["/room_hours/0/opens_at", "/room_hours/1/closes_at"],
        ),
        (
            json!({ "offered_supports": format!(
                r#"<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0"><!--{}--></access-for-all-pnp>"#,
                "a".repeat(8_192)
            ) }),
            &["/offered_supports"],
        ),
        (
            json!({ "rank": { "outcomes": vec!["SCORE"; 6], "shown_to_candidates": false } }),
            &["/rank/outcomes"],
        ),
        (
            json!({ "safe_exam_browser": true, "browser_exam_keys": ["d".repeat(63)] }),
            &["/browser_exam_keys/0"],
        ),
        (
            json!({ "title": "", "attempt_limit": 0 }),
            &["/attempt_limit", "/title"],
        ),
    ] {
        let mut fields = invalid_fields(&create(&instance, &session, &changes).await);
        fields.sort();
        assert_eq!(fields, refused, "{changes}");
    }
}

/// platform/admission#Check of a test with spoken answers
#[tokio::test]
async fn an_examination_is_created_with_the_device_check_it_states_and_refused_one_of_no_kind() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let create = async |device_check: &str| {
        create(
            &instance,
            &session,
            &json!({ "device_check": device_check }),
        )
        .await
    };

    let created = create("sound_and_microphone").await;
    let refused = create("microphone").await;

    assert_eq!(created.status(), StatusCode::CREATED);
    let created: Value = created.json();
    assert_eq!(created["device_check"], "sound_and_microphone");
    let id = created["id"].as_str().expect("an identifier");
    assert_eq!(
        read(&instance, &session, id).await["device_check"],
        "sound_and_microphone"
    );
    assert_eq!(invalid_fields(&refused), ["/device_check"]);
}

/// platform/attempt-settings#Breaks among the supports offered
#[tokio::test]
async fn breaks_are_refused_among_the_supports_offered_to_every_candidate() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let offered = r#"<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0"><environment><breaks>true</breaks></environment></access-for-all-pnp>"#;

    let refused = create(&instance, &session, &json!({ "offered_supports": offered })).await;

    assert_eq!(invalid_fields(&refused), ["/offered_supports"]);
    assert!(refused.text().contains("breaks"), "{}", refused.text());
}

/// platform/examinations#Linking items listed by an invigilator
#[tokio::test]
async fn linking_items_are_listed_and_read_only_with_content_read() {
    let (instance, invigilator) = signed_in(&[Role::Invigilator]).await;
    let examination = draft(&instance, &invigilator).await;
    let listing = json!({ "linking_items": ["q2", "q1", "q2"] });
    let created = create(&instance, &invigilator, &listing).await;
    let changed = patch(&instance, &invigilator, &examination, &listing).await;
    for refused in [created, changed] {
        let problem: Value = refused.json();
        assert_eq!(
            (refused.status(), &problem["detail"]),
            (
                StatusCode::FORBIDDEN,
                &json!("the request needs the scope content:read")
            )
        );
    }
    let organization: Uuid = sqlx::query_scalar("SELECT organization_id FROM examinations")
        .fetch_one(&instance.database.pool)
        .await
        .expect("the organisation");
    let administrator = instance
        .staff_session(
            organization.into(),
            "eka@example.org",
            &[Role::Administrator],
        )
        .await;

    let changed = patch(&instance, &administrator, &examination, &listing).await;

    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    let read_by_administrator = read(&instance, &administrator, &examination).await;
    assert_eq!(read_by_administrator["linking_items"], json!(["q1", "q2"]));
    let read_by_invigilator = read(&instance, &invigilator, &examination).await;
    assert_eq!(read_by_invigilator.get("linking_items"), None);
    let refused = create(
        &instance,
        &administrator,
        &json!({ "linking_items": ["2q"] }),
    )
    .await;
    assert_eq!(invalid_fields(&refused), ["/linking_items"]);
}

/// Linking items are set only while an examination is a draft.
#[tokio::test]
async fn a_published_examination_keeps_its_linking_items() {
    let (instance, organization, examination, _) = published_entries(KERNEL, 1).await;
    let administrator = instance
        .staff_session(organization, "eka@example.org", &[Role::Administrator])
        .await;
    let examination = examination.to_string();

    let refused = patch(
        &instance,
        &administrator,
        &examination,
        &json!({ "linking_items": ["q1"] }),
    )
    .await;

    assert_eq!(conflict(&refused), "examination_published");
    let kept = patch(
        &instance,
        &administrator,
        &examination,
        &json!({ "linking_items": [] }),
    )
    .await;
    assert_eq!(kept.status(), StatusCode::OK, "{}", kept.text());
}

/// platform/attempt-settings#Supports offered without a document
#[tokio::test]
async fn supports_are_offered_as_needs_and_the_rest_of_the_document_stays() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let braille = r#"<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0"><activate-as-option-set><braille/></activate-as-option-set></access-for-all-pnp>"#;
    let created: Value = create(
        &instance,
        &session,
        &json!({
            "offered_supports": braille,
            "offered_needs": [{ "support": "high-contrast" }],
        }),
    )
    .await
    .json();
    let path = format!(
        "/v1/examinations/{}",
        created["id"].as_str().expect("an identifier")
    );
    let needs = json!([
        { "support": "text-appearance", "font_size": 24.0 },
        { "support": "high-contrast" },
    ]);
    let changed = instance
        .patch(&path, &session, &json!({ "offered_needs": needs }))
        .await;
    let twice = instance
        .patch(
            &path,
            &session,
            &json!({ "offered_needs": [{ "support": "captions" }, { "support": "captions" }] }),
        )
        .await;

    assert_eq!(
        created["offered_needs"],
        json!([{ "support": "high-contrast" }])
    );
    assert_eq!(created["other_offered"], json!(["braille"]));
    let changed: Value = changed.json();
    assert_eq!(changed["offered_needs"], needs, "{changed}");
    assert_eq!(changed["other_offered"], json!(["braille"]));
    let document = changed["offered_supports"].as_str().expect("a document");
    assert!(document.contains("<font-size>24</font-size>"), "{document}");
    assert_eq!(invalid_fields(&twice), ["/offered_needs/1/support"]);
}

/// platform/attempt-settings#Examination that activates a support
#[tokio::test]
async fn offered_supports_that_activate_a_support_are_refused_naming_it() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let refused = create(&instance, &session, &json!({ "offered_supports": r#"<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0"><magnification/><activate-at-initialization-set><magnification/></activate-at-initialization-set></access-for-all-pnp>"# })).await;
    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let problem: Value = refused.json();
    let detail = problem["errors"][0]["detail"].as_str().unwrap_or_default();
    assert_eq!(problem["errors"][0]["field"], json!("/offered_supports"));
    assert!(detail.contains("magnification"), "{problem}");
}

/// services/api-conventions#Identifier of the wrong type
#[tokio::test]
async fn an_examination_is_not_found_by_the_identifier_of_a_candidate_record() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let record: Value = instance
        .post(
            "/v1/candidate-records",
            &session,
            &json!({ "name": "Budi Santoso", "reference": "2027-0042" }),
        )
        .await
        .json();
    let refused = instance
        .get(
            &format!(
                "/v1/examinations/{}",
                record["id"].as_str().expect("an identifier")
            ),
            &session,
        )
        .await;
    assert_eq!(refused.status(), StatusCode::NOT_FOUND);
    let refused: Value = refused.json();
    assert_eq!(refused["code"], "not_found");
    assert_eq!(
        refused["detail"],
        "expected the identifier of an examination, which begins with exm_"
    );
}

/// services/api-conventions#Unversioned path
#[tokio::test]
async fn examinations_are_listed_under_v1_and_at_no_path_outside_it() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let request = |path: &str| {
        http_client()
            .get(instance.url().join(path).expect("a path"))
            .header("Cookie", format!("__Host-provatia-staff-session={session}"))
            .send()
    };

    let unversioned = request("/examinations").await.expect("an answer");
    let versioned = request("/v1/examinations").await.expect("an answer");

    assert_eq!(
        unversioned.headers()[CONTENT_TYPE],
        "text/html; charset=utf-8"
    );
    assert_eq!(versioned.status(), StatusCode::OK);
    assert_eq!(versioned.headers()[CONTENT_TYPE], "application/json");

    let method = http_client()
        .put(instance.url().join("/v1/examinations").expect("a path"))
        .send()
        .await
        .expect("an answer");
    assert_eq!(method.status(), StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(method.headers()["allow"], "GET,HEAD,POST");
    let problem: Value = method.json().await.expect("a problem");
    assert_eq!(problem["code"], "method_not_allowed");
}

#[tokio::test]
async fn a_draft_takes_every_change_and_records_each_once() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let examination = draft(&instance, &session).await;
    let test = "tst_01m92px12yf8qvgv88322cfnjs";
    let change = json!({
        "title": "Algebra 1, February",
        "test": test,
        "test_version": 3,
        "opens_at": "2047-02-08T08:00:00Z",
        "closes_at": "2047-02-08T12:00:00Z",
        "ends_at": "2047-02-08T12:30:00Z",
        "attempt_limit": 2,
        "marking": { "markers": 2, "tolerance": 1.0, "resolution": "mean" },
        "candidates_read": "score",
    });

    let changed = patch(&instance, &session, &examination, &change).await;
    let repeated = patch(&instance, &session, &examination, &change).await;

    assert_eq!(changed.status(), StatusCode::OK);
    let changed: Value = changed.json();
    for (name, value) in change.as_object().expect("members") {
        assert_eq!(changed[name], *value, "{name}");
    }
    assert_eq!(repeated.json::<Value>(), changed);
    assert_eq!(
        read(&instance, &session, &examination).await,
        retrieved(changed)
    );
    assert_eq!(changes_recorded(&instance).await, (1, 1));

    let without_end = patch(
        &instance,
        &session,
        &examination,
        &json!({ "ends_at": null }),
    )
    .await;
    assert_eq!(without_end.status(), StatusCode::OK);
    assert!(without_end.json::<Value>().get("ends_at").is_none());
}

/// A member a change leaves out keeps its value, with which the times the
/// change gives make the window.
///
/// platform/admission#Hours outside the examination's
#[tokio::test]
async fn a_change_that_makes_no_window_or_names_no_member_of_one_is_refused() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let examination = draft(&instance, &session).await;
    let before = read(&instance, &session, &examination).await;
    for (change, field) in [
        (json!({ "opens_at": "2047-01-11T12:00:00Z" }), "/closes_at"),
        (json!({ "ends_at": "2047-01-11T11:30:00Z" }), "/ends_at"),
        (json!({ "title": null }), "/title"),
        (json!({ "state": "published" }), "/state"),
    ] {
        let refused = patch(&instance, &session, &examination, &change).await;
        assert_eq!(invalid_fields(&refused), [field], "{change}");
    }
    assert_eq!(read(&instance, &session, &examination).await, before);
    assert_eq!(changes_recorded(&instance).await, (0, 0));

    let hours = json!([
        { "room": "Lab 2", "opens_at": "2047-01-11T08:00:00Z", "closes_at": "2047-01-11T11:30:00Z" },
    ]);
    let given = json!({ "room_hours": hours });
    let given = patch(&instance, &session, &examination, &given).await;
    assert_eq!(given.json::<Value>()["room_hours"], hours);
    let earlier = json!({ "closes_at": "2047-01-11T11:00:00Z" });
    let refused = patch(&instance, &session, &examination, &earlier).await;
    assert_eq!(invalid_fields(&refused), ["/room_hours/0/closes_at"]);
}

/// platform/examinations#Test version changed
/// platform/examinations#Admission changed after publication
/// platform/attempt-settings#Limit changed after the publication
/// platform/safe-exam-browser#Requirement changed after the publication
#[tokio::test]
async fn a_published_examination_keeps_its_test_version_its_attempt_limit_and_its_marking() {
    let (instance, organization, examination, entries) = published_entries(KERNEL, 1).await;
    let examination = examination.to_string();
    let session = instance
        .staff_session(organization, "rina@example.org", &[Role::Invigilator])
        .await;
    let (entry, code) = &entries[0];
    let entered = instance.enter(&code).await;
    assert_eq!(entered.status(), StatusCode::CREATED);
    let before = read(&instance, &session, &examination).await;
    for change in [
        json!({ "test_version": 2 }),
        json!({ "test": TEST }),
        json!({ "attempt_limit": 2, "title": "Planets, resit" }),
        json!({ "marking": { "markers": 2, "tolerance": 0, "resolution": "lower" } }),
        json!({ "admitted_by": "automatic" }),
        json!({ "device_check": "sound" }),
        json!({ "break_minutes": 10 }),
        json!({ "safe_exam_browser": true, "browser_exam_keys": ["d".repeat(64)] }),
    ] {
        let refused = patch(&instance, &session, &examination, &change).await;
        assert_eq!(conflict(&refused), "examination_published", "{change}");
    }
    assert_eq!(read(&instance, &session, &examination).await, before);
    assert_eq!(changes_recorded(&instance).await, (0, 0));
    let path = format!("/v1/examinations/{examination}/entries/{entry}");
    let waiting: Value = instance.get(&path, &session).await.json();
    assert_eq!(waiting["state"], "waiting");

    let changed = patch(
        &instance,
        &session,
        &examination,
        &json!({ "title": "Planets, resit", "test_version": 1, "candidates_read": "nothing" }),
    )
    .await;

    assert_eq!(changed.status(), StatusCode::OK);
    let changed: Value = changed.json();
    assert_eq!(changed["title"], "Planets, resit");
    assert_eq!(changed["candidates_read"], "nothing");
    assert_eq!(changes_recorded(&instance).await, (1, 1));
}

/// platform/score-board#Board turned on after the close
#[tokio::test]
async fn a_score_board_is_not_turned_on_once_its_examination_is_closed() {
    let (instance, organization, examination, _) = published_entries(KERNEL, 1).await;
    let examination = examination.to_string();
    let administrator = instance
        .staff_session(organization, "dewi@example.org", &[Role::Administrator])
        .await;
    // A close asks a kernel, which this suite runs without.
    sqlx::query("UPDATE examinations SET state = 'closed', results_released = 'at_completion'")
        .execute(&instance.database.pool)
        .await
        .expect("the examination closed");

    let on = json!({ "score_board": true });
    let refused = patch(&instance, &administrator, &examination, &on).await;

    assert_eq!(conflict(&refused), "examination_closed");
}

/// platform/examinations#Window of a closed examination
/// platform/examinations#What a candidate reads, after the first release
#[tokio::test]
async fn a_closed_examination_takes_its_title_and_until_a_release_what_candidates_read() {
    let (instance, session, examination) = published().await;
    let held = read(&instance, &session, &examination).await;
    // A close asks a kernel, which this suite runs without.
    sqlx::query("UPDATE examinations SET state = 'closed'")
        .execute(&instance.database.pool)
        .await
        .expect("the examination closed");

    for change in [
        json!({ "closes_at": "2047-01-11T13:00:00Z", "opens_at": "2047-01-11T08:00:00Z" }),
        json!({ "room_hours": [
            { "room": "Lab 2", "opens_at": held["opens_at"], "closes_at": held["closes_at"] },
        ] }),
        json!({ "attempt_limit": 2 }),
    ] {
        let refused = patch(&instance, &session, &examination, &change).await;
        assert_eq!(conflict(&refused), "examination_closed", "{change}");
    }
    let read_by_candidates = patch(
        &instance,
        &session,
        &examination,
        &json!({ "candidates_read": "score_responses_and_solutions" }),
    )
    .await;
    assert_eq!(read_by_candidates.status(), StatusCode::OK);

    // A release reads the results of a kernel, which this suite runs without.
    sqlx::query(
        "UPDATE entries SET released_at = now(), released_by = 'staff_member',
                            released_by_id = gen_random_uuid()",
    )
    .execute(&instance.database.pool)
    .await
    .expect("the results released");
    let after_release = patch(
        &instance,
        &session,
        &examination,
        &json!({ "candidates_read": "score_and_responses" }),
    )
    .await;
    assert_eq!(conflict(&after_release), "results_released");
    let titled = patch(
        &instance,
        &session,
        &examination,
        &json!({ "title": "Planets, held" }),
    )
    .await;
    assert_eq!(titled.status(), StatusCode::OK);
    assert_eq!(changes_recorded(&instance).await, (2, 2));
}

/// platform/examinations#What a candidate reads, after the first release
#[tokio::test]
async fn a_published_examination_keeps_what_candidates_read_after_its_first_release() {
    let (instance, session, examination) = published().await;
    // A release at completion follows a kernel, which this suite runs without.
    sqlx::query("UPDATE entries SET released_at = now(), released_by = 'assessment_platform'")
        .execute(&instance.database.pool)
        .await
        .expect("the result released");

    let refused = patch(
        &instance,
        &session,
        &examination,
        &json!({ "candidates_read": "score_and_responses" }),
    )
    .await;

    assert_eq!(conflict(&refused), "results_released");
    assert_eq!(changes_recorded(&instance).await, (0, 0));
}

/// platform/results-release#Settings fixed by the first release
#[tokio::test]
async fn an_examination_is_read_with_when_its_first_result_was_released() {
    let (instance, session, examination) = published().await;
    let path = format!("/v1/examinations/{examination}");
    let before: Value = instance.get(&path, &session).await.json();
    // A release reads the results of a kernel, which this suite runs without.
    sqlx::query(
        "UPDATE entries SET released_at = '2047-01-11T12:05:00Z', released_by = 'staff_member',
                            released_by_id = gen_random_uuid()",
    )
    .execute(&instance.database.pool)
    .await
    .expect("the result released");

    let after: Value = instance.get(&path, &session).await.json();

    assert_eq!(before.get("first_released_at"), None, "{before}");
    assert_eq!(after["first_released_at"], "2047-01-11T12:05:00Z");
}

/// platform/audit#Refused change
#[tokio::test]
async fn an_examination_whose_admission_has_ended_is_not_published() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let past: Value = create(
        &instance,
        &session,
        &json!({
            "opens_at": "2026-01-12T08:00:00Z",
            "closes_at": "2026-01-12T12:00:00Z",
        }),
    )
    .await
    .json();
    let past = past["id"].as_str().expect("an identifier");

    let refused = instance
        .post(
            &format!("/v1/examinations/{past}/publication"),
            &session,
            None,
        )
        .await;

    assert_eq!(conflict(&refused), "admission_closed");
    assert_eq!(read(&instance, &session, past).await["state"], "draft");
    assert!(
        audit_trail(&instance)
            .await
            .iter()
            .all(|(_, action, _)| action != "examination.publish")
    );
}

/// platform/examinations#Published examinations
#[tokio::test]
async fn examinations_are_listed_in_the_state_asked_for() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let mut examinations = Vec::new();
    for state in ["draft", "published", "published", "closed"] {
        let examination = draft(&instance, &session).await;
        let id: ExaminationId = examination.parse().expect("an identifier");
        // Publishing and closing ask a kernel, which this suite runs without.
        sqlx::query(
            "UPDATE examinations
             SET state = $1, delivery_id = CASE WHEN $1 <> 'draft' THEN $2 END
             WHERE examination_id = $3",
        )
        .bind(state)
        .bind(format!("dlv_{examination}"))
        .bind(id.uuid())
        .execute(&instance.database.pool)
        .await
        .expect("the examination's state");
        examinations.push(examination);
    }
    let listed = async |query: &str| {
        instance
            .get(&format!("/v1/examinations{query}"), &session)
            .await
    };
    let ids = |answer: Answer| ids(&answer.json());

    assert_eq!(ids(listed("?state=published").await), examinations[1..3]);
    assert_eq!(ids(listed("?state=draft").await), examinations[..1]);
    assert_eq!(ids(listed("").await), examinations);
    assert_eq!(
        ids(listed("?state=published&limit=1").await),
        examinations[1..2]
    );
    let refused = listed("?state=held&limit=0&order=title&awaiting=1&test=mars").await;
    let mut fields = invalid_fields(&refused);
    fields.sort();
    assert_eq!(fields, ["awaiting", "limit", "order", "state", "test"]);
}

/// platform/examinations#Newest first
#[tokio::test]
async fn examinations_are_listed_newest_first_a_page_after_another() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let mut examinations = Vec::new();
    for _ in 0..3 {
        examinations.push(draft(&instance, &session).await);
    }
    examinations.reverse();
    let page = async |query: &str| -> Value {
        let path = format!("/v1/examinations?order=newest&limit=2{query}");
        instance.get(&path, &session).await.json()
    };

    let first = page("").await;
    let cursor = first["next_cursor"].as_str().expect("another page");
    let second = page(&format!("&cursor={cursor}")).await;

    assert_eq!(ids(&first), examinations[..2]);
    assert_eq!(ids(&second), examinations[2..]);
    assert_eq!(second.get("next_cursor"), None);
}

/// platform/examinations#Examinations of one test
#[tokio::test]
async fn the_examinations_that_offer_a_test_are_listed_in_whichever_version_they_do() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let mut of_test = Vec::new();
    for _ in 0..3 {
        of_test.push(draft(&instance, &session).await);
    }
    let (test, other) = (TestId::generate(), TestId::generate());
    for (examination, (test, version)) in of_test.iter().zip([(test, 1), (other, 1), (test, 2)]) {
        let examination: ExaminationId = examination.parse().expect("an identifier");
        sqlx::query(
            "UPDATE examinations SET test_id = $2, test_version = $3 WHERE examination_id = $1",
        )
        .bind(examination.uuid())
        .bind(test.to_string())
        .bind(version)
        .execute(&instance.database.pool)
        .await
        .expect("the examination offers the test");
    }

    let path = format!("/v1/examinations?test={test}");
    let listed = instance.get(&path, &session).await;

    assert_eq!(
        ids(&listed.json()),
        [of_test[0].clone(), of_test[2].clone()]
    );
}

/// The identifiers of the examinations of `page`, in its order.
fn ids(page: &Value) -> Vec<String> {
    page["data"]
        .as_array()
        .expect("a page")
        .iter()
        .map(|examination| examination["id"].as_str().expect("one").to_owned())
        .collect()
}

/// platform/examinations#Make-up examination among others
/// platform/examinations#First candidate to enter
#[tokio::test]
async fn a_listed_examination_names_its_test_and_whether_an_access_code_of_it_was_used() {
    let (instance, organization, _, entries) = published_entries(KERNEL, 2).await;
    let invigilator = instance
        .staff_session(organization, "rina@example.org", &[Role::Invigilator])
        .await;
    let pool = &instance.database.pool;
    let listed = async || instance.read("/v1/examinations", &invigilator).await["data"][0].clone();
    let state = async |entry: usize, state: &str| {
        // Entering asks a kernel, which this suite runs without.
        sqlx::query("UPDATE entries SET state = $2 WHERE entry_id = $1")
            .bind(entries[entry].0.uuid())
            .bind(state)
            .execute(pool)
            .await
            .expect("the entry's state");
    };

    let unknown = listed().await;
    let test = TestId::from(Uuid::from_u128(2)).to_string();
    assert_eq!(unknown["test"], test);
    assert_eq!(unknown.get("test_title"), None);
    assert_eq!(unknown["codes_used"], false);

    // A list of the tests keeps the outline, which it asks a kernel for.
    sqlx::query(
        r#"INSERT INTO test_outlines (organization_id, test_id, version, outline)
           VALUES ($1, $2, 1, '{ "title": "Mathematics XI, form B" }'),
                  ($1, $2, 2, '{ "title": "Mathematics XI, form C" }')"#,
    )
    .bind(organization)
    .bind(&test)
    .execute(pool)
    .await
    .expect("the outlines");
    state(0, "withdrawn").await;
    let known = listed().await;
    assert_eq!(known["test_title"], "Mathematics XI, form B");
    assert_eq!(known["codes_used"], false);

    state(1, "waiting").await;
    assert_eq!(listed().await["codes_used"], true);
}

/// platform/examinations#Examinations that await the staff
/// platform/examinations#What an invigilator is told
#[tokio::test]
async fn examinations_that_await_the_staff_are_listed_with_what_the_scopes_read_of_it() {
    let (instance, organization, _, _) = published_entries(KERNEL, 1).await;
    let administrator = instance
        .staff_session(organization, "dewi@example.org", &[Role::Administrator])
        .await;
    let invigilator = instance
        .staff_session(organization, "rina@example.org", &[Role::Invigilator])
        .await;
    // The entry of the published examination is the pattern of the others,
    // each with the state of the examination, what its candidates read, the
    // state of its entry, and whether its results are released.
    let pool = &instance.database.pool;
    for (state, reads, entry, released) in [
        ("published", "score", "waiting", false),
        ("published", "score", "admitted", false),
        ("closed", "score", "completed", false),
        ("closed", "score", "completed", true),
        ("closed", "nothing", "completed", false),
    ] {
        // Publishing, attempts, and closing ask a kernel, which this suite runs without.
        sqlx::query(
            "WITH made AS (
                 INSERT INTO examinations
                     (organization_id, examination_id, title, test_id, test_version, opens_at,
                      closes_at, attempt_limit, markers, candidates_read, state, delivery_id,
                      context_values)
                 SELECT organization_id, $5, title, test_id, test_version, opens_at, closes_at,
                        attempt_limit, markers, $2, $1, 'dlv_' || $5, context_values
                 FROM examinations ORDER BY examination_id LIMIT 1
                 RETURNING organization_id, examination_id)
             INSERT INTO entries
                 (organization_id, entry_id, examination_id, candidate_record_id, state,
                  released_at, released_by, released_by_id)
             SELECT organization_id, $5, examination_id, candidate_record_id, $3,
                    CASE WHEN $4 THEN now() END, CASE WHEN $4 THEN 'staff_member' END,
                    CASE WHEN $4 THEN gen_random_uuid() END
             FROM made, (SELECT candidate_record_id FROM candidate_records LIMIT 1) AS record",
        )
        .bind(state)
        .bind(reads)
        .bind(entry)
        .bind(released)
        .bind(Uuid::now_v7())
        .execute(pool)
        .await
        .expect("the examination and its entry");
    }
    let examinations: Vec<String> = sqlx::query_scalar::<_, Uuid>(
        "SELECT examination_id FROM examinations ORDER BY examination_id OFFSET 1",
    )
    .fetch_all(pool)
    .await
    .expect("the examinations")
    .into_iter()
    .map(|id| ExaminationId::from(id).to_string())
    .collect();
    // A response to mark comes from an attempt in a kernel, which this suite runs without.
    sqlx::query(
        "INSERT INTO responses
             (organization_id, response_id, examination_id, entry_id, attempt_id, item_key,
              item_title, outcomes, state)
         SELECT organization_id, gen_random_uuid(), examination_id, entry_id, 'att_' || response,
                'ESSAY', 'Red planet, essay', '{SCORE}',
                CASE WHEN response = 1 THEN 'settled' ELSE 'awaiting_second' END
         FROM entries, generate_series(1, 3) AS response WHERE state = 'admitted'",
    )
    .execute(pool)
    .await
    .expect("the responses");
    let listed = async |session: &str, query: &str| -> Value {
        let path = format!("/v1/examinations?{query}");
        instance.get(&path, session).await.json()
    };

    let awaiting = listed(&administrator, "awaiting=true").await;
    let others = listed(&administrator, "awaiting=false&state=closed").await;
    let told = listed(&invigilator, "awaiting=true").await;
    let alone: Value = instance
        .get(
            &format!("/v1/examinations/{}", examinations[2]),
            &administrator,
        )
        .await
        .json();

    assert_eq!(ids(&awaiting), examinations[..3]);
    let counts: Vec<_> = awaiting["data"]
        .as_array()
        .expect("a page")
        .iter()
        .map(|listed| {
            ["entries_waiting", "responses_to_mark", "entries_unreleased"]
                .map(|count| listed[count].as_i64().expect("a count"))
        })
        .collect();
    assert_eq!(counts, [[1, 0, 0], [0, 2, 0], [0, 0, 1]]);
    assert_eq!(ids(&others), examinations[3..]);
    assert_eq!(ids(&told), examinations[..1]);
    assert_eq!(told["data"][0]["entries_waiting"], 1);
    assert_eq!(told["data"][0].get("responses_to_mark"), None);
    assert_eq!(told["data"][0].get("entries_unreleased"), None);
    assert_eq!(alone["entries"], 1);
    assert_eq!(alone["entries_unreleased"], 1);
}

/// platform/examinations#Published examination
#[tokio::test]
async fn a_published_examination_is_not_deleted_and_a_draft_is_by_an_invigilator() {
    let (instance, organization, published, _) = published_entries(KERNEL, 1).await;
    let published = published.to_string();
    let administrator = instance
        .staff_session(organization, "dewi@example.org", &[Role::Administrator])
        .await;
    let invigilator = instance
        .staff_session(organization, "rina@example.org", &[Role::Invigilator])
        .await;
    let drafted = draft(&instance, &invigilator).await;
    let delete = async |session: &str, examination: &str| {
        instance
            .delete(&format!("/v1/examinations/{examination}"), session)
            .await
    };

    let refused = delete(&administrator, &published).await;
    let deleted = delete(&invigilator, &drafted).await;

    assert_eq!(conflict(&refused), "examination_published");
    assert_eq!(
        read(&instance, &administrator, &published).await["state"],
        "published"
    );
    assert_eq!(deleted.status(), StatusCode::NO_CONTENT);
    assert_eq!(
        delete(&invigilator, &drafted).await.status(),
        StatusCode::NOT_FOUND
    );
    let deletions: Vec<_> = audit_trail(&instance)
        .await
        .into_iter()
        .filter(|(_, action, _)| action == "examination.delete")
        .collect();
    assert_eq!(
        deletions,
        [(
            "staff_member".to_owned(),
            "examination.delete".to_owned(),
            drafted
        )]
    );
}

/// platform/examinations#Reports counted before the deletion
#[tokio::test]
async fn a_closed_examination_says_how_many_score_reports_its_deletion_erases() {
    let (instance, organization, examination, entries) = published_entries(KERNEL, 3).await;
    let administrator = instance
        .staff_session(organization, "dewi@example.org", &[Role::Administrator])
        .await;
    let invigilator = instance
        .staff_session(organization, "rina@example.org", &[Role::Invigilator])
        .await;
    let (mut transaction, _) = transaction_of_the_organization(&instance).await;
    let now = OffsetDateTime::now_utc();
    let key = keys::insert(&mut transaction, &sealing_key(), organization, now)
        .await
        .expect("a report key");
    // Reports follow the results of a kernel, which this suite runs without:
    // one of each entry, and one of the first withdrawn before.
    sqlx::query(
        "INSERT INTO score_reports
             (organization_id, report_number, entry_id, attempt_id, held, statement,
              report_key_id, issued_at, withdrawn_at)
         SELECT organization_id, lpad(row_number() OVER ()::text, 16, '0'), entry_id,
                'att_' || entry_id, held, held::text,
                CASE WHEN held IS NOT NULL THEN $1 END, now(),
                CASE WHEN held IS NULL THEN now() END
         FROM entries, (VALUES ('{}'::jsonb), (NULL)) AS report (held)
         WHERE held IS NOT NULL OR entry_id = $2",
    )
    .bind(key.id)
    .bind(entries[0].0.uuid())
    .execute(&mut *transaction)
    .await
    .expect("the reports");
    transaction.commit().await.expect("the reports are issued");
    let told = async |session: &str| {
        read(&instance, session, &examination.to_string()).await["score_reports_issued"].clone()
    };
    let set = async |change: &'static str| {
        sqlx::query(change)
            .execute(&instance.database.pool)
            .await
            .expect("the examination changed");
    };

    set("UPDATE examinations SET score_reports = true").await;
    assert_eq!(told(&administrator).await, Value::Null, "while it is open");
    set("UPDATE examinations SET state = 'closed', closed_at = now()").await;
    assert_eq!(told(&administrator).await, 3);
    assert_eq!(told(&invigilator).await, Value::Null);
}

#[tokio::test]
async fn a_draft_states_the_context_of_its_attempts_and_takes_it_back() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let cohort = json!({ "base": { "string": "B2" } });
    let created = create(&instance, &session, &json!({})).await;
    assert_eq!(created.status(), StatusCode::CREATED);
    let mut created: Value = created.json();
    let examination = created["id"].as_str().expect("an identifier").to_owned();
    // A value given is checked against the test's description, which the
    // kernel gives, and this suite runs without one.
    sqlx::query("UPDATE examinations SET context_values = $1")
        .bind(json!({ "COHORT": cohort, "ROOM": { "base": { "integer": 3 } } }).to_string())
        .execute(&instance.database.pool)
        .await
        .expect("the context values");
    created["context_values"] = json!({ "COHORT": cohort, "ROOM": { "base": { "integer": 3 } } });
    let examination = examination.as_str();
    assert_eq!(
        read(&instance, &session, examination).await,
        retrieved(created.clone())
    );

    let without_room = patch(
        &instance,
        &session,
        examination,
        &json!({ "context_values": { "ROOM": null } }),
    )
    .await;
    assert_eq!(
        without_room.json::<Value>()["context_values"],
        json!({ "COHORT": cohort })
    );
    let without = patch(
        &instance,
        &session,
        examination,
        &json!({ "context_values": null }),
    )
    .await;
    assert!(without.json::<Value>().get("context_values").is_none());
    let repeated = patch(
        &instance,
        &session,
        examination,
        &json!({ "context_values": null }),
    )
    .await;
    assert_eq!(repeated.status(), StatusCode::OK);
    assert_eq!(changes_recorded(&instance).await, (2, 2));
}

/// platform/attempt-settings#Context too long
#[tokio::test]
async fn a_context_that_is_no_value_or_too_long_is_refused_naming_it() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let examination = draft(&instance, &session).await;
    for (members, field) in [
        (json!({ "context_values": "B2" }), "/context_values"),
        (
            json!({ "context_values": { "COHORT": "B2" } }),
            "/context_values/COHORT",
        ),
        (
            json!({ "context_values": { "C": { "base": { "string": "a".repeat(65_536) } } } }),
            "/context_values",
        ),
    ] {
        let created = create(&instance, &session, &members).await;
        assert_eq!(invalid_fields(&created), [field]);
        let changed = patch(&instance, &session, &examination, &members).await;
        assert_eq!(invalid_fields(&changed), [field]);
    }
    assert_eq!(changes_recorded(&instance).await, (0, 0));
}

/// The publication commits between the deletion's reading of the draft and
/// its lock.
#[tokio::test]
async fn a_draft_published_while_its_deletion_begins_is_not_deleted() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let examination = draft(&instance, &session).await;
    let pool = &instance.database.pool;
    let mut publication = pool.begin().await.expect("a transaction");
    // A publication whose commit the test holds back, as no request of the API does.
    sqlx::query("UPDATE examinations SET state = 'published', delivery_id = 'dlv_1'")
        .execute(&mut *publication)
        .await
        .expect("the draft is published");
    let path = format!("/v1/examinations/{examination}");

    let (refused, ()) = tokio::join!(instance.delete(&path, &session), async {
        wait_for_locks(pool, 1).await;
        publication.commit().await.expect("the publication commits");
    });

    assert_eq!(refused.status(), StatusCode::CONFLICT, "{}", refused.text());
    assert_eq!(refused.json::<Value>()["code"], "examination_published");
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM examinations")
        .fetch_one(pool)
        .await
        .expect("the examinations");
    assert_eq!(left, 1);
}

/// The kernel, which this suite runs without, is not asked what the test
/// holds for a request that may create no examination.
///
/// platform/access#Scopes
#[tokio::test]
async fn an_examination_that_ranks_is_refused_for_its_scope_before_its_test_is_read() {
    let (instance, session) = signed_in(&[Role::Marker]).await;
    let ranked =
        algebra(&json!({ "rank": { "outcomes": ["SCORE"], "shown_to_candidates": false } }));

    let refused = instance.post("/v1/examinations", &session, &ranked).await;

    assert_eq!(
        refused.status(),
        StatusCode::FORBIDDEN,
        "{}",
        refused.text()
    );
    assert_eq!(refused.json::<Value>()["code"], "missing_scope");
}
