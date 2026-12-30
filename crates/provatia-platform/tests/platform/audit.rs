//! The audit trail: a change that is made with its record or not at all; the
//! list, in the order it was recorded and limited to an actor, an action, a
//! resource, and a range of time; the records of sign-ins, of refusals for a
//! missing scope, and of who read a question; and no operation or role that
//! changes or deletes a record.

use provatia_platform::access::Role;
use provatia_platform::id::ExaminationId;
use provatia_service_testing::http_client;
use reqwest::StatusCode;
use serde_json::{Value, json};
use tokio::task::JoinSet;
use uuid::Uuid;

use crate::instance::{Instance, PASSWORD, SendChecked};
use crate::question_changes::{Author, MISSING};
use crate::support::{
    KERNEL, audit_trail, description, enrolled_administrator, identifier, invitation, passage,
    question, staff_member_id, stored_hash,
};

/// The sign-ins a test of a refusal sends at once.
const CONCURRENT_SIGN_INS: usize = 25;

/// The records the audit trail of `instance` lists for the query `query`,
/// read with the staff session `session`.
async fn trail(instance: &Instance, session: &str, query: &str) -> Vec<Value> {
    let page: Value = instance
        .get(&format!("/v1/audit-records{query}"), session)
        .await
        .json();
    page["data"].as_array().expect("a page").clone()
}

/// Creates the candidate record of the reference `reference` with the
/// staff session `session`, and returns its identifier.
async fn create_record(instance: &Instance, session: &str, reference: &str) -> String {
    let created: Value = instance
        .post(
            "/v1/candidate-records",
            session,
            &json!({ "name": "Budi Santoso", "reference": reference }),
        )
        .await
        .json();
    created["id"].as_str().expect("an identifier").to_owned()
}

/// The `recorded_at` of the record of `resource` among `records`.
fn recorded_at<'a>(records: &'a [Value], resource: &str) -> &'a str {
    records
        .iter()
        .find(|record| record["resource"] == resource)
        .and_then(|record| record["recorded_at"].as_str())
        .expect("the record of the resource")
}

/// The records of `action` in the audit trail of the database of
/// `instance`, as actor and resource.
pub(crate) async fn records_of(instance: &Instance, action: &str) -> Vec<(String, String)> {
    audit_trail(instance)
        .await
        .into_iter()
        .filter(|(_, recorded, _)| recorded == action)
        .map(|(actor, _, resource)| (actor, resource))
        .collect()
}

/// Makes the records of `action` in the audit trail of `instance` `minutes`
/// older.
async fn make_older(instance: &Instance, action: &str, minutes: u32) {
    let pool = &instance.database.pool;
    let records: Vec<Uuid> = sqlx::query_scalar(
        "SELECT audit_record_id FROM audit_records WHERE action = $1 ORDER BY audit_record_id",
    )
    .bind(action)
    .fetch_all(pool)
    .await
    .expect("the audit trail");
    for record in records {
        // A UUIDv7 begins with its time in milliseconds, of 48 bits.
        let older = record.as_u128() - ((u128::from(minutes) * 60_000) << 80);
        sqlx::query("UPDATE audit_records SET audit_record_id = $1 WHERE audit_record_id = $2")
            .bind(Uuid::from_u128(older))
            .bind(record)
            .execute(pool)
            .await
            .expect("an older record");
    }
}

