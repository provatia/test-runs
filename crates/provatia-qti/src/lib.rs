#![doc = include_str!("../README.md")]
// `qti_enumeration!` writes the tokens of an enumeration into its expected
// text by expanding once per token, and the WAI-ARIA roles of `Role` need
// more expansions than the default limit of 128.
#![recursion_limit = "256"]

pub mod binding;
pub mod content;
pub mod decimal;
pub mod expression;
pub mod pnp;
pub mod results;
pub mod xml;

mod capped_list;
mod catalog;
mod content_inspection;
mod diagnostics;
mod extension;
mod item;
mod modeled;
mod pattern;
mod processing;
mod read;
mod shape;
mod simple_types;
mod srcset;
mod stylesheet;
mod test;
#[cfg(test)]
mod test_support;
mod validate;
mod variable_value;
mod variables;
mod write;

pub use capped_list::CappedList;
pub use catalog::{
    Card, CardContent, CardEntry, CardResources, Catalog, CatalogInfo, DefinedSupport, FileHref,
    HtmlContent, Support,
};
pub use content_inspection::{
    AdaptiveSection, AssetHref, AssetKind, CatalogCard, ContextVariable, Description, DocumentKind,
    Feature, InteractionKind, MisfitRule, Outcome, PartStructure, SectionStructure,
    SectionsDescription, TestStructure, TimeLimitsDescription, UsedInteraction, ValueType,
    VendorExtension, VendorExtensionKind, View, Views, rewrite_file_references,
    visit_asset_references,
};
pub use diagnostics::{
    Diagnostic, DocumentError, Location, MAX_DIAGNOSTICS_REPORTED, MAX_QUOTED_BYTES, Position,
    excerpt,
};
pub use extension::{
    ExtensionElement, ExtensionNode, Fallback, FallbackNode, Include, IncludeNode, IncludeParse,
};
pub use item::{
    AssessmentItem, AssessmentStimulus, AssessmentStimulusRef, Calculator, CalculatorType,
    CompanionMaterialsInfo, FileInfo, Increments, ItemBody, Measure, Protractor,
    ProtractorIncrements, Rule, RuleSystem, Scale, SiAngle, SiLength, StimulusBody, UsAngle,
    UsLength,
};
pub use modeled::{ModeledElement, modeled};
pub use pattern::{CharacterClass, RegularExpression, RegularExpressionError};
pub use processing::{
    Branch, Condition, OutcomeProcessing, OutcomeRule, ResponseProcessing, ResponseRule, SetValue,
    StandardTemplate, TemplateProcessing, TemplateRule,
};
pub use shape::{Coords, Shape};
pub use simple_types::{
    Canonical, Decimal, ExtensionAttribute, ExtensionName, IdReferences, Identifier,
    IdentifierError, Identifiers, IntOrIdentifier, Language, LanguageError, Lexical, MimeType,
    MimeTypeError, NumberOrVariable, parse_boolean, parse_double,
};
pub use stylesheet::Stylesheet;
pub use test::{
    AdaptiveRef, AdaptiveSelection, AssessmentItemRef, AssessmentSection, AssessmentSectionRef,
    AssessmentTest, BranchRule, Controls, HeldRubricBlock, ItemSessionControl, ItemVariableName,
    NavigationMode, Ordering, PreCondition, SectionAssembly, SectionMember, Selection,
    SubmissionMode, TemplateDefault, TestFeedback, TestFeedbackAccess, TestPart, TestPartSection,
    TimeLimits, VariableMapping, Weight,
};
pub use validate::DeclaredVariables;
pub use validate::unsafe_markup::is_scripting_url;
pub use variable_value::{
    File, MatchKey, Single, VariableValue, composed, initial_value, initial_values,
};
pub use variables::{
    AreaMapEntry, AreaMapping, BaseType, BaseValue, Cardinality, ContextDeclaration,
    CorrectResponse, DefaultValue, ExternalScored, InterpolationTable, InterpolationTableEntry,
    LookupTable, MapEntry, Mapping, MappingAttributes, MatchTable, MatchTableEntry,
    OutcomeDeclaration, Pair, Point, ResponseDeclaration, TemplateDeclaration, Value,
};
