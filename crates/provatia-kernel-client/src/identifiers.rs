//! The identifiers the API writes, and a page of a list.

use std::borrow::Borrow;
use std::fmt;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// Defines an identifier type: text the kernel or the client wrote, opaque
/// to the client.
macro_rules! identifier {
    ($(#[$attribute:meta])* $name:ident) => {
        $(#[$attribute])*
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            /// The identifier as it was written.
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl From<String> for $name {
            fn from(identifier: String) -> Self {
                Self(identifier)
            }
        }

        impl Borrow<str> for $name {
            fn borrow(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

identifier!(
    /// The identifier of a test, `tst_` and 26 characters.
    TestId
);
identifier!(
    /// The identifier of an item, `itm_` and 26 characters.
    ItemId
);
identifier!(
    /// The identifier of a section kept as a document of its own, `sec_`
    /// and 26 characters.
    SectionId
);
identifier!(
    /// The identifier of a shared stimulus, `stm_` and 26 characters.
    StimulusId
);
identifier!(
    /// The identifier of a root, which holds documents and assets at paths,
    /// `rot_` and 26 characters.
    RootId
);
identifier!(
    /// The identifier of a delivery, `dlv_` and 26 characters.
    DeliveryId
);
identifier!(
    /// The identifier of an attempt, `att_` and 26 characters.
    AttemptId
);
identifier!(
    /// The identifier of a tenant, `ten_` and 26 characters.
    TenantId
);
identifier!(
    /// The identifier of a file a candidate uploaded, `fil_` and 26
    /// characters.
    FileId
);
identifier!(
    /// The identifier of an erasure of a candidate, `ers_` and 26
    /// characters.
    ErasureId
);
identifier!(
    /// The identifier of an API credential, `crd_` and 26 characters.
    CredentialId
);
identifier!(
    /// The identifier of the resource an event concerns, with the prefix of
    /// its type.
    ResourceId
);
identifier!(
    /// A position in the event log, after which a later read starts.
    EventPosition
);
identifier!(
    /// A QTI identifier: of a content object, or of a variable it declares.
    QtiIdentifier
);
identifier!(
    /// A candidate's identifier, as the client gives it to the kernel.
    CandidateId
);
identifier!(
    /// The position of a page in a list, after which the next page starts.
    Cursor
);

/// The identifier of a content object: that of its kind, such as a
/// [`TestId`], or a [`ResourceId`] of whichever kind it is.
pub trait ContentIdentifier: Borrow<str> + DeserializeOwned {}

impl ContentIdentifier for ItemId {}
impl ContentIdentifier for TestId {}
impl ContentIdentifier for SectionId {}
impl ContentIdentifier for StimulusId {}
impl ContentIdentifier for ResourceId {}

/// Which resource of a list leads.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ListOrder {
    /// The one created first.
    #[default]
    OldestFirst,
    /// The one created last.
    NewestFirst,
}

/// A page of a list.
#[derive(Debug, Deserialize)]
pub struct Page<T> {
    /// The resources of the page.
    pub data: Vec<T>,
    /// The cursor of the next page, when more resources follow.
    pub next_cursor: Option<Cursor>,
}
