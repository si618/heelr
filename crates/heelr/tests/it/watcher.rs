//! Runs the built `heelr` against a real `hc` core: a space's watcher, which comes back on
//! its own when it ends while the drover lives, and catches up on what it missed.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use heelr::state::Space;
use heelr::watch::HC_LIMIT;

use crate::common::{HEELR, Herd, PATIENCE, SPACE, news_of, with_reviewer, with_role};
use crate::review::start_run_in;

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
fn status_starts_no_watcher_where_the_last_one_was_an_installed_heelr_and_up_does() {
    let herd = Herd::start();
    herd.heelr(&["up", "--space", SPACE]);
    let first = the_watcher(&herd);
    let build = Space::new(&herd.state(), SPACE).unwrap().watcher_build();
    herd.wait_for("the watcher recording its build", |_| {
        fs::read_to_string(&build).is_ok_and(|build| build == "none")
    });
    herd.hc(&["kill", &first]);
    wait_ended(&herd, &first);
    fs::write(&build, "d5ce8154a1b2c3d4e5f60718293a4b5c6d7e8f90").unwrap();

    let status = herd.status();
    herd.heelr(&["up", "--space", SPACE]);

    assert!(status["watcher"]["address"].is_null(), "{status:#}");
    let line = status["watcher"]["line"].as_str().unwrap();
    assert!(line.contains("with the installed heelr"), "{line}");
    assert!(with_role(&status, "watch").is_empty(), "{status:#}");
    the_watcher(&herd);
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

#[test]
fn run_deliver_as_json_starts_the_watcher_again() {
    let herd = Herd::start();
    let work = herd.repository();
    herd.heelr(&["up", "--space", SPACE]);
    let first = the_watcher(&herd);
    herd.hc(&["kill", &first]);
    wait_ended(&herd, &first);
    let steps = json!([
        { "write": { "path": "change.txt", "text": "one\n" } },
        { "run": ["heelr", "run", "deliver", "--json"] },
    ]);

    start_run_in(&herd, &work, "deliver", &steps);

    let start = Instant::now();
    while live_watchers(&herd).is_empty() {
        assert!(
            start.elapsed() < PATIENCE,
            "`heelr run deliver --json` started no watcher"
        );
        thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn up_starts_a_drover_when_down_ended_the_drover_while_up_waited() {
    let herd = Herd::start();
    herd.heelr(&["up", "--space", SPACE]);
    let watcher = the_watcher(&herd);
    let drover = live_with_role(&herd, "drover")[0].clone();
    let folder = Space::new(&herd.state(), SPACE).unwrap();
    let held = fs::File::create(folder.watcher_lock()).unwrap();
    held.lock().unwrap();
    let up = herd
        .command(HEELR)
        .args(["up", "--space", SPACE])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // Long enough for `heelr up` to list the terminals, if it did so before the lock.
    thread::sleep(Duration::from_secs(2));
    // As `heelr down --drover` does under the lock.
    herd.hc(&["kill", &watcher]);
    herd.hc(&["kill", &drover]);
    wait_ended(&herd, &watcher);
    wait_ended(&herd, &drover);

    drop(held);
    let up = up.wait_with_output().unwrap();

    assert!(up.status.success(), "{up:?}");
    let drovers = live_with_role(&herd, "drover");
    assert_eq!(drovers.len(), 1, "{up:?}");
    assert_ne!(drovers[0], drover);
}

#[test]
fn status_replaces_once_a_watcher_that_stopped_answering() {
    let herd = Herd::start();
    herd.heelr(&["up", "--space", SPACE]);
    let stuck = the_watcher(&herd);
    let detail: Value = serde_json::from_str(&herd.hc(&["get", "--json", &stuck])).unwrap();
    let pid = detail["pid"]
        .as_u64()
        .unwrap_or_else(|| panic!("{detail:#}"));
    // Live to `hc`, and silent: it reads no heartbeat, and records none.
    let stopped = Command::new("kill")
        .args(["-STOP", &pid.to_string()])
        .status()
        .unwrap();
    assert!(stopped.success());
    let start = Instant::now();

    // 90 seconds pass from the watcher's last record before it counts as stuck.
    let mut lines = Vec::new();
    while lines.is_empty() {
        assert!(start.elapsed() < PATIENCE, "no status replaced the watcher");
        let status = herd.status();
        if let Some(line) = status["watcher"]["line"].as_str() {
            lines.push((start.elapsed(), line.to_string()));
        }
        thread::sleep(Duration::from_secs(1));
    }
    wait_ended(&herd, &stuck);
    let replacement = settles_on_one_watcher(&herd);
    let again = herd.status();

    let (waited, line) = &lines[0];
    assert!(
        *waited > Duration::from_secs(60),
        "replaced after {waited:?}"
    );
    assert_ne!(replacement, stuck);
    assert_eq!(
        *line,
        format!(
            "the space's watcher stopped answering, so heelr started another in terminal {replacement}"
        )
    );
    assert!(again["watcher"].is_null(), "{again:#}");
    // The replacement catches up, as a watcher started again after one ended does.
    herd.wait_for(
        "the replacement writing when the last watcher wrote",
        |status| {
            status["log"].as_array().unwrap().iter().any(|line| {
                line["text"]
                    .as_str()
                    .unwrap()
                    .starts_with("the last watcher wrote its last line at")
            })
        },
    );
}

#[test]
fn status_gives_up_on_a_core_that_answers_nothing_within_the_panels_limit() {
    let herd = Herd::start();
    herd.heelr(&["up", "--space", SPACE]);
    let core: Value = serde_json::from_str(&herd.hc(&["server", "status", "--json"])).unwrap();
    let pid = core["pid"].as_u64().unwrap().to_string();
    let signal = |name: &str| {
        let sent = Command::new("kill").args([name, &pid]).status().unwrap();
        assert!(sent.success());
    };
    signal("-STOP");
    let started = Instant::now();

    let mut status = herd
        .command(HEELR)
        .args(["status", "--space", SPACE])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // A `heelr status` without limits waits for the core for ever, so it's ended here.
    while status.try_wait().unwrap().is_none() && started.elapsed() < Duration::from_secs(20) {
        thread::sleep(Duration::from_millis(100));
    }
    let took = started.elapsed();
    let _ = status.kill();
    let output = status.wait_with_output().unwrap();
    signal("-CONT");

    // The panel ends a `heelr status` that takes 10 seconds.
    assert!(took < Duration::from_secs(10), "took {took:?}: {output:?}");
    assert!(!output.status.success(), "{output:?}");
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("no answer in 4 seconds"), "{stderr}");
}

/// The addresses of the live terminals whose `heelr.role` is `watch`, as `hc` lists them.
/// It asks `hc` directly, because `heelr status` would start a watcher beside a drover.
fn live_watchers(herd: &Herd) -> Vec<String> {
    live_with_role(herd, "watch")
}

/// The addresses of the live terminals whose `heelr.role` is `role`, as `hc` lists them.
fn live_with_role(herd: &Herd, role: &str) -> Vec<String> {
    let label = format!("heelr.role={role}");
    let listed: Value =
        serde_json::from_str(&herd.hc(&["ls", "--json", "--label", &label])).unwrap();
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

#[test]
fn watcher_started_again_sends_once_the_news_the_drover_had_not_taken() {
    let herd = Herd::start();
    let up = herd.json(&["up"]);
    let drover = up["address"].as_str().unwrap().to_string();
    let got = herd.home.path().join("drover-got.txt");
    let heard = json!({ "append": { "path": got, "text": "heard\n" } });
    // The drover asks the engineer, so `hc` refuses to send it anything, then notes each
    // piece of news that `broken` failed.
    let steps = json!([
        { "status": { "state": "blocked", "kind": "question", "msg": "Which way?" } },
        "wait_for_message",
        { "wait_for_all": ["`broken` failed"] },
        heard,
        { "wait_for_all": ["`broken` failed"] },
        heard,
    ]);
    herd.hc(&["send", &drover, &herd.scenario("drover", &steps)]);
    herd.wait_for("the drover asking", |status| {
        with_role(status, "drover")[0]["status"] == "blocked"
    });
    herd.start_run("broken", &json!([{ "run": ["git", "not-a-git-command"] }]));
    herd.wait_for("the news that the run failed", |status| {
        news_of(status, "broken") == ["failed"]
    });
    let first = the_watcher(&herd);
    herd.hc(&["kill", &first]);
    wait_ended(&herd, &first);
    herd.hc(&["send", "--force", &drover, "the first way"]);

    let status = herd.status();

    assert!(!status["watcher"].is_null(), "{status:#}");
    let start = Instant::now();
    while !got.exists() {
        assert!(
            start.elapsed() < PATIENCE,
            "the drover never heard the news"
        );
        thread::sleep(Duration::from_millis(100));
    }
    // Long enough for a second send, which a watcher makes at its next event.
    thread::sleep(Duration::from_secs(3));
    assert_eq!(fs::read_to_string(&got).unwrap(), "heard\n");
    assert_eq!(news_of(&herd.status(), "broken"), ["failed"]);
}

#[test]
fn watcher_started_again_retries_what_a_review_owed_at_its_first_heartbeat() {
    let herd = Herd::start();
    let work = herd.repository();
    herd.heelr(&["up", "--space", SPACE]);
    let template = herd
        .home
        .path()
        .join("config/herdr-core/templates/heelr-reviewer.md");
    let kept = fs::read_to_string(&template).unwrap();
    // Without the template, no reviewer of the round starts, and the review owes them.
    fs::remove_file(&template).unwrap();
    let steps = json!([
        { "write": { "path": "change.txt", "text": "one\n" } },
        { "run": ["heelr", "run", "deliver"] },
    ]);
    start_run_in(&herd, &work, "deliver", &steps);
    herd.wait_for("the review failing to start its reviewers", |status| {
        status["log"]
            .as_array()
            .unwrap()
            .iter()
            .any(|line| line["text"].as_str().unwrap().contains("heelr-reviewer"))
    });
    let first = the_watcher(&herd);
    herd.hc(&["kill", &first]);
    wait_ended(&herd, &first);
    fs::write(&template, kept).unwrap();

    herd.status();
    let status = herd.wait_for("the new watcher starting the reviewers", |status| {
        !with_reviewer(status, "standards").is_empty()
    });

    assert_eq!(with_reviewer(&status, "security").len(), 1, "{status:#}");
    assert_eq!(with_reviewer(&status, "adversary").len(), 1, "{status:#}");
    let wrote: Vec<&str> = status["log"]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| line["text"].as_str().unwrap())
        .collect();
    assert!(
        wrote
            .iter()
            .any(|text| text.starts_with("the review of work is still open")),
        "{wrote:#?}"
    );
    assert!(
        wrote
            .iter()
            .any(|text| text.starts_with("the last watcher wrote its last line at")),
        "{wrote:#?}"
    );
}

#[test]
fn watcher_in_a_tab_of_its_space_ends_once_the_rest_of_the_space_has_closed() {
    let herd = Herd::start();
    let shell = herd.terminal(&[("herdr.space", SPACE)]);
    // The app labels a watcher it gives a tab with the space.
    let started: Value = serde_json::from_str(&herd.hc(&[
        "run",
        "--bg",
        "--json",
        "--no-parent",
        "--label",
        &format!("herdr.space={SPACE}"),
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
    let watcher = started["address"].as_str().unwrap();
    herd.wait_for("the watcher starting", |status| {
        status["log"]
            .as_array()
            .unwrap()
            .iter()
            .any(|line| line["text"] == format!("watching space {SPACE}"))
    });

    herd.hc(&["kill", &shell]);

    // Two heartbeats come 15 seconds apart.
    wait_ended(&herd, watcher);
    let log = herd.status()["log"].clone();
    assert_eq!(
        log[0]["text"],
        format!("space {SPACE} has closed: no terminal carries its label, so its watcher ended"),
        "{log:#}"
    );
}

#[test]
fn watcher_tells_of_the_drovers_end_and_the_inbox_says_there_is_no_drover() {
    let herd = Herd::start();
    let drover = herd.json(&["up"])["address"].as_str().unwrap().to_string();
    the_watcher(&herd);
    herd.terminal(&[("herdr.space", SPACE), ("heelr.role", "worker")]);

    herd.hc(&["kill", &drover]);

    let status = herd.wait_for("the news that the drover ended", |status| {
        news_of(status, "") == ["drover-ended"]
    });
    let ended = &status["news"][0];
    assert_eq!(ended["address"], drover.as_str(), "{status:#}");
    assert_eq!(status["inbox"][0]["why"], "no-drover", "{status:#}");
    assert_eq!(status["inbox"][0]["detail"], "run `heelr up`", "{status:#}");
    let text = herd.heelr(&["status", "--space", SPACE]);
    assert!(text.contains("\nno drover: run `heelr up`\n"), "{text}");
}

#[test]
fn status_starts_the_watcher_again_for_a_herd_whose_drover_is_lost() {
    let herd = Herd::start();
    let drover = herd.json(&["up"])["address"].as_str().unwrap().to_string();
    let first = the_watcher(&herd);
    herd.terminal(&[("herdr.space", SPACE), ("heelr.role", "worker")]);
    herd.hc(&["kill", &drover]);
    wait_ended(&herd, &drover);
    herd.hc(&["kill", &first]);
    wait_ended(&herd, &first);

    let status = herd.status();

    let started = status["watcher"]["address"].as_str().unwrap();
    assert_ne!(started, first);
    assert!(with_role(&status, "drover").is_empty(), "{status:#}");
}

/// Starts a terminal that runs `hc attach` on `address`, and gives its own address. Keys sent
/// to it reach `address` as a person's typing, which `hc keys` on `address` itself isn't.
fn attach(herd: &Herd, address: &str) -> String {
    let started = herd.hc(&[
        "run",
        "--bg",
        "--json",
        "--no-parent",
        "--",
        "hc",
        "attach",
        address,
    ]);
    let started: Value = serde_json::from_str(&started).unwrap();
    started["address"].as_str().unwrap().to_string()
}

/// The lines the space's watchers wrote.
fn watch_log(herd: &Herd) -> String {
    let space = Space::new(&herd.state(), SPACE).unwrap();
    fs::read_to_string(space.watch_log().path()).unwrap_or_default()
}

/// Waits until the space's watcher has written `text`.
fn wait_written(herd: &Herd, text: &str) {
    let start = Instant::now();
    loop {
        let log = watch_log(herd);
        if log.contains(text) {
            return;
        }
        assert!(start.elapsed() < PATIENCE, "no {text:?} in {log}");
        thread::sleep(Duration::from_millis(100));
    }
}

/// A space whose drover has an unfinished draft, with news that a run failed which `hc`
/// holds for it.
struct HeldNews {
    herd: Herd,
    drover: String,
    /// The terminal whose keys are the engineer's.
    engineer: String,
    /// Where the drover writes a line each time it hears the news.
    got: PathBuf,
}

fn hold_news() -> HeldNews {
    let herd = Herd::start_with(&[("HC_HEARTBEAT_MS", "1000")]);
    let config = herd.home.path().join("config/herdr-core/config.toml");
    fs::write(&config, "draft_wait = 1800\n").unwrap();
    let up = herd.json(&["up"]);
    let drover = up["address"].as_str().unwrap().to_string();
    let got = herd.home.path().join("drover-got.txt");
    let heard = json!({ "append": { "path": got, "text": "heard\n" } });
    let steps = json!([
        { "wait_for_all": ["`broken` failed"] },
        heard,
        { "wait_for_all": ["`broken` failed"] },
        heard,
    ]);
    herd.hc(&["send", &drover, &herd.scenario("drover", &steps)]);
    let engineer = attach(&herd, &drover);
    // `hc attach` draws the drover's screen before it passes keys on.
    thread::sleep(Duration::from_secs(2));
    herd.hc(&["keys", &engineer, "h", "a", "l", "f"]);
    herd.start_run("broken", &json!([{ "run": ["git", "not-a-git-command"] }]));
    wait_written(&herd, &format!("`hc` holds the nudge for {drover}"));
    HeldNews {
        herd,
        drover,
        engineer,
        got,
    }
}

#[test]
fn news_waits_for_the_engineers_draft_and_goes_once_when_they_clear_it() {
    let held = hold_news();
    let herd = &held.herd;

    // The watcher still follows the space while `hc` holds the line.
    herd.start_run("later", &json!([{ "run": ["git", "not-a-git-command"] }]));
    herd.wait_for("the news that the second run failed", |status| {
        news_of(status, "later") == ["failed"]
    });
    // Longer than the limit on the watcher's other calls to `hc`, which a held line outlasts.
    thread::sleep(HC_LIMIT + Duration::from_secs(3));
    let heard_early = held.got.exists();
    herd.hc(&["keys", &held.engineer, "ctrl+u"]);
    wait_written(herd, &format!("{} took the nudge `hc` held", held.drover));
    // Long enough for a second send, which a watcher makes at its next event.
    thread::sleep(Duration::from_secs(3));

    assert!(!heard_early, "the news went into the draft");
    assert_eq!(fs::read_to_string(&held.got).unwrap(), "heard\n");
    let log = watch_log(herd);
    assert!(!log.contains("not sent to"), "{log}");
}

#[test]
fn news_held_for_a_watcher_that_was_killed_goes_once_from_the_next() {
    let held = hold_news();
    let herd = &held.herd;
    let first = the_watcher(herd);
    herd.hc(&["kill", &first]);
    wait_ended(herd, &first);

    let status = herd.status();
    let held_again = Instant::now();
    while watch_log(herd).matches("`hc` holds the nudge").count() < 2 {
        assert!(held_again.elapsed() < PATIENCE, "{}", watch_log(herd));
        thread::sleep(Duration::from_millis(100));
    }
    herd.hc(&["keys", &held.engineer, "ctrl+u"]);
    wait_written(herd, &format!("{} took the nudge `hc` held", held.drover));
    // Long enough for the killed watcher's line, if `hc` still held it.
    thread::sleep(Duration::from_secs(3));

    assert!(!status["watcher"].is_null(), "{status:#}");
    assert_eq!(fs::read_to_string(&held.got).unwrap(), "heard\n");
}
