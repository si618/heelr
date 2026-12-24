//! The names Heelr gives `hc`: the labels it puts on a terminal, and the templates it starts.

/// The label on every terminal a demo started. Its value is when that demo started.
pub const DEMO_LABEL: &str = "heelr.demo";
/// The label on a reflector that `heelr demo end` started. Its value is when that demo
/// started, which names the kept folder it reads.
pub const KEPT_DEMO_LABEL: &str = "heelr.kept-demo";
/// The id of the space a demo with real agents runs in, which is the demo's alone. The
/// Herdr app makes a space for a `herdr.space` label it doesn't know, and closes it with
/// its last terminal.
pub const DEMO_SPACE: &str = "heelr-demo";
/// The id of the space a demo with fake agents runs in, so the app tells the two apart.
pub const FAKE_DEMO_SPACE: &str = "heelr-demo-fake";

/// The id of the space a demo runs in: [`FAKE_DEMO_SPACE`] when its agents are fake.
pub const fn demo_space(fake: bool) -> &'static str {
    if fake { FAKE_DEMO_SPACE } else { DEMO_SPACE }
}

/// The ids of the spaces a demo can run in.
pub const DEMO_SPACES: [&str; 2] = [DEMO_SPACE, FAKE_DEMO_SPACE];

/// The label Herdr puts on a terminal to say which space shows it.
pub const SPACE_LABEL: &str = "herdr.space";
/// The label the Herdr app puts on a terminal it shows, to say where: the space's name, then
/// ` / `, then the tab's name, such as `Heelr / 1`. It's the one place the CLI can read a
/// space's name.
pub const WHERE_LABEL: &str = "where";
/// The label Heelr puts on a space's watcher, to name the space it watches. A watcher
/// carries no `herdr.space`, because the Herdr app gives a tab to every live terminal that
/// has one and no pane.
pub const WATCHED_LABEL: &str = "heelr.space";
/// The label a space's watcher puts on its own terminal when it starts, to the commit its
/// `heelr` was built from, as [`crate::stamp::Stamp::label`] writes it, or `none` for a build
/// without a stamp. `heelr doctor` compares it with the installed `heelr`. A watcher that
/// started before 2026-12-16 carries none.
pub const BUILD_LABEL: &str = "heelr.build";
/// The label Heelr puts on a terminal it started, to say what the terminal is for.
pub const ROLE_LABEL: &str = "heelr.role";
/// The label that names the profile `heelr start` runs in a terminal. A terminal without one
/// runs [`crate::profile::DEFAULT`].
pub const AGENT_LABEL: &str = "heelr.agent";
/// The label that names the model `heelr start` gives the terminal's agent. A terminal
/// without one runs the agent's own default.
pub const MODEL_LABEL: &str = "heelr.model";
/// The label Heelr puts on a worker, to name the run it's doing.
pub const RUN_LABEL: &str = "heelr.run";
/// The label Heelr puts on a worker it starts again, to name the agent session the worker
/// resumes. `heelr start` reads it in the worker's terminal.
pub const SESSION_LABEL: &str = "heelr.session";
/// The label Heelr puts on a round's reviewer, to name the review it reads: the worktree's
/// name.
pub const REVIEW_LABEL: &str = "heelr.review";
/// The label Heelr puts on a round's reviewer, to say which one it is, by its name. Its
/// `heelr.role` is `reviewer`, so whatever follows a reviewer follows it. Until 2026-12-15
/// only a reviewer a playbook named carried it.
pub const REVIEWER_LABEL: &str = "heelr.reviewer";
/// The label Heelr puts on a round's reviewer, to name the round it was started for. A later
/// round can open while a verifier still judges an earlier one.
pub const ROUND_LABEL: &str = "heelr.round";
/// The label Heelr puts on a reflector, to name the reflection it reads by its number.
pub const REFLECTION_LABEL: &str = "heelr.reflection";
/// The label `heelr run done` sets on a worker before it ends the worker's terminal, to the
/// time of the run's `done` news. `hc` keeps a finished terminal's labels for a day, so a
/// watcher that starts after `heelr clean` removed that news still knows the run is over.
/// `heelr down --drover` sets it on a drover before it ends it, to the time it ran, so a
/// watcher that starts later makes no news of that drover's end.
pub const DONE_LABEL: &str = "heelr.done";
/// The label `heelr run status` sets on a worker to the time of its last report. Setting
/// it makes `hc` send the watcher a `labels` event, so nothing polls the progress log.
pub const PROGRESS_LABEL: &str = "heelr.progress";
/// The label `heelr review send` and `heelr review approve` set on the space's drover when
/// they record a verdict for the watcher: the review, the submission's id, and its time, so each verdict has a
/// value of its own. Setting it makes `hc` send the watcher a `labels` event, so
/// the drover hears of the verdict without waiting for a heartbeat.
pub const VERDICT_LABEL: &str = "heelr.verdict";

