use std::fs;

use tempfile::TempDir;

use super::*;
use crate::fixes::fixture::{deliver, with_worker};
use crate::hc::fake::FakeHc;
use crate::review;
use crate::reviewer::fixture::{name_of, reviewed};
use crate::submit::{self, Said};

/// A review whose round 1 reads the work of the run `fix-anchors`.
fn delivered() -> (TempDir, TempDir, Space) {
    let (state, repo, space) = reviewed();
    deliver(&space, "fix-anchors", repo.path(), 0);
    (state, repo, space)
}

fn submit_as(hc: &FakeHc, space: &Space, repo: &TempDir, verdict: Verdict) {
    let said = Said {
        round: None,
        verdict,
        body: Some("as a whole".to_string()),
    };
    submit::submit(hc, space, "sp1", repo.path(), said, 9).unwrap();
}

/// What the watcher would make of the one verdict the space holds.
fn announced(space: &Space) -> Announced {
    let untold = untold(space).unwrap();
    assert_eq!(untold.len(), 1, "{untold:?}");
    announce(space, &untold[0]).unwrap()
}

#[test]
fn submit_records_an_approval_as_a_line_of_the_inbox_log() {
    let (_state, repo, space) = delivered();

    submit_as(&with_worker(), &space, &repo, Verdict::Approve);

    let log = fs::read_to_string(space.inbox().path()).unwrap();
    assert_eq!(
        log.trim_end(),
        format!(
            r#"{{"kind":"decided","worktree":"{}","submission":"S1","round":1,"run":"fix-anchors","verdict":"approve","at":9}}"#,
            name_of(&repo)
        )
    );
}

#[test]
fn submit_records_no_verdict_for_a_submission_that_only_comments() {
    let (_state, repo, space) = delivered();

    submit_as(&with_worker(), &space, &repo, Verdict::Comment);

    assert_eq!(untold(&space).unwrap(), []);
}

#[test]
fn submit_records_no_verdict_when_no_run_was_delivered_in_the_worktree() {
    let (_state, repo, space) = reviewed();

    submit_as(&with_worker(), &space, &repo, Verdict::Approve);

    assert_eq!(untold(&space).unwrap(), []);
}

#[test]
fn untold_lists_a_verdict_until_it_was_told() {
    let (_state, repo, space) = delivered();
    submit_as(&with_worker(), &space, &repo, Verdict::RequestChanges);
    submit_as(&with_worker(), &space, &repo, Verdict::Approve);
    let before = untold(&space).unwrap();

    told(&space, &before[0], 12).unwrap();

    let ids = |verdicts: &[Decided]| -> Vec<String> {
        let ids = verdicts.iter().map(|decided| decided.submission.clone());
        ids.collect()
    };
    assert_eq!(ids(&before), ["S1", "S2"]);
    assert_eq!(before[0].verdict, Verdict::RequestChanges);
    assert_eq!(ids(&untold(&space).unwrap()), ["S2"]);
    let log = fs::read_to_string(space.inbox().path()).unwrap();
    assert_eq!(
        log.lines().last().unwrap(),
        format!(
            r#"{{"kind":"told","worktree":"{}","submission":"S1","at":12}}"#,
            name_of(&repo)
        )
    );
}

#[test]
fn untold_passes_over_a_submission_that_waits_for_its_worker() {
    let (_state, _repo, space) = crate::waiting::fixture::kept();

    let untold = untold(&space).unwrap();
    let waiting = crate::waiting::waiting(&space).unwrap();

    // S1 of `kept` asks for changes of a blocked worker, so the log holds both lines.
    assert_eq!(untold.len(), 1, "{untold:?}");
    assert_eq!(untold[0].submission, "S1");
    assert_eq!(waiting.len(), 1, "{waiting:?}");
}

#[test]
fn announce_makes_an_approval_of_the_latest_round_news_that_the_run_is_approved() {
    let (_state, repo, space) = delivered();
    submit_as(&with_worker(), &space, &repo, Verdict::Approve);

    let announced = announced(&space);

    assert_eq!(
        announced,
        Announced::News {
            kind: Kind::Approved,
            detail: "the engineer approved round 1 of its review, in submission S1".to_string(),
        }
    );
}

