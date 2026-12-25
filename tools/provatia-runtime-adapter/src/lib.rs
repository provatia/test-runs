//! The interpreter of runtime fixtures, which the adapter's program and the
//! corpus test of `provatia-qti-runtime` share.

mod input;
mod session;
mod timestamp;

pub use input::{Applied, apply};
pub use session::{ContentError, OpenError, OpenSession, open, open_fixture, version};
pub use timestamp::parse_timestamp;
