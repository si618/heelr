//! What the reflection's tests share: a space with learnings, and a terminal in it.

use std::fs;
use std::path::Path;

use serde_json::json;
use tempfile::TempDir;

use crate::hc::fake::{FakeHc, terminal};
use crate::hc::{FirstMessage, REFLECTION_LABEL, REFLECTOR_TEMPLATE, ROLE_LABEL, SPACE_LABEL};
use crate::state::Space;

/// 2026-12-12 06:00 UTC, in milliseconds since the Unix epoch.
pub(crate) const AT: u64 = 1_797_055_200_000;

/// A state folder that holds space `sp1`.
pub(crate) fn state() -> TempDir {
    let state = tempfile::tempdir().unwrap();
    fs::create_dir_all(state.path().join("spaces").join("sp1")).unwrap();
    state
}

pub(crate) fn sp1(root: &Path) -> Space {
    Space::new(root, "sp1").unwrap()
}

/// This process runs in terminal `t2` of space `sp1`, whose `heelr.role` is `role`.
pub(crate) fn in_terminal(role: Option<&str>) -> FakeHc {
    let mut labels = vec![(SPACE_LABEL, "sp1")];
    labels.extend(role.map(|role| (ROLE_LABEL, role)));
    FakeHc {
        own_address: Some("t2".to_string()),
        terminals: vec![terminal("t2", &labels)],
        ..FakeHc::default()
    }
}

/// Records learning `id` in `space`, from a terminal of `role` on `run`.
pub(crate) fn learned(space: &Space, id: &str, role: Option<&str>, run: Option<&str>) {
    let mut learning = json!({
        "id": id, "at": AT, "folder": "/work", "about": "prompt",
        "happened": format!("{id} happened"), "helped": format!("{id} would have helped"),
    });
    if let Some(role) = role {
        learning["role"] = json!(role);
    }
    if let Some(run) = run {
        learning["run"] = json!(run);
    }
    space.learnings().append(&learning).unwrap();
}

/// The terminal of the drover or the engineer in `sp1`, with the reflector's template
/// installed, and an `hc` that gives a reflector its task.
pub(crate) fn ready(role: Option<&str>) -> FakeHc {
    FakeHc {
        templates: vec![REFLECTOR_TEMPLATE.to_string()],
        first_message: Some(FirstMessage {
            sent: true,
            reason: None,
        }),
        ..in_terminal(role)
    }
}

/// This process runs in terminal `t9` of space `sp1`, whose reflector reads reflection `n`.
pub(crate) fn as_reflector(n: &str) -> FakeHc {
    FakeHc {
        own_address: Some("t9".to_string()),
        terminals: vec![terminal(
            "t9",
            &[
                (SPACE_LABEL, "sp1"),
                (ROLE_LABEL, "reflector"),
                (REFLECTION_LABEL, n),
            ],
        )],
        ..FakeHc::default()
    }
}

/// Records in `space` that a reflection written for a reflector covers `learnings`, and has
/// `citable` lines in its digest.
pub(crate) fn for_reflector(space: &Space, n: u32, learnings: &[&str], citable: usize) {
    space
        .reflections()
        .append(&json!({ "n": n, "at": AT, "learnings": learnings, "citable": citable }))
        .unwrap();
}

/// Records in `space` suggestion `id` of reflection `n`.
pub(crate) fn suggested(space: &Space, id: &str, n: u32) {
    space
        .suggestions()
        .append(&json!({
            "record": "suggestion", "id": id, "reflection": n, "at": AT, "target": "repository",
            "where": "AGENTS.md", "summary": format!("{id} is wrong"), "change": format!("change {id}"),
            "learnings": ["L1"], "digest": ["D1"],
        }))
        .unwrap();
}

/// Records in `space` that the reflector of reflection `n` is done.
pub(crate) fn finished(space: &Space, n: u32) {
    space
        .suggestions()
        .append(&json!({ "record": "done", "reflection": n, "at": AT }))
        .unwrap();
}
