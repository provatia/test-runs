//! The audit records written with the changes they describe.

use reqwest::StatusCode;

use crate::instance::Instance;
use crate::support::{KERNEL, audit_trail, invitation, staff_member_id};

#[tokio::test]
async fn setting_a_password_leaves_its_audit_record() {
    let instance = Instance::start(KERNEL).await;
    let secret = invitation(&instance, "ani@example.org").await;
    let answer = instance
        .set_password(&secret, "lima belas huruf saja")
        .await;
    assert_eq!(answer.status(), StatusCode::NO_CONTENT);

    let ani = staff_member_id(&instance, "ani@example.org").await;
    let trail = audit_trail(&instance).await;
    assert_eq!(
        trail.last(),
        Some(&(
            "staff_member".to_owned(),
            "staff.set_password".to_owned(),
            ani.clone()
        ))
    );
    assert!(
        trail.contains(&("operator".to_owned(), "staff.create".to_owned(), ani)),
        "{trail:?}"
    );
}

/// platform/audit#Failure while recording
#[tokio::test]
async fn a_change_whose_audit_record_cannot_be_written_fails_and_changes_nothing() {
    let instance = Instance::start(KERNEL).await;
    let secret = invitation(&instance, "ani@example.org").await;
    let before = audit_trail(&instance).await;

    instance
        .database
        .fail_commits_writing("audit_records")
        .await;
    let answer = instance
        .set_password(&secret, "lima belas huruf saja")
        .await;
    instance
        .database
        .allow_commits_writing("audit_records")
        .await;

    assert_eq!(answer.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let hash: Option<String> = sqlx::query_scalar(
        "SELECT password_hash FROM staff_members WHERE email_address = 'ani@example.org'",
    )
    .fetch_one(&instance.database.pool)
    .await
    .expect("the staff member");
    assert!(hash.is_none(), "the password is not set");
    assert_eq!(audit_trail(&instance).await, before);
}
