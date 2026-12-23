use std::assert_matches;

use super::*;
use crate::demo::fixture::kept;
use crate::error::error_of;
use crate::hc::fake::{FakeHc, terminal};
use crate::hc::{REFLECTION_LABEL, ROLE_LABEL, SPACE_LABEL};
use crate::reflect::fixture::{
    AT, finished as is_done, for_reflector, in_terminal, learned, sp1, state, suggested,
};

/// Runs `heelr reflect show` in `hc`.
fn shown(hc: &FakeHc, root: &Path, n: Option<u32>) -> Shown {
    show(hc, root, Of::Space(None), n).unwrap()
}

/// Runs `heelr reflect show` in `hc` as text, and gives what it printed.
fn printed(hc: &FakeHc, root: &Path, n: Option<u32>) -> String {
    let mut out = Vec::new();
    print(hc, root, Of::Space(None), n, AT, &mut out).unwrap();
    String::from_utf8(out).unwrap()
}

/// The ids of the suggestions in `space` that the engineer hasn't been shown.
fn waiting_ids(space: &Space) -> Vec<String> {
    let waiting = waiting(space).unwrap();
    waiting.into_iter().map(|it| it.id).collect()
}

/// An output that fails: at the first write, or only once it's flushed.
struct Closed {
    takes_writes: bool,
}

impl Write for Closed {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if self.takes_writes {
            return Ok(bytes.len());
        }
        Err(std::io::ErrorKind::BrokenPipe.into())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Err(std::io::ErrorKind::BrokenPipe.into())
    }
}

#[test]
fn show_prints_each_suggestion_with_its_target_place_change_and_what_it_cites() {
    let state = state();
    let space = sp1(state.path());
    for_reflector(&space, 1, &["L1"], 1);
    suggested(&space, "1.1", 1);
    is_done(&space, 1);

    let shown = shown(&in_terminal(None), state.path(), None);

    assert_eq!(
        shown.to_text(),
        format!(
            concat!(
                "reflection 1: 1 suggestion\n",
                "  1.1 `repository`, AGENTS.md: 1.1 is wrong\n",
                "    change: change 1.1\n",
                "    cites: L1, D1\n",
                "  the reflection is in {}",
            ),
            space.reflection(1).display()
        )
    );
}

#[test]
fn show_says_how_far_each_reflector_got() {
    let state = state();
    let space = sp1(state.path());
    for n in 1..=3 {
        for_reflector(&space, n, &[], 0);
    }
    is_done(&space, 2);
    let mut hc = in_terminal(None);
    // A reflector that's done keeps its tab until the engineer closes it.
    for (address, n) in [("t4", "2"), ("t5", "3")] {
        hc.terminals.push(terminal(
            address,
            &[
                (SPACE_LABEL, "sp1"),
                (ROLE_LABEL, "reflector"),
                (REFLECTION_LABEL, n),
            ],
        ));
    }

    let shown = shown(&hc, state.path(), None);

    assert_eq!(
        shown.to_text(),
        concat!(
            "reflection 1: 0 suggestions, and its reflector didn't finish, so the next reflection covers the same learnings\n\n",
            "reflection 2: 0 suggestions\n\n",
            "reflection 3: 0 suggestions so far, and its reflector still reads in terminal t5",
        )
    );
}

#[test]
fn show_gives_its_json_the_records_fields_and_a_state() {
    let state = state();
    let space = sp1(state.path());
    for_reflector(&space, 1, &["L1"], 1);
    suggested(&space, "1.1", 1);

    let shown = shown(&in_terminal(None), state.path(), None);

    assert_eq!(
        serde_json::to_value(&shown).unwrap(),
        serde_json::json!({
            "schema": 1, "space": "sp1", "demo": null,
            "reflections": [{
                "n": 1, "at": AT, "path": space.reflection(1), "learnings": ["L1"],
                "state": "unfinished",
                "suggestions": [{
                    "id": "1.1", "reflection": 1, "at": AT, "target": "repository",
                    "where": "AGENTS.md", "summary": "1.1 is wrong", "change": "change 1.1",
                    "learnings": ["L1"], "digest": ["D1"],
                }],
            }],
        })
    );
}

