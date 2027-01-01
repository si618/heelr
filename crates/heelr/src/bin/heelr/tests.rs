//! The tests of the `heelr` program: its diagrams, its manual, its completion, and the
//! audience of each command.

use std::path::PathBuf;

use clap::parser::ValueSource;
use clap::{CommandFactory, Parser};
use heelr::{findings, playbook};

use crate::SKILL;
use crate::args::{self, Cli, Command, RouteCommand};
use crate::support::engineers_commands;

/// The diagram the README shows, which AGENTS.md says to keep current.
const ARCHITECTURE: &str = include_str!("../../../../../assets/architecture.svg");

/// The diagram of a run's review, which the README shows too.
const REVIEWS: &str = include_str!("../../../../../assets/reviews.svg");

/// The diagram of the playbooks Heelr ships, which the README shows too.
const PLAYBOOKS: &str = include_str!("../../../../../assets/playbooks.svg");

#[test]
fn playbooks_diagram_names_every_shipped_playbook_and_its_stages() {
    // Cargo sets the crate's folder when it runs the tests, and `just verify-windows`
    // sets it as Windows sees it. The one fixed at build time is the fallback.
    let crate_dir = std::env::var_os("CARGO_MANIFEST_DIR")
        .map_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")), PathBuf::from);
    let shipped = crate_dir.join("../..").join(playbook::FOLDER);
    let listed = playbook::list(&shipped).unwrap();

    // A stage is a heading such as `## 2. Plan`. The default has none, so it has no row.
    let missing: Vec<String> = listed
        .playbooks
        .iter()
        .filter(|playbook| playbook.guides())
        .flat_map(|playbook| {
            let stages = playbook
                .text
                .lines()
                .filter_map(|line| line.strip_prefix("## "))
                .filter_map(|heading| heading.split_once(". "))
                .map(|(_, stage)| format!("{}: {stage}", playbook.name));
            std::iter::once(playbook.name.clone())
                .chain(stages)
                .collect::<Vec<_>>()
        })
        .filter(|wanted| {
            // A stage counts only in its own playbook's row, which runs from the
            // playbook's name to the next row's box.
            let (name, stage) = wanted.split_once(": ").unwrap_or((wanted, ""));
            let row = PLAYBOOKS
                .split_once(&format!(">{name}<"))
                .map(|(_, after)| after.split("class=\"box").next().unwrap_or(after));
            !row.is_some_and(|row| stage.is_empty() || row.contains(&format!(">{stage}<")))
        })
        .collect();

    assert_eq!(listed.playbooks.len(), 4);
    assert_eq!(
        missing,
        Vec::<String>::new(),
        "assets/playbooks.svg leaves these out"
    );
}

#[test]
fn skill_names_every_command() {
    let command = Cli::command();

    let missing: Vec<&str> = command
        .get_subcommands()
        // `--help` leaves a hidden command out, which only a template runs.
        .filter(|subcommand| !subcommand.is_hide_set())
        .map(|subcommand| subcommand.get_name())
        .filter(|name| {
            !SKILL.contains(&format!("`heelr {name}"))
                && !SKILL.contains(&format!("\nheelr {name}"))
        })
        .collect();

    assert_eq!(
        missing,
        Vec::<&str>::new(),
        "add these commands to skill.md, which `heelr --skill` prints"
    );
}

