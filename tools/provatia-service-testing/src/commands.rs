//! The commands of a service, held against the guide that states them.

use std::collections::BTreeSet;

use clap::Command;

/// Asserts that `guide` gives each command of `service` below another, such
/// as `tenant create`, in a code span with every option it takes and no other.
///
/// # Panics
///
/// Panics if it does not, naming the command.
pub fn assert_commands_told(service: &Command, guide: &str) {
    for group in service.get_subcommands() {
        for command in group.get_subcommands() {
            let path = format!("{} {}", group.get_name(), command.get_name());
            let taken: BTreeSet<&str> = (command.get_arguments())
                .filter_map(|option| option.get_long())
                .collect();
            let told: Vec<BTreeSet<&str>> = (guide.split('`').skip(1).step_by(2))
                .filter_map(|code| code.strip_prefix(&path))
                .filter(|rest| rest.is_empty() || rest.starts_with(' '))
                .map(|rest| {
                    rest.split([' ', '[', ']'])
                        .filter_map(|word| word.strip_prefix("--"))
                        .collect()
                })
                .collect();
            assert!(
                told.contains(&taken),
                "`{path}` takes {taken:?}, and the guide tells {told:?}"
            );
        }
    }
}
