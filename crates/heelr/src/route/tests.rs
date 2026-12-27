use std::thread;

use tempfile::TempDir;

use super::*;
use crate::error::error_of;
use crate::git::fixture::{repository, run as git};
use crate::hc::fake::{FakeHc, terminal};
use crate::hc::{ROLE_LABEL, RUN_LABEL, SPACE_LABEL};
use crate::run::Progress;
use crate::watch::{Kind, News};

/// A state folder that holds space `sp1`, and no route.
fn state() -> TempDir {
    let state = tempfile::tempdir().unwrap();
    fs::create_dir_all(state.path().join("spaces").join("sp1")).unwrap();
    state
}

fn sp1(root: &Path) -> Space {
    Space::new(root, "sp1").unwrap()
}

/// This process runs in terminal `t2` of space `sp1`, as `role`.
fn in_terminal(role: Option<&str>) -> FakeHc {
    let mut labels = vec![(SPACE_LABEL, "sp1")];
    labels.extend(role.map(|role| (ROLE_LABEL, role)));
    FakeHc {
        own_address: Some("t2".to_string()),
        terminals: vec![terminal("t2", &labels)],
        ..FakeHc::default()
    }
}

fn drover() -> FakeHc {
    in_terminal(Some("drover"))
}

/// [`super::change`], run in `folder`.
fn change(
    hc: &FakeHc,
    root: &Path,
    named: Option<&str>,
    folder: &Path,
    change: &Change<'_>,
    at: u64,
) -> anyhow::Result<Shown> {
    super::change(hc, root, named, || Ok(folder.to_path_buf()), change, at)
}

/// Makes `change` as the drover of `sp1`, at 7.
fn made(root: &Path, change: Change<'_>) -> anyhow::Result<Shown> {
    self::change(&drover(), root, None, root, &change, 7)
}

const HEAD: Change<'static> = Change::Set {
    title: Some("Anchors"),
    about: Some("Make anchors follow their lines."),
    base: Some("main"),
};

const NO_BASE: Change<'static> = Change::Set {
    title: Some("Anchors"),
    about: Some("Move them."),
    base: None,
};

fn add<'a>(id: &'a str, title: &'a str, place: Place<'a>) -> Change<'a> {
    Change::Add {
        id,
        title,
        done_when: None,
        place,
    }
}

/// A state folder whose route has the steps `a`, `b`, and `c`, with `next` next.
fn planned(next: Option<&str>) -> TempDir {
    let state = state();
    made(state.path(), HEAD).unwrap();
    for id in ["a", "b", "c"] {
        made(state.path(), add(id, "Do it", Place::Last)).unwrap();
    }
    made(state.path(), Change::Next { id: next }).unwrap();
    state
}

fn ids(shown: &Shown) -> Vec<&str> {
    shown.steps.iter().map(|step| step.id.as_str()).collect()
}

fn text(root: &Path) -> String {
    fs::read_to_string(sp1(root).route()).unwrap()
}

fn entries(root: &Path) -> Vec<Entry> {
    sp1(root).journal().read().unwrap().records
}

/// Why `result` failed, as its [`Error`] says it.
fn refusal<T>(result: &anyhow::Result<T>) -> String {
    error_of(result).unwrap().to_string()
}

#[test]
fn change_writes_the_route_and_what_changed_to_the_journal() {
    let state = state();
    let root = state.path();

    made(root, HEAD).unwrap();
    let step = Change::Add {
        id: "parse",
        title: "Parse anchors",
        done_when: Some("a test reads one"),
        place: Place::Last,
    };
    made(root, step).unwrap();
    let shown = made(root, Change::Next { id: Some("parse") }).unwrap();

    assert_eq!(
        text(root),
        "# Anchors\n\nMake anchors follow their lines.\n\nbase: main\nnext: parse\n\n\
         - `parse`: Parse anchors\n  - done when: a test reads one\n"
    );
    let drover = Some(Role::Drover);
    assert_eq!(
        entries(root),
        [
            Entry {
                title: Some("Anchors".to_string()),
                about: Some("Make anchors follow their lines.".to_string()),
                base: Some("main".to_string()),
                ..Entry::new(7, drover.clone(), Did::Set, None)
            },
            Entry {
                title: Some("Parse anchors".to_string()),
                done_when: Some("a test reads one".to_string()),
                place: Some(1),
                ..Entry::new(7, drover.clone(), Did::Add, Some("parse"))
            },
            Entry {
                next: Some("parse".to_string()),
                ..Entry::new(7, drover, Did::Next, None)
            },
        ]
    );
    assert_eq!(
        shown,
        show(&in_terminal(Some("worker")), root, None).unwrap()
    );
}

