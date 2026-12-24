//! What the demo's tests share: a shell to start a demo from, and a demo that started.

use std::fs;
use std::io;
use std::path::Path;

use super::{EndOptions, Ended, Options, Started, end, start};
use crate::hc::fake::{FakeHc, terminal};
use crate::hc::{DEMO_LABEL, DEMO_SPACE, Hc, ROLE_LABEL, Role, SPACE_LABEL};
use crate::hc::{
    DROVER_TEMPLATE, FAKE_DEMO_SPACE, FirstMessage, KEPT_DEMO_LABEL, REFLECTION_LABEL,
    REFLECTOR_TEMPLATE, REVIEWER_TEMPLATE, VERIFIER_TEMPLATE, WORKER_TEMPLATE,
};
use crate::state::{DEMO, Demo, EndedDemo, Space, kept_demos_folder, write_whole};

pub(crate) fn options() -> Options<'static> {
    Options {
        heelr: Path::new("/bin/heelr"),
        artifact: false,
        debug: false,
        fake: false,
        settings: None,
        named: None,
        set: &[],
        tasks: &[],
    }
}

/// The engineer's space, `sp1`, with one shell in it, which is the terminal this runs in.
pub(crate) fn hc() -> FakeHc {
    FakeHc {
        own_address: Some("t1".to_string()),
        terminals: vec![terminal("t1", &[(SPACE_LABEL, "sp1")])],
        templates: [
            DROVER_TEMPLATE,
            WORKER_TEMPLATE,
            REVIEWER_TEMPLATE,
            VERIFIER_TEMPLATE,
            REFLECTOR_TEMPLATE,
        ]
        .map(String::from)
        .to_vec(),
        first_message: Some(FirstMessage {
            sent: true,
            reason: None,
        }),
        ..FakeHc::default()
    }
}

/// The demo's space once its drover and watcher are live in it, from a shell the engineer
/// opened there, `t2`. The engineer's own space still holds `t1`.
pub(crate) fn hc_in_a_demo() -> FakeHc {
    let mut hc = hc();
    hc.own_address = Some("t2".to_string());
    hc.terminals.extend([
        terminal("t2", &[(SPACE_LABEL, DEMO_SPACE)]),
        terminal(
            "t5",
            &[
                (SPACE_LABEL, DEMO_SPACE),
                (ROLE_LABEL, Role::Watch.as_str()),
                (DEMO_LABEL, "60000"),
            ],
        ),
        terminal(
            "t6",
            &[
                (SPACE_LABEL, DEMO_SPACE),
                (ROLE_LABEL, Role::Drover.as_str()),
                (DEMO_LABEL, "60000"),
            ],
        ),
        terminal("t7", &[(SPACE_LABEL, "sp2"), (DEMO_LABEL, "60000")]),
    ]);
    hc
}

/// Stands in for `git`: a folder with one file.
pub(crate) fn fake_repo(repo: &Path) -> io::Result<()> {
    fs::create_dir_all(repo)?;
    fs::write(repo.join("README.md"), "demo")
}

pub(crate) fn start_in(hc: &FakeHc, root: &Path, options: Options<'_>) -> anyhow::Result<Started> {
    start(
        hc,
        root,
        options,
        60_000,
        fake_repo,
        |_| panic!("the drover took its task, so nothing waits"),
        &mut Vec::new(),
    )
}

/// Runs `heelr demo end` with no option.
pub(crate) fn end_in(hc: &impl Hc, root: &Path) -> anyhow::Result<Ended> {
    end(hc, root, &EndOptions::default(), 120_000)
}

/// What's kept of a demo with fake agents that started at `at`, in which the run `beta` was
/// stopped.
pub(crate) fn kept(root: &Path, at: u64) -> Space {
    let ended = EndedDemo {
        demo: Demo {
            space: FAKE_DEMO_SPACE.to_string(),
            folder: root.join("demo"),
            at,
            fake: true,
        },
        stopped: vec!["beta".to_string()],
    };
    let record = kept_demos_folder(root).join(at.to_string()).join(DEMO);
    write_whole(&record, &serde_json::to_string(&ended).unwrap()).unwrap();
    Space::of_kept_demo(root, at).unwrap().unwrap()
}

/// The live reflector of the kept demo that started at `at`, in terminal `t9`, which this
/// runs in. It reads reflection 1.
pub(crate) fn as_kept_reflector(at: u64) -> FakeHc {
    let at = at.to_string();
    let labels = [
        (SPACE_LABEL, FAKE_DEMO_SPACE),
        (ROLE_LABEL, "reflector"),
        (REFLECTION_LABEL, "1"),
        (KEPT_DEMO_LABEL, at.as_str()),
    ];
    FakeHc {
        own_address: Some("t9".to_string()),
        terminals: vec![terminal("t9", &labels)],
        ..FakeHc::default()
    }
}
