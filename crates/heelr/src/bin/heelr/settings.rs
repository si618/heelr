//! `heelr settings`.

use std::process::ExitCode;

use heelr::hc::HcCli;
use heelr::roles::Command as Checked;
use heelr::{run, settings, state};

use crate::args::SettingsCommand;
use crate::support::render;

/// `heelr settings`: shows the engineer's settings, or sets or removes one at the user level,
/// or at a space's own level with `--space`, through the one refusal and change log.
pub(crate) fn command(hc: &HcCli, command: SettingsCommand) -> anyhow::Result<(String, ExitCode)> {
    let file = settings::file_from_env();
    let (key, value, space, json, by) = match command {
        SettingsCommand::Show { folder, json } => {
            let shown = match folder {
                Some(folder) => settings::show_new(file.as_deref(), &folder)?,
                None => settings::show(file.as_deref())?,
            };
            let text = render(&shown, json, settings::Shown::to_text);
            return Ok((text, ExitCode::SUCCESS));
        }
        SettingsCommand::Set {
            key,
            value,
            space,
            json,
        } => (key, Some(value), space, json, Checked::SettingsSet),
        SettingsCommand::Unset { key, space, json } => {
            (key, None, space, json, Checked::SettingsUnset)
        }
    };
    let name = key.name();
    let Some(id) = space else {
        let file = file.ok_or_else(settings::no_config_folder)?;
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
    let place = settings::Place::named(&root, id, value.is_some().then_some(key))?;
    let mut written = settings::write(hc, by, &place, &[(key, value.clone())], run::now())?;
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
