//! The content repository: roots, and the items, tests, sections, and
//! stimuli at paths within them, with each instance's cache of the content
//! attempts read.

/// The column `topic` of a query of content objects `o`: the topic of an
/// item that has one.
macro_rules! topic_of_object {
    () => {
        "(SELECT t.topic FROM topics t
          WHERE t.tenant_id = o.tenant_id AND t.topic_id = o.topic_id) AS topic"
    };
}

/// The number of the version that the path `p`, a row of `root_paths` that
/// holds a content object, holds: the one placed there, or the latest stored
/// there, or else the latest stored where the version lies that an import found
/// its document to be already.
macro_rules! held_version {
    () => {
        "coalesce(p.placed_version, (
             SELECT max(stored.version) FROM content_versions stored
             WHERE stored.tenant_id = p.tenant_id AND stored.content_id = p.content_id
               AND stored.root_id = p.root_id AND stored.path = p.path), (
             SELECT max(stored.version)
             FROM content_versions found
             JOIN content_versions stored USING (tenant_id, content_id, root_id, path)
             WHERE found.tenant_id = p.tenant_id AND found.content_id = p.content_id
               AND found.version = p.unchanged_version))"
    };
}

/// A query selecting content objects `o`, each as of the latest of its
/// versions `v` that meet the further condition `$as_of`, with the
/// conditions and the order that follow it.
macro_rules! select_objects {
    ($as_of:literal, $($rest:literal),+) => {
        concat!(
            "SELECT o.content_id AS id, o.kind, o.qti_identifier, o.interactions, o.maximum_score,
                    o.answer_scores, o.external_scored, ",
            topic_of_object!(),
            ", held.title, held.version, held.root_id AS root, held.path, held.key_fault,
                    held.companion_materials, o.created_at
             FROM content_objects o
             CROSS JOIN LATERAL (
                 SELECT v.version, v.root_id, v.path, v.title, v.key_fault, v.companion_materials
                 FROM content_versions v
                 WHERE v.tenant_id = o.tenant_id AND v.content_id = o.content_id ",
            $as_of,
            " ORDER BY v.version DESC LIMIT 1
             ) held ",
            $($rest),+
        )
    };
}

pub(crate) mod assets;
pub(crate) mod cache;
pub(crate) mod cached_test;
pub(crate) mod changed_documents;
pub(crate) mod creation;
pub(crate) mod deletion;
pub(crate) mod deliveries;
pub(crate) mod description;
mod documents;
pub(crate) mod exports;
mod interactions;
mod item_summary;
pub(crate) mod listing;
pub(crate) mod modules;
pub(crate) mod objects;
pub(crate) mod packages;
pub(crate) mod pins;
pub(crate) mod presented;
mod references;
pub(crate) mod referrers;
pub(crate) mod roots;
pub(crate) mod section_files;
pub(crate) mod superseded;
pub(crate) mod test_content;
pub(crate) mod tests_at_hand;
pub(crate) mod topics;
pub(crate) mod versions;

use provatia_qti_package::{MANIFEST, package_path};
use serde::Deserialize;
use unicode_normalization::UnicodeNormalization;
use uuid::Uuid;

use crate::api::problem::{ApiError, Invalid};
use crate::id::{ContentId, RootId};

pub(crate) use item_summary::SCORE;

/// A root and a path within it.
#[derive(Debug, Clone, sqlx::FromRow)]
pub(crate) struct Location {
    #[sqlx(rename = "root_id", try_from = "Uuid")]
    pub(crate) root: RootId,
    pub(crate) path: String,
}

/// The root and path a document or an asset is created at, as the query
/// gives them.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct LocationQuery {
    /// The root it is placed in.
    #[param(required = true, value_type = RootId)]
    root: Option<String>,
    /// Its path within the root, in canonical form: relative, with `/`
    /// between its segments, of at most 1,024 bytes in Unicode Normalization
    /// Form C, and without an empty, `.`, or `..` segment, a `\`, a `:`, or a
    /// control character; and not `imsmanifest.xml`, where a package holds its
    /// manifest. The refusal of a path in another form names the canonical
    /// one.
    #[param(required = true, value_type = String)]
    path: Option<String>,
}

impl LocationQuery {
    /// The location, or a problem listing each missing or invalid field.
    pub(super) fn validate(self) -> Result<Location, ApiError> {
        let root = required_parameter(self.root)
            .and_then(|root| root.parse::<RootId>().map_err(|error| error.to_string()));
        let path = required_parameter(self.path).and_then(canonical_path);
        match (root, path) {
            (Ok(root), Ok(path)) => Ok(Location { root, path }),
            (root, path) => Err(ApiError::invalid_request(
                [
                    root.err().map(|detail| Invalid::field("root", detail)),
                    path.err().map(|detail| Invalid::field("path", detail)),
                ]
                .into_iter()
                .flatten()
                .collect(),
            )),
        }
    }
}

/// `text` in Unicode Normalization Form C, in which each path of a root is
/// stored: a browser resolves a reference between two files as it is
/// spelled, and a topic is compared by it.
pub(crate) fn nfc(text: &str) -> String {
    text.nfc().collect()
}

/// The problem of `id`, which names no content object of the tenant.
fn not_found(id: ContentId) -> ApiError {
    ApiError::not_found(format!("no {} has the identifier {id}", id.kind.name()))
}

fn required_parameter(value: Option<String>) -> Result<String, String> {
    value.ok_or_else(|| "is required".to_owned())
}

/// The path, if it is a package path in canonical form that a package leaves
/// free.
fn canonical_path(path: String) -> Result<String, String> {
    match package_path(&path) {
        Some(canonical) if canonical.as_str() == MANIFEST => {
            Err("is where a content package holds its manifest".to_owned())
        }
        Some(canonical) if canonical.as_str() == path => Ok(path),
        Some(canonical) => Err(format!("is not in canonical form, which is {canonical}")),
        None => Err(
            "must be a relative path of at most 1,024 bytes that stays within the root".to_owned(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::canonical_path;

    #[test]
    fn a_path_in_another_form_is_refused_with_the_canonical_one() {
        for (sent, canonical) in [
            ("images//mars.png", "images/mars.png"),
            ("./images/mars.png", "images/mars.png"),
            ("images/pe\u{301}tanque.png", "images/p\u{e9}tanque.png"),
        ] {
            assert_eq!(
                canonical_path(sent.to_owned()),
                Err(format!("is not in canonical form, which is {canonical}")),
                "{sent}"
            );
            assert_eq!(
                canonical_path(canonical.to_owned()),
                Ok(canonical.to_owned())
            );
        }
    }
}
