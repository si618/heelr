//! A log: appending a record, reading the records, and the lock both take.

use std::assert_matches;
use std::collections::BTreeMap;

use super::*;
use crate::error::error_of;

#[test]
fn read_finds_no_records_in_a_missing_log() {
    let folder = tempfile::tempdir().unwrap();
    let log = Log::new(folder.path().join("news.jsonl"));

    let read = log.read::<Note>().unwrap();

    assert_eq!(
        read,
        Records {
            records: vec![],
            skipped: 0
        }
    );
}

#[test]
fn tail_gives_the_last_records_with_the_oldest_first() {
    let folder = tempfile::tempdir().unwrap();
    let log = Log::new(folder.path().join("watch.jsonl"));
    for n in 1..=4 {
        log.append(&Note { n }).unwrap();
    }

    let last = log.tail::<Note>(3).unwrap();
    let all = log.tail::<Note>(9).unwrap();
    let missing = Log::new(folder.path().join("none.jsonl")).tail::<Note>(3);

    assert_eq!(last, [Note { n: 2 }, Note { n: 3 }, Note { n: 4 }]);
    assert_eq!(all.len(), 4);
    assert_eq!(missing.unwrap(), []);
}

#[test]
fn tail_reads_only_the_end_of_a_long_log() {
    let folder = tempfile::tempdir().unwrap();
    let log = Log::new(folder.path().join("watch.jsonl"));
    // Each line is 15 bytes, so the log is a little over twice what `tail` reads.
    let count = 2 * TAIL_BYTES as u32 / 15 + 10;
    let lines: String = (0..count).map(|n| format!("{{\"n\":{n:>8}}}\n")).collect();
    fs::write(log.path(), lines).unwrap();

    let read = log.tail::<Note>(usize::MAX).unwrap();

    let whole = (TAIL_BYTES / 15) as u32;
    assert!(
        (whole - 1..=whole).contains(&(read.len() as u32)),
        "{} records from {TAIL_BYTES} bytes",
        read.len()
    );
    assert_eq!(read.last(), Some(&Note { n: count - 1 }));
    assert_eq!(read[0].n, count - read.len() as u32);
}

#[test]
fn back_gives_the_records_newest_first_until_told_to_stop() {
    let folder = tempfile::tempdir().unwrap();
    let log = Log::new(folder.path().join("watch.jsonl"));
    for n in 1..=5 {
        log.append(&Note { n }).unwrap();
    }
    let mut given = Vec::new();
    let mut all = Vec::new();

    log.back(|note: Note| {
        given.push(note.n);
        note.n != 3
    })
    .unwrap();
    log.back(|note: Note| {
        all.push(note.n);
        true
    })
    .unwrap();
    let missing = Log::new(folder.path().join("none.jsonl")).back(|_: Note| true);

    assert_eq!(given, [5, 4, 3]);
    assert_eq!(all, [5, 4, 3, 2, 1]);
    assert!(missing.is_ok());
}

#[test]
fn back_reads_whole_lines_across_its_reads() {
    let folder = tempfile::tempdir().unwrap();
    let log = Log::new(folder.path().join("watch.jsonl"));
    // Read 5 bytes at a time: a line that isn't a record, a record longer than a read, and a
    // last line with no newline, as a write a crash cut short leaves.
    fs::write(
        log.path(),
        "{\"n\":1}\nnot json\n{\"n\":2}\n{\"n\":        3}\n\n{\"n\":4}\n{\"n\":       5}",
    )
    .unwrap();
    let mut given = Vec::new();

    log.try_back(5, &mut |note: Note| {
        given.push(note.n);
        true
    })
    .unwrap();

    assert_eq!(given, [5, 4, 3, 2, 1]);
}

#[test]
fn append_writes_one_json_line_for_each_record_in_order() {
    let folder = tempfile::tempdir().unwrap();
    let log = Log::new(folder.path().join("news.jsonl"));

    log.append(&Note { n: 1 }).unwrap();
    log.append(&Note { n: 2 }).unwrap();
    let read = log.read::<Note>().unwrap();

    // Fails if `append` and `read` agree with each other but not with JSON lines.
    assert_eq!(
        fs::read_to_string(log.path()).unwrap(),
        "{\"n\":1}\n{\"n\":2}\n"
    );
    assert_eq!(read.records, [Note { n: 1 }, Note { n: 2 }]);
    assert_eq!(read.skipped, 0);
}

