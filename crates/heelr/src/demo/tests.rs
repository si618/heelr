//! The tests of a demo, sorted by what they cover. What's here covers the notice a space
//! in a demo carries.

use std::assert_matches;
use std::collections::VecDeque;

use super::fixture::*;
use super::*;
use crate::error::error_of;
use crate::hc::fake::{FakeHc, terminal};
use crate::hc::{
    DEMO_SPACE, DROVER_TEMPLATE, Detail, FAKE_DROVER_TEMPLATE, FAKE_REFLECTOR_TEMPLATE,
    FAKE_REVIEWER_TEMPLATE, FAKE_VERIFIER_TEMPLATE, FAKE_WORKER_TEMPLATE, FirstMessage,
    REVIEWER_TEMPLATE, Reported, SPACE_LABEL, VERIFIER_TEMPLATE, WORKER_TEMPLATE,
};
use crate::hc::{ROLE_LABEL, WATCHED_LABEL};
use crate::run;
use crate::run::brief::Brief;
use heelr_fake_agent::{RunIn, Step};

mod asked;
mod fake_agents;
mod runs;
mod start;

fn reported(state: &str) -> Option<Reported> {
    Some(Reported {
        state: AgentState::from(state),
        app: None,
        msg: None,
        kind: None,
    })
}

#[test]
fn heelr_up_starts_a_demos_watcher_again_beside_its_drover_and_starts_no_drover() {
    let root = tempfile::tempdir().unwrap();
    start_in(&hc(), root.path(), options()).unwrap();
    let state = Space::new(root.path(), DEMO_SPACE).unwrap();
    crate::up::hold(&state, 9).unwrap();
    let mut downed = hc_in_a_demo();
    downed.terminals.retain(|it| !it.has_role(&Role::Watch));

    let started = up::up(&downed, root.path(), None, Path::new("/bin/heelr"), false).unwrap();

    assert!(started.watcher_started && !started.started);
    assert!(!state.watcher_down().exists());
    let programs = downed.programs.borrow();
    let demo = (DEMO_LABEL.to_string(), "60000".to_string());
    assert!(programs[0].labels.contains(&demo), "{:?}", programs[0]);
    assert_eq!(downed.launched.borrow().len(), 0);
}

#[test]
fn heelr_up_for_a_demos_watcher_starts_nothing_once_the_demo_has_ended() {
    let root = tempfile::tempdir().unwrap();
    let hc = hc();
    let extras = crate::up::Extras {
        watcher_only: true,
        ..Default::default()
    };

    let heelr = Path::new("/bin/heelr");
    let result = crate::up::up_with(&hc, root.path(), "sp1", heelr, false, &extras);

    assert_matches!(error_of(&result), Some(Error::NoDemo));
    assert_eq!(hc.programs.borrow().len(), 0);
    assert_eq!(hc.launched.borrow().len(), 0);
}

#[test]
fn notice_is_none_for_a_space_that_runs_no_demo() {
    let root = tempfile::tempdir().unwrap();

    let notice = notice(&hc(), root.path(), None).unwrap();

    assert_eq!(notice, None);
}

#[test]
fn notice_says_a_demo_runs_while_one_of_its_terminals_is_live() {
    let root = tempfile::tempdir().unwrap();
    start_in(&hc(), root.path(), options()).unwrap();

    let notice = notice(&hc_in_a_demo(), root.path(), None).unwrap();

    assert_eq!(
        notice,
        Some(Notice {
            at: 60_000,
            folder: root.path().join("demo"),
            left_behind: false,
            line: "space heelr-demo has been running a demo since 1970-01-01 00:01 UTC: `heelr demo end` removes it"
                .to_string(),
        })
    );
}

#[test]
fn notice_says_a_demo_was_left_behind_when_none_of_its_terminals_is_live() {
    let root = tempfile::tempdir().unwrap();
    start_in(&hc(), root.path(), options()).unwrap();

    let notice = on_machine(&hc(), root.path()).unwrap().unwrap();

    assert!(notice.left_behind);
    assert_eq!(
        notice.line,
        "space heelr-demo has a demo left behind, with none of its terminals live, since 1970-01-01 00:01 UTC: `heelr demo end` removes it"
    );
}

#[test]
fn notice_is_none_in_the_space_the_demo_was_started_from() {
    let root = tempfile::tempdir().unwrap();
    start_in(&hc(), root.path(), options()).unwrap();
    let mut hc = hc_in_a_demo();
    hc.own_address = Some("t1".to_string());

    let notice = notice(&hc, root.path(), None).unwrap();

    assert_eq!(notice, None);
}

