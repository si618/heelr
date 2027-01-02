//! How a commit's checks stand, from GitHub's answer to one GraphQL query.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::Error;
use crate::error::Repr;
use crate::provider::plain;

/// Asks for the first 100 checks of `$commit`, which is the most one page holds.
pub(crate) const QUERY: &str = "\
query($owner: String!, $name: String!, $commit: GitObjectID!) {
  repository(owner: $owner, name: $name) {
    visibility
    object(oid: $commit) {
      ... on Commit {
        statusCheckRollup {
          contexts(first: 100) {
            pageInfo { hasNextPage }
            nodes {
              __typename
              ... on CheckRun {
                name status conclusion detailsUrl databaseId startedAt completedAt
                checkSuite { workflowRun { event workflow { name } } }
              }
              ... on StatusContext { context state targetUrl }
            }
          }
        }
      }
    }
  }
}";

/// How a check stands, in the order a reader needs them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CheckState {
    Failed,
    Running,
    /// GitHub gave a state that Reavr doesn't know, so it counts as neither passed nor failed.
    Unknown,
    Passed,
    Skipped,
}

/// The latest run of one check. Each text but the address is one plain line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    pub name: String,
    /// The workflow it's in, with the event that started it, such as `CI (push)`.
    pub workflow: Option<String>,
    pub state: CheckState,
    /// The state in words, such as `timed out`. One that isn't known is as GitHub names it.
    pub says: String,
    /// Its page, as a stranger gave it, so it might be no web address.
    pub url: Option<String>,
}

/// The checks of a commit, the failures first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Checks {
    pub checks: Vec<Check>,
    /// Whether GitHub has more checks than the 100 it was asked for.
    pub more: bool,
}

#[derive(Deserialize)]
struct Answer {
    data: Data,
}

#[derive(Deserialize)]
struct Data {
    repository: Repository,
}

