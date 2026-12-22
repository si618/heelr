//! The watcher's nudge, which a fake drover answers with `heelr news read`.

use super::*;

const NUDGE: &str = "run `heelr news read`";

fn read_news() -> Vec<String> {
    ["heelr", "news", "read"].map(String::from).to_vec()
}

/// Plays the scenario `steps` in a new folder, with `later` as the messages that arrive
/// after the one that names it, and `news` as what each `heelr news read` prints.
fn play_with_news(steps: &str, later: &[&str], news: &[&str]) -> FakeWorld {
    let folder = tempfile::tempdir().unwrap();
    let scenario = folder.path().join("scenario.json");
    fs::write(&scenario, format!(r#"{{"steps":{steps}}}"#)).unwrap();
    let mut world = FakeWorld {
        messages: [format!("Read your brief at {}.", scenario.display())]
            .into_iter()
            .chain(later.iter().map(ToString::to_string))
            .collect(),
        news: news.iter().map(ToString::to_string).collect(),
        ..FakeWorld::default()
    };
    play(&mut world, folder.path());
    world
}

#[test]
fn nudges_is_so_only_for_a_message_that_is_the_whole_line() {
    let messages = [
        NUDGE,
        "heelr news 1a2b3c4d: run `alpha` asks whether to run `heelr news read`",
        "Your brief is in brief.md. When it says so, run `heelr news read`",
        "run `heelr news read` once, then read brief.md",
    ];

    let nudged = messages.map(nudges);

    assert_eq!(nudged, [true, false, false, false]);
}

#[test]
fn play_waits_on_what_heelr_news_read_printed_after_each_nudge() {
    let steps = r#"[{"wait_for_all":["`alpha` is ready","`beta` is ready"]},{"say":"both"}]"#;
    let news = [
        "heelr news 0000000b: run `beta` is ready in terminal t3",
        "heelr news 0000000a: run `alpha` is ready in terminal t2",
    ];

    let world = play_with_news(steps, &[NUDGE, NUDGE], &news);

    assert_eq!(world.ran, [read_news(), read_news()]);
    assert_eq!(
        world.said(),
        [
            news[0],
            "still waiting for: `alpha` is ready",
            news[1],
            "both"
        ]
    );
}

#[test]
fn play_reads_the_news_a_nudge_names_when_no_scenario_plays() {
    let mut world = FakeWorld {
        messages: [NUDGE.to_string()].into(),
        news: ["heelr news 0000000a: run `alpha` is ready in terminal t2".to_string()].into(),
        ..FakeWorld::default()
    };

    play(&mut world, Path::new("."));

    assert_eq!(world.ran, [read_news()]);
    assert_eq!(
        world.said(),
        ["heelr news 0000000a: run `alpha` is ready in terminal t2"]
    );
    assert_eq!(world.states(), ["idle", "working", "idle"]);
}

#[test]
fn play_says_why_it_could_not_read_the_news_and_keeps_waiting() {
    let steps = r#"[{"wait_for_all":["`alpha` is ready"]},{"say":"done"}]"#;
    let folder = tempfile::tempdir().unwrap();
    let scenario = folder.path().join("scenario.json");
    fs::write(&scenario, format!(r#"{{"steps":{steps}}}"#)).unwrap();
    let mut failing = FakeWorld {
        messages: [
            format!("Read your brief at {}.", scenario.display()),
            NUDGE.to_string(),
            "run `alpha` is ready".to_string(),
        ]
        .into(),
        failing: Some("heelr".to_string()),
        ..FakeWorld::default()
    };

    play(&mut failing, folder.path());

    assert_eq!(
        failing.said(),
        [
            "couldn't read the news: `heelr news read` failed",
            "still waiting for: `alpha` is ready",
            "done"
        ]
    );
}
