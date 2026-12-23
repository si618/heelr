//! Playbooks: the files that say which stages a drover moves a space's work through.
//!
//! A playbook is a Markdown file in `playbooks/` in Heelr's config folder, named after the
//! playbook. Heelr ships some, and the engineer adds their own beside them. `heelr up
//! --playbook <name>` copies one into the space, and the drover's task names that copy.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::error::Error;
use crate::findings::Reviewer;

/// The folder that holds the playbooks, beside the engineer's settings file.
pub const FOLDER: &str = "playbooks";

/// The playbook a space gets when the engineer names none. It names the reviewers of a
/// review and has no stages, so a drover isn't pointed at it.
pub const DEFAULT: &str = "default";

/// The default playbook as Heelr ships it, for a config folder that holds none.
const BUILT_IN: &str = include_str!("../../../playbooks/default.md");

/// The line of a playbook's front matter that says what it's for.
pub(crate) const DESCRIPTION: &str = "description:";

/// The line of a playbook's front matter that names its reviewers, split by
/// commas.
const REVIEWERS: &str = "reviewers:";

/// The line of a playbook's front matter that names the skills its stages come from, split
/// by commas.
const SKILLS: &str = "skills:";

/// The names that the front matter of `text` lists at `key`, split by commas, in its order.
fn names(text: &str, key: &str) -> Vec<String> {
    front(text, key)
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .collect()
}

/// The skills that the front matter of a playbook's `text` names, in its order.
pub(crate) fn skills(text: &str) -> Vec<String> {
    names(text, SKILLS)
}

/// The reviewers that the front matter of a playbook's `text` names, in its order. `None`
/// when the line is missing or empty.
pub(crate) fn reviewers(text: &str) -> Option<Vec<String>> {
    Some(names(text, REVIEWERS)).filter(|names| !names.is_empty())
}

/// The reviewers a review has when its space's playbook names none, or the space has no
/// playbook: the ones the default playbook names, as Heelr ships it.
pub(crate) fn default_reviewers() -> Vec<String> {
    names(BUILT_IN, REVIEWERS)
}

/// The default playbook as Heelr ships it. It has no file, so its path is empty.
pub fn built_in() -> Playbook {
    Playbook {
        name: DEFAULT.to_string(),
        description: description(BUILT_IN),
        path: PathBuf::new(),
        skills: names(BUILT_IN, SKILLS),
        text: BUILT_IN.to_string(),
    }
}

/// One playbook the engineer can start a drover with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Playbook {
    /// The file's name without `.md`, which is what `--playbook` takes.
    pub name: String,
    /// What the playbook's front matter says it's for. Empty when it says nothing. In a
    /// list, a file that can't be read says so here.
    pub description: String,
    pub path: PathBuf,
    /// The skills its front matter says its stages come from, in its order. Heelr doesn't
    /// look for them: the drover uses each one it has, and the playbook's own words for
    /// the rest.
    pub skills: Vec<String>,
    /// The whole file, as the drover reads it.
    pub text: String,
}

impl Playbook {
    /// The playbook as `heelr playbook show` prints it: the file as it is.
    pub fn to_text(&self) -> String {
        self.text.trim_end().to_string()
    }

    /// Whether it has anything for a drover to read: stages, or any text after its front
    /// matter. The default playbook has none, so no drover is pointed at it.
    pub fn guides(&self) -> bool {
        !body(&self.text).is_empty()
    }

    /// The reviewers its front matter names for a review, in its order. `None` when it
    /// names none, so a review has the reviewers it has without a playbook.
    pub fn reviewers(&self) -> Option<Vec<String>> {
        reviewers(&self.text)
    }

    /// The reviewers each round of a review starts with this playbook, each once, as
    /// [`crate::reviewers::of_space`] finds them. A name that's no reviewer's stays as written.
    pub fn starts(&self) -> Vec<String> {
        let mut starts = Vec::new();
        for named in self.reviewers().unwrap_or_else(default_reviewers) {
            let name = match Reviewer::named(&named) {
                Ok(reviewer) => reviewer.name().to_string(),
                Err(_) => named,
            };
            if !starts.contains(&name) {
                starts.push(name);
            }
        }
        starts
    }
}

/// The playbooks in one folder, by name.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Listed {
    pub folder: PathBuf,
    pub playbooks: Vec<Playbook>,
    /// The reviewers each round starts with each playbook, by its name.
    pub reviewers: BTreeMap<String, Vec<String>>,
}

