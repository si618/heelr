//! Every call to `git` that Heelr makes. A review freezes the working tree as a commit
//! without touching the index, the branch, or `HEAD`, so a worker can keep committing
//! while its work is read. [`worktree`] makes a run's worktree.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, BufReader, Write as _};
use std::path::{Path, PathBuf};
use std::process::{ChildStdout, Command, Output, Stdio};
use std::thread;

use serde::{Deserialize, Serialize};

use crate::checks::in_folder;
use crate::error::Error;
use crate::state::PrivateFolder;

/// The tree with no files in it, which a repository with no commit is compared with.
pub const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

/// Who a snapshot's commit says made it. A snapshot is never pushed, and it mustn't fail
/// in a repository where the engineer has set no name.
const IDENTITY: [(&str, &str); 4] = [
    ("GIT_AUTHOR_NAME", "heelr"),
    ("GIT_AUTHOR_EMAIL", "heelr@localhost"),
    ("GIT_COMMITTER_NAME", "heelr"),
    ("GIT_COMMITTER_EMAIL", "heelr@localhost"),
];

/// One file that differs between two commits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Change {
    pub path: String,
    /// The path it had before, when it was renamed.
    pub old_path: Option<String>,
    /// The lines added. `None` for a file git treats as binary.
    pub added: Option<u32>,
    /// The lines removed. `None` for a file git treats as binary.
    pub deleted: Option<u32>,
}

fn command(folder: &Path, args: &[&str]) -> Command {
    let mut command = in_folder("git", folder);
    // Paths are printed as they are, so a name outside ASCII isn't quoted and escaped.
    command.args(["-c", "core.quotepath=false"]).args(args);
    command
}

/// Has git use the index file at `index`, and the objects beside it when it's a [`Live`]'s.
fn use_index<'a>(command: &'a mut Command, index: &Path) -> &'a mut Command {
    command.env("GIT_INDEX_FILE", index);
    if let Some(objects) = index
        .parent()
        .filter(|it| it.join("info/alternates").is_file())
    {
        command.env("GIT_OBJECT_DIRECTORY", objects);
    }
    command
}

/// Runs `git <args>` in `folder`. `index` is the index file it works on in place of the
/// repository's own.
fn output(folder: &Path, args: &[&str], index: Option<&Path>) -> anyhow::Result<Output> {
    let mut command = command(folder, args);
    if let Some(index) = index {
        use_index(command.envs(IDENTITY), index);
    }
    Ok(command
        .output()
        .map_err(|source| Error::GitNotStarted { source })?)
}

/// What `git <args>` printed in `folder`, or `None` when git ran and failed, as it does
/// to say that a name isn't there.
fn try_git(folder: &Path, args: &[&str]) -> anyhow::Result<Option<String>> {
    let output = output(folder, args, None)?;
    Ok(output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned()))
}

/// Whether `git <args>` succeeds in `folder`.
fn is_success(folder: &Path, args: &[&str]) -> anyhow::Result<bool> {
    Ok(output(folder, args, None)?.status.success())
}

/// What `git <args>` printed in `folder`. A git that fails is an error that says why.
fn git(folder: &Path, args: &[&str], index: Option<&Path>) -> anyhow::Result<String> {
    printed(folder, args, output(folder, args, index)?)
}

/// [`git`] with `variables` set, and the repository's own index.
fn run_with(folder: &Path, args: &[&str], variables: &[(&str, &str)]) -> anyhow::Result<String> {
    let mut command = command(folder, args);
    let output = command
        .envs(variables.iter().copied())
        .output()
        .map_err(|source| Error::GitNotStarted { source })?;
    printed(folder, args, output)
}

/// [`git`] that reads `input` on its standard input.
fn git_fed(folder: &Path, args: &[&str], index: &Path, input: &[u8]) -> anyhow::Result<String> {
    let not_started = |source| Error::GitNotStarted { source };
    let mut child = use_index(&mut command(folder, args), index)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(not_started)?;
    if let Some(mut stdin) = child.stdin.take() {
        // A git that ends before it reads all of this says why itself.
        let _ = stdin.write_all(input);
    }
    printed(folder, args, child.wait_with_output().map_err(not_started)?)
}

/// What `read` makes of what `git <args>` prints in `folder`, as git prints it.
fn git_read<T>(
    folder: &Path,
    args: &[&str],
    read: impl FnOnce(BufReader<ChildStdout>) -> io::Result<T>,
) -> anyhow::Result<T> {
    let not_started = |source| Error::GitNotStarted { source };
    let mut command = command(folder, args);
    let piped = command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = piped.spawn().map_err(not_started)?;
    let stdout = child.stdout.take().expect("stdout should be piped");
    let (read, output) = thread::scope(|scope| {
        // It reads the errors, so git never waits for room to print one.
        let output = scope.spawn(|| child.wait_with_output());
        // `read` drops its end, so a git it leaves early ends too.
        (read(BufReader::new(stdout)), output.join())
    });
    let output = output.expect("the wait should not panic");
    printed_bytes(folder, args, output.map_err(not_started)?)?;
    Ok(read?)
}

fn printed(folder: &Path, args: &[&str], output: Output) -> anyhow::Result<String> {
    let printed = printed_bytes(folder, args, output)?;
    Ok(String::from_utf8_lossy(&printed).into_owned())
}

/// What git printed, for a list of paths that needn't be UTF-8.
fn printed_bytes(folder: &Path, args: &[&str], output: Output) -> anyhow::Result<Vec<u8>> {
    if !output.status.success() {
        return Err(Error::Git {
            args: args.iter().map(ToString::to_string).collect(),
            folder: folder.to_path_buf(),
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        }
        .into());
    }
    Ok(output.stdout)
}

/// The top folder of the working tree that `folder` is in.
///
/// # Errors
///
/// Returns [`Error::NotARepository`] when `folder` isn't in a repository, and [`Error::NoWorkTree`]
/// when it's outside every working tree. Returns [`Error::GitNotStarted`] when git can't start.
pub fn root(folder: &Path) -> anyhow::Result<PathBuf> {
    let printed = try_git(folder, &["rev-parse", "--show-toplevel"])?;
    match printed.as_deref().map(str::trim) {
        Some(top) if !top.is_empty() => Ok(PathBuf::from(top)),
        _ => Err(no_work_tree(folder)?.into()),
    }
}

/// The top folder of the working tree that `folder` is in, from the `.git` that marks it. It
/// starts no program, for a caller that asks often. `None` outside a repository.
pub(crate) fn top_on_disk(folder: &Path) -> Option<&Path> {
    folder.ancestors().find(|top| top.join(".git").exists())
}

/// Whether [`root`] gives `top`, itself a top folder git gave, for `folder`. The `.git` on disk
/// says so without starting git, and git is asked about a folder that's gone or an odd `.git`.
pub(crate) fn is_top_of(top: &Path, folder: &Path) -> bool {
    let real = folder.canonicalize().ok();
    let found = real.as_deref().and_then(top_on_disk).filter(|found| {
        let mark = found.join(".git");
        mark.is_file() || mark.join("HEAD").exists()
    });
    match (found, top.canonicalize()) {
        (Some(found), Ok(top)) => found == top,
        _ => root(folder).is_ok_and(|found| found == top),
    }
}

/// Where `folder` sits in the working tree at `top`, as [`locate`] gives it, for a caller that
/// knows from [`is_top_of`] that it's in there. Git is asked only when the disk can't say.
pub(crate) fn prefix_in(top: &Path, folder: &Path) -> String {
    prefix_on_disk(top, folder)
        .unwrap_or_else(|| locate(folder).map_or_else(|_| String::new(), |(_, prefix)| prefix))
}

/// [`prefix_in`] from the paths alone. Both are resolved, because Windows can spell one folder
/// two ways.
fn prefix_on_disk(top: &Path, folder: &Path) -> Option<String> {
    let (top, folder) = (top.canonicalize().ok()?, folder.canonicalize().ok()?);
    let within = folder.strip_prefix(top).ok()?;
    let parts = within.components();
    Some(
        parts
            .map(|part| format!("{}/", part.as_os_str().to_string_lossy()))
            .collect(),
    )
}

