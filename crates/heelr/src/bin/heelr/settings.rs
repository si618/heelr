//! `heelr settings`.

use std::process::ExitCode;

use heelr::error::Error;
use heelr::hc::HcCli;
use heelr::roles::Command as Checked;
use heelr::{run, settings, state};

use crate::args::SettingsCommand;
use crate::support::render;

/// `heelr settings`: shows the engineer's settings, or sets or removes one at the user level,
/// or at a space's own level with `--space`, through the one refusal and change log.
pub(crate) fn command(hc: &HcCli, command: SettingsCommand) -> anyhow::Result<(String, ExitCode)> {
    let file = settings::file_from_env();
    let named = "clap should offer only the names the library reads";
    let key = |name: &str| settings::Key::from_name(name).expect(named);
    let (name, value, space, json, by) = match command {
        SettingsCommand::Show { json } => {
            let shown = settings::show(file.as_deref())?;
            let text = render(&shown, json, settings::Shown::to_text);
            return Ok((text, ExitCode::SUCCESS));
        }
        SettingsCommand::Set {
            key: name,
            value,
            space,
            json,
        } => (name, Some(value), space, json, Checked::SettingsSet),
        SettingsCommand::Unset {
            key: name,
            space,
            json,
        } => (name, None, space, json, Checked::SettingsUnset),
    };
    let key = key(&name);
    let Some(id) = space else {
        let file = file.ok_or(Error::NoConfigFolder)?;
        let place = settings::Place::user(&file);
        settings::write(hc, by, &place, &[(key, value)], run::now())?;
        let shown = settings::show(Some(&file))?;
        return Ok((
            render(&shown, json, settings::Shown::to_text),
            ExitCode::SUCCESS,
        ));
    };
    let id = heelr::hc::space_id(&id);
    let root = state::root_from_env()?;
    let place = settings::Place::session(&state::Space::own(&root, id)?);
    let mut written = settings::write(hc, by, &place, &[(key, value)], run::now())?;
    let change = written
        .changes
        .pop()
        .expect("`write` should make one change for each it's given");
    let text = if json {
        serde_json::to_string_pretty(&change).expect("a change should serialise")
    } else {
        match value {
            Some(value) => format!(
                "`{name}` is {value} in space {id}, in {}",
                place.file.display()
            ),
            None => format!(
                "`{name}` isn't set in space {id} any more, in {}",
                place.file.display()
            ),
        }
    };
    Ok((text, ExitCode::SUCCESS))
}
