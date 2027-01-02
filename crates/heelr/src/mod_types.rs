//! The types of the JSON the mods read, written as TypeScript in `mods/types/heelr.d.ts`.
//! `just typecheck` checks each mod against that file, so a field the CLI renames fails
//! the check before it breaks a pane. The test here fails when the file is out of date,
//! and `just types` writes it again. The other tests fail when a mod in this checkout reads
//! another schema number than the CLI prints.

use std::fmt::Write as _;
use std::path::PathBuf;

use ts_rs::{Config, TS};

use crate::doctor::mod_schema;
use crate::{
    ask, clean, comments, demo, diff, findings, finish, fixes, hc, inbox, learn, pause, pr, record,
    review, route, run, settings, space_state, status, submit, threads, up, waiting, watch,
};

const HEADER: &str = "\
// The JSON the `heelr` CLI prints for the mods, as TypeScript.
// Generated from the CLI's Rust types by `just types`. Don't edit it.
";

/// Where the declarations are kept, beside the mods that read them.
fn path() -> PathBuf {
    crate::playbook::fixture::checkout().join("mods/types/heelr.d.ts")
}

/// One exported declaration for each type, in the order given.
macro_rules! declarations {
    ($cfg:expr, $($ty:ty),+ $(,)?) => {{
        let mut out = String::from(HEADER);
        $(
            let _ = write!(out, "\nexport {}\n", <$ty as TS>::decl($cfg));
        )+
        out
    }};
}

/// Every type a mod reads. A type one of these holds and this list leaves out has no
/// declaration, and `just typecheck` then fails on its name.
fn rendered() -> String {
    // The times and counts the CLI prints fit a JavaScript number.
    let cfg = Config::new().with_large_int("number");
    declarations!(
        &cfg,
        // `heelr status --json`
        status::Report,
        status::Entry,
        status::Told,
        // `heelr status --all --json`
        status::all::All,
        hc::AgentState,
        hc::Role,
        run::Progress,
        run::RunBrief,
        demo::Notice,
        // `heelr demo status --json`
        demo::Status,
        up::Revived,
        inbox::Item,
        inbox::Why,
        pause::State,
        // `heelr inbox --all --json`
        inbox::all::All,
        inbox::all::Summary,
        inbox::all::Drover,
        // `heelr --commands --json`
        crate::commands::Commands,
        crate::commands::Line,
        crate::down::reflection::Outlook,
        // `heelr doctor --json`
        crate::doctor::Report,
        crate::doctor::Check,
        crate::doctor::Outcome,
        watch::Kind,
        watch::Logged,
        // `heelr clean --json`
        clean::Cleaned,
        clean::Learnings,
        clean::items::Items,
        clean::items::RunLeft,
        clean::items::ReviewLeft,
        clean::items::SpaceLeft,
        clean::items::SessionLeft,
        clean::items::LearningLeft,
        clean::items::SuggestionLeft,
        learn::About,
        clean::items::FileLeft,
        // `heelr route show --json`, and each command that changes the route
        route::Shown,
        route::file::Step,
        route::file::Marker,
        route::file::Approved,
        // `heelr settings show --json`, and `set` and `unset`
        settings::Shown,
        settings::Setting,
        settings::Value,
        // `heelr state --json`
        space_state::Shown,
        space_state::About,
        space_state::Seat,
        space_state::RunState,
        space_state::ReviewState,
        space_state::RoundState,
        space_state::Cleaning,
        watch::Seen,
        // `heelr state --files --json` and `heelr state --file <path> --json`
        space_state::raw::Files,
        space_state::raw::Entry,
        space_state::raw::EntryKind,
        space_state::raw::Opened,
        space_state::raw::FileKind,
        // `heelr state --search <text> --json`
        space_state::search::Search,
        space_state::search::Found,
        run::worktree::Worktree,
        // `heelr review diff --json`
        diff::Diff,
        pr::Pull,
        pr::Pushes,
        pr::Checks,
        pr::Check,
        pr::Pushed,
        review::After,
        review::Summary,
        review::Commits,
        review::Commit,
        diff::File,
        diff::Status,
        diff::Row,
        diff::Kind,
        threads::Thread,
        threads::Group,
        threads::Said,
        threads::Who,
        threads::Made,
        record::Decision,
        record::Relayed,
        record::Action,
        findings::Judged,
        findings::Finding,
        findings::Reviewer,
        findings::Severity,
        findings::Verdict,
        findings::Vote,
        findings::Reply,
        findings::Proposal,
        comments::Comment,
        comments::Side,
        finish::List,
        finish::Batch,
        finish::Destination,
        finish::Item,
        finish::Button,
        waiting::Waited,
        // `heelr pr review --json`
        pr::Opened,
        // `heelr pr which`
        pr::Which,
        // `heelr pr list --json`
        pr::Listed,
        pr::ListedPull,
        // `heelr review comment --json`, `heelr review ask --json`, and
        // `heelr review send --json`
        comments::Commented,
        ask::Asked,
        submit::Submitted,
        record::Submission,
        record::Finish,
        submit::DroverLabel,
        fixes::Sent,
        submit::Waits,
        fixes::Reached,
    )
}

