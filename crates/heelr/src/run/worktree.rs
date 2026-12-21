//! The worktree `heelr run start --worktree` makes for a run, and its record in the space's
//! `worktrees.jsonl`.
//!
//! The defaults, from the folder the drover runs in:
//!
//! - **Where:** beside the repository's other worktrees. In a bare repository, such as a
//!   clone with `.bare/` and its worktrees beside it, that's `<run>` in the folder that
//!   holds the git folder. In a checkout, it's `<checkout>-<run>` beside the main
//!   checkout, so the worktree isn't a folder inside another work tree.
//! - **The branch:** the run's name, so the folder and the branch share it, as a bare
//!   clone's worktrees do.
//! - **The start:** the commit `HEAD` names in the drover's folder. In a bare clone's top
//!   folder that's the repository's `HEAD`, which a clone sets to the remote's default
//!   branch. In a checkout it's the space's own branch, which child branches merge into.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::Error;
use crate::git;
use crate::state::Space;

/// A worktree Heelr made for a run, as `worktrees.jsonl` records it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Worktree {
    /// The run that asked for it.
    pub run: String,
    /// When it was made, in milliseconds since the Unix epoch.
    pub at: u64,
    /// The repository: its main worktree, or its git folder when it's bare.
    pub repository: PathBuf,
    pub folder: PathBuf,
    pub branch: String,
    /// The commit the branch started at.
    pub commit: String,
    /// The branch `HEAD` named in the drover's folder when the branch started, which a
    /// review takes as a base branch of the run, beside the repository's default branch.
    /// `None` when `HEAD` was detached there, and in a record written before 2026-12-16.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub from_branch: Option<String>,
}

/// The worktree a run named `run` would get from the drover's `folder`, made at `at`.
/// Refuses a folder outside a repository, and a run whose folder or branch is taken, or
/// whose folder git still lists as a worktree though it's gone.
///
/// # Errors
///
/// Returns [`Error::WorktreeNoRepository`] when `folder` isn't in a repository. Returns
/// [`Error::WorktreeFolderTaken`], [`Error::WorktreeFolderListed`], or
/// [`Error::WorktreeBranchTaken`] when the folder or the branch is in use. Returns
/// [`Error::NoCommit`] when `HEAD` names no commit, and passes on any error from git.
pub fn plan(folder: &Path, run: &str, at: u64) -> anyhow::Result<Worktree> {
    let no_repository = || Error::WorktreeNoRepository {
        folder: folder.to_path_buf(),
    };
    let repository = git::repository_of(folder)?.ok_or_else(no_repository)?;
    let main = &repository.main;
    let beside = main.parent().ok_or_else(no_repository)?;
    let place = if repository.bare {
        beside.join(run)
    } else {
        let mut name = main.file_name().ok_or_else(no_repository)?.to_os_string();
        name.push("-");
        name.push(run);
        beside.join(name)
    };
    if place.symlink_metadata().is_ok() {
        return Err(Error::WorktreeFolderTaken {
            run: run.to_string(),
            folder: place,
        }
        .advise(
            "give the run another name, or move what's there. When it's a worktree whose work nothing needs, `git worktree remove` removes it",
        ));
    }
    if git::listed_at(folder, &place)? {
        // Both are named at once: git refuses to delete the branch while the entry has it.
        let branch = git::has_branch(folder, run)?.then(|| run.to_string());
        let mut advice = format!(
            "give the run another name. When nothing needs the work in it, `git worktree remove {}` removes the entry",
            place.display()
        );
        if let Some(branch) = &branch {
            advice.push_str(&format!(
                ", and then `git branch -D {branch}` removes the branch"
            ));
        }
        return Err(Error::WorktreeFolderListed {
            run: run.to_string(),
            folder: place,
            branch,
        }
        .advise(advice));
    }
    if git::has_branch(folder, run)? {
        return Err(Error::WorktreeBranchTaken {
            run: run.to_string(),
            branch: run.to_string(),
        }
        .advise(format!(
            "give the run another name. When nothing needs the work on it, `git branch -D {run}` removes it. Git refuses while a worktree has the branch and names that worktree, and `git worktree remove` with the path it names clears one whose folder is gone"
        )));
    }
    let commit = git::head(folder)?.ok_or_else(|| Error::NoCommit {
        revision: "HEAD".to_string(),
        folder: folder.to_path_buf(),
    })?;
    Ok(Worktree {
        run: run.to_string(),
        at,
        repository: repository.main,
        folder: place,
        branch: run.to_string(),
        commit,
        from_branch: git::branch(folder)?,
    })
}