/// Whether `folder` is in a repository but outside any of its working trees, as the top
/// folder of a bare clone with its worktrees beside it is. Git says so itself, and exits 0.
fn outside_work_tree(folder: &Path) -> anyhow::Result<bool> {
    let printed = try_git(folder, &["rev-parse", "--is-inside-work-tree"])?;
    Ok(printed.as_deref().map(str::trim) == Some("false"))
}

/// Why `folder` has no top folder of a working tree.
fn no_work_tree(folder: &Path) -> anyhow::Result<Error> {
    let folder = folder.to_path_buf();
    Ok(if outside_work_tree(&folder)? {
        Error::NoWorkTree { folder }
    } else {
        Error::NotARepository { folder }
    })
}

/// The folder every worktree of the repository that `folder` is in shares: git's common
/// directory, as the absolute path git gives, which resolves links, so two worktrees of
/// one repository give the same path. `None` when git can't say, as for a folder that isn't
/// in a repository or isn't there.
pub fn common_dir(folder: &Path) -> Option<PathBuf> {
    let printed = try_git(
        folder,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    )
    .ok()??;
    let common = printed.trim();
    (!common.is_empty()).then(|| PathBuf::from(common))
}

/// The top folder of the working tree that `folder` is in, and where `folder` sits in it:
/// a path with `/` after each folder, empty at the top. One git call gives both.
///
/// # Errors
///
/// Returns [`Error::NotARepository`] when `folder` isn't in a repository, and [`Error::NoWorkTree`]
/// when it's outside every working tree. Returns [`Error::GitNotStarted`] when git can't start.
pub fn locate(folder: &Path) -> anyhow::Result<(PathBuf, String)> {
    let printed = try_git(folder, &["rev-parse", "--show-toplevel", "--show-prefix"])?;
    let mut lines = printed.as_deref().unwrap_or_default().lines();
    match (lines.next().map(str::trim), lines.next()) {
        (Some(top), prefix) if !top.is_empty() => Ok((
            PathBuf::from(top),
            prefix.unwrap_or_default().trim().to_string(),
        )),
        _ => Err(no_work_tree(folder)?.into()),
    }
}

/// The commit `revision` names in the repository at `root`, or `None` when it names none.
///
/// # Errors
///
/// Returns [`Error::GitNotStarted`] when git can't start.
pub fn commit(root: &Path, revision: &str) -> anyhow::Result<Option<String>> {
    let name = format!("{revision}^{{commit}}");
    let printed = try_git(root, &["rev-parse", "--verify", "--quiet", &name])?;
    Ok(printed
        .map(|sha| sha.trim().to_string())
        .filter(|sha| !sha.is_empty()))
}

/// Whether `revision` is a commit's whole id, which names the same commit for good.
pub(crate) fn is_full_id(revision: &str) -> bool {
    // SHA-1 has 40 digits, and SHA-256 has 64.
    matches!(revision.len(), 40 | 64) && revision.bytes().all(|it| it.is_ascii_hexdigit())
}

/// The branch that `origin/HEAD` names in the repository `folder` is in. `None` when it names
/// none, or `folder` isn't in a repository.
///
/// # Errors
///
/// Returns [`Error::GitNotStarted`] when git can't start.
pub fn default_branch(folder: &Path) -> anyhow::Result<Option<String>> {
    let remote = "refs/remotes/origin/";
    let named = try_git(
        folder,
        &["symbolic-ref", "--quiet", &format!("{remote}HEAD")],
    )?;
    Ok(named.and_then(|named| named.trim().strip_prefix(remote).map(str::to_string)))
}

/// The commit `HEAD` is at. A repository with no commit yet has none.
///
/// # Errors
///
/// Returns [`Error::GitNotStarted`] when git can't start.
pub fn head(root: &Path) -> anyhow::Result<Option<String>> {
    commit(root, "HEAD")
}

/// Whether the working tree that `folder` is in has a change no commit holds: a file
/// that's changed, staged, or untracked and not left out by `.gitignore`. `None` when
/// `folder` isn't in a repository: neither it nor a folder above it holds a `.git`. Git
/// can't say that itself, because it fails the same way in a repository it won't read,
/// such as one whose index is damaged or that another user owns. So in a repository, a
/// `git status` that fails is an error, and no answer. A folder that's in a repository but
/// outside any working tree, such as the top folder of a bare clone with its worktrees
/// beside it, has no change: git says so itself, and `git status` always fails there.
///
/// # Errors
///
/// Returns [`Error::Git`] when `git status` fails in a repository, and [`Error::GitNotStarted`]
/// when git can't start.
pub fn uncommitted(folder: &Path) -> anyhow::Result<Option<bool>> {
    if !folder.ancestors().any(|above| above.join(".git").exists()) {
        return Ok(None);
    }
    if outside_work_tree(folder)? {
        return Ok(Some(false));
    }
    let listed = git(
        folder,
        &["status", "--porcelain", "--untracked-files=all"],
        None,
    )?;
    Ok(Some(!listed.trim().is_empty()))
}

/// Where this branch left the others: the parent of the oldest commit that only this
/// branch holds. `head` is the commit `HEAD` is at, which the caller already knows. A
/// branch with no commit of its own gives `HEAD`, so only uncommitted work is compared,
/// and a repository with no commit gives the empty tree.
///
/// # Errors
///
/// Returns [`Error::GitNotStarted`] when git can't start.
pub fn branch_point(root: &Path, head: Option<&str>) -> anyhow::Result<String> {
    let Some(head) = head else {
        return Ok(EMPTY_TREE.to_string());
    };
    let branch = try_git(root, &["rev-parse", "--abbrev-ref", "HEAD"])?
        .map(|name| name.trim().to_string())
        .filter(|name| !name.is_empty() && name != "HEAD");
    let mut args = vec!["rev-list".to_string(), "--first-parent".to_string()];
    args.push("--parents".to_string());
    args.extend(["HEAD".to_string(), "--not".to_string()]);
    // An `--exclude` applies to the next option alone, so the branch itself, and a remote's
    // copy of it, don't count as other branches.
    if let Some(branch) = &branch {
        args.push(format!("--exclude={branch}"));
    }
    args.push("--branches".to_string());
    if let Some(branch) = &branch {
        args.push(format!("--exclude=*/{branch}"));
    }
    args.push("--remotes".to_string());
    let args: Vec<&str> = args.iter().map(String::as_str).collect();

    let own = try_git(root, &args)?.unwrap_or_default();
    // Each line is a commit, then its parents. The first commit of all has none.
    let oldest = own.lines().last();
    let parent = oldest.and_then(|line| line.split_whitespace().nth(1));
    Ok(parent.unwrap_or(head).to_string())
}

/// What a freeze of a working tree gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frozen {
    /// The commit [`freeze`] made, or the tree [`tree`] did.
    pub id: String,
    /// The new files it left out.
    pub held_back: Vec<HeldBack>,
}

/// Freezes the working tree at `root` as a commit whose parent is `head`, through an index file
/// of its own at `index`. It holds back what [`held_back`] says, apart from `included`.
///
/// # Errors
///
/// Returns [`Error::Git`] when git can't build the tree or the commit, and [`Error::GitNotStarted`]
/// when git can't start.
pub fn freeze(
    root: &Path,
    head: Option<&str>,
    index: &Path,
    message: &str,
    included: &[String],
) -> anyhow::Result<Frozen> {
    let frozen = try_freeze(root, head, index, message, included);
    let _ = std::fs::remove_file(index);
    frozen
}

fn try_freeze(
    root: &Path,
    head: Option<&str>,
    index: &Path,
    message: &str,
    included: &[String],
) -> anyhow::Result<Frozen> {
    let tree = write_tree(root, head, index, included)?;
    let mut args = vec!["commit-tree", &tree.id, "-m", message];
    if let Some(head) = head {
        args.extend(["-p", head]);
    }
    Ok(Frozen {
        id: git(root, &args, Some(index))?.trim().to_string(),
        held_back: tree.held_back,
    })
}

