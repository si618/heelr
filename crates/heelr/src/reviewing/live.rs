//! A review's agents that have a live terminal, from the terminals' labels. A reviewer that was
//! started and has none ended before it finished.

use std::collections::BTreeMap;

use super::agents::{ReviewRole, named};
use crate::error::Error;
use crate::findings::Reviewer;
use crate::hc::{Hc, SPACE_LABEL, is_not_found};

/// What one of a review's agents works on, as its terminal's labels say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorksOn {
    role: ReviewRole,
    /// The review, by its worktree's name.
    pub(crate) worktree: String,
    /// None for a terminal started before Heelr labelled rounds.
    pub(crate) round: Option<u32>,
}

impl WorksOn {
    pub(crate) fn of(labels: &BTreeMap<String, String>) -> Option<Self> {
        let (role, worktree, round) = named(labels)?;
        Some(Self {
            role,
            worktree: worktree.to_string(),
            round,
        })
    }
}

/// The live agents of one review, or of all a space's reviews.
#[derive(Debug, Default)]
pub struct Live(Vec<WorksOn>);

impl FromIterator<WorksOn> for Live {
    fn from_iter<T: IntoIterator<Item = WorksOn>>(agents: T) -> Self {
        Self(agents.into_iter().collect())
    }
}

impl Live {
    /// The live agents of the review of `worktree` in the space with the id `space`, from a listing
    /// of the review alone. A terminal that `hc rm` removed after the listing isn't live.
    ///
    /// # Errors
    ///
    /// Returns the error `hc` reports when it can't list the review's terminals or describe one.
    pub fn of_review(hc: &impl Hc, space: &str, worktree: &str) -> Result<Self, Error> {
        let mut agents = Vec::new();
        for listed in hc.review_terminals(worktree)? {
            let detail = match hc.terminal(&listed.address) {
                Err(error) if is_not_found(&error) => continue,
                read => read?,
            };
            if !detail.is_finished() && detail.has_label(SPACE_LABEL, space) {
                agents.extend(WorksOn::of(&detail.labels));
            }
        }
        Ok(Self(agents))
    }

    fn has(&self, worktree: &str, n: u32, is: impl Fn(ReviewRole) -> bool) -> bool {
        self.0.iter().any(|it| {
            is(it.role) && it.worktree == worktree && it.round.is_none_or(|round| round == n)
        })
    }

    /// Splits `unfinished`, reviewers of round `n` of the review of `worktree`, into those that
    /// still read and those that ended.
    pub(crate) fn split(
        &self,
        worktree: &str,
        n: u32,
        unfinished: &[Reviewer],
    ) -> (Vec<Reviewer>, Vec<Reviewer>) {
        unfinished
            .iter()
            .partition(|reviewer| self.has(worktree, n, |role| role.reviewer() == Some(**reviewer)))
    }

    /// Whether a verifier judges the findings of round `n` of the review of `worktree`.
    pub(crate) fn verifies(&self, worktree: &str, n: u32) -> bool {
        self.has(worktree, n, |role| role == ReviewRole::Verifier)
    }
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::super::fixture::{
        agent, next_round, reviewer, reviewer_done_first, securing, watcher,
    };
    use super::*;
    use crate::findings;
    use crate::finish;
    use crate::hc::REVIEW_LABEL;
    use crate::hc::fake::FakeHc;
    use crate::reviewer::fixture::name_of;
    use crate::state::{Space, write_whole};

    /// The review's line, as `heelr review show` gives it with what `hc` answers.
    fn line(hc: &FakeHc, space: &Space, repo: &TempDir) -> String {
        line_at(hc, space, repo, 9)
    }

    fn line_at(hc: &FakeHc, space: &Space, repo: &TempDir, at: u64) -> String {
        let shown = crate::review::show(space, "sp1", repo.path()).unwrap();
        let mut standing = shown.standing.unwrap();
        standing.ask(hc, "sp1", at);
        standing.line
    }