#[derive(Deserialize)]
struct Repository {
    visibility: String,
    /// `None` when the repository lacks the commit.
    object: Option<Commit>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Commit {
    /// `None` for a commit with no check.
    status_check_rollup: Option<Rollup>,
}

#[derive(Deserialize)]
struct Rollup {
    contexts: Contexts,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Contexts {
    page_info: PageInfo,
    nodes: Vec<Node>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PageInfo {
    has_next_page: bool,
}

#[derive(Deserialize)]
#[serde(tag = "__typename")]
enum Node {
    CheckRun(Run),
    StatusContext(Status),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Run {
    name: String,
    status: String,
    conclusion: Option<String>,
    details_url: Option<String>,
    database_id: Option<u64>,
    /// In UTC, so a later time sorts after an earlier one. `None` until it starts.
    started_at: Option<String>,
    completed_at: Option<String>,
    check_suite: Suite,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Suite {
    /// `None` for a check that GitHub Actions doesn't run.
    workflow_run: Option<WorkflowRun>,
}

#[derive(Deserialize)]
struct WorkflowRun {
    event: String,
    workflow: Workflow,
}

#[derive(Deserialize)]
struct Workflow {
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    context: String,
    state: String,
    target_url: Option<String>,
}

/// What GitHub's name for a state means, and its words. A check that can no longer pass without
/// another run counts as failed.
fn meaning(state: &str) -> (CheckState, String) {
    let (means, says) = match state {
        "FAILURE" => (CheckState::Failed, "failed"),
        "ERROR" => (CheckState::Failed, "error"),
        "TIMED_OUT" => (CheckState::Failed, "timed out"),
        "CANCELLED" => (CheckState::Failed, "cancelled"),
        "ACTION_REQUIRED" => (CheckState::Failed, "needs action"),
        "STARTUP_FAILURE" => (CheckState::Failed, "didn't start"),
        "STALE" => (CheckState::Failed, "stale"),
        "IN_PROGRESS" => (CheckState::Running, "running"),
        "QUEUED" => (CheckState::Running, "queued"),
        "REQUESTED" => (CheckState::Running, "requested"),
        "WAITING" => (CheckState::Running, "waiting"),
        "PENDING" => (CheckState::Running, "pending"),
        "EXPECTED" => (CheckState::Running, "expected"),
        "SUCCESS" => (CheckState::Passed, "passed"),
        "SKIPPED" => (CheckState::Skipped, "skipped"),
        "NEUTRAL" => (CheckState::Skipped, "neutral"),
        other => return (CheckState::Unknown, plain(other)),
    };
    (means, says.to_string())
}

impl Run {
    /// Which run of a check is the latest: the one with the highest id. GitHub may leave that out,
    /// so then it's one still to start, or the last to start, or to end without a start.
    fn age(&self) -> (Option<u64>, bool, Option<&str>) {
        let at = self.started_at.as_deref().or(self.completed_at.as_deref());
        let waits = self.started_at.is_none() && self.status != "COMPLETED";
        (self.database_id, waits, at)
    }

    /// What makes another run one of the same check.
    fn key(&self) -> (String, Option<(String, String)>) {
        let of = self.check_suite.workflow_run.as_ref();
        let workflow = of.map(|run| (run.workflow.name.clone(), run.event.clone()));
        (self.name.clone(), workflow)
    }

    fn into_check(self) -> Check {
        let state = match self.conclusion {
            Some(conclusion) if self.status == "COMPLETED" => conclusion,
            _ => self.status,
        };
        let (state, says) = meaning(&state);
        let workflow = self.check_suite.workflow_run;
        Check {
            name: plain(&self.name),
            workflow: workflow.map(|run| plain(&format!("{} ({})", run.workflow.name, run.event))),
            state,
            says,
            url: self.details_url,
        }
    }
}

impl From<Status> for Check {
    fn from(status: Status) -> Self {
        let (state, says) = meaning(&status.state);
        Self {
            name: plain(&status.context),
            workflow: None,
            state,
            says,
            url: status.target_url,
        }
    }
}

/// Reads GitHub's `answer` to [`QUERY`] about `repository`, and refuses one of a repository that
/// isn't public. The rollup's own state isn't read, because it counts a run that was replaced.
pub(crate) fn read(repository: String, answer: &[u8]) -> Result<Checks, Error> {
    let Answer { data } =
        serde_json::from_slice(answer).map_err(|source| Repr::Answer { source })?;
    if data.repository.visibility != "PUBLIC" {
        return Err(Repr::Private { repository }.into());
    }
    let commit = data.repository.object.ok_or(Repr::NoCommit)?;
    let Some(Rollup { contexts }) = commit.status_check_rollup else {
        return Ok(Checks::default());
    };
    let mut latest = BTreeMap::<_, Run>::new();
    let mut checks = Vec::new();
    for node in contexts.nodes {
        match node {
            // GitHub gives only the latest status of each context.
            Node::StatusContext(status) => checks.push(Check::from(status)),
            Node::CheckRun(run) => {
                let key = run.key();
                if latest.get(&key).is_none_or(|kept| kept.age() <= run.age()) {
                    latest.insert(key, run);
                }
            }
        }
    }
    checks.extend(latest.into_values().map(Run::into_check));
    checks.sort_by_cached_key(|it| (it.state, it.workflow.clone(), it.name.clone()));
    Ok(Checks {
        checks,
        more: contexts.page_info.has_next_page,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::ErrorKind;

    /// GitHub's answer for a commit with the checks `nodes`.
    fn answer(nodes: &[Value]) -> Value {
        let contexts = json!({"pageInfo": {"hasNextPage": false}, "nodes": nodes});
        let object = json!({"statusCheckRollup": {"state": "FAILURE", "contexts": contexts}});
        json!({"data": {"repository": {"visibility": "PUBLIC", "object": object}}})
    }

    fn read_of(answer: &Value) -> Result<Checks, Error> {
        read("contoso/site".to_string(), answer.to_string().as_bytes())
    }

    /// A run of the check `build` of the workflow `CI`, which a push started.
    fn run(status: &str, conclusion: Value, started: Value) -> Value {
        let workflow = json!({"event": "push", "workflow": {"name": "CI"}});
        json!({
            "__typename": "CheckRun", "name": "build", "status": status, "conclusion": conclusion,
            "detailsUrl": "https://example.com/1", "startedAt": started,
            "checkSuite": {"workflowRun": workflow},
        })
    }

    fn done(conclusion: &str, started: &str) -> Value {
        run("COMPLETED", json!(conclusion), json!(started))
    }

    /// The state of each check that's read of `nodes`, in words.
    fn says(nodes: &[Value]) -> Vec<String> {
        let read = read_of(&answer(nodes)).unwrap();
        read.checks.into_iter().map(|check| check.says).collect()
    }

    const EARLY: &str = "2027-01-02T01:00:00Z";
    const LATER: &str = "2027-01-02T01:05:00Z";

    #[test]
    fn read_gives_each_kind_of_check_its_name_workflow_and_address() {
        let status = json!({
            "__typename": "StatusContext", "context": "deploy", "state": "PENDING",
            "targetUrl": null,
        });

        let read = read_of(&answer(&[status, done("FAILURE", EARLY)])).unwrap();

        let [build, deploy] = &read.checks[..] else {
            panic!("{read:?}")
        };
        assert_eq!(build.name, "build");
        assert_eq!(build.workflow.as_deref(), Some("CI (push)"));
        assert_eq!(build.url.as_deref(), Some("https://example.com/1"));
        assert_eq!((deploy.name.as_str(), &deploy.workflow), ("deploy", &None));
        assert_eq!((deploy.state, &deploy.url), (CheckState::Running, &None));
        assert!(!read.more);
    }

    #[test]
    fn read_keeps_the_latest_run_wherever_github_lists_it() {
        let (old, new) = (done("CANCELLED", EARLY), done("SUCCESS", LATER));

        assert_eq!(says(&[old.clone(), new.clone()]), ["passed"]);
        assert_eq!(says(&[new, old]), ["passed"]);
    }

    #[test]
    fn read_takes_a_run_that_is_still_to_start_as_the_latest() {
        let queued = run("QUEUED", Value::Null, Value::Null);

        assert_eq!(says(&[queued, done("FAILURE", LATER)]), ["queued"]);
    }

    #[test]
    fn read_takes_a_newer_run_that_was_cancelled_before_it_started() {
        let with = |mut run: Value, field: &str, value: Value| {
            run[field] = value;
            run
        };
        let never_started = run("COMPLETED", json!("CANCELLED"), Value::Null);

        // The older one waited so long that it started after the newer one was cancelled.
        let old = with(
            done("SUCCESS", LATER),
            "databaseId",
            json!(5_000_000_001_u64),
        );
        let new = with(
            never_started.clone(),
            "databaseId",
            json!(5_000_000_002_u64),
        );
        let new = with(new, "completedAt", json!(EARLY));
        let no_id = with(never_started, "completedAt", json!(LATER));

        assert_eq!(says(&[new.clone(), old.clone()]), ["cancelled"]);
        assert_eq!(says(&[old, new]), ["cancelled"]);
        assert_eq!(says(&[no_id, done("SUCCESS", EARLY)]), ["cancelled"]);
    }

    #[test]
    fn read_tells_apart_checks_of_another_name_workflow_or_event() {
        let changed = |at: &str, to: &str| {
            let mut other = done("SUCCESS", LATER);
            *other.pointer_mut(at).unwrap() = json!(to);
            other
        };

        let all = says(&[
            done("FAILURE", EARLY),
            changed("/name", "test"),
            changed("/checkSuite/workflowRun/workflow/name", "Site"),
            changed("/checkSuite/workflowRun/event", "pull_request"),
        ]);

        assert_eq!(all, ["failed", "passed", "passed", "passed"]);
    }

    #[test]
    fn meaning_passes_success_alone_and_names_a_state_it_does_not_know() {
        use CheckState::{Failed, Running, Skipped};
        for (state, means) in [
            ("FAILURE", Failed),
            ("ERROR", Failed),
            ("TIMED_OUT", Failed),
            ("CANCELLED", Failed),
            ("ACTION_REQUIRED", Failed),
            ("STARTUP_FAILURE", Failed),
            ("STALE", Failed),
            ("IN_PROGRESS", Running),
            ("QUEUED", Running),
            ("REQUESTED", Running),
            ("WAITING", Running),
            ("PENDING", Running),
            ("EXPECTED", Running),
            ("SKIPPED", Skipped),
            ("NEUTRAL", Skipped),
        ] {
            assert_eq!(meaning(state).0, means, "{state}");
        }

        assert_eq!(meaning("SUCCESS").0, CheckState::Passed);
        let unknown = (CheckState::Unknown, "HALF_DONE".to_string());
        assert_eq!(meaning("HALF\u{202e}_DONE"), unknown);
    }

    #[test]
    fn read_gives_a_run_that_is_not_done_its_status_whatever_it_concluded() {
        let running = run("IN_PROGRESS", json!("SUCCESS"), json!(EARLY));
        let no_conclusion = run("COMPLETED", Value::Null, json!(EARLY));

        assert_eq!(says(&[running]), ["running"]);
        assert_eq!(says(&[no_conclusion]), ["COMPLETED"]);
    }

    #[test]
    fn read_puts_failures_first_then_running_unknown_passed_and_skipped() {
        let states = ["SKIPPED", "SUCCESS", "NEW", "FAILURE"].map(|state| {
            let mut check = done(state, EARLY);
            check["name"] = json!(state);
            check
        });
        let mut running = run("IN_PROGRESS", Value::Null, json!(EARLY));
        running["name"] = json!("running");

        let all = says(&[&states[..], &[running]].concat());

        assert_eq!(all, ["failed", "running", "NEW", "passed", "skipped"]);
    }

    #[test]
    fn read_leaves_no_hidden_or_turned_text_in_a_name() {
        let mut check = done("SUCCESS", EARLY);
        check["name"] = json!("bu\u{202e}ild\n\u{1b}[31m");
        check["checkSuite"]["workflowRun"]["workflow"]["name"] = json!("C\u{200b}I");

        let read = read_of(&answer(&[check])).unwrap();

        assert_eq!(read.checks[0].name, "build [31m");
        assert_eq!(read.checks[0].workflow.as_deref(), Some("CI (push)"));
    }

    #[test]
    fn read_says_when_there_are_more_and_gives_none_for_a_commit_without_any() {
        let mut more = answer(&[done("SUCCESS", EARLY)]);
        more["data"]["repository"]["object"]["statusCheckRollup"]["contexts"]["pageInfo"]["hasNextPage"] =
            json!(true);
        let mut none = answer(&[]);
        none["data"]["repository"]["object"]["statusCheckRollup"] = Value::Null;

        assert!(read_of(&more).unwrap().more);
        assert_eq!(read_of(&none).unwrap(), Checks::default());
    }

    #[test]
    fn read_refuses_a_repository_that_is_not_public_and_a_commit_it_lacks() {
        for hidden in ["PRIVATE", "INTERNAL"] {
            let mut answer = answer(&[]);
            answer["data"]["repository"]["visibility"] = json!(hidden);
            let refused = read_of(&answer).unwrap_err();
            assert_eq!(refused.kind(), ErrorKind::Private, "{hidden}");
        }
        let mut gone = answer(&[]);
        gone["data"]["repository"]["object"] = Value::Null;

        let refused = read_of(&gone).unwrap_err();

        assert_eq!(refused.to_string(), "GitHub no longer has the commit");
        assert!(refused.is_answer() && !Error::from(Repr::Late).is_answer());
    }
}
