//! Runs the built `heelr` against a real `hc` core: a space's watcher, which comes back on
//! its own when it ends while the drover lives, and catches up on what it missed.

use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::common::{Herd, PATIENCE, SPACE, with_role};

/// The address of the space's one live watcher, once the status lists exactly one.
fn the_watcher(herd: &Herd) -> String {
    let status = herd.wait_for("the space having one watcher", |status| {
        with_role(status, "watch").len() == 1
    });
    with_role(&status, "watch")[0]["address"]
        .as_str()
        .unwrap()
        .to_string()
}

/// Waits until `hc` says the terminal at `address` has ended.
fn wait_ended(herd: &Herd, address: &str) {
    let start = Instant::now();
    loop {
        let detail: Value = serde_json::from_str(&herd.hc(&["get", "--json", address])).unwrap();
        if detail["state"] == "finished" {
            return;
        }
        assert!(
            start.elapsed() < PATIENCE,
            "{address} didn't end: {detail:#}"
        );
        thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn status_starts_the_watcher_again_after_it_was_killed() {
    let herd = Herd::start();
    herd.heelr(&["up", "--space", SPACE]);
    let first = the_watcher(&herd);
    herd.hc(&["kill", &first]);
    wait_ended(&herd, &first);

    let status = herd.status();

    let started = status["watcher"]["address"].as_str().unwrap();
    assert_ne!(started, first);
    assert_eq!(
        status["watcher"]["line"],
        format!("started the space's watcher in terminal {started}")
    );
    let watchers: Vec<_> = with_role(&status, "watch")
        .iter()
        .map(|entry| entry["address"].clone())
        .collect();
    assert_eq!(watchers, [started], "{status:#}");
    assert!(herd.status()["watcher"].is_null());
}

#[test]
fn status_leaves_the_watcher_down_after_heelr_down_until_heelr_up() {
    let herd = Herd::start();
    herd.heelr(&["up", "--space", SPACE]);
    the_watcher(&herd);

    herd.heelr(&["down", "--space", SPACE]);
    let down = herd.status();
    herd.heelr(&["up", "--space", SPACE]);

    assert!(down["watcher"].is_null(), "{down:#}");
    assert!(with_role(&down, "watch").is_empty(), "{down:#}");
    the_watcher(&herd);
}

#[test]
fn run_status_starts_the_watcher_again_and_says_so() {
    let herd = Herd::start();
    herd.heelr(&["up", "--space", SPACE]);
    let first = the_watcher(&herd);
    herd.hc(&["kill", &first]);
    wait_ended(&herd, &first);
    let worker = herd.terminal(&[
        ("herdr.space", SPACE),
        ("heelr.role", "worker"),
        ("heelr.run", "alpha"),
    ]);

    let output = herd.as_terminal(
        &worker,
        herd.home.path(),
        crate::common::HEELR,
        &["run", "status", "wrote a step", "--done", "20"],
    );

    assert!(output.status.success(), "{output:?}");
    let printed = String::from_utf8(output.stdout).unwrap();
    let started = the_watcher(&herd);
    assert_eq!(
        printed,
        format!("recorded for run alpha\nstarted the space's watcher in terminal {started}\n")
    );
}

/// The addresses of the live terminals whose `heelr.role` is `watch`, as `hc` lists them.
/// It asks `hc` directly, because `heelr status` would start a watcher beside a drover.
fn live_watchers(herd: &Herd) -> Vec<String> {
    let listed: Value =
        serde_json::from_str(&herd.hc(&["ls", "--json", "--label", "heelr.role=watch"])).unwrap();
    listed["terminals"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|terminal| terminal["state"] == "live")
        .map(|terminal| terminal["address"].as_str().unwrap().to_string())
        .collect()
}

/// Waits until `hc` lists exactly one live watcher, and stays so for two seconds, which a
/// watcher that refuses to start takes far less than.
fn settles_on_one_watcher(herd: &Herd) -> String {
    let start = Instant::now();
    loop {
        let watchers = live_watchers(herd);
        if watchers.len() == 1 {
            thread::sleep(Duration::from_secs(2));
            if live_watchers(herd) == watchers {
                return watchers[0].clone();
            }
        }
        assert!(
            start.elapsed() < PATIENCE,
            "the space didn't settle on one watcher: {watchers:?}"
        );
        thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn two_statuses_at_once_start_one_watcher() {
    let herd = Herd::start();
    herd.heelr(&["up", "--space", SPACE]);
    let first = the_watcher(&herd);
    herd.hc(&["kill", &first]);
    wait_ended(&herd, &first);

    let statuses: Vec<_> = (0..2)
        .map(|_| {
            herd.command(crate::common::HEELR)
                .args(["status", "--space", SPACE, "--json"])
                .stdout(std::process::Stdio::piped())
                .spawn()
                .unwrap()
        })
        .collect();
    let reports: Vec<Value> = statuses
        .into_iter()
        .map(|child| serde_json::from_slice(&child.wait_with_output().unwrap().stdout).unwrap())
        .collect();

    let said: Vec<_> = reports
        .iter()
        .filter(|report| !report["watcher"].is_null())
        .collect();
    assert_eq!(said.len(), 1, "{reports:#?}");
    let started = said[0]["watcher"]["address"].as_str().unwrap();
    assert_eq!(settles_on_one_watcher(&herd), started);
}

#[test]
fn two_watchers_started_together_leave_the_one_started_first() {
    let herd = Herd::start();
    // The engineer's shell keeps the space open, and with no drover nothing starts a watcher.
    herd.terminal(&[("herdr.space", SPACE)]);
    let start_one = || {
        let started: Value = serde_json::from_str(&herd.hc(&[
            "run",
            "--bg",
            "--json",
            "--no-parent",
            "--label",
            &format!("heelr.space={SPACE}"),
            "--label",
            "heelr.role=watch",
            "--",
            crate::common::HEELR,
            "watch",
            "--space",
            SPACE,
        ]))
        .unwrap();
        started["address"].as_str().unwrap().to_string()
    };

    let first = start_one();
    let second = start_one();

    assert_eq!(settles_on_one_watcher(&herd), first, "{second} stayed");
}
