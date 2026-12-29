//! What the engineer says about a round: a comment on a line, a range of lines, a file,
//! or the round as a whole. `heelr review comment` adds it to the review's threads log
//! beside the reviewers' findings, where it's pending until a submission sends it, and `heelr review diff` puts it on its row.
//! `heelr review send` sends it to the run's worker. A question asked with
//! `heelr review ask` is a comment that went to the worker at once.

use std::fmt::Write as _;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::change::Change;
use crate::decisions;
use crate::error::{Error, advice};
use crate::findings::{self, Entry};
use crate::git;
use crate::record::Action;
use crate::review::{self, Round};
use crate::state::{Amend, Space};
use crate::text::for_terminal;

/// Which of a round's two commits a comment's lines are counted in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum Side {
    /// The commit the engineer's diff compares with, [`Round::compared_with`], for a line the
    /// change removed. After a merge that isn't always the review's base.
    Old,
    /// The round's snapshot.
    #[default]
    New,
}

/// A comment the engineer made on a round.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Comment {
    /// `C1`, `C2`, and so on, counted across the review's rounds.
    pub id: String,
    /// The round it was made on.
    pub round: u32,
    pub at: u64,
    /// The file it's about. A comment on the round as a whole has none.
    pub file: Option<String>,
    pub side: Side,
    /// The first line it's about, counted from 1 on its side. A comment on a file has
    /// none.
    pub line: Option<u32>,
    /// The last line it's about.
    pub end_line: Option<u32>,
    /// The commit an old side's lines are counted in, when it's one the branch merged in and
    /// not the review's base.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub old_commit: Option<String>,
    pub body: String,
    /// The lines it's about, as its side's commit holds them.
    pub code: Option<String>,
    /// Whether it's a question that `heelr review ask` sent the worker at once. No
    /// submission sends one.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(test, ts(as = "Option<bool>", optional))]
    pub asked: bool,
    /// What it asks of the change. A question asks nothing until it's decided.
    #[serde(default, skip_serializing_if = "Action::is_fix")]
    #[cfg_attr(test, ts(as = "Option<Action>", optional))]
    pub action: Action,
    /// What to stop raising in this run, on one that leaves something as it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub kind: Option<String>,
}

impl Comment {
    /// One line for a person: the id, the place, and the body with its lines joined.
    pub fn to_line(&self) -> String {
        let body = self.body.lines().map(str::trim).collect::<Vec<_>>();
        let body = body.join(" ");
        let base = match (self.side, &self.old_commit) {
            (Side::Old, Some(commit)) => format!(" in `{}`", review::short(commit)),
            (Side::Old, None) => " in the base".to_string(),
            (Side::New, _) => String::new(),
        };
        match (&self.file, self.line) {
            (Some(file), Some(line)) => format!("{} at {file}:{line}{base}: {body}", self.id),
            (Some(file), None) => format!("{} on {file}: {body}", self.id),
            (None, _) => format!("{} on the round: {body}", self.id),
        }
    }
}

/// Where a comment is, as the worker reads it.
pub(crate) fn place(comment: &Comment, submitted: u32) -> String {
    let mut place = match (&comment.file, comment.line, comment.end_line) {
        (Some(file), Some(line), Some(end)) if end > line => format!("`{file}:{line}-{end}`"),
        (Some(file), Some(line), _) => format!("`{file}:{line}`"),
        (Some(file), None, _) => format!("`{file}`"),
        (None, ..) => "the round".to_string(),
    };
    if comment.side == Side::Old {
        match &comment.old_commit {
            Some(commit) => {
                let _ = write!(
                    place,
                    ", in the file as `{commit}` has it, a commit your branch merged in"
                );
            }
            None => place.push_str(", in the file as it was before your work"),
        }
    }
    if comment.round != submitted {
        let _ = write!(place, ", as round {} froze it", comment.round);
    }
    place
}

/// What the engineer says, and where.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Said {
    /// The round it's on. `None` is the latest.
    pub round: Option<u32>,
    pub file: Option<String>,
    pub line: Option<u32>,
    /// The last line, when the comment covers more than one.
    pub end_line: Option<u32>,
    pub side: Side,
    pub body: String,
    pub action: Action,
    /// What to stop raising in this run.
    pub kind: Option<String>,
}

/// What `heelr review comment` did.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Commented {
    pub schema: u32,
    #[serde(flatten)]
    pub comment: Comment,
    /// What the review reads, which decides whether anyone is sent the comment.
    #[serde(skip)]
    pub(crate) change: Change,
}

