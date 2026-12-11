//! Runs the built `heelr` against a real `hc` core: a review's rounds, its reviewers, and the watcher's part in it.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::common::{HEELR, Herd, SPACE, inbox_of, news_of, with_role};

/// A repository of its own in the herd's folder, with a watcher on the space.
fn work_with_a_watcher(herd: &Herd) -> PathBuf {
    let work = herd.repository();
    herd.heelr(&["up", "--space", SPACE]);
    work
}

/// Starts a worker on `run` in `folder` that plays `steps`.
pub(crate) fn start_run_in(herd: &Herd, folder: &Path, run: &str, steps: &Value) {
    let brief = herd.scenario(run, steps);
    let start = ["run", "start", run, "--brief", &brief, "--space", SPACE];
    let started = herd.in_folder(folder, HEELR, &start);
    assert!(started.status.success(), "{started:?}");
}

/// Waits for the watcher to start an agent with the role `role` in a terminal other than
/// `after`, then has that agent play `steps`. It gives the agent's terminal. A reviewer is
/// a fake agent here, and its brief is no scenario, so it waits until it's sent one.
fn play_as(herd: &Herd, role: &str, after: Option<&str>, steps: &Value) -> String {
    let status = herd.wait_for(&format!("the watcher starting a {role}"), |status| {
        with_role(status, role)
            .iter()
            .any(|entry| entry["address"].as_str() != after)
    });
    let address = with_role(&status, role)
        .iter()
        .filter_map(|entry| entry["address"].as_str())
        .find(|address| Some(*address) != after)
        .unwrap()
        .to_string();
    let scenario = herd.scenario(&format!("{role}-{address}"), steps);
    herd.hc(&["send", &address, &scenario]);
    address
}

/// Runs `heelr <args>` in `folder` as a terminal of its own whose `heelr.role` is
/// `reviewer`, which is the one role that records a finding.
fn as_reviewer(herd: &Herd, folder: &Path, args: &[&str]) -> Output {
    let reviewer = herd.terminal(&[("heelr.role", "reviewer")]);
    herd.as_terminal(&reviewer, folder, HEELR, args)
}

/// The steps of a reviewer that records one finding on line 1 of `change.txt`.
fn finds_one() -> Value {
    json!([
        { "run": [
            "heelr", "review", "finding",
            "--file", "change.txt",
            "--line", "1",
            "--severity", "must",
            "--summary", "one is never read",
            "--scenario", "a caller that passes one gets nothing",
            "--space", SPACE,
        ] },
        { "run": ["heelr", "review", "done", "--space", SPACE] },
    ])
}

/// The steps of a reviewer that finds nothing.
fn finds_nothing() -> Value {
    json!([{ "run": ["heelr", "review", "done", "--space", SPACE] }])
}

/// The steps of a verifier that confirms F1.
fn confirms_f1() -> Value {
    json!([{ "run": [
        "heelr", "review", "vote", "F1", "--real", "--reason", "traced it", "--space", SPACE,
    ] }])
}

/// What the latest news of `run` says, when it has a detail.
fn last_detail(status: &Value, run: &str) -> String {
    status["news"]
        .as_array()
        .unwrap()
        .iter()
        .find(|told| told["run"] == run)
        .and_then(|told| told["detail"].as_str())
        .unwrap_or_default()
        .to_string()
}

