//! What a review does next once a step is done: it starts the verifier, hands findings
//! back to the worker, or ends.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use super::agents::named;
use super::debt;
use super::late::late;
use super::resume::owed_at_start;
use super::settings::{clean_rounds, rounds as rounds_allowed, verifiers};
use super::standing::of_them;
use super::unstarted::{self, Look};
use super::untasked;
use super::{Close, Closed, Owed, ReviewRole, Said, Unsettled, heading};
use crate::checks;
use crate::clock::Clock;
use crate::error::{Error, error_of};
use crate::findings::{self, Entry, Judged, Reviewer};
use crate::fixes::{self, Reached};
use crate::git;
use crate::hc::{Hc, live_terminals, task_not_sent};
use crate::record::{Action, Finish};
use crate::review::{self, Outcome, Round, held_back, summary};
use crate::reviewer::{self, reviewer_on};
use crate::reviewers;
use crate::state::Space;
use crate::submit::started_again;
use crate::threads::{self, Group, Thread};
use crate::verifier;

/// Turns the lines a review's step wrote, and whether the step finished, into what the
/// watcher writes and keeps.
/// `found` is what the step found for the news, whether it finished or not.
pub(super) fn said(
    space: &Space,
    lines: Vec<String>,
    found: Found,
    advanced: Result<Advanced, (anyhow::Error, Option<PathBuf>)>,
    worktree: String,
) -> Said {
    let mut lines = lines;
    let mut stuck = None;
    let (owed, closed) = match advanced {
        Ok(Advanced::Done { closed }) => (None, closed),
        Ok(Advanced::Waiting { delivered }) => (Some(delivered), None),
        Err((error, delivered)) => {
            lines.push(format!("review of {worktree}: {error:#}"));
            stuck = not_begun(space, &worktree, delivered.as_deref(), &error);
            (Some(delivered), None)
        }
    };
    let late = late(space, &worktree).unwrap_or_else(|error| {
        lines.push(format!(
            "review of {worktree}: couldn't read what was confirmed since the engineer approved it: {error:#}"
        ));
        None
    });
    Said {
        line: lines.join("\n"),
        owed: owed.map(|delivered| Owed {
            worktree,
            delivered,
        }),
        closed: closed.or(found.news),
        stuck,
        late,
        unsettled: found.unsettled,
    }
}

/// The news that `error` keeps the review of `worktree` from starting: no round holds the
/// delivery, or no reviewer was started for the latest round. `None` otherwise.
fn not_begun(
    space: &Space,
    worktree: &str,
    delivered: Option<&Path>,
    error: &anyhow::Error,
) -> Option<Closed> {
    let rounds: Vec<Round> = space.review(worktree).read().ok()?.records;
    let latest = rounds.last();
    let root = match delivered {
        Some(folder) => git::root(folder).ok()?,
        None => latest?.root.clone(),
    };
    let run = fixes::last_delivered(space, &root).ok().flatten()?;
    // A step that failed gives the delivery back even when the round it opened holds it.
    let held = delivered.is_none()
        || owed_at_start(space, &run)
            .is_ok_and(|owed| owed.is_some_and(|owed| owed.delivered.is_none()));
    if held && let Some(round) = latest {
        let all = reviewers::of_round(space, worktree, round.n).unwrap_or_default();
        if all.iter().any(|it| space.started(worktree, round.n, *it)) {
            return None;
        }
    }
    Some(Closed {
        run,
        close: Close::Stopped,
        detail: format!(
            "{}: {error:#}. The watcher tries again every 15 seconds",
            super::NOT_STARTED
        ),
    })
}

/// What each round before the latest of the review of `worktree` came to. `rounds` and
/// `threads` are all the review's.
///
/// # Errors
///
/// Returns [`Error::State`] when a log or a file of the review can't be read.
pub(crate) fn earlier(
    space: &Space,
    worktree: &str,
    rounds: &[Round],
    threads: &[Thread],
) -> anyhow::Result<Option<String>> {
    summary::earlier(rounds, threads, |round| read_clean(space, worktree, round))
}

/// Whether each reviewer of `round` read it, with nothing for a worker to fix. One that never
/// started, such as one whose model Heelr refuses, read nothing.
pub(crate) fn read_clean(space: &Space, worktree: &str, round: &Round) -> anyhow::Result<bool> {
    Ok(is_clean(space, worktree, round.n)? && !lacks_reviewer(space, worktree, round)?)
}

/// What a step of a review found for the news, which stays when the step then waits or fails.
#[derive(Default)]
pub(super) struct Found {
    /// The news that the review stopped.
    pub(super) news: Option<Closed>,
    unsettled: Option<Unsettled>,
}

/// How far [`advance`] got.
#[derive(Debug)]
pub(super) enum Advanced {
    /// The review owes nothing more until a reviewer finishes or the run is delivered again.
    /// `closed` says how the review ended, when no reviewer runs and no worker has findings.
    Done { closed: Option<Closed> },
    /// The review is tried again at each heartbeat: a reviewer still runs, an agent hasn't got its
    /// task, or a worker has yet to take its findings or deliver a fix it was given.
    Waiting { delivered: Option<PathBuf> },
}