impl Commented {
    /// The result as the engineer sees it in a terminal.
    pub fn to_text(&self) -> String {
        for_terminal(&format!(
            "{}: {}",
            self.change.kept(self.comment.action),
            self.comment.to_line()
        ))
    }
}

/// The file a comment names, checked against the round, and the code at its lines. A
/// line is read from the commit of its side. A comment on a whole file can name one the
/// change removed, so either commit can hold it.
fn placed(round: &Round, said: &Said, file: &str) -> anyhow::Result<Option<String>> {
    let commit = match said.side {
        Side::Old => round.compared_with(),
        Side::New => &round.snapshot,
    };
    let Some(line) = said.line else {
        let held = git::lines(&round.root, &round.snapshot, file)?.is_some()
            || git::lines(&round.root, round.compared_with(), file)?.is_some();
        return if held {
            Ok(None)
        } else {
            Err(Error::CommentFile {
                file: file.to_string(),
                round: round.n,
            }
            .advise("give the path from the top of the worktree"))
        };
    };
    let place = |reason: String| {
        Error::FindingPlace {
            file: file.to_string(),
            line,
            reason,
        }
        .advise(advice::PLACE)
    };
    let holder = match said.side {
        Side::Old => match &round.own_from {
            Some(commit) => format!("`{commit}`, which round {} is compared with", round.n),
            None => format!("the base of round {}", round.n),
        },
        Side::New => format!("round {}", round.n),
    };
    let lines = git::lines(&round.root, commit, file)?
        .ok_or_else(|| place(format!("{holder} holds no such file")))?;
    let (first, last) = (line as usize, said.end_line.unwrap_or(line) as usize);
    if first == 0 || last < first || last > lines.len() {
        return Err(place(format!(
            "the file has {} lines in {holder}",
            lines.len()
        )));
    }
    #[expect(
        clippy::indexing_slicing,
        reason = "the check above keeps `first` and `last` within `lines`"
    )]
    Ok(Some(lines[first - 1..last].join("\n")))
}

/// What the engineer says, checked against its round, before it has an id.
pub(crate) struct Draft {
    /// The name the review goes by.
    pub worktree: String,
    pub round: Round,
    file: Option<String>,
    side: Side,
    line: Option<u32>,
    end_line: Option<u32>,
    body: String,
    code: Option<String>,
    action: Action,
    kind: Option<String>,
}

impl Draft {
    /// The comment to add after `entries`. Its id follows the last one already there, so
    /// the caller reads `entries` and writes the comment under one lock, or two comments
    /// at once could take one id.
    pub(crate) fn comment(&self, entries: &[Entry], at: u64, asked: bool) -> Comment {
        // The number after the largest in use, and not a count: a comment that was
        // removed leaves a number free below one that's still pending.
        let last = entries
            .iter()
            .filter_map(|entry| match entry {
                Entry::Comment(comment) => comment.id.strip_prefix('C')?.parse::<u32>().ok(),
                _ => None,
            })
            .max()
            .unwrap_or(0);
        Comment {
            id: format!("C{}", last + 1),
            round: self.round.n,
            at,
            file: self.file.clone(),
            side: self.side,
            line: self.line,
            end_line: self.end_line,
            old_commit: match self.side {
                Side::Old => self.round.own_from.clone(),
                Side::New => None,
            },
            body: self.body.clone(),
            code: self.code.clone(),
            asked,
            action: self.action,
            kind: self.kind.clone(),
        }
    }
}

/// Checks what the engineer says against a round of the review of the worktree `folder`
/// is in: the round `said` names, or the latest. A line must be in the commit of its side,
/// and Heelr reads the code there itself, as it does for a finding.
pub(crate) fn draft(space: &Space, folder: &Path, said: Said) -> anyhow::Result<Draft> {
    let (worktree, rounds) = findings::review_of(space, folder)?;
    let round = match said.round {
        Some(n) => rounds.iter().find(|round| round.n == n).ok_or_else(|| {
            Error::NoRound {
                worktree: worktree.clone(),
                round: n,
            }
            .advise(advice::NO_ROUND)
        })?,
        None => rounds
            .last()
            .expect("`review_of` should refuse a review with no round"),
    };
    let body = said.body.trim().to_string();
    if body.is_empty() {
        return Err(Error::CommentEmpty.advise(advice::COMMENT_EMPTY));
    }
    let file = said.file.as_deref().map(findings::tree_path);
    let code = match &file {
        Some(file) => placed(round, &said, file)?,
        None => None,
    };
    let on_line = file.is_some() && said.line.is_some();
    Ok(Draft {
        round: round.clone(),
        worktree,
        file,
        side: if on_line { said.side } else { Side::New },
        line: said.line.filter(|_| on_line),
        end_line: said.end_line.or(said.line).filter(|_| on_line),
        body,
        code,
        action: said.action,
        kind: decisions::said(said.kind).filter(|_| said.action == Action::Leave),
    })
}