#[test]
fn review_start_with_read_starts_one_reviewer_in_the_worktree() {
    let herd = Herd::start();
    let work = herd.repository();
    let in_work = |program: &str, args: &[&str]| herd.in_folder(&work, program, args);
    fs::write(work.join("change.txt"), "one\n").unwrap();
    let start = ["review", "start", "--read", "--space", SPACE, "--json"];

    let first = in_work(HEELR, &start);
    let second = in_work(HEELR, &start);

    assert!(first.status.success(), "{first:?}");
    let read: Value = serde_json::from_slice(&first.stdout).unwrap();
    let address = read["reviewer"]["address"].as_str().unwrap();
    let terminal: Value = serde_json::from_str(&herd.hc(&["get", address, "--json"])).unwrap();
    assert_eq!(read["outcome"], "opened", "{read:#}");
    assert_eq!(read["reviewer"]["round"], 1, "{read:#}");
    assert_eq!(terminal["labels"]["herdr.space"], SPACE, "{terminal:#}");
    assert_eq!(terminal["labels"]["heelr.role"], "reviewer", "{terminal:#}");
    assert_eq!(terminal["labels"]["heelr.review"], "work", "{terminal:#}");
    assert_eq!(
        fs::canonicalize(terminal["cwd"].as_str().unwrap()).unwrap(),
        fs::canonicalize(&work).unwrap(),
        "{terminal:#}"
    );
    assert_eq!(with_role(&herd.status(), "reviewer").len(), 1);
    // The round is still the latest, and its reviewer is still reading it.
    assert!(!second.status.success(), "{second:?}");
    let refused = String::from_utf8_lossy(&second.stderr);
    assert!(
        refused.contains(&format!(
            "a reviewer is already reading the review of work, in terminal {address}"
        )),
        "{refused}"
    );
}

#[test]
fn review_diff_prints_a_rounds_rows_with_a_finding_on_its_line() {
    let herd = Herd::start();
    let work = herd.repository();
    let in_work = |args: &[&str]| herd.in_folder(&work, HEELR, args);
    fs::write(work.join("change.txt"), "one\ntwo\n").unwrap();
    let start = in_work(&["review", "start", "--space", SPACE]);
    assert!(start.status.success(), "{start:?}");
    let finding = [
        "review",
        "finding",
        "--file",
        "change.txt",
        "--line",
        "2",
        "--severity",
        "must",
        "--summary",
        "two is never read",
        "--scenario",
        "a caller that passes two gets nothing",
        "--space",
        SPACE,
    ];
    let found = as_reviewer(&herd, &work, &finding);
    assert!(found.status.success(), "{found:?}");

    let printed = in_work(&["review", "diff", "--space", SPACE, "--json"]);
    let missing = in_work(&["review", "diff", "--round", "2", "--space", SPACE]);

    assert!(printed.status.success(), "{printed:?}");
    let diff: Value = serde_json::from_slice(&printed.stdout).unwrap();
    assert_eq!(diff["round"], 1, "{diff:#}");
    assert_eq!(diff["files"][0]["path"], "change.txt", "{diff:#}");
    let rows = &diff["files"][0]["rows"];
    assert_eq!(rows[2]["text"], "two", "{diff:#}");
    assert_eq!(rows[2]["new"], 2, "{diff:#}");
    assert_eq!(rows[2]["threads"], json!(["F1"]), "{diff:#}");
    assert!(!missing.status.success(), "{missing:?}");
    let refused = String::from_utf8_lossy(&missing.stderr);
    assert!(
        refused.contains("the review of work has no round 2"),
        "{refused}"
    );
}

