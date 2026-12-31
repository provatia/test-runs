//! The cohort scores of an examination, as a template states them for the
//! tests made from it.

use provatia_qti::Identifier;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

provatia_api::named_values! {
    /// How a cohort score is computed.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Method("a method of a cohort score", "How a cohort score is computed.") {
        /// The source outcome standardised over the cohort.
        Standardised = "standardised",
        /// The ability a two-parameter logistic model estimates from the
        /// attempt's own answers and the items' parameters. An item left
        /// without an answer counts as answered wrong, and one the attempt
        /// was not given for nothing.
        Irt2pl = "irt_2pl",
    }
}

/// A cohort score an examination states, as the API writes it and the
/// database holds it. The members its method does not use are absent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct CohortScore {
    /// How it is computed.
    pub method: Method,
    /// The mean of its scale, of at most 2 decimals.
    pub mean: f64,
    /// The standard deviation of its scale, greater than 0 and of at most 2
    /// decimals.
    #[schema(exclusive_minimum = 0)]
    pub standard_deviation: f64,
    /// The test outcome it is written to, which the test declares
    /// `externalMachine`, of single cardinality and base type `float`.
    #[schema(value_type = String, min_length = 1, max_length = 1024)]
    pub target: Identifier,
    /// Of a `standardised` score, the test outcome, of single cardinality and
    /// base type `integer` or `float`, it standardises.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<String>, required = false, nullable = false, min_length = 1, max_length = 1024)]
    pub source: Option<Identifier>,
    /// Of an `irt_2pl` score, the item outcome variable whose default value
    /// is each item's discrimination a.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<String>, required = false, nullable = false, min_length = 1, max_length = 1024)]
    pub discrimination: Option<Identifier>,
    /// Of an `irt_2pl` score, the item outcome variable whose default value
    /// is each item's difficulty b.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<String>, required = false, nullable = false, min_length = 1, max_length = 1024)]
    pub difficulty: Option<Identifier>,
    /// The test part or section it is of: it covers the attempts that were
    /// given a question of it, opened or not, and writes NULL to the others,
    /// and an ability uses its items alone. The whole test when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<String>, required = false, nullable = false, min_length = 1, max_length = 1024)]
    pub items_of: Option<Identifier>,
}
