//! What came after a review's latest round, which no reviewer has read: the commits, and what
//! the worker says it fixed. The next delivery opens a round that reads both.

use serde::Serialize;

use super::Round;
use crate::findings::joined;
use crate::git;
use crate::threads::{self, Thread};

/// What came after round `round`, the review's latest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "AfterRound"))]
pub struct After {
    pub round: u32,
    pub commits: u32,
    /// The threads the worker says it fixed since, by id.
    pub fixed: Vec<String>,
}

/// What came after `round`, the latest of the review with `threads`. None when nothing did, and
/// for a pull request, whose worktree holds its base branch.
///
/// # Errors
///
/// Returns [`crate::error::Error::Git`] when git can't count the commits.
pub(crate) fn of(round: &Round, threads: &[Thread]) -> anyhow::Result<Option<After>> {
    if !round.change().freezes_files() {
        return Ok(None);
    }
    let commits = git::commits_since(&round.root, round.head.as_deref())?;
    let fixed: Vec<String> = threads
        .iter()
        .filter(|thread| thread.state == threads::FIXED)
        .filter(|thread| thread.fixed_at.is_some_and(|at| at > round.at))
        .map(|thread| thread.id.clone())
        .collect();
    Ok((commits > 0 || !fixed.is_empty()).then_some(After {
        round: round.n,
        commits,
        fixed,
    }))
}

impl After {
    /// One line for a person, such as `since round 6: 2 commits, and the worker says it fixed F5`.
    pub(crate) fn to_line(&self) -> String {
        let commits = match self.commits {
            0 => "no commit".to_string(),
            1 => "1 commit".to_string(),
            commits => format!("{commits} commits"),
        };
        let fixed = if self.fixed.is_empty() {
            String::new()
        } else {
            format!(", and the worker says it fixed {}", joined(&self.fixed))
        };
        format!("since round {}: {commits}{fixed}", self.round)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::findings::{Proposal, Severity};
    use crate::git::fixture::commit_file;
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
            fixed.contains("\nsince round 1: no commit, and the worker says it fixed F1\n"),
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
                commits: 2,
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
            threads::FIXED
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
