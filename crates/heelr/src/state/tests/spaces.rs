//! A space's folder and files, and the demo a space can point at.

use super::*;

fn point_at_a_demo(root: &Path, space: &str) -> Demo {
    let demo = Demo {
        space: space.to_string(),
        folder: demo_folder(root),
        at: 7,
        fake: false,
    };
    let pointer = Space::own(root, space).unwrap().demo_pointer();
    write_whole(&pointer, &serde_json::to_string(&demo).unwrap()).unwrap();
    demo
}

#[test]
fn new_points_a_space_at_its_demos_state_while_demo_json_exists() {
    let folder = tempfile::tempdir().unwrap();
    let demo = point_at_a_demo(folder.path(), "sp1");

    let space = Space::new(folder.path(), "sp1").unwrap();
    let other = Space::new(folder.path(), "sp2").unwrap();

    assert_eq!(space.dir(), folder.path().join("demo").join("state"));
    assert_eq!(space.demo(), Some(&demo));
    assert_eq!(other.dir(), folder.path().join("spaces").join("sp2"));
    assert_eq!(other.demo(), None);
}

#[test]
fn own_is_the_spaces_own_folder_even_while_it_runs_a_demo() {
    let folder = tempfile::tempdir().unwrap();
    point_at_a_demo(folder.path(), "sp1");

    let own = Space::own(folder.path(), "sp1").unwrap();

    assert_eq!(own.dir(), folder.path().join("spaces").join("sp1"));
    assert_eq!(own.demo(), None);
    assert_eq!(
        own.demo_pointer(),
        folder.path().join("spaces").join("sp1").join("demo.json")
    );
}

#[test]
fn new_refuses_a_demo_json_it_cannot_read() {
    let folder = tempfile::tempdir().unwrap();
    let pointer = Space::own(folder.path(), "sp1").unwrap().demo_pointer();
    write_whole(&pointer, "not json").unwrap();

    let result = Space::new(folder.path(), "sp1");

    assert!(
        matches!(&result, Err(Error::State { path, .. }) if *path == pointer),
        "{result:?}"
    );
}

#[test]
fn space_names_its_folder_and_files_after_the_plan() {
    let root = Path::new("/state");

    let space = Space::new(root, "sp8f").unwrap();

    let dir = root.join("spaces").join("sp8f");
    assert_eq!(space.dir(), dir);
    assert_eq!(space.route(), dir.join("route.md"));
    assert_eq!(space.inbox().path(), dir.join("inbox.jsonl"));
    assert_eq!(space.report_file().path(), dir.join("report-file.jsonl"));
    assert_eq!(
        space.report_artifact().path(),
        dir.join("report-artifact.jsonl")
    );
    assert_eq!(space.news().path(), dir.join("news.jsonl"));
    assert_eq!(space.progress().path(), dir.join("progress.jsonl"));
    assert_eq!(space.watch_log().path(), dir.join("watch.jsonl"));
    assert_eq!(
        space.brief("fix-anchors"),
        dir.join("briefs").join("fix-anchors.md")
    );
    assert_eq!(space.reviewers_folder(), dir.join("reviewers"));
    assert_eq!(
        space.reviewer_file("security"),
        dir.join("reviewers").join("security.md")
    );
    assert_eq!(space.reflections_folder(), dir.join("reflections"));
    assert_eq!(space.reflection(2), dir.join("reflections").join("2.md"));
    assert_eq!(space.suggestions().path(), dir.join("suggestions.jsonl"));
    assert_eq!(space.reflector_lock(), dir.join("reflector.lock"));
}

#[test]
fn space_refuses_an_id_that_is_not_one_folder_name() {
    for id in ["", "..", "a/b", "a\\b", "linux/sp8f", "sp 8f"] {
        let result = Space::new(Path::new("/state"), id);

        assert!(
            matches!(&result, Err(Error::SpaceName { space }) if space == id),
            "{id:?} gave {result:?}"
        );
    }
}

#[test]
fn settings_reads_the_file_a_space_was_given_each_time() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("settings.json");
    let space = Space::new(folder.path(), "sp1")
        .unwrap()
        .with_settings(Some(file.clone()));

    let before = space.settings().unwrap();
    fs::write(&file, r#"{"review": {"rounds": 5}}"#).unwrap();
    let after = space.settings().unwrap();

    assert_eq!(before, Set::default());
    assert_eq!(after.review_rounds, Some(5));
}

#[test]
fn settings_sets_nothing_for_a_space_that_was_given_no_file() {
    let folder = tempfile::tempdir().unwrap();

    let space = Space::new(folder.path(), "sp1").unwrap();

    assert_eq!(space.settings().unwrap(), Set::default());
}

#[test]
fn settings_sets_nothing_while_the_space_runs_a_demo() {
    let folder = tempfile::tempdir().unwrap();
    point_at_a_demo(folder.path(), "sp1");
    let file = folder.path().join("settings.json");
    fs::write(&file, r#"{"review": {"rounds": 5}}"#).unwrap();

    let space = Space::new(folder.path(), "sp1")
        .unwrap()
        .with_settings(Some(file));

    assert_eq!(space.settings().unwrap(), Set::default());
}
