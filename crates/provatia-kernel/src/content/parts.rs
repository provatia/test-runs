//! Parts: the files of a root that its documents include or name as
//! response processing templates, which no content object holds, and the
//! reading of a document with its parts, its inclusions and its template
//! resolved by path within its root as they resolve within a package.

use std::collections::{BTreeMap, BTreeSet};

use axum::body::Bytes;
use provatia_qti::xml::{self, Element};
use provatia_qti::{DocumentError, IncludeParse, ResponseProcessing};
use provatia_qti_package::{
    Limits, PackageError, PackagePath, PackagedFile, included_files, package_path,
    require_asset_files, resolve_href, resolve_inclusions,
};
use provatia_service::log;
use uuid::Uuid;

use super::documents::{self, Document};
use super::roots;
use super::{Location, packages};
use crate::api::blocking;
use crate::api::problem::{ApiError, Code, Invalid};
use crate::database::{Transaction, tenant_transaction};
use crate::id::{RootId, TenantId};
use crate::tenancy::authentication::Credential;

/// A part of a root, as an export reads it.
#[derive(Debug, sqlx::FromRow)]
pub(super) struct RootPart {
    /// The root.
    #[sqlx(rename = "root_id", try_from = "Uuid")]
    pub(super) root: RootId,
    /// Its path within the root.
    pub(super) path: String,
    /// Its bytes, as stored.
    pub(super) bytes: Vec<u8>,
}

/// A document read with its parts.
#[derive(Debug)]
pub(super) struct Resolved {
    /// The document read, its template's rules in the place of its
    /// reference to a template that is not standard.
    pub(super) document: Document,
    /// The document's tree, its inclusions resolved.
    pub(super) tree: Element,
}

/// The files a document's inclusions name, at any depth.
#[derive(Debug)]
pub(super) struct Included {
    /// The files found.
    pub(super) found: BTreeSet<PackagePath>,
    /// The files named that were not found.
    pub(super) missing: BTreeSet<PackagePath>,
}

