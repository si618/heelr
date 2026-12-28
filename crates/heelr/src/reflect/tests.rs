use std::assert_matches;
use std::fs::{self, File};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use serde_json::json;

use super::fixture::{AT, finished, for_reflector, in_terminal, learned, sp1, state};
use super::*;
use crate::error::error_of;
use crate::hc::fake::FakeHc;

/// Runs `heelr reflect` as the drover of `sp1`.
fn reflected(root: &Path) -> Reflected {
    reflect(
        &in_terminal(Some("drover")),
        root,
        None,
        &Installed::default(),
        AT,
    )
    .unwrap()
}

#[test]
fn reflect_writes_the_unread_learnings_grouped_by_run_and_role() {
    let state = state();
    let space = sp1(state.path());
    learned(&space, "L1", Some("worker"), Some("fix-anchors"));
    learned(&space, "L2", Some("drover"), None);
    learned(&space, "L3", Some("reviewer"), Some("fix-anchors"));
    learned(&space, "L4", Some("worker"), Some("fix-anchors"));
    learned(&space, "L5", None, None);

    let reflected = reflected(state.path());

    let text = fs::read_to_string(&reflected.path).unwrap();
    let learnings = text
        .split("\n## Learnings\n")
        .nth(1)
        .and_then(|rest| rest.split("\n## Digest\n").next())
        .unwrap();
    assert_eq!(
        learnings,
        concat!(
            "\n### No run, drover\n\n",
            "- **L2**, 2026-12-12 06:00 UTC, about `prompt`: L2 happened\n",
            "  - **Would have helped:** L2 would have helped\n",
            "\n### No run, the engineer\n\n",
            "- **L5**, 2026-12-12 06:00 UTC, about `prompt`: L5 happened\n",
            "  - **Would have helped:** L5 would have helped\n",
            "\n### Run `fix-anchors`, reviewer\n\n",
            "- **L3**, 2026-12-12 06:00 UTC, about `prompt`: L3 happened\n",
            "  - **Would have helped:** L3 would have helped\n",
            "\n### Run `fix-anchors`, worker\n\n",
            "- **L1**, 2026-12-12 06:00 UTC, about `prompt`: L1 happened\n",
            "  - **Would have helped:** L1 would have helped\n",
            "- **L4**, 2026-12-12 06:00 UTC, about `prompt`: L4 happened\n",
            "  - **Would have helped:** L4 would have helped\n",
        )
    );
}

#[test]
fn reflect_groups_a_reviewers_learnings_by_which_reviewer_it_is() {
    let state = state();
    let space = sp1(state.path());
    let reviewers = [
        ("L1", "reviewer", Some("security")),
        ("L2", "reviewer", Some("standards")),
        ("L3", "reviewer", Some("lean")),
        // Two lines from before every reviewer had a label.
        ("L4", "reviewer", None),
        ("L5", "adversary", None),
    ];
    for (id, role, reviewer) in reviewers {
        let line = json!({
            "id": id, "at": AT, "folder": "/work", "role": role, "reviewer": reviewer,
            "happened": "a", "helped": "b",
        });
        space.learnings().append(&line).unwrap();
    }

    let reflected = reflected(state.path());

    let text = fs::read_to_string(reflected.path).unwrap();
    let headings: Vec<&str> = text
        .lines()
        .filter_map(|line| line.strip_prefix("### No run, "))
        .collect();
    assert_eq!(
        headings,
        [
            "`lean` reviewer",
            "adversary",
            "reviewer",
            "security reviewer",
            "standards reviewer"
        ]
    );
}

#[test]
fn reflect_writes_the_first_reflection_as_1_and_records_what_it_covered() {
    let state = state();
    let space = sp1(state.path());
    learned(&space, "L1", Some("worker"), Some("fix-anchors"));

    let reflected = reflected(state.path());

    assert_eq!(reflected.n, 1);
    assert_eq!(reflected.path, space.dir().join("reflections").join("1.md"));
    assert_eq!(reflected.learnings, ["L1"]);
    // The cursor's shape is what the next reflection and `heelr clean` read.
    assert_eq!(
        fs::read_to_string(space.reflections().path()).unwrap(),
        format!("{{\"n\":1,\"at\":{AT},\"learnings\":[\"L1\"]}}\n")
    );
}

