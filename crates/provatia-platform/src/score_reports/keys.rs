//! An organisation's report keys: Ed25519 keys (RFC 8037) whose private
//! parts are sealed under the key of `PROVATIA_PLATFORM_SECRET_KEY`, the
//! JSON Web Signatures they make (RFC 7515), their key set (RFC 7517), and
//! their rotation and revocation, which an operator's command asks for.
//! The newest key created at least a minute ago signs, as the
//! LTI tool's signing key does (`specs/lti/tool` "Signing key rotation"),
//! by the clock of the instance. The module owns the table `report_keys`.

use std::cmp::Reverse;
use std::collections::HashMap;

use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::signature::{ED25519, Ed25519KeyPair, KeyPair, UnparsedPublicKey};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use provatia_service::sealing::OpenError;
use provatia_service::sealing::SealingKeys;
use serde::Serialize;
use serde_json::json;
use sqlx::{PgConnection, PgPool};
use thiserror::Error;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::database::organization_transaction;
use crate::id::OrganizationId;
use crate::kernel::TenantError;
use crate::records::{self, Actor, AuditRecord};

/// How long after a rotation every instance signs with the new key, which
/// is published at once (`specs/platform/score-reports` "Report key
/// rotation").
const ACTIVATION_DELAY: time::Duration = time::Duration::minutes(1);

/// The reports one transaction of a revocation signs again.
const SIGNED_AGAIN_AT_ONCE: i64 = 100;

/// The order in which the keys that are not revoked are chosen to sign, the
/// first first: the newest created by `$1`, or, while none was, the oldest.
macro_rules! signing_order {
    () => {
        "ORDER BY created_at <= $1 DESC,
                  CASE WHEN created_at <= $1 THEN created_at END DESC NULLS LAST,
                  created_at, report_key_id"
    };
}

/// A key that signs an organisation's reports.
#[derive(Debug)]
pub struct ReportKey {
    /// Its identifier, the `kid` of what it signs.
    pub id: Uuid,
    pair: Ed25519KeyPair,
}

impl ReportKey {
    /// The JSON Web Signature of `payload` in its compact serialisation
    /// (RFC 7515, section 7.1), with the algorithm `Ed25519` (RFC 9864,
    /// section 2.2) and this key's identifier as its `kid`.
    #[must_use]
    pub fn sign(&self, payload: &[u8]) -> String {
        let header = json!({ "alg": "Ed25519", "kid": self.id.to_string() }).to_string();
        let input = format!(
            "{}.{}",
            URL_SAFE_NO_PAD.encode(header),
            URL_SAFE_NO_PAD.encode(payload)
        );
        let signature = self.pair.sign(input.as_bytes());
        format!("{input}.{}", URL_SAFE_NO_PAD.encode(signature.as_ref()))
    }
}

/// A public key of an organisation's key set, a JSON Web Key of the key type
/// `OKP` (RFC 8037, section 2).
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct PublishedKey {
    /// `OKP`.
    #[schema(example = "OKP")]
    kty: &'static str,
    /// `Ed25519`.
    #[schema(example = "Ed25519")]
    crv: &'static str,
    /// The public key, in base64url without padding.
    x: String,
    /// The key's identifier, which a report's signature names.
    kid: String,
    /// `Ed25519`.
    #[schema(example = "Ed25519")]
    alg: &'static str,
    /// `sig`.
    #[schema(example = "sig")]
    #[serde(rename = "use")]
    use_: &'static str,
}

/// An organisation's report keys as a JSON Web Key Set (RFC 7517, section
/// 5).
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = ReportKeySet)]
pub(crate) struct KeySet {
    /// Its current key, a key a rotation made that will sign, and each
    /// earlier key, not revoked, that signed a report still issued, newest
    /// first.
    keys: Vec<PublishedKey>,
}

