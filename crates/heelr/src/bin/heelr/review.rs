//! `heelr review`.

use std::env;
use std::process::ExitCode;

use heelr::error::Error;
use heelr::hc::HcCli;
use heelr::roles::Command as Checked;
use heelr::{
    ask, comments, decisions, diff, findings, finish, fixes, pr, replies, review, reviewer,
    reviewing, roles, run, settings, state, submit, verifier,
};

use crate::args::ReviewCommand;
use crate::support::render;

/// Runs a `heelr review` command.
pub(crate) fn command(hc: &HcCli, command: ReviewCommand) -> anyhow::Result<(String, ExitCode)> {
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
        | ReviewCommand::Decide { .. }
        | ReviewCommand::Open { .. }
        | ReviewCommand::Finish { .. }
        | ReviewCommand::Send { .. }
        | ReviewCommand::Approve { .. }
        | ReviewCommand::Verify { .. }
        | ReviewCommand::Show { .. } => None,
    };
    if let Some(agent) = agent {
        roles::check(hc, agent, None)?;
    }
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
        | ReviewCommand::Decide { space, json, .. }
        | ReviewCommand::Open { space, json, .. }
        | ReviewCommand::Finish { space, json, .. }
        | ReviewCommand::Send { space, json, .. }
        | ReviewCommand::Approve { space, json, .. }
        | ReviewCommand::Verify { space, json }
        | ReviewCommand::Show { space, json } => (space.as_deref(), *json),
    };
    let named_folder = match &command {
        ReviewCommand::Diff { folder, .. }
        | ReviewCommand::Comment { folder, .. }
        | ReviewCommand::Ask { folder, .. }
        | ReviewCommand::Decide { folder, .. }
        | ReviewCommand::Open { folder, .. }
        | ReviewCommand::Finish { folder, .. }
        | ReviewCommand::Send { folder, .. }
        | ReviewCommand::Approve { folder, .. } => folder.as_deref(),
        ReviewCommand::Start { .. }
        | ReviewCommand::Finding { .. }
        | ReviewCommand::Vote { .. }
        | ReviewCommand::Done { .. }
        | ReviewCommand::Reply { .. }
        | ReviewCommand::Read { .. }
        | ReviewCommand::Verify { .. }
        | ReviewCommand::Show { .. } => None,
    };
    // A pull request's review is in Reavr's folder, whichever space this runs in or names.
    let named_space = space;
    let kept = pr::state_of(named_folder.unwrap_or(&folder))?;
    let is_pull = kept.is_some();
    let (space_id, space) = match kept {
        Some(kept) => (pr::SPACE_ID.to_string(), kept),
        None => {
            let id = heelr::hc::space_of(hc, named_space)?;
            let space = state::Space::new(&state::root_from_env()?, &id)?;
            (id, space)
        }
    };
    let space = space.with_settings(settings::file_from_env());
    // The engineer's command needs the space, whose demo's fake drover stands in for them.
    let engineers = match &command {
        ReviewCommand::Start { include, .. } if !include.is_empty() => Some(Checked::ReviewInclude),
        ReviewCommand::Comment { .. } => Some(Checked::ReviewComment),
        ReviewCommand::Ask { .. } => Some(Checked::ReviewAsk),
        ReviewCommand::Decide { .. } => Some(Checked::ReviewDecide),
        ReviewCommand::Open { .. } => Some(Checked::ReviewOpen),
        ReviewCommand::Send { .. } => Some(Checked::ReviewSend),
        ReviewCommand::Approve { .. } => Some(Checked::ReviewApprove),
        ReviewCommand::Start { .. }
        | ReviewCommand::Finding { .. }
        | ReviewCommand::Vote { .. }
        | ReviewCommand::Done { .. }
        | ReviewCommand::Reply { .. }
        | ReviewCommand::Read { .. }
        | ReviewCommand::Diff { .. }
        | ReviewCommand::Finish { .. }
        | ReviewCommand::Verify { .. }
        | ReviewCommand::Show { .. } => None,
    };
    // The drover's role, when it records for the engineer what they decided.
    let relays = match engineers {
        Some(engineers) => roles::check(hc, engineers, space.demo())?.is_some(),
        None => false,
    };
    // The drover records in its own space's reviews alone.
    if relays {
        if is_pull {
            return Err(Error::RelayPull.into());
        }
        heelr::hc::own_space_of(hc, named_space, Checked::ReviewDecide.name())?;
    }
    let named = "clap should offer only the names the library reads";
    let reviewed = match command {
        ReviewCommand::Start {
            base,
            include,
            read,
            ..
        } => {
            // A reviewer that can't start is refused before the round opens.
            if read {
                reviewer::check_can_read(hc, &space, &space_id, &folder)?;
            }
            let review = review::start_with(
                &space,
                &space_id,
                &folder,
                base.as_deref(),
                &include,
                run::now(),
            )?;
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
        ReviewCommand::Show { .. } => {
            let mut review = review::show(&space, &space_id, &folder)?;
            if let Some(standing) = &mut review.standing {
                standing.ask(hc, &space_id, run::now());
            }
            review
        }
        ReviewCommand::Finding {
            file,
            line,
            end_line,
            severity,
            summary,
            scenario,
            evidence,
            instances,
            not_same,
            reviewer,
            ..
        } => {
            let assigned = findings::Assigned::own(hc);
            let report = findings::Report {
                reviewer: findings::reviewer_of(
                    &space,
                    &folder,
                    reviewer.as_deref(),
                    assigned.as_ref(),
                )?,
                file,
                line,
                end_line,
                severity: severity.parse().expect(named),
                summary,
                failure_scenario: scenario,
                evidence,
                instances,
                not_same,
                marked: replies::marked,
            };
            let recorded =
                findings::record(&space, &folder, assigned.as_ref(), report, run::now())?;
            let output = render(&recorded, json, findings::Recorded::to_text);
            return Ok((output, ExitCode::SUCCESS));
        }
        ReviewCommand::Vote {
            finding,
            real,
            cant_tell,
            reason,
            pre_existing,
            same_as,
            ..
        } => {
            let vote = findings::Vote {
                finding,
                at: run::now(),
                real,
                unsure: cant_tell,
                reason,
                pre_existing,
                same_as,
            };
            let voted = findings::cast(&space, &folder, vote)?;
            let output = render(&voted, json, findings::Voted::to_text);
            return Ok((output, ExitCode::SUCCESS));
        }
        ReviewCommand::Reply {
            id,
            wontfix,
            answered,
            will_change,
            note,
            commit,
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
            let replied = replies::reply(
                &space,
                &folder,
                &id,
                proposes,
                &note,
                commit.as_deref(),
                run::now(),
            )?;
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
        ReviewCommand::Ask {
            on,
            answer,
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
                body: body.unwrap_or_default(),
                action: decisions::Action::Fix,
                kind: None,
            };
            let asked = ask::ask(
                hc,
                &space,
                &space_id,
                &folder,
                on.as_deref().map(|id| decisions::On { id, read: answer }),
                said,
                run::now(),
            )?;
            let output = render(&asked, json, ask::Asked::to_text);
            return Ok((output, ExitCode::SUCCESS));
        }
        ReviewCommand::Decide {
            id,
            fix,
            leave,
            note,
            passed_on,
            kind,
            answer,
            folder: named_folder,
            ..
        } => {
            let folder = named_folder.unwrap_or(folder);
            // clap takes exactly one of the three, and `--undo` takes a decision back.
            let action = if fix {
                Some(decisions::Action::Fix)
            } else if leave {
                Some(decisions::Action::Leave)
            } else {
                None
            };
            if relays {
                let words = note.filter(|note| !note.trim().is_empty());
                let (Some(action), Some(words), None, None) = (action, words, kind, answer) else {
                    return Err(Error::RelayOptions.into());
                };
                let relay = decisions::Relay {
                    action,
                    words,
                    passed_on,
                };
                let relayed = decisions::relay(&space, &folder, &id, &relay, run::now())?;
                let output = render(&relayed, json, decisions::Relays::to_text);
                return Ok((output, ExitCode::SUCCESS));
            }
            if passed_on {
                return Err(Error::PassedOn.into());
            }
            let choice = action.map(|action| (action, note, kind));
            let on = decisions::On {
                id: &id,
                read: answer,
            };
            let decided = decisions::decide(&space, &folder, on, choice, run::now())?;
            let output = render(&decided, json, decisions::Decided::to_text);
            return Ok((output, ExitCode::SUCCESS));
        }
        ReviewCommand::Open {
            id,
            answer,
            folder: named_folder,
            ..
        } => {
            let folder = named_folder.unwrap_or(folder);
            let on = decisions::On {
                id: &id,
                read: answer,
            };
            let opened = decisions::open(&space, &folder, on, run::now())?;
            let output = render(&opened, json, decisions::Decided::to_text);
            return Ok((output, ExitCode::SUCCESS));
        }
        ReviewCommand::Finish {
            folder: named_folder,
            ..
        } => {
            let list = finish::asked(
                hc,
                &space,
                &space_id,
                &named_folder.unwrap_or(folder),
                run::now(),
            )?;
            let output = render(&list, json, finish::List::to_text);
            return Ok((output, ExitCode::SUCCESS));
        }
        ReviewCommand::Send {
            seen,
            folder: named_folder,
            ..
        } => {
            let folder = named_folder.unwrap_or(folder);
            let verdict = submit::Verdict::Send;
            let sent = submit::submit(hc, &space, &space_id, &folder, verdict, &seen, run::now)?;
            let output = render(&sent, json, submit::Submitted::to_text);
            return Ok((output, ExitCode::SUCCESS));
        }
        ReviewCommand::Approve {
            anyway,
            seen,
            folder: named_folder,
            ..
        } => {
            let folder = named_folder.unwrap_or(folder);
            let verdict = if anyway {
                submit::Verdict::ApproveAnyway
            } else {
                submit::Verdict::Approve
            };
            let sent = submit::submit(hc, &space, &space_id, &folder, verdict, &seen, run::now)?;
            let output = render(&sent, json, submit::Submitted::to_text);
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
            let mut diff = if json {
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
            diff.ask(hc, run::now());
            let output = render(&diff, json, diff::Diff::to_text);
            return Ok((output, ExitCode::SUCCESS));
        }
        ReviewCommand::Comment {
            body,
            edit,
            remove,
            leave,
            kind,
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
                action: if leave {
                    decisions::Action::Leave
                } else {
                    decisions::Action::Fix
                },
                kind,
            };
            let commented = comments::add(&space, &folder, said, run::now())?;
            let output = render(&commented, json, comments::Commented::to_text);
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
            let reviewer =
                findings::reviewer_of(&space, &folder, reviewer.as_deref(), assigned.as_ref())?;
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