/// The reviewer's, the verifier's, and the worker's templates ask for these as lists.
#[test]
fn review_commands_take_text_that_starts_with_a_bullet() {
    let list = "- `a.rs:1`: reads it.\n- `b.rs:2`: writes it.";
    let texts = |typed: &[&str], names: &[&str]| -> Vec<String> {
        let typed = ["heelr", "review"].iter().chain(typed);
        let matches = Cli::command().try_get_matches_from(typed).unwrap();
        let (_, review) = matches.subcommand().unwrap();
        let (_, command) = review.subcommand().unwrap();
        let text = |name: &&str| command.get_one::<String>(name).unwrap().clone();
        names.iter().map(text).collect()
    };
    let finding = [
        ["--file", "a.rs"],
        ["--line", "1"],
        ["--severity", "must"],
        ["--summary", "s"],
        ["--scenario", list],
        ["--evidence", list],
    ];
    let finding = [&["finding"][..], finding.as_flattened()].concat();

    let found = texts(&finding, &["scenario", "evidence"]);
    let voted = texts(&["vote", "F1", "--real", "--reason", list], &["reason"]);
    let replied = texts(&["reply", "F1", "--fixed", "--note", list], &["note"]);

    assert_eq!(found, [list, list]);
    assert_eq!(voted, [list]);
    assert_eq!(replied, [list]);
}

#[test]
fn review_vote_takes_one_answer_and_no_option_that_needs_a_verdict_when_it_cant_tell() {
    let parses = |answer: &[&str]| {
        let typed = ["heelr", "review", "vote", "F1", "--reason", "r"].iter();
        Cli::try_parse_from(typed.chain(answer)).is_ok()
    };

    let taken = [
        &["--cant-tell"][..],
        &["--real", "--pre-existing"],
        &["--not-real", "--same-as", "F2"],
    ]
    .map(parses);
    let refused = [
        &[][..],
        &["--cant-tell", "--real"],
        &["--real", "--not-real"],
        &["--cant-tell", "--pre-existing"],
        &["--cant-tell", "--same-as", "F2"],
    ]
    .map(parses);

    assert_eq!(taken, [true; 3]);
    assert_eq!(refused, [false; 5]);
}

/// A title that starts with a dash is the title, and an option after it is still an option.
#[test]
fn route_commands_take_text_that_starts_with_a_dash() {
    let title = "- [DONE] `b`: two";
    let parsed = |typed: &[&str]| {
        let typed = ["heelr", "route"].iter().chain(typed);
        match Cli::try_parse_from(typed).unwrap().command {
            Some(Command::Route { command }) => command,
            other => panic!("{other:?}"),
        }
    };

    let added = parsed(&["add", "a", title, "--after", "z", "--done-when", title]);
    let noted = parsed(&["note", title, "--step", "a"]);

    let RouteCommand::Add {
        title: read,
        after,
        done_when,
        ..
    } = added
    else {
        panic!("{added:?}");
    };
    assert_eq!(read, title);
    assert_eq!(after.as_deref(), Some("z"));
    assert_eq!(done_when.as_deref(), Some(title));
    let RouteCommand::Note { text, step, .. } = noted else {
        panic!("{noted:?}");
    };
    assert_eq!((text.as_str(), step.as_deref()), (title, Some("a")));
}

/// What takes a string that's an id, a name, a path, a link, or a commit, and no free text.
const NO_TEXT: &str = "after ask base commit digest edit expand file finding id instances \
    layout learnings listed name not_same on place playbook pull remove reviewer rows same_as seen \
    space step submission url";

/// Each argument under `command` that takes any string, by its id, with the words that lead to
/// it and whether it takes one that starts with a dash.
fn strings(command: &clap::Command, words: &str) -> Vec<(String, String, bool)> {
    let own = command
        .get_arguments()
        .filter(|arg| arg.get_action().takes_values())
        .filter(|arg| arg.get_value_parser().type_id() == std::any::TypeId::of::<String>())
        .filter(|arg| arg.get_possible_values().is_empty())
        .map(|arg| {
            let id = arg.get_id().to_string();
            (words.to_string(), id, arg.is_allow_hyphen_values_set())
        });
    let under = command
        .get_subcommands()
        .flat_map(|next| strings(next, &format!("{words} {}", next.get_name())));
    own.chain(under).collect()
}