/// Why a report key cannot be used, made, or revoked.
#[derive(Debug, Error)]
pub enum ReportKeyError {
    /// The database failed.
    #[error("the database failed")]
    Database(#[from] sqlx::Error),
    /// A stored private part does not open under the key of
    /// `PROVATIA_PLATFORM_SECRET_KEY`, as after it was lost, until a
    /// rotation stores one that does.
    #[error("no report key of the organisation opens under the key")]
    Sealed(#[source] OpenError),
    /// A key cannot be generated, or a stored one does not parse.
    #[error("a report key cannot be generated or read")]
    Unusable,
    /// The organisation has no key of the identifier, or it is revoked.
    #[error("the organisation has no report key {0} that is not revoked")]
    Unknown(Uuid),
    /// The key signs now, or will once its rotation is a minute old.
    #[error("the report key {0} signs the organisation's reports, so it is not revoked")]
    Current(Uuid),
}

impl From<ReportKeyError> for TenantError {
    fn from(error: ReportKeyError) -> Self {
        Self::ReportKey(Box::new(error))
    }
}

/// The context a private part is sealed in: the key's own, of its
/// organisation.
pub(crate) fn sealing_context(organization: OrganizationId, key: Uuid) -> Vec<u8> {
    format!("report key {organization} {key}").into_bytes()
}

/// Generates a key of the organisation `transaction` acts for and stores
/// it, created at `now`, with its private part sealed under `sealing`.
///
/// # Errors
///
/// Returns why it cannot be generated or stored.
pub async fn insert(
    transaction: &mut PgConnection,
    sealing: &SealingKeys,
    organization: OrganizationId,
    now: OffsetDateTime,
) -> Result<ReportKey, ReportKeyError> {
    let pkcs8 = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new())
        .map_err(|_| ReportKeyError::Unusable)?;
    let pair = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).map_err(|_| ReportKeyError::Unusable)?;
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO report_keys (organization_id, report_key_id, private_key, public_key, created_at)
         VALUES (provatia_current_organization(), $1, $2, $3, $4)",
    )
    .bind(id)
    .bind(sealing.seal(pkcs8.as_ref(), &sealing_context(organization, id)))
    .bind(pair.public_key().as_ref())
    .bind(now)
    .execute(transaction)
    .await?;
    Ok(ReportKey { id, pair })
}

/// The key that signs the reports of the organisation `transaction` acts
/// for at `now`: the newest created a minute before or earlier, or the
/// oldest while none was; when it does not open, as after the loss of the
/// key it was sealed under, the newest that does. The organisation's first
/// key is made here, as its first report is issued.
///
/// # Errors
///
/// Returns why no key signs: none opens, one does not parse, or the
/// database failed.
///
/// # Panics
///
/// Never: a key that opens returns before the last is tried.
pub async fn load_signing(
    transaction: &mut PgConnection,
    sealing: &SealingKeys,
    organization: OrganizationId,
    now: OffsetDateTime,
) -> Result<ReportKey, ReportKeyError> {
    // Locked until the transaction ends, so that a revocation of the key
    // waits for the reports signed here, and signs them again, and in order
    // of identifier, as a revocation locks them.
    let mut stored: Vec<(Uuid, Vec<u8>, OffsetDateTime)> = sqlx::query_as(concat!(
        "WITH held AS (
             SELECT report_key_id, private_key, created_at FROM report_keys
             WHERE revoked_at IS NULL ORDER BY report_key_id FOR SHARE
         )
         SELECT report_key_id, private_key, created_at FROM held ",
        signing_order!(),
    ))
    .bind(now - ACTIVATION_DELAY)
    .fetch_all(&mut *transaction)
    .await?;
    if stored.is_empty() {
        return insert(transaction, sealing, organization, now).await;
    }
    let mut failure = None;
    // The preferred first, and then from the newest.
    stored[1..].sort_by_key(|(_, _, created_at)| Reverse(*created_at));
    for (id, sealed, _) in &stored {
        match sealing.open(sealed, &sealing_context(organization, *id)) {
            Ok(pkcs8) => {
                let pair =
                    Ed25519KeyPair::from_pkcs8(&pkcs8).map_err(|_| ReportKeyError::Unusable)?;
                return Ok(ReportKey { id: *id, pair });
            }
            Err(error) => failure = failure.or(Some(error)),
        }
    }
    Err(ReportKeyError::Sealed(failure.expect("a key was stored")))
}

