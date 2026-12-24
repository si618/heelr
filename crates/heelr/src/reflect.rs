//! `heelr reflect`: gathers what a reflection reads into one file in the space's state, with
//! no model. The file holds the learnings no reflection has read, a digest of each run that
//! the CLI counts from the logs, and the paths of the prompts the space used.
//!
//! `reflections.jsonl` records which learnings each reflection covered, so the next one
//! starts after them. Its lock also numbers the reflections, so two at once neither share a
//! number nor cover a learning twice. The file is written before its record, so a
//! `heelr reflect` that stops between the two leaves its learnings unread.
//!
//! `heelr reflect --read` starts an agent on the file, in [`reflector`]. A reflection it
//! reads leaves its learnings unread until the agent runs `heelr reflect done`, so an agent
//! that never started, or that ended early, loses none: the next reflection covers them
//! again. What it suggests is in [`suggestions`].

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::demo;
use crate::error::Error;
use crate::findings::role_title;
use crate::hc::{Hc, space_of};
use crate::learn::Learning;
use crate::playbook;
use crate::report::utc;
use crate::reviewer::is_fake;
use crate::roles::{self, Command};
use crate::settings;
use crate::stamp::{self, Stamp};
use crate::state::{Platform, Space, write_whole};

pub mod digest;
pub mod folders;
pub mod prompts;
pub mod reflector;
pub mod show;
pub mod suggestions;

use digest::{Digest, KINDS, VERDICTS};
use folders::{Folders, Of};
use prompts::{Prompts, Templates};

/// The version of the JSON `heelr reflect --json` prints.
pub const SCHEMA: u32 = 1;

/// What a reflector reads for, unless the engineer's config folder holds a file of their own.
pub const READS_FOR: &str = include_str!("reflect/reflection.md");

/// The name of the engineer's own [`READS_FOR`], in Heelr's config folder.
pub const READS_FOR_FILE: &str = "reflection.md";

/// What a reflection needs to know of the machine's Heelr.
#[derive(Debug, Clone, Default)]
pub struct Installed {
    /// This build's commit.
    pub own: Option<Stamp>,
    /// The checkout this build came from, which holds the templates' text.
    pub checkout: Option<PathBuf>,
    /// The folder herdr-core reads the installed templates from.
    pub templates: Option<PathBuf>,
    /// Where the engineer's own [`READS_FOR`] would be.
    pub reads_for: Option<PathBuf>,
}

impl Installed {
    /// What this process's program and environment say.
    pub fn from_env() -> Self {
        let program = std::env::current_exe().ok();
        Self {
            own: stamp::own(),
            checkout: program.as_deref().and_then(stamp::checkout_of),
            templates: stamp::templates_folder(Platform::current(), |name| std::env::var_os(name)),
            reads_for: settings::file_from_env().map(|file| file.with_file_name(READS_FOR_FILE)),
        }
    }

    /// What a reflector reads for: the engineer's file when there is one, else Heelr's. It's
    /// without its front matter, as a reviewer's file is in a brief.
    fn reads_for(&self) -> Result<String, Error> {
        let Some(path) = &self.reads_for else {
            return Ok(playbook::body(READS_FOR).to_string());
        };
        match fs::read_to_string(path) {
            Ok(text) => Ok(playbook::body(&text).to_string()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                Ok(playbook::body(READS_FOR).to_string())
            }
            Err(source) => Err(Error::State {
                path: path.clone(),
                source,
            }),
        }
    }
}

/// One line of `reflections.jsonl`: a reflection `heelr reflect` wrote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reflection {
    /// Counted from 1. The file is `reflections/<n>.md`.
    pub n: u32,
    /// When it was written, in milliseconds since the Unix epoch.
    pub at: u64,
    /// The ids of the learnings it covered, which no earlier reflection had.
    pub learnings: Vec<String>,
    /// How many lines of its digest have an id a suggestion can cite, from `D1`. Only a
    /// reflection written for a reflector has it, and one without it has no reflector.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub citable: Option<usize>,
}

impl Reflection {
    /// Whether it was written for a reflector.
    pub const fn is_for_reflector(&self) -> bool {
        self.citable.is_some()
    }
}

/// What `heelr reflect` wrote.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Reflected {
    pub schema: u32,
    pub space: String,
    /// The reflection's number.
    pub n: u32,
    /// The file it wrote.
    pub path: PathBuf,
    /// The ids of the learnings it covered.
    pub learnings: Vec<String>,
}

impl Reflected {
    /// The result as a person reads it in a terminal: the file's path.
    pub fn to_text(&self) -> String {
        self.path.display().to_string()
    }
}

