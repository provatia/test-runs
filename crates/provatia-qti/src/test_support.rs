//! What the unit tests of several modules share: the diagnostics of a
//! rejected document, each as its line, its column, and its message.

use std::fmt::Debug;

use crate::DocumentError;

/// The diagnostics of the document `text`, which `read` rejects.
pub(crate) fn diagnostics<T: Debug>(
    read: impl FnOnce(&str) -> Result<T, DocumentError>,
    text: &str,
) -> Vec<String> {
    messages(read(text).expect_err("the document is rejected"))
}

/// The diagnostics of `error`, each as `line:column: message`.
pub(crate) fn messages(error: DocumentError) -> Vec<String> {
    error
        .into_iter()
        .map(|diagnostic| diagnostic.to_string())
        .collect()
}
