//! Writing the page, copying it, and turning the report on and off.

use super::*;

#[test]
fn render_leaves_out_an_agents_message_and_folder() {
    let folder = tempfile::tempdir().unwrap();

    let rendered = render(&herd(), folder.path(), Some("sp1"), 0).unwrap();

    let html = fs::read_to_string(rendered.path).unwrap();
    assert!(html.contains("fix-anchors"), "{html}");
    assert!(!html.contains("secret.rs"), "{html}");
}

#[test]
fn render_writes_the_page_into_the_spaces_folder() {
    let folder = tempfile::tempdir().unwrap();

    let rendered = render(&herd(), folder.path(), None, 7).unwrap();

    let path = folder.path().join("spaces").join("sp1").join("report.html");
    assert_eq!(
        rendered,
        Rendered {
            schema: 1,
            space: "sp1".to_string(),
            path: path.clone(),
            at: 7,
            published: None,
            copy_error: None,
        }
    );
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        page(&herd(), folder.path(), None, 7).unwrap().to_html()
    );
    assert_eq!(rendered.to_text(), format!("rendered {}", path.display()));
}

/// Sets a place for the copy of `sp1`'s page that can't be written, and returns it.
fn blocked_copy(state: &Path, shared: &Path) -> PathBuf {
    let to = shared.join("sp1.html");
    fs::create_dir_all(to.join("in-the-way")).unwrap();
    Space::new(state, "sp1")
        .unwrap()
        .report_file()
        .append(&publish_file::Setting {
            at: 0,
            path: Some(to.clone()),
        })
        .unwrap();
    to
}

#[test]
fn render_writes_the_page_and_says_why_when_the_copy_cannot_be_made() {
    let folder = tempfile::tempdir().unwrap();
    let shared = tempfile::tempdir().unwrap();
    let to = blocked_copy(folder.path(), shared.path());

    let rendered = render(&herd(), folder.path(), Some("sp1"), 7).unwrap();

    let copy_error = rendered.copy_error.clone().unwrap();
    assert!(
        copy_error.starts_with(&format!(
            "couldn't copy the progress report to {}: ",
            to.display()
        )),
        "{copy_error}"
    );
    assert_eq!(rendered.published, None);
    assert!(rendered.copy_failed());
    assert!(rendered.path.is_file());
    assert_eq!(
        rendered.to_text(),
        format!("rendered {}\n{copy_error}", rendered.path.display())
    );
}

#[test]
fn turn_on_turns_the_report_on_when_the_copy_cannot_be_made() {
    let folder = tempfile::tempdir().unwrap();
    let shared = tempfile::tempdir().unwrap();
    blocked_copy(folder.path(), shared.path());
    let space = Space::new(folder.path(), "sp1").unwrap();

    let switched = turn_on(&herd(), folder.path(), Some("sp1"), 7).unwrap();

    assert!(is_on(&space).unwrap());
    assert_eq!(switched.published, None);
    assert!(switched.copy_failed());
    let copy_error = switched.copy_error.clone().unwrap();
    assert!(switched.to_text().ends_with(&copy_error), "{copy_error}");
}

#[test]
fn turn_on_says_where_it_copied_the_page() {
    let folder = tempfile::tempdir().unwrap();
    let shared = tempfile::tempdir().unwrap();
    let to = shared.path().join("sp1.html");
    let space = Space::new(folder.path(), "sp1").unwrap();
    space
        .report_file()
        .append(&publish_file::Setting {
            at: 0,
            path: Some(to.clone()),
        })
        .unwrap();

    let switched = turn_on(&herd(), folder.path(), Some("sp1"), 7).unwrap();

    assert_eq!(switched.published, Some(to.clone()));
    assert_eq!(
        switched.to_text(),
        format!(
            "the progress report is on for space sp1: {}, and copied it to {}",
            space.report().display(),
            to.display()
        )
    );
}

#[test]
fn render_shows_only_the_demos_terminals_while_the_space_runs_a_demo() {
    let folder = tempfile::tempdir().unwrap();
    let demo = Demo {
        space: "sp1".to_string(),
        folder: folder.path().join("demo"),
        at: 60_000,
        fake: false,
    };
    let pointer = Space::own(folder.path(), "sp1").unwrap().demo_pointer();
    write_whole(&pointer, &serde_json::to_string(&demo).unwrap()).unwrap();
    let mut hc = herd();
    hc.terminals.push(reporting(
        "t7",
        "working",
        None,
        &[
            (SPACE_LABEL, "sp1"),
            (RUN_LABEL, "alpha"),
            (DEMO_LABEL, "60000"),
        ],
    ));
    hc.terminals.push(reporting(
        "t8",
        "working",
        None,
        &[
            (SPACE_LABEL, "sp1"),
            (RUN_LABEL, "earlier"),
            (DEMO_LABEL, "1"),
        ],
    ));

    let page = page(&hc, folder.path(), Some("sp1"), 60_000).unwrap();

    let names: Vec<_> = page.runs.iter().map(|run| run.name.as_str()).collect();
    assert_eq!(names, ["alpha"]);
    assert_eq!(page.drover, None);
}