/// The tree of the working tree at `root`, with the files [`freeze`] holds for the same
/// `included`. Two calls give the same id while none of those files changes. It's built in
/// the index file at `index`, which is removed afterwards.
///
/// # Errors
///
/// Returns [`Error::Git`] when git can't build the tree, and [`Error::GitNotStarted`] when git
/// can't start.
pub fn tree(root: &Path, index: &Path, included: &[String]) -> anyhow::Result<Frozen> {
    let tree = head(root).and_then(|head| write_tree(root, head.as_deref(), index, included));
    let _ = std::fs::remove_file(index);
    tree
}

/// The live work as a tree, in a private folder that goes when this is dropped.
pub(crate) struct Live {
    pub(crate) id: String,
    /// What a git call needs to read the tree, because the repository doesn't hold it.
    pub(crate) index: PathBuf,
    _folder: PrivateFolder,
}

/// [`tree`] for a caller that asks often. It starts from a copy of the repository's own index, so
/// git reads only the files whose times changed. It writes to a folder in `parent` alone.
///
/// # Errors
///
/// Returns what [`tree`] does, and fails when it can't make the folder.
pub(crate) fn quick_tree(root: &Path, parent: &Path, included: &[String]) -> anyhow::Result<Live> {
    let folder = PrivateFolder::new_in(parent)?;
    let index = folder.path().join("index");
    // A file takes any path. `GIT_ALTERNATE_OBJECT_DIRECTORIES` would split one at a `:`.
    let args = ["rev-parse", "--git-path", "objects", "--git-path", "index"];
    let printed = git(root, &args, None)?;
    // Git prints a line for each, in the order they're asked for.
    let mut lines = printed.lines().map(|path| root.join(path));
    let (objects, own) = (lines.next().unwrap_or_default(), lines.next());
    std::fs::create_dir(folder.path().join("info"))?;
    let objects = format!("{}\n", objects.display());
    std::fs::write(folder.path().join("info/alternates"), objects)?;
    let head = head(root)?;
    // Before the first commit nothing takes a staged secret out of the copy, so there's none.
    if let (Some(_), Some(own)) = (&head, own) {
        // With no copy, git reads every file and gives the same tree.
        let _ = copy_with_time(&own, &index);
    }
    Ok(Live {
        id: write_tree(root, head.as_deref(), &index, included)?.id,
        index,
        _folder: folder,
    })
}

/// Copies an index file with its time, which git needs to know which files to read again.
fn copy_with_time(from: &Path, to: &Path) -> std::io::Result<()> {
    let time = std::fs::metadata(from)?.modified()?;
    std::fs::copy(from, to)?;
    let copy = std::fs::File::options().write(true).open(to)?;
    copy.set_modified(time)
}

/// Adds the new files in `found` to the index file at `index`, and nothing else. `git add` would
/// read a folder again, and take a file that was made since the new files were listed.
fn add_found(root: &Path, index: &Path, found: &held_back::Found) -> anyhow::Result<()> {
    // The paths go through standard input, because Windows limits a command's length. Each is
    // a name and no pattern, and `--remove` passes over one that's gone since.
    let args = ["update-index", "--add", "--remove", "-z", "--stdin"];
    git_fed(root, &args, index, &found.new)?;
    Ok(())
}

fn write_tree(
    root: &Path,
    head: Option<&str>,
    index: &Path,
    included: &[String],
) -> anyhow::Result<Frozen> {
    if let Some(head) = head {
        git(root, &["read-tree", "--reset", head], Some(index))?;
    }
    // This takes edits and deletions of the files `head` holds, and no new file.
    git(root, &["add", "--update"], Some(index))?;
    let found = held_back::find(root, index, included)?;
    if !found.new.is_empty() {
        add_found(root, index, &found)?;
    }
    Ok(Frozen {
        id: git(root, &["write-tree"], Some(index))?.trim().to_string(),
        held_back: found.held_back,
    })
}

/// The path git gives the file at `path` in `folder`, from the top of the working tree. `None`
/// when it's gone, a folder, or left out by `.gitignore`.
///
/// # Errors
///
/// Returns [`Error::Git`] when `path` is outside the repository, and [`Error::GitNotStarted`] when
/// git can't start.
pub fn addable(folder: &Path, path: &Path) -> anyhow::Result<Option<String>> {
    if !folder.join(path).is_file() {
        return Ok(None);
    }
    let path = path.to_string_lossy();
    let args = [
        "--literal-pathspecs",
        "ls-files",
        "--cached",
        "--others",
        "--exclude-standard",
        "--full-name",
        "-z",
        "--",
        &path,
    ];
    let printed = git(folder, &args, None)?;
    Ok(printed
        .split('\0')
        .next()
        .filter(|path| !path.is_empty())
        .map(String::from))
}

/// The lines of the file at `path` in `commit`, without their line endings, or `None`
/// when the commit holds no such file. A folder isn't a file, and neither is a submodule.
///
/// # Errors
///
/// Returns [`Error::GitNotStarted`] when git can't start.
pub fn lines(root: &Path, commit: &str, path: &str) -> anyhow::Result<Option<Vec<String>>> {
    // `git show` prints a folder's listing as if it were text. `cat-file blob` fails for
    // anything but a file.
    let printed = try_git(root, &["cat-file", "blob", &format!("{commit}:{path}")])?;
    Ok(printed.map(|text| text.lines().map(String::from).collect()))
}

/// Has git read an object as it was made, whatever `git replace` put in its place since.
const NO_REPLACE: &str = "--no-replace-objects";

/// Those of `paths` that `commit` holds a file at, each with the id of its content, whatever
/// `git replace` names. `None` when git can't read the commit, which might be fetched later.
///
/// # Errors
///
/// Returns [`Error::GitNotStarted`] when git can't start.
pub(crate) fn files_at(
    root: &Path,
    commit: &str,
    paths: &[String],
) -> anyhow::Result<Option<BTreeMap<String, String>>> {
    let paths: Vec<&str> = paths.iter().map(String::as_str).collect();
    let mut files = BTreeMap::new();
    // No paths give no run, where git would list the whole tree.
    for paths in batches(&paths, PATHS_MOST) {
        let mut args = vec![NO_REPLACE, "--literal-pathspecs", "ls-tree", "-z"];
        args.extend(["--full-tree", commit, "--"]);
        args.extend(paths);
        let Some(printed) = try_git(root, &args)? else {
            return Ok(None);
        };
        // Each is `mode SP type SP id TAB path NUL`, and a file's type is `blob`.
        files.extend(printed.split_terminator('\0').filter_map(|entry| {
            let (about, path) = entry.split_once('\t')?;
            let id = about.split_once(" blob ")?.1;
            Some((path.to_string(), id.to_string()))
        }));
    }
    Ok(Some(files))
}

/// The text of the file whose content has the id `id`, as [`files_at`] gives it. `None` when the
/// repository doesn't hold it. A replacement is passed over here too.
///
/// # Errors
///
/// Returns [`Error::GitNotStarted`] when git can't start.
pub(crate) fn text_of(root: &Path, id: &str) -> anyhow::Result<Option<String>> {
    try_git(root, &[NO_REPLACE, "cat-file", "blob", id])
}

/// How many commits `to` holds that `from` doesn't, in the repository at `root`. Both
/// are revisions that name a commit there, which the caller checks with [`commit`].
///
/// # Errors
///
/// Returns [`Error::Git`] when `git rev-list` fails or prints something that isn't a count, and
/// [`Error::GitNotStarted`] when git can't start.
pub fn commits_past(root: &Path, from: &str, to: &str) -> anyhow::Result<u32> {
    count(root, &[&format!("{from}..{to}")])
}

