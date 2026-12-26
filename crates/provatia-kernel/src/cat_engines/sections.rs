//! The adaptive sections of a delivery on their CAT engines: created on
//! each engine when the delivery is created, stored with the credentials
//! the client gave for the engine, and ended with End Section once, when
//! the delivery is closed and has no open attempt left, or is deleted. End
//! Section is queued for each section as soon as its engine creates it,
//! claimed by the request that creates the delivery, so that a request
//! that ends before the delivery is stored leaves no section open.

use std::collections::BTreeSet;
use std::pin::pin;
use std::time::Duration;

use provatia_qti::Identifier;
use provatia_service::log;
use reqwest::Url;
use serde_json::json;

use super::calls::{self, NewCall};
use super::{
    CatEngines, CredentialKeys, Credentials, EngineCallError, EngineCallFailure, EngineIdentifier,
    Party, SectionData, binding,
};
use crate::api::problem::{ApiError, Code, Invalid};
use crate::content::section_files::SectionSource;
use crate::content::test_content::AdaptiveSection;
use crate::database::{Database, Transaction, tenant_transaction};
use crate::id::{DeliveryId, TenantId};
use crate::queue::Lease;
use crate::storage::{AssetObject, Storage};

/// The bytes of the files of adaptive sections that an instance holds at
/// once: the three of one section, each as large as may be. A section beyond
/// them waits before its files are read.
pub(super) const MAX_HELD_SECTION_FILE_BYTES: usize = 48 * 1024 * 1024;

/// How often a request extends its claims, a sixth of the time each lasts,
/// so that one that fails to extend is extended in time by a later one.
const EXTENSION_INTERVAL: Duration = Duration::from_secs(10);

/// The CAT engine credentials a client gives for one engine of a delivery.
#[derive(Debug)]
pub(crate) struct EngineCredentials {
    /// The engine reference.
    pub(crate) engine: String,
    /// The credentials.
    pub(crate) credentials: Credentials,
}

/// An adaptive section created on its engine for a delivery being created,
/// with the claim of the request on the End Section queued for it.
#[derive(Debug)]
pub(crate) struct CreatedSection<'a> {
    section: &'a AdaptiveSection,
    engine_section: EngineIdentifier,
    ending: Lease,
}

/// Where a delivery being created keeps the sections it creates: the
/// database and tenant whose call queue holds their End Section, sealed
/// with the key for the delivery's identifier.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Creation<'a> {
    pub(crate) database: &'a Database,
    pub(crate) tenant: TenantId,
    pub(crate) delivery: DeliveryId,
    pub(crate) key: &'a CredentialKeys,
}

/// What a call to the engine of an adaptive section of a delivery is sent
/// with: the engine reference, the engine's credentials, sealed for the
/// delivery, and the identifier the engine gave the section.
#[derive(Debug, sqlx::FromRow)]
pub(crate) struct EngineAccess {
    pub(crate) engine: String,
    pub(crate) credentials: Vec<u8>,
    pub(crate) engine_section: String,
}

