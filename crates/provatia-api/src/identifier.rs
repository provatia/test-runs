//! Identifiers of resources: a UUIDv7 written as `<prefix>_<base32>`. The
//! prefix names the type, and an identifier of one type is never accepted
//! for another.
//!
//! The base32 is Crockford's alphabet in lower case, 26 characters for 128
//! bits, which keeps the UUID's order, so the identifiers one process makes
//! sort in the order it made them. Across instances, whose clocks differ,
//! they sort by each instance's clock.

use std::borrow::Cow;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use thiserror::Error;
use utoipa::openapi::RefOr;
use utoipa::openapi::schema::{ObjectBuilder, Schema, Type};
use utoipa::{PartialSchema, ToSchema};
use uuid::Uuid;

const ALPHABET: &[u8; 32] = b"0123456789abcdefghjkmnpqrstvwxyz";
const LENGTH: usize = 26;

/// A type of resource an API identifies: what its identifiers are written
/// with and how its description names them.
pub trait Resource {
    /// The prefix of the written form, such as `ten`.
    const PREFIX: &'static str;
    /// What the identifier names, with its article, such as `a tenant`.
    const NAME: &'static str;
    /// The name of the identifier's schema in the API description, such as
    /// `TenantId`.
    const SCHEMA: &'static str;
}

/// Defines a resource: an uninhabited type named `$resource`, with the
/// visibility `$vis`, that implements [`Resource`] with the prefix
/// `$prefix`, what it is, `$what`, and the name of its identifier's schema,
/// `$schema`.
///
/// # Examples
///
/// ```
/// use provatia_api::{Id, Resource};
///
/// provatia_api::resource!(pub Organization, "org", "an organisation", "OrganizationId");
///
/// assert_eq!(Organization::NAME, "an organisation");
/// assert!(Id::<Organization>::generate().to_string().starts_with("org_"));
/// ```
#[macro_export]
macro_rules! resource {
    ($vis:vis $resource:ident, $prefix:literal, $what:literal, $schema:literal) => {
        #[doc = concat!("What `", $schema, "` identifies: ", $what, ".")]
        #[derive(Debug)]
        $vis enum $resource {}

        impl $crate::Resource for $resource {
            const PREFIX: &'static str = $prefix;
            const NAME: &'static str = $what;
            const SCHEMA: &'static str = $schema;
        }
    };
}

/// The identifier of a resource of the type `R`.
///
/// # Examples
///
/// ```
/// use provatia_api::{Id, Resource};
///
/// enum Tenant {}
///
/// impl Resource for Tenant {
///     const PREFIX: &'static str = "ten";
///     const NAME: &'static str = "a tenant";
///     const SCHEMA: &'static str = "TenantId";
/// }
///
/// let tenant = Id::<Tenant>::generate();
/// let written = tenant.to_string();
/// assert!(written.starts_with("ten_") && written.len() == 30);
/// assert_eq!(written.parse::<Id<Tenant>>(), Ok(tenant));
/// ```
pub struct Id<R> {
    uuid: Uuid,
    resource: PhantomData<fn() -> R>,
}

impl<R: Resource> Id<R> {
    /// The prefix of the identifier's written form.
    pub const PREFIX: &'static str = R::PREFIX;

    /// A new identifier, later in order than every identifier this process
    /// made before it.
    #[must_use]
    pub fn generate() -> Self {
        Self::from(Uuid::now_v7())
    }

    /// The UUID, as stored in the database.
    #[must_use]
    pub const fn uuid(self) -> Uuid {
        self.uuid
    }
}

impl<R> Clone for Id<R> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<R> Copy for Id<R> {}

impl<R> PartialEq for Id<R> {
    fn eq(&self, other: &Self) -> bool {
        self.uuid == other.uuid
    }
}

impl<R> Eq for Id<R> {}

impl<R> PartialOrd for Id<R> {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl<R> Ord for Id<R> {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.uuid.cmp(&other.uuid)
    }
}

impl<R> Hash for Id<R> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.uuid.hash(state);
    }
}

impl<R: Resource> fmt::Debug for Id<R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

/// The identifier of the UUID `uuid`, as stored in the database.
impl<R> From<Uuid> for Id<R> {
    fn from(uuid: Uuid) -> Self {
        Self {
            uuid,
            resource: PhantomData,
        }
    }
}

impl<R: Resource> fmt::Display for Id<R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&written_identifier(R::PREFIX, self.uuid))
    }
}

impl<R: Resource> FromStr for Id<R> {
    type Err = ResourceIdError;

    fn from_str(text: &str) -> Result<Self, ResourceIdError> {
        let rest = text
            .strip_prefix(R::PREFIX)
            .and_then(|rest| rest.strip_prefix('_'))
            .ok_or(ResourceIdError::WrongType {
                expected: R::NAME,
                prefix: R::PREFIX,
            })?;
        base32_decode(rest)
            .map(Self::from)
            .ok_or(ResourceIdError::Malformed)
    }
}

impl<R: Resource> PartialSchema for Id<R> {
    fn schema() -> RefOr<Schema> {
        ObjectBuilder::new()
            .schema_type(Type::String)
            .pattern(Some(format!(
                "^{}_[0-7][0-9a-hjkmnp-tv-z]{{25}}$",
                R::PREFIX
            )))
            .description(Some(format!("The identifier of {}.", R::NAME)))
            .into()
    }
}

impl<R: Resource> ToSchema for Id<R> {
    fn name() -> Cow<'static, str> {
        Cow::Borrowed(R::SCHEMA)
    }
}

