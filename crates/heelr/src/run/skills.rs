//! Whether a run's brief says which of its playbook's skills the worker loads. A skill belongs
//! to a stage, and only the drover knows the run's stage, so this warns and decides nothing.

use std::fs;
use std::path::Path;

use super::{Started, template_of};
use crate::skills::{self, Places, Skills};
use crate::stamp;
use crate::state::{Platform, Space};

/// How the line of a brief starts that names the skills to load, split by commas, or `none`.
/// `templates/heelr-drover.md` shows the drover the same line.
const LINE: &str = "Skills to load first:";

/// The skills of `playbook` that a [`LINE`] of `brief` names, or `None` when one says that no
/// skill applies. A name anywhere else counts for nothing, because many are ordinary words.
fn named_in(brief: &str, playbook: &[String]) -> Option<Vec<String>> {
    let mut found = Vec::new();
    for line in brief.lines() {
        let line = line.replace(['*', '`'], "");
        let Some(names) = line
            .trim_start_matches(['-', ' ', '\t'])
            .strip_prefix(LINE)
            .map(|rest| rest.trim().trim_end_matches('.'))
        else {
            continue;
        };
        let mut words = names.split(|c: char| c.is_whitespace() || ",.;:".contains(c));
        if words
            .next()
            .is_some_and(|word| word.eq_ignore_ascii_case("none"))
        {
            return None;
        }
        // Claude Code lists a plugin's skill as `<plugin>:<skill>`.
        let names = names.split(',').filter_map(|name| name.rsplit(':').next());
        found.extend(
            names
                .map(|name| name.trim().to_string())
                .filter(|name| playbook.contains(name)),
        );
    }
    Some(found)
}

/// The warning for the run `started` in `space`, when the worker can load skills that the
/// space's playbook names and the brief names none of those. `None` also when that can't be told.
fn warning(
    space: &Space,
    started: &Started,
    templates: Option<&Path>,
    places: &Places,
) -> Option<String> {
    let skills = skills::of_template(space, template_of(space), templates, places)?;
    let Skills::Checked { named, unavailable } = skills else {
        return None;
    };
    let brief = named_in(&fs::read_to_string(&started.brief).ok()?, &named)?;
    let mut can = named;
    can.retain(|skill| unavailable.iter().all(|it| it.skill != *skill));
    if can.is_empty() || brief.iter().any(|skill| can.contains(skill)) {
        return None;
    }
    let wrong = if brief.is_empty() {
        format!("the brief has no line `{LINE} <names>` that names a skill of the space's playbook")
    } else {
        let why: Vec<String> = unavailable
            .iter()
            .filter(|it| brief.contains(&it.skill))
            .map(ToString::to_string)
            .collect();
        format!(
            "of the playbook's skills, the brief names only ones the worker might not load: {}",
            why.join("; ")
        )
    };
    let warning = format!("{wrong}. The worker can load `{}`", can.join("`, `"));
    // It has no brief yet, or its terminal has ended, so there's nobody to send a skill to.
    if !started.task_sent {
        return Some(warning);
    }
    Some(format!(
        "{warning}. Send it the ones its stage needs: `hc send {} 'Load these skills before you go on: <names>'`. When none applies, send nothing, and give such a brief the line `{LINE} none`",
        started.address
    ))
}