/// The `hc` template a worker starts from, installed by `just install-templates`.
pub const WORKER_TEMPLATE: &str = "heelr-worker";
/// The `hc` template the drover starts from, installed by `just install-templates`.
pub const DROVER_TEMPLATE: &str = "heelr-drover";
/// The `hc` template a round's reviewer starts from, installed by `just install-templates`.
pub const REVIEWER_TEMPLATE: &str = "heelr-reviewer";
/// The `hc` template a round's verifier starts from, installed by `just install-templates`.
pub const VERIFIER_TEMPLATE: &str = "heelr-verifier";
/// The `hc` template a reflector starts from, installed by `just install-templates`.
pub const REFLECTOR_TEMPLATE: &str = "heelr-reflector";
/// The template a worker starts from when its agent is `heelr-fake-agent`.
pub const FAKE_WORKER_TEMPLATE: &str = "heelr-fake-worker";
/// The template the drover starts from when its agent is `heelr-fake-agent`.
pub const FAKE_DROVER_TEMPLATE: &str = "heelr-fake-drover";

/// The template a round's reviewer starts from when its agent is `heelr-fake-agent`.
pub const FAKE_REVIEWER_TEMPLATE: &str = "heelr-fake-reviewer";
/// The template a round's verifier starts from when its agent is `heelr-fake-agent`.
pub const FAKE_VERIFIER_TEMPLATE: &str = "heelr-fake-verifier";
/// The template a reflector starts from when its agent is `heelr-fake-agent`.
pub const FAKE_REFLECTOR_TEMPLATE: &str = "heelr-fake-reflector";

/// Every template this `heelr` starts, which are the ones `templates/` ships.
pub const TEMPLATES: [&str; 10] = [
    WORKER_TEMPLATE,
    DROVER_TEMPLATE,
    REVIEWER_TEMPLATE,
    VERIFIER_TEMPLATE,
    REFLECTOR_TEMPLATE,
    FAKE_WORKER_TEMPLATE,
    FAKE_DROVER_TEMPLATE,
    FAKE_REVIEWER_TEMPLATE,
    FAKE_VERIFIER_TEMPLATE,
    FAKE_REFLECTOR_TEMPLATE,
];

/// The template a round's reviewer starts from. `fake` chooses the one that needs no model.
pub const fn reviewer_template(fake: bool) -> &'static str {
    if fake {
        FAKE_REVIEWER_TEMPLATE
    } else {
        REVIEWER_TEMPLATE
    }
}

/// The template a round's verifier starts from. `fake` chooses the one that needs no model.
pub const fn verifier_template(fake: bool) -> &'static str {
    if fake {
        FAKE_VERIFIER_TEMPLATE
    } else {
        VERIFIER_TEMPLATE
    }
}

/// The template a reflector starts from. `fake` chooses the one that needs no model.
pub const fn reflector_template(fake: bool) -> &'static str {
    if fake {
        FAKE_REFLECTOR_TEMPLATE
    } else {
        REFLECTOR_TEMPLATE
    }
}

/// The template a worker starts from. `fake` chooses the one that needs no model.
pub const fn worker_template(fake: bool) -> &'static str {
    if fake {
        FAKE_WORKER_TEMPLATE
    } else {
        WORKER_TEMPLATE
    }
}

/// The template the drover starts from. `fake` chooses the one that needs no model.
pub const fn drover_template(fake: bool) -> &'static str {
    if fake {
        FAKE_DROVER_TEMPLATE
    } else {
        DROVER_TEMPLATE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates_names_each_template_the_repository_ships() {
        let folder = crate::playbook::fixture::checkout().join("templates");
        let mut shipped: Vec<String> = std::fs::read_dir(folder)
            .unwrap()
            .filter_map(|entry| {
                let name = entry.unwrap().file_name().into_string().unwrap();
                name.strip_suffix(".md").map(str::to_string)
            })
            .collect();
        shipped.sort();

        let mut named = TEMPLATES.map(str::to_string).to_vec();
        named.sort();

        assert_eq!(named, shipped);
    }

    #[test]
    fn demo_space_gives_a_demo_with_fake_agents_a_space_of_its_own() {
        let real = demo_space(false);

        let fake = demo_space(true);

        assert_eq!(real, "heelr-demo");
        assert_eq!(fake, "heelr-demo-fake");
    }
}
