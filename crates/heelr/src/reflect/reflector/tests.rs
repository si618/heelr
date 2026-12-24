use std::assert_matches;
use std::fs;
use std::thread;
use std::time::Duration;

use serde_json::json;

use super::*;
use crate::demo::fixture::{as_kept_reflector, kept};
use crate::hc::DEMO_LABEL;
use crate::hc::fake::{FakeHc, terminal};
use crate::hc::{FirstMessage, REFLECTOR_TEMPLATE};
use crate::learn::Learning;
use crate::playbook::body;
use crate::reflect::fixture::{
    AT, finished, for_reflector, in_terminal, learned, ready, sp1, state,
};
use crate::reflect::{READS_FOR, READS_FOR_FILE, reflect};
use crate::state::{lock_file, reflector_lock};

/// Runs `heelr reflect --read` as the drover of `sp1`.
fn started(root: &Path) -> (FakeHc, Read) {
    let hc = ready(Some("drover"));
    let read = read(&hc, root, None, &Installed::default(), AT).unwrap();
    (hc, read)
}

fn ids(learnings: &[Learning]) -> Vec<&str> {
    learnings.iter().map(|it| it.id.as_str()).collect()
}

/// A live terminal of `sp1` at `address`, whose reflector reads reflection `n`.
fn reflector(address: &str, n: &str) -> Detail {
    terminal(
        address,
        &[
            (SPACE_LABEL, "sp1"),
            (ROLE_LABEL, "reflector"),
            (REFLECTION_LABEL, n),
        ],
    )
}

fn told(space: &Space, kind: &str, at: u64) {
    space
        .news()
        .append(&json!({ "at": at, "kind": kind, "run": "fix-anchors", "address": "t3" }))
        .unwrap();
}

#[test]
fn read_starts_one_reflector_on_the_reflection_it_wrote() {
    let state = state();
    let space = sp1(state.path());
    learned(&space, "L1", Some("worker"), Some("fix-anchors"));

    let (hc, read) = started(state.path());

    let path = space.reflection(1);
    assert_eq!(read.reflected.path, path);
    assert_eq!(
        hc.launched.into_inner(),
        [Launch {
            template: "heelr-reflector".to_string(),
            task: format!(
                "You read reflection 1 of space `sp1`. It's at {}. Read it, and record what you suggest.",
                path.display()
            ),
            labels: vec![
                ("herdr.space".to_string(), "sp1".to_string()),
                ("heelr.role".to_string(), "reflector".to_string()),
                ("heelr.reflection".to_string(), "1".to_string()),
                ("heelr.agent".to_string(), "claude-code".to_string()),
            ],
            parent: Parent::None,
            name: Some("reflector-1-sp1".to_string()),
            cwd: None,
        }]
    );
}

#[test]
fn read_starts_the_reflector_where_the_spaces_drover_worked_and_not_where_it_runs() {
    let state = state();
    let drover = tempfile::tempdir().unwrap();
    sp1(state.path())
        .sessions()
        .append(&json!({ "role": "drover", "session": "s", "folder": drover.path(), "at": 1 }))
        .unwrap();

    let (hc, _) = started(state.path());

    let launched = hc.launched.into_inner();
    assert_eq!(launched[0].cwd.as_deref(), Some(drover.path()));
}

#[test]
fn read_prints_the_file_the_terminal_and_the_command_that_shows_the_suggestions() {
    let state = state();

    let (_, read) = started(state.path());

    assert_eq!(
        read.to_text(),
        format!(
            "{}\nstarted the reflector in terminal t99: `heelr reflect show --space sp1` prints what it suggests",
            sp1(state.path()).reflection(1).display()
        )
    );
}

#[test]
fn read_says_when_the_reflector_did_not_get_its_task() {
    let state = state();
    let hc = FakeHc {
        first_message: Some(FirstMessage {
            sent: false,
            reason: Some("it asks to trust the folder".to_string()),
        }),
        ..ready(Some("drover"))
    };

    let read = read(&hc, state.path(), None, &Installed::default(), AT).unwrap();

    assert!(!read.reflector.task_sent);
    assert!(
        read.to_text().ends_with(&format!(
            "\n{}",
            task_not_sent("t99", Some("it asks to trust the folder"))
        )),
        "{}",
        read.to_text()
    );
}

