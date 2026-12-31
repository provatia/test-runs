//! Why a JSON value is not the binding of a value.

use thiserror::Error;

use super::BindingMember;
use crate::{BaseType, Cardinality, Identifier};

/// Why a JSON value is not a binding of a value of the declared cardinality
/// and base type: the first departure found. The JSON found is kept as its
/// text, cut as [`crate::excerpt`] cuts it.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum BindingError {
    /// The value is not an object.
    #[error("{0} is not a value binding object")]
    NotAnObject(String),
    /// The object does not have exactly one member.
    #[error("{0} must have exactly one of base, list, and record")]
    NotOneMember(String),
    /// The member is not the one the cardinality is bound as.
    #[error("a value of {cardinality} cardinality is bound as {expected}, not {found}")]
    WrongMember {
        /// The declared cardinality.
        cardinality: Cardinality,
        /// The member it is bound as.
        expected: BindingMember,
        /// The member found.
        found: String,
    },
    /// A single value or container is declared without a base type.
    #[error("{} needs a base type", if *.0 == Cardinality::Single { "a single value" } else { "a container" })]
    NoBaseType(Cardinality),
    /// A container's member is not an array of values of its base type.
    #[error("expected {{\"{base_type}\": [...]}}, found {found}")]
    NotAList {
        /// The declared base type.
        base_type: BaseType,
        /// The member found.
        found: String,
    },
    /// A record's member is not an array of fields.
    #[error("a record is an array of fields, found {0}")]
    NotARecord(String),
    /// A record field has no identifier as its name.
    #[error("a record field needs an identifier name, found {0}")]
    FieldName(String),
    /// A record field has no base value.
    #[error("field {0} needs a base value")]
    FieldWithoutBase(Identifier),
    /// A record field's base value does not have exactly one key.
    #[error("the base value of field {0} must have exactly one key")]
    FieldBaseNotOneKey(Identifier),
    /// A record holds two fields of this name.
    #[error("the record holds more than one field {0}")]
    RepeatedField(Identifier),
    /// A record field's key names no base type.
    #[error("{0} is not a base type")]
    UnknownBaseType(String),
    /// A single value's member is not an object with the key of its base
    /// type.
    #[error("expected {{\"{base_type}\": ...}}, found {found}")]
    NotABase {
        /// The declared base type.
        base_type: BaseType,
        /// The member found.
        found: String,
    },
    /// A value is not one of its base type.
    #[error("{value} is not a {base_type} value")]
    WrongValue {
        /// The value found, as JSON text.
        value: String,
        /// Its base type.
        base_type: BaseType,
    },
    /// A file value, which the library holds only by reference to octets
    /// its caller stores, where the caller gives nothing to store them.
    #[error("a file value is held by reference and is not read from its binding")]
    File,
}