#[test]
fn page_leaves_out_a_run_and_a_drover_whose_terminals_have_ended() {
    let folder = tempfile::tempdir().unwrap();
    let mut hc = herd();
    hc.terminals[0].state = Some("finished".to_string());
    hc.terminals[1].state = Some("finished".to_string());

    let page = page(&hc, folder.path(), Some("sp1"), 60_000).unwrap();

    let names: Vec<_> = page.runs.iter().map(|run| run.name.as_str()).collect();
    assert_eq!(names, ["add-tests"]);
    assert_eq!(page.drover, None);
}

#[test]
fn render_replaces_the_page_and_leaves_no_partial_file() {
    let folder = tempfile::tempdir().unwrap();
    let first = render(&herd(), folder.path(), Some("sp1"), 0).unwrap();
    let log = Space::new(folder.path(), "sp1").unwrap().progress();
    log.append(&progress("fix-anchors", 1, "Second pass", None))
        .unwrap();

    let second = render(&herd(), folder.path(), Some("sp1"), 60_000).unwrap();

    let html = fs::read_to_string(&second.path).unwrap();
    assert_eq!(first.path, second.path);
    assert!(html.contains("Second pass"), "{html}");
    let files: Vec<_> = fs::read_dir(second.path.parent().unwrap())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.starts_with("report"))
        .collect();
    assert_eq!(files, ["report.html"]);
}

#[test]
fn is_on_is_false_until_the_report_is_turned_on() {
    let folder = tempfile::tempdir().unwrap();
    let space = Space::new(folder.path(), "sp1").unwrap();

    let on = is_on(&space).unwrap();

    assert!(!on);
}

#[test]
fn turn_on_records_the_turn_and_renders_the_page() {
    let folder = tempfile::tempdir().unwrap();
    let space = Space::new(folder.path(), "sp1").unwrap();

    let switched = turn_on(&herd(), folder.path(), None, 7).unwrap();

    assert_eq!(
        switched,
        Switched {
            schema: 1,
            space: "sp1".to_string(),
            on: true,
            path: Some(space.report()),
            published: None,
            copy_error: None,
        }
    );
    assert!(is_on(&space).unwrap());
    assert_eq!(
        space.report_switch().read::<Switch>().unwrap().records,
        [Switch { at: 7, on: true }]
    );
    assert!(space.report().is_file());
    assert_eq!(
        switched.to_text(),
        format!(
            "the progress report is on for space sp1: {}",
            space.report().display()
        )
    );
}

#[test]
fn turn_off_holds_until_the_report_is_turned_on_again() {
    let folder = tempfile::tempdir().unwrap();
    let space = Space::new(folder.path(), "sp1").unwrap();
    turn_on(&herd(), folder.path(), Some("sp1"), 1).unwrap();

    let switched = turn_off(&herd(), folder.path(), None, 2).unwrap();
    let after_off = is_on(&space).unwrap();
    turn_on(&herd(), folder.path(), Some("sp1"), 3).unwrap();
    let after_on = is_on(&space).unwrap();

    assert_eq!(
        switched,
        Switched {
            schema: 1,
            space: "sp1".to_string(),
            on: false,
            path: None,
            published: None,
            copy_error: None,
        }
    );
    assert!(!after_off);
    assert!(after_on);
    assert_eq!(
        switched.to_text(),
        "the progress report is off for space sp1"
    );
}

#[test]
fn turn_off_leaves_the_page_where_it_is() {
    let folder = tempfile::tempdir().unwrap();
    let space = Space::new(folder.path(), "sp1").unwrap();
    turn_on(&herd(), folder.path(), Some("sp1"), 1).unwrap();

    turn_off(&herd(), folder.path(), Some("sp1"), 2).unwrap();

    assert!(space.report().is_file());
}

#[test]
fn turn_on_in_one_space_leaves_another_off() {
    let folder = tempfile::tempdir().unwrap();

    turn_on(&herd(), folder.path(), Some("sp1"), 1).unwrap();

    assert!(!is_on(&Space::new(folder.path(), "sp2").unwrap()).unwrap());
}

#[test]
fn utc_formats_a_time_as_a_date_and_minute() {
    assert_eq!(utc(0), "1970-01-01 00:00 UTC");
    assert_eq!(utc(951_782_399_999), "2000-02-28 23:59 UTC");
    assert_eq!(utc(951_782_400_000), "2000-02-29 00:00 UTC");
    assert_eq!(utc(1_709_251_199_000), "2024-02-29 23:59 UTC");
    assert_eq!(utc(1_709_251_200_000), "2024-03-01 00:00 UTC");
    assert_eq!(utc(1_767_225_599_000), "2025-12-31 23:59 UTC");
    assert_eq!(utc(1_795_000_380_000), "2026-11-18 11:13 UTC");
}
