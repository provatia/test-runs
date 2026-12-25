//! Finding the files a check reads.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::Result;

/// The files under `directory`, at any depth, that `keep` accepts, in order
/// of path.
pub(crate) fn files(directory: &Path, keep: &dyn Fn(&Path) -> bool) -> Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    collect(directory, keep, &mut found)?;
    found.sort();
    Ok(found)
}

/// The files of the repository at `repository` whose names match one of
/// `patterns`, such as `*.rs`, relative to it: those it tracks and those it
/// would track, and none that it ignores, such as fetched sources and the
/// output of a build, which may hold stale copies of the others.
pub(crate) fn repository_files(repository: &Path, patterns: &[&str]) -> Result<Vec<PathBuf>> {
    let output = Command::new("git")
        .arg("-C")
        .arg(repository)
        .args([
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
            "--",
        ])
        .args(patterns)
        .output()
        .map_err(|error| format!("cannot run git: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "git ls-files failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )
        .into());
    }
    let mut found: Vec<PathBuf> = String::from_utf8(output.stdout)?
        .split_terminator('\0')
        .map(PathBuf::from)
        .collect();
    found.sort();
    found.dedup();
    Ok(found)
}

fn collect(directory: &Path, keep: &dyn Fn(&Path) -> bool, out: &mut Vec<PathBuf>) -> Result<()> {
    let entries =
        fs::read_dir(directory).map_err(|error| format!("{}: {error}", directory.display()))?;
    for entry in entries {
        let path = entry?.path();
        if path.is_dir() {
            collect(&path, keep, out)?;
        } else if keep(&path) {
            out.push(path);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_material::Scratch;

    #[test]
    fn the_files_of_a_repository_leave_out_those_it_ignores() {
        let repository = Scratch::new();
        let git = |arguments: &[&str]| {
            let status = Command::new("git")
                .arg("-C")
                .arg(repository.path())
                .args(arguments)
                .status()
                .expect("git runs");
            assert!(status.success(), "git {arguments:?}");
        };
        git(&["init", "--quiet"]);
        repository.write(".gitignore", "dist/\n");
        repository.write("src/orbits.ts", "");
        repository.write("src/notes.txt", "");
        repository.write("dist/orbits.d.ts", "");
        repository.write("README.md", "");
        git(&["add", "README.md"]);
        assert_eq!(
            repository_files(repository.path(), &["*.ts", "*.md"]).expect("git lists the files"),
            [PathBuf::from("README.md"), PathBuf::from("src/orbits.ts")]
        );
    }
}