/// Stores each of `parts`, its path with its bytes, in `root`, which holds
/// a part at the path.
pub(super) async fn insert(
    transaction: &mut Transaction,
    tenant: TenantId,
    root: RootId,
    parts: &[(&str, Bytes)],
) -> Result<(), sqlx::Error> {
    let (paths, bytes): (Vec<&str>, Vec<&[u8]>) = parts
        .iter()
        .map(|(path, bytes)| (*path, bytes.as_ref()))
        .unzip();
    sqlx::query(
        "INSERT INTO parts (tenant_id, root_id, path, bytes)
         SELECT $1, $2, part.* FROM unnest($3::text[], $4::bytea[]) AS part",
    )
    .bind(tenant.uuid())
    .bind(root.uuid())
    .bind(&paths)
    .bind(&bytes)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

/// The bytes of the part at `path` of `root`, or `None` when it holds none.
pub(super) async fn load(
    transaction: &mut Transaction,
    root: RootId,
    path: &str,
) -> Result<Option<Vec<u8>>, sqlx::Error> {
    sqlx::query_scalar("SELECT bytes FROM parts WHERE root_id = $1 AND path = $2")
        .bind(root.uuid())
        .bind(path)
        .fetch_optional(&mut **transaction)
        .await
}

/// The parts of `roots`, by root and path.
pub(super) async fn list_by_roots(
    transaction: &mut Transaction,
    roots: &[RootId],
) -> Result<Vec<RootPart>, sqlx::Error> {
    let roots: Vec<Uuid> = roots.iter().map(|root| root.uuid()).collect();
    sqlx::query_as(
        "SELECT root_id, path, bytes FROM parts WHERE root_id = ANY($1) ORDER BY root_id, path",
    )
    .bind(&roots)
    .fetch_all(&mut **transaction)
    .await
}

/// The size of the parts of `roots`, in bytes.
pub(super) async fn total_bytes(
    transaction: &mut Transaction,
    roots: &[RootId],
) -> Result<i64, sqlx::Error> {
    let roots: Vec<Uuid> = roots.iter().map(|root| root.uuid()).collect();
    sqlx::query_scalar(
        "SELECT coalesce(sum(octet_length(bytes)), 0)::bigint
         FROM parts WHERE root_id = ANY($1)",
    )
    .bind(&roots)
    .fetch_one(&mut **transaction)
    .await
}

/// The files that the inclusions of `tree`, the document or fragment at
/// `path`, and those of each file they include as XML, name, as `file`
/// finds them: those it finds, and those it does not.
pub(super) fn included(
    tree: &Element,
    path: &PackagePath,
    file: impl Fn(&PackagePath) -> Option<Bytes>,
) -> Included {
    let mut found = BTreeSet::new();
    let mut missing = BTreeSet::new();
    let mut met = BTreeSet::new();
    let mut pending: Vec<(PackagePath, IncludeParse)> =
        included_files(tree, path).into_iter().collect();
    while let Some((target, parse)) = pending.pop() {
        if !met.insert((target.clone(), parse)) {
            continue;
        }
        let Some(bytes) = file(&target) else {
            missing.insert(target);
            continue;
        };
        // A fragment that does not parse is rejected where it is included.
        let fragment = std::str::from_utf8(&bytes)
            .ok()
            .filter(|_| parse == IncludeParse::Xml)
            .and_then(|text| xml::parse(text).ok());
        if let Some(fragment) = fragment {
            pending.extend(included_files(&fragment, &target));
        }
        found.insert(target);
    }
    Included { found, missing }
}

/// The bytes of the parts that a document is read with, and, for one sent
/// alone, of what its inclusions expand it by: 16 MiB, eight times what the
/// document itself may hold.
pub(super) const MAX_PART_BYTES: u64 = 16 * 1024 * 1024;

/// Why a document whose parts hold more than [`MAX_PART_BYTES`] is refused.
pub(super) fn too_many_part_bytes() -> String {
    format!("the parts the document includes or names hold more than {MAX_PART_BYTES} bytes")
}

/// Reads `text`, a document submitted at `location`, with its parts.
///
/// # Errors
///
/// Refuses a root the tenant does not have, when the document needs a part,
/// and a document that does not read with its parts, or whose parts hold
/// more than [`MAX_PART_BYTES`] (`invalid_content`).
pub(super) async fn read_submitted(
    credential: &Credential,
    location: &Location,
    text: &str,
) -> Result<Resolved, ApiError> {
    let mut source = Source::Tenant {
        credential,
        root: location.root,
        transaction: None,
        left: MAX_PART_BYTES,
    };
    let documents = vec![(location.clone(), text.to_owned())];
    let read = Box::pin(read_all(&mut source, documents, |resolved| resolved)).await?;
    source.finish().await?;
    only(read)?.map_err(|unreadable| unreadable.problem)
}

/// Reads each of `documents`, a stored document at its location, with its
/// parts, in their order.
///
/// # Errors
///
/// Answers 500 when a document does not read with its parts as a `D`, which
/// storing it checked.
pub(super) async fn read_stored<D: TryFrom<Document> + Send + 'static>(
    transaction: &mut Transaction,
    documents: Vec<(Location, String)>,
) -> Result<Vec<D>, ApiError> {
    read_stored_keeping(transaction, documents, |document| document).await
}

/// Reads each of `documents` as [`read_stored`] does, and gives what `keep`
/// keeps of each, each document dropped once kept.
///
/// # Errors
///
/// As [`read_stored`].
pub(super) async fn read_stored_keeping<D, T>(
    transaction: &mut Transaction,
    documents: Vec<(Location, String)>,
    keep: fn(D) -> T,
) -> Result<Vec<T>, ApiError>
where
    D: TryFrom<Document> + 'static,
    T: Send + 'static,
{
    let mut source = Source::Transaction(transaction);
    let keep = move |resolved: Resolved| D::try_from(resolved.document).ok().map(keep);
    Box::pin(read_all(&mut source, documents, keep))
        .await?
        .into_iter()
        .map(|read| {
            read.map_err(|unreadable| ApiError::unusable_stored("content", &unreadable.reason))?
                .ok_or_else(|| {
                    ApiError::unusable_stored("content", "a document is of another kind")
                })
        })
        .collect()
}

/// Reads `text`, a stored document at `location`, with its parts.
///
/// # Errors
///
/// Answers 500 when the document does not read with its parts as a `D`, which
/// storing it checked.
pub(super) async fn read_stored_one<D: TryFrom<Document> + Send + 'static>(
    transaction: &mut Transaction,
    location: &Location,
    text: &str,
) -> Result<D, ApiError> {
    only(read_stored(transaction, vec![(location.clone(), text.to_owned())]).await?)
}

