//! The git calls that read a pull request, whose text is a stranger's: making the clone,
//! fetching its commits, and a checkout of its base. None runs a hook.

use std::fs;
use std::path::Path;

use super::{common_dir, git, listed_at, no_hooks, run_with, try_git};
use crate::error::Error;

/// The name and the address of each remote of the repository `folder` is in.
///
/// # Errors
///
/// Returns [`Error::GitNotStarted`] when git can't start.
pub fn remotes(folder: &Path) -> anyhow::Result<Vec<(String, String)>> {
    let printed = try_git(folder, &["remote", "--verbose"])?.unwrap_or_default();
    let remote = |line: &str| {
        let (name, rest) = line.split_once('\t')?;
        Some((name.to_string(), rest.split(' ').next()?.to_string()))
    };
    Ok(printed.lines().filter_map(remote).collect())
}

/// Makes a repository with no commit at `folder`, unless one is there. It takes no template,
/// whose hooks and settings are for the engineer's own repositories.
///
/// # Errors
///
/// Returns [`Error::State`] when the folder can't be made, [`Error::Git`] when `git init` fails,
/// and [`Error::GitNotStarted`] when git can't start.
pub fn make(folder: &Path) -> anyhow::Result<()> {
    fs::create_dir_all(folder).map_err(|source| Error::State {
        path: folder.to_path_buf(),
        source,
    })?;
    // Naming the git folder keeps git from finding a repository that `folder` is inside.
    if try_git(folder, &["--git-dir=.git", "rev-parse", "--git-dir"])?.is_some() {
        return Ok(());
    }
    let init = ["init", "--quiet", "--template=", "--object-format=sha1"];
    git(folder, &init, None).map(drop)
}

/// Whether the repository [`make`] made at `folder` has no ref, so no fetch into it has finished.
///
/// # Errors
///
/// Returns [`Error::Git`] when git can't read the repository, and [`Error::GitNotStarted`] when
/// git can't start.
pub fn is_empty(folder: &Path) -> anyhow::Result<bool> {
    let first = ["--git-dir=.git", "for-each-ref", "--count=1"];
    Ok(git(folder, &first, None)?.is_empty())
}

/// What keeps git from signing in at `address`, as settings and as variables: no credential
/// helper, no prompt, no header the engineer's config adds, and no rewrite of the address.
fn signed_out(address: &str) -> ([String; 3], [(&'static str, &'static str); 3]) {
    let protocol = if address.starts_with("https://") {
        "https"
    } else {
        "file"
    };
    let settings = [
        "credential.helper=".to_string(),
        format!("http.{address}.extraHeader="),
        // The longest match wins, so the engineer's own rewrite to SSH leaves this one alone.
        format!("url.{address}.insteadOf={address}"),
    ];
    let variables = [
        ("GIT_ALLOW_PROTOCOL", protocol),
        ("GIT_TERMINAL_PROMPT", "0"),
        ("GIT_ASKPASS", ""),
    ];
    (settings, variables)
}

/// Fetches each of `refs`, a ref at `address` and the ref under `refs/heelr/` it goes to, into
/// the repository `folder` is in, without signing in.
///
/// # Errors
///
/// Returns [`Error::Git`] when `git fetch` fails, as it does without a network, and
/// [`Error::GitNotStarted`] when git can't start.
pub fn fetch(folder: &Path, address: &str, refs: &[(String, String)]) -> anyhow::Result<()> {
    let (settings, variables) = signed_out(address);
    let no_hooks = no_hooks(folder);
    let refs: Vec<String> = refs
        .iter()
        .map(|(from, to)| format!("+{from}:{to}"))
        .collect();
    let mut args = vec!["-c", &no_hooks];
    args.extend(settings.iter().flat_map(|setting| ["-c", setting]));
    args.extend([
        "fetch",
        "--quiet",
        "--no-tags",
        "--no-prune",
        "--no-recurse-submodules",
        "--no-write-fetch-head",
        "--",
        address,
    ]);
    args.extend(refs.iter().map(String::as_str));
    run_with(folder, &args, &variables).map(drop)
}