// The file as it was when the tests were built. `just verify-windows` runs them on a
// machine that has no checkout to read it from.
const KEPT: &str = include_str!("../../../mods/types/heelr.d.ts");

#[test]
fn the_mods_types_match_the_types_the_cli_prints() {
    let rendered = rendered();

    // `just types` sets it, and the next build reads what this run wrote.
    if std::env::var_os("HEELR_WRITE_TYPES").is_some() {
        std::fs::write(path(), &rendered).unwrap();
        return;
    }

    assert_eq!(
        KEPT.replace("\r\n", "\n"),
        rendered,
        "mods/types/heelr.d.ts is out of date: run `just types`"
    );
}

// Each mod's logic, as this checkout holds it.
const PANEL: &str = include_str!("../../../mods/heelr/logic.js");
const REVIEW: &str = include_str!("../../../mods/heelr-review/logic.js");
const SETTINGS: &str = include_str!("../../../mods/heelr-settings/logic.js");
const DEBUG: &str = include_str!("../../../mods/heelr-debug/logic.js");
const CLEAN: &str = include_str!("../../../mods/heelr-clean/logic.js");
const MENU: &str = include_str!("../../../mods/heelr-menu/logic.js");

/// The number `source` sets the constant `name` to.
fn constant(source: &str, name: &str) -> Option<u32> {
    let (_, rest) = source.split_once(&format!("export const {name} ="))?;
    rest.split(';').next()?.trim().parse().ok()
}

#[test]
fn the_panel_reads_the_status_schema_the_cli_prints() {
    let reads = mod_schema(PANEL);

    assert_eq!(reads, Some(status::SCHEMA));
}

#[test]
fn the_review_mod_reads_the_review_and_state_schemas_the_cli_prints() {
    let reads = mod_schema(REVIEW);

    let state_reads = constant(REVIEW, "STATE_SCHEMA");

    assert_eq!(reads, Some(review::SCHEMA));
    assert_eq!(state_reads, Some(space_state::SCHEMA));
}

#[test]
fn the_reavr_mod_reads_the_pull_request_schema_the_cli_prints() {
    let reads = mod_schema(include_str!("../../../mods/reavr/logic.js"));

    assert_eq!(reads, Some(pr::SCHEMA));
}

#[test]
fn the_settings_mod_reads_the_settings_schema_the_cli_prints() {
    let reads = mod_schema(SETTINGS);

    assert_eq!(reads, Some(settings::SCHEMA));
}

#[test]
fn the_debug_mod_reads_the_state_and_status_schemas_the_cli_prints() {
    let reads = mod_schema(DEBUG);

    let status_reads = constant(DEBUG, "STATUS_SCHEMA");

    assert_eq!(reads, Some(space_state::SCHEMA));
    assert_eq!(status_reads, Some(status::SCHEMA));
}

#[test]
fn the_clean_mod_reads_the_clean_and_state_schemas_the_cli_prints() {
    let reads = mod_schema(CLEAN);

    let state_reads = constant(CLEAN, "STATE_SCHEMA");

    assert_eq!(reads, Some(clean::SCHEMA));
    assert_eq!(state_reads, Some(space_state::SCHEMA));
}

#[test]
fn the_panel_reads_the_inbox_all_schema_the_cli_prints() {
    let reads = constant(PANEL, "ALL_SCHEMA");

    assert_eq!(reads, Some(crate::inbox::all::SCHEMA));
}

#[test]
fn the_menu_reads_the_schemas_the_cli_prints() {
    let doctor_reads = constant(MENU, "DOCTOR_SCHEMA");

    let commands_reads = constant(MENU, "COMMANDS_SCHEMA");

    assert_eq!(doctor_reads, Some(crate::doctor::SCHEMA));
    assert_eq!(commands_reads, Some(crate::commands::SCHEMA));
    assert_eq!(
        constant(MENU, "SETTINGS_SCHEMA"),
        Some(crate::settings::SCHEMA)
    );
    assert_eq!(constant(MENU, "DEMO_SCHEMA"), Some(crate::demo::SCHEMA));
}

#[test]
fn the_demo_dialog_holds_the_tasks_the_demo_comes_with() {
    let tasks = crate::demo::TASKS.map(|task| format!("  \"{}\",\n", task.todo));

    let copy = format!("DEMO_TASKS = [\n{}];", tasks.concat());

    assert!(MENU.contains(&copy), "{copy}");
    assert!(MENU.contains(&format!("MOST_TASKS = {};", crate::demo::MOST_TASKS)));
}