impl Listed {
    /// The list as a person reads it in a terminal.
    pub fn to_text(&self) -> String {
        let width = self
            .playbooks
            .iter()
            .map(|playbook| playbook.name.len())
            .max()
            .unwrap_or(0);
        let mut text = String::new();
        for playbook in &self.playbooks {
            let _ = writeln!(
                text,
                "{:width$}  {}",
                playbook.name,
                playbook.description,
                width = width
            );
        }
        // The default has no file until one is installed or written.
        if self
            .playbooks
            .iter()
            .all(|playbook| playbook.path.as_os_str().is_empty())
        {
            let _ = write!(
                text,
                "\nno playbooks in {} but the default Heelr builds in: run `just install-playbooks` in a clone of Heelr, or add a Markdown file there",
                self.folder.display()
            );
            return text;
        }
        let _ = write!(
            text,
            "\nplaybooks are in {}: start a drover with one with `heelr up --playbook <name>`",
            self.folder.display()
        );
        text
    }
}

/// The playbooks folder that goes with the settings file `settings`. `None` when no variable
/// names a config folder.
///
/// # Errors
///
/// Returns [`Error::NoConfigFolder`] when `settings` is `None` or has no parent folder.
pub fn folder(settings: Option<&Path>) -> anyhow::Result<PathBuf> {
    settings
        .and_then(Path::parent)
        .map(|config| config.join(FOLDER))
        .ok_or_else(crate::settings::no_config_folder)
}

/// Checks that `name` can be a file name: 1 to 64 lowercase letters, digits, `-`, and `_`.
/// A name with a `.` or a separator in it could name a file outside the folder.
///
/// # Errors
///
/// Returns [`Error::PlaybookName`] when `name` is empty, longer than 64 characters, or holds any
/// other character.
pub fn check_name(name: &str) -> anyhow::Result<()> {
    let allowed = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_';
    if name.is_empty() || name.len() > 64 || !name.chars().all(allowed) {
        return Err(Error::PlaybookName {
            name: name.to_string(),
        }
        .into());
    }
    Ok(())
}

/// What the front matter of `text` gives for `key`, such as `description:`: the rest of
/// the first line that starts with it, between the `---` lines the file opens with. Empty
/// without front matter that a second `---` closes, or without the line.
pub(crate) fn front(text: &str, key: &str) -> String {
    let mut lines = text.lines();
    if lines.next().map(str::trim_end) != Some("---") {
        return String::new();
    }
    let mut found = String::new();
    for line in lines {
        if line.trim_end() == "---" {
            return found;
        }
        if let (true, Some(rest)) = (found.is_empty(), line.strip_prefix(key)) {
            found = rest.trim().to_string();
        }
    }
    // A first `---` that nothing closes is a rule, and the file has no front matter.
    String::new()
}

/// `text` without the front matter it opens with, and without the blank lines around
/// what's left.
pub(crate) fn body(text: &str) -> &str {
    let rest = text
        .strip_prefix("---")
        .filter(|rest| rest.starts_with(['\n', '\r']))
        .and_then(|rest| {
            let mut at = 0;
            for line in rest.split_inclusive('\n') {
                at += line.len();
                if line.trim_end() == "---" && at > line.len() {
                    return Some(&rest[at..]);
                }
            }
            None
        });
    rest.unwrap_or(text).trim()
}

/// What a playbook's front matter gives as its description.
fn description(text: &str) -> String {
    front(text, DESCRIPTION)
}

/// Reads the playbook in the file `path`, named `name`.
fn read(name: &str, path: PathBuf) -> Result<Playbook, Error> {
    let text = fs::read_to_string(&path).map_err(|source| Error::State {
        path: path.clone(),
        source,
    })?;
    Ok(Playbook {
        name: name.to_string(),
        description: description(&text),
        path,
        skills: names(&text, SKILLS),
        text,
    })
}

/// What a list says in place of the description of a playbook that `error` kept it from
/// reading.
pub(crate) fn unreadable(error: &Error) -> String {
    match error {
        Error::State { source, .. } => format!("can't be read: {source:#}"),
        other => format!("can't be read: {other:#}"),
    }
}

