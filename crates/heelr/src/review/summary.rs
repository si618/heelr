//! What a list of a review's rounds says of each: how large its change was, what its
//! reviewers found, and what became of that.

use serde::{Deserialize, Serialize};

use super::Round;
use super::commits::Commits;
use crate::findings::{Judged, Severity};
use crate::git::Change;
use crate::threads::{self, Group, Thread};

/// How large a round's change is, as it was counted when the round opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Size {
    pub files: u32,
    /// The lines added, over every file git counts lines in.
    pub added: u32,
    pub deleted: u32,
}

impl Size {
    pub(super) fn of(changes: &[Change]) -> Self {
        let sum = |count: fn(&Change) -> Option<u32>| {
            changes
                .iter()
                .filter_map(count)
                .fold(0, u32::saturating_add)
        };
        Self {
            files: u32::try_from(changes.len()).unwrap_or(u32::MAX),
            added: sum(|change| change.added),
            deleted: sum(|change| change.deleted),
        }
    }

    fn lines(self) -> i64 {
        i64::from(self.added) + i64::from(self.deleted)
    }
}

/// One round, as a list of the rounds shows it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "RoundSummary"))]
pub struct Summary {
    /// Counted from 1.
    pub n: u32,
    /// The files its change holds. Null for a round opened before Heelr recorded it.
    pub files: Option<u32>,
    /// How many more lines its change adds and removes than the round before's. Null for
    /// round 1, and when either round has no size.
    pub grew: Option<i64>,
    /// The threads its reviewers started, by how much each matters.
    pub must: u32,
    pub should: u32,
    pub consider: u32,
    pub note: u32,
    /// Whether every reviewer read the round and none found anything. False while one reads.
    pub found_nothing: bool,
    /// The threads the engineer started.
    pub comments: u32,
    /// The threads the worker fixed.
    pub fixed: u32,
    /// The threads that are over with no fix: left as they are, answered, or not real.
    pub no_fix: u32,
    /// The findings the worker marked fixed with nobody asking.
    pub marked: u32,
    /// The threads that still wait for the engineer or the worker.
    pub open: u32,
    /// The commits it brought. Null for a round opened before Heelr recorded them.
    pub commits: Option<Commits>,
}

/// A summary of each of `rounds`, in their order. `threads` are all the review's.
pub(crate) fn of(rounds: &[Round], threads: &[Thread]) -> Vec<Summary> {
    let mut before: Option<Size> = None;
    rounds
        .iter()
        .map(|round| {
            let mut summary = Summary {
                n: round.n,
                files: round.size.map(|size| size.files),
                grew: round
                    .size
                    .zip(before)
                    .map(|(size, before)| size.lines() - before.lines()),
                commits: round.commits.as_ref().map(Commits::from),
                ..Summary::default()
            };
            before = round.size;
            for thread in threads.iter().filter(|thread| thread.round == round.n) {
                summary.count(thread);
            }
            summary
        })
        .collect()
}

/// The most earlier rounds [`earlier`] says something of.
const SHOWN: usize = 3;

/// What each round before the latest of `rounds` came to, in the words of the pane's list.
/// `clean` says whether a round was read in full with nothing to fix.
pub(crate) fn earlier(
    rounds: &[Round],
    threads: &[Thread],
    clean: impl Fn(&Round) -> anyhow::Result<bool>,
) -> anyhow::Result<Option<String>> {
    let before = rounds.split_last().map_or(rounds, |(_, before)| before);
    if before.is_empty() {
        return Ok(None);
    }
    let more = before.len().saturating_sub(SHOWN);
    let shown = before.get(more..).unwrap_or_default();
    let (findings, comments): (Vec<Thread>, Vec<Thread>) = threads
        .iter()
        .cloned()
        .partition(|thread| thread.finding.is_some());
    let mut said = Vec::new();
    let counted = of(shown, &findings).into_iter().zip(of(shown, &comments));
    for (round, (found, own)) in shown.iter().zip(counted) {
        let count = |is: fn(&Thread) -> bool| {
            let of_round = findings.iter().filter(|thread| thread.round == round.n);
            u32::try_from(of_round.filter(|thread| is(thread)).count()).unwrap_or(u32::MAX)
        };
        // `still open` is what waits for the engineer's decision, apart from the declined ones.
        // The news that ends a review counts every finding that isn't settled.
        let declined = count(|it| {
            it.group == Group::Decide && it.finding.as_ref().is_some_and(Judged::declined)
        });
        let to_send = count(|it| it.group == Group::Sending);
        let unanswered = count(|it| it.group == Group::Waiting);
        let open = found.open.saturating_sub(declined + to_send + unanswered);
        let mut parts: Vec<String> = [
            (found.fixed, "fixed"),
            (found.marked, "marked fixed"),
            (found.no_fix, "no fix"),
            (declined, "declined"),
            (to_send, "to send"),
            (unanswered, "unanswered"),
            (open, "still open"),
        ]
        .into_iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, name)| format!("{count} {name}"))
        .collect();
        if parts.is_empty() {
            let nothing = if clean(round)? {
                "found nothing"
            } else {
                "not read in full"
            };
            parts.push(nothing.to_string());
        }
        match own.comments {
            0 => {}
            1 => parts.push("1 comment".to_string()),
            comments => parts.push(format!("{comments} comments")),
        }
        said.push(format!("round {}: {}", found.n, parts.join(", ")));
    }
    if more > 0 {
        said.push(format!("and {more} more"));
    }
    Ok(Some(said.join("; ")))
}

