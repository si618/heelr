//! `heelr watch`: follows a space's terminals, records each run's news, and sends the
//! drover the news that needs its judgement. No model turn is spent on any of it.

use std::collections::{BTreeMap, VecDeque};
use std::convert::Infallible;
use std::io::Write;
use std::path::Path;
use std::time::Duration;

use crate::clean;
use crate::error::Error;
use crate::handed::{self, Reach};
use crate::hc::{
    DEMO_LABEL, Detail, Event, Hc, Line, Role, SILENCE, SPACE_LABEL, live_terminals, space_name,
    space_of, space_shown,
};
use crate::publish_artifact::{self, Asker};
use crate::publish_file;
use crate::report;
use crate::reviewing::{self, Agents, Close, Closed, Owed, Said};
use crate::run::{self, Progress};
use crate::settings::{self, Key, Set};
use crate::state::{Demo, Space};
use crate::verdicts::{self, Announced};
use crate::waiting::{self, Tried};

mod alive;
pub mod build;
#[cfg(test)]
pub(crate) mod fixture;
mod journal;
mod news;
mod outbox;
mod shown;
mod taken;
mod tracker;

use journal::Journal;
pub use journal::{LINES_KEPT, Logged, STARTED, Seen, latest, seen};
pub(crate) use journal::{OldLines, old_lines, space_called, trim};
pub use news::{Kind, News};
use outbox::{Carried, Outbox};
use shown::Shown;
use taken::Claim;
pub use taken::{Look, WANTED_FOR_MS, last_wait, look, note_wait, untold};
pub use tracker::{Latest, Tracker};

/// The runs of the space a watcher follows, as its tracker asks about them.
struct Runs<'a> {
    space: &'a Space,
    /// Why the progress log couldn't be read, when it couldn't.
    unread: Option<Error>,
}

impl tracker::Runs for Runs<'_> {
    fn delivery(&mut self, run: &str) -> Option<run::Delivery> {
        run::last_delivery_compared(self.space, run)
            .map_err(|error| self.unread = Some(error))
            .ok()
            .flatten()
    }

    fn unchanged(&mut self, delivered: &Progress) -> Option<bool> {
        run::unchanged(self.space, delivered)
    }

    fn done(&mut self, run: &str) -> Option<u64> {
        run::done_at(self.space, run)
            .map_err(|error| self.unread = Some(error))
            .ok()
            .flatten()
    }
}

/// `ms` milliseconds as a person reads a gap: in seconds under two minutes, in minutes
/// under two hours, and in hours after that.
fn gap(ms: u64) -> String {
    let seconds = ms / 1000;
    match seconds {
        0..120 => format!("{seconds} seconds"),
        120..7200 => format!("{} minutes", seconds / 60),
        _ => format!("{} hours", seconds / 3600),
    }
}

/// How long the watcher leaves between two looks for something to clean up on its own.
/// Each look asks `hc` for the space's terminals, which a heartbeat every 15 seconds
/// shouldn't.
const CLEAN_EVERY_MS: u64 = 5 * 60 * 1000;

/// What the watcher writes when it finds the space paused.
const PAUSED_LINE: &str = "the engineer paused the space with `heelr pause`, so the watcher records news and sends none, and starts no review, until `heelr resume`";

/// Sends the news that waits to the drover once it has its task, as [`deliver`] does.
/// News sent to a drover that waits for its task would arrive in the same prompt as the
/// task, so it waits until the drover settles, and the event that settles it sends it.
/// The first hold for each drover goes in the log through `trouble`, so a drover that never
/// gets its task shows without `--debug`, and so does each new reason a send failed. A
/// heartbeat tries again, so the same reason is said once.
#[expect(
    clippy::too_many_arguments,
    reason = "what `deliver` takes, and the trouble"
)]
fn deliver_to_settled<'h>(
    hc: &'h impl Hc,
    space: &Space,
    tracker: &Tracker,
    outbox: &mut Outbox<'h>,
    pending: &mut VecDeque<News>,
    at: u64,
    trouble: &mut DroverTrouble,
    journal: &mut Journal<'_, impl Write>,
) {
    match (tracker.settled_drover(), tracker.drover()) {
        (None, Some(drover)) if !pending.is_empty() => {
            trouble.held.say(
                journal,
                format!("holding the news for drover {drover} until it has its task"),
            );
            journal.detail(&format!(
                "  holding {} for drover {drover}: it doesn't have its task yet",
                pending.len()
            ));
        }
        (None, Some(_)) => {}
        (settled, _) => match deliver(hc, space, settled, outbox, pending, at, journal) {
            Some(refused) => trouble.refused.say(journal, refused),
            None => trouble.refused.clear(),
        },
    }
}

/// What went wrong with the news for the drover, each said once.
#[derive(Debug, Default)]
struct DroverTrouble {
    /// That the news waits for the drover to have its task.
    held: Complaint,
    /// Why `hc` didn't send the news.
    refused: Complaint,
}

/// Sends the drover the news that waits for it, oldest first, and records each piece it
/// takes, at `at`, so a watcher that starts later sends only what it didn't. `hc` refuses a
/// blocked drover, so what it refuses stays in `pending` for the next try, and the line
/// that says why comes back. What `hc` holds while the engineer has an unfinished draft
/// stays there too, until [`settle_held`] hears that it went.
fn deliver<'h>(
    hc: &'h impl Hc,
    space: &Space,
    drover: Option<&str>,
    outbox: &mut Outbox<'h>,
    pending: &mut VecDeque<News>,
    at: u64,
    journal: &mut Journal<'_, impl Write>,
) -> Option<String> {
    let Some(drover) = drover else {
        if !pending.is_empty() {
            journal.detail(&format!(
                "  holding {} for a drover: the space has none",
                pending.len()
            ));
        }
        return None;
    };
    while !outbox.is_holding()
        && let Some(news) = pending.front()
    {
        match claim(space, news, at, journal) {
            Claim::Send => {}
            Claim::Taken => {
                journal.line(&format!(
                    "{drover} took this news from `heelr news wait`: {}",
                    news.to_text()
                ));
                pending.pop_front();
                continue;
            }
            Claim::Wanted => {
                journal.detail(&format!(
                    "  leaving {} for `heelr news wait`, which asked for it",
                    pending.len()
                ));
                return None;
            }
        }
        let message = news.to_message();
        match outbox.send(hc, drover, &message, Carried::News) {
            Ok(true) => {
                journal.detail(&format!("  sent to {drover}: {message}"));
                took(space, drover, pending, at, journal);
            }
            Ok(false) => journal.line(&holds("the news", drover)),
            Err(error) => {
                release(space, journal);
                return Some(format!("not sent to {drover} yet: {error}"));
            }
        }
    }
    None
}

