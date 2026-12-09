use serde_json::json;

use super::*;
use crate::hc::fake::{FakeHc, reporting};
use crate::hc::{ROLE_LABEL, RUN_LABEL, SPACE_LABEL};

const SPACE: &str = "sp1";

/// A space with a drover, a watcher, a worker on `fix-anchors`, and a reviewer.
fn herd() -> FakeHc {
    FakeHc {
        terminals: vec![
            reporting(
                "t1",
                "idle",
                None,
                &[(SPACE_LABEL, SPACE), (ROLE_LABEL, "drover")],
            ),
            reporting(
                "t2",
                "working",
                None,
                &[
                    (SPACE_LABEL, SPACE),
                    (ROLE_LABEL, "worker"),
                    (RUN_LABEL, "fix-anchors"),
                ],
            ),
            reporting(
                "t3",
                "working",
                None,
                &[(SPACE_LABEL, SPACE), (ROLE_LABEL, "watch")],
            ),
            reporting(
                "t4",
                "working",
                None,
                &[(SPACE_LABEL, SPACE), (ROLE_LABEL, "security")],
            ),
        ],
        ..FakeHc::default()
    }
}

fn session(role: &str, run: Option<&str>, address: &str, at: u64) -> serde_json::Value {
    let mut session = json!({
        "role": role,
        "address": address,
        "session": format!("session-{address}-{at}"),
        "folder": format!("/work/{}", run.unwrap_or("main")),
        "at": at,
    });
    if let Some(run) = run {
        session["run"] = json!(run);
    }
    session
}

fn show_in(root: &Path, hc: &FakeHc) -> Shown {
    show(hc, root, Some(SPACE), &Set::default()).unwrap()
}

fn run<'a>(shown: &'a Shown, name: &str) -> &'a RunState {
    shown
        .runs
        .iter()
        .find(|run| run.name == name)
        .unwrap_or_else(|| panic!("no run {name} in {:?}", shown.runs))
}

#[test]
fn show_gives_a_run_its_live_terminal_with_the_session_it_started() {
    let root = tempfile::tempdir().unwrap();
    let space = Space::new(root.path(), SPACE).unwrap();
    space
        .sessions()
        .append(&session("worker", Some("fix-anchors"), "t2", 5))
        .unwrap();

    let shown = show_in(root.path(), &herd());

    let terminal = run(&shown, "fix-anchors").terminal.as_ref().unwrap();
    assert_eq!(terminal.address.as_deref(), Some("t2"));
    assert!(terminal.live);
    assert_eq!(terminal.session.as_deref(), Some("session-t2-5"));
    assert_eq!(
        terminal.status.as_ref().map(AgentState::as_str),
        Some("working")
    );
}

#[test]
fn show_gives_a_run_whose_terminal_is_gone_the_one_its_session_recorded() {
    let root = tempfile::tempdir().unwrap();
    let space = Space::new(root.path(), SPACE).unwrap();
    space
        .sessions()
        .append(&session("worker", Some("gone"), "t9", 1))
        .unwrap();
    space
        .sessions()
        .append(&session("worker", Some("gone"), "t8", 2))
        .unwrap();

    let shown = show_in(root.path(), &herd());

    let terminal = run(&shown, "gone").terminal.as_ref().unwrap();
    assert_eq!(terminal.address.as_deref(), Some("t8"));
    assert!(!terminal.live);
    assert_eq!(terminal.status, None);
    assert_eq!(terminal.folder, Some(PathBuf::from("/work/gone")));
}

#[test]
fn show_gives_a_run_its_worktree_progress_brief_and_review() {
    let root = tempfile::tempdir().unwrap();
    let work = tempfile::tempdir().unwrap();
    let folder = work.path().join("fix-anchors");
    let space = Space::new(root.path(), SPACE).unwrap();
    space
        .worktrees()
        .append(&json!({
            "run": "fix-anchors", "at": 1, "repository": "/repo", "folder": folder,
            "branch": "fix-anchors", "commit": "abc",
        }))
        .unwrap();
    space
        .progress()
        .append(&json!({ "run": "fix-anchors", "at": 3, "text": "half way", "done": 50 }))
        .unwrap();
    state_file(&space.brief("fix-anchors"), "the brief");
    space
        .review("fix-anchors")
        .append(&json!({
            "n": 1, "at": 4, "root": folder, "base": "b1", "base_from": "branch-point",
            "snapshot": "s1", "reference": "refs/heelr/sp1/fix-anchors/round-1", "head": null,
        }))
        .unwrap();

    let shown = show_in(root.path(), &herd());

    let fixing = run(&shown, "fix-anchors");
    assert_eq!(
        fixing.worktree.as_ref().map(|w| w.branch.as_str()),
        Some("fix-anchors")
    );
    assert_eq!(fixing.folder.as_ref(), Some(&folder));
    assert_eq!(
        fixing.progress.as_ref().map(|p| p.text.as_str()),
        Some("half way")
    );
    assert_eq!(fixing.brief, Some(space.brief("fix-anchors")));
    assert_eq!(fixing.done, None);
    let review = fixing.review.as_ref().unwrap();
    assert_eq!(review.worktree, "fix-anchors");
    assert_eq!(
        review.rounds,
        [RoundState {
            n: 1,
            at: 4,
            base: "b1".to_string(),
            snapshot: "s1".to_string(),
        }]
    );
    assert_eq!(shown.cleaning.briefs, ["fix-anchors"]);
}

