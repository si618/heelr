//! `heelr pr`: a pull request, opened to read as a review. This module alone uses `reavr`,
//! which reads GitHub. Git gives the diff, and the review engine reads it as it reads a run's.
//!
//! Each pull request has a folder in Reavr's state folder, `prs/<key>/`. It holds `pr.json`,
//! and in `<key>/` a checkout of the base branch, which gives the review its name. No file of
//! the pull request is written outside git's own store.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::ffi::OsString;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{env, fs};

use reavr::{Link, Provider, PullRequest};
use serde::{Deserialize, Serialize};

use crate::error::Error;
use crate::git::{self, pull};
use crate::hc::{Hc, SPACE_LABEL, is_not_found, space_id, space_of};
use crate::review;
use crate::state::{self, Platform, Space};

/// The version of the JSON that `heelr pr` prints.
pub const SCHEMA: u32 = 1;

/// The variable that names Reavr's state folder, in place of the platform's own.
pub const STATE_VARIABLE: &str = "REAVR_STATE";

/// What GitHub said of a pull request when it was last opened, for the pane's header. Each
/// text a stranger wrote is one plain line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "PullRequest"))]
pub struct Pull {
    /// The repository, as `owner/repository`.
    pub repository: String,
    pub number: u32,
    pub url: String,
    pub title: String,
    pub author: String,
    /// The branch it merges into.
    pub base: String,
    /// The branch it comes from, which might be deleted.
    pub head: String,
    /// Whether it comes from another repository.
    pub fork: bool,
}

/// A pull request that was opened, as its `pr.json` holds it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    pub key: String,
    /// The space its review is kept in.
    pub space: String,
    /// The checkout, which is where its review is read.
    pub folder: PathBuf,
    /// When it was last opened, in milliseconds since the Unix epoch.
    pub at: u64,
    #[serde(flatten)]
    pub pull: Pull,
}

/// What `heelr pr review` did.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Opened {
    pub schema: u32,
    /// The latest round.
    pub round: u32,
    /// Whether this opened the round, because the pull request is new or was pushed to.
    pub new_round: bool,
    #[serde(flatten)]
    pub record: Record,
}

/// What `heelr pr list` prints: each pull request that was opened, the latest first.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Listed {
    pub schema: u32,
    pub pulls: Vec<Record>,
}

impl Pull {
    fn of(said: &PullRequest) -> Self {
        Self {
            repository: said.link.repository(),
            number: said.link.number(),
            url: said.link.url(),
            title: said.title.clone(),
            author: said.author.clone(),
            base: said.base.clone(),
            head: said.head.clone(),
            fork: said.fork,
        }
    }

    fn to_line(&self) -> String {
        let fork = if self.fork { ", from a fork" } else { "" };
        format!(
            "{} by {}, into `{}`{fork}\n  {}",
            self.title, self.author, self.base, self.url
        )
    }
}

impl Opened {
    /// The result as the engineer reads it in a terminal.
    pub fn to_text(&self) -> String {
        let Record {
            pull,
            space,
            folder,
            ..
        } = &self.record;
        let round = if self.new_round {
            format!("round {} is new", self.round)
        } else {
            format!("round {} is the latest: nothing changed since", self.round)
        };
        format!(
            "{}\n  {round}, in space {space}\n  {}\nto read it, run `heelr review diff --space {space}` in that folder",
            pull.to_line(),
            folder.display()
        )
    }
}

impl Listed {
    /// The list as the engineer reads it in a terminal.
    pub fn to_text(&self) -> String {
        if self.pulls.is_empty() {
            return "no pull request was opened: `heelr pr review <url>` opens one".to_string();
        }
        let mut text = String::new();
        for record in &self.pulls {
            let (line, folder) = (record.pull.to_line(), record.folder.display());
            let _ = writeln!(text, "{line}\n  in space {}\n  {folder}", record.space);
        }
        text.trim_end().to_string()
    }
}

/// Reavr's state folder: the one [`STATE_VARIABLE`] names, else `reavr` beside Heelr's.
///
/// # Errors
///
/// Returns [`Error::NoStateFolder`] when no variable names a folder.
pub fn root(platform: Platform, var: impl Fn(&str) -> Option<OsString>) -> anyhow::Result<PathBuf> {
    if let Some(named) = var(STATE_VARIABLE).filter(|value| !value.is_empty()) {
        return Ok(named.into());
    }
    state::platform_folder(platform, var)
        .map(|parent| parent.join("reavr"))
        .ok_or_else(|| Error::NoStateFolder.advise("set REAVR_STATE"))
}

