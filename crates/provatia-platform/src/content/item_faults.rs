//! What will not work in an item, as the kernel finds it when it stores a
//! version: a key that no candidate can give, and materials that Provatia
//! does not show to candidates.

use provatia_kernel_client::QtiIdentifier;
use serde::Serialize;
use utoipa::ToSchema;

provatia_api::named_values! {
    /// What is wrong with the key of an item.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum KeyFault("what is wrong with a key", "What is wrong with the key of an item.") {
        /// No response to the item scores.
        ScoresNobody = "scores_nobody",
        /// Its key holds an answer that no candidate can give, and may still
        /// give points for another.
        UnmatchedKey = "unmatched_key",
    }
}

impl From<provatia_kernel_client::KeyFault> for KeyFault {
    fn from(fault: provatia_kernel_client::KeyFault) -> Self {
        match fault {
            provatia_kernel_client::KeyFault::ScoresNobody => Self::ScoresNobody,
            provatia_kernel_client::KeyFault::UnmatchedKey => Self::UnmatchedKey,
        }
    }
}

provatia_api::named_values! {
    /// A kind of companion material that an item declares.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum CompanionMaterialKind(
        "a kind of companion material",
        "A kind of companion material that an item declares, which Provatia does not show to candidates."
    ) {
        /// A calculator.
        Calculator = "calculator",
        /// A ruler.
        Rule = "rule",
        /// A protractor.
        Protractor = "protractor",
        /// A file, such as a table to read.
        DigitalMaterial = "digital_material",
        /// A thing to hand out, such as a globe.
        PhysicalMaterial = "physical_material",
    }
}

impl From<provatia_kernel_client::CompanionMaterialKind> for CompanionMaterialKind {
    fn from(kind: provatia_kernel_client::CompanionMaterialKind) -> Self {
        use provatia_kernel_client::CompanionMaterialKind as Kernel;
        match kind {
            Kernel::Calculator => Self::Calculator,
            Kernel::Rule => Self::Rule,
            Kernel::Protractor => Self::Protractor,
            Kernel::DigitalMaterial => Self::DigitalMaterial,
            Kernel::PhysicalMaterial => Self::PhysicalMaterial,
        }
    }
}

/// A response variable of an item whose key no candidate can give.
#[derive(Debug, Serialize, ToSchema)]
pub(super) struct UnmatchedKey {
    /// The response variable.
    #[schema(value_type = String)]
    variable: QtiIdentifier,
    /// The answers of its key that no candidate can give: an identifier that
    /// is no option, or a pair that the question does not make, such as
    /// `T1 G3`.
    values: Vec<String>,
    /// How many answers of the key a candidate can give at most, where it
    /// holds more; absent otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    most: Option<u64>,
    /// The identifiers of the options, in document order.
    options: Vec<String>,
    /// The line its declaration begins on, counted from 1.
    line: u32,
    /// The column its declaration begins at, counted from 1 in characters.
    column: u32,
}

impl From<provatia_kernel_client::UnmatchedKeyDescription> for UnmatchedKey {
    fn from(key: provatia_kernel_client::UnmatchedKeyDescription) -> Self {
        Self {
            variable: key.variable,
            values: key.values,
            most: key.most,
            options: key.options,
            line: key.line,
            column: key.column,
        }
    }
}

/// The entries that no answer reaches in the mapping of a response variable of
/// an item.
#[derive(Debug, Serialize, ToSchema)]
pub(super) struct HiddenEntries {
    /// The response variable.
    #[schema(value_type = String)]
    variable: QtiIdentifier,
    /// The answer that each is for, in document order: an entry before it takes
    /// every such answer, and gives other points.
    keys: Vec<String>,
}

impl From<provatia_kernel_client::HiddenEntriesDescription> for HiddenEntries {
    fn from(hidden: provatia_kernel_client::HiddenEntriesDescription) -> Self {
        Self {
            variable: hidden.variable,
            keys: hidden.keys,
        }
    }
}

/// A material that an item declares for its candidates.
#[derive(Debug, Serialize, ToSchema)]
pub(super) struct CompanionMaterial {
    /// Its kind.
    kind: CompanionMaterialKind,
    /// What its author calls it; absent where it has no name.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    title: Option<String>,
}

impl From<provatia_kernel_client::CompanionMaterialDescription> for CompanionMaterial {
    fn from(material: provatia_kernel_client::CompanionMaterialDescription) -> Self {
        Self {
            kind: material.kind.into(),
            title: material.title,
        }
    }
}