#[test]
fn set_changes_only_what_it_is_given_and_keeps_the_steps() {
    let state = planned(Some("b"));
    let before = text(state.path());

    let title = Change::Set {
        title: Some("Threads"),
        about: None,
        base: None,
    };
    made(state.path(), title).unwrap();

    assert_eq!(text(state.path()), before.replace("# Anchors", "# Threads"));
    let last = entries(state.path()).pop().unwrap();
    assert_eq!((last.title.as_deref(), last.about), (Some("Threads"), None));
}

#[test]
fn set_takes_a_new_routes_base_from_origin_head_and_asks_for_it_without_one() {
    let (state, work) = (state(), repository());
    let set = || change(&drover(), state.path(), None, work.path(), &NO_BASE, 7);

    let without = set();
    let remote = "refs/remotes/origin/HEAD";
    let named = "refs/remotes/origin/release/2";
    git(work.path(), &["symbolic-ref", remote, named]);
    let with = set().unwrap();

    assert!(refusal(&without).contains("`--base`"), "{without:?}");
    assert_eq!(with.base, "release/2");
}

/// A terminal's folder can be deleted while it's open, and reading it then fails.
#[test]
fn only_a_new_route_with_no_base_reads_the_folder() {
    let state = state();
    let gone = |change: Change<'_>| {
        let source = io::ErrorKind::NotFound.into();
        let folder = || Err(Error::NoFolder { source });
        super::change(&drover(), state.path(), None, folder, &change, 7)
    };
    let next = Change::Next { id: Some("a") };
    let steps = [add("a", "A", Place::Last), next, Change::Done { id: "a" }];

    let refused = gone(NO_BASE);
    let made = [HEAD, NO_BASE].into_iter().chain(steps).map(gone);

    let failed = error_of(&refused);
    assert!(
        matches!(failed, Some(Error::NoFolder { .. })),
        "{refused:?}"
    );
    for result in made {
        assert!(result.is_ok(), "{result:?}");
    }
}

#[test]
fn a_new_route_needs_a_title_and_what_it_is_for() {
    let state = state();
    let untold = Change::Set {
        title: Some("Anchors"),
        about: None,
        base: Some("main"),
    };

    let refused = made(state.path(), untold);
    let unplanned = made(state.path(), add("a", "A", Place::Last));

    assert!(refusal(&refused).contains("`--about`"), "{refused:?}");
    assert_eq!(refusal(&unplanned), "space sp1 has no drover route");
    assert!(!sp1(state.path()).route().exists());
    assert!(entries(state.path()).is_empty());
}

#[test]
fn add_and_move_put_a_step_where_they_are_told() {
    let state = planned(None);
    let root = state.path();

    let first = made(root, add("d", "D", Place::First)).unwrap();
    let after = made(root, add("e", "E", Place::After("a"))).unwrap();
    let place = Place::After("c");
    let moved = made(root, Change::Move { id: "d", place }).unwrap();

    assert_eq!(ids(&first), ["d", "a", "b", "c"]);
    assert_eq!(ids(&after), ["d", "a", "e", "b", "c"]);
    assert_eq!(ids(&moved), ["a", "e", "b", "c", "d"]);
    let places: Vec<_> = entries(root)
        .iter()
        .rev()
        .map(|it| it.place)
        .take(3)
        .collect();
    assert_eq!(places, [Some(5), Some(3), Some(1)]);
}