/// Adds a pending comment on a round of the review of the worktree `folder` is in: the
/// round `said` names, or the latest.
///
/// # Errors
///
/// Returns [`Error::NoReview`] when the worktree has no review, [`Error::NoRound`] when `said`
/// names a round it doesn't have, and [`Error::CommentEmpty`] for an empty body. Returns
/// [`Error::CommentFile`] or [`Error::FindingPlace`] when the file or lines aren't in the round,
/// and [`Error::State`] when the threads log can't be read or written.
pub fn add(space: &Space, folder: &Path, said: Said, at: u64) -> anyhow::Result<Commented> {
    let draft = draft(space, folder, said)?;
    space
        .threads(&draft.worktree)
        .append_after(|entries: Vec<Entry>| {
            let comment = draft.comment(&entries, at, false);
            let commented = Commented {
                schema: review::SCHEMA,
                comment: comment.clone(),
                change: draft.round.change(),
            };
            Ok((Some(Entry::Comment(comment)), commented))
        })
}

/// What `heelr review comment --edit` and `--remove` did.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Changed {
    pub schema: u32,
    /// Whether the comment was removed. Otherwise it has a new body.
    pub removed: bool,
    /// The comment as it is now, or as it was when it was removed.
    #[serde(flatten)]
    pub comment: Comment,
}

impl Changed {
    /// The result as the engineer sees it in a terminal.
    pub fn to_text(&self) -> String {
        let did = if self.removed { "removed" } else { "changed" };
        for_terminal(&format!("{did} {}", self.comment.to_line()))
    }
}

/// The comment `id` in `entries`, when it's pending: it isn't a question, and no
/// submission sent it.
fn pending<'a>(entries: &'a [Entry], id: &str, worktree: &str) -> anyhow::Result<&'a Comment> {
    let comment = entries
        .iter()
        .find_map(|entry| match entry {
            Entry::Comment(comment) if comment.id == id => Some(comment),
            _ => None,
        })
        .ok_or_else(|| {
            Error::NoComment {
                id: id.to_string(),
                worktree: worktree.to_string(),
            }
            .advise(advice::NO_COMMENT)
        })?;
    let sent = entries.iter().any(|entry| {
        matches!(entry, Entry::Submission(submission) if submission.comments.iter().any(|sent| sent == id))
    });
    if comment.asked || sent {
        return Err(
            Error::CommentSent { id: id.to_string() }.advise("add a new comment in its place")
        );
    }
    Ok(comment)
}

/// Gives a pending comment of the review of the worktree `folder` is in a new body. Its
/// place, its round, and its id stay as they were. A comment that went to the worker is
/// refused, because the worker has read what it said.
///
/// # Errors
///
/// Returns [`Error::NoReview`] when the worktree has no review, and [`Error::CommentEmpty`] for an
/// empty body. Returns [`Error::NoComment`] when there's no comment `id`, [`Error::CommentSent`]
/// when it went to the worker, and [`Error::State`] when the threads log can't be read or written.
pub fn edit(space: &Space, folder: &Path, id: &str, body: &str) -> anyhow::Result<Changed> {
    let (worktree, _) = findings::review_of(space, folder)?;
    let body = body.trim();
    if body.is_empty() {
        return Err(Error::CommentEmpty.advise(advice::COMMENT_EMPTY));
    }
    let rewritten = |comment: &Comment| Comment {
        body: body.to_string(),
        ..comment.clone()
    };
    let comment = space.threads(&worktree).amend(
        |entries: &[Entry]| pending(entries, id, &worktree).map(rewritten),
        |entry| match entry {
            Entry::Comment(comment) if comment.id == id => {
                Amend::Replace(Entry::Comment(rewritten(comment)))
            }
            _ => Amend::Keep,
        },
    )?;
    Ok(Changed {
        schema: review::SCHEMA,
        removed: false,
        comment,
    })
}

