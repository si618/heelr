//! What tests share of git: a repository to work in, and a way to run git in it.

use std::fs;
use std::sync::LazyLock;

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

/// The files and folders of a repository that git made once, for each test to have a copy of.
/// They're kept in memory, because a static is never dropped and would leave its folder behind.
struct Template {
    /// The folder each copy goes in: the temporary folder, spelled as git spells it.
    within: PathBuf,
    folders: Vec<PathBuf>,
    files: Vec<(PathBuf, Vec<u8>)>,
}

impl Template {
    /// Reads all that `folder` holds, without the sample hooks, which git never runs. Each copy
    /// goes in the parent of `sibling`, a folder spelled as git spells it.
    fn of(folder: &Path, sibling: &Path) -> Self {
        let mut template = Self {
            // Git separates with `/` on Windows too, and `components` gives the platform's own.
            within: sibling.parent().unwrap().components().collect(),
            folders: Vec::new(),
            files: Vec::new(),
        };
        let mut left = vec![folder.to_path_buf()];
        while let Some(next) = left.pop() {
            for entry in fs::read_dir(next).unwrap() {
                let path = entry.unwrap().path();
                let within = path.strip_prefix(folder).unwrap().to_path_buf();
                if path.is_dir() {
                    template.folders.push(within);
                    left.push(path);
                } else if path.extension().is_none_or(|ending| ending != "sample") {
                    template.files.push((within, fs::read(&path).unwrap()));
                }
            }
        }
        template
    }

    /// A new folder that holds a copy.
    fn copy(&self) -> TempDir {
        let copy = TempDir::new_in(&self.within).unwrap();
        for folder in &self.folders {
            fs::create_dir_all(copy.path().join(folder)).unwrap();
        }
        for (path, bytes) in &self.files {
            fs::write(copy.path().join(path), bytes).unwrap();
        }
        copy
    }
}

/// A repository on `main` with one commit that holds `kept.txt`, which checks files out
/// as they're committed whatever the machine's `core.autocrlf` is. [`run`] passes
/// `core.autocrlf=false` to git, and the code under test doesn't. With a machine's
/// `core.autocrlf=true`, as on CI's Windows runner, a worktree the code makes would hold
/// CRLF files that `run` then sees as changed.
pub(crate) fn repository() -> TempDir {
    // Each test gets a copy, so the first commit has the same id in all of them.
    static MADE: LazyLock<Template> = LazyLock::new(|| {
        let folder = TempDir::new().unwrap();
        run(
            folder.path(),
            &["init", "--quiet", "--initial-branch", "main"],
        );
        run(folder.path(), &["config", "core.autocrlf", "false"]);
        fs::write(folder.path().join("kept.txt"), "one\ntwo\n").unwrap();
        run(folder.path(), &["add", "kept.txt"]);
        run(folder.path(), &["commit", "--quiet", "--message", "first"]);
        Template::of(folder.path(), &root(folder.path()).unwrap())
    });
    MADE.copy()
}

/// A bare clone of [`repository`] laid out with its worktrees beside it: the repository in
/// `.bare/`, a `.git` file that points at it, and a worktree of `main` in `main/`. The top
/// folder has no work tree. Like [`repository`], it checks files out as they're committed.
pub(crate) fn bare_clone() -> TempDir {
    static MADE: LazyLock<Template> = LazyLock::new(|| {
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
        Template::of(folder.path(), source.path())
    });
    let folder = MADE.copy();
    // Git makes the worktree in each copy, because it writes the folder's own path in two files.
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