/// The Markdown files in `folder` that `check_name` allows, as each one's name and path, by
/// name. A folder that isn't there holds none.
pub(crate) fn files(folder: &Path) -> anyhow::Result<Vec<(String, PathBuf)>> {
    let state = |source| Error::State {
        path: folder.to_path_buf(),
        source,
    };
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(source) if source.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(source) => return Err(state(source).into()),
    };
    let mut files = Vec::new();
    for entry in entries {
        let path = entry.map_err(state)?.path();
        if path.extension().and_then(|it| it.to_str()) != Some("md") || !path.is_file() {
            continue;
        }
        let Some(name) = path.file_stem().and_then(|it| it.to_str()) else {
            continue;
        };
        if check_name(name).is_ok() {
            files.push((name.to_string(), path.clone()));
        }
    }
    files.sort();
    Ok(files)
}

/// Every playbook in `folder`, by name. A folder that isn't there holds none. A file whose
/// name `--playbook` couldn't take isn't a playbook, and neither is one that isn't Markdown.
/// A file that can't be read, such as one that isn't UTF-8, is listed with that as its
/// description and no text, so one bad file doesn't hide the rest.
///
/// # Errors
///
/// Returns [`Error::State`] when `folder` is there and can't be read.
pub fn list(folder: &Path) -> anyhow::Result<Listed> {
    let mut playbooks: Vec<Playbook> = files(folder)?
        .into_iter()
        .map(|(name, path)| {
            read(&name, path.clone()).unwrap_or_else(|error| Playbook {
                description: unreadable(&error),
                name,
                path,
                skills: Vec::new(),
                text: String::new(),
            })
        })
        .collect();
    if !playbooks.iter().any(|playbook| playbook.name == DEFAULT) {
        playbooks.push(built_in());
        playbooks.sort_by(|a, b| a.name.cmp(&b.name));
    }
    let reviewers = playbooks
        .iter()
        .map(|playbook| (playbook.name.clone(), playbook.starts()))
        .collect();
    Ok(Listed {
        folder: folder.to_path_buf(),
        playbooks,
        reviewers,
    })
}

/// The playbooks in `folder` whose names start with `typed`, by name, as a shell completes
/// `--playbook`. A folder that can't be read offers none, because a completion has nowhere
/// to say why.
pub fn starting_with(folder: &Path, typed: &str) -> Vec<Playbook> {
    list(folder)
        .map(|listed| listed.playbooks)
        .unwrap_or_default()
        .into_iter()
        .filter(|playbook| playbook.name.starts_with(typed))
        .collect()
}

/// The playbook named `name` in `folder`. The error for one that isn't there names those
/// that are.
///
/// # Errors
///
/// Returns [`Error::PlaybookName`] when `name` can't be a file name, and [`Error::NoPlaybook`] when
/// no such playbook is there. Returns [`Error::State`] when the folder or the playbook's file can't
/// be read.
pub fn find(folder: &Path, name: &str) -> anyhow::Result<Playbook> {
    check_name(name)?;
    let path = folder.join(format!("{name}.md"));
    if !path.is_file() && name == DEFAULT {
        return Ok(built_in());
    }
    if !path.is_file() {
        let names: Vec<String> = list(folder)?
            .playbooks
            .into_iter()
            .map(|playbook| playbook.name)
            .collect();
        let empty = names.is_empty();
        let error = Error::NoPlaybook {
            name: name.to_string(),
            folder: folder.to_path_buf(),
            names,
        };
        return Err(if empty {
            error.advise(
                "run `just install-playbooks` in a clone of Heelr, or add a Markdown file to the folder",
            )
        } else {
            error.into()
        });
    }
    Ok(read(name, path)?)
}

#[cfg(test)]
pub(crate) mod fixture;

#[cfg(test)]
mod tests {
    use std::assert_matches;

    use super::*;
    use crate::error::error_of;

    /// A folder of its own that holds `files`.
    fn folder_with(files: &[(&str, &str)]) -> tempfile::TempDir {
        let folder = tempfile::tempdir().unwrap();
        for (name, text) in files {
            fs::write(folder.path().join(name), text).unwrap();
        }
        folder
    }

    #[test]
    fn folder_is_beside_the_settings_file() {
        let settings = Path::new("/config/heelr/settings.json");

        let folder = folder(Some(settings)).unwrap();

        assert_eq!(folder, Path::new("/config/heelr").join("playbooks"));
    }

    #[test]
    fn folder_needs_a_config_folder() {
        let result = folder(None);

        assert_matches!(error_of(&result), Some(Error::NoConfigFolder));
    }

