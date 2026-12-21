//! The `heelr` command. It parses arguments and prints; the library holds the behaviour.

use std::env;
use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::thread;
use std::time::Duration;

use clap::{CommandFactory, Parser};
use clap_complete::CompleteEnv;
use heelr::error::Error;
use heelr::hc::{CLI_LIMIT, HcCli};
use heelr::publish_artifact::{self, Change};
use heelr::reflect::{reflector, show, suggestions};
use heelr::roles::Command as Checked;
use heelr::{
    ask, checks, clean, commands, comments, demo, diff, dock, doctor, down, findings, fixes,
    follow_ups, inbox, learn, marks, news_wait, pause, playbook, publish_file, reflect, report,
    review, reviewer, reviewers, reviewing, roles, run, run_done, session, settings, space_state,
    state, status, submit, up, verifier, watch,
};
use serde::Serialize;

mod args;

use args::{
    Cli, Command, DemoCommand, NewsCommand, PlaybookCommand, ReflectCommand, ReportCommand,
    ReviewCommand, ReviewerCommand, RunCommand, SettingsCommand,
};

/// The environment variable a shell sets to ask for completions, as `just
/// install-completions` writes it.
const COMPLETE_VAR: &str = "HEELR_COMPLETE";

/// The manual `heelr --skill` prints for an agent, as `hc --skill` prints `hc`'s.
const SKILL: &str = include_str!("skill.md");

