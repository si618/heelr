//! `heelr dock` and `heelr undock`: put Heelr's panel, Reavr's, and the signal into a layout
//! of the Herdr app, and take them out again.
//!
//! A layout is one JSON file in the app home, and the engineer's own layout names their
//! own mods. So Heelr adds its three blocks to the layout that's there and changes nothing
//! else in it. The app reads the file again when it changes, and keeps what the engineer
//! resized or hid in every node the change didn't touch.
//!
//! The blocks are found by their ids, because the app drops a field it doesn't know
//! when it writes a layout again, so no other mark would last.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::{env, fs, io};

use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::error::Error;
use crate::state::{Platform, try_write_whole};

/// The id of the layout node that holds the panel, which `layout.toggle` hides and shows.
pub const PANEL: &str = "heelr";
/// The id of the layout node that holds the signal: a copy of the `heelr` mod with no height
/// that draws nothing, and works out the tab bar button's signal for every space, as
/// `mods/heelr/logic.js` names it. A node with no height still runs, and a hidden one doesn't
/// after a restart.
pub const SIGNAL: &str = "heelr-signal";
/// The id of the layout node that holds Reavr's panel, and the name of the mod that draws it.
pub const REAVR: &str = "reavr";
/// The id of the column that holds both panels, one under the other.
const COLUMN: &str = "heelr-column";
/// The layout Heelr makes from one the app ships, because the app replaces its own on
/// every start.
pub const COPY: &str = "heelr";
/// The copy of the app's tab bar that `just install-layouts` made, before `heelr dock`.
const OLD_TABS: &str = "heelr-tabs";
/// The layouts the app ships, for an app home whose `installed.json` can't be read.
const SHIPPED: [&str; 3] = ["main", "terminals", "win98"];
/// The layout the app shows when nothing says which.
const DEFAULT: &str = "main";

/// The Herdr app home: the folder `HERDR_APP_HOME` names, else `.config/herdr-app` in the
/// home folder, which is where the app keeps it on every platform. `var` reads an
/// environment variable. A variable set to nothing counts as unset.
pub fn app_home(platform: Platform, var: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let folder = |name: &str| {
        var(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    let home = match platform {
        Platform::Linux | Platform::MacOs => "HOME",
        Platform::Windows => "USERPROFILE",
    };
    folder("HERDR_APP_HOME")
        .or_else(|| folder(home).map(|home| home.join(".config").join("herdr-app")))
}

/// The Herdr app home for this process.
pub fn app_home_from_env() -> Option<PathBuf> {
    app_home(Platform::current(), |name| env::var_os(name))
}

/// What a layout lacks, so Heelr has no place in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Missing {
    /// No row holds the block that shows the tab, which the panel goes beside.
    TabRow,
    /// No node holds the list of spaces, which the signal goes under.
    Spaces,
}

impl Missing {
    fn reason(self) -> &'static str {
        match self {
            Self::TabRow => "it has no row that holds the shown tab, which the panel goes beside",
            Self::Spaces => "it has no list of spaces, which the signal goes under",
        }
    }
}

/// Adds each block that a layout's tree lacks, and returns whether it changed. Reavr's goes in
/// only `with_reavr`. `dragged` is the width the engineer dragged Heelr's panel to.
///
/// # Errors
///
/// Returns [`Missing::Spaces`] when the signal is missing and no node holds the list of spaces.
/// Returns [`Missing::TabRow`] when the panel is missing and no row holds the shown tab.
pub fn add(layout: &mut Value, with_reavr: bool, dragged: Option<Value>) -> Result<bool, Missing> {
    let signal = find(layout, SIGNAL).is_none();
    let panel = find(layout, PANEL).is_none();
    let reavr = with_reavr && find(layout, REAVR).is_none();
    // `remove` keeps a column that holds a block of the engineer's, so the panels go back in it.
    let kept = find(layout, COLUMN).is_some();
    // Both places are found before either block goes in, so a refusal changes nothing.
    if signal && find_mut(layout, &holds_spaces).is_none() {
        return Err(Missing::Spaces);
    }
    if panel && !kept && find_mut(layout, &is_tab_row).is_none() {
        return Err(Missing::TabRow);
    }
    if signal && let Some(children) = find_mut(layout, &holds_spaces).and_then(children_mut) {
        let after = children.iter().position(is_spaces).map_or(0, |at| at + 1);
        children.insert(
            after,
            json!({
                "id": SIGNAL,
                "type": "block",
                "size": { "px": 0 },
                "content": { "mod": "heelr", "props": { "signal": true } },
            }),
        );
    }
    if panel && let Some(children) = find_mut(layout, &is_column).and_then(children_mut) {
        children.insert(0, share(PANEL));
    } else if panel && let Some(children) = find_mut(layout, &is_tab_row).and_then(children_mut) {
        children.push(json!({
            "id": PANEL,
            "type": "block",
            "size": { "px": 400 },
            "min": 300,
            "max": 900,
            "content": { "mod": "heelr" },
        }));
    }
    if reavr {
        // A size kept for a panel that was taken out might not be a width.
        add_reavr(layout, dragged.filter(|_| !panel));
    }
    Ok(signal || panel || reavr)
}

fn is_panel(node: &Value) -> bool {
    id(node) == Some(PANEL)
}

fn is_column(node: &Value) -> bool {
    id(node) == Some(COLUMN)
}

/// A panel's block in the column, where the two share the height.
fn share(panel: &str) -> Value {
    json!({
        "id": panel,
        "type": "block",
        "size": { "weight": 1 },
        "min": 120,
        "content": { "mod": panel },
    })
}

