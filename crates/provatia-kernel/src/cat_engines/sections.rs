//! The adaptive sections of a delivery on their CAT engines: created on
//! each engine when the delivery is created, stored with the credentials
//! the client gave for the engine, and ended with End Section once, when
//! the delivery is closed and has no open attempt left, or is deleted. End
//! Section is queued for each section as soon as its engine creates it,
//! claimed by the request that creates the delivery, so that a request
//! that ends before the delivery is stored leaves no section open.

use std::collections::{BTreeMap, BTreeSet};

use provatia_qti::Identifier;
use provatia_service::log;
use reqwest::Url;
use serde_json::json;
use uuid::Uuid;

use super::calls::{self, NewCall};
use super::{
    Authorized, CatEngines, CredentialKeys, Credentials, EngineCallError, EngineCallFailure,
    EngineIdentifier, Party, SectionData, binding,
};
use crate::api::problem::{ApiError, Code, Invalid};
use crate::content::Location;
use crate::content::test_content::{AdaptiveSection, SectionFile};
use crate::database::{Database, Transaction, tenant_transaction};
use crate::id::{DeliveryId, TenantId};
use crate::queue::Lease;
use crate::storage::{AssetObject, Storage};

/// The largest file of an adaptive section that Create Section sends, in
/// bytes: creating a delivery holds the files of its sections in memory.
pub(crate) const MAX_SECTION_FILE_BYTES: i64 = 16 * 1024 * 1024;

/// The bytes of the files of adaptive sections that an instance holds at
/// once: the three of one section, each as large as may be. A section beyond
/// them waits before its files are read.
pub(super) const MAX_HELD_SECTION_FILE_BYTES: usize = 48 * 1024 * 1024;

/// The CAT engine credentials a client gives for one engine of a delivery.
#[derive(Debug)]
pub(crate) struct EngineCredentials {
    /// The engine reference.
    pub(crate) engine: String,
    /// The credentials.
    pub(crate) credentials: Credentials,
}

/// An adaptive section of a test version, with the stored files its
/// selection names, read when the delivery is to be created.
#[derive(Debug)]
pub(crate) struct SectionSource {
    section: AdaptiveSection,
    settings: Option<AssetObject>,
    usagedata: Option<AssetObject>,
    metadata: Option<AssetObject>,
    /// The bytes of the files together.
    bytes: usize,
}

/// An adaptive section created on its engine for a delivery being created,
/// with the claim of the request on the End Section queued for it.
#[derive(Debug)]
pub(crate) struct CreatedSection<'a> {
    section: Identifier,
    given: &'a EngineCredentials,
    engine: Url,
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

/// Refuses `sections`, the adaptive sections of test versions being stored,
/// unless each file their selections name is an asset of its root of at
/// most [`MAX_SECTION_FILE_BYTES`], so that a delivery of the version can
/// send the file to the section's CAT engine. An asset is never replaced, and
/// stays while its root holds a version, so a delivery finds the files.
///
/// # Errors
///
/// Refuses the versions with `invalid_content`, each file at fault in
/// `errors`.
pub(crate) async fn refuse_unsendable_files(
    transaction: &mut Transaction,
    sections: &[AdaptiveSection],
) -> Result<(), ApiError> {
    let files: Vec<&SectionFile> = sections.iter().flat_map(AdaptiveSection::files).collect();
    let problems: Vec<Invalid> = stored_files(transaction, &files)
        .await?
        .into_iter()
        .filter_map(Result::err)
        .collect();
    if problems.is_empty() {
        Ok(())
    } else {
        Err(ApiError::new(
            Code::InvalidContent,
            "files the adaptive sections of the test name cannot be sent to their CAT engines; errors lists each",
        )
        .with_errors(problems))
    }
}

