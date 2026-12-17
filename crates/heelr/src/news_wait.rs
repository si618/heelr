//! `heelr news wait`: catches the news the watcher couldn't send the drover. `hc send` stays
//! the way news reaches the drover. A drover whose agent wakes it when a background command
//! ends keeps a wait running, and the wait ends once news has gone untaken for as long as
//! `--held` says. It prints that news, which it records as taken in the record the watcher
//! keeps, so the watcher never sends it.

use std::path::Path;
use std::time::Duration;

use serde::Serialize;

use crate::error::Error;
use crate::hc::{Hc, space_of};
use crate::state::Space;
use crate::up;
use crate::watch::{self, Look, News};

/// How long a wait leaves between two looks at the news.
pub const POLL: Duration = Duration::from_secs(2);

/// How often a wait records that it runs, so the inbox knows the drover has one.
pub const NOTED_EVERY: Duration = Duration::from_secs(15);

/// How long news waits for the watcher before a wait takes it, unless `--held` says
/// otherwise: a minute, so news the drover takes in the usual way never reaches the wait.
pub const HELD: Duration = Duration::from_secs(60);

/// The news a wait took, the earliest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Caught {
    pub news: Vec<News>,
}

impl Caught {
    /// A line for each piece, with its id, as the watcher would have sent it.
    pub fn to_text(&self) -> String {
        let lines: Vec<String> = self.news.iter().map(News::to_message).collect();
        lines.join("\n")
    }
}

/// Waits until news for the drover of `space`, or of the space this runs in, has gone
/// untaken for `held`, then takes it. `now` reads the clock, and `sleep` waits between
/// looks.
pub fn wait(
    hc: &impl Hc,
    root: &Path,
    space: Option<&str>,
    held: Duration,
    now: impl Fn() -> u64,
    sleep: impl FnMut(Duration),
) -> Result<Caught, Error> {
    let space_id = space_of(hc, space)?;
    let folder = Space::new(root, &space_id)?;
    wait_in(&folder, held, now, sleep)
}

