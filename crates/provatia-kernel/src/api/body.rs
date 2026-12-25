//! Request bodies of the kernel's API: JSON bodies and merge patches as
//! `provatia_api` reads them, refused with the kernel's problems, and the
//! readers of members that hold a QTI identifier or an item key.

use provatia_qti::{Identifier, IdentifierError};
use provatia_qti_runtime::{ItemKey, ItemKeyError};
use serde_json::Value;

use super::problem::ApiError;

/// The members of a JSON object body, refused with the kernel's problems.
pub(crate) type Members = provatia_api::Members<ApiError>;
/// The members of a JSON merge patch, refused with the kernel's problems.
pub(crate) type MergePatch = provatia_api::MergePatch<ApiError>;

/// Reads a member that must be a QTI identifier.
///
/// # Errors
///
/// Says why the value is not a QTI identifier.
pub(crate) fn qti_identifier(value: &Value) -> Result<Identifier, String> {
    value
        .as_str()
        .ok_or_else(|| "must be a string".to_owned())?
        .parse()
        .map_err(|error: IdentifierError| format!("must be a QTI identifier: {error}"))
}

/// Reads a member that must be an item key, as an item view gives it.
///
/// # Errors
///
/// Says why the value is not an item key.
pub(crate) fn item_key(value: &Value) -> Result<ItemKey, String> {
    value
        .as_str()
        .ok_or_else(|| "must be a string".to_owned())?
        .parse()
        .map_err(|error: ItemKeyError| format!("must be an item key: {error}"))
}

#[cfg(test)]
mod tests {
    use provatia_api::member::{self, Enumeration};

    /// Asserts that the schema of `T` lists values, and that each reads as
    /// a value of `T`.
    fn assert_lists_its_values<T: Enumeration>() {
        let values = member::values::<T>();
        assert!(!values.is_empty(), "{}", std::any::type_name::<T>());
        for value in values {
            assert!(
                member::enumerated::<T>(&serde_json::Value::from(value.as_str())).is_ok(),
                "{value}"
            );
        }
    }

    #[test]
    fn each_enumeration_of_the_api_lists_its_values() {
        assert_lists_its_values::<crate::content::ContentKind>();
        assert_lists_its_values::<crate::deliveries::DeliveryState>();
        assert_lists_its_values::<crate::deliveries::ReviewPolicy>();
    }
}
