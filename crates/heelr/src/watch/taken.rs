//! The news the drover took. The watcher records each piece of news in `news.jsonl`, and
//! types the drover a nudge that carries none of it. The drover takes what waits with
//! `heelr news read`, or a `heelr news wait` it keeps running takes it, and both record
//! here the last piece taken. So the news after that piece in the log, that needs the
//! drover's judgement, is what it hasn't taken. Both take every piece that waits, under
//! the record's lock, so each piece is printed once.
//!
//! The watcher records here the nudge it typed last, and `heelr news read` when it last
//! ran, so the watcher nudges once for what waits, and again only once the drover read
//! since, or [`AGAIN_MS`] passed.

use std::collections::VecDeque;
use std::fs;
use std::io;

use serde::{Deserialize, Serialize};

use super::News;
use crate::error::Error;
use crate::state::{Space, lock_file, write_whole};

/// How long the watcher leaves a nudge the drover hasn't answered before it nudges again.
/// A drover mid-turn takes a typed line once its turn reaches it, which can be minutes.
pub const AGAIN_MS: u64 = 10 * 60 * 1000;

/// What `drover-taken.json` holds. A record an older watcher wrote can hold `sending` and
/// `wanted` too, which nothing reads now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Taken {
    /// When the drover last took news, in milliseconds since the Unix epoch, or when the
    /// record started, before it took any.
    at: u64,
    /// The last piece of news the drover took. `None` when the drover has taken none since
    /// the space's first watcher started.
    news: Option<News>,
    /// The last nudge `hc` typed into a drover's terminal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    nudged: Option<Nudged>,
    /// When `heelr news read` last ran, whether or not it found news. A read is the
    /// drover's answer to a nudge, and a take by `heelr news wait` isn't.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    read: Option<u64>,
    /// When a wait last said it was running, so the inbox knows the drover has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    waited: Option<u64>,
}

/// A nudge `hc` typed into a drover's terminal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Nudged {
    /// When the watcher asked `hc` to send it. `hc` can hold it for a while before it types
    /// it, and doesn't say when it did, so a `heelr news read` from this time on counts as
    /// its answer.
    pub at: u64,
    /// The drover's terminal.
    pub address: String,
}

/// Whether the watcher nudges the drover.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Due {
    /// No news waits.
    Nothing,
    /// News waits, and the drover hasn't answered its nudge yet.
    Unanswered,
    /// News waits that the drover is owed a nudge for.
    Nudge,
}

impl Taken {
    /// Whether to nudge the drover in `drover` at `at`, when `waiting` says news waits for
    /// it. The first nudge for news goes at once. One the drover answered with
    /// `heelr news read` leaves what came after the read, so another goes. One it hasn't
    /// answered goes again after [`AGAIN_MS`]. A nudge typed for another drover is none of
    /// this one's.
    fn due(&self, waiting: bool, drover: &str, at: u64) -> Due {
        if !waiting {
            return Due::Nothing;
        }
        // A read in the nudge's own millisecond might have come first. It counts, so the
        // doubt costs a second nudge and never a nudge missed.
        let read_since = |nudged: &Nudged| self.read.is_some_and(|read| read >= nudged.at);
        let answered =
            |nudged: &Nudged| read_since(nudged) || at.saturating_sub(nudged.at) >= AGAIN_MS;
        match &self.nudged {
            Some(nudged) if nudged.address == drover && !answered(nudged) => Due::Unanswered,
            _ => Due::Nudge,
        }
    }
}

/// Records that the drover took `news`, at `at`.
#[cfg(test)]
pub(super) fn record(space: &Space, news: &News, at: u64) -> anyhow::Result<()> {
    write(
        space,
        &Taken {
            at,
            news: Some(news.clone()),
            nudged: None,
            read: None,
            waited: None,
        },
    )
}

/// Whether the watcher nudges the drover in `drover` at `at`, as the record and `log` say.
/// A space with no record has no news that waits.
pub(super) fn nudge_due(space: &Space, log: &[News], drover: &str, at: u64) -> anyhow::Result<Due> {
    let _lock = lock(space)?;
    Ok(read(space)?.map_or(Due::Nothing, |taken| {
        taken.due(!after(&taken, log).is_empty(), drover, at)
    }))
}

/// Records that `hc` typed the nudge the watcher asked it to send to `drover` at `at`.
pub(super) fn nudged(space: &Space, drover: &str, at: u64) -> anyhow::Result<()> {
    let _lock = lock(space)?;
    match read(space)? {
        Some(mut taken) => {
            taken.nudged = Some(Nudged {
                at,
                address: drover.to_string(),
            });
            write(space, &taken)
        }
        None => Ok(()),
    }
}

