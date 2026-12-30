//! The messages of the kernel's API: the types that `build.rs` writes from its
//! description, one for each schema that a management endpoint names, and what
//! they need beside. A type ignores a member that it does not name, so a later
//! kernel may add some.

#![allow(
    clippy::pedantic,
    missing_docs,
    rustdoc::all,
    reason = "the text of the types is that of the API's description, which leaves out what a name says"
)]

use std::borrow::Borrow;
use std::collections::BTreeMap;
use std::fmt;
use std::ops::Deref;

use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize, Serializer};
use time::OffsetDateTime;

use crate::client::QtiValue;
use crate::identifiers::{CandidateId, QtiIdentifier, identifier};

include!(concat!(env!("OUT_DIR"), "/messages.rs"));

/// A text that authenticates whoever has it, which its `Debug` form omits.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Secret(pub String);

impl Deref for Secret {
    type Target = str;

    fn deref(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(..)")
    }
}

/// Writes the time that a merge patch sets, or the `null` that removes one.
fn patch<S: Serializer>(
    time: &Option<Option<OffsetDateTime>>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    time::serde::rfc3339::option::serialize(&time.flatten(), serializer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_that_a_later_kernel_added_is_read_and_written_as_it_is() {
        let scopes = r#"["content:read","reports:read"]"#;
        let read: Vec<Scope> = serde_json::from_str(scopes).expect("scopes");
        assert_eq!(
            read,
            [Scope::ContentRead, Scope::Other("reports:read".to_owned())]
        );
        assert_eq!(serde_json::to_string(&read).expect("scopes"), scopes);
        assert_eq!(read[1].as_str(), "reports:read");
    }

    #[test]
    fn a_change_leaves_out_what_it_keeps_and_nulls_what_it_removes() {
        let ends_at = OffsetDateTime::UNIX_EPOCH;
        for (change, written) in [
            (None, "{}"),
            (Some(None), r#"{"ends_at":null}"#),
            (Some(Some(ends_at)), r#"{"ends_at":"1970-01-01T00:00:00Z"}"#),
        ] {
            let update = UpdateDelivery {
                ends_at: change,
                ..UpdateDelivery::default()
            };
            assert_eq!(serde_json::to_string(&update).expect("a change"), written);
        }
    }

    #[test]
    fn a_secret_is_written_to_no_log() {
        let token: CandidateSessionToken =
            serde_json::from_str(r#"{ "token": "a-secret" }"#).expect("a token");
        assert_eq!(&*token.token, "a-secret");
        assert!(!format!("{token:?}").contains("a-secret"));
    }
}
