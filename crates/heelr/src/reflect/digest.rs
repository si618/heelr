//! The digest a reflection holds: for each run, what the space's logs say went wrong or was
//! hard, counted by the CLI with no model.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::error::Error;
use crate::findings::{self, Entry, Proposal, Verdict};
use crate::learn::Learning;
use crate::review::{self, Round};
use crate::run::{Progress, brief, work_folders, worktree};
use crate::session::Session;
use crate::state::Space;
use crate::watch::{Kind, News};

/// The kinds of news a digest counts: each says a run stopped, waited, or failed, or ended its turn.
pub const KINDS: [Kind; 4] = [
    Kind::Failed,
    Kind::TurnEnded,
    Kind::NeedsYou,
    Kind::ReviewStopped,
];

/// The verdicts a digest counts findings by, in the order it shows them.
pub const VERDICTS: [Verdict; 5] = [
    Verdict::Confirmed,
    Verdict::PreExisting,
    Verdict::Rejected,
    Verdict::CantTell,
    Verdict::Unverified,
];

/// What the logs say of one run, or of a review no run's folder leads to.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Digest {
    /// The run. `None` for a review whose worktree no run worked in.
    pub run: Option<String>,
    /// The name of the run's review, which is its worktree's.
    pub review: Option<String>,
    /// How many rounds the review opened.
    pub rounds: usize,
    /// The other runs whose folder is in the same review's checkout, by name. Their rounds, findings,
    /// and replies are in one review, which records no run, so each digest counts them all.
    pub shared_with: Vec<String>,
    /// How many findings each reviewer recorded, by the verdict each came to.
    pub findings: BTreeMap<String, [usize; VERDICTS.len()]>,
    /// The worker's replies that propose `wontfix`, the oldest first.
    pub wontfix: Vec<Wontfix>,
    /// Each reviewer that said it didn't read a round, with why.
    pub not_reviewed: Vec<NotReviewed>,
    /// Whether the run was open when `heelr demo end` stopped it.
    pub stopped_by_end: bool,
    /// The run's news of the [`KINDS`], the oldest first.
    pub news: Vec<News>,
}

/// A reply that proposes leaving the code as it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wontfix {
    /// The finding or the comment it answers.
    pub on: String,
    pub note: String,
}

/// A reviewer's word that it didn't read a round.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotReviewed {
    pub round: u32,
    pub reviewer: String,
    pub reason: String,
}

/// The digest of each run in `space`, by name, then of each review no run's folder leads to.
/// A run counts when any of the space's logs or briefs names it. `learnings` are the
/// space's learnings, which can name a run nothing else does.
///
/// # Errors
///
/// Returns [`Error::State`] when one of the space's logs, its briefs folder, or a review's state
/// can't be read.
pub fn digest(space: &Space, learnings: &[Learning]) -> Result<Vec<Digest>, Error> {
    let news: Vec<News> = space.news().read()?.records;
    let mut runs: BTreeSet<String> = brief::runs(space)?.into_iter().collect();
    runs.extend(worktree::recorded(space)?.into_iter().map(|made| made.run));
    runs.extend(
        news.iter()
            .filter(|told| told.is_of_run())
            .map(|told| told.run.clone()),
    );
    runs.extend(
        space
            .progress()
            .read::<Progress>()?
            .records
            .into_iter()
            .map(|progress| progress.run),
    );
    runs.extend(
        space
            .sessions()
            .read::<Session>()?
            .records
            .into_iter()
            .filter_map(|session| session.run),
    );
    runs.extend(learnings.iter().filter_map(|learning| learning.run.clone()));

    let folders = work_folders(space)?;
    let reviews: BTreeMap<String, Vec<Round>> = review::all(space)?.into_iter().collect();
    // Runs with no `--worktree` can work one after the other in one checkout, and so lead
    // to one review.
    let led: BTreeMap<&str, String> = runs
        .iter()
        .filter_map(|run| Some((run.as_str(), review_of(folders.get(run)?, &reviews)?)))
        .collect();
    let mut digests = Vec::new();
    for run in &runs {
        let mut digest = match led.get(run.as_str()) {
            Some(worktree) => {
                #[expect(
                    clippy::indexing_slicing,
                    reason = "`review_of` returns only a key of `reviews`"
                )]
                let mut digest = of_review(space, worktree.clone(), &reviews[worktree])?;
                digest.shared_with = led
                    .iter()
                    .filter(|(other, led_to)| *other != run && *led_to == worktree)
                    .map(|(other, _)| other.to_string())
                    .collect();
                digest
            }
            None => Digest::default(),
        };
        digest.news = news
            .iter()
            .filter(|told| told.run == *run && KINDS.contains(&told.kind))
            .cloned()
            .collect();
        digest.stopped_by_end = space.stopped_runs().contains(run);
        digest.run = Some(run.clone());
        digests.push(digest);
    }
    for (worktree, rounds) in of_no_run(&folders, &reviews) {
        digests.push(of_review(space, worktree.clone(), rounds)?);
    }
    Ok(digests)
}