/// The sources of `sections`, the adaptive sections of a test version: the
/// asset each file their selections name is stored as, which
/// [`refuse_unsendable_files`] found when the version was stored.
///
/// # Errors
///
/// Fails when a file is not stored as such an asset.
pub(crate) async fn sources(
    transaction: &mut Transaction,
    sections: Vec<AdaptiveSection>,
) -> Result<Vec<SectionSource>, ApiError> {
    let files: Vec<&SectionFile> = sections.iter().flat_map(AdaptiveSection::files).collect();
    let mut stored = stored_files(transaction, &files).await?.into_iter();
    // The files stored follow the order of `AdaptiveSection::files`.
    let mut sendable = |file: &Option<SectionFile>, bytes: &mut usize| -> Result<_, ApiError> {
        let Some(stored) = file.as_ref().and_then(|_| stored.next()) else {
            return Ok(None);
        };
        let (object, size) = stored.map_err(|_| {
            ApiError::unusable_stored(
                "content",
                "a file an adaptive section names is not an asset a CAT engine is sent",
            )
        })?;
        *bytes += size;
        Ok(Some(object))
    };
    sections
        .into_iter()
        .map(|section| {
            let mut bytes = 0;
            Ok(SectionSource {
                settings: sendable(&section.settings, &mut bytes)?,
                usagedata: sendable(&section.usagedata, &mut bytes)?,
                metadata: sendable(&section.metadata, &mut bytes)?,
                section,
                bytes,
            })
        })
        .collect()
}