    #[test]
    fn check_name_refuses_a_name_that_leaves_the_folder() {
        let refused: Vec<bool> = ["../secret", "a/b", "a.b", "", "Upper"]
            .iter()
            .map(|name| {
                matches!(
                    error_of(&check_name(name)),
                    Some(Error::PlaybookName { .. })
                )
            })
            .collect();

        assert_eq!(refused, [true; 5]);
        assert!(check_name("matt-pocock_2").is_ok());
    }

    #[test]
    fn description_reads_the_front_matter() {
        let text = "---\nsource: https://example.com\ndescription:  Spec, then slices. \n---\n\n# A playbook\n";

        assert_eq!(description(text), "Spec, then slices.");
    }

    #[test]
    fn front_reads_the_first_line_with_the_key_and_only_in_front_matter() {
        let text = "---\nbrief: true\nbrief: false\n---\nbrief: body\n";

        assert_eq!(front(text, "brief:"), "true");
        assert_eq!(front(text, "source:"), "");
        assert_eq!(front("brief: true\n", "brief:"), "");
    }

    #[test]
    fn body_is_the_text_without_closed_front_matter() {
        let with = "---\ndescription: One\n---\n\nRead this.\n\n- A list\n";
        let without = "\nRead this.\n";
        let never_closed = "---\n\nUnder a rule.\n";
        let empty_front = "---\n---\nRead this.\n";

        assert_eq!(body(with), "Read this.\n\n- A list");
        assert_eq!(body(without), "Read this.");
        assert_eq!(body(never_closed), "---\n\nUnder a rule.");
        assert_eq!(body(empty_front), "Read this.");
    }

    #[test]
    fn reviewers_are_the_names_the_front_matter_lists() {
        let named = "---\nreviewers: standards,  spec , ,security\n---\n";
        let empty = "---\nreviewers:\n---\n";

        assert_eq!(
            reviewers(named),
            Some(vec![
                "standards".to_string(),
                "spec".to_string(),
                "security".to_string()
            ])
        );
        assert_eq!(reviewers(empty), None);
        assert_eq!(reviewers("# No front matter\nreviewers: spec\n"), None);
    }

    #[test]
    fn description_is_empty_outside_front_matter() {
        let without = "# A playbook\n\ndescription: not front matter\n";
        let after = "---\nsource: x\n---\ndescription: in the body\n";
        let never_closed = "---\n\n# A playbook\n\ndescription: under a rule\n";

        assert_eq!(description(without), "");
        assert_eq!(description(after), "");
        assert_eq!(description(never_closed), "");
    }

    #[test]
    fn list_gives_the_markdown_files_by_name() {
        let folder = folder_with(&[
            ("zeta.md", "# Zeta\n"),
            ("alpha.md", "---\ndescription: First\n---\n# Alpha\n"),
            ("notes.txt", "not a playbook"),
            ("Bad Name.md", "not a playbook either"),
        ]);

        let listed = list(folder.path()).unwrap();

        let found: Vec<(&str, &str)> = listed
            .playbooks
            .iter()
            .map(|playbook| (playbook.name.as_str(), playbook.description.as_str()))
            .collect();
        // The default is the one Heelr builds in, because the folder holds none.
        assert_eq!(
            found,
            [
                ("alpha", "First"),
                (DEFAULT, built_in().description.as_str()),
                ("zeta", "")
            ]
        );
        assert_eq!(listed.playbooks[0].path, folder.path().join("alpha.md"));
    }

    #[test]
    fn list_keeps_going_past_a_file_it_cannot_read() {
        let folder = folder_with(&[("good.md", "---\ndescription: Good\n---\n")]);
        fs::write(folder.path().join("latin.md"), b"caf\xe9\n").unwrap();

        let listed = list(folder.path()).unwrap();

        let found: Vec<(&str, &str)> = listed
            .playbooks
            .iter()
            .map(|playbook| (playbook.name.as_str(), playbook.description.as_str()))
            .collect();
        assert_eq!(found[1], ("good", "Good"));
        assert_eq!(found[2].0, "latin");
        assert!(found[2].1.starts_with("can't be read: "), "{}", found[2].1);
    }