/// The one document of `read`, what reading one document gave.
fn only<T>(read: Vec<T>) -> Result<T, ApiError> {
    read.into_iter()
        .next()
        .ok_or_else(|| ApiError::internal("reading one document gave none", []))
}

/// Where the parts of a root are read from: a transaction of the tenant's,
/// or one opened for the tenant of `credential` when a part is first
/// needed, once the root is found.
enum Source<'s> {
    Transaction(&'s mut Transaction),
    Tenant {
        credential: &'s Credential,
        root: RootId,
        transaction: Option<Transaction>,
        /// The bytes of parts it may still read.
        left: u64,
    },
}

impl Source<'_> {
    /// How far the inclusions of a document may expand it.
    fn limits(&self) -> Limits {
        match self {
            Source::Transaction(_) => Limits::default(),
            Source::Tenant { .. } => Limits {
                file_bytes: MAX_PART_BYTES,
                ..Limits::default()
            },
        }
    }

    /// Reads the parts at `wanted`, paths of each root, into `fetched`,
    /// recording each path that holds none.
    async fn fetch(
        &mut self,
        wanted: BTreeMap<RootId, BTreeSet<PackagePath>>,
        fetched: &mut Fetched,
    ) -> Result<(), ApiError> {
        let (roots, paths): (Vec<Uuid>, Vec<&str>) = wanted
            .iter()
            .flat_map(|(root, paths)| paths.iter().map(|path| (root.uuid(), path.as_str())))
            .unzip();
        let transaction = match self {
            Source::Transaction(transaction) => &mut **transaction,
            Source::Tenant {
                credential,
                root: tenant_root,
                transaction,
                left,
            } => {
                let transaction = if let Some(transaction) = transaction {
                    transaction
                } else {
                    let mut opened =
                        tenant_transaction(&credential.database, credential.tenant).await?;
                    roots::require_root(&mut opened, *tenant_root).await?;
                    transaction.insert(opened)
                };
                let bytes = wanted_bytes(transaction, &roots, &paths).await?;
                *left = left
                    .checked_sub(bytes)
                    .ok_or_else(|| ApiError::new(Code::InvalidContent, too_many_part_bytes()))?;
                transaction
            }
        };
        let rows: Vec<RootPart> = sqlx::query_as(
            "SELECT root_id, path, bytes FROM parts
             JOIN unnest($1::uuid[], $2::text[]) AS wanted (root_id, path) USING (root_id, path)",
        )
        .bind(&roots)
        .bind(&paths)
        .fetch_all(&mut **transaction)
        .await?;
        let mut held: BTreeMap<(RootId, String), Vec<u8>> = rows
            .into_iter()
            .map(|part| ((part.root, part.path), part.bytes))
            .collect();
        for (root, paths) in wanted {
            let fetched = fetched.entry(root).or_default();
            for path in paths {
                match held.remove(&(root, path.as_str().to_owned())) {
                    Some(bytes) => {
                        fetched.parts.insert(path, Bytes::from(bytes).into());
                    }
                    None => {
                        fetched.absent.insert(path);
                    }
                }
            }
        }
        Ok(())
    }

    /// Ends the transaction the source opened, if it opened one.
    async fn finish(self) -> Result<(), sqlx::Error> {
        match self {
            Source::Tenant {
                transaction: Some(transaction),
                ..
            } => transaction.commit().await,
            Source::Transaction(_) | Source::Tenant { .. } => Ok(()),
        }
    }
}

/// The bytes of the parts at `paths`, each of the root beside it in `roots`.
async fn wanted_bytes(
    transaction: &mut Transaction,
    roots: &[Uuid],
    paths: &[&str],
) -> Result<u64, sqlx::Error> {
    let bytes: i64 = sqlx::query_scalar(
        "SELECT coalesce(sum(octet_length(bytes)), 0)::bigint FROM parts
         JOIN unnest($1::uuid[], $2::text[]) AS wanted (root_id, path) USING (root_id, path)",
    )
    .bind(roots)
    .bind(paths)
    .fetch_one(&mut **transaction)
    .await?;
    Ok(u64::try_from(bytes).unwrap_or(u64::MAX))
}