/// Puts Reavr's panel under Heelr's: after it in a column that holds it, else in [`COLUMN`],
/// which is made in the place of Heelr's panel, at its width, when there's none.
fn add_reavr(layout: &mut Value, dragged: Option<Value>) {
    let in_column = |node: &Value| {
        node.get("type").and_then(Value::as_str) == Some("column")
            && children(node).iter().any(is_panel)
    };
    let has_place = find_mut(layout, &in_column).is_some();
    let place: &dyn Fn(&Value) -> bool = if has_place { &in_column } else { &is_column };
    if let Some(children) = find_mut(layout, place).and_then(children_mut) {
        let after = children.iter().position(is_panel).map_or(0, |at| at + 1);
        children.insert(after, share(REAVR));
        return;
    }
    // A stack names the child it shows, which is the column from here on.
    let shows_panel = |node: &Value| node.get("active").and_then(Value::as_str) == Some(PANEL);
    if let Some(stack) = find_mut(layout, &shows_panel) {
        stack["active"] = json!(COLUMN);
    }
    let Some(panel) = find_mut(layout, &is_panel) else {
        return;
    };
    let mut column = Map::new();
    column.insert("id".to_string(), json!(COLUMN));
    column.insert("type".to_string(), json!("column"));
    column.insert("gap".to_string(), json!(8));
    for field in ["size", "min", "max"] {
        let moved = panel.as_object_mut().and_then(|it| it.shift_remove(field));
        if let Some(value) = moved {
            column.insert(field.to_string(), value);
        }
    }
    if let Some(dragged) = dragged {
        column.insert("size".to_string(), dragged);
    }
    // A new size in the file has the app drop the width it kept for this node.
    panel["size"] = json!({ "weight": 1 });
    panel["min"] = json!(120);
    column.insert("children".to_string(), json!([panel.take(), share(REAVR)]));
    *panel = Value::Object(column);
}

/// Takes both panels and the signal out of a layout's tree, wherever they are, and the column
/// once it's empty. Returns whether the tree changed.
pub fn remove(layout: &mut Value) -> bool {
    let Some(children) = children_mut(layout) else {
        return false;
    };
    let mut changed = false;
    for child in children.iter_mut() {
        changed |= remove(child);
    }
    let before = children.len();
    children.retain(|child| match id(child) {
        Some(PANEL | SIGNAL | REAVR) => false,
        Some(COLUMN) => !self::children(child).is_empty(),
        _ => true,
    });
    changed || children.len() != before
}

fn id(node: &Value) -> Option<&str> {
    node.get("id").and_then(Value::as_str)
}

fn children(node: &Value) -> &[Value] {
    node.get("children")
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

fn children_mut(node: &mut Value) -> Option<&mut Vec<Value>> {
    node.get_mut("children").and_then(Value::as_array_mut)
}

/// The block that lists the spaces. The app's `main` gives it the id `spaces`, and before
/// herdr-app 0.1.20 the mod `spaces` drew it.
fn is_spaces(node: &Value) -> bool {
    id(node) == Some("spaces")
        || node.pointer("/content/mod").and_then(Value::as_str) == Some("spaces")
}

fn holds_spaces(node: &Value) -> bool {
    children(node).iter().any(is_spaces)
}

/// A row with the block that shows the tab's terminals, so the panel docks beside them.
fn is_tab_row(node: &Value) -> bool {
    node.get("type").and_then(Value::as_str) == Some("row")
        && children(node)
            .iter()
            .any(|child| child.pointer("/content/tab").and_then(Value::as_str) == Some("active"))
}

/// Whether a block in the tree under `node` shows the mod `name`.
fn names_mod(node: &Value, name: &str) -> bool {
    node.pointer("/content/mod").and_then(Value::as_str) == Some(name)
        || children(node).iter().any(|child| names_mod(child, name))
}

/// The node with this id, in the tree under `node`.
fn find<'a>(node: &'a Value, wanted: &str) -> Option<&'a Value> {
    if id(node) == Some(wanted) {
        return Some(node);
    }
    children(node).iter().find_map(|child| find(child, wanted))
}

/// The first node `is` accepts, in the tree under `node`, parents before their children.
fn find_mut<'a>(node: &'a mut Value, is: &dyn Fn(&Value) -> bool) -> Option<&'a mut Value> {
    if is(node) {
        return Some(node);
    }
    children_mut(node)?
        .iter_mut()
        .find_map(|child| find_mut(child, is))
}

/// What `heelr dock` did.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Docked {
    /// The layout that has Heelr's blocks.
    pub layout: String,
    pub file: PathBuf,
    /// Whether the file was written. `false` when it already had each block.
    pub changed: bool,
    /// The layout the app ships that this one was copied from, when Heelr made it.
    pub copied_from: Option<String>,
    /// Whether the app shows this layout, as far as its shared state says.
    pub shown: bool,
    /// Whether the layout has Reavr's panel, which is left out until its mod is installed.
    pub reavr: bool,
}

impl Docked {
    /// The result as a person reads it in a terminal.
    pub fn to_text(&self) -> String {
        let mut text = match (&self.copied_from, self.changed) {
            (Some(from), _) => format!(
                "made the layout {} from {from}, with Heelr's blocks, in {}\nthe Herdr app replaces {from} on every start, so Heelr goes in a copy",
                self.layout,
                self.file.display()
            ),
            (None, true) => format!(
                "docked Heelr's blocks into the layout {}, in {}",
                self.layout,
                self.file.display()
            ),
            (None, false) => format!("the layout {} already has Heelr's blocks", self.layout),
        };
        if !self.reavr {
            text.push_str(
                "\nit has no Reavr panel, because the mod reavr isn't in the Herdr app home",
            );
        }
        if !self.shown {
            text.push_str(&format!(
                "\nto show it, run `herdr-app do layout.switch --name {}`",
                self.layout
            ));
        }
        text
    }
}

/// What `heelr undock` did.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Undocked {
    pub layout: String,
    pub file: PathBuf,
    /// Whether the file was written. `false` when it had none of the blocks.
    pub changed: bool,
}

