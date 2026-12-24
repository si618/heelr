use std::assert_matches;
use std::fs;

use serde_json::json;

use super::*;
use crate::demo::fixture::{as_kept_reflector, kept};
use crate::error::error_of;
use crate::reflect::fixture::{
    AT, as_reflector, finished as is_done, for_reflector, in_terminal, sp1, state, suggested,
};

fn note<'a>(learnings: &'a [String], digest: &'a [String]) -> Note<'a> {
    Note {
        target: About::Repository,
        place: "AGENTS.md",
        summary: "It doesn't say how to run the tests.",
        change: "Add a line that names `just test`.",
        learnings,
        digest,
    }
}

fn ids(ids: &[&str]) -> Vec<String> {
    ids.iter().map(ToString::to_string).collect()
}

#[test]
fn suggest_records_the_suggestion_with_its_reflection_and_what_it_cites() {
    let state = state();
    let space = sp1(state.path());
    for_reflector(&space, 3, &["L2", "L4"], 2);
    let (learnings, digest) = (ids(&["L4"]), ids(&["D2"]));

    let suggested = suggest(
        &as_reflector("3"),
        state.path(),
        note(&learnings, &digest),
        7,
    )
    .unwrap();

    assert_eq!(suggested.to_text(), "recorded suggestion 3.1");
    let line = fs::read_to_string(space.suggestions().path()).unwrap();
    let written: serde_json::Value = serde_json::from_str(&line).unwrap();
    assert_eq!(
        written,
        json!({
            "record": "suggestion", "id": "3.1", "reflection": 3, "at": 7,
            "target": "repository", "where": "AGENTS.md",
            "summary": "It doesn't say how to run the tests.",
            "change": "Add a line that names `just test`.",
            "learnings": ["L4"], "digest": ["D2"],
        })
    );
}

#[test]
fn suggest_numbers_the_suggestions_of_each_reflection_from_1() {
    let state = state();
    let space = sp1(state.path());
    for_reflector(&space, 2, &["L1"], 0);
    suggested(&space, "1.1", 1);
    let cited = ids(&["L1"]);
    let hc = as_reflector("2");

    let first = suggest(&hc, state.path(), note(&cited, &[]), AT).unwrap();
    let second = suggest(&hc, state.path(), note(&cited, &[]), AT).unwrap();

    assert_eq!(
        [first.suggestion.id, second.suggestion.id],
        ["2.1".to_string(), "2.2".to_string()]
    );
}

#[test]
fn suggest_takes_one_that_cites_the_digest_alone() {
    let state = state();
    for_reflector(&sp1(state.path()), 1, &[], 1);
    let cited = ids(&["D1"]);

    let suggested = suggest(&as_reflector("1"), state.path(), note(&[], &cited), AT).unwrap();

    assert_eq!(suggested.suggestion.digest, ["D1"]);
}

#[test]
fn suggest_refuses_one_that_cites_nothing_and_records_nothing() {
    let state = state();
    let space = sp1(state.path());
    for_reflector(&space, 1, &["L1"], 1);

    let result = suggest(&as_reflector("1"), state.path(), note(&[], &[]), AT);

    assert_eq!(
        format!("{:#}", result.unwrap_err()),
        "pass --learning with a learning's id, or --digest with the id of a line of the digest: the suggestion cites nothing"
    );
    assert!(!space.suggestions().path().exists());
}

#[test]
fn suggest_refuses_one_that_cites_what_the_reflection_does_not_hold() {
    let state = state();
    let space = sp1(state.path());
    for_reflector(&space, 2, &["L1", "L3"], 2);
    // `L2` is another reflection's learning, and the digest's last line is `D2`.
    let (learnings, digest) = (ids(&["L1", "L2"]), ids(&["D0", "D2", "D3"]));

    let result = suggest(
        &as_reflector("2"),
        state.path(),
        note(&learnings, &digest),
        AT,
    );

    assert_eq!(
        result.unwrap_err().to_string(),
        "reflection 2 doesn't hold L2, D0, D3: it holds the learnings L1, L3, and the digest's lines D1 to D2"
    );
    assert!(!space.suggestions().path().exists());
}

#[test]
fn not_citable_says_what_a_reflection_with_no_learnings_or_no_digest_holds() {
    let held = |learnings: &[&str], digest| {
        let error = Error::NotCitable {
            n: 1,
            ids: ids(&["L9"]),
            learnings: ids(learnings),
            digest,
        };
        error.to_string()
    };

    let said = [held(&[], 0), held(&[], 2), held(&["L1"], 0)];

    assert_eq!(
        said,
        [
            "reflection 1 doesn't hold L9: it holds nothing to cite",
            "reflection 1 doesn't hold L9: it holds no learning, and the digest's lines D1 to D2",
            "reflection 1 doesn't hold L9: it holds the learnings L1, and no digest line",
        ]
    );
}

