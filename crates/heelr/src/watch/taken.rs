//! The news the drover took. The watcher sends the drover each piece of news that needs
//! its judgement, in the order the news log holds it, and keeps what a blocked drover
//! refused for the next try. So the last piece the drover took says what it hasn't: each
//! such piece after it in the log. A watcher that starts sends that first.

use std::collections::VecDeque;
use std::fs;
use std::io;

use serde::{Deserialize, Serialize};

use super::News;
use crate::error::Error;
use crate::state::{Space, write_whole};

/// What `drover-taken.json` holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Taken {
    /// When it was written, in milliseconds since the Unix epoch.
    at: u64,
    /// The last piece of news the drover took. `None` when the drover has taken none since
    /// the space's first watcher started.
    news: Option<News>,
}

/// Records that the drover took `news`, at `at`.
pub(super) fn record(space: &Space, news: &News, at: u64) -> Result<(), Error> {
    write(
        space,
        &Taken {
            at,
            news: Some(news.clone()),
        },
    )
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
pub(super) fn not_taken(space: &Space, log: &[News], at: u64) -> Result<VecDeque<News>, Error> {
    match read(space)? {
        Some(taken) => Ok(after(&taken, log)),
        None => {
            write(space, &Taken { at, news: None })?;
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
}
