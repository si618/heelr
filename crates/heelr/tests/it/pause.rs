//! `heelr pause` and `heelr resume` on a space of fake agents.

use std::fs;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::common::*;

/// Waits until the screen of `address` holds `text`, and gives the screen.
fn wait_for_screen(herd: &Herd, address: &str, text: &str) -> String {
    let start = Instant::now();
    loop {
        let screen = herd.hc(&["read", address]);
        if screen.contains(text) {
            return screen;
        }
        assert!(
            start.elapsed() < PATIENCE,
            "{address} didn't show {text:?} within {PATIENCE:?}: {screen}\nthe watcher wrote: {:#}",
            herd.status()["log"]
        );
        thread::sleep(Duration::from_millis(200));
    }
}

#[test]
fn pause_pauses_a_space_of_fake_agents_and_resume_resumes_it() {
    let herd = Herd::start();
    // A drover of the test's own, which ends a turn, so the watcher counts it as having its
    // task and sends it news. `heelr up` then starts the watcher beside it.
    let started: Value = serde_json::from_str(&herd.hc(&[
        "run",
        "--bg",
        "--json",
        "--no-parent",
        "--label",
        &format!("herdr.space={SPACE}"),
        "--label",
        "heelr.role=drover",
        "--",
        "heelr-fake-agent",
    ]))
    .unwrap();
    let drover = started["address"].as_str().unwrap().to_string();
    let waits = herd.scenario("drover", &Value::from(vec!["wait_for_message"; 8]));
    herd.hc(&["send", &drover, &waits]);
    herd.json(&["up"]);
    // One worker that works for a while and then ends its turn, and one that's idle.
    let busy = herd.start_run(
        "busy",
        &json!([
            { "status": { "state": "working", "msg": "Moving the anchors" } },
            { "sleep_ms": 4000 },
            "wait_for_message",
            { "say": "Carrying on." },
        ]),
    );
    let idle = herd.start_run("idle", &json!(["wait_for_message"]));
    herd.wait_for("the busy worker working and the idle one idle", |status| {
        let of = |address: &str| {
            with_role(status, "worker")
                .into_iter()
                .find(|entry| entry["address"] == address)
                .map(|entry| entry["status"].clone())
        };
        of(&busy) == Some(json!("working")) && of(&idle) == Some(json!("idle"))
    });

    let pausing = herd.json(&["pause"]);

    let paused: Value = serde_json::from_str(
        &fs::read_to_string(herd.state().join("spaces/sp1/paused.json")).unwrap(),
    )
    .unwrap();
    let recorded = |address: &str| {
        paused["agents"]
            .as_array()
            .unwrap()
            .iter()
            .find(|agent| agent["address"] == address)
            .map(|agent| agent["status"].clone())
    };
    assert_eq!(recorded(&busy), Some(json!("working")), "{paused:#}");
    assert_eq!(recorded(&idle), Some(json!("idle")), "{paused:#}");
    assert_eq!(
        pausing["interrupted"],
        json!([format!("worker busy in {busy}")]),
        "{pausing:#}"
    );
    assert!(
        pausing["left"]
            .as_array()
            .unwrap()
            .contains(&json!(format!("worker idle in {idle}"))),
        "{pausing:#}"
    );

    // The busy worker's turn ends while the space is paused. The pause stopped it, so that's
    // no news, and the inbox lists only the pause and the worker that was idle already.
    let held = herd.wait_for("the busy worker idle", |status| {
        with_role(status, "worker")
            .iter()
            .any(|entry| entry["address"] == busy && entry["status"] == "idle")
    });
    assert!(news_of(&held, "busy").is_empty(), "{held:#}");
    let listed: Vec<&Value> = held["inbox"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| &item["run"])
        .collect();
    assert_eq!(listed, [&Value::Null, &json!("idle")], "{held:#}");
    assert_eq!(held["state"], "paused", "{held:#}");
    assert_eq!(held["inbox"][0]["why"], "paused", "{held:#}");
    let refused = herd.output(
        HEELR,
        &["run", "start", "later", "--brief", "x.md", "--space", SPACE],
    );
    assert!(!refused.status.success());
    assert!(
        String::from_utf8_lossy(&refused.stderr).contains("run `heelr resume`"),
        "{refused:?}"
    );
    thread::sleep(Duration::from_secs(2));
    let screen = herd.hc(&["read", &drover]);
    assert!(!screen.contains("run `busy` ended its turn"), "{screen}");
    let paused = herd.status();
    assert!(news_of(&paused, "busy").is_empty(), "{paused:#}");

    let resuming = herd.json(&["resume"]);

    assert_eq!(
        resuming["resumed"],
        json!([format!("worker busy in {busy}")]),
        "{resuming:#}"
    );
    assert!(!herd.state().join("spaces/sp1/paused.json").exists());
    // A fake agent ignores the stop key, which then takes the first letter of the next line.
    wait_for_screen(
        &herd,
        &busy,
        "engineer resumed this space with `heelr resume`",
    );
    // The turn it takes on the line ends without a delivery, which is news.
    wait_for_screen(&herd, &drover, "run `busy` ended its turn");
    let resumed = herd.status();
    assert_eq!(resumed["state"], "up", "{resumed:#}");
}

#[test]
fn a_worker_carried_on_by_hand_while_paused_makes_news_and_gets_no_resume_line() {
    let herd = Herd::start();
    herd.json(&["up"]);
    let busy = herd.start_run(
        "busy",
        &json!([
            { "status": { "state": "working", "msg": "Moving the anchors" } },
            { "sleep_ms": 4000 },
            "wait_for_message",
            { "say": "Answered by hand." },
            "wait_for_message",
        ]),
    );
    let is = |status: &Value, state: &str| {
        with_role(status, "worker")
            .iter()
            .any(|entry| entry["address"] == busy && entry["status"] == state)
    };
    herd.wait_for("the worker working", |status| is(status, "working"));
    herd.json(&["pause"]);
    let held = herd.wait_for("the stopped turn ended", |status| is(status, "idle"));

    herd.hc(&["send", &busy, "Carry on by hand"]);
    let ended = herd.wait_for("the news of the turn started by hand", |status| {
        !news_of(status, "busy").is_empty()
    });
    let resuming = herd.json(&["resume"]);

    assert!(inbox_of(&held, "busy").is_empty(), "{held:#}");
    assert_eq!(ended["state"], "paused", "{ended:#}");
    assert_eq!(news_of(&ended, "busy"), ["turn-ended"], "{ended:#}");
    assert_eq!(inbox_of(&ended, "busy"), ["turn-ended"], "{ended:#}");
    assert_eq!(
        resuming["carried_on"],
        json!([format!("worker busy in {busy}")]),
        "{resuming:#}"
    );
    let screen = herd.hc(&["read", &busy]);
    assert!(!screen.contains("engineer resumed this space"), "{screen}");
}
