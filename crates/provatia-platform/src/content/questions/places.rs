//! Where the documents of questions and passages stand in the kernel, a path
//! of a root, against which the files that their texts name resolve; and
//! reading them there.

use std::fmt::Display;

use provatia_api::{InvalidField, RequestError};
use provatia_authoring::questions::Obstacle;
use provatia_kernel_client::{Client, ContentId, RootId};
use provatia_qti::Identifier;
use serde_json::json;

use crate::api::problem::{ApiError, Code, ProblemEntry};
use crate::content::endpoints::{missing, read_failure};

/// The place of a document, and the QTI identifier it declares.
#[derive(Debug, Clone)]
pub(crate) struct Place {
    pub(crate) root: RootId,
    /// The path of the document within it.
    pub(crate) path: String,
    /// The QTI identifier.
    pub(crate) identifier: Identifier,
}

impl Place {
    /// The place in `root` of the new document `identifier`.
    pub(crate) fn new(root: RootId, identifier: Identifier) -> Self {
        Self {
            root,
            path: format!("{identifier}.xml"),
            identifier,
        }
    }

    /// The place at `path` of `root` of a document that the kernel holds,
    /// which declares `identifier`.
    ///
    /// # Errors
    ///
    /// Answers 500 for what is no QTI identifier.
    pub(crate) fn of_kernel(
        root: RootId,
        path: String,
        identifier: String,
    ) -> Result<Self, ApiError> {
        let identifier = Identifier::try_from(identifier).map_err(|identifier| {
            ApiError::internal(
                "the kernel holds a document without a QTI identifier",
                [("identifier", json!(identifier.to_string()))],
            )
        })?;
        Ok(Self {
            root,
            path,
            identifier,
        })
    }

    /// The directory of the document within the root, empty or with a `/` at
    /// its end.
    pub(crate) fn directory(&self) -> &str {
        let end = self.path.rfind('/').map_or(0, |slash| slash + 1);
        &self.path[..end]
    }
}

/// The refusal of the member `field`, which names no root of the item bank.
pub(crate) fn no_root(field: &str) -> ApiError {
    let invalid = InvalidField::new(field, "is no root of the item bank");
    RequestError::Invalid(vec![invalid]).into()
}

/// Version `version` of `id`, an item or a stimulus, or its latest without
/// one, asked of the kernel with `client`: its number, its place, and what
/// `read` makes of its document.
///
/// # Errors
///
/// Answers 404 for a version the item bank lacks, and 409 for one that holds
/// more than `read` can say, which it names.
pub(crate) async fn read<I: Copy + Display, T>(
    client: &Client,
    id: I,
    version: Option<u32>,
    read: impl FnOnce(&str) -> Result<T, Vec<Obstacle>>,
) -> Result<((I, u32), Place, T), ApiError> {
    let content = ContentId::from(id.to_string());
    let (version, place) = held(client, &content, version).await?;
    let document = client
        .read_content_version(&content, version)
        .await
        .map_err(|error| read_failure(&error, &content, version))?;
    let held = read(&document).map_err(|obstacles| {
        let detail = format!("version {version} of {id} holds what cannot be changed here");
        let named = obstacles.iter().map(|obstacle| ProblemEntry::File {
            file: place.path.clone(),
            line: None,
            column: None,
            detail: obstacle.to_string(),
        });
        ApiError::new(Code::QuestionNotEditable, detail).with_errors(named)
    })?;
    Ok(((id, version), place, held))
}

/// The place of version `changed` of `id`, that of its latest version, which an
/// import may have stored elsewhere, and what `read` makes of the document of
/// the latest. A change of that version is stored at the second place, where
/// what refers to `id` finds it.
///
/// # Errors
///
/// As [`read`], for either version.
pub(crate) async fn read_latest<I: Copy + Display, T>(
    client: &Client,
    id: I,
    changed: u32,
    read: impl Fn(&str) -> Result<T, Vec<Obstacle>>,
) -> Result<([Place; 2], T), ApiError> {
    let ((_, latest), place, held) = self::read(client, id, None, &read).await?;
    let begun = if latest == changed {
        place.clone()
    } else {
        self::read(client, id, Some(changed), &read).await?.1
    };
    Ok(([begun, place], held))
}

/// The number of version `version`, or of the latest without one, of
/// `content`, and its place, asked of the kernel with `client`.
///
/// # Errors
///
/// Answers 404 for what the item bank does not hold, or returns the failure of
/// the kernel.
async fn held(
    client: &Client,
    content: &ContentId,
    version: Option<u32>,
) -> Result<(u32, Place), ApiError> {
    let held = match version {
        None => client.get_content(content).await,
        Some(version) => client.get_content_as_of(content, version).await,
    }
    .map_err(|error| match version {
        None => missing(&error, content),
        Some(version) => read_failure(&error, content, version),
    })?;
    let place = Place::of_kernel(held.root, held.path, held.qti_identifier)?;
    Ok((held.version, place))
}
