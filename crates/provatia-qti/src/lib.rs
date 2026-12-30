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
mod element;
mod extension;
mod item;
mod modeled;
mod pattern;
mod processing;
mod simple_types;
mod stylesheet;
mod test;
#[cfg(test)]
mod test_support;
mod validate;
mod variable_value;
mod variables;

pub use capped_list::CappedList;
pub use catalog::{
    Card, CardContent, CardEntry, CardResources, Catalog, CatalogInfo, DefinedSupport, FileHref,
    HtmlContent, Support,
};
pub use content::interaction::InteractionKind;
pub use content_inspection::{
    AdaptiveSection, AnswerScores, AssetHref, AssetKind, CatalogCard, ContextVariable, Description,
    DocumentKind, Outcome, PartChoice, PartStructure, SectionStructure, SectionsDescription,
    TestStructure, TimeLimitsDescription, UnmatchedKey, UsedInteraction, VendorExtension,
    VendorExtensionKind, rewrite_file_references, visit_asset_references,
};
pub use diagnostics::{
    Diagnostic, DocumentError, Location, MAX_DIAGNOSTICS_REPORTED, MAX_QUOTED_BYTES, Position,
    excerpt,
};
pub use element::unsafe_markup::is_scripting_url;
pub use extension::{
    ExtensionElement, ExtensionNode, Fallback, FallbackNode, Include, IncludeNode, IncludeParse,
};
pub use item::{
    AssessmentItem, AssessmentStimulus, AssessmentStimulusRef, Calculator, CalculatorType,
    CompanionMaterialKind, CompanionMaterialsInfo, FileInfo, Increments, ItemBody, Measure,
    Protractor, ProtractorIncrements, Rule, RuleSystem, Scale, SiAngle, SiLength, StimulusBody,
    UsAngle, UsLength,
};
pub use modeled::{ModeledElement, modeled};
pub use pattern::{Automaton, RegularExpression, RegularExpressionError};
pub use processing::{
    Branch, Condition, OutcomeProcessing, OutcomeRule, ResponseProcessing, ResponseRule, SetValue,
    StandardTemplate, TemplateProcessing, TemplateRule,
};
pub use simple_types::{
    Canonical, Coords, Decimal, ExtensionAttribute, ExtensionName, IdReferences, Identifier,
    IdentifierError, Identifiers, Language, LanguageError, Lexical, MimeType, MimeTypeError,
    NumberOrVariable, Shape, View, Views, parse_boolean, parse_double,
};
pub use stylesheet::Stylesheet;
pub use test::{
    AdaptiveRef, AdaptiveSelection, AssessmentItemRef, AssessmentSection, AssessmentSectionRef,
    AssessmentTest, BranchRule, Controls, HeldRubricBlock, ItemControl, ItemSessionControl,
    ItemVariableName, NavigationMode, Ordering, PreCondition, ResolvedTest, ScoringComparison,
    ScoringPart, SectionAssembly, SectionMember, Selection, SubmissionMode, TemplateDefault,
    TestDifference, TestDifferenceKind, TestFeedback, TestFeedbackAccess, TestPart,
    TestPartSection, TimeLimits, VariableMapping, Weight,
};
pub use validate::DeclaredVariables;
pub use variable_value::{
    File, MatchKey, Single, VariableValue, as_seen, case_folded, composed, initial_value,
    initial_values, shown,
};
pub use variables::{
    AreaMapEntry, AreaMapping, BaseType, Cardinality, ContextDeclaration, CorrectResponse,
    DefaultValue, ExternalScored, InterpolationTable, InterpolationTableEntry, LookupTable,
    MapEntry, Mapping, MappingAttributes, MatchTable, MatchTableEntry, OutcomeDeclaration, Pair,
    Point, ResponseDeclaration, TemplateDeclaration, Value, ValueType,
};