#[test]
fn reflect_covers_only_the_learnings_recorded_after_the_last_reflection() {
    let state = state();
    let space = sp1(state.path());
    learned(&space, "L1", Some("worker"), Some("fix-anchors"));
    learned(&space, "L2", Some("drover"), None);
    reflected(state.path());
    learned(&space, "L3", Some("worker"), Some("fix-anchors"));

    let second = reflected(state.path());

    assert_eq!(second.n, 2);
    assert_eq!(second.learnings, ["L3"]);
    let text = fs::read_to_string(&second.path).unwrap();
    assert!(text.contains("**L3**"), "{text}");
    assert!(!text.contains("**L1**"), "{text}");
    assert!(!text.contains("**L2**"), "{text}");
    assert!(space.reflection(1).is_file());
}

#[test]
fn reflect_with_nothing_unread_still_writes_the_digest_and_the_prompts() {
    let state = state();
    let space = sp1(state.path());
    learned(&space, "L1", Some("worker"), Some("fix-anchors"));
    reflected(state.path());

    let second = reflected(state.path());

    assert_eq!(second.learnings, Vec::<String>::new());
    let text = fs::read_to_string(&second.path).unwrap();
    assert!(
        text.starts_with(
            "# Reflection 2 of space sp1\n\nWritten 2026-12-12 06:00 UTC. There are no unread learnings.\n\n## Learnings\n\nNone.\n\n## Digest\n\n### Run `fix-anchors`\n"
        ),
        "{text}"
    );
    assert!(text.contains("\n## Prompts\n"), "{text}");
}

#[test]
fn reflect_shows_a_runs_review_findings_and_news_in_the_digest() {
    let state = state();
    let space = sp1(state.path());
    space
        .news()
        .append(&json!({
            "at": AT, "kind": "failed", "run": "fix-anchors", "address": "t3",
            "detail": "exited 1",
        }))
        .unwrap();

    let reflected = reflected(state.path());

    let text = fs::read_to_string(&reflected.path).unwrap();
    let digest = text
        .split("\n## Digest\n")
        .nth(1)
        .and_then(|rest| rest.split("\n## Folders\n").next())
        .unwrap();
    assert_eq!(
        digest,
        concat!(
            "\n### Run `fix-anchors`\n\n",
            "- **Review:** none\n",
            "- **News:** 1 `failed`\n",
            "  - **D1**, 2026-12-12 06:00 UTC, `failed`: exited 1\n",
        )
    );
}

#[test]
fn reflect_names_the_prompts_the_space_holds() {
    let state = state();
    let space = sp1(state.path());
    for path in [
        space.playbook(),
        space.reviewer_file("security"),
        space.brief("fix-anchors"),
        space.reviews().join("fix-anchors.round-1.security.md"),
        space.reviews().join("fix-anchors.round-1.verifier.md"),
        // A review's log and the engineer's question are no prompt.
        space.reviews().join("fix-anchors.jsonl"),
        space.reviews().join("fix-anchors.ask-C1.md"),
    ] {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "").unwrap();
    }

    let reflected = reflected(state.path());

    let text = fs::read_to_string(&reflected.path).unwrap();
    let prompts = text.split("\n## Prompts\n\n").nth(1).unwrap();
    let dir = space.dir();
    let reviews = space.reviews();
    assert_eq!(
        prompts,
        format!(
            concat!(
                "- **Playbook:** `{}`\n",
                "- **Reviewers:**\n  - `{}`\n",
                "- **Route:** none\n",
                "- **Run briefs:**\n  - `{}`\n",
                "- **Round briefs:**\n  - `{}`\n  - `{}`\n",
                "- **Templates:** `heelr-drover`, `heelr-worker`, `heelr-reviewer`, `heelr-verifier`. ",
                "Their text can't be read here, because the Heelr checkout this `heelr` was built from isn't on this machine.\n",
            ),
            dir.join("playbook.md").display(),
            dir.join("reviewers").join("security.md").display(),
            dir.join("briefs").join("fix-anchors.md").display(),
            reviews.join("fix-anchors.round-1.security.md").display(),
            reviews.join("fix-anchors.round-1.verifier.md").display(),
        )
    );
}

