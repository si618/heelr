//! Reading a scenario, and finding the one a message names.

use super::*;

#[test]
fn a_scenario_reads_every_kind_of_step() {
    let json = r#"{"steps":[
            {"say":"hello"},
            {"status":{"state":"blocked","kind":"question","msg":"Which?","progress":5}},
            {"sleep_ms":20},
            {"write":{"path":"a.txt","text":"one"}},
            {"append":{"path":"a.txt","text":"two"}},
            {"run":["git","status"]},
            {"run_in":{"folder":"../alpha","command":["git","status"]}},
            "wait_for_message",
            {"wait_for_all":["alpha is ready","beta is ready"]}
        ]}"#;

    let scenario: Scenario = serde_json::from_str(json).unwrap();

    let file = |text: &str| FileText {
        path: PathBuf::from("a.txt"),
        text: text.to_string(),
    };
    assert_eq!(
        scenario.steps,
        [
            Step::Say("hello".to_string()),
            Step::Status(Status {
                state: "blocked".to_string(),
                msg: Some("Which?".to_string()),
                progress: Some(5),
                kind: Some("question".to_string()),
            }),
            Step::SleepMs(20),
            Step::Write(file("one")),
            Step::Append(file("two")),
            Step::Run(vec!["git".to_string(), "status".to_string()]),
            Step::RunIn(RunIn {
                folder: PathBuf::from("../alpha"),
                command: vec!["git".to_string(), "status".to_string()],
            }),
            Step::WaitForMessage,
            Step::WaitForAll(vec![
                "alpha is ready".to_string(),
                "beta is ready".to_string()
            ]),
        ]
    );
}

#[test]
fn a_scenario_refuses_a_step_it_does_not_know() {
    let json = r#"{"steps":[{"dance":"badly"}]}"#;

    let result = serde_json::from_str::<Scenario>(json);

    assert!(result.is_err());
}

#[test]
fn scenario_in_finds_the_file_a_message_names_inside_its_punctuation() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("brief.md");
    fs::write(&path, r#"{"steps":[{"say":"found"}]}"#).unwrap();
    let messages = [
        format!("Read your brief at {} before you start.", path.display()),
        format!("Its route is in {}.", path.display()),
        format!("<hc from=\"t1\">Its route is in `{}`</hc>", path.display()),
    ];

    let found = messages.map(|message| scenario_in(&message, Path::new(".")));

    let scenario = Some(Scenario {
        steps: vec![Step::Say("found".to_string())],
    });
    assert_eq!(found, [scenario.clone(), scenario.clone(), scenario]);
}