/// What is known of each root's parts.
type Fetched = BTreeMap<RootId, RootParts>;

/// What is known of the parts of a root.
#[derive(Debug, Default)]
struct RootParts {
    /// The parts read so far.
    parts: BTreeMap<PackagePath, PackagedFile>,
    /// The paths found to hold none.
    absent: BTreeSet<PackagePath>,
    /// The rules of the response processing templates among the parts, read
    /// once for the documents that name them.
    templates: BTreeMap<PackagePath, ResponseProcessing>,
}

/// Reads each of `documents`, its text at its location, with its parts from
/// `source`, and gives what `keep` keeps of each, or why it does not read,
/// in their order. The parts the documents need are read together, round by
/// round: a round reads those that the parts of the round before it name.
async fn read_all<T: Send + 'static>(
    source: &mut Source<'_>,
    documents: Vec<(Location, String)>,
    keep: impl Fn(Resolved) -> T + Copy + Send + 'static,
) -> Result<Vec<Result<T, Box<Unreadable>>>, ApiError> {
    let mut pending = documents
        .into_iter()
        .enumerate()
        .map(|(place, (location, text))| {
            Ok(Reading {
                place,
                root: location.root,
                path: stored_path(&location)?,
                progress: Progress::Text(text),
            })
        })
        .collect::<Result<Vec<Reading>, ApiError>>()?;
    let limits = source.limits();
    let mut fetched = Fetched::new();
    let mut read = BTreeMap::new();
    // Each round reads at least one part no earlier round read, or finds
    // that its path holds none, so the rounds end.
    loop {
        let (parts, steps) = blocking::run(move || {
            let mut fetched = fetched;
            let steps: Vec<_> = pending
                .into_iter()
                .map(|reading| {
                    let parts = fetched.entry(reading.root).or_default();
                    let place = reading.place;
                    (
                        place,
                        reading.step(parts, limits).map(|step| step.map(keep)),
                    )
                })
                .collect();
            Ok((fetched, steps))
        })
        .await?;
        fetched = parts;
        pending = Vec::new();
        let mut wanted: BTreeMap<RootId, BTreeSet<PackagePath>> = BTreeMap::new();
        for (place, step) in steps {
            match step {
                Ok(Step::Read(resolved)) => {
                    read.insert(place, Ok(resolved));
                }
                Ok(Step::Needs(reading, needed)) => {
                    wanted.entry(reading.root).or_default().extend(needed);
                    pending.push(*reading);
                }
                Err(unreadable) => {
                    read.insert(place, Err(unreadable));
                }
            }
        }
        if pending.is_empty() {
            return Ok(read.into_values().collect());
        }
        source.fetch(wanted, &mut fetched).await?;
    }
}

/// The package path of a document at `location`, which creating it checked.
fn stored_path(location: &Location) -> Result<PackagePath, ApiError> {
    package_path(&location.path)
        .ok_or_else(|| ApiError::unusable_stored("content", "a stored path is not a package path"))
}

/// A document being read with its parts.
struct Reading {
    /// Its place among the documents read together.
    place: usize,
    /// The root whose parts it is read with.
    root: RootId,
    /// Its path within the root.
    path: PackagePath,
    /// How far it is read.
    progress: Progress,
}

/// How far a document is read with the parts read so far.
enum Progress {
    /// Its text, which no step parsed.
    Text(String),
    /// Its tree, whose inclusions need parts.
    Tree(Element),
    /// The document, its inclusions resolved, whose response processing
    /// template `template` needs parts.
    Templated {
        resolved: Box<Resolved>,
        template: PackagePath,
    },
}

/// What a step of reading a document gives.
enum Step<T> {
    /// The document, or what is kept of it.
    Read(T),
    /// The document read as far as the parts allow, and the parts it needs
    /// that no earlier round read.
    Needs(Box<Reading>, BTreeSet<PackagePath>),
}

impl<T> Step<T> {
    /// The step with what `keep` keeps of the document read.
    fn map<U>(self, keep: impl FnOnce(T) -> U) -> Step<U> {
        match self {
            Step::Read(read) => Step::Read(keep(read)),
            Step::Needs(reading, needed) => Step::Needs(reading, needed),
        }
    }
}