#[test]
fn reflect_names_the_fake_templates_in_a_demo_with_fake_agents() {
    let state = state();
    let own = Space::own(state.path(), "sp1").unwrap();
    fs::write(
        own.demo_pointer(),
        json!({ "space": "sp1", "folder": "/demo", "at": 1, "fake": true }).to_string(),
    )
    .unwrap();
    fs::create_dir_all(sp1(state.path()).dir()).unwrap();

    let reflected = reflected(state.path());

    let text = fs::read_to_string(&reflected.path).unwrap();
    assert!(
        text.contains(
            "- **Templates:** `heelr-fake-drover`, `heelr-fake-worker`, `heelr-fake-reviewer`, `heelr-fake-verifier`."
        ),
        "{text}"
    );
}

#[test]
fn reflect_runs_in_the_engineers_terminal() {
    let state = state();

    let reflected = reflect(
        &in_terminal(None),
        state.path(),
        None,
        &Installed::default(),
        AT,
    )
    .unwrap();

    assert_eq!(reflected.space, "sp1");
    assert!(reflected.path.is_file());
}

#[test]
fn reflect_refuses_a_worker_a_reviewer_and_a_verifier_and_writes_nothing() {
    for role in ["worker", "reviewer", "verifier"] {
        let state = state();
        let hc = in_terminal(Some(role));

        let result = reflect(&hc, state.path(), None, &Installed::default(), AT);

        assert_matches!(error_of(&result), Some(Error::EngineerOrRole { found, .. }) if found.as_str() == role, "{role}: {result:?}");
        assert!(!sp1(state.path()).reflections().path().exists(), "{role}");
    }
}

#[test]
fn reflect_refuses_when_it_cannot_tell_the_space_and_says_what_to_do() {
    let state = state();
    let hc = FakeHc::default();

    let result = reflect(&hc, state.path(), None, &Installed::default(), AT);

    let error = result.expect_err("no space");
    assert_eq!(
        error.to_string(),
        "no space given: pass --space, or run this in a terminal that belongs to a space"
    );
}

#[test]
fn reflect_takes_the_space_it_is_given() {
    let state = state();
    let hc = FakeHc::default();

    let reflected = reflect(
        &hc,
        state.path(),
        Some("machine/sp1"),
        &Installed::default(),
        AT,
    )
    .unwrap();

    assert_eq!(reflected.space, "sp1");
    assert_eq!(reflected.path, sp1(state.path()).reflection(1));
}

#[test]
fn reflect_refuses_a_space_with_no_state_and_makes_no_folder() {
    let state = state();
    let hc = FakeHc::default();

    let result = reflect(&hc, state.path(), Some("sp9"), &Installed::default(), AT);

    assert_matches!(error_of(&result), Some(Error::NoSpaceState { space }) if space == "sp9");
    assert!(!state.path().join("spaces").join("sp9").exists());
}

#[test]
fn reflect_records_nothing_when_it_cannot_write_the_file() {
    let state = state();
    let space = sp1(state.path());
    learned(&space, "L1", Some("worker"), Some("fix-anchors"));
    // A file where the folder goes, so the reflection can't be written.
    fs::write(space.reflections_folder(), "").unwrap();

    let result = reflect(
        &in_terminal(Some("drover")),
        state.path(),
        None,
        &Installed::default(),
        AT,
    );

    assert!(result.is_err(), "{result:?}");
    assert_eq!(fs::read_to_string(space.reflections().path()).unwrap(), "");
    assert_eq!(unread(&space).unwrap().len(), 1);
}

#[test]
fn reflect_waits_while_another_handle_holds_the_lock() {
    let state = state();
    let log = sp1(state.path()).reflections();
    fs::write(log.path(), "").unwrap();
    let holder = File::open(log.path()).unwrap();
    holder.lock().unwrap();
    let (done, written) = mpsc::channel();
    let root = state.path().to_path_buf();
    let writer = thread::spawn(move || {
        reflected(&root);
        done.send(()).unwrap();
    });

    let while_locked = written.recv_timeout(Duration::from_millis(300));
    holder.unlock().unwrap();
    let after_unlock = written.recv_timeout(Duration::from_secs(10));
    writer.join().unwrap();

    assert!(while_locked.is_err(), "reflect didn't wait for the lock");
    assert!(after_unlock.is_ok(), "reflect never finished");
}

