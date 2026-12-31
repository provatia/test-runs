//! What a caller supplies when it creates an item session: the seed, the
//! context, and template defaults.

use std::collections::BTreeMap;

use provatia_qti::{Identifier, Single, VariableValue};

/// The fields of the built-in `QTI_CONTEXT` (QTI 3.0.1 information model,
/// section 2.2.2.1), in the order of those of [`Context`].
pub(super) const QTI_CONTEXT_FIELDS: [&str; 3] = [
    "testIdentifier",
    "candidateIdentifier",
    "environmentIdentifier",
];

/// What an item session is created with.
#[derive(Debug, Clone, PartialEq)]
pub struct ItemSetup {
    /// The seed every random choice of the session is drawn from.
    pub seed: u64,
    /// The context of the session.
    pub context: Context,
    /// Values by template variable that replace the defaults the item
    /// declares, such as the template defaults of the item's reference in a
    /// test.
    pub template_defaults: BTreeMap<Identifier, VariableValue>,
    /// Whether an attempt ends only with responses that meet the
    /// constraints of their interactions, as the `validate-responses` of
    /// the item's session control asks.
    pub validate_responses: bool,
    /// The attempts allowed at an item that is not adaptive, as the
    /// `max-attempts` of the item's session control gives: 1 when it gives
    /// none, and 0 for no limit. An adaptive item ignores it.
    pub max_attempts: u32,
}

/// The context of a session: the fields of the built-in `QTI_CONTEXT`
/// record, each absent from the record when not supplied, and values of
/// context variables (QTI 3.0.1 information model, section 2.2.2.1).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Context {
    /// The field `testIdentifier`: the test the item is delivered in.
    pub test_identifier: Option<String>,
    /// The field `candidateIdentifier`: the candidate.
    pub candidate_identifier: Option<String>,
    /// The field `environmentIdentifier`: where the item is delivered.
    pub environment_identifier: Option<String>,
    /// Values by context variable that the item declares, or of a test
    /// session the test or an item of it; a declared variable without one
    /// takes its default.
    pub variables: BTreeMap<Identifier, VariableValue>,
}

impl Context {
    /// The value of the built-in `QTI_CONTEXT`: a record of the fields
    /// supplied, or NULL when none is.
    pub(crate) fn qti_context(&self) -> VariableValue {
        VariableValue::Record(
            QTI_CONTEXT_FIELDS
                .into_iter()
                .zip([
                    &self.test_identifier,
                    &self.candidate_identifier,
                    &self.environment_identifier,
                ])
                .filter_map(|(field, value)| {
                    Some((
                        Identifier::from_static(field),
                        Single::String(value.clone()?),
                    ))
                })
                .collect(),
        )
        .normalized()
    }
}