impl Reading {
    /// Reads the document as far as `root`, what is known of the parts of
    /// its root, allows, its inclusions expanding it within `limits`.
    ///
    /// # Errors
    ///
    /// Fails when the document cannot be read, whatever parts are added.
    fn step(self, root: &mut RootParts, limits: Limits) -> Result<Step<Resolved>, Box<Unreadable>> {
        let Self {
            place,
            root: id,
            path,
            progress,
        } = self;
        let needs = |path, progress, needed| {
            let reading = Self {
                place,
                root: id,
                path,
                progress,
            };
            Ok(Step::Needs(Box::new(reading), needed))
        };
        let mut tree = match progress {
            Progress::Text(text) => xml::parse(&text).map_err(Unreadable::document)?,
            Progress::Tree(tree) => tree,
            Progress::Templated { resolved, template } => {
                return match score(*resolved, &path, &template, root, limits)? {
                    Scored::Read(resolved) => Ok(Step::Read(resolved)),
                    Scored::Needs(resolved, needed) => {
                        let resolved = Box::new(resolved);
                        needs(path, Progress::Templated { resolved, template }, needed)
                    }
                };
            }
        };
        let included = match root.included(&tree, &path) {
            Ok(included) => included,
            Err(needed) => return needs(path, Progress::Tree(tree), needed),
        };
        resolve_inclusions(&mut tree, &path, &included, limits).map_err(|error| {
            Unreadable::files(
                "the document's inclusions do not resolve within its root; errors lists each",
                error,
            )
        })?;
        let document = require_asset_files(&tree)
            .and_then(|()| Document::read_tree(&tree))
            .map_err(Unreadable::document)?;
        let template = document.own_template().map(|(template, location)| {
            location
                .as_deref()
                .and_then(|location| resolve_href(path.as_str(), location))
                .ok_or_else(|| {
                    Box::new(Unreadable::template(&path, &template, location.as_deref()))
                })
        });
        let template = template.transpose()?;
        let resolved = Resolved { document, tree };
        match template {
            None => Ok(Step::Read(resolved)),
            Some(template) => Self {
                place,
                root: id,
                path,
                progress: Progress::Templated {
                    resolved: Box::new(resolved),
                    template,
                },
            }
            .step(root, limits),
        }
    }
}

/// What scoring a document by its template gives.
enum Scored {
    /// The document, scored by the template.
    Read(Resolved),
    /// The document as it was, and the parts the template needs.
    Needs(Resolved, BTreeSet<PackagePath>),
}

/// Gives `resolved`, the document at `path`, the rules of the response
/// processing template it names, the part at `target`.
fn score(
    mut resolved: Resolved,
    path: &PackagePath,
    target: &PackagePath,
    root: &mut RootParts,
    limits: Limits,
) -> Result<Scored, Box<Unreadable>> {
    if root.absent.contains(target) {
        // The document names the template that its location resolved to.
        let (template, location) = resolved.document.own_template().unwrap_or_default();
        return Err(Unreadable::template(path, &template, location.as_deref()).into());
    }
    let needed = root.read_template(target, limits)?;
    let Some(processing) = root.templates.get(target) else {
        return Ok(Scored::Needs(resolved, needed));
    };
    if let Document::Item(item) = &mut resolved.document {
        documents::score_by(item, processing).map_err(|error| Unreadable::scored(path, error))?;
    }
    Ok(Scored::Read(resolved))
}

impl RootParts {
    /// Reads the rules of the response processing template that is the part
    /// at `target`, its inclusions resolved, or returns the parts it needs
    /// to be read, none once it is.
    fn read_template(
        &mut self,
        target: &PackagePath,
        limits: Limits,
    ) -> Result<BTreeSet<PackagePath>, Box<Unreadable>> {
        if self.templates.contains_key(target) {
            return Ok(BTreeSet::new());
        }
        let Some(part) = self.parts.get(target) else {
            return Ok(BTreeSet::from([target.clone()]));
        };
        let bytes = part.bytes();
        let text = std::str::from_utf8(&bytes).map_err(|error| {
            let detail = "the response processing template is not UTF-8".to_owned();
            Unreadable::in_file(target, detail, log::chain(&error))
        })?;
        let mut tree =
            xml::parse(text).map_err(|error| Unreadable::invalid_template(target, error))?;
        let included = match self.included(&tree, target) {
            Ok(included) => included,
            Err(needed) => return Ok(needed),
        };
        resolve_inclusions(&mut tree, target, &included, limits).map_err(|error| {
            Unreadable::files(
                "the inclusions of the item's response processing template do not resolve within its root; errors lists each",
                error,
            )
        })?;
        let processing = ResponseProcessing::read_tree(&tree)
            .map_err(|error| Unreadable::invalid_template(target, error))?;
        self.templates.insert(target.clone(), processing);
        Ok(BTreeSet::new())
    }

