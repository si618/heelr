//! What a review owes when a watcher starts. The watcher that ended kept it in memory, so
//! the review's own files say it again: the reviewers its latest round lists and the briefs
//! that say which started, a hand-back a worker hasn't taken, and the rounds that hold each
//! delivery. Trying the review again reads them all, so a review whose run still waits on
//! it is owed, and a delivery that no round holds yet is owed with it.

use super::Owed;
use super::delivery::reviewed_in;
use crate::error::Error;
use crate::review::Round;
use crate::run::latest_progress;
use crate::state::Space;

/// What the review of `run` owes, for a run whose last news says its review started.
/// `None` when the run's delivery gets no review.
pub fn owed_at_start(space: &Space, run: &str) -> Result<Option<Owed>, Error> {
    let Ok((folder, worktree)) = reviewed_in(space, run)? else {
        return Ok(None);
    };
    let delivered_at = latest_progress(space)?
        .remove(run)
        .map_or(0, |progress| progress.at);
    let rounds: Vec<Round> = space.review(&worktree).read()?.records;
    let held = rounds.last().is_some_and(|round| round.at >= delivered_at);
    Ok(Some(Owed {
        worktree,
        delivered: (!held).then_some(folder),
    }))
}

#[cfg(test)]
mod tests {
    use super::super::fixture::*;
    use super::super::{of_run, retry};
    use super::*;
    use crate::reviewer::fixture::name_of;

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
