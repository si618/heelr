//! The space's watcher: starting it beside the drover, and starting it again when it has
//! ended while the drover or any of its herd lives.

use std::fmt;
use std::fs::File;
use std::io;
use std::path::Path;

use serde::Serialize;

use super::Extras;
use crate::error::Error;
use crate::hc::{
    DEMO_LABEL, Detail, Hc, Program, ROLE_LABEL, Role, WATCHED_LABEL, is_name_taken,
    live_terminals, space_of,
};
use crate::stamp::{self, Stamp};
use crate::state::{Space, lock_file, write_whole};
use crate::watch::build;

/// The name of the watcher's terminal for the space with the id `space`: `w` and the id's
/// last 31 characters. `hc` takes 1 to 32 of `a-z`, `0-9`, `-`, `_`, and `.` for a name, and
/// a space's id is 34 characters, so its start is cut, which is the same in every id.
pub(crate) fn watcher_name(space: &str) -> String {
    let chars: Vec<char> = space.chars().collect();
    let last = chars.iter().skip(chars.len().saturating_sub(31));
    std::iter::once('w')
        .chain(last.map(|c| match c.to_ascii_lowercase() {
            c @ ('a'..='z' | '0'..='9' | '-' | '_' | '.') => c,
            _ => '-',
        }))
        .collect()
}

/// A watcher that [`start_watcher`] found or started.
pub(super) struct Watcher {
    pub address: String,
    /// False when another call started the space's watcher first, and `hc` refused this one.
    pub started: bool,
}

/// Starts `heelr watch` for the space in a terminal of its own. The terminal is named for
/// the space, so `hc` starts one when two calls start it at once, and the call it refuses
/// finds the one the other started.
pub(super) fn start_watcher(
    hc: &impl Hc,
    space: &str,
    heelr: &Path,
    debug: bool,
    extras: &Extras<'_>,
) -> anyhow::Result<Watcher> {
    let mut argv = vec![
        heelr.to_string_lossy().into_owned(),
        "watch".to_string(),
        "--space".to_string(),
        space.to_string(),
    ];
    if debug {
        argv.push("--debug".to_string());
    }
    let name = watcher_name(space);
    let started = hc.run_program(&Program {
        argv,
        // No `herdr.space`: the app would give the watcher a tab.
        labels: [
            (WATCHED_LABEL.to_string(), space.to_string()),
            (ROLE_LABEL.to_string(), Role::Watch.into()),
        ]
        .into_iter()
        .chain(extras.labels.iter().cloned())
        .collect(),
        name: Some(name.clone()),
        cwd: extras.cwd.clone(),
    });
    match started {
        Ok(started) => Ok(Watcher {
            address: started.address,
            started: true,
        }),
        // `hc` takes a name in place of an address.
        Err(error) if is_name_taken(&error) => Ok(Watcher {
            address: hc.terminal(&name)?.address,
            started: false,
        }),
        Err(error) => Err(error.into()),
    }
}

/// What a command did about a space whose drover or herd is live and whose watcher isn't.
/// The CLI owns the wording, so a panel shows `line` as it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Revived {
    /// The terminal of the watcher it started. `None` when the start failed, and `line`
    /// says why.
    pub address: Option<String>,
    pub line: String,
}

/// How long a live watcher can go without recording that it works before a command takes
/// it as stuck, in milliseconds. A working watcher records it after each call to `hc`, which
/// it ends after 30 seconds, or 75 for a template's start, and at each event, and `hc events`
/// sends a heartbeat every 15 seconds. Between calls, a silent stream ends after 45 seconds
/// and a wait to follow the space again is at most 30, so the longest a working watcher goes
/// without a record is about 75 seconds, unless one of its `git` calls takes longer.
pub const STUCK_MS: u64 = 90_000;

/// What a space with a live drover or herd needs from a command.
enum Need {
    /// It has no live watcher.
    Start,
    /// Each of its live watchers, by address, has recorded no heartbeat for [`STUCK_MS`].
    Replace(Vec<String>),
}

/// What `space` needs at `at`. `None` when it has no live drover and no herd, or it has a
/// watcher that isn't stuck. A reflector alone needs none, because it makes no news. A herd whose drover is lost still makes
/// news, which waits for the next drover.
fn need(hc: &impl Hc, space: &str, folder: &Space, at: u64) -> anyhow::Result<Option<Need>> {
    Ok(need_of(&live_terminals(hc, space)?, folder, at))
}