#[test]
fn append_creates_the_space_folder() {
    let folder = tempfile::tempdir().unwrap();
    let space = Space::new(folder.path(), "sp8f").unwrap();

    space.news().append(&Note { n: 1 }).unwrap();

    assert!(space.dir().is_dir());
    assert_eq!(space.news().read::<Note>().unwrap().records.len(), 1);
}

#[test]
fn read_skips_and_counts_the_lines_that_hold_no_record() {
    let folder = tempfile::tempdir().unwrap();
    let log = Log::new(folder.path().join("news.jsonl"));
    fs::write(log.path(), "{\"n\":1}\n\nnot json\n{\"m\":2}\n{\"n\":3}\n").unwrap();

    let read = log.read::<Note>().unwrap();

    assert_eq!(read.records, [Note { n: 1 }, Note { n: 3 }]);
    assert_eq!(read.skipped, 2, "a blank line isn't counted");
}

#[test]
fn append_starts_a_new_line_after_a_record_that_was_cut_short() {
    let folder = tempfile::tempdir().unwrap();
    let log = Log::new(folder.path().join("news.jsonl"));
    fs::write(log.path(), "{\"n\":1}\n{\"n\":").unwrap();

    log.append(&Note { n: 3 }).unwrap();
    let read = log.read::<Note>().unwrap();

    assert_eq!(
        fs::read_to_string(log.path()).unwrap(),
        "{\"n\":1}\n{\"n\":\n{\"n\":3}\n"
    );
    assert_eq!(read.records, [Note { n: 1 }, Note { n: 3 }]);
    assert_eq!(read.skipped, 1);
}

#[test]
fn append_waits_while_another_handle_holds_the_lock() {
    let folder = tempfile::tempdir().unwrap();
    let log = Log::new(folder.path().join("news.jsonl"));
    log.append(&Note { n: 1 }).unwrap();
    let holder = File::open(log.path()).unwrap();
    holder.lock().unwrap();
    let (done, appended) = mpsc::channel();
    let writer = {
        let log = log.clone();
        thread::spawn(move || {
            log.append(&Note { n: 2 }).unwrap();
            done.send(()).unwrap();
        })
    };

    let while_locked = appended.recv_timeout(Duration::from_millis(300));
    holder.unlock().unwrap();
    let after_unlock = appended.recv_timeout(Duration::from_secs(10));
    writer.join().unwrap();

    assert!(while_locked.is_err(), "append didn't wait for the lock");
    assert!(after_unlock.is_ok(), "append never finished");
}

#[test]
fn append_after_appends_what_next_makes_from_the_records() {
    let folder = tempfile::tempdir().unwrap();
    let log = Log::new(folder.path().join("threads.jsonl"));
    log.append(&Note { n: 1 }).unwrap();

    let seen = log
        .append_after(|notes: Vec<Note>| Ok((Some(Note { n: 10 }), notes.len())))
        .unwrap();

    assert_eq!(seen, 1);
    assert_eq!(
        fs::read_to_string(log.path()).unwrap(),
        "{\"n\":1}\n{\"n\":10}\n"
    );
}

#[test]
fn append_after_appends_nothing_when_next_gives_none_or_fails() {
    let folder = tempfile::tempdir().unwrap();
    let log = Log::new(folder.path().join("threads.jsonl"));
    log.append(&Note { n: 1 }).unwrap();

    log.append_after(|_: Vec<Note>| Ok((None, ()))).unwrap();
    let failed = log.append_after(|_: Vec<Note>| -> anyhow::Result<(Option<Note>, ())> {
        Err(Error::NoRun.into())
    });

    assert_matches!(error_of(&failed), Some(Error::NoRun));
    assert_eq!(fs::read_to_string(log.path()).unwrap(), "{\"n\":1}\n");
}

