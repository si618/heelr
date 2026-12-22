//! Renders a role's limits as Claude Code's arguments: its tools, and a permission rule for
//! each command and path. Claude Code ignores a rule it can't read, with a warning at most.

use serde_json::json;

use crate::limits::{Limits, Pattern};

/// The tools that read and search files, which a role that only reads may use on any file.
const READ_TOOLS: [&str; 3] = ["Read", "Grep", "Glob"];

/// The arguments that give Claude Code `limits`. A deny wins over an allow. `--tools`,
/// `--allowedTools`, and `--disallowedTools` each take every word up to the next option, so
/// `--settings`, which takes one, comes last, and no list takes a word that follows these.
pub(super) fn arguments(limits: &Limits) -> Vec<String> {
    let mut arguments = Vec::new();
    if let Some(allow) = &limits.allow {
        arguments.extend(
            [
                "--permission-mode",
                "dontAsk",
                "--tools",
                "Bash,Read,Grep,Glob",
            ]
            .map(String::from),
        );
        arguments.push("--allowedTools".to_string());
        arguments.extend(READ_TOOLS.map(String::from));
        arguments.extend(allow.iter().map(|command| bash(command)));
    }
    if !limits.deny.is_empty() {
        arguments.push("--disallowedTools".to_string());
        // A `Bash` rule doesn't cover Claude Code's PowerShell tool, which is the shell on
        // Windows without Git Bash.
        arguments.extend(
            limits
                .deny
                .iter()
                .flat_map(|command| [bash(command), format!("PowerShell({command} *)")]),
        );
    }
    let deny: Vec<String> = limits
        .deny_writes
        .iter()
        .filter_map(path)
        .map(|path| format!("Edit({path})"))
        .collect();
    arguments.push("--settings".to_string());
    arguments.push(json!({ "permissions": { "deny": deny } }).to_string());
    arguments
}

/// The rule for `command`, alone or with anything after it.
fn bash(command: &str) -> String {
    format!("Bash({command}:*)")
}

/// `pattern` as a rule names it: `~/` for the home folder, `//` for the root of the file
/// system, and `//c/` for the drive `C:`. `None` for a folder no rule can name, such as a
/// network path.
pub(super) fn path(pattern: &Pattern) -> Option<String> {
    match pattern {
        Pattern::Home(path) => Some(format!("~/{path}")),
        Pattern::Absolute { folder, under } => Some(format!("{}/{under}", anchored(folder)?)),
        Pattern::File(file) => anchored(file),
    }
}

/// A path from the root of the file system, as a rule names it.
fn anchored(folder: &str) -> Option<String> {
    let rooted = match folder.split_once(':') {
        Some((drive, rest)) if drive.len() == 1 && !rest.starts_with("//") => {
            format!("/{}{rest}", drive.to_ascii_lowercase())
        }
        _ => folder.to_string(),
    };
    if !rooted.starts_with('/')
        || rooted.starts_with("//")
        || rooted.contains(char::REPLACEMENT_CHARACTER)
    {
        return None;
    }
    // A rule is a gitignore pattern, where `[` opens a set and `\` escapes. `?` is any one
    // character, so it matches both.
    Some(format!("/{}", rooted.replace(['[', '\\'], "?")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moved(folder: &str) -> Option<String> {
        path(&Pattern::Absolute {
            folder: folder.to_string(),
            under: "agents/**",
        })
    }

    #[test]
    fn path_anchors_a_moved_folder_at_the_root_of_the_file_system() {
        let paths = ["/srv/heelr", "C:/Heelr (2)/config"].map(moved);

        assert_eq!(
            paths.map(Option::unwrap),
            ["//srv/heelr/agents/**", "//c/Heelr (2)/config/agents/**",]
        );
    }

    #[test]
    fn path_names_a_file_alone() {
        let file = |path: &str| super::path(&Pattern::File(path.to_string()));

        assert_eq!(
            file("/srv/[a]/settings.json").unwrap(),
            "//srv/?a]/settings.json"
        );
        assert_eq!(file("D:/settings.json").unwrap(), "//d/settings.json");
        assert_eq!(file("//contoso/settings.json"), None);
    }

    #[test]
    fn path_matches_a_character_that_a_pattern_reads_as_its_own() {
        assert_eq!(moved(r"/srv/[a]\b").unwrap(), "//srv/?a]?b/agents/**");
    }

    #[test]
    fn path_names_no_network_relative_or_unreadable_folder() {
        let unreadable = format!("/srv/{}", char::REPLACEMENT_CHARACTER);

        for folder in ["//server/share/heelr", "heelr", &unreadable] {
            assert_eq!(moved(folder), None, "{folder}");
        }
    }

    /// Each option that takes a list, and `--resume`, whose session is optional, would take a
    /// word that follows the limits.
    #[test]
    fn arguments_end_with_an_option_that_takes_one_value() {
        let limits = |allow, deny| Limits {
            allow,
            deny,
            deny_writes: Vec::new(),
        };

        for limits in [
            limits(None, vec![]),
            limits(None, vec!["git push"]),
            limits(Some(vec!["git log"]), vec![]),
            limits(Some(vec!["git log"]), vec!["git push"]),
        ] {
            let arguments = arguments(&limits);

            let options: Vec<usize> = (0..arguments.len())
                .filter(|&at| arguments[at].starts_with("--"))
                .collect();
            assert_eq!(options.first(), Some(&0), "{arguments:?}");
            assert_eq!(
                options.last(),
                Some(&(arguments.len() - 2)),
                "{arguments:?}"
            );
            assert_eq!(arguments[arguments.len() - 2], "--settings");
        }
    }
}
