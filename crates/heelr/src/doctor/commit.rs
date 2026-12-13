//! The checks that compare the stamp `heelr` was built with: with `main` in the checkout it
//! was built from, and with the templates `just install-templates` installed. A build
//! with no stamp never fails them, because `cargo build` makes one.

use std::path::Path;

use super::{Check, INSTALL_CLI_FIX, Outcome, Report};
use crate::git;
use crate::stamp::{self, Stamp};

/// The branch the checkout's install is compared with.
const MAIN: &str = "main";

/// `report` with the `cli-commit` check: this `heelr`, built from the stamp `own`, has every
/// commit of `main` in the checkout that `just install-cli` recorded beside `program`. It
/// reads the local repository alone, so it says how far behind the last `git pull` the
/// install is. Each fault is a warning, because the CLI works, and might lack a command
/// the templates name.
pub fn with_commit(mut report: Report, own: Option<&Stamp>, program: Option<&Path>) -> Report {
    report.push(check_commit(own, program));
    report
}

fn check_commit(own: Option<&Stamp>, program: Option<&Path>) -> Check {
    let id = "cli-commit";
    let warn = |summary: String, fix: &str| Check {
        id,
        outcome: Outcome::Warn,
        summary,
        fix: Some(fix.to_string()),
    };
    let Some(own) = own else {
        return warn(
            "this heelr has no stamp, because `just install-cli` didn't build it, so it isn't compared with main"
                .to_string(),
            INSTALL_CLI_FIX,
        );
    };
    let built = if own.dirty {
        format!(
            "this heelr is built from {} with uncommitted changes, so it can't be told apart from that commit",
            own.short()
        )
    } else {
        format!("this heelr is built from {}", own.short())
    };
    let fix = if own.dirty {
        "commit the changes, then run `just install-cli`"
    } else {
        INSTALL_CLI_FIX
    };
    let Some(checkout) = program.and_then(stamp::checkout_of) else {
        return warn(
            format!(
                "{built}, and no {} beside it names the checkout it came from",
                stamp::CHECKOUT_FILE
            ),
            INSTALL_CLI_FIX,
        );
    };
    let place = checkout.display();
    // git fails to start in a folder that isn't there, which would read as a missing git.
    if !checkout.is_dir() {
        return warn(
            format!(
                "{built}, and the checkout {place} that {} names is gone",
                stamp::CHECKOUT_FILE
            ),
            "run `just install-cli` in a checkout that's still there",
        );
    }
    let main = match git::commit(&checkout, MAIN) {
        Ok(Some(main)) => main,
        Ok(None) => return warn(format!("{built}, and {place} has no branch {MAIN}"), fix),
        Err(error) => {
            return warn(
                format!("{built}, and {MAIN} in {place} wasn't read: {error}"),
                fix,
            );
        }
    };
    let past = match git::commit(&checkout, &own.commit) {
        Ok(Some(_)) => git::commits_past(&checkout, &own.commit, &main),
        Ok(None) => {
            return warn(
                format!(
                    "{built}, which {place} doesn't hold, so it isn't compared with {MAIN} there"
                ),
                fix,
            );
        }
        Err(error) => Err(error),
    };
    let short = &main[..main.len().min(own.short().len())];
    match past {
        Err(error) => warn(
            format!("{built}, and {MAIN} in {place} wasn't compared with it: {error}"),
            fix,
        ),
        Ok(0) if own.dirty => warn(
            format!("{built}, and {MAIN} in {place} has no commit past it"),
            fix,
        ),
        Ok(0) => Check {
            id,
            outcome: Outcome::Ok,
            summary: format!("{built}, and {MAIN} in {place} has no commit past it"),
            fix: None,
        },
        Ok(commits) => warn(
            format!(
                "{built}, and {MAIN} in {place} is at {short}, {commits} {} past it",
                if commits == 1 { "commit" } else { "commits" }
            ),
            fix,
        ),
    }
}

/// `report` with the `templates` check: the folder herdr-core reads holds each template
/// this `heelr` starts, and each holds the stamp this `heelr` was built with. A missing
/// template stops `heelr up` or a run, and one from another commit can name a command this
/// `heelr` doesn't have. `folder` is `None` when no environment variable names a home
/// folder. A build with no stamp is still checked for missing templates.
pub fn with_templates(mut report: Report, own: Option<&Stamp>, folder: Option<&Path>) -> Report {
    report.push(check_templates(own, folder));
    report
}

fn check_templates(own: Option<&Stamp>, folder: Option<&Path>) -> Check {
    let id = "templates";
    let fix = "just install-templates";
    let warn = |summary: String, fix: &str| Check {
        id,
        outcome: Outcome::Warn,
        summary,
        fix: Some(fix.to_string()),
    };
    let Some(folder) = folder else {
        return warn(
            "no environment variable names the folder herdr-core reads templates from".to_string(),
            fix,
        );
    };
    let place = folder.display();
    let templates = match stamp::templates_in(folder) {
        Ok(templates) => templates,
        Err(error) => {
            return warn(
                format!("the templates in {place} weren't read: {error}"),
                fix,
            );
        }
    };
    if templates.found.is_empty() {
        return warn(format!("no Heelr template is in {place}"), fix);
    }
    let mut faults = Vec::new();
    if !templates.missing.is_empty() {
        let one = templates.missing.len() == 1;
        faults.push(format!(
            "the {} {} {} in {place}",
            if one { "template" } else { "templates" },
            templates.missing.join(", "),
            if one { "isn't" } else { "aren't" }
        ));
    }
    let Some(own) = own else {
        return match faults.pop() {
            Some(missing) => warn(missing, fix),
            None => Check {
                id,
                outcome: Outcome::Ok,
                summary: format!(
                    "the {} Heelr templates are in {place}, and this heelr has no stamp, so they weren't compared with it",
                    templates.found.len()
                ),
                fix: None,
            },
        };
    };
    // The templates that differ, grouped by the stamp they hold, so one install from
    // another commit reads as one group and not one line for each template.
    let mut groups: Vec<(Option<&Stamp>, Vec<&str>)> = Vec::new();
    for (name, stamp) in templates
        .found
        .iter()
        .filter(|(_, stamp)| stamp.as_ref() != Some(own))
    {
        match groups.iter_mut().find(|(held, _)| *held == stamp.as_ref()) {
            Some((_, names)) => names.push(name),
            None => groups.push((stamp.as_ref(), vec![name])),
        }
    }
    let stale = !groups.is_empty();
    faults.extend(groups.iter().map(|(stamp, names)| {
        let one = names.len() == 1;
        let noun = if one { "template" } else { "templates" };
        let names = names.join(", ");
        match stamp {
            Some(stamp) => format!(
                "the {noun} {names} {} from {stamp}",
                if one { "is" } else { "are" }
            ),
            None => format!(
                "the {noun} {names} {} no commit",
                if one { "names" } else { "name" }
            ),
        }
    }));
    if stale {
        return warn(
            format!("{}, and this heelr is from {own}", faults.join("; ")),
            "run `just install-cli` and `just install-templates` from the same checkout",
        );
    }
    if let Some(missing) = faults.pop() {
        return warn(missing, fix);
    }
    Check {
        id,
        outcome: Outcome::Ok,
        summary: format!(
            "the {} Heelr templates in {place} are from {own}, as this heelr is",
            templates.found.len()
        ),
        fix: None,
    }
}