#[test]
fn show_of_one_reflection_leaves_out_the_others_and_refuses_one_no_reflector_reads() {
    let state = state();
    let space = sp1(state.path());
    for_reflector(&space, 1, &[], 0);
    for_reflector(&space, 2, &[], 0);
    space
        .reflections()
        .append(&serde_json::json!({ "n": 3, "at": AT, "learnings": [] }))
        .unwrap();
    let hc = in_terminal(None);

    let second = shown(&hc, state.path(), Some(2));
    let for_a_person = show(&hc, state.path(), Of::Space(None), Some(3));

    let numbers: Vec<u32> = second.reflections.iter().map(|it| it.n).collect();
    assert_eq!(numbers, [2]);
    assert_matches!(
        error_of(&for_a_person),
        Some(Error::NoReflection { n: 3, .. })
    );
}

#[test]
fn show_says_how_to_start_a_reflector_when_none_has_read_the_space() {
    let state = state();

    let shown = shown(&in_terminal(None), state.path(), None);

    assert_eq!(
        shown.to_text(),
        "no reflector has read space sp1: `heelr reflect --read --space sp1` starts one"
    );
}

#[test]
fn print_in_the_engineers_terminal_marks_what_it_printed_as_shown() {
    let state = state();
    let space = sp1(state.path());
    for_reflector(&space, 1, &["L1"], 1);
    for_reflector(&space, 2, &["L1"], 1);
    suggested(&space, "1.1", 1);
    suggested(&space, "2.1", 2);
    let hc = in_terminal(None);

    let text = printed(&hc, state.path(), Some(1));

    let found = shown(&hc, state.path(), Some(1));
    assert_eq!(text, format!("{}\n", found.to_text()));
    assert_eq!(waiting_ids(&space), ["2.1"]);
}

#[test]
fn print_marks_nothing_when_its_output_cannot_be_written() {
    for takes_writes in [false, true] {
        let state = state();
        let space = sp1(state.path());
        for_reflector(&space, 1, &["L1"], 1);
        suggested(&space, "1.1", 1);
        let mut out = Closed { takes_writes };

        let result = print(
            &in_terminal(None),
            state.path(),
            Of::Space(None),
            None,
            AT,
            &mut out,
        );

        assert_matches!(
            error_of(&result),
            Some(Error::Print { .. }),
            "takes writes: {takes_writes}: {result:?}"
        );
        assert_eq!(waiting_ids(&space), ["1.1"], "takes writes: {takes_writes}");
    }
}

#[test]
fn show_and_the_drovers_print_mark_nothing() {
    let state = state();
    let space = sp1(state.path());
    for_reflector(&space, 1, &["L1"], 1);
    suggested(&space, "1.1", 1);

    shown(&in_terminal(None), state.path(), None);
    let after_show = waiting_ids(&space).len();
    printed(&in_terminal(Some("drover")), state.path(), None);
    let after_the_drover = waiting_ids(&space).len();

    assert_eq!([after_show, after_the_drover], [1, 1]);
}

#[test]
fn print_records_nothing_when_nothing_waits() {
    let state = state();
    let space = sp1(state.path());
    for_reflector(&space, 1, &["L1"], 1);
    suggested(&space, "1.1", 1);
    let hc = in_terminal(None);

    printed(&hc, state.path(), None);
    printed(&hc, state.path(), None);

    assert_eq!(records(&space).unwrap().len(), 2);
}

#[test]
fn show_refuses_every_role_but_the_drover() {
    for role in ["worker", "reviewer", "verifier", "reflector"] {
        let state = state();

        let result = show(
            &in_terminal(Some(role)),
            state.path(),
            Of::Space(None),
            None,
        );

        assert_matches!(error_of(&result), Some(Error::EngineerOrRole { command, .. }) if *command == "heelr reflect show", "{role}: {result:?}");
    }
}

