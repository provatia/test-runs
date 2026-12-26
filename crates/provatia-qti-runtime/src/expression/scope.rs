//! What the variables and attributes of an expression are resolved against
//! when it is built.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::Arc;

use provatia_qti::{AssessmentItem, Identifier, OutcomeDeclaration, ResponseDeclaration};

use super::area::Space;
use super::mapping::{AreaMapping, Mapping};
use crate::item_session::{BuiltIn, Declarations, LookupTable, QTI_CONTEXT};
use crate::unsupported::ItemSupportError;

/// What the variables of an expression are resolved against when it is
/// built: the declarations of an item, or those of a test.
pub(crate) trait Scope {
    /// `identifier`, when it names a variable an expression may read.
    fn variable<'i>(&self, identifier: &'i Identifier) -> Result<&'i Identifier, ItemSupportError>;

    /// The declaration of the response variable `identifier`.
    fn response(&self, identifier: &Identifier) -> Result<&ResponseDeclaration, ItemSupportError>;

    /// Whether `identifier` names a variable an operator's attribute may
    /// take its number from: a template or an outcome variable, as
    /// interpretation INT-052 reads the references of an integer or a float
    /// attribute.
    fn parameter(&self, identifier: &Identifier) -> bool;

    /// Whether `identifier` names a template variable.
    fn template(&self, identifier: &Identifier) -> bool;

    /// Whether the expressions are those of a test's outcome processing,
    /// which alone read a subset of its items and apply weights (QTI 3.0.1
    /// information model, sections 2.11.2 and 7.47.2).
    fn outcome_processing(&self) -> bool {
        false
    }

    /// The coordinate space of the image of the graphic interaction bound
    /// to the response variable `identifier`, where it is known.
    fn space(&self, identifier: &Identifier) -> Option<Space> {
        let _ = identifier;
        None
    }

    /// The tables built so far of the declarations of variables.
    fn tables(&self) -> &Tables;
}

/// The mappings and the lookup tables that the expressions and the rules of
/// one item or one test apply, while its content is built.
#[derive(Debug, Default)]
pub(crate) struct Tables {
    pub(crate) mappings: Shared<Mapping>,
    pub(crate) area_mappings: Shared<AreaMapping>,
    pub(crate) lookups: Shared<LookupTable>,
}

/// What is built of each declaration, once: any number of expressions may
/// name one variable, whose table may have as many entries. A declaration is
/// known by its address, since a test has as many names for the variable of
/// an item as it has references to the item.
#[derive(Debug)]
pub(crate) struct Shared<T>(RefCell<BTreeMap<usize, Arc<T>>>);

impl<T> Default for Shared<T> {
    fn default() -> Self {
        Self(RefCell::default())
    }
}

impl<T> Shared<T> {
    /// What `build` builds of `declaration`, or built of it before. The
    /// declaration is of the content being built, which holds it in place.
    pub(crate) fn of<D>(
        &self,
        declaration: &D,
        build: impl FnOnce(&D) -> Result<T, ItemSupportError>,
    ) -> Result<Arc<T>, ItemSupportError> {
        let address = std::ptr::from_ref(declaration).addr();
        if let Some(table) = self.0.borrow().get(&address) {
            return Ok(Arc::clone(table));
        }
        let table = Arc::new(build(declaration)?);
        self.0.borrow_mut().insert(address, Arc::clone(&table));
        Ok(table)
    }
}

/// The expressions of an item, with where each of its variables is
/// declared, the coordinate space of the image of each graphic interaction,
/// by the response variable it is bound to, and the tables they share.
pub(crate) struct ItemScope<'i> {
    pub(crate) item: &'i AssessmentItem,
    pub(crate) declarations: &'i Declarations,
    pub(crate) spaces: &'i BTreeMap<Identifier, Space>,
    pub(crate) tables: &'i Tables,
}

impl<'i> ItemScope<'i> {
    /// The declaration of the outcome variable `identifier`.
    pub(crate) fn outcome(&self, identifier: &Identifier) -> Option<&'i OutcomeDeclaration> {
        self.declarations.outcome(self.item, identifier)
    }

    /// Whether the item declares the template variable `identifier`.
    pub(crate) fn declares_template(&self, identifier: &Identifier) -> bool {
        self.declarations.template(self.item, identifier).is_some()
    }
}

impl Scope for ItemScope<'_> {
    /// `identifier`, when it names a variable the item declares or a
    /// built-in one; the built-in `duration` only of an item that is
    /// time-dependent, since "The value of duration for items that are not
    /// time dependent must not be used in any item or test-level expression"
    /// (QTI 3.0.1 information model, section 2.2.2.2).
    fn variable<'i>(&self, identifier: &'i Identifier) -> Result<&'i Identifier, ItemSupportError> {
        let built_in = BuiltIn::from_token(identifier.as_str());
        if built_in == Some(BuiltIn::Duration) && !*self.item.time_dependent.value() {
            return Err(ItemSupportError::Duration);
        }
        if built_in.is_some()
            || self.declarations.response(self.item, identifier).is_some()
            || self.outcome(identifier).is_some()
            || self.declares_template(identifier)
            || self.declarations.context(self.item, identifier).is_some()
            || *identifier == *QTI_CONTEXT
        {
            Ok(identifier)
        } else {
            Err(ItemSupportError::UndeclaredVariable(identifier.clone()))
        }
    }

    fn response(&self, identifier: &Identifier) -> Result<&ResponseDeclaration, ItemSupportError> {
        self.declarations
            .response(self.item, identifier)
            .ok_or_else(|| ItemSupportError::UndeclaredVariable(identifier.clone()))
    }

    fn parameter(&self, identifier: &Identifier) -> bool {
        self.declares_template(identifier) || self.outcome(identifier).is_some()
    }

    fn template(&self, identifier: &Identifier) -> bool {
        self.declares_template(identifier)
    }

    fn space(&self, identifier: &Identifier) -> Option<Space> {
        self.spaces.get(identifier).copied()
    }

    fn tables(&self) -> &Tables {
        self.tables
    }
}

#[cfg(test)]
mod tests {
    use provatia_qti::Location;
    use provatia_qti::expression::{Expression as Model, ItemSubset, Variable};

    use super::*;
    use crate::expression::{Expression, Patterns};

    #[test]
    fn an_item_applies_no_weight_and_reads_no_subset_of_the_items_of_a_test() {
        let item = AssessmentItem::read(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false">
                 <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
               </qti-assessment-item>"#,
        )
        .expect("the item reads");
        let scope = ItemScope {
            item: &item,
            declarations: &Declarations::of(&item),
            spaces: &BTreeMap::new(),
            tables: &Tables::default(),
        };
        let variable = Identifier::from_static("SCORE");
        let weighted = Model::Variable(Variable {
            identifier: variable.clone(),
            weight_identifier: Some(Identifier::from_static("W")),
            location: Location::default(),
        });
        assert_eq!(
            Expression::of(&weighted, &scope, &Patterns::new()),
            Ok(Expression::Variable(variable))
        );
        // Reading rejects the expression in an item, so it is built in code.
        let counted = Model::NumberCorrect(ItemSubset {
            section_identifier: None,
            include_category: None,
            exclude_category: None,
            location: Location::default(),
        });
        assert_eq!(
            Expression::of(&counted, &scope, &Patterns::new()),
            Err(ItemSupportError::Expression("qti-number-correct"))
        );
    }
}
