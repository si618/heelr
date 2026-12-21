//! `heelr news read` and `heelr news wait`: the two ways the drover takes its news. The
//! watcher records the news in `news.jsonl` and types the drover a nudge that carries
//! none of it, and the drover answers with `heelr news read`. A drover whose agent wakes it
//! when a background command ends also keeps a wait running, which ends once news has gone
//! untaken for as long as `--held` says, as when `hc` holds the nudge. Each prints the news
//! it took, the same way, and records it as taken, so a piece is printed once.

use std::path::Path;
use std::time::Duration;

use serde::Serialize;

#[cfg(doc)]
use crate::error::Error;
use crate::hc::{Hc, own_space_of};
use crate::state::Space;
use crate::watch::{self, Look, News};

/// How long a wait leaves between two looks at the news.
pub const POLL: Duration = Duration::from_secs(2);

/// How often a wait records that it runs, so the inbox knows the drover has one.
pub const NOTED_EVERY: Duration = Duration::from_secs(15);

/// How long news waits for the drover to answer its nudge before a wait takes it, unless
/// `--held` says otherwise: a minute, so news the drover reads in the usual way doesn't
/// wake it a second time.
pub const HELD: Duration = Duration::from_secs(60);

/// The news a read or a wait took, the earliest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Caught {
    pub news: Vec<News>,
}

impl Caught {
    /// A line for each piece, with its id, or a line that says none waits.
    pub fn to_text(&self) -> String {
        if self.news.is_empty() {
            return NOTHING.to_string();
        }
        let lines: Vec<String> = self.news.iter().map(News::to_message).collect();
        lines.join("\n")
    }
}

/// What `heelr news read` prints when no news waits.
pub const NOTHING: &str = "no news waits for the drover";

/// Takes the news that waits for the drover of `space`, or of the space this runs in, at
/// `at`: none, when nothing waits. It refuses another space than the one this runs in.
///
/// # Errors
///
/// Returns the errors [`own_space_of`] returns, such as [`Error::OtherSpace`] for another space.
/// Returns [`Error::State`] when the space's news, or its record of what the drover took, can't
/// be read or written.
pub fn read(hc: &impl Hc, root: &Path, space: Option<&str>, at: u64) -> anyhow::Result<Caught> {
    let space_id = own_space_of(hc, space, "heelr news read")?;
    let folder = Space::new(root, &space_id)?;
    read_in(&folder, at)
}

/// [`read`], in the state folder `folder`.
fn read_in(folder: &Space, at: u64) -> anyhow::Result<Caught> {
    let log = folder.news().read::<News>()?.records;
    let news = match watch::read_now(folder, &log, at)? {
        Look::Took(news) => news,
        Look::Nothing => Vec::new(),
    };
    Ok(Caught { news })
}

/// Waits until news for the drover of `space`, or of the space this runs in, has gone
/// untaken for `held`, then takes it. `now` reads the clock, and `sleep` waits between
/// looks. It refuses another space than the one this runs in.
///
/// # Errors
///
/// Returns the errors [`own_space_of`] returns, such as [`Error::OtherSpace`] for another space.
/// Returns [`Error::State`] when the space's news, or its record of what the drover took, can't
/// be read or written.
pub fn wait(
    hc: &impl Hc,
    root: &Path,
    space: Option<&str>,
    held: Duration,
    now: impl Fn() -> u64,
    sleep: impl FnMut(Duration),
) -> anyhow::Result<Caught> {
    let space_id = own_space_of(hc, space, "heelr news wait")?;
    let folder = Space::new(root, &space_id)?;
    wait_in(&folder, held, now, sleep)
}

