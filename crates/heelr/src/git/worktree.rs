//! The git calls that make a worktree for a run: which repository a folder is in, whether
//! a branch is taken, adding the worktree, whether it holds any work yet, moving it
//! to a later start, adding it again on its branch, and removing it.

use std::path::{Path, PathBuf};

use super::{commit, git, head, root, try_git};
use crate::error::Error;

/// The repository a folder is in, as `git worktree list` names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repository {
    /// The repository's main worktree, or its git folder when it's bare.
    pub main: PathBuf,
    /// Whether the repository is bare, as a clone with its worktrees beside it is.
    pub bare: bool,
}

/// The repository `folder` is in, or `None` when it's in none. A bare repository's own
/// folder counts, though it has no work tree, and so does a folder whose `.git` file
/// points at one.
pub fn repository_of(folder: &Path) -> Result<Option<Repository>, Error> {
    // `-z` would keep a path with a line break whole, and needs git 2.36. An older git
    // refuses it, which would read as no repository at all.
    let printed = try_git(folder, &["worktree", "list", "--porcelain"])?;
    Ok(printed.as_deref().and_then(parse_main))
}

/// Reads the first worktree from what `git worktree list --porcelain` prints: a line for
/// each field, and an empty line after each worktree. Git lists the main worktree first.
fn parse_main(printed: &str) -> Option<Repository> {
    let mut fields = printed.lines().take_while(|field| !field.is_empty());
    let main = fields.next()?.strip_prefix("worktree ")?;
    Some(Repository {
        main: PathBuf::from(main),
        bare: fields.any(|field| field == "bare"),
    })
}

/// A worktree as `git worktree list --porcelain` prints it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Listed {
    path: PathBuf,
    /// The commit its `HEAD` names, which a bare repository has none of.
    head: Option<String>,
    /// The branch it has checked out, or `None` when it's detached or bare. Git shows a
    /// worktree that's rebasing or bisecting as detached.
    branch: Option<String>,
}

/// Each worktree in the repository `folder` is in. One whose folder is gone stays listed
/// until git prunes it.
fn listed(folder: &Path) -> Result<Vec<Listed>, Error> {
    let printed = git(folder, &["worktree", "list", "--porcelain"], None)?;
    Ok(parse_listed(&printed))
}

/// Reads each worktree from what `git worktree list --porcelain` prints.
fn parse_listed(printed: &str) -> Vec<Listed> {
    printed
        .split("\n\n")
        .filter_map(|fields| {
            let mut lines = fields.lines();
            let path = lines.next()?.strip_prefix("worktree ")?;
            let mut worktree = Listed {
                path: PathBuf::from(path),
                head: None,
                branch: None,
            };
            for field in lines {
                if let Some(head) = field.strip_prefix("HEAD ") {
                    worktree.head = Some(head.to_string());
                } else if let Some(branch) = field.strip_prefix("branch refs/heads/") {
                    worktree.branch = Some(branch.to_string());
                }
            }
            Some(worktree)
        })
        .collect()
}

/// The worktrees in the repository `folder` is in that have `branch` checked out, as
/// `git worktree list` names them. One whose folder is gone stays listed until git prunes
/// it.
pub fn checked_out(folder: &Path, branch: &str) -> Result<Vec<PathBuf>, Error> {
    let on = |worktree: &Listed| worktree.branch.as_deref() == Some(branch);
    let listed = listed(folder)?.into_iter().filter(on);
    Ok(listed.map(|worktree| worktree.path).collect())
}

/// Whether a branch, a tag, or a remote-tracking branch in the repository `folder` is in
/// reaches `commit`: whether a ref that keeps commits on purpose keeps it, besides a
/// worktree's own `HEAD`. A remote-tracking branch means the remote holds it too. The
/// stash and Heelr's own refs don't count: a stash dropped anywhere, or a review round
/// cleaned up, would leave the commit with nothing. A commit git doesn't have isn't
/// reached.
fn reached(folder: &Path, commit: &str) -> Result<bool, Error> {
    let format = "--format=%(refname)";
    let kept = ["refs/heads", "refs/tags", "refs/remotes"];
    let args = ["for-each-ref", "--count=1", format, "--contains", commit];
    let args: Vec<&str> = args.into_iter().chain(kept).collect();
    Ok(try_git(folder, &args)?.is_some_and(|refs| !refs.trim().is_empty()))
}

/// Whether `a` and `b` name the same place, though neither need be there. Git names a
/// worktree with `/` on Windows, where a path Heelr joins has `\`.
fn same_place(a: &Path, b: &Path) -> bool {
    let parent = |path: &Path| path.parent().and_then(|parent| parent.canonicalize().ok());
    a == b || (a.file_name() == b.file_name() && parent(a).is_some() && parent(a) == parent(b))
}