impl Undocked {
    /// The result as a person reads it in a terminal.
    pub fn to_text(&self) -> String {
        if self.changed {
            format!(
                "took Heelr's blocks out of the layout {}, in {}",
                self.layout,
                self.file.display()
            )
        } else {
            format!("the layout {} has none of Heelr's blocks", self.layout)
        }
    }
}

/// [`Error::NoAppHome`], with the ways to give one.
fn no_app_home() -> anyhow::Error {
    Error::NoAppHome
        .advise("pass --app-home, or set HERDR_APP_HOME, or HOME (USERPROFILE on Windows)")
}

/// Docks Heelr into the layout `name` of the app home, or into the one the app shows.
/// A layout of the engineer's own is changed in place. One the app ships is copied to
/// [`COPY`] first, unless that layout is already there, and the copy is docked into.
///
/// # Errors
///
/// Returns [`Error::NoAppHome`] when no app home is known, and [`Error::LayoutName`] when the name
/// can't be a layout's file name. Returns [`Error::Layout`] when the layout can't be read or
/// written, has no place for the panel or the signal, or is the one `just install-layouts` made.
pub fn dock(home: Option<&Path>, name: Option<&str>) -> anyhow::Result<Docked> {
    let home = home.ok_or_else(no_app_home)?;
    let shown = shown_layout(home);
    let named = checked(name.unwrap_or(&shown))?;
    let from = is_shipped(home, named).then(|| named.to_string());
    let layout = if from.is_some() { COPY } else { named };
    let file = layout_file(home, layout);
    // A copy that's already there holds what the engineer did to it, so it's docked into
    // as it is, and the app's layout isn't read again.
    let copied_from = from.clone().filter(|_| !file.exists());
    let source = match &copied_from {
        Some(from) => layout_file(home, from),
        None => file.clone(),
    };
    let (text, mut tree) = read(&source)?;
    // The layout `just install-layouts` made has the same name and both blocks, so it would
    // pass for a docked copy, and the engineer would stay on the layout this replaces.
    if from.is_some() && names_mod(&tree, OLD_TABS) {
        return Err(Error::Layout {
            path: file,
            reason: format!(
                "it's the layout `just install-layouts` made, with the tab bar {OLD_TABS}: delete it and the folder mods/{OLD_TABS} beside it, then run `heelr dock` again"
            ),
        }.into());
    }

    let dragged = dragged_width(home, layout, &tree);
    let installed = home.join("mods").join(REAVR).join("mod.json").exists();
    let added = add(&mut tree, installed, dragged).map_err(|missing| Error::Layout {
        path: source.clone(),
        reason: missing.reason().to_string(),
    })?;
    let changed = added || copied_from.is_some();
    if changed {
        write(&file, &tree, &text)?;
    }

    Ok(Docked {
        shown: layout == shown,
        layout: layout.to_string(),
        file,
        changed,
        copied_from,
        reavr: find(&tree, REAVR).is_some(),
    })
}

/// Takes Heelr out of the layout `name` of the app home, or out of the one the app shows.
/// The app's own layouts never hold it, so there the layout is [`COPY`], when there is one.
///
/// # Errors
///
/// Returns [`Error::NoAppHome`] when no app home is known, and [`Error::LayoutName`] when the name
/// can't be a layout's file name. Returns [`Error::Layout`] when the layout can't be read or
/// written.
pub fn undock(home: Option<&Path>, name: Option<&str>) -> anyhow::Result<Undocked> {
    let home = home.ok_or_else(no_app_home)?;
    let shown = shown_layout(home);
    let named = checked(name.unwrap_or(&shown))?;
    let layout = if is_shipped(home, named) { COPY } else { named };
    let file = layout_file(home, layout);
    // The app's own layout never holds Heelr, so with no copy there's nothing to take out.
    if layout != named && !file.exists() {
        return Ok(Undocked {
            layout: named.to_string(),
            file: layout_file(home, named),
            changed: false,
        });
    }
    let (text, mut tree) = read(&file)?;

    let changed = remove(&mut tree);
    if changed {
        write(&file, &tree, &text)?;
    }

    Ok(Undocked {
        layout: layout.to_string(),
        file,
        changed,
    })
}

fn layout_file(home: &Path, name: &str) -> PathBuf {
    home.join("layouts").join(format!("{name}.json"))
}

/// The width the engineer dragged Heelr's panel to, which the app keeps beside the layout. As
/// the app does, it drops one from before the size in the file, which `tree` holds, changed.
fn dragged_width(home: &Path, layout: &str, tree: &Value) -> Option<Value> {
    let kept = home
        .join("layouts")
        .join(".state")
        .join(format!("{layout}.json"));
    let kept: Value = serde_json::from_str(&fs::read_to_string(kept).ok()?).ok()?;
    // The app keeps the file with each size as an `f32`, so `400` there is `400.0`.
    let in_file = |tree| {
        let size = find(tree, PANEL)?.get("size");
        let number = |unit| Some(size?.get(unit)?.as_f64()? as f32);
        Some([number("px"), number("weight")])
    };
    let then = kept.get("file").and_then(in_file);
    if then.is_some() && then != in_file(tree) {
        return None;
    }
    // A weight is a share of a height, from a drag in the column.
    let size = kept.pointer("/nodes/heelr/size")?;
    size.get("px").is_some().then(|| size.clone())
}

/// A layout's name as the app takes one: a file name with no folder in it.
fn checked(name: &str) -> anyhow::Result<&str> {
    let plain = !name.is_empty()
        && name != "."
        && name != ".."
        && !name.contains(['/', '\\', ':'])
        && !name.starts_with('.');
    if plain {
        Ok(name)
    } else {
        Err(Error::LayoutName {
            name: name.to_string(),
        }
        .advise("name a file in the app home's layouts folder, without its .json"))
    }
}