#[test]
fn read_puts_what_to_read_for_before_the_learnings() {
    let state = state();

    let (_, read) = started(state.path());

    let text = fs::read_to_string(&read.reflected.path).unwrap();
    let brief = text
        .split("\n## What to read for\n\n")
        .nth(1)
        .and_then(|rest| rest.split("\n\n## Learnings\n").next());
    assert_eq!(brief, Some(body(READS_FOR).trim()), "{text}");
}

#[test]
fn read_takes_the_engineers_own_file_of_what_to_read_for() {
    let state = state();
    let config = tempfile::tempdir().unwrap();
    let own = config.path().join(READS_FOR_FILE);
    fs::write(
        &own,
        "---\ndescription: mine\n---\n\nRead for security alone.\n",
    )
    .unwrap();
    let installed = Installed {
        reads_for: Some(own),
        ..Installed::default()
    };
    let hc = ready(Some("drover"));

    let read = read(&hc, state.path(), None, &installed, AT).unwrap();

    let text = fs::read_to_string(&read.reflected.path).unwrap();
    assert!(
        text.contains("\n## What to read for\n\nRead for security alone.\n\n## Learnings\n"),
        "{text}"
    );
    assert!(!text.contains(body(READS_FOR).trim()), "{text}");
}

#[test]
fn read_takes_the_shipped_file_when_the_engineer_has_none_and_refuses_one_it_cannot_read() {
    let state = state();
    let config = tempfile::tempdir().unwrap();
    let installed = |path| Installed {
        reads_for: Some(path),
        ..Installed::default()
    };
    let hc = ready(Some("drover"));

    let missing = config.path().join(READS_FOR_FILE);
    let without = read(&hc, state.path(), None, &installed(missing), AT).unwrap();
    finished(&sp1(state.path()), 1);
    // A folder can't be read as a file.
    let folder = config.path().to_path_buf();
    let refused = read(&hc, state.path(), None, &installed(folder), AT);

    let text = fs::read_to_string(&without.reflected.path).unwrap();
    assert!(text.contains(body(READS_FOR).trim()), "{text}");
    assert_matches!(refused, Err(Error::State { .. }));
    assert_eq!(hc.launched.borrow().len(), 1);
}

#[test]
fn read_leaves_its_learnings_unread_until_the_reflector_is_done() {
    let state = state();
    let space = sp1(state.path());
    learned(&space, "L1", Some("worker"), None);

    started(state.path());

    let while_reading = unread(&space).unwrap();
    finished(&space, 1);
    let after = unread(&space).unwrap();
    assert_eq!(ids(&while_reading), ["L1"]);
    assert_eq!(ids(&after), Vec::<&str>::new());
}

#[test]
fn read_covers_again_what_a_reflector_that_ended_early_left() {
    let state = state();
    let space = sp1(state.path());
    learned(&space, "L1", Some("worker"), None);
    started(state.path());
    learned(&space, "L2", Some("worker"), None);

    let (_, second) = started(state.path());

    assert_eq!(second.reflected.n, 2);
    assert_eq!(second.reflected.learnings, ["L1", "L2"]);
}

#[test]
fn read_refuses_while_a_reflector_still_reads_and_writes_nothing() {
    let state = state();
    let space = sp1(state.path());
    for_reflector(&space, 1, &[], 0);
    let mut hc = ready(Some("drover"));
    hc.terminals.push(reflector("t5", "1"));

    let result = read(&hc, state.path(), None, &Installed::default(), AT);

    assert_eq!(
        result.unwrap_err().to_string(),
        "a reflector still reads reflection 1, in terminal t5"
    );
    assert!(!space.reflection(2).exists());
    assert!(hc.launched.borrow().is_empty());
}

#[test]
fn read_starts_another_once_the_last_reflector_is_done_with_its_tab_still_open() {
    let state = state();
    let space = sp1(state.path());
    for_reflector(&space, 1, &[], 0);
    finished(&space, 1);
    let mut hc = ready(Some("drover"));
    hc.terminals.push(reflector("t5", "1"));

    let read = read(&hc, state.path(), None, &Installed::default(), AT).unwrap();

    assert_eq!(read.reflected.n, 2);
}

#[test]
fn read_refuses_without_the_template_and_writes_nothing() {
    let state = state();
    let space = sp1(state.path());
    let hc = in_terminal(Some("drover"));

    let result = read(&hc, state.path(), None, &Installed::default(), AT);

    assert_matches!(&result, Err(Error::NoTemplate { template }) if template == REFLECTOR_TEMPLATE);
    assert!(!space.reflection(1).exists());
}