    #[test]
    fn a_reviewer_whose_terminal_ended_is_said_to_have_ended_everywhere() {
        let (_state, repo, space) = reviewer_done_first();

        let ended = watcher();
        let mut diff = crate::diff::of_round(&space, "sp1", repo.path(), None, &[]).unwrap();
        diff.ask(&ended, 9);
        let list = finish::asked(&ended, &space, "sp1", repo.path(), 9).unwrap();

        let stands = "the security reviewer ended before it finished: send a fix or approve to go on · 1 for you to decide, because no verifier judged it";
        let warning = "the security reviewer ended before it finished, so nobody carries the round on: a fix you send gets another round, and `heelr review verify` starts a verifier for what it found";
        assert_eq!(line(&ended, &space, &repo), stands);
        assert_eq!(diff.standing.line, stands);
        assert_eq!(diff.reading, []);
        assert_eq!(diff.ended, [Reviewer::Security]);
        assert_eq!(diff.finish.warnings[0], warning);
        assert_eq!(list.warnings, diff.finish.warnings);
        assert_eq!(list.warnings.len(), 2, "{:?}", list.warnings);
    }

    #[test]
    fn a_reviewer_reads_on_while_its_terminal_lives_or_hc_cannot_say() {
        let (_state, repo, space) = reviewer_done_first();
        let mut of_round_2 = securing(&repo);
        let round = crate::hc::ROUND_LABEL.to_string();
        of_round_2
            .terminals
            .last_mut()
            .unwrap()
            .labels
            .insert(round, "2".to_string());
        let silent = watcher();
        silent.refuse_list.set(true);

        let reads = "the security reviewer is still reading · 1 found so far";
        assert_eq!(line(&securing(&repo), &space, &repo), reads);
        assert_eq!(line(&silent, &space, &repo), reads);
        assert_ne!(line(&of_round_2, &space, &repo), reads);
        let list = finish::asked(&securing(&repo), &space, "sp1", repo.path(), 9).unwrap();
        assert_eq!(list.warnings[0], "1 reviewer is still reading: `security`");
    }

    /// [`securing`], among the agents of other runs and of a review in another space.
    fn in_a_busy_space(repo: &TempDir) -> FakeHc {
        let mut hc = securing(repo);
        let mut elsewhere = hc.terminals.last().unwrap().clone();
        elsewhere.address = "t9".to_string();
        let space = SPACE_LABEL.to_string();
        elsewhere.labels.insert(space, "sp2".to_string());
        hc.terminals.push(elsewhere);
        for n in 20..30 {
            let address = format!("t{n}");
            hc.terminals.push(agent(&address, "worker", None, 0));
        }
        hc.terminals.push(reviewer("t30", "security", None, 0));
        hc
    }

    #[test]
    fn a_review_asks_hc_of_its_own_agents_and_not_of_the_spaces_other_runs() {
        let (_state, repo, space) = reviewer_done_first();
        let (shown, drawn, finished) = (
            in_a_busy_space(&repo),
            in_a_busy_space(&repo),
            in_a_busy_space(&repo),
        );

        let line = line(&shown, &space, &repo);
        let mut diff = crate::diff::of_round(&space, "sp1", repo.path(), None, &[]).unwrap();
        diff.ask(&drawn, 9);
        finish::asked(&finished, &space, "sp1", repo.path(), 9).unwrap();

        assert_eq!(
            line,
            "the security reviewer is still reading · 1 found so far"
        );
        for hc in [shown, drawn, finished] {
            assert_eq!(*hc.got.borrow(), ["t7", "t9"]);
            assert_eq!(hc.listings.get(), 0);
        }
    }

    #[test]
    fn a_reviewer_of_the_same_worktree_name_in_another_space_does_not_read_this_review() {
        let (_state, repo, space) = reviewer_done_first();
        let mut hc = in_a_busy_space(&repo);
        hc.terminals.retain(|terminal| terminal.address != "t7");

        let line = line(&hc, &space, &repo);

        assert!(line.starts_with("the security reviewer ended"), "{line}");
    }

    #[test]
    fn a_reviewer_that_ends_or_is_removed_after_the_listing_has_ended() {
        let (_state, repo, space) = reviewer_done_first();
        let mut over = securing(&repo);
        over.terminals.last_mut().unwrap().state = Some("finished".to_string());
        let mut removed = securing(&repo);
        removed.removed_after_listing.push("t7".to_string());

        for hc in [over, removed] {
            let line = line(&hc, &space, &repo);

            assert!(line.starts_with("the security reviewer ended"), "{line}");
        }
    }

