//! Where the documents of questions and passages stand in the kernel, a path
//! of a root, against which the files that their texts name resolve; and
//! reading them there.

use std::fmt::Display;

use provatia_api::{InvalidField, RequestError};
use provatia_kernel_client::{Client, ContentDescription, ContentObject, ResourceId, RootId};
use provatia_qti::Identifier;
use serde_json::json;

use super::documents::Obstacle;
use crate::api::problem::{ApiError, Code, ProblemEntry};
use crate::content::endpoints::{missing, read_failure};
use crate::content::{ContentKind, previews};

/// The place of a document, and the QTI identifier it declares.
#[derive(Debug, Clone)]
pub(crate) struct Place {
    /// The root.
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

/// Version `version` of `id`, an item or a stimulus as `kind` says, or its
/// latest without one, asked of the kernel with `client`: its number, its
/// place, and what `read` makes of its document.
///
/// # Errors
///
/// Answers 404 for a version the item bank lacks, and 409 for one that holds
/// more than `read` can say, which it names.
pub(crate) async fn read<I: Copy + Display, T>(
    client: &Client,
    (kind, id): (ContentKind, I),
    version: Option<u32>,
    read: impl FnOnce(&str) -> Result<T, Vec<Obstacle>>,
) -> Result<((I, u32), Place, T), ApiError> {
    let content = ResourceId::from(id.to_string());
    let (version, place) = held(client, (kind, &content), version).await?;
    let document = client
        .read_content_version(kind.of_kernel(), &content, version)
        .await
        .map_err(|error| read_failure(&error, &content, version))?;
    let refused = |obstacles: Vec<String>| {
        let detail = format!("version {version} of {id} holds what cannot be changed here");
        let named = obstacles.into_iter().map(|detail| ProblemEntry::File {
            file: place.path.clone(),
            line: None,
            column: None,
            detail,
        });
        ApiError::new(Code::QuestionNotEditable, detail).with_errors(named)
    };
    let document = document
        .and_then(|document| String::from_utf8(document).ok())
        .ok_or_else(|| refused(vec!["the document is longer than 2 MiB".to_owned()]))?;
    let held = read(&document)
        .map_err(|obstacles| refused(obstacles.iter().map(ToString::to_string).collect()))?;
    Ok(((id, version), place, held))
}

/// The number of version `version`, or of the latest without one, of
/// `content`, an item or a stimulus as `kind` says, and its place, asked of
/// the kernel with `client`.
///
/// # Errors
///
/// Answers 404 for what the item bank does not hold, which the item of a
/// preview is part of, or returns the failure of the kernel.
async fn held(
    client: &Client,
    (kind, content): (ContentKind, &ResourceId),
    version: Option<u32>,
) -> Result<(u32, Place), ApiError> {
    let (version, root, path, identifier) = if let Some(version) = version {
        let ContentDescription {
            root,
            path,
            qti_identifier,
            ..
        } = client
            .describe_content_version(kind.of_kernel(), content, version)
            .await
            .map_err(|error| read_failure(&error, content, version))?;
        (version, root, path, qti_identifier.as_str().to_owned())
    } else {
        let ContentObject {
            version,
            root,
            path,
            qti_identifier,
            ..
        } = client
            .get_content(kind.of_kernel(), content)
            .await
            .map_err(|error| missing(&error, content))?;
        (version, root, path, qti_identifier)
    };
    if previews::is_name(&identifier) {
        return Err(ApiError::not_found(format!("{content} is of a preview")));
    }
    Ok((version, Place::of_kernel(root, path, identifier)?))
}
