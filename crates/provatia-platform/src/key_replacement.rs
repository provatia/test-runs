//! Sealing each stored secret again under the first of two keys, while
//! instances that read both serve, and going on under a key without one that
//! is lost.

use provatia_service::key_replacement::{self, BATCH, Pass, Replaced};
use provatia_service::sealing::{SealingKey, SealingKeys};
use provatia_service::secret_key;
use sqlx::{AssertSqlSafe, PgPool};
use uuid::Uuid;

use crate::admission::start_codes;
use crate::candidates::photos;
use crate::database::organization_transaction;
use crate::examinations::{access_codes, entries};
use crate::id::{EntryId, OrganizationId};
use crate::organizations;
use crate::records::{self, Actor, AuditRecord};
use crate::safe_exam_browser::quit_passwords;
use crate::score_reports::keys;
use crate::staff::totp;

/// The secrets a column of a table holds, each in a row of its
/// organisation that a UUID names.
struct Secrets {
    table: &'static str,
    /// The column of the UUID, the rest of the table's primary key.
    row: &'static str,
    column: &'static str,
    /// The context the secret of a row is sealed for.
    context: fn(OrganizationId, Uuid) -> Vec<u8>,
    /// Where the secret's keyed digest is stored, if it is.
    digest: Option<Digest>,
}

/// The column of a keyed digest, and the digest.
type Digest = (&'static str, fn(&SealingKey, &[u8]) -> [u8; 32]);

/// Every secret the assessment platform reads back.
const STORED: [Secrets; 8] = [
    Secrets {
        table: "organizations",
        row: "organization_id",
        column: "api_credential",
        context: |organization, _| organizations::api_credential_context(organization),
        digest: None,
    },
    Secrets {
        table: "staff_members",
        row: "staff_member_id",
        column: "totp_secret",
        context: |organization, row| totp::sealing_context(organization, row.into()),
        digest: None,
    },
    Secrets {
        table: "sign_in_links",
        row: "staff_member_id",
        column: "totp_secret",
        context: |organization, row| totp::sealing_context(organization, row.into()),
        digest: None,
    },
    Secrets {
        table: "candidate_photos",
        row: "candidate_record_id",
        column: "photo",
        context: |organization, row| photos::sealing_context(organization, row.into()),
        digest: None,
    },
    Secrets {
        table: "report_keys",
        row: "report_key_id",
        column: "private_key",
        context: keys::sealing_context,
        digest: None,
    },
    Secrets {
        table: "start_codes",
        row: "examination_id",
        column: "sealed_secret",
        context: |organization, row| start_codes::sealing_context(organization, row.into()),
        digest: None,
    },
    Secrets {
        table: "quit_passwords",
        row: "examination_id",
        column: "sealed_password",
        context: |organization, row| quit_passwords::sealing_context(organization, row.into()),
        digest: None,
    },
    Secrets {
        table: "entries",
        row: "entry_id",
        column: "access_code",
        context: |organization, row| access_codes::sealing_context(organization, row.into()),
        digest: Some(("access_code_digest", access_codes::digest)),
    },
];

/// Seals under the first of `keys` each secret of the database that is
/// sealed under `second`, the other, and ends once none is left.
///
/// # Errors
///
/// Returns the database's error.
pub async fn replace(
    pool: &PgPool,
    keys: &SealingKeys,
    second: &SealingKey,
) -> Result<Replaced, sqlx::Error> {
    key_replacement::repeat(async || {
        let mut pass = Pass::default();
        for organization in organizations::list(pool).await? {
            for secrets in &STORED {
                pass += secrets
                    .seal_again(pool, keys, second, organization.id)
                    .await?;
            }
        }
        Ok(pass)
    })
    .await
}

/// What only a lost key opened, by what became of it.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Unopened {
    /// The access codes drawn anew.
    pub codes_drawn: usize,
    /// The photos deleted.
    pub photos_deleted: u64,
}

