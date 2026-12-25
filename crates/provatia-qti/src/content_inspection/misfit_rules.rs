//! The rules whose expression can give no value their variable holds: of
//! another cardinality or base type than the variable declares, as an
//! integer is to a float. Such a rule never gives its variable a value, which
//! an author learns here.

use std::collections::HashMap;

use crate::diagnostics::Location;
use crate::item::AssessmentItem;
use crate::processing::{Rule, SetElement, each_rule};
use crate::simple_types::Identifier;
use crate::test::AssessmentTest;
use crate::validate::{DeclaredVariables, misfit, value_type};
use crate::variables::ValueType;

/// A rule that sets a variable to a value the variable cannot hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MisfitRule {
    /// The variable the rule sets.
    pub variable: Identifier,
    /// The type the variable declares.
    pub declared: ValueType,
    /// The type of every value of the rule's expression but NULL.
    pub given: ValueType,
    /// Where the rule was read from.
    pub location: Location,
}

impl AssessmentItem {
    /// The rules of the item's template and response processing, in document
    /// order, whose expression gives no value but NULL that the variable
    /// they set, or whose default value or correct response they set, can
    /// hold: "floating point values can not be assigned to integer variables
    /// and vice-versa" (QTI 3.0.1 information model, section 6.39.4). A rule
    /// whose expression the item does not tell the type of, such as a custom
    /// operator, is not among them.
    ///
    /// An item that was read has none, since reading rejects such a rule; one
    /// built or changed in code may.
    #[must_use]
    pub fn misfit_rules(&self) -> Vec<MisfitRule> {
        let variables = DeclaredVariables::of(self);
        let types = |identifier: &Identifier| variables.value_type(identifier);
        let mut misfits = Vec::new();
        if let Some(processing) = &self.template_processing {
            add_misfits(&processing.rules, &types, &mut misfits);
        }
        if let Some(processing) = &self.response_processing {
            add_misfits(&processing.rules, &types, &mut misfits);
        }
        misfits
    }
}

impl AssessmentTest {
    /// The rules of the test's outcome processing that
    /// [`AssessmentItem::misfit_rules`] describes. The type of an item's
    /// variable is not the test document's to tell.
    #[must_use]
    pub fn misfit_rules(&self) -> Vec<MisfitRule> {
        let declared: HashMap<_, _> = self
            .outcome_declarations
            .iter()
            .map(|declaration| {
                let value_type = ValueType {
                    cardinality: Some(declaration.cardinality),
                    base_type: declaration.base_type,
                };
                (&declaration.identifier, value_type)
            })
            .collect();
        let types = |identifier: &Identifier| declared.get(identifier).copied();
        let mut misfits = Vec::new();
        if let Some(processing) = &self.outcome_processing {
            add_misfits(&processing.rules, &types, &mut misfits);
        }
        misfits
    }
}

/// Adds to `misfits` those of `rules`, and of the rules they hold, that set
/// a variable, whose type `types` tells, to a value it cannot hold.
fn add_misfits<R: Rule>(
    rules: &[R],
    types: &impl Fn(&Identifier) -> Option<ValueType>,
    misfits: &mut Vec<MisfitRule>,
) {
    each_rule(rules, &mut |rule| {
        // A lookup table, and not the expression, gives the value of a
        // qti-lookup-outcome-value.
        let Some((element, set)) = rule.set() else {
            return;
        };
        if element == SetElement::LookupOutcomeValue {
            return;
        }
        let Some(declared) = types(&set.identifier) else {
            return;
        };
        let given = value_type(&set.expression, types);
        if misfit(declared, given) {
            misfits.push(MisfitRule {
                variable: set.identifier.clone(),
                declared,
                given,
                location: set.location,
            });
        }
    });
}