/// [`wait`], in the state folder `folder`.
fn wait_in(
    folder: &Space,
    held: Duration,
    now: impl Fn() -> u64,
    mut sleep: impl FnMut(Duration),
) -> anyhow::Result<Caught> {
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
        if let Look::Took(news) = watch::look(folder, &log, at, held_ms)? {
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

    #[test]
    fn read_takes_every_piece_that_waits_at_once() {
        let log = [news(10, "a"), news(10, "b")];
        let (_state, space) = space(&log);

        let first = read_in(&space, 10).unwrap();
        let second = read_in(&space, 11).unwrap();

        assert_eq!(first.news, log);
        assert_eq!(second.news, []);
    }

    #[test]
    fn read_prints_what_a_wait_prints_for_the_same_news() {
        let log = [news(10, "a"), news(20, "b")];
        let (_state, read_space) = space(&log);
        let (_other, wait_space) = space(&log);

        let read = read_in(&read_space, 20).unwrap();
        let (waited, _) = waited(&wait_space, 10_000, |_| {});

        assert_eq!(read.to_text(), waited.to_text());
    }

    #[test]
    fn read_leaves_nothing_for_a_wait_to_take() {
        let log = [news(10, "a")];
        let (_state, space) = space(&log);
        read_in(&space, 11).unwrap();
        let later = news(20_000, "later");
        space.news().append(&later).unwrap();

        let (caught, _) = waited(&space, 20_000, |_| {});

        assert_eq!(caught.news, [later]);
    }

    #[test]
    fn read_records_that_the_drover_read_though_nothing_waits() {
        let (_state, space) = space(&[]);
        let before = std::fs::read_to_string(space.drover_taken()).unwrap();

        read_in(&space, 11).unwrap();

        let after = std::fs::read_to_string(space.drover_taken()).unwrap();
        assert_ne!(after, before);
        assert!(after.contains(r#""read":11"#), "{after}");
    }

    /// A drover of space `sp1`, running in terminal `t1`.
    fn drover_of_sp1() -> crate::hc::fake::FakeHc {
        crate::hc::fake::FakeHc {
            own_address: Some("t1".to_string()),
            terminals: vec![crate::hc::fake::terminal(
                "t1",
                &[(crate::hc::SPACE_LABEL, "sp1")],
            )],
            ..crate::hc::fake::FakeHc::default()
        }
    }

    /// Whether the news in `space` is still untaken: its record says nothing was taken.
    fn untaken(space: &Space) -> bool {
        std::fs::read_to_string(space.drover_taken())
            .unwrap()
            .contains(r#""news":null"#)
    }

    #[test]
    fn read_refuses_a_space_other_than_the_drovers_own() {
        let state = tempfile::tempdir().unwrap();
        let sp2 = Space::new(state.path(), "sp2").unwrap();
        sp2.news().append(&news(10, "fix-anchors")).unwrap();
        write_whole(&sp2.drover_taken(), r#"{"at":1,"news":null}"#).unwrap();

        let refused = read(&drover_of_sp1(), state.path(), Some("sp2"), 11).unwrap_err();

        assert_eq!(
            refused.to_string(),
            "`heelr news read` acts only on the space its drover is in, which is sp1, not sp2"
        );
        assert!(untaken(&sp2));
    }

    #[test]
    fn wait_refuses_a_space_other_than_the_drovers_own() {
        let state = tempfile::tempdir().unwrap();
        let sp2 = Space::new(state.path(), "sp2").unwrap();
        sp2.news().append(&news(10, "fix-anchors")).unwrap();
        write_whole(&sp2.drover_taken(), r#"{"at":1,"news":null}"#).unwrap();

        let refused = wait(
            &drover_of_sp1(),
            state.path(),
            Some("sp2"),
            Duration::ZERO,
            || 11,
            |_| {},
        )
        .unwrap_err();

        assert_eq!(
            refused.to_string(),
            "`heelr news wait` acts only on the space its drover is in, which is sp1, not sp2"
        );
        assert!(untaken(&sp2));
    }

    #[test]
    fn read_takes_the_news_of_the_drovers_own_space_named() {
        let state = tempfile::tempdir().unwrap();
        let sp1 = Space::new(state.path(), "sp1").unwrap();
        sp1.news().append(&news(10, "fix-anchors")).unwrap();
        write_whole(&sp1.drover_taken(), r#"{"at":1,"news":null}"#).unwrap();

        let caught = read(&drover_of_sp1(), state.path(), Some("sp1"), 11).unwrap();

        assert_eq!(caught.news, [news(10, "fix-anchors")]);
    }

    #[test]
    fn caught_says_no_news_waits_when_it_holds_none() {
        let caught = Caught { news: Vec::new() };

        let text = caught.to_text();

        assert_eq!(text, "no news waits for the drover");
    }
}
