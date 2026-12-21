//! What the watcher writes. Each line goes to its terminal and to the space's
//! `watch.jsonl`, so closing the terminal loses nothing.

use std::cell::Cell;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Write;

use serde::{Deserialize, Serialize};

#[cfg(doc)]
use crate::error::Error;
use crate::state::{Amend, Log, Space};

/// How many of its newest lines a space's log keeps when `heelr clean` removes the rest.
pub const LINES_KEPT: usize = 500;

/// Something the watcher wrote, as the space's `watch.jsonl` holds it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Logged {
    /// When it was written, in milliseconds since the Unix epoch.
    pub at: u64,
    /// What the watcher wrote to its terminal. What a clean-up removed takes several lines.
    pub text: String,
}

impl Logged {
    /// What tells this line from another. Lines of one event share a time, so a time
    /// doesn't.
    pub(crate) fn digest(&self) -> u64 {
        OldLines::of(std::slice::from_ref(self)).digest
    }
}

/// Some lines at the start of a space's log: how many, and what they say. The watcher adds
/// to the log's end, so they stay its first lines until one of them goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct OldLines {
    pub(crate) count: usize,
    pub(crate) digest: u64,
}

impl OldLines {
    pub(crate) fn of(lines: &[Logged]) -> Self {
        let mut hasher = DefaultHasher::new();
        for line in lines {
            (line.at, &line.text).hash(&mut hasher);
        }
        Self {
            count: lines.len(),
            digest: hasher.finish(),
        }
    }

    /// Whether `lines` starts with these.
    pub(crate) fn start(&self, lines: &[Logged]) -> bool {
        lines
            .get(..self.count)
            .is_some_and(|first| Self::of(first) == *self)
    }
}

/// Where a [`Journal`] keeps what it writes, and the clock it reads.
struct Kept<'a> {
    log: Log,
    now: &'a dyn Fn() -> u64,
    /// The time of the event the watcher handles now. `None` between events.
    at: Option<u64>,
    /// Whether the last line couldn't be added to the log.
    failed: bool,
}

/// What the watcher writes to its terminal and to the space's log.
pub(super) struct Journal<'a, W: Write> {
    out: &'a mut W,
    /// Whether to write what `--debug` adds: each event, and what came of it.
    debug: bool,
    kept: Option<Kept<'a>>,
}

impl<'a, W: Write> Journal<'a, W> {
    /// A journal that writes to `out` alone.
    pub(super) fn new(out: &'a mut W, debug: bool) -> Self {
        Self {
            out,
            debug,
            kept: None,
        }
    }

    /// The journal, adding each line to `log` as well, with the time `now` gives.
    #[must_use]
    pub(super) fn keeping(mut self, log: Log, now: &'a dyn Fn() -> u64) -> Self {
        self.kept = Some(Kept {
            log,
            now,
            at: None,
            failed: false,
        });
        self
    }

    /// Notes that the watcher handles an event it read the clock for at `at`, so each line
    /// until the next call carries that time and the clock isn't read again.
    pub(super) fn during(&mut self, at: u64) {
        if let Some(kept) = &mut self.kept {
            kept.at = Some(at);
        }
    }

    /// Notes that no event is being handled, so the next line reads the clock.
    pub(super) fn between(&mut self) {
        if let Some(kept) = &mut self.kept {
            kept.at = None;
        }
    }

    /// Writes a line. Neither a terminal that can't be written to nor a log that can't
    /// stops the watcher. A log that can't be written says so once on the terminal.
    pub(super) fn line(&mut self, text: &str) {
        let _ = writeln!(self.out, "{text}");
        let Some(kept) = &mut self.kept else {
            return;
        };
        let line = Logged {
            at: kept.at.unwrap_or_else(|| (kept.now)()),
            text: text.to_string(),
        };
        match kept.log.append(&line) {
            Ok(()) => kept.failed = false,
            Err(error) => {
                if !kept.failed {
                    let _ = writeln!(
                        self.out,
                        "couldn't keep this in the watcher's log: {error:#}"
                    );
                }
                kept.failed = true;
            }
        }
    }

