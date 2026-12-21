use std::assert_matches;

use serde_json::json;

use super::*;
use crate::hc::fake::{FakeHc, terminal};
use crate::hc::{FirstMessage, REFLECTION_LABEL, ROLE_LABEL, SPACE_LABEL};
use crate::reflect::fixture::{AT, for_reflector, learned, ready, sp1, state};

/// The engineer's terminal in `sp1`, which has a watcher and a drover.
fn hc() -> FakeHc {
    let mut hc = ready(None);
    hc.terminals.extend([
        terminal("t3", &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, "watch")]),
        terminal("t4", &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, "drover")]),
    ]);
    hc
}

/// The line of text `ended` has about the reflection, which is its last.
fn last_line(ended: &Ended) -> String {
    ended.to_text().lines().last().unwrap().to_string()
}

/// Options that read the engineer's settings from a file with `text`, and its folder.
fn with_settings(text: &str) -> (tempfile::TempDir, Options) {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("settings.json");
    crate::settings::fixture::recorded(&file, text);
    let options = Options {
        settings: Some(file),
        ..Options::default()
    };
    (folder, options)
}

const OFF: &str = r#"{"reflect": {"on_down": false}}"#;

#[test]
fn down_and_reflect_starts_a_reflection_once_the_watcher_and_the_drover_have_ended() {
    let state = state();
    learned(&sp1(state.path()), "L1", Some("worker"), None);
    learned(&sp1(state.path()), "L2", Some("worker"), None);
    let hc = hc();
    let options = Options {
        drover: true,
        ..Options::default()
    };

    let ended = down_and_reflect(&hc, state.path(), None, &options, AT).unwrap();

    assert_eq!(hc.killed.borrow().as_slice(), ["t3", "t4"]);
    assert_eq!(hc.launched.borrow().len(), 1);
    assert_eq!(
        ended.to_text(),
        concat!(
            "ended the watcher of space sp1 in terminal t3\n",
            "ended the drover of space sp1 in terminal t4\n",
            "started reflection 1 on 2 unread learnings, in terminal t99: `heelr reflect show --space sp1` prints what it suggests",
        )
    );
}

#[test]
fn down_and_reflect_gives_its_json_the_same_facts() {
    let state = state();
    learned(&sp1(state.path()), "L1", Some("worker"), None);

    let ended = down_and_reflect(&hc(), state.path(), None, &Options::default(), AT).unwrap();

    assert_eq!(
        serde_json::to_value(&ended).unwrap(),
        json!({
            "space": "sp1", "space_name": null, "watchers": ["t3"], "drovers": [],
            "reflection": {
                "state": "started", "n": 1, "learnings": 1, "address": "t99",
                "task_sent": true, "reason": null, "show": "heelr reflect show --space sp1",
            },
        })
    );
}

#[test]
fn down_and_reflect_skips_with_nothing_to_read_also_when_asked() {
    for reflect in [false, true] {
        let state = state();
        let hc = hc();
        let options = Options {
            reflect,
            ..Options::default()
        };

        let ended = down_and_reflect(&hc, state.path(), None, &options, AT).unwrap();

        assert_eq!(
            last_line(&ended),
            "skipped the reflection: no learning is unread, and no run has failed or stopped since the last one"
        );
        assert_eq!(
            serde_json::to_value(&ended.reflection).unwrap(),
            json!({ "state": "skipped", "why": "nothing-to-read" })
        );
        assert!(hc.launched.borrow().is_empty());
        assert!(!sp1(state.path()).reflection(1).exists());
    }
}

#[test]
fn down_and_reflect_starts_one_for_a_failed_run_with_no_learning() {
    let state = state();
    sp1(state.path())
        .news()
        .append(&json!({ "at": AT, "kind": "failed", "run": "fix-anchors", "address": "t3" }))
        .unwrap();

    let ended = down_and_reflect(&hc(), state.path(), None, &Options::default(), AT).unwrap();

    assert!(
        last_line(&ended)
            .starts_with("started reflection 1 on 0 unread learnings, in terminal t99"),
        "{}",
        ended.to_text()
    );
}

#[test]
fn down_and_reflect_skips_when_the_setting_is_off() {
    let state = state();
    learned(&sp1(state.path()), "L1", Some("worker"), None);
    let (_folder, options) = with_settings(OFF);
    let hc = hc();

    let ended = down_and_reflect(&hc, state.path(), None, &options, AT).unwrap();

    assert_eq!(
        last_line(&ended),
        "skipped the reflection: `reflect.on_down` is off, and `heelr down --reflect` starts one anyway"
    );
    assert_eq!(
        serde_json::to_value(&ended.reflection).unwrap(),
        json!({ "state": "skipped", "why": "off" })
    );
    assert!(hc.launched.borrow().is_empty());
}

#[test]
fn down_and_reflect_starts_one_when_asked_whatever_the_setting_says() {
    let state = state();
    learned(&sp1(state.path()), "L1", Some("worker"), None);
    let (_folder, options) = with_settings(OFF);
    let options = Options {
        reflect: true,
        ..options
    };

    let ended = down_and_reflect(&hc(), state.path(), None, &options, AT).unwrap();

    assert_matches!(ended.reflection, Outcome::Started { n: 1, .. }, "{ended:?}");
}

