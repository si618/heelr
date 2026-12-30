//! A round's diff as rows, for the review surface to draw. `heelr review diff` reads the
//! run's own change up to the snapshot a round froze, numbers each line, and
//! puts each of the round's findings on the row it's about. A mod draws the rows and
//! decides nothing.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use serde::Serialize;

use crate::comments::Side;
use crate::error::{Error, advice, error_of};
use crate::findings::{self, Reviewer};
use crate::finish;
use crate::fixes;
use crate::git::{self, Change};
use crate::hc::Hc;
use crate::pr::Pull;
use crate::review::{self, After, Summary, after, summary};
use crate::reviewers;
use crate::reviewing::{self, Live, Standing};
use crate::run::{self, RunBrief};
use crate::settings::{self, Key, Set};
use crate::state::Space;
use crate::text::for_terminal;
use crate::threads::{self, Group, Thread};
use crate::waiting::{self, Waited};

/// What a row of a diff is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "RowKind"))]
pub enum Kind {
    /// A hunk's heading, such as `@@ -1,3 +1,4 @@`.
    Hunk,
    /// A line both sides hold.
    Context,
    Added,
    Removed,
    /// What git says about the line above, such as that the file ends with no newline.
    Note,
}

/// One row of a file's diff.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "DiffRow"))]
pub struct Row {
    pub kind: Kind,
    /// The line's number in the base, counted from 1. An added line has none.
    pub old: Option<u32>,
    /// The line's number in the round's snapshot. A removed line has none.
    pub new: Option<u32>,
    /// The line without its marker.
    pub text: String,
    /// The threads on this line, by id.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(test, ts(as = "Option<Vec<String>>", optional))]
    pub threads: Vec<String>,
}

/// What a round did to a file, as git's headings for it say.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "FileStatus"))]
pub enum Status {
    Added,
    Deleted,
    Renamed,
    #[default]
    Modified,
}

/// One file of a round's diff.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "DiffFile"))]
pub struct File {
    #[serde(flatten)]
    pub change: Change,
    pub status: Status,
    /// Whether git treats the file as binary, so it has no rows.
    pub binary: bool,
    /// Whether the rows hold every line of the file, because the command was asked to
    /// expand it. A surface then folds the lines far from a change itself.
    pub whole: bool,
    /// Whether the rows were left out because the round's diff is large. A surface asks
    /// for them with `--rows <path>` when it shows the file.
    pub held: bool,
    /// Whether the file is held though it was asked for, because the rows of the files
    /// asked for weigh more than a surface can take. Asking again gives the same answer.
    pub too_large: bool,
    /// What the file's added and removed lines are, as a short string. It's the same
    /// whether or not the rows are here, so a surface can tell that a later round changed
    /// the file again.
    pub digest: String,
    /// How many lines the snapshot's file has, which bounds the numbers a gap can show.
    /// `None` for an added, a deleted, or a binary file.
    pub lines: Option<u32>,
    pub rows: Vec<Row>,
}

/// How large the rows of a diff can be, counted as [`weight`] counts them, before
/// [`of_round_held`] leaves some files' rows out. The Herdr app gives a mod 8 MiB of a
/// program's output, which `hc exec` carries as base64, and a mod reads the diff again
/// every few seconds.
pub const HOLD_OVER: usize = 2_000_000;

/// What a row adds to the printed JSON beside its text: its kind and its two numbers.
const ROW_OVERHEAD: usize = 48;

