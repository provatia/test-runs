//! What a client asks of attempts, a module each. Every request is
//! authenticated by an API credential, which holds the scope it needs.

pub(crate) mod annulment;
pub(crate) mod candidate_session_tokens;
pub(crate) mod corrected_content;
pub(crate) mod erasure;
pub(crate) mod files;
pub(crate) mod interventions;
pub(crate) mod observation;
pub(crate) mod rescoring;
pub(crate) mod result;
pub(crate) mod review_policy;
mod scored_before;
pub(crate) mod starting;
pub(crate) mod trail;