/// Records the first of `keys` in the place of one that is lost, erases the
/// photos that none of `keys` opens, so that their candidate records say that
/// they hold none, and draws anew each access code that none of them opens,
/// which would admit no one. Every other secret sealed under the lost key
/// stays unreadable until it is replaced.
///
/// # Errors
///
/// Returns the database's error.
pub async fn replace_lost(pool: &PgPool, keys: &SealingKeys) -> Result<Unopened, sqlx::Error> {
    let mut unopened = Unopened::default();
    for organization in organizations::list(pool).await? {
        let mut transaction = organization_transaction(pool, organization.id).await?;
        unopened.photos_deleted += photos::delete_unreadable(&mut transaction, keys).await?;
        transaction.commit().await?;
        let mut after = EntryId::from(Uuid::nil());
        loop {
            let mut transaction = organization_transaction(pool, organization.id).await?;
            let listed = entries::list_unopened(&mut transaction, keys, after, BATCH).await?;
            let Some(last) = listed.last() else {
                break;
            };
            after = *last;
            let codes: Vec<_> = (listed.iter())
                .map(|entry| access_codes::issue(keys, organization.id, *entry))
                .collect();
            entries::update_access_code(&mut transaction, &codes).await?;
            let records: Vec<_> = (listed.iter())
                .map(|entry| AuditRecord::new("entry.replace_access_code", entry))
                .collect();
            let actor = Actor::Operator;
            records::write(&mut transaction, organization.id, actor, &records, &[]).await?;
            transaction.commit().await?;
            unopened.codes_drawn += codes.len();
        }
    }
    // The last step, without which no instance serves: a command that failed
    // before it is run again.
    secret_key::record(&mut *pool.acquire().await?, keys.first()).await?;
    Ok(unopened)
}

impl Secrets {
    /// Seals again those of `organization` under `second` that no other
    /// transaction holds, [`BATCH`] at a time, of which a photo, the
    /// longest, has at most 256 KiB.
    async fn seal_again(
        &self,
        pool: &PgPool,
        keys: &SealingKeys,
        second: &SealingKey,
        organization: OrganizationId,
    ) -> Result<Pass, sqlx::Error> {
        let Self {
            table, row, column, ..
        } = self;
        // A digest is unique, so to change it takes the stronger lock.
        let (lock, digest) = match self.digest {
            Some((digest, _)) => ("UPDATE", format!(", {digest} = again.digest")),
            None => ("NO KEY UPDATE", String::new()),
        };
        let select = format!(
            "SELECT {row}, {column} FROM {table}
             WHERE {row} > $1 AND substring({column} FROM 1 FOR 8) = $2
             ORDER BY {row} LIMIT $3 FOR {lock} SKIP LOCKED"
        );
        let update = format!(
            "UPDATE {table} AS stored SET {column} = again.sealed{digest}
             FROM unnest($1::uuid[], $2::bytea[], $3::bytea[]) AS again (row, sealed, digest)
             WHERE stored.{row} = again.row"
        );
        let mut done = Pass::default();
        let mut after = Uuid::nil();
        loop {
            let mut transaction = organization_transaction(pool, organization).await?;
            let found: Vec<(Uuid, Vec<u8>)> = sqlx::query_as(AssertSqlSafe(select.clone()))
                .bind(after)
                .bind(second.id().as_slice())
                .bind(BATCH)
                .fetch_all(&mut *transaction)
                .await?;
            let Some((last, _)) = found.last() else {
                done.left =
                    key_replacement::count_under(&mut transaction, (table, column), second).await?;
                transaction.commit().await?;
                return Ok(done);
            };
            after = *last;
            let (mut rows, mut sealed, mut digests) = (Vec::new(), Vec::new(), Vec::new());
            for (id, stored) in &found {
                let context = (self.context)(organization, *id);
                let Ok(secret) = second.open(stored, &context) else {
                    done.unopened += 1;
                    continue;
                };
                rows.push(*id);
                sealed.push(keys.seal(&secret, &context));
                digests.push(
                    self.digest
                        .map(|(_, digest)| digest(keys.first(), &secret).to_vec()),
                );
            }
            sqlx::query(AssertSqlSafe(update.clone()))
                .bind(&rows)
                .bind(&sealed)
                .bind(&digests)
                .execute(&mut *transaction)
                .await?;
            transaction.commit().await?;
            done.sealed += u64::try_from(rows.len()).expect("a batch is counted");
        }
    }
}
