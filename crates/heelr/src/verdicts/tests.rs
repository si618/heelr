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
fn announced(space: &Space) -> Vec<Announced> {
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
            r#"{{"kind":"decided","worktree":"{}","submission":"S1","round":1,"run":"fix-anchors","verdict":"approve","at":9,"reach":{{"address":"t3","turn":1}}}}"#,
            name_of(&repo)
        )
    );
}

#[test]
fn submit_records_a_comment_because_it_sends_its_worker_something() {
    let (_state, repo, space) = delivered();

    submit_as(&with_worker(), &space, &repo, Verdict::Comment);

    let untold = untold(&space).unwrap();
    assert_eq!(untold.len(), 1, "{untold:?}");
    assert_eq!(untold[0].verdict, Verdict::Comment);
}

#[test]
fn submit_records_a_repeated_approval_only_when_it_sends_its_worker_something() {
    let (_state, repo, space) = delivered();
    let hc = with_worker();
    submit_as(&hc, &space, &repo, Verdict::Approve);
    let approve = |body: Option<&str>| Said {
        round: None,
        verdict: Verdict::Approve,
        body: body.map(str::to_string),
    };

    let silent = submit::submit(&hc, &space, "sp1", repo.path(), approve(None), 10);
    submit::submit(
        &hc,
        &space,
        "sp1",
        repo.path(),
        approve(Some("one more")),
        11,
    )
    .unwrap();

    assert!(silent.is_err(), "an approval that says nothing is refused");
    let ids: Vec<String> = untold(&space)
        .unwrap()
        .into_iter()
        .map(|decided| decided.submission)
        .collect();
    assert_eq!(ids, ["S1", "S2"]);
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

    told(&space, &before[0], 12, false).unwrap();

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
        announced[0],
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
        [Announced::News {
            kind: Kind::ChangesRequested,
            detail: "the engineer asked for changes on round 1 of its review, in submission S1, with a note on the round"
                .to_string(),
        }]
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
        announced[0],
        Announced::Nothing(format!(
            "review of {}: submission S1 approved round 1, and round 2 has opened since, so run `fix-anchors` isn't approved",
            name_of(&repo)
        ))
    );
}

#[test]
fn announce_makes_a_comment_news_that_the_run_has_work_again() {
    let (_state, repo, space) = delivered();
    submit_as(&with_worker(), &space, &repo, Verdict::Comment);

    let announced = announced(&space);

    assert_eq!(
        announced,
        [Announced::News {
            kind: Kind::WorkSent,
            detail: "the engineer sent its worker a note on the round, in submission S1 on round 1 of its review".to_string(),
        }]
    );
}

#[test]
fn announce_makes_an_approval_that_says_something_news_of_both() {
    let (_state, repo, space) = delivered();
    submit_as(&with_worker(), &space, &repo, Verdict::Approve);

    let kinds: Vec<Option<Kind>> = announced(&space)
        .into_iter()
        .map(|told| match told {
            Announced::News { kind, .. } => Some(kind),
            Announced::Nothing(_) => None,
        })
        .collect();

    assert_eq!(kinds, [Some(Kind::Approved), Some(Kind::WorkSent)]);
}

#[test]
fn announce_makes_an_approval_that_says_nothing_news_of_the_approval_alone() {
    let (_state, repo, space) = delivered();
    let said = Said {
        round: None,
        verdict: Verdict::Approve,
        body: None,
    };
    submit::submit(&with_worker(), &space, "sp1", repo.path(), said, 9).unwrap();

    let announced = announced(&space);

    assert_eq!(announced.len(), 1, "{announced:?}");
    assert!(
        matches!(
            announced[0],
            Announced::News {
                kind: Kind::Approved,
                ..
            }
        ),
        "{announced:?}"
    );
}

#[test]
fn announce_makes_an_approval_the_round_already_had_news_of_its_work_alone() {
    let (_state, repo, space) = delivered();
    let hc = with_worker();
    submit_as(&hc, &space, &repo, Verdict::Approve);
    submit_as(&hc, &space, &repo, Verdict::Approve);
    let second = untold(&space).unwrap().remove(1);

    let announced = announce(&space, &second).unwrap();

    assert_eq!(
        announced,
        [Announced::News {
            kind: Kind::WorkSent,
            detail: "the engineer sent its worker a note on the round, in submission S2 on round 1 of its review".to_string(),
        }]
    );
}

#[test]
fn sent_lists_everything_a_submission_sends_its_worker() {
    let ids = |ids: &[&str]| ids.iter().map(ToString::to_string).collect::<Vec<_>>();
    let submission = Submission {
        id: "S1".to_string(),
        round: 1,
        at: 9,
        verdict: Verdict::Comment,
        body: Some("as a whole".to_string()),
        comments: ids(&["C1", "C2", "C3"]),
        marks: ids(&["F1"]),
        follow_ups: ids(&["F3", "C4"]),
        agreed: ids(&["C5"]),
    };
    let quiet = Submission {
        body: None,
        comments: Vec::new(),
        marks: Vec::new(),
        follow_ups: Vec::new(),
        agreed: Vec::new(),
        ..submission.clone()
    };

    let said = sent(&submission);

    assert_eq!(
        said.as_deref(),
        Some(
            "comments C1, C2, and C3, a mark on F1, follow-ups on F3 and C4, the change it agreed to on C5, and a note on the round"
        )
    );
    assert_eq!(sent(&quiet), None);
}

#[test]
fn announce_makes_news_of_a_request_for_changes_on_an_earlier_round() {
    let (_state, repo, space) = delivered();
    submit_as(&with_worker(), &space, &repo, Verdict::RequestChanges);
    fs::write(repo.path().join("work.txt"), "alpha\nbeta\ngamma\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 10).unwrap();

    let announced = announced(&space);

    assert!(
        matches!(&announced[..], [Announced::News { kind: Kind::ChangesRequested, detail }] if detail.contains("round 1")),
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
        [Announced::Nothing(format!(
            "review of {}: submission S1 isn't in the review's log, so it's no news of run `fix-anchors`",
            name_of(&repo)
        ))]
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
    let announced: Vec<Vec<Announced>> = untold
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
            vec![Announced::Nothing(format!(
                "review of {}: submission S1 isn't in the review's log, so it's no news of run `fix-anchors`",
                name_of(&repo)
            ))],
            vec![Announced::News {
                kind: Kind::ChangesRequested,
                detail: "the engineer asked for changes on round 1 of its review, in submission S1, with a note on the round"
                    .to_string(),
            }],
        ]
    );
}
