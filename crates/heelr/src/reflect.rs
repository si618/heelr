//! `heelr reflect`: gathers what a reflection reads into one file in the space's state, with
//! no model. The file holds the learnings no reflection has read, a digest of each run that
//! the CLI counts from the logs, and the paths of the prompts the space used.
//!
//! `reflections.jsonl` records which learnings each reflection covered, so the next one
//! starts after them. Its lock also numbers the reflections, so two at once neither share a
//! number nor cover a learning twice. A record counts only while its reflection's file is
//! there, so a `heelr reflect` that stops between the two leaves its learnings unread.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::Error;
use crate::hc::{Hc, space_of};
use crate::learn::Learning;
use crate::report::utc;
use crate::roles::{self, Command};
use crate::state::{Space, write_whole};

pub mod digest;
pub mod prompts;

use digest::{Digest, KINDS, VERDICTS};
use prompts::Prompts;

/// The version of the JSON `heelr reflect --json` prints.
pub const SCHEMA: u32 = 1;

/// One line of `reflections.jsonl`: a reflection `heelr reflect` wrote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reflection {
    /// Counted from 1. The file is `reflections/<n>.md`.
    pub n: u32,
    /// When it was written, in milliseconds since the Unix epoch.
    pub at: u64,
    /// The ids of the learnings it covered, which no earlier reflection had.
    pub learnings: Vec<String>,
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
pub fn reflect(
    hc: &impl Hc,
    root: &Path,
    named: Option<&str>,
    at: u64,
) -> Result<Reflected, Error> {
    roles::check(hc, Command::Reflect, None)?;
    let id = space_of(hc, named)?;
    let space = Space::new(root, &id)?;
    if !space.dir().is_dir() {
        return Err(Error::NoSpaceState { space: id });
    }
    write(&space, &id, at)
}

/// Writes the next reflection of `space`, whose id is `id`, at `at`. The learnings are read,
/// the number is chosen, and the cursor is recorded under the lock of `reflections.jsonl`,
/// and the file is written before the lock ends. When the file can't be written, the
/// cursor is taken back out, so those learnings stay unread. When the process stops before
/// it writes the file, the cursor stays, and [`unread`] ignores it because the file isn't
/// there.
pub(crate) fn write(space: &Space, id: &str, at: u64) -> Result<Reflected, Error> {
    let prompts = prompts::prompts(space)?;
    space.reflections().append_then(
        |reflections: Vec<Reflection>| {
            let learnings = space.learnings().read::<Learning>()?.records;
            let digests = digest::digest(space, &learnings)?;
            let n = reflections.iter().map(|done| done.n).max().unwrap_or(0) + 1;
            let unread = unread_of(space, learnings, &reflections);
            let ids: Vec<String> = unread.iter().map(|learning| learning.id.clone()).collect();
            let text = page(id, n, at, &unread, &digests, &prompts);
            let record = Reflection {
                n,
                at,
                learnings: ids.clone(),
            };
            Ok((record, (n, ids, text)))
        },
        |(n, learnings, text)| {
            let path = space.reflection(n);
            write_whole(&path, &text)?;
            Ok(Reflected {
                schema: SCHEMA,
                space: id.to_string(),
                n,
                path,
                learnings,
            })
        },
    )
}

/// The learnings in `space` that no reflection with a file has covered, the oldest first.
pub fn unread(space: &Space) -> Result<Vec<Learning>, Error> {
    let learnings = space.learnings().read::<Learning>()?.records;
    let reflections = space.reflections().read::<Reflection>()?.records;
    Ok(unread_of(space, learnings, &reflections))
}

/// The files of the reflections `space` holds, the first first.
pub fn written(space: &Space) -> Result<Vec<PathBuf>, Error> {
    let folder = space.reflection(1);
    let folder = folder.parent().expect("a reflection is in a folder");
    let mut written: Vec<(u32, PathBuf)> = crate::state::names(folder)?
        .into_iter()
        .filter_map(|name| {
            let n = name.strip_suffix(".md")?.parse().ok()?;
            Some((n, folder.join(name)))
        })
        .collect();
    written.sort();
    Ok(written.into_iter().map(|(_, path)| path).collect())
}