/// Makes the worktree [`plan`] gives, and records it in `space`'s `worktrees.jsonl`.
///
/// A start that fails after the worktree is made leaves it, so the start can run again:
/// the last worktree Heelr made for `run` is taken again while it holds no work. It moves
/// the worktree's branch to the commit `HEAD` names in `folder`, which may have moved on
/// since, and records the worktree again at `at`. Anything else left in the way, such as
/// the branch of a worktree that's been removed, is refused, and the engineer clears it.
///
/// # Errors
///
/// Returns the errors [`plan`] returns, and passes on any error from git when it makes or moves the
/// worktree. Returns [`Error::State`] when the record can't be read or written.
pub fn make(space: &Space, folder: &Path, run: &str, at: u64) -> anyhow::Result<Worktree> {
    if let Some(unused) = left(space, folder, run)?
        && let Some(head) = git::head(folder)?
    {
        if head != unused.commit {
            git::move_to(&unused.folder, &head)?;
        }
        let again = Worktree {
            at,
            commit: head,
            from_branch: git::branch(folder)?,
            ..unused
        };
        space.worktrees().append(&again)?;
        return Ok(again);
    }
    let worktree = plan(folder, run, at)?;
    git::add_worktree(folder, &worktree.folder, &worktree.branch, &worktree.commit)?;
    if let Err(error) = space.worktrees().append(&worktree) {
        // A worktree with no record is one no retry takes again, so it goes. The write's
        // error says what to fix, so a failure to remove it is left unsaid.
        let _ = git::remove_worktree(folder, &worktree.folder, &worktree.branch);
        return Err(error);
    }
    Ok(worktree)
}

/// The last worktree Heelr made for `run` in `space`, while it's on its branch at the
/// commit it started at with nothing changed, and both it and `folder` are in the
/// repository it records. A clone put in its folder since is someone else's, whatever
/// branch it's on.
fn left(space: &Space, folder: &Path, run: &str) -> anyhow::Result<Option<Worktree>> {
    let Some(last) = recorded(space)?
        .into_iter()
        .rev()
        .find(|made| made.run == run)
    else {
        return Ok(None);
    };
    // `untouched` comes first: it says no to a folder that's gone, where git can't start.
    if !git::untouched(&last.folder, &last.branch, &last.commit)? {
        return Ok(None);
    }
    let same = |a: &Path, b: &Path| a.canonicalize().ok() == b.canonicalize().ok();
    let ours = |at: &Path| -> anyhow::Result<bool> {
        Ok(git::repository_of(at)?
            .is_some_and(|repository| same(&repository.main, &last.repository)))
    };
    let unused = ours(folder)? && ours(&last.folder)?;
    Ok(unused.then_some(last))
}

/// The newest worktree Heelr made in `space` whose folder is `root`.
///
/// # Errors
///
/// Returns [`Error::State`] when the space's `worktrees.jsonl` can't be read.
pub fn made_at(space: &Space, root: &Path) -> anyhow::Result<Option<Worktree>> {
    let same = |a: &Path, b: &Path| a.canonicalize().ok() == b.canonicalize().ok();
    Ok(recorded(space)?
        .into_iter()
        .rev()
        .find(|made| same(&made.folder, root)))
}

/// Each worktree Heelr made in `space`, oldest first.
///
/// # Errors
///
/// Returns [`Error::State`] when the space's `worktrees.jsonl` can't be read.
pub fn recorded(space: &Space) -> Result<Vec<Worktree>, Error> {
    Ok(space.worktrees().read::<Worktree>()?.records)
}

#[cfg(test)]
mod tests {
    use std::assert_matches;
    use std::fs;