/// Removes a pending comment of the review of the worktree `folder` is in. A comment that
/// went to the worker is refused, and so is one the worker answered: its answer
/// names its id, which a later comment could take.
///
/// # Errors
///
/// Returns [`Error::NoReview`] when the worktree has no review, and [`Error::NoComment`] when
/// there's no comment `id`. Returns [`Error::CommentSent`] when it went to the worker,
/// [`Error::CommentAnswered`] when the worker answered it, and [`Error::State`] when the threads
/// log can't be read or written.
pub fn remove(space: &Space, folder: &Path, id: &str) -> anyhow::Result<Changed> {
    let (worktree, _) = findings::review_of(space, folder)?;
    let comment = space.threads(&worktree).amend(
        |entries: &[Entry]| {
            let comment = pending(entries, id, &worktree)?.clone();
            let answered = entries
                .iter()
                .any(|entry| matches!(entry, Entry::Reply(reply) if reply.on == id));
            if answered {
                return Err(
                    Error::CommentAnswered { id: id.to_string() }.advise("change it with `--edit`")
                );
            }
            Ok(comment)
        },
        |entry| match entry {
            Entry::Comment(comment) if comment.id == id => Amend::Remove,
            _ => Amend::Keep,
        },
    )?;
    Ok(Changed {
        schema: review::SCHEMA,
        removed: true,
        comment,
    })
}

#[cfg(test)]
mod tests {
    use std::assert_matches;
    use std::fs;

    use tempfile::TempDir;

    use super::*;
    use crate::findings::fixture::reply_as_asked;
    use crate::git::fixture::{repository, run};

    /// A space, and a repository whose review has one round. The base holds `work.txt`
    /// with `one` and `two`, and `gone.txt`. The round changes `two` to `2`, adds `three`,
    /// and removes `gone.txt`.
    fn reviewed() -> (TempDir, TempDir, Space) {
        let (state, repo) = (TempDir::new().unwrap(), repository());
        let space = Space::own(state.path(), "sp1").unwrap();
        fs::write(repo.path().join("work.txt"), "one\ntwo\n").unwrap();
        fs::write(repo.path().join("gone.txt"), "old\n").unwrap();
        run(repo.path(), &["add", "."]);
        run(repo.path(), &["commit", "--quiet", "-m", "base"]);
        fs::write(repo.path().join("work.txt"), "one\n2\nthree\n").unwrap();
        fs::remove_file(repo.path().join("gone.txt")).unwrap();
        review::start(&space, "sp1", repo.path(), Some("HEAD"), 1).unwrap();
        (state, repo, space)
    }

    fn on_line(line: u32) -> Said {
        Said {
            file: Some("work.txt".to_string()),
            line: Some(line),
            body: "name this".to_string(),
            ..Said::default()
        }
    }

    /// Every comment the review of `repo` holds.
    fn made_in(space: &Space, repo: &TempDir) -> Vec<Comment> {
        let entries: Vec<Entry> = space.threads(&worktree(repo)).read().unwrap().records;
        entries
            .into_iter()
            .filter_map(|entry| match entry {
                Entry::Comment(comment) => Some(comment),
                _ => None,
            })
            .collect()
    }

    fn worktree(repo: &TempDir) -> String {
        review::worktree_name(&git::root(repo.path()).unwrap())
    }

    #[test]
    fn reply_records_a_workers_answer_to_a_comment() {
        let (_state, repo, space) = reviewed();
        add(&space, repo.path(), on_line(2), 5).unwrap();

        let replied = reply_as_asked(
            &space,
            repo.path(),
            "C1",
            findings::Proposal::Answered,
            " it counts rows ",
            6,
        )
        .unwrap();

        let said = findings::Reply {
            on: "C1".to_string(),
            at: 6,
            proposes: findings::Proposal::Answered,
            note: "it counts rows".to_string(),
            commit: None,
            unasked: false,
        };
        assert_eq!(replied.reply, said);
        let logged = fs::read_to_string(space.threads(&worktree(&repo)).path()).unwrap();
        assert_eq!(
            logged.lines().last().unwrap(),
            r#"{"record":"reply","on":"C1","at":6,"proposes":"answered","note":"it counts rows"}"#
        );
    }

    #[test]
    fn reply_refuses_a_comment_the_review_does_not_hold() {
        let (_state, repo, space) = reviewed();
        add(&space, repo.path(), on_line(2), 5).unwrap();

        let result = reply_as_asked(
            &space,
            repo.path(),
            "C7",
            findings::Proposal::Fixed,
            "named it",
            6,
        );

        let error = result.unwrap_err();
        assert_matches!(error.downcast_ref::<Error>(), Some(Error::NoComment { id, .. }) if id == "C7");
        assert!(
            format!("{error:#}").contains("has no comment C7"),
            "{error:#}"
        );
    }