/// platform/audit#Failure while recording
#[tokio::test]
async fn a_change_is_made_with_its_audit_record_or_not_at_all() {
    let instance = Instance::start(KERNEL).await;
    let database = &instance.database;
    let secret = invitation(&instance, "ani@example.org").await;
    let before = audit_trail(&instance).await;

    database.fail_commits_writing("audit_records").await;
    let failed = instance.set_password(&secret, PASSWORD).await;
    database.allow_commits_writing("audit_records").await;

    assert_eq!(failed.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(stored_hash(&instance, "ani@example.org").await, None);
    assert_eq!(audit_trail(&instance).await, before);

    let set = instance.set_password(&secret, PASSWORD).await;
    assert_eq!(set.status(), StatusCode::NO_CONTENT);
    let ani = staff_member_id(&instance, "ani@example.org").await;
    let record = |actor: &str, action: &str| (actor.to_owned(), action.to_owned(), ani.clone());
    let trail = audit_trail(&instance).await;
    assert_eq!(
        trail[trail.len() - 2..],
        [
            record("operator", "staff.create"),
            record("staff_member", "staff.set_password"),
        ]
    );
}

/// platform/audit#Actions of one staff member on one day
#[tokio::test]
async fn the_records_of_one_actor_within_a_range_are_listed_earliest_first() {
    let instance = Instance::start(KERNEL).await;
    let organization = instance.database.store_organization("Northfield").await;
    let rina_session = instance
        .staff_session(organization, "rina@example.org", &[Role::Administrator])
        .await;
    let ani_session = instance
        .staff_session(organization, "ani@example.org", &[Role::Invigilator])
        .await;
    let rina = staff_member_id(&instance, "rina@example.org").await;
    let first = create_record(&instance, &rina_session, "2027-0001").await;
    create_record(&instance, &ani_session, "2027-0002").await;
    let third = create_record(&instance, &rina_session, "2027-0003").await;
    let fourth = create_record(&instance, &rina_session, "2027-0004").await;
    let every = trail(&instance, &rina_session, "").await;

    let of_rina = trail(&instance, &rina_session, &format!("?actor={rina}")).await;
    let within = trail(
        &instance,
        &rina_session,
        &format!(
            "?actor={rina}&from={}&to={}",
            recorded_at(&every, &third),
            recorded_at(&every, &fourth)
        ),
    )
    .await;

    let resources = |records: &[Value]| -> Vec<String> {
        records
            .iter()
            .map(|record| record["resource"].as_str().expect("a resource").to_owned())
            .collect()
    };
    assert!(
        of_rina
            .iter()
            .all(|record| record["actor"] == rina.as_str())
    );
    let created: Vec<String> = resources(&of_rina)
        .into_iter()
        .filter(|resource| resource.starts_with("cnd_"))
        .collect();
    assert_eq!(created, [first, third.clone(), fourth]);
    assert_eq!(resources(&within), [third]);
}

#[tokio::test]
async fn the_trail_is_limited_to_an_action_a_resource_and_the_operator() {
    let instance = Instance::start(KERNEL).await;
    let organization = instance.database.store_organization("Northfield").await;
    let session = instance
        .staff_session(organization, "rina@example.org", &[Role::Administrator])
        .await;
    let rina = staff_member_id(&instance, "rina@example.org").await;
    let record = create_record(&instance, &session, "2027-0001").await;

    let of_action = trail(&instance, &session, "?action=candidate.create").await;
    let of_resource = trail(&instance, &session, &format!("?resource={record}")).await;
    let of_operator = trail(&instance, &session, "?actor=operator").await;

    assert_eq!(of_action.len(), 1);
    assert_eq!(of_action[0]["actor"], rina.as_str());
    assert_eq!(of_resource, of_action);
    assert!(
        of_operator
            .iter()
            .all(|record| record["actor"] == "operator")
    );
    assert!(
        of_operator
            .iter()
            .any(|record| record["action"] == "staff.create" && record["resource"] == rina.as_str()),
        "{of_operator:?}"
    );
}

#[tokio::test]
async fn an_actor_or_a_time_that_names_none_is_refused_naming_it() {
    let instance = Instance::start(KERNEL).await;
    let organization = instance.database.store_organization("Northfield").await;
    let session = instance
        .staff_session(organization, "rina@example.org", &[Role::Administrator])
        .await;

    let refused = instance
        .get("/v1/audit-records?actor=rina&from=yesterday", &session)
        .await;

    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let fields: Vec<Value> = refused.json::<Value>()["errors"]
        .as_array()
        .expect("the errors")
        .iter()
        .map(|error| error["field"].clone())
        .collect();
    assert_eq!(fields, [json!("actor"), json!("from")]);
}

/// platform/audit#Failed sign-in
#[tokio::test]
async fn a_failed_and_a_successful_sign_in_are_recorded_naming_the_staff_member() {
    let instance = Instance::start(KERNEL).await;
    let enrolled = enrolled_administrator(&instance, "ani@example.org").await;
    let ani = staff_member_id(&instance, "ani@example.org").await;

    let failed = instance
        .sign_in(
            "ani@example.org",
            "not the password of ani",
            &enrolled.code(0),
        )
        .await;
    let unknown = instance
        .sign_in("nobody@example.org", PASSWORD, &enrolled.code(0))
        .await;
    instance.signed_in(&enrolled).await;

    assert_eq!(failed.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(unknown.status(), StatusCode::UNAUTHORIZED);
    let named = ("staff_member".to_owned(), ani);
    // The enrolment signed them in first.
    assert_eq!(
        records_of(&instance, "staff.sign_in").await,
        [named.clone(), named.clone()]
    );
    assert_eq!(records_of(&instance, "staff.sign_in_failed").await, [named]);
}

/// platform/audit#Sign-ins during a refusal
#[tokio::test]
async fn sign_ins_during_a_refusal_leave_one_record_for_each_period() {
    let instance = Instance::start(KERNEL).await;
    let enrolled = enrolled_administrator(&instance, "ani@example.org").await;
    let fail = || async {
        let failed = instance
            .sign_in(
                "ani@example.org",
                "not the password of ani",
                &enrolled.code(0),
            )
            .await;
        assert_eq!(failed.status(), StatusCode::UNAUTHORIZED);
    };
    for _ in 0..10 {
        fail().await;
    }

    let url = instance.url().join("/v1/sign-in").expect("a path");
    let wrong = json!({
        "email_address": "ani@example.org",
        "password": "not the password of ani",
        "code": enrolled.code(0),
    });
    for _ in 0..(500 / CONCURRENT_SIGN_INS) {
        let mut burst = JoinSet::new();
        for _ in 0..CONCURRENT_SIGN_INS {
            let (url, wrong) = (url.clone(), wrong.clone());
            burst.spawn(async move {
                http_client()
                    .post(url)
                    .json(&wrong)
                    .send_checked()
                    .await
                    .status()
            });
        }
        assert_eq!(
            burst.join_all().await,
            [StatusCode::UNAUTHORIZED; CONCURRENT_SIGN_INS]
        );
    }
    let first_period = records_of(&instance, "staff.sign_in_refused").await;
    // Sign-ins are refused for 15 minutes, longer than a test may wait.
    sqlx::query("UPDATE sign_in_counts SET sign_ins_refused_until = now() - interval '1 second'")
        .execute(&instance.database.pool)
        .await
        .expect("the 15 minutes pass");
    for _ in 0..11 {
        fail().await;
    }

    assert_eq!(first_period.len(), 1);
    assert_eq!(
        records_of(&instance, "staff.sign_in_refused").await.len(),
        2,
        "the next period's first refused sign-in is recorded"
    );
}

/// platform/audit#Refused for a missing scope
#[tokio::test]
async fn refusals_for_a_missing_scope_are_recorded_once_an_hour_for_each_actor_and_scope() {
    let instance = Instance::start(KERNEL).await;
    let organization = instance.database.store_organization("Northfield").await;
    let session_of = async |email_address: &str, role: Role| {
        instance
            .staff_session(organization, email_address, &[role])
            .await
    };
    let ani_session = session_of("ani@example.org", Role::Marker).await;
    let budi_session = session_of("budi@example.org", Role::Marker).await;
    let rina_session = session_of("rina@example.org", Role::Administrator).await;
    let results = format!("/v1/examinations/{}/results", ExaminationId::generate());

    for (session, path, minutes_until_the_next) in [
        (&ani_session, results.as_str(), 20),
        (&ani_session, &results, 0),
        (&ani_session, "/v1/candidate-records", 0),
        (&budi_session, &results, 100),
        (&ani_session, &results, 0),
    ] {
        let refused = instance.get(path, session).await;
        assert_eq!(refused.status(), StatusCode::FORBIDDEN, "{path}");
        make_older(&instance, "access.refused", minutes_until_the_next).await;
    }

    let recorded: Vec<Value> = trail(&instance, &rina_session, "?action=access.refused")
        .await
        .iter()
        .map(|record| json!([record["actor"], record["resource"]]))
        .collect();
    let ani = staff_member_id(&instance, "ani@example.org").await;
    let budi = staff_member_id(&instance, "budi@example.org").await;
    assert_eq!(
        recorded,
        [
            json!([ani, "results:read"]),
            json!([ani, "candidates:read"]),
            json!([budi, "results:read"]),
            json!([ani, "results:read"]),
        ]
    );
}

#[tokio::test]
async fn no_operation_or_role_changes_or_deletes_an_audit_record() {
    let description = description();
    let mut audit_operations = Vec::new();
    for (path, item) in description["paths"]
        .as_object()
        .expect("the description has paths")
    {
        for (method, operation) in item.as_object().expect("a path item") {
            let tags = operation["tags"].as_array().into_iter().flatten();
            if tags.into_iter().any(|tag| tag == "audit") {
                audit_operations.push(format!("{method} {path}"));
            }
        }
    }
    assert_eq!(audit_operations, ["get /v1/audit-records"]);
    let instance = Instance::start(KERNEL).await;
    let granted: Vec<(String, String)> = sqlx::query_as(
        "SELECT grantee::text, privilege_type::text FROM information_schema.role_table_grants
         WHERE table_name = 'audit_records' AND grantee::text LIKE 'provatia_platform_%'
         UNION
         SELECT grantee::text, privilege_type::text FROM information_schema.role_column_grants
         WHERE table_name = 'audit_records' AND grantee::text LIKE 'provatia_platform_%'
         ORDER BY grantee, privilege_type",
    )
    .fetch_all(&instance.database.pool)
    .await
    .expect("the grants");
    assert_eq!(
        granted,
        [
            (
                "provatia_platform_organization".to_owned(),
                "INSERT".to_owned()
            ),
            (
                "provatia_platform_organization".to_owned(),
                "SELECT".to_owned()
            ),
        ]
    );
}

impl Author {
    /// The status of the answer to a GET of `path`, whose records are then
    /// `minutes` older.
    async fn reads(&self, path: &str, minutes: u32) -> StatusCode {
        let answer = self.instance.get(path, &self.session).await;
        make_older(&self.instance, "content.read", minutes).await;
        answer.status()
    }
}

/// The page of a question asks for the question and for its document.
///
/// platform/audit#Question opened
#[tokio::test]
async fn a_question_opened_again_within_an_hour_is_recorded_once_and_later_again() {
    const ITEM: &str = "itm_00000000000000000000000001";
    const STIMULUS: &str = "stm_00000000000000000000000001";
    let author = Author::new().await;
    author.hold(question().document(&identifier("items")));
    let opened = [
        format!("/v1/questions/{ITEM}?version=3"),
        format!("/v1/content/{ITEM}/versions/3"),
    ];

    for (minutes, records) in [(20, 1), (100, 1), (0, 2)] {
        assert_eq!(author.reads(&opened[0], 0).await, StatusCode::OK);
        assert_eq!(author.reads(&opened[1], minutes).await, StatusCode::OK);
        let recorded = records_of(&author.instance, "content.read").await;
        let one = ("staff_member".to_owned(), format!("{ITEM}/versions/3"));
        assert_eq!(recorded, vec![one; records]);
    }

    author.hold(passage().document(&identifier("stimuli")));
    for path in [
        format!("/v1/passages/{STIMULUS}?version=1"),
        format!("/v1/content/{STIMULUS}/versions/2"),
        format!("/v1/content/{ITEM}/versions/2"),
    ] {
        assert_eq!(author.reads(&path, 0).await, StatusCode::OK, "{path}");
    }
    let versions: Vec<String> = records_of(&author.instance, "content.read")
        .await
        .into_iter()
        .map(|(_, version)| version)
        .collect();
    let read = [
        format!("{ITEM}/versions/3"),
        format!("{STIMULUS}/versions/1"),
        format!("{STIMULUS}/versions/2"),
        format!("{ITEM}/versions/2"),
    ];
    assert_eq!(versions[1..], read);
}

/// platform/audit#Titles listed
#[tokio::test]
async fn titles_a_test_and_a_version_that_is_not_there_leave_no_record_of_a_question() {
    let author = Author::new().await;
    // The document of whatever is asked for, the test's too.
    author.hold(question().document(&identifier("items")));
    for (path, status) in [
        ("/v1/content".to_owned(), StatusCode::OK),
        (
            "/v1/content/itm_00000000000000000000000001/versions/1/description".to_owned(),
            StatusCode::OK,
        ),
        (
            "/v1/content/tst_00000000000000000000000001/versions/1".to_owned(),
            StatusCode::OK,
        ),
        (
            format!("/v1/content/itm_00000000000000000000000001/versions/{MISSING}"),
            StatusCode::NOT_FOUND,
        ),
        (
            format!("/v1/questions/itm_00000000000000000000000001?version={MISSING}"),
            StatusCode::NOT_FOUND,
        ),
    ] {
        assert_eq!(author.reads(&path, 0).await, status, "{path}");
    }
    assert_eq!(records_of(&author.instance, "content.read").await, []);
}