    /// Writes a line that only `--debug` shows.
    pub(super) fn detail(&mut self, text: &str) {
        if self.debug {
            self.line(text);
        }
    }
}

/// The start of the line a watcher writes when it starts, before the space's name.
pub const STARTED: &str = "watching space ";

/// When the watcher of a space last started, and when it last wrote anything, from its
/// log, in milliseconds since the Unix epoch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "WatcherSeen"))]
pub struct Seen {
    /// The time of the newest line that starts with [`STARTED`]. `None` when the log holds
    /// none, such as after `heelr clean` removed it.
    pub started: Option<u64>,
    /// The time of the newest line. `None` when the log is empty.
    pub last: Option<u64>,
}

/// When the watcher of `space` last started, and last wrote anything. It reads the log
/// from its end back to the newest start alone, so a long log costs no more.
///
/// # Errors
///
/// Returns [`Error::State`] when the watcher's log is there and can't be read.
pub fn seen(space: &Space) -> anyhow::Result<Seen> {
    let mut seen = Seen {
        started: None,
        last: None,
    };
    space.watch_log().back(|line: Logged| {
        seen.last.get_or_insert(line.at);
        if line.text.starts_with(STARTED) {
            seen.started = Some(line.at);
        }
        seen.started.is_none()
    })?;
    Ok(seen)
}

/// The last `most` things the watcher of `space` wrote, the newest first.
///
/// # Errors
///
/// Returns [`Error::State`] when the watcher's log is there and can't be read.
pub fn latest(space: &Space, most: usize) -> anyhow::Result<Vec<Logged>> {
    let mut lines = space.watch_log().tail(most)?;
    lines.reverse();
    Ok(lines)
}

/// Whether `heelr clean` removes `line`, which has `newer` lines after it in the log. The
/// newest [`LINES_KEPT`] stay, and with `since`, so does a line written then or later.
fn goes(line: &Logged, newer: usize, since: Option<u64>) -> bool {
    newer >= LINES_KEPT && since.is_none_or(|since| line.at < since)
}

/// The name the space `id` had when its watcher last started under one, from the line the
/// watcher writes then: `watching space Heelr (sp1)`. `None` when the log holds no such line.
pub(crate) fn space_called(space: &Space, id: &str) -> anyhow::Result<Option<String>> {
    let mut called = None;
    space.watch_log().back(|line: Logged| {
        called = line
            .text
            .strip_prefix(STARTED)
            .and_then(|shown| shown.strip_suffix(&format!(" ({id})")))
            .map(str::to_string);
        called.is_none()
    })?;
    Ok(called)
}

/// The lines of the log of `space` that [`trim`] would remove, the oldest first.
pub(crate) fn old_lines(space: &Space, since: Option<u64>) -> anyhow::Result<Vec<Logged>> {
    let lines = space.watch_log().read::<Logged>()?.records;
    let count = lines.len();
    Ok(lines
        .into_iter()
        .enumerate()
        .filter(|(place, line)| goes(line, count - 1 - place, since))
        .map(|(_, line)| line)
        .collect())
}