    #[test]
    fn add_holds_a_comment_with_the_code_the_snapshot_holds_at_its_lines() {
        let (_state, repo, space) = reviewed();
        let said = Said {
            end_line: Some(3),
            body: "  name this\n".to_string(),
            ..on_line(2)
        };

        let comment = add(&space, repo.path(), said, 7).unwrap().comment;

        assert_eq!(comment.id, "C1");
        assert_eq!((comment.round, comment.at), (1, 7));
        assert_eq!(comment.file.as_deref(), Some("work.txt"));
        assert_eq!(comment.side, Side::New);
        assert_eq!((comment.line, comment.end_line), (Some(2), Some(3)));
        assert_eq!(comment.body, "name this");
        assert_eq!(comment.code.as_deref(), Some("2\nthree"));
    }

    #[test]
    fn add_keeps_a_kind_only_for_a_comment_that_leaves_the_code() {
        let (_state, repo, space) = reviewed();
        let said = |action| Said {
            action,
            kind: Some(" names ".to_string()),
            ..on_line(2)
        };

        let fix = add(&space, repo.path(), said(Action::Fix), 7).unwrap();
        let leave = add(&space, repo.path(), said(Action::Leave), 8).unwrap();

        assert_eq!(fix.comment.kind, None);
        assert_eq!(leave.comment.kind.as_deref(), Some("names"));
        assert_eq!(
            leave.to_text(),
            "`Leave it`, and goes when you finish: C2 at work.txt:2: name this"
        );
        assert_eq!(made_in(&space, &repo), [fix.comment, leave.comment]);
    }

    #[test]
    fn add_reads_a_line_of_the_old_side_from_the_base() {
        let (_state, repo, space) = reviewed();
        let said = Said {
            side: Side::Old,
            ..on_line(2)
        };

        let comment = add(&space, repo.path(), said, 7).unwrap().comment;

        assert_eq!(comment.side, Side::Old);
        assert_eq!((comment.line, comment.end_line), (Some(2), Some(2)));
        assert_eq!(comment.code.as_deref(), Some("two"));
    }

    #[test]
    fn add_refuses_a_line_its_side_does_not_hold() {
        let (_state, repo, space) = reviewed();
        let past_the_base = Said {
            side: Side::Old,
            ..on_line(3)
        };
        let removed = Said {
            file: Some("gone.txt".to_string()),
            ..on_line(1)
        };

        let old = add(&space, repo.path(), past_the_base, 7).unwrap_err();
        let new = add(&space, repo.path(), on_line(4), 7).unwrap_err();
        let zero = add(&space, repo.path(), on_line(0), 7).unwrap_err();
        let missing = add(&space, repo.path(), removed, 7).unwrap_err();

        assert_eq!(
            format!("{old:#}"),
            "give the path from the top of the worktree, and a line of the file as the round froze it: work.txt:3 isn't a place in the round: the file has 2 lines in the base of round 1"
        );
        assert!(format!("{new:#}").contains("3 lines in round 1"), "{new:#}");
        assert_matches!(
            zero.downcast_ref::<Error>(),
            Some(Error::FindingPlace { line: 0, .. })
        );
        assert!(
            format!("{missing:#}").contains("round 1 holds no such file"),
            "{missing:#}"
        );
        assert_eq!(made_in(&space, &repo), []);
    }

    #[test]
    fn add_refuses_a_folder_with_a_line_or_without_one() {
        let (state, repo) = (TempDir::new().unwrap(), repository());
        let space = Space::own(state.path(), "sp1").unwrap();
        fs::create_dir(repo.path().join("src")).unwrap();
        fs::write(repo.path().join("src/a.txt"), "alpha\n").unwrap();
        review::start(&space, "sp1", repo.path(), None, 1).unwrap();
        let on_folder = |line| Said {
            file: Some("src".to_string()),
            line,
            body: "why".to_string(),
            ..Said::default()
        };

        let with_line = add(&space, repo.path(), on_folder(Some(1)), 5).unwrap_err();
        let whole = add(&space, repo.path(), on_folder(None), 5).unwrap_err();

        assert_eq!(
            format!("{with_line:#}"),
            "give the path from the top of the worktree, and a line of the file as the round froze it: src:1 isn't a place in the round: round 1 holds no such file"
        );
        assert_matches!(whole.downcast_ref::<Error>(), Some(Error::CommentFile { file, round: 1 }) if file == "src");
    }

