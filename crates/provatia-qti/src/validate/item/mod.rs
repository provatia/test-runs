//! The checks of an item: its variables are declared once, its processing
//! names declared variables of the kinds it reads and sets, and the
//! Schematron rules of its declarations and response processing hold.

mod declarations;
mod processing;
mod variables;

pub(crate) use declarations::outcome_declaration;
pub(super) use declarations::{lookup_values, mastery_value};
pub(super) use processing::excluded_expression;
pub use variables::DeclaredVariables;
pub(super) use variables::ItemVariables;

use super::{Report, body, expressions};
use crate::diagnostics::Position;
use crate::element::read::Reporter;
use crate::item::AssessmentItem;
use declarations::{map_keys, mapped_base_type};
use processing::{excluded_expressions, response_processing};

/// Checks an item whose model could be built, whatever reading reported.
pub(crate) fn item(reporter: &mut Reporter, item: &AssessmentItem, root: Position) {
    let mut report = Report::new(reporter, root);
    let variables = ItemVariables::declared_by(&mut report, item);
    for declaration in &item.response_declarations {
        mapped_base_type(&mut report, declaration);
        map_keys(&mut report, declaration);
    }
    for declaration in &item.outcome_declarations {
        mastery_value(&mut report, declaration);
        lookup_values(&mut report, declaration);
    }
    if let Some(processing) = &item.template_processing {
        excluded_expressions(&mut report, "template processing", &processing.rules);
        expressions::rules(&variables, &mut report, &processing.rules);
    }
    body::check(&mut report, item, &variables);
    if let Some(processing) = &item.response_processing {
        response_processing(&mut report, &variables, item, processing);
    }
}