/// Claims `news` for the watcher to send, as [`taken::claim`] does. A record that can't be
/// read or written doesn't stop the news, which `hc send` still carries: a wait might then
/// take it too, and the drover drops the second by its id.
fn claim(space: &Space, news: &News, at: u64, journal: &mut Journal<'_, impl Write>) -> Claim {
    let claimed = space
        .news()
        .read::<News>()
        .and_then(|log| taken::claim(space, &log.records, news, at));
    claimed.unwrap_or_else(|error| {
        journal.line(&format!(
            "couldn't claim the news for the watcher, so it's sent anyway: {error}"
        ));
        Claim::Send
    })
}

/// Records that the watcher sends the drover nothing now, as [`taken::release`] does.
fn release(space: &Space, journal: &mut Journal<'_, impl Write>) {
    if let Err(error) = taken::release(space) {
        journal.line(&format!(
            "couldn't record that the watcher sends nothing now: {error}"
        ));
    }
}

/// Cancels the line `hc` holds for the drover once the space is paused. `heelr pause` leaves an
/// idle drover alone, and `hc` types a held line as soon as the engineer sends or clears
/// their draft, which would start the drover in a paused space. Held news stays in what
/// waits, and a held request to publish stays owed, so both go after `heelr resume`.
fn hold_for_pause(space: &Space, outbox: &mut Outbox<'_>, journal: &mut Journal<'_, impl Write>) {
    if let Some(drover) = outbox.cancel_news() {
        release(space, journal);
        journal.line(&format!(
            "cancelled the news `hc` held for {drover}, because the space is paused: it goes after `heelr resume`"
        ));
    }
    if let Some(drover) = outbox.cancel_request() {
        journal.line(&format!(
            "cancelled the request to publish `hc` held for {drover}, because the space is paused: it goes after `heelr resume`"
        ));
    }
}

/// Gives the news the watcher claimed to `heelr news wait` when it asks for it, cancelling
/// the send `hc` holds, as [`taken::give_up`] does.
fn give_up(space: &Space, outbox: &mut Outbox<'_>, at: u64, journal: &mut Journal<'_, impl Write>) {
    let mut drover = None;
    match taken::give_up(space, at, || drover = outbox.cancel_news()) {
        Ok(true) => journal.line(&match drover {
            Some(drover) => format!(
                "cancelled the news `hc` held for {drover}, because `heelr news wait` asked for it"
            ),
            None => "left the news for `heelr news wait`, which asked for it".to_string(),
        }),
        Ok(false) => {}
        Err(error) => journal.line(&format!(
            "couldn't read whether `heelr news wait` asked for the news: {error}"
        )),
    }
}

/// The line that says `hc` holds `what` for `drover`.
fn holds(what: &str, drover: &str) -> String {
    format!(
        "`hc` holds {what} for {drover}, as it does while you have an unfinished draft there, and sends it once you send or clear the draft"
    )
}

/// Records that `drover` took the first of the news that waits, at `at`, and takes it off
/// what waits.
fn took(
    space: &Space,
    drover: &str,
    pending: &mut VecDeque<News>,
    at: u64,
    journal: &mut Journal<'_, impl Write>,
) {
    let Some(news) = pending.pop_front() else {
        return;
    };
    // A record that can't be written costs a second send after a restart, and no more.
    let recorded = space
        .news()
        .read::<News>()
        .and_then(|log| taken::sent(space, &log.records, &news, at));
    if let Err(error) = recorded {
        journal.line(&format!("couldn't record what {drover} took: {error}"));
    }
}

/// Acts on what came of the line `hc` held for the drover, waiting up to `wait` for it, and
/// returns whether it ended. The drover can then be sent the next line, or the same one
/// again when it didn't go.
fn settle_held(
    space: &Space,
    outbox: &mut Outbox<'_>,
    pending: &mut VecDeque<News>,
    asker: &mut Asker,
    wait: Duration,
    at: u64,
    journal: &mut Journal<'_, impl Write>,
) -> bool {
    let Some((drover, carried, ended)) = outbox.ended(wait) else {
        return false;
    };
    match (ended, carried) {
        (Err(error), carried) => {
            if carried == Carried::News {
                release(space, journal);
            }
            journal.line(&format!("not sent to {drover} yet: {error}"));
        }
        (Ok(()), Carried::News) => {
            journal.line(&format!("{drover} took the news `hc` held"));
            took(space, &drover, pending, at, journal);
        }
        (Ok(()), Carried::Publish { request, changed }) => {
            journal.line(&format!("{drover} took the request to publish `hc` held"));
            asker.sent(&request, at);
            // The drover might have read the page before its last change, so it's asked again.
            if changed {
                asker.owe();
            }
        }
    }
    true
}

/// Says each trouble once. The watcher tries again at every event, heartbeats included,
/// so a page that can't be written for an hour would otherwise fill its terminal with
/// one line, and bury the news.
#[derive(Debug, Default)]
struct Complaint {
    last: Option<String>,
}

impl Complaint {
    /// Writes `text`, unless it's what this last wrote.
    fn say(&mut self, journal: &mut Journal<'_, impl Write>, text: String) {
        if self.last.as_ref() != Some(&text) {
            journal.line(&text);
            self.last = Some(text);
        }
    }

    /// Notes that the trouble is over, so the same trouble later is said again.
    fn clear(&mut self) {
        self.last = None;
    }
}

/// The news the watcher couldn't write to its log yet, the earliest first. A log that
/// can't be written doesn't stop the watcher: the news stays here, and each later event
/// tries again, so the log gets every item in the order it was made. The watcher tries
/// once more before it ends. What still waits then is lost to the log, though the drover
/// was told it.
#[derive(Debug, Default)]
struct Unwritten {
    news: VecDeque<News>,
    trouble: Complaint,
}

impl Unwritten {
    /// Writes what's kept to `log`, then `item`. What can't be written is kept, and the
    /// trouble is said once, however many items wait.
    fn write(
        &mut self,
        log: &crate::state::Log,
        item: Option<&News>,
        journal: &mut Journal<'_, impl Write>,
    ) {
        self.news.extend(item.cloned());
        while let Some(next) = self.news.front() {
            if let Err(error) = log.append(next) {
                self.trouble.say(
                    journal,
                    format!("couldn't write the news, which waits to be written: {error}"),
                );
                return;
            }
            self.news.pop_front();
        }
        self.trouble.clear();
    }
}

/// Writes what a step of a review said, and keeps what the review still owes. A review
/// that still owes something writes the same line once, so a heartbeat that tries again
/// every 15 seconds doesn't repeat it. It returns how the review ended, when the step
/// ended it.
fn keep(
    owed: &mut BTreeMap<String, (Owed, Complaint)>,
    said: Said,
    trouble: Option<Complaint>,
    journal: &mut Journal<'_, impl Write>,
) -> Option<Closed> {
    let Said {
        line,
        owed: owes,
        closed,
    } = said;
    match owes {
        Some(owes) => {
            let mut trouble = trouble.unwrap_or_default();
            if !line.is_empty() {
                trouble.say(journal, line);
            }
            owed.insert(owes.worktree.clone(), (owes, trouble));
        }
        None if !line.is_empty() => journal.line(&line),
        None => {}
    }
    closed
}

