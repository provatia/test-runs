//! What the kernel does with attempts of its own accord: the workers of its
//! queues, and the work of the bulk jobs.

pub(crate) mod bulk_jobs;
pub(crate) mod deadlines;
pub(crate) mod engine_calls;
pub(crate) mod removal;
mod rescoring;