    #[test]
    fn find_names_the_playbooks_past_one_it_cannot_read() {
        let folder = folder_with(&[("mine.md", "Body\n")]);
        fs::write(folder.path().join("latin.md"), b"caf\xe9\n").unwrap();

        let missing = find(folder.path(), "theirs").unwrap_err();
        let unread = find(folder.path(), "latin").unwrap_err();

        let Some(Error::NoPlaybook { names, .. }) = missing.downcast_ref::<Error>() else {
            panic!("{missing:?}");
        };
        assert_eq!(names, &["default", "latin", "mine"]);
        assert_matches!(unread.downcast_ref::<Error>(), Some(Error::State { .. }));
    }

    #[test]
    fn list_of_a_missing_folder_has_the_default_and_says_how_to_add_more() {
        let parent = tempfile::tempdir().unwrap();

        let listed = list(&parent.path().join("playbooks")).unwrap();

        assert_eq!(listed.playbooks, [built_in()]);
        assert_eq!(listed.reviewers[DEFAULT], default_reviewers());
        assert!(
            listed
                .to_text()
                .starts_with("default  Heelr's standard review")
        );
        assert!(listed.to_text().contains("just install-playbooks"));
    }

    #[test]
    fn list_gives_the_reviewers_a_review_has_with_each_playbook() {
        let mine = folder_with(&[
            ("mine.md", "---\nreviewers: spec\n---\n"),
            ("plain.md", "## 1. Plan\n"),
            (
                "twice.md",
                "---\nreviewers: standards, spec, rules, spec\n---\n",
            ),
        ]);

        let listed = list(mine.path()).unwrap();

        assert_eq!(listed.reviewers["mine"], ["spec"]);
        assert_eq!(listed.reviewers["plain"], default_reviewers());
        // `rules` is a name `standards` had, so a round starts one reviewer for both.
        assert_eq!(listed.reviewers["twice"], ["standards", "spec"]);
    }

    #[test]
    fn listed_text_lines_up_each_description() {
        let listed = Listed {
            folder: PathBuf::from("/config/playbooks"),
            playbooks: vec![
                Playbook {
                    name: "a".to_string(),
                    description: "One".to_string(),
                    path: PathBuf::from("/config/playbooks/a.md"),
                    skills: Vec::new(),
                    text: String::new(),
                },
                Playbook {
                    name: "long".to_string(),
                    description: "Two".to_string(),
                    path: PathBuf::from("/config/playbooks/long.md"),
                    skills: Vec::new(),
                    text: String::new(),
                },
            ],
            reviewers: BTreeMap::new(),
        };

        let text = listed.to_text();

        assert!(text.starts_with("a     One\nlong  Two\n"), "{text}");
        assert!(text.ends_with("`heelr up --playbook <name>`"), "{text}");
    }

    #[test]
    fn starting_with_offers_the_playbooks_whose_names_start_with_what_was_typed() {
        let folder = folder_with(&[
            ("lean.md", "---\ndescription: Lean\n---\n"),
            ("lab.md", "# Lab\n"),
            ("spec.md", "# Spec\n"),
        ]);

        let offered: Vec<String> = starting_with(folder.path(), "l")
            .into_iter()
            .map(|playbook| playbook.name)
            .collect();

        assert_eq!(offered, ["lab", "lean"]);
    }

    #[test]
    fn starting_with_nothing_typed_offers_every_playbook_and_the_default() {
        let folder = folder_with(&[("lean.md", "---\ndescription: Lean\n---\n")]);

        let offered: Vec<(String, String)> = starting_with(folder.path(), "")
            .into_iter()
            .map(|playbook| (playbook.name, playbook.description))
            .collect();

        assert_eq!(
            offered,
            [
                (DEFAULT.to_string(), built_in().description),
                ("lean".to_string(), "Lean".to_string()),
            ]
        );
    }

    #[test]
    fn starting_with_a_folder_that_cannot_be_read_offers_none() {
        let folder = folder_with(&[("lean.md", "# Lean\n")]);
        let not_a_folder = folder.path().join("lean.md");

        let offered = starting_with(&not_a_folder, "");

        assert_eq!(offered, []);
    }

    #[test]
    fn find_reads_the_named_playbook() {
        let folder = folder_with(&[("mine.md", "---\ndescription: Mine\n---\nBody\n")]);

        let playbook = find(folder.path(), "mine").unwrap();

        assert_eq!(playbook.name, "mine");
        assert_eq!(playbook.description, "Mine");
        assert_eq!(playbook.text, "---\ndescription: Mine\n---\nBody\n");
        assert_eq!(playbook.to_text(), "---\ndescription: Mine\n---\nBody");
    }