/// Whether the repository `folder` is in has a branch called `branch`.
pub fn has_branch(folder: &Path, branch: &str) -> Result<bool, Error> {
    Ok(commit(folder, &format!("refs/heads/{branch}"))?.is_some())
}

/// Whether `folder` is the top of a work tree on `branch`, at `commit`, with nothing
/// changed and no file git doesn't know of: a worktree that holds no work yet.
pub fn untouched(folder: &Path, branch: &str, commit: &str) -> Result<bool, Error> {
    let same = |a: &Path, b: &Path| a.canonicalize().ok() == b.canonicalize().ok();
    if !root(folder).is_ok_and(|top| same(&top, folder)) {
        return Ok(false);
    }
    let on = try_git(folder, &["symbolic-ref", "--quiet", "--short", "HEAD"])?;
    if on.as_deref().map(str::trim) != Some(branch) || head(folder)?.as_deref() != Some(commit) {
        return Ok(false);
    }
    let status = ["status", "--porcelain", "--untracked-files=all"];
    Ok(try_git(folder, &status)?.is_some_and(|changed| changed.trim().is_empty()))
}

/// Moves the branch the worktree at `folder` is on to `commit`, and its files with it.
/// Git refuses when a change in the worktree would be lost, so it's for a worktree that
/// [`untouched`] says holds no work.
pub fn move_to(folder: &Path, commit: &str) -> Result<(), Error> {
    git(folder, &["reset", "--quiet", "--keep", commit], None).map(drop)
}

/// Removes the worktree at `path` and its branch `branch` from the repository `folder` is
/// in. Git refuses a worktree with changes in it, so it's for a worktree just made.
pub fn remove_worktree(folder: &Path, path: &Path, branch: &str) -> Result<(), Error> {
    let path = path.to_string_lossy();
    git(folder, &["worktree", "remove", &path], None)?;
    git(folder, &["branch", "--quiet", "-D", branch], None).map(drop)
}

/// Adds a worktree at `path`, a folder that's gone, on `branch`, which exists, to the
/// repository `folder` is in. It's for a branch whose worktree was removed.
///
/// Git lists a worktree whose folder was deleted until it's pruned. It refuses a new
/// worktree at a path it lists, whatever branch that path was on, and a branch it lists,
/// wherever that worktree was moved to first. So the entry at `path`, and each one on
/// `branch`, goes first when its folder is gone. A worktree on a branch keeps its
/// commits in that branch, so removing its entry loses nothing. A detached one's `HEAD`
/// is the only ref to commits made on it, so its entry goes only while a branch, a tag,
/// or a remote-tracking branch reaches its `HEAD`. Otherwise it stays, and git refuses
/// the path.
///
/// A worktree whose folder is there stays, and without `--force`, git refuses a branch
/// that another worktree has checked out, or is rebasing or bisecting.
pub fn add_worktree_on(folder: &Path, path: &Path, branch: &str) -> Result<(), Error> {
    for worktree in listed(folder)? {
        let ours = worktree.branch.as_deref() == Some(branch) || same_place(&worktree.path, path);
        if !ours || worktree.path.symlink_metadata().is_ok() {
            continue;
        }
        let holds_work = match (&worktree.branch, &worktree.head) {
            (None, Some(head)) => !reached(folder, head)?,
            _ => false,
        };
        if !holds_work {
            // A locked worktree stays: git then refuses it, as it should.
            let path = worktree.path.to_string_lossy();
            try_git(folder, &["worktree", "remove", &path])?;
        }
    }
    let path = path.to_string_lossy();
    git(folder, &["worktree", "add", "--quiet", &path, branch], None).map(drop)
}

