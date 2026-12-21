//! `heelr review`.

use std::env;
use std::process::ExitCode;

use heelr::error::Error;
use heelr::hc::HcCli;
use heelr::roles::Command as Checked;
use heelr::{
    ask, comments, diff, findings, fixes, follow_ups, marks, review, reviewer, reviewing, roles,
    run, settings, state, submit, verifier,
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
