//! The command line of the conformance suite, which `src/lib.rs` describes.

use std::process::ExitCode;

fn main() -> ExitCode {
    provatia_conformance::run_command_line()
}