#[test]
fn down_and_reflect_skips_while_a_reflector_still_reads_also_when_asked() {
    for reflect in [false, true] {
        let state = state();
        let space = sp1(state.path());
        learned(&space, "L1", Some("worker"), None);
        for_reflector(&space, 3, &["L1"], 0);
        let mut hc = hc();
        hc.terminals.push(terminal(
            "t5",
            &[
                (SPACE_LABEL, "sp1"),
                (ROLE_LABEL, "reflector"),
                (REFLECTION_LABEL, "3"),
            ],
        ));
        let options = Options {
            reflect,
            ..Options::default()
        };

        let ended = down_and_reflect(&hc, state.path(), None, &options, AT).unwrap();

        assert_eq!(
            last_line(&ended),
            "skipped the reflection: a reflector already reads reflection 3, in terminal t5"
        );
        assert_eq!(
            serde_json::to_value(&ended.reflection).unwrap(),
            json!({ "state": "skipped", "why": "reading", "n": 3, "address": "t5" })
        );
        assert!(hc.launched.borrow().is_empty());
        assert!(!space.reflection(4).exists());
    }
}

#[test]
fn down_and_reflect_ends_the_watcher_and_says_why_a_reflection_did_not_start() {
    let state = state();
    let space = sp1(state.path());
    learned(&space, "L1", Some("worker"), None);
    let hc = hc();
    hc.refuse_start.set(true);

    let ended = down_and_reflect(&hc, state.path(), None, &Options::default(), AT).unwrap();

    assert_eq!(hc.killed.borrow().as_slice(), ["t3"]);
    let line = last_line(&ended);
    assert!(
        line.starts_with(&format!(
            "couldn't start a reflection: wrote reflection 1 to {}, and couldn't start a reflector on it, so its learnings stay unread until the next reflection: ",
            space.reflection(1).display()
        )),
        "{line}"
    );
    let json = serde_json::to_value(&ended.reflection).unwrap();
    assert_eq!(json["state"], "not-started");
    assert!(
        json["reason"]
            .as_str()
            .is_some_and(|reason| line.ends_with(reason)),
        "{json}"
    );
}

#[test]
fn down_and_reflect_never_fails_over_settings_or_a_role() {
    let unreadable = {
        let state = state();
        let (_folder, options) = with_settings("{ half");
        last_line(&down_and_reflect(&hc(), state.path(), None, &options, AT).unwrap())
    };
    let as_a_worker = {
        let state = state();
        learned(&sp1(state.path()), "L1", Some("worker"), None);
        let hc = ready(Some("worker"));
        last_line(&down_and_reflect(&hc, state.path(), None, &Options::default(), AT).unwrap())
    };

    for (line, why) in [
        (unreadable, "couldn't read the settings in"),
        (
            as_a_worker,
            "`heelr reflect` runs only in the engineer's terminal",
        ),
    ] {
        assert!(
            line.starts_with(&format!("couldn't start a reflection: {why:#}")),
            "{line}"
        );
    }
}

#[test]
fn down_and_reflect_says_when_the_reflector_did_not_get_its_task() {
    let state = state();
    learned(&sp1(state.path()), "L1", Some("worker"), None);
    let hc = FakeHc {
        first_message: Some(FirstMessage {
            sent: false,
            reason: Some("it asks to trust the folder".to_string()),
        }),
        ..hc()
    };

    let ended = down_and_reflect(&hc, state.path(), None, &Options::default(), AT).unwrap();

    assert!(
        ended.to_text().ends_with(&format!(
            "\n{}",
            task_not_sent("t99", Some("it asks to trust the folder"))
        )),
        "{}",
        ended.to_text()
    );
}

#[test]
fn down_and_reflect_starts_none_when_told_not_to_whatever_the_setting_says() {
    let state = state();
    learned(&sp1(state.path()), "L1", Some("worker"), None);
    let hc = hc();
    let options = Options {
        no_reflect: true,
        ..Options::default()
    };

    let ended = down_and_reflect(&hc, state.path(), None, &options, AT).unwrap();

    assert_eq!(hc.killed.borrow().as_slice(), ["t3"]);
    assert!(hc.launched.borrow().is_empty());
    assert_eq!(
        last_line(&ended),
        "skipped the reflection: `heelr down --no-reflect` starts none"
    );
}

#[test]
fn outlook_says_whether_the_setting_is_on_and_whether_there_is_something_to_read() {
    let state = state();
    let (_folder, options) = with_settings(OFF);
    let space = Space::new(state.path(), "sp1")
        .unwrap()
        .with_settings(options.settings);
    let levels = settings::levels(&space, AT).unwrap();
    let before = outlook(&space, &levels).unwrap();
    learned(&sp1(state.path()), "L1", Some("worker"), None);

    let after = outlook(&space, &levels).unwrap();

    assert_eq!(
        before,
        Outlook {
            on_down: false,
            to_read: false
        }
    );
    assert!(after.to_read);
}
