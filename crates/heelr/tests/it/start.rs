//! `heelr start` as the command of a template, in a terminal of a real `hc` core. The `claude`
//! it runs is `heelr-fake-agent` under that name, or isn't there, so no test starts a real agent.

use std::env;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::common::{HEELR, Herd, PATIENCE, SPACE, with_role};

/// Installs the worker's template with the command line `command`.
fn install(herd: &Herd, command: &str) {
    let template = format!("---\ncommand: {command}\n---\n\nYou're a worker.\n");
    let folder = herd.home.path().join("config/herdr-core/templates");
    fs::write(folder.join("heelr-worker.md"), template).unwrap();
}

/// Writes `text` to `file`, in a folder it makes.
fn write(file: &Path, text: &str) {
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, text).unwrap();
}

/// Gives the herd's space a playbook that names `skills`.
fn give_playbook(herd: &Herd, skills: &str) {
    let file = herd.state().join("spaces").join(SPACE).join("playbook.md");
    write(&file, &format!("---\nskills: {skills}\n---\n"));
}

/// A folder in the herd's own that holds only `claude`, which is the fake agent.
fn folder_with_claude(herd: &Herd) -> PathBuf {
    let bin = herd.home.path().join("bin");
    fs::create_dir(&bin).unwrap();
    let fake = Path::new(HEELR).parent().unwrap().join("heelr-fake-agent");
    symlink(fake, bin.join("claude")).unwrap();
    bin
}

/// The `hc` the tests run, by its path.
fn hc() -> PathBuf {
    env::split_paths(&env::var_os("PATH").unwrap())
        .map(|folder| folder.join("hc"))
        .find(|hc| hc.is_file())
        .unwrap()
}

fn terminal(herd: &Herd, address: &str) -> Value {
    serde_json::from_str(&herd.hc(&["get", address, "--json"])).unwrap()
}