#[test]
fn suggest_and_done_refuse_a_reflection_that_is_done() {
    let state = state();
    let space = sp1(state.path());
    for_reflector(&space, 1, &["L1"], 0);
    is_done(&space, 1);
    let cited = ids(&["L1"]);
    let hc = as_reflector("1");

    let late = suggest(&hc, state.path(), note(&cited, &[]), AT);
    let again = done(&hc, state.path(), AT);

    assert_matches!(error_of(&late), Some(Error::ReflectionDone { n: 1 }));
    assert_matches!(error_of(&again), Some(Error::ReflectionDone { n: 1 }));
    assert_eq!(records(&space).unwrap().len(), 1);
}

#[test]
fn suggest_and_done_refuse_every_role_but_a_reflector() {
    let cited = ids(&["L1"]);
    for role in [None, Some("drover"), Some("worker"), Some("reviewer")] {
        let state = state();
        let space = sp1(state.path());
        for_reflector(&space, 1, &["L1"], 0);
        let hc = in_terminal(role);

        let suggested = suggest(&hc, state.path(), note(&cited, &[]), AT);
        let done = done(&hc, state.path(), AT);

        assert_matches!(
            error_of(&suggested),
            Some(Error::WrongRole { .. }),
            "{role:?}: {suggested:?}"
        );
        assert_matches!(
            error_of(&done),
            Some(Error::WrongRole { .. }),
            "{role:?}: {done:?}"
        );
        assert!(!space.suggestions().path().exists(), "{role:?}");
    }
}

#[test]
fn done_refuses_a_terminal_whose_label_names_no_reflection_for_a_reflector() {
    let state = state();
    let space = sp1(state.path());
    // Reflection 1 was written for a person, so no reflector reads it.
    space
        .reflections()
        .append(&json!({ "n": 1, "at": AT, "learnings": [] }))
        .unwrap();

    for label in ["1", "2", "one"] {
        let result = done(&as_reflector(label), state.path(), AT);

        assert_matches!(
            error_of(&result),
            Some(Error::NoReflectionLabel),
            "{label}: {result:?}"
        );
    }
}

#[test]
fn done_records_it_and_counts_the_reflections_own_suggestions() {
    let state = state();
    let space = sp1(state.path());
    for_reflector(&space, 2, &["L1"], 0);
    suggested(&space, "1.1", 1);
    suggested(&space, "2.1", 2);

    let finished = done(&as_reflector("2"), state.path(), 8).unwrap();

    assert_eq!(
        finished.to_text(),
        "reflection 2 is done, with 1 suggestion"
    );
    assert_eq!(
        records(&space).unwrap().last(),
        Some(&Record::Done {
            reflection: 2,
            at: 8
        })
    );
}

#[test]
fn waiting_leaves_out_the_suggestions_the_engineer_was_shown() {
    let state = state();
    let space = sp1(state.path());
    suggested(&space, "1.1", 1);
    space
        .suggestions()
        .append(&json!({ "record": "shown", "suggestions": ["1.1"], "at": AT }))
        .unwrap();
    suggested(&space, "1.2", 1);

    let waiting = waiting(&space).unwrap();

    let waiting: Vec<&str> = waiting.iter().map(|it| it.id.as_str()).collect();
    assert_eq!(waiting, ["1.2"]);
}

#[test]
fn suggest_from_the_reflector_of_a_demo_that_ended_records_in_what_was_kept() {
    let state = state();
    let demo = kept(state.path(), 60_000);
    for_reflector(&demo, 1, &["L1"], 0);
    let cited = ids(&["L1"]);

    suggest(
        &as_kept_reflector(60_000),
        state.path(),
        note(&cited, &[]),
        AT,
    )
    .unwrap();

    assert_eq!(waiting(&demo).unwrap()[0].id, "1.1");
    assert!(!state.path().join("spaces").join("heelr-demo-fake").exists());
}

#[test]
fn suggest_refuses_when_the_demo_its_reflector_reads_is_gone() {
    let state = state();
    let cited = ids(&["L1"]);

    let result = suggest(
        &as_kept_reflector(60_000),
        state.path(),
        note(&cited, &[]),
        AT,
    );

    assert_matches!(error_of(&result), Some(Error::NoKeptDemo));
}