/// Starts what the review of `worktree` owes, and writes a line to `lines` for each step.
/// In order, it starts the verifiers `review.verifiers` asks for, for the latest round
/// whose reviewer finished and whose findings no verifier was started for, hands the findings of each judged round back to
/// the run's worker, opens a round for `delivered`, opens one more round over the same
/// work when the latest found nothing to fix and `review.clean_rounds` asks for more clean
/// rounds in a row than the review has, and starts a reviewer for the latest round that no
/// reviewer was started for. A brief in the space's
/// state folder says a reviewer was started for a round. An error gives back `delivered`,
/// so the round is opened when the watcher tries again, unless a reviewer's model was refused.
/// With no reviewer running or started,
/// and no findings on their way to a worker, it says how the review ended. Findings their
/// worker didn't take stop the review, and that goes to `found` as soon as it's found, so
/// it isn't lost when the step waits or fails after it.
#[expect(
    clippy::too_many_arguments,
    reason = "`lines` and `found` carry what a step found past its errors"
)]
pub(super) fn advance(
    hc: &impl Hc,
    space: &Space,
    space_id: &str,
    worktree: &str,
    delivered: Option<&Path>,
    clock: &impl Clock,
    lines: &mut Vec<String>,
    found: &mut Found,
) -> Result<Advanced, (anyhow::Error, Option<PathBuf>)> {
    let Found { news, unsettled } = found;
    let at = clock.now();
    let owed = || delivered.map(Path::to_path_buf);
    // Whether a reviewer's model was refused. The round holds the delivery then, and trying
    // again mustn't open another over what the worker does meanwhile.
    let mut refusal = false;
    // Whether a task that `hc` didn't send still waits, so the review is tried again.
    let mut untasked_wait = false;
    let mut step = || -> anyhow::Result<Advanced> {
        let running = reviewers_of(hc, space_id, worktree)?;
        let mut rounds: Vec<Round> = space.review(worktree).read()?.records;

        // A reviewer or a verifier whose task `hc` didn't send gets it typed again first.
        for round in &rounds {
            let tried = untasked::retry(hc, space, worktree, round, at)?;
            lines.extend(tried.lines);
            untasked_wait |= tried.waiting;
            if news.is_none() {
                *news = tried.news;
            }
        }

        let mut judging = running.contains_key(&ReviewRole::Verifier);
        if let Some(round) = to_verify(space, worktree, &rounds)? {
            let heading = heading(worktree, round.n);
            match running.get(&ReviewRole::Verifier) {
                Some(address) => lines.push(format!(
                    "{heading}: the verifier in terminal {address} still judges, so this round's findings wait for it"
                )),
                None => {
                    judging = true;
                    let asked = verifiers(space, round)?;
                    let verifying =
                        verifier::judge(hc, space, space_id, worktree, round, asked)?;
                    lines.push(format!("{heading}: started {}", verifying.started()));
                    for verifier in verifying.verifiers.iter().filter(|v| !v.task_sent) {
                        untasked::note(
                            hc,
                            space,
                            worktree,
                            round.n,
                            "verifier",
                            &verifier.address,
                            verifier.first_message.clone(),
                            verifier.reason.as_deref(),
                            at,
                        )?;
                        untasked_wait = true;
                    }
                }
            }
        }

        // A worker that can't take its findings yet doesn't hold up the rest of the review.
        let handed = if judging {
            Handed::default()
        } else {
            hand_back(hc, space, space_id, worktree, &rounds, clock, lines, news)?
        };
        if !judging {
            *unsettled = unsettled_beside(space, worktree, &rounds)?;
        }
        let handing_back = !judging && !handed.all_went;
        // A reviewer that runs, or findings a worker hasn't got yet, mean the review goes on.
        let finished = |closed: &dyn Fn() -> anyhow::Result<Option<Closed>>| {
            if handing_back {
                return Ok(Advanced::Waiting { delivered: None });
            }
            let closed = if judging || handed.any_went {
                None
            } else {
                closed()?
            };
            Ok(Advanced::Done { closed })
        };

        let reads = running
            .iter()
            .find_map(|(role, address)| Some((role.reviewer()?, address)));
        if let Some((reviewer, address)) = reads {
            if delivered.is_some() {
                let reading = rounds
                    .last()
                    .map_or(String::new(), |last| format!(" round {}", last.n));
                lines.push(format!(
                    "review of {worktree}: the {} in terminal {address} still reads{reading}, so the delivery is read once it finishes",
                    reviewer.title()
                ));
            }
            return Ok(Advanced::Waiting { delivered: owed() });
        }

        let mut opened = None;
        // Whether the delivery changed nothing the latest round holds, so it opened none.
        let mut unchanged = false;
        if let Some(folder) = delivered {
            let review = review::start(space, space_id, folder, None, at)?;
            match (review.outcome, &review.round) {
                (Outcome::Opened, Some(round)) => opened = Some(round.n),
                (Outcome::Unchanged, Some(round)) => {
                    unchanged = true;
                    lines.push(format!(
                        "{}: nothing changed since it opened",
                        heading(worktree, round.n)
                    ));
                }
                _ => {
                    lines.push(review.to_text());
                    return finished(&|| {
                        let run = fixes::last_delivered(space, &git::root(folder)?)?;
                        Ok(run.map(|run| Closed {
                            run,
                            close: Close::Ready,
                            detail: match held_back::said(&review.held_back) {
                                Some(said) => format!("{}, and {said}", super::NO_CHANGE),
                                None => super::NO_CHANGE.to_string(),
                            },
                        }))
                    });
                }
            }
            rounds = space.review(worktree).read()?.records;
        }

        // A reviewer that runs, a verifier that judges, or findings on their way to a worker
        // mean the latest round isn't over, so it isn't a clean one yet.
        if !judging
            && !handing_back
            && !handed.any_went
            && let Some((wanted, last)) = read_again(space, worktree, &rounds)?
            && let Some(round) = review::again(space, space_id, &last.root, at)?
        {
            lines.push(format!(
                "{}: opened to read the same work again, because round {} found nothing to fix and a review ends after {wanted} clean rounds in a row",
                heading(worktree, round.n),
                last.n
            ));
            rounds.push(round);
        }

        let mut started = false;
        // A round's reviewers start together. One that's left is one that failed to start,
        // or one the base turns off.
        if let Some(latest) = rounds.last() {
            let heading = heading(worktree, latest.n);
            let all = reviewers::starting(space, worktree, latest.n)?;
            let mut fresh = true;
            let mut left = Vec::new();
            for reviewer in &all {
                if space.started(worktree, latest.n, *reviewer)
                    || reviewer_said_done(space, worktree, latest.n, *reviewer)?
                {
                    fresh = false;
                } else {
                    left.push(*reviewer);
                }
            }
            let mut off = Vec::new();
            let mut on = Vec::new();
            for reviewer in left {
                if reviewer_on(space, latest, reviewer)? {
                    on.push(reviewer);
                } else {
                    off.push(reviewer);
                }
            }
            // A round with no reviewer never ends, so the first of its list reads a round
            // whose every reviewer the base turns off.
            let kept_on = match off.first() {
                Some(first) if fresh && on.is_empty() => {
                    on.push(*first);
                    Some(off.remove(0))
                }
                _ => None,
            };
            // What's off is said once, when the round's first reviewer starts.
            if fresh || !on.is_empty() {
                for reviewer in &off {
                    lines.push(format!(
                        "{heading}: no {}, because the base's `{}` turns it off",
                        reviewer.title(),
                        checks::FILE
                    ));
                }
            }
            if let Some(reviewer) = kept_on {
                lines.push(format!(
                    "{heading}: the base's `{}` turns off every reviewer of the round, so the {} reads it: `\"review\": false` turns reviews off",
                    checks::FILE,
                    reviewer.title()
                ));
            }
            // `standards` starts last, so its brief names only the reviewers that started.
            on.sort_by_key(|reviewer| *reviewer == Reviewer::Standards);
            let mut before = Vec::new();
            let mut refused = None;
            for reviewer in on {
                let read =
                    reviewer::read(hc, space, space_id, worktree, &rounds, reviewer, &before);
                // A model Heelr refuses stops its own reviewer, and the others still start.
                if matches!(error_of(&read), Some(Error::Settings { .. })) {
                    refused = refused.or(read.err());
                    continue;
                }
                let reading = read.inspect_err(|_| {
                    if opened.is_some() && !started {
                        lines.push(format!("{heading}: opened"));
                    }
                })?;
                let mut line = format!("{heading}: {}", reading.started_line(&reviewer.title()));
                if !reading.task_sent {
                    let _ = write!(
                        line,
                        "\n{}",
                        task_not_sent(&reading.address, reading.reason.as_deref())
                    );
                }
                lines.push(line);
                // A reviewer that was taken on might have its task in its prompt, so it's
                // never typed twice.
                if !reading.task_sent && !reading.adopted {
                    untasked::note(
                        hc,
                        space,
                        worktree,
                        latest.n,
                        &reviewer.title(),
                        &reading.address,
                        reading.first_message.clone(),
                        reading.reason.as_deref(),
                        at,
                    )?;
                    untasked_wait = true;
                }
                started = true;
                before.push(reviewer);
            }
            if let Some(error) = refused {
                refusal = true;
                if opened.is_some() && !started {
                    lines.push(format!("{heading}: opened"));
                }
                return Err(error);
            }
        }
        if started {
            return finished(&|| Ok(None));
        }
        if let Some(n) = opened {
            lines.push(format!("{}: opened", heading(worktree, n)));
        }
        let advanced = finished(&|| close_saying_held_back(space, worktree, &rounds, unchanged))?;
        // No event says that the worker turned a change down, or had made it already.
        if matches!(advanced, Advanced::Done { closed: None })
            && !judging
            && debt::of(space, worktree, &rounds)?.is_watched
        {
            return Ok(Advanced::Waiting { delivered: None });
        }
        Ok(advanced)
    };
    match step() {
        // A task that waits is typed again at the next heartbeat, which needs the review owed.
        Ok(Advanced::Done { closed: None }) if untasked_wait => {
            Ok(Advanced::Waiting { delivered: None })
        }
        advanced => advanced.map_err(|error| (error, owed().filter(|_| !refusal))),
    }
}

/// Whether round `n` of the review of `worktree` is clean: a reviewer read it, every reviewer
/// that was started read it, and it has nothing for a worker to fix.
fn is_clean(space: &Space, worktree: &str, n: u32) -> anyhow::Result<bool> {
    let (threads, reviewers) = findings::threads(space, worktree, n)?;
    let mut any_read = false;
    for reviewer in reviewers::of_round(space, worktree, n)? {
        let said: Vec<_> = reviewers
            .iter()
            .filter(|done| done.reviewer == reviewer)
            .collect();
        if said.is_empty() {
            if space.started(worktree, n, reviewer) {
                return Ok(false);
            }
            continue;
        }
        if said.iter().all(|done| done.not_reviewed.is_some()) {
            return Ok(false);
        }
        any_read = true;
    }
    Ok(any_read && to_fix(space, worktree, n, &threads)?.is_empty())
}

/// The ones of `threads`, round `n`'s, that a worker must fix. One the engineer chose to leave
/// before it went to the worker isn't.
fn to_fix<'a>(
    space: &Space,
    worktree: &str,
    n: u32,
    threads: &'a [Judged],
) -> anyhow::Result<Vec<&'a Judged>> {
    let entries = findings::entries(space, worktree)?;
    let left = threads::decided(&entries, |made| made.action == Action::Leave);
    let written = fixes::written(space, worktree, n)?;
    let mut fixes = fixes::to_fix(threads);
    fixes.retain(|thread| thread.is_in(&written) || !thread.is_in(&left));
    Ok(fixes)
}

/// The threads whose fix the drover or a submission gave the worker, by id.
fn given(space: &Space, worktree: &str) -> anyhow::Result<BTreeSet<String>> {
    let entries = findings::entries(space, worktree)?;
    Ok(threads::all(&entries, &BTreeSet::new())
        .into_iter()
        .filter(|thread| thread.given_at.is_some())
        .flat_map(|thread| thread.ids)
        .collect())
}

/// The latest of `rounds`, with how many clean rounds in a row its review ends after,
/// when the round is clean and the review has fewer than that. Fresh reviewers then read
/// the same work again. A clean round counts with the latest only when it froze the same
/// work. `None` when `review.clean_rounds` is 1, and for a review no run was delivered
/// for, which is nobody's to end.
fn read_again(
    space: &Space,
    worktree: &str,
    rounds: &[Round],
) -> anyhow::Result<Option<(u32, Round)>> {
    let Some(last) = rounds.last() else {
        return Ok(None);
    };
    let wanted = clean_rounds(space, last)?;
    if wanted <= 1
        || fixes::last_delivered(space, &last.root)?.is_none()
        || lacks_reviewer(space, worktree, last)?
        || debt::of(space, worktree, rounds)?.is_owed()
    {
        return Ok(None);
    }
    let mut clean = 0;
    for round in rounds.iter().rev() {
        if !is_clean(space, worktree, round.n)?
            || !git::changes(&last.root, &round.snapshot, &last.snapshot)?.is_empty()
        {
            break;
        }
        clean += 1;
    }
    Ok((clean > 0 && clean < wanted).then(|| (wanted, last.clone())))
}

/// What [`hand_back`] did with the findings that must go back to a worker.
#[derive(Debug, Default, Clone)]
struct Handed {
    /// Whether none still waits for a worker that can't take it yet.
    all_went: bool,
    /// Whether a worker got findings in this step, so it has work in hand.
    any_went: bool,
}

/// The news that the worker of `run` didn't take `findings` from round `n`, for `reason`.
fn not_taken(run: String, findings: &[String], n: u32, reason: Option<&str>) -> Closed {
    Closed {
        detail: format!(
            "its worker didn't take {} from round {n}: {}",
            findings.join(", "),
            reason.unwrap_or("hc gave no reason")
        ),
        run,
        close: Close::Stopped,
    }
}