#[test]
fn show_gives_no_run_the_review_of_another_folder() {
    let root = tempfile::tempdir().unwrap();
    let space = Space::new(root.path(), SPACE).unwrap();
    space
        .worktrees()
        .append(&json!({
            "run": "fix-anchors", "at": 1, "repository": "/repo", "folder": "/work/fix-anchors",
            "branch": "fix-anchors", "commit": "abc",
        }))
        .unwrap();
    space
        .review("other")
        .append(&json!({
            "n": 1, "at": 4, "root": "/work/other", "base": "b1", "base_from": "branch-point",
            "snapshot": "s1", "reference": "refs/heelr/sp1/other/round-1", "head": null,
        }))
        .unwrap();

    let shown = show_in(root.path(), &herd());

    assert_eq!(run(&shown, "fix-anchors").review, None);
}

#[test]
fn show_lists_a_run_that_only_its_brief_names() {
    let root = tempfile::tempdir().unwrap();
    let space = Space::new(root.path(), SPACE).unwrap();
    state_file(&space.brief("planned"), "the brief");

    let shown = show_in(root.path(), &FakeHc::default());

    let names: Vec<_> = shown.runs.iter().map(|run| run.name.as_str()).collect();
    assert_eq!(names, ["planned"]);
}

#[test]
fn show_says_when_a_run_is_done() {
    let root = tempfile::tempdir().unwrap();
    let space = Space::new(root.path(), SPACE).unwrap();
    space
        .progress()
        .append(&json!({ "run": "over", "at": 3, "text": "delivered", "done": 100 }))
        .unwrap();
    space
        .news()
        .append(&json!({ "at": 7, "kind": "done", "run": "over", "address": "t5" }))
        .unwrap();

    let shown = show_in(root.path(), &herd());

    assert_eq!(run(&shown, "over").done, Some(7));
}

#[test]
fn show_seats_the_drover_and_watcher_apart_from_the_other_terminals() {
    let root = tempfile::tempdir().unwrap();

    let shown = show_in(root.path(), &herd());

    assert_eq!(
        shown
            .drover
            .as_ref()
            .and_then(|seat| seat.address.as_deref()),
        Some("t1")
    );
    assert_eq!(
        shown
            .watcher
            .as_ref()
            .and_then(|seat| seat.address.as_deref()),
        Some("t3")
    );
    let others: Vec<_> = shown
        .others
        .iter()
        .filter_map(|seat| seat.address.as_deref())
        .collect();
    assert_eq!(others, ["t4"]);
}

#[test]
fn show_seats_a_drover_that_is_gone_from_its_session_and_takes_its_folder() {
    let root = tempfile::tempdir().unwrap();
    let space = Space::new(root.path(), SPACE).unwrap();
    space
        .sessions()
        .append(&session("drover", None, "t0", 1))
        .unwrap();

    let shown = show_in(root.path(), &FakeHc::default());

    let drover = shown.drover.as_ref().unwrap();
    assert_eq!(drover.address.as_deref(), Some("t0"));
    assert!(!drover.live);
    assert_eq!(shown.space.folder, Some(PathBuf::from("/work/main")));
    assert_eq!(shown.watcher, None);
}

#[test]
fn show_reads_the_playbook_and_the_reviewers_it_names() {
    let root = tempfile::tempdir().unwrap();
    let space = Space::new(root.path(), SPACE).unwrap();
    state_file(
        &space.playbook(),
        "---\ndescription: Two reviewers.\nreviewers: security, standards\n---\n",
    );

    let shown = show_in(root.path(), &herd());

    assert_eq!(shown.space.playbook, Some(space.playbook()));
    assert_eq!(shown.space.description, "Two reviewers.");
    assert_eq!(shown.space.reviewers, ["security", "standards"]);
    assert_eq!(shown.space.state, space.dir());
}

#[test]
fn show_has_no_playbook_for_a_space_without_one() {
    let root = tempfile::tempdir().unwrap();

    let shown = show_in(root.path(), &herd());

    assert_eq!(shown.space.playbook, None);
    assert_eq!(shown.space.description, "");
}

#[test]
fn show_reads_clean_auto_from_the_engineers_settings() {
    let root = tempfile::tempdir().unwrap();
    let engineer = Set {
        clean_auto: Some(true),
        ..Set::default()
    };

    let on = show(&herd(), root.path(), Some(SPACE), &engineer).unwrap();
    let off = show_in(root.path(), &herd());

    assert!(on.cleaning.auto);
    assert!(!off.cleaning.auto);
}

#[test]
fn to_text_names_each_part_of_the_state() {
    let root = tempfile::tempdir().unwrap();
    let space = Space::new(root.path(), SPACE).unwrap();
    space
        .sessions()
        .append(&session("worker", Some("gone"), "t9", 1))
        .unwrap();

    let text = show_in(root.path(), &herd()).to_text();

    assert!(text.contains("drover t1 idle"), "{text}");
    assert!(text.contains("watcher t3 working"), "{text}");
    assert!(text.contains("run fix-anchors t2 working"), "{text}");
    assert!(text.contains("run gone t9 gone"), "{text}");
    assert!(text.contains("other t4 working"), "{text}");
    assert!(text.ends_with("clean.auto off"), "{text}");
}

/// Writes `text` to `path` in a space's folder, making the folders it needs.
fn state_file(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}
