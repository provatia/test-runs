//! The template of each test that was made from one. The module owns the
//! table `template_tests`.

use std::collections::HashMap;

use provatia_kernel_client::ResourceId;
use sqlx::PgConnection;

use super::TemplateId;
use crate::cohort_scoring::settings::CohortScore;
use crate::content::outlines::TestVersion;
use crate::id::{OrganizationId, TestId};

/// Stores that `test`, of the organisation `organization`, which
/// `transaction` acts for, was made from `template`.
///
/// # Errors
///
/// Returns the database's error.
pub(super) async fn insert(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    test: TestId,
    template: &TemplateId,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO template_tests (organization_id, test_id, template) VALUES ($1, $2, $3)",
    )
    .bind(organization.uuid())
    .bind(test.to_string())
    .bind(template)
    .execute(transaction)
    .await?;
    Ok(())
}

/// The identifier of the template that each of `tests`, of the organisation
/// `transaction` acts for, was made from, by the test; those made otherwise
/// are missing.
///
/// # Errors
///
/// Returns the database's error.
pub(in crate::content) async fn templates(
    transaction: &mut PgConnection,
    tests: &[TestVersion],
) -> Result<HashMap<String, TemplateId>, sqlx::Error> {
    let tests: Vec<&str> = tests.iter().map(|(test, _)| test.as_str()).collect();
    let templates: Vec<(String, TemplateId)> =
        sqlx::query_as("SELECT test_id, template FROM template_tests WHERE test_id = ANY ($1)")
            .bind(tests)
            .fetch_all(transaction)
            .await?;
    Ok(templates.into_iter().collect())
}

/// The cohort scores stated by the template that `test`, of the organisation
/// `transaction` acts for, was made from; none for a test made otherwise, or
/// from a template that the release does not have.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn cohort_scores(
    transaction: &mut PgConnection,
    test: TestId,
) -> Result<&'static [CohortScore], sqlx::Error> {
    let template: Option<TemplateId> =
        sqlx::query_scalar("SELECT template FROM template_tests WHERE test_id = $1")
            .bind(test.to_string())
            .fetch_optional(transaction)
            .await?;
    let template = template.and_then(|template| super::named(template.as_str()));
    Ok(template.map_or(&[], |template| &template.cohort_scores))
}

/// Forgets the template of `test`, which the kernel no longer holds.
///
/// # Errors
///
/// Returns the database's error.
pub(in crate::content) async fn delete(
    transaction: &mut PgConnection,
    test: &ResourceId,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM template_tests WHERE test_id = $1")
        .bind(test.as_str())
        .execute(transaction)
        .await?;
    Ok(())
}