impl<'de, R: Resource> Deserialize<'de> for Id<R> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = Cow::<'de, str>::deserialize(deserializer)?;
        text.parse().map_err(serde::de::Error::custom)
    }
}

impl<R: Resource> Serialize for Id<R> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

/// `uuid` written as `<prefix>_<base32>`, for a type known only by its
/// prefix.
///
/// # Examples
///
/// ```
/// use uuid::Uuid;
///
/// assert_eq!(
///     provatia_api::written_identifier("ten", Uuid::nil()),
///     "ten_00000000000000000000000000"
/// );
/// ```
#[must_use]
pub fn written_identifier(prefix: &str, uuid: Uuid) -> String {
    format!("{prefix}_{}", base32_encode(uuid))
}

/// `uuid` in base32, 26 characters, which sort as the UUIDs do.
pub(crate) fn base32_encode(uuid: Uuid) -> String {
    let mut value = uuid.as_u128();
    let mut digits = [0u8; LENGTH];
    for digit in digits.iter_mut().rev() {
        // Masked to five bits, the value indexes the alphabet whole.
        *digit = ALPHABET[(value & 31) as usize];
        value >>= 5;
    }
    digits.iter().map(|&byte| char::from(byte)).collect()
}

/// The UUID that `text`, 26 base32 characters, encodes; `None` when they are
/// not valid base32 of a UUID.
///
/// # Examples
///
/// ```
/// use uuid::Uuid;
///
/// assert_eq!(provatia_api::base32_decode("00000000000000000000000000"), Some(Uuid::nil()));
/// assert_eq!(provatia_api::base32_decode("ilou"), None);
/// ```
#[must_use]
pub fn base32_decode(text: &str) -> Option<Uuid> {
    if text.len() != LENGTH {
        return None;
    }
    let mut value: u128 = 0;
    for (index, byte) in text.bytes().enumerate() {
        let digit = ALPHABET.iter().position(|&candidate| candidate == byte)?;
        if index == 0 && digit > 7 {
            return None;
        }
        value = (value << 5) | u128::try_from(digit).ok()?;
    }
    Some(Uuid::from_u128(value))
}

/// A string that is not the identifier of a resource of the type expected,
/// and so names no resource.
#[derive(Debug, PartialEq, Error)]
pub enum ResourceIdError {
    /// The string has the prefix of another type, or none.
    #[error("expected the identifier of {expected}, which begins with {prefix}_")]
    WrongType {
        /// The type expected, with its article, such as `a tenant`.
        expected: &'static str,
        /// The prefix expected, such as `ten`.
        prefix: &'static str,
    },
    /// The part after the prefix is not 26 characters of the alphabet.
    #[error("the identifier is malformed")]
    Malformed,
}

#[cfg(test)]
mod tests {
    use super::*;

    enum Tenant {}

    impl Resource for Tenant {
        const PREFIX: &'static str = "ten";
        const NAME: &'static str = "a tenant";
        const SCHEMA: &'static str = "TenantId";
    }

    enum Credential {}

    impl Resource for Credential {
        const PREFIX: &'static str = "crd";
        const NAME: &'static str = "an API credential";
        const SCHEMA: &'static str = "CredentialId";
    }

    #[test]
    fn identifiers_round_trip_and_sort_by_creation() {
        let first = Id::<Tenant>::generate();
        let second = Id::<Tenant>::generate();
        let written = first.to_string();
        assert!(
            written.starts_with("ten_") && written.len() == 30,
            "{written}"
        );
        assert_eq!(written.parse::<Id<Tenant>>(), Ok(first));
        assert!(first.to_string() < second.to_string());
    }

    #[test]
    fn an_identifier_of_another_type_or_malformed_is_rejected() {
        let credential = Id::<Credential>::generate().to_string();
        assert_eq!(
            credential.parse::<Id<Tenant>>(),
            Err(ResourceIdError::WrongType {
                expected: "a tenant",
                prefix: "ten"
            })
        );
        for malformed in [
            "ten_0000",
            "ten_z0000000000000000000000000",
            "ten_ilou0000000000000000000000",
        ] {
            assert_eq!(
                malformed.parse::<Id<Tenant>>(),
                Err(ResourceIdError::Malformed),
                "{malformed}"
            );
        }
    }

    #[test]
    fn a_prefix_that_begins_another_is_not_the_other_prefix() {
        assert_eq!(
            "tenx_00000000000000000000000000".parse::<Id<Tenant>>(),
            Err(ResourceIdError::WrongType {
                expected: "a tenant",
                prefix: "ten"
            })
        );
    }

    #[test]
    fn the_extreme_values_encode() {
        assert_eq!(base32_encode(Uuid::nil()), "00000000000000000000000000");
        assert_eq!(base32_encode(Uuid::max()), "7zzzzzzzzzzzzzzzzzzzzzzzzz");
        assert_eq!(
            base32_decode("7zzzzzzzzzzzzzzzzzzzzzzzzz"),
            Some(Uuid::max())
        );
    }

    #[test]
    fn the_schema_is_named_and_patterned_by_the_resource() {
        assert_eq!(Id::<Tenant>::name(), "TenantId");
        let RefOr::T(Schema::Object(schema)) = Id::<Tenant>::schema() else {
            panic!("the schema is an object schema");
        };
        assert_eq!(
            schema.pattern.as_deref(),
            Some("^ten_[0-7][0-9a-hjkmnp-tv-z]{25}$")
        );
        assert_eq!(
            schema.description.as_deref(),
            Some("The identifier of a tenant.")
        );
    }
}
