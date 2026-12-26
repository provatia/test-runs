//! The refusal of U+0000 in a JSON body, whose strings may hold it, written
//! `\u0000`, while PostgreSQL stores it in no text and no `jsonb` value.

use std::borrow::Cow;

use serde_json::Value;

use crate::error::InvalidField;
use crate::members::json_pointer;
use crate::problem::MAX_ERRORS_LISTED;

/// What is wrong with a text that holds the character.
pub(crate) const DETAIL: &str = "must not hold the control character U+0000";

/// Each string of `body` that holds the character, a member's name
/// included, by its JSON pointer. Past the first [`MAX_ERRORS_LISTED`] a
/// string is counted and not named, since a problem lists no more: each
/// pointer may be nearly as long as the body, and a body holds thousands of
/// strings. The body nests no deeper than
/// [`MAX_NESTING_LEVELS`](crate::MAX_NESTING_LEVELS), so neither does the
/// walk.
pub(crate) fn in_body(body: &Value) -> Vec<InvalidField> {
    let mut invalid = Vec::new();
    walk(body, &mut Vec::new(), &mut invalid);
    invalid
}

/// Adds to `invalid` each string of `value`, which `path` leads to, that
/// holds the character.
fn walk<'a>(value: &'a Value, path: &mut Vec<Cow<'a, str>>, invalid: &mut Vec<InvalidField>) {
    match value {
        Value::String(text) if text.contains('\0') => found(path, invalid),
        Value::Array(items) => {
            for (position, item) in items.iter().enumerate() {
                path.push(Cow::Owned(position.to_string()));
                walk(item, path, invalid);
                path.pop();
            }
        }
        Value::Object(members) => {
            for (name, member) in members {
                path.push(Cow::Borrowed(name));
                if name.contains('\0') {
                    found(path, invalid);
                } else {
                    walk(member, path, invalid);
                }
                path.pop();
            }
        }
        _ => {}
    }
}

/// Adds to `invalid` the string at `path`, named while a problem lists it.
fn found(path: &[Cow<'_, str>], invalid: &mut Vec<InvalidField>) {
    let field = if invalid.len() < MAX_ERRORS_LISTED {
        let segments: Vec<&str> = path.iter().map(AsRef::as_ref).collect();
        json_pointer(&segments)
    } else {
        String::new()
    };
    invalid.push(InvalidField::new(field, DETAIL));
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// The fields `invalid` names.
    fn named(invalid: &[InvalidField]) -> Vec<&str> {
        invalid.iter().map(|field| field.field.as_str()).collect()
    }

    #[test]
    fn each_string_that_holds_the_character_is_named_at_its_depth() {
        let body = json!({
            "title": "Mars",
            "sections": [{ "title": "A" }, { "title": "B\0", "items": ["\0", "C"] }],
            "val\0ues": 1,
        });
        assert_eq!(
            named(&in_body(&body)),
            ["/sections/1/items/0", "/sections/1/title", "/val\0ues"]
        );
        assert_eq!(
            named(&in_body(&json!({ "title": "\\u0000" }))),
            Vec::<&str>::new()
        );
    }

    #[test]
    fn a_string_past_those_a_problem_lists_is_counted_and_not_named() {
        let invalid = in_body(&json!(vec!["\0"; MAX_ERRORS_LISTED + 1]));
        assert_eq!(invalid.len(), MAX_ERRORS_LISTED + 1);
        assert_eq!(named(&invalid)[MAX_ERRORS_LISTED - 1..], ["/99", ""]);
    }
}
