//! What a candidate asks of their attempt, a module each. Every request is
//! authenticated by a candidate session token, as an
//! [`authentication::Candidate`].

pub(crate) mod authentication;
pub(crate) mod breaks;
mod changes;
pub(crate) mod comments;
pub(crate) mod completion;
pub(crate) mod files;
pub(crate) mod following;
pub(crate) mod moves;
mod portable;
pub(crate) mod responses;
pub(crate) mod review;
pub(crate) mod submission;
pub(crate) mod view;
