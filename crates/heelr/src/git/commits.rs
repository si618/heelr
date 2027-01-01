//! The commits a branch holds, and what their authors said of them.

use std::collections::BTreeMap;
use std::io::{self, BufRead, Read as _};
use std::mem;
use std::path::Path;

use super::{NO_REPLACE, git, git_read, try_git};

/// The commits on the first-parent line of `head` that none of `held` holds, newest first, so a
/// merge is one commit. One of `held` that git no longer has leaves nothing out.
pub(crate) fn past(root: &Path, head: &str, held: &[&str]) -> anyhow::Result<Vec<String>> {
    let mut args = vec!["rev-list", "--first-parent", "--ignore-missing", head];
    args.push("--not");
    args.extend(held);
    let printed = git(root, &args, None)?;
    Ok(printed.lines().map(str::to_string).collect())
}

/// Whether two commits hold the same files.
pub(crate) fn hold_the_same(root: &Path, one: &str, other: &str) -> anyhow::Result<bool> {
    let trees = [one, other].map(|commit| format!("{commit}^{{tree}}"));
    let printed = try_git(root, &["rev-parse", &trees[0], &trees[1]])?.unwrap_or_default();
    let mut lines = printed.lines();
    Ok(lines.next() == lines.next())
}

/// The start of the message of each of the commits `ids` by its id, as [`start_of`] gives it. One
/// that git no longer has is left out. Windows has room for about 400 in one command.
pub(crate) fn messages(
    root: &Path,
    ids: &[&str],
    most: usize,
) -> anyhow::Result<BTreeMap<String, String>> {
    // With no commit named, `git log` would start at `HEAD`.
    if ids.is_empty() {
        return Ok(BTreeMap::new());
    }
    let mut args = vec![
        NO_REPLACE,
        "log",
        "--no-walk=unsorted",
        "--ignore-missing",
        "-z",
        "--no-show-signature",
        "--encoding=UTF-8",
        "--format=%H%n%B",
    ];
    args.extend(ids);
    args.push("--");
    git_read(root, &args, |mut printed| {
        let (mut messages, mut id) = (BTreeMap::new(), String::new());
        while printed.read_line(&mut id)? > 0 {
            let message = start_of(&mut printed, most)?;
            messages.insert(mem::take(&mut id).trim_end().to_string(), message);
        }
        Ok(messages)
    })
}

/// Reads a message up to its NUL, and keeps `most` characters. One more, the next that isn't
/// white space, says that it goes on.
fn start_of(printed: &mut impl BufRead, most: usize) -> io::Result<String> {
    let (mut start, mut bytes) = (String::new(), Vec::new());
    loop {
        let read = printed.take(most as u64).read_until(0, &mut bytes)?;
        let ended = read == 0 || bytes.pop_if(|last| *last == 0).is_some();
        // A piece can end inside a character, whose bytes wait for the next piece.
        let last = bytes
            .utf8_chunks()
            .last()
            .map_or(&b""[..], |it| it.invalid());
        let waits = !ended && str::from_utf8(last).is_err_and(|it| it.error_len().is_none());
        let rest = bytes.split_off(bytes.len() - if waits { last.len() } else { 0 });
        start.push_str(&String::from_utf8_lossy(&bytes));
        bytes = rest;
        if let Some((at, _)) = start.char_indices().nth(most) {
            let past = start.split_off(at);
            start.extend(past.trim_start().chars().next());
        }
        if ended {
            return Ok(start.trim_end().to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::git::fixture::{commit_file, repository, run};

    #[test]
    fn start_of_keeps_one_character_past_the_most_unless_only_white_space_is() {
        let mut printed = &b"ab\n\n\n\n\n\n\0abcd      \xe3\x80\x80\0abcd      efg\0\
            a\xc3\xa9\xc3\xa9\xe6\xbc\xa2\xe6\xbc\xa2\xe6\xbc\xa2\0a\xff\xe6\xbc\0\0end"[..];

        let starts = [(); 7].map(|()| start_of(&mut printed, 4).unwrap());

        let whole = "ab|abcd|abcde|aéé漢漢|a\u{fffd}\u{fffd}||end";
        assert_eq!(starts.join("|"), whole);
    }

    #[test]
    fn messages_passes_over_the_rest_of_one_that_a_pipe_has_no_room_for() {
        let repo = repository();
        fs::write(repo.path().join("long"), "é".repeat(200_000)).unwrap();
        run(repo.path(), &["commit", "--allow-empty", "--file=long"]);
        let long = crate::git::head(repo.path()).unwrap().unwrap();
        let next = commit_file(repo.path(), "b", "b");

        let read = messages(repo.path(), &[&long, &next], 2).unwrap();

        assert_eq!((&*read[&long], &*read[&next]), ("ééé", "b"));
    }

    #[test]
    fn git_read_ends_a_git_whose_output_it_leaves() {
        let repo = repository();
        commit_file(repo.path(), "a.txt", &"a\n".repeat(200_000));

        let left = git_read(repo.path(), &["show", "HEAD"], |_| Ok(()));

        assert!(left.is_err());
    }
}
