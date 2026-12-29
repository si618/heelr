//! `heelr up` and `heelr run start` in a space that runs a demo.

use super::*;
use crate::hc::DEMO_SPACE;

#[test]
fn up_refuses_a_space_that_runs_a_demo_with_no_live_drover() {
    let root = tempfile::tempdir().unwrap();
    start_in(&hc(), root.path(), options()).unwrap();
    let mut hc = hc_in_a_demo();
    hc.terminals.retain(|it| it.address != "t6");

    let result = up::up(&hc, root.path(), None, Path::new("/bin/heelr"), false);

    assert_eq!(
        result.unwrap_err().to_string(),
        "can't start a drover: space heelr-demo has been running a demo since 1970-01-01 00:01 UTC: `heelr demo end` removes it"
    );
    assert!(hc.launched.borrow().is_empty());
    assert!(hc.programs.borrow().is_empty());
}

fn brief(root: &Path) -> PathBuf {
    let brief = root.join("brief.md");
    fs::write(&brief, "Do the thing.").unwrap();
    brief
}

#[test]
fn run_start_refuses_a_space_that_runs_a_demo_unless_the_demo_starts_the_run() {
    let root = tempfile::tempdir().unwrap();
    start_in(&hc(), root.path(), options()).unwrap();
    let hc = hc_in_a_demo();

    let result = run::start(
        &hc,
        root.path(),
        None,
        "alpha",
        Brief::File(&brief(root.path())),
        None,
        0,
        None,
    );

    assert_eq!(
        result.unwrap_err().to_string(),
        "can't start a run: space heelr-demo has been running a demo since 1970-01-01 00:01 UTC: `heelr demo end` removes it"
    );
    assert!(hc.launched.borrow().is_empty());
}

#[test]
fn run_start_from_the_demos_drover_labels_the_worker_and_opens_its_task_with_the_demo() {
    let root = tempfile::tempdir().unwrap();
    start_in(&hc(), root.path(), options()).unwrap();
    let mut hc = hc_in_a_demo();
    hc.own_address = Some("t6".to_string());

    run::start(
        &hc,
        root.path(),
        None,
        "alpha",
        Brief::File(&brief(root.path())),
        None,
        0,
        None,
    )
    .unwrap();

    let launched = hc.launched.borrow();
    assert!(
        launched[0]
            .labels
            .contains(&(DEMO_LABEL.to_string(), "60000".to_string()))
    );
    assert!(
        launched[0]
            .task
            .starts_with("This is a Heelr demo. Your run is `alpha`."),
        "{}",
        launched[0].task
    );
    let copy = root.path().join("demo").join("state").join("briefs");
    assert!(copy.join("alpha.md").is_file());
}

#[test]
fn run_start_in_a_demo_with_fake_agents_starts_the_fake_worker() {
    let root = tempfile::tempdir().unwrap();
    start_in(&hc_with_fake_templates(), root.path(), fake()).unwrap();
    let mut hc = hc_in_a_fake_demo();
    hc.own_address = Some("t6".to_string());

    run::start(
        &hc,
        root.path(),
        None,
        "alpha",
        Brief::File(&brief(root.path())),
        None,
        0,
        None,
    )
    .unwrap();

    let launched = hc.launched.borrow();
    assert_eq!(launched[0].template, "heelr-fake-worker");
    assert!(
        launched[0]
            .labels
            .iter()
            .all(|(key, _)| key != "heelr.agent"),
        "{:?}",
        launched[0].labels
    );
}

#[test]
fn run_start_in_a_demo_with_real_agents_starts_the_worker() {
    let root = tempfile::tempdir().unwrap();
    start_in(&hc(), root.path(), options()).unwrap();
    let mut hc = hc_in_a_demo();
    hc.own_address = Some("t6".to_string());

    run::start(
        &hc,
        root.path(),
        None,
        "alpha",
        Brief::File(&brief(root.path())),
        None,
        0,
        None,
    )
    .unwrap();

    assert_eq!(hc.launched.borrow()[0].template, "heelr-worker");
}

#[test]
fn run_start_outside_a_demo_adds_no_demo_label_and_no_opening() {
    let root = tempfile::tempdir().unwrap();
    let hc = hc();

    run::start(
        &hc,
        root.path(),
        None,
        "alpha",
        Brief::File(&brief(root.path())),
        None,
        0,
        None,
    )
    .unwrap();

    let launched = hc.launched.borrow();
    assert!(launched[0].labels.iter().all(|(key, _)| key != DEMO_LABEL));
    assert!(launched[0].task.starts_with("Your run is `alpha`."));
}

/// Refuses `run` from standard input in the terminal `own`, and gives the briefs that the
/// space's own folder and the demo's state then hold.
fn refuse_from_stdin(root: &Path, own: &str, run: &str) -> [Vec<String>; 2] {
    let mut hc = hc_in_a_demo();
    hc.own_address = Some(own.to_string());
    run::start(&hc, root, None, run, Brief::Stdin("Do it."), None, 7, None).unwrap_err();
    [Space::own(root, DEMO_SPACE).unwrap(), Space::of_demo(root)]
        .map(|space| crate::state::names(&space.briefs()).unwrap())
}

#[test]
fn run_start_keeps_a_brief_from_outside_the_demo_where_the_demos_end_leaves_it() {
    for run in ["alpha", "Bad Name"] {
        let root = tempfile::tempdir().unwrap();
        start_in(&hc(), root.path(), options()).unwrap();

        let [own, in_demo] = refuse_from_stdin(root.path(), "t2", run);
        end_in(&hc(), root.path()).unwrap();

        assert_eq!((own.len(), in_demo.len()), (1, 0), "{run}");
        let kept = Space::own(root.path(), DEMO_SPACE)
            .unwrap()
            .briefs()
            .join(&own[0]);
        assert_eq!(fs::read_to_string(kept).unwrap(), "Do it.", "{run}");
    }
}

#[test]
fn run_start_keeps_the_demos_own_brief_in_the_demos_state() {
    let root = tempfile::tempdir().unwrap();
    start_in(&hc(), root.path(), options()).unwrap();

    let [own, in_demo] = refuse_from_stdin(root.path(), "t6", "Bad Name");

    assert_eq!((own.len(), in_demo.len()), (0, 1));
}
