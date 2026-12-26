//! Starts Reavr's clone from one the engineer has, so only what's missing is downloaded. It takes
//! the objects alone: no ref, hook, or setting. `docs/pull-requests.md`, "Starting from a clone
//! of yours".

use std::fs;
use std::path::Path;

use super::pull::make;
use super::{commit, common_dir, git, is_success, name, no_hooks};
use crate::error::Error;
use crate::state::move_folder;

/// Replaces the empty repository at `to` with one that has the objects of `source`'s, and
/// `reference` at the first of `tips` it holds. `false` when it lacks each tip, or any object.
///
/// # Errors
///
/// Returns [`Error::State`] when a folder can't be made or moved, [`Error::Git`] when git fails,
/// and [`Error::GitNotStarted`] when git can't start. It leaves no half-made repository at `to` then.
pub fn start(source: &Path, tips: &[&str], to: &Path, reference: &str) -> anyhow::Result<bool> {
    let Some(common) = common_dir(source) else {
        return Ok(false);
    };
    if !stands_alone(source, &common)? {
        return Ok(false);
    }
    let mut held = None;
    for tip in tips {
        held = commit(source, tip)?;
        if held.is_some() {
            break;
        }
    }
    let Some(tip) = held else {
        return Ok(false);
    };
    // It's built beside `to` and then moved, so a command that's stopped leaves no half there.
    let partial = to.with_extension("partial");
    remove(&partial)?;
    let built = partial.join("clone");
    let made = fill(&common, &partial, &built, &tip, reference)
        .and_then(|()| Ok(remove(to)?))
        .and_then(|()| Ok(move_folder(&built, to).map_err(|source| failed(to, source))?));
    let removed = remove(&partial);
    made?;
    removed?;
    Ok(true)
}

/// Whether the repository `source` is in, whose git folder is `common`, holds all its history
/// itself: it isn't shallow or partial, and borrows no object from another repository.
fn stands_alone(source: &Path, common: &Path) -> anyhow::Result<bool> {
    let borrowed = common.join("objects").join("info").join("alternates");
    let shallow = git(source, &["rev-parse", "--is-shallow-repository"], None)?;
    let promised = r"^(extensions\.partialclone|remote\..*\.promisor)$";
    let is_partial = is_success(source, &["config", "--get-regexp", promised])?;
    Ok(!borrowed.exists() && shallow.trim() == "false" && !is_partial)
}

fn fill(
    common: &Path,
    partial: &Path,
    built: &Path,
    tip: &str,
    reference: &str,
) -> anyhow::Result<()> {
    make(built)?;
    let common = common.to_string_lossy();
    // With `--local`, git would fail where the two are on different disks. A path alone links
    // the files too, and copies them there.
    let clone = [
        "-c",
        &no_hooks(partial),
        "clone",
        "--quiet",
        "--bare",
        "--template=",
        "--",
        &common,
        "lent",
    ];
    git(partial, &clone, None)?;
    let objects = built.join(".git").join("objects");
    remove(&objects)?;
    move_folder(&partial.join("lent").join("objects"), &objects)
        .map_err(|source| failed(&objects, source))?;
    name(built, reference, tip)
}

fn remove(folder: &Path) -> Result<(), Error> {
    if !folder.exists() {
        return Ok(());
    }
    fs::remove_dir_all(folder).map_err(|source| failed(folder, source))
}