/// Hands the findings of each judged round of `rounds` back to the run's worker, unless
/// they went back already, and writes a line to `lines` for each. A round is judged when
/// none of its findings waits for a verifier to start. It says whether every round's
/// findings that must go back went, so a worker that can't take them yet is tried again,
/// and whether any went. Findings whose line the worker didn't take are written out, and
/// aren't sent again. A live worker gets [`unstarted::GRACE_MS`] to start a turn on its
/// line, and the review waits meanwhile. Then it writes the news that the review stopped
/// to `news`.
#[expect(
    clippy::too_many_arguments,
    reason = "`lines` and `news` carry what a step found past its errors"
)]
fn hand_back(
    hc: &impl Hc,
    space: &Space,
    space_id: &str,
    worktree: &str,
    rounds: &[Round],
    clock: &impl Clock,
    lines: &mut Vec<String>,
    news: &mut Option<Closed>,
) -> anyhow::Result<Handed> {
    let mut handed = Handed {
        all_went: true,
        ..Handed::default()
    };
    let sent_on = sent_on(space, worktree)?;
    let given = given(space, worktree)?;
    for round in rounds {
        let heading = heading(worktree, round.n);
        match unstarted::look(hc, space, space_id, worktree, round.n, clock.now())? {
            Some(Look::Waiting) => handed.all_went = false,
            Some(Look::Taken(line)) => {
                lines.push(format!(
                    "{heading}: run `{}` in terminal {} started a turn on the line that handed {} back",
                    line.run,
                    line.address,
                    line.findings.join(", ")
                ));
            }
            Some(Look::NotTaken(line)) => {
                lines.push(format!("{heading}: {}", line.not_taken()));
                let why = line.why();
                *news = Some(not_taken(line.run, &line.findings, round.n, Some(why)));
            }
            None => {}
        }
        let (threads, _) = findings::threads(space, worktree, round.n)?;
        let waiting = threads.iter().any(Judged::awaits_verdict);
        if waiting && !space.verifier_brief(worktree, round.n).exists() {
            continue;
        }
        // A finding that was confirmed after the round's others were written out goes too.
        let written = fixes::written(space, worktree, round.n)?;
        let mut fixes = to_fix(space, worktree, round.n, &threads)?;
        fixes.retain(|thread| thread.is_in(&written) || !thread.is_in(&given));
        let new: Vec<&Judged> = fixes
            .iter()
            .copied()
            .filter(|thread| !thread.is_in(&written))
            .collect();
        if new.is_empty() {
            continue;
        }
        // The worker has had its rounds, so these wait for the engineer.
        let allowed = rounds_allowed(space, round)?;
        if ran_out(space, worktree, &sent_on, round.n, allowed) {
            if let Some(run) = fixes::keep(space, worktree, round, &fixes)? {
                lines.push(format!(
                    "{heading}: kept {} for the engineer, because run `{run}` has had {}",
                    ids(&new),
                    count(allowed)
                ));
            }
            continue;
        }
        let going = new.iter().map(|thread| thread.finding.id.clone()).collect();
        let sent = match fixes::run_in(space, round)? {
            None => continue,
            // Read first, because a failure after `expect` would leave what it wrote.
            Some(run) => also_open(space, worktree, rounds, &fixes).and_then(|others| {
                let (going, at) = ((run, going), clock.now());
                let n = round.n;
                let expected = unstarted::expect(hc, space, space_id, worktree, n, going, at)?;
                Ok((expected, others))
            }),
        }
        .and_then(|(expected, others)| {
            let sent = fixes::hand_back(
                hc, space, space_id, worktree, round, &fixes, &others, &written, clock,
            );
            // A live worker might be slow to start its turn, so it gets the grace. One that
            // Heelr started again and that didn't take its task won't take it later.
            let grace = matches!(&sent, Ok(Some(back)) if !back.line_sent
                && back.reached == Reached::Live
                && unstarted::note(&expected, back, clock.now()).is_ok());
            // Kept until its replacement stands, so a watcher that ends in between leaves one.
            if !grace {
                expected.undo();
            }
            Ok((sent?, grace))
        });
        match sent {
            Ok((Some(back), grace)) => {
                let how = started_again(back.reached);
                let mut line = format!(
                    "{heading}: handed {} back to run `{}` in terminal {}{how}",
                    back.findings.join(", "),
                    back.run,
                    back.address
                );
                if grace {
                    line.push_str(
                        "\nits agent hasn't started a turn on the line yet, so the watcher looks again at each heartbeat",
                    );
                    handed.all_went = false;
                } else if !back.line_sent {
                    let _ = write!(
                        line,
                        "\n{}",
                        task_not_sent(&back.address, back.reason.as_deref())
                    );
                    *news = Some(not_taken(
                        back.run,
                        &back.findings,
                        round.n,
                        back.reason.as_deref(),
                    ));
                }
                lines.push(line);
                handed.any_went |= back.line_sent;
            }
            Ok((None, _)) => {}
            Err(error) if matches!(error.downcast_ref(), Some(Error::WorkerLeft { .. })) => {
                lines.push(format!(
                    "{heading}: {error}: unless an agent reports there first, Heelr ends that terminal at the next heartbeat and starts the worker again to take its findings"
                ));
                handed.all_went = false;
            }
            Err(error) => {
                lines.push(format!("{heading}: {error:#}"));
                handed.all_went = false;
            }
        }
    }
    Ok(handed)
}

/// The findings of the review of `worktree` that are still open and that `fixes` doesn't ask the
/// worker for. One it was given before is left out, because a `--fixed` on that settles it.
fn also_open(
    space: &Space,
    worktree: &str,
    rounds: &[Round],
    fixes: &[&Judged],
) -> anyhow::Result<Vec<Thread>> {
    let mut open = threads_of(space, worktree, rounds)?;
    open.retain(|thread| {
        thread.finding.is_some()
            && !thread.was_given
            && matches!(thread.group, Group::Decide | Group::Sending)
            && !fixes.iter().any(|fix| fix.finding.id == thread.id)
    });
    Ok(open)
}

/// What the engineer decides of each of `rounds` whose others go back. It leaves out a round with
/// nothing to fix, or one too many, because that ends the review and counts them.
fn unsettled_beside(
    space: &Space,
    worktree: &str,
    rounds: &[Round],
) -> anyhow::Result<Option<Unsettled>> {
    let sent = sent_on(space, worktree)?;
    let mut back = BTreeSet::new();
    for round in rounds {
        let (judged, _) = findings::threads(space, worktree, round.n)?;
        let allowed = rounds_allowed(space, round)?;
        if !to_fix(space, worktree, round.n, &judged)?.is_empty()
            && !ran_out(space, worktree, &sent, round.n, allowed)
        {
            back.insert(round.n);
        }
    }
    let Some(last) = rounds.last().filter(|_| !back.is_empty()) else {
        return Ok(None);
    };
    let findings: Vec<(String, u64)> = threads_of(space, worktree, rounds)?
        .into_iter()
        .filter(|thread| back.contains(&thread.round) && thread.is_unsettled())
        .filter_map(|thread| Some((thread.id, thread.finding?.finding.at)))
        .collect();
    let run = fixes::last_delivered(space, &last.root)?;
    let worktree = worktree.to_string();
    Ok(run.map(|run| Unsettled {
        run,
        worktree,
        findings,
    }))
}

/// Whether the `allowed` − 1 rounds before round `n` each have findings written out to fix, and
/// none is one of `sent_on`, so `n` is one too many. docs/review.md: "The watcher's part as built".
fn ran_out(space: &Space, worktree: &str, sent_on: &BTreeSet<u32>, n: u32, allowed: u32) -> bool {
    (1..allowed).all(|back| {
        n > back && !sent_on.contains(&(n - back)) && space.fixes(worktree, n - back).exists()
    })
}

/// The rounds of the review of `worktree` that the engineer finished by choosing something
/// to fix, or whose fix the drover passed on. A question, an approval, and `Leave it` alone
/// send nothing to fix.
fn sent_on(space: &Space, worktree: &str) -> anyhow::Result<BTreeSet<u32>> {
    let entries = findings::entries(space, worktree)?;
    Ok(entries
        .iter()
        .filter_map(|entry| match entry {
            Entry::Submission(sent) if sent.finish == Finish::Send => Some(sent.round),
            Entry::Decision(made) if made.is_passed_on() && made.action.is_fix() => {
                made.relayed.map(|relayed| relayed.round)
            }
            _ => None,
        })
        .collect())
}

/// The findings of `rounds` of the review of `worktree` that Heelr gave the run's worker to
/// fix, by id: the ones each round's file holds. A round whose findings Heelr kept for the
/// engineer has a file too, and none of its findings went.
pub(crate) fn handed_back(
    space: &Space,
    worktree: &str,
    rounds: &[Round],
) -> anyhow::Result<BTreeSet<String>> {
    handed_back_within(space, worktree, rounds, |round| {
        rounds_allowed(space, round)
    })
}

/// What [`handed_back`] gives, where `allowed` says how many rounds a round's review has.
pub(crate) fn handed_back_within(
    space: &Space,
    worktree: &str,
    rounds: &[Round],
    allowed: impl Fn(&Round) -> anyhow::Result<u32>,
) -> anyhow::Result<BTreeSet<String>> {
    let sent_on = sent_on(space, worktree)?;
    let mut handed = BTreeSet::new();
    for round in rounds {
        if !ran_out(space, worktree, &sent_on, round.n, allowed(round)?) {
            handed.extend(fixes::written(space, worktree, round.n)?);
        }
    }
    Ok(handed)
}

/// Every thread of the review of `worktree`, whose rounds are `rounds`.
///
/// # Errors
///
/// Returns [`Error::State`] when a log or a file of the review can't be read.
pub(crate) fn threads_of(
    space: &Space,
    worktree: &str,
    rounds: &[Round],
) -> anyhow::Result<Vec<Thread>> {
    let handed = handed_back(space, worktree, rounds)?;
    let threads = threads::all(&findings::entries(space, worktree)?, &handed);
    Ok(review::change_of(rounds).word(threads))
}

/// A number of rounds, such as `1 round` or `3 rounds`.
fn count(rounds: u32) -> String {
    if rounds == 1 {
        "1 round".to_string()
    } else {
        format!("{rounds} rounds")
    }
}

