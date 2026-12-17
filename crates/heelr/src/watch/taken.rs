//! The news the drover took. The watcher sends the drover each piece of news that needs
//! its judgement, in the order the news log holds it, and keeps what a blocked drover
//! refused for the next try. So the last piece the drover took says what it hasn't: each
//! such piece after it in the log. A watcher that starts sends that first.
//!
//! `heelr news wait` takes news the watcher couldn't send, through the same record, so each
//! piece reaches the drover one way. Both read and write the record under its lock. The
//! watcher claims a piece before it asks `hc` to send it, and a wait leaves a claimed piece
//! alone: it asks the watcher for it, and the watcher cancels the send and gives it up at
//! its next event.

use std::collections::VecDeque;
use std::fs;
use std::io;

use serde::{Deserialize, Serialize};

use super::News;
use crate::error::Error;
use crate::state::{Space, lock_file, write_whole};

/// How long the watcher leaves news alone after `heelr news wait` asked for it. A wait asks
/// again every [`crate::news_wait::POLL`] while it waits, so a wait that ended without
/// taking the news holds up the watcher this long at most.
pub const WANTED_FOR_MS: u64 = 30_000;

/// What `drover-taken.json` holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Taken {
    /// When it was written, in milliseconds since the Unix epoch.
    at: u64,
    /// The last piece of news the drover took. `None` when the drover has taken none since
    /// the space's first watcher started.
    news: Option<News>,
    /// The news the watcher has asked `hc` to send, which a wait leaves alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sending: Option<News>,
    /// When a wait last asked the watcher to give up what it sends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    wanted: Option<u64>,
    /// When a wait last said it was running, so the inbox knows the drover has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    waited: Option<u64>,
}

impl Taken {
    /// Whether `wanted` asks for the news at `at`.
    fn is_wanted(&self, at: u64) -> bool {
        self.wanted
            .is_some_and(|wanted| at.saturating_sub(wanted) < WANTED_FOR_MS)
    }
}

/// Records that the drover took `news`, at `at`.
#[cfg(test)]
pub(super) fn record(space: &Space, news: &News, at: u64) -> Result<(), Error> {
    write(
        space,
        &Taken {
            at,
            news: Some(news.clone()),
            sending: None,
            wanted: None,
            waited: None,
        },
    )
}

/// What the watcher may do with a piece of news it's about to send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Claim {
    /// Send it: it's claimed, so a wait leaves it alone.
    Send,
    /// Drop it: a wait took it.
    Taken,
    /// Leave it for now: a wait asked for it, and takes it within a poll.
    Wanted,
}

/// Claims `news` for the watcher to send, at `at`, unless a wait took it or asked for it.
/// `log` is the news log, which says whether the news is behind what the drover took. A
/// space with no record has no wait to share with, so its news is sent.
pub(super) fn claim(space: &Space, log: &[News], news: &News, at: u64) -> Result<Claim, Error> {
    let _lock = lock(space)?;
    let Some(mut taken) = read(space)? else {
        return Ok(Claim::Send);
    };
    if is_taken(&taken, log, news) {
        return Ok(Claim::Taken);
    }
    if taken.is_wanted(at) {
        return Ok(Claim::Wanted);
    }
    taken.sending = Some(news.clone());
    write(space, &taken)?;
    Ok(Claim::Send)
}

/// Records that the drover took `news` from the watcher, at `at`, that the watcher sends
/// nothing now, and that no wait asks for it. News a wait took already stays where it is,
/// so what the drover took never goes back.
pub(super) fn sent(space: &Space, log: &[News], news: &News, at: u64) -> Result<(), Error> {
    let _lock = lock(space)?;
    let Some(mut taken) = read(space)? else {
        return write(
            space,
            &Taken {
                at,
                news: Some(news.clone()),
                sending: None,
                wanted: None,
                waited: None,
            },
        );
    };
    if !is_taken(&taken, log, news) {
        taken.at = at;
        taken.news = Some(news.clone());
    }
    // A wait asked for what the watcher was sending, which `hc` has typed, so the ask is
    // answered and holds up no later news.
    taken.sending = None;
    taken.wanted = None;
    write(space, &taken)
}