    #[test]
    fn add_refuses_a_range_that_ends_before_it_starts() {
        let (_state, repo, space) = reviewed();
        let said = Said {
            end_line: Some(1),
            ..on_line(2)
        };

        let refused = add(&space, repo.path(), said, 7).unwrap_err();

        assert_matches!(
            refused.downcast_ref::<Error>(),
            Some(Error::FindingPlace { .. })
        );
    }

    #[test]
    fn add_holds_a_comment_on_a_file_that_either_commit_holds() {
        let (_state, repo, space) = reviewed();
        let on = |file: &str| Said {
            file: Some(file.to_string()),
            body: "why".to_string(),
            ..Said::default()
        };

        let kept = add(&space, repo.path(), on("./work.txt"), 7).unwrap();
        let removed = add(&space, repo.path(), on("gone.txt"), 8).unwrap();
        let never = add(&space, repo.path(), on("never.txt"), 9).unwrap_err();

        assert_eq!(kept.comment.file.as_deref(), Some("work.txt"));
        assert_eq!((kept.comment.line, kept.comment.end_line), (None, None));
        assert_eq!(kept.comment.code, None);
        assert_eq!(removed.comment.id, "C2");
        assert_eq!(
            format!("{never:#}"),
            "give the path from the top of the worktree: never.txt isn't a file of round 1 or of its base"
        );
    }

    #[test]
    fn add_holds_a_comment_on_the_round_with_no_place() {
        let (_state, repo, space) = reviewed();
        let said = Said {
            body: "split this change".to_string(),
            line: Some(2),
            side: Side::Old,
            ..Said::default()
        };

        let comment = add(&space, repo.path(), said, 7).unwrap().comment;

        assert_eq!(comment.file, None);
        assert_eq!((comment.line, comment.end_line), (None, None));
        assert_eq!(comment.side, Side::New);
        assert_eq!(comment.code, None);
    }

    #[test]
    fn add_refuses_a_comment_that_says_nothing() {
        let (_state, repo, space) = reviewed();
        let said = Said {
            body: " \n".to_string(),
            ..on_line(1)
        };

        let refused = add(&space, repo.path(), said, 7).unwrap_err();

        assert_matches!(refused.downcast_ref::<Error>(), Some(Error::CommentEmpty));
        assert_eq!(made_in(&space, &repo), []);
    }

    #[test]
    fn add_numbers_comments_apart_from_findings() {
        let (_state, repo, space) = reviewed();
        let finding = findings::Report {
            reviewer: findings::Reviewer::Standards,
            file: "work.txt".to_string(),
            line: 1,
            end_line: None,
            severity: findings::Severity::Must,
            summary: "one is wrong".to_string(),
            failure_scenario: "a caller gets one".to_string(),
            evidence: None,
            instances: Vec::new(),
            not_same: Vec::new(),
            marked: crate::replies::marked,
        };
        findings::record(&space, repo.path(), None, finding, 2).unwrap();
        add(&space, repo.path(), on_line(1), 3).unwrap();

        let second = add(&space, repo.path(), on_line(2), 4).unwrap();

        assert_eq!(second.comment.id, "C2");
    }

    /// Opens round 2, which adds `more.txt`.
    fn second_round(repo: &TempDir, space: &Space) {
        fs::write(repo.path().join("more.txt"), "more\n").unwrap();
        review::start(space, "sp1", repo.path(), None, 2).unwrap();
    }

    #[test]
    fn add_uses_the_latest_round_or_the_one_it_is_given() {
        let (_state, repo, space) = reviewed();
        second_round(&repo, &space);
        let on_more = Said {
            file: Some("more.txt".to_string()),
            ..on_line(1)
        };
        let earlier = Said {
            round: Some(1),
            ..on_more.clone()
        };
        let absent = Said {
            round: Some(3),
            ..on_line(1)
        };

        let latest = add(&space, repo.path(), on_more, 7).unwrap();
        let before_it_existed = add(&space, repo.path(), earlier, 8).unwrap_err();
        let no_round = add(&space, repo.path(), absent, 9).unwrap_err();

        assert_eq!(latest.comment.round, 2);
        assert!(
            format!("{before_it_existed:#}").contains("round 1 holds no such file"),
            "{before_it_existed:#}"
        );
        assert_matches!(
            no_round.downcast_ref::<Error>(),
            Some(Error::NoRound { round: 3, .. })
        );
    }