#[test]
fn reflect_at_once_from_two_threads_numbers_each_and_covers_each_learning_once() {
    let state = state();
    let space = sp1(state.path());
    for id in ["L1", "L2", "L3"] {
        learned(&space, id, Some("worker"), Some("fix-anchors"));
    }
    let writers: Vec<_> = (0..2)
        .map(|_| {
            let root = state.path().to_path_buf();
            thread::spawn(move || reflected(&root))
        })
        .collect();

    let mut done: Vec<Reflected> = writers.into_iter().map(|w| w.join().unwrap()).collect();

    done.sort_by_key(|reflected| reflected.n);
    let covered: Vec<(u32, Vec<String>)> = done
        .into_iter()
        .map(|reflected| (reflected.n, reflected.learnings))
        .collect();
    assert_eq!(
        covered,
        [
            (
                1,
                vec!["L1".to_string(), "L2".to_string(), "L3".to_string()]
            ),
            (2, vec![]),
        ]
    );
}

#[test]
fn unread_leaves_out_the_learnings_a_reflection_covered() {
    let state = state();
    let space = sp1(state.path());
    learned(&space, "L1", Some("worker"), None);
    learned(&space, "L2", Some("worker"), None);
    space
        .reflections()
        .append(&Reflection {
            n: 1,
            at: AT,
            learnings: vec!["L1".to_string()],
            citable: None,
        })
        .unwrap();
    fs::create_dir_all(space.reflections_folder()).unwrap();
    fs::write(space.reflection(1), "# Reflection 1").unwrap();

    let unread = unread(&space).unwrap();

    let ids: Vec<&str> = unread.iter().map(|learning| learning.id.as_str()).collect();
    assert_eq!(ids, ["L2"]);
}

#[test]
fn reflected_prints_the_path_and_gives_its_json_a_schema() {
    let state = state();

    let reflected = reflected(state.path());

    assert_eq!(reflected.to_text(), reflected.path.display().to_string());
    let json = serde_json::to_value(&reflected).unwrap();
    assert_eq!(
        json,
        json!({
            "schema": 1, "space": "sp1", "n": 1,
            "path": sp1(state.path()).reflection(1), "learnings": [],
        })
    );
}

#[test]
fn written_lists_the_reflections_files_in_their_order() {
    let state = state();
    let space = sp1(state.path());
    let folder = space.reflections_folder();
    fs::create_dir_all(&folder).unwrap();
    for name in ["10.md", "2.md", "notes.txt", "1.md"] {
        fs::write(folder.join(name), "").unwrap();
    }

    let written = written(&space).unwrap();

    assert_eq!(
        written,
        [
            space.reflection(1),
            space.reflection(2),
            space.reflection(10)
        ]
    );
}

#[test]
fn unread_leaves_the_learnings_of_a_deleted_reflection_read() {
    let state = state();
    let space = sp1(state.path());
    learned(&space, "L1", Some("worker"), None);
    let first = reflected(state.path());
    fs::remove_file(&first.path).unwrap();

    let unread = unread(&space).unwrap();
    let second = reflected(state.path());

    assert_eq!(unread, []);
    assert_eq!((second.n, second.learnings), (2, vec![]));
}

#[test]
fn reflect_takes_the_number_of_a_file_with_no_record_and_writes_over_it() {
    let state = state();
    let space = sp1(state.path());
    learned(&space, "L1", Some("worker"), None);
    // A `heelr reflect` that stopped after it wrote the file and before it recorded it.
    fs::create_dir_all(space.reflections_folder()).unwrap();
    fs::write(space.reflection(1), "stopped").unwrap();

    let reflected = reflected(state.path());

    assert_eq!(
        (reflected.n, reflected.learnings),
        (1, vec!["L1".to_string()])
    );
    assert!(
        fs::read_to_string(space.reflection(1))
            .unwrap()
            .starts_with("# Reflection 1 of space sp1")
    );
}

#[test]
fn digest_section_says_which_runs_share_a_review_and_that_it_counts_them_all() {
    let shared = Digest {
        run: Some("move-labels".to_string()),
        review: Some("main".to_string()),
        rounds: 3,
        shared_with: vec!["fix-anchors".to_string()],
        ..Digest::default()
    };
    let mut text = String::new();

    digest_section(&mut text, &[shared]);

    let review = text.lines().find(|line| line.starts_with("- **Review:**"));
    assert_eq!(
        review,
        Some(
            "- **Review:** **D1**, `main`, 3 rounds, shared with run `fix-anchors`, which worked in the same folder. The review records no run, so its rounds, findings, and replies are of every run that shares it."
        )
    );
}

