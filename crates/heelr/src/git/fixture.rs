//! What tests share of git: a repository to work in, and a way to run git in it.

use std::fs;

use tempfile::TempDir;

use super::*;

/// Runs `git <args>` in `folder` as a person with a name, and fails the test when git
/// fails.
pub(crate) fn run(folder: &Path, args: &[&str]) -> String {
    let output = in_folder("git", folder)
        .args(["-c", "user.name=Test", "-c", "user.email=test@localhost"])
        .args(["-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false"])
        .args(["-c", "core.autocrlf=false"])
        .args(args)
        .output()
        .unwrap();
    assert!(output.status.success(), "git {args:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap()
}

/// A repository on `main` with one commit that holds `kept.txt`, which checks files out
/// as they're committed whatever the machine's `core.autocrlf` is. [`run`] passes
/// `core.autocrlf=false` to git, and the code under test doesn't. With a machine's
/// `core.autocrlf=true`, as on CI's Windows runner, a worktree the code makes would hold
/// CRLF files that `run` then sees as changed.
pub(crate) fn repository() -> TempDir {
    let folder = TempDir::new().unwrap();
    run(
        folder.path(),
        &["init", "--quiet", "--initial-branch", "main"],
    );
    run(folder.path(), &["config", "core.autocrlf", "false"]);
    fs::write(folder.path().join("kept.txt"), "one\ntwo\n").unwrap();
    run(folder.path(), &["add", "kept.txt"]);
    run(folder.path(), &["commit", "--quiet", "--message", "first"]);
    folder
}

/// A bare clone of [`repository`] laid out with its worktrees beside it: the repository in
/// `.bare/`, a `.git` file that points at it, and a worktree of `main` in `main/`. The top
/// folder has no work tree. Like [`repository`], it checks files out as they're committed.
pub(crate) fn bare_clone() -> TempDir {
    let source = repository();
    let folder = TempDir::new().unwrap();
    let bare = folder.path().join(".bare");
    let source_path = source.path().to_str().unwrap();
    run(
        folder.path(),
        &[
            "clone",
            "--quiet",
            "--bare",
            source_path,
            bare.to_str().unwrap(),
        ],
    );
    fs::write(folder.path().join(".git"), "gitdir: ./.bare\n").unwrap();
    run(folder.path(), &["config", "core.autocrlf", "false"]);
    let main = folder.path().join("main");
    run(
        folder.path(),
        &["worktree", "add", "--quiet", main.to_str().unwrap(), "main"],
    );
    folder
}

/// Writes `text` to the file `name` in `folder`, commits it, and gives the commit.
pub(crate) fn commit_file(folder: &Path, name: &str, text: &str) -> String {
    fs::write(folder.join(name), text).unwrap();
    run(folder, &["add", name]);
    run(folder, &["commit", "--quiet", "--message", name]);
    head(folder).unwrap().unwrap()
}

/// Adds a worktree in `fix/` under `repo` on a new branch `fix`, which starts where `main`
/// is, as a run's worktree does, and gives its folder.
pub(crate) fn run_worktree(repo: &Path) -> PathBuf {
    run(
        repo,
        &["worktree", "add", "--quiet", "-b", "fix", "fix", "main"],
    );
    repo.join("fix")
}
