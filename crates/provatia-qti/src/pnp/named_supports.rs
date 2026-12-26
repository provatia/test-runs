//! The supports a PNP document names, and when a candidate has each
//! (`specs/qti/content-inspection` "Supports of a PNP document").

use std::collections::HashSet;
use std::fmt;

use super::{PnpDocument, PnpEntry, SetKind, SetMember, SupportName, SupportSet};
use crate::catalog::Support;

/// A support as a PNP document names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NamedSupport<'a> {
    /// A support of the profile.
    Defined(SupportName),
    /// A custom support, by the local name of its extension element, which
    /// names it in any namespace (interpretation INT-025 of the conformance
    /// suite).
    Custom(&'a str),
}

impl<'a> NamedSupport<'a> {
    /// The support the member of a support set `member` names.
    pub(super) fn of(member: &'a SetMember) -> Self {
        match member {
            SetMember::Support(name) => Self::Defined(*name),
            SetMember::Extension(element) => Self::Custom(&element.name),
        }
    }
}

/// The name of the element, that of a custom support after `ext:`, as the
/// `support` of a catalog card names one.
impl fmt::Display for NamedSupport<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Defined(name) => f.write_str(name.token()),
            Self::Custom(name) => write!(f, "ext:{name}"),
        }
    }
}

/// The supports a PNP document names, by when a candidate has them, each
/// list in the order of the document and each support in it once
/// (interpretation INT-023 of the conformance suite).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedSupports<'a> {
    /// The supports active from the start: those the
    /// `activate-at-initialization-set` names, and those the document
    /// assigns and names in no support set.
    pub active: Vec<NamedSupport<'a>>,
    /// The supports the `activate-as-option-set` names, which the candidate
    /// may turn on.
    pub offered: Vec<NamedSupport<'a>>,
    /// The supports the `prohibit-set` names, which neither of the others
    /// holds.
    pub prohibited: Vec<NamedSupport<'a>>,
}

impl NamedSupports<'_> {
    /// Whether the `prohibit-set` names the support `name`.
    #[must_use]
    pub fn prohibits(&self, name: SupportName) -> bool {
        self.prohibited.contains(&NamedSupport::Defined(name))
    }

    /// Whether the cards of a catalog that serve `support` are selected:
    /// whether the support is active or offered.
    #[must_use]
    pub fn selects(&self, support: &Support) -> bool {
        let named = match support {
            Support::Defined(defined) => NamedSupport::Defined(defined.pnp_support()),
            Support::Extension(extension) => NamedSupport::Custom(extension.name()),
        };
        self.active.contains(&named) || self.offered.contains(&named)
    }
}

impl PnpDocument {
    /// The supports the document names.
    ///
    /// ```
    /// use provatia_qti::pnp::{NamedSupport, PnpDocument, SupportName};
    ///
    /// let pnp = PnpDocument::read(r#"
    ///     <access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0">
    ///       <line-reader/>
    ///       <spoken>
    ///         <reading-type>computer-read-aloud</reading-type>
    ///         <link-indication>none</link-indication>
    ///         <typing-echo>none</typing-echo>
    ///       </spoken>
    ///       <activate-as-option-set><spoken/></activate-as-option-set>
    ///     </access-for-all-pnp>"#)?;
    /// let supports = pnp.named_supports();
    /// assert_eq!(supports.active, [NamedSupport::Defined(SupportName::LineReader)]);
    /// assert_eq!(supports.offered, [NamedSupport::Defined(SupportName::Spoken)]);
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    #[must_use]
    pub fn named_supports(&self) -> NamedSupports<'_> {
        let set = |kind: SetKind| {
            self.content.iter().flat_map(move |entry| match entry {
                PnpEntry::Set(set) if set.kind == kind => members(set),
                _ => Vec::new(),
            })
        };
        let prohibited = each_once(set(SetKind::Prohibit), []);
        let offered = each_once(set(SetKind::ActivateAsOption), prohibited.iter().copied());
        let activated: HashSet<_> = set(SetKind::ActivateAtInitialization).collect();
        let optional = offered
            .iter()
            .filter(|support| !activated.contains(support));
        let active = each_once(
            self.content.iter().flat_map(|entry| match entry {
                PnpEntry::Support(support) => support
                    .name()
                    .map(NamedSupport::Defined)
                    .into_iter()
                    .collect(),
                PnpEntry::Extension(element) => vec![NamedSupport::Custom(&element.name)],
                PnpEntry::Set(set) if set.kind == SetKind::ActivateAtInitialization => members(set),
                PnpEntry::Set(_) => Vec::new(),
            }),
            prohibited.iter().chain(optional).copied(),
        );
        NamedSupports {
            active,
            offered,
            prohibited,
        }
    }
}

/// The supports `set` names.
fn members(set: &SupportSet) -> Vec<NamedSupport<'_>> {
    set.members.iter().map(NamedSupport::of).collect()
}

/// Each of `supports` once, in order, those of `others` left out.
fn each_once<'a>(
    supports: impl Iterator<Item = NamedSupport<'a>>,
    others: impl IntoIterator<Item = NamedSupport<'a>>,
) -> Vec<NamedSupport<'a>> {
    let mut seen: HashSet<_> = others.into_iter().collect();
    supports.filter(|support| seen.insert(*support)).collect()
}
