//! What tests share of git: a repository to work in, and a way to run git in it.

use std::fs;

use tempfile::TempDir;

use super::*;

/// Runs `git <args>` in `folder` as a person with a name, and fails the test when git
/// fails.
pub(crate) fn run(folder: &Path, args: &[&str]) -> String {
    let output = in_folder("git", folder)
        .args(["-c", "user.name=Test", "-c", "user.email=test@localhost"])
        .args(["-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"])
        .args(args)
        .output()
        .unwrap();
    assert!(output.status.success(), "git {args:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap()
}

/// A repository on `main` with one commit that holds `kept.txt`.
pub(crate) fn repository() -> TempDir {
    let folder = TempDir::new().unwrap();
    run(
        folder.path(),
        &["init", "--quiet", "--initial-branch", "main"],
    );
    fs::write(folder.path().join("kept.txt"), "one\ntwo\n").unwrap();
    run(folder.path(), &["add", "kept.txt"]);
    run(folder.path(), &["commit", "--quiet", "--message", "first"]);
    folder
}