/// The `reviews` that none of the runs' `folders` leads to, by name.
pub(super) fn of_no_run<'a>(
    folders: &BTreeMap<String, PathBuf>,
    reviews: &'a BTreeMap<String, Vec<Round>>,
) -> Vec<(&'a String, &'a Vec<Round>)> {
    let taken: BTreeSet<String> = folders
        .values()
        .filter_map(|folder| review_of(folder, reviews))
        .collect();
    reviews
        .iter()
        .filter(|(worktree, _)| !taken.contains(*worktree))
        .collect()
}

/// The review whose checkout holds `folder`, by its name. A review is named for its
/// checkout's folder, so two checkouts can share a name: the review is matched by the root
/// its rounds froze, which every round of one review shares. When checkouts nest, the
/// innermost wins.
fn review_of(folder: &Path, reviews: &BTreeMap<String, Vec<Round>>) -> Option<String> {
    reviews
        .iter()
        .filter_map(|(worktree, rounds)| Some((worktree, &rounds.first()?.root)))
        .filter(|(_, root)| inside(folder, root))
        .max_by_key(|(_, root)| root.components().count())
        .map(|(worktree, _)| worktree.clone())
}

/// Whether `folder` is `root` or inside it. git prints a root's real path, and the folder
/// a worker ran in can spell it another way: through a link, or on Windows with a short
/// name or another case. So both are compared as the file system resolves them.
pub(super) fn inside(folder: &Path, root: &Path) -> bool {
    resolved(folder).starts_with(resolved(root))
}

/// `path` as the file system resolves it. A path that's gone, as a removed worktree is,
/// resolves its nearest folder that's still there and keeps the rest as recorded, so
/// `/var/folders/a/wt` and `/private/var/folders/a/wt` on macOS still resolve the same.
/// A path none of whose folders is there stays as recorded.
fn resolved(path: &Path) -> PathBuf {
    path.ancestors()
        .find_map(|there| {
            let real = there.canonicalize().ok()?;
            let rest = path.strip_prefix(there).ok()?;
            Some(real.join(rest))
        })
        .unwrap_or_else(|| path.to_path_buf())
}

