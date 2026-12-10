//! The lines the watcher keeps in the space's `watch.jsonl`.

use super::*;

fn kept(root: &Path) -> Vec<Logged> {
    let log = Space::new(root, "sp1").unwrap().watch_log();
    log.read::<Logged>().unwrap().records
}

#[test]
fn watch_keeps_each_line_it_writes_with_the_time_of_its_event() {
    let folder = tempfile::tempdir().unwrap();
    let hc = FakeHc {
        events: vec![
            Event::Snapshot(vec![drover("t1")]),
            Event::Created(worker("t2", "fix-anchors", Some("working"), 0)),
            status("t2", "done"),
        ],
        ..FakeHc::default()
    };
    let mut out = Vec::new();

    let _ = watch(
        &hc,
        folder.path(),
        None,
        Some("sp1"),
        clock(&[10, 20, 30]),
        &mut out,
        false,
        |_| false,
    );

    let lines = kept(folder.path());
    let written: String = lines
        .iter()
        .map(|line| format!("{}\n", line.text))
        .collect();
    assert_eq!(written, String::from_utf8(out).unwrap());
    let times: Vec<_> = lines.iter().map(|line| line.at).collect();
    assert_eq!(times, [10, 30], "{lines:?}");
    assert_eq!(lines[0].text, "watching space sp1");
}

#[test]
fn watch_keeps_what_debug_adds() {
    let folder = tempfile::tempdir().unwrap();
    let hc = FakeHc {
        events: vec![Event::Other],
        ..FakeHc::default()
    };

    let _ = watch(
        &hc,
        folder.path(),
        None,
        Some("sp1"),
        clock(&[10]),
        &mut Vec::new(),
        true,
        |_| false,
    );

    let lines = kept(folder.path());
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert!(lines[1].text.starts_with("event: "), "{lines:?}");
    assert_eq!(lines[2].text, "  no news: Heelr doesn't act on this");
    assert_eq!(lines[1].at, 10);
}

#[test]
fn watch_reads_the_clock_for_a_line_it_writes_between_events() {
    let folder = tempfile::tempdir().unwrap();
    let hc = FakeHc {
        events: vec![Event::Snapshot(vec![drover("t1")])],
        ..FakeHc::default()
    };
    let ticks = std::cell::Cell::new(0);
    let mut asked = 0;

    let _ = watch(
        &hc,
        folder.path(),
        None,
        Some("sp1"),
        || ticks.replace(ticks.get() + 1),
        &mut Vec::new(),
        false,
        |_| {
            asked += 1;
            asked < 2
        },
    );

    let lines = kept(folder.path());
    let told: Vec<_> = lines
        .iter()
        .map(|line| (line.at, line.text.as_str()))
        .collect();
    // The snapshot between the two read the clock at 1, and the watcher read it at 2 to
    // record that it was working before it waited to follow again.
    assert_eq!(
        told,
        [
            (0, "watching space sp1"),
            (3, "`hc events` stopped for space sp1: following it again"),
        ]
    );
}
