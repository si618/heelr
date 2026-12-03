//! The installed mods: whether each reads the schema this build prints, and where it is.

use super::*;

#[test]
fn report_fails_a_mod_that_reads_another_schema() {
    let (schema, logic) = other_logic();
    let install = FakeInstall {
        mods: vec![(Some("windows"), logic.leak())],
        ..healthy()
    };

    let report = report(&install);

    let mods = check(&report, "mods");
    assert_eq!(mods.outcome, Outcome::Fail);
    assert_eq!(
        mods.summary,
        format!(
            "the heelr mod on the machine windows reads status schema {schema}, and this heelr prints {}",
            status::SCHEMA
        )
    );
    assert!(!report.ok);
}

#[test]
fn report_fails_a_review_mod_that_reads_another_schema_beside_a_current_panel() {
    let schema = review::SCHEMA + 1;
    let logic = format!("export const SCHEMA = {schema};\n");
    let install = FakeInstall {
        review_mods: vec![(Some("windows"), logic.leak())],
        ..healthy()
    };

    let report = report(&install);

    let review = check(&report, "review-mod");
    assert_eq!(review.outcome, Outcome::Fail);
    assert_eq!(
        review.summary,
        format!(
            "the heelr-review mod on the machine windows reads review schema {schema}, and this heelr prints {}",
            review::SCHEMA
        )
    );
    assert_eq!(check(&report, "mods").outcome, Outcome::Ok);
    assert!(!report.ok);
}

#[test]
fn report_warns_when_no_app_home_holds_the_review_mod() {
    let install = FakeInstall {
        review_mods: vec![],
        ..healthy()
    };

    let report = report(&install);

    let review = check(&report, "review-mod");
    assert_eq!(review.outcome, Outcome::Warn);
    assert_eq!(
        review.summary,
        "no heelr-review mod is in a Herdr app home on this machine or windows"
    );
    assert_eq!(
        review.fix.as_deref(),
        Some("just install-mods <your Herdr app home>")
    );
    assert_eq!(check(&report, "mods").outcome, Outcome::Ok);
}

#[test]
fn report_reads_each_mod_from_its_own_folder() {
    let install = FakeInstall {
        mods: vec![(None, LOGIC)],
        review_mods: vec![(Some("windows"), REVIEW_LOGIC)],
        ..healthy()
    };

    let report = report(&install);

    assert_eq!(check(&report, "mods").summary, reads_own("this machine"));
    assert_eq!(
        check(&report, "review-mod").summary,
        format!(
            "the heelr-review mod on the machine windows reads review schema {}, which this heelr prints",
            review::SCHEMA
        )
    );
}

#[test]
fn report_warns_when_no_app_home_holds_the_mod() {
    let install = FakeInstall {
        mods: vec![],
        ..healthy()
    };

    let report = report(&install);

    let mods = check(&report, "mods");
    assert_eq!(mods.outcome, Outcome::Warn);
    assert_eq!(
        mods.summary,
        "no heelr mod is in a Herdr app home on this machine or windows"
    );
    assert_eq!(
        mods.fix.as_deref(),
        Some("just install-mods <your Herdr app home>")
    );
}

#[test]
fn report_warns_of_a_mod_that_names_no_schema() {
    let install = FakeInstall {
        mods: vec![(None, "export const ORDER = [];\n")],
        ..healthy()
    };

    let report = report(&install);

    assert_eq!(check(&report, "mods").outcome, Outcome::Warn);
}

#[test]
fn report_fails_a_stale_mod_on_another_machine_beside_a_current_one_here() {
    let (schema, logic) = other_logic();
    let install = FakeInstall {
        mods: vec![(Some("windows"), logic.leak()), (None, LOGIC)],
        ..healthy()
    };

    let report = report(&install);

    let mods = check(&report, "mods");
    assert_eq!(mods.outcome, Outcome::Fail);
    assert_eq!(
        mods.summary,
        format!(
            "the heelr mod on the machine windows reads status schema {schema}, and this heelr prints {}",
            status::SCHEMA
        )
    );
}

#[test]
fn report_fails_a_stale_mod_here_beside_a_current_one_on_another_machine() {
    let (_, logic) = other_logic();
    let install = FakeInstall {
        mods: vec![(None, logic.leak()), (Some("windows"), LOGIC)],
        ..healthy()
    };

    let report = report(&install);

    assert_eq!(check(&report, "mods").outcome, Outcome::Fail);
}

#[test]
fn report_names_every_app_home_whose_mod_reads_this_schema() {
    let install = FakeInstall {
        mods: vec![(None, LOGIC), (Some("windows"), LOGIC)],
        ..healthy()
    };

    let report = report(&install);

    let mods = check(&report, "mods");
    assert_eq!(mods.outcome, Outcome::Ok);
    assert_eq!(
        mods.summary,
        reads_own("this machine and the machine windows")
    );
}
