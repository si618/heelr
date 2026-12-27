//! What a review owes when a watcher starts. The watcher that ended kept it in memory, so
//! the review's own files say it again: the reviewers its latest round lists and the briefs
//! that say which started, a hand-back a worker hasn't taken, and the rounds that hold each
//! delivery. Trying the review again reads them all, so a review whose run still waits on
//! it is owed, and a delivery that no round holds yet is owed with it.

use super::delivery::{gets_none, not_started, reviewed_in};
use super::{Owed, Said};
#[cfg(doc)]
use crate::error::Error;
use crate::review::Round;
use crate::run::last_delivery;
use crate::state::Space;

/// What the review of `run` owes, for a run whose last news says its review started.
/// `None` when the run's delivery gets no review.
///
/// # Errors
///
/// Returns [`Error::State`] when the space's progress, news, or review logs can't be read. Passes
/// on the error `git` reports for the delivery's folder, and [`Error::Checks`] when the base's
/// `.heelr.json` can't be read.
pub fn owed_at_start(space: &Space, run: &str) -> anyhow::Result<Option<Owed>> {
    let Ok((folder, worktree)) = reviewed_in(space, run)? else {
        return Ok(None);
    };
    let delivered_at = last_delivery(space, run)?.map_or(0, |progress| progress.at);
    let rounds: Vec<Round> = space.review(&worktree).read()?.records;
    let held = rounds.last().is_some_and(|round| round.at >= delivered_at);
    Ok(Some(Owed {
        worktree,
        delivered: (!held).then_some(folder),
    }))
}

/// What a watcher that starts does about the review of `run`, whose last news says that it
/// started or couldn't: it's owed, or it has ended when the delivery gets no review now. A
/// run with no delivery that stands has its findings to fix, so it's left alone.
pub fn at_start(space: &Space, run: &str) -> Said {
    let read = || {
        let owed = owed_at_start(space, run)?;
        if owed.is_some() || last_delivery(space, run)?.is_none() {
            return Ok(Said {
                owed,
                ..Said::default()
            });
        }
        Ok(match reviewed_in(space, run)? {
            Err(why) => gets_none(run, &why),
            Ok(_) => Said::default(),
        })
    };
    read().unwrap_or_else(|error: anyhow::Error| not_started(run, &error))
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::super::fixture::*;
    use super::super::{of_run, retry};
    use super::*;
    use crate::git::fixture::repository;
    use crate::reviewer::fixture::name_of;
    use crate::run::Progress;

    #[test]
    fn owed_at_start_owes_a_delivery_that_no_round_holds() {
        let (_state, repo, space) = delivered();

        let owed = owed_at_start(&space, "fix-anchors").unwrap();

        assert_eq!(
            owed,
            Some(Owed {
                worktree: name_of(&repo),
                delivered: Some(repo.path().to_path_buf()),
            })
        );
    }

    #[test]
    fn owed_at_start_reads_the_delivery_that_a_status_follows_when_the_work_is_unchanged() {
        let (state, repo) = (TempDir::new().unwrap(), repository());
        let space = Space::own(state.path(), "sp1").unwrap();
        next_round(&space, &repo, 3);
        let delivery = Progress {
            run: "fix-anchors".to_string(),
            at: 2,
            text: "ready".to_string(),
            done: Some(100),
            ready: true,
            starts: false,
            folder: Some(repo.path().to_path_buf()),
            tree: crate::run::work_tree(&space, repo.path()),
            began: None,
        };
        let status = Progress {
            at: 4,
            text: "Delivered: checks pass".to_string(),
            ready: false,
            starts: false,
            folder: None,
            tree: None,
            ..delivery.clone()
        };
        space.progress().append(&delivery).unwrap();
        space.progress().append(&status).unwrap();

        let owed = owed_at_start(&space, "fix-anchors").unwrap();

        assert_eq!(
            owed,
            Some(owed_of(&repo)),
            "the round at 3 holds the delivery at 2, and a status at 4 isn't one"
        );
    }

    #[test]
    fn owed_at_start_owes_no_delivery_that_a_round_holds() {
        let (_state, repo, space) = delivered();
        of_run(&watcher(), &space, "sp1", "fix-anchors", 5);

        let owed = owed_at_start(&space, "fix-anchors").unwrap();

        assert_eq!(owed, Some(owed_of(&repo)));
    }

    #[test]
    fn owed_at_start_is_nothing_for_a_delivery_that_gets_no_review() {
        let (_state, _repo, space) = delivered();
        deliver(&space, None);

        let owed = owed_at_start(&space, "fix-anchors").unwrap();

        assert_eq!(owed, None);
    }

    #[test]
    fn owed_at_start_then_retry_starts_the_reviewers_that_did_not_start() {
        let (_state, _repo, space) = delivered();
        let refusing = watcher();
        refusing.refuse_start.set(true);
        of_run(&refusing, &space, "sp1", "fix-anchors", 5);
        let hc = watcher();

        let owed = owed_at_start(&space, "fix-anchors").unwrap().unwrap();
        retry(&hc, &space, "sp1", &owed, 6);

        assert_eq!(
            agents_of(&hc.launched.borrow()),
            ["security", "adversary", "standards"]
        );
    }
}
