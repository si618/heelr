//! Which commits of its base branches a branch merged in. A run's branch has two base
//! branches: the one its worktree started from, the branch `HEAD` named in the drover's
//! folder, as the run's worktree record keeps it, and the repository's default branch, the
//! one `HEAD` names in its main worktree, or in its git folder when it's bare. A run started
//! from a space's own branch can merge either.

use std::path::Path;

use super::{commit, repository_of, try_git};
#[cfg(doc)]
use crate::error::Error;

/// The base branches of the worktree at `root`: `recorded`, the branch its run's worktree
/// started from, when there's one, then the branch `HEAD` names in the repository's main
/// worktree, or in its git folder when it's bare, each once. The branch `root` is on isn't
/// one, because its merges bring in other branches' work.
///
/// # Errors
///
/// Returns [`Error::GitNotStarted`] when git can't start. A git step that fails reads as no branch.
pub fn base_branches(root: &Path, recorded: Option<&str>) -> anyhow::Result<Vec<String>> {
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

/// Each branch [`base_branches`] gives, with the commits it and its upstream are at.
///
/// # Errors
///
/// Returns [`Error::GitNotStarted`] when git can't start. A branch git can't read has no commit.
pub(crate) fn base_tips(
    root: &Path,
    recorded: Option<&str>,
) -> anyhow::Result<Vec<(String, Vec<String>)>> {
    let mut branches = Vec::new();
    for branch in base_branches(root, recorded)? {
        let mut tips = Vec::new();
        for name in [
            format!("refs/heads/{branch}"),
            format!("{branch}@{{upstream}}"),
        ] {
            tips.extend(commit(root, &name)?);
        }
        branches.push((branch, tips));
    }
    Ok(branches)
}

/// The branch `HEAD` names in `folder`, or `None` when it's detached.
///
/// # Errors
///
/// Returns [`Error::GitNotStarted`] when git can't start.
pub fn branch(folder: &Path) -> anyhow::Result<Option<String>> {
    let printed = try_git(folder, &["symbolic-ref", "--quiet", "--short", "HEAD"])?;
    Ok(printed
        .map(|name| name.trim().to_string())
        .filter(|name| !name.is_empty()))
}

/// Each commit that a merge between `base` and `head` on `head`'s first-parent line brought
/// in from a base branch that [`base_branches`] gives for `recorded`, newest first, with
/// the branch it's named for. A merge's parent other than its first counts when
/// a base branch's tip, or upstream, holds it.
///
/// Every merged commit counts, not one for each branch: once the base branches merge each
/// other, which branch a commit came from can't always be told, and a file is the base
/// branches' when it's as any of them has it. The branch only names it. When only one base
/// branch holds it, that's the one. When both hold it, it's the one whose first-parent line
/// holds it: a branch that merged the other, or landed on it by a merge, holds the other's
/// commits off its first-parent line. When both lines hold it, or neither does, it's the
/// first base branch's, the one the run's worktree started from.
///
/// # Errors
///
/// Returns [`Error::GitNotStarted`] when git can't start. A git step that fails reads as no merge,
/// branch, or commit.
pub fn merged_in(
    root: &Path,
    base: &str,
    head: &str,
    recorded: Option<&str>,
) -> anyhow::Result<Vec<(String, String)>> {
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
        return Ok(Vec::new());
    };
    let branches = base_tips(root, recorded)?;
    let mut found: Vec<(String, String)> = Vec::new();
    for merge in merges.lines() {
        for parent in merge.split_whitespace().skip(2) {
            let mut holders = Vec::new();
            for (branch, tips) in &branches {
                if holds(root, tips, parent)? {
                    holders.push((branch, tips));
                }
            }
            if holders.len() > 1 {
                let mut on_line = Vec::new();
                for &(branch, tips) in &holders {
                    if on_first_parent_line(root, tips, parent)? {
                        on_line.push((branch, tips));
                    }
                }
                if on_line.len() == 1 {
                    holders = on_line;
                }
            }
            if let Some(&(branch, _)) = holders.first() {
                found.push((branch.clone(), parent.to_string()));
            }
        }
    }
    Ok(found)
}

