//! The supports a PNP document's support sets name, read as interpretations
//! INT-023 and INT-025 of the conformance suite read the sets.

use std::collections::HashSet;

use super::{PnpDocument, PnpEntry, SetKind, SetMember, SupportName};
use crate::catalog::Support;

/// The supports a PNP document's support sets name, each set's in the order
/// written. A support the `prohibit-set` names is prohibited alone, though
/// another set names it too, since the QTI 3 Best Practices and
/// Implementation Guide, section 5.3.3, requires the prohibit set to be its
/// only listing (interpretation INT-023 of the conformance suite). A support
/// the document assigns and names in no set is in none of the three.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedSupports<'a> {
    /// The supports the `activate-at-initialization-set` names, active when
    /// the test starts, those prohibited left out.
    pub active: Vec<&'a SetMember>,
    /// The supports the `activate-as-option-set` names, which the candidate
    /// may turn on, those prohibited left out.
    pub offered: Vec<&'a SetMember>,
    /// The supports the `prohibit-set` names.
    pub prohibited: Vec<&'a SetMember>,
}

impl NamedSupports<'_> {
    /// Whether the `prohibit-set` names the support `name`.
    #[must_use]
    pub fn prohibits(&self, name: SupportName) -> bool {
        self.prohibited
            .iter()
            .any(|member| matches!(member, SetMember::Support(prohibited) if *prohibited == name))
    }

    /// Whether the cards of a catalog that serve `support` are selected:
    /// whether the support is active or offered. A support QTI defines is
    /// named by the PNP support a card for it serves, and a custom support
    /// `ext:name` by an extension element whose local name is `name`, in
    /// any namespace (interpretation INT-025 of the conformance suite).
    #[must_use]
    pub fn selects(&self, support: &Support) -> bool {
        self.active
            .iter()
            .chain(&self.offered)
            .any(|member| serves(member, support))
    }
}

impl PnpDocument {
    /// The supports the document's support sets name.
    #[must_use]
    pub fn named_supports(&self) -> NamedSupports<'_> {
        let named = |kind: SetKind| -> Vec<&SetMember> {
            self.content
                .iter()
                .filter_map(|entry| match entry {
                    PnpEntry::Set(set) if set.kind == kind => Some(&set.members),
                    _ => None,
                })
                .flatten()
                .collect()
        };
        let prohibited = named(SetKind::Prohibit);
        let prohibited_supports: HashSet<NamedSupport<'_>> =
            prohibited.iter().copied().map(NamedSupport::of).collect();
        let allowed = |kind: SetKind| -> Vec<&SetMember> {
            named(kind)
                .into_iter()
                .filter(|member| !prohibited_supports.contains(&NamedSupport::of(member)))
                .collect()
        };
        NamedSupports {
            active: allowed(SetKind::ActivateAtInitialization),
            offered: allowed(SetKind::ActivateAsOption),
            prohibited,
        }
    }
}

/// The support a member of a support set names: a support of the profile,
/// or a custom support by the local name of its extension element, which
/// names it in any namespace (interpretation INT-025 of the conformance
/// suite).
#[derive(PartialEq, Eq, Hash)]
enum NamedSupport<'a> {
    Defined(SupportName),
    Custom(&'a str),
}

impl<'a> NamedSupport<'a> {
    fn of(member: &'a SetMember) -> Self {
        match member {
            SetMember::Support(name) => Self::Defined(*name),
            SetMember::Extension(element) => Self::Custom(&element.name),
        }
    }
}

/// Whether the member of a support set `member` names the support that the
/// cards for `support` serve.
fn serves(member: &SetMember, support: &Support) -> bool {
    match (member, support) {
        (SetMember::Support(name), Support::Defined(defined)) => *name == defined.pnp_support(),
        (SetMember::Extension(element), Support::Extension(extension)) => {
            element.name == extension.name()
        }
        (SetMember::Support(_), Support::Extension(_))
        | (SetMember::Extension(_), Support::Defined(_)) => false,
    }
}
