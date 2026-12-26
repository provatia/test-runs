//! What the tool holds of a learning platform, written out for the operator,
//! who answers for its learners: whose the attempt is that a log record names,
//! which candidate to erase, and what a customer who leaves takes along.

use std::io::{self, Write};
use std::num::NonZeroU32;

use provatia_kernel_client::{CandidateId, DeliveryId};
use serde::Serialize;
use sqlx::PgPool;
use thiserror::Error;
use time::OffsetDateTime;

use crate::attempts;
use crate::id::RegistrationId;
use crate::launch::candidate_identifier;
use crate::links;

/// How many links, or attempts, are read and written at a time.
const AT_A_TIME: usize = 1_000;

/// A link, as a line of the export writes it.
#[derive(Serialize)]
struct ExportedLink<'a> {
    deployment_id: &'a str,
    resource_link_id: &'a str,
    delivery: &'a DeliveryId,
    attempt_limit: Option<NonZeroU32>,
    #[serde(with = "time::serde::rfc3339")]
    bound_at: OffsetDateTime,
}

/// An attempt with its learner, as a line of the export writes it.
#[derive(Serialize)]
struct ExportedAttempt<'a> {
    attempt: &'a str,
    candidate: CandidateId,
    subject: &'a str,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    line_items: &'a [String],
}

/// Writes to `output` a JSON object on a line for each link bound of the
/// learning platform `issuer`, registered as `registration_id`, and for each
/// attempt launched last through it or with a line item whose scores go
/// through it.
///
/// # Errors
///
/// Returns a failure of the database, or why `output` takes no more, what was
/// written until then being a part of it.
pub async fn write(
    pool: &PgPool,
    (registration_id, issuer): (RegistrationId, &str),
    output: &mut impl Write,
) -> Result<(), ExportError> {
    write_links(pool, registration_id, output).await?;
    // The identifiers are held, and what belongs to them is read in parts.
    let launched = attempts::list(pool, registration_id).await?;
    for part in launched.chunks(AT_A_TIME) {
        for recorded in attempts::load(pool, registration_id, part).await? {
            let line = ExportedAttempt {
                attempt: &recorded.attempt_id,
                candidate: candidate_identifier(issuer, &recorded.subject),
                subject: &recorded.subject,
                created_at: recorded.created_at,
                line_items: &recorded.line_items,
            };
            write_line(output, &line)?;
        }
    }
    Ok(())
}

/// Writes the lines of the links, a part of them at a time.
async fn write_links(
    pool: &PgPool,
    registration_id: RegistrationId,
    output: &mut impl Write,
) -> Result<(), ExportError> {
    let mut last: Option<(String, String)> = None;
    loop {
        let after = last
            .as_ref()
            .map(|(deployment, link)| (deployment.as_str(), link.as_str()));
        let part = links::list(pool, registration_id, after, AT_A_TIME).await?;
        for link in &part {
            let line = ExportedLink {
                deployment_id: &link.deployment_id,
                resource_link_id: &link.resource_link_id,
                delivery: &link.binding.delivery,
                attempt_limit: link.binding.attempt_limit,
                bound_at: link.bound_at,
            };
            write_line(output, &line)?;
        }
        match part.into_iter().next_back() {
            Some(link) => last = Some((link.deployment_id, link.resource_link_id)),
            None => return Ok(()),
        }
    }
}

/// Writes `line` to `output` as a JSON object on a line.
fn write_line(output: &mut impl Write, line: &impl Serialize) -> io::Result<()> {
    serde_json::to_writer(&mut *output, line)?;
    output.write_all(b"\n")
}

/// An export that ended before all was written.
#[derive(Debug, Error)]
pub enum ExportError {
    /// The database failed.
    #[error("the database failed")]
    Database(#[from] sqlx::Error),
    /// Whoever reads the export takes no more of it.
    #[error("the export cannot be written")]
    Output(#[from] io::Error),
}