/// The key set of the organisation `transaction` acts for at `now`.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn list(
    transaction: &mut PgConnection,
    now: OffsetDateTime,
) -> Result<KeySet, sqlx::Error> {
    let published: Vec<(Uuid, Vec<u8>)> = sqlx::query_as(concat!(
        "WITH signing AS (
             SELECT created_at FROM report_keys WHERE revoked_at IS NULL ",
        signing_order!(),
        " LIMIT 1)
         SELECT report_key_id, public_key FROM report_keys AS key
         WHERE revoked_at IS NULL
           AND (created_at >= (SELECT created_at FROM signing)
                OR EXISTS (SELECT FROM score_reports AS report
                           WHERE report.report_key_id = key.report_key_id))
         ORDER BY created_at DESC, report_key_id"
    ))
    .bind(now - ACTIVATION_DELAY)
    .fetch_all(transaction)
    .await?;
    Ok(KeySet {
        keys: published
            .into_iter()
            .map(|(id, public)| PublishedKey {
                kty: "OKP",
                crv: "Ed25519",
                x: URL_SAFE_NO_PAD.encode(public),
                kid: id.to_string(),
                alg: "Ed25519",
                use_: "sig",
            })
            .collect(),
    })
}

/// Whether `statement`, a JSON Web Signature in its compact serialisation,
/// verifies under the public key `public`, of 32 bytes.
#[must_use]
pub fn verifies(statement: &str, public: &[u8]) -> bool {
    let Some((input, signature)) = statement.rsplit_once('.') else {
        return false;
    };
    URL_SAFE_NO_PAD.decode(signature).is_ok_and(|signature| {
        UnparsedPublicKey::new(&ED25519, public)
            .verify(input.as_bytes(), &signature)
            .is_ok()
    })
}

/// Stores a new report key of `organization`, which is published at once
/// and signs from a minute after (`specs/platform/score-reports` "Report
/// key rotation"), and returns its identifier.
///
/// # Errors
///
/// Returns why it cannot be generated or stored.
pub async fn rotate(
    pool: &PgPool,
    sealing: &SealingKeys,
    organization: OrganizationId,
) -> Result<Uuid, ReportKeyError> {
    let mut transaction = organization_transaction(pool, organization).await?;
    let key = insert(
        &mut transaction,
        sealing,
        organization,
        OffsetDateTime::now_utc(),
    )
    .await?;
    let record = AuditRecord::new("organization.rotate_report_key", &organization);
    records::write(
        &mut transaction,
        organization,
        Actor::Operator,
        &[record],
        &[],
    )
    .await?;
    transaction.commit().await?;
    Ok(key.id)
}