/// Creates each section of `sources` on its engine, for the delivery
/// `creation` creates, as `given` gives the credentials of the engines,
/// with the files that `storage` holds, adding each to `created` once its
/// engine created it, with its End Section queued; the first that cannot be
/// created, or whose pool differs, stops the others, and those in `created`
/// are left to [`abandon`]. No access token held from before is used, since
/// it would hide that `given` no longer grants one.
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
    (sources, given): (&[SectionSource], &'a [EngineCredentials]),
    created: &mut Vec<CreatedSection<'a>>,
) -> Result<(), ApiError> {
    for engine in given {
        engines.tokens.forget(&engine.credentials);
    }
    for source in sources {
        let section = create_one(engines, (storage, creation), (source, given), created).await?;
        created.push(section);
        verify_pool(engines, creation, &source.section, created).await?;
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
            calls::release(&mut transaction, &section.ending).await?;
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
pub(crate) async fn access(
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

/// Queues End Section for the adaptive sections of `delivery`, of `tenant`,
/// once the delivery is closed and has no open attempt left, unless it was
/// queued for them before. The delivery's row is locked FOR SHARE until the
/// transaction ends, which a closing's update of the row waits for, and
/// which waits for it (PostgreSQL, "Row-Level Locks"): of a closing and
/// the completion of the delivery's last open attempt, the second to lock
/// the row sees the first.
pub(crate) async fn end_if_finished(
    transaction: &mut Transaction,
    tenant: TenantId,
    delivery: DeliveryId,
) -> Result<(), sqlx::Error> {
    let pending: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM adaptive_sections WHERE delivery_id = $1 AND NOT ended)",
    )
    .bind(delivery.uuid())
    .fetch_one(&mut **transaction)
    .await?;
    if !pending {
        return Ok(());
    }
    let closed: Option<bool> = sqlx::query_scalar(
        "SELECT state = 'closed' FROM deliveries WHERE delivery_id = $1 FOR SHARE",
    )
    .bind(delivery.uuid())
    .fetch_optional(&mut **transaction)
    .await?;
    if closed != Some(true) {
        return Ok(());
    }
    // A statement after the lock reads what committed while it waited
    // (PostgreSQL, "Read Committed Isolation Level").
    let open: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM attempts
                        WHERE delivery_id = $1 AND state <> 'completed' AND removal IS NULL)",
    )
    .bind(delivery.uuid())
    .fetch_one(&mut **transaction)
    .await?;
    if !open {
        end(transaction, tenant, delivery).await?;
    }
    Ok(())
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
        .bind(section.section.as_str())
        .bind(&section.given.engine)
        .bind(section.engine_section.as_str())
        .execute(&mut **transaction)
        .await?;
        if !calls::delete_claimed(transaction, &section.ending).await? {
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

/// For each of `files`, in their order, the asset it is stored as, with its
/// size, or the problem of a file that names no asset of its root, or one
/// larger than [`MAX_SECTION_FILE_BYTES`], named by the document whose
/// selection names it.
async fn stored_files(
    transaction: &mut Transaction,
    files: &[&SectionFile],
) -> Result<Vec<Result<(AssetObject, usize), Invalid>>, sqlx::Error> {
    if files.is_empty() {
        return Ok(Vec::new());
    }
    let (roots, paths): (Vec<Uuid>, Vec<&str>) = files
        .iter()
        .filter_map(|file| file.location.as_ref())
        .map(|location| (location.root.uuid(), location.path.as_str()))
        .unzip();
    let assets: BTreeMap<(Uuid, String), (AssetObject, i64)> =
        sqlx::query_as::<_, (Uuid, String, Vec<u8>, Uuid, i64)>(
            "SELECT root_id, path, digest, object_id, size FROM assets
             WHERE (root_id, path) IN (SELECT * FROM unnest($1::uuid[], $2::text[]))",
        )
        .bind(&roots)
        .bind(&paths)
        .fetch_all(&mut **transaction)
        .await?
        .into_iter()
        .map(|(root, path, digest, object, size)| {
            ((root, path), (AssetObject { digest, object }, size))
        })
        .collect();
    Ok(files
        .iter()
        .map(|file| {
            let problem =
                |detail: String| Err(Invalid::file(file.document.clone(), None, detail));
            let Some(Location { root, path }) = &file.location else {
                return problem(format!("{} names no file of the root", file.href));
            };
            match assets.get(&(root.uuid(), path.clone())) {
                Some((object, size)) if *size <= MAX_SECTION_FILE_BYTES => {
                    Ok((object.clone(), usize::try_from(*size).unwrap_or_default()))
                }
                Some(_) => problem(format!(
                    "{} is larger than the {MAX_SECTION_FILE_BYTES} bytes the kernel sends a CAT engine",
                    file.href
                )),
                None => problem(format!("{} is not an asset of the root", file.href)),
            }
        })
        .collect())
}

/// Refuses `given` unless it holds credentials for each engine a section of
/// `sources` references, and for no other engine, `sources` empty included.
///
/// # Errors
///
/// Returns the problem naming each engine missed and each credentials of
/// an engine no section references (`invalid_request`).
pub(crate) fn check_coverage(
    sources: &[SectionSource],
    given: &[EngineCredentials],
) -> Result<(), ApiError> {
    let mut problems = Vec::new();
    for source in sources {
        let engine = &source.section.engine;
        if !given
            .iter()
            .any(|credentials| credentials.engine == *engine)
            && !problems
                .iter()
                .any(|(missing, _): &(&String, _)| *missing == engine)
        {
            problems.push((
                engine,
                Invalid::field(
                    "/cat_engine_credentials",
                    format!("holds no credentials for the CAT engine {engine}, which the section {} references", source.section.identifier),
                ),
            ));
        }
    }
    let mut problems: Vec<Invalid> = problems.into_iter().map(|(_, problem)| problem).collect();
    for (index, credentials) in given.iter().enumerate() {
        if !sources
            .iter()
            .any(|source| source.section.engine == credentials.engine)
        {
            problems.push(Invalid::field(
                format!("/cat_engine_credentials/{index}/engine"),
                "names a CAT engine no adaptive section of the test references",
            ));
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(ApiError::invalid_request(problems))
    }
}

/// Creates the section of `source` on its engine, for the delivery
/// `creation` creates, with the credentials of `given` for it, and queues
/// its End Section, claimed by the request; the claims on the End Section
/// of the sections `created` before are extended before each call.
async fn create_one<'a>(
    engines: &CatEngines,
    (storage, creation): (&Storage, Creation<'_>),
    (source, given): (&SectionSource, &'a [EngineCredentials]),
    created: &mut [CreatedSection<'a>],
) -> Result<CreatedSection<'a>, ApiError> {
    let section = &source.section;
    let engine_credentials = given
        .iter()
        .find(|credentials| credentials.engine == section.engine)
        .ok_or_else(|| {
            ApiError::internal("credentials checked for every engine are missing", [])
        })?;
    let engine = Url::parse(&section.engine).map_err(|_| {
        ApiError::new(
            Code::ContentNotDeliverable,
            format!(
                "the CAT engine reference {} of the section {} is not a URL",
                section.engine, section.identifier
            ),
        )
    })?;
    let room = engines.section_files.room_for(source.bytes).await?;
    let data = section_data(storage, creation.tenant, source).await?;
    let action = "create the section";
    let authorized = authorize(
        engines,
        creation,
        (&engine, &engine_credentials.credentials),
        created,
    )
    .await
    .map_err(|problem| problem.of(section, action))?;
    let engine_section = engines
        .create_section(&authorized, &data)
        .await
        .map_err(|error| engine_problem(&section.engine, &section.identifier, action, &error))?;
    drop((data, room));
    let access = EngineAccess {
        engine: engine_credentials.engine.clone(),
        credentials: creation.key.seal(
            &engine_credentials.credentials,
            (
                creation.tenant,
                creation.delivery,
                &engine_credentials.engine,
            ),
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
        section: section.identifier.clone(),
        given: engine_credentials,
        engine,
        engine_section,
        ending,
    })
}

/// The authorization of calls to `engine` with `credentials`, the claims
/// on the End Section of the sections `created` extended before the access
/// token is asked for and again after.
async fn authorize<'a>(
    engines: &CatEngines,
    creation: Creation<'_>,
    (engine, credentials): (&'a Url, &'a Credentials),
    created: &mut [CreatedSection<'_>],
) -> Result<Authorized<'a>, CreationProblem> {
    extend(creation.database, created).await?;
    let authorized = engines
        .authorize(engine, credentials)
        .await
        .map_err(CreationProblem::Call)?;
    extend(creation.database, created).await?;
    Ok(authorized)
}

/// Extends the claims on the End Section of the sections `created`, on
/// `database`, each of which takes up to 40 seconds.
async fn extend(
    database: &Database,
    created: &mut [CreatedSection<'_>],
) -> Result<(), CreationProblem> {
    for section in created {
        let held = calls::extend(database, &mut section.ending)
            .await
            .map_err(|error| CreationProblem::Kernel(error.into()))?;
        if !held {
            return Err(CreationProblem::Kernel(outlasted()));
        }
    }
    Ok(())
}

/// What stopped the creation of a section: a call to its engine that
/// failed, or a problem of the kernel's.
enum CreationProblem {
    Call(EngineCallError),
    Kernel(ApiError),
}

impl CreationProblem {
    /// The problem of the section `section`, whose engine was called to
    /// `action`.
    fn of(self, section: &AdaptiveSection, action: &str) -> ApiError {
        match self {
            CreationProblem::Call(error) => {
                engine_problem(&section.engine, &section.identifier, action, &error)
            }
            CreationProblem::Kernel(problem) => problem,
        }
    }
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

/// Refuses the section `section`, the last of `created`, which the
/// delivery `creation` creates, unless the item pool its engine reports
/// (Get Section) is the section's: each item the section references, and
/// no other (CAT 1.0 implementation guide, section 3.2).
///
/// # Errors
///
/// Refuses a pool that differs (`item_pool_mismatch`), listing each item
/// one holds and the other lacks, and a section the engine does not report
/// (`cat_engine_failed`).
async fn verify_pool(
    engines: &CatEngines,
    creation: Creation<'_>,
    section: &AdaptiveSection,
    created: &mut [CreatedSection<'_>],
) -> Result<(), ApiError> {
    let Some(last) = created.last() else {
        return Ok(());
    };
    let (engine, engine_section) = (last.engine.clone(), last.engine_section.clone());
    let credentials = last.given;
    let action = "report the item pool of the section";
    let authorized = authorize(
        engines,
        creation,
        (&engine, &credentials.credentials),
        created,
    )
    .await
    .map_err(|problem| problem.of(section, action))?;
    let reported = engines
        .get_section(&authorized, engine_section.as_str())
        .await
        .map_err(|error| engine_problem(&section.engine, &section.identifier, action, &error))?;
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

/// The problem of a call to the engine `engine` to `action` the section
/// `section`, such as "create the section", that failed with `error`.
fn engine_problem(
    engine: &str,
    section: &Identifier,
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
