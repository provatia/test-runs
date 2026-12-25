//! A CAT engine for the kernel's tests: the six operations of the CAT 1.0
//! REST binding, behind the OAuth 2.0 client credentials grant, each section
//! answering with the stages its configuration scripts.
//!
//! [`TestCatEngine`] runs the engine in a test's own process, [`serve`]
//! runs it as the engine's executable does, and [`SectionSettings`] is the
//! configuration a test packages for each adaptive section.

mod endpoints;
mod engine;
mod settings;

pub use engine::{CLIENT_ID, CLIENT_SECRET, Injection, Operation, Received, TestCatEngine, serve};
pub use settings::SectionSettings;