/// A round's diff, as `heelr review diff` prints it.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "ReviewDiff"))]
pub struct Diff {
    pub schema: u32,
    pub space: String,
    /// The name the review goes by: the worktree's folder name.
    pub worktree: String,
    /// The pull request the review is of. Null for a run's review.
    pub pull: Option<Pull>,
    /// The pull request's description as of this round, as its author wrote it. Null for a run's
    /// review, and for a round last opened before Heelr kept one.
    pub description: Option<String>,
    /// The brief of the run the round reviews. Null for a pull request's review, a round no run
    /// was delivered for, and a brief that's gone or that a start after the delivery wrote over.
    pub brief: Option<RunBrief>,
    pub round: u32,
    /// Every round of the review, the oldest first.
    pub rounds: Vec<Summary>,
    /// The commit the diff compares with: the newest one the branch merged in from a base
    /// branch, when it leaves out all that merges brought in, or the review's base.
    pub base: String,
    /// `base` again when it's a commit the branch merged in, for a surface to name on an old
    /// line. Null when it's the review's base.
    pub old_commit: Option<String>,
    /// Why the diff can still hold work merged in from a base branch, and leave out a file the
    /// run put back. Null when it can't.
    pub merged_note: Option<String>,
    /// The new files held back from the round or since it opened, and the command that adds one,
    /// as one text. Null when none is held back.
    pub held_back_note: Option<String>,
    /// The commit that holds the worktree as the round froze it.
    pub snapshot: String,
    pub files: Vec<File>,
    /// The round's own threads, and each earlier one that isn't over, or that the drover left and
    /// the engineer hasn't decided.
    pub threads: Vec<Thread>,
    /// The reviewers Heelr started for the round that haven't said they're done, so the
    /// round's findings aren't all in yet.
    pub reading: Vec<Reviewer>,
    /// The reviewers of the round whose terminal ended before they finished it, so nobody reads it
    /// for them. `Diff::ask` moves them here from `reading`.
    pub ended: Vec<Reviewer>,
    /// The reviewers that read the round and said they're done, in the order the round
    /// started them.
    pub read_by: Vec<Reviewer>,
    /// The round's threads on a line or a file the diff doesn't show, by id. An earlier
    /// round's thread is on no row, because its lines are counted in its own round.
    pub unplaced: Vec<String>,
    /// What came after the review's latest round, whichever round this is. Null when nothing did.
    pub after: Option<After>,
    /// Where the review stands, whichever round this is.
    pub standing: Standing,
    /// What finishing the review now would send, whichever round this is.
    pub finish: finish::List,
    /// The submissions that wait for a blocked worker, by id. The space's watcher sends
    /// each once the worker isn't blocked.
    pub waiting: Vec<String>,
    /// What became of each submission of the review that waited for a blocked worker and
    /// waits no longer: the worker the watcher sent it to, or the run that ended.
    pub waited: Vec<Waited>,
    /// How a surface lays the diff out when it opens: what `review.layout` is here.
    pub layout: String,
    /// The colours a surface draws added and removed lines in: what `review.colours` is here.
    pub colours: String,
    /// Why the settings can't be read, and what the diff uses the default of: the rounds, or
    /// in a demo with real agents perhaps only the layout and colours. Null when they can be read.
    pub settings_error: Option<String>,
}

/// The diff of round `round` of the review of the worktree `folder` is in, or of its
/// latest round, with every file's rows. It reads the round as it was frozen, whatever
/// the worktree holds now.
///
/// # Errors
///
/// Returns [`Error::NotARepository`] when `folder` isn't in a repository, [`Error::NoReview`] when
/// its worktree has no review, and [`Error::NoRound`] when the round isn't there. Returns
/// [`Error::Git`] when git can't read the round's commits, and [`Error::State`] when the review's
/// logs can't be read.
pub fn of_round(
    space: &Space,
    space_id: &str,
    folder: &Path,
    round: Option<u32>,
    expand: &[String],
) -> anyhow::Result<Diff> {
    read(space, space_id, folder, round, expand, None)
}

/// The diff [`of_round`] gives, for a surface that can't take a diff of any size. When
/// the rows weigh more than `hold_over`, the largest files' rows are left out until the
/// rest fit, and each such file is `held`. A file that `rows` or `expand` names isn't
/// counted with them, so a surface asks for a held file when it shows it. The files asked
/// for have `hold_over` of their own between them, so the whole diff weighs twice
/// `hold_over` at most. The largest of them over that are held too, and each is
/// `too_large`.
///
/// # Errors
///
/// Returns [`Error::NotARepository`] when `folder` isn't in a repository, [`Error::NoReview`] when
/// its worktree has no review, and [`Error::NoRound`] when the round isn't there. Returns
/// [`Error::Git`] when git can't read the round's commits, and [`Error::State`] when the review's
/// logs can't be read.
pub fn of_round_held(
    space: &Space,
    space_id: &str,
    folder: &Path,
    round: Option<u32>,
    expand: &[String],
    rows: &[String],
    hold_over: usize,
) -> anyhow::Result<Diff> {
    let keep: Vec<String> = expand
        .iter()
        .chain(rows)
        .map(|path| findings::tree_path(path))
        .collect();
    read(
        space,
        space_id,
        folder,
        round,
        expand,
        Some((&keep, hold_over)),
    )
}