/// Removes the lines of the log of `space` that are older than its newest [`LINES_KEPT`],
/// under the log's lock, and says how many went. With `since`, a line written at that time
/// or later stays too. With `listed`, only those lines go, and none does when the log no
/// longer starts with them.
pub(crate) fn trim(
    space: &Space,
    since: Option<u64>,
    listed: Option<OldLines>,
) -> anyhow::Result<usize> {
    let count = Cell::new(0);
    // How many of the first lines can go.
    let most = Cell::new(0);
    let mut place = 0;
    let mut removed = 0;
    space.watch_log().amend(
        |lines: &[Logged]| {
            count.set(lines.len());
            most.set(match listed {
                Some(listed) if listed.start(lines) => listed.count,
                Some(_) => 0,
                None => lines.len(),
            });
            Ok(())
        },
        |line| {
            place += 1;
            if place <= most.get() && goes(line, count.get() - place, since) {
                removed += 1;
                Amend::Remove
            } else {
                Amend::Keep
            }
        },
    )?;
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::watch::fixture::logged;

    fn space() -> (tempfile::TempDir, Space) {
        let state = tempfile::tempdir().unwrap();
        let space = Space::new(state.path(), "sp1").unwrap();
        (state, space)
    }

    fn times(space: &Space) -> Vec<u64> {
        let lines = space.watch_log().read::<Logged>().unwrap().records;
        lines.into_iter().map(|line| line.at).collect()
    }

    #[test]
    fn line_adds_what_it_writes_to_the_log_with_the_time_of_the_event() {
        let (_state, space) = space();
        let mut out = Vec::new();
        let now = || panic!("the clock isn't read during an event");
        let mut journal = Journal::new(&mut out, false).keeping(space.watch_log(), &now);

        journal.during(7);
        journal.line("run `fix-anchors` is ready in terminal t2");
        journal.line("found nothing");

        assert_eq!(
            String::from_utf8(out).unwrap(),
            "run `fix-anchors` is ready in terminal t2\nfound nothing\n"
        );
        // Fails if the journal and `latest` agree with each other but not with JSON lines.
        assert_eq!(
            std::fs::read_to_string(space.watch_log().path()).unwrap(),
            "{\"at\":7,\"text\":\"run `fix-anchors` is ready in terminal t2\"}\n\
             {\"at\":7,\"text\":\"found nothing\"}\n"
        );
    }

    #[test]
    fn seen_gives_when_the_watcher_last_started_and_last_wrote() {
        let (_state, space) = space();
        let mut out = Vec::new();
        let clock = Cell::new(0);
        let now = || clock.get();
        let mut journal = Journal::new(&mut out, false).keeping(space.watch_log(), &now);
        for (at, text) in [
            (1, "watching space a"),
            (2, "found nothing"),
            (3, "watching space a"),
            (4, "run `x` is ready"),
        ] {
            clock.set(at);
            journal.line(text);
        }

        let seen = seen(&space).unwrap();

        assert_eq!(
            seen,
            Seen {
                started: Some(3),
                last: Some(4),
            }
        );
    }

    #[test]
    fn seen_finds_a_start_far_back_in_a_long_log() {
        let (_state, space) = space();
        logged(&space, [1]);
        let log = space.watch_log();
        log.append(&Logged {
            at: 2,
            text: "watching space a".to_string(),
        })
        .unwrap();
        for at in 3..=2_000 {
            log.append(&Logged {
                at,
                text: format!("line {at}"),
            })
            .unwrap();
        }

        let seen = seen(&space).unwrap();

        assert_eq!(
            seen,
            Seen {
                started: Some(2),
                last: Some(2_000),
            }
        );
    }

    #[test]
    fn seen_gives_nothing_for_a_space_whose_watcher_wrote_nothing() {
        let (_state, space) = space();

        assert_eq!(
            seen(&space).unwrap(),
            Seen {
                started: None,
                last: None,
            }
        );
    }

    #[test]
    fn line_reads_the_clock_between_events() {
        let (_state, space) = space();
        let mut out = Vec::new();
        let clock = Cell::new(40);
        let now = || clock.replace(clock.get() + 1);
        let mut journal = Journal::new(&mut out, false).keeping(space.watch_log(), &now);

        journal.line("watching space sp1");
        journal.during(7);
        journal.line("during an event");
        journal.between();
        journal.line("following it again");
        journal.line("following it again");

        assert_eq!(times(&space), [40, 7, 41, 42]);
    }

    #[test]
    fn detail_keeps_a_line_only_with_debug() {
        let (_state, space) = space();
        let now = || 3;

        let mut quiet = Vec::new();
        let mut journal = Journal::new(&mut quiet, false).keeping(space.watch_log(), &now);
        journal.detail("event: quiet");
        let mut loud = Vec::new();
        let mut journal = Journal::new(&mut loud, true).keeping(space.watch_log(), &now);
        journal.detail("event: loud");

        assert_eq!(String::from_utf8(quiet).unwrap(), "");
        assert_eq!(String::from_utf8(loud).unwrap(), "event: loud\n");
        assert_eq!(
            latest(&space, 9).unwrap(),
            [Logged {
                at: 3,
                text: "event: loud".to_string()
            }]
        );
    }

    #[test]
    fn line_says_once_that_the_log_cannot_be_written_and_again_after_it_could() {
        let (_state, space) = space();
        let log = space.watch_log();
        // A folder is where the log goes.
        std::fs::create_dir_all(log.path()).unwrap();
        let mut out = Vec::new();
        let now = || 3;
        let mut journal = Journal::new(&mut out, false).keeping(log.clone(), &now);

        journal.line("one");
        journal.line("two");
        std::fs::remove_dir(log.path()).unwrap();
        journal.line("three");
        std::fs::remove_file(log.path()).unwrap();
        std::fs::create_dir_all(log.path()).unwrap();
        journal.line("four");

        let out = String::from_utf8(out).unwrap();
        let said: Vec<_> = out
            .lines()
            .map(|line| line.split(':').next().unwrap())
            .collect();
        let trouble = "couldn't keep this in the watcher's log";
        assert_eq!(
            said,
            ["one", trouble, "two", "three", "four", trouble],
            "{out}"
        );
    }

    #[test]
    fn latest_gives_the_newest_first_and_no_more_than_asked() {
        let (_state, space) = space();
        logged(&space, 1..=5);

        let lines = latest(&space, 2).unwrap();

        assert_eq!(
            lines,
            [
                Logged {
                    at: 5,
                    text: "line 5".to_string()
                },
                Logged {
                    at: 4,
                    text: "line 4".to_string()
                },
            ]
        );
    }

    #[test]
    fn trim_removes_all_but_the_newest_lines_and_says_how_many() {
        let (_state, space) = space();
        let last = LINES_KEPT as u64 + 2;
        logged(&space, 1..=last);

        let counted = old_lines(&space, None).unwrap();
        let removed = trim(&space, None, None).unwrap();

        assert_eq!(counted.len(), 2);
        assert_eq!(removed, 2);
        assert_eq!(times(&space), (3..=last).collect::<Vec<_>>());
    }

    #[test]
    fn trim_leaves_a_log_no_longer_than_it_keeps() {
        let (_state, space) = space();
        logged(&space, 1..=LINES_KEPT as u64);

        let counted = old_lines(&space, None).unwrap();
        let removed = trim(&space, None, None).unwrap();
        let missing = trim(&Space::new(space.dir(), "sp2").unwrap(), None, None).unwrap();

        assert_eq!((counted.len(), removed, missing), (0, 0, 0));
        assert_eq!(times(&space).len(), LINES_KEPT);
    }

    #[test]
    fn trim_removes_only_the_listed_lines_and_none_once_one_of_them_went() {
        let (_state, space) = space();
        let last = LINES_KEPT as u64 + 3;
        logged(&space, 1..=last);
        let listed = OldLines::of(&old_lines(&space, None).unwrap()[..2]);

        let removed = trim(&space, None, Some(listed)).unwrap();
        let after = times(&space);
        let again = trim(&space, None, Some(listed)).unwrap();

        assert_eq!(removed, 2);
        assert_eq!(after, (3..=last).collect::<Vec<_>>());
        assert_eq!(again, 0);
        assert_eq!(times(&space), after);
    }

    #[test]
    fn trim_with_a_time_keeps_an_old_line_written_then_or_later() {
        let (_state, space) = space();
        let last = LINES_KEPT as u64 + 3;
        logged(&space, 1..=last);

        let counted = old_lines(&space, Some(2)).unwrap();
        let removed = trim(&space, Some(2), None).unwrap();

        assert_eq!(counted.len(), 1);
        assert_eq!(removed, 1);
        assert_eq!(times(&space), (2..=last).collect::<Vec<_>>());
    }
}