/// Writes the next reflection of the space `named`, else of the space of the terminal this
/// runs in, at `at`. The drover and the engineer can run it, and an agent of any other role
/// is refused. A space with no state folder is refused, so a mistyped `--space` makes none.
///
/// # Errors
///
/// Returns [`Error::EngineerOrRole`] when an agent other than the drover runs it, and
/// [`Error::NoSpaceState`] when the space has no state folder. Returns [`Error::State`] when a file
/// in the state folder can't be read or written, and the error `hc` reports when it can't describe
/// this terminal.
pub fn reflect(
    hc: &impl Hc,
    root: &Path,
    named: Option<&str>,
    installed: &Installed,
    at: u64,
) -> anyhow::Result<Reflected> {
    let (space, id) = checked_space(hc, root, named, Command::Reflect)?;
    Ok(write(&space, &id, installed, Audience::Person, at)?)
}

/// The space `named`, else the one this runs in, and its id, once `command` can run here. A
/// space with no state folder is refused, so a mistyped `--space` makes none.
fn checked_space(
    hc: &impl Hc,
    root: &Path,
    named: Option<&str>,
    command: Command,
) -> Result<(Space, String), Error> {
    roles::check(hc, command, None)?;
    let id = space_of(hc, named)?;
    let space = Space::new(root, &id)?;
    if !space.dir().is_dir() {
        return Err(Error::NoSpaceState { space: id });
    }
    Ok((space, id))
}

/// Who a reflection is written for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Audience {
    /// The drover or the engineer, who has it as soon as it's written.
    Person,
    /// A reflector, whose brief it is.
    Reflector,
}

/// Writes the next reflection of `space`, whose id is `id`, at `at`. Under the lock of
/// `reflections.jsonl`, the learnings are read, the number is chosen, the file is written,
/// and then the cursor is recorded. When the cursor can't be recorded, the file is removed
/// before the lock ends. When the process stops between the two, the file has no record:
/// its learnings stay unread, and the next reflection takes its number and writes over it.
fn write(
    space: &Space,
    id: &str,
    installed: &Installed,
    audience: Audience,
    at: u64,
) -> Result<Reflected, Error> {
    let prompts = prompts::prompts(space, installed)?;
    let folders = folders::folders(space)?;
    let reads_for = match audience {
        Audience::Person => None,
        Audience::Reflector => Some(installed.reads_for()?),
    };
    let finished = suggestions::finished(space)?;
    let title = space.kept_demo().map_or_else(
        || format!("space {id}"),
        |demo| format!("the demo of {}, which ran in space {id}", utc(demo.at)),
    );
    space.reflections().append_after_or_undo(
        |reflections: Vec<Reflection>| {
            let learnings = space.learnings().read::<Learning>()?.records;
            let digests = digest::digest(space, &learnings)?;
            let n = reflections.iter().map(|done| done.n).max().unwrap_or(0) + 1;
            let unread = unread_of(learnings, &reflections, &finished);
            let ids: Vec<String> = unread.iter().map(|learning| learning.id.clone()).collect();
            let path = space.reflection(n);
            let mut record = String::new();
            let citable = digest_section(&mut record, &digests);
            folders_section(&mut record, &folders);
            let brief = reads_for
                .as_deref()
                .map(|reads_for| brief_section(space, reads_for, &ids, citable));
            let page = page(
                &title,
                n,
                at,
                brief.as_deref().unwrap_or_default(),
                &unread,
                &record,
                &prompts,
            );
            write_whole(&path, &page)?;
            let record = Reflection {
                n,
                at,
                learnings: ids.clone(),
                citable: brief.is_some().then_some(citable),
            };
            let reflected = Reflected {
                schema: SCHEMA,
                space: id.to_string(),
                n,
                path,
                learnings: ids,
            };
            Ok((Some(record), reflected))
        },
        |reflected| {
            // When this fails too, the file stays with no record, as when the process stops.
            let _ = fs::remove_file(&reflected.path);
        },
    )
}

/// The learnings in `space` that no reflection has read, the oldest first. One that a
/// reflector still reads, or ended without finishing, has read none.
///
/// # Errors
///
/// Returns [`Error::State`] when the space's learnings, reflections, or suggestions can't be read.
pub fn unread(space: &Space) -> anyhow::Result<Vec<Learning>> {
    let learnings = space.learnings().read::<Learning>()?.records;
    let reflections = space.reflections().read::<Reflection>()?.records;
    Ok(unread_of(
        learnings,
        &reflections,
        &suggestions::finished(space)?,
    ))
}

