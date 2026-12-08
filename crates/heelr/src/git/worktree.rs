//! The git calls that make a worktree for a run: which repository a folder is in, whether
//! a branch is taken, and adding the worktree.

use std::path::{Path, PathBuf};

use super::{commit, git, try_git};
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
    let printed = try_git(folder, &["worktree", "list", "--porcelain", "-z"])?;
    Ok(printed.as_deref().and_then(parse_main))
}

/// Reads the first worktree from what `git worktree list --porcelain -z` prints: a field
/// for each line, each ended by NUL, and an empty field after each worktree. Git lists the
/// main worktree first.
fn parse_main(printed: &str) -> Option<Repository> {
    let mut fields = printed.split('\0').take_while(|field| !field.is_empty());
    let main = fields.next()?.strip_prefix("worktree ")?;
    Some(Repository {
        main: PathBuf::from(main),
        bare: fields.any(|field| field == "bare"),
    })
}

/// Whether the repository `folder` is in has a branch called `branch`.
pub fn has_branch(folder: &Path, branch: &str) -> Result<bool, Error> {
    Ok(commit(folder, &format!("refs/heads/{branch}"))?.is_some())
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
            "worktree /r/.bare\0bare\0\0worktree /r/main\0HEAD abc\0branch refs/heads/main\0\0";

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
        let printed = "worktree /r\0HEAD abc\0branch refs/heads/main\0\0worktree /w\0bare\0\0";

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
    fn has_branch_tells_a_branch_from_a_name_that_is_free() {
        let repo = repository();

        assert!(has_branch(repo.path(), "main").unwrap());
        assert!(!has_branch(repo.path(), "fix-anchors").unwrap());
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
