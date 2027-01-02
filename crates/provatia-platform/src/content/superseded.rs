//! What a version of a test holds in an earlier version than the item bank
//! has, such as a question that was corrected since.

use provatia_kernel_client::{Client, ContentObject, ListQuery, TestId};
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
    /// The number of the latest version before `version` that the latest is
    /// again, with its text and files, as after an older package was imported
    /// again; absent where it is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 1)]
    restored_version: Option<u32>,
    /// Of a draft that offers an earlier version of its test, whether the
    /// latest version of the test holds it in its latest; absent otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    in_latest_test: Option<bool>,
    /// Its title, as the test holds it, for a request with `content:read`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub(crate) title: Option<String>,
}

impl SupersededContent {
    /// Says whether `latest`, the latest version of the test, holds it in its
    /// latest version.
    pub(crate) fn compare(&mut self, latest: &ContentObject<TestId>) {
        let items = latest.items.iter().flatten();
        let stimuli = latest.stimuli.iter().flatten();
        let sections = latest.sections.iter().flatten();
        let pins = (items.map(|pin| (pin.item.as_str(), pin.version)))
            .chain(stimuli.map(|pin| (pin.stimulus.as_str(), pin.version)))
            .chain(sections.map(|pin| (pin.section.as_str(), pin.version)));
        let held = (self.id.as_str(), self.latest_version);
        self.in_latest_test = Some(pins.into_iter().any(|pin| pin == held));
    }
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
            restored_version: content.restored_version,
            in_latest_test: None,
            title: Some(content.title),
        }));
        cursor = page.next_cursor;
        if cursor.is_none() {
            return Ok(superseded);
        }
    }
}
