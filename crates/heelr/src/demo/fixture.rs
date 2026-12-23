//! What the demo's tests share: a shell to start a demo from, and a demo that started.

use std::fs;
use std::io;
use std::path::Path;

use super::{Options, Started, start};
use crate::hc::fake::{FakeHc, terminal};
use crate::hc::{DEMO_LABEL, DEMO_SPACE, ROLE_LABEL, Role, SPACE_LABEL};
use crate::hc::{
    DROVER_TEMPLATE, FirstMessage, REVIEWER_TEMPLATE, VERIFIER_TEMPLATE, WORKER_TEMPLATE,
};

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