/// Creates each of `sections` on its engine, for the delivery `creation`
/// creates, with the credentials beside it and the files that `storage`
/// holds, adding each to `created` once its engine created it, with its End
/// Section queued; the first that cannot be created, or whose pool differs,
/// stops the others, and those in `created` are left to [`abandon`]. No access
/// token held from before is used, since it would hide that the credentials
/// no longer grant one.
///
/// # Errors
///
/// Refuses an engine reference that is not a URL
/// (`content_not_deliverable`); an engine or token endpoint whose address is
/// refused (`cat_engine_refused`); a section an engine did not create or
/// report (`cat_engine_failed`); one whose item pool on its engine differs
/// (`item_pool_mismatch`); and one whose files find no room in the instance
/// (`temporarily_unavailable`).
pub(crate) async fn create<'a>(
    engines: &CatEngines,
    (storage, creation): (&Storage, Creation<'_>),
    sections: &[(&'a SectionSource, &EngineCredentials)],
    created: &mut Vec<CreatedSection<'a>>,
) -> Result<(), ApiError> {
    for (_, given) in sections {
        engines.tokens.forget(&given.credentials);
    }
    for (source, given) in sections {
        let section = &source.section;
        let engine = (&engine_url(section.reference())?, &given.credentials);
        let creating = create_one(engines, (storage, creation), source, engine);
        let on_engine = keeping_claims(creation.database, created, creating).await?;
        let engine_section = on_engine.engine_section.clone();
        created.push(on_engine);
        let verifying = verify_pool(engines, section, engine, &engine_section);
        keeping_claims(creation.database, created, verifying).await?;
    }
    Ok(())
}

/// Lets go of the End Section of each section of `created`, whose delivery
/// is not stored, in a transaction of `tenant` on `database`, so that a
/// worker sends it. When that fails, each is sent once the request's claim
/// on it ends, and the failure is logged as an `error`.
pub(crate) async fn abandon(
    (database, tenant): (&Database, TenantId),
    created: &[CreatedSection<'_>],
) {
    if created.is_empty() {
        return;
    }
    let released: Result<(), sqlx::Error> = async {
        let mut transaction = tenant_transaction(database, tenant).await?;
        for section in created {
            section.ending.release(&mut transaction).await?;
        }
        transaction.commit().await
    }
    .await;
    if let Err(error) = released {
        log::error(
            "the End Section of the sections of a delivery not created waits for its claim to end",
            [("error", json!(log::chain(&error)))],
        );
    }
}

/// What a call to the engine of the adaptive section `section` of
/// `delivery` is sent with, if the delivery has the section.
pub(crate) async fn load_access(
    transaction: &mut Transaction,
    delivery: DeliveryId,
    section: &Identifier,
) -> Result<Option<EngineAccess>, sqlx::Error> {
    sqlx::query_as(
        "SELECT s.engine, e.credentials, s.engine_section
         FROM adaptive_sections s
             JOIN delivery_cat_engines e ON e.tenant_id = s.tenant_id AND e.delivery_id = s.delivery_id
                                        AND e.engine = s.engine
         WHERE s.delivery_id = $1 AND s.section = $2",
    )
    .bind(delivery.uuid())
    .bind(section.as_str())
    .fetch_optional(&mut **transaction)
    .await
}

/// Locks the adaptive sections of `delivery` for which [`end`] has queued no
/// End Section, until the transaction ends, and returns whether it has any.
pub(crate) async fn lock_unended(
    transaction: &mut Transaction,
    delivery: DeliveryId,
) -> Result<bool, sqlx::Error> {
    let unended: Vec<String> = sqlx::query_scalar(
        "SELECT section FROM adaptive_sections WHERE delivery_id = $1 AND NOT ended
         ORDER BY section FOR NO KEY UPDATE",
    )
    .bind(delivery.uuid())
    .fetch_all(&mut **transaction)
    .await?;
    Ok(!unended.is_empty())
}

/// Queues End Section for the adaptive sections of `delivery`, of `tenant`,
/// unless it was queued for them before, as when the delivery is deleted.
pub(crate) async fn end(
    transaction: &mut Transaction,
    tenant: TenantId,
    delivery: DeliveryId,
) -> Result<(), sqlx::Error> {
    let ended: Vec<EngineAccess> = sqlx::query_as(
        "UPDATE adaptive_sections s SET ended = true
         FROM delivery_cat_engines e
         WHERE s.delivery_id = $1 AND NOT s.ended
               AND e.tenant_id = s.tenant_id AND e.delivery_id = s.delivery_id AND e.engine = s.engine
         RETURNING s.engine, e.credentials, s.engine_section",
    )
    .bind(delivery.uuid())
    .fetch_all(&mut **transaction)
    .await?;
    for access in &ended {
        calls::insert(transaction, tenant, NewCall::end_section(delivery, access)).await?;
    }
    Ok(())
}

/// Stores, in `transaction`, the credentials `given` for the engines of the
/// delivery `delivery` of `tenant`, sealed with `key`, and the sections
/// `created` on them, whose End Section it deletes.
///
/// # Errors
///
/// Fails when a worker took the End Section of a section, as when the
/// request outlasted its claim on it.
pub(crate) async fn insert(
    transaction: &mut Transaction,
    key: &CredentialKeys,
    (tenant, delivery): (TenantId, DeliveryId),
    given: &[EngineCredentials],
    created: &[CreatedSection<'_>],
) -> Result<(), ApiError> {
    for engine in given {
        sqlx::query(
            "INSERT INTO delivery_cat_engines (tenant_id, delivery_id, engine, credentials)
             VALUES ($1, $2, $3, $4)",
        )
        .bind(tenant.uuid())
        .bind(delivery.uuid())
        .bind(&engine.engine)
        .bind(key.seal(&engine.credentials, (tenant, delivery, &engine.engine)))
        .execute(&mut **transaction)
        .await?;
    }
    for section in created {
        sqlx::query(
            "INSERT INTO adaptive_sections (tenant_id, delivery_id, section, engine, engine_section)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(tenant.uuid())
        .bind(delivery.uuid())
        .bind(section.section.identifier.as_str())
        .bind(&section.section.engine)
        .bind(section.engine_section.as_str())
        .execute(&mut **transaction)
        .await?;
        if !section.ending.delete(transaction).await? {
            return Err(outlasted());
        }
    }
    Ok(())
}

/// Deletes the adaptive sections and the CAT engine credentials of
/// `delivery`, whose removal is ending.
pub(crate) async fn delete(
    transaction: &mut Transaction,
    delivery: DeliveryId,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM adaptive_sections WHERE delivery_id = $1")
        .bind(delivery.uuid())
        .execute(&mut **transaction)
        .await?;
    sqlx::query("DELETE FROM delivery_cat_engines WHERE delivery_id = $1")
        .bind(delivery.uuid())
        .execute(&mut **transaction)
        .await?;
    Ok(())
}

/// The credentials `given` holds for the engine of each of `sections`, an
/// engine reference and the identifier of the section that names it.
///
/// # Errors
///
/// Refuses `given` when it lacks credentials for an engine, and when it holds
/// some for an engine no section references, `sections` empty included, naming
/// each (`invalid_request`).
pub(crate) fn credentials_of<'a>(
    sections: &[(&str, &str)],
    given: &'a [EngineCredentials],
) -> Result<Vec<&'a EngineCredentials>, ApiError> {
    let mut found = Vec::with_capacity(sections.len());
    let mut missing = BTreeSet::new();
    let mut problems = Vec::new();
    for (engine, section) in sections {
        match given.iter().find(|credentials| credentials.engine == *engine) {
            Some(credentials) => found.push(credentials),
            None if missing.insert(engine) => problems.push(Invalid::field(
                "/cat_engine_credentials",
                format!("holds no credentials for the CAT engine {engine}, which the section {section} references"),
            )),
            None => {}
        }
    }
    for (index, credentials) in given.iter().enumerate() {
        if !sections
            .iter()
            .any(|(engine, _)| *engine == credentials.engine)
        {
            problems.push(Invalid::field(
                format!("/cat_engine_credentials/{index}/engine"),
                "names a CAT engine no adaptive section of the test references",
            ));
        }
    }
    if problems.is_empty() {
        Ok(found)
    } else {
        Err(ApiError::invalid_request(problems))
    }
}

/// Refuses `given`, credentials for the engines of the adaptive sections of
/// `delivery`, unless it holds some for each engine and for no other, with
/// each of which its token endpoint grants an access token. No token held
/// from before is used, since it would hide that the credentials no longer
/// grant one.
///
/// # Errors
///
/// Refuses `given` as [`credentials_of`] does; an engine or token endpoint
/// whose address is refused (`cat_engine_refused`); and credentials that are
/// granted no access token (`cat_engine_failed`).
pub(crate) async fn check_new_credentials(
    engines: &CatEngines,
    (database, tenant, delivery): (&Database, TenantId, DeliveryId),
    given: &[EngineCredentials],
) -> Result<(), ApiError> {
    let mut transaction = tenant_transaction(database, tenant).await?;
    let sections: Vec<(String, String)> = sqlx::query_as(
        "SELECT engine, section FROM adaptive_sections WHERE delivery_id = $1 ORDER BY section",
    )
    .bind(delivery.uuid())
    .fetch_all(&mut *transaction)
    .await?;
    // The connection returns to the pool before an engine is asked.
    transaction.commit().await?;
    let references: Vec<_> = sections
        .iter()
        .map(|(engine, section)| (engine.as_str(), section.as_str()))
        .collect();
    let credentials = credentials_of(&references, given)?;
    for given in given {
        engines.tokens.forget(&given.credentials);
    }
    for (reference, given) in references.into_iter().zip(credentials) {
        engines
            .authorize(&engine_url(reference)?, &given.credentials)
            .await
            .map_err(|error| engine_problem(reference, "reach the section", &error))?;
    }
    Ok(())
}

/// Stores, in `transaction`, the credentials `given` in the place of those
/// that the delivery `delivery` of `tenant` holds for the same engines,
/// sealed with `key`, and has the calls that failed with those sent again.
pub(crate) async fn replace_credentials(
    transaction: &mut Transaction,
    key: &CredentialKeys,
    (tenant, delivery): (TenantId, DeliveryId),
    given: &[EngineCredentials],
) -> Result<(), sqlx::Error> {
    for engine in given {
        sqlx::query(
            "UPDATE delivery_cat_engines SET credentials = $3
             WHERE delivery_id = $1 AND engine = $2",
        )
        .bind(delivery.uuid())
        .bind(&engine.engine)
        .bind(key.seal(&engine.credentials, (tenant, delivery, &engine.engine)))
        .execute(&mut **transaction)
        .await?;
    }
    calls::retry(transaction, delivery).await
}

/// What `work` comes to, the claims on the End Section of the sections
/// `created`, on `database`, extended while it goes on, however long an
/// engine, a name server, or the storage takes to answer.
async fn keeping_claims<T>(
    database: &Database,
    created: &mut [CreatedSection<'_>],
    work: impl Future<Output = T>,
) -> T {
    let mut work = pin!(work);
    let mut due = tokio::time::interval(EXTENSION_INTERVAL);
    loop {
        tokio::select! {
            done = &mut work => return done,
            _ = due.tick() => {
                for section in &mut *created {
                    // A claim lost refuses the delivery when it is stored.
                    let _ = section.ending.extend(database).await;
                }
            }
        }
    }
}

/// Creates the section of `source` on `engine`, for the delivery `creation`
/// creates, with `credentials`, and queues its End Section, claimed by the
/// request.
async fn create_one<'a>(
    engines: &CatEngines,
    (storage, creation): (&Storage, Creation<'_>),
    source: &'a SectionSource,
    (engine, credentials): (&Url, &Credentials),
) -> Result<CreatedSection<'a>, ApiError> {
    let section = &source.section;
    let failed = |error| engine_problem(section.reference(), "create the section", &error);
    let room = engines.section_files.room_for(source.bytes).await?;
    let data = section_data(storage, creation.tenant, source).await?;
    let authorized = engines
        .authorize(engine, credentials)
        .await
        .map_err(failed)?;
    let engine_section = engines
        .create_section(&authorized, &data)
        .await
        .map_err(failed)?;
    drop((data, room));
    let access = EngineAccess {
        engine: section.engine.clone(),
        credentials: creation.key.seal(
            credentials,
            (creation.tenant, creation.delivery, &section.engine),
        ),
        engine_section: engine_section.as_str().to_owned(),
    };
    let mut transaction = tenant_transaction(creation.database, creation.tenant).await?;
    let ending = calls::insert_claimed(
        &mut transaction,
        creation.tenant,
        NewCall::end_section(creation.delivery, &access),
    )
    .await?;
    transaction.commit().await?;
    Ok(CreatedSection {
        section,
        engine_section,
        ending,
    })
}

/// The problem of a delivery whose creation outlasted the claim of its
/// request on the End Section of a section it created, which a worker then
/// sends.
fn outlasted() -> ApiError {
    ApiError::internal(
        "creating a delivery outlasted its claim on the End Section of a section it created",
        [],
    )
}

/// Refuses `section`, which `engine` created as `engine_section`, unless the
/// item pool the engine reports (Get Section) is the section's: each item the
/// section references, and no other (CAT 1.0 implementation guide, section
/// 3.2).
///
/// # Errors
///
/// Refuses a pool that differs (`item_pool_mismatch`), listing each item
/// one holds and the other lacks, and a section the engine does not report
/// (`cat_engine_failed`).
async fn verify_pool(
    engines: &CatEngines,
    section: &AdaptiveSection,
    (engine, credentials): (&Url, &Credentials),
    engine_section: &EngineIdentifier,
) -> Result<(), ApiError> {
    let failed = |error| {
        engine_problem(
            section.reference(),
            "report the item pool of the section",
            &error,
        )
    };
    let authorized = engines
        .authorize(engine, credentials)
        .await
        .map_err(failed)?;
    let reported = engines
        .get_section(&authorized, engine_section.as_str())
        .await
        .map_err(failed)?;
    let referenced: BTreeSet<&str> = section.pool.iter().map(Identifier::as_str).collect();
    let reported: BTreeSet<&str> = reported.iter().map(String::as_str).collect();
    let field = "/test";
    let differences: Vec<Invalid> = reported
        .difference(&referenced)
        .map(|item| {
            Invalid::field(
                field,
                format!("the engine's pool holds {item}, which the section does not reference"),
            )
        })
        .chain(referenced.difference(&reported).map(|item| {
            Invalid::field(
                field,
                format!("the section references {item}, which the engine's pool lacks"),
            )
        }))
        .collect();
    if differences.is_empty() {
        Ok(())
    } else {
        Err(ApiError::new(
            Code::ItemPoolMismatch,
            format!(
                "the item pool the CAT engine {} reports for the section {} is not the section's, as errors lists",
                section.engine, section.identifier
            ),
        )
        .with_errors(differences))
    }
}

/// The Section Data of `source`, its files read from `storage`; a section
/// that names no settings is sent with empty settings (interpretation
/// INT-072).
async fn section_data(
    storage: &Storage,
    tenant: TenantId,
    source: &SectionSource,
) -> Result<SectionData, ApiError> {
    let read = async |file: &Option<AssetObject>| -> Result<Option<Vec<u8>>, ApiError> {
        match file {
            Some(file) => Ok(Some(
                storage
                    .load_asset_bytes(tenant, file)
                    .await
                    .map_err(|error| {
                        ApiError::internal(
                            "a file of an adaptive section cannot be read",
                            [("error", json!(log::chain(&error)))],
                        )
                    })?
                    .to_vec(),
            )),
            None => Ok(None),
        }
    };
    let qti_metadata = match read(&source.metadata).await? {
        Some(bytes) => Some(binding::metadata(bytes).ok_or_else(|| {
                    ApiError::new(
                        Code::ContentNotDeliverable,
                        format!(
                            "the metadata of the section {} is not the JSON object of QTI Metadata a CAT engine reads",
                            source.section.identifier
                        ),
                    )
                })?,
        ),
        None => None,
    };
    Ok(SectionData {
        section_configuration: read(&source.settings).await?.unwrap_or_default(),
        qti_usagedata: read(&source.usagedata).await?,
        qti_metadata,
    })
}

/// The URL of `engine`, the engine reference of `section`.
fn engine_url((engine, section): (&str, &str)) -> Result<Url, ApiError> {
    Url::parse(engine).map_err(|_| {
        ApiError::new(
            Code::ContentNotDeliverable,
            format!("the CAT engine reference {engine} of the section {section} is not a URL"),
        )
    })
}

/// The problem of a call to `engine` to `action` its section `section`, such
/// as "create the section", that failed with `error`.
fn engine_problem(
    (engine, section): (&str, &str),
    action: &str,
    error: &EngineCallError,
) -> ApiError {
    let (called, failed) = match error.party {
        Party::Engine => (
            format!("the CAT engine {engine}"),
            format!("did not {action} {section}"),
        ),
        Party::TokenEndpoint => (
            format!("the token endpoint of the CAT engine {engine}"),
            format!("granted no access token to {action} {section}"),
        ),
    };
    if let EngineCallFailure::Refused(refusal) = &error.failure {
        return ApiError::new(
            Code::CatEngineRefused,
            format!("{called} of the section {section} is not called: {refusal}"),
        );
    }
    ApiError::new(
        Code::CatEngineFailed,
        format!("{called} {failed}: {}", log::chain(error)),
    )
}