    use super::*;
    use crate::error::error_of;
    use crate::git::fixture::{bare_clone, repository, run as git_run};

    fn canonical(path: &Path) -> PathBuf {
        fs::canonicalize(path).unwrap()
    }

    #[test]
    fn plan_puts_a_bare_clones_worktree_beside_the_others() {
        let clone = bare_clone();

        let planned = plan(clone.path(), "fix-anchors", 1).unwrap();

        assert_eq!(
            canonical(planned.folder.parent().unwrap()),
            canonical(clone.path())
        );
        assert_eq!(planned.folder.file_name().unwrap(), "fix-anchors");
        assert_eq!(
            canonical(&planned.repository),
            canonical(&clone.path().join(".bare"))
        );
    }

    #[test]
    fn plan_puts_the_worktree_beside_the_others_from_a_worktree_of_a_bare_clone() {
        let clone = bare_clone();

        let planned = plan(&clone.path().join("main"), "fix-anchors", 1).unwrap();

        assert_eq!(
            canonical(planned.folder.parent().unwrap()),
            canonical(clone.path())
        );
        assert_eq!(planned.folder.file_name().unwrap(), "fix-anchors");
    }

    #[test]
    fn plan_puts_a_checkouts_worktree_beside_it_under_its_name_and_the_runs() {
        let repo = repository();
        let name = repo.path().file_name().unwrap().to_str().unwrap();

        let planned = plan(repo.path(), "fix-anchors", 1).unwrap();

        assert_eq!(
            canonical(planned.folder.parent().unwrap()),
            canonical(repo.path().parent().unwrap())
        );
        assert_eq!(
            planned.folder.file_name().unwrap().to_str().unwrap(),
            format!("{name}-fix-anchors")
        );
        assert_eq!(canonical(&planned.repository), canonical(repo.path()));
    }

    #[test]
    fn plan_names_the_branch_after_the_run_and_starts_it_at_head() {
        let repo = repository();
        git_run(repo.path(), &["switch", "--quiet", "-c", "space-branch"]);
        fs::write(repo.path().join("more.txt"), "more\n").unwrap();
        git_run(repo.path(), &["add", "more.txt"]);
        git_run(repo.path(), &["commit", "--quiet", "--message", "more"]);
        let head = git::head(repo.path()).unwrap().unwrap();

        let planned = plan(repo.path(), "fix-anchors", 7).unwrap();

        assert_eq!(planned.branch, "fix-anchors");
        assert_eq!(planned.commit, head);
        assert_eq!(planned.run, "fix-anchors");
        assert_eq!(planned.at, 7);
    }

    #[test]
    fn plan_starts_a_bare_clones_worktree_at_the_head_of_the_repository() {
        let clone = bare_clone();
        let main = git::commit(&clone.path().join("main"), "main")
            .unwrap()
            .unwrap();

        let planned = plan(clone.path(), "fix-anchors", 1).unwrap();

        assert_eq!(planned.commit, main);
    }

    #[test]
    fn plan_refuses_a_run_whose_folder_is_there() {
        let clone = bare_clone();

        let result = plan(clone.path(), "main", 1);

        assert_matches!(error_of(&result), Some(Error::WorktreeFolderTaken { run, folder })
                if run == "main" && folder.file_name().unwrap() == "main");
    }

    #[test]
    fn plan_refuses_a_run_whose_branch_is_there() {
        let clone = bare_clone();
        git_run(clone.path(), &["branch", "fix-anchors", "main"]);

        let result = plan(clone.path(), "fix-anchors", 1);

        assert_matches!(error_of(&result), Some(Error::WorktreeBranchTaken { run, branch })
                if run == "fix-anchors" && branch == "fix-anchors");
    }

    #[test]
    fn plan_refuses_a_folder_outside_a_repository() {
        let folder = tempfile::tempdir().unwrap();

        let result = plan(folder.path(), "fix-anchors", 1);

        assert_matches!(error_of(&result), Some(Error::WorktreeNoRepository { folder: refused })
                if refused == folder.path());
    }

