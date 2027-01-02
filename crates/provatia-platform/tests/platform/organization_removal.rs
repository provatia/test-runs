//! The removal of an organisation by the operator's command, with rows in
//! every table that holds an organisation's.

use std::process::Output;

use provatia_platform::id::OrganizationId;
use provatia_service_testing::{output, refuse_limited_deletions, rows_by_table};

use crate::instance::PlatformDatabase;
use crate::support::{KERNEL, publish};

/// Adds a row of each organisation to every table that [`publish`] leaves
/// empty, with values that satisfy the database alone.
pub(crate) const FILLED: &str = "
    INSERT INTO staff_members (organization_id, staff_member_id, email_address, display_name, roles)
        SELECT organization_id, gen_random_uuid(), organization_id || '@example.org', 'Rina Halim', '{administrator}'
        FROM organizations;
    INSERT INTO sign_in_links (organization_id, staff_member_id, kind, secret_digest, expires_at)
        SELECT organization_id, staff_member_id, 'reset', uuid_send(staff_member_id), now() FROM staff_members;
    INSERT INTO staff_sessions (staff_session_id, organization_id, staff_member_id, secret_digest)
        SELECT staff_member_id, organization_id, staff_member_id, uuid_send(staff_member_id) FROM staff_members;
    INSERT INTO sign_in_counts (organization_id, staff_member_id)
        SELECT organization_id, staff_member_id FROM staff_members;
    INSERT INTO platform_credentials (organization_id, platform_credential_id, name, scopes, secret_digest)
        SELECT organization_id, organization_id, 'Registry', '{results:read}', uuid_send(organization_id)
        FROM organizations;
    INSERT INTO unconfirmed_records
            (organization_id, kernel_key, audit_record_id, recorded_at, due_at, actor, actor_id, action, resource)
        SELECT organization_id, 'key', staff_member_id, now(), now(), 'staff_member', staff_member_id, 'group.create', 'grp_1'
        FROM staff_members;
    INSERT INTO kernel_outages (organization_id, ended_at, began_at)
        SELECT organization_id, now(), now() - interval '1 minute' FROM organizations;
    INSERT INTO events (organization_id, type, actor, resource, state)
        SELECT organization_id, 'candidate.created', 'candidate', 'cnd_1', '{}' FROM organizations;
    INSERT INTO candidate_photos (organization_id, candidate_record_id, photo, stored_at, due_at)
        SELECT organization_id, candidate_record_id, '', now(), now() FROM candidate_records;
    INSERT INTO candidate_groups (organization_id, group_id, name)
        SELECT organization_id, organization_id, 'Class 9A' FROM organizations;
    INSERT INTO group_members (organization_id, group_id, candidate_record_id)
        SELECT organization_id, group_id, candidate_record_id
        FROM candidate_groups JOIN candidate_records USING (organization_id);
    INSERT INTO erasures (organization_id, erasure_id, candidate_record_id, candidate, accepted_at)
        SELECT organization_id, candidate_record_id, candidate_record_id, candidate, now() FROM candidate_records;
    INSERT INTO assemblies (organization_id, test_id, version, qti_identifier, assembly, topic_identifiers)
        SELECT organization_id, 'tst_1', 1, 'T1', '{}', '{}' FROM organizations;
    INSERT INTO template_tests (organization_id, test_id, template)
        SELECT organization_id, 'tst_1', 'tka' FROM organizations;
    INSERT INTO question_sets (organization_id, section_id, version, qti_identifier, question_set, item_versions, answer_points)
        SELECT organization_id, 'sec_1', 1, 'S1', '{}', '{1}', '[]' FROM organizations;
    INSERT INTO test_outlines (organization_id, test_id, version, outline)
        SELECT organization_id, 'tst_1', 1, '{}' FROM organizations;
    INSERT INTO previews (organization_id, preview_id, started_at)
        SELECT organization_id, organization_id, now() FROM organizations;
    INSERT INTO content_deletions (organization_id, content_id, qti_identifier, actor, actor_id, asked_at)
        SELECT organization_id, 'itm_1', 'mars', 'staff_member', staff_member_id, now() FROM staff_members;
    INSERT INTO examination_items (organization_id, examination_id, qti_identifier)
        SELECT organization_id, examination_id, 'I1' FROM examinations;
    INSERT INTO staff_assignments (organization_id, staff_member_id, examination_id, room)
        SELECT organization_id, staff_member_id, examination_id, '' FROM staff_members JOIN examinations USING (organization_id);
    INSERT INTO entry_moves
            (organization_id, entry_id, to_entry_id, to_examination_id, to_title, reason, actor, actor_id, moved_at)
        SELECT organization_id, entry_id, entry_id, examination_id, 'Planets', 'Ill', 'staff_member', entry_id, now()
        FROM entries;
    INSERT INTO entry_withdrawals (organization_id, entry_id, event_type, actor, actor_id, occurred_at)
        SELECT organization_id, entry_id, 'entry.withdrawn', 'staff_member', entry_id, now() FROM entries;
    INSERT INTO entry_scores (organization_id, entry_id, outcome, value, given_by, given_at)
        SELECT organization_id, entry_id, 'SKD', '{}', 'stf_1', now() FROM entries;
    INSERT INTO entry_attempts (organization_id, attempt_id, entry_id, started_at)
        SELECT organization_id, 'att_1', entry_id, now() FROM entries;
    INSERT INTO rankings (organization_id, examination_id, ranked)
        SELECT organization_id, examination_id, 1 FROM examinations;
    INSERT INTO entry_ranks (organization_id, entry_id, examination_id, attempt_id, rank, basis)
        SELECT organization_id, entry_id, examination_id, 'att_1', 1, '' FROM entries;
    INSERT INTO final_ranks (organization_id, entry_id, examination_id, rank)
        SELECT organization_id, entry_id, examination_id, 1 FROM entries;
    INSERT INTO right_answers (organization_id, examination_id)
        SELECT organization_id, examination_id FROM examinations;
    INSERT INTO admission_records (organization_id, entry_id, type, actor)
        SELECT organization_id, entry_id, 'entry.waiting', 'candidate' FROM entries;
    INSERT INTO entry_tokens (organization_id, secret_digest, entry_id, standing, expires_at)
        SELECT organization_id, '', entry_id, 'waiting', now() FROM entries;
    INSERT INTO kernel_requests (organization_id, kernel_request_id, examination_id, asked, actor, due_at)
        SELECT organization_id, examination_id, examination_id, 'close', 'assessment_platform', now() FROM examinations;
    INSERT INTO publications (organization_id, publication_id, examination_id, test_id, due_at)
        SELECT organization_id, examination_id, examination_id, test_id, now() FROM examinations;
    INSERT INTO responses
            (organization_id, response_id, examination_id, entry_id, attempt_id, item_key, item_title, outcomes)
        SELECT organization_id, entry_id, examination_id, entry_id, 'att_1', 'I1', 'Essay', '{SCORE}' FROM entries;
    INSERT INTO examination_markers (organization_id, examination_id, marker, marker_id)
        SELECT organization_id, examination_id, 'staff_member', staff_member_id FROM staff_assignments;
    INSERT INTO marks
            (organization_id, mark_id, response_id, examination_id, marked_by, marked_by_id, outcome_values,
             outcome_ranges, marked_at)
        SELECT organization_id, response_id, response_id, examination_id, 'staff_member', response_id, '{}', '{}', now()
        FROM responses;
    INSERT INTO corrections
            (organization_id, correction_id, response_id, corrected_by, corrected_by_id, outcome, value,
             outcome_ranges, reason, corrected_at)
        SELECT organization_id, response_id, response_id, 'staff_member', response_id, 'SCORE', '{}', '{}', 'Misread', now()
        FROM responses;
    INSERT INTO interventions
            (organization_id, intervention_id, entry_id, attempt_id, kind, actor, actor_id, stated_reason, kernel_key, asked_at)
        SELECT organization_id, entry_id, entry_id, 'att_1', 'termination', 'staff_member', entry_id, 'Telephone', 'key', now()
        FROM entries;
    INSERT INTO incidents
            (organization_id, incident_id, examination_id, entry_id, text, recorder, recorder_id, occurred_at, recorded_at)
        SELECT organization_id, entry_id, examination_id, entry_id, 'Talking', 'staff_member', entry_id, now(), now()
        FROM entries;
    INSERT INTO entry_breaks (organization_id, entry_id, attempt_id, started_at, ended_at, ended_by)
        SELECT organization_id, entry_id, 'att_1', now(), now(), 'candidate' FROM entries;
    INSERT INTO start_codes (organization_id, examination_id, sealed_secret, released_at)
        SELECT organization_id, examination_id, '', now() FROM examinations;
    INSERT INTO quit_passwords (organization_id, examination_id, sealed_password)
        SELECT organization_id, examination_id, '' FROM examinations;
    INSERT INTO report_signatures (organization_id, examination_id, staff_member_id, signer_name, signed_at, digest)
        SELECT organization_id, examination_id, staff_member_id, 'Rina Halim', now(), sha256('') FROM staff_assignments;
    INSERT INTO examination_deletions (organization_id, examination_id, expired, actor, actor_id)
        SELECT organization_id, examination_id, false, 'staff_member', staff_member_id FROM staff_assignments;
    INSERT INTO kernel_positions (organization_id, position) SELECT organization_id, '1' FROM organizations;
    INSERT INTO idempotency_keys (organization_id, key, request_hash) SELECT organization_id, 'key', '' FROM organizations;
    INSERT INTO cohort_computations (organization_id, examination_id)
        SELECT organization_id, examination_id FROM examinations;
    INSERT INTO cohort_scales (organization_id, examination_id, computed_at, scale)
        SELECT organization_id, examination_id, now(), '[]' FROM examinations;
    INSERT INTO report_keys (organization_id, report_key_id, private_key, public_key, created_at)
        SELECT organization_id, organization_id, '', sha256(''), now() FROM organizations;
    INSERT INTO score_reports
            (organization_id, report_number, entry_id, attempt_id, held, statement, report_key_id, issued_at)
        SELECT organization_id, upper(right(replace(entry_id::text, '-', ''), 16)), entry_id, 'att_1', '{}', '', report_key_id, now()
        FROM entries JOIN report_keys USING (organization_id);
    INSERT INTO due_reports (organization_id, entry_id) SELECT organization_id, entry_id FROM entries;
    INSERT INTO rescorings
            (organization_id, rescoring_id, examination_id, content_id, version, reason, actor, actor_id, kernel_key, asked_at)
        SELECT organization_id, examination_id, examination_id, 'itm_1', 2, 'Wrong key', 'staff_member', examination_id, 'key', now()
        FROM examinations;
    INSERT INTO rescoring_comparisons (organization_id, examination_id, held_for)
        SELECT organization_id, examination_id, '{}' FROM examinations;
    INSERT INTO results_before_rescoring (organization_id, examination_id, attempt_id, entry_id, awaited_score, counted)
        SELECT organization_id, examination_id, 'att_1', entry_id, false, true FROM entries;
    INSERT INTO rescoring_changes (organization_id, examination_id, position, attempt_id, entry_id)
        SELECT organization_id, examination_id, 1, 'att_1', entry_id FROM entries;";

