//! Questions: items of the item bank as staff write and read them, by a
//! kind, texts, and answers, without the words of QTI
//! (`specs/platform/questions`). The kernel holds a question as its QTI
//! document alone, which `provatia-authoring` writes and reads again.

pub(crate) mod endpoints;
pub mod files;
pub(crate) mod passages;
pub(crate) mod places;
pub(crate) mod requests;
pub(crate) mod storing;
