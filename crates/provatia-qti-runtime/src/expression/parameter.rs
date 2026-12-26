//! The numbers an operator's attributes give.

use provatia_qti::{Identifier, NumberOrVariable, Single, VariableValue};

use super::{Number, Scope, Variables, counted};
use crate::unsupported::ItemSupportError;

/// A number an operator's attribute gives: as written, or as the value of a
/// variable when the expression is evaluated.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Parameter<T> {
    Number(T),
    Variable(Identifier),
}

impl<T: Copy> Parameter<T> {
    /// The parameter `written`, its variable resolved against `scope`: a
    /// template or an outcome variable, as interpretation INT-052 reads the
    /// references of an integer or a float attribute.
    pub(super) fn of(
        written: &NumberOrVariable<T>,
        scope: &impl Scope,
    ) -> Result<Self, ItemSupportError> {
        Ok(match written {
            NumberOrVariable::Number(number) => Parameter::Number(*number.value()),
            NumberOrVariable::Variable(identifier) => {
                Parameter::variable(identifier.clone(), scope)?
            }
        })
    }

    /// The parameter that is the value of the variable `identifier` of
    /// `scope`.
    pub(super) fn variable(
        identifier: Identifier,
        scope: &impl Scope,
    ) -> Result<Self, ItemSupportError> {
        if scope.parameter(&identifier) {
            Ok(Parameter::Variable(identifier))
        } else {
            Err(ItemSupportError::UndeclaredVariable(identifier))
        }
    }
}

/// The variables whose values `parameters` are.
pub(super) fn variables<'p, T: 'p>(
    parameters: impl IntoIterator<Item = &'p Parameter<T>>,
) -> Vec<&'p Identifier> {
    let mut variables = vec![];
    for parameter in parameters {
        if let Parameter::Variable(identifier) = parameter {
            variables.push(identifier);
        }
    }
    variables
}

impl Parameter<i64> {
    /// The count `written`, its variable resolved against `scope`.
    pub(super) fn of_count(
        written: &NumberOrVariable<i32>,
        scope: &impl Scope,
    ) -> Result<Self, ItemSupportError> {
        Ok(match written {
            NumberOrVariable::Number(number) => Parameter::Number(i64::from(*number.value())),
            NumberOrVariable::Variable(identifier) => {
                Parameter::Variable(scope.variable(identifier)?.clone())
            }
        })
    }

    /// The integer, or `None` when its variable holds no single integer.
    pub(super) fn value(&self, variables: &impl Variables) -> Option<i64> {
        match self {
            Parameter::Number(number) => Some(*number),
            Parameter::Variable(identifier) => {
                match counted(variables.value(identifier), variables) {
                    VariableValue::Single(Single::Integer(value)) => Some(value),
                    _ => None,
                }
            }
        }
    }
}

impl Parameter<f64> {
    /// The number, or `None` when its variable holds no single number.
    pub(super) fn value(&self, variables: &impl Variables) -> Option<f64> {
        match self {
            Parameter::Number(number) => Some(*number),
            Parameter::Variable(identifier) => {
                let value = counted(variables.value(identifier), variables);
                Number::of(&value).map(Number::as_float)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use provatia_qti::expression::{Equal, Expression as Model, ToleranceMode, ToleranceValue};
    use provatia_qti::{AssessmentItem, Location};

    use super::*;
    use crate::expression::{Expression, ItemScope, Patterns, Tables};

    /// The test of interpretation INT-052 of the conformance suite.
    #[test]
    fn a_number_reference_names_a_template_or_an_outcome_variable() {
        let mut item = AssessmentItem::read(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false">
                 <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="integer"/>
                 <qti-outcome-declaration identifier="LIMIT" cardinality="single" base-type="integer"/>
                 <qti-template-declaration identifier="N" cardinality="single" base-type="integer"/>
               </qti-assessment-item>"#,
        )
        .expect("the item reads");
        let random = |max: &'static str| {
            Model::RandomInteger(provatia_qti::expression::RandomInteger {
                min: None,
                max: NumberOrVariable::Variable(Identifier::from_static(max)),
                step: None,
                location: Location::default(),
            })
        };
        let (patterns, spaces) = (Patterns::new(), BTreeMap::new());
        let built = |expression: &Model, item: &AssessmentItem| {
            let scope = ItemScope {
                item,
                declarations: &crate::item_session::Declarations::of(item),
                spaces: &spaces,
                tables: &Tables::default(),
            };
            Expression::of(expression, &scope, &patterns)
        };
        for max in ["N", "LIMIT"] {
            assert!(built(&random(max), &item).is_ok(), "{max}");
        }
        // Reading rejects a reference to a response variable, so the
        // expression is built in code.
        assert_eq!(
            built(&random("RESPONSE"), &item),
            Err(ItemSupportError::UndeclaredVariable(
                Identifier::from_static("RESPONSE")
            ))
        );
        let equal = |tolerance: &str| {
            Model::Equal(Equal {
                tolerance_mode: Some(ToleranceMode::Absolute),
                tolerance: Some(provatia_qti::expression::Tolerance(vec![
                    ToleranceValue::Text(tolerance.to_owned()),
                ])),
                include_lower_bound: None,
                include_upper_bound: None,
                operands: Box::new([random("N"), random("N")]),
                location: Location::default(),
            })
        };
        assert!(built(&equal("LIMIT"), &item).is_ok());
        assert_eq!(
            built(&equal("RESPONSE"), &item),
            Err(ItemSupportError::UndeclaredVariable(
                Identifier::from_static("RESPONSE")
            )),
            "a tolerance names a template or outcome variable"
        );
        item.outcome_declarations.clear();
        assert_eq!(
            built(&random("LIMIT"), &item),
            Err(ItemSupportError::UndeclaredVariable(
                Identifier::from_static("LIMIT")
            ))
        );
    }
}
