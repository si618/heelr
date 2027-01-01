//! The commits a branch holds, and what their authors said of them.

use std::collections::BTreeMap;
use std::path::Path;

use super::{NO_REPLACE, git, git_fed, try_git};
#[cfg(doc)]
use crate::error::Error;

/// The commits on the first-parent line of `head` that none of `held` holds, newest first, so a
/// merge is one commit. One of `held` that git no longer has leaves nothing out.
///
/// # Errors
///
/// Returns [`Error::Git`] when git can't read `head`, and [`Error::GitNotStarted`] when git can't
/// start.
pub(crate) fn past(root: &Path, head: &str, held: &[&str]) -> anyhow::Result<Vec<String>> {
    let mut args = vec!["rev-list", "--first-parent", "--ignore-missing", head];
    args.push("--not");
    args.extend(held);
    let printed = git(root, &args, None)?;
    Ok(printed.lines().map(str::to_string).collect())
}

/// Whether two commits hold the same files.
///
/// # Errors
///
/// Returns [`Error::GitNotStarted`] when git can't start.
pub(crate) fn hold_the_same(root: &Path, one: &str, other: &str) -> anyhow::Result<bool> {
    let trees = [one, other].map(|commit| format!("{commit}^{{tree}}"));
    let printed = try_git(root, &["rev-parse", &trees[0], &trees[1]])?.unwrap_or_default();
    let mut lines = printed.lines();
    Ok(lines.next() == lines.next())
}

/// The message of each of the commits `ids` by its id, from one process. One that git no longer
/// has is left out.
///
/// # Errors
///
/// Returns [`Error::Git`] when `git log` fails, and [`Error::GitNotStarted`] when git can't start.
pub(crate) fn messages(root: &Path, ids: &[&str]) -> anyhow::Result<BTreeMap<String, String>> {
    // With no commit named, `git log` would start at `HEAD`.
    if ids.is_empty() {
        return Ok(BTreeMap::new());
    }
    let args = [
        NO_REPLACE,
        "log",
        "--no-walk=unsorted",
        "--ignore-missing",
        "--stdin",
        "-z",
        "--no-show-signature",
        "--encoding=UTF-8",
        "--format=%H%n%B",
    ];
    let printed = git_fed(root, &args, None, ids.join("\n").as_bytes())?;
    Ok(printed
        .split('\0')
        .filter_map(|commit| commit.split_once('\n'))
        .map(|(id, message)| (id.to_string(), message.trim_end().to_string()))
        .collect())
}