impl Summary {
    /// Whether the round holds a finding, whatever became of it.
    pub(crate) const fn has_findings(&self) -> bool {
        self.must + self.should + self.consider + self.note > 0
    }

    fn count(&mut self, thread: &Thread) {
        let severity = thread.finding.as_ref().map(|it| it.finding.severity);
        *match severity {
            Some(Severity::Must) => &mut self.must,
            Some(Severity::Should) => &mut self.should,
            Some(Severity::Consider) => &mut self.consider,
            Some(Severity::Note) => &mut self.note,
            None => &mut self.comments,
        } += 1;
        *match thread.group {
            Group::Settled if thread.state == threads::FIXED => &mut self.fixed,
            Group::Settled => &mut self.no_fix,
            Group::Marked => &mut self.marked,
            Group::Decide | Group::Sending | Group::Waiting => &mut self.open,
        } += 1;
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::findings::Proposal;
    use crate::fixes::fixture::with_worker;
    use crate::record::Action;
    use crate::review;
    use crate::submit::fixture::send;
    use crate::threads::fixture::{comment, decide, found, listed, reply};

    fn round(n: u32, size: Option<(u32, u32, u32)>) -> Round {
        Round {
            n,
            at: 0,
            root: "/work".into(),
            base: "base".to_string(),
            base_from: review::BaseFrom::Head,
            snapshot: "snapshot".to_string(),
            reference: "ref".to_string(),
            head: None,
            merges: Vec::new(),
            own_from: None,
            left_out: Vec::new(),
            size: size.map(|(files, added, deleted)| Size {
                files,
                added,
                deleted,
            }),
            commits: None,
            held_back: Vec::new(),
            included: Vec::new(),
        }
    }

    #[test]
    fn size_of_stops_at_the_most_lines_a_count_holds() {
        let change = |added, deleted| Change {
            path: "a.rs".to_string(),
            old_path: None,
            added,
            deleted,
        };

        let size = Size::of(&[
            change(Some(u32::MAX), Some(2)),
            change(None, None),
            change(Some(1), Some(3)),
        ]);

        assert_eq!((size.files, size.added, size.deleted), (3, u32::MAX, 5));
    }

    #[test]
    fn of_gives_how_much_each_change_grew_since_the_round_before() {
        let rounds = [
            round(1, Some((2, 10, 5))),
            round(2, Some((3, 30, 6))),
            round(3, Some((1, 4, 0))),
        ];

        let summaries = of(&rounds, &[]);

        let sizes: Vec<_> = summaries
            .iter()
            .map(|it| (it.n, it.files, it.grew))
            .collect();
        assert_eq!(
            sizes,
            [
                (1, Some(2), None),
                (2, Some(3), Some(21)),
                (3, Some(1), Some(-32))
            ]
        );
    }

    #[test]
    fn of_gives_no_growth_beside_a_round_with_no_size() {
        let rounds = [
            round(1, Some((2, 10, 5))),
            round(2, None),
            round(3, Some((3, 30, 6))),
        ];

        let summaries = of(&rounds, &[]);

        let sizes: Vec<_> = summaries.iter().map(|it| (it.files, it.grew)).collect();
        assert_eq!(sizes, [(Some(2), None), (None, None), (Some(3), None)]);
    }

    #[test]
    fn of_counts_a_rounds_threads_by_severity_and_by_what_became_of_them() {
        let (_state, repo, space) = found(Severity::Must);
        comment(&space, &repo, "name this");

        let open = of(&[round(1, None), round(2, None)], &listed(&space, &repo));
        reply(&space, &repo, "F1", Proposal::Fixed);
        let marked = of(&[round(1, None)], &listed(&space, &repo));
        decide(&space, &repo, "F1", Action::Fix);
        send(&with_worker(), &space, repo.path(), 9).unwrap();
        reply(&space, &repo, "F1", Proposal::Fixed);
        let fixed = of(&[round(1, None)], &listed(&space, &repo));

        let counts = Summary {
            n: 1,
            must: 1,
            comments: 1,
            ..Summary::default()
        };
        assert_eq!(
            open,
            [
                Summary {
                    open: 2,
                    ..counts.clone()
                },
                Summary {
                    n: 2,
                    ..Summary::default()
                }
            ]
        );
        assert_eq!(
            marked,
            [Summary {
                marked: 1,
                open: 1,
                ..counts.clone()
            }]
        );
        assert_eq!(
            fixed,
            [Summary {
                fixed: 1,
                open: 1,
                ..counts
            }]
        );
    }

    #[test]
    fn of_counts_a_thread_left_as_it_is_as_over_with_no_fix() {
        let (_state, repo, space) = found(Severity::Note);
        decide(&space, &repo, "F1", Action::Leave);
        let mut threads = listed(&space, &repo);
        threads[0].group = Group::Settled;
        threads[0].state = threads::LEFT.to_string();

        let summaries = of(&[round(1, None)], &threads);

        let [summary] = summaries.as_slice() else {
            panic!("one round gives one summary: {summaries:?}");
        };
        assert_eq!((summary.note, summary.no_fix), (1, 1));
        assert_eq!((summary.fixed, summary.open), (0, 0));
    }

    /// `count` copies of `thread` in round `n`, in `group` with `state`.
    fn copies(thread: &Thread, count: usize, n: u32, group: Group, state: &str) -> Vec<Thread> {
        let copy = Thread {
            round: n,
            group,
            state: state.to_string(),
            ..thread.clone()
        };
        vec![copy; count]
    }

    /// Rounds 1 to `last`, each with 3 findings fixed, 1 left, 2 still open, and 2 comments fixed.
    fn full(last: u32) -> (Vec<Round>, Vec<Thread>) {
        let (_state, repo, space) = found(Severity::Must);
        comment(&space, &repo, "name this");
        let listed = listed(&space, &repo);
        let of_kind = |finding| listed.iter().find(|it| it.finding.is_some() == finding);
        let (finding, own) = (of_kind(true).unwrap(), of_kind(false).unwrap());
        let threads = (1..=last)
            .flat_map(|n| {
                [
                    copies(finding, 3, n, Group::Settled, threads::FIXED),
                    copies(finding, 1, n, Group::Settled, threads::LEFT),
                    copies(finding, 2, n, Group::Decide, "to decide"),
                    copies(own, 2, n, Group::Settled, threads::FIXED),
                ]
                .concat()
            })
            .collect();
        ((1..=last).map(|n| round(n, None)).collect(), threads)
    }

    #[test]
    fn earlier_says_nothing_of_a_review_of_one_round() {
        let (rounds, threads) = full(1);

        let said = earlier(&rounds, &threads, |_| Ok(true)).unwrap();

        assert_eq!(said, None);
    }

    #[test]
    fn earlier_counts_the_findings_by_what_became_of_them_and_the_comments_apart() {
        let (rounds, threads) = full(2);

        let said = earlier(&rounds, &threads, |_| Ok(true)).unwrap();

        let expected = "round 1: 3 fixed, 1 no fix, 2 still open, 2 comments";
        assert_eq!(said.as_deref(), Some(expected));
    }

    #[test]
    fn earlier_counts_what_the_worker_or_a_submission_owes_apart_from_the_open_findings() {
        let (_state, repo, space) = found(Severity::Must);
        let open = listed(&space, &repo);
        reply(&space, &repo, "F1", Proposal::Wontfix);
        let declined = listed(&space, &repo);
        let threads = [
            copies(&open[0], 3, 1, Group::Decide, "to decide"),
            copies(&declined[0], 2, 1, Group::Decide, "declined"),
            copies(&open[0], 1, 1, Group::Waiting, "with the worker"),
            copies(&declined[0], 1, 1, Group::Sending, "to send"),
        ]
        .concat();

        let said = earlier(&[round(1, None), round(2, None)], &threads, |_| Ok(true)).unwrap();

        let expected = "round 1: 2 declined, 1 to send, 1 unanswered, 3 still open";
        assert_eq!(said.as_deref(), Some(expected));
    }

    #[test]
    fn earlier_says_whether_a_round_with_no_finding_was_read_in_full() {
        let (_, mut threads) = full(1);
        threads.retain(|thread| thread.finding.is_none());
        threads.truncate(1);
        let rounds = [round(1, None), round(2, None), round(3, None)];

        let said = earlier(&rounds, &threads, |round| Ok(round.n == 1)).unwrap();

        let expected = "round 1: found nothing, 1 comment; round 2: not read in full";
        assert_eq!(said.as_deref(), Some(expected));
    }

    #[test]
    fn earlier_gives_the_latest_three_rounds_then_how_many_more_in_under_200_characters() {
        let (rounds, threads) = full(6);

        let said = earlier(&rounds, &threads, |_| Ok(true)).unwrap().unwrap();

        let each = "3 fixed, 1 no fix, 2 still open, 2 comments";
        assert_eq!(
            said,
            format!("round 3: {each}; round 4: {each}; round 5: {each}; and 2 more")
        );
        assert!(said.len() < 200, "{said}");
    }

    #[test]
    fn a_round_records_its_size_when_it_opens() {
        let (_state, repo, space) = found(Severity::Must);
        fs::write(repo.path().join("more.txt"), "gamma\ndelta\n").unwrap();

        let second = review::start(&space, "sp1", repo.path(), None, 9).unwrap();

        let recorded = second.round.unwrap().size.unwrap();
        assert_eq!(recorded, Size::of(&second.files));
        assert_eq!(recorded.files, 2);
        assert!(recorded.added >= 2, "{recorded:?}");
    }
}
