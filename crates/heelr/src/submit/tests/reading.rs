//! `heelr review read --submission`: the file a submission's id names.

use std::assert_matches;

use super::*;

#[test]
fn read_prints_the_file_of_a_submission() {
    let (_state, repo, space) = commented();
    let submitted = submit_as(&with_worker(), &space, &repo, Finish::Send).unwrap();

    let read = read(&space, repo.path(), "S1").unwrap();

    assert_eq!(read.submission, "S1");
    assert_eq!(read.round, 1);
    assert_eq!(Some(&read.path), submitted.path.as_ref());
    assert!(read.to_text().starts_with("# The engineer's review: "));
    assert_eq!(read.fixes, ["C1"]);
}

#[test]
fn read_prints_the_submission_its_id_names() {
    let (_state, repo, space) = commented();
    let hc = with_worker();
    submit_as(&hc, &space, &repo, Finish::Send).unwrap();
    comment_on(&space, &repo, 1, "and this");
    submit_as(&hc, &space, &repo, Finish::Send).unwrap();

    let read = read(&space, repo.path(), "S2").unwrap();

    assert_eq!(read.submission, "S2");
    assert!(read.text.contains("### C2: `work.txt:1`"), "{}", read.text);
}

#[test]
fn read_gives_the_fixes_of_a_submission_whose_thread_was_decided_again() {
    let (_state, repo, space) = commented();
    let hc = with_worker();
    let decide = |action, at| {
        let choice = Some((action, None, None));
        crate::decisions::decide(&space, repo.path(), "C1", choice, at).unwrap();
    };
    submit_as(&hc, &space, &repo, Finish::Send).unwrap();
    decide(crate::record::Action::Fix, 10);
    submit_as(&hc, &space, &repo, Finish::Send).unwrap();
    decide(crate::record::Action::Leave, 12);

    let read = read(&space, repo.path(), "S2").unwrap();

    assert_eq!(read.fixes, ["C1"]);
}

#[test]
fn read_refuses_a_file_whose_id_the_log_does_not_hold() {
    let (_state, repo, space) = commented();
    submit_as(&with_worker(), &space, &repo, Finish::Send).unwrap();
    fs::write(space.submission(&name_of(&repo), "S9"), "not a submission").unwrap();

    let refused = read(&space, repo.path(), "S9").unwrap_err();

    assert_matches!(
        refused.downcast_ref::<Error>(),
        Some(Error::NoSubmission { .. })
    );
}

#[test]
fn read_refuses_an_id_the_log_does_not_hold_and_an_approval_with_no_file() {
    let (_state, repo, space) = reviewed();
    submit_as(&with_worker(), &space, &repo, Finish::Approve).unwrap();
    let approval = read(&space, repo.path(), "S1").unwrap_err();
    let unknown = read(&space, repo.path(), "S2").unwrap_err();

    assert_matches!(
        approval.downcast_ref::<Error>(),
        Some(Error::NoSubmission { .. })
    );
    assert_eq!(
        format!("{unknown:#}"),
        format!(
            "`heelr review show` lists each submission: the review of {} holds nothing to read for submission S2",
            name_of(&repo)
        )
    );
}