    #[test]
    fn make_adds_the_worktree_and_records_it() {
        let state = tempfile::tempdir().unwrap();
        let space = Space::new(state.path(), "sp1").unwrap();
        let clone = bare_clone();

        let made = make(&space, clone.path(), "fix-anchors", 3).unwrap();

        assert_eq!(
            git_run(&made.folder, &["branch", "--show-current"]).trim(),
            "fix-anchors"
        );
        assert_eq!(git::head(&made.folder).unwrap(), Some(made.commit.clone()));
        assert_eq!(recorded(&space).unwrap(), [made]);
    }

    #[test]
    fn make_takes_the_runs_worktree_again_while_it_holds_no_work() {
        let state = tempfile::tempdir().unwrap();
        let space = Space::new(state.path(), "sp1").unwrap();
        let clone = bare_clone();
        let first = make(&space, clone.path(), "fix-anchors", 3).unwrap();

        let again = make(&space, clone.path(), "fix-anchors", 4).unwrap();

        assert_eq!(
            again,
            Worktree {
                at: 4,
                ..first.clone()
            }
        );
        assert_eq!(recorded(&space).unwrap(), [first, again]);
    }

    #[test]
    fn make_takes_the_runs_worktree_again_when_git_checked_it_out_with_crlf() {
        let state = tempfile::tempdir().unwrap();
        let space = Space::new(state.path(), "sp1").unwrap();
        let clone = bare_clone();
        // As git for Windows is set up. A later time makes git compare the file's content.
        git_run(clone.path(), &["config", "core.autocrlf", "true"]);
        let first = make(&space, clone.path(), "fix-anchors", 3).unwrap();
        let later = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
        let kept = fs::File::options()
            .write(true)
            .open(first.folder.join("kept.txt"));
        kept.unwrap().set_modified(later).unwrap();

        let again = make(&space, clone.path(), "fix-anchors", 4);

        let expected = Worktree { at: 4, ..first };
        assert_matches!(&again, Ok(made) if *made == expected);
    }

    #[test]
    fn make_refuses_the_runs_worktree_once_it_holds_work() {
        let state = tempfile::tempdir().unwrap();
        let space = Space::new(state.path(), "sp1").unwrap();
        let clone = bare_clone();
        let first = make(&space, clone.path(), "fix-anchors", 3).unwrap();
        fs::write(first.folder.join("new.txt"), "work\n").unwrap();

        let result = make(&space, clone.path(), "fix-anchors", 4);

        assert_matches!(error_of(&result), Some(Error::WorktreeFolderTaken { .. }));
    }

    #[test]
    fn make_moves_the_runs_worktree_to_head_once_head_has_moved_on() {
        let state = tempfile::tempdir().unwrap();
        let space = Space::new(state.path(), "sp1").unwrap();
        let clone = bare_clone();
        let first = make(&space, clone.path(), "fix-anchors", 3).unwrap();
        let main = clone.path().join("main");
        git_run(
            &main,
            &["commit", "--quiet", "--allow-empty", "--message", "later"],
        );
        let later = git::head(&main).unwrap().unwrap();

        let again = make(&space, &main, "fix-anchors", 4).unwrap();

        assert_eq!(
            again,
            Worktree {
                at: 4,
                commit: later.clone(),
                ..first.clone()
            }
        );
        assert_eq!(git::head(&first.folder).unwrap(), Some(later));
        assert_eq!(recorded(&space).unwrap(), [first, again]);
    }

    #[test]
    fn make_makes_the_runs_worktree_again_once_it_was_removed() {
        let state = tempfile::tempdir().unwrap();
        let space = Space::new(state.path(), "sp1").unwrap();
        let clone = bare_clone();
        let first = make(&space, clone.path(), "fix-anchors", 3).unwrap();
        fs::remove_dir_all(&first.folder).unwrap();
        git_run(clone.path(), &["worktree", "prune"]);
        git_run(clone.path(), &["branch", "--quiet", "-D", "fix-anchors"]);

        let again = make(&space, clone.path(), "fix-anchors", 4);

        let expected = Worktree { at: 4, ..first };
        assert_matches!(&again, Ok(made) if *made == expected);
    }