/// [`need`], for a space whose live terminals are `terminals`.
fn need_of(terminals: &[Detail], folder: &Space, at: u64) -> Option<Need> {
    let followed = terminals.iter().any(|detail| {
        Role::of(&detail.labels).is_some_and(|role| role == Role::Drover || role.is_herd())
    });
    if !followed {
        return None;
    }
    let watchers: Vec<&Detail> = terminals
        .iter()
        .filter(|detail| detail.has_role(&Role::Watch))
        .collect();
    if watchers.is_empty() {
        return Some(Need::Start);
    }
    let beat = last_heartbeat(folder);
    if watchers.iter().all(|watcher| stuck(watcher, beat, at)) {
        let addresses = watchers.iter().map(|watcher| watcher.address.clone());
        return Some(Need::Replace(addresses.collect()));
    }
    None
}

/// When the space's watcher last recorded a heartbeat. `None` when none has.
fn last_heartbeat(folder: &Space) -> Option<u64> {
    std::fs::read_to_string(folder.watcher_heartbeat())
        .ok()?
        .trim()
        .parse()
        .ok()
}

/// Whether `watcher` has gone [`STUCK_MS`] without a heartbeat at `at`, where `beat` is the
/// last one any watcher of the space recorded. A watcher that has just started has none of
/// its own yet, so the time counts from its start, and an `hc` that doesn't say when it
/// started the watcher leaves it taken as working.
fn stuck(watcher: &Detail, beat: Option<u64>, at: u64) -> bool {
    let Some(started) = watcher.created_ms else {
        return false;
    };
    let since = beat.map_or(started, |beat| beat.max(started));
    at.saturating_sub(since) > STUCK_MS
}

/// Starts a watcher for `space`, or for the space this runs in, when the space has a live
/// drover or one of its herd, and no live watcher, and returns what it did. When each live
/// watcher has gone [`STUCK_MS`] without a heartbeat at `at`, it ends them through `hc` and
/// starts another.
/// `None` when the space needs neither, when `heelr down` ended the last watcher, or when
/// this runs in no space. `heelr` is the program the watcher runs. A start that fails is
/// returned with the reason, and the next command that calls this tries again. A build with no
/// stamp starts none, and ends none, when the space's last watcher had one.
pub fn revive(
    hc: &impl Hc,
    root: &Path,
    space: Option<&str>,
    heelr: &Path,
    at: u64,
) -> Option<Revived> {
    let space = space_of(hc, space).ok()?;
    match live_terminals(hc, &space) {
        Ok(terminals) => revive_from(hc, root, &space, &terminals, heelr, at).revived,
        Err(error) => Some(not_checked(&error)),
    }
}

/// What [`revive_from`] did.
pub struct Revival {
    pub revived: Option<Revived>,
    /// Whether it may have started or ended a terminal, so a listing from before it can be
    /// out of date.
    pub changed: bool,
}

/// [`revive`] for the space with the id `space`, whose live terminals are `terminals`. It
/// asks `hc` again only when they show the space needs a watcher, because another command
/// can have started one since.
pub fn revive_from(
    hc: &impl Hc,
    root: &Path,
    space: &str,
    terminals: &[Detail],
    heelr: &Path,
    at: u64,
) -> Revival {
    let own = stamp::own();
    revive_as(own.as_ref(), hc, root, space, terminals, heelr, at)
}