    #[test]
    fn a_terminal_removed_in_another_space_does_not_hide_that_a_reviewer_ended() {
        let (_state, repo, space) = reviewer_done_first();
        let mut hc = in_a_busy_space(&repo);
        hc.terminals.retain(|terminal| terminal.address != "t7");
        hc.removed_after_listing.push("t9".to_string());

        let line = line(&hc, &space, &repo);

        assert_eq!(*hc.got.borrow(), ["t9"]);
        assert!(line.starts_with("the security reviewer ended"), "{line}");
    }

    #[test]
    fn a_reviewer_reads_on_when_hc_cannot_describe_its_terminal() {
        let (_state, repo, space) = reviewer_done_first();
        let hc = securing(&repo);
        hc.refuse_get.set(true);

        let line = line(&hc, &space, &repo);

        assert_eq!(
            line,
            "the security reviewer is still reading · 1 found so far"
        );
    }

    #[test]
    fn findings_wait_for_the_verifier_while_it_lives_and_for_the_engineer_after() {
        let (_state, repo, space) = reviewer_done_first();
        findings::done(&space, repo.path(), None, Reviewer::Security, None, 8).unwrap();
        let name = name_of(&repo);
        let next = line(&watcher(), &space, &repo);
        let never = line_at(&watcher(), &space, &repo, 8 + 30_000);
        write_whole(&space.verifier_brief(&name, 1), "brief").unwrap();
        let mut verifying = watcher();
        let mut verifier = agent("t8", "verifier", Some("working"), 0);
        verifier.labels.insert(REVIEW_LABEL.to_string(), name);
        verifying.terminals.push(verifier);

        assert_eq!(next, "1 found, being verified");
        assert_eq!(never, "1 for you to decide, because no verifier judged it");
        assert_eq!(line(&verifying, &space, &repo), "1 found, being verified");
        assert_eq!(
            line(&watcher(), &space, &repo),
            "1 for you to decide, because no verifier judged it"
        );
    }

    #[test]
    fn an_agent_whose_brief_was_just_written_has_not_ended() {
        let (_state, repo, space) = reviewer_done_first();
        let (none, now) = (watcher(), crate::run::now());
        let mut diff = crate::diff::of_round(&space, "sp1", repo.path(), None, &[]).unwrap();

        // A command reads the time first, so a brief can be written after it.
        let before = line_at(&none, &space, &repo, now - 5_000);
        let reads = line_at(&none, &space, &repo, now);
        diff.ask(&none, now);
        let list = finish::asked(&none, &space, "sp1", repo.path(), now).unwrap();
        findings::done(&space, repo.path(), None, Reviewer::Security, None, 8).unwrap();
        write_whole(&space.verifier_brief(&name_of(&repo), 1), "brief").unwrap();
        let verifies = line_at(&none, &space, &repo, crate::run::now());

        assert_eq!(before, reads);
        assert_eq!(
            reads,
            "the security reviewer is still reading · 1 found so far"
        );
        assert_eq!(diff.reading, [Reviewer::Security]);
        assert_eq!(diff.ended, []);
        assert_eq!(list.warnings[0], "1 reviewer is still reading: `security`");
        assert_eq!(verifies, "1 found, being verified");
    }

    #[test]
    fn an_older_round_gets_none_of_the_time_that_the_latest_has_to_start_its_agents() {
        let (_state, repo, space) = reviewer_done_first();
        next_round(&space, &repo, 10);
        write_whole(
            &space.reviewer_brief(&name_of(&repo), 2, Reviewer::Security),
            "",
        )
        .unwrap();
        let of_round = |n| {
            let now = crate::run::now();
            let mut diff = crate::diff::of_round(&space, "sp1", repo.path(), Some(n), &[]).unwrap();
            diff.ask(&watcher(), now);
            (diff.reading, diff.ended)
        };

        assert_eq!(of_round(1), (vec![], vec![Reviewer::Security]));
        assert_eq!(of_round(2), (vec![Reviewer::Security], vec![]));
    }
}