#[test]
fn digest_section_gives_each_line_that_states_a_fact_an_id_and_counts_them() {
    let digest = Digest {
        run: Some("fix-anchors".to_string()),
        review: Some("fix-anchors".to_string()),
        rounds: 1,
        findings: [
            ("security".to_string(), [1, 0, 2, 0, 0]),
            ("standards".to_string(), [0, 1, 0, 0, 0]),
        ]
        .into(),
        wontfix: vec![digest::Wontfix {
            on: "F1".to_string(),
            note: "by design".to_string(),
        }],
        not_reviewed: vec![digest::NotReviewed {
            round: 1,
            reviewer: "adversary".to_string(),
            reason: "no brief".to_string(),
        }],
        ..Digest::default()
    };
    let mut text = String::new();

    let citable = digest_section(&mut text, &[digest]);

    assert_eq!(citable, 5);
    let ids: Vec<&str> = text
        .lines()
        .filter_map(|line| line.split("**D").nth(1)?.split("**").next())
        .collect();
    assert_eq!(ids, ["1", "2", "3", "4", "5"]);
    for line in [
        "- **Review:** **D1**, `fix-anchors`, 1 round",
        "  | **D2** | `security` | 1 | 0 | 2 | 0 | 0 |",
        "  | **D3** | `standards` | 0 | 1 | 0 | 0 | 0 |",
        "  - **D4**, on `F1`: by design",
        "  - **D5**, round 1, `adversary`: no brief",
    ] {
        assert!(text.lines().any(|held| held == line), "{line}\n{text}");
    }
}

/// A checkout with a `templates/` folder that git tracks, the stamp of its commit, and a
/// folder of installed templates that each carry that commit.
fn checkout() -> (tempfile::TempDir, Installed) {
    let repository = crate::git::fixture::repository();
    let sources = repository.path().join("templates");
    fs::create_dir(&sources).unwrap();
    fs::write(sources.join("heelr-drover.md"), "as committed").unwrap();
    crate::git::fixture::run(repository.path(), &["add", "templates"]);
    crate::git::fixture::run(
        repository.path(),
        &["commit", "--quiet", "--message", "templates"],
    );
    let commit = crate::git::fixture::run(repository.path(), &["rev-parse", "HEAD"]);
    let own = Stamp::parse(&commit).unwrap();
    let installed = repository.path().join("installed");
    fs::create_dir(&installed).unwrap();
    for name in crate::hc::TEMPLATES {
        fs::write(
            installed.join(format!("{name}.md")),
            format!("---\n{}: {}\n---\n", stamp::TEMPLATE_KEY, own.commit),
        )
        .unwrap();
    }
    let about = Installed {
        own: Some(own),
        checkout: Some(repository.path().to_path_buf()),
        templates: Some(installed),
        reads_for: None,
    };
    (repository, about)
}

/// What a reflection says of the templates when `installed` is the machine's Heelr.
fn templates_said(installed: &Installed) -> String {
    let state = state();
    let drover = in_terminal(Some("drover"));
    let reflected = reflect(&drover, state.path(), None, installed, AT).unwrap();
    let text = fs::read_to_string(&reflected.path).unwrap();
    text.split("- **Templates:** ").nth(1).unwrap().to_string()
}

const SAME_COMMIT: &str = "Each installed template is stamped with the commit these files are from. A prompt that was edited after it was installed keeps its stamp, so it can still differ.\n";
const MIGHT_DIFFER: &str = "What's installed might differ from these files, because the two aren't known to be from one commit.\n";

#[test]
fn reflect_points_at_the_templates_text_when_the_installed_ones_are_from_its_commit() {
    let (repository, installed) = checkout();

    let said = templates_said(&installed);

    let folder = repository.path().join("templates");
    assert_eq!(
        said,
        format!(
            "{SAME_COMMIT}  - `{}`\n  - `{}`\n  - `{}`\n  - `{}`\n",
            folder.join("heelr-drover.md").display(),
            folder.join("heelr-worker.md").display(),
            folder.join("heelr-reviewer.md").display(),
            folder.join("heelr-verifier.md").display(),
        )
    );
}

#[test]
fn reflect_says_the_installed_templates_might_differ_when_one_is_from_another_commit() {
    let (_repository, installed) = checkout();
    let folder = installed.templates.as_deref().unwrap();
    fs::write(
        folder.join("heelr-worker.md"),
        format!("---\n{}: d5ce8154\n---\n", stamp::TEMPLATE_KEY),
    )
    .unwrap();

    let said = templates_said(&installed);

    assert!(said.starts_with(MIGHT_DIFFER), "{said}");
}