    /// The parts that the inclusions of `tree`, the document at `path`,
    /// name, at any depth, alone, so that resolving them costs nothing for
    /// the other parts of the root.
    ///
    /// # Errors
    ///
    /// Returns those named that are neither read nor known to be absent.
    fn included(
        &self,
        tree: &Element,
        path: &PackagePath,
    ) -> Result<BTreeMap<PackagePath, PackagedFile>, BTreeSet<PackagePath>> {
        let Included { found, missing } = included(tree, path, |target| {
            self.parts.get(target).map(PackagedFile::bytes)
        });
        let needed: BTreeSet<PackagePath> = missing
            .into_iter()
            .filter(|target| !self.absent.contains(target))
            .collect();
        if !needed.is_empty() {
            return Err(needed);
        }
        Ok(found
            .into_iter()
            .filter_map(|target| {
                let part = self.parts.get(&target)?.clone();
                Some((target, part))
            })
            .collect())
    }
}

/// Why a document does not read with its parts: the problem refusing it
/// as submitted, and the reason logged for it as stored.
struct Unreadable {
    problem: ApiError,
    reason: String,
}

impl Unreadable {
    /// The document does not parse, or does not read as content.
    fn document(error: DocumentError) -> Self {
        let reason = log::chain(&error);
        Self {
            problem: documents::invalid(error),
            reason,
        }
    }

    /// Files the document includes, or the inclusions themselves, are at
    /// fault, as `error` lists by file, which `detail` introduces.
    fn files(detail: &str, error: PackageError) -> Self {
        let reason = log::chain(&error);
        Self {
            problem: packages::file_problems(detail, error),
            reason,
        }
    }

    /// The item at `path` names `template`, which is not standard, at
    /// `location`, which names no part of its root.
    fn template(path: &PackagePath, template: &str, location: Option<&str>) -> Self {
        let detail = match location {
            Some(location) => format!(
                "the response processing template {template} is not standard, and its template-location {location} names no part of the root"
            ),
            None => format!(
                "the response processing template {template} is not standard, and no template-location names it"
            ),
        };
        Self::in_file(path, detail.clone(), detail)
    }

    /// The item at `path`, scored by its template, is invalid.
    fn scored(path: &PackagePath, error: DocumentError) -> Self {
        Self::violations(
            path,
            "the item is invalid scored by the response processing template it names; errors lists each violation",
            error,
        )
    }

    /// The response processing template at `path` does not parse, or does
    /// not read as one.
    fn invalid_template(path: &PackagePath, error: DocumentError) -> Self {
        Self::violations(
            path,
            "the item's response processing template is invalid; errors lists each violation",
            error,
        )
    }

    /// The file at `path` violates what `error` lists, as `detail` states.
    fn violations(path: &PackagePath, detail: &str, error: DocumentError) -> Self {
        let reason = log::chain(&error);
        let omitted = error.omitted();
        Self {
            problem: ApiError::new(Code::InvalidContent, detail)
                .with_errors(
                    error
                        .into_iter()
                        .map(|diagnostic| Invalid::file_diagnostic(path.as_str(), &diagnostic)),
                )
                .with_omitted(omitted),
            reason,
        }
    }

    /// The part or document at `path` is at fault, as `detail` states.
    fn in_file(path: &PackagePath, detail: String, reason: String) -> Self {
        Self {
            problem: ApiError::new(
                Code::InvalidContent,
                "the document does not read with the parts of its root; errors names the file at fault",
            )
            .with_errors([Invalid::file(path.as_str(), None, detail)]),
            reason,
        }
    }
}