#[test]
fn on_machine_finds_the_demo_from_any_space() {
    let root = tempfile::tempdir().unwrap();
    start_in(&hc(), root.path(), options()).unwrap();
    let mut hc = hc_in_a_demo();
    hc.own_address = Some("t1".to_string());

    let found = on_machine(&hc, root.path()).unwrap().unwrap();

    assert!(!found.left_behind);
    assert_eq!(
        found.line,
        "space heelr-demo has been running a demo since 1970-01-01 00:01 UTC: `heelr demo end` removes it"
    );
}

#[test]
fn on_machine_is_none_when_no_demo_runs() {
    let root = tempfile::tempdir().unwrap();

    let found = on_machine(&hc(), root.path()).unwrap();

    assert_eq!(found, None);
}

#[test]
fn on_machine_finds_a_demo_whose_space_was_never_pointed_at_it() {
    let root = tempfile::tempdir().unwrap();
    start_in(&hc(), root.path(), options()).unwrap();
    let own = Space::own(root.path(), "heelr-demo").unwrap();
    fs::remove_file(own.demo_pointer()).unwrap();

    let found = on_machine(&hc(), root.path()).unwrap().unwrap();

    assert!(found.left_behind);
    assert_eq!(found.at, 60_000);
}

#[test]
fn status_gives_the_machines_demo_with_the_schema() {
    let root = tempfile::tempdir().unwrap();
    start_in(&hc(), root.path(), options()).unwrap();

    let status = status(&hc_in_a_demo(), root.path()).unwrap();

    assert_eq!(status.schema, 1);
    assert_eq!(
        status.to_text(),
        "space heelr-demo has been running a demo since 1970-01-01 00:01 UTC: `heelr demo end` removes it"
    );
}

#[test]
fn status_says_when_the_machine_runs_no_demo() {
    let root = tempfile::tempdir().unwrap();

    let status = status(&hc(), root.path()).unwrap();

    assert_eq!(status.demo, None);
    assert_eq!(status.to_text(), "this machine runs no demo");
}

#[test]
fn claim_refuses_a_second_demo_and_names_the_space_of_the_first() {
    let root = tempfile::tempdir().unwrap();
    let demo = |space: &str| Demo {
        space: space.to_string(),
        folder: root.path().join("demo"),
        at: 1,
        fake: false,
    };
    claim(root.path(), &demo("sp1")).unwrap();

    let result = claim(root.path(), &demo("sp2"));

    assert_matches!(error_of(&result), Some(Error::DemoExists { space }) if space == "sp1");
    assert_eq!(recorded(root.path()).unwrap(), Some(demo("sp1")));
}

#[test]
fn notice_says_a_demo_that_cannot_be_read_was_left_behind() {
    let root = tempfile::tempdir().unwrap();
    let pointer = Space::own(root.path(), "heelr-demo")
        .unwrap()
        .demo_pointer();
    write_whole(&pointer, "{\"space\":").unwrap();

    let notice = on_machine(&hc(), root.path()).unwrap().unwrap();

    assert!(notice.left_behind);
    assert!(
        notice
            .line
            .starts_with("space heelr-demo has a demo left behind that can't be read, because "),
        "{}",
        notice.line
    );
    assert!(
        notice.line.ends_with(": `heelr demo end` removes it"),
        "{}",
        notice.line
    );
}

/// The space when the fake agent's templates are installed too.
fn hc_with_fake_templates() -> FakeHc {
    let mut hc = hc();
    hc.templates.extend([
        FAKE_DROVER_TEMPLATE.to_string(),
        FAKE_WORKER_TEMPLATE.to_string(),
        FAKE_REVIEWER_TEMPLATE.to_string(),
        FAKE_VERIFIER_TEMPLATE.to_string(),
        FAKE_REFLECTOR_TEMPLATE.to_string(),
    ]);
    hc
}

/// The fake demo's space once its drover is live in it, beside a real demo's terminal
/// that `heelr demo end` must leave alone.
fn hc_in_a_fake_demo() -> FakeHc {
    let mut hc = hc_with_fake_templates();
    hc.terminals.extend([
        terminal(
            "t6",
            &[
                (SPACE_LABEL, "heelr-demo-fake"),
                (ROLE_LABEL, Role::Drover.as_str()),
                (DEMO_LABEL, "60000"),
            ],
        ),
        terminal("t8", &[(SPACE_LABEL, "heelr-demo"), (DEMO_LABEL, "60000")]),
    ]);
    hc
}

fn fake() -> Options<'static> {
    Options {
        fake: true,
        ..options()
    }
}
