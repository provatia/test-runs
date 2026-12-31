//! What a version of a test holds in an earlier version than the item bank
//! has, such as a question that was corrected since.

use provatia_kernel_client::{Client, ListQuery, TestId};
use serde::Serialize;
use utoipa::ToSchema;

use super::ContentKind;
use crate::api::kernel;
use crate::api::problem::ApiError;

/// A question, a passage, or a section, such as a question set, of which a
/// version of a test holds an earlier version than the item bank has.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub(crate) struct SupersededContent {
    /// Its identifier in the kernel, with the prefix of its kind.
    id: String,
    /// Whether it is an item, a stimulus, or a section.
    pub(crate) kind: ContentKind,
    /// The number of the version the test holds, the earliest of several.
    #[schema(minimum = 1)]
    version: u32,
    /// The number of its latest version; for a passage, the latest that the
    /// questions about it find.
    #[schema(minimum = 2)]
    latest_version: u32,
    /// Its title, as the test holds it, for a request with `content:read`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub(crate) title: Option<String>,
}

/// What version `version` of `test` holds in an earlier version than there is,
/// as `client` reads it.
pub(crate) async fn list(
    client: &Client,
    test: &TestId,
    version: u32,
) -> Result<Vec<SupersededContent>, ApiError> {
    let (mut superseded, mut cursor) = (Vec::new(), None);
    loop {
        let query = ListQuery {
            limit: None,
            cursor: cursor.as_ref(),
        };
        let page = client.list_superseded_content(test, version, &query).await;
        let page = page.map_err(|error| kernel::failure(&error))?;
        superseded.extend(page.data.into_iter().map(|content| SupersededContent {
            id: content.id.to_string(),
            kind: ContentKind::of_kernel(content.kind),
            version: content.version,
            latest_version: content.latest_version,
            title: Some(content.title),
        }));
        cursor = page.next_cursor;
        if cursor.is_none() {
            return Ok(superseded);
        }
    }
}