/// The last nudge `hc` typed into a drover's terminal. `None` when there's none, or the
/// record can't be read.
pub fn last_nudge(space: &Space) -> Option<Nudged> {
    read(space).ok().flatten()?.nudged
}

/// What came of one look by `heelr news read` or `heelr news wait`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Look {
    /// No news has waited long enough.
    Nothing,
    /// The look took this news, the earliest first, and recorded it as taken.
    Took(Vec<News>),
}

/// Takes the news in `log` that the drover hasn't taken, at `at`, once the earliest has
/// waited `held_ms`, as `heelr news wait` does. It's all taken, so what the drover took
/// stays the last of it.
///
/// # Errors
///
/// Returns [`Error::State`] when the record of what the drover took can't be locked, read, or
/// written.
pub fn look(space: &Space, log: &[News], at: u64, held_ms: u64) -> anyhow::Result<Look> {
    let _lock = lock(space)?;
    let Some(mut taken) = read(space)? else {
        return Ok(Look::Nothing);
    };
    let took = take(&mut taken, log, at, held_ms);
    if let Look::Took(_) = took {
        write(space, &taken)?;
    }
    Ok(took)
}

/// Takes all the news in `log` that the drover hasn't taken, at `at`, as `heelr news read`
/// does, and records that the drover read, which answers the last nudge.
///
/// # Errors
///
/// Returns [`Error::State`] when the record of what the drover took can't be locked, read, or
/// written.
pub fn read_now(space: &Space, log: &[News], at: u64) -> anyhow::Result<Look> {
    let _lock = lock(space)?;
    let Some(mut taken) = read(space)? else {
        return Ok(Look::Nothing);
    };
    let took = take(&mut taken, log, at, 0);
    taken.read = Some(at);
    write(space, &taken)?;
    Ok(took)
}

/// Takes into `taken` the news in `log` it says waits, at `at`, once the earliest has
/// waited `held_ms`.
fn take(taken: &mut Taken, log: &[News], at: u64, held_ms: u64) -> Look {
    let waiting = after(taken, log);
    let Some(earliest) = waiting.front() else {
        return Look::Nothing;
    };
    if at.saturating_sub(earliest.at) < held_ms {
        return Look::Nothing;
    }
    taken.at = at;
    taken.news = waiting.back().cloned();
    Look::Took(waiting.into())
}

/// Records that a wait runs, at `at`. A space with no record has no watcher to share news
/// with, so nothing is written.
///
/// # Errors
///
/// Returns [`Error::State`] when the record of what the drover took can't be locked, read, or
/// written.
pub fn note_wait(space: &Space, at: u64) -> anyhow::Result<()> {
    let _lock = lock(space)?;
    match read(space)? {
        Some(mut taken) => {
            taken.waited = Some(at);
            write(space, &taken)
        }
        None => Ok(()),
    }
}

/// When a wait last said it was running. `None` when none has, or the record can't be read.
pub fn last_wait(space: &Space) -> Option<u64> {
    read(space).ok().flatten()?.waited
}

/// Locks the record until the returned file is dropped.
fn lock(space: &Space) -> anyhow::Result<fs::File> {
    Ok(lock_file(&space.drover_taken_lock())?)
}

fn write(space: &Space, taken: &Taken) -> anyhow::Result<()> {
    let text = serde_json::to_string(taken).expect("a record should always serialise");
    Ok(write_whole(&space.drover_taken(), &text)?)
}

/// The news in `log` that needs the drover's judgement and that it hasn't taken, the
/// earliest first. A space whose drover never took any, from a watcher that kept no
/// record, has none: its record starts now, at `at`, so a space's old news isn't sent
/// again. When `heelr clean` removed the last news the drover took from the log, the news
/// after its time is what it hasn't taken.
pub(super) fn not_taken(space: &Space, log: &[News], at: u64) -> anyhow::Result<VecDeque<News>> {
    let _lock = lock(space)?;
    match read(space)? {
        Some(taken) => Ok(after(&taken, log)),
        None => {
            write(
                space,
                &Taken {
                    at,
                    news: None,
                    nudged: None,
                    read: None,
                    waited: None,
                },
            )?;
            Ok(VecDeque::new())
        }
    }
}