/// Records that the watcher sends nothing now, as after `hc` refused the news it claimed.
pub(super) fn release(space: &Space) -> Result<(), Error> {
    let _lock = lock(space)?;
    match read(space)? {
        Some(mut taken) if taken.sending.is_some() => {
            taken.sending = None;
            write(space, &taken)
        }
        _ => Ok(()),
    }
}

/// Gives up the news the watcher claimed when a wait asks for it at `at`, and says whether
/// it did. `cancel` cancels the send that `hc` holds, under the record's lock, so `hc`
/// can't type the news after the wait takes it.
pub(super) fn give_up(space: &Space, at: u64, cancel: impl FnOnce()) -> Result<bool, Error> {
    let _lock = lock(space)?;
    match read(space)? {
        Some(mut taken) if taken.sending.is_some() && taken.is_wanted(at) => {
            cancel();
            taken.sending = None;
            write(space, &taken)?;
            Ok(true)
        }
        _ => Ok(false),
    }
}

/// What came of one look by `heelr news wait`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Look {
    /// No news has waited long enough.
    Nothing,
    /// The news that waited long enough is the watcher's to send, so the wait asked for it.
    Asked,
    /// The wait took this news, the earliest first, and recorded it as taken.
    Took(Vec<News>),
}

/// Takes the news in `log` that the drover hasn't taken, at `at`, once the earliest has
/// waited `held_ms`. It's all taken, so what the drover took stays the last of it. When the
/// watcher has claimed the earliest and `watcher_alive` says it works, it asks the watcher
/// for it instead, and takes it at a later look.
pub fn look(
    space: &Space,
    log: &[News],
    at: u64,
    held_ms: u64,
    watcher_alive: bool,
) -> Result<Look, Error> {
    let _lock = lock(space)?;
    let Some(mut taken) = read(space)? else {
        return Ok(Look::Nothing);
    };
    let waiting = after(&taken, log);
    let Some(earliest) = waiting.front() else {
        return Ok(Look::Nothing);
    };
    if at.saturating_sub(earliest.at) < held_ms {
        return Ok(Look::Nothing);
    }
    let claimed = taken
        .sending
        .as_ref()
        .is_some_and(|sending| !is_taken(&taken, log, sending));
    if claimed && watcher_alive {
        taken.wanted = Some(at);
        write(space, &taken)?;
        return Ok(Look::Asked);
    }
    taken.at = at;
    taken.news = waiting.back().cloned();
    taken.sending = None;
    taken.wanted = None;
    write(space, &taken)?;
    Ok(Look::Took(waiting.into()))
}