/// Makes a detached worktree of `commit` at `path` for the repository `folder` is in, or moves
/// the one that's there to `commit`. A folder there that isn't its worktree is replaced.
///
/// # Errors
///
/// Returns [`Error::State`] when a folder can't be replaced, [`Error::Git`] when git can't make or
/// move the worktree, and [`Error::GitNotStarted`] when git can't start.
pub fn check_out(folder: &Path, path: &Path, commit: &str) -> anyhow::Result<()> {
    let hooks = no_hooks(folder);
    let quiet = ["-c", &hooks, "-c", "core.fsmonitor=false"];
    // Git LFS would download files from an address the repository names, as the engineer.
    let no_download = [("GIT_LFS_SKIP_SMUDGE", "1")];
    if path.exists() {
        if common_dir(path) == common_dir(folder) {
            let args = [&quiet[..], &["checkout", "--quiet", "--detach", commit]].concat();
            return run_with(path, &args, &no_download).map(drop);
        }
        // Its clone was deleted, or a command was stopped while git made it.
        fs::remove_dir_all(path).map_err(|source| Error::State {
            path: path.to_path_buf(),
            source,
        })?;
    }
    let at = path.to_string_lossy();
    // With `--force`, a folder someone deleted can be made again while git still lists it.
    let add = [
        "worktree", "add", "--quiet", "--force", "--detach", &at, commit,
    ];
    run_with(folder, &[&quiet[..], &add].concat(), &no_download).map(drop)
}