fn main() -> ExitCode {
    // The variable is heelr's own. Under clap's default, `COMPLETE`, a variable that another
    // program's set-up exported would make every command print a script and do nothing.
    CompleteEnv::with_factory(Cli::command)
        .var(COMPLETE_VAR)
        .complete();
    let cli = Cli::parse();
    // Clap refuses a call with no command and neither `--skill` nor `--commands`, so no
    // command means one of the flags.
    let Some(command) = cli.command else {
        if cli.commands {
            println!(
                "{}",
                render(&engineers_commands(), cli.json, commands::Commands::to_text)
            );
        } else {
            print!("{SKILL}");
        }
        return ExitCode::SUCCESS;
    };
    let hc = HcCli::from_env();

    let result = match command {
        Command::Status {
            space,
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
                Ok(with_notice(&hc, &root, space.as_deref(), json, text))
            })
            .map(|output| (output, ExitCode::SUCCESS)),
        Command::State {
            space,
            files,
            file,
            search,
            json,
        } => state::root_from_env()
            .and_then(|root| {
                if files || file.is_some() || search.is_some() {
                    let id = heelr::hc::space_of(&hc, space.as_deref())?;
                    let folder = state::Space::new(&root, &id)?;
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
                Ok(with_notice(&hc, &root, space.as_deref(), json, text))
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
                render(&report, json, doctor::Report::to_text),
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
            Ok((render(&report, json, doctor::Report::to_text), code))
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
        Command::Run { command } => run_command(&hc, command),
        Command::News { command } => news_command(&hc, command),
        Command::Session => session_command(&hc),
        Command::Report { command } => report_command(&hc, command),
        Command::Review { command } => review_command(&hc, command),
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
        } => reflect_command(&hc, space.as_deref(), read, json)
            .map(|output| (output, ExitCode::SUCCESS)),
        Command::Reflect {
            command: Some(command),
            ..
        } => match reflection_command(&hc, command) {
            Ok(Some(output)) => Ok((output, ExitCode::SUCCESS)),
            Ok(None) => return ExitCode::SUCCESS,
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
        Command::Settings { command } => settings_command(&hc, command),
        Command::Demo {
            command: Some(DemoCommand::End { json }),
            ..
        } => state::root_from_env()
            .and_then(|root| demo::end(&hc, &root))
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
            debug,
            json,
        } => state::root_from_env()
            .and_then(|root| {
                let heelr = env::current_exe().unwrap_or_else(|_| PathBuf::from("heelr"));
                let options = demo::Options {
                    heelr: &heelr,
                    artifact,
                    debug,
                    fake,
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

    match result {
        Ok((output, code)) => {
            println!("{output}");
            code
        }
        Err(error) => {
            eprintln!("heelr: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Waits before the watcher follows its space again: 1 second after the first failure in a
/// row, then twice as long each time, up to 30 seconds. It never gives up, because a core
/// that's updating comes back.
fn wait_to_follow_again(attempt: u32) -> bool {
    let seconds = 1_u64 << attempt.saturating_sub(1).min(5);
    thread::sleep(Duration::from_secs(seconds.min(30)));
    true
}

/// Waits 2 seconds before the demo looks at its drover again, for up to 10 minutes. The
/// engineer might be reading what the drover asks.
fn wait_for_the_drover(looks: u32) -> bool {
    if looks > 300 {
        return false;
    }
    thread::sleep(Duration::from_secs(2));
    true
}

/// `output` with the line that says the space runs a demo before it, when it runs one.
/// JSON is left as it is, because a program reads it.
fn with_notice(hc: &HcCli, root: &Path, space: Option<&str>, json: bool, output: String) -> String {
    if json {
        return output;
    }
    match demo::notice(hc, root, space) {
        Ok(Some(notice)) => format!("{}\n{output}", notice.line),
        _ => output,
    }
}

/// This program's full path, which the watcher it starts runs. herdr-core doesn't search
/// this terminal's `PATH`.
fn heelr_program() -> PathBuf {
    env::current_exe().unwrap_or_else(|_| PathBuf::from("heelr"))
}

/// `output`, with a line after it when the space this runs in has a live drover or herd
/// and no watcher, and this started one or failed to.
fn with_revived(root: &Path, output: String) -> String {
    let limited = HcCli::from_env().within(CLI_LIMIT);
    match up::revive(&limited, root, None, &heelr_program(), run::now()) {
        Some(revived) => format!("{output}\n{}", revived.line),
        None => output,
    }
}

/// Prints the arguments that give this terminal's agent its session, and records it.
fn session_command(hc: &HcCli) -> Result<(String, ExitCode), Error> {
    let root = state::root_from_env()?;
    let folder = env::current_dir().map_err(|source| Error::NoFolder { source })?;
    let new_id = || uuid::Uuid::new_v4().to_string();
    let arguments = session::start(
        hc,
        &root,
        &folder,
        new_id,
        run::now(),
        fixes::last_delivered_from,
    )?;
    Ok((arguments, ExitCode::SUCCESS))
}

fn news_command(hc: &HcCli, command: NewsCommand) -> Result<(String, ExitCode), Error> {
    let (caught, json) = match command {
        NewsCommand::Read { space, json } => {
            roles::check(hc, Checked::NewsRead, None)?;
            let root = state::root_from_env()?;
            (
                news_wait::read(hc, &root, space.as_deref(), run::now())?,
                json,
            )
        }
        NewsCommand::Wait { held, space, json } => {
            roles::check(hc, Checked::NewsWait, None)?;
            let root = state::root_from_env()?;
            let caught = news_wait::wait(
                hc,
                &root,
                space.as_deref(),
                Duration::from_secs(held),
                run::now,
                thread::sleep,
            )?;
            (caught, json)
        }
    };
    Ok((
        render(&caught, json, news_wait::Caught::to_text),
        ExitCode::SUCCESS,
    ))
}

fn run_command(hc: &HcCli, command: RunCommand) -> Result<(String, ExitCode), Error> {
    let agent = match &command {
        RunCommand::Status { .. } => Some(Checked::RunStatus),
        RunCommand::Deliver { .. } => Some(Checked::RunDeliver),
        RunCommand::Done { .. } => Some(Checked::RunDone),
        RunCommand::Start { .. } | RunCommand::Session => None,
    };
    if let Some(agent) = agent {
        roles::check(hc, agent, None)?;
    }
    let root = state::root_from_env()?;
    match command {
        RunCommand::Start {
            name,
            brief,
            worktree,
            space,
            json,
        } => {
            // A worktree is made from the repository the drover's folder is in.
            let worktree_from = worktree
                .then(env::current_dir)
                .transpose()
                .map_err(|source| Error::NoFolder { source })?;
            let started = run::start(
                hc,
                &root,
                space.as_deref(),
                &name,
                &brief,
                worktree_from.as_deref(),
                run::now(),
            )?;
            Ok((
                with_notice(
                    hc,
                    &root,
                    space.as_deref(),
                    json,
                    render(&started, json, run::Started::to_text),
                ),
                ExitCode::SUCCESS,
            ))
        }
        RunCommand::Session => session_command(hc),
        RunCommand::Status { text, done } => {
            let progress = run::report_progress(hc, &root, &text, done, run::now())?;
            let recorded = format!("recorded for run {}", progress.run);
            Ok((with_revived(&root, recorded), ExitCode::SUCCESS))
        }
        RunCommand::Deliver { text, json } => {
            let folder = env::current_dir().map_err(|source| Error::NoFolder { source })?;
            let ready = run::deliver(
                hc,
                &root,
                &folder,
                text.as_deref(),
                run::now,
                checks::run_one,
            )?;
            let text = render(&ready, json, run::Delivered::to_text);
            let revived = with_revived(&root, text.clone());
            // A program reads the JSON, so it stays as it is, and the watcher starts anyway.
            Ok((if json { text } else { revived }, ExitCode::SUCCESS))
        }
        RunCommand::Done {
            name,
            space,
            worktree,
            json,
        } => {
            let done = run_done::done(hc, &root, space.as_deref(), &name, worktree, run::now())?;
            Ok((
                render(&done, json, run_done::Done::to_text),
                ExitCode::SUCCESS,
            ))
        }
    }
}

/// `heelr settings`: shows the engineer's settings, or sets or removes one at the user level,
/// or at a space's own level with `--space`, through the one refusal and change log.
fn settings_command(hc: &HcCli, command: SettingsCommand) -> Result<(String, ExitCode), Error> {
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

fn review_command(hc: &HcCli, command: ReviewCommand) -> Result<(String, ExitCode), Error> {
    let agent = match &command {
        ReviewCommand::Finding { .. } => Some(Checked::ReviewFinding),
        ReviewCommand::Vote { .. } => Some(Checked::ReviewVote),
        ReviewCommand::Done { .. } => Some(Checked::ReviewDone),
        ReviewCommand::Reply { .. } => Some(Checked::ReviewReply),
        ReviewCommand::Start { .. }
        | ReviewCommand::Read { .. }
        | ReviewCommand::Diff { .. }
        | ReviewCommand::Comment { .. }
        | ReviewCommand::Ask { .. }
        | ReviewCommand::Submit { .. }
        | ReviewCommand::Mark { .. }
        | ReviewCommand::FollowUp { .. }
        | ReviewCommand::Verify { .. }
        | ReviewCommand::More { .. }
        | ReviewCommand::Show { .. } => None,
    };
    if let Some(agent) = agent {
        roles::check(hc, agent, None)?;
    }
    let root = state::root_from_env()?;
    let folder = env::current_dir().map_err(|source| Error::NoFolder { source })?;
    let (space, json) = match &command {
        ReviewCommand::Start { space, json, .. }
        | ReviewCommand::Finding { space, json, .. }
        | ReviewCommand::Vote { space, json, .. }
        | ReviewCommand::Done { space, json, .. }
        | ReviewCommand::Reply { space, json, .. }
        | ReviewCommand::Read { space, json, .. }
        | ReviewCommand::Diff { space, json, .. }
        | ReviewCommand::Comment { space, json, .. }
        | ReviewCommand::Ask { space, json, .. }
        | ReviewCommand::Submit { space, json, .. }
        | ReviewCommand::Mark { space, json, .. }
        | ReviewCommand::FollowUp { space, json, .. }
        | ReviewCommand::Verify { space, json }
        | ReviewCommand::More { space, json }
        | ReviewCommand::Show { space, json } => (space.as_deref(), *json),
    };
    let space_id = heelr::hc::space_of(hc, space)?;
    let space = state::Space::new(&root, &space_id)?.with_settings(settings::file_from_env());
    // The engineer's command needs the space, whose demo's fake drover stands in for them.
    let engineers = match &command {
        ReviewCommand::Comment { .. } => Some(Checked::ReviewComment),
        ReviewCommand::Ask { .. } => Some(Checked::ReviewAsk),
        ReviewCommand::Submit { .. } => Some(Checked::ReviewSubmit),
        ReviewCommand::Mark { .. } => Some(Checked::ReviewMark),
        ReviewCommand::FollowUp { .. } => Some(Checked::ReviewFollowUp),
        ReviewCommand::Start { .. }
        | ReviewCommand::Finding { .. }
        | ReviewCommand::Vote { .. }
        | ReviewCommand::Done { .. }
        | ReviewCommand::Reply { .. }
        | ReviewCommand::Read { .. }
        | ReviewCommand::Diff { .. }
        | ReviewCommand::Verify { .. }
        | ReviewCommand::More { .. }
        | ReviewCommand::Show { .. } => None,
    };
    if let Some(engineers) = engineers {
        roles::check(hc, engineers, space.demo())?;
    }
    let named = "clap should offer only the names the library reads";
    let reviewed = match command {
        ReviewCommand::Start { base, read, .. } => {
            // A reviewer that can't start is refused before the round opens.
            if read {
                reviewer::check_can_read(hc, &space, &space_id, &folder)?;
            }
            let review = review::start(&space, &space_id, &folder, base.as_deref(), run::now())?;
            // A worktree with nothing to review has no round for a reviewer to read.
            if !read || review.round.is_none() {
                review
            } else {
                let reviewer = reviewer::start(hc, &space, &space_id, &folder)?;
                let read = reviewer::Read { review, reviewer };
                let output = render(&read, json, reviewer::Read::to_text);
                return Ok((output, ExitCode::SUCCESS));
            }
        }
        ReviewCommand::Show { .. } => review::show(&space, &space_id, &folder)?,
        ReviewCommand::Finding {
            file,
            line,
            end_line,
            severity,
            summary,
            scenario,
            evidence,
            instances,
            reviewer,
            ..
        } => {
            let assigned = findings::Assigned::own(hc);
            let report = findings::Report {
                reviewer: reviewer_of(&space, &folder, reviewer.as_deref(), assigned.as_ref())?,
                file,
                line,
                end_line,
                severity: severity.parse().expect(named),
                summary,
                failure_scenario: scenario,
                evidence,
                instances,
            };
            let recorded =
                findings::record(&space, &folder, assigned.as_ref(), report, run::now())?;
            let output = render(&recorded, json, findings::Recorded::to_text);
            return Ok((output, ExitCode::SUCCESS));
        }
        ReviewCommand::Vote {
            finding,
            real,
            reason,
            pre_existing,
            ..
        } => {
            let voted = findings::vote(
                &space,
                &folder,
                &finding,
                real,
                &reason,
                pre_existing,
                run::now(),
            )?;
            let output = render(&voted, json, findings::Voted::to_text);
            return Ok((output, ExitCode::SUCCESS));
        }
        ReviewCommand::Reply {
            id,
            wontfix,
            answered,
            will_change,
            note,
            ..
        } => {
            // clap takes exactly one of the four.
            let proposes = if wontfix {
                findings::Proposal::Wontfix
            } else if answered {
                findings::Proposal::Answered
            } else if will_change {
                findings::Proposal::WillChange
            } else {
                findings::Proposal::Fixed
            };
            let replied = findings::reply(&space, &folder, &id, proposes, &note, run::now())?;
            let output = render(&replied, json, findings::Replied::to_text);
            return Ok((output, ExitCode::SUCCESS));
        }
        ReviewCommand::Read {
            submission: Some(id),
            ..
        } => {
            let read = submit::read(&space, &folder, &id)?;
            let output = render(&read, json, submit::Read::to_text);
            return Ok((output, ExitCode::SUCCESS));
        }
        ReviewCommand::Read { ask: Some(id), .. } => {
            let read = ask::read(&space, &folder, &id)?;
            let output = render(&read, json, ask::Read::to_text);
            return Ok((output, ExitCode::SUCCESS));
        }
        ReviewCommand::Read {
            follow_up: Some(id),
            ..
        } => {
            let read = ask::read_follow_up(&space, &folder, &id)?;
            let output = render(&read, json, ask::Read::to_text);
            return Ok((output, ExitCode::SUCCESS));
        }
        ReviewCommand::Ask {
            body,
            file,
            line,
            end_line,
            old,
            round,
            folder: named_folder,
            ..
        } => {
            // A mod runs the CLI in the machine's home folder, so it names the worktree.
            let folder = named_folder.unwrap_or(folder);
            let said = comments::Said {
                round,
                file,
                line,
                end_line,
                side: if old {
                    comments::Side::Old
                } else {
                    comments::Side::New
                },
                body,
            };
            let asked = ask::ask(hc, &space, &space_id, &folder, said, run::now())?;
            let output = render(&asked, json, ask::Asked::to_text);
            return Ok((output, ExitCode::SUCCESS));
        }
        ReviewCommand::Submit {
            verdict,
            body,
            round,
            folder: named_folder,
            ..
        } => {
            // A mod runs the CLI in the machine's home folder, so it names the worktree.
            let folder = named_folder.unwrap_or(folder);
            let said = submit::Said {
                round,
                verdict: verdict.parse().expect(named),
                body,
            };
            let submitted = submit::submit(hc, &space, &space_id, &folder, said, run::now())?;
            let output = render(&submitted, json, submit::Submitted::to_text);
            return Ok((output, ExitCode::SUCCESS));
        }
        ReviewCommand::Mark {
            comment,
            up,
            down,
            question,
            folder: named_folder,
            ..
        } => {
            // A mod runs the CLI in the machine's home folder, so it names the worktree.
            let folder = named_folder.unwrap_or(folder);
            // clap takes exactly one of the four, and `--none` takes the mark off.
            let mark = if up {
                Some(marks::Mark::Up)
            } else if down {
                Some(marks::Mark::Down)
            } else if question {
                Some(marks::Mark::Question)
            } else {
                None
            };
            let marked = marks::give(&space, &folder, &comment, mark, run::now())?;
            let output = render(&marked, json, marks::Marked::to_text);
            return Ok((output, ExitCode::SUCCESS));
        }
        ReviewCommand::FollowUp {
            comment,
            body,
            now,
            remove,
            folder: named_folder,
            ..
        } => {
            // A mod runs the CLI in the machine's home folder, so it names the worktree.
            let folder = named_folder.unwrap_or(folder);
            // clap takes a body unless it takes `--remove`.
            let body = body.unwrap_or_default();
            let output = if remove {
                let removed = follow_ups::remove(&space, &folder, &comment)?;
                render(&removed, json, follow_ups::Followed::to_text)
            } else if now {
                let at = run::now();
                let followed = ask::follow_up(hc, &space, &space_id, &folder, &comment, &body, at)?;
                render(&followed, json, ask::FollowedUp::to_text)
            } else {
                let added = follow_ups::add(&space, &folder, &comment, &body, run::now())?;
                render(&added, json, follow_ups::Followed::to_text)
            };
            return Ok((output, ExitCode::SUCCESS));
        }
        ReviewCommand::Read { round, .. } => {
            let fixes = fixes::read(&space, &folder, round)?;
            let output = render(&fixes, json, fixes::Fixes::to_text);
            return Ok((output, ExitCode::SUCCESS));
        }
        ReviewCommand::Diff {
            round,
            folder: named_folder,
            expand,
            rows,
            ..
        } => {
            // A mod runs the CLI in the machine's home folder, so it names the worktree.
            let folder = named_folder.unwrap_or(folder);
            // A surface reads the JSON, and can't take a diff of any size. A person reads
            // the text, which leaves nothing out.
            let diff = if json {
                diff::of_round_held(
                    &space,
                    &space_id,
                    &folder,
                    round,
                    &expand,
                    &rows,
                    diff::HOLD_OVER,
                )?
            } else {
                diff::of_round(&space, &space_id, &folder, round, &expand)?
            };
            let output = render(&diff, json, diff::Diff::to_text);
            return Ok((output, ExitCode::SUCCESS));
        }
        ReviewCommand::Comment {
            body,
            edit,
            remove,
            file,
            line,
            end_line,
            old,
            round,
            folder: named_folder,
            ..
        } => {
            // A mod runs the CLI in the machine's home folder, so it names the worktree.
            let folder = named_folder.unwrap_or(folder);
            if let Some(id) = remove {
                let changed = comments::remove(&space, &folder, &id)?;
                let output = render(&changed, json, comments::Changed::to_text);
                return Ok((output, ExitCode::SUCCESS));
            }
            let body = body.expect("clap should ask for a body unless a comment is removed");
            if let Some(id) = edit {
                let changed = comments::edit(&space, &folder, &id, &body)?;
                let output = render(&changed, json, comments::Changed::to_text);
                return Ok((output, ExitCode::SUCCESS));
            }
            let said = comments::Said {
                round,
                file,
                line,
                end_line,
                side: if old {
                    comments::Side::Old
                } else {
                    comments::Side::New
                },
                body,
            };
            let commented = comments::add(&space, &folder, said, run::now())?;
            let output = render(&commented, json, comments::Commented::to_text);
            return Ok((output, ExitCode::SUCCESS));
        }
        ReviewCommand::More { .. } => {
            let more = reviewing::more(hc, &space, &space_id, &folder, run::now())?;
            let output = render(&more, json, reviewing::More::to_text);
            return Ok((output, ExitCode::SUCCESS));
        }
        ReviewCommand::Verify { .. } => {
            let asked = reviewing::verifiers_in(&space, &folder)?;
            let verifying = verifier::start(hc, &space, &space_id, &folder, asked)?;
            let output = render(&verifying, json, verifier::Verifying::to_text);
            return Ok((output, ExitCode::SUCCESS));
        }
        ReviewCommand::Done {
            reviewer,
            not_reviewed,
            ..
        } => {
            let assigned = findings::Assigned::own(hc);
            let reviewer = reviewer_of(&space, &folder, reviewer.as_deref(), assigned.as_ref())?;
            let done = findings::done(
                &space,
                &folder,
                assigned.as_ref(),
                reviewer,
                not_reviewed.as_deref(),
                run::now(),
            )?;
            let output = render(&done, json, findings::Finished::to_text);
            return Ok((output, ExitCode::SUCCESS));
        }
    };
    Ok((
        render(&reviewed, json, review::Review::to_text),
        ExitCode::SUCCESS,
    ))
}

/// Which reviewer a command records as: the one `--reviewer` names, or the one its
/// terminal was started as, or `standards`. A name, and `standards` in a terminal that was
/// started as no reviewer, must be one of the round's it records against. A worktree with
/// no review has no round, and the command says so itself.
fn reviewer_of(
    space: &state::Space,
    folder: &std::path::Path,
    named: Option<&str>,
    assigned: Option<&findings::Assigned>,
) -> Result<findings::Reviewer, Error> {
    let in_round = |name: &str| {
        let round = findings::round_of(space, folder, assigned).ok();
        let round = round.as_ref().map(|(worktree, n)| (worktree.as_str(), *n));
        reviewers::named_in(space, round, name)
    };
    match (named, assigned) {
        (Some(name), _) => in_round(name),
        (None, Some(assigned)) => Ok(assigned.reviewer),
        (None, None) => in_round(findings::Reviewer::STANDARDS),
    }
}

fn report_command(hc: &HcCli, command: ReportCommand) -> Result<(String, ExitCode), Error> {
    let root = state::root_from_env()?;
    let at = run::now();
    let mut exit = ExitCode::SUCCESS;
    let (space, json, output) = match command {
        ReportCommand::Render { space, json } => {
            let rendered = report::render(hc, &root, space.as_deref(), at)?;
            if rendered.copy_failed() {
                exit = ExitCode::FAILURE;
            }
            let output = render(&rendered, json, report::Rendered::to_text);
            (space, json, output)
        }
        ReportCommand::On { space, json } => {
            let switched = report::turn_on(hc, &root, space.as_deref(), at)?;
            if switched.copy_failed() {
                exit = ExitCode::FAILURE;
            }
            let output = render(&switched, json, report::Switched::to_text);
            (space, json, output)
        }
        ReportCommand::Off { space, json } => {
            let switched = report::turn_off(hc, &root, space.as_deref(), at)?;
            let output = render(&switched, json, report::Switched::to_text);
            (space, json, output)
        }
        ReportCommand::File {
            path,
            off: _,
            space,
            json,
        } => {
            let set = match path {
                Some(path) => publish_file::set(hc, &root, space.as_deref(), &path, at)?,
                None => publish_file::clear(hc, &root, space.as_deref(), at)?,
            };
            let output = render(&set, json, publish_file::Set::to_text);
            (space, json, output)
        }
        ReportCommand::Artifact {
            url,
            off,
            space,
            json,
        } => {
            let change = match url {
                Some(url) => Change::Url(url),
                None if off => Change::Off,
                None => Change::On,
            };
            let changed = publish_artifact::change(hc, &root, space.as_deref(), change, at)?;
            let output = render(&changed, json, publish_artifact::Changed::to_text);
            (space, json, output)
        }
    };
    // Every report command says first that the space runs a demo, so none can leave it out.
    Ok((with_notice(hc, &root, space.as_deref(), json, output), exit))
}

/// Writes a reflection, and starts a reflector on it when `read` is set.
fn reflect_command(
    hc: &HcCli,
    space: Option<&str>,
    read: bool,
    json: bool,
) -> Result<String, Error> {
    let root = state::root_from_env()?;
    let installed = reflect::Installed::from_env();
    let at = run::now();
    if read {
        let read = reflector::read(hc, &root, space, &installed, at)?;
        return Ok(render(&read, json, reflector::Read::to_text));
    }
    let reflected = reflect::reflect(hc, &root, space, &installed, at)?;
    Ok(render(&reflected, json, reflect::Reflected::to_text))
}

/// Runs a command on a reflection a reflector reads. `None` is a command that has printed its
/// own output, because what it records depends on the output being written.
fn reflection_command(hc: &HcCli, command: ReflectCommand) -> Result<Option<String>, Error> {
    let root = state::root_from_env()?;
    let at = run::now();
    match command {
        ReflectCommand::Show { n, space, json } => {
            if !json {
                show::print(hc, &root, space.as_deref(), n, at, &mut io::stdout())?;
                return Ok(None);
            }
            let shown = show::show(hc, &root, space.as_deref(), n)?;
            Ok(Some(render(&shown, json, show::Shown::to_text)))
        }
        ReflectCommand::Suggest {
            target,
            place,
            summary,
            change,
            learnings,
            digest,
            json,
        } => {
            let note = suggestions::Note {
                target: target.parse().expect("clap should have checked the name"),
                place: &place,
                summary: &summary,
                change: &change,
                learnings: &learnings,
                digest: &digest,
            };
            let suggested = suggestions::suggest(hc, &root, note, at)?;
            Ok(Some(render(
                &suggested,
                json,
                suggestions::Suggested::to_text,
            )))
        }
        ReflectCommand::Done { json } => {
            let finished = suggestions::done(hc, &root, at)?;
            Ok(Some(render(
                &finished,
                json,
                suggestions::Finished::to_text,
            )))
        }
    }
}

/// The reviewers folder in Heelr's config folder.
fn reviewer_files() -> Result<PathBuf, Error> {
    reviewers::folder(settings::file_from_env().as_deref())
}

/// The playbooks folder in Heelr's config folder.
fn playbooks() -> Result<PathBuf, Error> {
    playbook::folder(settings::file_from_env().as_deref())
}

/// The engineer's commands, in the order `heelr --help` lists them, each with its `--help`
/// summary and the audience [`args::AUDIENCE`] gives it.
fn engineers_commands() -> commands::Commands {
    let cli = Cli::command();
    let about = |name: &str| {
        cli.find_subcommand(name)
            .and_then(clap::Command::get_about)
            .map(ToString::to_string)
            .unwrap_or_default()
    };
    let described: Vec<(&str, String, commands::Audience)> = args::AUDIENCE
        .iter()
        .map(|&(name, audience)| (name, about(name), audience))
        .collect();
    commands::Commands::of(
        described
            .iter()
            .map(|(name, about, audience)| (*name, about.as_str(), *audience)),
    )
}

fn render<T: Serialize>(value: &T, json: bool, to_text: impl Fn(&T) -> String) -> String {
    if json {
        serde_json::to_string(value).expect("a report should always serialise as JSON")
    } else {
        to_text(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The diagram the README shows, which AGENTS.md says to keep current.
    const ARCHITECTURE: &str = include_str!("../../../../../assets/architecture.svg");

    /// The diagram of a run's review, which the README shows too.
    const REVIEWS: &str = include_str!("../../../../../assets/reviews.svg");

    #[test]
    fn reviewer_of_takes_the_flag_then_the_terminal_then_the_reviewer() {
        let root = tempfile::tempdir().unwrap();
        let space = state::Space::new(root.path(), "sp1").unwrap();
        let assigned = findings::Assigned {
            review: "work".to_string(),
            round: 1,
            reviewer: findings::Reviewer::Security,
        };

        let reviewers = [
            reviewer_of(&space, root.path(), Some("adversary"), Some(&assigned)).unwrap(),
            reviewer_of(&space, root.path(), Some("standards"), Some(&assigned)).unwrap(),
            reviewer_of(&space, root.path(), None, Some(&assigned)).unwrap(),
            reviewer_of(&space, root.path(), None, None).unwrap(),
        ];

        assert_eq!(
            reviewers,
            [
                findings::Reviewer::Adversary,
                findings::Reviewer::Standards,
                findings::Reviewer::Security,
                findings::Reviewer::Standards
            ]
        );
    }

    #[test]
    fn reviewer_of_refuses_standards_in_a_plain_terminal_when_the_reviews_have_none() {
        let root = tempfile::tempdir().unwrap();
        let space = state::Space::new(root.path(), "sp1").unwrap();
        state::write_whole(&space.playbook(), "---\nreviewers: spec\n---\n").unwrap();

        let error = reviewer_of(&space, root.path(), None, None).unwrap_err();

        assert_eq!(
            error.to_string(),
            "`standards` isn't a reviewer of this space's reviews: they have `spec`"
        );
    }

    #[test]
    fn reviewer_of_refuses_a_name_the_spaces_reviews_do_not_have() {
        let root = tempfile::tempdir().unwrap();
        let space = state::Space::new(root.path(), "sp1").unwrap();

        let error = reviewer_of(&space, root.path(), Some("performance"), None).unwrap_err();

        assert_eq!(
            error.to_string(),
            "`performance` isn't a reviewer of this space's reviews: they have `security`, `adversary`, `standards`"
        );
    }

    /// The diagram of the playbooks Heelr ships, which the README shows too.
    const PLAYBOOKS: &str = include_str!("../../../../../assets/playbooks.svg");

    #[test]
    fn playbooks_diagram_names_every_shipped_playbook_and_its_stages() {
        // Cargo sets the crate's folder when it runs the tests, and `just verify-windows`
        // sets it as Windows sees it. The one fixed at build time is the fallback.
        let crate_dir = std::env::var_os("CARGO_MANIFEST_DIR")
            .map_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")), PathBuf::from);
        let shipped = crate_dir.join("../..").join(playbook::FOLDER);
        let listed = playbook::list(&shipped).unwrap();

        // A stage is a heading such as `## 2. Plan`. The default has none, so it has no row.
        let missing: Vec<String> = listed
            .playbooks
            .iter()
            .filter(|playbook| playbook.guides())
            .flat_map(|playbook| {
                let stages = playbook
                    .text
                    .lines()
                    .filter_map(|line| line.strip_prefix("## "))
                    .filter_map(|heading| heading.split_once(". "))
                    .map(|(_, stage)| format!("{}: {stage}", playbook.name));
                std::iter::once(playbook.name.clone())
                    .chain(stages)
                    .collect::<Vec<_>>()
            })
            .filter(|wanted| {
                // A stage counts only in its own playbook's row, which runs from the
                // playbook's name to the next row's box.
                let (name, stage) = wanted.split_once(": ").unwrap_or((wanted, ""));
                let row = PLAYBOOKS
                    .split_once(&format!(">{name}<"))
                    .map(|(_, after)| after.split("class=\"box").next().unwrap_or(after));
                !row.is_some_and(|row| stage.is_empty() || row.contains(&format!(">{stage}<")))
            })
            .collect();

        assert_eq!(listed.playbooks.len(), 4);
        assert_eq!(
            missing,
            Vec::<String>::new(),
            "assets/playbooks.svg leaves these out"
        );
    }

    #[test]
    fn skill_names_every_command() {
        let command = Cli::command();

        let missing: Vec<&str> = command
            .get_subcommands()
            .map(|subcommand| subcommand.get_name())
            .filter(|name| {
                !SKILL.contains(&format!("`heelr {name}"))
                    && !SKILL.contains(&format!("\nheelr {name}"))
            })
            .collect();

        assert_eq!(
            missing,
            Vec::<&str>::new(),
            "add these commands to skill.md, which `heelr --skill` prints"
        );
    }

    /// The commands of `command` a shell is offered for `typed`, as clap_complete finds them.
    fn completed(mut command: clap::Command, typed: &str) -> Vec<String> {
        let args = ["heelr", typed].map(std::ffi::OsString::from).to_vec();
        let candidates = clap_complete::engine::complete(&mut command, args, 1, None).unwrap();
        let mut offered: Vec<String> = candidates
            .iter()
            .map(|candidate| candidate.get_value().to_string_lossy().into_owned())
            .collect();
        offered.sort();
        offered
    }

    /// The commands of `command` a shell should be offered for `typed`: each visible one
    /// once, by whichever of its name and visible aliases that match sorts first.
    fn expected_completions(command: &clap::Command, typed: &str) -> Vec<String> {
        let mut expected: Vec<String> = command
            .get_subcommands()
            .filter(|subcommand| !subcommand.is_hide_set())
            .filter_map(|subcommand| {
                std::iter::once(subcommand.get_name())
                    .chain(subcommand.get_visible_aliases())
                    .filter(|name| name.starts_with(typed))
                    .min()
                    .map(String::from)
            })
            .collect();
        expected.sort();
        expected
    }

    #[test]
    fn completion_offers_the_commands_that_start_with_what_was_typed() {
        let command = Cli::command();
        let expected = expected_completions(&command, "r");

        let offered = completed(command, "r");

        assert!(expected.contains(&"run".to_string()), "{expected:?}");
        assert_eq!(offered, expected);
    }

    #[test]
    fn completion_offers_a_command_once_when_its_alias_matches_too() {
        let command = clap::Command::new("heelr")
            .subcommand(clap::Command::new("reflect").visible_alias("re"))
            .subcommand(clap::Command::new("run"))
            .subcommand(clap::Command::new("up").visible_alias("rise"))
            .subcommand(clap::Command::new("retired").hide(true));
        let expected = expected_completions(&command, "r");

        let offered = completed(command, "r");

        assert_eq!(offered, ["re", "rise", "run"]);
        assert_eq!(offered, expected);
    }

    #[test]
    fn every_command_has_one_audience_in_the_order_help_lists_them() {
        let command = Cli::command();
        let named: Vec<&str> = command
            .get_subcommands()
            .map(|subcommand| subcommand.get_name())
            .collect();

        let audiences: Vec<&str> = args::AUDIENCE.iter().map(|(name, _)| *name).collect();

        assert_eq!(
            audiences, named,
            "give each command one audience in args::AUDIENCE, in the order of `Command`"
        );
    }

    #[test]
    fn engineers_commands_leave_out_the_ones_only_an_agent_runs() {
        let commands = engineers_commands();

        let names: Vec<&str> = commands
            .commands
            .iter()
            .map(|line| line.command.as_str())
            .collect();

        for agents in ["heelr run", "heelr session", "heelr watch", "heelr news"] {
            assert!(!names.contains(&agents), "{names:?}");
        }
        assert!(names.contains(&"heelr pause"), "{names:?}");
        let up = commands
            .commands
            .iter()
            .find(|line| line.command == "heelr up");
        assert_eq!(
            up.map(|line| line.about.as_str()),
            Some("Start the space's drover and its watcher, unless it already has them")
        );
    }

    /// The commands the diagram leaves out, because they don't explain the architecture.
    /// `heelr --help` lists them. A new command gets a chip in the diagram or a place here.
    const NOT_DRAWN: [&str; 10] = [
        "state", "clean", "doctor", "undock", "session", "settings", "playbook", "reviewer",
        "demo", "watch",
    ];

    /// The diagram from the heading of its `heelr CLI` box on, where the chips are. A word
    /// in an earlier label, such as `watch.jsonl`, isn't a chip.
    fn chips() -> &'static str {
        ARCHITECTURE.split(">heelr CLI<").nth(1).unwrap()
    }

    #[test]
    fn architecture_diagram_draws_every_command_or_leaves_it_out_on_purpose() {
        let command = Cli::command();
        let drawn = |name: &str| chips().contains(&format!(">{name}"));

        let undecided: Vec<&str> = command
            .get_subcommands()
            .map(|subcommand| subcommand.get_name())
            .filter(|name| drawn(name) == NOT_DRAWN.contains(name))
            .collect();
        let unknown: Vec<&str> = NOT_DRAWN
            .into_iter()
            .filter(|name| command.find_subcommand(name).is_none())
            .collect();

        assert_eq!(
            undecided,
            Vec::<&str>::new(),
            "each needs a chip in assets/architecture.svg or a place in NOT_DRAWN, and not both"
        );
        assert_eq!(
            unknown,
            Vec::<&str>::new(),
            "NOT_DRAWN names commands `heelr` doesn't have"
        );
    }

    #[test]
    fn architecture_diagram_lists_the_commands_in_the_order_help_does() {
        let command = Cli::command();
        let chips = chips();

        let places: Vec<(usize, &str)> = command
            .get_subcommands()
            .map(|subcommand| subcommand.get_name())
            .filter_map(|name| Some((chips.find(&format!(">{name}"))?, name)))
            .collect();

        let mut sorted = places.clone();
        sorted.sort_unstable();
        assert_eq!(
            places, sorted,
            "assets/architecture.svg lists the commands in another order than `heelr --help`"
        );
    }

    #[test]
    fn reviews_diagram_names_every_review_command() {
        let command = Cli::command();
        let review = command.find_subcommand("review").unwrap();

        // A command is written whole, or after a dot in a list such as `review show · diff`.
        let missing: Vec<&str> = review
            .get_subcommands()
            .map(|subcommand| subcommand.get_name())
            .filter(|name| {
                !REVIEWS.contains(&format!("review {name}"))
                    && !REVIEWS.contains(&format!("· {name}"))
            })
            .collect();

        assert_eq!(
            missing,
            Vec::<&str>::new(),
            "assets/reviews.svg names none of these `heelr review` commands"
        );
    }

    #[test]
    fn reviews_diagram_names_every_reviewer() {
        let drawn = REVIEWS.to_lowercase();

        let missing: Vec<String> = findings::Reviewer::NAMES
            .into_iter()
            .map(|name| findings::Reviewer::named(name).unwrap().title())
            .filter(|title| !drawn.contains(&format!(">{title}<")))
            .collect();

        assert_eq!(
            missing,
            Vec::<String>::new(),
            "assets/reviews.svg has no box for these reviewers"
        );
    }
}