#[test]
fn scenario_in_passes_a_file_that_holds_no_scenario() {
    let folder = tempfile::tempdir().unwrap();
    let brief = folder.path().join("brief.md");
    let scenario = folder.path().join("scenario.json");
    fs::write(&brief, "Do the thing.").unwrap();
    fs::write(&scenario, r#"{"steps":[]}"#).unwrap();
    let message = format!("Read {} and then {}.", brief.display(), scenario.display());

    let found = scenario_in(&message, Path::new("."));

    assert_eq!(found, Some(Scenario { steps: Vec::new() }));
}

#[test]
fn scenario_in_reads_the_scenario_in_a_markdown_briefs_fenced_json_block() {
    let folder = tempfile::tempdir().unwrap();
    let brief = folder.path().join("brief.md");
    let text = "# Brief\n\nPlay this.\n\n```sh\n{\"steps\":[{\"say\":\"shell\"}]}\n```\n\n```json\n{\n  \"steps\": [\n    {\"say\": \"found\"}\n  ]\n}\n```\n\n```json\n{\"steps\":[]}\n```\n";
    fs::write(&brief, text).unwrap();

    let found = scenario_in(&format!("Read {}.", brief.display()), Path::new("."));

    assert_eq!(
        found,
        Some(Scenario {
            steps: vec![Step::Say("found".to_string())],
        })
    );
}

#[test]
fn scenario_in_passes_a_markdown_file_whose_json_block_is_never_closed() {
    let folder = tempfile::tempdir().unwrap();
    let brief = folder.path().join("brief.md");
    fs::write(&brief, "```json\n{\"steps\":[]}\n").unwrap();

    let found = scenario_in(&format!("Read {}.", brief.display()), Path::new("."));

    assert_eq!(found, None);
}

#[test]
fn scenario_in_reads_the_json_file_a_brief_names() {
    let folder = tempfile::tempdir().unwrap();
    let brief = folder.path().join("brief.md");
    let script = folder.path().join("my script.json");
    fs::write(&script, r#"{"steps":[{"say":"found"}]}"#).unwrap();
    let text = format!("# Brief\n\nDo it.\n\nThe script: `{}`\n", script.display());
    fs::write(&brief, text).unwrap();

    let found = scenario_in(&format!("Read {}.", brief.display()), Path::new("."));

    assert_eq!(
        found,
        Some(Scenario {
            steps: vec![Step::Say("found".to_string())],
        })
    );
}

#[test]
fn scenario_in_passes_a_brief_that_names_another_agents_brief() {
    let folder = tempfile::tempdir().unwrap();
    let (reviewers, workers) = (folder.path().join("r.md"), folder.path().join("w.md"));
    fs::write(&workers, r#"{"steps":[{"say":"the worker's"}]}"#).unwrap();
    fs::write(&reviewers, format!("Its brief is {}.", workers.display())).unwrap();

    let found = scenario_in(&format!("Read {}.", reviewers.display()), Path::new("."));

    assert_eq!(found, None);
}

#[test]
fn scenario_in_finds_nothing_in_a_message_that_names_no_scenario() {
    let message = "run `heelr news read`";

    let found = scenario_in(message, Path::new("."));

    assert_eq!(found, None);
}

#[test]
fn scenario_in_finds_a_path_that_holds_spaces() {
    let folder = tempfile::tempdir().unwrap();
    let spaced = folder
        .path()
        .join("Application Support")
        .join("my route.md");
    fs::create_dir_all(spaced.parent().unwrap()).unwrap();
    fs::write(&spaced, r#"{"steps":[]}"#).unwrap();
    let message = format!("Your space is `sp1`. Its route is in {}.", spaced.display());

    let found = scenario_in(&message, Path::new("."));

    assert_eq!(found, Some(Scenario { steps: Vec::new() }));
}

#[test]
fn scenario_in_reads_a_relative_path_in_the_folder_it_started_in() {
    let folder = tempfile::tempdir().unwrap();
    let base = folder.path().join("repo");
    fs::create_dir_all(&base).unwrap();
    fs::write(base.join("here.json"), r#"{"steps":[{"say":"here"}]}"#).unwrap();
    fs::write(
        folder.path().join("above.json"),
        r#"{"steps":[{"say":"above"}]}"#,
    )
    .unwrap();
    let messages = ["Play ./here.json now.", "Play `../above.json`."];

    let found = messages.map(|message| scenario_in(message, &base));

    let said = |line: &str| {
        Some(Scenario {
            steps: vec![Step::Say(line.to_string())],
        })
    };
    assert_eq!(found, [said("here"), said("above")]);
}

#[test]
fn scenario_in_tries_only_a_word_that_starts_a_path() {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join("brief"), r#"{"steps":[]}"#).unwrap();
    let message = "Read your brief before you start.";

    let found = scenario_in(message, folder.path());

    assert_eq!(found, None);
}

#[test]
fn scenario_in_passes_a_file_too_large_to_be_a_scenario() {
    let folder = tempfile::tempdir().unwrap();
    let large = folder.path().join("large.json");
    let padding = " ".repeat(1024 * 1024);
    fs::write(&large, format!(r#"{{"steps":[]}}{padding}"#)).unwrap();
    let message = format!("Read {}.", large.display());

    let found = scenario_in(&message, Path::new("."));

    assert_eq!(found, None);
}
