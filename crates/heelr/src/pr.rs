//! `heelr pr`: a pull request, opened to read as a review. This module and those under it alone
//! use `reavr`, which reads GitHub. Git gives the diff, and the review engine reads it as it
//! reads a run's.
//!
//! Everything is in Reavr's state folder, and no Heelr space is needed. Each repository has one
//! clone, `repos/<key>/clone/`, which all its pull requests share. Each pull request has a
//! folder, `prs/<key>/`, that holds `pr.json`, its review, the description of each round in
//! `descriptions/`, what GitHub said since in `pushes.json`, and in `<key>/` a checkout of the
//! base branch, which gives the review its name. No file of the pull request is written outside
//! git's own store.

use std::cmp::Reverse;
use std::collections::HashSet;
use std::ffi::OsString;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{env, fs, io, iter};

use reavr::{Link, Provider, PullRequest};
use serde::{Deserialize, Serialize};

use crate::clock::Clock;
use crate::error::Error;
use crate::git::{self, lent, pull};
use crate::hc::Hc;
use crate::review;
use crate::state::{self, Platform, Space};

mod pushes;
mod remove;

pub(crate) use pushes::pushes;
pub use pushes::{Asks, Check, Checked, Checks, Pushed, Pushes};
pub use remove::{Removal, remove};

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
#[cfg_attr(test, derive(ts_rs::TS))]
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
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "OpenedPull"))]
pub struct Opened {
    pub schema: u32,
    /// The latest round.
    pub round: u32,
    /// Whether this opened the round, because the pull request is new or was pushed to.
    pub new_round: bool,
    #[serde(flatten)]
    pub record: Record,
}

/// What `heelr pr which` prints, for the app's dialog.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Which {
    pub schema: u32,
    /// The repository a number alone is in, as `owner/repository`.
    pub repository: Option<String>,
    /// The page of the pull request that was typed, when one was.
    pub url: Option<String>,
    /// Whether what was typed names no owner, so `repository` decides what it opens.
    pub needs_repository: bool,
}

/// What `heelr pr list` prints: each pull request that was opened, the latest first.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "ListedPulls"))]
pub struct Listed {
    pub schema: u32,
    pub pulls: Vec<ListedPull>,
}

