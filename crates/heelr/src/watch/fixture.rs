//! What the watcher's tests share: terminals, events, and news to build a test from.

use super::news::{Kind, News};
use crate::hc::fake::{self, reported};
use crate::hc::{Detail, Event, ROLE_LABEL, RUN_LABEL, Reported, Role, SPACE_LABEL};
use crate::state::Space;

/// Gives the log of the watcher of `space` one line for each time in `at`, the oldest
/// first, in place of what it held. Each line's text is `line <time>`.
pub(crate) fn logged(space: &Space, at: impl IntoIterator<Item = u64>) {
    let lines: String = at
        .into_iter()
        .map(|at| format!("{{\"at\":{at},\"text\":\"line {at}\"}}\n"))
        .collect();
    let log = space.watch_log();
    std::fs::create_dir_all(space.dir()).unwrap();
    std::fs::write(log.path(), lines).unwrap();
}

pub(crate) fn terminal(
    address: &str,
    labels: &[(&str, &str)],
    state: Option<&str>,
    turn: u64,
) -> Detail {
    Detail {
        status: state.map(reported),
        turn,
        ..fake::terminal(address, labels)
    }
}

pub(crate) fn worker(address: &str, run: &str, state: Option<&str>, turn: u64) -> Detail {
    let labels = [
        (SPACE_LABEL, "sp1"),
        (ROLE_LABEL, "worker"),
        (RUN_LABEL, run),
    ];
    terminal(address, &labels, state, turn)
}

/// A drover that has ended a turn, so it has its task.
pub(crate) fn drover(address: &str) -> Detail {
    let labels = [(SPACE_LABEL, "sp1"), (ROLE_LABEL, Role::Drover.as_str())];
    terminal(address, &labels, Some("idle"), 1)
}

/// A drover whose agent has just started, and waits for its task.
pub(crate) fn new_drover(address: &str) -> Detail {
    Detail {
        turn: 0,
        ..drover(address)
    }
}

pub(crate) fn news(kind: Kind, detail: Option<&str>) -> News {
    News {
        at: 5,
        kind,
        run: "fix-anchors".to_string(),
        address: "t2".to_string(),
        detail: detail.map(str::to_string),
    }
}

pub(crate) fn finished(address: &str, exit_code: Option<i32>) -> Event {
    Event::Finished {
        address: address.to_string(),
        exit_code,
        reason: Some("exited".to_string()),
    }
}

pub(crate) fn finished_terminal(mut detail: Detail, exit_code: Option<i32>) -> Detail {
    detail.state = Some("finished".to_string());
    detail.status = None;
    detail.exit_code = exit_code;
    detail.reason = Some("exited".to_string());
    detail
}

pub(crate) fn labelled(address: &str, labels: &[(&str, &str)]) -> Event {
    Event::Labels {
        address: address.to_string(),
        labels: terminal(address, labels, None, 0).labels,
    }
}

/// New labels on the worker in `address` doing `run`: the ones `heelr run start` put
/// there, and `extra`.
pub(crate) fn relabelled(address: &str, run: &str, extra: &[(&str, &str)]) -> Event {
    let mut labels = worker(address, run, None, 0).labels;
    for (key, value) in extra {
        labels.insert(key.to_string(), value.to_string());
    }
    Event::Labels {
        address: address.to_string(),
        labels,
    }
}

/// The drover in `address` with new labels: its own, and `extra`, such as `heelr.verdict`
/// or a label the Herdr app sets.
pub(crate) fn drover_relabelled(address: &str, extra: &[(&str, &str)]) -> Event {
    let mut labels = drover(address).labels;
    for (key, value) in extra {
        labels.insert(key.to_string(), value.to_string());
    }
    Event::Labels {
        address: address.to_string(),
        labels,
    }
}

pub(crate) fn status_with_message(address: &str, state: &str, msg: &str) -> Event {
    Event::Status {
        address: address.to_string(),
        status: Some(Reported {
            msg: Some(msg.to_string()),
            ..reported(state)
        }),
    }
}

pub(crate) fn removed(address: &str) -> Event {
    Event::Removed {
        address: address.to_string(),
    }
}

/// A terminal in the space that the page has no line for.
pub(crate) fn shell(address: &str) -> Detail {
    terminal(address, &[(SPACE_LABEL, "sp1")], Some("working"), 0)
}

/// `text` with the id taken out of each line of news it holds, so a test that isn't about
/// ids can name the news by its text: `heelr news 1a2b3c4d: run …` becomes
/// `heelr news: run …`.
pub(crate) fn without_ids(text: &str) -> String {
    const PREFIX: &str = "heelr news ";
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(PREFIX) {
        let after = &rest[start + PREFIX.len()..];
        let is_id = after.len() > 9
            && after.as_bytes()[..8].iter().all(u8::is_ascii_hexdigit)
            && after.as_bytes()[8] == b':';
        out.push_str(&rest[..start]);
        if is_id {
            out.push_str("heelr news");
            rest = &after[8..];
        } else {
            out.push_str(PREFIX);
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// What `hc` was asked to send, by terminal, with the ids taken out as [`without_ids`] does.
pub(crate) fn sent_without_ids(hc: &fake::FakeHc) -> Vec<(String, String)> {
    hc.sent
        .borrow()
        .iter()
        .map(|(address, text)| (address.clone(), without_ids(text)))
        .collect()
}

/// What the drover of space `sp1` under `root` reads after the watcher nudged it, as
/// `heelr news read` prints it with the ids taken out, one line for each piece that waits,
/// with the terminal `hc` typed the last nudge into. Nothing, when no nudge was typed.
pub(crate) fn told(hc: &fake::FakeHc, root: &std::path::Path) -> Vec<(String, String)> {
    let sent = hc.sent.borrow();
    let Some((drover, _)) = sent.iter().rev().find(|(_, text)| text == super::NUDGE) else {
        return Vec::new();
    };
    let space = Space::new(root, "sp1").unwrap();
    let log = space.news().read::<News>().unwrap().records;
    super::untold(&space, &log)
        .unwrap()
        .iter()
        .map(|news| (drover.clone(), without_ids(&news.to_message())))
        .collect()
}

/// How many nudges `hc` typed, to any terminal.
pub(crate) fn nudges(hc: &fake::FakeHc) -> usize {
    hc.sent
        .borrow()
        .iter()
        .filter(|(_, text)| text == super::NUDGE)
        .count()
}