/// Sends each submission that waited for a blocked worker, now that the worker might take
/// it, and writes a line for each that went. A submission that can't go yet says why once,
/// and is tried again at the next status or heartbeat.
fn send_waiting(
    hc: &impl Hc,
    space: &Space,
    space_id: &str,
    at: u64,
    troubles: &mut BTreeMap<String, Complaint>,
    journal: &mut Journal<'_, impl Write>,
) {
    // The trouble with reading what waits has no submission to name.
    let reading = String::new();
    match waiting::deliver(hc, space, space_id, at) {
        Ok(tried) => {
            troubles.remove(&reading);
            for Tried { key, line } in tried {
                match line {
                    Ok(line) => {
                        troubles.remove(&key);
                        journal.line(&line);
                    }
                    Err(trouble) => troubles.entry(key).or_default().say(journal, trouble),
                }
            }
        }
        Err(error) => troubles.entry(reading).or_default().say(
            journal,
            format!("couldn't send the submissions that wait for a worker: {error}"),
        ),
    }
}

/// Makes the news of each verdict the engineer gave since the watcher last looked, and
/// returns it. A verdict that's no news writes a line that says why, and so does one on a
/// run that `heelr run done` ended. Each is recorded as
/// told, so it's news once. A log that can't be read or written says so once, and the
/// verdicts are tried again at the next status or heartbeat.
fn tell_verdicts(
    space: &Space,
    tracker: &mut Tracker,
    at: u64,
    trouble: &mut Complaint,
    journal: &mut Journal<'_, impl Write>,
    reached: Reached,
) -> Vec<News> {
    let mut news = Vec::new();
    let mut tell = || -> Result<(), Error> {
        for decided in verdicts::untold(space)? {
            let announced = verdicts::announce(space, &decided)?;
            // `heelr run done` is the engineer's last word on a run, so a verdict the
            // watcher tells after it, such as an approval it hadn't told yet, doesn't undo it.
            // It's read before the record, so a log it can't read leaves the verdict untold
            // for the next heartbeat.
            let done = run::done_at(space, &decided.run)?.is_some();
            // The record goes first, so a log that can't be written makes no news, and
            // the drover isn't told the same verdict at every heartbeat. Work it sends that
            // found the worker ends the run's earlier reach, whether its own reach is then
            // written or not. A record with no reach keeps it, as `tell_handed` says.
            let sends = !done
                && decided.reach.is_some()
                && announced.iter().any(|told| {
                    matches!(
                        told,
                        Announced::News {
                            kind: Kind::WorkSent,
                            ..
                        }
                    )
                });
            verdicts::told(space, &decided, at, sends)?;
            if done {
                journal.line(&format!(
                    "review of {}: submission {} is no news, because run `{}` is done",
                    decided.worktree, decided.submission, decided.run
                ));
                continue;
            }
            for told in announced {
                match told {
                    Announced::News {
                        kind: Kind::WorkSent,
                        detail,
                    } => {
                        let mut runs = Runs {
                            space,
                            unread: None,
                        };
                        let reach = decided.reach.clone();
                        let made =
                            tracker.handed(&decided.run, detail, at, reach.clone(), &mut runs);
                        if let (false, Some(reach)) = (made.is_empty(), &reach) {
                            keep_reach(reached(space, &decided.run, reach), &decided.run, journal);
                        }
                        if made.is_empty() {
                            journal.line(&format!(
                                "review of {}: what submission {} sent is no news, because run `{}` doesn't wait on the engineer",
                                decided.worktree, decided.submission, decided.run
                            ));
                        }
                        news.extend(made);
                    }
                    Announced::News { kind, detail } => {
                        match tracker.decided(&decided.run, kind, detail, at) {
                            Some(item) => news.push(item),
                            None => journal.line(&format!(
                                "review of {}: submission {} is no news, because run `{}` has made none for it to follow",
                                decided.worktree, decided.submission, decided.run
                            )),
                        }
                    }
                    Announced::Nothing(line) => journal.line(&line),
                }
            }
        }
        Ok(())
    };
    match tell() {
        Ok(()) => trouble.clear(),
        Err(error) => trouble.say(
            journal,
            format!("couldn't read the engineer's verdicts: {error}"),
        ),
    }
    news
}

/// What records where work the watcher told the drover of found the run's worker:
/// [`handed::reached`], unless a test says otherwise.
type Reached = fn(&Space, &str, &Reach) -> Result<(), Error>;

/// Says what came of recording where work the watcher just told the drover of found the
/// worker of `run`. The news is made and the work told already, and its told line ended the
/// run's earlier reach, so a record that can't be written writes a line and fails nothing:
/// a watcher that starts again finds no reach for the run, and waits for the worker's next
/// turn.
fn keep_reach(written: Result<(), Error>, run: &str, journal: &mut Journal<'_, impl Write>) {
    if let Err(error) = written {
        journal.line(&format!(
            "couldn't record where the work sent run `{run}` found its worker: {error}"
        ));
    }
}

/// Makes the news of each piece of work the engineer handed a worker outside a submission
/// since the watcher last looked, and returns it. Work that's no news writes a line that
/// says why. Each is recorded as told, so it's news once. A log that can't be read or
/// written says so once, and the work is tried again at the next status or heartbeat.
fn tell_handed(
    space: &Space,
    tracker: &mut Tracker,
    at: u64,
    trouble: &mut Complaint,
    journal: &mut Journal<'_, impl Write>,
    reached: Reached,
) -> Vec<News> {
    let mut news = Vec::new();
    let mut tell = || -> Result<(), Error> {
        // While a command hands a worker work, its outcome isn't known yet, so the work
        // waits for the label the command sets once it is, or for the next heartbeat.
        let Some(untold) = handed::untold(space)? else {
            return Ok(());
        };
        for handed::Untold { handed: work, went } in untold {
            // Work whose command recorded no outcome is no news: the record doesn't say
            // whether the command was stopped, or its line went and that record failed. A
            // line that went still makes news when the worker's turn on it changes the
            // work, as any turn on a ready run does.
            if !went {
                handed::told(space, &work, false)?;
                journal.line(&format!(
                    "review of {}: {}, which is no news, because its command recorded no outcome: it was stopped before it knew whether the line went, or the line went and that record couldn't be written",
                    work.worktree,
                    work.detail()
                ));
                continue;
            }
            let done = run::done_at(space, &work.run)?.is_some();
            // Work with a reach, on a run that isn't done, ends the run's earlier reach, which
            // its own takes over. Work that's no news is on a run that doesn't wait on the
            // engineer, whose reach no longer counts. A record from before work had a reach
            // keeps the earlier one, as the tracker does.
            handed::told(space, &work, !done && work.reach.is_some())?;
            let detail = work.detail();
            let made = if done {
                Vec::new()
            } else {
                let mut runs = Runs {
                    space,
                    unread: None,
                };
                let made =
                    tracker.handed(&work.run, detail.clone(), at, work.reach.clone(), &mut runs);
                if let (false, Some(reach)) = (made.is_empty(), &work.reach) {
                    keep_reach(reached(space, &work.run, reach), &work.run, journal);
                }
                made
            };
            if made.is_empty() {
                journal.line(&format!(
                    "review of {}: {detail}, which is no news, because run `{}` {}",
                    work.worktree,
                    work.run,
                    if done {
                        "is done"
                    } else {
                        "doesn't wait on the engineer"
                    }
                ));
            }
            news.extend(made);
        }
        Ok(())
    };
    match tell() {
        Ok(()) => trouble.clear(),
        Err(error) => trouble.say(
            journal,
            format!("couldn't read the work the engineer handed: {error}"),
        ),
    }
    news
}