#[test]
fn append_after_gives_writers_at_the_same_time_a_count_each() {
    let folder = tempfile::tempdir().unwrap();
    let log = Log::new(folder.path().join("threads.jsonl"));
    let writers: Vec<_> = (0..16)
        .map(|_| {
            let log = log.clone();
            thread::spawn(move || {
                log.append_after(|notes: Vec<Note>| {
                    // A pause between the read and the write lets another writer in,
                    // unless the lock keeps it out.
                    thread::sleep(Duration::from_millis(2));
                    Ok((
                        Some(Note {
                            n: u32::try_from(notes.len()).unwrap() + 1,
                        }),
                        (),
                    ))
                })
                .unwrap();
            })
        })
        .collect();

    for writer in writers {
        writer.join().unwrap();
    }

    let mut counts: Vec<u32> = log
        .read::<Note>()
        .unwrap()
        .records
        .iter()
        .map(|note| note.n)
        .collect();
    counts.sort_unstable();
    assert_eq!(counts, (1..=16).collect::<Vec<_>>());
}

#[test]
fn append_after_or_undo_undoes_what_next_did_when_the_record_cannot_be_appended() {
    let folder = tempfile::tempdir().unwrap();
    let log = Log::new(folder.path().join("reflections.jsonl"));
    let mut undone = None;

    // JSON has no key that is a pair, so the record can't be written.
    let failed = log.append_after_or_undo(
        |_: Vec<BTreeMap<(u32, u32), u32>>| {
            Ok::<_, Error>((Some(BTreeMap::from([((1, 2), 3)])), 7))
        },
        |result| undone = Some(*result),
    );

    assert!(failed.is_err(), "{failed:?}");
    assert_eq!(undone, Some(7));
    assert_eq!(fs::read_to_string(log.path()).unwrap(), "");
}

#[test]
fn append_after_or_undo_skips_undo_when_the_record_is_appended() {
    let folder = tempfile::tempdir().unwrap();
    let log = Log::new(folder.path().join("reflections.jsonl"));
    let mut undone = false;

    let result = log
        .append_after_or_undo(
            |_: Vec<Note>| Ok::<_, Error>((Some(Note { n: 1 }), 7)),
            |_| undone = true,
        )
        .unwrap();

    assert_eq!(result, 7);
    assert!(!undone);
    assert_eq!(fs::read_to_string(log.path()).unwrap(), "{\"n\":1}\n");
}

#[test]
fn append_then_gives_then_what_next_passed_and_keeps_the_record() {
    let folder = tempfile::tempdir().unwrap();
    let log = Log::new(folder.path().join("threads.jsonl"));
    log.append(&Note { n: 1 }).unwrap();

    let result = log
        .append_then(
            |notes: Vec<Note>| Ok((Note { n: 10 }, notes.len())),
            |seen| Ok(seen + 1),
        )
        .unwrap();

    assert_eq!(result, 2);
    assert_eq!(
        fs::read_to_string(log.path()).unwrap(),
        "{\"n\":1}\n{\"n\":10}\n"
    );
}

#[test]
fn append_then_takes_the_record_out_again_when_then_fails() {
    let folder = tempfile::tempdir().unwrap();
    let log = Log::new(folder.path().join("threads.jsonl"));
    // A write that a crash cut short left no line ending.
    fs::write(log.path(), "{\"n\":1}").unwrap();

    let failed = log.append_then(
        |_: Vec<Note>| Ok((Note { n: 10 }, ())),
        |()| -> anyhow::Result<()> { Err(Error::NoRun.into()) },
    );

    assert_matches!(error_of(&failed), Some(Error::NoRun));
    assert_eq!(fs::read_to_string(log.path()).unwrap(), "{\"n\":1}");
}

#[test]
fn append_then_appends_nothing_and_skips_then_when_next_fails() {
    let folder = tempfile::tempdir().unwrap();
    let log = Log::new(folder.path().join("threads.jsonl"));
    log.append(&Note { n: 1 }).unwrap();
    let mut ran = false;

    let failed = log.append_then(
        |_: Vec<Note>| -> anyhow::Result<(Note, ())> { Err(Error::NoRun.into()) },
        |()| {
            ran = true;
            Ok(())
        },
    );

    assert_matches!(error_of(&failed), Some(Error::NoRun));
    assert!(!ran);
    assert_eq!(fs::read_to_string(log.path()).unwrap(), "{\"n\":1}\n");
}