/// The pull request checked out at `root`, when there's one.
pub(crate) fn at(root: &Path) -> anyhow::Result<Option<Pull>> {
    // Any other worktree might be beside a `pr.json` that isn't Reavr's.
    let Some(folder) = root
        .parent()
        .filter(|it| it.file_name() == root.file_name())
    else {
        return Ok(None);
    };
    let record = state::read_record::<Record>(&folder.join("pr.json"))?;
    Ok(record.map(|record| record.pull))
}

/// Every pull request opened on this machine, the latest first.
///
/// # Errors
///
/// Returns [`Error::NoStateFolder`] when no variable names Reavr's state folder, and
/// [`Error::State`] when a record in it can't be read.
pub fn list() -> anyhow::Result<Listed> {
    let root = root(Platform::current(), |name| env::var_os(name))?;
    Ok(Listed {
        schema: SCHEMA,
        pulls: records(&root)?,
    })
}

fn records(root: &Path) -> anyhow::Result<Vec<Record>> {
    let folder = root.join("prs");
    let mut records = Vec::new();
    for key in state::names(&folder)? {
        records.extend(state::read_record::<Record>(
            &folder.join(key).join("pr.json"),
        )?);
    }
    records.sort_by_key(|record| Reverse(record.at));
    Ok(records)
}

/// Opens the pull request `link` names, or fetches what was pushed to it, in the open space
/// `space`. Without one, `docs/pull-requests.md`, "Opening one", says which space it takes.
///
/// # Errors
///
/// Returns an error of [`reavr::Error`] when `link` names no public pull request, or GitHub can't
/// be asked. Returns [`Error::ShallowClone`] when the clone's
/// history is cut short, and [`Error::NoClone`] when no open space, or not `space`, works in a clone, and
/// [`Error::PullUnchanged`] when it has no change of its own. Passes on the failures of git, `hc`,
/// and the state folders.
pub fn review(
    hc: &impl Hc,
    heelr: &Path,
    space: Option<&str>,
    folder: &Path,
    link: &str,
    now: u64,
) -> anyhow::Result<Opened> {
    let var = |name: &str| env::var_os(name);
    let own = space_of(hc, None).ok();
    let named = space.map(space_id);
    let reavr = root(Platform::current(), var)?;
    let link: Link = link.parse()?;
    let provider = Provider::from_env(var);
    let clones = clones(hc, &link, named, own.as_deref(), folder)?;
    open(heelr, &reavr, &provider, &link, named, &clones, now)
}

/// Each open space that works in a clone of `link`'s repository, with the clone: `own` first,
/// which `folder` is in, then the newest. With `named`, that space alone.
fn clones(
    hc: &impl Hc,
    link: &Link,
    named: Option<&str>,
    own: Option<&str>,
    folder: &Path,
) -> anyhow::Result<Vec<(String, PathBuf)>> {
    // Many terminals share a folder, and each look at one starts git.
    let mut looked = HashMap::new();
    let mut is_clone = |folder: &Path| -> anyhow::Result<bool> {
        if let Some(known) = looked.get(folder) {
            return Ok(*known);
        }
        // A terminal on another machine is in a folder that isn't on this one.
        let is_clone = folder.is_dir()
            && pull::remotes(folder)?
                .iter()
                .any(|remote| link.is_at(remote));
        looked.insert(folder.to_path_buf(), is_clone);
        Ok(is_clone)
    };
    let is_wanted = |space: &str| named.is_none_or(|named| named == space);
    let mut found = Vec::new();
    if let Some(own) = own
        && is_wanted(own)
        && is_clone(folder)?
    {
        found.push((
            Reverse(true),
            Reverse(u64::MAX),
            own.to_string(),
            folder.to_path_buf(),
        ));
    }
    for listed in hc.live_terminals()? {
        let Some(cwd) = listed.cwd.map(PathBuf::from) else {
            continue;
        };
        if !is_clone(&cwd)? {
            continue;
        }
        let detail = match hc.terminal(&listed.address) {
            Err(error) if is_not_found(&error) => continue,
            read => read?,
        };
        if let Some(space) = detail.labels.get(SPACE_LABEL)
            && is_wanted(space)
        {
            let started = detail.created_ms.unwrap_or_default();
            let is_own = own == Some(space.as_str());
            found.push((Reverse(is_own), Reverse(started), space.clone(), cwd));
        }
    }
    found.sort();
    Ok(found
        .into_iter()
        .map(|(_, _, space, folder)| (space, folder))
        .collect())
}