/// Records that a wait runs, at `at`. A space with no record has no watcher to share news
/// with, so nothing is written.
pub fn note_wait(space: &Space, at: u64) -> Result<(), Error> {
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
fn lock(space: &Space) -> Result<fs::File, Error> {
    lock_file(&space.drover_taken_lock())
}

/// Whether the drover took `news` already, by what `taken` says it took last and where the
/// two are in `log`. News the log doesn't hold yet, which the watcher couldn't write, goes
/// by time.
fn is_taken(taken: &Taken, log: &[News], news: &News) -> bool {
    let Some(last) = &taken.news else {
        return news.at < taken.at;
    };
    if news == last {
        return true;
    }
    let place = |wanted: &News| log.iter().rposition(|item| item == wanted);
    match (place(news), place(last)) {
        (Some(news), Some(last)) => news < last,
        _ => news.at < last.at,
    }
}

fn write(space: &Space, taken: &Taken) -> Result<(), Error> {
    let text = serde_json::to_string(taken).expect("a record always serialises");
    write_whole(&space.drover_taken(), &text)
}

/// The news in `log` that needs the drover's judgement and that it hasn't taken, the
/// earliest first. A space whose drover never took any, from a watcher that kept no
/// record, has none: its record starts now, at `at`, so a space's old news isn't sent
/// again. When `heelr clean` removed the last news the drover took from the log, the news
/// after its time is what it hasn't taken.
/// A watcher that starts sends nothing yet, so a claim an earlier one left is dropped.
pub(super) fn not_taken(space: &Space, log: &[News], at: u64) -> Result<VecDeque<News>, Error> {
    let _lock = lock(space)?;
    match read(space)? {
        Some(mut taken) => {
            if taken.sending.take().is_some() {
                write(space, &taken)?;
            }
            Ok(after(&taken, log))
        }
        None => {
            write(
                space,
                &Taken {
                    at,
                    news: None,
                    sending: None,
                    wanted: None,
                    waited: None,
                },
            )?;
            Ok(VecDeque::new())
        }
    }
}

/// The news in `log` that waits for the drover, as [`not_taken`] gives it, without writing
/// anything: none, in a space with no record.
pub fn untold(space: &Space, log: &[News]) -> Result<VecDeque<News>, Error> {
    Ok(read(space)?.map_or_else(VecDeque::new, |taken| after(&taken, log)))
}

/// What `drover-taken.json` holds. `None` when there's no file.
fn read(space: &Space) -> Result<Option<Taken>, Error> {
    let path = space.drover_taken();
    match fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str::<Taken>(&text)
            .map(Some)
            .map_err(|source| Error::State {
                path,
                source: io::Error::new(io::ErrorKind::InvalidData, source),
            }),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(Error::State { path, source }),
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

        let look = look(&space, &log, 10 + 59_999, 60_000, true).unwrap();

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

        let first = look(&space, &log, 60_010, 60_000, true).unwrap();
        let second = look(&space, &log, 200_000, 60_000, true).unwrap();

        assert_eq!(took(&first), ["a", "c"]);
        assert_eq!(untold(&space, &log).unwrap(), VecDeque::new());
        assert_eq!(second, Look::Nothing);
    }

    #[test]
    fn look_takes_nothing_in_a_space_with_no_record() {
        let (_state, space) = space();
        let log = [news(10, Kind::Ready, "a")];

        let look = look(&space, &log, 100_000, 60_000, true).unwrap();

        assert_eq!(look, Look::Nothing);
        assert!(!space.drover_taken().exists());
    }

    #[test]
    fn claim_lets_the_watcher_send_news_nothing_took() {
        let log = [news(10, Kind::Ready, "a")];
        let (_state, space) = started(&log);

        let claim = claim(&space, &log, &log[0], 11).unwrap();

        assert_eq!(claim, Claim::Send);
        assert_eq!(read(&space).unwrap().unwrap().sending, Some(log[0].clone()));
    }

    #[test]
    fn look_asks_for_news_the_watcher_claimed_instead_of_taking_it() {
        let log = [news(10, Kind::Ready, "a")];
        let (_state, space) = started(&log);
        claim(&space, &log, &log[0], 11).unwrap();

        let look = look(&space, &log, 60_010, 60_000, true).unwrap();

        assert_eq!(look, Look::Asked);
        let taken = read(&space).unwrap().unwrap();
        assert_eq!(taken.wanted, Some(60_010));
        assert_eq!(taken.news, None, "the wait took nothing");
    }

    #[test]
    fn look_takes_news_the_watcher_claimed_when_the_watcher_is_gone() {
        let log = [news(10, Kind::Ready, "a")];
        let (_state, space) = started(&log);
        claim(&space, &log, &log[0], 11).unwrap();

        let look = look(&space, &log, 60_010, 60_000, false).unwrap();

        assert_eq!(took(&look), ["a"]);
        assert_eq!(read(&space).unwrap().unwrap().sending, None);
    }

    #[test]
    fn claim_drops_news_a_wait_took_when_both_reach_it() {
        let log = [news(10, Kind::Ready, "a")];
        let (_state, space) = started(&log);

        let look = look(&space, &log, 60_010, 60_000, true).unwrap();
        let claim = claim(&space, &log, &log[0], 60_011).unwrap();

        assert_eq!(took(&look), ["a"]);
        assert_eq!(claim, Claim::Taken);
    }

    #[test]
    fn look_takes_nothing_the_watcher_sent_when_both_reach_it() {
        let log = [news(10, Kind::Ready, "a")];
        let (_state, space) = started(&log);
        claim(&space, &log, &log[0], 11).unwrap();

        sent(&space, &log, &log[0], 60_009).unwrap();
        let look = look(&space, &log, 60_010, 60_000, true).unwrap();

        assert_eq!(look, Look::Nothing);
    }

    #[test]
    fn claim_leaves_news_a_wait_asked_for_until_the_ask_lapses() {
        let log = [news(10, Kind::Ready, "a")];
        let (_state, space) = started(&log);
        claim(&space, &log, &log[0], 11).unwrap();
        look(&space, &log, 60_010, 60_000, true).unwrap();
        release(&space).unwrap();

        let asked = claim(&space, &log, &log[0], 60_010 + WANTED_FOR_MS - 1).unwrap();
        let lapsed = claim(&space, &log, &log[0], 60_010 + WANTED_FOR_MS).unwrap();

        assert_eq!(asked, Claim::Wanted);
        assert_eq!(lapsed, Claim::Send);
    }

    #[test]
    fn give_up_cancels_the_send_and_lets_the_next_look_take_the_news() {
        let log = [news(10, Kind::Ready, "a")];
        let (_state, space) = started(&log);
        claim(&space, &log, &log[0], 11).unwrap();
        look(&space, &log, 60_010, 60_000, true).unwrap();
        let mut cancelled = false;

        let gave_up = give_up(&space, 60_020, || cancelled = true).unwrap();
        let look = look(&space, &log, 60_030, 60_000, true).unwrap();

        assert!(gave_up);
        assert!(cancelled);
        assert_eq!(took(&look), ["a"]);
        assert_eq!(read(&space).unwrap().unwrap().wanted, None);
    }

    #[test]
    fn give_up_keeps_the_send_when_no_wait_asked() {
        let log = [news(10, Kind::Ready, "a")];
        let (_state, space) = started(&log);
        claim(&space, &log, &log[0], 11).unwrap();
        let mut cancelled = false;

        let gave_up = give_up(&space, 60_020, || cancelled = true).unwrap();

        assert!(!gave_up);
        assert!(!cancelled);
        assert_eq!(read(&space).unwrap().unwrap().sending, Some(log[0].clone()));
    }

    #[test]
    fn give_up_keeps_the_send_once_the_ask_lapsed() {
        let log = [news(10, Kind::Ready, "a")];
        let (_state, space) = started(&log);
        claim(&space, &log, &log[0], 11).unwrap();
        look(&space, &log, 60_010, 60_000, true).unwrap();
        let mut cancelled = false;

        let gave_up = give_up(&space, 60_010 + WANTED_FOR_MS, || cancelled = true).unwrap();

        assert!(!gave_up);
        assert!(!cancelled);
    }

    #[test]
    fn release_lets_a_look_take_what_the_watcher_claimed() {
        let log = [news(10, Kind::Ready, "a")];
        let (_state, space) = started(&log);
        claim(&space, &log, &log[0], 11).unwrap();

        release(&space).unwrap();
        let look = look(&space, &log, 60_010, 60_000, true).unwrap();

        assert_eq!(took(&look), ["a"]);
    }

    #[test]
    fn sent_never_moves_what_the_drover_took_back() {
        let log = [news(10, Kind::Ready, "a"), news(20, Kind::Failed, "b")];
        let (_state, space) = started(&log);
        look(&space, &log, 60_010, 60_000, true).unwrap();

        sent(&space, &log, &log[0], 60_011).unwrap();

        assert_eq!(read(&space).unwrap().unwrap().news, Some(log[1].clone()));
        assert_eq!(untold(&space, &log).unwrap(), VecDeque::new());
    }

    #[test]
    fn sent_records_the_news_and_drops_the_claim() {
        let log = [news(10, Kind::Ready, "a"), news(20, Kind::Failed, "b")];
        let (_state, space) = started(&log);
        claim(&space, &log, &log[0], 11).unwrap();

        sent(&space, &log, &log[0], 12).unwrap();

        let taken = read(&space).unwrap().unwrap();
        assert_eq!(taken.news, Some(log[0].clone()));
        assert_eq!(taken.sending, None);
        assert_eq!(runs(&untold(&space, &log).unwrap()), ["b"]);
    }

    #[test]
    fn not_taken_drops_a_claim_an_earlier_watcher_left() {
        let log = [news(10, Kind::Ready, "a")];
        let (_state, space) = started(&log);
        claim(&space, &log, &log[0], 11).unwrap();

        let waiting = not_taken(&space, &log, 12).unwrap();

        assert_eq!(runs(&waiting), ["a"]);
        assert_eq!(read(&space).unwrap().unwrap().sending, None);
    }

    #[test]
    fn claim_goes_by_time_for_news_missing_from_the_log() {
        let log = [news(10, Kind::Ready, "a"), news(20, Kind::Failed, "b")];
        let (_state, space) = started(&log);
        look(&space, &log, 60_020, 60_000, true).unwrap();
        let unwritten_before = news(15, Kind::Failed, "early");
        let unwritten_after = news(30, Kind::Failed, "late");

        let before = claim(&space, &log, &unwritten_before, 60_021).unwrap();
        let after = claim(&space, &log, &unwritten_after, 60_021).unwrap();

        assert_eq!(before, Claim::Taken);
        assert_eq!(after, Claim::Send);
    }

    #[test]
    fn sent_starts_a_record_with_the_news_in_a_space_without_one() {
        let (_state, space) = space();
        let log = [news(1, Kind::Ready, "a"), news(2, Kind::Ready, "b")];

        sent(&space, &log, &log[0], 9).unwrap();

        assert_eq!(read(&space).unwrap().unwrap().news, Some(log[0].clone()));
        assert_eq!(runs(&untold(&space, &log).unwrap()), ["b"]);
    }

    #[test]
    fn claim_drops_news_from_before_the_record_started() {
        let log = [news(10, Kind::Ready, "a")];
        let (_state, space) = space();
        not_taken(&space, &log, 11).unwrap();

        let claim = claim(&space, &log, &log[0], 12).unwrap();

        assert_eq!(claim, Claim::Taken);
    }

    #[test]
    fn claim_counts_news_made_in_the_same_millisecond_by_its_place() {
        let log = [news(10, Kind::Ready, "a"), news(10, Kind::Failed, "b")];
        let (_state, space) = started(&log);
        look(&space, &log, 60_010, 60_000, true).unwrap();

        let claim = claim(&space, &log, &log[0], 60_011).unwrap();

        assert_eq!(claim, Claim::Taken);
    }

    #[test]
    fn sent_answers_a_waits_ask_so_later_news_goes_at_once() {
        let log = [news(10, Kind::Ready, "a"), news(61_000, Kind::Failed, "b")];
        let (_state, space) = started(&log);
        claim(&space, &log, &log[0], 11).unwrap();
        look(&space, &log, 60_010, 60_000, true).unwrap();

        sent(&space, &log, &log[0], 60_500).unwrap();
        let next = claim(&space, &log, &log[1], 61_000).unwrap();

        assert_eq!(read(&space).unwrap().unwrap().wanted, None);
        assert_eq!(next, Claim::Send);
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
    fn a_record_without_a_claim_reads_as_before() {
        let (_state, space) = space();
        write_whole(&space.drover_taken(), r#"{"at":3,"news":null}"#).unwrap();

        let taken = read(&space).unwrap().unwrap();

        assert_eq!(
            taken,
            Taken {
                at: 3,
                news: None,
                sending: None,
                wanted: None,
                waited: None
            }
        );
    }
}
