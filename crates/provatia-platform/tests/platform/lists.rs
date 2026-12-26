//! The lists of what the platform itself holds, read a page at a time.

use provatia_platform::access::Role;
use reqwest::Method;
use serde_json::Value;

use crate::instance::SendChecked;
use crate::support::{KERNEL, published_entries};

/// A second examination, group, platform credential, and session of the
/// staff member, a response to mark in each examination, and two audit
/// records.
const TWO_OF_EACH: &str = "
    INSERT INTO examinations SELECT (jsonb_populate_record(examinations,
        '{ \"examination_id\": \"00000000-0000-0000-0000-000000000008\", \"delivery_id\": \"dlv_8\" }')).*
        FROM examinations;
    INSERT INTO responses (organization_id, response_id, examination_id, entry_id, attempt_id,
                           item_key, item_title, outcomes)
        SELECT organization_id, gen_random_uuid(), examinations.examination_id, entry_id,
               'att_' || examinations.examination_id, 'ESSAY', 'Red planet, essay', '{SCORE}'
        FROM entries JOIN examinations USING (organization_id) WHERE number = 1;
    INSERT INTO candidate_groups (organization_id, group_id, name)
        SELECT organization_id, gen_random_uuid(), name
        FROM organizations, unnest(ARRAY['Year 11', 'Year 12']) AS name;
    INSERT INTO platform_credentials (organization_id, platform_credential_id, name, scopes,
                                      secret_digest)
        SELECT organization_id, gen_random_uuid(), name, '{events:read}', name::bytea
        FROM organizations, unnest(ARRAY['Registration', 'Archive']) AS name;
    INSERT INTO staff_sessions (staff_session_id, organization_id, staff_member_id, secret_digest)
        SELECT gen_random_uuid(), organization_id, staff_member_id, 'another'
        FROM staff_members WHERE email_address = 'rina@example.org';
    INSERT INTO audit_records (organization_id, audit_record_id, recorded_at, actor, action,
                               resource)
        SELECT organization_id, gen_random_uuid(), now(), 'operator', action, 'none'
        FROM organizations, unnest(ARRAY['staff_member.create', 'staff_member.reset']) AS action;";

/// services/api-conventions#Iterating to the end
#[tokio::test]
async fn each_list_goes_on_from_its_cursor_to_its_end() {
    let (instance, organization, examination, _) = published_entries(KERNEL, 2).await;
    let session = instance
        .staff_session(organization, "rina@example.org", &Role::ALL)
        .await;
    instance
        .invite(organization, "budi@example.org", &[Role::Marker])
        .await;
    sqlx::raw_sql(TWO_OF_EACH)
        .execute(&instance.database.pool)
        .await
        .expect("two of each");
    let read = async |path: &str| {
        let answer = instance.with_session(Method::GET, path, &session);
        answer.send_checked().await.json::<Value>()
    };

    for list in [
        "/v1/audit-records",
        "/v1/candidate-records",
        "/v1/examinations-to-mark",
        "/v1/groups",
        "/v1/me/staff-sessions",
        "/v1/platform-credentials",
        "/v1/staff-members",
        &format!("/v1/examinations/{examination}/observation"),
    ] {
        let held = |page: &Value| page["data"].as_array().expect("a page").clone();
        let whole = held(&read(list).await);

        let mut paged = Vec::new();
        let mut path = format!("{list}?limit=1");
        loop {
            let page = read(&path).await;
            paged.extend(held(&page));
            let Some(cursor) = page["next_cursor"].as_str() else {
                break;
            };
            path = format!("{list}?limit=1&cursor={cursor}");
        }

        assert!(whole.len() > 1, "{list} has two entries: {whole:?}");
        assert_eq!(paged, whole, "{list}");
    }
}
