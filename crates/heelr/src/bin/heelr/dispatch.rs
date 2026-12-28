//! Runs each `heelr` command on the library, and says what it prints and how it exits.

use std::env;
use std::io;
use std::path::PathBuf;
use std::process::ExitCode;
use std::thread;
use std::time::Duration;

use heelr::error::Error;
use heelr::hc::{CLI_LIMIT, HcCli};
use heelr::roles::Command as Checked;
use heelr::{
    clean, colour, demo, dock, doctor, down, inbox, learn, pause, playbook, reflect, reviewers,
    roles, run, settings, space_state, state, status, up, watch,
};

use crate::args::{Command, DemoCommand, PlaybookCommand, ReviewerCommand};
use crate::support::{heelr_program, playbooks, render, reviewer_files};

/// Runs `command`, and returns what it prints and how it exits. `None` is a command that has
/// printed its own output, and succeeded.
pub(crate) fn run(command: Command) -> anyhow::Result<Option<(String, ExitCode)>> {
    let hc = HcCli::from_env();

    let result = match command {
        Command::Status {
            all: true,
            news_days,
            json,
            ..
        } => state::root_from_env()
            .and_then(|root| {
                let hc = HcCli::from_env().within(CLI_LIMIT);
                // `settings::levels` records in a space what it saw, and `--all` only reads.
                let file = settings::file_from_env();
                let levels = settings::Levels {
                    user: file
                        .clone()
                        .map(|file| settings::Place::user(&file).read())
                        .transpose()?
                        .unwrap_or_default(),
                    ..settings::Levels::default()
                };
                let none = settings::Set::default();
                let days = settings::count(settings::Key::NewsDays, news_days, &none, &levels);
                status::all::all(&hc, &root, file.as_deref(), days, run::now())
            })
            .map(|all| {
                (
                    render(&all, json, status::all::All::to_text),
                    ExitCode::SUCCESS,
                )
            }),
        Command::Status {
            space,
            all: false,
            news_days,
            json,
        } => state::root_from_env()
            .and_then(|root| {
                let id = heelr::hc::space_of(&hc, space.as_deref())?;
                let folder =
                    state::Space::new(&root, &id)?.with_settings(settings::file_from_env());
                let levels = settings::levels(&folder, run::now())?;
                let none = settings::Set::default();
                let days = settings::count(settings::Key::NewsDays, news_days, &none, &levels);
                let space = Some(id);
                // The panel ends a `heelr status` that takes 10 seconds, so each call to a
                // core that answers nothing ends sooner, and says so.
                let hc = HcCli::from_env().within(CLI_LIMIT);
                let mut report = status::report_reviving(
                    &hc,
                    &root,
                    space.as_deref(),
                    &heelr_program(),
                    settings::file_from_env().as_deref(),
                    days,
                    run::now(),
                )?;
                report.reflect = Some(down::reflection::outlook(&folder, &levels)?);
                Ok(report)
            })
            .map(|report| {
                (
                    render(&report, json, status::Report::to_text),
                    ExitCode::SUCCESS,
                )
            }),
        Command::Inbox {
            all: true, json, ..
        } => state::root_from_env()
            .and_then(|root| inbox::all::all(&hc, &root, run::now()))
            .map(|all| {
                (
                    render(&all, json, inbox::all::All::to_text),
                    ExitCode::SUCCESS,
                )
            }),
        Command::Inbox {
            space,
            all: false,
            json,
        } => state::root_from_env()
            .and_then(|root| {
                let inbox = inbox::inbox(&hc, &root, space.as_deref(), run::now())?;
                let text = render(&inbox, json, inbox::Inbox::to_text);
                Ok(demo::with_notice(&hc, &root, space.as_deref(), json, text))
            })
            .map(|output| (output, ExitCode::SUCCESS)),
        Command::State {
            space,
            files,
            file,
            demo,
            search,
            json,
        } => state::root_from_env()
            .and_then(|root| {
                if files || file.is_some() || search.is_some() {
                    let (id, folder) = match demo {
                        Some(at) => (
                            at.to_string(),
                            state::Space::of_kept_demo(&root, at)?.ok_or(Error::NoKeptDemo)?,
                        ),
                        None => {
                            let id = heelr::hc::space_of(&hc, space.as_deref())?;
                            let folder = state::Space::new(&root, &id)?;
                            (id, folder)
                        }
                    };
                    if let Some(text) = search {
                        return Ok(render(
                            &space_state::search::search(&folder, &text)?,
                            json,
                            space_state::search::Search::to_text,
                        ));
                    }
                    return Ok(match file {
                        Some(file) => render(
                            &space_state::raw::read(&folder, &file)?,
                            json,
                            space_state::raw::Opened::to_text,
                        ),
                        None => render(
                            &space_state::raw::files(&folder, &id)?,
                            json,
                            space_state::raw::Files::to_text,
                        ),
                    });
                }
                let file = settings::file_from_env();
                let shown = space_state::show(&hc, &root, space.as_deref(), file.as_deref())?;
                Ok(render(&shown, json, space_state::Shown::to_text))
            })
            .map(|text| (text, ExitCode::SUCCESS)),
        Command::Clean {
            space,
            yes,
            listed,
            json,
        } => state::root_from_env()
            .and_then(|root| {
                let named = space.as_deref();
                // `--listed` takes `--yes` with it.
                let cleaned = match listed {
                    Some(listed) => clean::clean_listed(&hc, &root, named, &listed, run::now()),
                    None => clean::clean(&hc, &root, named, yes, run::now()),
                }?;
                let text = render(&cleaned, json, clean::Cleaned::to_text);
                Ok(demo::with_notice(&hc, &root, space.as_deref(), json, text))
            })
            .map(|output| (output, ExitCode::SUCCESS)),
        Command::Doctor {
            watchers: true,
            json,
        } => {
            let own = heelr::stamp::own();
            let found = doctor::watchers(&hc);
            let report =
                doctor::with_watchers(doctor::Report::empty(), own.as_ref(), found.as_deref());
            Ok((
                render(&report, json, |report| report.to_text(colour::on_stdout())),
                ExitCode::SUCCESS,
            ))
        }
        Command::Doctor {
            watchers: false,
            json,
        } => {
            let notice = state::root_from_env()
                .and_then(|root| demo::on_machine(&hc, &root))
                .ok()
                .flatten();
            let mut report = doctor::report(&hc);
            let own = heelr::stamp::own();
            let program = std::env::current_exe().ok();
            report = doctor::with_commit(report, own.as_ref(), program.as_deref());
            let templates =
                heelr::stamp::templates_folder(heelr::state::Platform::current(), |name| {
                    std::env::var_os(name)
                });
            report = doctor::with_templates(report, own.as_ref(), templates.as_deref());
            let folders = heelr::limits::Folders::from_env();
            report = doctor::with_limits(report, templates.as_deref(), &folders);
            let core_config = heelr::hc::core_config_from_env();
            report = doctor::with_draft_wait(report, core_config.as_deref());
            // The space check needs a space, so it runs in a terminal that belongs to one.
            let here = heelr::hc::space_of(&hc, None).ok();
            if let Some(space) = &here {
                let live = status::live(&hc, space);
                report = doctor::with_space(report, space, live.as_deref());
                // Project skills and settings are the drover's folder's, not this one's.
                let start = live.as_deref().ok().and_then(heelr::skills::drover_folder);
                let skills = state::root_from_env()
                    .ok()
                    .and_then(|root| heelr::skills::of_space_from_env(&root, space, start));
                let config = heelr::usage::claude_code_config_folder_from_env();
                report = doctor::with_skills(report, skills.as_ref(), config.as_deref());
            }
            // A herd whose drover is lost is found from any terminal.
            let lost = doctor::lost(&hc);
            report = doctor::with_herds(report, here.as_deref(), lost.as_deref());
            // A watcher left on an older build is found from any terminal, as a lost herd is.
            let found = doctor::watchers(&hc);
            report = doctor::with_watchers(report, own.as_ref(), found.as_deref());
            let report = doctor::with_demo(report, notice.as_ref());
            // A failed check is the command's answer, so it goes to stdout with the rest.
            let code = if report.ok {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            };
            Ok((
                render(&report, json, |report| report.to_text(colour::on_stdout())),
                code,
            ))
        }
        Command::Dock {
            layout,
            app_home,
            json,
        } => {
            let home = app_home.or_else(dock::app_home_from_env);
            dock::dock(home.as_deref(), layout.as_deref()).map(|docked| {
                (
                    render(&docked, json, dock::Docked::to_text),
                    ExitCode::SUCCESS,
                )
            })
        }
        Command::Undock {
            layout,
            app_home,
            json,
        } => {
            let home = app_home.or_else(dock::app_home_from_env);
            dock::undock(home.as_deref(), layout.as_deref()).map(|undocked| {
                (
                    render(&undocked, json, dock::Undocked::to_text),
                    ExitCode::SUCCESS,
                )
            })
        }
        Command::Up {
            space,
            debug,
            playbook,
            prompt,
            set,
            folder,
            json,
        } => state::root_from_env()
            .and_then(|root| {
                // The playbook is read before anything starts, so a wrong name starts nothing.
                // So are the reviewers it names for a review.
                let playbook = playbook
                    .map(|name| playbook::find(&playbooks()?, &name))
                    .transpose()?;
                let named = match &playbook {
                    Some(playbook) => reviewers::of_playbook(&reviewer_files()?, playbook)?,
                    None => Vec::new(),
                };
                // A space with no playbook gets the default, from the config folder when
                // it holds one. With no config folder, a review reads the one built in.
                let default = || {
                    let default = playbook::find(&playbooks()?, playbook::DEFAULT)?;
                    let reviewers = reviewers::of_playbook(&reviewer_files()?, &default)?;
                    Ok((default, reviewers))
                };
                let has_config = playbooks().is_ok() && reviewer_files().is_ok();
                let settings_file = settings::file_from_env();
                let options = up::Options {
                    named: playbook
                        .as_ref()
                        .map(|playbook| (playbook, named.as_slice())),
                    default: has_config.then_some(&default as up::ReadDefault<'_>),
                    prompt: prompt.as_deref(),
                    set: &set,
                    settings: settings_file.as_deref(),
                    folder: folder.as_deref(),
                };
                let up = up::up_with_options(
                    &hc,
                    &root,
                    space.as_deref(),
                    &heelr_program(),
                    debug,
                    &options,
                )?;
                // Read once the playbook is the space's, so it covers the one the drover reads.
                // A live drover started in its own folder, and one started now in `--folder`,
                // else in this one.
                let start = status::live(&hc, &up.space)
                    .ok()
                    .as_deref()
                    .and_then(heelr::skills::drover_folder)
                    .or(folder);
                let skills = heelr::skills::of_space_from_env(&root, &up.space, start);
                let config = heelr::usage::claude_code_config_folder_from_env();
                Ok(up::WithSkills::new(up, skills, config.as_deref()))
            })
            .map(|result| {
                (
                    render(&result, json, up::WithSkills::to_text),
                    ExitCode::SUCCESS,
                )
            }),
        Command::Down {
            space,
            drover,
            reflect,
            no_reflect,
            json,
        } => state::root_from_env()
            .and_then(|root| {
                let options = down::reflection::Options {
                    drover,
                    reflect,
                    no_reflect,
                    settings: settings::file_from_env(),
                    installed: reflect::Installed::from_env(),
                };
                down::reflection::down_and_reflect(
                    &hc,
                    &root,
                    space.as_deref(),
                    &options,
                    run::now(),
                )
            })
            .map(|result| {
                (
                    render(&result, json, down::reflection::Ended::to_text),
                    ExitCode::SUCCESS,
                )
            }),
        Command::Pause { space, json } => state::root_from_env()
            .and_then(|root| pause::pause(&hc, &root, space.as_deref(), run::now()))
            .map(|pausing| {
                (
                    render(&pausing, json, pause::Pause::to_text),
                    ExitCode::SUCCESS,
                )
            }),
        Command::Resume { space, json } => state::root_from_env()
            .and_then(|root| pause::resume(&hc, &root, space.as_deref()))
            .map(|resuming| {
                (
                    render(&resuming, json, pause::Resume::to_text),
                    resuming.exit_code(),
                )
            }),
        Command::Route { command } => {
            crate::route::command(&hc, command).map(|output| (output, ExitCode::SUCCESS))
        }
        Command::Run { command } => crate::run::command(&hc, command),
        Command::News { command } => crate::news::command(&hc, command),
        Command::Start => crate::start::command(&hc),
        Command::Session => crate::start::session(&hc),
        Command::Report { command } => crate::report::command(&hc, command),
        Command::Review { command } => crate::review::command(&hc, command),
        Command::Pr { command } => {
            crate::pr::command(&hc, command).map(|output| (output, ExitCode::SUCCESS))
        }
        Command::Learn {
            happened,
            helped,
            about,
            space,
            json,
        } => state::root_from_env()
            .and_then(|root| {
                let folder = env::current_dir().map_err(|source| Error::NoFolder { source })?;
                let named = "clap should offer only the names the library reads";
                let note = learn::Note {
                    happened: &happened,
                    helped: &helped,
                    about: about.map(|about| about.parse().expect(named)),
                };
                learn::record(
                    &hc,
                    &root,
                    space.as_deref(),
                    &folder,
                    note,
                    run::now(),
                    reflect::read_learnings,
                )
            })
            .map(|learned| {
                (
                    render(&learned, json, learn::Learned::to_text),
                    ExitCode::SUCCESS,
                )
            }),
        Command::Reflect {
            command: None,
            read,
            space,
            json,
        } => crate::reflect::write(&hc, space.as_deref(), read, json)
            .map(|output| (output, ExitCode::SUCCESS)),
        Command::Reflect {
            command: Some(command),
            ..
        } => match crate::reflect::command(&hc, command) {
            Ok(Some(output)) => Ok((output, ExitCode::SUCCESS)),
            Ok(None) => return Ok(None),
            Err(error) => Err(error),
        },
        Command::Playbook { command } => match command {
            PlaybookCommand::List { json } => playbooks()
                .and_then(|folder| playbook::list(&folder))
                .map(|listed| {
                    (
                        render(&listed, json, playbook::Listed::to_text),
                        ExitCode::SUCCESS,
                    )
                }),
            PlaybookCommand::Show { name, json } => playbooks()
                .and_then(|folder| playbook::find(&folder, &name))
                .map(|found| {
                    (
                        render(&found, json, playbook::Playbook::to_text),
                        ExitCode::SUCCESS,
                    )
                }),
        },
        Command::Reviewer { command } => match command {
            ReviewerCommand::List { json } => reviewer_files()
                .and_then(|folder| reviewers::list(&folder))
                .map(|listed| {
                    (
                        render(&listed, json, reviewers::Listed::to_text),
                        ExitCode::SUCCESS,
                    )
                }),
            ReviewerCommand::Show { name, json } => reviewer_files()
                .and_then(|folder| reviewers::find(&folder, &name))
                .map(|found| {
                    (
                        render(&found, json, reviewers::ReviewerFile::to_text),
                        ExitCode::SUCCESS,
                    )
                }),
        },
        Command::Settings { command } => crate::settings::command(&hc, command),
        Command::Demo {
            command: Some(DemoCommand::Status { json }),
            ..
        } => state::root_from_env()
            .and_then(|root| demo::status(&hc, &root))
            .map(|status| {
                (
                    render(&status, json, demo::Status::to_text),
                    ExitCode::SUCCESS,
                )
            }),
        Command::Demo {
            command: Some(DemoCommand::End { no_reflect, json }),
            ..
        } => state::root_from_env()
            .and_then(|root| {
                let options = demo::EndOptions {
                    no_reflect,
                    installed: reflect::Installed::from_env(),
                };
                demo::end(&hc, &root, &options, run::now())
            })
            .map(|ended| {
                (
                    render(&ended, json, demo::Ended::to_text),
                    ExitCode::SUCCESS,
                )
            }),
        Command::Demo {
            command: None,
            artifact,
            fake,
            playbook,
            set,
            tasks,
            debug,
            json,
        } => state::root_from_env()
            .and_then(|root| {
                // A demo with no playbook named has the default one, as a new space does. With no
                // config folder, a review reads the one built in.
                let playbook = match (playbook, playbooks()) {
                    (Some(name), folder) => Some(playbook::find(&folder?, &name)?),
                    (None, Ok(folder)) => Some(playbook::find(&folder, playbook::DEFAULT)?),
                    (None, Err(_)) => None,
                };
                let reviewers = match &playbook {
                    Some(playbook) => reviewers::of_playbook(&reviewer_files()?, playbook)?,
                    None => Vec::new(),
                };
                let heelr = env::current_exe().unwrap_or_else(|_| PathBuf::from("heelr"));
                let settings_file = settings::file_from_env();
                let options = demo::Options {
                    heelr: &heelr,
                    artifact,
                    debug,
                    fake,
                    settings: settings_file.as_deref(),
                    named: playbook
                        .as_ref()
                        .map(|playbook| (playbook, reviewers.as_slice())),
                    set: &set,
                    tasks: &tasks,
                };
                demo::start(
                    &hc,
                    &root,
                    options,
                    run::now(),
                    demo::init_repo,
                    wait_for_the_drover,
                    &mut io::stderr(),
                )
            })
            .map(|started| {
                (
                    render(&started, json, demo::Started::to_text),
                    ExitCode::SUCCESS,
                )
            }),
        Command::Watch { space, debug } => roles::check(&hc, Checked::Watch, None)
            .map_err(anyhow::Error::from)
            .and_then(|_| state::root_from_env())
            .and_then(|root| {
                watch::watch(
                    &HcCli::from_env().within(watch::HC_LIMIT),
                    &root,
                    settings::file_from_env().as_deref(),
                    space.as_deref(),
                    run::now,
                    &mut io::stdout(),
                    debug,
                    wait_to_follow_again,
                )
            })
            .map(|never| match never {}),
    };

    result.map(Some)
}

/// Waits before the watcher follows its space again: 1 second after the first failure in a
/// row, then twice as long each time, up to 30 seconds. It never gives up, because a core
/// that's updating comes back.
fn wait_to_follow_again(attempt: u32) -> bool {
    let seconds = 1_u64 << attempt.saturating_sub(1).min(5);
    thread::sleep(Duration::from_secs(seconds.min(30)));
    true
}

/// Waits 2 seconds before the demo looks at its drover again, for up to 8 minutes. The
/// engineer might be reading what the drover asks. The Demo dialog's app ends a command at
/// 10, so this one has to give up first, and say so.
fn wait_for_the_drover(looks: u32) -> bool {
    if looks > 240 {
        return false;
    }
    thread::sleep(Duration::from_secs(2));
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wait_for_the_drover_gives_up_after_eight_minutes_of_looks() {
        assert!(!wait_for_the_drover(241));
    }
}
