//! Settings files for other modules' tests, written as `heelr settings set` leaves them.

use std::fs;
use std::path::Path;

use super::{CHANGES, Change, Key, Level, parse};
use crate::state::Log;
use crate::state::{Demo, Space, demo_folder, write_whole};

/// Writes `text` to the engineer's settings `file`, with a change log beside it that records
/// each value it sets, so a space reads them. Text that isn't settings is written alone.
pub(crate) fn recorded(file: &Path, text: &str) {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder).unwrap();
    }
    fs::write(file, text).unwrap();
    let Ok(set) = parse(text, file) else {
        return;
    };
    let log = Log::new(file.with_file_name(CHANGES));
    for key in Key::every(&[&set]) {
        if let Some(value) = key.of(&set) {
            let change = Change {
                at: 1,
                key: key.name().to_string(),
                old: None,
                new: Some(value),
                level: Level::User,
            };
            log.append(&change).unwrap();
        }
    }
}

/// The space `name` under `root`, once a demo runs in it.
pub(crate) fn demo_in(root: &Path, name: &str, fake: bool) -> Space {
    let demo = Demo {
        space: name.to_string(),
        folder: demo_folder(root),
        at: 7,
        fake,
    };
    let pointer = Space::own(root, name).unwrap().demo_pointer();
    write_whole(&pointer, &serde_json::to_string(&demo).unwrap()).unwrap();
    Space::new(root, name).unwrap()
}
