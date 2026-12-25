//! The references of a test or a section to the documents it presents, and
//! the identifiers given to what an author leaves without one.

use std::collections::HashSet;
use std::hash::BuildHasher;

use provatia_qti::{
    AssessmentItemRef, AssessmentSectionRef, Controls, Identifier, Identifiers, Location,
    SectionMember,
};

/// The reference `identifier` of a section to the item that `href` names, of
/// the category `category`, if any.
#[must_use]
pub fn item_ref(
    identifier: Identifier,
    href: String,
    category: Option<Identifier>,
) -> SectionMember {
    SectionMember::ItemRef(Box::new(AssessmentItemRef {
        identifier,
        required: None,
        fixed: None,
        class: None,
        href,
        category: category.map(|category| Identifiers(vec![category])),
        extensions: Vec::new(),
        controls: Controls {
            pre_conditions: Vec::new(),
            branch_rules: Vec::new(),
            item_session_control: None,
            time_limits: None,
        },
        variable_mappings: Vec::new(),
        weights: Vec::new(),
        template_defaults: Vec::new(),
        location: Location::NOWHERE,
    }))
}

/// The reference `identifier` of a test to the section that `href` names.
#[must_use]
pub const fn section_ref(identifier: Identifier, href: String) -> AssessmentSectionRef {
    AssessmentSectionRef {
        identifier,
        class: None,
        href,
        extensions: Vec::new(),
        location: Location::NOWHERE,
    }
}

/// The first of `letter` and a number from 1 that `used` lacks, which is
/// added to it.
///
/// # Panics
///
/// Never: of the first `used.len() + 1` numbers, one at least is not used.
pub fn unused<S: BuildHasher>(letter: &str, used: &mut HashSet<String, S>) -> String {
    let identifier = (1..=used.len() + 1)
        .map(|number| format!("{letter}{number}"))
        .find(|identifier| !used.contains(identifier))
        .expect("of n + 1 identifiers, n used leave one");
    used.insert(identifier.clone());
    identifier
}
