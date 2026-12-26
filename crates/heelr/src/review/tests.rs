//! The tests of a review's rounds, sorted by the command they cover. What's here covers
//! the names and the text a review prints.

use std::fs;

use tempfile::TempDir;

use super::*;
use crate::git::fixture::{commit_file, repository, run, run_worktree};

mod holding_back;
mod own_changes;
mod showing;
mod starting;

fn space(state: &TempDir) -> Space {
    Space::own(state.path(), "sp1").unwrap()
}

fn paths(changes: &[Change]) -> Vec<&str> {
    changes.iter().map(|change| change.path.as_str()).collect()
}

#[test]
fn worktree_name_is_safe_in_a_ref_and_a_file_name() {
    let names = ["fix anchors", ".hidden", "a..b", "work.lock", "plain-1.2_x"];

    let made = names.map(|name| worktree_name(Path::new("/some").join(name).as_path()));

    assert_eq!(
        made,
        [
            "fix-anchors",
            "worktree-hidden",
            "worktree-a--b",
            "worktree-work-lock",
            "plain-1.2_x"
        ]
    );
}

#[test]
fn to_text_says_the_round_its_base_and_each_file() {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    fs::write(repo.path().join("new.txt"), "fresh\n").unwrap();
    let review = start(&space(&state), "sp1", repo.path(), None, 7).unwrap();
    let base = review.round.as_ref().unwrap().base.clone();

    let text = review.to_text();

    assert_eq!(
        text,
        format!(
            "round 1 of the review of {}\n1 file changed since {} (the last commit, so \
                 uncommitted work only)\n  new.txt +1 -0",
            review.worktree,
            &base[..10]
        )
    );
}
