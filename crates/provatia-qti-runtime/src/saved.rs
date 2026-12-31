//! What the serialised forms of item and test sessions share: each part is
//! a JSON value marked with the version of the form it is written in, its
//! variables' values in the form's own representation, and the failures
//! restoring a part meets.
//!
//! A member that holds nothing, an empty collection or null, is not
//! written, since every save of an attempt writes it again.
//!
//! A form, once written by a release, is restored by every later one. A
//! reader ignores a field it does not know, and takes a field it knows but
//! a part lacks at the value the field stands for when absent, so that a
//! release may write a new field the previous release ignores at once. A
//! change the previous release cannot read is a new version of the form,
//! which a release reads before the following release writes it.

use std::collections::BTreeMap;
use std::time::Duration;

use provatia_qti::binding::float;
use provatia_qti::{
    BaseType, Cardinality, File, Identifier, MimeType, Pair, Point, Single, VariableValue,
};
use serde::de::{self, DeserializeOwned, Unexpected};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value as Json};
use thiserror::Error;

/// The version of the serialised form this build writes and reads.
const FORM_VERSION: u64 = 1;

/// Why a saved session does not restore with the content given: the first
/// check it fails, of the version and shape of its form, its plan and
/// positions, and each identifier and value against the content. Trying
/// again with the same content cannot succeed.
#[derive(Debug, Error)]
pub enum RestoreError {
    /// A part was saved in a version of the form this build does not read.
    #[error(
        "the session was saved in version {}; this build reads version {}",
        .0,
        FORM_VERSION
    )]
    Version(u64),
    /// A part has no version.
    #[error("the saved session has no version")]
    NoVersion,
    /// A part has no state.
    #[error("the saved session has no state")]
    NoState,
    /// A part's state is not in the form of its version, as the error
    /// describes.
    #[error("the saved session is malformed")]
    Malformed(#[source] serde_json::Error),
    /// The test-level part's position, or the place of an adaptive section
    /// or of an item given that it records, is outside the plan, or its
    /// position is that of an item not given.
    #[error("a saved position is outside the plan, or among the items not given")]
    PositionOutsideTest,
    /// The session holds no item at this position: every item restored, before
    /// the end of its plan, of a test whose sections select or shuffle their
    /// members; or, only some restored, at the candidate's position while the
    /// candidate interacts, where the time limits the session checks need it.
    #[error("the saved session holds no item at position {0}, which it needs")]
    PlanGap(usize),
    /// The plan a caller restores the session with has another number of
    /// items than the saved session's plan.
    #[error("the saved session's plan has {saved} items, the plan restored {restored}")]
    PlanLength {
        /// The number of items of the saved session's plan.
        saved: usize,
        /// The number of items of the plan the caller gives.
        restored: usize,
    },
    /// An item is saved at a position outside the plan.
    #[error("an item is saved at position {position}, outside the plan's {items} items")]
    ItemOutsideTest {
        /// The position the item is saved at.
        position: usize,
        /// The number of items of the plan.
        items: usize,
    },
    /// The session names an item reference, section, or test part that the
    /// content given lacks, or names one where another kind belongs, such as
    /// a section's identifier as an item reference: it was saved with other
    /// content.
    #[error("the saved session names {0}, which the test's content lacks")]
    UnknownReference(Identifier),
    /// The session holds no item at the position of this item reference of
    /// a content that fixes the plan, every item restored, or no record of
    /// this adaptive section of the content.
    #[error("the saved session holds nothing of {0}, which the test's content has")]
    MissingReference(Identifier),
    /// The session or its plan places this item reference at another
    /// position, in another order of test parts, or more than once, numbers
    /// its instance otherwise, or gives it other enclosing sections or
    /// other categories, than the content does; or places this test part or
    /// adaptive section, which the content has, elsewhere than the content
    /// does.
    #[error("the saved place of {0} differs from the test's content")]
    ReferenceMismatch(Identifier),
    /// The session of an instance of this item reference was re-evaluated
    /// against another version of its item, which the content does not
    /// carry, or the content carries another version of an item none of
    /// whose instances, every one restored, was re-evaluated.
    #[error(
        "the saved session of {0} was re-evaluated against another version of its item than the content's"
    )]
    ItemVersion(Identifier),
    /// The session holds a variable its item or test does not declare, or
    /// an external score of an outcome its item does not declare
    /// `external-scored`.
    #[error("the saved session holds {0}, which the content does not declare")]
    UndeclaredVariable(Identifier),
    /// The session holds no value of a variable its item or test declares.
    #[error("the saved session holds no value of {0}, which the content declares")]
    MissingVariable(Identifier),
    /// The session holds a value of another cardinality or base type than
    /// its variable's declaration.
    #[error("the saved value of {0} does not have its declared cardinality and base type")]
    MistypedVariable(Identifier),
    /// An item session's order of the choices of the interaction bound to a
    /// response variable names a choice that interaction lacks.
    #[error(
        "the saved order of the choices of {response} names {choice}, which the interaction lacks"
    )]
    UnknownChoice {
        /// The response variable the interaction is bound to.
        response: Identifier,
        /// The choice identifier the saved order names.
        choice: Identifier,
    },
    /// An item session orders the choices of an interaction bound to this
    /// response variable, but the item has no such interaction whose choices
    /// may be shuffled, or the order repeats or leaves out one of its
    /// choices, or moves one to another of a match interaction's sets; or
    /// the item has such an interaction and the session holds no order of
    /// its choices.
    #[error("the saved order of the choices of {0} is not an order of the interaction's choices")]
    ChoiceOrder(Identifier),
    /// An item session's state, `numAttempts`, `completionStatus`, the
    /// time it began interacting, `duration`, and external scores contradict
    /// one another, or the test session awaits a stage it never asked for,
    /// or one of a section that has ended, as no input sequence leaves them.
    #[error("the saved session is in no state its lifecycle reaches")]
    Lifecycle,
}