#[test]
fn reflect_says_the_installed_templates_might_differ_when_the_checkout_has_moved_on() {
    let (repository, installed) = checkout();
    let source = repository.path().join("templates").join("heelr-drover.md");
    fs::write(source, "edited since").unwrap();

    let said = templates_said(&installed);

    assert!(said.starts_with(MIGHT_DIFFER), "{said}");
}

#[test]
fn reflect_says_the_installed_templates_might_differ_for_a_build_it_cannot_tell() {
    let (_repository, installed) = checkout();
    let unstamped = Installed {
        own: None,
        ..installed.clone()
    };
    let dirty = Stamp {
        dirty: true,
        ..installed.own.clone().unwrap()
    };
    let folder = installed.templates.as_deref().unwrap();
    for name in crate::hc::TEMPLATES {
        fs::write(
            folder.join(format!("{name}.md")),
            format!(
                "---\n{}: {}-dirty\n---\n",
                stamp::TEMPLATE_KEY,
                dirty.commit
            ),
        )
        .unwrap();
    }
    let changed = Installed {
        own: Some(dirty),
        ..installed
    };

    let without_a_stamp = templates_said(&unstamped);
    let with_changes = templates_said(&changed);

    assert!(
        without_a_stamp.starts_with(MIGHT_DIFFER),
        "{without_a_stamp}"
    );
    assert!(with_changes.starts_with(MIGHT_DIFFER), "{with_changes}");
}

#[test]
fn reflect_names_the_templates_alone_when_the_checkout_is_gone() {
    let (_repository, installed) = checkout();
    let gone = Installed {
        checkout: Some(PathBuf::from("/no/such/checkout")),
        ..installed
    };

    let said = templates_said(&gone);

    assert_eq!(
        said,
        "`heelr-drover`, `heelr-worker`, `heelr-reviewer`, `heelr-verifier`. Their text can't be read here, because the Heelr checkout this `heelr` was built from isn't on this machine.\n"
    );
}

#[test]
fn reflect_for_a_person_holds_nothing_a_reflector_reads_for() {
    let state = state();

    let reflected = reflected(state.path());

    let text = fs::read_to_string(&reflected.path).unwrap();
    assert!(!text.contains("## What to read for"), "{text}");
}

#[test]
fn reflect_names_the_folder_of_each_run_and_says_when_it_is_gone() {
    let state = state();
    let space = sp1(state.path());
    let there = tempfile::tempdir().unwrap();
    let gone = there.path().join("gone");
    let checkout = there.path().join("c");
    fs::create_dir(&checkout).unwrap();
    space
        .sessions()
        .append(&json!({ "role": "drover", "session": "s", "folder": there.path(), "at": 1 }))
        .unwrap();
    space
        .review("c")
        .append(&json!({
            "n": 1, "at": 2, "root": checkout, "base": "b", "base_from": "branch-point",
            "snapshot": "s", "reference": "r", "head": null,
        }))
        .unwrap();
    space
        .worktrees()
        .append(&json!({
            "run": "a", "at": 1, "repository": "/repo", "folder": gone, "branch": "a", "commit": "abc",
        }))
        .unwrap();

    let text = fs::read_to_string(reflected(state.path()).path).unwrap();

    let there = there.path().display();
    assert!(
        text.contains(&format!(
            "can be another repository.\n\n- **The drover:** `{there}`\n- **Run `a`:** `{}`, in a worktree of `/repo`. The folder is gone\n- **Review `c`, of no run:** `{}`\n\n## Prompts\n",
            gone.display(),
            checkout.display()
        )),
        "{text}"
    );
}

#[test]
fn reflect_says_when_the_space_records_no_folder() {
    let state = state();

    let text = fs::read_to_string(reflected(state.path()).path).unwrap();

    assert!(
        text.contains(
            "\n## Folders\n\nThe space records no folder its agents worked in.\n\n## Prompts\n"
        ),
        "{text}"
    );
}

#[test]
fn read_learnings_names_what_a_finished_reflection_covered_and_not_an_unfinished_one() {
    let state = state();
    let space = sp1(state.path());
    for_reflector(&space, 1, &["L1"], 0);
    finished(&space, 1);
    for_reflector(&space, 2, &["L2"], 0);

    let read = read_learnings(&space).unwrap();

    assert_eq!(read, BTreeSet::from(["L1".to_string()]));
}