#[test]
fn edit_changes_a_steps_texts_and_nothing_else() {
    let state = planned(Some("b"));
    let edit = Change::Edit {
        id: "b",
        title: None,
        done_when: Some("it's so"),
    };

    let shown = made(state.path(), edit).unwrap();

    let expected = Step {
        done_when: Some("it's so".to_string()),
        ..Step::new("b", "Do it")
    };
    assert_eq!(shown.steps[1], expected);
    let last = entries(state.path()).pop().unwrap();
    assert_eq!(
        (last.title, last.done_when.as_deref()),
        (None, Some("it's so"))
    );
}

#[test]
fn next_moves_on_when_its_step_is_done_or_removed() {
    let state = planned(Some("b"));
    let root = state.path();

    let after_done = made(root, Change::Done { id: "b" }).unwrap();
    let from_the_start = made(root, Change::Remove { id: "c" }).unwrap();
    let none_waits = made(root, Change::Done { id: "a" }).unwrap();

    assert_eq!(after_done.next.as_deref(), Some("c"));
    assert_eq!(after_done.steps[1].marker, Some(Marker::Done));
    assert_eq!(from_the_start.next.as_deref(), Some("a"));
    assert_eq!(none_waits.next, None);
    let next: Vec<_> = entries(root)
        .into_iter()
        .rev()
        .map(|it| it.next)
        .take(3)
        .collect();
    let said = |next: &str| Some(next.to_string());
    assert_eq!(next, [said("none"), said("a"), said("c")]);
}

#[test]
fn next_stays_when_another_step_is_done_or_removed() {
    let state = planned(Some("b"));

    made(state.path(), Change::Done { id: "a" }).unwrap();
    let shown = made(state.path(), Change::Remove { id: "c" }).unwrap();

    assert_eq!(shown.next.as_deref(), Some("b"));
}

#[test]
fn a_change_the_route_cannot_hold_is_refused_and_writes_nothing() {
    let state = planned(Some("b"));
    let root = state.path();
    made(root, Change::Done { id: "a" }).unwrap();
    let (before, told) = (text(root), entries(root).len());
    let titled = |title| Change::Edit {
        id: "b",
        title: Some(title),
        done_when: None,
    };
    let until = |done_when| Change::Edit {
        id: "b",
        title: None,
        done_when: Some(done_when),
    };
    let head = |title, about, base| Change::Set { title, about, base };
    let itself = Place::After("b");
    let refused = [
        (add("d", "one\n- `e`: two", Place::Last), "a line break"),
        (add("b", "B", Place::Last), "`b` is already a step"),
        (add("D", "D", Place::Last), "`D` isn't a step's id"),
        (add("none", "D", Place::Last), "`none` can't be a step's id"),
        (add("d", "D", Place::After("z")), "no step `z`"),
        (titled("two\nlines"), "a line break"),
        (until(" x"), "white space"),
        (titled("x\u{1b}[2J"), "control character"),
        (head(Some("two\nlines"), None, None), "a line break"),
        (head(None, Some("two\nlines"), None), "a line break"),
        (head(None, None, Some("a b")), "isn't a branch's name"),
        (
            Change::Move {
                id: "b",
                place: itself,
            },
            "after itself",
        ),
        (
            Change::Move {
                id: "z",
                place: Place::First,
            },
            "no step `z`",
        ),
        (Change::Remove { id: "z" }, "no step `z`"),
        (Change::Next { id: Some("a") }, "`a` has a marker"),
        (Change::Next { id: Some("z") }, "no step `z`"),
        (Change::Done { id: "z" }, "no step `z`"),
    ];

    for (change, why) in refused {
        let result = made(root, change);

        assert!(refusal(&result).contains(why), "{change:?}: {result:?}");
    }
    assert_eq!(text(root), before);
    assert_eq!(entries(root).len(), told);
}

#[test]
fn a_change_that_changes_nothing_writes_nothing() {
    let state = planned(Some("b"));
    let root = state.path();
    made(root, Change::Done { id: "a" }).unwrap();
    let told = entries(root).len();

    made(root, Change::Done { id: "a" }).unwrap();
    made(root, Change::Next { id: Some("b") }).unwrap();
    made(root, HEAD).unwrap();

    assert_eq!(entries(root).len(), told);
}