/// A variable's value in the serialised form, which writes NULL as
/// `"null"` and each other value under the name of its cardinality. It is
/// the form's own, apart from the JSON binding of Appendix C, so that the
/// public value types carry one JSON form only.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum SavedValue {
    Null,
    Single(SavedSingle),
    Multiple(Vec<SavedSingle>),
    Ordered(Vec<SavedSingle>),
    Record(Vec<(Identifier, SavedSingle)>),
}

impl From<&VariableValue> for SavedValue {
    fn from(value: &VariableValue) -> Self {
        let saved = |singles: &[Single]| singles.iter().map(SavedSingle::from).collect();
        match value {
            VariableValue::Null => SavedValue::Null,
            VariableValue::Single(single) => SavedValue::Single(single.into()),
            VariableValue::Multiple(singles) => SavedValue::Multiple(saved(singles)),
            VariableValue::Ordered(singles) => SavedValue::Ordered(saved(singles)),
            VariableValue::Record(fields) => SavedValue::Record(
                fields
                    .iter()
                    .map(|(name, single)| (name.clone(), single.into()))
                    .collect(),
            ),
        }
    }
}

impl From<SavedValue> for VariableValue {
    fn from(saved: SavedValue) -> Self {
        let restored = |singles: Vec<SavedSingle>| singles.into_iter().map(Single::from).collect();
        match saved {
            SavedValue::Null => VariableValue::Null,
            SavedValue::Single(single) => VariableValue::Single(single.into()),
            SavedValue::Multiple(singles) => VariableValue::Multiple(restored(singles)),
            SavedValue::Ordered(singles) => VariableValue::Ordered(restored(singles)),
            SavedValue::Record(fields) => VariableValue::Record(
                fields
                    .into_iter()
                    .map(|(name, single)| (name, single.into()))
                    .collect(),
            ),
        }
    }
}