fn failed(path: &Path, source: std::io::Error) -> Error {
    Error::State {
        path: path.to_path_buf(),
        source,
    }
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::super::fixture::{commit_file, repository, run};
    use super::*;

    const LENT: &str = "refs/heelr/reavr/lent";

    /// Starts a clone in `folder` from `source`, whose `main` is the tip.
    fn started(source: &Path, folder: &TempDir) -> bool {
        start(source, &["main"], &folder.path().join("clone"), LENT).unwrap()
    }

    #[test]
    fn start_takes_no_ref_hook_or_setting_and_stands_alone() {
        let (source, folder) = (repository(), TempDir::new().unwrap());
        let main = super::super::head(source.path()).unwrap().unwrap();
        run(source.path(), &["config", "core.pager", "theirs"]);
        fs::create_dir_all(source.path().join(".git/hooks")).unwrap();
        fs::write(source.path().join(".git/hooks/post-checkout"), "x").unwrap();
        run(source.path(), &["checkout", "--quiet", "-b", "unpushed"]);
        commit_file(source.path(), "mine.txt", "mine\n");
        run(source.path(), &["tag", "mine"]);
        let clone = folder.path().join("clone");

        let is_started = started(source.path(), &folder);
        drop(source);

        assert!(is_started);
        let refs = run(
            &clone,
            &["for-each-ref", "--format=%(refname) %(objectname)"],
        );
        assert_eq!(refs, format!("{LENT} {main}\n"));
        run(&clone, &["fsck", "--full", "--strict"]);
        assert_eq!(
            run(&clone, &["show", &format!("{LENT}:kept.txt")]),
            "one\ntwo\n"
        );
        assert!(!clone.join(".git").join("hooks").exists());
        let settings = run(&clone, &["config", "--local", "--list"]);
        assert!(
            !settings.contains("theirs") && !settings.contains("remote."),
            "{settings}"
        );
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn start_links_the_files_on_one_disk() {
        use std::os::unix::fs::MetadataExt as _;
        let source = repository();
        run(source.path(), &["repack", "--quiet", "-a", "-d"]);
        // The clone is made beside the source, so both are on one disk.
        let clone = source.path().join("clone");

        assert!(start(source.path(), &["main"], &clone, LENT).unwrap());

        let packs = fs::read_dir(clone.join(".git/objects/pack")).unwrap();
        let links: Vec<u64> = packs
            .map(|it| it.unwrap().metadata().unwrap().nlink())
            .collect();
        assert!(
            !links.is_empty() && links.iter().all(|links| *links == 2),
            "{links:?}"
        );
    }

    #[test]
    fn start_passes_over_a_source_that_lacks_part_of_its_history() {
        let (source, folder) = (repository(), TempDir::new().unwrap());
        commit_file(source.path(), "later.txt", "later\n");
        let from = source.path().to_str().unwrap();
        let clone = |name: &str, args: &[&str]| {
            let to = folder.path().join(name);
            let all = [&["clone", "--quiet"], args, &[from, to.to_str().unwrap()]].concat();
            run(folder.path(), &all);
            to
        };
        let borrows = clone("borrows", &["--shared"]);
        let shallow = clone("shallow", &["--no-local", "--depth", "1"]);
        run(source.path(), &["config", "uploadpack.allowFilter", "true"]);
        let partial = clone("partial", &["--no-local", "--filter=blob:none"]);

        for lacking in [&borrows, &shallow, &partial] {
            assert!(!started(lacking, &folder), "{}", lacking.display());
        }
        let none = start(source.path(), &["gone"], &folder.path().join("clone"), LENT);
        assert!(!none.unwrap());
        assert!(!folder.path().join("clone").exists());
    }

    #[test]
    fn start_takes_the_first_tip_the_source_holds() {
        let (source, folder) = (repository(), TempDir::new().unwrap());
        let main = super::super::head(source.path()).unwrap();
        run(source.path(), &["checkout", "--quiet", "-b", "later"]);
        commit_file(source.path(), "later.txt", "later\n");
        let clone = folder.path().join("clone");

        let is_started = start(source.path(), &["gone", "main", "later"], &clone, LENT);

        assert!(is_started.unwrap());
        assert_eq!(commit(&clone, LENT).unwrap(), main);
    }

    #[test]
    fn start_leaves_nothing_when_it_fails_part_way() {
        let (source, folder) = (repository(), TempDir::new().unwrap());
        let clone = folder.path().join("clone");
        // Git refuses the name, once the objects are in place.
        let failed = start(source.path(), &["main"], &clone, "refs/bad..name");
        let left = fs::read_dir(folder.path()).unwrap().count();
        // What a command that was killed left there.
        let killed = folder.path().join("clone.partial").join("lent");
        fs::create_dir_all(&killed).unwrap();
        fs::write(killed.join("HEAD"), "x").unwrap();
        let is_started = started(source.path(), &folder);

        assert!(failed.is_err());
        assert_eq!(left, 0);
        assert!(is_started);
    }
}
