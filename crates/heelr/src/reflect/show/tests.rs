use super::*;
use crate::hc::fake::{FakeHc, terminal};
use crate::hc::{REFLECTION_LABEL, ROLE_LABEL, SPACE_LABEL};
use crate::reflect::fixture::{
    AT, finished as is_done, for_reflector, in_terminal, sp1, state, suggested,
};

/// Runs `heelr reflect show` in `hc`.
fn shown(hc: &FakeHc, root: &Path, n: Option<u32>, as_text: bool) -> Shown {
    show(hc, root, None, n, as_text, AT).unwrap()
}

#[test]
fn show_prints_each_suggestion_with_its_target_place_change_and_what_it_cites() {
    let state = state();
    let space = sp1(state.path());
    for_reflector(&space, 1, &["L1"], 1);
    suggested(&space, "1.1", 1);
    is_done(&space, 1);

    let shown = shown(&in_terminal(None), state.path(), None, true);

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

    let shown = shown(&hc, state.path(), None, true);

    assert_eq!(
        shown.to_text(),
        concat!(
            "reflection 1: 0 suggestions, and its reflector ended before it was done, so the next reflection covers the same learnings\n\n",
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

    let shown = shown(&in_terminal(None), state.path(), None, false);

    assert_eq!(
        serde_json::to_value(&shown).unwrap(),
        serde_json::json!({
            "schema": 1, "space": "sp1",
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

    let second = shown(&hc, state.path(), Some(2), true);
    let for_a_person = show(&hc, state.path(), None, Some(3), true, AT);

    let numbers: Vec<u32> = second.reflections.iter().map(|it| it.n).collect();
    assert_eq!(numbers, [2]);
    assert!(
        matches!(&for_a_person, Err(Error::NoReflection { n: 3, .. })),
        "{for_a_person:?}"
    );
}

#[test]
fn show_says_how_to_start_a_reflector_when_none_has_read_the_space() {
    let state = state();

    let shown = shown(&in_terminal(None), state.path(), None, true);

    assert_eq!(
        shown.to_text(),
        "no reflector has read space sp1: `heelr reflect --read --space sp1` starts one"
    );
}

#[test]
fn show_in_the_engineers_terminal_marks_what_it_printed_as_shown() {
    let state = state();
    let space = sp1(state.path());
    for_reflector(&space, 1, &["L1"], 1);
    for_reflector(&space, 2, &["L1"], 1);
    suggested(&space, "1.1", 1);
    suggested(&space, "2.1", 2);

    shown(&in_terminal(None), state.path(), Some(1), true);

    let waiting: Vec<String> = waiting(&space)
        .unwrap()
        .into_iter()
        .map(|it| it.id)
        .collect();
    assert_eq!(waiting, ["2.1"]);
}

#[test]
fn show_marks_nothing_as_json_or_for_the_drover() {
    let state = state();
    let space = sp1(state.path());
    for_reflector(&space, 1, &["L1"], 1);
    suggested(&space, "1.1", 1);

    shown(&in_terminal(None), state.path(), None, false);
    let after_json = waiting(&space).unwrap().len();
    shown(&in_terminal(Some("drover")), state.path(), None, true);
    let after_the_drover = waiting(&space).unwrap().len();

    assert_eq!([after_json, after_the_drover], [1, 1]);
}

#[test]
fn show_records_nothing_when_nothing_waits() {
    let state = state();
    let space = sp1(state.path());
    for_reflector(&space, 1, &["L1"], 1);
    suggested(&space, "1.1", 1);
    let hc = in_terminal(None);

    shown(&hc, state.path(), None, true);
    shown(&hc, state.path(), None, true);

    assert_eq!(records(&space).unwrap().len(), 2);
}

#[test]
fn show_refuses_every_role_but_the_drover() {
    for role in ["worker", "reviewer", "verifier", "reflector"] {
        let state = state();

        let result = show(&in_terminal(Some(role)), state.path(), None, None, true, AT);

        assert!(
            matches!(&result, Err(Error::EngineerOrRole { command, .. }) if *command == "heelr reflect show"),
            "{role}: {result:?}"
        );
    }
}