#[test]
fn append_then_has_the_record_in_the_log_before_then_runs() {
    let folder = tempfile::tempdir().unwrap();
    let log = Log::new(folder.path().join("threads.jsonl"));
    log.append(&Note { n: 1 }).unwrap();

    // A `then` that panics stands for a process that's stopped part way: nothing
    // takes the record out again, so the log shows what `then` ran with.
    let stopped = std::panic::catch_unwind(|| {
        log.append_then(
            |_: Vec<Note>| Ok((Note { n: 10 }, ())),
            |()| -> anyhow::Result<()> { panic!("stopped part way") },
        )
    });

    assert!(stopped.is_err());
    assert_eq!(
        fs::read_to_string(log.path()).unwrap(),
        "{\"n\":1}\n{\"n\":10}\n"
    );
}

#[test]
fn read_waits_while_another_handle_holds_the_lock() {
    let folder = tempfile::tempdir().unwrap();
    let log = Log::new(folder.path().join("news.jsonl"));
    log.append(&Note { n: 1 }).unwrap();
    let holder = File::open(log.path()).unwrap();
    holder.lock().unwrap();
    let (done, was_read) = mpsc::channel();
    let reader = {
        let log = log.clone();
        thread::spawn(move || {
            let read = log.read::<Note>().unwrap();
            done.send(read.records.len()).unwrap();
        })
    };

    let while_locked = was_read.recv_timeout(Duration::from_millis(300));
    holder.unlock().unwrap();
    let after_unlock = was_read.recv_timeout(Duration::from_secs(10));
    reader.join().unwrap();

    assert!(while_locked.is_err(), "read didn't wait for the lock");
    assert_eq!(after_unlock, Ok(1));
}

#[test]
fn retain_takes_out_the_records_it_is_told_to_and_leaves_the_other_lines_as_they_were() {
    let folder = tempfile::tempdir().unwrap();
    let log = Log::new(folder.path().join("news.jsonl"));
    fs::write(
        log.path(),
        "{\"n\":1}\n{\"n\": 2, \"more\": true}\nnot a record\n\n{\"n\":3}",
    )
    .unwrap();

    let removed = log
        .retain(|note: &Note| note.n != 1 && note.n != 3)
        .unwrap();

    assert_eq!(removed, 2);
    assert_eq!(
        fs::read_to_string(log.path()).unwrap(),
        "{\"n\": 2, \"more\": true}\nnot a record\n"
    );
}

#[test]
fn retain_leaves_a_log_it_takes_nothing_from_byte_for_byte() {
    let folder = tempfile::tempdir().unwrap();
    let log = Log::new(folder.path().join("news.jsonl"));
    fs::write(log.path(), "{\"n\":1}\n\n{\"n\":2}").unwrap();

    let removed = log.retain(|_: &Note| true).unwrap();

    assert_eq!(removed, 0);
    assert_eq!(
        fs::read_to_string(log.path()).unwrap(),
        "{\"n\":1}\n\n{\"n\":2}"
    );
}

#[test]
fn amend_replaces_and_removes_records_and_leaves_the_other_lines_as_they_were() {
    let folder = tempfile::tempdir().unwrap();
    let log = Log::new(folder.path().join("news.jsonl"));
    fs::write(
        log.path(),
        "{\"n\":1}\n{\"n\": 2, \"more\": true}\nnot a record\n\n{\"n\":3}\n{\"n\":4}",
    )
    .unwrap();

    let seen = log
        .amend(
            |notes: &[Note]| Ok(notes.len()),
            |note| match note.n {
                1 => Amend::Remove,
                3 => Amend::Replace(Note { n: 30 }),
                _ => Amend::Keep,
            },
        )
        .unwrap();

    assert_eq!(seen, 4);
    assert_eq!(
        fs::read_to_string(log.path()).unwrap(),
        "{\"n\": 2, \"more\": true}\nnot a record\n{\"n\":30}\n{\"n\":4}\n"
    );
}