/// The layout the app shows, which it keeps as `layout` in its shared state. The app's
/// default when the file isn't there or doesn't say.
fn shown_layout(home: &Path) -> String {
    shown_name(fs::read_to_string(home.join("shared.json")).ok().as_deref())
}

/// The layout an app home shows, from the text of its `shared.json`. The app's default
/// when there's no text or it doesn't say.
pub fn shown_name(shared: Option<&str>) -> String {
    shared
        .and_then(|text| serde_json::from_str::<Value>(text).ok())
        .and_then(|shared| shared.get("layout")?.as_str().map(str::to_string))
        .unwrap_or_else(|| DEFAULT.to_string())
}

/// Where the layout `name` is, from an app home, with the forward slashes `hc file read`
/// takes. `None` for a name that isn't one file in `layouts/`.
pub fn layout_path(name: &str) -> Option<String> {
    checked(name)
        .ok()
        .map(|name| format!("layouts/{name}.json"))
}

/// What a layout holds of Heelr, for `heelr doctor`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Held {
    pub panel: bool,
    pub reavr: bool,
    pub signal: bool,
    /// It names the tab bar `just install-layouts` made, so it's that layout or a copy.
    pub old_tabs: bool,
}

/// What the layout with this text holds of Heelr, or `None` when the text isn't JSON.
pub fn held(text: &str) -> Option<Held> {
    let tree: Value = serde_json::from_str(text).ok()?;
    Some(Held {
        panel: find(&tree, PANEL).is_some(),
        reavr: find(&tree, REAVR).is_some(),
        signal: find(&tree, SIGNAL).is_some(),
        old_tabs: names_mod(&tree, OLD_TABS),
    })
}