#[test]
fn announce_makes_a_request_for_changes_news_that_the_run_has_changes_to_make() {
    let (_state, repo, space) = delivered();
    submit_as(&with_worker(), &space, &repo, Verdict::RequestChanges);

    let announced = announced(&space);

    assert_eq!(
        announced,
        Announced::News {
            kind: Kind::ChangesRequested,
            detail: "the engineer asked for changes on round 1 of its review, in submission S1"
                .to_string(),
        }
    );
}

#[test]
fn announce_makes_no_news_of_an_approval_once_a_later_round_has_opened() {
    let (_state, repo, space) = delivered();
    submit_as(&with_worker(), &space, &repo, Verdict::Approve);
    fs::write(repo.path().join("work.txt"), "alpha\nbeta\ngamma\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 10).unwrap();

    let announced = announced(&space);

    assert_eq!(
        announced,
        Announced::Nothing(format!(
            "review of {}: submission S1 approved round 1, and round 2 has opened since, so run `fix-anchors` isn't approved",
            name_of(&repo)
        ))
    );
}

#[test]
fn announce_makes_no_news_of_a_submission_that_only_comments() {
    let (_state, repo, space) = delivered();
    submit_as(&with_worker(), &space, &repo, Verdict::Comment);
    let decided = Decided {
        worktree: name_of(&repo),
        submission: "S1".to_string(),
        round: 1,
        run: "fix-anchors".to_string(),
        verdict: Verdict::Comment,
        at: 9,
    };

    let announced = announce(&space, &decided).unwrap();

    assert_eq!(
        announced,
        Announced::Nothing(format!(
            "review of {}: submission S1 gives no verdict, so it's no news of run `fix-anchors`",
            name_of(&repo)
        ))
    );
}

#[test]
fn announce_makes_news_of_a_request_for_changes_on_an_earlier_round() {
    let (_state, repo, space) = delivered();
    submit_as(&with_worker(), &space, &repo, Verdict::RequestChanges);
    fs::write(repo.path().join("work.txt"), "alpha\nbeta\ngamma\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 10).unwrap();

    let announced = announced(&space);

    assert!(
        matches!(&announced, Announced::News { kind: Kind::ChangesRequested, detail } if detail.contains("round 1")),
        "{announced:?}"
    );
}

#[test]
fn announce_makes_no_news_of_a_verdict_whose_submission_was_taken_out_again() {
    let (_state, repo, space) = delivered();
    let hc = with_worker();
    hc.refuse_send.set(true);
    let said = Said {
        round: None,
        verdict: Verdict::RequestChanges,
        body: Some("as a whole".to_string()),
    };
    let refused = submit::submit(&hc, &space, "sp1", repo.path(), said, 9);

    let announced = announced(&space);

    assert!(refused.is_err(), "{refused:?}");
    assert_eq!(
        announced,
        Announced::Nothing(format!(
            "review of {}: submission S1 isn't in the review's log, so it's no news of run `fix-anchors`",
            name_of(&repo)
        ))
    );
}

#[test]
fn announce_makes_no_news_of_a_verdict_taken_out_again_whose_id_a_later_submission_took() {
    let (_state, repo, space) = delivered();
    let hc = with_worker();
    hc.refuse_send.set(true);
    let approval = Said {
        round: None,
        verdict: Verdict::Approve,
        body: Some("as a whole".to_string()),
    };
    let refused = submit::submit(&hc, &space, "sp1", repo.path(), approval, 9);
    hc.refuse_send.set(false);
    let changes = Said {
        round: None,
        verdict: Verdict::RequestChanges,
        body: Some("as a whole".to_string()),
    };
    submit::submit(&hc, &space, "sp1", repo.path(), changes, 12).unwrap();

    let untold = untold(&space).unwrap();
    let announced: Vec<Announced> = untold
        .iter()
        .map(|decided| announce(&space, decided).unwrap())
        .collect();

    assert!(refused.is_err(), "{refused:?}");
    let ids: Vec<&str> = untold
        .iter()
        .map(|decided| decided.submission.as_str())
        .collect();
    assert_eq!(ids, ["S1", "S1"]);
    assert_eq!(
        announced,
        [
            Announced::Nothing(format!(
                "review of {}: submission S1 isn't in the review's log, so it's no news of run `fix-anchors`",
                name_of(&repo)
            )),
            Announced::News {
                kind: Kind::ChangesRequested,
                detail: "the engineer asked for changes on round 1 of its review, in submission S1"
                    .to_string(),
            },
        ]
    );
}
