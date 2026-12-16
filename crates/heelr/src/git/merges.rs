//! Which commit of its base branch a branch last merged. The base branch is the one a run's
//! worktree starts from: the branch `HEAD` names in the repository's main worktree, or in
//! its git folder when it's bare.

use std::path::Path;

use super::{commit, repository_of, try_git};
use crate::error::Error;

/// The branch a run's worktree starts from, as `heelr run start --worktree` takes it: the
/// one `HEAD` names in the repository's main worktree, or in its git folder when it's
/// bare. `None` when that `HEAD` names no branch, or names the branch `root` is on, whose
/// merges bring in other branches' work.
pub fn base_branch(root: &Path) -> Result<Option<String>, Error> {
    let Some(repository) = repository_of(root)? else {
        return Ok(None);
    };
    let Some(base) = branch_at(&repository.main)? else {
        return Ok(None);
    };
    Ok((branch_at(root)?.as_deref() != Some(base.as_str())).then_some(base))
}

/// The branch `HEAD` names in `folder`, or `None` when it's detached.
fn branch_at(folder: &Path) -> Result<Option<String>, Error> {
    let printed = try_git(folder, &["symbolic-ref", "--quiet", "--short", "HEAD"])?;
    Ok(printed
        .map(|name| name.trim().to_string())
        .filter(|name| !name.is_empty()))
}

/// The base branch, and the commit of it that the last merge between `base` and `head` on
/// `head`'s first-parent line brought in. A merge counts when a parent other than its
/// first is in the base branch or in the branch's upstream. `None` when no merge since
/// `base` brought in the base branch, or there's no base branch.
pub fn last_merged(root: &Path, base: &str, head: &str) -> Result<Option<(String, String)>, Error> {
    let range = format!("{base}..{head}");
    let args = ["rev-list", "--first-parent", "--merges", "--parents", &range];
    // A base that names no commit, such as the empty tree, has no merge after it.
    let Some(merges) = try_git(root, &args)?.filter(|merges| !merges.trim().is_empty()) else {
        return Ok(None);
    };
    let Some(branch) = base_branch(root)? else {
        return Ok(None);
    };
    let mut tips = Vec::new();
    for name in [
        format!("refs/heads/{branch}"),
        format!("{branch}@{{upstream}}"),
    ] {
        tips.extend(commit(root, &name)?);
    }
    // Newest first, so the first merge from the base branch is the last one made.
    for merge in merges.lines() {
        for parent in merge.split_whitespace().skip(2) {
            for tip in &tips {
                let within = ["merge-base", "--is-ancestor", parent, tip.as_str()];
                if try_git(root, &within)?.is_some() {
                    return Ok(Some((branch, parent.to_string())));
                }
            }
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::super::fixture::{bare_clone, repository, run};
    use super::super::head;
    use super::*;

    fn commit_file(folder: &Path, name: &str, text: &str) -> String {
        fs::write(folder.join(name), text).unwrap();
        run(folder, &["add", name]);
        run(folder, &["commit", "--quiet", "--message", name]);
        head(folder).unwrap().unwrap()
    }

    /// A repository on `main` with a worktree on `fix` beside it, which started where
    /// `main` is, and where `fix` started.
    fn with_run() -> (tempfile::TempDir, std::path::PathBuf, String) {
        let repo = repository();
        let start = head(repo.path()).unwrap().unwrap();
        let fix = repo.path().join("fix");
        run(
            repo.path(),
            &["worktree", "add", "--quiet", "-b", "fix", "fix", "main"],
        );
        (repo, fix, start)
    }

    #[test]
    fn base_branch_is_the_branch_head_names_in_a_bare_repository() {
        let clone = bare_clone();
        let fix = clone.path().join("fix");
        run(
            clone.path(),
            &["worktree", "add", "--quiet", "-b", "fix", "fix", "main"],
        );

        let branch = base_branch(&fix).unwrap();

        assert_eq!(branch.as_deref(), Some("main"));
    }

    #[test]
    fn base_branch_is_the_main_checkouts_branch() {
        let (repo, fix, _) = with_run();
        run(repo.path(), &["switch", "--quiet", "-c", "space"]);

        let branch = base_branch(&fix).unwrap();

        assert_eq!(branch.as_deref(), Some("space"));
    }

    #[test]
    fn base_branch_is_none_on_the_base_branch_itself() {
        let repo = repository();

        let branch = base_branch(repo.path()).unwrap();

        assert_eq!(branch, None);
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

        let merged = last_merged(&fix, &start, &tip).unwrap();

        assert_ne!(first, second);
        assert_eq!(merged, Some(("main".to_string(), second)));
    }

    #[test]
    fn last_merged_is_never_the_merges_first_parent() {
        let (repo, fix, start) = with_run();
        let merged_in = commit_file(repo.path(), "a.txt", "a\n");
        run(&fix, &["merge", "--quiet", "--no-ff", "--no-edit", "main"]);
        let tip = head(&fix).unwrap().unwrap();

        let merged = last_merged(&fix, &start, &tip).unwrap();

        // The first parent is `start`, which `main` holds too.
        assert_eq!(merged, Some(("main".to_string(), merged_in)));
    }

    #[test]
    fn last_merged_counts_a_merge_of_the_base_branchs_upstream() {
        let source = repository();
        let clone = tempfile::TempDir::new().unwrap();
        let source_path = source.path().to_str().unwrap();
        run(clone.path(), &["clone", "--quiet", source_path, "."]);
        let start = head(clone.path()).unwrap().unwrap();
        run(
            clone.path(),
            &["worktree", "add", "--quiet", "-b", "fix", "fix", "main"],
        );
        let fix = clone.path().join("fix");
        commit_file(&fix, "own.txt", "own\n");
        let upstream = commit_file(source.path(), "a.txt", "a\n");
        run(clone.path(), &["fetch", "--quiet"]);
        run(&fix, &["merge", "--quiet", "--no-edit", "origin/main"]);
        let tip = head(&fix).unwrap().unwrap();

        let merged = last_merged(&fix, &start, &tip).unwrap();

        assert_eq!(merged, Some(("main".to_string(), upstream)));
    }

    #[test]
    fn last_merged_is_none_without_a_merge_since_the_base() {
        let (repo, fix, start) = with_run();
        commit_file(&fix, "own.txt", "own\n");
        commit_file(repo.path(), "a.txt", "a\n");
        let tip = head(&fix).unwrap().unwrap();

        let merged = last_merged(&fix, &start, &tip).unwrap();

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

        let merged = last_merged(&fix, &start, &tip).unwrap();

        assert_eq!(merged, None);
    }

    #[test]
    fn last_merged_is_none_for_the_empty_tree() {
        let (_repo, fix, _) = with_run();
        let tip = head(&fix).unwrap().unwrap();

        let merged = last_merged(&fix, super::super::EMPTY_TREE, &tip).unwrap();

        assert_eq!(merged, None);
    }
}