    #[test]
    fn find_names_the_playbooks_there_are_when_one_is_missing() {
        let folder = folder_with(&[("mine.md", "Body\n")]);

        let error = find(folder.path(), "theirs").unwrap_err();

        let Some(Error::NoPlaybook { name, names, .. }) = error.downcast_ref::<Error>() else {
            panic!("{error:?}");
        };
        assert_eq!(name, "theirs");
        assert_eq!(names, &["default", "mine"]);
        assert!(
            error.to_string().contains("it has `default`, `mine`"),
            "{error:#}"
        );
    }

    #[test]
    fn shipped_playbooks_each_say_what_they_are_for_and_where_they_come_from() {
        let shipped = fixture::checkout().join(FOLDER);

        let listed = list(&shipped).unwrap();

        let names: Vec<&str> = listed.playbooks.iter().map(|it| it.name.as_str()).collect();
        assert_eq!(
            names,
            ["addy-osmani", "default", "lauren-tan", "matt-pocock"]
        );
        // The default is Heelr's own, so it has no source.
        for playbook in listed.playbooks.iter().filter(|it| it.name != DEFAULT) {
            assert_ne!(playbook.description, "", "{}", playbook.name);
            assert!(
                playbook.text.contains("\nsource: https://github.com/"),
                "{}",
                playbook.name
            );
        }
    }

    #[test]
    fn find_refuses_a_bad_name_before_it_reads_a_file() {
        let error = find(Path::new("/nowhere"), "../settings").unwrap_err();

        assert_matches!(
            error.downcast_ref::<Error>(),
            Some(Error::PlaybookName { .. })
        );
    }

    #[test]
    fn find_gives_the_skills_the_front_matter_names_in_its_order() {
        let folder = folder_with(&[
            (
                "mine.md",
                "---\nskills: to-spec , tdd,, grill-me\n---\n\n# Mine\n",
            ),
            ("plain.md", "# Plain\n\nskills: body\n"),
        ]);

        let mine = find(folder.path(), "mine").unwrap();
        let plain = find(folder.path(), "plain").unwrap();

        assert_eq!(mine.skills, ["to-spec", "tdd", "grill-me"]);
        assert_eq!(plain.skills, Vec::<String>::new());
        let json = serde_json::to_value(&mine).unwrap();
        assert_eq!(
            json["skills"],
            serde_json::json!(["to-spec", "tdd", "grill-me"])
        );
    }

    #[test]
    fn shipped_playbooks_list_every_skill_a_stage_says_it_comes_from() {
        for shipped in [
            include_str!("../../../playbooks/addy-osmani.md"),
            include_str!("../../../playbooks/lauren-tan.md"),
            include_str!("../../../playbooks/matt-pocock.md"),
        ] {
            let listed = names(shipped, SKILLS);
            let mut said: Vec<String> = Vec::new();
            for line in shipped.lines().filter(|line| line.starts_with("From `")) {
                let sentence = line.split_once('.').map_or(line, |(first, _)| first);
                for name in sentence.split('`').skip(1).step_by(2) {
                    if !said.iter().any(|known| known == name) {
                        said.push(name.to_string());
                    }
                }
            }

            assert!(!listed.is_empty());
            assert_eq!(listed, said);
        }
    }

    #[test]
    fn default_is_the_file_in_the_folder_and_else_the_one_heelr_builds_in() {
        let mine = folder_with(&[("default.md", "---\nreviewers: standards, lean\n---\n")]);
        let none = folder_with(&[]);

        let written = find(mine.path(), DEFAULT).unwrap();
        let built = find(none.path(), DEFAULT).unwrap();

        assert_eq!(
            written.reviewers(),
            Some(vec!["standards".to_string(), "lean".to_string()])
        );
        assert_eq!(written.path, mine.path().join("default.md"));
        assert_eq!(built, built_in());
        assert_eq!(built.path, PathBuf::new());
        assert_eq!(default_reviewers(), ["security", "adversary", "standards"]);
        assert_eq!(built.reviewers(), Some(default_reviewers()));
    }

    #[test]
    fn guides_is_whether_a_playbook_has_anything_after_its_front_matter() {
        let staged = Playbook {
            text: "---\nreviewers: standards\n---\n\n## 1. Plan\n".to_string(),
            ..built_in()
        };

        assert!(staged.guides());
        assert!(!built_in().guides());
    }
}