#[test]
fn amend_changes_nothing_when_its_plan_refuses() {
    let folder = tempfile::tempdir().unwrap();
    let log = Log::new(folder.path().join("news.jsonl"));
    fs::write(log.path(), "{\"n\":1}\n").unwrap();

    let refused = log.amend(
        |_: &[Note]| Err::<(), _>(Error::CommentEmpty.into()),
        |_| Amend::Remove,
    );

    assert_matches!(error_of(&refused), Some(Error::CommentEmpty));
    assert_eq!(fs::read_to_string(log.path()).unwrap(), "{\"n\":1}\n");
}

#[test]
fn amend_plans_with_no_record_and_makes_no_log_where_there_was_none() {
    let folder = tempfile::tempdir().unwrap();
    let log = Log::new(folder.path().join("news.jsonl"));

    let seen = log
        .amend(|notes: &[Note]| Ok(notes.len()), |_| Amend::Remove)
        .unwrap();

    assert_eq!(seen, 0);
    assert!(!log.path().exists());
}

#[test]
fn retain_makes_no_log_where_there_was_none() {
    let folder = tempfile::tempdir().unwrap();
    let log = Log::new(folder.path().join("news.jsonl"));

    let removed = log.retain(|_: &Note| false).unwrap();

    assert_eq!(removed, 0);
    assert!(!log.path().exists());
}

#[test]
fn retain_can_empty_a_log_that_is_then_appended_to() {
    let folder = tempfile::tempdir().unwrap();
    let log = Log::new(folder.path().join("news.jsonl"));
    log.append(&Note { n: 1 }).unwrap();
    log.append(&Note { n: 2 }).unwrap();

    let removed = log.retain(|_: &Note| false).unwrap();
    log.append(&Note { n: 3 }).unwrap();

    assert_eq!(removed, 2);
    assert_eq!(fs::read_to_string(log.path()).unwrap(), "{\"n\":3}\n");
}

#[test]
fn move_then_takes_out_the_records_it_names_and_appends_the_others() {
    let folder = tempfile::tempdir().unwrap();
    let log = Log::new(folder.path().join("threads.jsonl"));
    fs::write(
        log.path(),
        "{\"n\":1}\nnot a record\n{ \"n\": 2 }\n{\"n\":3}\n",
    )
    .unwrap();

    let seen = log
        .move_then(
            |notes: &[Note]| {
                let moves = Moves {
                    remove: vec![1],
                    append: vec![Note { n: 2 }],
                };
                Ok((moves, notes.len()))
            },
            Ok,
        )
        .unwrap();

    assert_eq!(seen, 3);
    assert_eq!(
        fs::read_to_string(log.path()).unwrap(),
        "{\"n\":1}\nnot a record\n{\"n\":3}\n{\"n\":2}\n"
    );
}

#[test]
fn move_then_writes_the_log_back_as_it_was_when_then_fails() {
    let folder = tempfile::tempdir().unwrap();
    let log = Log::new(folder.path().join("threads.jsonl"));
    let before = "{\"n\":1}\n{ \"n\": 2 }";
    fs::write(log.path(), before).unwrap();

    let failed = log.move_then(
        |_: &[Note]| {
            let moves = Moves {
                remove: vec![0],
                append: vec![Note { n: 10 }],
            };
            Ok((moves, ()))
        },
        |()| -> anyhow::Result<()> { Err(Error::NoRun.into()) },
    );

    assert_matches!(error_of(&failed), Some(Error::NoRun));
    assert_eq!(fs::read_to_string(log.path()).unwrap(), before);
}

#[test]
fn move_then_changes_nothing_and_skips_then_when_its_plan_refuses() {
    let folder = tempfile::tempdir().unwrap();
    let log = Log::new(folder.path().join("threads.jsonl"));
    log.append(&Note { n: 1 }).unwrap();
    let mut ran = false;

    let failed = log.move_then(
        |_: &[Note]| -> anyhow::Result<(Moves<Note>, ())> { Err(Error::NoRun.into()) },
        |()| {
            ran = true;
            Ok(())
        },
    );

    assert_matches!(error_of(&failed), Some(Error::NoRun));
    assert!(!ran);
    assert_eq!(fs::read_to_string(log.path()).unwrap(), "{\"n\":1}\n");
}