/// [`revive_from`], for a `heelr` whose stamp is `own`.
fn revive_as(
    own: Option<&Stamp>,
    hc: &impl Hc,
    root: &Path,
    space: &str,
    terminals: &[Detail],
    heelr: &Path,
    at: u64,
) -> Revival {
    let mut replacing = false;
    let mut checked = false;
    let started = (|| {
        let folder = Space::new(root, space)?;
        // Most calls find the watcher working, and take no lock.
        if need_of(terminals, &folder, at).is_none() {
            return Ok(None);
        }
        checked = true;
        // Held until the watcher has started, so `heelr down` can't end the watchers it
        // finds between this check and the start, and leave this one running.
        let _lock = lock(&folder)?;
        if folder.watcher_down().exists() {
            return Ok(None);
        }
        // Asked again, because another command can have started or replaced it meanwhile.
        let Some(need) = need(hc, space, &folder, at)? else {
            return Ok(None);
        };
        replacing = matches!(need, Need::Replace(_));
        if own.is_none()
            && let Some(last) = build::last(&folder)?
        {
            return Err(Error::Unstamped { last }.into());
        }
        if let Need::Replace(stuck) = need {
            // `hc kill` returns once the program has ended, which frees the name the
            // new watcher takes.
            for address in &stuck {
                hc.kill(address)?;
            }
        }
        // The command that got here can run in a worker's worktree, which the engineer
        // removes later, and a live process's folder can't be removed on Windows. So the
        // watcher starts in the space's own folder, which outlives it.
        let dir = folder.dir().to_path_buf();
        // A demo's watcher carries the demo's label, so `heelr demo end` ends it.
        let extras = Extras {
            labels: folder
                .demo()
                .map(|demo| (DEMO_LABEL.to_string(), demo.label()))
                .into_iter()
                .collect(),
            cwd: Some(dir),
            ..Extras::default()
        };
        let debug = folder.watcher_debug().exists();
        start_watcher(hc, space, heelr, debug, &extras).map(Some)
    })();
    Revival {
        revived: revived(started, checked, replacing),
        // Another command can have started the watcher in the time the check took.
        changed: checked,
    }
}

/// What a command says when it couldn't check the space's watcher, because of `error`.
fn not_checked(error: &impl fmt::Display) -> Revived {
    Revived {
        address: None,
        line: format!("couldn't check the space's watcher: {error:#}"),
    }
}

/// What [`revive_from`] says it did, when `started` is what its start gave, `checked` says
/// it found the space needs a watcher, and `replacing` that each live one is stuck, whether or
/// not it was ended.
fn revived(
    started: anyhow::Result<Option<Watcher>>,
    checked: bool,
    replacing: bool,
) -> Option<Revived> {
    let stopped = "the space's watcher stopped answering";
    match started {
        // Another command started it first, and says so itself.
        Ok(None | Some(Watcher { started: false, .. })) => None,
        Ok(Some(Watcher { address, .. })) => Some(Revived {
            line: if replacing {
                format!("{stopped}, so heelr started another in terminal {address}")
            } else {
                format!("started the space's watcher in terminal {address}")
            },
            address: Some(address),
        }),
        Err(error) if !checked => Some(not_checked(&error)),
        Err(error) => Some(Revived {
            address: None,
            line: if replacing {
                format!("{stopped}, and heelr couldn't start another: {error:#}")
            } else {
                format!("couldn't start the space's watcher: {error:#}")
            },
        }),
    }
}

/// Locks `space`'s watcher until the returned file is dropped, and waits while another
/// command holds it. It creates the space's folder when it has none.
pub(crate) fn lock(space: &Space) -> anyhow::Result<File> {
    Ok(lock_file(&space.watcher_lock())?)
}

/// Records that the engineer ended `space`'s watcher, so no command starts it on its own.
pub(crate) fn hold(space: &Space, at: u64) -> anyhow::Result<()> {
    Ok(write_whole(&space.watcher_down(), &at.to_string())?)
}

/// Records whether `heelr up` started the space's watcher with `--debug`, so a command that
/// starts it again does the same.
pub(super) fn remember_debug(space: &Space, debug: bool) -> anyhow::Result<()> {
    if debug {
        return Ok(write_whole(&space.watcher_debug(), "")?);
    }
    let path = space.watcher_debug();
    match std::fs::remove_file(&path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(Error::State {
            path,
            source: error,
        }
        .into()),
        _ => Ok(()),
    }
}

