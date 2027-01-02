//! The layout each app home shows: whether it has each block of Heelr's.

use super::*;

#[test]
fn report_passes_a_shown_layout_that_has_the_panel_and_the_signal() {
    let report = report(&healthy());

    let layout = check(&report, "layout");
    assert_eq!(layout.outcome, Outcome::Ok);
    assert_eq!(
        layout.summary,
        "the layout mine on the machine windows has Heelr's blocks"
    );
    assert_eq!(layout.fix, None);
}

#[test]
fn report_counts_the_app_homes_when_more_than_one_layout_is_whole() {
    let mut files = home_showing(
        None,
        layout_with(&["heelr", "reavr", "heelr-signal"], "heelr"),
    );
    files.extend(home_showing(
        Some("windows"),
        layout_with(&["heelr", "reavr", "heelr-signal"], "heelr"),
    ));
    let install = FakeInstall {
        mods: vec![(None, LOGIC), (Some("windows"), LOGIC)],
        files,
        ..healthy()
    };

    let report = report(&install);

    assert_eq!(
        check(&report, "layout").summary,
        "the layouts of 2 Herdr app homes have Heelr's blocks"
    );
}

#[test]
fn report_says_nothing_of_a_line_an_older_dock_left() {
    let install = FakeInstall {
        files: home_showing(
            Some("windows"),
            layout_with(&["heelr", "reavr", "heelr-signal", "heelr-line"], "heelr"),
        ),
        ..healthy()
    };

    let report = report(&install);

    let layout = check(&report, "layout");
    assert_eq!(layout.outcome, Outcome::Ok);
    assert_eq!(
        layout.summary,
        "the layout mine on the machine windows has Heelr's blocks"
    );
}

#[test]
fn report_warns_about_a_shown_layout_without_heelr() {
    let install = FakeInstall {
        mods: vec![(None, LOGIC)],
        files: home_showing(None, layout_with(&["spaces"], "spaces")),
        ..healthy()
    };

    let report = report(&install);

    let layout = check(&report, "layout");
    assert_eq!(layout.outcome, Outcome::Warn);
    assert_eq!(
        layout.summary,
        "the layout mine on this machine has no Heelr panel or Reavr panel or Heelr signal"
    );
    assert_eq!(layout.fix.as_deref(), Some("heelr dock"));
    assert!(report.ok);
}

#[test]
fn report_names_the_one_block_a_layout_lacks() {
    let summary = |ids: &[&str]| {
        let install = FakeInstall {
            files: home_showing(Some("windows"), layout_with(ids, "heelr")),
            ..healthy()
        };
        check(&report(&install), "layout").summary.clone()
    };

    let summaries = [
        &["heelr", "reavr"],
        &["heelr-signal", "reavr"],
        &["heelr", "heelr-signal"],
    ]
    .map(|ids| summary(ids));

    assert_eq!(
        summaries,
        [
            "the layout mine on the machine windows has no Heelr signal",
            "the layout mine on the machine windows has no Heelr panel",
            "the layout mine on the machine windows has no Reavr panel",
        ]
    );
}

#[test]
fn report_warns_about_a_reavr_panel_with_no_mod_to_draw_it() {
    let mut install = healthy();
    let is_mod = |path: &str| path.starts_with("mods/");
    install.files.retain(|(_, path, _)| !is_mod(path));

    let report = report(&install);

    let layout = check(&report, "layout");
    assert_eq!(
        layout.summary,
        "the layout mine on the machine windows has Reavr's panel, and the app home has no mod reavr"
    );
    let fix =
        "heelr undock --layout mine and then heelr dock --layout mine, on the machine windows";
    assert_eq!(layout.fix.as_deref(), Some(fix));
}

#[test]
fn report_sends_the_engineer_to_the_other_machine_to_dock() {
    let install = FakeInstall {
        files: home_showing(Some("windows"), layout_with(&[], "spaces")),
        ..healthy()
    };

    let report = report(&install);

    assert_eq!(
        check(&report, "layout").fix.as_deref(),
        Some("run `heelr dock` on the machine windows")
    );
}

#[test]
fn report_reads_the_apps_default_layout_when_the_app_home_names_none() {
    let install = FakeInstall {
        mods: vec![(None, LOGIC)],
        files: vec![
            (None, "shared.json", "{}".to_string()),
            (
                None,
                "layouts/main.json",
                layout_with(&["spaces"], "spaces"),
            ),
        ],
        ..healthy()
    };

    let report = report(&install);

    assert_eq!(
        check(&report, "layout").summary,
        "the layout main on this machine has no Heelr panel or Heelr signal"
    );
}