#[test]
fn a_title_that_looks_like_a_step_reads_back_as_the_title() {
    let state = planned(None);
    let title = "- [DONE] `z`: a `backtick`";

    made(state.path(), add("d", title, Place::Last)).unwrap();

    let shown = show(&drover(), state.path(), None).unwrap();
    assert_eq!(ids(&shown), ["a", "b", "c", "d"]);
    assert_eq!(shown.steps[3], Step::new("d", title));
}

#[test]
fn a_file_that_is_not_a_route_is_named_and_left_as_it_was() {
    let state = planned(None);
    let root = state.path();
    let told = entries(root).len();
    let edited = text(root).replace("- `b`", "* `b`");
    fs::write(sp1(root).route(), &edited).unwrap();

    let shown = show(&drover(), root, None);
    let changed = made(root, Change::Done { id: "a" });
    let set = made(root, HEAD);

    let line = format!("line 9 of {}", sp1(root).route().display());
    assert!(refusal(&shown).contains(&line), "{shown:?}");
    assert!(refusal(&changed).contains(&line), "{changed:?}");
    assert!(refusal(&set).contains(&line), "{set:?}");
    assert_eq!(text(root), edited);
    assert_eq!(entries(root).len(), told);
}

#[test]
fn a_change_the_journal_cannot_take_is_undone() {
    let state = planned(None);
    let root = state.path();
    let before = text(root);
    let journal = sp1(root).journal();
    fs::remove_file(journal.path()).unwrap();
    fs::create_dir(journal.path()).unwrap();

    let refused = made(root, Change::Done { id: "a" });

    assert!(refused.is_err());
    assert_eq!(text(root), before);
}

#[test]
fn a_new_route_the_journal_cannot_take_is_removed() {
    let state = state();
    let space = sp1(state.path());
    fs::create_dir(space.journal().path()).unwrap();

    let refused = made(state.path(), HEAD);

    assert!(refused.is_err());
    assert!(!space.route().exists());
}

#[test]
fn writers_at_once_each_keep_the_others_step() {
    let state = planned(None);
    let root = state.path();
    let own: Vec<String> = (0..12).map(|n| format!("own-{n}")).collect();

    thread::scope(|scope| {
        for id in &own {
            scope.spawn(move || made(root, add(id, "Do it", Place::Last)).unwrap());
        }
    });

    let shown = show(&drover(), root, None).unwrap();
    let journal = entries(root);
    assert_eq!(shown.steps.len(), 3 + own.len());
    for id in &own {
        assert!(ids(&shown).contains(&id.as_str()), "{id}");
        assert!(
            journal.iter().any(|it| it.step.as_ref() == Some(id)),
            "{id}"
        );
    }
}

/// Puts `step`'s lines under step `a` of the route by hand, as a later command would.
fn give_a(root: &Path, step: &str) {
    let given = text(root).replace("- `a`: Do it\n", step);
    fs::write(sp1(root).route(), given).unwrap();
}

#[test]
fn done_and_remove_refuse_a_step_whose_run_is_not_done() {
    let state = planned(None);
    let root = state.path();
    give_a(root, "- [ACTIVE] `a`: Do it\n  - run: fix\n");
    let progress = Progress {
        run: "fix".to_string(),
        at: 1,
        text: "started".to_string(),
        done: None,
        ready: false,
        starts: true,
        folder: None,
        tree: None,
        began: None,
    };
    sp1(root).progress().append(&progress).unwrap();

    let done = made(root, Change::Done { id: "a" });
    let removed = made(root, Change::Remove { id: "a" });

    let why = "step `a` has the run `fix`, which isn't done";
    assert_eq!(refusal(&done), why);
    assert_eq!(refusal(&removed), why);
}

#[test]
fn done_takes_a_step_whose_run_is_done_or_left_nothing() {
    for ended in [true, false] {
        let state = planned(None);
        let root = state.path();
        give_a(root, "- [READY] `a`: Do it\n  - run: fix\n");
        if ended {
            let news = News {
                at: 2,
                kind: Kind::Done,
                run: "fix".to_string(),
                address: "t9".to_string(),
                detail: None,
            };
            sp1(root).news().append(&news).unwrap();
        }

        let shown = made(root, Change::Done { id: "a" }).unwrap();

        assert_eq!(shown.steps[0].marker, Some(Marker::Done));
        assert_eq!(shown.steps[0].run.as_deref(), Some("fix"));
    }
}

