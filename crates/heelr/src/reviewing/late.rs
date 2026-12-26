//! The findings a verifier confirmed after the engineer approved the round they're on. An
//! approval can come while reviewers still read, and it says nothing of what they find next.

use std::collections::BTreeSet;

use crate::findings::{self, Entry, Judged, Verdict};
use crate::finish;
use crate::fixes;
use crate::review::{self, Round};
use crate::state::Space;

/// What was confirmed after an approval, for the news of the run it approved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Late {
    /// The run last delivered in the review's worktree.
    pub run: String,
    /// What the news says. It names each finding.
    pub detail: String,
}

/// The threads of round `n` that `entries` confirm.
fn confirmed(entries: &[Entry], n: u32) -> impl Iterator<Item = Judged> {
    findings::threads_in(entries, n)
        .into_iter()
        .filter(|thread| thread.verdict == Verdict::Confirmed)
}

/// The findings of round `n` that `entries` confirm and that weren't confirmed yet when the
/// engineer sent submission `id`, which approved the round.
pub(crate) fn confirmed_since(entries: &[Entry], n: u32, id: &str) -> Vec<String> {
    let before: Vec<Entry> = entries
        .iter()
        .take_while(|entry| !matches!(entry, Entry::Submission(sent) if sent.id == id))
        .cloned()
        .collect();
    let known: BTreeSet<String> = confirmed(&before, n)
        .flat_map(|thread| thread.ids().cloned().collect::<Vec<_>>())
        .collect();
    confirmed(entries, n)
        .filter(|thread| !thread.is_in(&known))
        .map(|thread| thread.finding.id)
        .collect()
}

/// What was confirmed on the latest round of the review of `worktree` since the engineer
/// approved it. `None` when they haven't, or nothing was, and when no run was delivered in
/// the worktree.
///
/// # Errors
///
/// Returns [`crate::error::Error::State`] when a log of the review or the space can't be read.
pub(super) fn late(space: &Space, worktree: &str) -> anyhow::Result<Option<Late>> {
    let rounds: Vec<Round> = space.review(worktree).read()?.records;
    let Some(round) = rounds.last() else {
        return Ok(None);
    };
    let entries = findings::entries(space, worktree)?;
    let Some(id) = finish::approved(&entries, round.n) else {
        return Ok(None);
    };
    let since = confirmed_since(&entries, round.n, id);
    if since.is_empty() {
        return Ok(None);
    }
    let run = fixes::last_delivered(space, &round.root)?;
    Ok(run.map(|run| Late {
        run,
        detail: format!(
            "{} {} confirmed after the engineer approved round {} of its review, in submission {id}: `heelr review show` says what",
            findings::joined(&since),
            if since.len() == 1 { "was" } else { "were" },
            round.n
        ),
    }))
}

/// What [`late`] gives for each review of `space`, for a watcher that starts.
pub(crate) fn late_in(space: &Space) -> anyhow::Result<Vec<Late>> {
    let mut found = Vec::new();
    for (worktree, _) in review::all(space)? {
        found.extend(late(space, &worktree)?);
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::super::fixture::*;
    use super::*;
    use crate::findings::Reviewer;
    use crate::reviewer::fixture::{a_finding, name_of, reviewed};
    use crate::submit::fixture::approve;

    /// Round 1 with F1 confirmed and F2 not yet, which the engineer then approved.
    fn approved_with_one_not_judged() -> (tempfile::TempDir, tempfile::TempDir, Space) {
        let (state, repo, space) = confirmed_round();
        findings::record(&space, repo.path(), None, on_line(1), 5).unwrap();
        approve(&with_worker(), &space, repo.path(), 6).unwrap();
        (state, repo, space)
    }

    fn confirmed_round() -> (tempfile::TempDir, tempfile::TempDir, Space) {
        super::super::fixture::confirmed()
    }

    #[test]
    fn late_names_only_what_was_confirmed_after_the_approval() {
        let (_state, repo, space) = approved_with_one_not_judged();

        let before = late(&space, &name_of(&repo)).unwrap();
        findings::fixture::vote(&space, repo.path(), "F2", true, "traced it", false, 7).unwrap();
        let after = late(&space, &name_of(&repo)).unwrap();

        assert_eq!(before, None, "F1 was confirmed when the engineer approved");
        assert_eq!(
            after,
            Some(Late {
                run: "fix-anchors".to_string(),
                detail: "F2 was confirmed after the engineer approved round 1 of its review, in submission S1: `heelr review show` says what".to_string(),
            })
        );
    }

    #[test]
    fn late_is_none_for_a_defect_confirmed_before_the_approval_under_another_id() {
        let (_state, repo, space) = confirmed_round();
        findings::fixture::record_graver(&space, &repo, 5);
        approve(&with_worker(), &space, repo.path(), 6).unwrap();

        findings::fixture::vote_same(&space, &repo, "F2", "F1", true);

        assert_eq!(late(&space, &name_of(&repo)).unwrap(), None);
    }

    #[test]
    fn late_is_none_for_a_finding_a_verifier_rejected_after_the_approval() {
        let (_state, repo, space) = approved_with_one_not_judged();

        findings::fixture::vote(&space, repo.path(), "F2", false, "it can't", false, 7).unwrap();

        assert_eq!(late(&space, &name_of(&repo)).unwrap(), None);
    }

    #[test]
    fn late_is_none_for_a_round_nobody_approved() {
        let (_state, repo, space) = reviewed();
        deliver(&space, Some(repo.path()));
        findings::record(&space, repo.path(), None, a_finding(), 2).unwrap();
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 3).unwrap();
        findings::fixture::vote(&space, repo.path(), "F1", true, "traced it", false, 4).unwrap();

        assert_eq!(late(&space, &name_of(&repo)).unwrap(), None);
    }
}
