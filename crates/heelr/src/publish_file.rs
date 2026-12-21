//! The `file` publisher: a copy of the progress report's page at a place the engineer
//! chose, such as a shared drive or a static site's folder.
//!
//! `heelr report file <path>` sets the place for a space. Each render then ends with a
//! copy: `heelr report render`, `heelr report on`, and the watcher's own renders. The
//! copy is the page as it was rendered, so it holds nothing the page leaves out.

use std::fs;
use std::path::{self, Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::Error;
use crate::hc::{Hc, space_of};
use crate::report;
use crate::state::{Space, try_write_whole};

/// One setting of where the copy goes, as a line of `report-file.jsonl`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Setting {
    /// When it was set, in milliseconds since the Unix epoch.
    pub at: u64,
    /// Where the copy goes. `None` when `heelr report file --off` stopped the copying.
    pub path: Option<PathBuf>,
}

/// What `heelr report file` did.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Set {
    pub schema: u32,
    pub space: String,
    /// Where the copy goes from now on, and where one was made at once. `None` when the
    /// copying stopped.
    pub path: Option<PathBuf>,
    /// Whether the space's watcher renders the page, and so keeps the copy up to date.
    pub on: bool,
}

impl Set {
    /// The result as a person reads it in a terminal.
    pub fn to_text(&self) -> String {
        match (&self.path, self.on) {
            (Some(path), true) => format!(
                "the progress report for space {} is copied to {}",
                self.space,
                path.display()
            ),
            (Some(path), false) => format!(
                "the progress report for space {} is copied to {} at each render: run `heelr report on` to have the watcher keep it up to date",
                self.space,
                path.display()
            ),
            (None, _) => format!(
                "the progress report for space {} is no longer copied",
                self.space
            ),
        }
    }
}

/// Where the space's page is copied. `None` until `heelr report file` sets a place, and
/// after `heelr report file --off`.
///
/// # Errors
///
/// Returns [`Error::State`] when the space's `report-file.jsonl` can't be read.
pub fn destination(space: &Space) -> Result<Option<PathBuf>, Error> {
    let settings = space.report_file().read::<Setting>()?.records;
    Ok(settings.into_iter().next_back().and_then(|last| last.path))
}

/// Copies the space's rendered page to the place `heelr report file` set, and returns
/// that place. It does nothing when no place is set. It calls nothing but the file
/// system, so the watcher can publish after every render.
///
/// # Errors
///
/// Returns [`Error::State`] when the setting or the rendered page can't be read, and
/// [`Error::Publish`] when the copy can't be written.
pub fn publish(space: &Space) -> Result<Option<PathBuf>, Error> {
    let Some(to) = destination(space)? else {
        return Ok(None);
    };
    let from = space.report();
    let page = fs::read_to_string(&from).map_err(|source| Error::State { path: from, source })?;
    copy(&page, &to)?;
    Ok(Some(to))
}

/// Copies `page`, the HTML a render just made, to the place `heelr report file` set, and
/// returns that place. It does nothing when no place is set. The caller holds the page,
/// so nothing another render wrote since can be copied in its place.
pub(crate) fn publish_page(space: &Space, page: &str) -> Result<Option<PathBuf>, Error> {
    let Some(to) = destination(space)? else {
        return Ok(None);
    };
    copy(page, &to)?;
    Ok(Some(to))
}