/// How many commits were made on the branch at `root` since `from`, or in all when there was
/// none. What a merge brought in counts as its one commit.
///
/// # Errors
///
/// Returns [`Error::Git`] when `git rev-list` fails or prints something that isn't a count, and
/// [`Error::GitNotStarted`] when git can't start.
pub fn commits_since(root: &Path, from: Option<&str>) -> anyhow::Result<u32> {
    match from {
        Some(from) => count(root, &["--first-parent", &format!("{from}..HEAD")]),
        None if head(root)?.is_none() => Ok(0),
        None => count(root, &["--first-parent", "HEAD"]),
    }
}

/// How many commits `git rev-list` counts with `args`.
fn count(root: &Path, args: &[&str]) -> anyhow::Result<u32> {
    let args = [&["rev-list", "--count"], args].concat();
    let printed = git(root, &args, None)?;
    Ok(printed.trim().parse().map_err(|_| Error::Git {
        args: args.iter().map(ToString::to_string).collect(),
        folder: root.to_path_buf(),
        stderr: format!("printed `{}`, which isn't a count", printed.trim()),
    })?)
}

/// Whether the files under `path` in the working tree at `root` are as `commit` has them. A
/// file git doesn't track isn't looked at.
///
/// # Errors
///
/// Returns [`Error::Git`] when `git diff` fails, as it does for a `commit` the repository doesn't
/// hold, and [`Error::GitNotStarted`] when git can't start.
pub fn is_as_in(root: &Path, commit: &str, path: &str) -> anyhow::Result<bool> {
    let changed = git(root, &["diff", "--name-only", commit, "--", path], None)?;
    Ok(changed.trim().is_empty())
}

/// Makes `reference` name `commit`, so `git gc` keeps the commit. Git runs no hooks for
/// it: a review names a round's ref under the lock on its log, where a
/// `reference-transaction` hook that ran `heelr review` would wait for that lock without end.
///
/// # Errors
///
/// Returns [`Error::Git`] when `git update-ref` fails, and [`Error::GitNotStarted`] when git can't
/// start.
pub fn name(root: &Path, reference: &str, commit: &str) -> anyhow::Result<()> {
    let args = ["-c", &no_hooks(root), "update-ref", reference, commit];
    git(root, &args, None).map(|_| ())
}

/// The setting that keeps git from running a hook in the repository `root` is in: a folder
/// for hooks that isn't there.
fn no_hooks(root: &Path) -> String {
    let nowhere = root.join(".git").join("heelr-no-hooks");
    format!("core.hooksPath={}", nowhere.display())
}

/// Removes `reference`, so `git gc` can drop the commit it kept.
///
/// # Errors
///
/// Returns [`Error::Git`] when `git update-ref` fails, and [`Error::GitNotStarted`] when git can't
/// start.
pub fn forget(root: &Path, reference: &str) -> anyhow::Result<()> {
    git(root, &["update-ref", "-d", reference], None).map(|_| ())
}

/// What makes `git diff` print the same thing whatever the engineer's git config says, so
/// [`changes`] and [`patch`] list the same files, and a row's number counts a line of the
/// file itself. `diff.submodule=log` prints a changed submodule with no `diff --git` line,
/// and a `textconv` driver prints converted text in place of the file's.
const AS_STORED: [&str; 3] = ["--no-ext-diff", "--no-textconv", "--submodule=short"];

/// The files that differ between `from` and `to`, with a rename as one change.
///
/// # Errors
///
/// Returns [`Error::Git`] when `git diff` fails, and [`Error::GitNotStarted`] when git can't start.
pub fn changes(root: &Path, from: &str, to: &str) -> anyhow::Result<Vec<Change>> {
    changes_of(root, from, to, &[], None)
}

/// The path of each file that differs between `from` and `to`, with both paths of a renamed file,
/// because git doesn't always pair them. `index` is a [`Live`]'s, when `to` is its tree.
///
/// # Errors
///
/// Returns [`Error::Git`] when git can't compare them, and [`Error::GitNotStarted`] when git can't
/// start.
pub(crate) fn paths_changed(
    root: &Path,
    from: &str,
    to: &str,
    index: Option<&Path>,
) -> anyhow::Result<BTreeSet<String>> {
    let args = [
        "diff-tree",
        "-r",
        "-z",
        "--name-only",
        "--no-renames",
        from,
        to,
    ];
    let printed = git(root, &args, index)?;
    Ok(printed.split_terminator('\0').map(str::to_string).collect())
}

/// The files at `paths` as `commit` holds them, each with all its lines as `added`.
///
/// # Errors
///
/// Returns [`Error::Git`] when `git diff` fails, and [`Error::GitNotStarted`] when git can't start.
pub fn sizes(root: &Path, commit: &str, paths: &[&str]) -> anyhow::Result<Vec<Change>> {
    let mut sizes = Vec::new();
    for paths in batches(paths, PATHS_MOST) {
        sizes.extend(changes_of(root, EMPTY_TREE, commit, paths, None)?);
    }
    Ok(sizes)
}

/// How long the paths of one command can be. Windows takes a command of 32,767 characters,
/// so this leaves over 8,000 for git's own path and the other arguments.
const PATHS_MOST: usize = 24_000;

/// `paths` in runs that each take `most` bytes or less of a command, counting a space and
/// two quotes for each path. A path longer than that has a run of its own.
fn batches<'a, 'p>(paths: &'a [&'p str], most: usize) -> Vec<&'a [&'p str]> {
    let takes = |path: &str| path.len() + 3;
    let mut length = paths.first().map_or(0, |path| takes(path));
    paths
        .chunk_by(|_, next| {
            length += takes(next);
            let fits = length <= most;
            if !fits {
                length = takes(next);
            }
            fits
        })
        .collect()
}

/// What [`changes`] gives, for the files at `paths` alone, or for every file with none.
pub(crate) fn changes_of(
    root: &Path,
    from: &str,
    to: &str,
    paths: &[&str],
    index: Option<&Path>,
) -> anyhow::Result<Vec<Change>> {
    let [no_ext_diff, no_textconv, submodule] = AS_STORED;
    let mut args = vec![
        "--literal-pathspecs",
        "diff",
        "--numstat",
        "-z",
        "--find-renames",
        no_ext_diff,
        no_textconv,
        submodule,
        from,
        to,
        "--",
    ];
    args.extend(paths);
    Ok(parse_changes(&git(root, &args, index)?))
}

/// The patch that turns `from` into `to`, with three lines of context around each change.
/// It lists the files [`changes`] lists, in the same order.
///
/// # Errors
///
/// Returns [`Error::Git`] when `git diff` fails, and [`Error::GitNotStarted`] when git can't start.
pub fn patch(root: &Path, from: &str, to: &str) -> anyhow::Result<String> {
    let [no_ext_diff, no_textconv, submodule] = AS_STORED;
    let args = [
        "diff",
        "--patch",
        "--no-color",
        "--unified=3",
        "--find-renames",
        no_ext_diff,
        no_textconv,
        submodule,
        from,
        to,
        "--",
    ];
    git(root, &args, None)
}

/// The patch that turns `from` into `to` for the files at `paths` alone, with every line
/// of each file as context. A path is taken as it's written, so one that holds `*` names
/// one file. A renamed file needs both of its paths, or git reads it as a new file.
///
/// # Errors
///
/// Returns [`Error::Git`] when `git diff` fails, and [`Error::GitNotStarted`] when git can't start.
pub fn patch_whole(root: &Path, from: &str, to: &str, paths: &[&str]) -> anyhow::Result<String> {
    let [no_ext_diff, no_textconv, submodule] = AS_STORED;
    let mut args = vec![
        "--literal-pathspecs",
        "diff",
        "--patch",
        "--no-color",
        WHOLE,
        "--find-renames",
        no_ext_diff,
        no_textconv,
        submodule,
        from,
        to,
        "--",
    ];
    args.extend(paths);
    git(root, &args, None)
}

/// As many lines of context as a file a person reviews has lines.
const WHOLE: &str = "--unified=1000000";