fn read(
    space: &Space,
    space_id: &str,
    folder: &Path,
    round: Option<u32>,
    expand: &[String],
    hold: Option<(&[String], usize)>,
) -> anyhow::Result<Diff> {
    let root = git::root(folder)?;
    let worktree = review::worktree_name(&root);
    let rounds = review::rounds(space, &worktree, &root)?;
    let found = match round {
        Some(n) => rounds.iter().find(|round| round.n == n),
        None => rounds.last(),
    };
    let Some(found) = found else {
        return Err(match round {
            Some(round) if !rounds.is_empty() => {
                Error::NoRound { worktree, round }.advise(advice::NO_ROUND)
            }
            _ => Error::NoReview { worktree }.advise(advice::NO_REVIEW),
        });
    };
    let changes = git::changes(&root, found.compared_with(), &found.snapshot)?;
    let patch = git::patch(&root, found.compared_with(), &found.snapshot)?;
    let sections = parse(&patch);
    // The two calls list the same files in the same order, so a file's rows are the
    // section at its place. A count that differs would put rows under the wrong file.
    if sections.len() != changes.len() {
        return Err(Error::Git {
            args: vec!["diff".to_string()],
            folder: root,
            stderr: format!(
                "the patch holds {} files and `--numstat` counted {}",
                sections.len(),
                changes.len()
            ),
        }
        .into());
    }
    let mut files: Vec<File> = Vec::new();
    for (change, section) in changes.into_iter().zip(sections) {
        if found.leaves_out(&change) {
            continue;
        }
        files.push(File {
            change,
            status: section.status,
            binary: section.binary,
            whole: false,
            held: false,
            too_large: false,
            digest: digest(&section.rows),
            lines: None,
            rows: section.rows,
        });
    }
    count_lines(&root, found, &mut files)?;
    expand_files(&root, found, &mut files, expand)?;
    let (_, done) = findings::threads(space, &worktree, found.n)?;
    let started = reviewers::of_round(space, &worktree, found.n)?;
    let read_by = findings::read_by(&done, &started);
    let reading = finish::reading(space, &worktree, found.n, &started, &done);
    let entries = findings::entries(space, &worktree)?;
    let Configured {
        handed,
        layout,
        colours,
        settings_error,
    } = configured(space, &worktree, &rounds)?;
    let change = found.change();
    let mut threads = change.word(threads::all(&entries, &handed));
    let latest = rounds.last().map_or(found.n, |last| last.n);
    let still_reading = finish::still_reading(space, &worktree, latest)?;
    let approved = finish::approved(&entries, latest);
    let mut finish = finish::list(change, &threads, latest, approved, &still_reading);
    let standing = reviewing::standing(
        space,
        &worktree,
        &rounds,
        entries,
        &threads,
        &mut finish,
        still_reading,
    )?;
    let after = match rounds.last() {
        Some(last) => after::of(space, last, &threads)?,
        None => None,
    };
    // The list of rounds counts the settled threads, which the page leaves out.
    let mut summaries = summary::of(&rounds, &threads);
    for (round, summary) in rounds.iter().zip(&mut summaries) {
        // A settings file that Heelr refuses can't say who should have read it.
        summary.found_nothing = !summary.has_findings()
            && reviewing::read_clean(space, &worktree, round).unwrap_or(false);
    }
    threads.retain(|thread| threads::shown_in(thread, found.n));
    let unplaced = place(&mut files, &threads, found.n);
    // After the threads are placed, so a held file's aren't listed as
    // being on a line the diff doesn't show.
    if let Some((keep, hold_over)) = hold {
        hold_largest(&mut files, keep, hold_over);
    }
    let waited = waiting::waited(space, &worktree)?;
    let held_back = review::held_back::latest(space, &worktree, found)?;
    let held_back_note = review::held_back::note(&held_back);
    let waiting = waiting::of_worktree(space, &worktree)?
        .into_iter()
        .map(|kept| kept.submission)
        .collect();
    Ok(Diff {
        schema: review::SCHEMA,
        space: space_id.to_string(),
        worktree,
        pull: change.pull(&root)?,
        description: change.description(&root, found.n)?,
        brief: match fixes::delivery_of(space, found)? {
            Some(delivery) => run::brief_of(space, &delivery.run, delivery.at)?,
            None => None,
        },
        round: found.n,
        rounds: summaries,
        base: found.compared_with().to_string(),
        old_commit: found.own_from.clone(),
        merged_note: found.merged_note(),
        held_back_note,
        snapshot: found.snapshot.clone(),
        files,
        threads,
        reading,
        ended: Vec::new(),
        read_by,
        unplaced,
        after,
        standing,
        finish,
        waiting,
        waited,
        layout,
        colours,
        settings_error,
    })
}

