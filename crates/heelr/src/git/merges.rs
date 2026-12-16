//! Which commit of a base branch a branch last merged. A run's branch has two base
//! branches: the one its worktree started from, the branch `HEAD` named in the drover's
//! folder, as the run's worktree record keeps it, and the repository's default branch, the
//! one `HEAD` names in its main worktree, or in its git folder when it's bare. A run started
//! from a space's own branch can merge either.

use std::path::Path;

use super::{commit, repository_of, try_git};
use crate::error::Error;

/// The base branches of the worktree at `root`: `recorded`, the branch its run's worktree
/// started from, when there's one, then the branch `HEAD` names in the repository's main
/// worktree, or in its git folder when it's bare, each once. The branch `root` is on isn't
/// one, because its merges bring in other branches' work.
pub fn base_branches(root: &Path, recorded: Option<&str>) -> Result<Vec<String>, Error> {
    let default = match repository_of(root)? {
        Some(repository) => branch(&repository.main)?,
        None => None,
    };
    let own = branch(root)?;
    let mut bases: Vec<String> = Vec::new();
    for base in recorded.map(str::to_string).into_iter().chain(default) {
        if own.as_deref() != Some(base.as_str()) && !bases.contains(&base) {
            bases.push(base);
        }
    }
    Ok(bases)
}

/// The branch `HEAD` names in `folder`, or `None` when it's detached.
pub fn branch(folder: &Path) -> Result<Option<String>, Error> {
    let printed = try_git(folder, &["symbolic-ref", "--quiet", "--short", "HEAD"])?;
    Ok(printed
        .map(|name| name.trim().to_string())
        .filter(|name| !name.is_empty()))
}

