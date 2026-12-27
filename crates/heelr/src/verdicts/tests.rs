use std::assert_matches;
use std::fs;

use tempfile::TempDir;

use super::*;
use crate::findings::Severity;
use crate::fixes::fixture::with_worker;
use crate::review;
use crate::reviewer::fixture::{name_of, reviewed};
use crate::submit::fixture::{approve, approve_anyway, send};
use crate::threads::fixture::{comment, decide, delivered, found};

/// What the watcher would make of the one submission the space holds.
fn announced(space: &Space) -> Vec<Announced> {
    let untold = untold(space).unwrap();
    assert_eq!(untold.len(), 1, "{untold:?}");
    announce(space, &untold[0]).unwrap()
}

fn news(kind: Kind, detail: &str) -> Announced {
    Announced::News {
        kind,
        detail: detail.to_string(),
    }
}

fn next_round(space: &Space, repo: &TempDir) {
    fs::write(repo.path().join("work.txt"), "alpha\nbeta\ngamma\n").unwrap();
    review::start(space, "sp1", repo.path(), None, 10).unwrap();
}

#[test]
fn submit_records_an_approval_as_a_line_of_the_inbox_log() {
    let (_state, repo, space) = delivered();

    approve(&with_worker(), &space, repo.path(), 9).unwrap();

    let log = fs::read_to_string(space.inbox().path()).unwrap();
    assert_eq!(
        log.trim_end(),
        format!(
            r#"{{"kind":"decided","worktree":"{}","submission":"S1","round":1,"run":"fix-anchors","finish":"approve","at":9}}"#,
            name_of(&repo)
        )
    );
}

#[test]
fn untold_reads_a_verdict_an_older_heelr_recorded() {
    let (_state, _repo, space) = delivered();
    let line = r#"{"kind":"decided","worktree":"work","submission":"S1","round":1,"run":"fix-anchors","verdict":"request-changes","at":9}"#;
    fs::write(space.inbox().path(), format!("{line}\n")).unwrap();

    let untold = untold(&space).unwrap();

    assert_eq!(untold[0].finish, Finish::Send);
}

#[test]
fn submit_records_nothing_when_no_run_was_delivered_in_the_worktree() {
    let (_state, repo, space) = reviewed();

    approve(&with_worker(), &space, repo.path(), 9).unwrap();

    assert_eq!(untold(&space).unwrap(), []);
}

#[test]
fn untold_lists_a_submission_until_it_was_told() {
    let (_state, repo, space) = delivered();
    comment(&space, &repo, "name this");
    send(&with_worker(), &space, repo.path(), 9).unwrap();
    approve_anyway(&with_worker(), &space, repo.path(), 10).unwrap();
    let before = untold(&space).unwrap();

    told(&space, &before[0], 12, false).unwrap();

    let after = untold(&space).unwrap();
    let ids = |listed: &[Decided]| -> Vec<String> {
        listed.iter().map(|it| it.submission.clone()).collect()
    };
    assert_eq!(ids(&before), ["S1", "S2"]);
    assert_eq!(ids(&after), ["S2"]);
}

#[test]
fn announce_says_what_the_engineer_sent_back_and_what_they_left() {
    let (_state, repo, space) = found(Severity::Must);
    comment(&space, &repo, "name this");
    comment(&space, &repo, "and this");
    decide(&space, &repo, "F1", Action::Leave);
    send(&with_worker(), &space, repo.path(), 9).unwrap();
    // A later decision isn't what the submission sent.
    decide(&space, &repo, "F1", Action::Fix);

    assert_eq!(
        announced(&space),
        [news(
            Kind::ChangesRequested,
            "the engineer sent back C1 and C2, left F1, on round 1 of its review, in submission S1"
        )]
    );
}