/// What a diff takes from the settings.
struct Configured {
    /// The findings that went back to the worker, which `review.rounds` decides.
    handed: BTreeSet<String>,
    layout: String,
    colours: String,
    settings_error: Option<String>,
}

/// What the settings give the review of `worktree`. The layout, the colours, and the rounds each
/// have their default when a file they read can't be read, so the engineer can still read the review.
fn configured(
    space: &Space,
    worktree: &str,
    rounds: &[review::Round],
) -> anyhow::Result<Configured> {
    let allowed = settings::REVIEW_ROUNDS;
    let ([layout, colours], reading_error) = unless_refused(reading(space), || {
        Ok([settings::LAYOUTS[0], settings::COLOURS[0]].map(str::to_string))
    })?;
    let (handed, rounds_error) =
        unless_refused(reviewing::handed_back(space, worktree, rounds), || {
            reviewing::handed_back_within(space, worktree, rounds, |_| Ok(allowed))
        })?;
    Ok(Configured {
        handed,
        layout,
        colours,
        // In a demo the engineer's file can fail alone, and it doesn't set the rounds.
        settings_error: rounds_error.map(|error| {
            format!(
                "{error}. This review uses the default of {allowed} rounds, so a finding's state can be wrong."
            )
        }).or(reading_error.map(|error| format!("{error}. This review uses the default layout and colours."))),
    })
}

/// What `read` gives, or `default` and the reason when Heelr refused a settings file. Any
/// other error is returned.
fn unless_refused<T>(
    read: anyhow::Result<T>,
    default: impl FnOnce() -> anyhow::Result<T>,
) -> anyhow::Result<(T, Option<String>)> {
    match error_of(&read) {
        Some(error @ Error::Settings { .. }) => Ok((default()?, Some(error.to_string()))),
        _ => Ok((read?, None)),
    }
}

/// What `review.layout` and `review.colours` are for `space`. A repository can't set them.
fn reading(space: &Space) -> anyhow::Result<[String; 2]> {
    let mut levels = settings::levels(space, run::now())?;
    // How a diff looks is the engineer's in a demo too, unless its agents are fake.
    if space.demo().is_some_and(|demo| !demo.fake) {
        levels.user = settings::read_reading(space.settings_file())?;
    }
    Ok([Key::ReviewLayout, Key::ReviewColours]
        .map(|key| settings::resolve(key, None, &Set::default(), &levels).to_string()))
}

/// What a file's rows add to the printed JSON, near enough to compare files and to keep a
/// diff under a size.
fn weight(file: &File) -> usize {
    file.rows
        .iter()
        .map(|row| row.text.len() + ROW_OVERHEAD)
        .sum()
}

/// Leaves out the rows of the largest files until what's left weighs `hold_over` or less.
/// A file `keep` names isn't counted with the others, so asking for one file's rows
/// changes no other file. The files `keep` names are held the same way among themselves,
/// and each one held is `too_large`, so no call prints more than a surface can take.
fn hold_largest(files: &mut [File], keep: &[String], hold_over: usize) {
    let (asked, others): (Vec<&mut File>, Vec<&mut File>) = files
        .iter_mut()
        .filter(|file| !file.rows.is_empty())
        .partition(|file| keep.contains(&file.change.path));
    for file in over(others, hold_over) {
        file.rows = Vec::new();
        file.held = true;
    }
    for file in over(asked, hold_over) {
        file.rows = Vec::new();
        file.held = true;
        file.too_large = true;
        // An expanded file's rows were every line of it.
        file.whole = false;
    }
}