#[test]
fn report_warns_about_the_layout_that_install_layouts_made() {
    let install = FakeInstall {
        mods: vec![(None, LOGIC)],
        files: vec![
            (None, "shared.json", r#"{"layout": "heelr"}"#.to_string()),
            (
                None,
                "layouts/heelr.json",
                layout_with(&["heelr", "reavr", "heelr-signal"], "heelr-tabs"),
            ),
        ],
        ..healthy()
    };

    let report = report(&install);

    let layout = check(&report, "layout");
    assert_eq!(layout.outcome, Outcome::Warn);
    assert_eq!(
        layout.summary,
        "the layout heelr on this machine is the one `just install-layouts` made, with the tab bar heelr-tabs"
    );
    assert_eq!(
        layout.fix.as_deref(),
        Some(
            "switch to another layout, delete layouts/heelr.json and mods/heelr-tabs in the Herdr app home, then heelr dock"
        )
    );
}

#[test]
fn report_warns_about_a_shown_layout_it_cant_read() {
    let unread = |files| {
        let install = FakeInstall { files, ..healthy() };
        let report = report(&install);
        let layout = check(&report, "layout");
        (layout.outcome, layout.summary.clone())
    };

    let found = [
        unread(vec![(
            Some("windows"),
            "shared.json",
            r#"{"layout": "mine"}"#.to_string(),
        )]),
        unread(home_showing(Some("windows"), "not JSON".to_string())),
    ];

    let warned = (
        Outcome::Warn,
        "the layout mine on the machine windows wasn't read".to_string(),
    );
    assert_eq!(found, [warned.clone(), warned]);
}

#[test]
fn report_warns_and_reads_no_layout_when_shared_json_is_unread() {
    let install = FakeInstall {
        files: vec![(
            Some("windows"),
            "layouts/main.json",
            layout_with(&["heelr", "reavr", "heelr-signal"], "heelr"),
        )],
        ..healthy()
    };

    let report = report(&install);

    let layout = check(&report, "layout");
    assert_eq!(layout.outcome, Outcome::Warn);
    assert_eq!(
        layout.summary,
        "shared.json in the app home on the machine windows wasn't read, so the layout it shows isn't known"
    );
    assert_eq!(
        layout.fix.as_deref(),
        Some("start the Herdr app on the machine windows and run `heelr doctor` again")
    );
}

#[test]
fn report_names_every_app_home_whose_layout_has_a_fault() {
    let mut files = home_showing(None, layout_with(&["heelr", "reavr"], "heelr"));
    files.extend(home_showing(Some("windows"), layout_with(&[], "spaces")));
    let install = FakeInstall {
        mods: vec![(None, LOGIC), (Some("windows"), LOGIC)],
        files,
        ..healthy()
    };

    let report = report(&install);

    let layout = check(&report, "layout");
    assert_eq!(
        layout.summary,
        "the layout mine on this machine has no Heelr signal; the layout mine on the machine windows has no Heelr panel or Reavr panel or Heelr signal"
    );
    assert_eq!(
        layout.fix.as_deref(),
        Some("heelr dock, then run `heelr dock` on the machine windows")
    );
}

#[test]
fn report_leaves_out_of_a_warning_the_app_home_whose_layout_is_whole() {
    let mut files = home_showing(
        None,
        layout_with(&["heelr", "reavr", "heelr-signal"], "heelr"),
    );
    files.extend(home_showing(Some("windows"), layout_with(&[], "spaces")));
    let install = FakeInstall {
        mods: vec![(None, LOGIC), (Some("windows"), LOGIC)],
        files,
        ..healthy()
    };

    let report = report(&install);

    assert_eq!(
        check(&report, "layout").summary,
        "the layout mine on the machine windows has no Heelr panel or Reavr panel or Heelr signal"
    );
}

#[test]
fn report_skips_the_layout_when_no_app_home_has_the_panels_mod() {
    let install = FakeInstall {
        mods: vec![],
        ..healthy()
    };

    let report = report(&install);

    let layout = check(&report, "layout");
    assert_eq!(layout.outcome, Outcome::Skipped);
    assert_eq!(
        layout.summary,
        "no Herdr app home has the heelr mod, so no layout was read"
    );
}

#[test]
fn report_reads_the_layout_after_the_mods() {
    let report = report(&healthy());

    let ids: Vec<&str> = report.checks.iter().map(|check| check.id).collect();
    assert_eq!(
        ids,
        [
            "hc-found",
            "hc-version",
            "core-running",
            "hc-machines",
            "cli-reach",
            "mods",
            "review-mod",
            "reavr-mod",
            "layout",
            "agent"
        ]
    );
}