/// Takes a pull request out of the repository at `folder`: the listing of its worktree at
/// `path`, whose folder is gone, and each ref under `refs`, which ends in `/`. It does nothing
/// when `folder` holds no repository of its own, because git would then find one around it.
///
/// # Errors
///
/// Returns [`Error::Git`] when git refuses, and [`Error::GitNotStarted`] when git can't start.
pub fn forget(folder: &Path, path: &Path, refs: &str) -> anyhow::Result<()> {
    let real = |path: &Path| path.canonicalize().ok();
    let own = real(folder).map(|folder| folder.join(".git"));
    if own.is_none() || common_dir(folder).and_then(|found| real(&found)) != own {
        return Ok(());
    }
    if listed_at(folder, path)? {
        let at = path.to_string_lossy();
        git(folder, &["worktree", "remove", "--force", &at], None)?;
    }
    let hooks = no_hooks(folder);
    let found = git(folder, &["for-each-ref", "--format=%(refname)", refs], None)?;
    for reference in found.lines() {
        git(folder, &["-c", &hooks, "update-ref", "-d", reference], None)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::fixture::{commit_file, repository, run};
    use super::*;

    const ADDRESS: &str = "https://github.com/contoso/site.git";

    /// What git's configuration gives for `key`, with `settings` and the repository's alone. It
    /// reads neither the machine's configuration nor any stored credential.
    fn configured(folder: &Path, settings: &[String], key: &[&str]) -> String {
        let mut args: Vec<&str> = settings.iter().flat_map(|it| ["-c", it]).collect();
        args.push("config");
        args.extend(key);
        let nothing = folder.join("no-config");
        let only = [
            ("GIT_CONFIG_GLOBAL", nothing.to_str().unwrap()),
            ("GIT_CONFIG_NOSYSTEM", "1"),
        ];
        run_with(folder, &args, &only)
            .unwrap()
            .trim_end()
            .to_string()
    }

    #[test]
    fn signed_out_clears_each_helper_and_header_the_configuration_gives() {
        let clone = repository();
        let folder = clone.path();
        run(folder, &["config", "credential.helper", "store"]);
        run(
            folder,
            &["config", "http.https://github.com/.extraHeader", "X-Ada: 1"],
        );
        let (settings, variables) = signed_out(ADDRESS);
        // An empty value clears the list before it, so the last one has to be empty.
        let helper = ["--get", "credential.helper"];
        let header = ["--get-urlmatch", "http.extraHeader", ADDRESS];

        assert_eq!(configured(folder, &[], &helper), "store");
        assert_eq!(configured(folder, &settings, &helper), "");
        assert_eq!(configured(folder, &[], &header), "X-Ada: 1");
        assert_eq!(configured(folder, &settings, &header), "");
        let expected = [
            ("GIT_ALLOW_PROTOCOL", "https"),
            ("GIT_TERMINAL_PROMPT", "0"),
            ("GIT_ASKPASS", ""),
        ];
        assert_eq!(variables, expected);
    }

    #[test]
    fn fetch_leaves_submodules_and_tags_where_they_are() {
        let (site, part) = (repository(), repository());
        let local = ["-c", "protocol.file.allow=always"];
        let (site_at, part_at) = (site.path().to_str().unwrap(), part.path().to_str().unwrap());
        let add = ["submodule", "--quiet", "add", part_at, "part"];
        run(site.path(), &[&local[..], &add].concat());
        run(site.path(), &["commit", "--quiet", "--message", "part"]);
        let clone = tempfile::TempDir::new().unwrap();
        let whole = ["clone", "--quiet", "--recurse-submodules", site_at, "."];
        run(clone.path(), &[&local[..], &whole].concat());
        run(clone.path(), &["config", "fetch.recurseSubmodules", "true"]);
        let later = commit_file(part.path(), "later.txt", "later\n");
        commit_file(site.path(), "new.txt", "new\n");
        run(site.path(), &["tag", "v1"]);

        let refs = [(
            "refs/heads/main".to_string(),
            "refs/heelr/x/head".to_string(),
        )];
        fetch(clone.path(), site_at, &refs).unwrap();

        let part = clone.path().join("part");
        assert!(
            super::super::commit(clone.path(), "refs/heelr/x/head")
                .unwrap()
                .is_some()
        );
        assert_eq!(super::super::commit(&part, &later).unwrap(), None);
        assert_eq!(run(clone.path(), &["tag"]), "");
    }

    #[test]
    fn make_gives_a_repository_of_its_own_inside_another_and_keeps_one_that_is_there() {
        let outer = repository();
        let folder = outer.path().join("repos").join("clone");

        make(&folder).unwrap();
        let head = commit_file(&folder, "one.txt", "one\n");
        make(&folder).unwrap();

        let own = folder.canonicalize().unwrap().join(".git");
        assert_eq!(common_dir(&folder).unwrap().canonicalize().unwrap(), own);
        assert_eq!(super::super::head(&folder).unwrap(), Some(head));
    }

    #[test]
    fn forget_touches_no_repository_around_a_folder_that_has_none() {
        let outer = repository();
        let folder = outer.path().join("clone");
        fs::create_dir(&folder).unwrap();
        let reference = "refs/heelr/x/head";
        run(outer.path(), &["update-ref", reference, "HEAD"]);

        forget(&folder, &folder.join("gone"), "refs/heelr/x/").unwrap();

        assert!(
            super::super::commit(outer.path(), reference)
                .unwrap()
                .is_some()
        );
    }

    #[test]
    fn check_out_has_git_lfs_download_nothing() {
        let clone = repository();
        let folder = clone.path();
        // Git LFS reads this variable in its own filter, which this one stands in for. The name is
        // its own too, because a machine's `filter.lfs.process` would run before this.
        let smudge = "echo skip=$GIT_LFS_SKIP_SMUDGE; cat >/dev/null";
        run(folder, &["config", "filter.stand-in.smudge", smudge]);
        commit_file(folder, ".gitattributes", "*.bin filter=stand-in\n");
        let first = commit_file(folder, "a.bin", "pointer\n");
        let second = commit_file(folder, "b.bin", "pointer\n");
        let path = folder.join("checkout");
        let read = |name: &str| fs::read_to_string(path.join(name)).unwrap();

        check_out(folder, &path, &first).unwrap();
        let made = read("a.bin");
        check_out(folder, &path, &second).unwrap();

        assert_eq!(made.trim_end(), "skip=1");
        assert_eq!(read("b.bin").trim_end(), "skip=1");
    }
}