/// Revokes the report key `revoked` of `organization`, which must not be
/// the key that signs, nor one newer: each issued report it signed is
/// signed again by the key that signs, keeping its number, a hundred in a
/// transaction, and the key then leaves the key set, its private part
/// erased (`specs/platform/score-reports` "Report key revoked"). A command
/// cut off half-way is run again, and goes on from where it stopped.
///
/// # Errors
///
/// Returns why the key is not revoked.
pub async fn revoke(
    pool: &PgPool,
    sealing: &SealingKeys,
    organization: OrganizationId,
    revoked: Uuid,
) -> Result<(), ReportKeyError> {
    loop {
        let now = OffsetDateTime::now_utc();
        let mut transaction = organization_transaction(pool, organization).await?;
        // Every key, before the reports: of two revocations at once, one
        // waits for the other.
        let keys: HashMap<Uuid, OffsetDateTime> = sqlx::query_as(
            "SELECT report_key_id, created_at FROM report_keys
             WHERE revoked_at IS NULL ORDER BY report_key_id FOR UPDATE",
        )
        .fetch_all(&mut *transaction)
        .await?
        .into_iter()
        .collect();
        let created = keys.get(&revoked).ok_or(ReportKeyError::Unknown(revoked))?;
        let signing = load_signing(&mut transaction, sealing, organization, now).await?;
        if signing.id == revoked || *created >= keys[&signing.id] {
            return Err(ReportKeyError::Current(revoked));
        }
        let signed: Vec<(String, String)> = sqlx::query_as(
            "SELECT report_number, statement FROM score_reports
             WHERE report_key_id = $1 ORDER BY report_number LIMIT $2 FOR UPDATE",
        )
        .bind(revoked)
        .bind(SIGNED_AGAIN_AT_ONCE)
        .fetch_all(&mut *transaction)
        .await?;
        if signed.is_empty() {
            // Erases the private part: whoever holds it can no longer sign
            // a statement that verifies.
            sqlx::query(
                "UPDATE report_keys SET revoked_at = $2, private_key = NULL
                 WHERE report_key_id = $1",
            )
            .bind(revoked)
            .bind(now)
            .execute(&mut *transaction)
            .await?;
            let record = AuditRecord::new("organization.revoke_report_key", &organization);
            records::write(
                &mut transaction,
                organization,
                Actor::Operator,
                &[record],
                &[],
            )
            .await?;
            return Ok(transaction.commit().await?);
        }
        let mut numbers = Vec::with_capacity(signed.len());
        let mut statements = Vec::with_capacity(signed.len());
        for (number, statement) in signed {
            let payload = statement
                .split('.')
                .nth(1)
                .and_then(|payload| URL_SAFE_NO_PAD.decode(payload).ok())
                .ok_or(ReportKeyError::Unusable)?;
            numbers.push(number);
            statements.push(signing.sign(&payload));
        }
        // The same statement, signed by the key that signs, of each report
        // the revoked key signed.
        sqlx::query(
            "UPDATE score_reports AS report
             SET statement = given.statement, report_key_id = $3, signed_again_at = $4
             FROM unnest($1::text[], $2::text[]) AS given (number, statement)
             WHERE report.report_number = given.number",
        )
        .bind(&numbers)
        .bind(&statements)
        .bind(signing.id)
        .bind(now)
        .execute(&mut *transaction)
        .await?;
        transaction.commit().await?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key() -> ReportKey {
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).expect("a key");
        ReportKey {
            id: Uuid::from_u128(1),
            pair: Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).expect("a key pair"),
        }
    }

    #[test]
    fn a_statement_verifies_under_its_key_alone() {
        let signer = key();
        let statement = signer.sign(br#"{"number":"7K3M9QX2T4HW8RNC"}"#);
        assert!(verifies(&statement, signer.pair.public_key().as_ref()));
        assert!(!verifies(&statement, key().pair.public_key().as_ref()));
    }

    #[test]
    fn a_statement_names_its_algorithm_and_key() {
        let statement = key().sign(b"{}");
        let header = statement.split('.').next().expect("a header");
        let header: serde_json::Value =
            serde_json::from_slice(&URL_SAFE_NO_PAD.decode(header).expect("base64url"))
                .expect("JSON");
        assert_eq!(
            header,
            json!({ "alg": "Ed25519", "kid": "00000000-0000-0000-0000-000000000001" })
        );
    }

    #[test]
    fn a_statement_whose_payload_is_changed_verifies_under_no_key() {
        let signer = key();
        let payload = json!({ "title": "Tryout SKD 3", "outcomes": [
            { "identifier": "SCORE", "value": 412, "maximum": 550 } ] });
        let statement = signer.sign(payload.to_string().as_bytes());
        let forgeries = [
            ("412", "482"),
            ("550", "450"),
            ("Tryout SKD 3", "SKD CPNS 2027"),
        ];
        for (from, to) in forgeries {
            let (header, rest) = statement.split_once('.').expect("a header");
            let (payload, signature) = rest.split_once('.').expect("a payload");
            let changed = String::from_utf8(URL_SAFE_NO_PAD.decode(payload).expect("base64url"))
                .expect("UTF-8")
                .replace(from, to);
            let forged = format!("{header}.{}.{signature}", URL_SAFE_NO_PAD.encode(changed));
            assert!(
                !verifies(&forged, signer.pair.public_key().as_ref()),
                "{to}"
            );
        }
    }
}