#[test]
fn review_mark_and_follow_up_take_a_finding_and_submit_sends_both() {
    let herd = Herd::start();
    let work = herd.repository();
    let in_work = |args: &[&str]| herd.in_folder(&work, HEELR, args);
    fs::write(work.join("change.txt"), "one\ntwo\n").unwrap();
    let start = in_work(&["review", "start", "--space", SPACE]);
    assert!(start.status.success(), "{start:?}");
    let finding = [
        "review",
        "finding",
        "--file",
        "change.txt",
        "--line",
        "2",
        "--severity",
        "must",
        "--summary",
        "two is never read",
        "--scenario",
        "a caller that passes two gets nothing",
        "--space",
        SPACE,
    ];
    let found = as_reviewer(&herd, &work, &finding);
    assert!(found.status.success(), "{found:?}");

    let marked = in_work(&["review", "mark", "F1", "--down", "--space", SPACE]);
    let followed = in_work(&[
        "review",
        "follow-up",
        "F1",
        "--body",
        "main reads two",
        "--space",
        SPACE,
    ]);
    let unknown = in_work(&["review", "mark", "F7", "--up", "--space", SPACE]);
    let submit = ["review", "submit", "--verdict", "comment", "--json"];
    let submitted = in_work(&[&submit[..], &["--space", SPACE]].concat());

    assert!(marked.status.success(), "{marked:?}");
    assert_eq!(
        String::from_utf8_lossy(&marked.stdout).trim(),
        "marked F1 👎: you dispute the finding, and your next submission tells the worker not to fix it"
    );
    assert!(followed.status.success(), "{followed:?}");
    assert!(!unknown.status.success(), "{unknown:?}");
    let refused = String::from_utf8_lossy(&unknown.stderr);
    assert!(
        refused.contains("the review of work has no finding F7"),
        "{refused}"
    );
    assert!(submitted.status.success(), "{submitted:?}");
    let submission: Value = serde_json::from_slice(&submitted.stdout).unwrap();
    assert_eq!(submission["marks"], json!(["F1"]), "{submission:#}");
    assert_eq!(submission["follow_ups"], json!(["F1"]), "{submission:#}");
    let read = in_work(&["review", "read", "--submission", "S1", "--space", SPACE]);
    let file = String::from_utf8_lossy(&read.stdout).to_string();
    assert!(
        file.contains(
            "The engineer marked the finding 👎: the engineer disputes the finding, so don't change the code for it, and reply `--wontfix`.\n\nThe engineer followed up:\n\nmain reads two\n"
        ),
        "{file}"
    );
}

#[test]
fn review_diff_reads_the_worktree_its_folder_option_names() {
    let herd = Herd::start();
    let work = herd.repository();
    fs::write(work.join("change.txt"), "one\n").unwrap();
    let start = herd.in_folder(&work, HEELR, &["review", "start", "--space", SPACE]);
    assert!(start.status.success(), "{start:?}");
    let folder = work.to_str().unwrap();
    let elsewhere = work.parent().unwrap();

    let named = herd.in_folder(
        elsewhere,
        HEELR,
        &[
            "review", "diff", "--folder", folder, "--space", SPACE, "--json",
        ],
    );
    let unnamed = herd.in_folder(elsewhere, HEELR, &["review", "diff", "--space", SPACE]);

    assert!(named.status.success(), "{named:?}");
    let diff: Value = serde_json::from_slice(&named.stdout).unwrap();
    assert_eq!(diff["worktree"], "work", "{diff:#}");
    assert_eq!(diff["files"][0]["path"], "change.txt", "{diff:#}");
    assert!(!unnamed.status.success(), "{unnamed:?}");
}