/// Has the page for `space`, or for the space this runs in, copied to `path` from now
/// on. It renders the page and makes the first copy at once, so a place that can't be
/// written is refused and the place set before it holds. A relative `path` starts from
/// the current folder, and is recorded in full, because the watcher runs somewhere else.
///
/// # Errors
///
/// Returns [`Error::NoSpace`] when no space is named and this doesn't run in one, and
/// [`Error::SpaceName`] for a space id that can't be a folder name. Returns [`Error::Publish`] when
/// `path` can't be made absolute or the copy can't be written, and [`Error::State`] when the page
/// or the setting can't be written.
pub fn set(
    hc: &impl Hc,
    root: &Path,
    space: Option<&str>,
    path: &Path,
    at: u64,
) -> Result<Set, Error> {
    let space_id = space_of(hc, space)?;
    let folder = Space::new(root, &space_id)?;
    let to = path::absolute(path).map_err(|source| Error::Publish {
        path: path.to_path_buf(),
        source,
    })?;

    let (_, page) = report::render_unpublished(hc, root, &space_id, at)?;
    copy(&page, &to)?;
    folder.report_file().append(&Setting {
        at,
        path: Some(to.clone()),
    })?;

    Ok(Set {
        schema: report::SCHEMA,
        space: space_id,
        path: Some(to),
        on: report::is_on(&folder)?,
    })
}

/// Stops the copying for `space`, or for the space this runs in. The last copy stays
/// where it is, as it last was.
///
/// # Errors
///
/// Returns [`Error::NoSpace`] when no space is named and this doesn't run in one, and
/// [`Error::SpaceName`] for a space id that can't be a folder name. Returns [`Error::State`] when
/// the setting can't be written or the report switch can't be read.
pub fn clear(hc: &impl Hc, root: &Path, space: Option<&str>, at: u64) -> Result<Set, Error> {
    let space_id = space_of(hc, space)?;
    let folder = Space::new(root, &space_id)?;

    folder.report_file().append(&Setting { at, path: None })?;

    Ok(Set {
        schema: report::SCHEMA,
        space: space_id,
        path: None,
        on: report::is_on(&folder)?,
    })
}