/// The ids of the learnings in `space` that a reflection has read. `heelr learn` refuses a
/// repeat only of a learning that isn't among them.
///
/// # Errors
///
/// Returns [`Error::State`] when the space's reflections or suggestions can't be read.
pub fn read_learnings(space: &Space) -> anyhow::Result<BTreeSet<String>> {
    let reflections = space.reflections().read::<Reflection>()?.records;
    let covered = covered(&reflections, &suggestions::finished(space)?);
    Ok(covered.into_iter().map(str::to_string).collect())
}

/// The files of the reflections `space` holds, the first first.
///
/// # Errors
///
/// Returns [`Error::State`] when the space's reflections folder can't be listed.
pub fn written(space: &Space) -> anyhow::Result<Vec<PathBuf>> {
    let folder = space.reflections_folder();
    let mut written: Vec<(u32, PathBuf)> = crate::state::names(&folder)?
        .into_iter()
        .filter_map(|name| {
            let n = name.strip_suffix(".md")?.parse().ok()?;
            Some((n, folder.join(name)))
        })
        .collect();
    written.sort();
    Ok(written.into_iter().map(|(_, path)| path).collect())
}

/// The `learnings` that none of `reflections` covered. A reflection the engineer deleted
/// still covers its learnings. One written for a reflector covers them once it's among the
/// `finished`.
fn unread_of(
    learnings: Vec<Learning>,
    reflections: &[Reflection],
    finished: &BTreeSet<u32>,
) -> Vec<Learning> {
    let covered = covered(reflections, finished);
    learnings
        .into_iter()
        .filter(|learning| !covered.contains(learning.id.as_str()))
        .collect()
}

/// The ids of the learnings `reflections` covered, where `finished` are the ones a
/// reflector finished.
fn covered<'a>(reflections: &'a [Reflection], finished: &BTreeSet<u32>) -> BTreeSet<&'a str> {
    reflections
        .iter()
        .filter(|done| is_read(done, finished))
        .flat_map(|done| done.learnings.iter().map(String::as_str))
        .collect()
}

/// Whether `reflection` has been read, where `finished` are the ones a reflector finished.
/// The person who asked for one has it as soon as it's written.
fn is_read(reflection: &Reflection, finished: &BTreeSet<u32>) -> bool {
    !reflection.is_for_reflector() || finished.contains(&reflection.n)
}

/// The part of a reflection that makes it a reflector's brief: what to read for, or in a
/// demo with fake agents the scenario the reflector plays. The scenario cites the first of
/// `learnings`, else the first of the `citable` lines of the digest.
fn brief_section(space: &Space, reads_for: &str, learnings: &[String], citable: usize) -> String {
    if !is_fake(space) {
        return format!("\n## What to read for\n\n{}\n", reads_for.trim());
    }
    let cited = match (learnings.first(), citable) {
        (Some(id), _) => Some(("--learning", id.as_str())),
        (None, 0) => None,
        (None, _) => Some(("--digest", "D1")),
    };
    format!(
        "\n## Scenario\n\nA fake reflector plays this scenario in place of a model.\n\n```json\n{}\n```\n",
        demo::fake_reflecting(cited)
    )
}

/// The reflection's text. `id` names what it's of. `brief` and `record` are parts of it, already written. `record` is
/// what the space's state says: the digest, and the folders its agents worked in.
fn page(
    id: &str,
    n: u32,
    at: u64,
    brief: &str,
    unread: &[Learning],
    record: &str,
    prompts: &Prompts,
) -> String {
    let mut text = format!("# Reflection {n} of {id}\n\nWritten {}.", utc(at));
    if unread.is_empty() {
        text.push_str(" There are no unread learnings.\n");
    } else {
        let ids: Vec<&str> = unread.iter().map(|learning| learning.id.as_str()).collect();
        let _ = writeln!(
            text,
            " It covers the learnings no reflection had read: {}.",
            ids.join(", ")
        );
    }
    text.push_str(brief);
    learnings_section(&mut text, unread);
    text.push_str(record);
    prompts_section(&mut text, prompts);
    text
}