#[test]
fn review_verify_starts_the_verifiers_the_engineers_settings_ask_for() {
    let herd = Herd::start();
    let work = herd.repository();
    let in_work = |program: &str, args: &[&str]| herd.in_folder(&work, program, args);
    let heelr = HEELR;
    fs::write(work.join("change.txt"), "one\n").unwrap();
    let start = in_work(heelr, &["review", "start", "--space", SPACE]);
    assert!(start.status.success(), "{start:?}");
    let finding = [
        "review",
        "finding",
        "--file",
        "change.txt",
        "--line",
        "1",
        "--severity",
        "must",
        "--summary",
        "one is never read",
        "--scenario",
        "a caller that passes one gets nothing",
        "--space",
        SPACE,
    ];
    let found = as_reviewer(&herd, &work, &finding);
    assert!(found.status.success(), "{found:?}");
    let verify = ["review", "verify", "--space", SPACE, "--json"];
    fs::create_dir_all(herd.config()).unwrap();
    fs::write(
        herd.config().join("settings.json"),
        r#"{"review": {"verifiers": 2}}"#,
    )
    .unwrap();

    let first = in_work(heelr, &verify);
    let second = in_work(heelr, &verify);

    assert!(first.status.success(), "{first:?}");
    let verifying: Value = serde_json::from_slice(&first.stdout).unwrap();
    let address = verifying["verifiers"][0]["address"].as_str().unwrap();
    let other = verifying["verifiers"][1]["address"].as_str().unwrap();
    let terminal: Value = serde_json::from_str(&herd.hc(&["get", address, "--json"])).unwrap();
    let second_terminal: Value = serde_json::from_str(&herd.hc(&["get", other, "--json"])).unwrap();
    assert_eq!(verifying["verifiers"].as_array().unwrap().len(), 2);
    assert_ne!(address, other, "{verifying:#}");
    assert_eq!(terminal["name"], "verifier-work", "{terminal:#}");
    assert_eq!(
        second_terminal["name"], "verifier-2-work",
        "{second_terminal:#}"
    );
    assert_eq!(verifying["round"], 1, "{verifying:#}");
    assert_eq!(verifying["findings"], serde_json::json!(["F1"]));
    assert_eq!(terminal["labels"]["herdr.space"], SPACE, "{terminal:#}");
    assert_eq!(terminal["labels"]["heelr.role"], "verifier", "{terminal:#}");
    assert_eq!(terminal["labels"]["heelr.review"], "work", "{terminal:#}");
    let brief = fs::read_to_string(verifying["brief"].as_str().unwrap()).unwrap();
    assert!(brief.contains("### F1\n"), "{brief}");
    assert_eq!(with_role(&herd.status(), "verifier").len(), 2);
    // The finding still has no vote, and its verifier is still judging it.
    assert!(!second.status.success(), "{second:?}");
    let refused = String::from_utf8_lossy(&second.stderr);
    assert!(
        refused.contains(&format!(
            "a verifier is already judging the findings of the review of work, in terminal {address}"
        )),
        "{refused}"
    );
}

#[test]
fn watcher_starts_the_reviewer_of_a_run_that_is_delivered() {
    let herd = Herd::start();
    let work = work_with_a_watcher(&herd);
    let steps = json!([
        { "write": { "path": "change.txt", "text": "one\n" } },
        { "run": ["heelr", "run", "deliver"] },
    ]);

    start_run_in(&herd, &work, "deliver", &steps);
    let status = herd.wait_for("the watcher starting the run's reviewer", |status| {
        !with_role(status, "reviewer").is_empty()
    });

    // The run is ready when its review ends, so its news says only that the review starts.
    assert_eq!(news_of(&status, "deliver"), ["reviewing"]);
    let reviewers = with_role(&status, "reviewer");
    assert_eq!(reviewers.len(), 1, "{status:#}");
    assert_eq!(with_role(&status, "security").len(), 1, "{status:#}");
    assert_eq!(with_role(&status, "adversary").len(), 1, "{status:#}");
    let address = reviewers[0]["address"].as_str().unwrap();
    let terminal: Value = serde_json::from_str(&herd.hc(&["get", address, "--json"])).unwrap();
    assert_eq!(terminal["labels"]["heelr.review"], "work", "{terminal:#}");
    let show = ["review", "show", "--space", SPACE, "--json"];
    let shown = herd.in_folder(&work, HEELR, &show);
    let review: Value = serde_json::from_slice(&shown.stdout).unwrap();
    assert_eq!(review["round"]["n"], 1, "{review:#}");
    assert_eq!(review["files"][0]["path"], "change.txt", "{review:#}");
}

