//! What a thread of a review starts with: one of the engineer's comments, or a finding of
//! a reviewer's. A mark and a follow-up name their thread by its id, `C1` or `F1`, and they
//! work the same way on both. The one difference is when a thread opens: a finding says
//! something the engineer can answer at once, and a comment waits for the worker's answer.
//!
//! Findings on one line of one file are one thread, which shows the most serious. The
//! thread is the unit: a mark, a follow-up, or a reply on any of its findings' ids is in
//! the thread, and [`names`] gives every id that names it.

use std::fmt::Write as _;

use crate::comments::{self, Comment};
use crate::error::{Error, advice};
use crate::findings::{self, Entry, Finding};
use crate::verifier::{fence, one_line};

/// What a thread starts with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Subject<'a> {
    Comment(&'a Comment),
    Finding(&'a Finding),
}

impl<'a> Subject<'a> {
    /// The comment in `entries` with the id `id`, or the finding that the thread of the
    /// finding `id` shows. An id the review of `worktree` doesn't hold is refused, as a
    /// comment when it starts with `C`.
    pub(crate) fn find(entries: &'a [Entry], id: &str, worktree: &str) -> anyhow::Result<Self> {
        let shown = findings::thread_of(entries, id).map(|thread| thread.finding.id);
        let id = shown.as_deref().unwrap_or(id);
        Self::all(entries)
            .into_iter()
            .find(|subject| subject.id() == id)
            .ok_or_else(|| {
                let (id, worktree) = (id.to_string(), worktree.to_string());
                if id.starts_with('C') {
                    Error::NoComment { id, worktree }.advise(advice::NO_COMMENT)
                } else {
                    Error::NoFinding { id, worktree }.advise(advice::NO_FINDING)
                }
            })
    }

    /// Every thread in `entries`, in the order the log holds them: each comment, and
    /// each finding that a thread shows. A finding a thread stands for is left out.
    pub(crate) fn all(entries: &'a [Entry]) -> Vec<Self> {
        entries
            .iter()
            .filter_map(|entry| match entry {
                Entry::Comment(comment) => Some(Self::Comment(comment)),
                Entry::Finding(finding) => {
                    let shown = findings::thread_of(entries, &finding.id)?.finding.id;
                    (shown == finding.id).then_some(Self::Finding(finding))
                }
                _ => None,
            })
            .collect()
    }

    /// `C1` or `F1`.
    pub(crate) fn id(self) -> &'a str {
        match self {
            Self::Comment(comment) => &comment.id,
            Self::Finding(finding) => &finding.id,
        }
    }

    /// The round it was made on.
    pub(crate) const fn round(self) -> u32 {
        match self {
            Self::Comment(comment) => comment.round,
            Self::Finding(finding) => finding.round,
        }
    }

    /// Whether the engineer can mark it and follow up on it before the worker answers. A
    /// finding says something to agree with or to dispute. A comment is the engineer's
    /// own, so there's nothing to mark until the worker answers it.
    pub(crate) const fn opens_its_thread(self) -> bool {
        matches!(self, Self::Finding(_))
    }

    /// The start of its thread as the worker reads it, under a heading at `level`: where
    /// it is, what it says, and its code. `submitted` is the round the worker is told of,
    /// so one made on another says which.
    pub(crate) fn opening(self, submitted: u32, level: &str) -> String {
        match self {
            Self::Comment(comment) => {
                let mut text = format!(
                    "{level} {}: {}\n\nThe engineer said:\n\n{}\n",
                    comment.id,
                    comments::place(comment, submitted),
                    comment.body
                );
                if let Some(code) = &comment.code {
                    let fence = fence(code);
                    let _ = write!(text, "\n{fence}\n{code}\n{fence}\n");
                }
                text
            }
            Self::Finding(finding) => {
                let mut place = if finding.end_line > finding.line {
                    format!("`{}:{}-{}`", finding.file, finding.line, finding.end_line)
                } else {
                    format!("`{}:{}`", finding.file, finding.line)
                };
                if finding.round != submitted {
                    let _ = write!(place, ", as round {} froze it", finding.round);
                }
                let fence = fence(&finding.code);
                format!(
                    "{level} {}: {place}\n\nThe {} found, as `{}`:\n\n{}\n\n\
                     Failure scenario: {}\n\n{fence}\n{}\n{fence}\n",
                    finding.id,
                    finding.reviewer.title(),
                    finding.severity.name(),
                    one_line(&finding.summary),
                    one_line(&finding.failure_scenario),
                    finding.code
                )
            }
        }
    }
}