#[test]
fn read_that_cannot_start_the_reflector_says_where_the_reflection_is_and_keeps_its_learnings() {
    let state = state();
    let space = sp1(state.path());
    learned(&space, "L1", Some("worker"), None);
    let hc = ready(Some("drover"));
    hc.refuse_start.set(true);

    let result = read(&hc, state.path(), None, &Installed::default(), AT);

    let error = format!("{:#}", result.unwrap_err());
    let path = space.reflection(1);
    assert!(
        error.starts_with(&format!(
            "wrote reflection 1 to {}, and couldn't start a reflector on it, so its learnings stay unread: ",
            path.display()
        )),
        "{error:#}"
    );
    assert!(path.is_file());
    assert_eq!(ids(&unread(&space).unwrap()), ["L1"]);
}

#[test]
fn read_refuses_every_role_but_the_drover_and_starts_nothing() {
    for role in ["worker", "reviewer", "verifier", "reflector", "watch"] {
        let state = state();
        let hc = ready(Some(role));

        let result = read(&hc, state.path(), None, &Installed::default(), AT);

        assert_matches!(&result, Err(Error::EngineerOrRole { found, .. }) if found.as_str() == role, "{role}: {result:?}");
        assert!(hc.launched.borrow().is_empty(), "{role}");
    }
}

/// Makes `sp1` run a demo with fake agents, and returns the demo's state.
fn fake_demo(root: &Path) -> Space {
    fs::write(
        Space::own(root, "sp1").unwrap().demo_pointer(),
        json!({ "space": "sp1", "folder": "/demo", "at": 1, "fake": true }).to_string(),
    )
    .unwrap();
    let space = sp1(root);
    fs::create_dir_all(space.dir()).unwrap();
    space
}

/// The programs the scenario in the reflection at `path` runs.
fn scenario_runs(path: &Path) -> Vec<Vec<String>> {
    let text = fs::read_to_string(path).unwrap();
    let scenario = heelr_fake_agent::scenario_of(&text).unwrap();
    scenario
        .steps
        .into_iter()
        .filter_map(|step| match step {
            heelr_fake_agent::Step::Run(argv) => Some(argv),
            _ => None,
        })
        .collect()
}

#[test]
fn read_in_a_fake_demo_gives_a_fake_reflector_a_scenario_that_cites_the_first_learning() {
    let state = state();
    let space = fake_demo(state.path());
    learned(&space, "L4", Some("worker"), None);
    let hc = FakeHc {
        templates: vec!["heelr-fake-reflector".to_string()],
        ..ready(Some("drover"))
    };

    let read = read(&hc, state.path(), None, &Installed::default(), AT).unwrap();

    let launched = hc.launched.borrow();
    assert_eq!(launched[0].template, "heelr-fake-reflector");
    assert!(
        launched[0]
            .labels
            .contains(&(DEMO_LABEL.to_string(), "1".to_string())),
        "{:?}",
        launched[0].labels
    );
    assert!(
        launched[0]
            .labels
            .iter()
            .all(|(key, _)| key != "heelr.agent"),
        "{:?}",
        launched[0].labels
    );
    let runs = scenario_runs(&read.reflected.path);
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[0][..3], ["heelr", "reflect", "suggest"]);
    assert_eq!(runs[0][runs[0].len() - 2..], ["--learning", "L4"]);
    assert_eq!(runs[1], ["heelr", "reflect", "done"]);
}

#[test]
fn read_in_a_fake_demo_cites_the_digest_without_a_learning_and_suggests_nothing_without_both() {
    let state = state();
    let space = fake_demo(state.path());
    let hc = FakeHc {
        templates: vec!["heelr-fake-reflector".to_string()],
        ..ready(Some("drover"))
    };

    let nothing = read(&hc, state.path(), None, &Installed::default(), AT).unwrap();
    told(&space, "failed", AT);
    let news = read(&hc, state.path(), None, &Installed::default(), AT).unwrap();

    assert_eq!(
        scenario_runs(&nothing.reflected.path),
        [["heelr", "reflect", "done"]]
    );
    let runs = scenario_runs(&news.reflected.path);
    assert_eq!(runs[0][runs[0].len() - 2..], ["--digest", "D1"]);
}