#[test]
fn review_of_two_rounds_hands_a_finding_back_and_ends_with_the_run_ready() {
    let herd = Herd::start();
    let work = work_with_a_watcher(&herd);
    let deliver = json!({ "run": ["heelr", "run", "deliver"] });
    start_run_in(
        &herd,
        &work,
        "fix",
        &json!([
            { "append": { "path": "change.txt", "text": "one\n" } },
            deliver,
            // The line that names the round's findings is the next message.
            "wait_for_message",
            { "append": { "path": "change.txt", "text": "two\n" } },
            deliver,
        ]),
    );

    let reviewer = play_as(&herd, "reviewer", None, &finds_one());
    // Neither names a reviewer: each one's terminal's role says which it is.
    let security = play_as(&herd, "security", None, &finds_nothing());
    let adversary = play_as(&herd, "adversary", None, &finds_nothing());
    play_as(&herd, "verifier", None, &confirms_f1());
    play_as(&herd, "reviewer", Some(&reviewer), &finds_nothing());
    play_as(&herd, "security", Some(&security), &finds_nothing());
    play_as(&herd, "adversary", Some(&adversary), &finds_nothing());
    let status = herd.wait_for("the news that the run is ready", |status| {
        news_of(status, "fix")
            .last()
            .is_some_and(|kind| kind == "ready")
    });

    assert_eq!(
        news_of(&status, "fix"),
        ["reviewing", "working-again", "reviewing", "ready"]
    );
    assert_eq!(
        last_detail(&status, "fix"),
        "round 2 of its review, read by `security`, `adversary`, and `standards`, found nothing to fix"
    );
    assert_eq!(inbox_of(&status, "fix"), ["ready"]);
    assert_eq!(with_role(&status, "reviewer").len(), 0, "{status:#}");
    assert_eq!(with_role(&status, "security").len(), 0, "{status:#}");
    assert_eq!(with_role(&status, "adversary").len(), 0, "{status:#}");
    assert_eq!(with_role(&status, "verifier").len(), 0, "{status:#}");
    let show = ["review", "show", "--space", SPACE, "--json"];
    let shown = herd.in_folder(&work, HEELR, &show);
    let review: Value = serde_json::from_slice(&shown.stdout).unwrap();
    // The three read at once, so any can finish first.
    let mut reviewers: Vec<&str> = review["reviewers"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|done| done["reviewer"].as_str())
        .collect();
    reviewers.sort_unstable();
    assert_eq!(
        reviewers,
        ["adversary", "security", "standards"],
        "{review:#}"
    );
    let read = ["review", "read", "--round", "1", "--space", SPACE];
    let read = herd.in_folder(&work, HEELR, &read);
    let fixes = String::from_utf8_lossy(&read.stdout);
    assert!(fixes.contains("### F1: must"), "{read:?}");
    assert_eq!(
        fs::read_to_string(work.join("change.txt")).unwrap(),
        "one\ntwo\n"
    );
}

#[test]
fn review_starts_a_stopped_worker_again_to_take_its_findings() {
    let herd = Herd::start();
    let work = work_with_a_watcher(&herd);
    // A worker that's started again gets a new session here, and plays its brief again,
    // so each time it adds a line and delivers.
    start_run_in(
        &herd,
        &work,
        "fix",
        &json!([
            { "append": { "path": "change.txt", "text": "one\n" } },
            { "run": ["heelr", "run", "deliver"] },
        ]),
    );
    let delivered = herd.wait_for("the news that the run's review starts", |status| {
        news_of(status, "fix") == ["reviewing"]
    });
    let first = with_role(&delivered, "worker")[0]["address"]
        .as_str()
        .unwrap()
        .to_string();
    herd.hc(&["kill", &first]);

    let reviewer = play_as(&herd, "reviewer", None, &finds_one());
    // Neither names a reviewer: each one's terminal's role says which it is.
    let security = play_as(&herd, "security", None, &finds_nothing());
    let adversary = play_as(&herd, "adversary", None, &finds_nothing());
    play_as(&herd, "verifier", None, &confirms_f1());
    play_as(&herd, "reviewer", Some(&reviewer), &finds_nothing());
    play_as(&herd, "security", Some(&security), &finds_nothing());
    play_as(&herd, "adversary", Some(&adversary), &finds_nothing());
    let status = herd.wait_for("the news that the run is ready", |status| {
        news_of(status, "fix")
            .last()
            .is_some_and(|kind| kind == "ready")
    });

    let workers = with_role(&status, "worker");
    assert_eq!(workers.len(), 1, "{status:#}");
    assert_ne!(workers[0]["address"], first.as_str(), "{status:#}");
    assert_eq!(workers[0]["run"], "fix", "{status:#}");
    assert_eq!(news_of(&status, "fix"), ["reviewing", "reviewing", "ready"]);
    assert_eq!(inbox_of(&status, "fix"), ["ready"]);
    assert_eq!(
        fs::read_to_string(work.join("change.txt")).unwrap(),
        "one\none\n"
    );
}