/// Writes `page` to `to`, whole: a reader of `to` never gets half a page.
fn copy(page: &str, to: &Path) -> Result<(), Error> {
    try_write_whole(to, page).map_err(|source| Error::Publish {
        path: to.to_path_buf(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hc::fake::FakeHc;
    use crate::hc::{Detail, SPACE_LABEL};

    /// A space, `sp1`, with one terminal, which is the one this runs in.
    fn hc() -> FakeHc {
        FakeHc {
            own_address: Some("t1".to_string()),
            terminals: vec![Detail {
                address: "t1".to_string(),
                labels: [(SPACE_LABEL.to_string(), "sp1".to_string())].into(),
                ..Detail::default()
            }],
            ..FakeHc::default()
        }
    }

    fn names_in(folder: &Path) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn destination_is_none_until_a_place_is_set() {
        let state = tempfile::tempdir().unwrap();
        let space = Space::new(state.path(), "sp1").unwrap();

        let destination = destination(&space).unwrap();

        assert_eq!(destination, None);
    }

    #[test]
    fn set_records_the_place_and_copies_the_page_at_once() {
        let state = tempfile::tempdir().unwrap();
        let shared = tempfile::tempdir().unwrap();
        let to = shared.path().join("site").join("sp1.html");
        let space = Space::new(state.path(), "sp1").unwrap();

        let set = set(&hc(), state.path(), None, &to, 7).unwrap();

        assert_eq!(
            set,
            Set {
                schema: 1,
                space: "sp1".to_string(),
                path: Some(to.clone()),
                on: false,
            }
        );
        assert_eq!(
            space.report_file().read::<Setting>().unwrap().records,
            [Setting {
                at: 7,
                path: Some(to.clone()),
            }]
        );
        assert_eq!(destination(&space).unwrap(), Some(to.clone()));
        let copy = fs::read_to_string(&to).unwrap();
        assert!(copy.contains("<h1>Space sp1</h1>"), "{copy}");
        assert_eq!(copy, fs::read_to_string(space.report()).unwrap());
        assert_eq!(names_in(to.parent().unwrap()), ["sp1.html"]);
    }

    /// A file that's removed when the test ends, however it ends.
    struct Removed(PathBuf);

    impl Drop for Removed {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    #[test]
    fn set_records_a_relative_path_in_full() {
        let state = tempfile::tempdir().unwrap();
        let name = format!("heelr-test-{}.html", std::process::id());
        let space = Space::new(state.path(), "sp1").unwrap();
        let full = Removed(std::env::current_dir().unwrap().join(&name));

        let set = set(&hc(), state.path(), Some("sp1"), Path::new(&name), 0).unwrap();

        assert_eq!(set.path, Some(full.0.clone()));
        assert_eq!(destination(&space).unwrap(), Some(full.0.clone()));
    }

    #[test]
    fn set_refuses_a_place_that_cannot_be_written_and_keeps_the_one_before() {
        let state = tempfile::tempdir().unwrap();
        let shared = tempfile::tempdir().unwrap();
        let first = shared.path().join("first.html");
        let blocked = shared.path().join("blocked.html");
        fs::create_dir_all(blocked.join("in-the-way")).unwrap();
        let space = Space::new(state.path(), "sp1").unwrap();
        set(&hc(), state.path(), None, &first, 1).unwrap();

        let result = set(&hc(), state.path(), None, &blocked, 2);

        assert!(
            matches!(&result, Err(Error::Publish { path, .. }) if *path == blocked),
            "{result:?}"
        );
        assert_eq!(destination(&space).unwrap(), Some(first));
        assert_eq!(names_in(shared.path()), ["blocked.html", "first.html"]);
    }

    #[test]
    fn set_says_whether_the_watcher_keeps_the_copy_up_to_date() {
        let state = tempfile::tempdir().unwrap();
        let shared = tempfile::tempdir().unwrap();
        let to = shared.path().join("sp1.html");
        let before = set(&hc(), state.path(), None, &to, 1).unwrap();
        report::turn_on(&hc(), state.path(), None, 2).unwrap();

        let after = set(&hc(), state.path(), None, &to, 3).unwrap();

        assert!(!before.on);
        assert!(after.on);
        assert_eq!(
            before.to_text(),
            format!(
                "the progress report for space sp1 is copied to {} at each render: run `heelr report on` to have the watcher keep it up to date",
                to.display()
            )
        );
        assert_eq!(
            after.to_text(),
            format!(
                "the progress report for space sp1 is copied to {}",
                to.display()
            )
        );
    }

    #[test]
    fn set_in_one_space_leaves_another_without_a_place() {
        let state = tempfile::tempdir().unwrap();
        let shared = tempfile::tempdir().unwrap();

        set(&hc(), state.path(), None, &shared.path().join("a.html"), 1).unwrap();

        let other = Space::new(state.path(), "sp2").unwrap();
        assert_eq!(destination(&other).unwrap(), None);
    }

    #[test]
    fn clear_stops_the_copying_and_leaves_the_last_copy() {
        let state = tempfile::tempdir().unwrap();
        let shared = tempfile::tempdir().unwrap();
        let to = shared.path().join("sp1.html");
        let space = Space::new(state.path(), "sp1").unwrap();
        set(&hc(), state.path(), None, &to, 1).unwrap();
        let copy = fs::read_to_string(&to).unwrap();

        let cleared = clear(&hc(), state.path(), None, 2).unwrap();
        let published = report::render(&hc(), state.path(), None, 60_000)
            .unwrap()
            .published;

        assert_eq!(
            cleared,
            Set {
                schema: 1,
                space: "sp1".to_string(),
                path: None,
                on: false,
            }
        );
        assert_eq!(destination(&space).unwrap(), None);
        assert_eq!(published, None);
        assert_eq!(fs::read_to_string(&to).unwrap(), copy);
        assert_eq!(
            cleared.to_text(),
            "the progress report for space sp1 is no longer copied"
        );
    }

    #[test]
    fn publish_does_nothing_when_no_place_is_set() {
        let state = tempfile::tempdir().unwrap();
        let space = Space::new(state.path(), "sp1").unwrap();

        let published = publish(&space).unwrap();

        assert_eq!(published, None);
    }

    #[test]
    fn publish_replaces_the_copy_with_the_page_as_it_is_now() {
        let state = tempfile::tempdir().unwrap();
        let shared = tempfile::tempdir().unwrap();
        let to = shared.path().join("sp1.html");
        let space = Space::new(state.path(), "sp1").unwrap();
        set(&hc(), state.path(), None, &to, 1).unwrap();
        fs::write(space.report(), "the page, rendered again").unwrap();

        let published = publish(&space).unwrap();

        assert_eq!(published, Some(to.clone()));
        assert_eq!(fs::read_to_string(&to).unwrap(), "the page, rendered again");
        assert_eq!(names_in(shared.path()), ["sp1.html"]);
    }

    #[test]
    fn publish_page_copies_the_page_it_is_given_and_not_the_one_on_disk() {
        let state = tempfile::tempdir().unwrap();
        let shared = tempfile::tempdir().unwrap();
        let to = shared.path().join("sp1.html");
        let space = Space::new(state.path(), "sp1").unwrap();
        set(&hc(), state.path(), None, &to, 1).unwrap();
        fs::write(space.report(), "a page another render wrote").unwrap();

        let published = publish_page(&space, "the page this render made").unwrap();

        assert_eq!(published, Some(to.clone()));
        assert_eq!(
            fs::read_to_string(&to).unwrap(),
            "the page this render made"
        );
    }

    #[test]
    fn publish_page_does_nothing_when_no_place_is_set() {
        let state = tempfile::tempdir().unwrap();
        let space = Space::new(state.path(), "sp1").unwrap();

        let published = publish_page(&space, "the page").unwrap();

        assert_eq!(published, None);
    }

    #[test]
    fn publish_names_the_place_it_could_not_write() {
        let state = tempfile::tempdir().unwrap();
        let shared = tempfile::tempdir().unwrap();
        let to = shared.path().join("sp1.html");
        let space = Space::new(state.path(), "sp1").unwrap();
        set(&hc(), state.path(), None, &to, 1).unwrap();
        fs::remove_file(&to).unwrap();
        fs::create_dir_all(to.join("in-the-way")).unwrap();

        let error = publish(&space).unwrap_err();

        assert!(
            error.to_string().starts_with(&format!(
                "couldn't copy the progress report to {}: ",
                to.display()
            )),
            "{error}"
        );
    }

    #[test]
    fn publish_names_the_page_when_it_was_never_rendered() {
        let state = tempfile::tempdir().unwrap();
        let shared = tempfile::tempdir().unwrap();
        let space = Space::new(state.path(), "sp1").unwrap();
        space
            .report_file()
            .append(&Setting {
                at: 1,
                path: Some(shared.path().join("sp1.html")),
            })
            .unwrap();

        let result = publish(&space);

        assert!(
            matches!(&result, Err(Error::State { path, .. }) if *path == space.report()),
            "{result:?}"
        );
        assert_eq!(names_in(shared.path()), [""; 0]);
    }

    #[test]
    fn render_copies_the_page_to_the_place_that_is_set() {
        let state = tempfile::tempdir().unwrap();
        let shared = tempfile::tempdir().unwrap();
        let to = shared.path().join("sp1.html");
        set(&hc(), state.path(), None, &to, 0).unwrap();

        let rendered = report::render(&hc(), state.path(), None, 1_795_000_380_000).unwrap();

        assert_eq!(rendered.published, Some(to.clone()));
        let copy = fs::read_to_string(&to).unwrap();
        assert!(copy.contains("Rendered 2026-11-18 11:13 UTC"), "{copy}");
        assert_eq!(
            rendered.to_text(),
            format!(
                "rendered {}, and copied it to {}",
                rendered.path.display(),
                to.display()
            )
        );
    }
}