#[test]
fn done_refuses_a_run_whose_worker_is_live_and_has_reported_nothing() {
    let state = planned(None);
    let root = state.path();
    give_a(root, "- [ACTIVE] `a`: Do it\n  - run: fix\n");
    let mut hc = drover();
    let labels = [(SPACE_LABEL, "sp1"), (RUN_LABEL, "fix")];
    hc.terminals.push(terminal("t9", &labels));

    let refused = change(&hc, root, None, root, &Change::Done { id: "a" }, 7);

    assert!(refusal(&refused).contains("isn't done"), "{refused:?}");
}

#[test]
fn a_change_keeps_the_markers_and_lines_a_later_step_writes() {
    let state = planned(None);
    let root = state.path();
    let lines = "- [BLOCKED] `a`: Do it\n  - run: fix\n  - stage: Plan\n  - approved: \
                 7c1e0f3a9d42b85e61f0c3d7a2b94e8f05d6c1a3 at 2026-12-11T04:12:09Z\n";
    give_a(root, lines);

    made(root, add("d", "D", Place::Last)).unwrap();

    assert!(text(root).contains(lines), "{}", text(root));
}

#[test]
fn only_the_drover_of_the_space_and_the_engineer_change_the_route() {
    let state = planned(None);
    let root = state.path();
    fs::create_dir_all(root.join("spaces").join("sp2")).unwrap();
    let make = |hc: &FakeHc, space, id| {
        let added = add(id, "Do it", Place::Last);
        change(hc, root, space, root, &added, 7)
    };

    for role in ["worker", "reviewer", "verifier", "reflector", "watch"] {
        let hc = in_terminal(Some(role));
        let refused = make(&hc, None, "x");
        let noted = journal::note(&hc, root, None, "why", None, 7);

        let runs = "runs only in the engineer's terminal";
        assert!(refusal(&refused).contains(runs), "{role}: {refused:?}");
        assert!(refusal(&noted).contains(runs), "{role}: {noted:?}");
    }
    let elsewhere = make(&drover(), Some("sp2"), "x");
    let engineers = make(&in_terminal(None), None, "mine").unwrap();
    let outside = make(&FakeHc::default(), Some("sp1"), "ours").unwrap();

    let other = error_of(&elsewhere);
    assert!(matches!(other, Some(Error::OtherSpace { .. })));
    assert_eq!(ids(&engineers), ["a", "b", "c", "mine"]);
    assert_eq!(ids(&outside), ["a", "b", "c", "mine", "ours"]);
    assert_eq!(entries(root).pop().unwrap().role, None);
}

#[test]
fn a_mistyped_space_gets_no_folder() {
    let state = state();
    let root = state.path();
    let engineer = in_terminal(None);

    let changed = change(&engineer, root, Some("sp9"), root, &HEAD, 7);
    let noted = journal::note(&engineer, root, Some("sp9"), "why", None, 7);

    assert!(refusal(&changed).contains("no Heelr state"), "{changed:?}");
    assert!(refusal(&noted).contains("no Heelr state"), "{noted:?}");
    assert!(!root.join("spaces").join("sp9").exists());
}

#[test]
fn position_says_how_far_the_route_has_got() {
    let step = |id: &str, marker| Step {
        marker,
        ..Step::new(id, "Do it")
    };
    let of = |next: Option<&str>, steps: Vec<Step>| {
        position(&Route {
            title: "T".to_string(),
            about: "A".to_string(),
            base: "main".to_string(),
            next: next.map(str::to_string),
            steps,
        })
    };

    let done = || step("parse", Some(Marker::Done));
    let active = || step("move", Some(Marker::Active));

    assert_eq!(of(None, vec![]), "No steps yet.");
    assert_eq!(of(None, vec![done()]), "1 of 1 step done.");
    assert_eq!(
        of(Some("docs"), vec![done(), step("docs", None)]),
        "1 of 2 steps done. `docs` is next."
    );
    assert_eq!(
        of(Some("docs"), vec![done(), active(), step("docs", None)]),
        "1 of 3 steps done. `move` is active, and `docs` is next."
    );
    assert_eq!(
        of(
            None,
            vec![
                active(),
                step("x", Some(Marker::Ready)),
                step("y", Some(Marker::Blocked)),
            ]
        ),
        "0 of 3 steps done. `move` is active, `x` is ready for you, and `y` is blocked."
    );
}

