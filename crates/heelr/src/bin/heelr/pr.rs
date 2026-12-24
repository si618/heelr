//! `heelr pr`: opens a pull request, and shows it in the Herdr app when one is open.

use std::env;
use std::process::{Command, Stdio};

use heelr::error::Error;
use heelr::hc::HcCli;
use heelr::{pr, roles, run, state};
use serde_json::{Value, json};

use crate::args::PrCommand;
use crate::support::render;

/// Runs a `heelr pr` command.
pub(crate) fn command(hc: &HcCli, command: PrCommand) -> anyhow::Result<String> {
    match command {
        PrCommand::List { json } => Ok(render(&pr::list()?, json, pr::Listed::to_text)),
        PrCommand::Review { url, space, json } => {
            roles::check(hc, roles::Command::PrReview, None)?;
            let folder = env::current_dir().map_err(|source| Error::NoFolder { source })?;
            let root = state::root_from_env()?;
            let opened = pr::review(hc, &root, space.as_deref(), &folder, &url, run::now())?;
            let mut text = render(&opened, json, pr::Opened::to_text);
            if !json && show(&opened.record).is_none() {
                text.push_str(
                    "\nthe Herdr app didn't open it: in that folder, `heelr review diff` prints it",
                );
            }
            Ok(text)
        }
    }
}

/// Shows the review in the Herdr app: its tab when there's one, else a new tab. `None` when
/// no window answers, as from WSL while the app is on Windows.
fn show(record: &pr::Record) -> Option<()> {
    let name = format!("#{}", record.pull.number);
    let shown: Value = serde_json::from_slice(&app(&["ls"])?).ok()?;
    let spaces = shown.get("spaces")?.as_array()?;
    let space = spaces
        .iter()
        .find(|it| it.get("id").is_some_and(|id| *id == *record.space))?;
    let mut tabs = space.get("tabs")?.as_array()?.iter();
    if let Some(tab) = tabs.find(|tab| tab.get("name").is_some_and(|it| *it == *name)) {
        let id = tab.get("id")?.as_str()?;
        return app(&["do", "tab.select", "--id", id]).map(drop);
    }
    let props = json!({"folder": record.folder, "space": record.space}).to_string();
    let tab = ["do", "tab.new", "--mod", "heelr-review", "--name", &name];
    app(&[&tab[..], &["--space", &record.space, "--props", &props]].concat()).map(drop)
}

/// What `herdr-app <args>` printed, or `None` when it can't start or fails.
fn app(args: &[&str]) -> Option<Vec<u8>> {
    let mut command = Command::new("herdr-app");
    let output = command.args(args).stderr(Stdio::null()).output().ok()?;
    output.status.success().then_some(output.stdout)
}
