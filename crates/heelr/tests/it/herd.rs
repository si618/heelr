//! Runs the built `heelr` against a real `hc` core: the herd, its news and inbox, and the demo.

use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use crate::common::{
    DEMO_SPACE, FAKE_DEMO_SPACE, HEELR, Herd, SPACE, inbox_of, news_of, with_role,
};

#[test]
fn fake_demo_takes_two_runs_through_review_to_approval_in_its_own_space_and_keeps_what_it_learned_when_it_ends()
 {
    let herd = Herd::start();

    herd.heelr(&["demo", "--fake"]);
    // The drover ends `alpha` with `heelr run done` once both are approved. That command
    // writes the `done` news before it ends the worker, so the wait is for both.
    let status = herd.wait_for_in(
        FAKE_DEMO_SPACE,
        "beta being approved, and alpha being done with its worker ended",
        |status| {
            let last = |run| news_of(status, run).last().cloned().unwrap_or_default();
            let alpha_live = with_role(status, "worker")
                .iter()
                .any(|worker| worker["run"] == "alpha");
            last("alpha") == "done" && !alpha_live && last("beta") == "approved"
        },
    );
    let cleanable = herd.json_in(FAKE_DEMO_SPACE, &["clean"]);
    let demo = herd.state().join("demo");
    let alpha = fs::read_to_string(demo.join("alpha/alpha.txt")).unwrap();
    let read = ["review", "read", "--round", "1", "--space", FAKE_DEMO_SPACE];
    let handed_back = herd.in_folder(&demo.join("alpha"), HEELR, &read);
    let read = [
        "review",
        "read",
        "--submission",
        "S1",
        "--space",
        FAKE_DEMO_SPACE,
    ];
    let asked = herd.in_folder(&demo.join("alpha"), HEELR, &read);
    // The comment is pending on round 2, so that round's diff has the worker's reply to it.
    let diff = [
        "review",
        "diff",
        "--round",
        "2",
        "--json",
        "--space",
        FAKE_DEMO_SPACE,
    ];
    let diff = herd.in_folder(&demo.join("alpha"), HEELR, &diff);
    let page = fs::read_to_string(demo.join("progress.html")).unwrap();
    let learnings = fs::read_to_string(demo.join("state/learnings.jsonl")).unwrap();
    let typed_in = herd.status();
    let ended: Value = serde_json::from_str(&herd.heelr(&["demo", "end", "--json"])).unwrap();
    let reflected = herd.wait_for_printed(
        "the reflector being done after the demo ended",
        || serde_json::from_str(&herd.heelr(&["reflect", "show", "--demo", "--json"])).unwrap(),
        |shown| shown["reflections"][0]["state"] == "done",
    );
    let after = herd.json_in(FAKE_DEMO_SPACE, &["status"]);
    let again = herd.output(HEELR, &["demo", "end"]);

    assert_eq!(with_role(&status, "watch").len(), 1, "{status:#}");
    assert_eq!(with_role(&status, "drover").len(), 1, "{status:#}");
    // `heelr run done` ended alpha's worker, and the watcher made no `failed` news of it.
    let workers = with_role(&status, "worker");
    assert_eq!(workers.len(), 1, "{status:#}");
    assert_eq!(workers[0]["run"], "beta", "{status:#}");
    assert!(
        !news_of(&status, "alpha").contains(&"failed".to_string()),
        "{status:#}"
    );
    assert_eq!(inbox_of(&status, "alpha"), [] as [&str; 0]);
    // alpha's `done` news is new, so `heelr clean` keeps it for the panel to see.
    assert_eq!(cleanable["runs"], json!([]), "{cleanable:#}");
    assert_eq!(cleanable["done"], json!(["alpha"]), "{cleanable:#}");
    for worker in workers {
        assert_eq!(worker["progress"]["done"], 100, "{worker:#}");
        assert_eq!(
            worker["progress"]["text"], "made the change the engineer asked for",
            "{worker:#}"
        );
    }
    // Each run's first round hands a finding back, and its second finds nothing. The
    // drover then asks for a change in the engineer's place, and approves the third.
    for run in ["alpha", "beta"] {
        // The status carries only the latest news, so the round's number is what says
        // the run went round three times.
        let approved = status["news"]
            .as_array()
            .unwrap()
            .iter()
            .find(|told| told["run"] == run && told["kind"] != "done")
            .unwrap();
        assert_eq!(approved["kind"], "approved", "{status:#}");
        assert_eq!(
            approved["detail"], "the engineer approved round 3 of its review, in submission S2",
            "{status:#}"
        );
        // An approved run waits on nobody.
        assert_eq!(inbox_of(&status, run), [] as [&str; 0]);
    }
    let fixes = String::from_utf8_lossy(&handed_back.stdout);
    assert!(fixes.contains("### F1: must"), "{handed_back:?}");
    let asked_text = String::from_utf8_lossy(&asked.stdout);
    assert!(
        asked_text.contains(
            "### C1: `alpha.txt:6`\n\nThe engineer said:\n\nAdd a seventh step after this one."
        ),
        "{asked:?}"
    );
    let diff: Value = serde_json::from_slice(&diff.stdout).unwrap();
    let threads = diff["threads"].as_array().unwrap();
    let asked_for = threads.iter().find(|thread| thread["id"] == "C1").unwrap();
    // One finding no verifier could settle, and one the worker marked fixed with nobody asking.
    for (id, group, state) in [
        ("F2", "decide", "can't tell"),
        ("F3", "marked", "the worker marked it fixed"),
    ] {
        let thread = threads.iter().find(|thread| thread["id"] == id).unwrap();
        assert_eq!(thread["group"], group, "{diff:#}");
        assert_eq!(thread["state"], state, "{diff:#}");
    }
    let reply = &asked_for["said"][0];
    assert_eq!(reply["did"], "replied `fixed`", "{diff:#}");
    assert_eq!(reply["body"], "added a seventh step", "{diff:#}");
    assert_eq!(
        alpha,
        "step 1\nstep 2\nstep 3\nstep 4\nstep 5\nstep 6\nstep 7\n"
    );
    // Each worker records the review's correction with `heelr learn`, and the CLI adds
    // who it is and where from the worker's terminal.
    let mut learned: Vec<Value> = learnings
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    learned.sort_by_key(|learning| learning["run"].as_str().unwrap_or_default().to_string());
    assert_eq!(learned.len(), 2, "{learnings}");
    for (learning, run) in learned.iter().zip(["alpha", "beta"]) {
        assert_eq!(learning["role"], "worker", "{learning:#}");
        assert_eq!(learning["run"], run, "{learning:#}");
        assert_eq!(learning["about"], "prompt", "{learning:#}");
        assert!(learning["address"].is_string(), "{learning:#}");
        assert!(
            learning["folder"].as_str().unwrap().ends_with(run),
            "{learning:#}"
        );
        assert_eq!(
            learning["helped"], "a brief that says how many steps the run needs",
            "{learning:#}"
        );
    }
    let mut ids: Vec<&str> = learned
        .iter()
        .map(|learning| learning["id"].as_str().unwrap())
        .collect();
    ids.sort_unstable();
    assert_eq!(ids, ["L1", "L2"], "{learnings}");
    // The demo's end starts a reflector, which outlives the demo. It reads both learnings, suggests one change
    // that cites the first, and says it's done.
    let reflections = reflected["reflections"].as_array().unwrap();
    assert_eq!(reflections.len(), 1, "{reflected:#}");
    assert_eq!(reflections[0]["learnings"], json!(["L1", "L2"]));
    let suggestions = reflections[0]["suggestions"].as_array().unwrap();
    assert_eq!(suggestions.len(), 1, "{reflected:#}");
    assert_eq!(suggestions[0]["id"], "1.1", "{reflected:#}");
    assert_eq!(suggestions[0]["target"], "prompt", "{reflected:#}");
    assert_eq!(suggestions[0]["learnings"], json!(["L1"]), "{reflected:#}");
    // The watcher ends each reviewer and verifier once it's done.
    for role in ["reviewer", "verifier"] {
        assert_eq!(with_role(&status, role).len(), 0, "{status:#}");
    }
    assert!(page.contains("Demo"), "{page}");
    assert!(page.contains("alpha"), "{page}");
    assert!(page.contains("beta"), "{page}");
    assert!(status["demo"].is_object(), "{status:#}");
    // The space the demo was started from shows nothing of it.
    assert_eq!(typed_in["terminals"], json!([]));
    assert!(typed_in["demo"].is_null(), "{typed_in:#}");
    assert_eq!(ended["space"], FAKE_DEMO_SPACE);
    // The drover, the watcher, and beta's worker: `heelr run done` already ended alpha's.
    assert_eq!(ended["stopped"].as_array().unwrap().len(), 3, "{ended:#}");
    assert_eq!(ended["reflection"]["state"], "started", "{ended:#}");
    let kept = Path::new(ended["kept"].as_str().unwrap());
    assert!(kept.starts_with(herd.state().join("demos")), "{ended:#}");
    assert!(kept.join("suggestions.jsonl").is_file());
    let left = after["terminals"].as_array().unwrap();
    assert_eq!(left.len(), 1, "{after:#}");
    assert_eq!(left[0]["role"], "reflector", "{after:#}");
    assert!(after["demo"].is_null(), "{after:#}");
    assert!(!demo.exists());
    assert!(!herd.state().join("spaces").join(FAKE_DEMO_SPACE).exists());
    let refusal = String::from_utf8_lossy(&again.stderr);
    assert!(
        refusal.contains("no demo runs on this machine"),
        "{again:?}"
    );
}