/// [`wait`], in the state folder `folder`.
fn wait_in(
    folder: &Space,
    held: Duration,
    now: impl Fn() -> u64,
    mut sleep: impl FnMut(Duration),
) -> Result<Caught, Error> {
    let held_ms = u64::try_from(held.as_millis()).unwrap_or(u64::MAX);
    let noted_every_ms = u64::try_from(NOTED_EVERY.as_millis()).unwrap_or(u64::MAX);
    let mut noted: Option<u64> = None;
    loop {
        let at = now();
        if noted.is_none_or(|noted| at.saturating_sub(noted) >= noted_every_ms) {
            watch::note_wait(folder, at)?;
            noted = Some(at);
        }
        let log = folder.news().read::<News>()?.records;
        // A watcher that's stuck or gone sends nothing, so what it claimed is the wait's.
        let alive = up::watcher_beat_within(folder, at);
        if let Look::Took(news) = watch::look(folder, &log, at, held_ms, alive)? {
            return Ok(Caught { news });
        }
        sleep(POLL);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use super::*;
    use crate::state::write_whole;
    use crate::watch::Kind;

    fn news(at: u64, run: &str) -> News {
        News {
            at,
            kind: Kind::Ready,
            run: run.to_string(),
            address: "t2".to_string(),
            detail: None,
        }
    }

    /// A space whose watcher started at 1 with nothing taken, and whose log holds `log`.
    fn space(log: &[News]) -> (tempfile::TempDir, Space) {
        let state = tempfile::tempdir().unwrap();
        let space = Space::new(state.path(), "sp1").unwrap();
        for item in log {
            space.news().append(item).unwrap();
        }
        write_whole(&space.drover_taken(), r#"{"at":1,"news":null}"#).unwrap();
        (state, space)
    }

    /// Records that the watcher claimed `news` to send.
    fn claimed(space: &Space, news: &News) {
        let sending = serde_json::to_string(news).unwrap();
        let record = format!(r#"{{"at":1,"news":null,"sending":{sending}}}"#);
        write_whole(&space.drover_taken(), &record).unwrap();
    }

    /// Runs a wait in `space` from the time `start`, with a clock that each sleep moves on
    /// by the sleep, and `each` called at each sleep with the time then. It returns what the
    /// wait caught and how many times it slept.
    fn waited(space: &Space, start: u64, mut each: impl FnMut(u64)) -> (Caught, u32) {
        let clock = Cell::new(start);
        let sleeps = Cell::new(0);
        let caught = wait_in(
            space,
            HELD,
            || clock.get(),
            |pause| {
                assert_eq!(pause, POLL);
                sleeps.set(sleeps.get() + 1);
                assert!(sleeps.get() < 1000, "the wait never ended");
                clock.set(clock.get() + 2_000);
                each(clock.get());
            },
        )
        .unwrap();
        (caught, sleeps.get())
    }

    #[test]
    fn wait_takes_the_news_once_it_has_gone_untaken_for_a_minute() {
        let log = [news(10_000, "a"), news(30_000, "b")];
        let (_state, space) = space(&log);

        let (caught, sleeps) = waited(&space, 10_000, |_| {});

        assert_eq!(caught.news, log);
        assert_eq!(sleeps, 30);
    }

    #[test]
    fn wait_takes_news_that_arrives_while_it_waits() {
        let (_state, space) = space(&[]);
        let arrived = news(20_000, "late");

        let (caught, _) = waited(&space, 10_000, |at| {
            if at == 20_000 {
                space.news().append(&arrived).unwrap();
            }
        });

        assert_eq!(caught.news, [arrived]);
    }

    #[test]
    fn wait_leaves_news_a_working_watcher_claimed_until_it_gives_it_up() {
        let log = [news(10_000, "a")];
        let (_state, space) = space(&log);
        claimed(&space, &log[0]);
        let asked = RefCell::new(Vec::new());

        let (caught, sleeps) = waited(&space, 10_000, |at| {
            write_whole(&space.watcher_heartbeat(), &at.to_string()).unwrap();
            let record = std::fs::read_to_string(space.drover_taken()).unwrap();
            if record.contains("wanted") {
                asked.borrow_mut().push(at);
            }
            // The watcher gives the news up at its next event after the ask.
            if asked.borrow().len() == 3 {
                let wanted = asked.borrow()[0] - 2_000;
                let record = format!(r#"{{"at":1,"news":null,"wanted":{wanted}}}"#);
                write_whole(&space.drover_taken(), &record).unwrap();
            }
        });

        assert_eq!(caught.news, log);
        assert_eq!(sleeps, 33);
        assert_eq!(asked.borrow()[0], 72_000);
    }

    #[test]
    fn wait_takes_news_a_watcher_claimed_once_the_watcher_is_stuck() {
        let log = [news(10_000, "a")];
        let (_state, space) = space(&log);
        claimed(&space, &log[0]);
        write_whole(&space.watcher_heartbeat(), "10000").unwrap();

        let (caught, sleeps) = waited(&space, 10_000, |_| {});

        assert_eq!(caught.news, log);
        assert_eq!(
            sleeps, 46,
            "a minute and a half after the watcher's last heartbeat"
        );
    }

    #[test]
    fn wait_records_that_it_runs_at_its_first_look_and_every_15_seconds() {
        let log = [news(10_000, "a")];
        let (_state, space) = space(&log);
        let noted = RefCell::new(Vec::new());

        waited(&space, 10_000, |_| {
            let last = watch::last_wait(&space);
            if noted.borrow().last() != Some(&last) {
                noted.borrow_mut().push(last);
            }
        });

        assert_eq!(
            noted.into_inner(),
            [Some(10_000), Some(26_000), Some(42_000), Some(58_000)]
        );
    }

    #[test]
    fn caught_prints_each_piece_with_its_id() {
        let caught = Caught {
            news: vec![news(1, "a"), news(2, "b")],
        };

        let text = caught.to_text();

        assert_eq!(
            text,
            format!(
                "heelr news {}: run `a` is ready in terminal t2\nheelr news {}: run `b` is ready in terminal t2",
                caught.news[0].id(),
                caught.news[1].id()
            )
        );
    }
}
