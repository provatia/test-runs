//! The files that the adaptive sections of a test name, which their CAT
//! engines are sent and no candidate: refused as the version is stored unless
//! each is an asset small enough, and found again as a delivery is created.

use std::collections::BTreeMap;

use uuid::Uuid;

use super::test_content::{AdaptiveSection, SectionFile};
use super::{Location, assets};
use crate::api::problem::{ApiError, Code, Invalid};
use crate::database::Transaction;
use crate::id::AssetId;
use crate::storage::AssetObject;

/// The largest file of an adaptive section that Create Section sends, in
/// bytes: creating a delivery holds the files of its sections in memory.
pub(crate) const MAX_SECTION_FILE_BYTES: i64 = 16 * 1024 * 1024;

/// An adaptive section of a test version, with the stored files its
/// selection names, read when the delivery is to be created.
#[derive(Debug)]
pub(crate) struct SectionSource {
    pub(crate) section: AdaptiveSection,
    pub(crate) settings: Option<AssetObject>,
    pub(crate) usagedata: Option<AssetObject>,
    pub(crate) metadata: Option<AssetObject>,
    /// The bytes of the files together.
    pub(crate) bytes: usize,
}

/// Records that `sections`, the adaptive sections of test versions being
/// stored, name the files of their selections ([`assets::mark_named`]), each
/// an asset of its root of at most [`MAX_SECTION_FILE_BYTES`], so that a
/// delivery of the version can send the file to the section's CAT engine. An
/// asset is never replaced, and stays while its root holds a version, so a
/// delivery finds the files.
///
/// # Errors
///
/// Refuses the versions with `invalid_content`, each file that is no such
/// asset in `errors`.
pub(super) async fn record(
    transaction: &mut Transaction,
    sections: &[AdaptiveSection],
) -> Result<(), ApiError> {
    let files: Vec<&SectionFile> = sections.iter().flat_map(AdaptiveSection::files).collect();
    let problems: Vec<Invalid> = stored_files(transaction, &files)
        .await?
        .into_iter()
        .filter_map(Result::err)
        .collect();
    if !problems.is_empty() {
        return Err(ApiError::new(
            Code::InvalidContent,
            "files the adaptive sections of the test name cannot be sent to their CAT engines; errors lists each",
        )
        .with_errors(problems));
    }
    let locations = files.iter().filter_map(|file| file.location.as_ref());
    let named: Vec<AssetId> = locations
        .map(|location| assets::id_at(location.root, &location.path))
        .collect();
    Ok(assets::mark_named(transaction, &named).await?)
}

/// The sources of `sections`, the adaptive sections of a test version: the
/// asset each file their selections name is stored as, which [`record`] found
/// when the version was stored.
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