#[test]
fn review_submit_sends_the_worker_a_pending_comment_and_its_changes_open_the_next_round() {
    let herd = Herd::start();
    let work = work_with_a_watcher(&herd);
    let deliver = json!({ "run": ["heelr", "run", "deliver"] });
    start_run_in(
        &herd,
        &work,
        "fix",
        &json!([
            { "append": { "path": "change.txt", "text": "one\n" } },
            deliver,
            // The line that names the engineer's submission is the next message.
            "wait_for_message",
            { "append": { "path": "change.txt", "text": "two\n" } },
            deliver,
        ]),
    );
    let reviewer = play_as(&herd, "reviewer", None, &finds_nothing());
    let security = play_as(&herd, "security", None, &finds_nothing());
    let adversary = play_as(&herd, "adversary", None, &finds_nothing());
    herd.wait_for("the news that the run is ready", |status| {
        news_of(status, "fix")
            .last()
            .is_some_and(|kind| kind == "ready")
    });
    let comment = [
        "review",
        "comment",
        "--file",
        "change.txt",
        "--line",
        "1",
        "--body",
        "add two",
        "--space",
        SPACE,
    ];
    let added = herd.in_folder(&work, HEELR, &comment);
    assert!(added.status.success(), "{added:?}");

    let submit = [
        "review",
        "submit",
        "--verdict",
        "request-changes",
        "--space",
        SPACE,
        "--json",
    ];
    let submitted = herd.in_folder(&work, HEELR, &submit);
    play_as(&herd, "reviewer", Some(&reviewer), &finds_nothing());
    play_as(&herd, "security", Some(&security), &finds_nothing());
    play_as(&herd, "adversary", Some(&adversary), &finds_nothing());
    herd.wait_for("the news that the run is ready again", |status| {
        last_detail(status, "fix") == "round 2 of its review, read by `security`, `adversary`, and `standards`, found nothing to fix"
    });

    assert!(submitted.status.success(), "{submitted:?}");
    let submitted: Value = serde_json::from_slice(&submitted.stdout).unwrap();
    assert_eq!(submitted["id"], "S1", "{submitted:#}");
    assert_eq!(submitted["comments"], json!(["C1"]), "{submitted:#}");
    assert_eq!(submitted["sent"]["run"], "fix", "{submitted:#}");
    assert_eq!(submitted["sent"]["reached"], "live", "{submitted:#}");
    let read = ["review", "read", "--submission", "S1", "--space", SPACE];
    let read = herd.in_folder(&work, HEELR, &read);
    let text = String::from_utf8_lossy(&read.stdout);
    assert!(
        text.contains("### C1: `change.txt:1`\n\nadd two"),
        "{read:?}"
    );
    assert_eq!(
        fs::read_to_string(work.join("change.txt")).unwrap(),
        "one\ntwo\n"
    );
}

/// Each line the space's watcher wrote, the oldest first, with the time of the event it
/// was written for.
fn watcher_wrote(herd: &Herd) -> Vec<(u64, String)> {
    let log = herd.state().join("spaces").join(SPACE).join("watch.jsonl");
    fs::read_to_string(log)
        .unwrap()
        .lines()
        .map(|line| {
            let line: Value = serde_json::from_str(line).unwrap();
            let text = line["text"].as_str().unwrap().to_string();
            (line["at"].as_u64().unwrap(), text)
        })
        .collect()
}

