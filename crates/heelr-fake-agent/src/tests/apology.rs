//! Answering the engineer: a question, and the fixes a submitted round asks for.

use super::*;

const ASK: &str = "The engineer asks a question about round 1 of your work. Run `heelr review read --ask C3` in /work/alpha, and answer it.";
const SUBMITTED: &str = "The engineer reviewed round 2 of your work and left comments. Run `heelr review read --submission S2` in /work/alpha, and follow it.";

fn words(argv: &[&str]) -> Vec<String> {
    argv.iter().map(ToString::to_string).collect()
}

fn apology(id: &str) -> Vec<String> {
    words(&[
        "heelr",
        "review",
        "reply",
        id,
        "--answered",
        "--note",
        APOLOGY,
    ])
}

#[test]
fn asked_in_reads_the_id_a_message_names() {
    let read = [
        asked_in(ASK),
        asked_in(SUBMITTED),
        asked_in("Run `heelr review read --round 2` in /work/alpha."),
        asked_in("Run `heelr review read --ask `"),
    ];

    assert_eq!(
        read,
        [
            Some(Asked::Question("C3".to_string())),
            Some(Asked::Submission("S2".to_string())),
            None,
            None
        ]
    );
}

#[test]
fn play_answers_a_question_with_an_apology_after_a_delay() {
    let mut world = FakeWorld {
        messages: [ASK.to_string()].into(),
        ..FakeWorld::default()
    };

    play(&mut world, Path::new("/work/alpha"));

    assert_eq!(world.slept, [APOLOGY_MS]);
    assert_eq!(world.ran, [apology("C3")]);
    assert_eq!(world.ran_in, [PathBuf::from("/work/alpha")]);
    assert_eq!(world.states(), ["idle", "working", "idle"]);
    assert!(APOLOGY.starts_with("Sorry, I'm a fake agent"), "{APOLOGY}");
}

#[test]
fn play_answers_each_fix_a_submission_asks_for() {
    let mut world = FakeWorld {
        messages: [SUBMITTED.to_string()].into(),
        prints: r#"{"schema":1,"submission":"S2","fixes":["C4","F5"],"text":"..."}"#.to_string(),
        ..FakeWorld::default()
    };

    play(&mut world, Path::new("."));

    let read = words(&["heelr", "review", "read", "--submission", "S2", "--json"]);
    assert_eq!(world.ran, [read, apology("C4"), apology("F5")]);
    assert_eq!(world.slept, [APOLOGY_MS]);
}

/// Plays `steps` with `messages` to wait for, where the submission asks for `fixes`.
fn play_submitted(steps: &str, messages: &[&str], fixes: &str) -> FakeWorld {
    let folder = tempfile::tempdir().unwrap();
    let scenario = folder.path().join("scenario.json");
    fs::write(&scenario, format!(r#"{{"steps":{steps}}}"#)).unwrap();
    let mut world = FakeWorld {
        messages: [format!("Read your brief at {}.", scenario.display())].into(),
        prints: format!(r#"{{"schema":1,"submission":"S2","fixes":{fixes},"text":"..."}}"#),
        ..FakeWorld::default()
    };
    world
        .messages
        .extend(messages.iter().map(ToString::to_string));
    play(&mut world, folder.path());
    world
}

#[test]
fn a_scenario_answers_each_finding_and_comment_a_submission_names_as_fixed() {
    let steps = r#"["wait_for_message",{"answer_fixed":"more"}]"#;

    let world = play_submitted(steps, &[SUBMITTED], r#"["F1","C4"]"#);

    let fixed = |id| words(&["heelr", "review", "reply", id, "--fixed", "--note", "more"]);
    assert_eq!(world.ran[1..], [fixed("F1"), fixed("C4")]);
}

#[test]
fn a_scenario_keeps_waiting_when_a_submission_has_nothing_to_fix() {
    let steps = r#"["wait_for_message",{"say":"one"},"wait_for_message",{"say":"two"}]"#;

    let world = play_submitted(steps, &[SUBMITTED, "go on", SUBMITTED], "[]");

    let nothing = "The engineer asks for no fix, so the work stays as it is.";
    assert_eq!(world.said(), [nothing, "one", nothing]);
    assert_eq!(world.states().last().map(String::as_str), Some("idle"));
}

#[test]
fn play_says_why_when_it_cannot_answer_and_takes_the_next_message() {
    let mut world = FakeWorld {
        messages: [SUBMITTED.to_string(), ASK.to_string()].into(),
        prints: "not JSON".to_string(),
        ..FakeWorld::default()
    };

    play(&mut world, Path::new("."));

    let said = world.said();
    assert!(
        said.iter()
            .any(|line| line.starts_with("couldn't answer the engineer: heelr printed")),
        "{said:?}"
    );
    assert_eq!(world.ran.last(), Some(&apology("C3")));
    assert_eq!(world.states().last().map(String::as_str), Some("idle"));
}

#[test]
fn a_scenario_that_waits_answers_a_question_and_keeps_waiting() {
    let folder = tempfile::tempdir().unwrap();
    let scenario = folder.path().join("scenario.json");
    fs::write(
        &scenario,
        r#"{"steps":["wait_for_message",{"say":"carried on"}]}"#,
    )
    .unwrap();
    let mut world = FakeWorld {
        messages: [
            format!("Read your brief at {}.", scenario.display()),
            ASK.to_string(),
            ASK.to_string(),
            SUBMITTED.to_string(),
        ]
        .into(),
        ..FakeWorld::default()
    };

    play(&mut world, folder.path());

    let read = words(&["heelr", "review", "read", "--submission", "S2", "--json"]);
    assert_eq!(world.ran, [apology("C3"), apology("C3"), read]);
    assert_eq!(
        world.said(),
        [
            "The engineer wants an answer, and a fake agent has none to give.",
            "Answered with an apology.",
            "The engineer wants an answer, and a fake agent has none to give.",
            "Answered with an apology.",
            "carried on"
        ]
    );
    assert_eq!(
        world.states(),
        [
            "idle", "working", "idle", "working", "idle", "working", "idle", "working", "idle"
        ]
    );
}