/// Adds a worktree at `path` on a new branch called `branch`, which starts at `start`, to
/// the repository `folder` is in. Git refuses a branch that exists, and a `path` that
/// holds anything.
pub fn add_worktree(folder: &Path, path: &Path, branch: &str, start: &str) -> Result<(), Error> {
    let Some(path) = path.to_str() else {
        return Err(Error::Git {
            args: vec!["worktree".to_string(), "add".to_string()],
            folder: folder.to_path_buf(),
            stderr: format!("{} isn't valid UTF-8", path.display()),
        });
    };
    let args = ["worktree", "add", "--quiet", "-b", branch, path, start];
    git(folder, &args, None).map(drop)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::super::fixture::{bare_clone, repository, run};
    use super::*;

    #[test]
    fn parse_main_reads_a_bare_repository_and_skips_the_other_worktrees() {
        let printed =
            "worktree /r/.bare\nbare\n\nworktree /r/main\nHEAD abc\nbranch refs/heads/main\n\n";

        let repository = parse_main(printed);

        assert_eq!(
            repository,
            Some(Repository {
                main: PathBuf::from("/r/.bare"),
                bare: true,
            })
        );
    }

    #[test]
    fn parse_main_reads_only_the_first_worktree_of_a_checkout_that_is_not_bare() {
        // The second worktree's `bare` can't come from git: it tells the first worktree's
        // fields from the next one's.
        let printed = "worktree /r\nHEAD abc\nbranch refs/heads/main\n\nworktree /w\nbare\n\n";

        let repository = parse_main(printed);

        assert_eq!(
            repository,
            Some(Repository {
                main: PathBuf::from("/r"),
                bare: false,
            })
        );
    }

    #[test]
    fn parse_listed_reads_each_worktrees_head_and_branch() {
        let printed = concat!(
            "worktree /r/.bare\nbare\n\n",
            "worktree /r/main\nHEAD abc\nbranch refs/heads/main\n\n",
            "worktree /r/fix\nHEAD def\nbranch refs/heads/fix\n",
            "prunable gitdir file points to non-existent location\n\n",
            "worktree /r/loose\nHEAD fed\ndetached\n\n",
        );

        let listed = parse_listed(printed);

        let worktree = |path: &str, head: Option<&str>, branch: Option<&str>| Listed {
            path: PathBuf::from(path),
            head: head.map(str::to_string),
            branch: branch.map(str::to_string),
        };
        assert_eq!(
            listed,
            [
                worktree("/r/.bare", None, None),
                worktree("/r/main", Some("abc"), Some("main")),
                worktree("/r/fix", Some("def"), Some("fix")),
                worktree("/r/loose", Some("fed"), None),
            ]
        );
    }

    #[test]
    fn checked_out_lists_each_worktree_on_the_branch_and_only_those() {
        let (clone, path, _start) = fresh_worktree();

        let on = checked_out(clone.path(), "fix-anchors").unwrap();

        assert_eq!(on.len(), 1, "{on:?}");
        assert_eq!(canonical_or_same(&on[0]), canonical_or_same(&path));
    }

    fn canonical_or_same(path: &Path) -> PathBuf {
        path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
    }

    #[test]
    fn same_place_tells_a_gone_folder_by_its_parent_and_name() {
        let folder = tempfile::tempdir().unwrap();
        let joined = folder.path().join("gone");
        let other = folder.path().join("other");
        fs::create_dir(folder.path().join("sub")).unwrap();
        let through = folder.path().join("sub").join("..").join("gone");

        assert!(same_place(&joined, &through));
        assert!(!same_place(&joined, &other));
    }

    #[test]
    fn add_worktree_on_adds_a_branch_whose_worktree_folder_was_deleted() {
        let (clone, path, start) = fresh_worktree();
        fs::remove_dir_all(&path).unwrap();

        add_worktree_on(clone.path(), &path, "fix-anchors").unwrap();

        assert!(untouched(&path, "fix-anchors", &start).unwrap());
    }

    #[test]
    fn add_worktree_on_adds_a_branch_whose_worktree_was_moved_and_deleted() {
        let (clone, path, start) = fresh_worktree();
        let moved = clone.path().join("moved");
        let paths = [path.to_str().unwrap(), moved.to_str().unwrap()];
        run(clone.path(), &["worktree", "move", paths[0], paths[1]]);
        fs::remove_dir_all(&moved).unwrap();

        let result = add_worktree_on(clone.path(), &path, "fix-anchors");

        assert!(result.is_ok(), "{result:?}");
        assert!(untouched(&path, "fix-anchors", &start).unwrap());
        assert_eq!(checked_out(clone.path(), "fix-anchors").unwrap().len(), 1);
    }

    #[test]
    fn add_worktree_on_keeps_a_locked_worktree_and_refuses_its_branch() {
        let (clone, path, _start) = fresh_worktree();
        run(clone.path(), &["worktree", "lock", path.to_str().unwrap()]);
        fs::remove_dir_all(&path).unwrap();

        let result = add_worktree_on(clone.path(), &path, "fix-anchors");

        assert!(matches!(&result, Err(Error::Git { .. })), "{result:?}");
        assert_eq!(checked_out(clone.path(), "fix-anchors").unwrap().len(), 1);
    }

    #[test]
    fn add_worktree_on_refuses_a_branch_another_worktree_has() {
        let (clone, path, _start) = fresh_worktree();
        let elsewhere = clone.path().join("elsewhere");

        let result = add_worktree_on(clone.path(), &elsewhere, "fix-anchors");

        assert!(matches!(&result, Err(Error::Git { .. })), "{result:?}");
        assert!(path.exists(), "{}", path.display());
    }

    #[test]
    fn repository_finds_a_bare_clone_from_its_top_folder() {
        let clone = bare_clone();

        let repository = repository_of(clone.path()).unwrap().unwrap();

        assert_eq!(
            fs::canonicalize(&repository.main).unwrap(),
            fs::canonicalize(clone.path().join(".bare")).unwrap()
        );
        assert!(repository.bare, "{repository:?}");
    }

    #[test]
    fn repository_finds_nothing_outside_a_repository() {
        let folder = tempfile::tempdir().unwrap();

        let repository = repository_of(folder.path()).unwrap();

        assert_eq!(repository, None);
    }

    #[test]
    fn has_branch_tells_a_branch_from_a_name_that_is_free() {
        let repo = repository();

        assert!(has_branch(repo.path(), "main").unwrap());
        assert!(!has_branch(repo.path(), "fix-anchors").unwrap());
    }

    /// A bare clone with a fresh worktree on `fix-anchors` in `fix-anchors/`, and the
    /// commit it starts at.
    fn fresh_worktree() -> (tempfile::TempDir, PathBuf, String) {
        let clone = bare_clone();
        let start = super::super::head(clone.path()).unwrap().unwrap();
        let path = clone.path().join("fix-anchors");
        add_worktree(clone.path(), &path, "fix-anchors", &start).unwrap();
        (clone, path, start)
    }

    #[test]
    fn untouched_holds_for_a_fresh_worktree() {
        let (_clone, path, start) = fresh_worktree();

        assert!(untouched(&path, "fix-anchors", &start).unwrap());
    }

    #[test]
    fn untouched_fails_for_a_worktree_with_a_file_git_does_not_know() {
        let (_clone, path, start) = fresh_worktree();
        fs::write(path.join("new.txt"), "work\n").unwrap();

        assert!(!untouched(&path, "fix-anchors", &start).unwrap());
    }

    #[test]
    fn untouched_fails_for_a_worktree_with_a_commit_of_its_own() {
        let (_clone, path, start) = fresh_worktree();
        run(
            &path,
            &["commit", "--quiet", "--allow-empty", "--message", "work"],
        );

        assert!(!untouched(&path, "fix-anchors", &start).unwrap());
    }

    #[test]
    fn untouched_fails_for_a_worktree_on_another_branch() {
        let (_clone, path, start) = fresh_worktree();
        run(&path, &["switch", "--quiet", "-c", "elsewhere"]);

        assert!(!untouched(&path, "fix-anchors", &start).unwrap());
    }

    #[test]
    fn untouched_fails_for_a_folder_that_is_not_the_top_of_a_work_tree() {
        let (clone, _path, start) = fresh_worktree();
        let plain = clone.path().join("main").join("plain");
        fs::create_dir(&plain).unwrap();

        assert!(!untouched(&plain, "main", &start).unwrap());
    }

    #[test]
    fn move_to_moves_the_worktrees_branch_and_files_to_the_commit() {
        let (clone, path, start) = fresh_worktree();
        let main = clone.path().join("main");
        fs::write(main.join("later.txt"), "later\n").unwrap();
        run(&main, &["add", "later.txt"]);
        run(&main, &["commit", "--quiet", "--message", "later"]);
        let later = super::super::head(&main).unwrap().unwrap();

        move_to(&path, &later).unwrap();

        assert_eq!(
            commit(&path, "refs/heads/fix-anchors").unwrap(),
            Some(later.clone())
        );
        assert!(untouched(&path, "fix-anchors", &later).unwrap());
        assert_ne!(later, start);
    }

    #[test]
    fn remove_worktree_removes_the_folder_and_the_branch() {
        let (clone, path, _start) = fresh_worktree();

        remove_worktree(clone.path(), &path, "fix-anchors").unwrap();

        assert!(!path.exists(), "{}", path.display());
        assert!(!has_branch(clone.path(), "fix-anchors").unwrap());
    }

    #[test]
    fn add_worktree_makes_the_branch_at_the_start_commit() {
        let repo = repository();
        let start = super::super::head(repo.path()).unwrap().unwrap();
        let path = repo.path().join("child");

        add_worktree(repo.path(), &path, "fix-anchors", &start).unwrap();

        assert_eq!(
            commit(&path, "HEAD").unwrap(),
            Some(start.clone()),
            "the worktree starts at the start commit"
        );
        assert_eq!(
            run(&path, &["branch", "--show-current"]).trim(),
            "fix-anchors"
        );
    }
}