/// The `learnings` that none of `reflections` covered. A reflection whose file `space`
/// doesn't hold covers nothing: the process that recorded it stopped before it wrote it.
fn unread_of(space: &Space, learnings: Vec<Learning>, reflections: &[Reflection]) -> Vec<Learning> {
    let covered: BTreeSet<&str> = reflections
        .iter()
        .filter(|done| space.reflection(done.n).is_file())
        .flat_map(|done| done.learnings.iter().map(String::as_str))
        .collect();
    learnings
        .into_iter()
        .filter(|learning| !covered.contains(learning.id.as_str()))
        .collect()
}

/// The reflection's text.
fn page(
    id: &str,
    n: u32,
    at: u64,
    unread: &[Learning],
    digests: &[Digest],
    prompts: &Prompts,
) -> String {
    let mut text = format!("# Reflection {n} of space {id}\n\nWritten {}.", utc(at));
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
    learnings_section(&mut text, unread);
    digest_section(&mut text, digests);
    prompts_section(&mut text, prompts);
    text
}

fn learnings_section(text: &mut String, unread: &[Learning]) {
    text.push_str("\n## Learnings\n");
    if unread.is_empty() {
        text.push_str("\nNone.\n");
        return;
    }
    let mut groups: BTreeMap<(Option<&str>, &str), Vec<&Learning>> = BTreeMap::new();
    for learning in unread {
        let role = learning
            .role
            .as_ref()
            .map_or("the engineer", |role| role.as_str());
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

fn digest_section(text: &mut String, digests: &[Digest]) {
    text.push_str("\n## Digest\n");
    if digests.is_empty() {
        text.push_str("\nNo run or review is in the space's state.\n");
        return;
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
                "- **Review:** `{review}`, {}{}",
                count(digest.rounds, "round", "rounds"),
                shared(&digest.shared_with)
            ),
            None => writeln!(text, "- **Review:** none"),
        };
        findings_table(text, digest);
        if !digest.wontfix.is_empty() {
            text.push_str("- **Replies marked `wontfix`:**\n");
            for reply in &digest.wontfix {
                let _ = writeln!(text, "  - On `{}`: {}", reply.on, one_line(&reply.note));
            }
        }
        if !digest.not_reviewed.is_empty() {
            text.push_str("- **Not reviewed:**\n");
            for skipped in &digest.not_reviewed {
                let _ = writeln!(
                    text,
                    "  - Round {}, `{}`: {}",
                    skipped.round,
                    skipped.reviewer,
                    one_line(&skipped.reason)
                );
            }
        }
        news_lines(text, digest);
    }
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

fn findings_table(text: &mut String, digest: &Digest) {
    if digest.findings.is_empty() {
        if digest.review.is_some() {
            text.push_str("- **Findings:** none\n");
        }
        return;
    }
    let heads: Vec<&str> = VERDICTS.iter().map(|verdict| verdict.words()).collect();
    let _ = writeln!(
        text,
        "- **Findings:**\n\n  | Reviewer | {} |\n  | --- |{}",
        heads.join(" | "),
        " ---: |".repeat(heads.len())
    );
    for (reviewer, counts) in &digest.findings {
        let cells: Vec<String> = counts.iter().map(ToString::to_string).collect();
        let _ = writeln!(text, "  | `{reviewer}` | {} |", cells.join(" | "));
    }
    text.push('\n');
}

fn news_lines(text: &mut String, digest: &Digest) {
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
        let _ = write!(text, "  - {}, `{}`", utc(told.at), kind_name(told.kind));
        if let Some(detail) = &told.detail {
            let _ = write!(text, ": {}", one_line(detail));
        }
        text.push('\n');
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
    let templates: Vec<String> = prompts
        .templates
        .iter()
        .map(|name| format!("`{name}`"))
        .collect();
    let _ = writeln!(
        text,
        "- **Templates:** {}. `hc templates` lists them, and Heelr's `templates/` folder holds their sources.",
        templates.join(", ")
    );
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

fn count(n: usize, one: &str, many: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {many}")
    }
}

#[cfg(test)]
mod tests;