    #[test]
    fn add_refuses_a_worktree_with_no_round() {
        let (state, repo) = (TempDir::new().unwrap(), repository());
        let space = Space::own(state.path(), "sp1").unwrap();

        let refused = add(&space, repo.path(), on_line(1), 7).unwrap_err();

        assert_matches!(
            refused.downcast_ref::<Error>(),
            Some(Error::NoReview { .. })
        );
    }

    #[test]
    fn a_comment_is_logged_as_a_comment_record_with_its_side() {
        let (_state, repo, space) = reviewed();
        add(&space, repo.path(), on_line(1), 3).unwrap();

        let log = fs::read_to_string(space.threads(&worktree(&repo)).path()).unwrap();

        let line: serde_json::Value = serde_json::from_str(log.trim()).unwrap();
        assert_eq!(line["record"], "comment");
        assert_eq!(line["side"], "new");
        assert_eq!(line["id"], "C1");
    }

    #[test]
    fn to_line_says_the_id_the_place_and_the_body_on_one_line() {
        let comment = |file: Option<&str>, line: Option<u32>, side| Comment {
            id: "C4".to_string(),
            round: 1,
            at: 0,
            file: file.map(String::from),
            side,
            line,
            end_line: line,
            old_commit: None,
            body: "name this\n  and test it".to_string(),
            code: None,
            asked: false,
            action: Action::Fix,
            kind: None,
        };

        let lines = [
            comment(Some("src/lib.rs"), Some(12), Side::New).to_line(),
            comment(Some("src/lib.rs"), Some(12), Side::Old).to_line(),
            comment(Some("src/lib.rs"), None, Side::New).to_line(),
            comment(None, None, Side::New).to_line(),
        ];

        assert_eq!(
            lines,
            [
                "C4 at src/lib.rs:12: name this and test it",
                "C4 at src/lib.rs:12 in the base: name this and test it",
                "C4 on src/lib.rs: name this and test it",
                "C4 on the round: name this and test it",
            ]
        );
    }

    #[test]
    fn edit_gives_a_pending_comment_a_new_body_and_keeps_its_place() {
        let (_state, repo, space) = reviewed();
        let first = add(&space, repo.path(), on_line(2), 7).unwrap().comment;
        add(&space, repo.path(), on_line(3), 8).unwrap();

        let changed = edit(&space, repo.path(), "C1", "  call it two\n").unwrap();

        let made = made_in(&space, &repo);
        assert_eq!(
            changed.comment,
            Comment {
                body: "call it two".to_string(),
                ..first
            }
        );
        assert!(!changed.removed);
        assert_eq!(made[0], changed.comment);
        assert_eq!(made[1].body, "name this");
        assert_eq!(changed.to_text(), "changed C1 at work.txt:2: call it two");
    }

    #[test]
    fn to_text_prints_a_body_with_nothing_a_terminal_acts_on_and_the_log_keeps_it() {
        let (_state, repo, space) = reviewed();
        let body = "a\u{1b}[31m\u{202e}b";
        let said = Said {
            body: body.to_string(),
            ..on_line(2)
        };

        let added = add(&space, repo.path(), said, 7).unwrap();
        let edited = edit(&space, repo.path(), "C1", body).unwrap();
        let kept = made_in(&space, &repo);
        let removed = remove(&space, repo.path(), "C1").unwrap();

        for text in [added.to_text(), edited.to_text(), removed.to_text()] {
            assert!(text.ends_with(": a\u{fffd}[31m\u{fffd}b"), "{text:?}");
        }
        assert_eq!(kept[0].body, body);
        assert_eq!(removed.comment.body, body);
    }

    #[test]
    fn edit_refuses_a_body_that_says_nothing_and_leaves_the_comment_as_it_was() {
        let (_state, repo, space) = reviewed();
        add(&space, repo.path(), on_line(2), 7).unwrap();

        let refused = edit(&space, repo.path(), "C1", " \n").unwrap_err();

        assert_matches!(refused.downcast_ref::<Error>(), Some(Error::CommentEmpty));
        let made = made_in(&space, &repo);
        assert_eq!(made[0].body, "name this");
    }

    #[test]
    fn remove_takes_a_pending_comment_out_and_leaves_the_others() {
        let (_state, repo, space) = reviewed();
        add(&space, repo.path(), on_line(2), 7).unwrap();
        add(&space, repo.path(), on_line(3), 8).unwrap();

        let changed = remove(&space, repo.path(), "C1").unwrap();

        let ids: Vec<String> = made_in(&space, &repo)
            .into_iter()
            .map(|comment| comment.id)
            .collect();
        assert!(changed.removed);
        assert_eq!(changed.comment.id, "C1");
        assert_eq!(ids, ["C2"]);
        assert_eq!(changed.to_text(), "removed C1 at work.txt:2: name this");
    }