fn open(
    heelr: &Path,
    reavr: &Path,
    provider: &Provider,
    link: &Link,
    named: Option<&str>,
    clones: &[(String, PathBuf)],
    now: u64,
) -> anyhow::Result<Opened> {
    // GitHub is asked first, so nobody clones a repository whose pull request is refused.
    let said = provider.pull_request(link)?;
    let Some(best) = clones.first() else {
        let clone = format!(
            "open a space in a clone, which `git clone https://github.com/{}.git` makes",
            link.repository()
        );
        return Err(Error::NoClone {
            repository: link.repository(),
            space: named.map(str::to_string),
        }
        .advise(clone));
    };
    let prs = reavr.join("prs");
    // Two commands at once would each start a review of the same pull request.
    let _lock = state::lock_file(&reavr.join("prs.lock"))?;
    let records = records(reavr)?;
    let mut known = None;
    'clones: for clone in clones {
        for record in &records {
            let is_same = record.space == clone.0 && link.is_page(&record.pull.url);
            if is_same && goes_on(heelr, record, &clone.1)? {
                known = Some((clone, record.key.clone()));
                break 'clones;
            }
        }
    }
    let ((space, clone), key) = known.unwrap_or_else(|| {
        let random = uuid::Uuid::new_v4().simple().to_string();
        (
            best,
            format!("pr-{}", random.chars().take(10).collect::<String>()),
        )
    });
    let checkout = prs.join(&key).join(&key);
    let repository = if checkout.exists() { &checkout } else { clone };
    // A cut history can hide where the pull request left, and give an older commit instead.
    if pull::is_shallow(repository)? {
        return Err(Error::ShallowClone {
            folder: repository.to_path_buf(),
        }
        .advise("run `git fetch --unshallow` there, which fetches the rest of its history"));
    }
    let kept = |name: &str| format!("refs/heelr/{space}/{key}/{name}");
    let refs = [
        (format!("refs/pull/{}/head", link.number()), kept("head")),
        (format!("refs/heads/{}", said.base), kept("base")),
    ];
    let address = provider.address(link);
    if let Err(failed) = pull::fetch(repository, &address, &refs) {
        // A merged pull request's base branch might be deleted, and GitHub keeps its commit.
        let [head, (_, base)] = refs.clone();
        let by_commit = [head, (said.base_commit.clone(), base)];
        pull::fetch(repository, &address, &by_commit).map_err(|_| failed)?;
    }
    let (base, head) = commits(repository, &said, &refs)?;
    let tip = git::commit(repository, &refs[1].1)?.unwrap_or_else(|| base.clone());
    fs::create_dir_all(prs.join(&key)).map_err(|source| Error::State {
        path: prs.join(&key),
        source,
    })?;
    pull::check_out(repository, &checkout, &tip)?;
    let folder = git::root(&checkout)?;
    let record = Record {
        key: key.clone(),
        space: space.clone(),
        folder: folder.clone(),
        at: now,
        pull: Pull::of(&said),
    };
    let text = serde_json::to_string(&record).expect("a record should serialise as JSON");
    state::write_whole(&prs.join(&key).join("pr.json"), &text)?;
    let state = Space::new(heelr, space)?;
    let (round, new_round) = review::start_pull(&state, space, &folder, base, head, now)?;
    Ok(Opened {
        schema: SCHEMA,
        round,
        new_round,
        record,
    })
}

/// Whether the review of `record` goes on, from its checkout or from `clone` when that's gone.
/// `clone` then keeps each round's commit under a ref, and one that lacks any can't go on.
fn goes_on(heelr: &Path, record: &Record, clone: &Path) -> anyhow::Result<bool> {
    if record.folder.exists() {
        return Ok(git::common_dir(&record.folder).is_some());
    }
    let space = Space::new(heelr, &record.space)?;
    let rounds = review::rounds(&space, &record.key, &record.folder)?;
    for commit in rounds
        .iter()
        .flat_map(|round| [&round.base, &round.snapshot])
    {
        if git::commit(clone, commit)?.is_none() {
            return Ok(false);
        }
    }
    for round in &rounds {
        git::name(clone, &round.reference, &round.snapshot)?;
    }
    Ok(true)
}

/// Where the pull request left its base branch, and its latest commit, once `refs` are fetched.
/// The base branch holds the commit of one that's merged, so GitHub's own base stands in then.
fn commits(
    repository: &Path,
    said: &PullRequest,
    [(_, head), (_, base)]: &[(String, String); 2],
) -> anyhow::Result<(String, String)> {
    let unchanged = || Error::PullUnchanged {
        base: said.base.clone(),
    };
    let head = git::commit(repository, head)?.ok_or_else(unchanged)?;
    for tip in [base, &said.base_commit] {
        let left = git::merge_bases(repository, tip, &head)?;
        if let Some(left) = left.into_iter().find(|left| *left != head) {
            return Ok((left, head));
        }
    }
    Err(unchanged().into())
}

#[cfg(test)]
mod tests;
