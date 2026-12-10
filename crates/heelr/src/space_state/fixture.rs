//! What the tests of `heelr state`'s modules share.

use std::fs;

use crate::state::Space;

/// A space whose state folder holds `files`, each a path under it and its bytes.
pub(crate) fn space_with(files: &[(&str, &[u8])]) -> (tempfile::TempDir, Space) {
    let root = tempfile::tempdir().unwrap();
    let space = Space::new(root.path(), "sp1").unwrap();
    for (path, bytes) in files {
        let place = space.dir().join(path);
        fs::create_dir_all(place.parent().unwrap()).unwrap();
        fs::write(place, bytes).unwrap();
    }
    (root, space)
}