/// Runs `organization remove` for `organization` on `database`, with
/// `options`.
fn remove(database: &PlatformDatabase, organization: OrganizationId, options: &[&str]) -> Output {
    output(
        database
            .command(env!("CARGO_BIN_EXE_provatia-platform"), KERNEL)
            .args(["organization", "remove", "--organization"])
            .arg(organization.to_string())
            .args(options),
    )
    .expect("the assessment platform runs and exits")
}

/// How many rows of `organization` each table of `database` holds that names
/// an organisation.
async fn rows_of(database: &PlatformDatabase, organization: OrganizationId) -> Vec<(String, i64)> {
    let owner = organization.uuid().to_string();
    rows_by_table(&database.pool, "organization_id", &owner).await
}

/// Those of `rows` that `kept` holds for.
fn tables(rows: &[(String, i64)], kept: impl Fn(i64) -> bool) -> Vec<&str> {
    let kept = rows.iter().filter(|(_, count)| kept(*count));
    kept.map(|(table, _)| table.as_str()).collect()
}

/// platform/organisations#Organisation with a published examination
#[tokio::test]
async fn an_organization_with_a_published_examination_is_not_removed() {
    let database = PlatformDatabase::create().await;
    let (organization, examination, _) = publish(&database, 1).await;
    let before = rows_of(&database, organization).await;

    let refused = remove(&database, organization, &[]);

    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert_eq!(refused.status.code(), Some(2), "{stderr}");
    let named = format!("the organisation's examinations {examination} are published");
    assert!(stderr.contains(&named), "{stderr}");
    assert_eq!(rows_of(&database, organization).await, before);
}

