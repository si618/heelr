//! The space's watcher: starting it beside the drover, and starting it again when it has
//! ended while the drover lives.

use std::fs::File;
use std::io;
use std::path::Path;

use serde::Serialize;

use super::{Extras, with_role};
use crate::error::Error;
use crate::hc::{
    DEMO_LABEL, Hc, Program, ROLE_LABEL, Role, WATCHED_LABEL, is_name_taken, live_terminals,
    space_of,
};
use crate::state::{Space, write_whole};

/// The name of the watcher's terminal for the space with the id `space`: `w` and the id's
/// last 31 characters. `hc` takes 1 to 32 of `a-z`, `0-9`, `-`, `_`, and `.` for a name, and
/// a space's id is 34 characters, so its start is cut, which is the same in every id.
pub(crate) fn watcher_name(space: &str) -> String {
    let chars: Vec<char> = space.chars().collect();
    let last = &chars[chars.len().saturating_sub(31)..];
    std::iter::once('w')
        .chain(last.iter().map(|c| match c.to_ascii_lowercase() {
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
) -> Result<Watcher, Error> {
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
        Err(error) => Err(error),
    }
}

/// What a command did about a space whose drover is live and whose watcher isn't. The
/// CLI owns the wording, so a panel shows `line` as it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Revived {
    /// The terminal of the watcher it started. `None` when the start failed, and `line`
    /// says why.
    pub address: Option<String>,
    pub line: String,
}

/// Starts a watcher for `space`, or for the space this runs in, when the space has a live
/// drover and no live watcher, and returns what it did. `None` when the space needs no
/// watcher, when `heelr down` ended the last one, or when this runs in no space. `heelr`
/// is the program the watcher runs. A start that fails is returned with the reason, and
/// the next command that calls this tries again.
pub fn revive(hc: &impl Hc, root: &Path, space: Option<&str>, heelr: &Path) -> Option<Revived> {
    let space = space_of(hc, space).ok()?;
    let started = (|| {
        let folder = Space::new(root, &space)?;
        let needed = || -> Result<bool, Error> {
            let terminals = live_terminals(hc, &space)?;
            Ok(with_role(&terminals, &Role::Drover).is_some()
                && with_role(&terminals, &Role::Watch).is_none())
        };
        // Most calls find the watcher live, and take no lock.
        if !needed()? {
            return Ok(None);
        }
        // Held until the watcher has started, so `heelr down` can't end the watchers it
        // finds between this check and the start, and leave this one running.
        let _lock = lock(&folder)?;
        if folder.watcher_down().exists() || !needed()? {
            return Ok(None);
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
        start_watcher(hc, &space, heelr, false, &extras).map(Some)
    })();
    match started {
        // Another command started it first, and says so itself.
        Ok(None | Some(Watcher { started: false, .. })) => None,
        Ok(Some(Watcher { address, .. })) => Some(Revived {
            line: format!("started the space's watcher in terminal {address}"),
            address: Some(address),
        }),
        Err(error) => Some(Revived {
            address: None,
            line: format!("couldn't start the space's watcher: {error}"),
        }),
    }
}

/// Locks `space`'s watcher until the returned file is dropped, and waits while another
/// command holds it. It creates the space's folder when it has none.
pub(crate) fn lock(space: &Space) -> Result<File, Error> {
    let path = space.watcher_lock();
    let state = |source| Error::State {
        path: path.clone(),
        source,
    };
    std::fs::create_dir_all(space.dir()).map_err(state)?;
    let file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&path)
        .map_err(state)?;
    file.lock().map_err(state)?;
    Ok(file)
}

/// Records that the engineer ended `space`'s watcher, so no command starts it on its own.
pub(crate) fn hold(space: &Space, at: u64) -> Result<(), Error> {
    write_whole(&space.watcher_down(), &at.to_string())
}

/// Removes what [`hold`] recorded, so a watcher that ends is started again.
pub(super) fn release(space: &Space) -> Result<(), Error> {
    let path = space.watcher_down();
    match std::fs::remove_file(&path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(Error::State {
            path,
            source: error,
        }),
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

        let revived = revive(&hc, state.path(), Some("sp1"), Path::new("/bin/heelr"));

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

        revive(&hc, state.path(), Some("sp1"), Path::new("/bin/heelr"));

        let folder = Space::new(state.path(), "sp1").unwrap();
        assert_eq!(hc.programs.borrow()[0].cwd.as_deref(), Some(folder.dir()));
        assert!(folder.dir().is_dir());
    }

    #[test]
    fn revive_waits_for_down_and_starts_nothing_once_down_holds_the_watcher() {
        let state = tempfile::tempdir().unwrap();
        let folder = Space::new(state.path(), "sp1").unwrap();
        let held = lock(&folder).unwrap();
        let root = state.path().to_path_buf();

        let reviving = std::thread::spawn(move || {
            let hc = without_watcher();
            let revived = revive(&hc, &root, Some("sp1"), Path::new("/bin/heelr"));
            (revived, hc.programs.into_inner().len())
        });
        std::thread::sleep(std::time::Duration::from_millis(200));
        hold(&folder, 5).unwrap();
        drop(held);

        assert_eq!(reviving.join().unwrap(), (None, 0));
    }

    #[test]
    fn revive_starts_nothing_in_a_space_with_a_live_watcher() {
        let state = tempfile::tempdir().unwrap();
        let mut hc = without_watcher();
        hc.terminals.push(terminal(
            "t2",
            &[(WATCHED_LABEL, "sp1"), (ROLE_LABEL, "watch")],
        ));

        let revived = revive(&hc, state.path(), Some("sp1"), Path::new("/bin/heelr"));

        assert_eq!(revived, None);
        assert!(hc.programs.borrow().is_empty());
    }

    #[test]
    fn revive_starts_nothing_in_a_space_without_a_drover() {
        let state = tempfile::tempdir().unwrap();
        let hc = FakeHc {
            terminals: vec![terminal("t1", &[(SPACE_LABEL, "sp1")])],
            ..FakeHc::default()
        };

        let revived = revive(&hc, state.path(), Some("sp1"), Path::new("/bin/heelr"));

        assert_eq!(revived, None);
        assert!(hc.programs.borrow().is_empty());
    }

    #[test]
    fn revive_starts_nothing_after_heelr_down_until_released() {
        let state = tempfile::tempdir().unwrap();
        let space = Space::new(state.path(), "sp1").unwrap();
        let hc = without_watcher();
        hold(&space, 5).unwrap();

        let held = revive(&hc, state.path(), Some("sp1"), Path::new("/bin/heelr"));
        release(&space).unwrap();
        let released = revive(&hc, state.path(), Some("sp1"), Path::new("/bin/heelr"));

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

        revive(&hc, state.path(), Some(DEMO_SPACE), Path::new("/bin/heelr"));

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

        let revived = revive(&hc, state.path(), Some("sp1"), Path::new("/bin/heelr")).unwrap();

        assert_eq!(revived.address, None);
        assert_eq!(
            revived.line,
            "couldn't start the space's watcher: `hc run` failed: the core stopped"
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

        revive(&hc, state.path(), Some("sp1"), Path::new("/bin/heelr"));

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

        let revived = revive(&hc, state.path(), Some("sp1"), Path::new("/bin/heelr"));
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