#[test]
fn read_records_how_many_lines_of_the_digest_can_be_cited() {
    let state = state();
    let space = sp1(state.path());
    told(&space, "failed", AT);
    told(&space, "review-stopped", AT);

    started(state.path());

    let recorded = space.reflections().read::<Reflection>().unwrap().records;
    assert_eq!(recorded[0].citable, Some(2));
}

#[test]
fn something_to_read_is_an_unread_learning_or_a_run_that_failed_or_stopped() {
    let read_of = |prepare: &dyn Fn(&Space)| {
        let state = state();
        let space = sp1(state.path());
        prepare(&space);
        something_to_read(&space).unwrap()
    };

    let nothing = read_of(&|_| {});
    let learning = read_of(&|space| learned(space, "L1", None, None));
    let failed = read_of(&|space| told(space, "failed", AT));
    let stopped = read_of(&|space| told(space, "review-stopped", AT));
    let others = read_of(&|space| {
        told(space, "turn-ended", AT);
        told(space, "needs-you", AT);
    });

    assert_eq!(
        [nothing, learning, failed, stopped, others],
        [false, true, true, true, false]
    );
}

#[test]
fn something_to_read_leaves_out_a_failure_the_last_read_reflection_had() {
    let state = state();
    let space = sp1(state.path());
    told(&space, "failed", AT - 1);
    for_reflector(&space, 1, &[], 1);

    let unfinished = something_to_read(&space).unwrap();
    finished(&space, 1);
    let read = something_to_read(&space).unwrap();
    told(&space, "failed", AT + 1);
    let since = something_to_read(&space).unwrap();

    assert_eq!([unfinished, read, since], [true, false, true]);
}

#[test]
fn something_to_read_counts_a_reflection_written_for_a_person_as_read() {
    let state = state();
    let space = sp1(state.path());
    told(&space, "failed", AT - 1);

    reflect(
        &in_terminal(None),
        state.path(),
        None,
        &Installed::default(),
        AT,
    )
    .unwrap();

    assert!(!something_to_read(&space).unwrap());
}

#[test]
fn unfinished_is_the_last_reflection_whose_reflector_ended_and_the_learnings_it_left() {
    let state = state();
    let space = sp1(state.path());
    for id in ["L1", "L2", "L3"] {
        learned(&space, id, None, None);
    }
    for_reflector(&space, 1, &["L1", "L2"], 0);

    let ended = unfinished(&space, &[]).unwrap();
    let reading = unfinished(&space, &[reflector("t5", "1")]).unwrap();
    finished(&space, 1);
    let done = unfinished(&space, &[]).unwrap();

    assert_eq!(ended, Some(Unfinished { n: 1, learnings: 2 }));
    assert_eq!(reading, None);
    assert_eq!(done, None);
}

#[test]
fn reading_counts_only_the_reflector_of_the_same_demo() {
    let state = state();
    let (old, new) = (kept(state.path(), 60_000), kept(state.path(), 120_000));
    let space = Space::new(state.path(), "heelr-demo-fake").unwrap();
    let live = as_kept_reflector(60_000).terminals;

    let found = [&old, &new, &space].map(|space| reading(space, &live).unwrap().is_some());

    assert_eq!(found, [true, false, false]);
}

#[test]
fn read_holds_the_lock_from_its_look_for_a_reflector_until_its_own_has_started() {
    let state = state();
    learned(&sp1(state.path()), "L1", None, None);
    let hc = FakeHc {
        lock_file: Some(reflector_lock(state.path())),
        ..ready(Some("drover"))
    };

    read(&hc, state.path(), None, &Installed::default(), AT).unwrap();

    assert_eq!(*hc.watched.borrow(), [("ls", true), ("start", true)]);
}

#[test]
fn read_refuses_a_closed_space_that_clean_removed_while_it_waited() {
    let state = state();
    let space = sp1(state.path());
    learned(&space, "L1", None, None);
    let held = lock_file(&reflector_lock(state.path())).unwrap();

    let read = thread::scope(|scope| {
        let reading = scope.spawn(|| {
            let hc = ready(Some("drover"));
            read(&hc, state.path(), None, &Installed::default(), AT)
        });
        thread::sleep(Duration::from_millis(200));
        fs::remove_dir_all(space.dir()).unwrap();
        drop(held);
        reading.join().unwrap()
    });

    assert_matches!(read, Err(Error::NoSpaceState { space }) if space == "sp1");
    assert!(!space.dir().exists());
}
