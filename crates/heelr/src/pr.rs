//! `heelr pr`: a pull request, opened to read as a review. This module alone uses `reavr`,
//! which reads GitHub. Git gives the diff, and the review engine reads it as it reads a run's.
//!
//! Everything is in Reavr's state folder, and no Heelr space is needed. Each repository has one
//! clone, `repos/<key>/clone/`, which all its pull requests share. Each pull request has a
//! folder, `prs/<key>/`, that holds `pr.json`, its review, and in `<key>/` a checkout of the
//! base branch, which gives the review its name. No file of the pull request is written outside
//! git's own store.

use std::cmp::Reverse;
use std::ffi::OsString;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{env, fs};

use reavr::{Link, Provider, PullRequest};
use serde::{Deserialize, Serialize};

use crate::error::Error;
use crate::git::{self, pull};
use crate::review;
use crate::state::{self, Platform, Space};

/// The version of the JSON that `heelr pr` prints.
pub const SCHEMA: u32 = 1;

/// The variable that names Reavr's state folder, in place of the platform's own.
pub const STATE_VARIABLE: &str = "REAVR_STATE";

/// What a pull request's review has in its refs and its JSON where a run's has its space's id.
pub const SPACE_ID: &str = "reavr";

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
    /// The checkout, which is where its review is read.
    pub folder: PathBuf,
    /// When it was last opened, in milliseconds since the Unix epoch.
    pub at: u64,
    #[serde(flatten)]
    pub pull: Pull,
}