/// Every id that names the thread of `id`: a comment's own, or the id of the finding its
/// thread shows and of each finding it stands for. An id the log doesn't hold names
/// itself alone.
pub(crate) fn names(entries: &[Entry], id: &str) -> Vec<String> {
    match findings::thread_of(entries, id) {
        Some(thread) => std::iter::once(thread.finding.id)
            .chain(thread.merged)
            .collect(),
        None => vec![id.to_string()],
    }
}

/// Whether the worker has answered in the thread of the comment or the finding `id`.
pub(crate) fn answered(entries: &[Entry], id: &str) -> bool {
    let names = names(entries, id);
    entries
        .iter()
        .any(|entry| matches!(entry, Entry::Reply(reply) if names.contains(&reply.on)))
}

#[cfg(test)]
mod tests {
    use std::assert_matches;

    use super::*;
    use crate::comments::Said;
    use crate::error::error_of;
    use crate::findings;
    use crate::reviewer::fixture::{a_finding, name_of, reviewed};

    #[test]
    fn find_gives_a_comment_and_a_finding_and_refuses_an_id_the_review_lacks() {
        let (_state, repo, space) = reviewed();
        findings::record(&space, repo.path(), None, a_finding(), 4).unwrap();
        let said = Said {
            body: "name this".to_string(),
            ..Said::default()
        };
        comments::add(&space, repo.path(), said, 5).unwrap();
        let entries: Vec<Entry> = space.threads(&name_of(&repo)).read().unwrap().records;

        let finding = Subject::find(&entries, "F1", "work").unwrap();
        let comment = Subject::find(&entries, "C1", "work").unwrap();
        let no_comment = Subject::find(&entries, "C7", "work");
        let no_finding = Subject::find(&entries, "F7", "work");

        assert_eq!((finding.id(), finding.opens_its_thread()), ("F1", true));
        assert_eq!((comment.id(), comment.opens_its_thread()), ("C1", false));
        assert_eq!((finding.round(), comment.round()), (1, 1));
        assert_matches!(error_of(&no_comment), Some(Error::NoComment { id, .. }) if id == "C7");
        assert_matches!(error_of(&no_finding), Some(Error::NoFinding { id, .. }) if id == "F7");
        let ids: Vec<&str> = Subject::all(&entries)
            .into_iter()
            .map(Subject::id)
            .collect();
        assert_eq!(ids, ["F1", "C1"]);
    }

    #[test]
    fn opening_gives_a_finding_with_its_place_its_scenario_and_its_code() {
        let (_state, repo, space) = reviewed();
        findings::record(&space, repo.path(), None, a_finding(), 4).unwrap();
        let entries: Vec<Entry> = space.threads(&name_of(&repo)).read().unwrap().records;
        let finding = Subject::find(&entries, "F1", "work").unwrap();

        let same_round = finding.opening(1, "###");
        let later_round = finding.opening(2, "##");

        assert_eq!(
            same_round,
            "### F1: `work.txt:2`\n\nThe standards reviewer found, as `must`:\n\nbeta is never read\n\n\
             Failure scenario: a caller that passes beta gets alpha\n\n```\nbeta\n```\n"
        );
        assert!(
            later_round.starts_with("## F1: `work.txt:2`, as round 1 froze it\n"),
            "{later_round}"
        );
    }
}