/// What the review of `worktree` says, with its `rounds`.
fn of_review(space: &Space, worktree: String, rounds: &[Round]) -> Result<Digest, Error> {
    let entries = findings::entries(space, &worktree)?;
    let mut counts: BTreeMap<String, [usize; VERDICTS.len()]> = BTreeMap::new();
    for (finding, verdict) in findings::judged(&entries) {
        let column = VERDICTS
            .iter()
            .position(|known| *known == verdict)
            .expect("`VERDICTS` should hold every verdict");
        #[expect(
            clippy::indexing_slicing,
            reason = "`column` is a position in `VERDICTS`, the array's length"
        )]
        let count = &mut counts
            .entry(finding.reviewer.name().to_string())
            .or_default()[column];
        *count += 1;
    }
    let mut wontfix = Vec::new();
    let mut not_reviewed = Vec::new();
    for entry in &entries {
        match entry {
            Entry::Reply(reply) if reply.proposes == Proposal::Wontfix => wontfix.push(Wontfix {
                on: reply.on.clone(),
                note: reply.note.clone(),
            }),
            Entry::Done(done) => {
                if let Some(reason) = &done.not_reviewed {
                    not_reviewed.push(NotReviewed {
                        round: done.round,
                        reviewer: done.reviewer.name().to_string(),
                        reason: reason.clone(),
                    });
                }
            }
            _ => {}
        }
    }
    Ok(Digest {
        run: None,
        review: Some(worktree),
        rounds: rounds.len(),
        shared_with: Vec::new(),
        findings: counts,
        wontfix,
        not_reviewed,
        stopped_by_end: false,
        news: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::state::Log;

    /// Space `sp1` in a new state folder.
    fn space() -> (tempfile::TempDir, Space) {
        let state = tempfile::tempdir().unwrap();
        let space = Space::new(state.path(), "sp1").unwrap();
        (state, space)
    }

    fn append(log: &Log, lines: &[Value]) {
        for line in lines {
            log.append(line).unwrap();
        }
    }

    /// Round `n` of the review of the worktree at `/work/<worktree>`.
    fn round(worktree: &str, n: u32) -> Value {
        json!({
            "n": n, "at": n, "root": format!("/work/{worktree}"), "base": "b1",
            "base_from": "branch-point", "snapshot": format!("s{n}"),
            "reference": format!("refs/heelr/sp1/{worktree}/round-{n}"), "head": null,
        })
    }

    /// Finding `id` of round `n`, from `reviewer`, on line `line` of `a.rs`.
    fn finding(id: &str, n: u32, reviewer: &str, line: u32) -> Value {
        json!({
            "record": "finding", "id": id, "round": n, "at": 1, "reviewer": reviewer,
            "file": "a.rs", "line": line, "end_line": line, "severity": "must",
            "summary": "s", "failure_scenario": "x", "evidence": null, "instances": [],
            "code": "c", "key": format!("a.rs\nline {line}"),
        })
    }

    fn vote(id: &str, real: bool, pre_existing: bool) -> Value {
        json!({
            "record": "vote", "finding": id, "at": 2, "real": real, "reason": "r",
            "pre_existing": pre_existing,
        })
    }

    fn news(run: &str, kind: &str, detail: Option<&str>) -> Value {
        json!({ "at": 5, "kind": kind, "run": run, "address": "t2", "detail": detail })
    }

    /// A space whose run `fix-anchors` worked in `/work/fix-anchors`, which has a review of
    /// two rounds, and which also holds a review no run worked in.
    fn reviewed() -> (tempfile::TempDir, Space) {
        let (state, space) = space();
        append(
            &space.worktrees(),
            &[json!({
                "run": "fix-anchors", "at": 0, "repository": "/repo",
                "folder": "/work/fix-anchors", "branch": "fix-anchors", "commit": "abc",
            })],
        );
        append(
            &space.review("fix-anchors"),
            &[round("fix-anchors", 1), round("fix-anchors", 2)],
        );
        append(
            &space.threads("fix-anchors"),
            &[
                json!({ "record": "verifiers", "round": 1, "verifiers": 1 }),
                json!({ "record": "verifiers", "round": 2, "verifiers": 1 }),
                finding("F1", 1, "standards", 1),
                vote("F1", true, false),
                finding("F2", 1, "security", 2),
                vote("F2", false, false),
                finding("F3", 2, "standards", 3),
                // On F3's line, so the review shows one thread, and each counts as its own.
                finding("F4", 2, "security", 3),
                vote("F4", true, true),
                json!({ "record": "reply", "on": "F1", "at": 4, "proposes": "fixed", "note": "done" }),
                json!({ "record": "reply", "on": "F2", "at": 4, "proposes": "wontfix", "note": "it can't happen" }),
                json!({ "record": "done", "round": 1, "at": 3, "reviewer": "standards", "not_reviewed": null }),
                json!({ "record": "done", "round": 1, "at": 3, "reviewer": "adversary", "not_reviewed": "the snapshot was empty" }),
            ],
        );
        append(&space.review("orphan"), &[round("orphan", 1)]);
        (state, space)
    }

    fn of_run<'a>(digests: &'a [Digest], run: &str) -> &'a Digest {
        digests
            .iter()
            .find(|digest| digest.run.as_deref() == Some(run))
            .unwrap()
    }

    #[test]
    fn digest_counts_each_reviewers_findings_by_the_verdict_each_came_to() {
        let (_state, space) = reviewed();

        let digests = digest(&space, &[]).unwrap();

        let fixing = of_run(&digests, "fix-anchors");
        assert_eq!(fixing.review.as_deref(), Some("fix-anchors"));
        assert_eq!(fixing.rounds, 2);
        // Confirmed, pre-existing, rejected, can't tell, not verified.
        assert_eq!(
            fixing.findings,
            BTreeMap::from([
                ("security".to_string(), [0, 1, 1, 0, 0]),
                ("standards".to_string(), [1, 0, 0, 0, 1]),
            ])
        );
    }

    #[test]
    fn digest_lists_the_replies_that_propose_wontfix() {
        let (_state, space) = reviewed();

        let digests = digest(&space, &[]).unwrap();

        assert_eq!(
            of_run(&digests, "fix-anchors").wontfix,
            [Wontfix {
                on: "F2".to_string(),
                note: "it can't happen".to_string(),
            }]
        );
    }

    #[test]
    fn digest_lists_each_reviewer_that_did_not_read_a_round_with_why() {
        let (_state, space) = reviewed();

        let digests = digest(&space, &[]).unwrap();

        assert_eq!(
            of_run(&digests, "fix-anchors").not_reviewed,
            [NotReviewed {
                round: 1,
                reviewer: "adversary".to_string(),
                reason: "the snapshot was empty".to_string(),
            }]
        );
    }

    #[test]
    fn digest_keeps_a_runs_news_of_the_four_kinds_alone() {
        let (_state, space) = reviewed();
        append(
            &space.news(),
            &[
                news("fix-anchors", "failed", Some("exited 1")),
                news("fix-anchors", "ready", None),
                news("fix-anchors", "turn-ended", None),
                news("fix-anchors", "working-again", None),
                news("fix-anchors", "needs-you", Some("permission")),
                news("fix-anchors", "review-stopped", Some("rounds ran out")),
                news("other", "failed", None),
                news("", "drover-ended", Some("exited")),
            ],
        );

        let digests = digest(&space, &[]).unwrap();

        let kinds: Vec<(Kind, Option<&str>)> = of_run(&digests, "fix-anchors")
            .news
            .iter()
            .map(|told| (told.kind, told.detail.as_deref()))
            .collect();
        assert_eq!(
            kinds,
            [
                (Kind::Failed, Some("exited 1")),
                (Kind::TurnEnded, None),
                (Kind::NeedsYou, Some("permission")),
                (Kind::ReviewStopped, Some("rounds ran out")),
            ]
        );
        assert_eq!(of_run(&digests, "other").news.len(), 1);
        assert!(
            digests
                .iter()
                .all(|digest| digest.run.as_deref() != Some(""))
        );
    }

    #[test]
    fn digest_lists_each_run_then_each_review_no_run_worked_in() {
        let (_state, space) = reviewed();
        let learning: Learning = serde_json::from_value(json!({
            "id": "L1", "at": 1, "run": "only-learned", "folder": "/work",
            "happened": "h", "helped": "w",
        }))
        .unwrap();

        let digests = digest(&space, &[learning]).unwrap();

        let named: Vec<(Option<&str>, Option<&str>, usize)> = digests
            .iter()
            .map(|digest| {
                (
                    digest.run.as_deref(),
                    digest.review.as_deref(),
                    digest.rounds,
                )
            })
            .collect();
        assert_eq!(
            named,
            [
                (Some("fix-anchors"), Some("fix-anchors"), 2),
                (Some("only-learned"), None, 0),
                (None, Some("orphan"), 1),
            ]
        );
    }

    /// A digest's run, review, rounds, and the runs it shares the review with.
    type Shared<'a> = (Option<&'a str>, Option<&'a str>, usize, &'a [String]);

    #[test]
    fn digest_gives_a_review_to_each_run_that_worked_in_its_checkout_and_names_the_others() {
        let (_state, space) = reviewed();
        // A run with no `--worktree` delivers in the checkout another run worked in.
        append(
            &space.progress(),
            &[json!({
                "run": "move-labels", "at": 3, "text": "t", "done": null, "ready": true,
                "folder": "/work/fix-anchors",
            })],
        );

        let digests = digest(&space, &[]).unwrap();

        let shared: Vec<Shared<'_>> = digests
            .iter()
            .map(|digest| {
                (
                    digest.run.as_deref(),
                    digest.review.as_deref(),
                    digest.rounds,
                    digest.shared_with.as_slice(),
                )
            })
            .collect();
        assert_eq!(
            shared,
            [
                (
                    Some("fix-anchors"),
                    Some("fix-anchors"),
                    2,
                    ["move-labels".to_string()].as_slice()
                ),
                (
                    Some("move-labels"),
                    Some("fix-anchors"),
                    2,
                    ["fix-anchors".to_string()].as_slice()
                ),
                (None, Some("orphan"), 1, [].as_slice()),
            ]
        );
    }

    /// Records that `run` delivered in `folder`.
    fn delivered(space: &Space, run: &str, folder: &str) {
        append(
            &space.progress(),
            &[json!({
                "run": run, "at": 3, "text": "t", "done": null, "ready": true, "folder": folder,
            })],
        );
    }

    #[test]
    fn digest_gives_no_review_to_a_run_in_another_folder_of_the_same_name() {
        let (_state, space) = reviewed();
        delivered(&space, "other-repo", "/elsewhere/fix-anchors");

        let digests = digest(&space, &[]).unwrap();

        let other = of_run(&digests, "other-repo");
        assert_eq!((other.review.as_deref(), other.rounds), (None, 0));
        assert_eq!(
            of_run(&digests, "fix-anchors").shared_with,
            [] as [String; 0]
        );
    }

    #[test]
    fn digest_gives_a_run_that_delivered_in_a_subfolder_the_review_of_its_checkout() {
        let (_state, space) = reviewed();
        delivered(&space, "fix-anchors", "/work/fix-anchors/crates");

        let digests = digest(&space, &[]).unwrap();

        let fixing = of_run(&digests, "fix-anchors");
        assert_eq!(
            (fixing.review.as_deref(), fixing.rounds),
            (Some("fix-anchors"), 2)
        );
    }

    #[test]
    fn digest_gives_a_run_the_review_of_the_innermost_checkout_its_folder_is_in() {
        let (_state, space) = reviewed();
        // A checkout at `/work` that holds the one at `/work/fix-anchors`, as a submodule's
        // parent does.
        let mut outer = round("work", 1);
        outer["root"] = json!("/work");
        append(&space.review("work"), &[outer]);

        let digests = digest(&space, &[]).unwrap();

        assert_eq!(
            of_run(&digests, "fix-anchors").review.as_deref(),
            Some("fix-anchors")
        );
    }

    #[cfg(unix)]
    #[test]
    fn digest_gives_a_run_its_review_when_its_folder_is_spelled_another_way() {
        let (state, space) = space();
        let checkout = state.path().join("fix-anchors");
        std::fs::create_dir_all(checkout.join("crates")).unwrap();
        // git prints the real path, and the folder a worker ran in can reach it through a
        // link, as `/var` reaches `/private/var` on macOS.
        let link = state.path().join("link");
        std::os::unix::fs::symlink(&checkout, &link).unwrap();
        let mut first = round("fix-anchors", 1);
        first["root"] = json!(checkout);
        append(&space.review("fix-anchors"), &[first]);
        append(
            &space.progress(),
            &[json!({
                "run": "fix-anchors", "at": 3, "text": "t", "done": null, "ready": true,
                "folder": link.join("crates"),
            })],
        );

        let digests = digest(&space, &[]).unwrap();

        let fixing = of_run(&digests, "fix-anchors");
        assert_eq!(
            (fixing.review.as_deref(), fixing.rounds),
            (Some("fix-anchors"), 1)
        );
    }

    #[cfg(unix)]
    #[test]
    fn digest_gives_a_run_its_review_when_its_removed_worktree_was_spelled_another_way() {
        let (state, space) = space();
        // The worktree is gone and its parent stays, as `/private/var/folders/...` and
        // `/var/folders/...` on macOS, after `git worktree remove`.
        let parent = state.path().join("folders");
        std::fs::create_dir_all(&parent).unwrap();
        let link = state.path().join("link");
        std::os::unix::fs::symlink(&parent, &link).unwrap();
        let mut first = round("fix-anchors", 1);
        first["root"] = json!(parent.join("fix-anchors"));
        append(&space.review("fix-anchors"), &[first]);
        append(
            &space.progress(),
            &[json!({
                "run": "fix-anchors", "at": 3, "text": "t", "done": null, "ready": true,
                "folder": link.join("fix-anchors").join("crates"),
            })],
        );

        let digests = digest(&space, &[]).unwrap();

        let fixing = of_run(&digests, "fix-anchors");
        assert_eq!(
            (fixing.review.as_deref(), fixing.rounds),
            (Some("fix-anchors"), 1)
        );
    }

    #[test]
    fn digest_of_a_space_with_no_state_is_empty() {
        let (_state, space) = space();

        let digests = digest(&space, &[]).unwrap();

        assert_eq!(digests, []);
    }

    #[test]
    fn digest_and_prompts_leave_out_a_brief_that_a_refused_start_kept() {
        let (_state, space) = space();
        for name in ["planned", "refused.7-12"] {
            crate::state::write_whole(&space.brief(name), "the brief").unwrap();
        }

        let digests = digest(&space, &[]).unwrap();
        let prompts =
            super::super::prompts::prompts(&space, &super::super::Installed::default()).unwrap();

        let runs: Vec<_> = digests.iter().map(|digest| digest.run.as_deref()).collect();
        assert_eq!(runs, [Some("planned")]);
        assert_eq!(prompts.briefs, [space.brief("planned")]);
    }
}