#[test]
fn fake_demo_with_a_playbook_has_its_reviewers_and_hands_a_finding_back_without_standards() {
    let herd = Herd::start();
    let playbooks = herd.config().join("playbooks");
    fs::create_dir_all(&playbooks).unwrap();
    let text = "---\nreviewers: security, adversary\n---\n\n## 1. Plan\n";
    fs::write(playbooks.join("mine.md"), text).unwrap();

    herd.heelr(&["demo", "--fake", "--playbook", "mine"]);
    let status = herd.wait_for_in(FAKE_DEMO_SPACE, "both runs being approved", |status| {
        ["alpha", "beta"].iter().all(|run| {
            let last = news_of(status, run).last().cloned();
            last.is_some_and(|last| last == "approved" || last == "done")
        })
    });

    let state = herd.state().join("demo/state");
    let mut copies: Vec<_> = fs::read_dir(state.join("reviewers"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    copies.sort();
    assert_eq!(copies, ["adversary.md", "security.md"], "{status:#}");
    herd.heelr(&["demo", "end"]);
}

#[test]
fn down_starts_a_reflector_when_a_learning_is_unread_and_the_setting_is_on() {
    let herd = Herd::start();
    herd.heelr(&["up", "--space", SPACE]);
    let down = |args: &[&str]| -> Value {
        let args = [&["down", "--space", SPACE, "--json"], args].concat();
        serde_json::from_str(&herd.heelr(&args)).unwrap()
    };

    let nothing = down(&["--reflect"]);
    herd.heelr(&[
        "learn",
        "the brief named no test",
        "--helped",
        "its name",
        "--space",
        SPACE,
    ]);
    herd.heelr(&["settings", "set", "reflect.on_down", "off"]);
    let off = down(&[]);
    let asked = down(&["--reflect"]);
    let status = herd.status();

    assert_eq!(
        nothing["watchers"].as_array().unwrap().len(),
        1,
        "{nothing:#}"
    );
    assert_eq!(
        nothing["reflection"],
        json!({ "state": "skipped", "why": "nothing-to-read" })
    );
    assert_eq!(
        off["reflection"],
        json!({ "state": "skipped", "why": "off" })
    );
    assert_eq!(asked["reflection"]["state"], "started", "{asked:#}");
    assert_eq!(asked["reflection"]["learnings"], 1, "{asked:#}");
    let reflectors = with_role(&status, "reflector");
    assert_eq!(reflectors.len(), 1, "{status:#}");
    assert_eq!(reflectors[0]["address"], asked["reflection"]["address"]);
    // Nothing starts a watcher for it: `heelr down` holds the space's down.
    assert_eq!(with_role(&status, "watch").len(), 0, "{status:#}");
}

#[test]
fn blocked_worker_waits_in_the_inbox_until_it_is_answered() {
    let herd = Herd::start();
    herd.heelr(&["up", "--space", SPACE]);

    let worker = herd.start_run(
        "ask",
        &json!([
            { "status": { "state": "blocked", "kind": "question", "msg": "Which file?" } },
            "wait_for_message",
            { "say": "Thanks." },
        ]),
    );
    let blocked = herd.wait_for("the run waiting on the engineer", |status| {
        inbox_of(status, "ask") == ["needs-you"]
    });
    // `hc` refuses to type into a blocked terminal unless it's told the text is the answer.
    herd.hc(&["send", "--force", &worker, "the first one"]);
    // The inbox reads a live terminal's status, so it can say the turn ended before the
    // watcher has recorded it, and `heelr status` reads the terminals before the news, so
    // the news can arrive first. The wait is for both.
    let answered = herd.wait_for(
        "the news that the run ended its turn, and the worker idle",
        |status| {
            news_of(status, "ask")
                .last()
                .is_some_and(|kind| kind == "turn-ended")
                && with_role(status, "worker")
                    .first()
                    .is_some_and(|worker| worker["status"] == "idle")
        },
    );

    let item = &blocked["inbox"][0];
    assert_eq!(item["address"], worker.as_str(), "{item:#}");
    assert_eq!(item["role"], "worker", "{item:#}");
    assert_eq!(item["detail"], "question: Which file?", "{item:#}");
    assert_eq!(
        news_of(&answered, "ask"),
        ["needs-you", "working-again", "turn-ended"]
    );
    assert_eq!(inbox_of(&answered, "ask"), ["turn-ended"]);
}

#[test]
fn run_starts_with_no_name_when_another_terminal_holds_the_name_of_its_worker() {
    let herd = Herd::start();
    herd.heelr(&["up", "--space", SPACE]);
    let first = herd.start_run("named", &json!(["wait_for_message"]));
    let name = |address: &str| {
        let detail: Value = serde_json::from_str(&herd.hc(&["get", "--json", address])).unwrap();
        detail["name"].clone()
    };
    // Another space's run can have this run's name, and `hc` allows a name once.
    herd.hc(&[
        "run",
        "--bg",
        "--json",
        "--no-parent",
        "--name",
        "worker-twin",
        "--",
        "sleep",
        "60",
    ]);

    let second = herd.start_run("twin", &json!(["wait_for_message"]));

    assert_eq!(name(&first), "worker-named");
    assert_eq!(name(&second), Value::Null);
}

#[test]
fn run_done_labels_the_terminal_of_a_worker_that_had_already_ended() {
    let herd = Herd::start();
    herd.heelr(&["up", "--space", SPACE]);
    let worker = herd.start_run("ended", &json!([]));
    herd.wait_for("the news that the worker ended its turn", |status| {
        news_of(status, "ended") == ["turn-ended"]
    });
    // The worker's terminal ends before `heelr run done`, as on 2026-12-09.
    herd.hc(&["kill", &worker]);
    let failed = herd.wait_for("the news that the worker ended", |status| {
        news_of(status, "ended")
            .last()
            .is_some_and(|kind| kind == "failed")
    });
    let drover = with_role(&failed, "drover")[0]["address"]
        .as_str()
        .unwrap()
        .to_string();

    let done = herd.as_terminal(
        &drover,
        &herd.repository(),
        HEELR,
        &["run", "done", "ended"],
    );

    assert!(done.status.success(), "{done:?}");
    let detail: Value = serde_json::from_str(&herd.hc(&["get", "--json", &worker])).unwrap();
    assert_eq!(detail["state"], "finished", "{detail:#}");
    assert!(
        detail["labels"]["heelr.done"].as_str().is_some(),
        "{detail:#}"
    );
}

#[test]
fn run_whose_worker_reports_an_error_is_news_and_waits_in_the_inbox_as_failed() {
    let herd = Herd::start();
    herd.heelr(&["up", "--space", SPACE]);

    herd.start_run("broken", &json!([{ "run": ["git", "not-a-git-command"] }]));
    // `heelr status` reads the terminals before the news log, so the worker can report its
    // error between the two. The inbox is asserted on a status that read both after it.
    let status = herd.wait_for(
        "the news that the run failed, and the worker's error",
        |status| {
            news_of(status, "broken") == ["failed"]
                && with_role(status, "worker")
                    .first()
                    .is_some_and(|worker| worker["status"] == "error")
        },
    );

    assert_eq!(inbox_of(&status, "broken"), ["failed"], "{status:#}");
    assert_eq!(with_role(&status, "worker")[0]["status"], "error");
}

#[test]
fn new_drover_keeps_the_runs_of_the_one_that_ended_and_is_told_of_them() {
    let herd = Herd::start();
    let first = herd.json(&["up"]);
    let worker = herd.start_run("steady", &json!(["wait_for_message"]));
    herd.wait_for("the worker ending its turn", |status| {
        news_of(status, "steady") == ["turn-ended"]
    });
    let old = first["address"].as_str().unwrap();

    herd.hc(&["kill", old]);
    herd.wait_for("the drover ending", |status| {
        with_role(status, "drover").is_empty()
    });
    let second = herd.json(&["up"]);
    let new = second["address"].as_str().unwrap();
    let status = herd.wait_for("the new drover taking its task", |status| {
        with_role(status, "drover")
            .first()
            .is_some_and(|drover| drover["status"] == "idle")
    });
    let screen = herd.hc(&["read", new]);

    assert_ne!(new, old);
    assert_eq!(second["watcher"], first["watcher"]);
    assert_eq!(second["watcher_started"], false);
    let workers = with_role(&status, "worker");
    assert_eq!(workers.len(), 1, "{status:#}");
    assert_eq!(workers[0]["address"], worker.as_str());
    assert_eq!(workers[0]["run"], "steady");
    let told = format!("its runs are live: `steady` in terminal {worker}.");
    assert!(screen.contains(&told), "{screen}");
}

#[test]
fn demo_with_real_agents_runs_in_its_own_space_and_ends_there() {
    // The herd starts a fake agent from the real agents' templates, which is all a demo
    // needs to start.
    let herd = Herd::start();

    let started: Value = serde_json::from_str(&herd.heelr(&["demo", "--json"])).unwrap();
    let refused = herd.output(HEELR, &["demo", "--fake"]);
    let ended: Value = serde_json::from_str(&herd.heelr(&["demo", "end", "--json"])).unwrap();

    assert_eq!(started["space"], DEMO_SPACE);
    assert_eq!(started["fake"], false);
    let refusal = String::from_utf8_lossy(&refused.stderr);
    assert!(
        refusal.contains("a demo already runs in space heelr-demo"),
        "{refused:?}"
    );
    assert_eq!(ended["space"], DEMO_SPACE);
    assert!(!herd.state().join("demo").exists());
}

#[test]
fn demo_makes_its_own_repository_when_git_is_pointed_at_another() {
    let herd = Herd::start();
    let other = herd.home.path().join("other.git");
    let init = herd.output(
        "git",
        &["init", "--quiet", "--bare", other.to_str().unwrap()],
    );
    assert!(init.status.success(), "{init:?}");

    let demo = herd
        .command(HEELR)
        .env("GIT_DIR", &other)
        .args(["demo", "--fake"])
        .output()
        .unwrap();
    let repo = herd.state().join("demo/heelr-demo-fake");
    let subject = herd.printed("git", &["-C", repo.to_str().unwrap(), "log", "--format=%s"]);
    let in_other = herd.output(
        "git",
        &[
            "--git-dir",
            other.to_str().unwrap(),
            "rev-parse",
            "--verify",
            "HEAD",
        ],
    );

    assert!(demo.status.success(), "{demo:?}");
    assert_eq!(subject, "chore: start the demo\n");
    assert!(!in_other.status.success(), "{in_other:?}");
}

#[test]
fn status_shows_the_days_of_news_that_the_flag_or_the_engineers_settings_say() {
    let herd = Herd::start();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis();
    let three_days_ago = u64::try_from(now).unwrap() - 3 * 24 * 60 * 60 * 1000;
    let space = herd.state().join("spaces").join(SPACE);
    fs::create_dir_all(&space).unwrap();
    let news = json!({ "at": three_days_ago, "kind": "approved", "run": "old", "address": "t9", "detail": null });
    fs::write(space.join("news.jsonl"), format!("{news}\n")).unwrap();
    // The change to `news.days` is news too, and only the run's news is counted.
    let shown = |status: &Value| {
        let news = status["news"].as_array().unwrap();
        news.iter().filter(|news| news["kind"] != "setting").count()
    };

    let by_default = herd.status();
    herd.heelr(&["settings", "set", "news.days", "2"]);
    let by_settings = herd.status();
    let by_flag = herd.json(&["status", "--news-days", "4"]);
    fs::write(
        herd.config().join("settings.json"),
        r#"{"news": {"days": 0}}"#,
    )
    .unwrap();
    let refused = herd.output(HEELR, &["status", "--space", SPACE]);

    assert_eq!(shown(&by_default), 1, "{by_default:#}");
    assert_eq!(shown(&by_settings), 0, "{by_settings:#}");
    assert_eq!(
        by_settings["news"][0]["detail"],
        "`news.days` changed at the user level from not set to 2"
    );
    assert_eq!(shown(&by_flag), 1, "{by_flag:#}");
    assert!(!refused.status.success(), "{refused:?}");
    let said = String::from_utf8(refused.stderr).unwrap();
    assert!(
        said.contains("settings.json: `news.days` is 0, and it takes a whole number from 1 up"),
        "{said}"
    );
}

#[test]
fn settings_set_writes_the_engineers_file_and_unset_gives_the_default_back() {
    let herd = Herd::start();
    let value_of = |shown: &Value| shown["settings"][0]["value"].clone();

    let before: Value = serde_json::from_str(&herd.heelr(&["settings", "show", "--json"])).unwrap();
    let set: Value =
        serde_json::from_str(&herd.heelr(&["settings", "set", "news.days", "2", "--json"]))
            .unwrap();
    let written = fs::read_to_string(herd.config().join("settings.json")).unwrap();
    let text = herd.heelr(&["settings", "show"]);
    let unset: Value =
        serde_json::from_str(&herd.heelr(&["settings", "unset", "news.days", "--json"])).unwrap();
    let unknown = herd.output(HEELR, &["settings", "set", "news.weeks", "2"]);
    let zero = herd.output(HEELR, &["settings", "set", "news.days", "0"]);

    assert_eq!(before["settings"][0]["key"], "news.days");
    assert_eq!(
        (value_of(&before), value_of(&set), value_of(&unset)),
        (json!(7), json!(2), json!(7))
    );
    assert_eq!(set["settings"][0]["set"], true);
    assert_eq!(written, "{\n  \"news\": {\n    \"days\": 2\n  }\n}\n");
    assert!(
        text.contains("news.days           2    yours, and 7 without it"),
        "{text}"
    );
    assert!(!unknown.status.success(), "{unknown:?}");
    assert!(!zero.status.success(), "{zero:?}");
}

#[test]
fn settings_set_with_space_writes_and_records_the_spaces_own_level() {
    let herd = Herd::start();
    let space = herd.state().join("spaces").join(SPACE);

    let set: Value = serde_json::from_str(&herd.heelr(&[
        "settings",
        "set",
        "--space",
        SPACE,
        "review.rounds",
        "5",
        "--json",
    ]))
    .unwrap();
    let written = fs::read_to_string(space.join("settings.json")).unwrap();
    let unset = herd.heelr(&["settings", "unset", "--space", SPACE, "review.rounds"]);
    let log = fs::read_to_string(space.join("settings-changes.jsonl")).unwrap();

    assert_eq!(
        (&set["key"], &set["old"], &set["new"], &set["level"]),
        (
            &json!("review.rounds"),
            &json!(null),
            &json!(5),
            &json!("session")
        )
    );
    assert_eq!(written, "{\n  \"review\": {\n    \"rounds\": 5\n  }\n}\n");
    assert!(
        unset.starts_with(&format!(
            "`review.rounds` isn't set in space {SPACE} any more"
        )),
        "{unset}"
    );
    assert_eq!(log.lines().count(), 2, "{log}");
    assert!(!herd.config().join("settings.json").exists());
}

#[test]
fn settings_set_and_unset_with_space_take_a_space_named_with_its_machine() {
    let herd = Herd::start();
    let space = herd.state().join("spaces").join(SPACE);
    let named = format!("laptop/{SPACE}");

    let set = herd.heelr(&["settings", "set", "--space", &named, "review.rounds", "5"]);
    let written = fs::read_to_string(space.join("settings.json")).unwrap();
    let unset = herd.heelr(&["settings", "unset", "--space", &named, "review.rounds"]);

    assert!(
        set.starts_with(&format!("`review.rounds` is 5 in space {SPACE}, in ")),
        "{set}"
    );
    assert_eq!(written, "{\n  \"review\": {\n    \"rounds\": 5\n  }\n}\n");
    assert!(
        unset.starts_with(&format!(
            "`review.rounds` isn't set in space {SPACE} any more"
        )),
        "{unset}"
    );
}

#[test]
fn settings_set_with_space_prints_its_own_change_when_it_writes_a_broken_file_afresh() {
    let herd = Herd::start();
    let space = herd.state().join("spaces").join(SPACE);
    herd.heelr(&["settings", "set", "--space", SPACE, "news.days", "14"]);
    fs::write(space.join("settings.json"), r#"{"review": {"rounds": 0}}"#).unwrap();

    let set: Value = serde_json::from_str(&herd.heelr(&[
        "settings",
        "set",
        "--space",
        SPACE,
        "review.rounds",
        "6",
        "--json",
    ]))
    .unwrap();

    assert_eq!(
        (&set["key"], &set["old"], &set["new"]),
        (&json!("review.rounds"), &json!(null), &json!(6))
    );
}

#[test]
fn settings_set_turns_a_switch_on_and_refuses_a_count_for_it() {
    let herd = Herd::start();
    let auto = |shown: &Value| shown["settings"][4].clone();

    let before: Value = serde_json::from_str(&herd.heelr(&["settings", "show", "--json"])).unwrap();
    let on: Value =
        serde_json::from_str(&herd.heelr(&["settings", "set", "clean.auto", "on", "--json"]))
            .unwrap();
    let written = fs::read_to_string(herd.config().join("settings.json")).unwrap();
    let count = herd.output(HEELR, &["settings", "set", "clean.auto", "2"]);
    let word = herd.output(HEELR, &["settings", "set", "clean.auto", "yes"]);

    assert_eq!(auto(&before)["key"], "clean.auto");
    assert_eq!(
        (auto(&before)["value"].clone(), auto(&on)["value"].clone()),
        (json!(false), json!(true))
    );
    assert_eq!(written, "{\n  \"clean\": {\n    \"auto\": true\n  }\n}\n");
    assert!(!count.status.success(), "{count:?}");
    let said = String::from_utf8_lossy(&count.stderr);
    assert!(
        said.contains("`clean.auto` takes `true` or `false`"),
        "{said}"
    );
    assert!(!word.status.success(), "{word:?}");
}

#[test]
fn clean_removes_only_the_list_it_is_given_and_gives_the_new_list_when_that_changed() {
    let herd = Herd::start();
    // A space with no terminal has closed, and goes whole.
    herd.terminal(&[("herdr.space", SPACE)]);
    let briefs = herd.state().join("spaces/sp1/briefs");
    fs::create_dir_all(&briefs).unwrap();
    fs::write(briefs.join("old.md"), "# Old").unwrap();
    let token = |list: &Value| list["items"]["listed"].as_str().unwrap().to_string();

    let first = herd.json(&["clean"]);
    fs::write(briefs.join("later.md"), "# Later").unwrap();
    let refused = herd.json(&["clean", "--yes", "--listed", &token(&first)]);
    let kept = briefs.join("old.md").exists();
    let removed = herd.json(&["clean", "--yes", "--listed", &token(&refused)]);
    let alone = herd.output(HEELR, &["clean", "--space", "sp1", "--listed", "1-0-0"]);

    assert_eq!(first["items"]["runs"][0]["brief"]["path"], "briefs/old.md");
    assert_eq!(
        (&refused["removed"], &refused["changed"], &refused["runs"]),
        (&json!(false), &json!(true), &json!(["later", "old"]))
    );
    assert!(kept);
    assert_eq!(
        (&removed["removed"], &removed["changed"], &removed["items"]),
        (&json!(true), &json!(false), &Value::Null)
    );
    assert_eq!(fs::read_dir(&briefs).unwrap().count(), 0);
    assert!(!alone.status.success(), "{alone:?}");
}

#[test]
fn run_started_with_a_worktree_works_in_it_and_the_inbox_opens_its_review_there() {
    let herd = Herd::start();
    let work = herd.repository();
    let commit = herd.in_folder(
        &work,
        "git",
        &[
            "-c",
            "commit.gpgsign=false",
            "commit",
            "--quiet",
            "--allow-empty",
            "-m",
            "first",
        ],
    );
    assert!(commit.status.success(), "{commit:?}");
    herd.heelr(&["up", "--space", SPACE]);
    let brief = herd.scenario("apart", &json!(["wait_for_message"]));
    let start = [
        "run",
        "start",
        "apart",
        "--brief",
        &brief,
        "--worktree",
        "--space",
        SPACE,
        "--json",
    ];

    let started = herd.in_folder(&work, HEELR, &start);
    let status = herd.wait_for("the run ending its turn without delivering", |status| {
        inbox_of(status, "apart") == ["turn-ended"]
    });

    assert!(started.status.success(), "{started:?}");
    let started: Value = serde_json::from_slice(&started.stdout).unwrap();
    let worktree = fs::canonicalize(work.with_file_name("work-apart")).unwrap();
    let made = started["worktree"]["folder"].as_str().unwrap();
    assert_eq!(fs::canonicalize(made).unwrap(), worktree, "{started:#}");
    assert_eq!(started["worktree"]["branch"], "apart", "{started:#}");
    let address = started["address"].as_str().unwrap();
    let detail: Value = serde_json::from_str(&herd.hc(&["get", "--json", address])).unwrap();
    let cwd = detail["cwd"].as_str().unwrap();
    assert_eq!(fs::canonicalize(cwd).unwrap(), worktree, "{detail:#}");
    let item = status["inbox"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["run"] == "apart")
        .unwrap();
    let folder = item["folder"].as_str().unwrap();
    assert_eq!(fs::canonicalize(folder).unwrap(), worktree, "{item:#}");
}
