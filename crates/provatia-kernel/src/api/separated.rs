//! Query parameters that hold several names, separated by commas.

/// What each name of `list`, separated by commas, stands for, as `named` gives
/// it.
///
/// # Errors
///
/// Names the first that stands for nothing, being none of what `noun` names in
/// the plural, and counts the others, so that the refusal's length does not
/// grow with the query's.
pub(crate) fn separated<T>(
    list: &str,
    named: impl Fn(&str) -> Option<T>,
    noun: &str,
) -> Result<Vec<T>, String> {
    let mut unknown = list.split(',').filter(|name| named(name).is_none());
    let Some(first) = unknown.next() else {
        return Ok(list.split(',').filter_map(named).collect());
    };
    Err(match unknown.count() {
        0 => format!("names {first}, which is none of the {noun}"),
        others => format!("names {first} and {others} more that are none of the {noun}"),
    })
}