/// `started`, with the warning its brief needs. The templates folder and Claude Code's folders
/// are the ones this process's environment gives, for a worker in the folder it started in.
pub fn checked_from_env(root: &Path, started: Started) -> Started {
    let folder = started.worktree.as_ref().map(|made| made.folder.clone());
    let templates = stamp::templates_folder(Platform::current(), |name| std::env::var_os(name));
    let skills_warning = Space::new(root, &started.space)
        .ok()
        .zip(skills::places_from_env(folder))
        .and_then(|(space, places)| warning(&space, &started, templates.as_deref(), &places));
    Started {
        skills_warning,
        ..started
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use tempfile::TempDir;

    use super::*;

    const PLAYBOOK: &str = "---\nskills: plan, testing, tdd\n---\n\n# A playbook\n";
    const CLAUDE: &str = "---\ncommand: heelr start\n---\n";
    const PI: &str = "---\ncommand: pi --model x\n---\n";

    /// A space with a run that has started, the templates folder, and Claude Code's folders.
    struct Home {
        dir: TempDir,
        space: Space,
        started: Started,
    }

    impl Home {
        /// A space on [`PLAYBOOK`] whose worker runs Claude Code, with `installed` its skills.
        fn new(installed: &[&str]) -> Self {
            let dir = TempDir::new().unwrap();
            let space = Space::new(&dir.path().join("state"), "sp1").unwrap();
            let started = Started {
                run: "fix-anchors".to_string(),
                space: "sp1".to_string(),
                address: "t99".to_string(),
                brief: space.brief("fix-anchors"),
                task_sent: true,
                reason: None,
                worktree: None,
                skills_warning: None,
            };
            let home = Self {
                dir,
                space,
                started,
            };
            write(&home.space.playbook(), PLAYBOOK);
            home.template("heelr-worker", CLAUDE);
            fs::create_dir_all(home.dir.path().join("work").join(".git")).unwrap();
            for skill in installed {
                let skills = home.dir.path().join("claude").join("skills");
                write(&skills.join(skill).join("SKILL.md"), "A skill.\n");
            }
            home
        }

        fn templates(&self) -> PathBuf {
            self.dir.path().join("templates")
        }

        fn template(&self, name: &str, text: &str) {
            write(&self.templates().join(format!("{name}.md")), text);
        }

        /// The warning for a run with the brief `brief`.
        fn warning(&self, brief: &str) -> Option<String> {
            write(&self.started.brief, brief);
            let places = Places {
                config: Some(self.dir.path().join("claude")),
                plugins: Some(self.dir.path().join("plugins")),
                start: self.dir.path().join("work"),
                home: None,
                windows: false,
            };
            warning(&self.space, &self.started, Some(&self.templates()), &places)
        }
    }

    fn write(file: &Path, text: &str) {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }

    #[test]
    fn warning_lists_the_skills_the_worker_can_load_when_the_brief_names_none() {
        let home = Home::new(&["plan", "tdd"]);

        let warning = home.warning("Move the anchors.\n");

        assert_eq!(
            warning.as_deref(),
            Some(
                "the brief has no line `Skills to load first: <names>` that names a skill of the space's playbook. The worker can load `plan`, `tdd`. Send it the ones its stage needs: `hc send t99 'Load these skills before you go on: <names>'`. When none applies, send nothing, and give such a brief the line `Skills to load first: none`"
            )
        );
    }

    #[test]
    fn warning_gives_no_command_for_a_worker_that_never_got_its_task() {
        let mut home = Home::new(&["plan"]);
        home.started.task_sent = false;

        let warning = home.warning("Move the anchors.\n").unwrap();

        assert!(
            warning.ends_with(". The worker can load `plan`"),
            "{warning}"
        );
    }

    #[test]
    fn warning_takes_a_brief_whose_line_names_a_skill_the_worker_can_load() {
        let home = Home::new(&["plan", "tdd"]);

        for line in [
            "Skills to load first: tdd",
            "Skills to load first: other, `tdd`.",
            "  - **Skills to load first:** `tdd`, `other`",
            "Skills to load first: agent-skills:tdd",
        ] {
            let brief = format!("Move the anchors.\r\n{line}\r\nReport back.\r\n");
            assert_eq!(home.warning(&brief), None, "{line}");
        }
    }

    #[test]
    fn warning_stays_when_the_brief_only_uses_the_word() {
        let home = Home::new(&["plan", "testing"]);

        for brief in [
            "Read the plan, testing each step.",
            "Do the testing the `plan` asks for.",
            "Skills to load first: planning, plan the work",
            "Skills to load first:\nplan",
            "See the line Skills to load first: plan",
        ] {
            assert!(home.warning(brief).is_some(), "{brief}");
        }
    }

    #[test]
    fn warning_says_why_a_skill_the_brief_names_might_not_load() {
        let home = Home::new(&["plan"]);
        let plugin = home.dir.path().join("plugin");
        write(&plugin.join("skills/testing/SKILL.md"), "A skill.\n");
        let installs = serde_json::json!([{"scope": "project", "installPath": plugin}]);
        write(
            &home.dir.path().join("plugins/installed_plugins.json"),
            &serde_json::json!({"plugins": {"kit@market": installs}}).to_string(),
        );

        for (names, why) in [
            (
                "tdd",
                "load: `tdd` isn't installed. The worker can load `plan`.",
            ),
            (
                "testing",
                "load: `testing` comes from the plugin `kit@market`, and",
            ),
            (
                "testing, tdd",
                "; `tdd` isn't installed. The worker can load `plan`.",
            ),
        ] {
            let warning = home.warning(&format!("{LINE} {names}")).unwrap();
            assert!(warning.contains(why), "{names}: {warning}");
        }
        assert_eq!(home.warning(&format!("{LINE} tdd, plan")), None);
    }

    #[test]
    fn warning_takes_a_brief_that_says_no_skill_applies() {
        let home = Home::new(&["plan"]);

        for (line, warns) in [
            ("Skills to load first: none", false),
            (
                "**Skills to load first:** None. This run only reads.",
                false,
            ),
            ("Skills to load first: none, it only reads", false),
            ("Skills to load first: nonesuch", true),
            ("Skills to load first: other, none", true),
            ("There are none.", true),
        ] {
            assert_eq!(home.warning(line).is_some(), warns, "{line}");
        }
    }

    #[test]
    fn warning_needs_a_playbook_that_names_a_skill_the_worker_can_load() {
        let none_installed = Home::new(&[]);
        let no_playbook = Home::new(&["plan"]);
        fs::remove_file(no_playbook.space.playbook()).unwrap();
        let names_none = Home::new(&["plan"]);
        write(&names_none.space.playbook(), "---\nreviewers: spec\n---\n");

        for (case, home) in [
            ("none installed", none_installed),
            ("no playbook", no_playbook),
            ("a playbook with no skills", names_none),
        ] {
            assert_eq!(home.warning("Move the anchors.\n"), None, "{case}");
        }
    }

    #[test]
    fn warning_checks_the_agent_the_worker_runs_and_not_the_drovers() {
        let other_worker = Home::new(&["plan"]);
        other_worker.template("heelr-worker", PI);
        other_worker.template("heelr-drover", CLAUDE);
        let no_template = Home::new(&["plan"]);
        fs::remove_dir_all(no_template.templates()).unwrap();
        let other_drover = Home::new(&["plan"]);
        other_drover.template("heelr-drover", PI);

        assert_eq!(other_worker.warning("Move the anchors.\n"), None);
        assert_eq!(no_template.warning("Move the anchors.\n"), None);
        assert!(other_drover.warning("Move the anchors.\n").is_some());
    }

    #[test]
    fn templates_give_the_line_that_the_check_looks_for() {
        let drover = include_str!("../../../../templates/heelr-drover.md");
        let worker = include_str!("../../../../templates/heelr-worker.md");

        assert!(drover.contains(&format!("`{LINE} <name>, <name>`")));
        assert!(drover.contains(&format!("`{LINE} none`")));
        assert!(worker.contains(&format!("`{LINE}`")));
    }

    #[test]
    fn started_gives_its_warning_after_the_rest_and_nothing_without_one() {
        let mut started = Home::new(&[]).started;
        let plain = "started run fix-anchors in terminal t99";
        let json = |started: &Started| serde_json::to_value(started).unwrap();

        assert_eq!(started.to_text(), plain);
        assert_eq!(json(&started).get("skills_warning"), None);

        started.skills_warning = Some("none named".to_string());
        assert_eq!(started.to_text(), format!("{plain}\nwarning: none named"));
        assert_eq!(json(&started)["skills_warning"], "none named");
    }
}
