//! What the rules of response processing, of outcome processing, and of a
//! precondition are made of.

use std::fmt::Display;

use super::element::{Element, element, empty, line};

/// The value of the variable `identifier`.
pub(super) fn variable(identifier: &str) -> Element {
    empty(format!(r#"qti-variable identifier="{identifier}""#))
}

/// The number `value`.
pub(super) fn float(value: f64) -> Element {
    line(r#"qti-base-value base-type="float""#, value)
}

/// The identifier `value`.
pub(super) fn identifier(value: impl Display) -> Element {
    line(r#"qti-base-value base-type="identifier""#, value)
}

/// Whether the variable `identifier` has no value.
pub(super) fn is_null(identifier: &str) -> Element {
    element("qti-is-null", [variable(identifier)])
}

/// The sum of `values`.
pub(super) fn sum(values: impl IntoIterator<Item = Element>) -> Element {
    element("qti-sum", values)
}

/// The rule that gives the outcome `identifier` the value `value`.
pub(super) fn set(identifier: &str, value: Element) -> Element {
    let tag = format!(r#"qti-set-outcome-value identifier="{identifier}""#);
    element(tag, [value])
}
