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

/// Fetches each of `refs`, a ref at `address` and the ref under `refs/heelr/` it goes to, into
/// the repository `folder` is in. It signs in nowhere, so only what's public can be fetched.
///
/// # Errors
///
/// Returns [`crate::error::Error::Git`] when `git fetch` fails, as it does without a network, and
/// [`crate::error::Error::GitNotStarted`] when git can't start.
pub fn fetch(folder: &Path, address: &str, refs: &[(String, String)]) -> anyhow::Result<()> {
    // The longest match wins, so the engineer's own rewrite to SSH leaves this address alone.
    let as_given = format!("url.{address}.insteadOf={address}");
    let no_header = format!("http.{address}.extraHeader=");
    let no_hooks = no_hooks(folder);
    let mut args = Vec::new();
    let settings = [
        no_hooks.as_str(),
        "credential.helper=",
        &no_header,
        &as_given,
    ];
    for setting in settings {
        args.extend(["-c", setting]);
    }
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
    let refs: Vec<String> = refs
        .iter()
        .map(|(from, to)| format!("+{from}:{to}"))
        .collect();
    args.extend(refs.iter().map(String::as_str));
    let protocol = if address.starts_with("https://") {
        "https"
    } else {
        "file"
    };
    let variables = [
        ("GIT_ALLOW_PROTOCOL", protocol),
        ("GIT_TERMINAL_PROMPT", "0"),
        ("GIT_ASKPASS", ""),
    ];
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
