//! The `.heelr.json` a review reads, from the commit a round's rules come from, and the model
//! it gives a review's agents. The work under review can't choose its own reviewer.

use std::path::{Path, PathBuf};

use crate::checks;
use crate::fixes;
use crate::git;
use crate::profile::Runs;
use crate::review::Round;
use crate::run;
use crate::settings::{self, Key};
use crate::state::Space;

/// What the agent that `key` names runs for `round`, with the repository's say from
/// [`of_round`].
pub(crate) fn runs_on(space: &Space, round: &Round, key: Key) -> anyhow::Result<Runs> {
    settings::runs(space, key, || of_round(space, round), run::now())
}

/// The text of the `.heelr.json` nearest the folder at `prefix` in the commit `base`, with
/// the name an error gives it.
pub(crate) fn nearest(
    root: &Path,
    prefix: &str,
    base: &str,
) -> anyhow::Result<Option<(String, PathBuf)>> {
    let folders: Vec<&str> = prefix.split('/').filter(|part| !part.is_empty()).collect();
    for depth in (0..=folders.len()).rev() {
        let mut path = folders[..depth].join("/");
        if !path.is_empty() {
            path.push('/');
        }
        path.push_str(checks::FILE);
        if let Some(lines) = git::lines(root, base, &path)? {
            let shown = PathBuf::from(format!("{base}:{path}"));
            return Ok(Some((lines.join("\n"), shown)));
        }
    }
    Ok(None)
}

/// The text of the `.heelr.json` that's nearest the folder the worktree's run was last
/// delivered in, in the commit the rules of `round` come from, with the name an error gives
/// it. That's the review's base, or a newer commit of a base branch the run merged in.
pub(crate) fn of_round(space: &Space, round: &Round) -> anyhow::Result<Option<(String, PathBuf)>> {
    let folder = fixes::last_folder(space, &round.root)?;
    let prefix = folder
        .and_then(|folder| git::locate(&folder).ok())
        .map_or_else(String::new, |(_, prefix)| prefix);
    nearest(&round.root, &prefix, &round.rules_from(space)?)
}
