//! A folder that only this user can open, and that a killed command leaves.

use super::*;

#[test]
fn private_folder_removes_what_a_killed_command_left_once_no_other_is_in_use() {
    let state = TempDir::new().unwrap();
    let parent = state.path().join("compare");
    let left = parent.join("left");
    let open = || PrivateFolder::new_in(&parent).unwrap();

    let first = open();
    fs::create_dir(&left).unwrap();
    let second = open();
    let kept = [first.path(), second.path(), &left].map(Path::exists);
    drop((first, second));
    // A program another test starts can hold a copy of the lock until it runs.
    let mut third = None;
    let removed = try_again(|| {
        let opened = open();
        if left.exists() {
            return Err(io::Error::other("a copy of the lock is still held"));
        }
        third = Some(opened);
        Ok(())
    });

    assert_eq!(kept, [true; 3]);
    removed.unwrap();
    assert!(third.is_some_and(|third| third.path().exists()));
}

#[cfg(unix)]
#[test]
fn private_folder_opens_for_this_user_alone() {
    use std::os::unix::fs::PermissionsExt;
    let state = TempDir::new().unwrap();

    let private = PrivateFolder::new_in(&state.path().join("compare")).unwrap();

    let mode = fs::metadata(private.path()).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);
}