/// One value of a base type in the serialised form, under the name of its
/// base type; a float or duration that is not finite is the string of its
/// `xs:double` form.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum SavedSingle {
    Boolean(bool),
    DirectedPair(Pair),
    Duration(
        #[serde(
            serialize_with = "float::serialize",
            deserialize_with = "float::deserialize"
        )]
        f64,
    ),
    File(SavedFile),
    Float(
        #[serde(
            serialize_with = "float::serialize",
            deserialize_with = "float::deserialize"
        )]
        f64,
    ),
    Identifier(Identifier),
    Integer(i64),
    Pair(Pair),
    Point(Point),
    String(String),
    Uri(String),
}

impl From<&Single> for SavedSingle {
    fn from(single: &Single) -> Self {
        match single {
            Single::Boolean(value) => SavedSingle::Boolean(*value),
            Single::DirectedPair(value) => SavedSingle::DirectedPair(value.clone()),
            Single::Duration(value) => SavedSingle::Duration(*value),
            Single::File(file) => SavedSingle::File(SavedFile {
                reference: file.reference.clone(),
                media_type: file.media_type.clone(),
                name: file.name.clone(),
            }),
            Single::Float(value) => SavedSingle::Float(*value),
            Single::Identifier(value) => SavedSingle::Identifier(value.clone()),
            Single::Integer(value) => SavedSingle::Integer(*value),
            Single::Pair(value) => SavedSingle::Pair(value.clone()),
            Single::Point(value) => SavedSingle::Point(*value),
            Single::String(value) => SavedSingle::String(value.clone()),
            Single::Uri(value) => SavedSingle::Uri(value.clone()),
        }
    }
}

impl From<SavedSingle> for Single {
    fn from(saved: SavedSingle) -> Self {
        match saved {
            SavedSingle::Boolean(value) => Single::Boolean(value),
            SavedSingle::DirectedPair(value) => Single::DirectedPair(value),
            SavedSingle::Duration(value) => Single::Duration(value),
            SavedSingle::File(file) => Single::File(File {
                reference: file.reference,
                media_type: file.media_type,
                name: file.name,
            }),
            SavedSingle::Float(value) => Single::Float(value),
            SavedSingle::Identifier(value) => Single::Identifier(value),
            SavedSingle::Integer(value) => Single::Integer(value),
            SavedSingle::Pair(value) => Single::Pair(value),
            SavedSingle::Point(value) => Single::Point(value),
            SavedSingle::String(value) => Single::String(value),
            SavedSingle::Uri(value) => Single::Uri(value),
        }
    }
}

/// A file in the serialised form: its reference, media type, and name.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SavedFile {
    reference: String,
    #[serde(
        serialize_with = "serialize_media_type",
        deserialize_with = "deserialize_media_type"
    )]
    media_type: MimeType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    name: Option<String>,
}

/// An enumeration the serialised form writes as its token, the spelling
/// `enumeration!` gives it.
pub(crate) trait Token: Sized {
    fn token(&self) -> &'static str;
    fn from_token(token: &str) -> Option<Self>;
}

/// Writes a field of the serialised form as its token, as
/// `#[serde(serialize_with)]` calls it.
pub(crate) fn serialize_token<T: Token, S: Serializer>(
    value: &T,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(value.token())
}

/// Reads a field of the serialised form from its token, as
/// `#[serde(deserialize_with)]` calls it.
pub(crate) fn deserialize_token<'de, T: Token, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<T, D::Error> {
    let token = String::deserialize(deserializer)?;
    T::from_token(&token)
        .ok_or_else(|| de::Error::invalid_value(Unexpected::Str(&token), &"a token of the state"))
}

/// Writes a field of the serialised form as its token or null, as
/// `#[serde(serialize_with)]` calls it.
#[expect(
    clippy::ref_option,
    reason = "`serialize_with` passes the field by reference"
)]
pub(crate) fn serialize_optional_token<T: Token, S: Serializer>(
    value: &Option<T>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    match value {
        Some(value) => serializer.serialize_str(value.token()),
        None => serializer.serialize_none(),
    }
}

/// Reads a field of the serialised form from its token or null, as
/// `#[serde(deserialize_with)]` calls it.
pub(crate) fn deserialize_optional_token<'de, T: Token, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    Option::<String>::deserialize(deserializer)?
        .map(|token| {
            T::from_token(&token).ok_or_else(|| {
                de::Error::invalid_value(Unexpected::Str(&token), &"a token of the state")
            })
        })
        .transpose()
}

