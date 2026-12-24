//! The git calls that read a pull request, whose text is a stranger's: finding the clone,
//! fetching its commits, and a checkout of its base. None runs a hook.

use std::path::Path;

use super::{git, no_hooks, run_with, try_git};

/// The address of each remote of the repository `folder` is in, as git would use it.
///
/// # Errors
///
/// Returns [`crate::error::Error::GitNotStarted`] when git can't start.
pub fn remotes(folder: &Path) -> anyhow::Result<Vec<String>> {
    let printed = try_git(folder, &["remote", "--verbose"])?.unwrap_or_default();
    let address = |line: &str| Some(line.split_once('\t')?.1.split(' ').next()?.to_string());
    Ok(printed.lines().filter_map(address).collect())
}

/// Whether the repository `folder` is in holds only the later part of its history.
///
/// # Errors
///
/// Returns [`crate::error::Error::Git`] when git fails, and
/// [`crate::error::Error::GitNotStarted`] when it can't start.
pub fn is_shallow(folder: &Path) -> anyhow::Result<bool> {
    let printed = git(folder, &["rev-parse", "--is-shallow-repository"], None)?;
    Ok(printed.trim() == "true")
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
/// Returns [`crate::error::Error::Git`] when `git fetch` fails, as it does without a network, and
/// [`crate::error::Error::GitNotStarted`] when git can't start.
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
/// the one that's there to `commit`.
///
/// # Errors
///
/// Returns [`crate::error::Error::Git`] when git can't make or move it, and
/// [`crate::error::Error::GitNotStarted`] when git can't start.
pub fn check_out(folder: &Path, path: &Path, commit: &str) -> anyhow::Result<()> {
    let hooks = no_hooks(folder);
    let quiet = ["-c", &hooks, "-c", "core.fsmonitor=false"];
    if path.exists() {
        let args = [&quiet[..], &["checkout", "--quiet", "--detach", commit]].concat();
        return git(path, &args, None).map(drop);
    }
    let at = path.to_string_lossy();
    // With `--force`, a folder someone deleted can be made again while git still lists it.
    let add = [
        "worktree", "add", "--quiet", "--force", "--detach", &at, commit,
    ];
    git(folder, &[&quiet[..], &add].concat(), None).map(drop)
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
}
