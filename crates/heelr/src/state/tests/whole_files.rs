//! `write_whole`, which replaces a file in one step.

use super::*;

fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn write_whole_creates_the_folder_and_replaces_the_file() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("deep").join("page.html");

    write_whole(&path, "first").unwrap();
    write_whole(&path, "second").unwrap();

    assert_eq!(fs::read_to_string(&path).unwrap(), "second");
    assert_eq!(names_in(path.parent().unwrap()), ["page.html"]);
}

#[test]
fn write_whole_leaves_another_programs_partial_file_alone() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("page.html");
    let theirs = folder.path().join("page.html.0.partial");
    fs::write(&theirs, "half of theirs").unwrap();

    write_whole(&path, "ours").unwrap();

    assert_eq!(fs::read_to_string(&path).unwrap(), "ours");
    assert_eq!(fs::read_to_string(&theirs).unwrap(), "half of theirs");
}

#[test]
fn write_whole_leaves_nothing_behind_when_the_file_cannot_be_replaced() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("page.html");
    fs::create_dir_all(path.join("in-the-way")).unwrap();

    let result = write_whole(&path, "text");

    assert!(
        matches!(&result, Err(Error::State { path: failed, .. }) if *failed == path),
        "{result:?}"
    );
    assert_eq!(names_in(folder.path()), ["page.html"]);
}