/// Converts `values` to their serialised form.
pub(crate) fn to_saved(
    values: &BTreeMap<Identifier, VariableValue>,
) -> BTreeMap<Identifier, SavedValue> {
    values
        .iter()
        .map(|(identifier, value)| (identifier.clone(), value.into()))
        .collect()
}

/// Converts values from their serialised form.
pub(crate) fn from_saved(
    saved: BTreeMap<Identifier, SavedValue>,
) -> BTreeMap<Identifier, VariableValue> {
    saved
        .into_iter()
        .map(|(identifier, value)| (identifier, value.into()))
        .collect()
}

/// Checks `values`, restored, against the variables `declared` with their
/// cardinality and base type: each value is of a declared variable and fits
/// its declaration, and each declared variable has a value.
pub(crate) fn check_variables<'d>(
    values: &BTreeMap<Identifier, VariableValue>,
    declared: impl Iterator<Item = (&'d Identifier, Cardinality, Option<BaseType>)>,
) -> Result<(), RestoreError> {
    let declared: BTreeMap<&Identifier, (Cardinality, Option<BaseType>)> = declared
        .map(|(identifier, cardinality, base_type)| (identifier, (cardinality, base_type)))
        .collect();
    check_declared(values, &declared)?;
    match declared
        .into_keys()
        .find(|identifier| !values.contains_key(*identifier))
    {
        Some(missing) => Err(RestoreError::MissingVariable(missing.clone())),
        None => Ok(()),
    }
}

/// Checks that each of `values`, restored, is of a variable `declared`
/// gives, by identifier, with its cardinality and base type, and fits it.
pub(crate) fn check_declared(
    values: &BTreeMap<Identifier, VariableValue>,
    declared: &BTreeMap<&Identifier, (Cardinality, Option<BaseType>)>,
) -> Result<(), RestoreError> {
    for (identifier, value) in values {
        match declared.get(identifier) {
            None => return Err(RestoreError::UndeclaredVariable(identifier.clone())),
            Some(&(cardinality, base_type)) if !value.fits(cardinality, base_type) => {
                return Err(RestoreError::MistypedVariable(identifier.clone()));
            }
            Some(_) => {}
        }
    }
    Ok(())
}

/// `duration` in milliseconds, of which one measured between timestamps is
/// a whole number, far below `u64::MAX`.
pub(crate) fn milliseconds(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

/// Serialises `record` with the version of the form this build writes.
pub(crate) fn to_versioned(record: &impl Serialize) -> Json {
    // A record's maps are keyed by identifiers, which serialise as strings,
    // so serialising it cannot fail.
    let state = serde_json::to_value(record).expect("a record serialises to JSON");
    [
        ("version".to_owned(), FORM_VERSION.into()),
        ("state".to_owned(), state),
    ]
    .into_iter()
    .collect::<Map<_, _>>()
    .into()
}

/// Deserialises a part written by [`to_versioned`], rejecting another
/// version or shape.
pub(crate) fn from_versioned<T: DeserializeOwned>(saved: &Json) -> Result<T, RestoreError> {
    match saved.get("version").and_then(Json::as_u64) {
        Some(FORM_VERSION) => {}
        Some(other) => return Err(RestoreError::Version(other)),
        None => return Err(RestoreError::NoVersion),
    }
    let state = saved.get("state").ok_or(RestoreError::NoState)?;
    T::deserialize(state).map_err(RestoreError::Malformed)
}

/// Writes a media type of the serialised form, as
/// `#[serde(serialize_with)]` calls it.
fn serialize_media_type<S: Serializer>(value: &MimeType, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(value.as_str())
}

/// Reads a media type of the serialised form, as
/// `#[serde(deserialize_with)]` calls it.
fn deserialize_media_type<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<MimeType, D::Error> {
    let text = String::deserialize(deserializer)?;
    text.parse()
        .map_err(|_| de::Error::invalid_value(Unexpected::Str(&text), &"a media type"))
}