fn learnings_section(text: &mut String, unread: &[Learning]) {
    text.push_str("\n## Learnings\n");
    if unread.is_empty() {
        text.push_str("\nNone.\n");
        return;
    }
    let mut groups: BTreeMap<(Option<&str>, String), Vec<&Learning>> = BTreeMap::new();
    for learning in unread {
        let role = learning.role.as_ref().map_or_else(
            || "the engineer".to_string(),
            |role| role_title(role, learning.reviewer),
        );
        groups
            .entry((learning.run.as_deref(), role))
            .or_default()
            .push(learning);
    }
    for ((run, role), learnings) in groups {
        let _ = match run {
            Some(run) => writeln!(text, "\n### Run `{run}`, {role}\n"),
            None => writeln!(text, "\n### No run, {role}\n"),
        };
        for learning in learnings {
            let _ = write!(text, "- **{}**, {}", learning.id, utc(learning.at));
            if let Some(about) = learning.about {
                let _ = write!(text, ", about `{about}`");
            }
            let _ = writeln!(
                text,
                ": {}\n  - **Would have helped:** {}",
                one_line(&learning.happened),
                one_line(&learning.helped)
            );
        }
    }
}

/// Gives each line of a digest that states a fact an id, from `D1`, so a suggestion can cite
/// it as it cites a learning.
#[derive(Default)]
struct Lines(usize);

impl Lines {
    fn next(&mut self) -> String {
        self.0 += 1;
        digest_id(self.0)
    }
}

/// The id of line `n` of a reflection's digest.
fn digest_id(n: usize) -> String {
    format!("D{n}")
}

/// Writes the digest, and returns how many of its lines have an id.
fn digest_section(text: &mut String, digests: &[Digest]) -> usize {
    let mut lines = Lines::default();
    text.push_str("\n## Digest\n");
    if digests.is_empty() {
        text.push_str("\nNo run or review is in the space's state.\n");
        return lines.0;
    }
    for digest in digests {
        let _ = match (&digest.run, &digest.review) {
            (Some(run), _) => writeln!(text, "\n### Run `{run}`\n"),
            (None, Some(review)) => writeln!(text, "\n### Review `{review}`, of no run\n"),
            (None, None) => Ok(()),
        };
        let _ = match &digest.review {
            Some(review) => writeln!(
                text,
                "- **Review:** **{}**, `{review}`, {}{}",
                lines.next(),
                count(digest.rounds, "round", "rounds"),
                shared(&digest.shared_with)
            ),
            None => writeln!(text, "- **Review:** none"),
        };
        findings_table(text, digest, &mut lines);
        if !digest.wontfix.is_empty() {
            text.push_str("- **Replies marked `wontfix`:**\n");
            for reply in &digest.wontfix {
                let _ = writeln!(
                    text,
                    "  - **{}**, on `{}`: {}",
                    lines.next(),
                    reply.on,
                    one_line(&reply.note)
                );
            }
        }
        if !digest.not_reviewed.is_empty() {
            text.push_str("- **Not reviewed:**\n");
            for skipped in &digest.not_reviewed {
                let _ = writeln!(
                    text,
                    "  - **{}**, round {}, `{}`: {}",
                    lines.next(),
                    skipped.round,
                    skipped.reviewer,
                    one_line(&skipped.reason)
                );
            }
        }
        if digest.stopped_by_end {
            let _ = writeln!(
                text,
                "- **Still open:** **{}**, the engineer ended the demo, which stopped this run. That it didn't finish is no failure.",
                lines.next()
            );
        }
        news_lines(text, digest, &mut lines);
    }
    lines.0
}

/// What a reader of a review's line needs to know when other runs share the review.
fn shared(others: &[String]) -> String {
    if others.is_empty() {
        return String::new();
    }
    let names: Vec<String> = others.iter().map(|run| format!("`{run}`")).collect();
    let runs = if others.len() == 1 { "run" } else { "runs" };
    format!(
        ", shared with {runs} {}, which worked in the same folder. The review records no run, so its rounds, findings, and replies are of every run that shares it.",
        names.join(", ")
    )
}

fn findings_table(text: &mut String, digest: &Digest, lines: &mut Lines) {
    if digest.findings.is_empty() {
        if digest.review.is_some() {
            text.push_str("- **Findings:** none\n");
        }
        return;
    }
    let heads: Vec<&str> = VERDICTS.iter().map(|verdict| verdict.words()).collect();
    let _ = writeln!(
        text,
        "- **Findings:**\n\n  | Line | Reviewer | {} |\n  | --- | --- |{}",
        heads.join(" | "),
        " ---: |".repeat(heads.len())
    );
    for (reviewer, counts) in &digest.findings {
        let cells: Vec<String> = counts.iter().map(ToString::to_string).collect();
        let _ = writeln!(
            text,
            "  | **{}** | `{reviewer}` | {} |",
            lines.next(),
            cells.join(" | ")
        );
    }
    text.push('\n');
}