/// Reads what `git diff --numstat -z` prints. Each file is `added TAB deleted TAB path
/// NUL`. A rename leaves the path empty, and the old and new paths follow as two more
/// fields. A binary file has `-` for both counts.
pub fn parse_changes(printed: &str) -> Vec<Change> {
    let mut changes = Vec::new();
    let mut fields = printed.split('\0');
    while let Some(field) = fields.next() {
        let mut parts = field.splitn(3, '\t');
        let (Some(added), Some(deleted), Some(path)) = (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let (path, old_path) = if path.is_empty() {
            let old = fields.next().unwrap_or_default();
            let new = fields.next().unwrap_or_default();
            (new.to_string(), Some(old.to_string()))
        } else {
            (path.to_string(), None)
        };
        changes.push(Change {
            path,
            old_path,
            added: added.parse().ok(),
            deleted: deleted.parse().ok(),
        });
    }
    changes
}

pub(crate) mod commits;
#[cfg(test)]
pub(crate) mod fixture;
pub mod held_back;
pub mod lent;
pub mod merges;
pub mod pull;
pub mod worktree;

pub use held_back::HeldBack;
pub use merges::{base_branches, branch, holds_each, merge_bases, merged_in};

pub use worktree::{
    Repository, add_worktree, has_branch, listed_at, local_commits, move_to, remove_worktree,
    repository_of, untouched,
};

#[cfg(test)]
mod tests {
    use std::assert_matches;
    use std::fs;

    use tempfile::TempDir;

    use super::fixture::*;
    use super::*;
    use crate::error::error_of;

    fn index_in(folder: &TempDir) -> PathBuf {
        folder.path().join(".git").join("heelr-test-index")
    }

    /// The id [`quick_tree`] gives the live work at `root`.
    fn live(root: &Path) -> String {
        let state = TempDir::new().unwrap();
        quick_tree(root, &state.path().join("compare"), &[])
            .unwrap()
            .id
    }

    /// How many objects the repository at `root` holds outside a pack.
    fn stored(root: &Path) -> String {
        git(root, &["count-objects"], None).unwrap()
    }

    #[test]
    fn uncommitted_is_false_for_a_clean_tree_and_true_for_each_kind_of_change() {
        let clean = repository();
        let changed = repository();
        fs::write(changed.path().join("kept.txt"), "one\n").unwrap();
        let untracked = repository();
        fs::create_dir_all(untracked.path().join("new")).unwrap();
        fs::write(untracked.path().join("new/file.txt"), "new\n").unwrap();
        let staged = repository();
        fs::write(staged.path().join("staged.txt"), "staged\n").unwrap();
        run(staged.path(), &["add", "staged.txt"]);
        let outside = TempDir::new().unwrap();

        let found = [&clean, &changed, &untracked, &staged, &outside]
            .map(|folder| uncommitted(folder.path()).unwrap());

        assert_eq!(
            found,
            [Some(false), Some(true), Some(true), Some(true), None]
        );
    }

    #[test]
    fn commits_since_counts_a_merge_as_one_commit() {
        let repo = repository();
        let from = head(repo.path()).unwrap().unwrap();
        run(repo.path(), &["checkout", "--quiet", "-b", "side"]);
        commit_file(repo.path(), "one.txt", "one");
        commit_file(repo.path(), "two.txt", "two");
        run(repo.path(), &["checkout", "--quiet", "main"]);
        run(repo.path(), &["merge", "--quiet", "--no-ff", "side"]);

        assert_eq!(commits_since(repo.path(), Some(&from)).unwrap(), 1);
        assert_eq!(commits_since(repo.path(), None).unwrap(), 2);
    }

    #[test]
    fn commits_past_counts_the_commits_to_has_and_from_does_not() {
        let repo = repository();
        let first = head(repo.path()).unwrap().unwrap();
        run(
            repo.path(),
            &["commit", "--quiet", "--allow-empty", "-m", "2"],
        );
        run(
            repo.path(),
            &["commit", "--quiet", "--allow-empty", "-m", "3"],
        );

        let past = commits_past(repo.path(), &first, "main").unwrap();
        let back = commits_past(repo.path(), "main", &first).unwrap();

        assert_eq!((past, back), (2, 0));
    }

    #[test]
    fn uncommitted_fails_when_git_status_fails_in_a_repository() {
        let repo = repository();
        let inside = repo.path().join("deep");
        fs::create_dir_all(&inside).unwrap();
        // An index git can't read makes `git status` fail.
        fs::write(repo.path().join(".git/index"), "not an index").unwrap();

        let found = uncommitted(&inside);

        assert_matches!(error_of(&found), Some(Error::Git { args, .. }) if args[0] == "status");
    }

    #[test]
    fn uncommitted_is_false_outside_any_working_tree_in_a_bare_clone() {
        let clone = bare_clone();
        fs::write(clone.path().join("loose.txt"), "loose\n").unwrap();

        let found = uncommitted(clone.path()).unwrap();

        assert_eq!(found, Some(false));
    }

    #[test]
    fn uncommitted_leaves_out_a_file_gitignore_leaves_out() {
        let repo = repository();
        fs::write(repo.path().join(".gitignore"), "target/\n").unwrap();
        run(repo.path(), &["add", ".gitignore"]);
        run(repo.path(), &["commit", "--quiet", "--message", "ignore"]);
        fs::create_dir_all(repo.path().join("target")).unwrap();
        fs::write(repo.path().join("target/built"), "built\n").unwrap();

        let found = uncommitted(repo.path()).unwrap();

        assert_eq!(found, Some(false));
    }

    #[test]
    fn a_test_repository_is_at_the_path_git_gives_for_it() {
        let (checkout, clone) = (repository(), bare_clone());
        let main = clone.path().join("main");

        assert_eq!(root(checkout.path()).unwrap(), checkout.path());
        assert_eq!(root(&main).unwrap(), main);
    }

    #[test]
    fn locate_finds_the_top_and_the_folders_place_in_it() {
        let repo = repository();
        let inside = repo.path().join("deep/er");
        fs::create_dir_all(&inside).unwrap();

        let (top, prefix) = locate(&inside).unwrap();
        let (_, at_top) = locate(repo.path()).unwrap();

        assert_eq!(top, repo.path());
        assert_eq!(prefix, "deep/er/");
        assert_eq!(at_top, "");
    }

    #[test]
    fn prefix_in_gives_what_locate_does_however_the_folder_is_spelt() {
        let repo = repository();
        let inside = repo.path().join("crates").join("deep one");
        fs::create_dir_all(&inside).unwrap();
        // On Windows, git and the disk can spell these three ways: short, long, and `\\?\`.
        let top = root(repo.path()).unwrap();
        let resolved = inside.canonicalize().unwrap();

        for folder in [repo.path(), &inside, &resolved] {
            let by_git = locate(folder).unwrap().1;

            assert_eq!(prefix_on_disk(&top, folder), Some(by_git), "{folder:?}");
        }
        assert_eq!(prefix_in(&top, &inside), "crates/deep one/");
    }

    #[test]
    fn prefix_in_asks_git_when_the_paths_do_not_say() {
        let repo = repository();
        let inside = repo.path().join("crates");
        fs::create_dir_all(&inside).unwrap();
        let elsewhere = TempDir::new().unwrap();

        let within = prefix_in(elsewhere.path(), &inside);
        let gone = prefix_in(repo.path(), &repo.path().join("gone"));

        assert_eq!((within.as_str(), gone.as_str()), ("crates/", ""));
    }

    #[test]
    fn files_at_names_the_files_of_a_commit_and_none_of_its_folders() {
        let repo = repository();
        fs::create_dir_all(repo.path().join("deep/folder")).unwrap();
        fs::write(repo.path().join("deep/folder/file.txt"), "inner\n").unwrap();
        run(repo.path(), &["add", "."]);
        let commit = commit_file(repo.path(), "deep/kept.txt", "one\r\ntwo");
        let paths = ["deep/kept.txt", "deep/folder", "kept.txt", "gone.txt", "*"];
        let paths = paths.map(String::from);

        let files = files_at(&repo.path().join("deep"), &commit, &paths).unwrap();
        let unknown = files_at(repo.path(), &"1".repeat(40), &paths).unwrap();

        let files = files.unwrap();
        assert_eq!(
            files.keys().collect::<Vec<_>>(),
            ["deep/kept.txt", "kept.txt"]
        );
        let text = text_of(repo.path(), &files["deep/kept.txt"]).unwrap();
        assert_eq!(text.as_deref(), Some("one\r\ntwo"));
        assert_eq!(unknown, None);
    }

    #[test]
    fn files_at_joins_the_answers_for_more_paths_than_one_command_takes() {
        let repo = repository();
        let commit = commit_file(repo.path(), "last.txt", "last");
        let missing = (0..200).map(|at| format!("{at:0>200}"));
        let mut paths = vec!["kept.txt".to_string()];
        paths.extend(missing);
        paths.push("last.txt".to_string());

        let files = files_at(repo.path(), &commit, &paths).unwrap().unwrap();
        let unknown = files_at(repo.path(), &"1".repeat(40), &paths).unwrap();

        assert_eq!(files.keys().collect::<Vec<_>>(), ["kept.txt", "last.txt"]);
        assert_eq!(unknown, None);
    }

    #[test]
    fn files_at_gives_no_file_for_no_paths() {
        let repo = repository();

        let files = files_at(repo.path(), "HEAD", &[]).unwrap();

        assert_eq!(files, Some(BTreeMap::new()));
    }

    #[test]
    fn is_full_id_takes_a_whole_id_and_no_name_that_can_move() {
        let ids = ["a1".repeat(20), "0f".repeat(32)];
        let names = ["HEAD".to_string(), "a1b2c3d".to_string(), "x".repeat(40)];

        assert!(ids.iter().all(|id| is_full_id(id)));
        assert!(!names.iter().any(|name| is_full_id(name)));
    }

    #[test]
    fn locate_refuses_a_folder_outside_a_repository() {
        let folder = TempDir::new().unwrap();

        let result = locate(folder.path());

        assert_matches!(error_of(&result), Some(Error::NotARepository { .. }));
    }

    #[test]
    fn locate_and_root_say_the_top_folder_of_a_bare_clone_has_no_working_tree() {
        let clone = bare_clone();

        let located = locate(clone.path());
        let rooted = root(clone.path());

        assert_matches!(error_of(&located), Some(Error::NoWorkTree { .. }));
        assert_matches!(error_of(&rooted), Some(Error::NoWorkTree { .. }));
    }

    #[test]
    fn common_dir_is_the_same_for_two_worktrees_of_one_repository() {
        let clone = bare_clone();
        let fix = run_worktree(clone.path());
        let other = repository();
        let outside = TempDir::new().unwrap();

        let main = common_dir(&clone.path().join("main"));
        let second = common_dir(&fix.join("."));

        assert!(
            main.as_deref()
                .is_some_and(|common| common.ends_with(".bare")),
            "{main:?}"
        );
        assert_eq!(second, main);
        assert_ne!(common_dir(other.path()), main);
        assert_eq!(common_dir(&outside.path().join("gone")), None);
    }

    #[cfg(unix)]
    #[test]
    fn common_dir_resolves_a_link_in_the_path() {
        let clone = bare_clone();
        let links = TempDir::new().unwrap();
        let linked = links.path().join("clone");
        std::os::unix::fs::symlink(clone.path(), &linked).unwrap();

        let through_link = common_dir(&linked.join("main"));

        assert_eq!(through_link, common_dir(&clone.path().join("main")));
    }

    #[test]
    fn root_finds_the_top_of_the_working_tree_from_a_folder_inside_it() {
        let repo = repository();
        let inside = repo.path().join("deep/er");
        fs::create_dir_all(&inside).unwrap();

        let top = root(&inside).unwrap();

        assert_eq!(top, repo.path());
    }

    #[test]
    fn is_top_of_gives_the_answer_git_does_for_each_kind_of_folder() {
        let (clone, plain, outside) = (bare_clone(), repository(), TempDir::new().unwrap());
        let main = clone.path().join("main");
        let fix = run_worktree(&main);
        for made in [
            main.join("deep/er"),
            fix.join("sub"),
            plain.path().join("odd/.git"),
        ] {
            fs::create_dir_all(made).unwrap();
        }
        let mut folders = vec![
            clone.path().to_path_buf(),
            main.join("deep/er"),
            main.join("gone"),
            fix.join("sub"),
            fix.join("gone"),
            plain.path().join("odd"),
            plain.path().join("gone"),
            outside.path().to_path_buf(),
            outside.path().join("gone"),
        ];
        #[cfg(unix)]
        for (name, to) in [("top", &fix), ("inside", &fix.join("sub"))] {
            let link = outside.path().join(name);
            std::os::unix::fs::symlink(to, &link).unwrap();
            folders.push(link);
        }
        let tops = [main.as_path(), &fix, plain.path()].map(|top| root(top).unwrap());
        folders.extend(tops.clone());

        for top in &tops {
            for folder in &folders {
                let by_git = root(folder).is_ok_and(|found| found == *top);

                assert_eq!(is_top_of(top, folder), by_git, "{top:?} of {folder:?}");
            }
        }
    }

    #[test]
    fn root_refuses_a_folder_that_no_repository_holds() {
        let folder = TempDir::new().unwrap();

        let result = root(folder.path());

        assert_matches!(error_of(&result), Some(Error::NotARepository { .. }));
    }

    #[test]
    fn freeze_holds_uncommitted_and_untracked_files_and_leaves_the_index_alone() {
        let repo = repository();
        fs::write(repo.path().join("kept.txt"), "one\ntwo\nthree\n").unwrap();
        fs::write(repo.path().join("new.txt"), "fresh\n").unwrap();
        let before = head(repo.path()).unwrap().unwrap();

        let frozen = freeze(
            repo.path(),
            head(repo.path()).unwrap().as_deref(),
            &index_in(&repo),
            "a snapshot",
            &[],
        )
        .unwrap()
        .id;

        let files = run(repo.path(), &["ls-tree", "-r", "--name-only", &frozen]);
        assert_eq!(files, "kept.txt\nnew.txt\n");
        let kept = run(repo.path(), &["show", &format!("{frozen}:kept.txt")]);
        assert_eq!(kept, "one\ntwo\nthree\n");
        let parent = run(repo.path(), &["rev-parse", &format!("{frozen}^")]);
        assert_eq!(parent.trim(), before);
        assert_eq!(head(repo.path()).unwrap().unwrap(), before);
        let status = run(repo.path(), &["status", "--porcelain"]);
        assert_eq!(status, " M kept.txt\n?? new.txt\n");
        assert!(!index_in(&repo).exists());
    }

    #[test]
    fn tree_is_the_same_while_no_file_changes_and_leaves_the_index_alone() {
        let repo = repository();
        fs::write(repo.path().join("new.txt"), "fresh\n").unwrap();

        let first = tree(repo.path(), &index_in(&repo), &[]).unwrap().id;
        let second = tree(repo.path(), &index_in(&repo), &[]).unwrap().id;

        assert_eq!(first, second);
        let files = run(repo.path(), &["ls-tree", "-r", "--name-only", &first]);
        assert_eq!(files, "kept.txt\nnew.txt\n");
        let status = run(repo.path(), &["status", "--porcelain"]);
        assert_eq!(status, "?? new.txt\n");
        assert!(!index_in(&repo).exists());
    }

    #[test]
    fn tree_changes_when_a_file_does() {
        let repo = repository();
        let before = tree(repo.path(), &index_in(&repo), &[]).unwrap();
        fs::write(repo.path().join("kept.txt"), "one\ntwo\nthree\n").unwrap();

        let after = tree(repo.path(), &index_in(&repo), &[]).unwrap();

        assert_ne!(after, before);
    }

    #[test]
    fn quick_tree_is_the_tree_a_full_read_gives() {
        let repo = repository();
        let root = repo.path();
        let write = |name: &str, text: &str| fs::write(root.join(name), text).unwrap();
        let steps: [&dyn Fn(); 6] = [
            &|| {},
            &|| write("kept.txt", "edited\n"),
            &|| write("new.txt", "new\n"),
            &|| write(".env", "TOKEN=1\n"),
            &|| {
                run(root, &["add", "--all"]);
            },
            &|| write("kept.txt", "EDITED\n"),
        ];

        for (step, change) in steps.iter().enumerate() {
            change();
            let full = tree(root, &index_in(&repo), &[]).unwrap();
            assert_eq!(live(root), full.id, "{step}");
        }
    }

    #[test]
    fn quick_tree_stores_no_staged_secret_before_the_first_commit() {
        let folder = TempDir::new().unwrap();
        let root = folder.path();
        let secret = root.join(".env");
        run(root, &["init", "--quiet"]);
        fs::write(&secret, "TOKEN=1\n").unwrap();
        run(root, &["add", ".env"]);
        fs::write(&secret, "TOKEN=22\n").unwrap();

        let state = TempDir::new().unwrap();
        let quick = quick_tree(root, &state.path().join("compare"), &[]).unwrap();

        let id = git(root, &["hash-object", ".env"], None).unwrap();
        let stored = output(root, &["cat-file", "-e", id.trim()], Some(&quick.index)).unwrap();
        assert_eq!(quick.id, EMPTY_TREE);
        assert!(!stored.status.success());
    }

    #[test]
    fn quick_tree_reads_no_file_whose_time_is_the_same() {
        let repo = repository();
        let kept = repo.path().join("kept.txt");
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
        let set = || {
            let file = fs::File::options().write(true).open(&kept).unwrap();
            file.set_modified(old).unwrap();
        };
        set();
        run(repo.path(), &["config", "core.trustctime", "false"]);
        run(repo.path(), &["update-index", "--refresh"]);
        let before = live(repo.path());
        let text = fs::read_to_string(&kept).unwrap().to_uppercase();
        fs::write(&kept, text).unwrap();
        set();

        let quick = live(repo.path());

        // Git can't tell that the text changed, which shows that it used the copied index.
        assert_eq!(quick, before);
    }

    #[test]
    fn quick_tree_leaves_no_object_in_the_repository_and_no_folder_when_it_works_or_fails() {
        let repo = repository();
        let state = TempDir::new().unwrap();
        let parent = state.path().join("compare");
        let before = stored(repo.path());
        fs::write(repo.path().join("kept.txt"), "one\nthree\n").unwrap();
        fs::write(repo.path().join("new.txt"), "unlike any other\n").unwrap();

        let quick = quick_tree(repo.path(), &parent, &[]).unwrap();
        let index = Some(quick.index.as_path());
        let changed = changes_of(repo.path(), "HEAD", &quick.id, &[], index).unwrap();
        let paths = paths_changed(repo.path(), "HEAD", &quick.id, index).unwrap();
        drop(quick);
        run(repo.path(), &["config", "core.autocrlf", "true"]);
        run(repo.path(), &["config", "core.safecrlf", "true"]);
        let failed = quick_tree(repo.path(), &parent, &[]);

        assert_eq!(changed.len(), 2);
        assert_eq!(paths, ["kept.txt", "new.txt"].map(String::from).into());
        assert!(failed.is_err());
        assert_eq!(stored(repo.path()), before);
        assert_eq!(fs::read_dir(&parent).unwrap().count(), 0);
    }

    #[test]
    fn quick_tree_reads_a_worktree_that_borrows_objects_at_a_path_git_would_split() {
        let source = repository();
        let folder = TempDir::new().unwrap();
        // Windows takes neither a colon nor a double quote in a name.
        let name = if cfg!(windows) { "a; 'b" } else { "a:b; 'c\"d" };
        let clone = folder.path().join(name);
        let [from, to] = [source.path(), &clone].map(|path| path.to_str().unwrap());
        run(folder.path(), &["clone", "--quiet", "--shared", from, to]);
        let worktree = folder.path().join("linked; one");
        let at = worktree.to_str().unwrap();
        run(&clone, &["worktree", "add", "--quiet", "-b", "linked", at]);
        fs::write(worktree.join("new.txt"), "new\n").unwrap();
        let before = stored(&clone);

        let quick = live(&worktree);

        assert_eq!(stored(&clone), before);
        let full = tree(&worktree, &folder.path().join("index"), &[]).unwrap();
        assert_eq!(quick, full.id);
    }

    #[test]
    fn freeze_leaves_out_what_gitignore_names() {
        let repo = repository();
        fs::write(repo.path().join(".gitignore"), "secret.txt\n").unwrap();
        fs::write(repo.path().join("secret.txt"), "hidden\n").unwrap();

        let frozen = freeze(
            repo.path(),
            head(repo.path()).unwrap().as_deref(),
            &index_in(&repo),
            "a snapshot",
            &[],
        )
        .unwrap()
        .id;

        let files = run(repo.path(), &["ls-tree", "-r", "--name-only", &frozen]);
        assert_eq!(files, ".gitignore\nkept.txt\n");
    }

    #[test]
    fn freeze_works_in_a_repository_with_no_commit() {
        let folder = TempDir::new().unwrap();
        run(
            folder.path(),
            &["init", "--quiet", "--initial-branch", "main"],
        );
        fs::write(folder.path().join("first.txt"), "hello\n").unwrap();

        let frozen = freeze(
            folder.path(),
            head(folder.path()).unwrap().as_deref(),
            &index_in(&folder),
            "a snapshot",
            &[],
        )
        .unwrap()
        .id;

        let changed = changes(folder.path(), EMPTY_TREE, &frozen).unwrap();
        assert_eq!(changed.len(), 1);
        assert_eq!(changed[0].path, "first.txt");
        assert_eq!(changed[0].added, Some(1));
    }

    #[cfg(unix)]
    #[test]
    fn name_runs_no_reference_transaction_hook() {
        use std::os::unix::fs::PermissionsExt;
        let repo = repository();
        let hook = repo.path().join(".git/hooks/reference-transaction");
        fs::create_dir_all(hook.parent().unwrap()).unwrap();
        fs::write(&hook, "#!/bin/sh\nexit 1\n").unwrap();
        fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
        let commit = head(repo.path()).unwrap().unwrap();

        let named = name(repo.path(), "refs/heelr/sp1/work/round-1", &commit);

        assert!(named.is_ok(), "{named:?}");
        let held = run(repo.path(), &["rev-parse", "refs/heelr/sp1/work/round-1"]);
        assert_eq!(held.trim(), commit);
    }

    #[test]
    fn name_makes_a_ref_that_holds_the_commit() {
        let repo = repository();
        let frozen = freeze(
            repo.path(),
            head(repo.path()).unwrap().as_deref(),
            &index_in(&repo),
            "a snapshot",
            &[],
        )
        .unwrap()
        .id;

        name(repo.path(), "refs/heelr/sp1/repo/round-1", &frozen).unwrap();

        let named = run(repo.path(), &["rev-parse", "refs/heelr/sp1/repo/round-1"]);
        assert_eq!(named.trim(), frozen);
    }

    #[test]
    fn changes_counts_the_lines_of_each_file_between_two_commits() {
        let repo = repository();
        let before = head(repo.path()).unwrap().unwrap();
        fs::write(repo.path().join("kept.txt"), "one\nthree\nfour\n").unwrap();
        fs::write(repo.path().join("new.txt"), "fresh\n").unwrap();
        let frozen = freeze(
            repo.path(),
            head(repo.path()).unwrap().as_deref(),
            &index_in(&repo),
            "a snapshot",
            &[],
        )
        .unwrap()
        .id;

        let changed = changes(repo.path(), &before, &frozen).unwrap();

        assert_eq!(
            changed,
            [
                Change {
                    path: "kept.txt".to_string(),
                    old_path: None,
                    added: Some(2),
                    deleted: Some(1),
                },
                Change {
                    path: "new.txt".to_string(),
                    old_path: None,
                    added: Some(1),
                    deleted: Some(0),
                },
            ]
        );
    }

    #[test]
    fn batches_fills_each_run_up_to_the_limit_and_keeps_the_order() {
        // Each takes 5 of the 10, with its space and its quotes.
        let paths = ["aa", "bb", "cc", "dd", "e"];

        let found = batches(&paths, 10);

        assert_eq!(found, [&["aa", "bb"][..], &["cc", "dd"], &["e"]]);
    }

    #[test]
    fn batches_gives_no_run_for_no_paths() {
        let found = batches(&[], 10);

        // An empty run would have git count every file.
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn batches_gives_a_path_over_the_limit_a_run_of_its_own() {
        let long = "x".repeat(20);
        let paths = [long.as_str(), "a", &long, "b"];

        let found = batches(&paths, 10);

        assert_eq!(
            found,
            [&paths[..1], &paths[1..2], &paths[2..3], &paths[3..]]
        );
    }

    /// Commits a tree that holds `kept.txt` and the submodule `sub` at `commit`, and gives
    /// the new commit.
    fn with_submodule(repo: &TempDir, commit: &str) -> String {
        let entry = format!("160000,{commit},sub");
        run(
            repo.path(),
            &["update-index", "--add", "--cacheinfo", &entry],
        );
        run(repo.path(), &["commit", "--quiet", "--message", "sub"]);
        head(repo.path()).unwrap().unwrap()
    }

    #[test]
    fn patch_and_changes_list_a_changed_submodule_whatever_the_config_says() {
        let repo = repository();
        let first = with_submodule(&repo, &"1".repeat(40));
        let second = with_submodule(&repo, &"2".repeat(40));
        run(repo.path(), &["config", "diff.submodule", "log"]);

        let changed = changes(repo.path(), &first, &second).unwrap();
        let patch = patch(repo.path(), &first, &second).unwrap();

        assert_eq!(changed.len(), 1);
        assert_eq!(changed[0].path, "sub");
        let headings: Vec<&str> = patch
            .lines()
            .filter(|line| line.starts_with("diff --git "))
            .collect();
        assert_eq!(headings, ["diff --git a/sub b/sub"]);
    }

    #[test]
    fn patch_and_changes_read_a_file_as_stored_when_it_has_a_textconv_driver() {
        let repo = repository();
        let before = head(repo.path()).unwrap().unwrap();
        fs::write(repo.path().join(".gitattributes"), "kept.txt diff=hashed\n").unwrap();
        fs::write(repo.path().join("kept.txt"), "one\ntwo\nthree\n").unwrap();
        run(repo.path(), &["add", "."]);
        run(repo.path(), &["commit", "--quiet", "--message", "more"]);
        let after = head(repo.path()).unwrap().unwrap();
        // The driver prints one line for the file, whatever it holds.
        let driver = ["config", "diff.hashed.textconv", "git hash-object"];
        run(repo.path(), &driver);

        let changed = changes(repo.path(), &before, &after).unwrap();
        let patch = patch(repo.path(), &before, &after).unwrap();

        let kept = changed.iter().find(|change| change.path == "kept.txt");
        assert_eq!(kept.and_then(|change| change.added), Some(1));
        assert!(patch.contains("\n one\n two\n+three\n"), "{patch}");
    }

    #[test]
    fn lines_reads_a_file_and_refuses_a_folder() {
        let repo = repository();
        fs::create_dir(repo.path().join("src")).unwrap();
        fs::write(repo.path().join("src/a.txt"), "alpha\nbeta\n").unwrap();
        run(repo.path(), &["add", "."]);
        run(repo.path(), &["commit", "--quiet", "--message", "src"]);
        let commit = head(repo.path()).unwrap().unwrap();

        let file = lines(repo.path(), &commit, "src/a.txt").unwrap();
        let folder = lines(repo.path(), &commit, "src").unwrap();
        let missing = lines(repo.path(), &commit, "src/b.txt").unwrap();

        assert_eq!(file, Some(vec!["alpha".to_string(), "beta".to_string()]));
        assert_eq!(folder, None);
        assert_eq!(missing, None);
    }

    #[test]
    fn parse_changes_reads_a_rename_and_a_binary_file() {
        let printed = "1\t0\t\0old name.txt\0new name.txt\0-\t-\tlogo.png\0";

        let changed = parse_changes(printed);

        assert_eq!(
            changed,
            [
                Change {
                    path: "new name.txt".to_string(),
                    old_path: Some("old name.txt".to_string()),
                    added: Some(1),
                    deleted: Some(0),
                },
                Change {
                    path: "logo.png".to_string(),
                    old_path: None,
                    added: None,
                    deleted: None,
                },
            ]
        );
    }

    #[test]
    fn branch_point_is_the_commit_a_branch_started_from() {
        let repo = repository();
        let started = head(repo.path()).unwrap().unwrap();
        run(repo.path(), &["switch", "--quiet", "--create", "work"]);
        for text in ["a\n", "a\nb\n"] {
            fs::write(repo.path().join("work.txt"), text).unwrap();
            run(repo.path(), &["add", "work.txt"]);
            run(repo.path(), &["commit", "--quiet", "--message", "work"]);
        }

        let point = branch_point(repo.path(), head(repo.path()).unwrap().as_deref()).unwrap();

        assert_eq!(point, started);
        assert_ne!(head(repo.path()).unwrap().unwrap(), started);
    }

    #[test]
    fn branch_point_is_head_for_a_branch_whose_oldest_commit_has_no_parent() {
        let repo = repository();
        run(repo.path(), &["checkout", "--quiet", "--orphan", "alone"]);
        commit_file(repo.path(), "one.txt", "one");
        let head = commit_file(repo.path(), "two.txt", "two");

        let point = branch_point(repo.path(), Some(&head)).unwrap();

        assert_eq!(point, head);
    }

    #[test]
    fn branch_point_is_head_for_a_branch_with_no_commit_of_its_own() {
        let repo = repository();
        let only = head(repo.path()).unwrap().unwrap();
        run(repo.path(), &["switch", "--quiet", "--create", "work"]);

        let point = branch_point(repo.path(), head(repo.path()).unwrap().as_deref()).unwrap();

        assert_eq!(point, only);
    }

    #[test]
    fn branch_point_is_the_empty_tree_before_the_first_commit() {
        let folder = TempDir::new().unwrap();
        run(
            folder.path(),
            &["init", "--quiet", "--initial-branch", "main"],
        );

        let point = branch_point(folder.path(), head(folder.path()).unwrap().as_deref()).unwrap();

        assert_eq!(point, EMPTY_TREE);
    }

    /// What `git diff --numstat -z` prints for `changes`: a renamed file's two paths each
    /// end with a NUL, after an empty path field.
    fn numstat(changes: &[Change]) -> String {
        let count = |lines: Option<u32>| lines.map_or("-".to_string(), |n| n.to_string());
        changes
            .iter()
            .map(|change| {
                let (added, deleted) = (count(change.added), count(change.deleted));
                match &change.old_path {
                    Some(old) => format!("{added}\t{deleted}\t\0{old}\0{}\0", change.path),
                    None => format!("{added}\t{deleted}\t{}\0", change.path),
                }
            })
            .collect()
    }

    fn a_change() -> impl proptest::strategy::Strategy<Value = Change> {
        use proptest::prelude::*;

        // A path holds any character but NUL, and git prints none empty.
        let path = "[^\\x00]{1,20}";
        (
            path,
            proptest::option::of(path),
            proptest::option::of((0..10_000_u32, 0..10_000_u32)),
        )
            .prop_map(|(path, old_path, lines)| Change {
                path,
                old_path,
                added: lines.map(|(added, _)| added),
                deleted: lines.map(|(_, deleted)| deleted),
            })
    }

    proptest::proptest! {
        #[test]
        fn parse_changes_reads_back_what_numstat_prints(
            changes in proptest::collection::vec(a_change(), 0..8),
        ) {
            let read = parse_changes(&numstat(&changes));

            proptest::prop_assert_eq!(read, changes);
        }
    }
}
