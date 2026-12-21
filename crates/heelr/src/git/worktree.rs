//! The git calls that make a worktree for a run: which repository a folder is in, whether
//! a branch or a folder is taken, adding the worktree, whether it holds any work yet, moving it to a
//! later start, and removing it.

use std::path::{Path, PathBuf};

use super::{EMPTY_TREE, commit, git, head, root, try_git};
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
///
/// # Errors
///
/// Returns [`Error::GitNotStarted`] when git can't start.
pub fn repository_of(folder: &Path) -> anyhow::Result<Option<Repository>> {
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

/// Whether git lists a worktree at `path` in the repository `folder` is in, though `path`
/// may be gone: git lists a worktree whose folder was deleted until it's pruned, and
/// refuses a new one there. Git names a worktree with `/` on Windows, where a path Heelr
/// joins has `\`, so a listed path matches by its name and its parent's canonical path.
///
/// # Errors
///
/// Returns [`Error::Git`] when `git worktree list` fails, as it does outside a repository, and
/// [`Error::GitNotStarted`] when git can't start.
pub fn listed_at(folder: &Path, path: &Path) -> anyhow::Result<bool> {
    let printed = git(folder, &["worktree", "list", "--porcelain"], None)?;
    let parent = |at: &Path| at.parent().and_then(|parent| parent.canonicalize().ok());
    let wanted = parent(path);
    Ok(wanted.is_some()
        && printed
            .lines()
            .filter_map(|line| line.strip_prefix("worktree "))
            .map(Path::new)
            .any(|listed| listed.file_name() == path.file_name() && parent(listed) == wanted))
}

/// Whether the repository `folder` is in has a branch called `branch`.
///
/// # Errors
///
/// Returns [`Error::GitNotStarted`] when git can't start.
pub fn has_branch(folder: &Path, branch: &str) -> anyhow::Result<bool> {
    Ok(commit(folder, &format!("refs/heads/{branch}"))?.is_some())
}

/// Whether `folder` is the top of a work tree on `branch`, at `commit`, with nothing
/// changed and no file git doesn't know of: a worktree that holds no work yet.
///
/// # Errors
///
/// Returns [`Error::GitNotStarted`] when git can't start.
pub fn untouched(folder: &Path, branch: &str, commit: &str) -> anyhow::Result<bool> {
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
///
/// # Errors
///
/// Returns [`Error::Git`] when `git reset` fails, as it does when a change would be lost, and
/// [`Error::GitNotStarted`] when git can't start.
pub fn move_to(folder: &Path, commit: &str) -> anyhow::Result<()> {
    git(folder, &["reset", "--quiet", "--keep", commit], None).map(drop)
}

/// Removes the worktree at `path` and its branch `branch` from the repository `folder` is
/// in. Git refuses a worktree with changes in it, and removes one whose folder is gone as
/// it removes its listing. A branch that's gone is left as it is. The branch goes even when
/// no other branch holds its commits, so the caller checks first, as [`local_commits`] does.
///
/// # Errors
///
/// Returns [`Error::Git`] when git refuses to remove the worktree or delete the branch, and
/// [`Error::GitNotStarted`] when git can't start.
pub fn remove_worktree(folder: &Path, path: &Path, branch: &str) -> anyhow::Result<()> {
    let path = path.to_string_lossy();
    git(folder, &["worktree", "remove", &path], None)?;
    if !has_branch(folder, branch)? {
        return Ok(());
    }
    git(folder, &["branch", "--quiet", "-D", branch], None).map(drop)
}

/// How many commits of `branch`, in the repository `folder` is in, no remote-tracking
/// branch holds, so deleting the branch would lose them. None when a remote-tracking
/// branch holds the branch's whole change in a commit of its own, as the commit a squash
/// merge makes does, though no remote holds the branch's commits. A branch that isn't
/// there has none either. A commit made after the merge changes the branch's whole change,
/// so it counts, and so does every commit of a branch whose pull request closed unmerged.
///
/// # Errors
///
/// Returns [`Error::Git`] when git can't count the branch's commits or compare them with a
/// remote-tracking branch, and [`Error::GitNotStarted`] when git can't start.
pub fn local_commits(folder: &Path, branch: &str) -> anyhow::Result<u32> {
    if !has_branch(folder, branch)? {
        return Ok(0);
    }
    let reference = format!("refs/heads/{branch}");
    let counted = git(
        folder,
        &["rev-list", "--count", &reference, "--not", "--remotes"],
        None,
    )?;
    let counted = counted.trim().parse().unwrap_or(u32::MAX);
    if counted == 0 || held_whole(folder, &reference)? {
        return Ok(0);
    }
    Ok(counted)
}

/// Whether a remote-tracking branch holds the whole change that `reference` made since it
/// left that branch. It makes a commit of that change on the point where the two parted,
/// and asks `git cherry` whether the remote-tracking branch has a commit with the same
/// patch, which is how git tells a commit that was applied again, such as by a squash
/// merge. `git cherry` ignores whitespace, so a match counts only once a commit of the
/// remote-tracking branch makes the same change exactly, as [`exactly_in`] checks. A change
/// that adds nothing is held by any branch it left.
fn held_whole(folder: &Path, reference: &str) -> anyhow::Result<bool> {
    let remotes = git(
        folder,
        &["for-each-ref", "--format=%(refname)", "refs/remotes"],
        None,
    )?;
    let tree = git(
        folder,
        &["rev-parse", &format!("{reference}^{{tree}}")],
        None,
    )?;
    let tree = tree.trim();
    for remote in remotes.lines().filter(|remote| !remote.ends_with("/HEAD")) {
        let Some(base) = try_git(folder, &["merge-base", reference, remote])? else {
            continue;
        };
        let base = base.trim();
        let base_tree = git(folder, &["rev-parse", &format!("{base}^{{tree}}")], None)?;
        if base_tree.trim() == tree {
            return Ok(true);
        }
        // A commit object nothing names, which git's garbage collection removes.
        let whole = git(
            folder,
            &[
                "-c",
                "user.name=heelr",
                "-c",
                "user.email=heelr@localhost",
                "commit-tree",
                tree,
                "-p",
                base,
                "-m",
                "the branch's whole change",
            ],
            None,
        )?;
        let cherry = git(folder, &["cherry", remote, whole.trim()], None)?;
        if cherry.lines().any(|line| line.starts_with("- "))
            && exactly_in(folder, base, reference, remote)?
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether a commit of `remote` since `base` changes exactly what `base..tip` changes,
/// whitespace included. A merge is left out, as `git cherry` leaves it out. A root commit,
/// as `remote` has when it took in an unrelated history, is read against the empty tree.
fn exactly_in(folder: &Path, base: &str, tip: &str, remote: &str) -> anyhow::Result<bool> {
    let wanted = change(folder, base, tip)?;
    let listed = git(
        folder,
        &[
            "rev-list",
            "--no-merges",
            "--parents",
            &format!("{base}..{remote}"),
        ],
        None,
    )?;
    for line in listed.lines() {
        let mut ids = line.split_whitespace();
        let Some(commit) = ids.next() else {
            continue;
        };
        let parent = ids.next().unwrap_or(EMPTY_TREE);
        if change(folder, parent, commit)? == wanted {
            return Ok(true);
        }
    }
    Ok(false)
}

/// What `from..to` changes, with no context and with the lines that say where a change is
/// left out, so the same change made on another base reads the same. Whitespace is kept.
fn change(folder: &Path, from: &str, to: &str) -> anyhow::Result<String> {
    let diff = git(
        folder,
        &[
            "diff",
            "--no-color",
            "--no-ext-diff",
            "--no-renames",
            "--no-textconv",
            "--binary",
            "-U0",
            from,
            to,
        ],
        None,
    )?;
    Ok(diff
        .lines()
        .filter(|line| !line.starts_with("@@") && !line.starts_with("index "))
        .collect::<Vec<_>>()
        .join("\n"))
}

/// Adds a worktree at `path` on a new branch called `branch`, which starts at `start`, to
/// the repository `folder` is in. Git refuses a branch that exists, and a `path` that
/// holds anything.
///
/// # Errors
///
/// Returns [`Error::Git`] when `path` isn't valid UTF-8 or `git worktree add` fails, and
/// [`Error::GitNotStarted`] when git can't start.
pub fn add_worktree(folder: &Path, path: &Path, branch: &str, start: &str) -> anyhow::Result<()> {
    let Some(path) = path.to_str() else {
        return Err(Error::Git {
            args: vec!["worktree".to_string(), "add".to_string()],
            folder: folder.to_path_buf(),
            stderr: format!("{} isn't valid UTF-8", path.display()),
        }
        .into());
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
    fn listed_at_finds_a_worktree_whose_folder_was_deleted() {
        let (clone, path, _start) = fresh_worktree();
        fs::remove_dir_all(&path).unwrap();

        assert!(listed_at(clone.path(), &path).unwrap());
    }

    #[test]
    fn listed_at_finds_nothing_at_a_folder_git_does_not_list() {
        let (clone, _path, _start) = fresh_worktree();

        assert!(!listed_at(clone.path(), &clone.path().join("other")).unwrap());
    }

    #[test]
    fn listed_at_finds_nothing_at_a_folder_of_the_same_name_elsewhere() {
        let (clone, _path, _start) = fresh_worktree();
        let elsewhere = clone.path().join("main").join("fix-anchors");

        assert!(!listed_at(clone.path(), &elsewhere).unwrap());
    }

    #[test]
    fn listed_at_finds_nothing_once_git_pruned_the_worktree() {
        let (clone, path, _start) = fresh_worktree();
        fs::remove_dir_all(&path).unwrap();
        run(clone.path(), &["worktree", "prune"]);

        assert!(!listed_at(clone.path(), &path).unwrap());
    }

    #[test]
    fn has_branch_tells_a_branch_from_a_name_that_is_free() {
        let repo = repository();

        assert!(has_branch(repo.path(), "main").unwrap());
        assert!(!has_branch(repo.path(), "fix-anchors").unwrap());
    }

    /// A repository whose `main` is pushed to a bare `origin` beside it, with a branch
    /// `fix-anchors` that has one commit of its own, which adds `fix.txt`. Returns the
    /// parent of both, and the repository's folder.
    fn with_origin() -> (tempfile::TempDir, PathBuf) {
        let top = tempfile::tempdir().unwrap();
        let origin = top.path().join("origin.git");
        run(
            top.path(),
            &["init", "--quiet", "--bare", origin.to_str().unwrap()],
        );
        let source = repository();
        let clone = top.path().join("clone");
        let source_path = source.path().to_str().unwrap();
        run(
            top.path(),
            &["clone", "--quiet", source_path, clone.to_str().unwrap()],
        );
        run(
            &clone,
            &["remote", "set-url", "origin", origin.to_str().unwrap()],
        );
        run(
            &clone,
            &["push", "--quiet", "--set-upstream", "origin", "main"],
        );
        run(&clone, &["switch", "--quiet", "--create", "fix-anchors"]);
        fs::write(clone.join("fix.txt"), "fixed\n").unwrap();
        run(&clone, &["add", "fix.txt"]);
        run(&clone, &["commit", "--quiet", "--message", "fix"]);
        (top, clone)
    }

    /// Pushes `fix-anchors`, squash-merges it into `main` on `origin`, then deletes it on
    /// `origin` and prunes it here, as a host does once its pull request squash-merges.
    fn squash_merged(clone: &Path) {
        let push = ["push", "--quiet", "--set-upstream", "origin", "fix-anchors"];
        run(clone, &push);
        run(clone, &["switch", "--quiet", "main"]);
        run(clone, &["merge", "--quiet", "--squash", "fix-anchors"]);
        run(clone, &["commit", "--quiet", "--message", "fix (#1)"]);
        run(clone, &["push", "--quiet", "origin", "main"]);
        run(clone, &["reset", "--quiet", "--hard", "HEAD~1"]);
        run(
            clone,
            &["push", "--quiet", "origin", "--delete", "fix-anchors"],
        );
        run(clone, &["fetch", "--quiet", "--prune"]);
        run(clone, &["switch", "--quiet", "fix-anchors"]);
    }

    #[test]
    fn local_commits_counts_a_commit_that_no_remote_holds() {
        let (_top, clone) = with_origin();

        assert_eq!(local_commits(&clone, "fix-anchors").unwrap(), 1);
    }

    #[test]
    fn local_commits_counts_none_once_the_branch_is_pushed() {
        let (_top, clone) = with_origin();
        run(
            &clone,
            &["push", "--quiet", "--set-upstream", "origin", "fix-anchors"],
        );

        assert_eq!(local_commits(&clone, "fix-anchors").unwrap(), 0);
    }

    #[test]
    fn local_commits_counts_a_commit_made_after_the_push() {
        let (_top, clone) = with_origin();
        run(
            &clone,
            &["push", "--quiet", "--set-upstream", "origin", "fix-anchors"],
        );
        fs::write(clone.join("more.txt"), "more\n").unwrap();
        run(&clone, &["add", "more.txt"]);
        run(&clone, &["commit", "--quiet", "--message", "more"]);

        assert_eq!(local_commits(&clone, "fix-anchors").unwrap(), 1);
    }

    #[test]
    fn local_commits_counts_none_once_the_branch_squash_merged_and_the_remote_deleted_it() {
        let (_top, clone) = with_origin();
        squash_merged(&clone);

        assert_eq!(local_commits(&clone, "fix-anchors").unwrap(), 0);
    }

    #[test]
    fn local_commits_counts_each_commit_once_one_is_made_after_the_squash_merge() {
        let (_top, clone) = with_origin();
        squash_merged(&clone);
        fs::write(clone.join("more.txt"), "more\n").unwrap();
        run(&clone, &["add", "more.txt"]);
        run(&clone, &["commit", "--quiet", "--message", "more"]);

        assert_eq!(local_commits(&clone, "fix-anchors").unwrap(), 2);
    }

    #[test]
    fn local_commits_counts_a_commit_after_the_squash_merge_that_changes_only_whitespace() {
        let (_top, clone) = with_origin();
        squash_merged(&clone);
        fs::write(clone.join("fix.txt"), "fixed \n").unwrap();
        run(
            &clone,
            &["commit", "--quiet", "--all", "--message", "space"],
        );

        assert_eq!(local_commits(&clone, "fix-anchors").unwrap(), 2);
    }

    #[test]
    fn local_commits_reads_a_root_commit_that_main_took_in_from_an_unrelated_history() {
        let (_top, clone) = with_origin();
        squash_merged(&clone);
        run(&clone, &["switch", "--quiet", "--orphan", "other"]);
        fs::write(clone.join("other.txt"), "other\n").unwrap();
        run(&clone, &["add", "other.txt"]);
        run(&clone, &["commit", "--quiet", "--message", "other root"]);
        run(&clone, &["switch", "--quiet", "main"]);
        run(&clone, &["pull", "--quiet", "--ff-only", "origin", "main"]);
        let merge = [
            "merge",
            "--quiet",
            "--allow-unrelated-histories",
            "--no-edit",
            "other",
        ];
        run(&clone, &merge);
        run(&clone, &["push", "--quiet", "origin", "main"]);
        run(&clone, &["fetch", "--quiet"]);
        run(&clone, &["switch", "--quiet", "fix-anchors"]);
        // Whitespace alone, so `git cherry` matches and every commit of `main` is read.
        fs::write(clone.join("fix.txt"), "fixed \n").unwrap();
        run(
            &clone,
            &["commit", "--quiet", "--all", "--message", "space"],
        );

        assert_eq!(local_commits(&clone, "fix-anchors").unwrap(), 2);
    }

    #[test]
    fn local_commits_counts_a_branch_whose_remote_was_deleted_without_a_merge() {
        let (_top, clone) = with_origin();
        let push = ["push", "--quiet", "--set-upstream", "origin", "fix-anchors"];
        run(&clone, &push);
        run(
            &clone,
            &["push", "--quiet", "origin", "--delete", "fix-anchors"],
        );
        run(&clone, &["fetch", "--quiet", "--prune"]);

        assert_eq!(local_commits(&clone, "fix-anchors").unwrap(), 1);
    }

    #[test]
    fn local_commits_counts_none_for_a_branch_with_no_commit_of_its_own() {
        let (_top, clone) = with_origin();
        run(&clone, &["branch", "fresh", "main"]);

        assert_eq!(local_commits(&clone, "fresh").unwrap(), 0);
    }

    #[test]
    fn local_commits_counts_none_for_a_branch_that_is_not_there() {
        let (_top, clone) = with_origin();

        assert_eq!(local_commits(&clone, "gone").unwrap(), 0);
    }

    #[test]
    fn remove_worktree_removes_one_whose_branch_is_gone() {
        let (clone, path, _start) = fresh_worktree();
        run(&path, &["switch", "--quiet", "--detach"]);
        run(clone.path(), &["branch", "--quiet", "-D", "fix-anchors"]);

        remove_worktree(clone.path(), &path, "fix-anchors").unwrap();

        assert!(!path.exists());
    }

    #[test]
    fn remove_worktree_removes_the_listing_and_branch_of_a_worktree_whose_folder_is_gone() {
        let (clone, path, _start) = fresh_worktree();
        fs::remove_dir_all(&path).unwrap();

        remove_worktree(clone.path(), &path, "fix-anchors").unwrap();

        assert!(!listed_at(clone.path(), &path).unwrap());
        assert!(!has_branch(clone.path(), "fix-anchors").unwrap());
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