/// A pull request in the list, with how much the engineer wrote on it.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ListedPull {
    /// How many comments the engineer wrote.
    pub comments: usize,
    #[serde(flatten)]
    pub record: Record,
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
            return "no pull request was opened: `heelr pr review <number>` opens one".to_string();
        }
        let mut text = String::new();
        for ListedPull { record, .. } in &self.pulls {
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

/// Where the description of round `n` is kept, in the pull request's folder.
fn description_file(kept: &Path, n: u32) -> PathBuf {
    kept.join("descriptions").join(format!("{n}.md"))
}

/// The description that round `n` of the pull request checked out at `root` was last opened
/// with, as its author wrote it. `None` for a round last opened before Heelr kept any.
pub(crate) fn description(root: &Path, n: u32) -> anyhow::Result<Option<String>> {
    let path = description_file(root.parent().unwrap_or(root), n);
    match fs::read_to_string(&path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(Error::State { path, source }.into()),
    }
}

/// Where the review of the pull request whose checkout `folder` is in is kept. `None` when
/// `folder` is in no pull request's checkout.
///
/// # Errors
///
/// Returns [`Error::State`] when the pull request's `pr.json` can't be read.
pub fn state_of(folder: &Path) -> anyhow::Result<Option<Space>> {
    Ok(kept_of(folder)?.map(Space::of_pull))
}

/// The folder of the pull request whose checkout `folder` is in, when it's in one.
fn kept_of(folder: &Path) -> anyhow::Result<Option<PathBuf>> {
    // Every `heelr review` command asks, so this starts no git.
    let Ok(folder) = folder.canonicalize() else {
        return Ok(None);
    };
    let Some(checkout) = git::top_on_disk(&folder) else {
        return Ok(None);
    };
    let is_pull = at(checkout)?.is_some();
    let kept = checkout.parent().filter(|_| is_pull);
    Ok(kept.map(Path::to_path_buf))
}

/// Every pull request opened on this machine, the latest first.
///
/// # Errors
///
/// Returns [`Error::NoStateFolder`] when no variable names Reavr's state folder, and
/// [`Error::State`] when a record in it can't be read.
pub fn list() -> anyhow::Result<Listed> {
    let root = root(Platform::current(), |name| env::var_os(name))?;
    listed(&root)
}

fn listed(reavr: &Path) -> anyhow::Result<Listed> {
    let pulls = records(reavr)?.into_iter().map(|record| {
        let folder = reavr.join("prs").join(&record.key);
        Ok(ListedPull {
            comments: remove::comments(&folder, &record.key)?,
            record,
        })
    });
    Ok(Listed {
        schema: SCHEMA,
        pulls: pulls.collect::<anyhow::Result<_>>()?,
    })
}

/// Each folder in `folder`. A file there, such as the `.DS_Store` that Finder writes, isn't
/// Reavr's.
fn folders(folder: &Path) -> anyhow::Result<Vec<PathBuf>> {
    let names = state::names(folder)?.into_iter();
    Ok(names
        .map(|name| folder.join(name))
        .filter(|path| path.is_dir())
        .collect())
}

fn records(root: &Path) -> anyhow::Result<Vec<Record>> {
    let folder = root.join("prs");
    let mut records = Vec::new();
    for kept in folders(&folder)? {
        records.extend(state::read_record::<Record>(&kept.join("pr.json"))?);
    }
    records.sort_by_key(|record| Reverse(record.at));
    Ok(records)
}

/// The GitHub repository a number alone is in, by the remotes of the clone `folder` is in.
fn here(folder: Option<&Path>) -> anyhow::Result<Option<String>> {
    let remotes = folder.filter(|it| it.is_dir()).map(pull::remotes);
    Ok(remotes.transpose()?.and_then(|remotes| pick(&remotes)))
}

/// The repository of `upstream`, because a fork's pull requests are on the one it's from, else of
/// `origin`, else the only one the other remotes name.
fn pick(remotes: &[(String, String)]) -> Option<String> {
    let first = |wanted: &str| {
        let mut named = remotes.iter().filter(|(name, _)| name == wanted);
        named.find_map(|(_, at)| Link::repository_at(at))
    };
    first("upstream").or_else(|| first("origin")).or_else(|| {
        let mut others = remotes.iter().filter_map(|(_, at)| Link::repository_at(at));
        let one = others.next()?;
        let same = others.all(|it| it.eq_ignore_ascii_case(&one));
        same.then_some(one)
    })
}

/// Says which repository a number is in for `folder`, and which pull request `typed` names. It
/// asks GitHub nothing.
///
/// # Errors
///
/// Returns an error of [`reavr::Error`] when `typed` names no pull request, and
/// [`Error::GitNotStarted`] when git can't start.
pub fn which(folder: Option<&Path>, typed: Option<&str>) -> anyhow::Result<Which> {
    let here = here(folder)?;
    let link = typed.map(|typed| Link::read(typed, here.as_deref()));
    Ok(Which {
        schema: SCHEMA,
        repository: here,
        url: link.transpose()?.map(|link| link.url()),
        needs_repository: typed.is_some_and(|typed| Link::read(typed, None).is_err()),
    })
}

/// Opens the pull request `text` names, or fetches what was pushed to it. Its repository's first
/// one starts the clone from one that `folder` or a live terminal is in, when there is one.
///
/// # Errors
///
/// Returns an error of [`reavr::Error`] when `text` names no public pull request, or GitHub can't
/// be asked, and [`Error::PullUnchanged`] when it has no change of its own. Passes on the failures
/// of git and the state folder.
pub fn review(
    hc: &impl Hc,
    folder: Option<&Path>,
    text: &str,
    clock: &impl Clock,
) -> anyhow::Result<Opened> {
    let var = |name: &str| env::var_os(name);
    let reavr = root(Platform::current(), var)?;
    let link = Link::read(text, here(folder)?.as_deref())?;
    let provider = Provider::from_env(var);
    open(&reavr, &provider, &link, clock, |said, clone| {
        lend(hc, folder, said, clone)
    })
}

/// Asks GitHub whether the pull request whose checkout `folder` is in was pushed to, and how its
/// checks stand, when `asks` may by `clock`. The review's diff has the answer.
///
/// # Errors
///
/// Returns [`Error::NoReview`] when `folder` is in no pull request's checkout, and
/// [`Error::State`] when its files can't be read or written. What GitHub refuses isn't an error.
pub fn pushed(folder: &Path, asks: Asks, clock: impl Fn() -> u64) -> anyhow::Result<Checked> {
    let Some(kept) = kept_of(folder)? else {
        let worktree = folder.display().to_string();
        return Err(Error::NoReview { worktree }.into());
    };
    let provider = Provider::from_env(|name| env::var_os(name));
    pushes::check(
        &kept,
        pushes::wait(&provider),
        asks,
        clock,
        |link| provider.pull_request(link),
        |link, commit| provider.checks(link, commit),
    )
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
    // A removal can leave a folder with at most its lock. One that's being made isn't seen here.
    for folder in folders(&repos)? {
        if state::names(&folder).is_ok_and(|names| names.iter().all(|name| name == "lock")) {
            let _ = state::remove_all(&folder);
        }
    }
    if let Some(folder) = find_repository(reavr, repository)? {
        return Ok(folder);
    }
    let folder = repos.join(new_key("repo"));
    let kept = Repository {
        repository: repository.to_string(),
    };
    let text = serde_json::to_string(&kept).expect("a repository should serialise as JSON");
    state::write_whole(&folder.join("repo.json"), &text)?;
    Ok(folder)
}

fn find_repository(reavr: &Path, repository: &str) -> anyhow::Result<Option<PathBuf>> {
    for folder in folders(&reavr.join("repos"))? {
        let kept = state::read_record::<Repository>(&folder.join("repo.json"))?;
        if kept.is_some_and(|kept| kept.repository.eq_ignore_ascii_case(repository)) {
            return Ok(Some(folder));
        }
    }
    Ok(None)
}

/// The folder of `repository` with its lock, which one command at a time holds to work in the
/// clone. A removal can delete the folder while this waits, so it's found again then.
fn lock_repository(reavr: &Path, repository: &str) -> anyhow::Result<(PathBuf, fs::File)> {
    loop {
        let folder = repository_folder(reavr, repository)?;
        let lock = state::lock_file(&folder.join("lock"))?;
        if folder.join("repo.json").exists() {
            return Ok((folder, lock));
        }
        // Taking the lock made the folder again, with nothing else in it. Windows keeps a folder
        // while a file in it is open, and no command needs this lock once `repo.json` is gone.
        drop(lock);
        let _ = state::remove_all(&folder);
    }
}

/// Starts `clone` from a clone of the pull request's repository on this machine, and says whether
/// it did: the one `folder` is in, else one a live terminal is in.
fn lend(hc: &impl Hc, folder: Option<&Path>, said: &PullRequest, clone: &Path) -> bool {
    // It only saves a download, so an `hc` that doesn't answer is no reason to fail.
    let listed = iter::once_with(|| hc.live_terminals().unwrap_or_default()).flatten();
    let places = listed.filter_map(|terminal| terminal.cwd.map(PathBuf::from));
    let mut looked = HashSet::new();
    folder
        .map(Path::to_path_buf)
        .into_iter()
        .chain(places)
        // A terminal on another machine is in a folder that isn't on this one.
        .filter(|folder| folder.is_dir() && looked.insert(folder.clone()))
        .any(|folder| lend_from(&folder, said, clone).unwrap_or(false))
}

/// Starts `clone` from the clone `folder` is in, when that's of the pull request's repository.
fn lend_from(folder: &Path, said: &PullRequest, clone: &Path) -> anyhow::Result<bool> {
    let remotes = pull::remotes(folder)?;
    let (ours, others): (Vec<_>, Vec<_>) = remotes.iter().partition(|(_, at)| said.link.is_at(at));
    if ours.is_empty() {
        return Ok(false);
    }
    // A fetch and a push each move a remote's branch, so one that's elsewhere too might hold a
    // commit GitHub was never sent, and the fetch would tell GitHub of it.
    let pushed = ours
        .iter()
        .find(|(name, _)| others.iter().all(|(other, _)| other != name))
        .map(|(name, _)| format!("refs/remotes/{name}/{}", said.base));
    let tips: Vec<&str> = pushed
        .as_deref()
        .into_iter()
        .chain([said.base_commit.as_str()])
        .collect();
    lent::start(folder, &tips, clone, &format!("refs/heelr/{SPACE_ID}/lent"))
}

fn open(
    reavr: &Path,
    provider: &Provider,
    link: &Link,
    clock: &impl Clock,
    lend: impl FnOnce(&PullRequest, &Path) -> bool,
) -> anyhow::Result<Opened> {
    let now = clock.now();
    // GitHub is asked first, so nothing is written for a pull request that's refused.
    let said = provider.pull_request(link)?;
    let (repository, _lock) = lock_repository(reavr, &said.link.repository())?;
    let clone = repository.join("clone");
    pull::make(&clone)?;
    // A first download that failed leaves an empty clone, which one of the engineer's can replace.
    if pull::is_empty(&clone)? && !lend(&said, &clone) {
        pull::make(&clone)?;
    }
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
    // Asked for before the round is written, so a slow answer can't make its commits look new.
    // A pull request opens without its checks when they can't be read.
    let checks = provider.checks(link, &head);
    // The first download can take minutes, so that request ends long after the command starts.
    let ended = clock.now();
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
    let state = Space::of_pull(kept.clone());
    let (round, new_round) =
        review::start_pull(&state, SPACE_ID, &folder, base, head.clone(), now)?;
    // An earlier round keeps the one that was read last before this round opened.
    state::write_whole(&description_file(&kept, round), &said.description)?;
    pushes::opened(&kept, provider, &said, head, (checks, ended), now)?;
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
