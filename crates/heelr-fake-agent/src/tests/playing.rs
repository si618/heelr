//! Playing a scenario: the steps, the turns, and what stops it.

use super::*;

/// Plays the scenario `steps` in a new folder, with `later` as the messages that
/// arrive after the one that names it.
fn play_steps(
    steps: &str,
    later: &[&str],
    failing: Option<&str>,
) -> (FakeWorld, tempfile::TempDir) {
    let folder = tempfile::tempdir().unwrap();
    let scenario = folder.path().join("scenario.json");
    fs::write(&scenario, format!(r#"{{"steps":{steps}}}"#)).unwrap();
    let mut world = FakeWorld {
        messages: [format!("Read your brief at {}.", scenario.display())]
            .into_iter()
            .chain(later.iter().map(ToString::to_string))
            .collect(),
        failing: failing.map(String::from),
        ..FakeWorld::default()
    };

    play(&mut world, folder.path());

    (world, folder)
}

#[test]
fn play_asks_for_bracketed_paste_and_reports_idle_before_any_message() {
    let mut world = FakeWorld::default();

    play(&mut world, Path::new("."));

    assert_eq!(world.printed[0], PASTE_ON);
    assert_eq!(world.states(), ["idle"]);
}

#[test]
fn play_sets_the_terminals_title_and_keeps_a_control_character_out_of_it() {
    let steps = r#"[{"title":"worker-alpha"},{"title":"a\u0007b\u001bc"}]"#;

    let (world, _folder) = play_steps(steps, &[], None);

    let titles: Vec<&String> = world
        .printed
        .iter()
        .filter(|text| text.starts_with("\x1b]2;"))
        .collect();
    assert_eq!(titles, ["\x1b]2;worker-alpha\x07", "\x1b]2;a b c\x07"]);
    assert_eq!(world.said(), [] as [&str; 0]);
}

#[test]
fn play_works_through_the_steps_and_ends_idle() {
    let steps = r#"[{"say":"one"},{"sleep_ms":7},{"run":["git","status"]},{"say":"two"}]"#;

    let (world, _folder) = play_steps(steps, &[], None);

    assert_eq!(world.states(), ["idle", "working", "idle"]);
    assert_eq!(world.said(), ["one", "two"]);
    assert_eq!(world.slept, [7]);
    assert_eq!(world.ran, [["git", "status"]]);
}

#[test]
fn play_runs_a_program_in_the_folder_it_started_in_or_the_one_a_step_names() {
    let steps = r#"[
            {"run":["git","status"]},
            {"run_in":{"folder":"beside","command":["git","log"]}}
        ]"#;

    let (world, folder) = play_steps(steps, &[], None);

    assert_eq!(world.ran, [["git", "status"], ["git", "log"]]);
    assert_eq!(
        world.ran_in,
        [folder.path().to_path_buf(), folder.path().join("beside")]
    );
}

#[test]
fn play_finishes_a_review_as_the_button_of_its_finish_list_does() {
    let finish = |button: &str| {
        let folder = tempfile::tempdir().unwrap();
        let scenario = folder.path().join("scenario.json");
        fs::write(&scenario, r#"{"steps":[{"finish_review":"beside"}]}"#).unwrap();
        let mut world = FakeWorld {
            messages: [format!("Read your brief at {}.", scenario.display())].into(),
            prints: format!(r#"{{"stamp":"ab12","button":{button}}}"#),
            ..FakeWorld::default()
        };
        play(&mut world, folder.path());
        assert_eq!(world.ran_in[0], folder.path().join("beside"));
        world.ran
    };
    let reads = ["heelr", "review", "finish", "--json"].map(String::from);
    let then = |does: &str| ["heelr", "review", does, "--seen", "ab12"].map(String::from);

    let sent = finish(r#"{"approves":false}"#);
    let approved = finish(r#"{"approves":true}"#);
    let neither = finish("null");

    assert_eq!(sent, [reads.to_vec(), then("send").to_vec()]);
    assert_eq!(approved, [reads.to_vec(), then("approve").to_vec()]);
    assert_eq!(neither, [reads.to_vec()]);
}

#[test]
fn play_writes_and_appends_in_the_folder_it_started_in() {
    let steps = r#"[
            {"write":{"path":"a.txt","text":"old"}},
            {"write":{"path":"a.txt","text":"one\n"}},
            {"append":{"path":"a.txt","text":"two\n"}},
            {"append":{"path":"b.txt","text":"new\n"}}
        ]"#;

    let (_world, folder) = play_steps(steps, &[], None);

    assert_eq!(
        fs::read_to_string(folder.path().join("a.txt")).unwrap(),
        "one\ntwo\n"
    );
    assert_eq!(
        fs::read_to_string(folder.path().join("b.txt")).unwrap(),
        "new\n"
    );
}

#[test]
fn play_ends_its_turn_to_wait_for_a_message_and_works_again_when_one_comes() {
    let steps = r#"[{"say":"before"},"wait_for_message",{"say":"after"}]"#;

    let (world, _folder) = play_steps(steps, &["run `alpha` is ready"], None);

    assert_eq!(
        world.states(),
        ["idle", "working", "idle", "working", "idle"]
    );
    assert_eq!(world.said(), ["before", "after"]);
}

#[test]
fn play_stays_blocked_while_it_waits_for_the_answer_to_its_question() {
    let steps =
        r#"[{"status":{"state":"blocked","kind":"question","msg":"Why?"}},"wait_for_message"]"#;

    let (world, _folder) = play_steps(steps, &["because"], None);

    assert_eq!(
        world.states(),
        [
            "idle",
            "working",
            "blocked:kind=question:msg=V2h5Pw==",
            "working",
            "idle"
        ]
    );
}

#[test]
fn play_ends_its_turn_on_the_status_its_last_step_reported() {
    let steps = r#"[{"status":{"state":"blocked","kind":"question"}}]"#;

    let (world, _folder) = play_steps(steps, &[], None);

    assert_eq!(world.states(), ["idle", "working", "blocked:kind=question"]);
}

#[test]
fn play_stops_the_scenario_at_a_status_hc_cannot_read() {
    let statuses = [
        r#"{"state":"thinking"}"#,
        r#"{"state":"blocked","kind":"doubt"}"#,
        r#"{"state":"working","progress":150}"#,
    ];

    let said = statuses.map(|status| {
        let steps = format!(r#"[{{"status":{status}}},{{"say":"never"}}]"#);
        let (world, _folder) = play_steps(&steps, &[], None);
        assert_eq!(world.states().len(), 3, "{:?}", world.states());
        world.said().join("\n")
    });

    assert_eq!(
        said,
        [
            "the scenario stopped: `thinking` isn't a state hc reads: use idle, working, done, blocked, error",
            "the scenario stopped: `doubt` isn't a kind hc reads: use permission, question, auth",
            "the scenario stopped: progress is 0 to 100, not 150",
        ]
    );
}

#[test]
fn play_waits_for_every_text_in_any_order_and_passes_over_other_messages() {
    let steps = r#"[{"wait_for_all":["`alpha` is ready","`beta` is ready"]},{"say":"both"}]"#;
    let later = [
        "run `beta` is ready in terminal t3",
        "run `alpha` failed in terminal t2",
        "run `alpha` is ready in terminal t2",
    ];

    let (world, _folder) = play_steps(steps, &later, None);

    assert_eq!(
        world.said(),
        [
            "still waiting for: `alpha` is ready",
            "still waiting for: `alpha` is ready",
            "both"
        ]
    );
    assert_eq!(
        world.states(),
        [
            "idle", "working", "idle", "working", "idle", "working", "idle", "working", "idle"
        ]
    );
}

#[test]
fn play_does_not_finish_while_a_text_it_waits_for_has_not_arrived() {
    let steps = r#"[{"wait_for_all":["`alpha` is ready","`beta` is ready"]},{"say":"both"}]"#;
    let later = ["run `alpha` failed", "run `beta` is ready"];

    let (world, _folder) = play_steps(steps, &later, None);

    assert!(!world.said().contains(&"both"), "{:?}", world.said());
}

#[test]
fn play_takes_one_message_that_holds_every_text_it_waits_for() {
    let steps = r#"[{"wait_for_all":["alpha","beta"]},{"say":"both"}]"#;

    let (world, _folder) = play_steps(steps, &["alpha and beta are ready"], None);

    assert_eq!(world.said(), ["both"]);
}

#[test]
fn play_stops_where_the_input_ends_while_it_waits() {
    let steps = r#"["wait_for_message",{"say":"never"}]"#;

    let (world, _folder) = play_steps(steps, &[], None);

    assert_eq!(world.states(), ["idle", "working", "idle"]);
    assert!(world.said().is_empty());
}

#[test]
fn play_reports_an_error_and_stops_the_scenario_when_a_program_fails() {
    let steps = r#"[{"run":["heelr","run","deliver"]},{"say":"never"}]"#;

    let (world, _folder) = play_steps(steps, &[], Some("heelr"));

    assert_eq!(
        world.states(),
        [
            "idle",
            "working",
            // cspell:disable-next-line
            "error:msg=YGhlZWxyIHJ1biBkZWxpdmVyYCBmYWlsZWQ="
        ]
    );
    assert_eq!(
        world.said(),
        ["the scenario stopped: `heelr run deliver` failed"]
    );
}

#[test]
fn play_makes_the_folders_a_file_it_writes_is_in() {
    let steps = r#"[{"write":{"path":"briefs/today/a.txt","text":"one"}}]"#;

    let (world, folder) = play_steps(steps, &[], None);

    let written = folder.path().join("briefs").join("today").join("a.txt");
    assert_eq!(fs::read_to_string(written).unwrap(), "one");
    assert_eq!(world.states(), ["idle", "working", "idle"]);
}

#[test]
fn play_reports_an_error_when_a_file_cannot_be_written() {
    let steps = r#"[{"write":{"path":".","text":"one"}},{"say":"never"}]"#;

    let (world, _folder) = play_steps(steps, &[], None);

    let states = world.states();
    assert_eq!(states.len(), 3);
    assert!(states[2].starts_with("error:msg="), "{states:?}");
    assert_eq!(world.said().len(), 1);
}

#[test]
fn play_says_so_and_stays_idle_when_a_message_names_no_scenario() {
    let mut world = FakeWorld {
        messages: VecDeque::from(["hello".to_string()]),
        ..FakeWorld::default()
    };

    play(&mut world, Path::new("."));

    assert_eq!(world.states(), ["idle"]);
    assert_eq!(
        world.said(),
        ["that message names no scenario, so there's nothing to do"]
    );
}

#[test]
fn play_takes_a_scenario_from_a_later_message_after_one_that_names_none() {
    let steps = r#"[{"say":"played"}]"#;
    let (_played, folder) = play_steps(steps, &[], None);
    let named = format!("Read {}.", folder.path().join("scenario.json").display());
    let mut world = FakeWorld {
        messages: VecDeque::from(["hello".to_string(), named]),
        ..FakeWorld::default()
    };

    play(&mut world, folder.path());

    assert_eq!(world.said()[1], "played");
    assert_eq!(world.states(), ["idle", "working", "idle"]);
}

#[test]
fn play_stays_blocked_on_its_question_after_the_line_that_resumes_a_paused_space() {
    let steps = r#"[{"status":{"state":"blocked","kind":"question"}},"wait_for_message"]"#;
    let resumed = "The engineer resumed this space with `heelr resume`. Carry on.";

    let (waiting, _folder) = play_steps(steps, &[resumed], None);
    let (answered, _folder) = play_steps(steps, &[resumed, "because"], None);

    let blocked = ["idle", "working", "blocked:kind=question"];
    assert_eq!(waiting.states(), blocked);
    assert_eq!(answered.states()[..3], blocked);
    assert_eq!(answered.states()[3..], ["working", "idle"]);
}

#[test]
fn play_waits_on_after_the_line_that_resumes_a_paused_space() {
    let steps = r#"[{"wait_for_message":null},{"run":["heelr","review","reply","F1"]}]"#;
    // The stop key that `heelr pause` pressed is still in the input before the line.
    let resumed = "\x1bThe engineer resumed this space with `heelr resume`. Carry on.";

    let (waiting, _folder) = play_steps(steps, &[resumed], None);
    let (went_on, _folder) = play_steps(steps, &[resumed, "fix F1"], None);

    assert_eq!(waiting.ran, [] as [&[&str]; 0]);
    // `heelr resume` watches for the turn that the line starts.
    assert_eq!(
        waiting.states(),
        ["idle", "working", "idle", "working", "idle"]
    );
    assert_eq!(went_on.ran, [["heelr", "review", "reply", "F1"]]);
}