/// A repository with a clone, as its `repo.json` holds it.
#[derive(Serialize, Deserialize)]
struct Repository {
    /// As `owner/repository`.
    repository: String,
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
        let Record { pull, folder, .. } = &self.record;
        let round = if self.new_round {
            format!("round {} is new", self.round)
        } else {
            format!("round {} is the latest: nothing changed since", self.round)
        };
        format!(
            "{}\n  {round}\n  {}\nto read it, run `heelr review diff` in that folder",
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
            let _ = writeln!(text, "{line}\n  {folder}");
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

/// Where the review of the pull request whose checkout `folder` is in is kept. `None` when
/// `folder` is in no pull request's checkout.
///
/// # Errors
///
/// Returns [`Error::State`] when the pull request's `pr.json` can't be read.
pub fn state_of(folder: &Path) -> anyhow::Result<Option<Space>> {
    // Every `heelr review` command asks, so this starts no git.
    let Ok(folder) = folder.canonicalize() else {
        return Ok(None);
    };
    let Some(checkout) = git::top_on_disk(&folder) else {
        return Ok(None);
    };
    let is_pull = at(checkout)?.is_some();
    let kept = checkout.parent().filter(|_| is_pull);
    Ok(kept.map(|kept| Space::of_pull(kept.to_path_buf())))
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

/// Opens the pull request `link` names, or fetches what was pushed to it.
///
/// # Errors
///
/// Returns an error of [`reavr::Error`] when `link` names no public pull request, or GitHub can't
/// be asked, and [`Error::PullUnchanged`] when it has no change of its own. Passes on the failures
/// of git and the state folder.
pub fn review(link: &str, now: u64) -> anyhow::Result<Opened> {
    let var = |name: &str| env::var_os(name);
    let reavr = root(Platform::current(), var)?;
    let link: Link = link.parse()?;
    open(&reavr, &Provider::from_env(var), &link, now)
}

/// A new key that starts with `prefix`. It's random, so a path names nothing of the work.
fn new_key(prefix: &str) -> String {
    let random = uuid::Uuid::new_v4().simple().to_string();
    format!("{prefix}-{}", random.chars().take(10).collect::<String>())
}

/// The folder of `repository`, `owner/repository` in any letter case, made when it has none.
fn repository_folder(reavr: &Path, repository: &str) -> anyhow::Result<PathBuf> {
    let repos = reavr.join("repos");
    // Two commands at once would each make a folder for the same repository.
    let _lock = state::lock_file(&reavr.join("repos.lock"))?;
    for key in state::names(&repos)? {
        let folder = repos.join(key);
        let kept = state::read_record::<Repository>(&folder.join("repo.json"))?;
        if kept.is_some_and(|kept| kept.repository.eq_ignore_ascii_case(repository)) {
            return Ok(folder);
        }
    }
    let folder = repos.join(new_key("repo"));
    let kept = Repository {
        repository: repository.to_string(),
    };
    let text = serde_json::to_string(&kept).expect("a repository should serialise as JSON");
    state::write_whole(&folder.join("repo.json"), &text)?;
    Ok(folder)
}

fn open(reavr: &Path, provider: &Provider, link: &Link, now: u64) -> anyhow::Result<Opened> {
    // GitHub is asked first, so nothing is written for a pull request that's refused.
    let said = provider.pull_request(link)?;
    let repository = repository_folder(reavr, &said.link.repository())?;
    // One command at a time works in a clone, and other repositories' don't wait for it.
    let _lock = state::lock_file(&repository.join("lock"))?;
    let clone = repository.join("clone");
    pull::make(&clone)?;
    let prs = reavr.join("prs");
    let fetch = |key: &str| fetch(&clone, provider, link, &said, key);
    let known = records(reavr)?
        .into_iter()
        .find(|record| link.is_page(&record.pull.url));
    let mut key = known
        .as_ref()
        .map_or_else(|| new_key("pr"), |record| record.key.clone());
    let mut refs = fetch(&key)?;
    if let Some(record) = &known
        && !goes_on(&Space::of_pull(prs.join(&key)), record, &clone)?
    {
        key = new_key("pr");
        refs = fetch(&key)?;
    }
    let (base, head) = commits(&clone, &said, &refs)?;
    let tip = git::commit(&clone, &refs[1].1)?.unwrap_or_else(|| base.clone());
    let kept = prs.join(&key);
    let checkout = kept.join(&key);
    fs::create_dir_all(&kept).map_err(|source| Error::State {
        path: kept.clone(),
        source,
    })?;
    pull::check_out(&clone, &checkout, &tip)?;
    let folder = git::root(&checkout)?;
    let record = Record {
        key,
        folder: folder.clone(),
        at: now,
        pull: Pull::of(&said),
    };
    let text = serde_json::to_string(&record).expect("a record should serialise as JSON");
    state::write_whole(&kept.join("pr.json"), &text)?;
    let state = Space::of_pull(kept);
    let (round, new_round) = review::start_pull(&state, SPACE_ID, &folder, base, head, now)?;
    Ok(Opened {
        schema: SCHEMA,
        round,
        new_round,
        record,
    })
}

/// Fetches the pull request's latest commit and its base branch into `clone`, under refs that
/// carry `key`, and gives each with the ref it came from.
fn fetch(
    clone: &Path,
    provider: &Provider,
    link: &Link,
    said: &PullRequest,
    key: &str,
) -> anyhow::Result<[(String, String); 2]> {
    let kept = |name: &str| format!("refs/heelr/{SPACE_ID}/{key}/{name}");
    let refs = [
        (format!("refs/pull/{}/head", link.number()), kept("head")),
        (format!("refs/heads/{}", said.base), kept("base")),
    ];
    let address = provider.address(link);
    if let Err(failed) = pull::fetch(clone, &address, &refs) {
        // A merged pull request's base branch might be deleted, and GitHub keeps its commit.
        let [head, (_, base)] = refs.clone();
        let by_commit = [head, (said.base_commit.clone(), base)];
        pull::fetch(clone, &address, &by_commit).map_err(|_| failed)?;
    }
    Ok(refs)
}

/// Whether the review of `record`, kept in `space`, goes on in `clone`. A clone that was made
/// again lacks the rounds' refs, and gets each back when it holds every round's commits.
fn goes_on(space: &Space, record: &Record, clone: &Path) -> anyhow::Result<bool> {
    let rounds = review::rounds(space, &record.key, &record.folder)?;
    let Some(last) = rounds.last() else {
        return Ok(true);
    };
    if git::commit(clone, &last.reference)?.is_some() {
        return Ok(true);
    }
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
