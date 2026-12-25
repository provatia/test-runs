//! What the endpoints share beyond `provatia_api`: authentication, request
//! bodies refused with the kernel's problems, the query of a filtered page,
//! parameters of several names, idempotency keys, problem responses, and
//! work run off the asynchronous workers.

pub(crate) mod authentication;
pub(crate) mod blocking;
pub(crate) mod body;
pub(crate) mod idempotency;
pub(crate) mod pagination;
pub(crate) mod problem;
pub(crate) mod separated;