/// A number of findings, such as `1 finding` or `3 findings`.
fn findings(count: usize) -> String {
    match count {
        1 => "1 finding".to_string(),
        count => format!("{count} findings"),
    }
}

/// The ids of `threads`, such as `F3, F4`.
fn ids(threads: &[&Judged]) -> String {
    let ids: Vec<&str> = threads
        .iter()
        .map(|thread| thread.finding.id.as_str())
        .collect();
    ids.join(", ")
}

/// How the news says what the engineer decides because no verifier could.
const DECIDES: &str = "for the engineer to decide because a verifier couldn't tell";

/// The news `detail` of a review that ended, once the engineer has decided some of what a verifier
/// couldn't tell on, and `left` of those are still to decide.
pub(crate) fn decided_since(detail: &str, left: usize) -> String {
    let parts = detail.split_once(DECIDES);
    let Some((before, counted, after)) = parts.and_then(|(before, after)| {
        let (before, counted) = before.rsplit_once(", ")?;
        Some((before, counted, after))
    }) else {
        return detail.to_string();
    };
    match left {
        0 => format!("{before}{after}"),
        // A review that stopped names them after why it did, and not as part of a count.
        left if counted.starts_with("and ") => {
            format!("{before}, and {} {DECIDES}{after}", findings(left))
        }
        left => format!("{before}, {left} of them {DECIDES}{after}"),
    }
}

/// How the review of `worktree` ended, from its latest round. `None` while it goes on: no
/// reviewer finished the round, or its worker has the round's findings to fix. Its caller
/// has checked that no reviewer runs. `None` too when no run was delivered in the worktree,
/// so the review is nobody's news.
fn close(space: &Space, worktree: &str, rounds: &[Round]) -> anyhow::Result<Option<Closed>> {
    let Some(round) = rounds.last() else {
        return Ok(None);
    };
    let n = round.n;
    let (threads, reviewers) = findings::threads(space, worktree, n)?;
    // The first reviewer that didn't finish stops the review. A reviewer that was never
    // started, and said nothing, isn't one of the round's reviewers.
    let mut stopped = None;
    let mut any_said = false;
    for reviewer in reviewers::of_round(space, worktree, n)? {
        let said: Vec<_> = reviewers
            .iter()
            .filter(|done| done.reviewer == reviewer)
            .collect();
        let why = match said.last() {
            // A reviewer that was started and is gone, with no word that it finished.
            None if space.started(worktree, n, reviewer) => Some(format!(
                "the {} of round {n} ended before it finished",
                reviewer.title()
            )),
            None => None,
            Some(last) if said.iter().all(|done| done.not_reviewed.is_some()) => {
                any_said = true;
                Some(format!(
                    "the {} couldn't read round {n}: {}",
                    reviewer.title(),
                    last.not_reviewed.as_deref().unwrap_or_default()
                ))
            }
            Some(_) => {
                any_said = true;
                None
            }
        };
        stopped = stopped.or(why);
    }
    let fixes = to_fix(space, worktree, n, &threads)?;
    let given = given(space, worktree)?;
    let all_given = fixes.iter().all(|fix| fix.is_in(&given));
    let went = space.fixes(worktree, n).exists() || all_given;
    // The findings that aren't settled, in whatever round they were recorded. The worker might
    // have been given one and never answered it.
    let all = threads_of(space, worktree, rounds)?;
    let holding = |is: fn(&Thread) -> bool| {
        let of_reviewers = all.iter().filter(|thread| thread.finding.is_some());
        of_reviewers.filter(|thread| is(thread)).count()
    };
    let open = holding(|it| !matches!(it.group, Group::Settled | Group::Marked));
    let unsettled = holding(Thread::is_unsettled);
    let marked = holding(|it| it.group == Group::Marked);
    let mut still_open = match open {
        0 => String::new(),
        open => format!(", {} still open", findings(open)),
    };
    if unsettled > 0 {
        let _ = write!(still_open, ", {}{DECIDES}", of_them(unsettled, open));
    }
    if marked > 0 {
        let marked = findings(marked);
        let _ = write!(still_open, ", {marked} marked fixed by its worker");
    }
    // The worker turned each down, or was told to leave it.
    let left = |id| {
        all.iter()
            .any(|it| it.state == threads::LEFT && it.ids.contains(id))
    };
    let mut each = fixes.iter();
    let none_to_make = each.all(|fix| fix.declined() || left(&fix.finding.id));
    let allowed = rounds_allowed(space, round)?;
    let has_fixes = debt::of(space, worktree, rounds)?.is_owed();
    let (close, detail) = match stopped {
        Some(why) => (Close::Stopped, why),
        None if !any_said => return Ok(None),
        // Its next delivery opens the round that says whether they're fixed.
        None if has_fixes && none_to_make => return Ok(None),
        None if fixes.is_empty() => (
            Close::Ready,
            format!("round {n} found nothing to fix{still_open}"),
        ),
        None if went && none_to_make => (
            Close::Ready,
            format!("round {n} has nothing left for its worker to fix{still_open}"),
        ),
        // The worker was given each of them, whatever number of rounds it has had.
        None if all_given && has_fixes => return Ok(None),
        None if ran_out(space, worktree, &sent_on(space, worktree)?, n, allowed) => (
            Close::Stopped,
            format!(
                "round {n} still has {} to fix, and a review stops after {}: `Fix it` gives up to {allowed} more",
                findings(fixes.len()),
                count(allowed)
            ),
        ),
        // The worker has the findings, and its next delivery opens the next round.
        None if went => return Ok(None),
        None => (
            Close::Stopped,
            format!(
                "round {n} was started by hand, and has {} to fix",
                findings(fixes.len())
            ),
        ),
    };
    // What no verifier judged might be real, so the run isn't ready until the engineer decides it.
    let without = all.iter().filter(|it| it.lacks_verdict());
    let without: Vec<String> = without.map(|it| it.id.clone()).collect();
    let counted = close == Close::Ready;
    let (close, detail) = match without.as_slice() {
        [] => (close, detail),
        ids => (
            Close::Stopped,
            format!("{detail}, and no verifier judged {}", findings::joined(ids)),
        ),
    };
    // A review that stops says what else waits for the engineer. One with
    // nothing left to fix counted it.
    let detail = match unsettled {
        0 => detail,
        _ if counted => detail,
        unsettled => format!("{detail}, and {} {DECIDES}", findings(unsettled)),
    };
    Ok(fixes::last_delivered(space, &round.root)?.map(|run| Closed { run, close, detail }))
}

/// What [`close`] gives, with the new files held back named. A delivery that was `unchanged`
/// opens no round, so the review stops when it holds back a file the round didn't, or when its
/// worker still has a change to make.
fn close_saying_held_back(
    space: &Space,
    worktree: &str,
    rounds: &[Round],
    unchanged: bool,
) -> anyhow::Result<Option<Closed>> {
    let closed = close(space, worktree, rounds)?;
    let Some(round) = rounds.last() else {
        return Ok(closed);
    };
    let mut held_back = held_back::latest(space, worktree, round)?;
    if let Some(mut closed) = closed {
        if let Some(said) = held_back::said(&held_back) {
            closed.detail = format!("{}, and {said}", closed.detail);
        }
        return Ok(Some(closed));
    }
    // One that the round held back too, and that's as it was, isn't the worker's fix.
    held_back.retain(|file| !round.held_back.contains(file));
    let detail = match held_back::said(&held_back) {
        _ if !unchanged => return Ok(None),
        Some(said) => format!(
            "the delivery after round {} changed nothing a reviewer reads, and {said}. Its worker commits a file the work needs, or the engineer runs `heelr review start --include <path> --read`",
            round.n
        ),
        None => {
            let left = debt::of(space, worktree, rounds)?.left;
            if left.is_empty() {
                return Ok(None);
            }
            format!(
                "the delivery after round {} changed nothing, and its worker still has {} to fix",
                round.n,
                findings::joined(&left)
            )
        }
    };
    Ok(
        fixes::last_delivered(space, &round.root)?.map(|run| Closed {
            run,
            close: Close::Stopped,
            detail,
        }),
    )
}

/// The review's live reviewers, by role, each with its terminal's address.
fn reviewers_of(
    hc: &impl Hc,
    space_id: &str,
    worktree: &str,
) -> anyhow::Result<BTreeMap<ReviewRole, String>> {
    let mut running = BTreeMap::new();
    for terminal in live_terminals(hc, space_id)? {
        if let Some((role, of, _)) = named(&terminal.labels)
            && of == worktree
        {
            running.entry(role).or_insert(terminal.address);
        }
    }
    Ok(running)
}

/// Whether `reviewer` said it finished round `n`, whether or not it could read it.
fn reviewer_said_done(
    space: &Space,
    worktree: &str,
    n: u32,
    reviewer: Reviewer,
) -> anyhow::Result<bool> {
    let (_, reviewers) = findings::threads(space, worktree, n)?;
    Ok(reviewers.iter().any(|done| done.reviewer == reviewer))
}