fn news_lines(text: &mut String, digest: &Digest, lines: &mut Lines) {
    if digest.news.is_empty() {
        text.push_str(
            "- **News:** none of `failed`, `turn-ended`, `needs-you`, or `review-stopped`\n",
        );
        return;
    }
    let counts: Vec<String> = KINDS
        .iter()
        .filter_map(|kind| {
            let n = digest.news.iter().filter(|told| told.kind == *kind).count();
            (n > 0).then(|| format!("{n} `{}`", kind_name(*kind)))
        })
        .collect();
    let _ = writeln!(text, "- **News:** {}", counts.join(", "));
    for told in &digest.news {
        let _ = write!(
            text,
            "  - **{}**, {}, `{}`",
            lines.next(),
            utc(told.at),
            kind_name(told.kind)
        );
        if let Some(detail) = &told.detail {
            let _ = write!(text, ": {}", one_line(detail));
        }
        text.push('\n');
    }
}

/// Where the space's agents worked. A reflector starts in one folder, and the space can hold
/// work from several repositories.
fn folders_section(text: &mut String, folders: &Folders) {
    text.push_str("\n## Folders\n\n");
    if folders.drover.is_none() && folders.work.is_empty() {
        text.push_str("The space records no folder its agents worked in.\n");
        return;
    }
    text.push_str(
        "Read a repository's files, such as `AGENTS.md`, `REVIEW.md`, and `.heelr.json`, by their full path in the checkout that holds the folder of the run or review they're about. The folder you started in can be another repository.\n\n",
    );
    let mut line = |label: &str, folder: &Path, repository: Option<&PathBuf>| {
        let _ = write!(text, "- **{label}:** `{}`", folder.display());
        if let Some(repository) = repository {
            let _ = write!(text, ", in a worktree of `{}`", repository.display());
        }
        if !folder.is_dir() {
            text.push_str(". The folder is gone");
        }
        text.push('\n');
    };
    if let Some(drover) = &folders.drover {
        line("The drover", drover, None);
    }
    for work in &folders.work {
        let label = match &work.of {
            Of::Run(run) => format!("Run `{run}`"),
            Of::Review(review) => format!("Review `{review}`, of no run"),
        };
        line(&label, &work.folder, work.repository.as_ref());
    }
}

fn prompts_section(text: &mut String, prompts: &Prompts) {
    text.push_str("\n## Prompts\n\n");
    let one = |text: &mut String, label: &str, path: Option<&PathBuf>| {
        let _ = match path {
            Some(path) => writeln!(text, "- **{label}:** `{}`", path.display()),
            None => writeln!(text, "- **{label}:** none"),
        };
    };
    let many = |text: &mut String, label: &str, paths: &[PathBuf]| {
        if paths.is_empty() {
            let _ = writeln!(text, "- **{label}:** none");
            return;
        }
        let _ = writeln!(text, "- **{label}:**");
        for path in paths {
            let _ = writeln!(text, "  - `{}`", path.display());
        }
    };
    one(text, "Playbook", prompts.playbook.as_ref());
    many(text, "Reviewers", &prompts.reviewers);
    one(text, "Route", prompts.route.as_ref());
    many(text, "Run briefs", &prompts.briefs);
    many(text, "Round briefs", &prompts.rounds);
    templates_lines(text, &prompts.templates);
}

/// The templates the space's agents started from: the files of their text, and whether the
/// installed templates are stamped with the same commit.
fn templates_lines(text: &mut String, templates: &Templates) {
    match &templates.text {
        Some(source) => {
            let about = if source.same_commit {
                "Each installed template is stamped with the commit these files are from. A prompt that was edited after it was installed keeps its stamp, so it can still differ."
            } else {
                "What's installed might differ from these files, because the two aren't known to be from one commit."
            };
            let _ = writeln!(text, "- **Templates:** {about}");
            for name in templates.names {
                let path = source.folder.join(format!("{name}.md"));
                let _ = writeln!(text, "  - `{}`", path.display());
            }
        }
        None => {
            let names = templates.names.map(|name| format!("`{name}`"));
            let _ = writeln!(
                text,
                "- **Templates:** {}. Their text can't be read here, because the Heelr checkout this `heelr` was built from isn't on this machine.",
                names.join(", ")
            );
        }
    }
}

/// `kind` as `news.jsonl` writes it.
fn kind_name(kind: crate::watch::Kind) -> String {
    serde_json::to_value(kind)
        .ok()
        .and_then(|value| value.as_str().map(str::to_string))
        .unwrap_or_default()
}

/// `text` on one line, so it stays in its list item.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(crate) fn count(n: usize, one: &str, many: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {many}")
    }
}

#[cfg(test)]
pub(crate) mod fixture;

#[cfg(test)]
mod tests;