/// Waits until the watcher has handled the end of the last reviewer of the run `fix`, which
/// comes after the news that the run is ready, and then written nothing for a second.
fn wait_for_the_watcher_to_settle(herd: &Herd) {
    let deadline = Instant::now() + Duration::from_secs(60);
    let mut quiet_since = Instant::now();
    let mut lines = 0;
    loop {
        let wrote = watcher_wrote(herd);
        if wrote.len() != lines {
            lines = wrote.len();
            quiet_since = Instant::now();
        }
        let ready = wrote
            .iter()
            .position(|(_, text)| text.starts_with("run `fix` is ready"));
        let ended = ready.is_some_and(|ready| {
            wrote[ready..].iter().any(|(_, text)| {
                text.starts_with("event: ") && text.contains(r#""type":"finished""#)
            })
        });
        if ended && quiet_since.elapsed() >= Duration::from_secs(1) {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "the watcher didn't settle: {wrote:#?}"
        );
        thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn review_submit_tells_the_drover_of_an_approval_on_the_labels_event_of_its_verdict() {
    // The core's heartbeat comes once an hour, so none reaches the watcher between the
    // submission and its label, and tells the approval first.
    let herd = Herd::start_with(&[("HC_HEARTBEAT_MS", "3600000")]);
    let work = herd.repository();
    // With `--debug` the watcher writes each event but a heartbeat, and under it what came
    // of it.
    herd.heelr(&["up", "--debug", "--space", SPACE]);
    start_run_in(
        &herd,
        &work,
        "fix",
        &json!([
            { "append": { "path": "change.txt", "text": "one\n" } },
            { "run": ["heelr", "run", "deliver"] },
        ]),
    );
    play_as(&herd, "reviewer", None, &finds_nothing());
    play_as(&herd, "security", None, &finds_nothing());
    play_as(&herd, "adversary", None, &finds_nothing());
    herd.wait_for("the news that the run is ready", |status| {
        news_of(status, "fix")
            .last()
            .is_some_and(|kind| kind == "ready")
    });

    // The watcher reads verdicts at a status event too, and it handles the last reviewer's
    // end seconds after the news, once the drover has taken its line. So the submission
    // waits until the watcher has handled every event the review left.
    wait_for_the_watcher_to_settle(&herd);

    let submit = ["review", "submit", "--verdict", "approve", "--space", SPACE];
    let submitted = herd.in_folder(&work, HEELR, &submit);
    let status = herd.wait_for("the news that the run is approved", |status| {
        news_of(status, "fix")
            .last()
            .is_some_and(|kind| kind == "approved")
    });

    assert!(submitted.status.success(), "{submitted:?}");
    let drover = with_role(&status, "drover")[0]["address"]
        .as_str()
        .unwrap()
        .to_string();
    let labels: Value = serde_json::from_str(&herd.hc(&["get", &drover, "--json"])).unwrap();
    let verdict = &labels["labels"]["heelr.verdict"];
    assert!(verdict.is_string(), "{labels:#}");
    // Every line the watcher writes for one event carries that event's time, and with
    // `--debug` an event's own line comes first. A status event or a snapshot isn't a
    // `labels` event, and a heartbeat writes no line of its own, so the last event above
    // its news is an earlier one, with an earlier time.
    let wrote = watcher_wrote(&herd);
    let told = wrote
        .iter()
        .position(|(_, text)| text.starts_with("run `fix` was approved"))
        .unwrap_or_else(|| panic!("the watcher wrote no line for the approval: {wrote:#?}"));
    let (at, event) = wrote[..told]
        .iter()
        .rev()
        .find_map(|(at, text)| Some((*at, text.strip_prefix("event: ")?)))
        .unwrap_or_else(|| panic!("no event is above the approval: {wrote:#?}"));
    let event: Value = serde_json::from_str(event).unwrap();
    assert_eq!(event["params"]["type"], "labels", "{wrote:#?}");
    assert_eq!(event["params"]["terminal"], drover.as_str(), "{wrote:#?}");
    assert_eq!(
        &event["params"]["data"]["labels"]["heelr.verdict"], verdict,
        "{wrote:#?}"
    );
    assert_eq!(
        at, wrote[told].0,
        "the approval was told at a later event than the label's: {wrote:#?}"
    );
}
