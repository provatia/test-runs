//! The names the kernel gives and takes for what an item asks of a
//! candidate: the element name of an interaction, and, for a portable custom
//! interaction, the type that tells one from another as well.

use provatia_qti::{InteractionKind, UsedInteraction};

use crate::api::separated::separated;

/// The most names a list is limited to at once, more than QTI has kinds, so
/// that a client can name each kind it knows, and a type of its own.
const MAX_NAMES: usize = 30;

/// The name of each of `interactions`.
pub(super) fn names(interactions: &[UsedInteraction]) -> Vec<String> {
    interactions.iter().map(ToString::to_string).collect()
}

/// The names that the query parameter `given` holds, separated by commas.
///
/// # Errors
///
/// Refuses a name that [`names`] gives no interaction, and more than
/// [`MAX_NAMES`].
pub(super) fn read(given: &str) -> Result<Vec<String>, String> {
    let names = separated(given, named, "names of interactions")?;
    if names.len() > MAX_NAMES {
        return Err(format!("names more than {MAX_NAMES} interactions"));
    }
    Ok(names)
}

/// `name`, when an item can hold an interaction of the name.
fn named(name: &str) -> Option<String> {
    let (element, of_type) = match name.split_once(':') {
        Some((element, of_type)) => (element, Some(of_type)),
        None => (name, None),
    };
    let is_custom = InteractionKind::from_token(element)? == InteractionKind::PortableCustom;
    (is_custom == of_type.is_some()).then(|| name.to_owned())
}