    /// A space and a bare clone where `make` made the worktree for `fix-anchors`.
    fn made_worktree() -> (tempfile::TempDir, Space, tempfile::TempDir, Worktree) {
        let state = tempfile::tempdir().unwrap();
        let space = Space::new(state.path(), "sp1").unwrap();
        let clone = bare_clone();
        let first = make(&space, clone.path(), "fix-anchors", 3).unwrap();
        (state, space, clone, first)
    }

    #[test]
    fn make_refuses_the_runs_branch_once_git_removed_its_worktree() {
        let (_state, space, clone, first) = made_worktree();
        let folder = first.folder.to_str().unwrap();
        git_run(clone.path(), &["worktree", "remove", "--force", folder]);

        let result = make(&space, clone.path(), "fix-anchors", 4);

        assert_matches!(error_of(&result), Some(Error::WorktreeBranchTaken { .. }));
    }

    #[test]
    fn make_refuses_the_runs_folder_and_leaves_gits_entry_once_it_was_deleted() {
        let (_state, space, clone, first) = made_worktree();
        fs::remove_dir_all(&first.folder).unwrap();

        let result = make(&space, clone.path(), "fix-anchors", 4);

        assert_matches!(error_of(&result), Some(Error::WorktreeFolderListed { branch: Some(branch), .. })
                if branch == "fix-anchors");
        let listed = git_run(clone.path(), &["worktree", "list", "--porcelain"]);
        assert!(listed.contains("branch refs/heads/fix-anchors"), "{listed}");
        assert!(!first.folder.exists(), "{}", first.folder.display());
    }

    #[test]
    fn make_refuses_the_runs_folder_while_git_lists_a_detached_worktree_deleted_there() {
        let (_state, space, clone, first) = made_worktree();
        git_run(&first.folder, &["switch", "--quiet", "--detach"]);
        fs::remove_dir_all(&first.folder).unwrap();
        git_run(clone.path(), &["branch", "--quiet", "-D", "fix-anchors"]);

        let result = make(&space, clone.path(), "fix-anchors", 4);

        assert_matches!(error_of(&result), Some(Error::WorktreeFolderListed { folder, branch: None, .. })
                if *folder == first.folder);
    }

    #[test]
    fn make_names_both_commands_when_the_runs_folder_is_listed_and_its_branch_is_there() {
        let (_state, space, clone, first) = made_worktree();
        fs::remove_dir_all(&first.folder).unwrap();

        let message = make(&space, clone.path(), "fix-anchors", 4)
            .unwrap_err()
            .to_string();

        let remove = format!("`git worktree remove {}`", first.folder.display());
        let delete = "then `git branch -D fix-anchors`";
        assert!(message.contains(&remove), "{message}");
        assert!(message.contains(delete), "{message}");
    }

    #[test]
    fn make_makes_the_runs_worktree_again_once_the_engineer_ran_both_commands() {
        let (_state, space, clone, first) = made_worktree();
        fs::remove_dir_all(&first.folder).unwrap();
        let folder = first.folder.to_str().unwrap();
        git_run(clone.path(), &["worktree", "remove", folder]);
        git_run(clone.path(), &["branch", "--quiet", "-D", "fix-anchors"]);

        let again = make(&space, clone.path(), "fix-anchors", 4);

        let expected = Worktree { at: 4, ..first };
        assert_matches!(&again, Ok(made) if *made == expected);
    }

    #[test]
    fn make_makes_the_runs_worktree_again_once_the_engineer_cleared_what_it_left() {
        let (_state, space, clone, first) = made_worktree();
        git_run(&first.folder, &["switch", "--quiet", "--detach"]);
        fs::remove_dir_all(&first.folder).unwrap();
        let folder = first.folder.to_str().unwrap();
        git_run(clone.path(), &["worktree", "remove", folder]);
        git_run(clone.path(), &["branch", "--quiet", "-D", "fix-anchors"]);

        let again = make(&space, clone.path(), "fix-anchors", 4);

        let expected = Worktree { at: 4, ..first };
        assert_matches!(&again, Ok(made) if *made == expected);
    }