/// Whether the first-parent line of one of `tips` passes through `commit`. The walk stops
/// at `commit`'s parents, so it reads no further back than `commit`.
fn on_first_parent_line(root: &Path, tips: &[String], commit: &str) -> anyhow::Result<bool> {
    let before = format!("^{commit}^@");
    for tip in tips {
        let args = ["rev-list", "--first-parent", tip.as_str(), before.as_str()];
        let listed = try_git(root, &args)?.unwrap_or_default();
        if listed.lines().any(|line| line.trim() == commit) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether `tip` holds each of `commits`.
///
/// # Errors
///
/// Returns [`Error::GitNotStarted`] when git can't start.
pub fn holds_each(root: &Path, tip: &str, commits: &[&str]) -> anyhow::Result<bool> {
    let tips = [tip.to_string()];
    for commit in commits {
        if !holds(root, &tips, commit)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// The best commits that `one` and `other` both hold: several after the two merged each
/// other, and none when they share no history.
///
/// # Errors
///
/// Returns [`Error::GitNotStarted`] when git can't start.
pub fn merge_bases(root: &Path, one: &str, other: &str) -> anyhow::Result<Vec<String>> {
    let printed = try_git(root, &["merge-base", "--all", one, other])?.unwrap_or_default();
    Ok(printed.lines().map(str::to_string).collect())
}

/// Whether one of `tips` holds `commit`.
fn holds(root: &Path, tips: &[String], commit: &str) -> anyhow::Result<bool> {
    for tip in tips {
        let within = ["merge-base", "--is-ancestor", commit, tip.as_str()];
        if try_git(root, &within)?.is_some() {
            return Ok(true);
        }
    }
    Ok(false)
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
    fn merged_in_follows_the_branch_the_runs_worktree_recorded() {
        let (repo, fix, start) = with_run();
        run(repo.path(), &["branch", "space", "main"]);
        let space = repo.path().join("space");
        run(
            repo.path(),
            &["worktree", "add", "--quiet", "space", "space"],
        );
        let brought = commit_file(&space, "a.txt", "a\n");
        run(&fix, &["merge", "--quiet", "--no-ff", "--no-edit", "space"]);
        let tip = head(&fix).unwrap().unwrap();

        let unrecorded = merged_in(&fix, &start, &tip, None).unwrap();
        let merged = merged_in(&fix, &start, &tip, Some("space")).unwrap();

        assert_eq!(unrecorded, []);
        assert_eq!(merged, vec![("space".to_string(), brought)]);
    }

    #[test]
    fn merged_in_finds_a_merge_of_the_default_branch_when_the_run_started_from_another() {
        let (repo, fix, start) = with_run();
        run(repo.path(), &["branch", "space", "main"]);
        let brought = commit_file(repo.path(), "a.txt", "a\n");
        run(&fix, &["merge", "--quiet", "--no-ff", "--no-edit", "main"]);
        let tip = head(&fix).unwrap().unwrap();

        let merged = merged_in(&fix, &start, &tip, Some("space")).unwrap();

        assert_eq!(merged, vec![("main".to_string(), brought)]);
    }

    #[test]
    fn merged_in_keeps_an_earlier_merge_of_the_other_base_branch() {
        let (repo, fix, start) = with_run();
        run(repo.path(), &["branch", "space", "main"]);
        let space = repo.path().join("space");
        run(
            repo.path(),
            &["worktree", "add", "--quiet", "space", "space"],
        );
        let from_space = commit_file(&space, "b.txt", "b\n");
        run(&fix, &["merge", "--quiet", "--no-ff", "--no-edit", "space"]);
        let from_main = commit_file(repo.path(), "a.txt", "a\n");
        run(&fix, &["merge", "--quiet", "--no-ff", "--no-edit", "main"]);
        let tip = head(&fix).unwrap().unwrap();

        let merged = merged_in(&fix, &start, &tip, Some("space")).unwrap();

        // `main` doesn't hold `b.txt`, so its later merge doesn't stand for the merge of `space`.
        assert_eq!(
            merged,
            [
                ("main".to_string(), from_main),
                ("space".to_string(), from_space)
            ]
        );
    }

    #[test]
    fn merged_in_keeps_a_merge_of_the_space_once_the_space_merged_the_default_branch() {
        let (repo, fix, start) = with_run();
        run(repo.path(), &["branch", "space", "main"]);
        let space = repo.path().join("space");
        run(
            repo.path(),
            &["worktree", "add", "--quiet", "space", "space"],
        );
        let from_space = commit_file(&space, "b.txt", "b\n");
        run(&fix, &["merge", "--quiet", "--no-ff", "--no-edit", "space"]);
        let from_main = commit_file(repo.path(), "a.txt", "a\n");
        run(&space, &["merge", "--quiet", "--no-edit", "main"]);
        run(&fix, &["merge", "--quiet", "--no-ff", "--no-edit", "main"]);
        let tip = head(&fix).unwrap().unwrap();

        let merged = merged_in(&fix, &start, &tip, Some("space")).unwrap();

        // `space` holds `main`'s commit too, by merging it, so the run's merge of `main` is
        // `main`'s, and the merge of `space` before it still counts.
        assert_eq!(
            merged,
            [
                ("main".to_string(), from_main),
                ("space".to_string(), from_space)
            ]
        );
    }

    #[test]
    fn merged_in_lists_every_merged_commit_newest_first() {
        let (repo, fix, start) = with_run();
        run(repo.path(), &["branch", "space", "main"]);
        let space = repo.path().join("space");
        run(
            repo.path(),
            &["worktree", "add", "--quiet", "space", "space"],
        );
        let from_space = commit_file(&space, "b.txt", "b\n");
        run(&fix, &["merge", "--quiet", "--no-ff", "--no-edit", "space"]);
        let earlier = commit_file(repo.path(), "a.txt", "a\n");
        run(&fix, &["merge", "--quiet", "--no-ff", "--no-edit", "main"]);
        let from_main = commit_file(repo.path(), "c.txt", "c\n");
        run(&fix, &["merge", "--quiet", "--no-ff", "--no-edit", "main"]);
        let tip = head(&fix).unwrap().unwrap();

        let merged = merged_in(&fix, &start, &tip, Some("space")).unwrap();

        assert_eq!(
            merged,
            [
                ("main".to_string(), from_main),
                ("main".to_string(), earlier),
                ("space".to_string(), from_space)
            ]
        );
    }

    #[test]
    fn merged_in_keeps_a_merge_of_the_space_once_the_space_landed_on_the_default_branch_by_a_merge()
    {
        let (repo, fix, start) = with_run();
        run(repo.path(), &["branch", "space", "main"]);
        let space = repo.path().join("space");
        run(
            repo.path(),
            &["worktree", "add", "--quiet", "space", "space"],
        );
        let from_space = commit_file(&space, "b.txt", "b\n");
        run(&fix, &["merge", "--quiet", "--no-ff", "--no-edit", "space"]);
        run(
            repo.path(),
            &["merge", "--quiet", "--no-ff", "--no-edit", "space"],
        );
        let from_main = commit_file(repo.path(), "c.txt", "c\n");
        run(&fix, &["merge", "--quiet", "--no-ff", "--no-edit", "main"]);
        let tip = head(&fix).unwrap().unwrap();

        let merged = merged_in(&fix, &start, &tip, Some("space")).unwrap();

        assert_eq!(
            merged,
            [
                ("main".to_string(), from_main),
                ("space".to_string(), from_space)
            ]
        );
    }

    #[test]
    fn merged_in_keeps_a_merge_of_the_space_once_the_space_landed_on_the_default_branch_by_a_fast_forward()
     {
        let (repo, fix, start) = with_run();
        run(repo.path(), &["branch", "space", "main"]);
        let space = repo.path().join("space");
        run(
            repo.path(),
            &["worktree", "add", "--quiet", "space", "space"],
        );
        let from_space = commit_file(&space, "b.txt", "b\n");
        run(&fix, &["merge", "--quiet", "--no-ff", "--no-edit", "space"]);
        run(
            repo.path(),
            &["merge", "--quiet", "--ff-only", "--no-edit", "space"],
        );
        let from_main = commit_file(repo.path(), "c.txt", "c\n");
        run(&fix, &["merge", "--quiet", "--no-ff", "--no-edit", "main"]);
        let tip = head(&fix).unwrap().unwrap();

        let merged = merged_in(&fix, &start, &tip, Some("space")).unwrap();

        assert_eq!(
            merged,
            [
                ("main".to_string(), from_main),
                ("space".to_string(), from_space)
            ]
        );
    }

    #[test]
    fn merged_in_names_a_commit_on_both_first_parent_lines_as_the_recorded_branch() {
        let (repo, fix, start) = with_run();
        let brought = commit_file(repo.path(), "a.txt", "a\n");
        run(repo.path(), &["branch", "space", "main"]);
        run(&fix, &["merge", "--quiet", "--no-ff", "--no-edit", "main"]);
        let tip = head(&fix).unwrap().unwrap();

        let merged = merged_in(&fix, &start, &tip, Some("space")).unwrap();

        // Both first-parent lines hold it, so it's the recorded branch's.
        assert_eq!(merged, [("space".to_string(), brought)]);
    }

    #[test]
    fn base_branches_leave_out_the_branch_the_worktree_is_on() {
        let repo = repository();

        let branches = base_branches(repo.path(), None).unwrap();

        assert_eq!(branches, Vec::<String>::new());
    }

    #[test]
    fn merged_in_lists_each_merge_of_the_base_branch_newest_first() {
        let (repo, fix, start) = with_run();
        commit_file(&fix, "own.txt", "own\n");
        let first = commit_file(repo.path(), "a.txt", "a\n");
        run(&fix, &["merge", "--quiet", "--no-edit", "main"]);
        let second = commit_file(repo.path(), "b.txt", "b\n");
        run(&fix, &["merge", "--quiet", "--no-edit", "main"]);
        commit_file(repo.path(), "c.txt", "c\n");
        let tip = head(&fix).unwrap().unwrap();

        let merged = merged_in(&fix, &start, &tip, None).unwrap();

        assert_eq!(
            merged,
            [("main".to_string(), second), ("main".to_string(), first)]
        );
    }

    #[test]
    fn merged_in_is_never_the_merges_first_parent() {
        let (repo, fix, start) = with_run();
        let brought = commit_file(repo.path(), "a.txt", "a\n");
        run(&fix, &["merge", "--quiet", "--no-ff", "--no-edit", "main"]);
        let tip = head(&fix).unwrap().unwrap();

        let merged = merged_in(&fix, &start, &tip, None).unwrap();

        // The first parent is `start`, which `main` holds too.
        assert_eq!(merged, vec![("main".to_string(), brought)]);
    }

    #[test]
    fn merged_in_counts_a_merge_of_the_upstream_of_the_base_branch() {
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

        let merged = merged_in(&fix, &start, &tip, None).unwrap();

        assert_eq!(merged, vec![("main".to_string(), upstream)]);
    }

    #[test]
    fn merged_in_is_empty_without_a_merge_since_the_base() {
        let (repo, fix, start) = with_run();
        commit_file(&fix, "own.txt", "own\n");
        commit_file(repo.path(), "a.txt", "a\n");
        let tip = head(&fix).unwrap().unwrap();

        let merged = merged_in(&fix, &start, &tip, None).unwrap();

        assert_eq!(merged, []);
    }

    #[test]
    fn merged_in_skips_a_merge_of_another_branch() {
        let (repo, fix, start) = with_run();
        commit_file(&fix, "own.txt", "own\n");
        run(repo.path(), &["branch", "other", "main"]);
        run(repo.path(), &["switch", "--quiet", "other"]);
        commit_file(repo.path(), "other.txt", "other\n");
        run(repo.path(), &["switch", "--quiet", "main"]);
        run(&fix, &["merge", "--quiet", "--no-edit", "other"]);
        let tip = head(&fix).unwrap().unwrap();

        let merged = merged_in(&fix, &start, &tip, None).unwrap();

        assert_eq!(merged, []);
    }

    #[test]
    fn merged_in_is_empty_for_the_empty_tree() {
        let (_repo, fix, _) = with_run();
        let tip = head(&fix).unwrap().unwrap();

        let merged = merged_in(&fix, super::super::EMPTY_TREE, &tip, None).unwrap();

        assert_eq!(merged, []);
    }
}