/// Whether the app ships the layout `name`, and so replaces its file on every start. The
/// app lists what it installed in `installed.json`, a layout as `layout:<name>`.
fn is_shipped(home: &Path, name: &str) -> bool {
    let installed = fs::read_to_string(home.join("installed.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok());
    match installed.as_ref().and_then(Value::as_object) {
        Some(installed) => installed.contains_key(&format!("layout:{name}")),
        None => SHIPPED.contains(&name),
    }
}

fn read(file: &Path) -> anyhow::Result<(String, Value)> {
    let refused = |reason: String| Error::Layout {
        path: file.to_path_buf(),
        reason,
    };
    let text = fs::read_to_string(file).map_err(|source| {
        refused(if source.kind() == io::ErrorKind::NotFound {
            "no such layout".to_string()
        } else {
            source.to_string()
        })
    })?;
    let tree = serde_json::from_str(&text).map_err(|source| refused(source.to_string()))?;
    Ok((text, tree))
}

/// Writes the tree as the app writes a layout: two spaces a level. It ends with a line
/// break when `before`, the text it was read from, did. So a layout the app wrote changes
/// only where a block goes in or comes out, and one formatted by hand takes the app's
/// format, as it does when the app writes it.
fn write(file: &Path, tree: &Value, before: &str) -> anyhow::Result<()> {
    let refused = |reason: String| Error::Layout {
        path: file.to_path_buf(),
        reason,
    };
    let mut text =
        serde_json::to_string_pretty(tree).map_err(|source| refused(source.to_string()))?;
    if before.ends_with('\n') {
        text.push('\n');
    }
    Ok(try_write_whole(file, &text).map_err(|source| refused(source.to_string()))?)
}

#[cfg(test)]
mod tests {
    use std::assert_matches;

    use super::*;
    use crate::error::error_of;

    /// The parts of the app's `main` that Heelr docks into, as herdr-app 0.1.18 ships it.
    fn main_layout() -> Value {
        json!({
            "id": "root",
            "type": "row",
            "children": [
                { "id": "sidebar", "type": "column", "children": [
                    { "id": "sidebar-lists", "type": "column", "children": [
                        { "id": "spaces", "type": "block", "content": { "mod": "spaces" } },
                        { "id": "agents", "type": "block", "content": { "mod": "agents" } },
                    ] },
                ] },
                { "id": "work", "type": "column", "children": [
                    { "id": "tabs", "type": "block", "content": { "mod": "my-tabs" } },
                    { "id": "work-body", "type": "row", "children": [
                        { "id": "main", "type": "block", "content": { "tab": "active" } },
                        { "id": "panel", "type": "column", "hidden": true, "children": [] },
                    ] },
                ] },
            ],
        })
    }

    fn ids(node: &Value) -> Vec<String> {
        let mut all = vec![id(node).unwrap_or_default().to_string()];
        all.extend(children(node).iter().flat_map(ids));
        all
    }

    /// An app home with the layout `name` in it, and the app's `main` listed as shipped.
    fn home_with(name: &str, layout: &Value) -> tempfile::TempDir {
        let home = tempfile::tempdir().unwrap();
        fs::create_dir(home.path().join("layouts")).unwrap();
        let text = format!("{}\n", serde_json::to_string_pretty(layout).unwrap());
        fs::write(layout_file(home.path(), name), text).unwrap();
        fs::write(
            home.path().join("installed.json"),
            r#"{"layout:main":{"json":"d25b"},"tabs":{}}"#,
        )
        .unwrap();
        let reavr = home.path().join("mods").join(REAVR);
        fs::create_dir_all(&reavr).unwrap();
        fs::write(reavr.join("mod.json"), "{}").unwrap();
        home
    }

    fn layout_in(home: &Path, name: &str) -> Value {
        serde_json::from_str(&fs::read_to_string(layout_file(home, name)).unwrap()).unwrap()
    }

    #[test]
    fn add_puts_the_signal_under_the_spaces_and_the_panel_last_beside_the_tab() {
        let mut layout = main_layout();

        let changed = add(&mut layout, true, None).unwrap();

        assert!(changed);
        assert_eq!(
            ids(&layout),
            [
                "root",
                "sidebar",
                "sidebar-lists",
                "spaces",
                "heelr-signal",
                "agents",
                "work",
                "tabs",
                "work-body",
                "main",
                "panel",
                "heelr-column",
                "heelr",
                "reavr"
            ]
        );
        assert_eq!(
            find(&layout, SIGNAL),
            Some(&json!({
                "id": "heelr-signal",
                "type": "block",
                "size": { "px": 0 },
                "content": { "mod": "heelr", "props": { "signal": true } },
            }))
        );
        assert_eq!(
            find(&layout, COLUMN),
            Some(&json!({
                "id": "heelr-column",
                "type": "column",
                "gap": 8,
                "size": { "px": 400 },
                "min": 300,
                "max": 900,
                "children": [
                    { "id": "heelr", "type": "block", "content": { "mod": "heelr" }, "size": { "weight": 1 }, "min": 120 },
                    { "id": "reavr", "type": "block", "size": { "weight": 1 }, "min": 120, "content": { "mod": "reavr" } },
                ],
            }))
        );
    }

    /// `heelr dock` of a layout whose app keeps the size `kept` for the node `heelr`, from
    /// when that node had 400 pixels in the file, or wasn't in it if `layout` has none.
    fn docked_with_size(layout: &Value, kept: &str) -> Value {
        let home = home_with("mine", layout);
        let state = home.path().join("layouts").join(".state");
        fs::create_dir(&state).unwrap();
        let file = match find(layout, PANEL) {
            Some(_) => r#"{"children":[{"id":"heelr","size":{"px":400.0}}]}"#,
            None => r#"{"children":[]}"#,
        };
        let kept = format!(r#"{{"nodes":{{"heelr":{{"size":{kept}}}}},"file":{file}}}"#);
        fs::write(state.join("mine.json"), kept).unwrap();
        dock(Some(home.path()), Some("mine")).unwrap();
        layout_in(home.path(), "mine")
    }

    #[test]
    fn dock_adds_reavr_under_a_panel_at_the_width_it_was_dragged_to() {
        let mut alone = main_layout();
        add(&mut alone, false, None).unwrap();
        find_mut(&mut alone, &is_panel).unwrap()["hidden"] = json!(true);

        let layout = docked_with_size(&alone, r#"{"px":520.0}"#);

        let column = find(&layout, COLUMN).unwrap();
        assert_eq!(column["size"], json!({ "px": 520.0 }));
        assert_eq!(ids(column), ["heelr-column", "heelr", "reavr"]);
        assert_eq!(column["children"][0]["hidden"], true);
    }

    #[test]
    fn dock_takes_no_width_from_a_share_of_the_height_or_a_panel_taken_out() {
        let mut alone = main_layout();
        add(&mut alone, false, None).unwrap();

        let weight = docked_with_size(&alone, r#"{"weight":1.3}"#);
        let taken_out = docked_with_size(&main_layout(), r#"{"px":200.0}"#);

        for layout in [weight, taken_out] {
            assert_eq!(find(&layout, COLUMN).unwrap()["size"], json!({ "px": 400 }));
        }
    }

    #[test]
    fn dock_keeps_a_width_set_in_the_file_since_the_panel_was_dragged() {
        let mut alone = main_layout();
        add(&mut alone, false, None).unwrap();
        find_mut(&mut alone, &is_panel).unwrap()["size"] = json!({ "px": 600 });

        let layout = docked_with_size(&alone, r#"{"px":520.0}"#);

        assert_eq!(find(&layout, COLUMN).unwrap()["size"], json!({ "px": 600 }));
    }

    #[test]
    fn dock_leaves_reavr_out_until_its_mod_is_in_the_app_home() {
        let home = home_with("mine", &main_layout());
        let installed = home.path().join("mods").join(REAVR);
        fs::rename(&installed, home.path().join("later")).unwrap();

        let without = dock(Some(home.path()), Some("mine")).unwrap();
        let before = layout_in(home.path(), "mine");
        fs::rename(home.path().join("later"), &installed).unwrap();
        dock(Some(home.path()), Some("mine")).unwrap();

        let said = without.to_text();
        assert!(said.contains("\nit has no Reavr panel, because"), "{said}");
        assert_eq!(find(&before, PANEL).unwrap()["size"], json!({ "px": 400 }));
        assert!(find(&before, COLUMN).is_none());
        assert!(!names_mod(&before, REAVR));
        let after = layout_in(home.path(), "mine");
        assert_eq!(ids(find(&after, COLUMN).unwrap()), [COLUMN, PANEL, REAVR]);
    }

    #[test]
    fn add_puts_reavr_after_a_panel_in_the_engineers_own_column_and_remove_keeps_that() {
        let mut layout = main_layout();
        let moved = json!({ "id": "heelr", "type": "block", "size": { "px": 200 } });
        let lists = "/children/0/children/0/children";
        let children = layout.pointer_mut(lists).unwrap().as_array_mut().unwrap();
        children.insert(0, moved.clone());

        add(&mut layout, true, None).unwrap();

        let lists = layout.pointer(lists).unwrap();
        assert_eq!(lists[0], moved);
        assert_eq!(lists[1]["id"], "reavr");
        assert!(find(&layout, COLUMN).is_none());
        remove(&mut layout);
        assert_eq!(layout, main_layout());
    }

    #[test]
    fn remove_keeps_a_column_that_holds_a_block_of_the_engineers_and_add_fills_it_again() {
        let mut layout = main_layout();
        add(&mut layout, true, None).unwrap();
        let column = find_mut(&mut layout, &|node| id(node) == Some(COLUMN)).unwrap();
        children_mut(column).unwrap().push(json!({ "id": "clock" }));

        remove(&mut layout);

        assert_eq!(ids(find(&layout, COLUMN).unwrap()), [COLUMN, "clock"]);
        let mut elsewhere = layout.clone();
        let sidebar = elsewhere.pointer_mut("/children/0").unwrap();
        *sidebar = json!({ "type": "row", "children": [sidebar.take(), { "id": "heelr" }] });
        for (mut layout, panels) in [
            (layout, &[COLUMN, PANEL, REAVR, "clock"][..]),
            (elsewhere, &[COLUMN, REAVR, "clock"]),
        ] {
            add(&mut layout, true, None).unwrap();

            assert_eq!(ids(find(&layout, COLUMN).unwrap()), panels);
            assert_eq!(ids(&layout).iter().filter(|id| *id == COLUMN).count(), 1);
        }
    }

    #[test]
    fn add_has_a_stack_that_showed_the_panel_show_the_column() {
        let mut layout = main_layout();
        let panel = json!({ "id": "heelr", "type": "block" });
        layout["children"][1]["children"][1]["children"][1] =
            json!({ "id": "panel", "type": "stack", "active": "heelr", "children": [panel] });

        add(&mut layout, true, None).unwrap();

        let stack = find(&layout, "panel").unwrap();
        assert_eq!(stack["active"], "heelr-column");
        assert_eq!(ids(stack), ["panel", "heelr-column", "heelr", "reavr"]);
    }

    #[test]
    fn add_changes_nothing_in_a_layout_that_has_both_blocks() {
        let mut layout = main_layout();
        add(&mut layout, true, None).unwrap();
        let docked = layout.clone();

        let changed = add(&mut layout, true, None).unwrap();

        assert!(!changed);
        assert_eq!(layout, docked);
    }

    #[test]
    fn add_leaves_a_panel_where_the_engineer_moved_it() {
        let mut layout = main_layout();
        let moved = json!({ "id": "heelr", "type": "block", "size": { "px": 520 }, "content": { "mod": "heelr" } });
        layout["children"]
            .as_array_mut()
            .unwrap()
            .insert(0, moved.clone());

        let changed = add(&mut layout, true, None).unwrap();

        assert!(changed, "the signal was still to add");
        assert_eq!(layout["children"][0]["size"], moved["size"]);
        assert_eq!(ids(&layout).iter().filter(|id| *id == PANEL).count(), 1);
    }

    #[test]
    fn add_finds_the_spaces_by_id_when_another_mod_draws_them() {
        let mut layout = main_layout();
        *layout
            .pointer_mut("/children/0/children/0/children/0/content")
            .unwrap() = json!({ "mod": "sheet-side", "props": { "part": "spaces" } });

        add(&mut layout, true, None).unwrap();

        assert_eq!(
            ids(&layout["children"][0]),
            [
                "sidebar",
                "sidebar-lists",
                "spaces",
                "heelr-signal",
                "agents"
            ]
        );
    }

    #[test]
    fn add_refuses_a_layout_with_no_row_for_the_tab_and_changes_nothing() {
        let mut layout = main_layout();
        layout["children"][1]["children"][1]["type"] = json!("column");
        let before = layout.clone();

        let result = add(&mut layout, true, None);

        assert_eq!(result, Err(Missing::TabRow));
        assert_eq!(layout, before);
    }

    #[test]
    fn add_refuses_a_layout_with_no_list_of_spaces_and_changes_nothing() {
        let mut layout = main_layout();
        layout["children"][0]["children"][0]["children"] = json!([]);
        let before = layout.clone();

        let result = add(&mut layout, true, None);

        assert_eq!(result, Err(Missing::Spaces));
        assert_eq!(layout, before);
    }

    #[test]
    fn remove_takes_both_blocks_out_and_leaves_the_rest() {
        let mut layout = main_layout();
        add(&mut layout, true, None).unwrap();

        let changed = remove(&mut layout);

        assert!(changed);
        assert_eq!(layout, main_layout());
    }

    /// `main` with the sidebar's line an install from before 2026-12-19 added, which the
    /// engineer removes by hand.
    fn with_old_line() -> Value {
        let mut layout = main_layout();
        find_mut(&mut layout, &holds_spaces)
            .and_then(children_mut)
            .unwrap()
            .insert(1, json!({ "id": "heelr-line", "type": "block" }));
        layout
    }

    #[test]
    fn add_puts_the_signal_beside_a_leftover_line_and_leaves_the_line() {
        let mut layout = with_old_line();

        add(&mut layout, true, None).unwrap();

        assert_eq!(ids(&layout)[3..6], ["spaces", "heelr-signal", "heelr-line"]);
    }

    #[test]
    fn remove_leaves_a_leftover_line() {
        let mut layout = with_old_line();
        add(&mut layout, true, None).unwrap();

        remove(&mut layout);

        assert_eq!(layout, with_old_line());
    }

    #[test]
    fn remove_changes_nothing_in_a_layout_without_heelr() {
        let mut layout = main_layout();

        let changed = remove(&mut layout);

        assert!(!changed);
        assert_eq!(layout, main_layout());
    }

    #[test]
    fn dock_changes_the_engineers_own_layout_in_place_and_keeps_its_order() {
        let home = home_with("mine", &main_layout());
        fs::write(home.path().join("shared.json"), r#"{"layout":"mine"}"#).unwrap();

        let docked = dock(Some(home.path()), None).unwrap();

        let file = layout_file(home.path(), "mine");
        assert_eq!(
            docked,
            Docked {
                layout: "mine".to_string(),
                file: file.clone(),
                changed: true,
                copied_from: None,
                shown: true,
                reavr: true,
            }
        );
        let text = fs::read_to_string(file).unwrap();
        assert!(
            text.starts_with("{\n  \"id\": \"root\",\n  \"type\": \"row\",\n  \"children\": ["),
            "{text}"
        );
        assert!(text.ends_with("}\n"), "{text}");
        assert!(find(&layout_in(home.path(), "mine"), PANEL).is_some());
    }

    #[test]
    fn dock_writes_a_layout_formatted_by_hand_the_way_the_app_writes_one() {
        let home = home_with("mine", &main_layout());
        let file = layout_file(home.path(), "mine");
        let compact = serde_json::to_string(&main_layout()).unwrap();
        fs::write(&file, &compact).unwrap();

        dock(Some(home.path()), Some("mine")).unwrap();
        undock(Some(home.path()), Some("mine")).unwrap();

        let text = fs::read_to_string(file).unwrap();
        assert_eq!(text, serde_json::to_string_pretty(&main_layout()).unwrap());
        assert_ne!(text, compact);
    }

    #[test]
    fn dock_writes_nothing_the_second_time() {
        let home = home_with("mine", &main_layout());
        dock(Some(home.path()), Some("mine")).unwrap();
        let file = layout_file(home.path(), "mine");
        let first = fs::metadata(&file).unwrap().modified().unwrap();

        let docked = dock(Some(home.path()), Some("mine")).unwrap();

        assert!(!docked.changed);
        assert_eq!(fs::metadata(&file).unwrap().modified().unwrap(), first);
    }

    #[test]
    fn dock_copies_a_layout_the_app_ships_and_leaves_the_apps_own_alone() {
        let home = home_with("main", &main_layout());

        let docked = dock(Some(home.path()), None).unwrap();

        assert_eq!(
            docked,
            Docked {
                layout: "heelr".to_string(),
                file: layout_file(home.path(), "heelr"),
                changed: true,
                copied_from: Some("main".to_string()),
                shown: false,
                reavr: true,
            }
        );
        assert_eq!(layout_in(home.path(), "main"), main_layout());
        assert!(find(&layout_in(home.path(), "heelr"), SIGNAL).is_some());
    }

    #[test]
    fn dock_keeps_a_copy_that_is_already_there() {
        let home = home_with("main", &main_layout());
        let mut mine = main_layout();
        mine["background"] = json!("canvas");
        let text = serde_json::to_string_pretty(&mine).unwrap();
        fs::write(layout_file(home.path(), "heelr"), text).unwrap();

        let docked = dock(Some(home.path()), Some("main")).unwrap();

        assert_eq!(docked.copied_from, None);
        assert_eq!(layout_in(home.path(), "heelr")["background"], "canvas");
        assert!(find(&layout_in(home.path(), "heelr"), PANEL).is_some());
    }

    #[test]
    fn dock_refuses_the_copy_that_install_layouts_made_and_leaves_it() {
        let home = home_with("main", &main_layout());
        let mut old = main_layout();
        add(&mut old, true, None).unwrap();
        old["children"][1]["children"][0]["content"]["mod"] = json!("heelr-tabs");
        let copy = layout_file(home.path(), "heelr");
        let text = serde_json::to_string_pretty(&old).unwrap();
        fs::write(&copy, &text).unwrap();

        let result = dock(Some(home.path()), None);

        let Some(Error::Layout { path, reason }) = error_of(&result) else {
            panic!("{result:?}");
        };
        assert_eq!(path, &copy);
        assert_eq!(
            reason,
            "it's the layout `just install-layouts` made, with the tab bar heelr-tabs: delete it and the folder mods/heelr-tabs beside it, then run `heelr dock` again"
        );
        assert_eq!(fs::read_to_string(copy).unwrap(), text);
    }

    #[test]
    fn dock_takes_a_layout_of_the_engineers_own_that_names_the_old_tab_bar() {
        let mut mine = main_layout();
        mine["children"][1]["children"][0]["content"]["mod"] = json!("heelr-tabs");
        let home = home_with("mine", &mine);

        let docked = dock(Some(home.path()), Some("mine")).unwrap();

        assert!(docked.changed);
    }

    #[test]
    fn dock_names_the_layout_that_has_no_place_for_heelr() {
        let home = home_with(
            "mine",
            &json!({ "id": "root", "type": "row", "children": [] }),
        );

        let result = dock(Some(home.path()), Some("mine"));

        let Some(Error::Layout { path, reason }) = error_of(&result) else {
            panic!("{result:?}");
        };
        assert_eq!(path, &layout_file(home.path(), "mine"));
        assert_eq!(reason, Missing::Spaces.reason());
    }

    #[test]
    fn dock_refuses_a_layout_that_is_not_there() {
        let home = home_with("mine", &main_layout());

        let result = dock(Some(home.path()), Some("other"));

        let Some(Error::Layout { reason, .. }) = error_of(&result) else {
            panic!("{result:?}");
        };
        assert_eq!(reason, "no such layout");
    }

    #[test]
    fn dock_refuses_a_name_with_a_folder_in_it() {
        let home = home_with("mine", &main_layout());

        let result = dock(Some(home.path()), Some("../mine"));

        assert_matches!(error_of(&result), Some(Error::LayoutName { name }) if name == "../mine");
    }

    #[test]
    fn dock_refuses_when_no_variable_names_an_app_home() {
        let result = dock(None, None);

        assert_matches!(error_of(&result), Some(Error::NoAppHome));
    }

    #[test]
    fn undock_gives_back_the_file_dock_changed() {
        let home = home_with("mine", &main_layout());
        let file = layout_file(home.path(), "mine");
        let before = fs::read_to_string(&file).unwrap();
        dock(Some(home.path()), Some("mine")).unwrap();

        let undocked = undock(Some(home.path()), Some("mine")).unwrap();

        assert_eq!(
            undocked,
            Undocked {
                layout: "mine".to_string(),
                file: file.clone(),
                changed: true,
            }
        );
        assert_eq!(fs::read_to_string(file).unwrap(), before);
    }

    #[test]
    fn undock_takes_heelr_out_of_the_copy_when_the_app_shows_its_own_layout() {
        let home = home_with("main", &main_layout());
        dock(Some(home.path()), None).unwrap();

        let undocked = undock(Some(home.path()), None).unwrap();

        assert_eq!(undocked.layout, "heelr");
        assert!(undocked.changed);
        assert_eq!(layout_in(home.path(), "heelr"), main_layout());
    }

    #[test]
    fn undock_has_nothing_to_take_out_of_a_shipped_layout_with_no_copy() {
        let home = home_with("main", &main_layout());

        let undocked = undock(Some(home.path()), None).unwrap();

        assert_eq!(
            undocked,
            Undocked {
                layout: "main".to_string(),
                file: layout_file(home.path(), "main"),
                changed: false,
            }
        );
    }

    #[test]
    fn shown_name_reads_the_layout_and_falls_back_to_the_apps_default() {
        let names = [
            shown_name(Some(r#"{"layout": "mine", "sidebar.width": 283}"#)),
            shown_name(Some(r#"{"sidebar.width": 283}"#)),
            shown_name(Some("not JSON")),
            shown_name(None),
        ];

        assert_eq!(names, ["mine", "main", "main", "main"]);
    }

    #[test]
    fn layout_path_is_one_file_in_layouts_or_nothing() {
        let paths = [layout_path("mine"), layout_path("../mine"), layout_path("")];

        assert_eq!(paths, [Some("layouts/mine.json".to_string()), None, None]);
    }

    #[test]
    fn held_says_which_blocks_of_heelr_a_layout_has() {
        let mut docked = main_layout();
        add(&mut docked, true, None).unwrap();
        let mut signal_only = docked.clone();
        find_mut(&mut signal_only, &is_tab_row)
            .and_then(children_mut)
            .unwrap()
            .retain(|child| id(child) != Some(COLUMN));
        let mut panel_only = docked.clone();
        remove(&mut panel_only);
        add(&mut panel_only, true, None).unwrap();
        find_mut(&mut panel_only, &holds_spaces)
            .and_then(children_mut)
            .unwrap()
            .retain(|child| id(child) != Some(SIGNAL));
        let mut old = docked.clone();
        old["children"][1]["children"][0]["content"]["mod"] = json!("heelr-tabs");

        let found = [&main_layout(), &docked, &signal_only, &panel_only, &old]
            .map(|layout| held(&layout.to_string()).unwrap());

        let held = |panel, signal, old_tabs| Held {
            panel,
            reavr: panel,
            signal,
            old_tabs,
        };
        assert_eq!(
            found,
            [
                held(false, false, false),
                held(true, true, false),
                held(false, true, false),
                held(true, false, false),
                held(true, true, true),
            ]
        );
        assert_eq!(super::held("not JSON"), None);
    }

    #[test]
    fn undock_writes_nothing_to_a_layout_without_heelr() {
        let home = home_with("mine", &main_layout());

        let undocked = undock(Some(home.path()), Some("mine")).unwrap();

        assert!(!undocked.changed);
    }

    #[test]
    fn is_shipped_falls_back_to_the_apps_names_when_installed_json_is_unreadable() {
        let home = tempfile::tempdir().unwrap();

        let shipped = ["main", "win98", "mine"].map(|name| is_shipped(home.path(), name));

        assert_eq!(shipped, [true, true, false]);
    }

    #[test]
    fn shown_layout_is_the_apps_default_when_its_shared_state_does_not_say() {
        let home = tempfile::tempdir().unwrap();
        fs::write(home.path().join("shared.json"), r#"{"toasts":[]}"#).unwrap();

        let shown = shown_layout(home.path());

        assert_eq!(shown, "main");
    }

    #[test]
    fn app_home_takes_the_variable_then_the_home_folder() {
        let var = |set: &'static [(&'static str, &'static str)]| {
            move |name: &str| {
                set.iter()
                    .find(|(key, _)| *key == name)
                    .map(|(_, value)| OsString::from(value))
            }
        };

        let homes = [
            app_home(
                Platform::Linux,
                var(&[("HERDR_APP_HOME", "/app"), ("HOME", "/home/me")]),
            ),
            app_home(
                Platform::Linux,
                var(&[("HERDR_APP_HOME", ""), ("HOME", "/home/me")]),
            ),
            app_home(
                Platform::Windows,
                var(&[("HOME", "/home/me"), ("USERPROFILE", "C:/Users/me")]),
            ),
            app_home(Platform::MacOs, var(&[])),
        ];

        assert_eq!(
            homes,
            [
                Some(PathBuf::from("/app")),
                Some(Path::new("/home/me").join(".config").join("herdr-app")),
                Some(Path::new("C:/Users/me").join(".config").join("herdr-app")),
                None,
            ]
        );
    }

    #[test]
    fn to_text_says_how_to_show_a_layout_the_app_does_not_show() {
        let docked = Docked {
            layout: "heelr".to_string(),
            file: PathBuf::from("heelr.json"),
            changed: true,
            copied_from: Some("main".to_string()),
            shown: false,
            reavr: true,
        };

        let text = docked.to_text();

        assert_eq!(
            text,
            "made the layout heelr from main, with Heelr's blocks, in heelr.json\n\
             the Herdr app replaces main on every start, so Heelr goes in a copy\n\
             to show it, run `herdr-app do layout.switch --name heelr`"
        );
    }

    #[test]
    fn to_text_says_what_changed_in_a_layout_the_app_shows() {
        let docked = |changed| Docked {
            layout: "mine".to_string(),
            file: PathBuf::from("mine.json"),
            changed,
            copied_from: None,
            shown: true,
            reavr: true,
        };
        let undocked = |changed| Undocked {
            layout: "mine".to_string(),
            file: PathBuf::from("mine.json"),
            changed,
        };

        let texts = [
            docked(true).to_text(),
            docked(false).to_text(),
            undocked(true).to_text(),
            undocked(false).to_text(),
        ];

        assert_eq!(
            texts,
            [
                "docked Heelr's blocks into the layout mine, in mine.json",
                "the layout mine already has Heelr's blocks",
                "took Heelr's blocks out of the layout mine, in mine.json",
                "the layout mine has none of Heelr's blocks",
            ]
        );
    }
}