/// Removes what [`hold`] recorded, so a watcher that ends is started again.
pub(crate) fn release(space: &Space) -> anyhow::Result<()> {
    let path = space.watcher_down();
    match std::fs::remove_file(&path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(Error::State {
            path,
            source: error,
        }
        .into()),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hc::fake::{FakeHc, terminal};
    use crate::hc::{DEMO_SPACE, Detail, SPACE_LABEL};

    /// Space `sp1` with a live drover and no watcher.
    fn without_watcher() -> FakeHc {
        FakeHc {
            terminals: vec![terminal(
                "t1",
                &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, "drover")],
            )],
            ..FakeHc::default()
        }
    }

    #[test]
    fn revive_starts_a_watcher_beside_a_live_drover() {
        let state = tempfile::tempdir().unwrap();
        let hc = without_watcher();

        let revived = revive(&hc, state.path(), Some("sp1"), Path::new("/bin/heelr"), 0);

        assert_eq!(
            revived,
            Some(Revived {
                address: Some("t98".to_string()),
                line: "started the space's watcher in terminal t98".to_string(),
            })
        );
        let programs = hc.programs.borrow();
        assert_eq!(programs.len(), 1);
        assert_eq!(
            programs[0].argv,
            ["/bin/heelr", "watch", "--space", "sp1"].map(String::from)
        );
        assert_eq!(
            programs[0].labels,
            [
                (WATCHED_LABEL.to_string(), "sp1".to_string()),
                (ROLE_LABEL.to_string(), "watch".to_string()),
            ]
        );
    }

    #[test]
    fn revive_starts_the_watcher_in_the_spaces_own_folder() {
        let state = tempfile::tempdir().unwrap();
        let hc = without_watcher();

        revive(&hc, state.path(), Some("sp1"), Path::new("/bin/heelr"), 0);

        let folder = Space::new(state.path(), "sp1").unwrap();
        assert_eq!(hc.programs.borrow()[0].cwd.as_deref(), Some(folder.dir()));
        assert!(folder.dir().is_dir());
    }

    #[test]
    fn revive_holds_the_lock_while_it_checks_again_and_starts_the_watcher() {
        let state = tempfile::tempdir().unwrap();
        let folder = Space::new(state.path(), "sp1").unwrap();
        let hc = FakeHc {
            lock_file: Some(folder.watcher_lock()),
            ..without_watcher()
        };

        revive(&hc, state.path(), Some("sp1"), Path::new("/bin/heelr"), 0);

        // The first listing, before the lock, finds that the space needs a watcher.
        assert_eq!(
            *hc.watched.borrow(),
            [("ls", false), ("ls", true), ("run", true)]
        );
    }

    #[test]
    fn revive_starts_nothing_for_a_reflector_alone() {
        let state = tempfile::tempdir().unwrap();
        let hc = FakeHc {
            terminals: vec![terminal(
                "t1",
                &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, "reflector")],
            )],
            ..FakeHc::default()
        };

        let revived = revive(&hc, state.path(), Some("sp1"), Path::new("/bin/heelr"), 0);

        assert_eq!(revived, None);
        assert!(hc.programs.borrow().is_empty());
    }

    #[test]
    fn revive_starts_nothing_in_a_space_with_a_live_watcher() {
        let state = tempfile::tempdir().unwrap();
        let mut hc = without_watcher();
        hc.terminals.push(terminal(
            "t2",
            &[(WATCHED_LABEL, "sp1"), (ROLE_LABEL, "watch")],
        ));

        let revived = revive(&hc, state.path(), Some("sp1"), Path::new("/bin/heelr"), 0);

        assert_eq!(revived, None);
        assert!(hc.programs.borrow().is_empty());
    }

    #[test]
    fn revive_starts_a_watcher_beside_a_live_worker_when_the_space_has_no_drover() {
        let state = tempfile::tempdir().unwrap();
        let hc = FakeHc {
            terminals: vec![terminal(
                "t3",
                &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, "worker")],
            )],
            ..FakeHc::default()
        };

        let revived = revive(&hc, state.path(), Some("sp1"), Path::new("/bin/heelr"), 0);

        assert_eq!(
            revived.and_then(|revived| revived.address),
            Some("t98".to_string())
        );
        assert_eq!(hc.programs.borrow().len(), 1);
    }

    #[test]
    fn revive_takes_a_kept_drover_that_herdr_core_recovers_as_live() {
        let state = tempfile::tempdir().unwrap();
        let drover = terminal("t1", &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, "drover")]);
        let hc = FakeHc {
            terminals: vec![crate::hc::fake::recovering(drover, "stopped_by_restart")],
            ..FakeHc::default()
        };

        let revived = revive(&hc, state.path(), Some("sp1"), Path::new("/bin/heelr"), 0);

        assert_eq!(
            revived.and_then(|revived| revived.address),
            Some("t98".to_string())
        );
    }

    #[test]
    fn revive_starts_nothing_in_a_space_whose_only_heelr_terminal_is_a_watcher() {
        let state = tempfile::tempdir().unwrap();
        // A watcher that's stuck, which a space with a herd would replace.
        let watcher = Detail {
            created_ms: Some(0),
            ..terminal("t2", &[(WATCHED_LABEL, "sp1"), (ROLE_LABEL, "watch")])
        };
        let hc = FakeHc {
            terminals: vec![terminal("t1", &[(SPACE_LABEL, "sp1")]), watcher],
            ..FakeHc::default()
        };

        let revived = revive(
            &hc,
            state.path(),
            Some("sp1"),
            Path::new("/bin/heelr"),
            9_999_999,
        );

        assert_eq!(revived, None);
        assert!(hc.killed.borrow().is_empty());
        assert!(hc.programs.borrow().is_empty());
    }

    #[test]
    fn revive_starts_nothing_in_a_space_without_a_heelr_terminal() {
        let state = tempfile::tempdir().unwrap();
        let hc = FakeHc {
            terminals: vec![terminal("t1", &[(SPACE_LABEL, "sp1")])],
            ..FakeHc::default()
        };

        let revived = revive(&hc, state.path(), Some("sp1"), Path::new("/bin/heelr"), 0);

        assert_eq!(revived, None);
        assert!(hc.programs.borrow().is_empty());
    }

    #[test]
    fn revive_starts_nothing_after_heelr_down_until_released() {
        let state = tempfile::tempdir().unwrap();
        let space = Space::new(state.path(), "sp1").unwrap();
        let hc = without_watcher();
        hold(&space, 5).unwrap();

        let held = revive(&hc, state.path(), Some("sp1"), Path::new("/bin/heelr"), 0);
        release(&space).unwrap();
        let released = revive(&hc, state.path(), Some("sp1"), Path::new("/bin/heelr"), 0);

        assert_eq!(held, None);
        assert_eq!(
            released.and_then(|revived| revived.address),
            Some("t98".to_string())
        );
    }

    #[test]
    fn revive_gives_a_demos_watcher_the_demos_label() {
        let state = tempfile::tempdir().unwrap();
        let own = Space::own(state.path(), DEMO_SPACE).unwrap();
        let demo = crate::state::Demo {
            space: DEMO_SPACE.to_string(),
            folder: state.path().join("demo"),
            at: 42,
            fake: true,
        };
        write_whole(&own.demo_pointer(), &serde_json::to_string(&demo).unwrap()).unwrap();
        let hc = FakeHc {
            terminals: vec![terminal(
                "t1",
                &[(SPACE_LABEL, DEMO_SPACE), (ROLE_LABEL, "drover")],
            )],
            ..FakeHc::default()
        };

        revive(
            &hc,
            state.path(),
            Some(DEMO_SPACE),
            Path::new("/bin/heelr"),
            0,
        );

        assert!(
            hc.programs.borrow()[0]
                .labels
                .contains(&(DEMO_LABEL.to_string(), "42".to_string())),
            "{:?}",
            hc.programs.borrow()
        );
    }

    #[test]
    fn revive_reports_a_start_that_failed() {
        let state = tempfile::tempdir().unwrap();
        let hc = FakeHc {
            refuse_run: std::cell::Cell::new(true),
            ..without_watcher()
        };

        let revived = revive(&hc, state.path(), Some("sp1"), Path::new("/bin/heelr"), 0).unwrap();

        assert_eq!(revived.address, None);
        assert_eq!(
            revived.line,
            "couldn't start the space's watcher: `hc run` failed: the core stopped"
        );
    }

    /// What a `heelr` with the stamp `own` does about space `sp1` under `root`, long after
    /// anything in it started, when the space's last watcher recorded `last`.
    fn revived_by(own: Option<&str>, last: &str, hc: &FakeHc, root: &Path) -> Option<Revived> {
        let folder = Space::new(root, "sp1").unwrap();
        write_whole(&folder.watcher_build(), last).unwrap();
        let own = own.map(|own| Stamp::parse(own).unwrap());
        let terminals = live_terminals(hc, "sp1").unwrap();
        let heelr = Path::new("/bin/heelr");
        revive_as(own.as_ref(), hc, root, "sp1", &terminals, heelr, 9_999_999).revived
    }

    #[test]
    fn revive_from_a_build_without_a_stamp_says_an_installed_heelr_starts_the_watcher() {
        let state = tempfile::tempdir().unwrap();

        let revived = revived_by(None, "d5ce815-dirty", &without_watcher(), state.path()).unwrap();

        assert_eq!(revived.address, None);
        assert_eq!(
            revived.line,
            "couldn't start the space's watcher: the last one ran an installed heelr (d5ce815, dirty), and this heelr isn't an installed build. Run `heelr status` with the installed heelr to start it"
        );
    }

    #[test]
    fn revive_starts_and_ends_a_watcher_unless_only_the_last_one_was_an_installed_build() {
        for (own, last, revives) in [
            (None, build::NO_STAMP, true),
            (None, "d5ce815", false),
            (Some("abcdef0"), "d5ce815", true),
            (Some("abcdef0"), build::NO_STAMP, true),
        ] {
            let state = tempfile::tempdir().unwrap();
            let missing = without_watcher();
            let stuck = stuck_with_a_watcher(state.path(), Some(0));

            revived_by(own, last, &missing, state.path());
            revived_by(own, last, &stuck, state.path());

            let started = [&missing, &stuck].map(|hc| hc.programs.borrow().len());
            let ended = stuck.killed.borrow().len();
            let each = usize::from(revives);
            assert_eq!((started, ended), ([each; 2], each), "{own:?}, {last}");
        }
    }

    /// When the space's watcher in `stuck_with_a_watcher` started.
    const STARTED: u64 = 1_000;

    /// Space `sp1`, under `root`, with a live drover, and a watcher in `t2` that started at
    /// [`STARTED`] and last recorded a heartbeat at `beat`.
    fn stuck_with_a_watcher(root: &Path, beat: Option<u64>) -> FakeHc {
        let mut hc = without_watcher();
        let mut watcher = terminal("t2", &[(WATCHED_LABEL, "sp1"), (ROLE_LABEL, "watch")]);
        watcher.created_ms = Some(STARTED);
        hc.terminals.push(watcher);
        if let Some(beat) = beat {
            let folder = Space::new(root, "sp1").unwrap();
            write_whole(&folder.watcher_heartbeat(), &beat.to_string()).unwrap();
        }
        hc
    }

    #[test]
    fn revive_replaces_a_watcher_whose_last_heartbeat_is_old() {
        let state = tempfile::tempdir().unwrap();
        let hc = stuck_with_a_watcher(state.path(), Some(5_000));

        let revived = revive(
            &hc,
            state.path(),
            Some("sp1"),
            Path::new("/bin/heelr"),
            5_000 + STUCK_MS + 1,
        );

        assert_eq!(*hc.killed.borrow(), ["t2"]);
        assert_eq!(hc.programs.borrow().len(), 1);
        assert_eq!(
            revived,
            Some(Revived {
                address: Some("t98".to_string()),
                line: "the space's watcher stopped answering, so heelr started another in terminal t98"
                    .to_string(),
            })
        );
    }

    #[test]
    fn revive_leaves_a_watcher_whose_last_heartbeat_is_within_the_limit() {
        let state = tempfile::tempdir().unwrap();
        let hc = stuck_with_a_watcher(state.path(), Some(5_000));

        let revived = revive(
            &hc,
            state.path(),
            Some("sp1"),
            Path::new("/bin/heelr"),
            5_000 + STUCK_MS,
        );

        assert_eq!(revived, None);
        assert!(hc.killed.borrow().is_empty());
        assert!(hc.programs.borrow().is_empty());
    }

    #[test]
    fn revive_counts_from_its_start_for_a_watcher_with_no_heartbeat_of_its_own() {
        let state = tempfile::tempdir().unwrap();
        // The last heartbeat is an earlier watcher's, from before this one started.
        let hc = stuck_with_a_watcher(state.path(), Some(0));

        let in_time = revive(
            &hc,
            state.path(),
            Some("sp1"),
            Path::new("/bin/heelr"),
            STARTED + STUCK_MS,
        );
        let late = revive(
            &hc,
            state.path(),
            Some("sp1"),
            Path::new("/bin/heelr"),
            STARTED + STUCK_MS + 1,
        );

        assert_eq!(in_time, None);
        assert_eq!(
            late.and_then(|revived| revived.address),
            Some("t98".to_string())
        );
    }

    #[test]
    fn revive_counts_from_its_start_for_a_watcher_in_a_space_with_no_heartbeat() {
        let state = tempfile::tempdir().unwrap();
        let hc = stuck_with_a_watcher(state.path(), None);

        let in_time = revive(
            &hc,
            state.path(),
            Some("sp1"),
            Path::new("/bin/heelr"),
            STARTED + STUCK_MS,
        );
        let late = revive(
            &hc,
            state.path(),
            Some("sp1"),
            Path::new("/bin/heelr"),
            STARTED + STUCK_MS + 1,
        );

        assert_eq!(in_time, None);
        assert_eq!(
            late.and_then(|revived| revived.address),
            Some("t98".to_string())
        );
    }

    #[test]
    fn revive_leaves_a_watcher_whose_start_hc_does_not_say() {
        let state = tempfile::tempdir().unwrap();
        let mut hc = stuck_with_a_watcher(state.path(), Some(0));
        hc.terminals[1].created_ms = None;

        let revived = revive(
            &hc,
            state.path(),
            Some("sp1"),
            Path::new("/bin/heelr"),
            STARTED + STUCK_MS * 10,
        );

        assert_eq!(revived, None);
        assert!(hc.killed.borrow().is_empty());
    }

    #[test]
    fn revive_says_it_could_not_check_when_hc_does_not_answer() {
        let state = tempfile::tempdir().unwrap();
        let hc = without_watcher();
        hc.refuse_list.set(true);

        let revived = revive(&hc, state.path(), Some("sp1"), Path::new("/bin/heelr"), 0);

        assert_eq!(
            revived,
            Some(Revived {
                address: None,
                line: "couldn't check the space's watcher: `hc ls` failed: no answer in 4 seconds"
                    .to_string(),
            })
        );
        assert!(hc.programs.borrow().is_empty());
    }

    #[test]
    fn revive_says_why_it_could_not_replace_a_stuck_watcher() {
        let state = tempfile::tempdir().unwrap();
        let hc = stuck_with_a_watcher(state.path(), Some(0));
        hc.refuse_run.set(true);

        let revived = revive(
            &hc,
            state.path(),
            Some("sp1"),
            Path::new("/bin/heelr"),
            STARTED + STUCK_MS + 1,
        )
        .unwrap();

        assert_eq!(revived.address, None);
        assert_eq!(
            revived.line,
            "the space's watcher stopped answering, and heelr couldn't start another: `hc run` failed: the core stopped"
        );
    }

    #[test]
    fn watcher_name_is_w_and_the_last_31_characters_of_the_space() {
        let name = watcher_name("spb684a33226482fe63fe67bd9074622ff");

        assert_eq!(name, "w684a33226482fe63fe67bd9074622ff");
        assert_eq!(name.len(), 32);
        assert_eq!(watcher_name("Demo-Space"), ["w", "demo-space"].concat());
    }

    #[test]
    fn revive_starts_the_watcher_by_the_spaces_name() {
        let state = tempfile::tempdir().unwrap();
        let hc = without_watcher();

        revive(&hc, state.path(), Some("sp1"), Path::new("/bin/heelr"), 0);

        assert_eq!(hc.programs.borrow()[0].name.as_deref(), Some("wsp1"));
    }

    #[test]
    fn revive_says_nothing_when_another_command_started_the_watcher_first() {
        let state = tempfile::tempdir().unwrap();
        let mut hc = FakeHc {
            name_taken: std::cell::Cell::new(true),
            ..without_watcher()
        };
        // The one the other command started, which the listing didn't have yet.
        hc.terminals.push(Detail {
            name: Some("wsp1".to_string()),
            ..terminal("t5", &[(ROLE_LABEL, "watch")])
        });

        let revived = revive(&hc, state.path(), Some("sp1"), Path::new("/bin/heelr"), 0);
        let found = start_watcher(
            &hc,
            "sp1",
            Path::new("/bin/heelr"),
            false,
            &Extras::default(),
        )
        .unwrap();

        assert_eq!(revived, None);
        assert_eq!((found.address.as_str(), found.started), ("t5", false));
    }
}