#[test]
fn shown_text_says_how_to_set_next_only_while_a_step_waits() {
    let state = planned(None);
    let hint = "say what's next with `heelr route next <id>`";

    let unset = show(&drover(), state.path(), None).unwrap().to_text();
    let next = Change::Next { id: Some("a") };
    let set = made(state.path(), next).unwrap().to_text();

    assert!(unset.ends_with(hint), "{unset}");
    assert_eq!(
        set,
        format!(
            "0 of 3 steps done. `a` is next.\n\n{}",
            text(state.path()).trim_end()
        )
    );
}

#[test]
fn note_reads_back_as_it_was_written_and_makes_no_entry_of_its_own() {
    let state = planned(None);
    let root = state.path();
    let said = "- [DONE] `a`: x\n2026-12-26 04:12 UTC drover added `z`\n";

    journal::note(&drover(), root, None, said, Some("b"), 60_000).unwrap();

    let about_b = journal::journal(&drover(), root, None, Some("b")).unwrap();
    assert_eq!(about_b.entries.len(), 2);
    assert_eq!(about_b.entries[1].note.as_deref(), Some(said));
    let text = about_b.to_text();
    assert!(
        text.ends_with(
            "1970-01-01 00:01 UTC drover noted `b`\n  - [DONE] `a`: x\n  \
             2026-12-26 04:12 UTC drover added `z`"
        ),
        "{text}"
    );
}

#[test]
fn journal_of_a_step_holds_each_entry_that_made_it_next() {
    let state = planned(Some("a"));
    let root = state.path();
    made(root, Change::Done { id: "a" }).unwrap();
    made(root, Change::Next { id: Some("c") }).unwrap();
    made(root, Change::Next { id: Some("b") }).unwrap();
    made(root, Change::Remove { id: "c" }).unwrap();

    let about_b = journal::journal(&drover(), root, None, Some("b")).unwrap();

    let did: Vec<_> = about_b
        .entries
        .iter()
        .map(|entry| (entry.did, entry.step.as_deref()))
        .collect();
    let expected = [
        (Did::Add, Some("b")),
        (Did::Done, Some("a")),
        (Did::Next, None),
    ];
    assert_eq!(did, expected);
}

#[test]
fn note_needs_no_route_but_refuses_a_step_that_is_not_there_and_a_blank() {
    let state = state();
    let note = |text, step| journal::note(&drover(), state.path(), None, text, step, 7);

    let step = note("why", Some("a"));
    let blank = note(" \n", None);
    note("why", None).unwrap();

    assert_eq!(refusal(&step), "the drover route has no step `a`");
    assert!(refusal(&blank).contains("empty"), "{blank:?}");
    assert_eq!(entries(state.path()).len(), 1);
}

#[test]
fn journal_text_says_who_did_what_and_counts_a_cut_line() {
    let state = state();
    let root = state.path();
    let empty = journal::journal(&drover(), root, None, None).unwrap();
    change(&in_terminal(None), root, None, root, &HEAD, 0).unwrap();
    let path = sp1(root).journal().path().to_path_buf();
    let kept = fs::read_to_string(&path).unwrap();
    fs::write(&path, format!("{kept}{{\"at\":1\n")).unwrap();

    let journal = journal::journal(&drover(), root, None, None).unwrap();

    assert_eq!(empty.to_text(), "the journal holds nothing");
    assert_eq!(
        journal.to_text(),
        "1970-01-01 00:00 UTC engineer set the route\n  title: Anchors\n  \
         about: Make anchors follow their lines.\n  base: main\n\
         lines that couldn't be read: 1"
    );
}