/// The largest of `files` to leave out for the rest to weigh `hold_over` or less. Of two
/// files of one weight, the earlier is left out first. So a round always holds the same
/// files.
fn over(mut files: Vec<&mut File>, hold_over: usize) -> Vec<&mut File> {
    let mut total: usize = files.iter().map(|file| weight(file)).sum();
    files.sort_by_key(|file| std::cmp::Reverse(weight(file)));
    files
        .into_iter()
        .take_while(|file| {
            let held = total > hold_over;
            if held {
                total -= weight(file);
            }
            held
        })
        .collect()
}

/// What a file's added and removed lines are, as 16 hex digits of FNV-1a. It leaves out
/// the lines both sides hold, so it's the same when the file is expanded.
fn digest(rows: &[Row]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut take = |bytes: &[u8]| {
        for byte in bytes {
            hash = (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    for row in rows {
        let marker: &[u8] = match row.kind {
            Kind::Added => b"+",
            Kind::Removed => b"-",
            Kind::Hunk | Kind::Context | Kind::Note => continue,
        };
        take(marker);
        take(row.text.as_bytes());
        take(b"\n");
    }
    format!("{hash:016x}")
}

/// Gives each of `files` with lines its diff doesn't show how many it has in all.
fn count_lines(root: &Path, round: &review::Round, files: &mut [File]) -> anyhow::Result<()> {
    let goes_on = |file: &&mut File| {
        !file.rows.is_empty() && matches!(file.status, Status::Modified | Status::Renamed)
    };
    let mut files: Vec<&mut File> = files.iter_mut().filter(goes_on).collect();
    let paths: Vec<&str> = files.iter().map(|file| file.change.path.as_str()).collect();
    let sizes: BTreeMap<String, Option<u32>> = git::sizes(root, &round.snapshot, &paths)?
        .into_iter()
        .map(|size| (size.path, size.added))
        .collect();
    for file in &mut files {
        file.lines = sizes.get(&file.change.path).copied().flatten();
    }
    Ok(())
}

/// One file's part of a patch.
/// Gives each of `files` that `expand` names every line of the file as its rows, from one
/// more `git diff` of those files alone. A path the round didn't change is ignored, and so
/// is a file with no lines to show.
fn expand_files(
    root: &Path,
    round: &review::Round,
    files: &mut [File],
    expand: &[String],
) -> anyhow::Result<()> {
    let named: Vec<String> = expand
        .iter()
        .map(|path| findings::tree_path(path))
        .collect();
    let wanted: Vec<&mut File> = files
        .iter_mut()
        .filter(|file| named.contains(&file.change.path) && !file.rows.is_empty())
        .collect();
    if wanted.is_empty() {
        return Ok(());
    }
    // A renamed file is found again only when git is given the path it had.
    let paths: Vec<&str> = wanted
        .iter()
        .flat_map(|file| {
            let old = file.change.old_path.as_deref();
            old.into_iter().chain([file.change.path.as_str()])
        })
        .collect();
    let patch = git::patch_whole(root, round.compared_with(), &round.snapshot, &paths)?;
    let sections = parse(&patch);
    // The files are in the order the first patch gave them, as `wanted` is.
    if sections.len() != wanted.len() {
        return Err(Error::Git {
            args: vec!["diff".to_string()],
            folder: root.to_path_buf(),
            stderr: format!(
                "the patch of {} expanded files holds {}",
                wanted.len(),
                sections.len()
            ),
        }
        .into());
    }
    for (file, section) in wanted.into_iter().zip(sections) {
        file.rows = section.rows;
        file.whole = true;
    }
    Ok(())
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Section {
    status: Status,
    binary: bool,
    rows: Vec<Row>,
}

/// Reads what `git diff` prints as a patch: one section for each `diff --git` line. A
/// line of a hunk starts with its marker, so none is taken for that heading. Only a line
/// before a file's first hunk is one of the file's own headings, so a removed line whose
/// text starts with `--` isn't taken for one. Those headings say what happened to the
/// file: a file emptied but kept is modified, though every row of it is a removed line.
fn parse(patch: &str) -> Vec<Section> {
    let mut sections: Vec<Section> = Vec::new();
    let mut in_hunk = false;
    let (mut old, mut new) = (0, 0);
    for line in patch.lines() {
        if line.starts_with("diff --git ") {
            sections.push(Section::default());
            in_hunk = false;
            continue;
        }
        let Some(section) = sections.last_mut() else {
            continue;
        };
        if let Some((from, to)) = hunk(line) {
            (old, new) = (from, to);
            in_hunk = true;
            section.rows.push(row(Kind::Hunk, None, None, line));
            continue;
        }
        if !in_hunk {
            if line.starts_with("Binary files ") || line == "GIT binary patch" {
                section.binary = true;
            } else if line.starts_with("new file mode ") {
                section.status = Status::Added;
            } else if line.starts_with("deleted file mode ") {
                section.status = Status::Deleted;
            } else if line.starts_with("rename from ") {
                section.status = Status::Renamed;
            }
            continue;
        }
        let text = line.get(1..).unwrap_or_default();
        match line.chars().next() {
            Some('+') => {
                section.rows.push(row(Kind::Added, None, Some(new), text));
                new += 1;
            }
            Some('-') => {
                section.rows.push(row(Kind::Removed, Some(old), None, text));
                old += 1;
            }
            Some('\\') => section.rows.push(row(Kind::Note, None, None, text.trim())),
            // git prints an empty context line as one space, and some tools strip it.
            Some(' ') | None => {
                section
                    .rows
                    .push(row(Kind::Context, Some(old), Some(new), text));
                old += 1;
                new += 1;
            }
            Some(_) => {}
        }
    }
    sections
}

fn row(kind: Kind, old: Option<u32>, new: Option<u32>, text: &str) -> Row {
    Row {
        kind,
        old,
        new,
        text: text.to_string(),
        threads: Vec::new(),
    }
}

/// The first line of each side that a hunk's heading names, such as 1 and 4 in
/// `@@ -1,3 +4,5 @@`.
fn hunk(line: &str) -> Option<(u32, u32)> {
    let mut parts = line.strip_prefix("@@ -")?.split(' ');
    let from = parts.next()?;
    let to = parts.next()?.strip_prefix('+')?;
    let first = |side: &str| side.split(',').next()?.parse().ok();
    Some((first(from)?, first(to)?))
}

/// Puts the id of each thread of round `n` on the row it's about, and gives the ids that the
/// diff has no place for. A thread on a range sits on the last line of it that the diff
/// shows, and one on the old side sits on a line the base holds. A thread on a file needs the
/// file to be in the diff, under either of its names when it was renamed, and one on the
/// overview needs nothing.
fn place(files: &mut [File], threads: &[Thread], n: u32) -> Vec<String> {
    let mut unplaced = Vec::new();
    for thread in threads.iter().filter(|thread| thread.round == n) {
        let Some(path) = &thread.file else {
            continue;
        };
        // Only the new side's lines are counted in a renamed file's new name.
        let by_old_path = thread.side == Side::Old || thread.line.is_none();
        let mut of_file = files.iter_mut().filter(|file| {
            file.change.path == *path
                || (by_old_path && file.change.old_path.as_ref() == Some(path))
        });
        let placed = match thread.line {
            None => of_file.next().is_some(),
            Some(line) => {
                let covered = line..=thread.end_line.unwrap_or(line).max(line);
                let row = of_file.flat_map(|file| file.rows.iter_mut()).rfind(|row| {
                    let number = match thread.side {
                        Side::Old => row.old,
                        Side::New => row.new,
                    };
                    number.is_some_and(|number| covered.contains(&number))
                });
                row.map(|row| row.threads.push(thread.id.clone())).is_some()
            }
        };
        if !placed {
            unplaced.push(thread.id.clone());
        }
    }
    unplaced
}

impl Diff {
    /// Says what the review's agents do, from what `hc` says of them at `at`. The diff stays
    /// as it is when `hc` can't answer.
    pub fn ask(&mut self, hc: &impl Hc, at: u64) {
        self.standing.ask_worker(hc, &self.space, at);
        if (self.standing.awaits_agents() || !self.reading.is_empty())
            && let Ok(live) = Live::of_review(hc, &self.space, &self.worktree)
        {
            self.standing.see_agents(&live, at);
            // Only the latest round's agents can still be starting, and the finish list is its own.
            let is_between = self.standing.is_between_agents(at);
            if !is_between {
                self.finish.see_agents(&live, &self.worktree);
            }
            if !is_between || !self.standing.is_of(self.round) {
                (self.reading, self.ended) = live.split(&self.worktree, self.round, &self.reading);
            }
        }
    }

    /// The result as a person reads it in a terminal: each file, its rows with both line
    /// numbers, and each thread under the line it's about.
    pub fn to_text(&self) -> String {
        let mut text = format!("round {} of the review of {}", self.round, self.worktree);
        if let Some(error) = &self.settings_error {
            let _ = write!(text, "\n{error}");
        }
        for note in [&self.merged_note, &self.held_back_note]
            .into_iter()
            .flatten()
        {
            let _ = write!(text, "\n{note}");
        }
        let listed = |text: &mut String, thread: &Thread| {
            let _ = write!(text, "\n  {}", thread.to_lines());
        };
        let of_round = || self.threads.iter().filter(|it| it.round == self.round);
        for thread in of_round().filter(|thread| thread.file.is_none()) {
            listed(&mut text, thread);
        }
        let thread = |id: &String| self.threads.iter().find(|thread| thread.id == *id);
        // Both number columns are as wide as the largest number in the diff.
        let width = self
            .files
            .iter()
            .flat_map(|file| &file.rows)
            .filter_map(|row| row.old.max(row.new))
            .max()
            .map_or(1, |largest| largest.to_string().len());
        let number = |n: Option<u32>| match n {
            Some(n) => format!("{n:>width$}"),
            None => " ".repeat(width),
        };
        for file in &self.files {
            let _ = write!(text, "\n{}", review::line(&file.change));
            let on_file = of_round().filter(|thread| {
                thread.line.is_none()
                    && thread.file.as_ref().is_some_and(|path| {
                        *path == file.change.path || file.change.old_path.as_ref() == Some(path)
                    })
            });
            for thread in on_file {
                listed(&mut text, thread);
            }
            for row in &file.rows {
                let marker = match row.kind {
                    Kind::Hunk => {
                        let _ = write!(text, "\n{}", row.text);
                        continue;
                    }
                    Kind::Note => {
                        let _ = write!(text, "\n{} {}", " ".repeat(width * 2 + 3), row.text);
                        continue;
                    }
                    Kind::Context => ' ',
                    Kind::Added => '+',
                    Kind::Removed => '-',
                };
                let _ = write!(
                    text,
                    "\n{} {} {marker} {}",
                    number(row.old),
                    number(row.new),
                    row.text
                );
                for thread in row.threads.iter().filter_map(thread) {
                    let _ = write!(
                        text,
                        "\n{} ^ {}",
                        " ".repeat(width * 2 + 1),
                        thread.to_lines()
                    );
                }
            }
        }
        if !self.unplaced.is_empty() {
            text.push_str("\non a line the diff doesn't show");
        }
        for thread in self.unplaced.iter().filter_map(thread) {
            listed(&mut text, thread);
        }
        let (left, open): (Vec<&Thread>, Vec<&Thread>) = self
            .threads
            .iter()
            .filter(|it| it.round != self.round)
            .partition(|it| it.left_by_drover());
        let (marked, open): (Vec<&Thread>, Vec<&Thread>) =
            open.into_iter().partition(|it| it.group == Group::Marked);
        for (threads, which) in [
            (open, "still open from an earlier round"),
            (marked, threads::MARKED_EARLIER),
            (left, threads::LEFT_EARLIER),
        ] {
            if !threads.is_empty() {
                let _ = write!(text, "\n{which}");
            }
            for thread in threads {
                listed(&mut text, thread);
            }
        }
        for_terminal(&text)
    }
}

#[cfg(test)]
mod tests;