#[test]
fn show_of_a_demo_prints_the_newest_one_a_reflector_read_and_marks_it_shown() {
    let state = state();
    for (at, id) in [(60_000, "1.1"), (120_000, "1.2")] {
        let demo = kept(state.path(), at);
        for_reflector(&demo, 1, &["L1"], 1);
        suggested(&demo, id, 1);
        is_done(&demo, 1);
    }
    kept(state.path(), 180_000);
    let mut out = Vec::new();

    print(
        &in_terminal(None),
        state.path(),
        Of::Demo(None),
        None,
        AT,
        &mut out,
    )
    .unwrap();

    let text = String::from_utf8(out).unwrap();
    assert!(
        text.starts_with("the demo of 1970-01-01 00:02 UTC, in space heelr-demo-fake\n\nreflection 1: 1 suggestion"),
        "{text}"
    );
    assert!(text.contains("1.2 is wrong"), "{text}");
    assert_eq!(
        waiting_ids(&kept(state.path(), 120_000)),
        Vec::<String>::new()
    );
    assert_eq!(waiting_ids(&kept(state.path(), 60_000)), ["1.1"]);
}

#[test]
fn show_of_a_demo_named_by_its_start_prints_that_one() {
    let state = state();
    for (at, id) in [(60_000, "1.1"), (120_000, "1.2")] {
        let demo = kept(state.path(), at);
        for_reflector(&demo, 1, &["L1"], 1);
        suggested(&demo, id, 1);
    }

    let shown = show(
        &in_terminal(None),
        state.path(),
        Of::Demo(Some(60_000)),
        None,
    )
    .unwrap();

    assert_eq!(shown.demo, Some(60_000));
    assert_eq!(shown.reflections[0].suggestions[0].id, "1.1");
}

#[test]
fn show_refuses_a_demo_that_is_not_kept() {
    let state = state();

    for of in [Of::Demo(None), Of::Demo(Some(7))] {
        let result = show(&in_terminal(None), state.path(), of, None);

        assert_matches!(error_of(&result), Some(Error::NoKeptDemo), "{of:?}");
    }
}

#[test]
fn show_of_a_space_leaves_out_a_demo_that_ended_in_it() {
    let state = state();
    let demo = kept(state.path(), 60_000);
    for_reflector(&demo, 1, &["L1"], 1);
    suggested(&demo, "1.1", 1);

    let result = show(
        &in_terminal(None),
        state.path(),
        Of::Space(Some("heelr-demo-fake")),
        None,
    );

    assert_matches!(error_of(&result), Some(Error::NoSpaceState { .. }));
}

#[test]
fn show_of_a_demo_no_reflector_read_says_so_and_how_to_read_what_it_learned() {
    let state = state();
    learned(&kept(state.path(), 60_000), "L1", None, None);

    let shown = show(&in_terminal(None), state.path(), Of::Demo(None), None).unwrap();

    assert_eq!(
        shown.to_text(),
        "no reflector has read the demo of 1970-01-01 00:01 UTC: `heelr state --demo 60000 --file learnings.jsonl` prints what it learned"
    );
}

#[test]
fn show_of_a_demo_whose_reflector_did_not_finish_promises_no_later_reflection() {
    let state = state();
    let demo = kept(state.path(), 60_000);
    learned(&demo, "L1", None, None);
    for_reflector(&demo, 1, &["L1"], 0);

    let shown = show(&in_terminal(None), state.path(), Of::Demo(None), None).unwrap();

    assert_eq!(
        shown.to_text().lines().last(),
        Some(
            "reflection 1: 0 suggestions, and its reflector didn't finish: `heelr state --demo 60000 --file learnings.jsonl` prints what it learned"
        )
    );
}

#[test]
fn show_of_a_demo_that_learned_nothing_names_the_file_that_is_there() {
    let state = state();
    let demo = kept(state.path(), 60_000);
    let shown = || show(&in_terminal(None), state.path(), Of::Demo(None), None).unwrap();

    let empty = shown().to_text();
    demo.news().append(&"failed").unwrap();
    let unread = shown().to_text();
    for_reflector(&demo, 1, &[], 1);
    let unfinished = shown().to_text();

    let news = ": `heelr state --demo 60000 --file news.jsonl` prints the news of its runs";
    let no_reflector = "no reflector has read the demo of 1970-01-01 00:01 UTC";
    assert_eq!(empty, no_reflector);
    assert_eq!(unread, format!("{no_reflector}{news}"));
    assert!(
        unfinished.ends_with(&format!("its reflector didn't finish{news}")),
        "{unfinished}"
    );
}