#[test]
fn announce_names_a_defect_the_engineer_decided_under_the_id_of_a_finding_joined_since() {
    let (_state, repo, space) = found(Severity::Must);
    crate::findings::fixture::vote(&space, repo.path(), "F1", true, "traced it", false, 5).unwrap();
    crate::findings::fixture::record_graver(&space, &repo, 6);
    decide(&space, &repo, "F1", Action::Fix);
    crate::findings::fixture::vote_same(&space, &repo, "F2", "F1", true);
    send(&with_worker(), &space, repo.path(), 9).unwrap();

    assert_eq!(
        announced(&space),
        [news(
            Kind::ChangesRequested,
            "the engineer sent back F2, on round 1 of its review, in submission S1"
        )]
    );
}

#[test]
fn announce_makes_an_approval_that_leaves_something_news_of_both() {
    let (_state, repo, space) = found(Severity::Must);
    decide(&space, &repo, "F1", Action::Leave);
    approve(&with_worker(), &space, repo.path(), 9).unwrap();

    assert_eq!(
        announced(&space),
        [
            news(
                Kind::Approved,
                "the engineer approved round 1 of its review, in submission S1"
            ),
            news(
                Kind::WorkSent,
                "the engineer left F1, on round 1 of its review, in submission S1"
            )
        ]
    );
}

#[test]
fn announce_makes_no_news_of_an_approval_once_a_later_round_has_opened() {
    let (_state, repo, space) = delivered();
    approve(&with_worker(), &space, repo.path(), 9).unwrap();
    next_round(&space, &repo);

    assert_eq!(
        announced(&space),
        [Announced::Nothing(format!(
            "review of {}: submission S1 approved round 1, and round 2 has opened since, so run `fix-anchors` isn't approved",
            name_of(&repo)
        ))]
    );
}

#[test]
fn announce_makes_a_second_approval_news_of_what_it_sends_alone() {
    let (_state, repo, space) = found(Severity::Must);
    approve(&with_worker(), &space, repo.path(), 9).unwrap();
    decide(&space, &repo, "F1", Action::Leave);
    approve(&with_worker(), &space, repo.path(), 10).unwrap();

    let second = announce(&space, &untold(&space).unwrap()[1]).unwrap();

    assert_eq!(
        second,
        [news(
            Kind::WorkSent,
            "the engineer left F1, on round 1 of its review, in submission S2"
        )]
    );
}

#[test]
fn announce_makes_no_news_of_a_submission_taken_out_again_whose_id_a_later_one_took() {
    let (_state, repo, space) = delivered();
    comment(&space, &repo, "name this");
    let hc = with_worker();
    hc.refuse_send.set(true);
    let refused = send(&hc, &space, repo.path(), 9);
    send(&with_worker(), &space, repo.path(), 12).unwrap();

    let untold = untold(&space).unwrap();
    let first = announce(&space, &untold[0]).unwrap();
    let second = announce(&space, &untold[1]).unwrap();

    assert!(refused.is_err(), "{refused:?}");
    assert_eq!(
        first,
        [Announced::Nothing(format!(
            "review of {}: submission S1 isn't in the review's log, so it's no news of run `fix-anchors`",
            name_of(&repo)
        ))]
    );
    assert_matches!(second[..], [Announced::News { .. }]);
}

#[test]
fn announce_makes_an_approval_news_again_once_a_finding_was_confirmed_since_the_last() {
    let (_state, repo, space) = found(Severity::Must);
    approve(&with_worker(), &space, repo.path(), 9).unwrap();
    crate::findings::fixture::vote(&space, repo.path(), "F1", true, "traced it", false, 10)
        .unwrap();
    decide(&space, &repo, "F1", Action::Leave);
    approve(&with_worker(), &space, repo.path(), 11).unwrap();

    let second = announce(&space, &untold(&space).unwrap()[1]).unwrap();

    assert_eq!(
        second[0],
        news(
            Kind::Approved,
            "the engineer approved round 1 of its review, in submission S2"
        )
    );
    assert_eq!(second.len(), 2);
}
