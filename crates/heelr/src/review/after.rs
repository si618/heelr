//! What came after a review's latest round, which no reviewer has read: the work that differs, and
//! what the worker says it fixed. The next delivery opens a round that reads both.

use std::path::Path;

use serde::Serialize;

use super::{Round, worktree_name};
use crate::findings::joined;
use crate::git;
use crate::state::Space;
use crate::threads::{self, Group, Thread};

/// What came after round `round`, the review's latest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "AfterRound"))]
pub struct After {
    pub round: u32,
    /// What came after in words, such as `2 commits and uncommitted changes`. It's `no change` when
    /// only `fixed` did, and `work git can't read` when git couldn't compare the work.
    pub work: String,
    /// The threads the worker says it fixed since, by id.
    pub fixed: Vec<String>,
}

/// What came after `round`, the latest of the review with `threads`. None when nothing did, and
/// for a pull request, whose worktree holds its base branch.
///
/// # Errors
///
/// Returns [`crate::error::Error::State`] when the review's state can't be read. A failure of git
/// is in [`After::work`], because the round is there to read without it.
pub(crate) fn of(
    space: &Space,
    round: &Round,
    threads: &[Thread],
) -> anyhow::Result<Option<After>> {
    if !round.change().freezes_files() {
        return Ok(None);
    }
    let worktree = worktree_name(&round.root);
    let included = round.includes(space, &worktree)?;
    let work = work_since(round, &space.compare(), &included)
        .unwrap_or_else(|_| Some("work git can't read".to_string()));
    let fixed = fixed_since(round, threads).map(|thread| thread.id.clone());
    let fixed: Vec<String> = fixed.collect();
    Ok((work.is_some() || !fixed.is_empty()).then_some(After {
        round: round.n,
        work: work.unwrap_or_else(|| "no change".to_string()),
        fixed,
    }))
}

/// Whether the work at the round's worktree differs from what `round` froze, which is what opens
/// the next one.
pub(crate) fn is_live_changed(space: &Space, round: &Round) -> anyhow::Result<bool> {
    let included = round.includes(space, &worktree_name(&round.root))?;
    let live = git::quick_tree(&round.root, &space.compare(), &included)?;
    let index = Some(live.index.as_path());
    Ok(!git::paths_changed(&round.root, &round.snapshot, &live.id, index)?.is_empty())
}

/// The ones of `threads` that the worker says it fixed since `round`, asked to or not.
pub(crate) fn fixed_since<'a>(
    round: &Round,
    threads: &'a [Thread],
) -> impl Iterator<Item = &'a Thread> {
    let at = round.at;
    threads
        .iter()
        .filter(|thread| thread.state == threads::FIXED || thread.group == Group::Marked)
        .filter(move |thread| thread.fixed_at.is_some_and(|fixed| fixed > at))
}

/// The work that differs from what `round` froze, in words. None when the next delivery would
/// open no round. `parent` is where [`git::quick_tree`] makes its folder.
fn work_since(round: &Round, parent: &Path, included: &[String]) -> anyhow::Result<Option<String>> {
    let root = &round.root;
    let live = git::quick_tree(root, parent, included)?;
    let (now, index) = (&live.id, Some(live.index.as_path()));
    let unread = git::paths_changed(root, &round.snapshot, now, index)?;
    if unread.is_empty() {
        return Ok(None);
    }
    let head = git::head(root)?;
    let head = head.as_deref().unwrap_or(git::EMPTY_TREE);
    let read = round.head.as_deref().unwrap_or(git::EMPTY_TREE);
    let commits = git::commits_since(root, round.head.as_deref())?;
    let uncommitted = git::paths_changed(root, head, now, index)?;
    // A branch that moved back drops commits the round read, so its own commits start where the
    // two part.
    let parted = git::merge_bases(root, read, head)?;
    let parted = parted.first().map_or(git::EMPTY_TREE, String::as_str);
    let committed = git::paths_changed(root, parted, head, None)?;
    // A new file that moved is still there, under a name git pairs with the old one.
    let moved: Vec<String> = git::changes_of(root, &round.snapshot, now, &[], index)?
        .into_iter()
        .filter_map(|file| file.old_path)
        .collect();
    let is_undone = |path: &String| {
        !uncommitted.contains(path) && !committed.contains(path) && !moved.contains(path)
    };

    let mut work = match commits {
        0 => Vec::new(),
        1 => vec!["1 commit".to_string()],
        commits => vec![format!("{commits} commits")],
    };
    if !unread.is_disjoint(&uncommitted) {
        work.push("uncommitted changes".to_string());
    }
    if unread.iter().any(is_undone) {
        work.push("undone work".to_string());
    }
    Ok(Some(joined(&work)))
}