/// Whether `round` kept a list of reviewers with one that hasn't started and that the base leaves
/// on, such as one whose model Heelr refuses.
pub(super) fn lacks_reviewer(space: &Space, worktree: &str, round: &Round) -> anyhow::Result<bool> {
    if !space.reviewers(worktree, round.n).is_file() {
        return Ok(false);
    }
    for reviewer in reviewers::of_round(space, worktree, round.n)? {
        if !space.started(worktree, round.n, reviewer)
            && !reviewer_said_done(space, worktree, round.n, reviewer)?
            && reviewer_on(space, round, reviewer)?
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The latest round that a reviewer read, with a finding no verifier judged or was started for.
/// Verifiers start once for a round, so the latest waits for a reviewer that couldn't start.
fn to_verify<'a>(
    space: &Space,
    worktree: &str,
    rounds: &'a [Round],
) -> anyhow::Result<Option<&'a Round>> {
    for round in rounds.iter().rev() {
        let (threads, reviewers) = findings::threads(space, worktree, round.n)?;
        let read = reviewers.iter().any(|done| done.not_reviewed.is_none());
        if !read {
            continue;
        }
        // A reviewer that was started and hasn't said it's done might record more.
        let reading = reviewers::of_round(space, worktree, round.n)?
            .into_iter()
            .any(|reviewer| {
                space.started(worktree, round.n, reviewer)
                    && !reviewers.iter().any(|done| done.reviewer == reviewer)
            });
        let latest = rounds.last().is_some_and(|last| last.n == round.n);
        if reading || (latest && lacks_reviewer(space, worktree, round)?) {
            return Ok(None);
        }
        let waiting = threads.iter().any(Judged::awaits_verdict);
        if waiting && !space.verifier_brief(worktree, round.n).exists() {
            return Ok(Some(round));
        }
        return Ok(None);
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::super::fixture::*;
    use super::*;

    use tempfile::TempDir;

    use super::super::{of_run, retry, turn_ended};
    use crate::ask::ask;
    use crate::comments::Said;
    use crate::decisions::{On, decide};
    use crate::findings::fixture::reply_as_asked;
    use crate::findings::{Proposal, Report, Severity};
    use crate::git::fixture::repository;
    use crate::hc::fake::FakeHc;
    use crate::record::Action;
    use crate::replies;
    use crate::reviewer::fixture::{a_finding, name_of, reviewed};
    use crate::state::write_whole;
    use crate::submit;

    #[test]
    fn decided_since_keeps_the_count_of_what_a_verifier_left_to_the_engineer_current() {
        let of = |who: &str| format!("round 2 found nothing to fix, 3 findings still open{who}");
        let marked = ", 1 finding marked fixed by its worker";
        let news = of(&format!(", 2 of them {DECIDES}{marked}"));

        assert_eq!(decided_since(&news, 0), of(marked));
        assert_eq!(
            decided_since(&news, 1),
            of(&format!(", 1 of them {DECIDES}{marked}"))
        );
        assert_eq!(decided_since(&of(marked), 0), of(marked));
    }

    #[test]
    fn decided_since_keeps_why_a_review_stopped_once_nothing_is_left_to_decide() {
        let (_state, repo, space) = stopped_with_one_kept();
        let other = Report {
            file: "more.txt".into(),
            ..on_line(1)
        };
        findings::record(&space, repo.path(), None, other, 9).unwrap();
        findings::fixture::cant_tell(&space, repo.path(), "F3", "run it", 9);
        let rounds = rounds_of(&space, &repo);
        let news = close(&space, &name_of(&repo), &rounds).unwrap().unwrap();

        let why = "round 3 still has 1 finding to fix, and a review stops after 3 rounds: `Fix it` gives up to 3 more";
        let of = |findings: &str| format!("{why}, and {findings} {DECIDES}");
        assert_eq!(news.detail, of("1 finding"));
        assert_eq!(decided_since(&news.detail, 1), news.detail);
        assert_eq!(decided_since(&of("2 findings"), 1), of("1 finding"));
        assert_eq!(decided_since(&news.detail, 0), why);
    }

    #[test]
    fn read_clean_is_false_while_a_reviewer_reads_and_true_once_each_has_finished() {
        let (state, repo) = (TempDir::new().unwrap(), repository());
        let space = Space::own(state.path(), "sp1").unwrap();
        std::fs::write(repo.path().join("work.txt"), "alpha\n").unwrap();
        deliver(&space, Some(repo.path()));
        of_run(&watcher(), &space, "sp1", "fix-anchors", 5);
        let round = rounds_of(&space, &repo).remove(0);
        let clean = || read_clean(&space, &name_of(&repo), &round).unwrap();

        let read = [Reviewer::Security, Reviewer::Adversary, Reviewer::Standards].map(|reviewer| {
            let before = clean();
            findings::done(&space, repo.path(), None, reviewer, None, 6).unwrap();
            before
        });

        assert_eq!(read, [false; 3]);
        assert!(clean());
    }

    #[test]
    fn read_clean_is_false_when_a_reviewer_could_not_read_the_round_or_never_started() {
        let (state, repo) = (TempDir::new().unwrap(), repository());
        let user = state.path().join("user.json");
        let space = Space::own(state.path(), "sp1")
            .unwrap()
            .with_settings(Some(user));
        let refused = r#"{"models": {"reviewers": {"security": "contoso/large"}}}"#;
        commit_settings(&repo, refused);
        std::fs::write(repo.path().join("work.txt"), "alpha\n").unwrap();
        deliver(&space, Some(repo.path()));
        let hc = watcher();
        of_run(&hc, &space, "sp1", "fix-anchors", 5);
        let round = rounds_of(&space, &repo).remove(0);
        let done = |reviewer, why| {
            findings::done(&space, repo.path(), None, reviewer, why, 6).unwrap();
            read_clean(&space, &name_of(&repo), &round).unwrap()
        };

        done(Reviewer::Adversary, None);
        let never_started = done(Reviewer::Standards, None);
        let could_not_read = done(Reviewer::Security, Some("the diff is too long"));

        assert_eq!(agents_of(&hc.launched.borrow()), ["adversary", "standards"]);
        assert!(!never_started);
        assert!(!could_not_read);
    }

    /// The lines the worker was sent, and the thread's group and state, once `first` has
    /// happened to F1, and F2 was then confirmed as the same defect and is the one shown.
    fn sent_once_joined(
        first: impl Fn(&FakeHc, &Space, &TempDir),
    ) -> (usize, crate::threads::Group, String) {
        let (_state, repo, space) = confirmed();
        let hc = with_worker();
        first(&hc, &space, &repo);
        findings::fixture::record_graver(&space, &repo, 11);
        findings::fixture::vote_same(&space, &repo, "F2", "F1", true);

        // By the second turn the shown one has gone, when neither had before.
        for at in [12, 13] {
            turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, at);
        }

        let threads = threads_of(&space, &name_of(&repo), &rounds_of(&space, &repo)).unwrap();
        assert_eq!(threads[0].ids, ["F2", "F1"]);
        let sent = hc.sent.borrow().len();
        (sent, threads[0].group, threads[0].state.clone())
    }

    #[test]
    fn a_defect_goes_to_the_worker_once_whichever_of_its_findings_shows() {
        use crate::threads::Group;
        let end_turn = |hc: &FakeHc, space: &Space, repo: &TempDir| {
            turn_ended(hc, space, "sp1", &verifier_of(repo), None, 9);
        };

        let none_sent = sent_once_joined(|_, _, _| {});
        let merged_sent = sent_once_joined(end_turn);
        let answered = sent_once_joined(|hc, space, repo| {
            end_turn(hc, space, repo);
            let fixed = findings::Proposal::Fixed;
            reply_as_asked(space, repo.path(), "F1", fixed, "reads it", 10).unwrap();
        });

        let has_it = || "the worker has it to fix".to_string();
        assert_eq!(
            [none_sent, merged_sent, answered],
            [
                (1, Group::Waiting, has_it()),
                (1, Group::Waiting, has_it()),
                (1, Group::Settled, "fixed".to_string()),
            ]
        );
    }

    #[test]
    fn handed_back_gives_what_went_to_the_worker_and_nothing_kept_for_the_engineer() {
        let (_state, repo, space) = stopped_with_one_kept();
        let rounds = rounds_of(&space, &repo);

        let handed = handed_back(&space, &name_of(&repo), &rounds).unwrap();

        // Round 3 has a file that holds F2, which waits for the engineer.
        assert!(space.fixes(&name_of(&repo), 3).exists());
        assert_eq!(handed, BTreeSet::from(["F1".to_string()]));
    }

    #[test]
    fn ran_out_needs_findings_written_out_in_each_of_the_two_rounds_before() {
        let (_state, repo, space) = reviewed();
        let name = name_of(&repo);
        write_whole(&space.fixes(&name, 1), "fixes").unwrap();
        write_whole(&space.fixes(&name, 2), "fixes").unwrap();
        write_whole(&space.fixes(&name, 4), "fixes").unwrap();

        let out: Vec<bool> = (1..=6)
            .map(|n| ran_out(&space, &name, &BTreeSet::new(), n, 3))
            .collect();

        // Round 3 follows two such rounds. Round 3 itself had nothing to fix, so the
        // count starts again, and rounds 4 to 6 each have a round before with none.
        assert_eq!(out, [false, false, true, false, false, false]);
    }

    #[test]
    fn ran_out_counts_again_after_a_round_the_engineer_sent_on() {
        let (_state, repo, space) = reviewed();
        let name = name_of(&repo);
        for n in 1..=6 {
            write_whole(&space.fixes(&name, n), "fixes").unwrap();
        }

        let out = [1, 3].map(|allowed| {
            (1..=7)
                .filter(|n| ran_out(&space, &name, &BTreeSet::from([3]), *n, allowed))
                .collect::<Vec<u32>>()
        });

        // Round 3 still reads as the one that stopped, and rounds 4 to 6 are three more.
        assert_eq!(out, [vec![1, 2, 3, 4, 5, 6, 7], vec![3, 6, 7]]);
    }

    /// The rounds sent on, and the findings handed to the worker, once `says` has had the
    /// engineer speak of F2, which a review that stopped at round 3 kept.
    fn after(says: impl Fn(&FakeHc, &Space, &Path)) -> (Vec<u32>, Vec<String>) {
        let (_state, repo, space) = stopped_with_one_kept();
        says(&with_worker(), &space, repo.path());
        let name = name_of(&repo);
        let handed = handed_back(&space, &name, &rounds_of(&space, &repo)).unwrap();
        let sent_on = sent_on(&space, &name).unwrap();
        (Vec::from_iter(sent_on), Vec::from_iter(handed))
    }

    #[test]
    fn sent_on_holds_a_round_only_once_a_choice_to_fix_was_sent() {
        let choose = |space: &Space, folder: &Path, action| {
            decide(space, folder, "F2", Some((action, None, None)), 10).unwrap();
        };

        let nothing = after(|_, _, _| {});
        let asked = after(|hc, space, folder| {
            let on = Some(On::from("F2"));
            ask(hc, space, "sp1", folder, on, Said::default(), 10).unwrap();
        });
        let approved = after(|hc, space, folder| {
            submit::fixture::approve(hc, space, folder, 11).unwrap();
        });
        let left = after(|hc, space, folder| {
            choose(space, folder, Action::Leave);
            submit::fixture::approve(hc, space, folder, 11).unwrap();
        });
        let not_sent = after(|_, space, folder| choose(space, folder, Action::Fix));
        let fixed = after(|hc, space, folder| {
            choose(space, folder, Action::Fix);
            submit::fixture::send(hc, space, folder, 11).unwrap();
        });

        // Round 3 reads as one kept for the engineer whatever they said.
        let handed = vec!["F1".to_string()];
        for said in [nothing, asked, approved, left, not_sent] {
            assert_eq!(said, (vec![], handed.clone()));
        }
        assert_eq!(fixed, (vec![3], handed));
    }

    #[test]
    fn a_review_sent_on_after_it_stopped_goes_on_for_three_more_rounds_and_stops_again() {
        let (_state, repo, space) = stopped_with_one_kept();
        let hc = with_worker();
        decide(
            &space,
            repo.path(),
            "F2",
            Some((Action::Fix, None, None)),
            10,
        )
        .unwrap();
        submit::fixture::send(&hc, &space, repo.path(), 11).unwrap();
        hc.sent.borrow_mut().clear();

        // Each round has one confirmed finding, on the line the round changed.
        let rounds = [(4, "F3"), (5, "F4"), (6, "F5")].map(|(n, id)| {
            let at = u64::from(n) * 10;
            next_round(&space, &repo, at);
            let changed = Report {
                file: "more.txt".to_string(),
                ..on_line(1)
            };
            findings::record(&space, repo.path(), None, changed, at + 1).unwrap();
            findings::done(&space, repo.path(), None, Reviewer::Standards, None, at + 2).unwrap();
            write_whole(&space.verifier_brief(&name_of(&repo), n), "brief").unwrap();
            findings::fixture::vote(&space, repo.path(), id, true, "traced it", false, at + 3)
                .unwrap();
            let said = turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, at + 4);
            (hc.sent.borrow().len(), said.closed)
        });

        let stopped = closed(
            Close::Stopped,
            "round 6 still has 1 finding to fix, and a review stops after 3 rounds: `Fix it` gives up to 3 more",
        );
        assert_eq!(rounds, [(1, None), (2, None), (2, stopped)]);
    }

    /// Chooses `action` on `id` in the review pane.
    fn choose(space: &Space, repo: &TempDir, id: &str, action: Action) {
        decide(space, repo.path(), id, Some((action, None, None)), 5).unwrap();
    }

    /// Records in the drover's terminal that `action` on `id` was passed on.
    fn pass_on(space: &Space, repo: &TempDir, id: &str, action: Action) {
        let relay = crate::decisions::Relay {
            action,
            words: "y".to_string(),
            passed_on: true,
        };
        crate::decisions::relay(space, repo.path(), id, &relay, 5).unwrap();
    }

    #[test]
    fn hand_back_leaves_out_a_finding_the_engineer_left_and_says_there_is_nothing_to_fix() {
        let (_state, repo, space) = confirmed();
        choose(&space, &repo, "F1", Action::Leave);
        let hc = with_worker();

        let said = turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, 9);

        assert_eq!(*hc.sent.borrow(), []);
        assert_eq!(
            said.closed,
            closed(
                Close::Ready,
                "round 1 found nothing to fix, 1 finding still open"
            )
        );
    }

    #[test]
    fn hand_back_sends_the_rounds_other_findings_beside_one_left_through_the_drover() {
        let (_state, repo, space) = confirmed();
        findings::record(&space, repo.path(), None, on_line(1), 5).unwrap();
        findings::fixture::vote(&space, repo.path(), "F2", true, "traced it", false, 5).unwrap();
        pass_on(&space, &repo, "F1", Action::Leave);

        turn_ended(&with_worker(), &space, "sp1", &verifier_of(&repo), None, 9);

        let went = fixes::written(&space, &name_of(&repo), 1).unwrap();
        assert_eq!(went, BTreeSet::from(["F2".to_string()]));
    }

    #[test]
    fn hand_back_sends_a_finding_whose_leave_was_undone() {
        let (_state, repo, space) = confirmed();
        choose(&space, &repo, "F1", Action::Leave);
        let hc = with_worker();
        turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, 9);

        decide(&space, repo.path(), "F1", None, 10).unwrap();
        turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, 11);

        assert_eq!(hc.sent.borrow().len(), 1);
    }

    #[test]
    fn hand_back_leaves_out_a_defect_left_under_another_of_its_findings() {
        let (sent, group, _) = sent_once_joined(|_, space, repo| {
            choose(space, repo, "F1", Action::Leave);
        });

        assert_eq!((sent, group), (0, Group::Sending));
    }

    #[test]
    fn hand_back_keeps_a_finding_left_after_it_went_when_another_is_confirmed_late() {
        let (_state, repo, space, hc) = handed_back_with_one_not_judged();
        choose(&space, &repo, "F1", Action::Leave);
        findings::fixture::vote(&space, repo.path(), "F2", true, "traced it", false, 10).unwrap();

        turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, 11);

        let went = fixes::written(&space, &name_of(&repo), 1).unwrap();
        assert_eq!(went, BTreeSet::from(["F1".to_string(), "F2".to_string()]));
    }

    #[test]
    fn a_fix_the_drover_passed_on_is_not_handed_back_and_the_round_waits_for_it() {
        let (_state, repo, space) = confirmed();
        pass_on(&space, &repo, "F1", Action::Fix);
        let hc = with_worker();

        let said = turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, 9);

        assert_eq!(*hc.sent.borrow(), []);
        assert_eq!(said.closed, None);
        assert!(!space.fixes(&name_of(&repo), 1).exists());
    }

    #[test]
    fn a_fix_passed_on_as_the_rounds_run_out_does_not_stop_the_review() {
        let (_state, repo, space) = third_round_confirmed();
        pass_on(&space, &repo, "F2", Action::Fix);

        let said = turn_ended(&with_worker(), &space, "sp1", &verifier_of(&repo), None, 9);

        assert_eq!(said.closed, None);
        assert!(!space.fixes(&name_of(&repo), 3).exists());
    }

    #[test]
    fn a_fix_passed_on_after_the_rounds_ran_out_starts_their_count_again() {
        let (rounds, handed) = after(|_, space, folder| {
            let relay = crate::decisions::Relay {
                action: Action::Fix,
                words: "y".to_string(),
                passed_on: true,
            };
            crate::decisions::relay(space, folder, "F2", &relay, 10).unwrap();
        });

        assert_eq!((rounds, handed), (vec![3], vec!["F1".to_string()]));
    }

    /// How a clean round that opened by hand ends the review, once `decides` ran in round 1 with
    /// F1 confirmed, and how the worker's next delivery then ends it.
    fn ends_after(decides: impl Fn(&FakeHc, &Space, &TempDir)) -> [Option<Close>; 2] {
        let (_state, repo, space) = confirmed();
        let hc = with_worker();
        decides(&hc, &space, &repo);
        include_and_find_nothing(&space, &repo, 11);

        let clean = turn_ended(&hc, &space, "sp1", &reviewer_of(&repo), None, 12);
        deliver_at(&space, Some(repo.path()), 13);
        let delivered = of_run(&hc, &space, "sp1", "fix-anchors", 14);

        [clean, delivered].map(|said| said.closed.map(|closed| closed.close))
    }

    #[test]
    fn a_clean_round_waits_for_a_fix_the_drover_passed_on_until_the_next_delivery() {
        let ends = ends_after(|_, space, repo| pass_on(space, repo, "F1", Action::Fix));

        assert_eq!(ends, [None, Some(Close::Ready)]);
    }

    #[test]
    fn a_clean_round_waits_for_no_finding_the_drover_left() {
        let ends = ends_after(|_, space, repo| pass_on(space, repo, "F1", Action::Leave));

        assert_eq!(ends[0], Some(Close::Ready));
    }

    #[test]
    fn a_clean_round_waits_for_no_finding_left_before_the_others_went() {
        let ends = ends_after(|hc, space, repo| {
            choose(space, repo, "F1", Action::Leave);
            turn_ended(hc, space, "sp1", &verifier_of(repo), None, 9);
        });

        assert_eq!(ends[0], Some(Close::Ready));
    }

    #[test]
    fn a_passed_on_fix_the_worker_turned_down_holds_no_review_open() {
        let ends = ends_after(|_, space, repo| {
            pass_on(space, repo, "F1", Action::Fix);
            reply_as_asked(space, repo.path(), "F1", Proposal::Wontfix, "no", 10).unwrap();
        });

        assert_eq!(ends[0], Some(Close::Ready));
    }

    #[test]
    fn a_passed_on_fix_from_before_the_last_delivery_is_not_owed() {
        let ends = ends_after(|_, space, repo| {
            pass_on(space, repo, "F1", Action::Fix);
            deliver_at(space, Some(repo.path()), 10);
        });

        assert_eq!(ends[0], Some(Close::Ready));
    }

    fn say_fixed(space: &Space, repo: &TempDir, at: u64) {
        reply_as_asked(space, repo.path(), "F1", Proposal::Fixed, "done", at).unwrap();
    }

    #[test]
    fn a_clean_round_waits_for_no_passed_on_fix_the_delivered_work_already_has() {
        // Whatever the engineer has decided since and not sent, which changes nothing yet.
        let ends = [None, Some(Action::Fix), Some(Action::Leave)].map(|unsent| {
            ends_after(|_, space, repo| {
                deliver_a_fix(space, repo, 4);
                pass_on(space, repo, "F1", Action::Fix);
                if let Some(action) = unsent {
                    decide(space, repo.path(), "F1", Some((action, None, None)), 10).unwrap();
                }
                say_fixed(space, repo, 10);
            })
        });

        assert_eq!(ends.map(|ends| ends[0]), [Some(Close::Ready); 3]);
    }

    #[test]
    fn a_clean_round_does_not_end_on_a_fix_no_delivery_can_have() {
        let ends = ends_after(|_, space, repo| {
            deliver_tree(space, repo, 4);
            pass_on(space, repo, "F1", Action::Fix);
            say_fixed(space, repo, 10);
        });

        assert_eq!(ends, [None, Some(Close::Ready)]);
    }

    #[test]
    fn a_clean_round_waits_for_a_passed_on_fix_that_is_made_and_not_delivered() {
        let ends = ends_after(|_, space, repo| {
            deliver_tree(space, repo, 4);
            pass_on(space, repo, "F1", Action::Fix);
            std::fs::write(repo.path().join("work.txt"), "alpha\ngamma\n").unwrap();
            say_fixed(space, repo, 10);
        });

        assert_eq!(ends, [None, Some(Close::Ready)]);
    }

    #[test]
    fn a_review_ends_at_a_heartbeat_once_the_worker_says_the_work_had_a_passed_on_fix() {
        let (_state, repo, space) = confirmed();
        let hc = with_worker();
        deliver_a_fix(&space, &repo, 4);
        pass_on(&space, &repo, "F1", Action::Fix);
        include_and_find_nothing(&space, &repo, 11);

        let clean = turn_ended(&hc, &space, "sp1", &reviewer_of(&repo), None, 12);
        let owed = clean.owed.unwrap();
        let waits = retry(&hc, &space, "sp1", &owed, 13);
        say_fixed(&space, &repo, 14);
        let said = retry(&hc, &space, "sp1", &owed, 15);

        assert_eq!(clean.closed, None);
        assert_eq!((waits.closed, waits.owed.as_ref()), (None, Some(&owed)));
        assert_eq!(said.closed.map(|it| it.close), Some(Close::Ready));
        assert_eq!(said.owed, None);
    }

    type Decides<'a> = &'a dyn Fn(&Space, &TempDir);

    #[test]
    fn a_clean_round_waits_for_a_passed_on_fix_whatever_was_decided_since_and_has_not_gone() {
        let again = |space: &Space, repo: &TempDir| {
            let relay = crate::decisions::Relay {
                action: Action::Fix,
                words: "y, and the other one".to_string(),
                passed_on: false,
            };
            crate::decisions::relay(space, repo.path(), "F2", &relay, 6).unwrap();
        };
        let since: [Decides; 3] = [
            &again,
            &|space, repo| choose(space, repo, "F2", Action::Fix),
            &|space, repo| choose(space, repo, "F2", Action::Leave),
        ];

        let ends = since.map(|decides| {
            ends_after(|_, space, repo| {
                // Heelr hands back no finding under `should`, so only the drover gave it.
                let report = Report {
                    severity: Severity::Consider,
                    ..on_line(1)
                };
                findings::record(space, repo.path(), None, report, 5).unwrap();
                findings::fixture::vote(space, repo.path(), "F2", true, "traced it", false, 5)
                    .unwrap();
                pass_on(space, repo, "F1", Action::Leave);
                pass_on(space, repo, "F2", Action::Fix);
                decides(space, repo);
            })
        });

        assert_eq!(ends, [const { [None, Some(Close::Ready)] }; 3]);
    }

    #[test]
    fn a_clean_round_waits_for_no_fix_the_drover_then_told_the_worker_to_leave() {
        let ends = ends_after(|_, space, repo| {
            pass_on(space, repo, "F1", Action::Fix);
            pass_on(space, repo, "F1", Action::Leave);
        });

        assert_eq!(ends[0], Some(Close::Ready));
    }

    #[test]
    fn hand_back_leaves_out_a_passed_on_fix_that_was_decided_again_and_has_not_gone() {
        let (_state, repo, space) = confirmed();
        pass_on(&space, &repo, "F1", Action::Fix);
        choose(&space, &repo, "F1", Action::Fix);
        let hc = with_worker();

        let said = turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, 9);

        assert_eq!(*hc.sent.borrow(), []);
        assert_eq!(said.closed, None);
    }

    #[test]
    fn hand_back_sends_a_passed_on_fix_the_worker_was_told_to_leave_once_it_is_chosen_again() {
        let told: [Decides; 2] = [
            &|space, repo| pass_on(space, repo, "F1", Action::Leave),
            &|space, repo| {
                // A review with nothing to fix is approved and not sent.
                findings::record(space, repo.path(), None, on_line(1), 5).unwrap();
                choose(space, repo, "F2", Action::Fix);
                choose(space, repo, "F1", Action::Leave);
                submit::fixture::send(&with_worker(), space, repo.path(), 6).unwrap();
            },
        ];

        let went = told.map(|leaves| {
            let (_state, repo, space) = confirmed();
            pass_on(&space, &repo, "F1", Action::Fix);
            leaves(&space, &repo);
            choose(&space, &repo, "F1", Action::Fix);
            turn_ended(&with_worker(), &space, "sp1", &verifier_of(&repo), None, 9);
            fixes::written(&space, &name_of(&repo), 1)
                .unwrap()
                .contains("F1")
        });

        assert_eq!(went, [true; 2]);
    }

    #[test]
    fn hand_back_leaves_out_a_fix_a_submission_gave_the_worker() {
        let before: [Decides; 2] = [&|_, _| {}, &|space, repo| {
            pass_on(space, repo, "F1", Action::Fix);
            pass_on(space, repo, "F1", Action::Leave);
        }];

        let went = before.map(|decides| {
            let (_state, repo, space) = confirmed();
            let hc = with_worker();
            decides(&space, &repo);
            choose(&space, &repo, "F1", Action::Fix);
            submit::fixture::send(&hc, &space, repo.path(), 6).unwrap();
            hc.sent.borrow_mut().clear();
            say_fixed(&space, &repo, 7);
            deliver_at(&space, Some(repo.path()), 8);
            of_run(&hc, &space, "sp1", "fix-anchors", 9);
            hc.sent.borrow().len()
        });

        assert_eq!(went, [0; 2]);
    }

    #[test]
    fn a_clean_round_waits_for_a_fix_the_engineer_sent_until_the_next_delivery() {
        let (_state, repo, space) = stopped_with_one_kept();
        let hc = with_worker();
        choose(&space, &repo, "F2", Action::Fix);
        submit::fixture::send(&hc, &space, repo.path(), 10).unwrap();
        include_and_find_nothing(&space, &repo, 11);

        let clean = turn_ended(&hc, &space, "sp1", &reviewer_of(&repo), None, 12);
        deliver_at(&space, Some(repo.path()), 13);
        let delivered = of_run(&hc, &space, "sp1", "fix-anchors", 14);

        assert_eq!(clean.closed, None);
        assert_eq!(delivered.closed.map(|it| it.close), Some(Close::Ready));
    }

    #[test]
    fn a_review_stops_again_when_the_delivery_after_a_sent_fix_changes_nothing() {
        let (_state, repo, space) = stopped_with_one_kept();
        let hc = with_worker();
        choose(&space, &repo, "F2", Action::Fix);
        submit::fixture::send(&hc, &space, repo.path(), 10).unwrap();
        deliver_at(&space, Some(repo.path()), 11);

        let said = of_run(&hc, &space, "sp1", "fix-anchors", 12);

        assert_eq!(said.closed.map(|it| it.close), Some(Close::Stopped));
    }

    /// The review of `fix-anchors`, whose round 1 has F1, a `must` its verifier can't tell on.
    fn cant_tell() -> (TempDir, TempDir, Space) {
        let (state, repo, space) = reviewed();
        deliver_tree(&space, &repo, 0);
        findings::record(&space, repo.path(), None, a_finding(), 2).unwrap();
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 3).unwrap();
        write_whole(&space.verifier_brief(&name_of(&repo), 1), "brief").unwrap();
        findings::fixture::cant_tell(&space, repo.path(), "F1", "run it in fish", 4);
        (state, repo, space)
    }

    /// The line at the top of the review.
    fn line_of(space: &Space, repo: &TempDir) -> String {
        let rounds = rounds_of(space, repo);
        let (_, standing) = crate::finish::read(space, &name_of(repo), &rounds).unwrap();
        standing.line
    }

    /// The brief of the standards reviewer of round `n`.
    fn brief_of(space: &Space, repo: &TempDir, n: u32) -> String {
        let path = space.reviewer_brief(&name_of(repo), n, Reviewer::Standards);
        std::fs::read_to_string(path).unwrap()
    }

    /// Delivers a change as `fix-anchors`, and has the watcher open its round.
    fn deliver_the_next(hc: &FakeHc, space: &Space, repo: &TempDir, at: u64) {
        deliver_a_fix(space, repo, at);
        of_run(hc, space, "sp1", "fix-anchors", at + 1);
    }

    #[test]
    fn a_must_no_verifier_could_settle_waits_for_the_engineer_and_goes_to_nobody_else() {
        let (_state, repo, space) = cant_tell();
        let hc = with_worker();

        let ended = turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, 9);
        let line = line_of(&space, &repo);
        deliver_the_next(&hc, &space, &repo, 10);
        let brief = brief_of(&space, &repo, 2);

        assert!(
            ended.line.contains(", round 1: 1 can't tell"),
            "{}",
            ended.line
        );
        assert_eq!(
            ended.closed,
            closed(
                Close::Ready,
                "round 1 found nothing to fix, 1 finding still open, for the engineer to decide because a verifier couldn't tell"
            )
        );
        assert_eq!(hc.sent.borrow().len(), 0);
        assert!(!agents_of(&hc.launched.borrow()).contains(&"verifier".to_string()));
        assert_eq!(
            line,
            "1 for you to decide, because a verifier couldn't tell"
        );
        assert!(!brief.contains("## Findings no verifier judged"), "{brief}");
        let (_, settled) = brief.split_once("## Findings from earlier rounds").unwrap();
        assert!(
            settled.contains("\n- F1 must (can't tell) work.txt:2 beta is never read\n"),
            "{brief}"
        );
    }

    #[test]
    fn news_and_line_say_how_many_of_the_open_ones_no_verifier_could_settle() {
        let (_state, repo, space) = cant_tell();
        for line in [1, 2] {
            let other = Report {
                severity: Severity::Consider,
                ..on_line(line)
            };
            findings::record(&space, repo.path(), None, other, 4).unwrap();
        }
        findings::fixture::vote(&space, repo.path(), "F2", true, "traced it", false, 5).unwrap();
        findings::fixture::cant_tell(&space, repo.path(), "F3", "ask", 5);

        let ended = turn_ended(&with_worker(), &space, "sp1", &verifier_of(&repo), None, 9);

        assert_eq!(
            ended.closed,
            closed(
                Close::Ready,
                "round 1 found nothing to fix, 3 findings still open, 1 of them for the engineer to decide because a verifier couldn't tell"
            )
        );
        assert_eq!(
            line_of(&space, &repo),
            "3 for you to decide, 1 of them because a verifier couldn't tell"
        );
    }

    #[test]
    fn a_review_that_stops_also_says_what_no_verifier_could_settle() {
        let (_state, repo, space) = third_round_confirmed();
        let other = Report {
            file: "more.txt".to_string(),
            ..on_line(1)
        };
        findings::record(&space, repo.path(), None, other, 8).unwrap();
        findings::fixture::cant_tell(&space, repo.path(), "F3", "ask", 8);

        let ended = turn_ended(&watcher(), &space, "sp1", &verifier_of(&repo), None, 9);

        assert_eq!(
            ended.closed,
            closed(
                Close::Stopped,
                "round 3 still has 1 finding to fix, and a review stops after 3 rounds: `Fix it` gives up to 3 more, and 1 finding for the engineer to decide because a verifier couldn't tell"
            )
        );
    }

    /// A review whose round 1 handed F1 to the worker, and left F2, a `consider`, open.
    fn handed_back_beside_an_open_one() -> (TempDir, TempDir, Space, FakeHc) {
        let (state, repo, space) = confirmed();
        let other = Report {
            severity: Severity::Consider,
            summary: "alpha has no comment".to_string(),
            ..on_line(1)
        };
        findings::record(&space, repo.path(), None, other, 4).unwrap();
        findings::fixture::vote(&space, repo.path(), "F2", true, "traced it", false, 5).unwrap();
        let hc = with_worker();
        turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, 9);
        (state, repo, space, hc)
    }

    fn says_fixed(space: &Space, repo: &TempDir, id: &str, at: u64) {
        let fixed = findings::Proposal::Fixed;
        replies::reply(space, repo.path(), id, fixed, "the same change", None, at).unwrap();
    }

    #[test]
    fn a_fix_that_covers_an_older_finding_marks_it_and_the_next_round_checks_the_mark() {
        let (_state, repo, space, hc) = handed_back_beside_an_open_one();
        let file = std::fs::read_to_string(space.fixes(&name_of(&repo), 1)).unwrap();

        says_fixed(&space, &repo, "F1", 10);
        says_fixed(&space, &repo, "F2", 10);
        let line = line_of(&space, &repo);
        deliver_the_next(&hc, &space, &repo, 11);
        let brief = brief_of(&space, &repo, 2);
        for reviewer in [Reviewer::Security, Reviewer::Adversary, Reviewer::Standards] {
            findings::done(&space, repo.path(), None, reviewer, None, 13).unwrap();
        }
        let ended = turn_ended(&hc, &space, "sp1", &reviewer_of(&repo), None, 14);

        let (asked, others) = file
            .split_once("## Still open, and not yours to fix")
            .unwrap();
        assert!(
            asked.contains("### F1: must") && !asked.contains("F2"),
            "{file}"
        );
        assert!(
            others.contains("\n- **F2** at `work.txt:1`: alpha has no comment\n")
                && !others.contains("F1"),
            "{file}"
        );
        assert_eq!(
            line,
            "1 fixed since round 1 · 1 marked fixed by the worker · the worker has its fixes to deliver · nothing for you to decide"
        );
        let (_, claims) = brief
            .split_once("## Findings the worker says it also fixed")
            .unwrap();
        assert!(
            claims.contains(
                "\n- F2 consider (confirmed) work.txt:1 alpha has no comment\n  - The worker marked it fixed: the same change\n"
            ),
            "{brief}"
        );
        assert_eq!(brief.matches("- F2 ").count(), 1, "{brief}");
        assert_eq!(
            ended.closed,
            closed(
                Close::Ready,
                "round 2 found nothing to fix, 1 finding marked fixed by its worker"
            )
        );
    }

    #[test]
    fn also_open_leaves_out_a_finding_the_worker_was_given_and_declined() {
        let (_state, repo, space, _) = handed_back_beside_an_open_one();
        let declines = findings::Proposal::Wontfix;
        reply_as_asked(&space, repo.path(), "F1", declines, "it's read", 10).unwrap();

        let rounds = rounds_of(&space, &repo);
        let others = also_open(&space, &name_of(&repo), &rounds, &[]).unwrap();

        let ids: Vec<&str> = others.iter().map(|thread| thread.id.as_str()).collect();
        assert_eq!(ids, ["F2"]);
    }

    #[test]
    fn hand_back_expects_nothing_of_the_worker_when_the_open_findings_cannot_be_read() {
        let (_state, repo, space) = confirmed();
        next_round(&space, &repo, 5);
        let (name, rounds) = (name_of(&repo), rounds_of(&space, &repo));
        // Round 2's file is read only once round 1's findings are about to go.
        std::fs::create_dir_all(space.fixes(&name, 2)).unwrap();
        let (hc, mut lines) = (with_worker(), Vec::new());

        let handed = hand_back(
            &hc, &space, "sp1", &name, &rounds, &9, &mut lines, &mut None,
        );

        handed.unwrap_err();
        assert_eq!(*hc.sent.borrow(), [], "{lines:?}");
        assert!(!space.unstarted(&name, 1).exists());
    }

    #[test]
    fn a_marked_finding_that_is_left_before_a_reviewer_records_it_again_stays_left() {
        let (_state, repo, space, _) = handed_back_beside_an_open_one();
        says_fixed(&space, &repo, "F2", 10);
        next_round(&space, &repo, 11);
        let report = Report {
            marked: replies::marked,
            ..on_line(1)
        };

        pass_on(&space, &repo, "F2", Action::Leave);
        let recorded = findings::record(&space, repo.path(), None, report, 12).unwrap();

        assert_eq!(recorded.known.map(|(id, _)| id), Some("F2".to_string()));
    }

    #[test]
    fn a_reviewer_can_record_again_what_the_worker_marked_fixed_and_not_what_it_was_asked_to_fix() {
        let (_state, repo, space, _) = handed_back_beside_an_open_one();
        says_fixed(&space, &repo, "F1", 10);
        says_fixed(&space, &repo, "F2", 10);
        next_round(&space, &repo, 11);

        let again = [1, 2].map(|line| {
            let report = Report {
                marked: replies::marked,
                ..on_line(line)
            };
            let recorded = findings::record(&space, repo.path(), None, report, 12);
            recorded.unwrap().finding.map(|finding| finding.id)
        });

        assert_eq!(again, [Some("F3".to_string()), None]);
    }

    #[test]
    fn a_worker_that_marks_one_it_was_not_asked_for_and_delivers_nothing_changes_no_debt() {
        let (_state, repo, space, hc) = handed_back_beside_an_open_one();
        let debt = || debt::of(&space, &name_of(&repo), &rounds_of(&space, &repo)).unwrap();
        let before = debt();

        says_fixed(&space, &repo, "F2", 10);
        let after = debt();
        let claimed = debt::claimed(&space, "fix-anchors").unwrap();
        include_and_find_nothing(&space, &repo, 11);
        let clean = turn_ended(&hc, &space, "sp1", &reviewer_of(&repo), None, 12);

        assert!(before.is_owed());
        assert_eq!(after, before);
        assert_eq!(claimed, None);
        assert_eq!(clean.closed, None);
    }

    #[test]
    fn a_mark_on_a_must_kept_for_the_engineer_leaves_the_review_stopped() {
        let (_state, repo, space) = stopped_with_one_kept();
        let ends = || {
            let rounds = rounds_of(&space, &repo);
            let ended = close(&space, &name_of(&repo), &rounds).unwrap().unwrap();
            ended.close
        };
        let before = ends();

        says_fixed(&space, &repo, "F2", 10);

        assert_eq!([before, ends()], [Close::Stopped, Close::Stopped]);
        let threads = threads_of(&space, &name_of(&repo), &rounds_of(&space, &repo)).unwrap();
        assert_eq!(threads[1].group, Group::Marked);
    }

    #[test]
    fn a_finding_marked_fixed_before_heelr_hands_it_back_is_still_the_workers_to_fix() {
        let (_state, repo, space) = confirmed();
        says_fixed(&space, &repo, "F1", 5);
        let hc = with_worker();

        turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, 9);

        let threads = threads_of(&space, &name_of(&repo), &rounds_of(&space, &repo)).unwrap();
        assert_eq!(hc.sent.borrow().len(), 1);
        assert_eq!(threads[0].group, Group::Waiting);
    }
}