#[test]
fn every_string_takes_a_leading_dash_or_is_no_text() {
    let strings = strings(&Cli::command(), "heelr");
    let no_text: Vec<&str> = NO_TEXT.split_whitespace().collect();

    let undecided: Vec<_> = strings
        .iter()
        .filter(|(_, id, dash)| *dash == no_text.contains(&id.as_str()))
        .collect();
    let unknown: Vec<&&str> = no_text
        .iter()
        .filter(|name| !strings.iter().any(|(_, id, _)| id == **name))
        .collect();

    assert!(
        undecided.is_empty(),
        "each needs `allow_hyphen_values = true` or a place in NO_TEXT, and not both: {undecided:?}"
    );
    assert_eq!(unknown, Vec::<&&str>::new(), "NO_TEXT names no argument");
}

#[test]
fn an_option_after_a_text_that_starts_with_a_dash_is_still_an_option() {
    const TEXT: &str = "- fixed it";
    for (text, typed) in [
        ("text", "run status TEXT --done 20"),
        ("text", "run deliver TEXT --json"),
        ("happened", "learn TEXT --helped it"),
        ("helped", "learn it --helped TEXT --json"),
        ("search", "state --search TEXT --json"),
        ("prompt", "up --prompt TEXT --json"),
        ("tasks", "demo --task TEXT --json"),
        ("not_reviewed", "review done --not-reviewed TEXT --json"),
        ("body", "review comment --body TEXT --leave"),
        ("kind", "review comment --body b --kind TEXT --leave"),
        ("body", "review ask --body TEXT --json"),
        ("note", "review decide F1 --note TEXT --fix"),
        ("kind", "review decide F1 --kind TEXT --leave"),
        (
            "summary",
            "review finding --file a --line 1 --severity must --summary TEXT --scenario s",
        ),
        (
            "summary",
            "reflect suggest --target work --where a --summary TEXT --change c",
        ),
        (
            "change",
            "reflect suggest --target work --where a --summary s --change TEXT --json",
        ),
    ] {
        let (_, last) = typed.rsplit_once("--").unwrap();
        let option = last.split(' ').next().unwrap();
        let words = typed.split(' ');
        let words = words.map(|word| if word == "TEXT" { TEXT } else { word });

        let matches = Cli::command().try_get_matches_from(["heelr"].into_iter().chain(words));

        let matches = matches.unwrap_or_else(|error| panic!("{typed}: {error}"));
        let mut leaf = &matches;
        while let Some((_, next)) = leaf.subcommand() {
            leaf = next;
        }
        let read = leaf.get_one::<String>(text).map(String::as_str);
        let given = leaf.value_source(option);
        assert_eq!(read, Some(TEXT), "{typed}");
        assert_eq!(given, Some(ValueSource::CommandLine), "{typed}");
    }
}

#[test]
fn route_commands_refuse_what_says_nothing_or_two_things() {
    for typed in [
        &["set"][..],
        &["edit", "a"],
        &["move", "a"],
        &["move", "a", "--first", "--after", "b"],
        &["add", "a", "A", "--first", "--after", "b"],
        &["next"],
        &["next", "a", "--none"],
    ] {
        let parsed = Cli::try_parse_from(["heelr", "route"].iter().chain(typed));

        assert!(parsed.is_err(), "{typed:?}");
    }
}

/// A shell runs a backtick inside double quotes, so no command shows its text in them.
#[test]
fn prompts_show_the_text_of_a_command_in_single_quotes() {
    let prompts = [
        include_str!("../../../../../templates/heelr-drover.md"),
        include_str!("../../../../../templates/heelr-worker.md"),
        include_str!("../../../../../templates/heelr-reviewer.md"),
        include_str!("../../../../../templates/heelr-verifier.md"),
        include_str!("../../../../../templates/heelr-reflector.md"),
        include_str!("skill.md"),
    ];

    let double: Vec<&str> = prompts
        .iter()
        .flat_map(|prompt| prompt.lines())
        .filter(|line| line.contains("\"<"))
        .collect();
    // An apostrophe in the text ends the quote, so the command as shown wouldn't run.
    let broken: Vec<&str> = prompts
        .iter()
        .flat_map(|prompt| prompt.split("'<").skip(1))
        .filter_map(|rest| rest.split_once('>'))
        .map(|(shown, _)| shown)
        .filter(|shown| shown.contains('\''))
        .collect();
    let posix_alone: Vec<&str> = prompts
        .iter()
        .flat_map(|prompt| prompt.lines())
        .filter(|line| {
            line.matches(r"`'\''`").count()
                != line.matches(r"`'\''`, or `''` in PowerShell").count()
        })
        .collect();

    assert_eq!(double, Vec::<&str>::new());
    assert_eq!(broken, Vec::<&str>::new());
    assert_eq!(posix_alone, Vec::<&str>::new());
}

