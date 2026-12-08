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
}

/// The worktree a run named `run` would get from the drover's `folder`, made at `at`.
/// Refuses a folder outside a repository, and a run whose folder or branch is taken.
pub fn plan(folder: &Path, run: &str, at: u64) -> Result<Worktree, Error> {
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
        });
    }
    if git::has_branch(folder, run)? {
        return Err(Error::WorktreeBranchTaken {
            run: run.to_string(),
            branch: run.to_string(),
        });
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
    })
}

/// Makes the worktree [`plan`] gives, and records it in `space`'s `worktrees.jsonl`.
///
/// What a start that failed leaves is taken again, so the start can run again: the last
/// worktree Heelr made for `run` while it holds no work, and its branch while that holds
/// none once the worktree was removed. Either way it moves the branch to the commit
/// `HEAD` names in `folder`, which may have moved on since, and records the worktree
/// again at `at`.
pub fn make(space: &Space, folder: &Path, run: &str, at: u64) -> Result<Worktree, Error> {
    if let Some(left) = left(space, folder, run)?
        && let Some(head) = git::head(folder)?
    {
        let unused = match left {
            Left::Worktree(unused) => unused,
            Left::Branch(unused) => {
                git::add_worktree_on(folder, &unused.folder, &unused.branch)?;
                unused
            }
        };
        if head != unused.commit {
            git::move_to(&unused.folder, &head)?;
        }
        let again = Worktree {
            at,
            commit: head,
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

/// What's left of the last worktree Heelr made for a run, that holds no work.
enum Left {
    /// The worktree, on its branch at the commit it started at, with nothing changed.
    Worktree(Worktree),
    /// Its branch, still at the commit it started at, once the worktree's folder is gone
    /// and no other worktree has the branch.
    Branch(Worktree),
}

/// What's left of the last worktree Heelr made for `run` in `space` that holds no work,
/// when `folder` is in the repository it records. A worktree's folder must be in that
/// repository too: a clone put there since is someone else's, whatever branch it's on.
fn left(space: &Space, folder: &Path, run: &str) -> Result<Option<Left>, Error> {
    let Some(last) = recorded(space)?
        .into_iter()
        .rev()
        .find(|made| made.run == run)
    else {
        return Ok(None);
    };
    let same = |a: &Path, b: &Path| a.canonicalize().ok() == b.canonicalize().ok();
    let ours = |at: &Path| -> Result<bool, Error> {
        Ok(git::repository_of(at)?
            .is_some_and(|repository| same(&repository.main, &last.repository)))
    };
    // `untouched` comes first: it says no to a folder that's gone, where git can't start.
    if git::untouched(&last.folder, &last.branch, &last.commit)? {
        let unused = ours(folder)? && ours(&last.folder)?;
        return Ok(unused.then_some(Left::Worktree(last)));
    }
    let gone = |path: &PathBuf| path.symlink_metadata().is_err();
    if !gone(&last.folder) || !ours(folder)? {
        return Ok(None);
    }
    let branch = git::commit(folder, &format!("refs/heads/{}", last.branch))?;
    let at_start = branch.as_deref() == Some(last.commit.as_str());
    // Git still lists a worktree whose folder was deleted and not pruned.
    let free = git::checked_out(folder, &last.branch)?.iter().all(gone);
    Ok((at_start && free).then_some(Left::Branch(last)))
}

/// Each worktree Heelr made in `space`, oldest first.
pub fn recorded(space: &Space) -> Result<Vec<Worktree>, Error> {
    Ok(space.worktrees().read::<Worktree>()?.records)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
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

        assert!(
            matches!(&result, Err(Error::WorktreeFolderTaken { run, folder })
                if run == "main" && folder.file_name().unwrap() == "main"),
            "{result:?}"
        );
    }

    #[test]
    fn plan_refuses_a_run_whose_branch_is_there() {
        let clone = bare_clone();
        git_run(clone.path(), &["branch", "fix-anchors", "main"]);

        let result = plan(clone.path(), "fix-anchors", 1);

        assert!(
            matches!(&result, Err(Error::WorktreeBranchTaken { run, branch })
                if run == "fix-anchors" && branch == "fix-anchors"),
            "{result:?}"
        );
    }

    #[test]
    fn plan_refuses_a_folder_outside_a_repository() {
        let folder = tempfile::tempdir().unwrap();

        let result = plan(folder.path(), "fix-anchors", 1);

        assert!(
            matches!(&result, Err(Error::WorktreeNoRepository { folder: refused })
                if refused == folder.path()),
            "{result:?}"
        );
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
        assert!(matches!(&again, Ok(made) if *made == expected), "{again:?}");
    }

    #[test]
    fn make_refuses_the_runs_worktree_once_it_holds_work() {
        let state = tempfile::tempdir().unwrap();
        let space = Space::new(state.path(), "sp1").unwrap();
        let clone = bare_clone();
        let first = make(&space, clone.path(), "fix-anchors", 3).unwrap();
        fs::write(first.folder.join("new.txt"), "work\n").unwrap();

        let result = make(&space, clone.path(), "fix-anchors", 4);

        assert!(
            matches!(&result, Err(Error::WorktreeFolderTaken { .. })),
            "{result:?}"
        );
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
        assert!(matches!(&again, Ok(made) if *made == expected), "{again:?}");
    }

    /// A space and a bare clone where `make` made the worktree for `fix-anchors`.
    fn made_worktree() -> (tempfile::TempDir, Space, tempfile::TempDir, Worktree) {
        let state = tempfile::tempdir().unwrap();
        let space = Space::new(state.path(), "sp1").unwrap();
        let clone = bare_clone();
        let first = make(&space, clone.path(), "fix-anchors", 3).unwrap();
        (state, space, clone, first)
    }

    fn assert_made_again(clone: &Path, again: &Result<Worktree, Error>, first: Worktree) {
        let expected = Worktree { at: 4, ..first };
        assert!(matches!(again, Ok(made) if *made == expected), "{again:?}");
        assert_eq!(
            git_run(&expected.folder, &["branch", "--show-current"]).trim(),
            "fix-anchors"
        );
        assert_eq!(
            canonical(&git::repository_of(&expected.folder).unwrap().unwrap().main),
            canonical(&clone.join(".bare"))
        );
    }

    #[test]
    fn make_takes_the_runs_branch_again_once_git_removed_its_worktree() {
        let (_state, space, clone, first) = made_worktree();
        let folder = first.folder.to_str().unwrap();
        git_run(clone.path(), &["worktree", "remove", "--force", folder]);

        let again = make(&space, clone.path(), "fix-anchors", 4);

        assert_made_again(clone.path(), &again, first);
    }

    #[test]
    fn make_takes_the_runs_branch_again_once_its_folder_was_deleted() {
        let (_state, space, clone, first) = made_worktree();
        fs::remove_dir_all(&first.folder).unwrap();

        let again = make(&space, clone.path(), "fix-anchors", 4);

        assert_made_again(clone.path(), &again, first);
    }

    #[test]
    fn make_takes_the_runs_branch_again_once_its_worktree_was_moved_and_deleted() {
        let (_state, space, clone, first) = made_worktree();
        let moved = clone.path().join("moved");
        let paths = [first.folder.to_str().unwrap(), moved.to_str().unwrap()];
        git_run(clone.path(), &["worktree", "move", paths[0], paths[1]]);
        fs::remove_dir_all(&moved).unwrap();

        let again = make(&space, clone.path(), "fix-anchors", 4);

        assert_made_again(clone.path(), &again, first);
    }

    /// Switches the run's worktree off its branch with `git <switch>`, then deletes its
    /// folder without telling git, and starts the run again.
    fn make_again_once_switched_off_and_deleted(switch: &[&str]) {
        let (_state, space, clone, first) = made_worktree();
        git_run(&first.folder, switch);
        fs::remove_dir_all(&first.folder).unwrap();

        let again = make(&space, clone.path(), "fix-anchors", 4);

        assert_made_again(clone.path(), &again, first);
    }

    #[test]
    fn make_takes_the_runs_branch_again_once_its_worktree_was_switched_off_and_deleted() {
        make_again_once_switched_off_and_deleted(&["switch", "--quiet", "-c", "scratch"]);
    }

    #[test]
    fn make_takes_the_runs_branch_again_once_its_worktree_was_detached_and_deleted() {
        make_again_once_switched_off_and_deleted(&["switch", "--quiet", "--detach"]);
    }

    #[test]
    fn make_takes_the_runs_branch_again_once_its_worktree_was_detached_at_a_later_main_and_deleted()
    {
        let (_state, space, clone, first) = made_worktree();
        let main = clone.path().join("main");
        let later = ["commit", "--quiet", "--allow-empty", "--message", "later"];
        git_run(&main, &later);
        let later = git::head(&main).unwrap().unwrap();
        git_run(&first.folder, &["switch", "--quiet", "--detach", "main"]);
        fs::remove_dir_all(&first.folder).unwrap();

        let again = make(&space, &main, "fix-anchors", 4);

        let expected = Worktree {
            commit: later,
            ..first.clone()
        };
        assert_made_again(clone.path(), &again, expected);
    }

    #[test]
    fn make_keeps_a_deleted_detached_worktree_that_holds_commits_of_its_own() {
        let (_state, space, clone, first) = made_worktree();
        git_run(&first.folder, &["switch", "--quiet", "--detach"]);
        let commit = ["commit", "--quiet", "--allow-empty", "--message", "work"];
        git_run(&first.folder, &commit);
        let work = git::head(&first.folder).unwrap().unwrap();
        fs::remove_dir_all(&first.folder).unwrap();

        let result = make(&space, clone.path(), "fix-anchors", 4);

        assert!(result.is_err(), "{result:?}");
        let listed = git_run(clone.path(), &["worktree", "list", "--porcelain"]);
        assert!(listed.contains(&format!("HEAD {work}")), "{listed}");
    }

    #[test]
    fn make_clears_a_deleted_detached_worktree_whose_commits_a_remote_branch_reaches() {
        let (_state, space, clone, first) = made_worktree();
        git_run(&first.folder, &["switch", "--quiet", "--detach"]);
        let commit = ["commit", "--quiet", "--allow-empty", "--message", "work"];
        git_run(&first.folder, &commit);
        let work = git::head(&first.folder).unwrap().unwrap();
        let pushed = ["update-ref", "refs/remotes/origin/work", work.as_str()];
        git_run(clone.path(), &pushed);
        fs::remove_dir_all(&first.folder).unwrap();

        let again = make(&space, clone.path(), "fix-anchors", 4);

        assert_made_again(clone.path(), &again, first);
    }

    #[test]
    fn make_keeps_a_deleted_detached_worktree_whose_commits_only_a_stash_reaches() {
        let (_state, space, clone, first) = made_worktree();
        git_run(&first.folder, &["switch", "--quiet", "--detach"]);
        let commit = ["commit", "--quiet", "--allow-empty", "--message", "work"];
        git_run(&first.folder, &commit);
        let work = git::head(&first.folder).unwrap().unwrap();
        fs::write(first.folder.join("kept.txt"), "changed\n").unwrap();
        git_run(&first.folder, &["stash", "--quiet"]);
        fs::remove_dir_all(&first.folder).unwrap();

        let result = make(&space, clone.path(), "fix-anchors", 4);

        assert!(result.is_err(), "{result:?}");
        let listed = git_run(clone.path(), &["worktree", "list", "--porcelain"]);
        assert!(listed.contains(&format!("HEAD {work}")), "{listed}");
    }

    #[test]
    fn make_refuses_the_runs_branch_once_it_holds_work() {
        let (_state, space, clone, first) = made_worktree();
        let main = clone.path().join("main");
        git_run(
            &main,
            &["commit", "--quiet", "--allow-empty", "--message", "work"],
        );
        fs::remove_dir_all(&first.folder).unwrap();
        let work = git::head(&main).unwrap().unwrap();
        let branch = ["update-ref", "refs/heads/fix-anchors", work.as_str()];
        git_run(clone.path(), &branch);

        let result = make(&space, clone.path(), "fix-anchors", 4);

        assert!(
            matches!(&result, Err(Error::WorktreeBranchTaken { .. })),
            "{result:?}"
        );
    }

    #[test]
    fn make_refuses_the_runs_branch_while_another_worktree_has_it() {
        let (_state, space, clone, first) = made_worktree();
        let folder = first.folder.to_str().unwrap();
        git_run(clone.path(), &["worktree", "remove", "--force", folder]);
        let elsewhere = clone.path().join("elsewhere");
        let elsewhere_path = elsewhere.to_str().unwrap();
        git_run(
            clone.path(),
            &["worktree", "add", "--quiet", elsewhere_path, "fix-anchors"],
        );

        let result = make(&space, clone.path(), "fix-anchors", 4);

        assert!(
            matches!(&result, Err(Error::WorktreeBranchTaken { .. })),
            "{result:?}"
        );
    }

    #[test]
    fn make_refuses_the_runs_branch_while_another_worktree_rebases_it() {
        let (_state, space, clone, first) = made_worktree();
        let folder = first.folder.to_str().unwrap();
        git_run(clone.path(), &["worktree", "remove", "--force", folder]);
        let elsewhere = clone.path().join("elsewhere");
        let elsewhere_path = elsewhere.to_str().unwrap();
        let detached = ["worktree", "add", "--quiet", "--detach", elsewhere_path];
        git_run(clone.path(), &detached);
        // A rebase that stops at its first commit, which `git worktree list` shows as
        // detached, though the rebase holds the branch.
        let editor = "sequence.editor=sed -i 1s/^pick/edit/";
        let rebase = [
            "-c",
            editor,
            "rebase",
            "--quiet",
            "-i",
            "--root",
            "fix-anchors",
        ];
        git_run(&elsewhere, &rebase);

        let result = make(&space, clone.path(), "fix-anchors", 4);

        assert!(result.is_err(), "{result:?}");
        assert!(!first.folder.exists(), "{}", first.folder.display());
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

        assert!(
            matches!(&result, Err(Error::WorktreeFolderTaken { .. })),
            "{result:?}"
        );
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

        assert!(matches!(&result, Err(Error::State { .. })), "{result:?}");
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
        };

        let line = serde_json::to_string(&worktree).unwrap();

        assert_eq!(
            line,
            r#"{"run":"fix-anchors","at":3,"repository":"/r/.bare","folder":"/r/fix-anchors","branch":"fix-anchors","commit":"abc"}"#
        );
    }
}
