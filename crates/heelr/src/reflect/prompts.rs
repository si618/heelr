//! The prompts a space's agents were given, as a reflection names them: the files in the
//! space's state, and the `hc` templates its agents started from.

use std::path::PathBuf;

use super::Installed;
use crate::error::Error;
use crate::git;
use crate::hc::{drover_template, reviewer_template, verifier_template, worker_template};
use crate::stamp;
use crate::state::{Space, names};

/// The prompts of a space. Each path is one that's there.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Prompts {
    /// The space's copy of its playbook.
    pub playbook: Option<PathBuf>,
    /// The space's copy of each reviewer its playbook names.
    pub reviewers: Vec<PathBuf>,
    /// The space's route.
    pub route: Option<PathBuf>,
    /// The brief each run started with.
    pub briefs: Vec<PathBuf>,
    /// The brief of each round's reviewers and verifier, and the findings handed back.
    pub rounds: Vec<PathBuf>,
    /// The `hc` templates the space's agents start from.
    pub templates: Templates,
}

/// The templates a space's agents start from. `hc` gives a template's name and not its
/// file, so their text is read from the `templates/` folder of Heelr's checkout.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Templates {
    pub names: [&'static str; 4],
    /// `None` when Heelr's checkout isn't on the machine.
    pub text: Option<Source>,
}

/// Where the templates' text is.
#[derive(Debug, PartialEq, Eq)]
pub struct Source {
    /// The checkout's `templates/`.
    pub folder: PathBuf,
    /// Whether the installed templates are stamped with the commit `folder` is at. An installed
    /// template edited by hand keeps its stamp, so its text can still differ.
    pub same_commit: bool,
}

/// The folder under a checkout that holds the templates' sources.
const TEMPLATES: &str = "templates";

/// Where `installed` says the templates' text is. It's from the installed templates' commit
/// when each one is stamped with this build's commit, which is the check `heelr doctor` makes,
/// and the checkout still has that commit's `templates/`.
fn source(installed: &Installed) -> Option<Source> {
    let checkout = installed.checkout.as_deref()?;
    let folder = checkout.join(TEMPLATES);
    if !folder.is_dir() {
        return None;
    }
    let same_commit = installed.own.as_ref().is_some_and(|own| {
        // A build from a tree with changes can't be told apart from its commit.
        !own.dirty
            && installed
                .templates
                .as_deref()
                .and_then(|folder| stamp::templates_in(folder).ok())
                .is_some_and(|templates| templates.are_from(own))
            && git::is_as_in(checkout, &own.commit, TEMPLATES).unwrap_or(false)
    });
    Some(Source {
        folder,
        same_commit,
    })
}

/// The prompts `space` holds, with the templates that `installed` leads to.
///
/// # Errors
///
/// Returns [`Error::State`] when the space's reviewers, briefs, or reviews folder can't be read.
pub fn prompts(space: &Space, installed: &Installed) -> Result<Prompts, Error> {
    let there = |path: PathBuf| path.is_file().then_some(path);
    let reviewers_folder = space.reviewers_folder();
    let reviewers = names(&reviewers_folder)?
        .into_iter()
        .filter(|name| name.ends_with(".md"))
        .map(|name| reviewers_folder.join(name))
        .collect();
    let briefs = names(&space.briefs())?
        .into_iter()
        .filter(|name| name.ends_with(".md"))
        .map(|name| space.briefs().join(name))
        .collect();
    let rounds = names(&space.reviews())?
        .into_iter()
        .filter(|name| name.contains(".round-") && name.ends_with(".md"))
        .map(|name| space.reviews().join(name))
        .collect();
    let fake = space.demo().is_some_and(|demo| demo.fake);
    Ok(Prompts {
        playbook: there(space.playbook()),
        reviewers,
        route: there(space.route()),
        briefs,
        rounds,
        templates: Templates {
            names: [
                drover_template(fake),
                worker_template(fake),
                reviewer_template(fake),
                verifier_template(fake),
            ],
            text: source(installed),
        },
    })
}