/// The news that the review of a run ended, as `ended` gives its run, its kind, and its
/// detail, from [`Tracker::reviewed`]. That reads the news and progress logs to learn
/// whether `heelr run done` ended the run, and a log it can't read is written to the
/// journal through `trouble`, as the events' own reads are, so the failure is said once.
/// The review's end is then news as if the run weren't done.
fn review_ended(
    tracker: &mut Tracker,
    space: &Space,
    ended: (&str, Kind, String),
    at: u64,
    trouble: &mut Complaint,
    journal: &mut Journal<'_, impl Write>,
) -> Option<News> {
    let (run, kind, detail) = ended;
    let mut runs = Runs {
        space,
        unread: None,
    };
    let news = tracker.reviewed(run, kind, detail, at, &mut runs);
    if let Some(error) = runs.unread {
        trouble.say(
            journal,
            format!("couldn't read whether run `{run}` is done, as its review ended: {error}"),
        );
    }
    news
}

/// Removes what the space's finished runs left, when the engineer's `clean.auto` is on,
/// and returns whether anything went. It keeps whatever is as new as the news `news.days`
/// shows. The settings are read each time, so turning it on needs no restart. A clean-up
/// that fails says so once, and doesn't stop the watcher.
fn clean_up(
    hc: &impl Hc,
    root: &Path,
    folder: &Space,
    space_id: &str,
    at: u64,
    trouble: &mut Complaint,
    journal: &mut Journal<'_, impl Write>,
) -> bool {
    let cleaned = settings::levels(folder, at).and_then(|levels| {
        let none = Set::default();
        if !settings::switch(Key::CleanAuto, &none, &levels) {
            return Ok(None);
        }
        let days = settings::count(Key::NewsDays, None, &none, &levels);
        clean::clean_hidden(hc, root, space_id, days, at).map(Some)
    });
    match cleaned {
        // The log's own old lines go without a line, which would only add to the log.
        Ok(Some(cleaned)) if cleaned.left_by_others() => {
            trouble.clear();
            journal.line(&format!("`clean.auto` is on: {}", cleaned.to_text()));
            true
        }
        Ok(_) => {
            trouble.clear();
            false
        }
        Err(error) => {
            trouble.say(journal, format!("couldn't clean up on its own: {error}"));
            false
        }
    }
}

/// What became of the progress report's page at one event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Render {
    /// `heelr report on` hasn't turned the report on.
    Off,
    /// The page is up to date.
    Done,
    /// The page couldn't be written.
    Failed,
}

/// Renders the space's progress report again when `heelr report on` turned it on, from
/// the live terminals `shown` holds. A page that can't be written doesn't stop the
/// watcher, which tries again at the next event.
fn render_report(
    root: &Path,
    space_id: &str,
    shown: &Shown,
    at: u64,
    journal: &mut Journal<'_, impl Write>,
    complaint: &mut Complaint,
) -> Render {
    let rendered = Space::new(root, space_id)
        .and_then(|space| report::is_on(&space))
        .and_then(|on| {
            if on {
                report::render_live(root, space_id, shown.live(), at)?;
            }
            Ok(on)
        });
    match rendered {
        Ok(true) => {
            complaint.clear();
            journal.detail("  rendered the progress report");
            Render::Done
        }
        Ok(false) => {
            complaint.clear();
            Render::Off
        }
        Err(error) => {
            complaint.say(
                journal,
                format!("couldn't render the progress report: {error}"),
            );
            Render::Failed
        }
    }
}

/// Copies the rendered page to the place `heelr report file` set, and returns whether
/// nothing is left to copy. A copy that fails doesn't stop the watcher, which tries the
/// copy again at the next event without rendering the page again.
fn copy_report(
    root: &Path,
    space_id: &str,
    journal: &mut Journal<'_, impl Write>,
    complaint: &mut Complaint,
) -> bool {
    match Space::new(root, space_id).and_then(|space| publish_file::publish(&space)) {
        Ok(to) => {
            complaint.clear();
            if let Some(to) = to {
                journal.detail(&format!("  copied it to {}", to.display()));
            }
            true
        }
        Err(error) => {
            // The error names the place.
            complaint.say(journal, format!("{error}"));
            false
        }
    }
}

/// `event` as the watcher of `space` takes it. `hc` follows terminals by their
/// `herdr.space` label, and labels that name another space mean the terminal left.
fn in_space(event: Event, space: &str) -> Event {
    match event {
        Event::Labels { address, labels }
            if labels.get(SPACE_LABEL).is_none_or(|named| named != space) =>
        {
            Event::Left { address }
        }
        other => other,
    }
}

/// `event` as a demo's watcher takes it: without the terminals this demo didn't start,
/// which includes those an earlier demo started. A demo starts with no news, so a worker that ended in the space before it would
/// otherwise read as a run that ended unseen, and the drover would be told.
fn demo_only(event: Event, demo: &Demo) -> Event {
    let label = demo.label();
    let ours = |detail: &Detail| detail.labels.get(DEMO_LABEL) == Some(&label);
    match event {
        Event::Snapshot(mut terminals) => {
            terminals.retain(ours);
            Event::Snapshot(terminals)
        }
        Event::Created(detail) if !ours(&detail) => Event::Other,
        // The tracker takes a terminal that new labels give a run.
        Event::Labels { labels, .. } if labels.get(DEMO_LABEL) != Some(&label) => Event::Other,
        other => other,
    }
}