#[test]
fn heelr_still_runs_the_command_of_a_template_installed_before_heelr_start_and_hides_it() {
    let command = Cli::command();

    let hidden: Vec<&str> = command
        .get_subcommands()
        .filter(|subcommand| subcommand.is_hide_set())
        .map(|subcommand| subcommand.get_name())
        .collect();

    assert_eq!(hidden, ["session"]);
    for args in [
        ["heelr", "session"].as_slice(),
        &["heelr", "run", "session"],
    ] {
        let parsed = Cli::command().try_get_matches_from(args);
        assert!(parsed.is_ok(), "{args:?}: {parsed:?}");
    }
}

/// The commands of `command` a shell is offered for `typed`, as clap_complete finds them.
fn completed(mut command: clap::Command, typed: &str) -> Vec<String> {
    let args = ["heelr", typed].map(std::ffi::OsString::from).to_vec();
    let candidates = clap_complete::engine::complete(&mut command, args, 1, None).unwrap();
    let mut offered: Vec<String> = candidates
        .iter()
        .map(|candidate| candidate.get_value().to_string_lossy().into_owned())
        .collect();
    offered.sort();
    offered
}

/// The commands of `command` a shell should be offered for `typed`: each visible one
/// once, by whichever of its name and visible aliases that match sorts first.
fn expected_completions(command: &clap::Command, typed: &str) -> Vec<String> {
    let mut expected: Vec<String> = command
        .get_subcommands()
        .filter(|subcommand| !subcommand.is_hide_set())
        .filter_map(|subcommand| {
            std::iter::once(subcommand.get_name())
                .chain(subcommand.get_visible_aliases())
                .filter(|name| name.starts_with(typed))
                .min()
                .map(String::from)
        })
        .collect();
    expected.sort();
    expected
}

#[test]
fn completion_offers_the_commands_that_start_with_what_was_typed() {
    let command = Cli::command();
    let expected = expected_completions(&command, "r");

    let offered = completed(command, "r");

    assert!(expected.contains(&"run".to_string()), "{expected:?}");
    assert_eq!(offered, expected);
}

#[test]
fn completion_offers_a_command_once_when_its_alias_matches_too() {
    let command = clap::Command::new("heelr")
        .subcommand(clap::Command::new("reflect").visible_alias("re"))
        .subcommand(clap::Command::new("run"))
        .subcommand(clap::Command::new("up").visible_alias("rise"))
        .subcommand(clap::Command::new("retired").hide(true));
    let expected = expected_completions(&command, "r");

    let offered = completed(command, "r");

    assert_eq!(offered, ["re", "rise", "run"]);
    assert_eq!(offered, expected);
}

#[test]
fn every_command_has_one_audience_in_the_order_help_lists_them() {
    let command = Cli::command();
    let named: Vec<&str> = command
        .get_subcommands()
        .map(|subcommand| subcommand.get_name())
        .collect();

    let audiences: Vec<&str> = args::AUDIENCE.iter().map(|(name, _)| *name).collect();

    assert_eq!(
        audiences, named,
        "give each command one audience in args::AUDIENCE, in the order of `Command`"
    );
}

