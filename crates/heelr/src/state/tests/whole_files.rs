//! `write_whole`, which replaces a file in one step.

use std::assert_matches;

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

    assert_matches!(&result, Err(Error::State { path: failed, .. }) if *failed == path);
    assert_eq!(names_in(folder.path()), ["page.html"]);
}

#[test]
fn move_folder_moves_all_of_a_folder() {
    let folder = tempfile::tempdir().unwrap();
    let [from, to] = ["from", "to"].map(|name| folder.path().join(name));
    write_whole(&from.join("page.html"), "text").unwrap();

    move_folder(&from, &to).unwrap();

    assert_eq!(fs::read_to_string(to.join("page.html")).unwrap(), "text");
    assert!(!from.exists());
}

#[test]
fn try_again_waits_out_a_file_that_is_open_for_a_moment() {
    let mut left = 3;

    let result = try_again(|| {
        left -= 1;
        if left > 0 {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(())
    });

    assert!(result.is_ok());
    assert_eq!(left, 0);
}

#[test]
fn try_again_tries_once_when_nothing_is_there_and_gives_up_on_what_stays_open() {
    let failing = |kind: io::ErrorKind| {
        let mut tries = 0;
        let result = try_again(|| {
            tries += 1;
            Err(kind.into())
        });
        (result.map_err(|error| error.kind()), tries)
    };

    let missing = failing(io::ErrorKind::NotFound);
    let (open, tries) = failing(io::ErrorKind::PermissionDenied);

    assert_eq!(missing, (Err(io::ErrorKind::NotFound), 1));
    assert_eq!(open, Err(io::ErrorKind::PermissionDenied));
    assert!(tries > 1);
}

#[cfg(windows)]
#[test]
fn move_folder_waits_for_a_file_in_it_that_another_handle_has_open() {
    let folder = tempfile::tempdir().unwrap();
    let [from, to] = ["from", "to"].map(|name| folder.path().join(name));
    write_whole(&from.join("page.html"), "text").unwrap();
    let open = File::open(from.join("page.html")).unwrap();
    let reader = thread::spawn(move || {
        thread::sleep(Duration::from_millis(200));
        drop(open);
    });

    move_folder(&from, &to).unwrap();

    reader.join().unwrap();
    assert!(to.join("page.html").is_file());
}