/// Waits until `reached` says the terminal `address` is in the state `what` describes.
fn wait_for(herd: &Herd, address: &str, what: &str, reached: impl Fn(&Value) -> bool) -> Value {
    let start = Instant::now();
    loop {
        let detail = terminal(herd, address);
        if reached(&detail) {
            return detail;
        }
        assert!(
            start.elapsed() < PATIENCE,
            "{what} didn't happen: {detail:#}"
        );
        thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn heelr_start_gives_its_terminal_to_the_agent_which_gets_its_task_and_reports_its_status() {
    let herd = Herd::start();
    let bin = folder_with_claude(&herd);
    // The form `just install-templates` writes.
    install(
        &herd,
        &format!(
            "export PATH='{}':\"$PATH\"; exec heelr start",
            bin.display()
        ),
    );

    let address = herd.start_run("fix-anchors", &json!([{ "say": "played its scenario" }]));

    let detail = wait_for(&herd, &address, "the agent in the foreground", |detail| {
        detail["foreground"]["name"] == "claude" && detail["turn"] == 1
    });
    let sessions = fs::read_to_string(herd.state().join("spaces/sp1/sessions.jsonl")).unwrap();
    let session: Value = serde_json::from_str(sessions.trim()).unwrap();
    let argv: Vec<&str> = detail["foreground"]["argv"]
        .as_array()
        .unwrap()
        .iter()
        .map(|word| word.as_str().unwrap())
        .collect();
    assert_eq!(
        argv[..6],
        [
            "claude",
            "--session-id",
            session["session"].as_str().unwrap(),
            "-n",
            "fix-anchors",
            "--disallowedTools"
        ]
    );
    // The herd's config folder is a temporary one, which the rules name too.
    let settings: Value = serde_json::from_str(argv[argv.len() - 1]).unwrap();
    let denied = format!("Edit(/{}/agents/**)", herd.config().display());
    assert_eq!(argv[argv.len() - 2], "--settings", "{argv:?}");
    assert!(
        settings["permissions"]["deny"]
            .as_array()
            .unwrap()
            .contains(&json!(denied)),
        "{settings:#}"
    );
    // `exec` keeps the process `hc` started, so what `hc` signals and waits for is the agent.
    assert_eq!(detail["foreground"]["pid"], detail["pid"]);
    assert_eq!(detail["labels"]["heelr.agent"], "claude-code");
    assert_eq!(session["agent"], "claude-code");
    assert!(herd.hc(&["read", &address]).contains("played its scenario"));
}

#[test]
fn a_worker_runs_on_the_model_the_engineer_set_and_status_shows_it() {
    let herd = Herd::start();
    let bin = folder_with_claude(&herd);
    install(
        &herd,
        &format!(
            "export PATH='{}':\"$PATH\"; exec heelr start",
            bin.display()
        ),
    );
    herd.heelr(&["settings", "set", "models.worker", "sonnet"]);

    let address = herd.start_run("fix-anchors", &json!([{ "say": "played its scenario" }]));

    let detail = wait_for(&herd, &address, "the agent in the foreground", |detail| {
        detail["foreground"]["name"] == "claude" && detail["turn"] == 1
    });
    let argv = detail["foreground"]["argv"].as_array().unwrap();
    assert_eq!(argv[5..7], [json!("--model"), json!("sonnet")]);
    assert_eq!(detail["labels"]["heelr.model"], "sonnet");
    let text = herd.heelr(&["status", "--space", SPACE]);
    assert!(text.contains("worker on sonnet fix-anchors"), "{text}");
}

#[test]
fn heelr_start_says_in_its_terminal_that_the_agent_was_not_found_and_ends() {
    let herd = Herd::start();
    let bin = herd.home.path().join("bin");
    fs::create_dir(&bin).unwrap();
    symlink(HEELR, bin.join("heelr")).unwrap();
    install(
        &herd,
        &format!(
            "export PATH='{}' HEELR_HC='{}'; exec heelr start",
            bin.display(),
            hc().display()
        ),
    );
    // The worker starts in the herd's own folder, so it can load the playbook's skill.
    let skills = herd.home.path().join(".claude/skills");
    write(&skills.join("plan/SKILL.md"), "A skill.\n");
    give_playbook(&herd, "plan");
    let brief = herd.scenario("fix-anchors", &json!([]));

    let started = herd.json(&["run", "start", "fix-anchors", "--brief", &brief]);

    let address = started["address"].as_str().unwrap();
    let detail = terminal(&herd, address);
    let screen = herd.hc(&["read", address, "--lines", "50"]);
    assert_eq!(started["task_sent"], false, "{started:#}");
    assert_eq!(started["reason"], "it exited before it was ready");
    assert_eq!(detail["exit_code"], 1, "{detail:#}");
    // The terminal has ended, so a command that sends to it would fail.
    let warning = started["skills_warning"].as_str().expect("a warning");
    assert!(!warning.contains("hc send"), "{warning}");
    assert!(screen.contains("couldn't start `claude`"), "{screen}");
    assert!(screen.contains("No such file or directory"), "{screen}");
    assert_eq!(with_role(&herd.status(), "worker").len(), 0);
}

#[test]
fn run_start_takes_a_brief_from_a_heredoc_and_keeps_one_it_refuses() {
    let herd = Herd::start();
    let brief = "# It's `$HOME` \\ \"café\"\n\n```json\n{\"steps\":[\"wait_for_message\"]}\n```\n";
    let start = |text: &str| {
        let script = format!(
            "'{HEELR}' run start fix-anchors --brief - --space {SPACE} --json <<'HEELR_BRIEF_END'\n{text}HEELR_BRIEF_END\n"
        );
        herd.output("sh", &["-c", &script])
    };

    let started = start(brief);
    let refused = start("Another brief.\n");

    assert!(started.status.success(), "{started:?}");
    let started: Value = serde_json::from_slice(&started.stdout).unwrap();
    let copy = started["brief"].as_str().unwrap();
    assert_eq!(fs::read_to_string(copy).unwrap(), brief);
    assert!(!refused.status.success(), "{refused:?}");
    let said = String::from_utf8(refused.stderr).unwrap();
    let (_, kept) = said.split_once("kept its brief: ").expect(&said);
    let kept = kept.lines().next().unwrap();
    assert_eq!(fs::read_to_string(kept).unwrap(), "Another brief.\n");
}

#[test]
fn run_start_warns_of_the_skills_in_the_runs_own_worktree_that_its_brief_leaves_out() {
    let herd = Herd::start();
    let bin = folder_with_claude(&herd);
    let path = format!("PATH='{}':\"$PATH\"", bin.display());
    install(&herd, &format!("export {path}; exec heelr start"));
    let work = herd.repository();
    let skills = work.join(".claude/skills");
    write(&skills.join("tdd/SKILL.md"), "A skill.\n");
    for args in [
        &["add", "."][..],
        &["-c", "commit.gpgsign=false", "commit", "-qm", "first"],
    ] {
        let git = herd.in_folder(&work, "git", args);
        assert!(git.status.success(), "{git:?}");
    }
    // It isn't committed, so the run's worktree doesn't have it.
    write(&skills.join("plan/SKILL.md"), "A skill.\n");
    give_playbook(&herd, "plan, tdd");
    let brief = herd.scenario("apart", &json!([]));

    let output = herd
        .command(HEELR)
        .current_dir(&work)
        .env("CLAUDE_CONFIG_DIR", herd.home.path().join("claude"))
        .args(["run", "start", "apart", "--brief", &brief, "--worktree"])
        .args(["--space", SPACE, "--json"])
        .output()
        .unwrap();

    assert!(output.status.success(), "{output:?}");
    let started: Value = serde_json::from_slice(&output.stdout).unwrap();
    let warning = started["skills_warning"].as_str().expect("a warning");
    assert!(warning.contains("can load `tdd`."), "{warning}");
}