#[test]
fn engineers_commands_leave_out_the_ones_only_an_agent_runs() {
    let commands = engineers_commands();

    let names: Vec<&str> = commands
        .commands
        .iter()
        .map(|line| line.command.as_str())
        .collect();

    for agents in [
        "heelr run",
        "heelr start",
        "heelr session",
        "heelr watch",
        "heelr news",
    ] {
        assert!(!names.contains(&agents), "{names:?}");
    }
    assert!(names.contains(&"heelr pause"), "{names:?}");
    let up = commands
        .commands
        .iter()
        .find(|line| line.command == "heelr up");
    assert_eq!(
        up.map(|line| line.about.as_str()),
        Some("Start the space's drover and its watcher, unless it already has them")
    );
}

/// The commands the diagram leaves out, because they don't explain the architecture.
/// `heelr --help` lists them. A new command gets a chip in the diagram or a place here.
const NOT_DRAWN: [&str; 11] = [
    "state", "clean", "doctor", "undock", "start", "session", "settings", "playbook", "reviewer",
    "demo", "watch",
];

/// The diagram from the heading of its `heelr CLI` box on, where the chips are. A word
/// in an earlier label, such as `watch.jsonl`, isn't a chip.
fn chips() -> &'static str {
    ARCHITECTURE.split(">heelr CLI<").nth(1).unwrap()
}

#[test]
fn architecture_diagram_draws_every_command_or_leaves_it_out_on_purpose() {
    let command = Cli::command();
    let drawn = |name: &str| chips().contains(&format!(">{name}"));

    let undecided: Vec<&str> = command
        .get_subcommands()
        .map(|subcommand| subcommand.get_name())
        .filter(|name| drawn(name) == NOT_DRAWN.contains(name))
        .collect();
    let unknown: Vec<&str> = NOT_DRAWN
        .into_iter()
        .filter(|name| command.find_subcommand(name).is_none())
        .collect();

    assert_eq!(
        undecided,
        Vec::<&str>::new(),
        "each needs a chip in assets/architecture.svg or a place in NOT_DRAWN, and not both"
    );
    assert_eq!(
        unknown,
        Vec::<&str>::new(),
        "NOT_DRAWN names commands `heelr` doesn't have"
    );
}

#[test]
fn architecture_diagram_lists_the_commands_in_the_order_help_does() {
    let command = Cli::command();
    let chips = chips();

    let places: Vec<(usize, &str)> = command
        .get_subcommands()
        .map(|subcommand| subcommand.get_name())
        .filter_map(|name| Some((chips.find(&format!(">{name}"))?, name)))
        .collect();

    let mut sorted = places.clone();
    sorted.sort_unstable();
    assert_eq!(
        places, sorted,
        "assets/architecture.svg lists the commands in another order than `heelr --help`"
    );
}

#[test]
fn reviews_diagram_names_every_review_command() {
    let command = Cli::command();
    let review = command.find_subcommand("review").unwrap();

    // A command is written whole, or after a dot in a list such as `review show · diff`.
    let missing: Vec<&str> = review
        .get_subcommands()
        .map(|subcommand| subcommand.get_name())
        .filter(|name| {
            !REVIEWS.contains(&format!("review {name}")) && !REVIEWS.contains(&format!("· {name}"))
        })
        .collect();

    assert_eq!(
        missing,
        Vec::<&str>::new(),
        "assets/reviews.svg names none of these `heelr review` commands"
    );
}

#[test]
fn reviews_diagram_names_every_reviewer() {
    let drawn = REVIEWS.to_lowercase();

    let missing: Vec<String> = findings::Reviewer::NAMES
        .into_iter()
        .map(|name| findings::Reviewer::named(name).unwrap().title())
        .filter(|title| !drawn.contains(&format!(">{title}<")))
        .collect();

    assert_eq!(
        missing,
        Vec::<String>::new(),
        "assets/reviews.svg has no box for these reviewers"
    );
}