    #[test]
    fn make_does_not_take_a_clone_put_where_the_runs_worktree_was() {
        let state = tempfile::tempdir().unwrap();
        let space = Space::new(state.path(), "sp1").unwrap();
        let clone = bare_clone();
        // As git for Windows is set up, `make` checks the worktree out with CRLF, which
        // the fixture's git, with CRLF off, reads as a change once it compares the file. A
        // later time makes it compare, as Windows' clock can. So the worktree goes without
        // asking git whether it's changed.
        git_run(clone.path(), &["config", "core.autocrlf", "true"]);
        let first = make(&space, clone.path(), "fix-anchors", 3).unwrap();
        let later = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
        let kept = fs::File::options()
            .write(true)
            .open(first.folder.join("kept.txt"));
        kept.unwrap().set_modified(later).unwrap();
        fs::remove_dir_all(&first.folder).unwrap();
        git_run(clone.path(), &["worktree", "prune"]);
        let folder = first.folder.to_str().unwrap();
        let bare = clone.path().join(".bare");
        git_run(
            clone.path(),
            &[
                "clone",
                "--quiet",
                "--branch",
                "fix-anchors",
                bare.to_str().unwrap(),
                folder,
            ],
        );

        let result = make(&space, clone.path(), "fix-anchors", 4);

        assert_matches!(error_of(&result), Some(Error::WorktreeFolderTaken { .. }));
    }

    #[test]
    fn make_removes_the_worktree_it_cannot_record() {
        let state = tempfile::tempdir().unwrap();
        let space = Space::new(state.path(), "sp1").unwrap();
        let clone = bare_clone();
        // A log that reads and can't be written: the read before the worktree is made
        // passes, and the write after it fails.
        let log = space.worktrees();
        fs::create_dir_all(log.path().parent().unwrap()).unwrap();
        fs::write(log.path(), "").unwrap();
        let mut read_only = fs::metadata(log.path()).unwrap().permissions();
        read_only.set_readonly(true);
        fs::set_permissions(log.path(), read_only).unwrap();

        let result = make(&space, clone.path(), "fix-anchors", 3);

        assert_matches!(error_of(&result), Some(Error::State { .. }));
        assert!(!clone.path().join("fix-anchors").exists());
        assert!(!git::has_branch(clone.path(), "fix-anchors").unwrap());
    }

    #[test]
    fn make_does_not_take_the_runs_worktree_from_another_repository() {
        let state = tempfile::tempdir().unwrap();
        let space = Space::new(state.path(), "sp1").unwrap();
        let clone = bare_clone();
        let other = bare_clone();
        let first = make(&space, clone.path(), "fix-anchors", 3).unwrap();

        let again = make(&space, other.path(), "fix-anchors", 4).unwrap();

        assert_ne!(
            fs::canonicalize(&again.folder).unwrap(),
            fs::canonicalize(&first.folder).unwrap()
        );
    }

    #[test]
    fn worktree_record_names_each_field_in_the_log() {
        let worktree = Worktree {
            run: "fix-anchors".to_string(),
            at: 3,
            repository: PathBuf::from("/r/.bare"),
            folder: PathBuf::from("/r/fix-anchors"),
            branch: "fix-anchors".to_string(),
            commit: "abc".to_string(),
            from_branch: Some("space".to_string()),
        };

        let line = serde_json::to_string(&worktree).unwrap();

        assert_eq!(
            line,
            r#"{"run":"fix-anchors","at":3,"repository":"/r/.bare","folder":"/r/fix-anchors","branch":"fix-anchors","commit":"abc","from_branch":"space"}"#
        );
    }

    #[test]
    fn plan_records_the_branch_the_drovers_folder_is_on() {
        let clone = bare_clone();
        let space = clone.path().join("space");
        git_run(
            clone.path(),
            &["worktree", "add", "--quiet", "-b", "space", "space", "main"],
        );

        let planned = plan(&space, "fix-anchors", 1).unwrap();

        assert_eq!(planned.from_branch.as_deref(), Some("space"));
    }
}