/// The news in `log` that waits for the drover, as [`not_taken`] gives it, without writing
/// anything: none, in a space with no record.
///
/// # Errors
///
/// Returns [`Error::State`] when the record of what the drover took can't be read.
pub fn untold(space: &Space, log: &[News]) -> anyhow::Result<VecDeque<News>> {
    Ok(read(space)?.map_or_else(VecDeque::new, |taken| after(&taken, log)))
}

/// What `drover-taken.json` holds. `None` when there's no file.
fn read(space: &Space) -> anyhow::Result<Option<Taken>> {
    let path = space.drover_taken();
    match fs::read_to_string(&path) {
        Ok(text) => Ok(serde_json::from_str::<Taken>(&text)
            .map(Some)
            .map_err(|source| Error::State {
                path,
                source: io::Error::new(io::ErrorKind::InvalidData, source),
            })?),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(Error::State { path, source }.into()),
    }
}

/// The news in `log` after what `taken` says the drover took last, that needs its judgement.
fn after(taken: &Taken, log: &[News]) -> VecDeque<News> {
    // Where the drover's last news is in the log, or else the time the news not taken
    // follows. That's the last news's own millisecond, because news made later in it
    // counts, and the last isn't in the log to be counted again.
    let (place, since) = match &taken.news {
        Some(last) => (log.iter().rposition(|news| news == last), last.at),
        None => (None, taken.at),
    };
    log.iter()
        .enumerate()
        .filter(|(index, news)| {
            let after = place.map_or(news.at >= since, |place| *index > place);
            news.kind.needs_judgement() && after
        })
        .map(|(_, news)| news.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::watch::Kind;

    fn news(at: u64, kind: Kind, run: &str) -> News {
        News {
            at,
            kind,
            run: run.to_string(),
            address: "t2".to_string(),
            detail: None,
        }
    }

    fn space() -> (tempfile::TempDir, Space) {
        let state = tempfile::tempdir().unwrap();
        let space = Space::new(state.path(), "sp1").unwrap();
        (state, space)
    }

    fn runs(news: &VecDeque<News>) -> Vec<&str> {
        news.iter().map(|news| news.run.as_str()).collect()
    }

    #[test]
    fn not_taken_is_the_news_after_the_last_the_drover_took_that_needs_it() {
        let (_state, space) = space();
        let log = [
            news(1, Kind::Ready, "a"),
            news(2, Kind::Failed, "b"),
            news(3, Kind::WorkingAgain, "c"),
            news(4, Kind::NeedsYou, "d"),
        ];
        record(&space, &log[0], 1).unwrap();

        let not_taken = not_taken(&space, &log, 9).unwrap();

        assert_eq!(runs(&not_taken), ["b", "d"]);
    }

    #[test]
    fn not_taken_counts_news_made_in_the_same_millisecond_by_its_place() {
        let (_state, space) = space();
        let log = [news(5, Kind::Ready, "a"), news(5, Kind::Ready, "b")];
        record(&space, &log[0], 5).unwrap();

        let not_taken = not_taken(&space, &log, 9).unwrap();

        assert_eq!(runs(&not_taken), ["b"]);
    }

    #[test]
    fn not_taken_goes_by_time_when_the_last_news_taken_was_cleaned_away() {
        let (_state, space) = space();
        record(&space, &news(3, Kind::Ready, "gone"), 3).unwrap();
        let log = [news(2, Kind::Ready, "a"), news(4, Kind::Failed, "b")];

        let not_taken = not_taken(&space, &log, 9).unwrap();

        assert_eq!(runs(&not_taken), ["b"]);
    }

    #[test]
    fn not_taken_keeps_news_from_the_millisecond_of_the_last_news_taken_once_it_was_cleaned_away() {
        let (_state, space) = space();
        record(&space, &news(3, Kind::Ready, "gone"), 3).unwrap();
        let log = [news(3, Kind::Failed, "same"), news(4, Kind::Failed, "b")];

        let not_taken = not_taken(&space, &log, 9).unwrap();

        assert_eq!(runs(&not_taken), ["same", "b"]);
    }

    #[test]
    fn not_taken_starts_a_record_and_sends_no_old_news_in_a_space_without_one() {
        let (_state, space) = space();
        let log = [news(2, Kind::Ready, "old")];

        let first = not_taken(&space, &log, 7).unwrap();
        let later = [news(2, Kind::Ready, "old"), news(7, Kind::Failed, "new")];
        let second = not_taken(&space, &later, 9).unwrap();

        assert!(first.is_empty(), "{first:?}");
        assert_eq!(runs(&second), ["new"]);
    }

    #[test]
    fn untold_is_what_not_taken_gives_and_writes_no_record() {
        let (_state, space) = space();
        let log = [news(1, Kind::Ready, "a"), news(2, Kind::Failed, "b")];

        let before = untold(&space, &log).unwrap();
        record(&space, &log[0], 1).unwrap();
        let after = untold(&space, &log).unwrap();

        assert!(before.is_empty(), "{before:?}");
        assert_eq!(runs(&after), ["b"]);
        assert_eq!(after, not_taken(&space, &log, 9).unwrap());
    }

    #[test]
    fn untold_starts_no_record() {
        let (_state, space) = space();

        untold(&space, &[news(1, Kind::Ready, "a")]).unwrap();

        assert!(!space.drover_taken().exists());
    }

    #[test]
    fn not_taken_is_nothing_once_the_drover_took_the_last() {
        let (_state, space) = space();
        let log = [news(1, Kind::Ready, "a"), news(2, Kind::Failed, "b")];
        record(&space, &log[1], 2).unwrap();

        let not_taken = not_taken(&space, &log, 9).unwrap();

        assert!(not_taken.is_empty(), "{not_taken:?}");
    }

    /// A space whose watcher started at 1, and whose log holds `log`.
    fn started(log: &[News]) -> (tempfile::TempDir, Space) {
        let (state, space) = space();
        not_taken(&space, log, 1).unwrap();
        (state, space)
    }

    fn took(look: &Look) -> Vec<&str> {
        match look {
            Look::Took(news) => news.iter().map(|news| news.run.as_str()).collect(),
            other => panic!("expected news, got {other:?}"),
        }
    }

    #[test]
    fn look_takes_nothing_before_the_earliest_news_waited_long_enough() {
        let log = [news(10, Kind::Ready, "a")];
        let (_state, space) = started(&log);

        let look = look(&space, &log, 10 + 59_999, 60_000).unwrap();

        assert_eq!(look, Look::Nothing);
    }

    #[test]
    fn look_takes_every_piece_not_taken_once_the_earliest_waited_long_enough() {
        let log = [
            news(10, Kind::Ready, "a"),
            news(20, Kind::WorkingAgain, "b"),
            news(70_000, Kind::Failed, "c"),
        ];
        let (_state, space) = started(&log);

        let first = look(&space, &log, 60_010, 60_000).unwrap();
        let second = look(&space, &log, 200_000, 60_000).unwrap();

        assert_eq!(took(&first), ["a", "c"]);
        assert_eq!(untold(&space, &log).unwrap(), VecDeque::new());
        assert_eq!(second, Look::Nothing);
    }

    #[test]
    fn look_takes_nothing_in_a_space_with_no_record() {
        let (_state, space) = space();
        let log = [news(10, Kind::Ready, "a")];

        let look = look(&space, &log, 100_000, 60_000).unwrap();

        assert_eq!(look, Look::Nothing);
        assert!(!space.drover_taken().exists());
    }

    #[test]
    fn note_wait_records_when_a_wait_last_ran() {
        let (_state, space) = started(&[]);

        note_wait(&space, 42).unwrap();

        assert_eq!(last_wait(&space), Some(42));
    }

    #[test]
    fn note_wait_writes_nothing_in_a_space_with_no_record() {
        let (_state, space) = space();

        note_wait(&space, 42).unwrap();

        assert!(!space.drover_taken().exists());
        assert_eq!(last_wait(&space), None);
    }

    #[test]
    fn a_record_an_older_watcher_wrote_reads_without_its_claim() {
        let (_state, space) = space();
        let sending = serde_json::to_string(&news(2, Kind::Ready, "a")).unwrap();
        let record = format!(r#"{{"at":3,"news":null,"sending":{sending},"wanted":4}}"#);
        write_whole(&space.drover_taken(), &record).unwrap();

        let taken = read(&space).unwrap().unwrap();

        assert_eq!(
            taken,
            Taken {
                at: 3,
                news: None,
                nudged: None,
                read: None,
                waited: None
            }
        );
    }

    /// A record whose drover last read at `read`, and was last nudged at `nudged` in t1.
    fn taken(read: Option<u64>, nudged: Option<u64>) -> Taken {
        Taken {
            at: 1,
            news: None,
            nudged: nudged.map(|at| Nudged {
                at,
                address: "t1".to_string(),
            }),
            read,
            waited: None,
        }
    }

    #[test]
    fn due_is_never_so_when_no_news_waits() {
        let due = [
            taken(None, None),
            taken(None, Some(2)),
            taken(Some(5), Some(2)),
        ]
        .map(|taken| taken.due(false, "t1", 2 + AGAIN_MS));

        assert_eq!(due, [Due::Nothing; 3]);
    }

    #[test]
    fn due_is_so_for_news_no_nudge_was_typed_for() {
        let due = taken(None, None).due(true, "t1", 2);

        assert_eq!(due, Due::Nudge);
    }

    #[test]
    fn due_waits_while_a_nudge_is_unanswered_and_younger_than_again_ms() {
        let record = taken(None, Some(10));

        let due = [10, 10 + AGAIN_MS - 1, 10 + AGAIN_MS].map(|at| record.due(true, "t1", at));

        assert_eq!(due, [Due::Unanswered, Due::Unanswered, Due::Nudge]);
    }

    #[test]
    fn due_is_so_once_the_drover_read_from_the_nudges_millisecond_on() {
        let due = [
            taken(Some(9), Some(10)),
            taken(Some(10), Some(10)),
            taken(Some(11), Some(10)),
        ]
        .map(|record| record.due(true, "t1", 12));

        assert_eq!(due, [Due::Unanswered, Due::Nudge, Due::Nudge]);
    }

    #[test]
    fn due_is_so_for_a_drover_another_drovers_nudge_was_typed_for() {
        let record = taken(None, Some(10));

        let due = record.due(true, "t9", 11);

        assert_eq!(due, Due::Nudge);
    }

    #[test]
    fn nudge_due_reads_the_record_and_the_log() {
        let log = [
            news(10, Kind::Ready, "a"),
            news(20, Kind::WorkingAgain, "b"),
        ];
        let (_state, space) = started(&log);

        let first = nudge_due(&space, &log, "t1", 30).unwrap();
        nudged(&space, "t1", 30).unwrap();
        let unanswered = nudge_due(&space, &log, "t1", 31).unwrap();
        read_now(&space, &log, 40).unwrap();
        let read = nudge_due(&space, &log, "t1", 41).unwrap();

        assert_eq!(
            (first, unanswered, read),
            (Due::Nudge, Due::Unanswered, Due::Nothing)
        );
        assert_eq!(
            last_nudge(&space),
            Some(Nudged {
                at: 30,
                address: "t1".to_string()
            })
        );
    }

    #[test]
    fn nudge_due_is_so_for_news_after_a_read_that_found_nothing() {
        let log = [news(50, Kind::Failed, "b")];
        let (_state, space) = started(&[]);
        nudged(&space, "t1", 30).unwrap();
        read_now(&space, &[], 40).unwrap();

        let due = nudge_due(&space, &log, "t1", 51).unwrap();

        assert_eq!(due, Due::Nudge);
    }

    #[test]
    fn nudge_due_counts_no_take_by_a_wait_as_an_answer() {
        let log = [news(10, Kind::Ready, "a"), news(50, Kind::Failed, "b")];
        let (_state, space) = started(&log[..1]);
        nudged(&space, "t1", 30).unwrap();
        look(&space, &log[..1], 40, 0).unwrap();

        let due = nudge_due(&space, &log, "t1", 51).unwrap();

        assert_eq!(due, Due::Unanswered);
    }

    #[test]
    fn nudge_due_is_not_so_in_a_space_with_no_record() {
        let (_state, space) = space();
        let log = [news(10, Kind::Ready, "a")];

        let due = nudge_due(&space, &log, "t1", 11).unwrap();
        nudged(&space, "t1", 11).unwrap();
        read_now(&space, &log, 12).unwrap();

        assert_eq!(due, Due::Nothing);
        assert!(!space.drover_taken().exists());
    }

    #[test]
    fn look_keeps_the_nudge_and_the_wait() {
        let log = [news(10, Kind::Ready, "a")];
        let (_state, space) = started(&log);
        nudged(&space, "t1", 11).unwrap();
        note_wait(&space, 12).unwrap();

        look(&space, &log, 13, 0).unwrap();

        assert_eq!(last_nudge(&space).map(|nudged| nudged.at), Some(11));
        assert_eq!(last_wait(&space), Some(12));
    }

    #[test]
    fn look_with_no_wait_takes_news_made_this_millisecond() {
        let log = [news(10, Kind::Ready, "a")];
        let (_state, space) = started(&log);

        let look = look(&space, &log, 10, 0).unwrap();

        assert_eq!(took(&look), ["a"]);
    }
}
