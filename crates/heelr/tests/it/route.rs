//! Plans a space's drover route with the built `heelr`, as a drover's terminal and the
//! engineer's do.

use std::fs;
use std::path::PathBuf;

use serde_json::{Value, json};

use crate::common::{HEELR, Herd, SPACE};

/// A herd whose space has a state folder, as `heelr up` makes it, and its drover's terminal.
fn space() -> (Herd, PathBuf, String) {
    let herd = Herd::start();
    let folder = herd.state().join("spaces").join(SPACE);
    fs::create_dir_all(&folder).unwrap();
    let drover = herd.terminal(&[("herdr.space", SPACE), ("heelr.role", "drover")]);
    (herd, folder, drover)
}

#[test]
fn a_drover_plans_three_steps_and_the_file_and_the_journal_hold_them() {
    let (herd, folder, drover) = space();
    let route = |args: &[&str]| -> Value {
        let args = [&["route"], args, &["--json"]].concat();
        let output = herd.as_terminal(&drover, herd.home.path(), HEELR, &args);
        assert!(output.status.success(), "{args:?}: {output:?}");
        serde_json::from_slice(&output.stdout).unwrap()
    };

    let about = "Make an anchor follow its line.";
    route(&[
        "set", "--title", "Anchors", "--about", about, "--base", "main",
    ]);
    route(&["add", "docs", "Document `anchors`"]);
    route(&["add", "parse", "- [DONE] `x`: Parse", "--first"]);
    let done_when = ["--done-when", "line 10 shows on line 12"];
    route(
        &[
            &["add", "move", "Move an anchor", "--after", "parse"],
            &done_when[..],
        ]
        .concat(),
    );
    route(&["next", "parse"]);
    route(&[
        "note",
        "The engineer chose to\nparse first",
        "--step",
        "parse",
    ]);
    let shown = route(&["done", "parse"]);

    assert_eq!(
        fs::read_to_string(folder.join("route.md")).unwrap(),
        "# Anchors\n\nMake an anchor follow its line.\n\nbase: main\nnext: move\n\n\
         - [DONE] `parse`: - [DONE] `x`: Parse\n\
         - `move`: Move an anchor\n  - done when: line 10 shows on line 12\n\
         - `docs`: Document `anchors`\n"
    );
    assert_eq!(shown["schema"], 1);
    assert_eq!(shown["position"], "1 of 3 steps done. `move` is next.");
    assert_eq!(shown["steps"][0]["marker"], "done");
    assert_eq!(
        shown["steps"][1],
        json!({
            "id": "move",
            "title": "Move an anchor",
            "marker": null,
            "run": null,
            "done_when": "line 10 shows on line 12",
            "stage": null,
            "approved": null,
        })
    );
    assert_eq!(shown["health"], Value::Null);
    let journal = route(&["journal"]);
    let entries = journal["entries"].as_array().unwrap();
    let did: Vec<_> = entries
        .iter()
        .map(|it| it["did"].as_str().unwrap())
        .collect();
    assert_eq!(did, ["set", "add", "add", "add", "next", "note", "done"]);
    assert!(entries.iter().all(|entry| entry["role"] == "drover"));
    assert_eq!(entries[5]["note"], "The engineer chose to\nparse first");
}

#[test]
fn heelr_processes_that_write_at_once_lose_nothing() {
    let (herd, folder, drover) = space();
    let set = [
        "route", "set", "--title", "T", "--about", "A", "--base", "main",
    ];
    let made = herd.as_terminal(&drover, herd.home.path(), HEELR, &set);
    assert!(made.status.success(), "{made:?}");
    let ids: Vec<String> = (0..8).map(|n| format!("step-{n}")).collect();

    let writers: Vec<_> = ids
        .iter()
        .map(|id| {
            let mut heelr = herd.command(HEELR);
            heelr.args(["route", "add", id, "Do it", "--space", SPACE]);
            heelr.stdout(std::process::Stdio::null()).spawn().unwrap()
        })
        .collect();
    for mut writer in writers {
        assert!(writer.wait().unwrap().success());
    }

    let route = fs::read_to_string(folder.join("route.md")).unwrap();
    let journal = fs::read_to_string(folder.join("journal.jsonl")).unwrap();
    for id in &ids {
        assert_eq!(
            route.matches(&format!("- `{id}`: Do it\n")).count(),
            1,
            "{route}"
        );
        assert!(journal.contains(&format!("\"step\":\"{id}\"")), "{journal}");
    }
}

#[test]
fn route_commands_that_write_refuse_a_workers_terminal_and_the_ones_that_read_do_not() {
    let (herd, folder, drover) = space();
    let worker = herd.terminal(&[("herdr.space", SPACE), ("heelr.role", "worker")]);
    let run = |terminal: &str, args: &[&str]| {
        let args = [&["route"], args].concat();
        herd.as_terminal(terminal, herd.home.path(), HEELR, &args)
    };
    let set = ["set", "--title", "T", "--about", "A", "--base", "main"];
    assert!(run(&drover, &set).status.success());
    assert!(run(&drover, &["add", "a", "A"]).status.success());
    let before = fs::read_to_string(folder.join("route.md")).unwrap();

    for args in [
        &["set", "--title", "U"][..],
        &["add", "b", "B"],
        &["edit", "a", "--title", "B"],
        &["move", "a", "--first"],
        &["remove", "a"],
        &["next", "a"],
        &["done", "a"],
        &["note", "why"],
    ] {
        let refused = run(&worker, args);

        let error = String::from_utf8(refused.stderr).unwrap();
        let expected = format!(
            "`heelr route {}` runs only in the engineer's terminal",
            args[0]
        );
        assert!(!refused.status.success(), "{args:?}");
        assert!(error.contains(&expected), "{args:?}: {error}");
    }
    assert!(run(&worker, &["show"]).status.success());
    assert!(run(&worker, &["journal"]).status.success());
    assert_eq!(fs::read_to_string(folder.join("route.md")).unwrap(), before);
}