/// How long each of the watcher's calls to `hc` can take before it's ended and reported as
/// failed, except a template's start, which gets [`START_LIMIT`](crate::hc::START_LIMIT)
/// because `hc` waits for the agent to be ready, and except the drover's lines, which go
/// through `Outbox` and don't hold the watcher. A send to a worker can meet the limit with
/// nothing wrong: `hc send` waits up to 5 seconds for an agent to start a turn, and before
/// that it holds the line while the terminal has an unfinished draft, for up to herdr-core's
/// `draft_wait`. `hc` cancels a held send that's ended. One ended after `hc` typed the line,
/// while it watches for the turn, is reported as failed though the line went. The other
/// calls answer at once, so one that takes this long has hung. The watcher records that it
/// works after each call, so a hung call costs that call, however many an event makes.
pub const HC_LIMIT: Duration = Duration::from_secs(30);

/// Records in `watcher-heartbeat` that the watcher works, at each event, heartbeats
/// included, for an event that makes no call to `hc`. Its `hc` records after each call,
/// which covers each try to follow the space again. A command that finds the record old
/// takes the watcher as stuck, and replaces it.
fn record_alive(folder: &Space, trouble: &mut Complaint, journal: &mut Journal<'_, impl Write>) {
    match alive::record(folder) {
        Ok(()) => trouble.clear(),
        Err(error) => trouble.say(
            journal,
            format!("couldn't record that it's working: {error}"),
        ),
    }
}

/// How many heartbeats in a row find the space with no live terminal before the watcher
/// asks `hc` whether the space has closed. A core that restarts brings its terminals back.
const EMPTY_HEARTBEATS: u32 = 2;

/// Whether no live terminal carries the space's `herdr.space` label, by `hc`'s own count.
/// The watcher's own terminal doesn't count: it carries none, unless the app gave it a tab.
/// A count that fails says the space is open.
fn has_closed(hc: &impl Hc, space: &str) -> bool {
    let own = hc.own_address();
    let live = |listed: crate::hc::Listed| {
        own != Some(listed.address.as_str())
            && hc
                .terminal(&listed.address)
                .map_or(true, |detail| !detail.is_finished())
    };
    hc.app_terminals(space)
        .is_ok_and(|terminals| !terminals.into_iter().any(live))
}

/// The address of a live watcher among `terminals` that `hc` started before the terminal
/// this runs in. Two watchers started together each see the other, so the one `hc` started
/// first stays, and the later one ends. Two started in the same millisecond go by their
/// addresses. A watcher whose own terminal isn't among `terminals` yields to any other.
fn earlier_watcher(hc: &impl Hc, terminals: &[Detail]) -> Option<String> {
    let own = hc.own_address();
    let started = |detail: &Detail| {
        (
            detail.created_ms.unwrap_or(u64::MAX),
            detail.address.clone(),
        )
    };
    let mine = terminals
        .iter()
        .find(|detail| own == Some(detail.address.as_str()))
        .map(started);
    terminals
        .iter()
        .filter(|detail| own != Some(detail.address.as_str()) && detail.has_role(&Role::Watch))
        .filter(|detail| mine.as_ref().is_none_or(|mine| started(detail) < *mine))
        .min_by_key(|detail| started(detail))
        .map(|detail| detail.address.clone())
}

/// Cancels the request to publish that `hc` holds once it no longer asks for what's
/// recorded, and returns whether it did: the publisher or the report is off, or an
/// artifact's URL was recorded since it was made. The request stays owed, so the drover is
/// asked again, with the URL recorded then, when both are on. Settings that can't be read
/// leave it with `hc`.
fn cancel_unwanted_request(
    space: &Space,
    outbox: &mut Outbox<'_>,
    journal: &mut Journal<'_, impl Write>,
    complaint: &mut Complaint,
) -> bool {
    let Some(request) = outbox.held_request() else {
        return false;
    };
    match publish_artifact::unwanted(space, request) {
        Ok(None) => {
            complaint.clear();
            false
        }
        Ok(Some(why)) => {
            complaint.clear();
            let Some(drover) = outbox.cancel_request() else {
                return false;
            };
            journal.line(&format!(
                "cancelled the request to publish `hc` held for {drover}: {why}"
            ));
            true
        }
        Err(error) => {
            complaint.say(
                journal,
                format!("couldn't check whether to cancel the request to publish: {error}"),
            );
            false
        }
    }
}

/// Sends the drover the request to publish the progress report, when one is due and the
/// drover can take it, and returns whether `hc` refused it. The news goes first, so
/// nothing is asked while news waits, or while `hc` holds an earlier line. A drover that
/// hasn't got its task yet isn't asked: the request would arrive ahead of the task.
#[expect(clippy::too_many_arguments, reason = "what a request is made from")]
fn ask_to_publish<'h>(
    hc: &'h impl Hc,
    drover: Option<&str>,
    outbox: &mut Outbox<'h>,
    asker: &mut Asker,
    space: &Space,
    at: u64,
    journal: &mut Journal<'_, impl Write>,
    complaint: &mut Complaint,
) -> bool {
    let (Some(drover), false) = (drover, outbox.is_holding()) else {
        return false;
    };
    let request = match asker.due(space, at) {
        Ok(Some(request)) => request,
        Ok(None) => {
            complaint.clear();
            return false;
        }
        Err(error) => {
            complaint.say(
                journal,
                format!("couldn't ask the drover to publish the progress report: {error}"),
            );
            return false;
        }
    };
    complaint.clear();
    let carried = Carried::Publish {
        request: request.clone(),
        changed: false,
    };
    match outbox.send(hc, drover, &request.message, carried) {
        Ok(true) => {
            journal.detail(&format!("  sent to {drover}: {}", request.message));
            asker.sent(&request, at);
        }
        Ok(false) => journal.line(&holds("the request to publish", drover)),
        Err(error) => {
            journal.line(&format!("not sent to {drover} yet: {error}"));
            return true;
        }
    }
    false
}

