//! The prompts a space's agents were given, as a reflection names them: the files in the
//! space's state, and the `hc` templates its agents started from.

use std::path::PathBuf;

use crate::error::Error;
use crate::hc::{drover_template, reviewer_template, verifier_template, worker_template};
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
    /// The `hc` templates the space's agents start from. `hc` gives a template's name and
    /// not its file, so these are names.
    pub templates: [&'static str; 4],
}

/// The prompts `space` holds.
pub fn prompts(space: &Space) -> Result<Prompts, Error> {
    let there = |path: PathBuf| path.is_file().then_some(path);
    let reviewers_folder = space.dir().join("reviewers");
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
        templates: [
            drover_template(fake),
            worker_template(fake),
            reviewer_template(fake),
            verifier_template(fake),
        ],
    })
}