/// platform/organisations#Organisation removed
/// platform/organisations#Large organisation removed
///
/// A table that a migration adds fails this by its name until [`FILLED`]
/// fills it, and from then on if the removal leaves a row there. Nothing of an
/// organisation is kept here on purpose: what stays of its tenant is the
/// kernel's.
#[tokio::test]
async fn a_removed_organization_leaves_no_row_in_any_table_and_another_every_one() {
    let database = PlatformDatabase::create().await;
    let (removed, ..) = publish(&database, 1).await;
    let (other, ..) = publish(&database, 1).await;
    sqlx::raw_sql(FILLED)
        .execute(&database.pool)
        .await
        .expect("a row of each organisation in every table");
    for organization in [removed, other] {
        let rows = rows_of(&database, organization).await;
        assert_eq!(tables(&rows, |count| count == 0), Vec::<&str>::new());
    }
    let others = rows_of(&database, other).await;
    refuse_limited_deletions(&database.pool, "organizations").await;

    let removal = remove(&database, removed, &["--even-if-published"]);

    assert!(removal.status.success(), "{removal:?}");
    let left = rows_of(&database, removed).await;
    assert_eq!(tables(&left, |count| count > 0), Vec::<&str>::new());
    assert_eq!(rows_of(&database, other).await, others);
}