impl After {
    /// One line for a person, such as `since round 6: 2 commits, and the worker says it fixed F5`.
    pub(crate) fn to_line(&self) -> String {
        let fixed = if self.fixed.is_empty() {
            String::new()
        } else {
            format!(", and the worker says it fixed {}", joined(&self.fixed))
        };
        format!("since round {}: {}{fixed}", self.round, self.work)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::findings::{Proposal, Severity};
    use crate::git::fixture::{commit_file, run};
    use crate::review::{Review, show};
    use crate::threads::fixture::{found, log, reply};

    fn shown(space: &crate::state::Space, repo: &tempfile::TempDir) -> Review {
        show(space, "sp1", repo.path()).unwrap()
    }

    #[test]
    fn show_says_which_commits_and_fixes_came_after_the_last_round() {
        let (_state, repo, space) = found(Severity::Must);

        let nothing = shown(&space, &repo).after;
        reply(&space, &repo, "F1", Proposal::Fixed);
        let fixed = shown(&space, &repo).to_text();
        commit_file(repo.path(), "one.txt", "one");
        let one = shown(&space, &repo).to_text();
        commit_file(repo.path(), "two.txt", "two");
        let two = shown(&space, &repo).after;

        assert_eq!(nothing, None);
        assert!(
            fixed.contains("\nsince round 1: no change, and the worker says it fixed F1\n"),
            "{fixed}"
        );
        assert!(
            one.contains("\nsince round 1: 1 commit, and the worker says it fixed F1\n"),
            "{one}"
        );
        assert_eq!(
            two,
            Some(After {
                round: 1,
                work: "2 commits".to_string(),
                fixed: vec!["F1".to_string()]
            })
        );
    }

    #[test]
    fn show_counts_only_what_came_after_the_latest_round() {
        let (_state, repo, space) = found(Severity::Must);
        reply(&space, &repo, "F1", Proposal::Fixed);
        commit_file(repo.path(), "one.txt", "one");
        crate::review::start(&space, "sp1", repo.path(), None, 20).unwrap();

        let opened = shown(&space, &repo).after;
        commit_file(repo.path(), "two.txt", "two");
        let after = shown(&space, &repo).after;

        assert_eq!(opened, None);
        assert_eq!(
            after.map(|after| after.to_line()),
            Some("since round 2: 1 commit".to_string())
        );
    }

    /// What `show` says came after a round that opened once `before` ran, when `then` ran next.
    fn between(before: impl Fn(&Path), then: impl Fn(&Path)) -> Option<String> {
        let (_state, repo, space) = found(Severity::Must);
        before(repo.path());
        crate::review::start(&space, "sp1", repo.path(), None, 20).unwrap();
        then(repo.path());
        shown(&space, &repo).after.map(|after| after.to_line())
    }

    /// What `show` says came after a round that froze `read.txt`, once `then` ran.
    fn since(then: impl Fn(&Path)) -> Option<String> {
        between(|root| write(root, "read.txt", "one", false), then)
    }

    fn write(root: &Path, name: &str, text: &str, commits: bool) {
        std::fs::write(root.join(name), text).unwrap();
        if commits {
            commit_file(root, name, text);
        }
    }

    #[test]
    fn show_says_nothing_came_after_a_commit_of_work_the_round_read() {
        let committed = since(|root| write(root, "read.txt", "one", true));
        let held_back = since(|root| write(root, ".env", "TOKEN=1", false));

        assert_eq!([committed, held_back], [None, None]);
    }

    #[test]
    fn show_says_when_work_came_after_that_nobody_committed() {
        let edited = since(|root| write(root, "read.txt", "two", false));
        let both = since(|root| {
            write(root, "read.txt", "one", true);
            write(root, "new.txt", "new", false);
        });

        let says = ["", "1 commit and "];
        let says = says.map(|says| Some(format!("since round 2: {says}uncommitted changes")));
        assert_eq!([edited, both], says);
    }

    fn remove(root: &Path, name: &str) {
        std::fs::remove_file(root.join(name)).unwrap();
    }

    fn line(work: &str) -> Option<String> {
        Some(format!("since round 2: {work}"))
    }

    #[test]
    fn show_says_when_an_edit_the_round_read_was_discarded() {
        let alone = since(|root| remove(root, "read.txt"));
        let and_edited = since(|root| {
            remove(root, "read.txt");
            write(root, "new.txt", "new", false);
        });
        let and_committed = since(|root| {
            remove(root, "read.txt");
            write(root, "new.txt", "new", true);
        });

        assert_eq!(alone, line("undone work"));
        assert_eq!(and_edited, line("uncommitted changes and undone work"));
        assert_eq!(and_committed, line("1 commit and undone work"));
    }

    #[test]
    fn show_says_when_a_commit_the_round_read_was_dropped() {
        let commits = |root: &Path| write(root, "read.txt", "one", true);
        let back = |root: &Path| {
            run(root, &["reset", "--quiet", "--hard", "HEAD~1"]);
        };
        let moved_back = between(commits, back);
        let then_committed = between(commits, |root| {
            back(root);
            write(root, "new.txt", "new", true);
        });
        // The same work on another parent is a commit of its own.
        let made_again = between(commits, |root| {
            back(root);
            write(root, "new.txt", "new", true);
            write(root, "read.txt", "one", true);
        });
        let removed_by_a_commit = between(commits, |root| {
            run(root, &["rm", "--quiet", "read.txt"]);
            run(root, &["commit", "--quiet", "--message", "remove"]);
        });

        assert_eq!(moved_back, line("undone work"));
        assert_eq!(then_committed, line("1 commit and undone work"));
        assert_eq!(made_again, line("2 commits"));
        assert_eq!(removed_by_a_commit, line("1 commit"));
    }

    #[test]
    fn show_does_not_take_a_renamed_file_for_undone_work() {
        let text = "one\ntwo\nthree\nfour\n";
        let has_old = |root: &Path| write(root, "old.txt", text, true);
        // Git pairs a removed file with a new one like it as a rename.
        let finished = between(
            |root| {
                has_old(root);
                write(root, "new.txt", text, false);
            },
            |root| remove(root, "old.txt"),
        );
        let rewritten = between(has_old, |root| {
            run(root, &["mv", "old.txt", "new.txt"]);
            run(root, &["commit", "--quiet", "--message", "rename"]);
            write(root, "new.txt", "nothing\nlike\nit\n", false);
        });

        assert_eq!(finished, line("uncommitted changes"));
        assert_eq!(rewritten, line("1 commit and uncommitted changes"));
    }

    #[test]
    fn show_does_not_take_a_new_file_that_moved_for_undone_work() {
        let moves = |root: &Path| {
            remove(root, "read.txt");
            write(root, "moved.txt", "one", false);
        };
        let moved = since(moves);
        let committed = since(|root| {
            moves(root);
            write(root, "moved.txt", "one", true);
        });
        let one_of_two = between(
            |root| {
                write(root, "read.txt", "one", false);
                write(root, "gone.txt", "nothing like it", false);
            },
            |root| {
                moves(root);
                remove(root, "gone.txt");
            },
        );

        assert_eq!(moved, line("uncommitted changes"));
        assert_eq!(committed, line("1 commit"));
        assert_eq!(one_of_two, line("uncommitted changes and undone work"));
    }

    #[test]
    fn show_gives_the_round_when_git_cannot_read_the_work() {
        let unreadable = since(|root| {
            // Git refuses to add a file whose line endings it couldn't give back.
            run(root, &["config", "core.autocrlf", "true"]);
            run(root, &["config", "core.safecrlf", "true"]);
            write(root, "new.txt", "one\ntwo\n", false);
        });

        assert_eq!(unreadable, line("work git can't read"));
    }

    #[test]
    fn show_leaves_out_an_answer_about_a_fix_the_latest_round_read() {
        let (_state, repo, space) = found(Severity::Must);
        reply(&space, &repo, "F1", Proposal::Fixed);
        commit_file(repo.path(), "one.txt", "one");
        crate::review::start(&space, "sp1", repo.path(), None, 20).unwrap();
        log(
            &space,
            &repo,
            &[
                r#"{"record":"follow-up","on":"F1","at":21,"body":"why?","asked":true}"#,
                r#"{"record":"reply","on":"F1","at":22,"proposes":"answered","note":"it was wrong"}"#,
            ],
        );

        let after = shown(&space, &repo).after;

        assert_eq!(
            crate::threads::fixture::listed(&space, &repo)[0].state,
            "the worker marked it fixed"
        );
        assert_eq!(after, None);
    }

    #[test]
    fn show_leaves_out_a_finding_the_worker_did_not_fix() {
        let (_state, repo, space) = found(Severity::Must);
        reply(&space, &repo, "F1", Proposal::Wontfix);

        assert_eq!(shown(&space, &repo).after, None);
    }
}
