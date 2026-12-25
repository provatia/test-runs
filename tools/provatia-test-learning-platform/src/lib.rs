//! A learning platform for the LTI tool's tests, built on `provatia-lti`: it
//! launches the tool it has registered, serves its key set, grants access
//! tokens for the score service, and records the scores the tool publishes.
//!
//! [`TestLearningPlatform`] runs the learning platform in a test's own
//! process, and the `provatia-test-learning-platform` executable runs it in
//! its own. [`Browser`] drives a launch in a test that runs no browser.

mod browser;
mod clock;
mod endpoints;
mod form_post;
mod platform;

pub use browser::{Browser, Page, Submission};
pub use clock::Clock;
pub use platform::{
    CreatedLink, DeepLinkingRequest, LaunchRequest, Role, TestLearningPlatform, Tool, USER_EMAIL,
    USER_NAME,
};