/// Watches `space`, or the space this runs in. When `hc events` ends, `again` is asked
/// whether to follow the space again, with how many times in a row following has failed.
/// It waits before it answers. The watcher ends when `again` says no. It also ends once
/// the space has closed: two heartbeats in a row find it with no live terminal, and `hc`
/// then lists none with its `herdr.space` label. A space has one watcher, so one that `hc`
/// started after another live one refuses to start. Each piece of news is added to the space's
/// news log and written to `out`, and the drover is sent the news that needs its
/// judgement. Each piece the drover takes is recorded, so a watcher that starts after
/// another ended first sends the drover what it didn't take, says when the last watcher
/// last wrote, and tries again at its first heartbeat what each review still open owes. Each line written to `out` is also added to the space's `watch.jsonl`, with
/// the time: `now` is read once for each event, and once for each line written outside
/// one. A run that's delivered gets a review round and its reviewer, and a reviewer
/// that finishes gets its verifier. A review that ends is news of its run. A round the
/// engineer submitted while its worker was blocked is sent once the worker isn't. The
/// engineer's approval of a round, or their request for changes, is news of its run. When
/// the engineer's `clean.auto` is on, what finished runs left is removed once it's older
/// than the news `news.days` shows, at most once every five minutes. When the space's progress report is on, the page is rendered again after
/// each event that changes what it shows, from the terminals the events described. When
/// the report's `artifact` publisher is on too, the drover is asked to publish the page.
/// With `debug`, `out` also gets each line of `hc events` and what came of it. `settings`
/// is the engineer's settings file, which a review reads `review.rounds` from, and the
/// watcher `clean.auto`.
#[expect(clippy::too_many_arguments, reason = "the arguments of `heelr watch`")]
pub fn watch(
    hc: &impl Hc,
    root: &Path,
    settings: Option<&Path>,
    space: Option<&str>,
    now: impl Fn() -> u64,
    out: &mut impl Write,
    debug: bool,
    mut again: impl FnMut(u32) -> bool,
) -> Result<Infallible, Error> {
    let space_id = space_of(hc, space)?;
    let folder = Space::new(root, &space_id)?.with_settings(settings.map(Path::to_path_buf));
    let log = folder.news();
    let terminals = live_terminals(hc, &space_id)?;
    if let Some(address) = earlier_watcher(hc, &terminals) {
        return Err(Error::WatcherExists {
            space: space_id,
            address,
        });
    }
    // The build goes on the watcher's own terminal, for `heelr doctor`, and the reviewers a
    // watcher of an older build started get the labels this one reads, before the events
    // that follow them.
    let unrecorded_build = build::record(hc, crate::stamp::own().as_ref())
        .err()
        .map(|error| format!("couldn't label this watcher's terminal with its build: {error}"));
    let adopted = build::adopt(hc, &terminals);
    let recorded = log.read::<News>()?.records;
    let mut tracker = Tracker::new(&recorded);
    // The news log doesn't say where work the engineer sent found its worker, which tells
    // whether the worker's turn on it ended while no watcher ran. A log that can't be read
    // says so once the journal is open.
    let unread_reaches = match handed::reaches(&folder) {
        Ok(reaches) => {
            for (run, reach) in reaches {
                tracker.reached(&run, reach);
            }
            None
        }
        Err(error) => Some(format!(
            "couldn't read where the work sent each run found its worker, so a turn on it that ended while no watcher ran waits for the worker's next turn: {error}"
        )),
    };
    let mut pending = VecDeque::new();
    let mut shown = Shown::default();
    let mut agents = Agents::default();
    // What each review still owes, by worktree, with the last trouble it reported. Each is
    // tried again when one of its reviewers ends a turn, and at each heartbeat. A watcher
    // that ended kept it here, so each review still open owes it again.
    let mut owed: BTreeMap<String, (Owed, Complaint)> = BTreeMap::new();
    let mut unread_owed = Vec::new();
    for run in tracker.reviewing_runs() {
        match reviewing::owed_at_start(&folder, &run) {
            Ok(Some(owes)) => {
                owed.insert(owes.worktree.clone(), (owes, Complaint::default()));
            }
            Ok(None) => {}
            Err(error) => unread_owed.push(format!(
                "couldn't read what the review of run `{run}` owes: {error}"
            )),
        }
    }
    // Whether the page is out of date. It stays so until a render works.
    let mut stale = false;
    // Whether the page's copy is out of date. It stays so until a copy works.
    let mut copy_due = false;
    // When a run that has no live terminal has been off the page's list for a day, and
    // the page has to say so. Nothing else renders a page in a space where nothing
    // happens.
    let mut expiries: Vec<u64> = Vec::new();
    let mut asker = Asker::new();
    // Whether `hc` refused the last request to publish. A blocked drover refuses, and
    // takes a send again once its own status changes.
    let mut ask_refused = false;
    let mut render_trouble = Complaint::default();
    let mut copy_trouble = Complaint::default();
    let mut ask_trouble = Complaint::default();
    let mut progress_trouble = Complaint::default();
    // The last trouble with each submission that waits for a blocked worker.
    let mut waiting_trouble: BTreeMap<String, Complaint> = BTreeMap::new();

    let mut unwritten = Unwritten::default();
    let mut verdict_trouble = Complaint::default();
    let mut handed_trouble = Complaint::default();
    // When the watcher next looks for something to clean up on its own.
    let mut clean_due = 0;
    let mut clean_trouble = Complaint::default();
    let mut beat_trouble = Complaint::default();
    // Says once for each drover that news waits for it to have its task, and once for each
    // reason a send to it failed.
    let mut drover_trouble = DroverTrouble::default();

    // How many heartbeats in a row found the space with no live terminal.
    let mut empty = 0;

    // The log's last line is the last a watcher wrote, read before this one writes its first.
    let last_wrote = latest(&folder, 1).map(|mut lines| lines.pop());
    let mut journal = Journal::new(out, debug).keeping(folder.watch_log(), &now);
    // The name is read once: the log names the space as it was called when the watcher started.
    let space_label = space_shown(&space_id, space_name(&terminals).as_deref());
    // One time for every line the start writes, which is also the time the record of what
    // the drover took starts from, in a space that has none.
    let started = now();
    journal.during(started);
    journal.line(&format!("{STARTED}{space_label}"));
    match last_wrote {
        Ok(Some(last)) => journal.line(&format!(
            "the last watcher wrote its last line at {}, {} before this one started",
            report::utc(last.at),
            gap(started.saturating_sub(last.at))
        )),
        Ok(None) => {}
        Err(error) => journal.line(&format!(
            "couldn't read when the last watcher wrote: {error}"
        )),
    }
    // The news an earlier watcher made that the drover didn't take goes first.
    match taken::not_taken(&folder, &recorded, started).as_mut() {
        Ok(not_taken) if !not_taken.is_empty() => {
            journal.line(&format!(
                "{} of the news an earlier watcher made waits for the drover, which hasn't taken it",
                not_taken.len()
            ));
            pending.append(not_taken);
        }
        Ok(_) => {}
        Err(error) => journal.line(&format!(
            "couldn't read what news the drover took, so none is sent again: {error}"
        )),
    }
    // A setting changed while no watcher ran is news now, in the log alone.
    let settings_news = match settings::levels(&folder, started) {
        Ok(levels) => levels.news.iter().map(News::to_text).collect(),
        Err(error) => vec![format!(
            "couldn't compare the settings with this space's copies: {error}"
        )],
    };
    let adopted = adopted.iter().map(build::Adopted::to_text);
    for line in settings_news
        .into_iter()
        .chain(unread_owed)
        .chain(unread_reaches)
        .chain(unrecorded_build)
        .chain(adopted)
    {
        journal.line(&line);
    }
    if !owed.is_empty() {
        let names: Vec<&str> = owed.keys().map(String::as_str).collect();
        journal.line(&format!(
            "the review of {} is still open, so what it owes is tried again at the first heartbeat",
            names.join(", ")
        ));
    }
    journal.between();
    // From here each call to `hc` records that the watcher works.
    let alive = alive::Alive {
        hc,
        folder: &folder,
    };
    let hc = &alive;
    let mut outbox = Outbox::default();
    // While `heelr pause` has the space paused, news waits in `pending`, and each delivery
    // that would start a review waits here, until `heelr resume` resumes it.
    let mut paused = false;
    let mut held_deliveries: Vec<News> = Vec::new();
    let mut attempt = 0;
    loop {
        let stream = match hc.events(&space_id) {
            Ok(stream) => stream,
            Err(error) => {
                attempt += 1;
                journal.line(&format!("couldn't follow space {space_label}: {error}"));
                if !again(attempt) {
                    unwritten.write(&log, None, &mut journal);
                    return Err(error);
                }
                continue;
            }
        };
        // Whether the stream ended because it said nothing for too long.
        let mut silent = false;
        for Line { raw, event } in stream {
            if matches!(event, Event::Silent) {
                journal.during(now());
                journal.line(&format!(
                    "`hc events` said nothing for {} seconds, so the watcher follows space {space_label} again",
                    SILENCE.as_secs()
                ));
                silent = true;
                break;
            }
            let event = in_space(event, &space_id);
            let event = match folder.demo() {
                Some(demo) => demo_only(event, demo),
                None => event,
            };
            // A stream that says anything is a working one, so the next wait starts short.
            attempt = 0;
            let at = now();
            journal.during(at);
            record_alive(&folder, &mut beat_trouble, &mut journal);
            // A pause is a file, so the watcher reads it at each event, as the engineer's
            // `heelr pause` and `heelr resume` make no event of their own.
            let resumed = paused && !folder.paused().exists();
            if !paused && folder.paused().exists() {
                paused = true;
                journal.line(PAUSED_LINE);
                hold_for_pause(&folder, &mut outbox, &mut journal);
            }
            if resumed {
                paused = false;
                journal.line(&format!(
                    "the engineer resumed the space with `heelr resume`, so {} of news and {} waiting deliveries go now",
                    pending.len(),
                    held_deliveries.len()
                ));
            }
            let quiet = match &event {
                // A heartbeat every 15 seconds would bury the rest, so it isn't written. It
                // still goes to the tracker, which counts heartbeats to settle a cleared
                // status. It's also a chance to write a page that couldn't be written
                // before, when nothing else happens.
                Event::Heartbeat => None,
                // This one shows without `--debug`, because it means `hc` changed.
                Event::Unreadable => {
                    journal.line(&format!("couldn't read a line from `hc events`: {raw}"));
                    continue;
                }
                Event::Other => Some("  no news: Heelr doesn't act on this"),
                _ => Some("  no news: nothing changed for a run"),
            };
            if quiet.is_some() {
                journal.detail(&format!("event: {raw}"));
            }
            // A line that `hc` held is asked about at each event, heartbeats included. One
            // that didn't go is tried again now, because nothing else might say when to.
            // `hc` ends a send once the drover starts a turn, or finds it working already,
            // so a change in the drover's status gets a brief wait: the sooner what went is
            // recorded, the less a watcher that ends sends again.
            let drovers_status = matches!(&event, Event::Status { address, .. }
                if Some(address.as_str()) == tracker.drover());
            let mut held_ended = settle_held(
                &folder,
                &mut outbox,
                &mut pending,
                &mut asker,
                if drovers_status {
                    outbox::BRIEF
                } else {
                    Duration::ZERO
                },
                at,
                &mut journal,
            );
            // `heelr news wait` asks for news the watcher couldn't send, and takes it once the
            // watcher gives it up.
            if !pending.is_empty() {
                give_up(&folder, &mut outbox, at, &mut journal);
            }
            // The news behind a cancelled request goes now, as it does behind a line that went.
            held_ended |=
                cancel_unwanted_request(&folder, &mut outbox, &mut journal, &mut ask_trouble);
            // A drover that was blocked takes a send again once its own status changes.
            // New labels on its terminal say nothing about that, and the Herdr app sets
            // them often.
            let about_drover = match &event {
                Event::Snapshot(_) | Event::Created(_) => true,
                Event::Labels { .. } => false,
                other => other.address().is_some() && other.address() == tracker.drover(),
            };
            // A snapshot lists the runs that have no live terminal as they are now, and
            // a terminal that goes leaves its run without one. Either way, a day later
            // the page lists a run it should have dropped.
            let snapshot = matches!(&event, Event::Snapshot(_));
            let runs_before = shown.runs();
            if shown.changed(&event) {
                stale = true;
                let runs = shown.runs();
                if snapshot || runs_before.iter().any(|run| !runs.contains(run)) {
                    expiries.push(at.saturating_add(report::RUN_KEPT_MS).saturating_add(1));
                }
            }
            let due = expiries.len();
            expiries.retain(|expiry| *expiry > at);
            stale |= expiries.len() < due;

            let turns_ended = agents.apply(&event, hc);
            let heartbeat = matches!(&event, Event::Heartbeat);
            // The watcher carries no `herdr.space`, so the app doesn't end it with its
            // space. It ends itself once the space has no terminal left but its own.
            if heartbeat {
                empty = if shown.is_empty_but(hc.own_address()) {
                    empty + 1
                } else {
                    0
                };
                if empty >= EMPTY_HEARTBEATS {
                    if has_closed(hc, &space_id) {
                        let closed = Error::SpaceClosed { space: space_id };
                        journal.line(&closed.to_string());
                        unwritten.write(&log, None, &mut journal);
                        return Err(closed);
                    }
                    empty = 0;
                }
            }
            // A worker that was blocked takes a send again once its status changes. The
            // heartbeat covers a worker that had stopped, or was still starting.
            let may_unblock = matches!(
                &event,
                Event::Heartbeat | Event::Status { .. } | Event::Snapshot(_)
            );

            // A progress log that can't be read doesn't stop the watcher: the turn that
            // ended is recorded without the word that the run is ready.
            let mut runs = Runs {
                space: &folder,
                unread: None,
            };
            let mut news = tracker.apply(event, at, &mut runs);
            if let Some(error) = runs.unread {
                progress_trouble.say(
                    &mut journal,
                    format!("couldn't read what the runs reported: {error}"),
                );
            }
            if tracker.take_new_drover() {
                asker.new_drover();
            }
            if outbox.keep_for(tracker.drover()) == Some(Carried::News) {
                release(&folder, &mut journal);
            }
            // `heelr review submit` labels the drover when it records a verdict, so the
            // drover hears of it now and not at the next heartbeat.
            let verdict_given = tracker.take_new_verdict();
            // A run that gets a review is ready when the review ends, and the drover hears
            // of it then. Ready news that isn't a delivery has no new work to review.
            for item in news.iter_mut().filter(|item| item.is_delivery()) {
                if reviewing::expected(&folder, &item.run) {
                    tracker.reviewing(item);
                }
            }
            if let (true, Some(quiet)) = (news.is_empty(), quiet) {
                journal.detail(quiet);
            }
            // News an earlier event couldn't write goes first.
            unwritten.write(&log, None, &mut journal);
            for item in &news {
                unwritten.write(&log, Some(item), &mut journal);
                journal.line(&item.to_text());
                if item.kind.needs_judgement() {
                    pending.push_back(item.clone());
                }
            }
            // The drover hears its news first, because starting a reviewer can take a while.
            // News that `hc` refused is tried again at each heartbeat too, because a drover
            // that sits idle at its prompt makes no other event.
            let retry = heartbeat && !pending.is_empty();
            if !paused && (!news.is_empty() || about_drover || held_ended || retry || resumed) {
                deliver_to_settled(
                    hc,
                    &folder,
                    &tracker,
                    &mut outbox,
                    &mut pending,
                    at,
                    &mut drover_trouble,
                    &mut journal,
                );
                ask_refused = false;
            }
            let mut closed = Vec::new();
            // A run that's ready here gets no review, and the line says why.
            let delivered = |item: &&News| item.is_delivery() || item.kind == Kind::Reviewing;
            if paused {
                held_deliveries.extend(news.iter().filter(delivered).cloned());
            }
            let deliveries = if resumed {
                std::mem::take(&mut held_deliveries)
            } else {
                Vec::new()
            };
            let now_delivered = news.iter().filter(delivered).filter(|_| !paused);
            for item in deliveries.iter().chain(now_delivered) {
                let said = reviewing::of_run(hc, &folder, &space_id, &item.run, at);
                closed.extend(keep(&mut owed, said, None, &mut journal));
            }
            // A review's agent whose turn ends while paused might only have been stopped,
            // so its review is tried again once the space resumes, from what it recorded.
            if paused {
                for ended in &turns_ended {
                    owed.entry(ended.worktree.clone()).or_insert_with(|| {
                        let owes = Owed {
                            worktree: ended.worktree.clone(),
                            delivered: None,
                        };
                        (owes, Complaint::default())
                    });
                }
            }
            for ended in turns_ended.iter().filter(|_| !paused) {
                let before = owed.remove(&ended.worktree);
                let delivered = before.as_ref().and_then(|(owes, _)| owes.delivered.clone());
                let said = reviewing::turn_ended_among(
                    hc,
                    &folder,
                    &space_id,
                    ended,
                    &agents.stopped(),
                    delivered.as_deref(),
                    at,
                );
                closed.extend(keep(
                    &mut owed,
                    said,
                    before.map(|(_, trouble)| trouble),
                    &mut journal,
                ));
            }
            if (heartbeat && !paused) || resumed {
                for (owes, trouble) in std::mem::take(&mut owed).into_values() {
                    let said = reviewing::retry(hc, &folder, &space_id, &owes, at);
                    closed.extend(keep(&mut owed, said, Some(trouble), &mut journal));
                }
            }
            if may_unblock && !paused {
                send_waiting(
                    hc,
                    &folder,
                    &space_id,
                    at,
                    &mut waiting_trouble,
                    &mut journal,
                );
            }
            let mut decided = Vec::new();
            if may_unblock || verdict_given {
                decided = tell_verdicts(
                    &folder,
                    &mut tracker,
                    at,
                    &mut verdict_trouble,
                    &mut journal,
                    handed::reached,
                );
                decided.extend(tell_handed(
                    &folder,
                    &mut tracker,
                    at,
                    &mut handed_trouble,
                    &mut journal,
                    handed::reached,
                ));
            }
            // A review that ended is news of its run, which the inbox and the page show.
            let mut ended_reviews = !decided.is_empty();
            for item in decided {
                unwritten.write(&log, Some(&item), &mut journal);
                journal.line(&item.to_text());
                pending.push_back(item);
            }
            for Closed { run, close, detail } in closed {
                let kind = match close {
                    Close::Ready => Kind::Ready,
                    Close::Stopped => Kind::ReviewStopped,
                };
                let reviewed = review_ended(
                    &mut tracker,
                    &folder,
                    (&run, kind, detail),
                    at,
                    &mut progress_trouble,
                    &mut journal,
                );
                if let Some(item) = reviewed {
                    unwritten.write(&log, Some(&item), &mut journal);
                    journal.line(&item.to_text());
                    pending.push_back(item);
                    ended_reviews = true;
                }
            }
            if ended_reviews && !paused {
                deliver_to_settled(
                    hc,
                    &folder,
                    &tracker,
                    &mut outbox,
                    &mut pending,
                    at,
                    &mut drover_trouble,
                    &mut journal,
                );
                ask_refused = false;
            }
            stale |= ended_reviews;
            if at >= clean_due {
                clean_due = at.saturating_add(CLEAN_EVERY_MS);
                stale |= clean_up(
                    hc,
                    root,
                    &folder,
                    &space_id,
                    at,
                    &mut clean_trouble,
                    &mut journal,
                );
            }
            if stale {
                let render = render_report(
                    root,
                    &space_id,
                    &shown,
                    at,
                    &mut journal,
                    &mut render_trouble,
                );
                stale = render == Render::Failed;
                // The page changed, so both publishers have work. A copy that fails
                // later is the `file` publisher's trouble alone.
                if render == Render::Done {
                    copy_due = true;
                    asker.owe();
                    outbox.page_changed();
                }
            }
            if copy_due {
                copy_due = !copy_report(root, &space_id, &mut journal, &mut copy_trouble);
            }
            // Every event is a chance to ask, heartbeats included, so a change that came
            // too soon after the last request is published once the time has passed.
            if pending.is_empty() && !ask_refused && !paused {
                ask_refused = ask_to_publish(
                    hc,
                    tracker.settled_drover(),
                    &mut outbox,
                    &mut asker,
                    &folder,
                    at,
                    &mut journal,
                    &mut ask_trouble,
                );
            }
        }
        // The core closes every connection when it stops, restarts, or updates.
        journal.between();
        attempt += 1;
        if !again(attempt) {
            unwritten.write(&log, None, &mut journal);
            break;
        }
        if !silent {
            journal.line(&format!(
                "`hc events` stopped for space {space_label}: following it again"
            ));
        }
    }
    Err(Error::EventsEnded { space: space_id })
}

#[cfg(test)]
mod tests;
