//! Runs the built `heelr` against a real `hc` core: a review's rounds, its reviewers, and the watcher's part in it.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};

use crate::common::{HEELR, Herd, SPACE, inbox_of, news_of, with_reviewer, with_role};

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

/// Waits for the watcher to start `agent`, which is `verifier` or a reviewer's name, in a
/// terminal other than `after`, then has that agent play `steps`. It gives the agent's terminal. A reviewer is
/// a fake agent here, and its brief is no scenario, so it waits until it's sent one.
fn play_as(herd: &Herd, agent: &str, after: Option<&str>, steps: &Value) -> String {
    let started = |status: &Value| -> Vec<String> {
        let entries = match agent {
            "verifier" => with_role(status, agent),
            reviewer => with_reviewer(status, reviewer),
        };
        entries
            .iter()
            .filter_map(|entry| entry["address"].as_str())
            .filter(|address| Some(*address) != after)
            .map(str::to_string)
            .collect()
    };
    let status = herd.wait_for(&format!("the watcher starting {agent}"), |status| {
        !started(status).is_empty()
    });
    let address = started(&status).remove(0);
    let scenario = herd.scenario(&format!("{agent}-{address}"), steps);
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
    assert_eq!(
        terminal["labels"]["heelr.reviewer"], "standards",
        "{terminal:#}"
    );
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
fn review_decide_takes_a_finding_and_approve_sends_what_to_leave() {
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

    let decide = |id| {
        [
            "review", "decide", id, "--leave", "--kind", "reads", "--space", SPACE,
        ]
    };
    let decided = in_work(&decide("F1"));
    let unknown = in_work(&decide("F7"));
    let list = in_work(&["review", "finish", "--space", SPACE, "--json"]);
    let approved = finish(&herd, &work, "approve");

    assert!(decided.status.success(), "{decided:?}");
    assert_eq!(
        String::from_utf8_lossy(&decided.stdout).trim(),
        "F1 is `Leave it`, and goes when you finish"
    );
    assert!(!unknown.status.success(), "{unknown:?}");
    let refused = String::from_utf8_lossy(&unknown.stderr);
    assert!(
        refused.contains("the review of work has no finding F7"),
        "{refused}"
    );
    let list: Value = serde_json::from_slice(&list.stdout).unwrap();
    assert_eq!(list["button"]["label"], "Approve round 1", "{list:#}");
    assert!(approved.status.success(), "{approved:?}");
    let submission: Value = serde_json::from_slice(&approved.stdout).unwrap();
    assert_eq!(submission["decisions"], json!(["F1"]), "{submission:#}");
    let read = in_work(&["review", "read", "--submission", "S1", "--space", SPACE]);
    let file = String::from_utf8_lossy(&read.stdout).to_string();
    assert!(
        file.contains("The engineer chose `Leave it`:\n\nDon't raise this kind again: reads\n"),
        "{file}"
    );
}

/// Finishes the review in `work` with `verb`, once it has read the finish list, and prints
/// JSON.
fn finish(herd: &Herd, work: &Path, verb: &str) -> Output {
    let list = ["review", "finish", "--space", SPACE, "--json"];
    let list = herd.in_folder(work, HEELR, &list);
    let list: Value = serde_json::from_slice(&list.stdout).unwrap();
    let stamp = list["stamp"].as_str().unwrap();
    let args = ["review", verb, "--seen", stamp, "--space", SPACE, "--json"];
    herd.in_folder(work, HEELR, &args)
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
    herd.heelr(&["settings", "set", "review.verifiers", "2"]);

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
        !with_reviewer(status, "standards").is_empty()
    });

    // The run is ready when its review ends, so its news says only that the review starts.
    assert_eq!(news_of(&status, "deliver"), ["reviewing"]);
    let reviewers = with_reviewer(&status, "standards");
    assert_eq!(reviewers.len(), 1, "{status:#}");
    assert_eq!(with_reviewer(&status, "security").len(), 1, "{status:#}");
    assert_eq!(with_reviewer(&status, "adversary").len(), 1, "{status:#}");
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

    let reviewer = play_as(&herd, "standards", None, &finds_one());
    // Neither names a reviewer: each one's terminal's label says which it is.
    let security = play_as(&herd, "security", None, &finds_nothing());
    let adversary = play_as(&herd, "adversary", None, &finds_nothing());
    play_as(&herd, "verifier", None, &confirms_f1());
    play_as(&herd, "standards", Some(&reviewer), &finds_nothing());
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
        "round 2 found nothing to fix, 1 finding still open"
    );
    assert_eq!(inbox_of(&status, "fix"), ["ready"]);
    assert_eq!(with_role(&status, "reviewer").len(), 0, "{status:#}");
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
fn a_fix_the_drover_passed_on_leaves_the_engineer_nothing_to_send() {
    let herd = Herd::start();
    let work = work_with_a_watcher(&herd);
    let reply = [
        "heelr",
        "review",
        "reply",
        "F1",
        "--fixed",
        "--note",
        "added two",
    ];
    start_run_in(
        &herd,
        &work,
        "fix",
        &json!([
            { "append": { "path": "change.txt", "text": "one\n" } },
            { "run": ["heelr", "run", "deliver"] },
            // The drover's own words are the next message, and the worker doesn't deliver.
            "wait_for_message",
            { "append": { "path": "change.txt", "text": "two\n" } },
            { "run": ["git", "add", "change.txt"] },
            { "run": ["git", "commit", "--quiet", "--message", "fix F1"] },
            { "run": reply },
        ]),
    );
    let mut finds = finds_one();
    // Nobody is handed a finding at `consider`, so it waits for the engineer.
    finds[0]["run"][8] = json!("consider");
    play_as(&herd, "standards", None, &finds);
    play_as(&herd, "security", None, &finds_nothing());
    play_as(&herd, "adversary", None, &finds_nothing());
    play_as(&herd, "verifier", None, &confirms_f1());
    let status = herd.wait_for("the news that the run is ready", |status| {
        news_of(status, "fix")
            .last()
            .is_some_and(|kind| kind == "ready")
    });
    let worker = with_role(&status, "worker")[0]["address"].as_str().unwrap();
    let drover = herd.terminal(&[("herdr.space", SPACE), ("heelr.role", "drover")]);
    let decide = [
        "review",
        "decide",
        "F1",
        "--fix",
        "--passed-on",
        "--note",
        "y, fix F1",
        "--space",
        SPACE,
    ];

    let recorded = herd.as_terminal(&drover, &work, HEELR, &decide);
    herd.hc(&["send", worker, "the engineer says: y, fix F1"]);
    let show = || {
        let shown = herd.in_folder(&work, HEELR, &["review", "show", "--space", SPACE]);
        String::from_utf8_lossy(&shown.stdout).into_owned()
    };
    herd.wait_for("the worker's fix", |_| show().contains("replied `fixed`"));

    assert!(recorded.status.success(), "{recorded:?}");
    let shown = show();
    assert!(
        shown.contains("\nsince round 1: 1 commit, and the worker says it fixed F1\n"),
        "{shown}"
    );
    assert!(
        shown.contains("the drover recorded `Fix it` and passed it on, quoting you: y, fix F1"),
        "{shown}"
    );
    let diff = ["review", "diff", "--space", SPACE, "--json"];
    let diff = herd.in_folder(&work, HEELR, &diff);
    let diff: Value = serde_json::from_slice(&diff.stdout).unwrap();
    assert_eq!(diff["after"]["fixed"], json!(["F1"]), "{diff:#}");
    assert_eq!(diff["finish"]["groups"][0]["items"], json!([]), "{diff:#}");
    assert_eq!(diff["finish"]["button"]["approves"], true, "{diff:#}");
    assert_eq!(diff["threads"][0]["state"], "fixed", "{diff:#}");
    assert_eq!(diff["threads"][0]["said"][0]["who"], "drover", "{diff:#}");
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

    let reviewer = play_as(&herd, "standards", None, &finds_one());
    // Neither names a reviewer: each one's terminal's label says which it is.
    let security = play_as(&herd, "security", None, &finds_nothing());
    let adversary = play_as(&herd, "adversary", None, &finds_nothing());
    play_as(&herd, "verifier", None, &confirms_f1());
    play_as(&herd, "standards", Some(&reviewer), &finds_nothing());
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
fn review_send_sends_the_worker_a_pending_comment_and_its_changes_open_the_next_round() {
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
    let reviewer = play_as(&herd, "standards", None, &finds_nothing());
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

    let submitted = finish(&herd, &work, "send");
    play_as(&herd, "standards", Some(&reviewer), &finds_nothing());
    play_as(&herd, "security", Some(&security), &finds_nothing());
    play_as(&herd, "adversary", Some(&adversary), &finds_nothing());
    herd.wait_for("the news that the run is ready again", |status| {
        last_detail(status, "fix") == "round 2 found nothing to fix"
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
        text.contains("### C1: `change.txt:1`\n\nThe engineer said:\n\nadd two"),
        "{read:?}"
    );
    assert_eq!(
        fs::read_to_string(work.join("change.txt")).unwrap(),
        "one\ntwo\n"
    );
}

#[test]
fn review_approve_tells_the_drover_of_an_approval_without_waiting_for_a_heartbeat() {
    // The core's heartbeat comes once an hour, so only the drover's label can bring the
    // watcher to the verdict while the test waits.
    let herd = Herd::start_with(&[("HC_HEARTBEAT_MS", "3600000")]);
    let work = herd.repository();
    // With `--debug`, the watcher's log keeps each event before what came of it.
    herd.heelr(&["up", "--space", SPACE, "--debug"]);
    start_run_in(
        &herd,
        &work,
        "fix",
        &json!([
            { "append": { "path": "change.txt", "text": "one\n" } },
            { "run": ["heelr", "run", "deliver"] },
        ]),
    );
    play_as(&herd, "standards", None, &finds_nothing());
    play_as(&herd, "security", None, &finds_nothing());
    play_as(&herd, "adversary", None, &finds_nothing());
    herd.wait_for("the news that the run is ready", |status| {
        news_of(status, "fix")
            .last()
            .is_some_and(|kind| kind == "ready")
    });

    // The drover's turn on the news that the run is ready changes its status, and the
    // watcher reads verdicts at a status too. A status in the moment after the submission
    // would tell the verdict before the label could, so the space settles first.
    herd.wait_for("the drover to take the news", |status| {
        with_role(status, "drover")
            .first()
            .is_some_and(|drover| drover["status"] == "idle")
    });
    thread::sleep(Duration::from_secs(10));
    let submitted = finish(&herd, &work, "approve");
    herd.wait_for("the news that the run is approved", |status| {
        news_of(status, "fix")
            .last()
            .is_some_and(|kind| kind == "approved")
    });

    assert!(submitted.status.success(), "{submitted:?}");
    // A status, or the snapshot the watcher reads when it follows the space again after
    // 45 quiet seconds, would also tell the verdict. The event just before the news says
    // which one did.
    let told_on = event_before(&herd, "was approved");
    assert!(
        told_on.contains(r#""type":"labels""#) && told_on.contains("heelr.verdict"),
        "the verdict was told on another event: {told_on}"
    );
}

/// The last event the watcher of space `sp1` logged before the first line that contains
/// `news`. The watcher logs each event only with `--debug`.
fn event_before(herd: &Herd, news: &str) -> String {
    let log =
        fs::read_to_string(herd.state().join("spaces").join(SPACE).join("watch.jsonl")).unwrap();
    let texts: Vec<String> = log
        .lines()
        .map(|line| {
            serde_json::from_str::<Value>(line).unwrap()["text"]
                .as_str()
                .unwrap_or_default()
                .to_string()
        })
        .collect();
    let at = texts
        .iter()
        .position(|text| text.contains(news))
        .unwrap_or_else(|| panic!("no `{news}` in the log: {texts:#?}"));
    texts[..at]
        .iter()
        .rev()
        .find(|text| text.starts_with("event: "))
        .cloned()
        .unwrap_or_default()
}