    #[test]
    fn remove_refuses_a_pending_comment_the_worker_answered() {
        let (_state, repo, space) = reviewed();
        add(&space, repo.path(), on_line(2), 7).unwrap();
        let answered = findings::Proposal::Answered;
        reply_as_asked(&space, repo.path(), "C1", answered, "it counts", 8).unwrap();

        let refused = remove(&space, repo.path(), "C1");

        let error = refused.unwrap_err();
        assert_matches!(error.downcast_ref::<Error>(), Some(Error::CommentAnswered { id }) if id == "C1");
        assert_eq!(
            format!("{error:#}"),
            "change it with `--edit`: the worker has answered C1, so it can't be removed"
        );
        assert_eq!(made_in(&space, &repo).len(), 1);
    }

    #[test]
    fn add_gives_no_comment_the_id_of_one_still_pending_after_another_was_removed() {
        let (_state, repo, space) = reviewed();
        add(&space, repo.path(), on_line(2), 7).unwrap();
        add(&space, repo.path(), on_line(3), 8).unwrap();
        remove(&space, repo.path(), "C1").unwrap();

        let next = add(&space, repo.path(), on_line(1), 9).unwrap();

        assert_eq!(next.comment.id, "C3");
    }

    #[test]
    fn edit_and_remove_refuse_a_comment_the_review_does_not_hold() {
        let (_state, repo, space) = reviewed();
        add(&space, repo.path(), on_line(2), 7).unwrap();

        let edited = edit(&space, repo.path(), "C9", "more").unwrap_err();
        let removed = remove(&space, repo.path(), "C9").unwrap_err();

        assert_matches!(edited.downcast_ref::<Error>(), Some(Error::NoComment { id, .. }) if id == "C9");
        assert_matches!(removed.downcast_ref::<Error>(), Some(Error::NoComment { id, .. }) if id == "C9");
    }

    #[test]
    fn edit_and_remove_refuse_a_comment_a_submission_sent() {
        let (_state, repo, space) = reviewed();
        add(&space, repo.path(), on_line(2), 7).unwrap();
        let submission: Entry = serde_json::from_str(
            r#"{"record":"submission","id":"S1","round":1,"at":9,"verdict":"request-changes","body":null,"comments":["C1"]}"#,
        )
        .unwrap();
        space.threads(&worktree(&repo)).append(&submission).unwrap();

        let edited = edit(&space, repo.path(), "C1", "more").unwrap_err();
        let removed = remove(&space, repo.path(), "C1").unwrap_err();

        assert_eq!(
            format!("{edited:#}"),
            "add a new comment in its place: C1 already went to the worker, so it can't be changed or removed"
        );
        assert_matches!(
            removed.downcast_ref::<Error>(),
            Some(Error::CommentSent { .. })
        );
        let made = made_in(&space, &repo);
        assert_eq!(made[0].body, "name this");
    }

    #[test]
    fn edit_and_remove_refuse_a_question_that_was_asked() {
        let (_state, repo, space) = reviewed();
        let added = add(&space, repo.path(), on_line(2), 7).unwrap().comment;
        let question = Entry::Comment(Comment {
            id: "C2".to_string(),
            asked: true,
            ..added
        });
        space.threads(&worktree(&repo)).append(&question).unwrap();

        let edited = edit(&space, repo.path(), "C2", "more").unwrap_err();
        let removed = remove(&space, repo.path(), "C2").unwrap_err();

        assert_matches!(
            edited.downcast_ref::<Error>(),
            Some(Error::CommentSent { .. })
        );
        assert_matches!(
            removed.downcast_ref::<Error>(),
            Some(Error::CommentSent { .. })
        );
    }

    #[test]
    fn commented_says_what_the_comment_asks_and_when_it_goes() {
        let (_state, repo, space) = reviewed();

        let commented = add(&space, repo.path(), on_line(2), 3).unwrap();

        assert_eq!(
            commented.to_text(),
            "`Fix it`, and goes when you finish: C1 at work.txt:2: name this"
        );
        let json = serde_json::to_value(&commented).unwrap();
        assert_eq!((&json["schema"], &json["id"]), (&1.into(), &"C1".into()));
    }
}