/// The base branch, of those [`base_branches`] gives for `recorded`, and the commit of it
/// that the last merge between `base` and `head` on `head`'s first-parent line brought in.
/// A merge counts when a parent other than its first is in a base branch or in that
/// branch's upstream. When one commit is in both base branches, the recorded one names it.
/// `None` when no merge since `base` brought in a base branch.
pub fn last_merged(
    root: &Path,
    base: &str,
    head: &str,
    recorded: Option<&str>,
) -> Result<Option<(String, String)>, Error> {
    let range = format!("{base}..{head}");
    let args = [
        "rev-list",
        "--first-parent",
        "--merges",
        "--parents",
        &range,
    ];
    // A base that names no commit, such as the empty tree, has no merge after it.
    let Some(merges) = try_git(root, &args)?.filter(|merges| !merges.trim().is_empty()) else {
        return Ok(None);
    };
    let mut tips = Vec::new();
    for branch in base_branches(root, recorded)? {
        for name in [
            format!("refs/heads/{branch}"),
            format!("{branch}@{{upstream}}"),
        ] {
            if let Some(tip) = commit(root, &name)? {
                tips.push((branch.clone(), tip));
            }
        }
    }
    // Newest first, so the first merge from a base branch is the last one made.
    for merge in merges.lines() {
        for parent in merge.split_whitespace().skip(2) {
            for (branch, tip) in &tips {
                let within = ["merge-base", "--is-ancestor", parent, tip.as_str()];
                if try_git(root, &within)?.is_some() {
                    return Ok(Some((branch.clone(), parent.to_string())));
                }
            }
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::super::fixture::{bare_clone, commit_file, repository, run, run_worktree};
    use super::super::head;
    use super::*;

    /// A repository on `main` with a run's worktree beside it, and where its branch started.
    fn with_run() -> (tempfile::TempDir, std::path::PathBuf, String) {
        let repo = repository();
        let start = head(repo.path()).unwrap().unwrap();
        let fix = run_worktree(repo.path());
        (repo, fix, start)
    }

    #[test]
    fn base_branches_are_the_branch_head_names_in_a_bare_repository() {
        let clone = bare_clone();
        let fix = run_worktree(clone.path());

        let branches = base_branches(&fix, None).unwrap();

        assert_eq!(branches, ["main"]);
    }

    #[test]
    fn base_branches_are_the_main_checkouts_branch() {
        let (repo, fix, _) = with_run();
        run(repo.path(), &["switch", "--quiet", "-c", "space"]);

        let branches = base_branches(&fix, None).unwrap();

        assert_eq!(branches, ["space"]);
    }

    #[test]
    fn base_branches_are_the_recorded_branch_then_the_default_branch() {
        let (repo, fix, _) = with_run();
        run(repo.path(), &["branch", "space", "main"]);

        let branches = base_branches(&fix, Some("space")).unwrap();
        let once = base_branches(&fix, Some("main")).unwrap();

        assert_eq!(branches, ["space", "main"]);
        assert_eq!(once, ["main"]);
    }

    #[test]
    fn last_merged_follows_the_branch_the_runs_worktree_recorded() {
        let (repo, fix, start) = with_run();
        run(repo.path(), &["branch", "space", "main"]);
        let space = repo.path().join("space");
        run(
            repo.path(),
            &["worktree", "add", "--quiet", "space", "space"],
        );
        let merged_in = commit_file(&space, "a.txt", "a\n");
        run(&fix, &["merge", "--quiet", "--no-ff", "--no-edit", "space"]);
        let tip = head(&fix).unwrap().unwrap();

        let unrecorded = last_merged(&fix, &start, &tip, None).unwrap();
        let merged = last_merged(&fix, &start, &tip, Some("space")).unwrap();

        assert_eq!(unrecorded, None);
        assert_eq!(merged, Some(("space".to_string(), merged_in)));
    }

    #[test]
    fn last_merged_finds_a_merge_of_the_default_branch_when_the_run_started_from_another() {
        let (repo, fix, start) = with_run();
        run(repo.path(), &["branch", "space", "main"]);
        let merged_in = commit_file(repo.path(), "a.txt", "a\n");
        run(&fix, &["merge", "--quiet", "--no-ff", "--no-edit", "main"]);
        let tip = head(&fix).unwrap().unwrap();

        let merged = last_merged(&fix, &start, &tip, Some("space")).unwrap();

        assert_eq!(merged, Some(("main".to_string(), merged_in)));
    }

    #[test]
    fn last_merged_takes_the_newest_merge_from_either_base_branch() {
        let (repo, fix, start) = with_run();
        run(repo.path(), &["branch", "space", "main"]);
        let space = repo.path().join("space");
        run(
            repo.path(),
            &["worktree", "add", "--quiet", "space", "space"],
        );
        commit_file(&space, "b.txt", "b\n");
        run(&fix, &["merge", "--quiet", "--no-ff", "--no-edit", "space"]);
        let merged_in = commit_file(repo.path(), "a.txt", "a\n");
        run(&fix, &["merge", "--quiet", "--no-ff", "--no-edit", "main"]);
        let tip = head(&fix).unwrap().unwrap();

        let merged = last_merged(&fix, &start, &tip, Some("space")).unwrap();

        // `space` comes first among the base branches, and its merge is the older one.
        assert_eq!(merged, Some(("main".to_string(), merged_in)));
    }

    #[test]
    fn base_branches_leave_out_the_branch_the_worktree_is_on() {
        let repo = repository();

        let branches = base_branches(repo.path(), None).unwrap();

        assert_eq!(branches, Vec::<String>::new());
    }

    #[test]
    fn last_merged_is_the_base_branch_commit_the_last_merge_brought_in() {
        let (repo, fix, start) = with_run();
        commit_file(&fix, "own.txt", "own\n");
        let first = commit_file(repo.path(), "a.txt", "a\n");
        run(&fix, &["merge", "--quiet", "--no-edit", "main"]);
        let second = commit_file(repo.path(), "b.txt", "b\n");
        run(&fix, &["merge", "--quiet", "--no-edit", "main"]);
        commit_file(repo.path(), "c.txt", "c\n");
        let tip = head(&fix).unwrap().unwrap();

        let merged = last_merged(&fix, &start, &tip, None).unwrap();

        assert_ne!(first, second);
        assert_eq!(merged, Some(("main".to_string(), second)));
    }

    #[test]
    fn last_merged_is_never_the_merges_first_parent() {
        let (repo, fix, start) = with_run();
        let merged_in = commit_file(repo.path(), "a.txt", "a\n");
        run(&fix, &["merge", "--quiet", "--no-ff", "--no-edit", "main"]);
        let tip = head(&fix).unwrap().unwrap();

        let merged = last_merged(&fix, &start, &tip, None).unwrap();

        // The first parent is `start`, which `main` holds too.
        assert_eq!(merged, Some(("main".to_string(), merged_in)));
    }

    #[test]
    fn last_merged_counts_a_merge_of_the_upstream_of_the_base_branch() {
        let source = repository();
        let clone = tempfile::TempDir::new().unwrap();
        let source_path = source.path().to_str().unwrap();
        run(clone.path(), &["clone", "--quiet", source_path, "."]);
        let start = head(clone.path()).unwrap().unwrap();
        let fix = run_worktree(clone.path());
        commit_file(&fix, "own.txt", "own\n");
        let upstream = commit_file(source.path(), "a.txt", "a\n");
        run(clone.path(), &["fetch", "--quiet"]);
        run(&fix, &["merge", "--quiet", "--no-edit", "origin/main"]);
        let tip = head(&fix).unwrap().unwrap();

        let merged = last_merged(&fix, &start, &tip, None).unwrap();

        assert_eq!(merged, Some(("main".to_string(), upstream)));
    }

    #[test]
    fn last_merged_is_none_without_a_merge_since_the_base() {
        let (repo, fix, start) = with_run();
        commit_file(&fix, "own.txt", "own\n");
        commit_file(repo.path(), "a.txt", "a\n");
        let tip = head(&fix).unwrap().unwrap();

        let merged = last_merged(&fix, &start, &tip, None).unwrap();

        assert_eq!(merged, None);
    }

    #[test]
    fn last_merged_skips_a_merge_of_another_branch() {
        let (repo, fix, start) = with_run();
        commit_file(&fix, "own.txt", "own\n");
        run(repo.path(), &["branch", "other", "main"]);
        run(repo.path(), &["switch", "--quiet", "other"]);
        commit_file(repo.path(), "other.txt", "other\n");
        run(repo.path(), &["switch", "--quiet", "main"]);
        run(&fix, &["merge", "--quiet", "--no-edit", "other"]);
        let tip = head(&fix).unwrap().unwrap();

        let merged = last_merged(&fix, &start, &tip, None).unwrap();

        assert_eq!(merged, None);
    }

    #[test]
    fn last_merged_is_none_for_the_empty_tree() {
        let (_repo, fix, _) = with_run();
        let tip = head(&fix).unwrap().unwrap();

        let merged = last_merged(&fix, super::super::EMPTY_TREE, &tip, None).unwrap();

        assert_eq!(merged, None);
    }
}
