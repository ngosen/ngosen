// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

use super::*;
use crate::engine::{LearnedLists, Learning};
use std::path::PathBuf;
use std::sync::Arc;
use timsen::{Dictionary, Table, ToneStyle};

fn table() -> Arc<Table> {
    Arc::new(Table::from_bytes(include_bytes!("../engine/tiny.timsen").to_vec()).unwrap())
}

/// A directory of its own, removed when the test ends.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("ngosen-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::set_permissions(&self.0, std::os::unix::fs::PermissionsExt::from_mode(0o700));
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn store(dir: &Path) -> DiacriticsStore {
    let path = dir.join("learned");
    DiacriticsStore::new(Dictionary::open(table(), &path), Learning::new(true), path)
}

fn learn(store: &DiacriticsStore) {
    lock(&store.dictionary).learn(&[Some("ngó"), Some("sen")]);
}

fn restore(store: &DiacriticsStore) -> Vec<String> {
    let personal = lock(&store.dictionary).snapshot();
    personal.restore(&["ngo", "sen"], ToneStyle::New)
}

fn lines(path: &Path) -> usize {
    fs::read_to_string(path).unwrap().lines().count()
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = (fs::read_dir(dir).unwrap())
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn forgets(path: &Path) -> String {
    fs::read_to_string(side_path(path, ".forgets")).unwrap_or_default()
}

fn sync(job: &SyncJob) -> io::Result<()> {
    job.sync()
}

#[test]
fn forgetting_empties_the_file_and_the_guesses() {
    let dir = TempDir::new("forget");
    let s = store(&dir.0);
    let table_alone = restore(&s);
    learn(&s);
    assert_ne!(restore(&s), table_alone, "learning changes the guess");
    assert_eq!(s.save_now(sync), Ok(Saved::Written));
    assert!(lines(&s.path) > 1);
    assert_eq!(s.forget(sync), Ok(()));
    assert_eq!(restore(&s), table_alone);
    assert_eq!(lines(&s.path), 1, "only the header is left");
    assert_eq!(s.save_now(sync), Ok(Saved::Unchanged));
}

#[test]
fn forgetting_waits_for_a_save_running() {
    let dir = TempDir::new("forget-saving");
    let s = store(&dir.0);
    learn(&s);
    // A save in the background, held until the test lets it go.
    let (go, wait) = std::sync::mpsc::channel::<()>();
    let job = lock(&s.dictionary).begin_save().unwrap();
    let dictionary = Arc::clone(&s.dictionary);
    *lock(&s.saving) = Some(std::thread::spawn(move || {
        wait.recv().unwrap();
        let written = job.write();
        let finished = lock(&dictionary).finish_save(job, written);
        if let Ok(Some(job)) = finished {
            let synced = job.sync();
            let _ = lock(&dictionary).finish_sync(job, synced);
        }
    }));
    std::thread::scope(|scope| {
        let forgetting = scope.spawn(|| s.forget(sync));
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(!forgetting.is_finished(), "forgetting waits for the save");
        go.send(()).unwrap();
        assert_eq!(forgetting.join().unwrap(), Ok(()));
    });
    assert_eq!(lines(&s.path), 1);
    assert!(!lock(&s.dictionary).is_dirty());
}

#[test]
fn forgetting_an_unreadable_file_lets_saves_work_again() {
    let dir = TempDir::new("forget-broken");
    fs::write(dir.0.join("learned"), "not a dictionary\n").unwrap();
    fs::write(dir.0.join("learned.broken.1"), "set aside before\n").unwrap();
    let s = store(&dir.0);
    learn(&s);
    assert!(s.save_now(sync).is_err(), "an unreadable file is a failure");
    assert_eq!(s.forget(sync), Ok(()));
    assert_eq!(
        names(&dir.0),
        ["learned", "learned.forgets", "learned.lock"]
    );
    learn(&s);
    assert_eq!(s.save_now(sync), Ok(Saved::Written));
    assert_eq!(restore(&store(&dir.0)), restore(&s), "the file reads back");
}

#[test]
fn a_save_into_a_read_only_directory_fails_and_keeps_the_file() {
    // SAFETY: geteuid has no preconditions.
    if unsafe { libc::geteuid() } == 0 {
        return; // root writes anyway
    }
    let dir = TempDir::new("save-read-only");
    let s = store(&dir.0);
    learn(&s);
    assert_eq!(s.save_now(sync), Ok(Saved::Written));
    let before = fs::read(&s.path).unwrap();
    lock(&s.dictionary).learn(&[Some("gõ"), Some("phím")]);
    fs::set_permissions(&dir.0, std::os::unix::fs::PermissionsExt::from_mode(0o500)).unwrap();
    assert!(s.save_now(sync).is_err());
    assert!(s.forget(sync).is_err());
    assert_eq!(fs::read(&s.path).unwrap(), before);
    fs::set_permissions(&dir.0, std::os::unix::fs::PermissionsExt::from_mode(0o700)).unwrap();
    assert_eq!(
        s.save_now(sync),
        Ok(Saved::Written),
        "the save is still owed"
    );
}

#[test]
fn a_failed_sync_is_reported_and_the_next_save_retries() {
    let dir = TempDir::new("save-sync");
    let s = store(&dir.0);
    learn(&s);
    let failed = s.save_now(|_| Err(io::Error::other("disk gone")));
    assert!(failed.is_err_and(|e| e.contains("disk gone")));
    assert_eq!(s.save_now(sync), Ok(Saved::Written));
}

#[test]
fn removing_the_files_of_a_dictionary_not_open() {
    let dir = TempDir::new("remove");
    for name in [
        "learned",
        ".learned.tmp",
        "learned.broken",
        "learned.broken.2",
        "learned.brokenx",
        "learned.broken.x",
        "other",
    ] {
        fs::write(dir.0.join(name), "").unwrap();
    }
    assert!(remove_files(&dir.0.join("learned")).is_ok());
    assert_eq!(
        names(&dir.0),
        [
            "learned.broken.x",
            "learned.brokenx",
            "learned.forgets",
            "learned.lock",
            "other"
        ]
    );
    assert!(
        remove_files(&dir.0.join("learned")).is_ok(),
        "nothing left to remove"
    );
}

#[test]
fn forgetting_removes_what_was_used_lately() {
    let dir = TempDir::new("recency-forget");
    let store = store(&dir.0);
    let recent = recency_path(&store.path);
    store
        .learning
        .teach(&mut lock(&store.dictionary), &[Some("ngó")]);
    assert!(store.save(true));
    assert!(recent.exists());
    store.forget(|_| Ok(())).unwrap();
    assert!(!recent.exists(), "file left after forgetting");
    store
        .learning
        .teach(&mut lock(&store.dictionary), &[Some("sen")]);
    let kept = store
        .learning
        .recency_to_save(&lock(&store.dictionary).snapshot())
        .unwrap();
    assert!(!kept.contains("ngó"), "{kept}");
}

#[test]
fn what_was_used_lately_is_read_back_from_its_file() {
    let dir = TempDir::new("recency-read");
    let first = store(&dir.0);
    first
        .learning
        .teach(&mut lock(&first.dictionary), &[Some("ngó")]);
    assert!(first.save(true));
    let again = store(&dir.0);
    load_recency(&again.learning, &again.path);
    again
        .learning
        .teach(&mut lock(&again.dictionary), &[Some("sen")]);
    let kept = again
        .learning
        .recency_to_save(&lock(&again.dictionary).snapshot())
        .unwrap();
    assert!(kept.contains("ngó\t1") && kept.contains("sen\t2"), "{kept}");
}

#[test]
fn removing_the_files_removes_what_was_used_lately() {
    let dir = TempDir::new("recency-remove");
    let path = dir.0.join("learned");
    let recent = recency_path(&path);
    crate::shorthand::write_private(&recent, "x").unwrap();
    remove_files(&path).unwrap();
    assert!(!recent.exists());
}

#[test]
fn a_save_waits_while_another_is_still_writing() {
    let dir = TempDir::new("recency-overlap");
    let store = store(&dir.0);
    let (go, wait) = std::sync::mpsc::channel::<()>();
    *lock(&store.saving) = Some(std::thread::spawn(move || {
        let _ = wait.recv();
    }));
    learn(&store);
    // Forget joins the one save it holds, so a second must not take its place.
    assert!(!store.save(false));
    go.send(()).unwrap();
    assert!(store.save(true));
}

#[test]
fn a_word_faded_from_the_dictionary_is_not_kept_as_used() {
    let dir = TempDir::new("recency-faded");
    let path = dir.0.join("learned");
    let fading = crate::engine::fading(Dictionary::open(table(), &path));
    let store = DiacriticsStore::new(fading, Learning::new(true), path);
    store
        .learning
        .teach(&mut lock(&store.dictionary), &[Some("zqzq")]);
    // Enough other new words to fade every count of one learned once.
    for i in 0..300 {
        let word = format!("zx{i}");
        lock(&store.dictionary).learn(&[Some(word.as_str())]);
    }
    store
        .learning
        .teach(&mut lock(&store.dictionary), &[Some("sen")]);
    assert!(store.save(true));
    let kept = fs::read_to_string(recency_path(&store.path)).unwrap_or_default();
    assert!(!kept.contains("zqzq"), "{kept}");
}

fn learn_correction(store: &DiacriticsStore) {
    for _ in 0..2 {
        store.learning.count_typed_over("cvais", "cái");
    }
}

#[test]
fn corrections_are_read_back_from_their_file() {
    let dir = TempDir::new("corrections-read");
    let first = store(&dir.0);
    learn_correction(&first);
    assert!(first.save(true));
    let again = store(&dir.0);
    load_corrections(&again.learning, &again.path);
    assert_eq!(again.learning.correction("cvais").as_deref(), Some("cái"));
}

#[test]
fn a_correction_taken_back_is_saved_as_gone() {
    let dir = TempDir::new("corrections-drop");
    let first = store(&dir.0);
    learn_correction(&first);
    assert!(first.save(true));
    let saved = fs::read_to_string(corrections_path(&first.path)).unwrap();
    assert!(saved.contains("cvais"), "{saved}");
    first.learning.drop_correction("cvais");
    assert!(first.save(true));
    let again = store(&dir.0);
    load_corrections(&again.learning, &again.path);
    assert_eq!(again.learning.correction("cvais"), None);
}

#[test]
fn forgetting_removes_the_corrections() {
    let dir = TempDir::new("corrections-forget");
    let store = store(&dir.0);
    learn_correction(&store);
    assert!(store.save(true));
    assert!(corrections_path(&store.path).exists());
    store.forget(|_| Ok(())).unwrap();
    assert!(!corrections_path(&store.path).exists());
    assert_eq!(store.learning.correction("cvais"), None);
}

#[test]
fn removing_the_files_removes_the_corrections() {
    let dir = TempDir::new("corrections-remove");
    let path = dir.0.join("learned");
    crate::shorthand::write_private(&corrections_path(&path), "x").unwrap();
    remove_files(&path).unwrap();
    assert!(!corrections_path(&path).exists());
}

#[test]
fn a_corrections_file_of_another_kind_reads_as_none() {
    let dir = TempDir::new("corrections-other");
    let store = store(&dir.0);
    let path = corrections_path(&store.path);
    crate::shorthand::write_private(&path, "cvais\tcái\n").unwrap();
    load_corrections(&store.learning, &store.path);
    assert_eq!(store.learning.correction("cvais"), None);
}

#[test]
fn saving_from_the_settings_writes_the_corrections() {
    let dir = TempDir::new("corrections-save-now");
    let store = store(&dir.0);
    learn_correction(&store);
    store.save_now(sync).unwrap();
    assert!(corrections_path(&store.path).exists());
}

#[test]
fn a_forget_that_could_not_remove_the_corrections_leaves_them_to_the_next_save() {
    // SAFETY: geteuid has no preconditions.
    if unsafe { libc::geteuid() } == 0 {
        return; // root writes anyway
    }
    let dir = TempDir::new("corrections-forget-fails");
    let store = store(&dir.0);
    learn_correction(&store);
    assert!(store.save(true));
    let mode = |m| fs::set_permissions(&dir.0, std::os::unix::fs::PermissionsExt::from_mode(m));
    mode(0o500).unwrap();
    assert!(store.forget(|_| Ok(())).is_err());
    mode(0o700).unwrap();
    store.save(true);
    assert!(!corrections_path(&store.path).exists());
}

fn learn_two_corrections(store: &DiacriticsStore) {
    learn_correction(store);
    for _ in 0..2 {
        store.learning.count_typed_over("baon", "bạn");
    }
}

#[test]
fn corrections_are_listed_by_the_word_typed() {
    let dir = TempDir::new("corrections-list");
    let store = store(&dir.0);
    learn_two_corrections(&store);
    let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
    assert_eq!(
        store.learning.corrections_list(),
        [pair("baon", "bạn"), pair("cvais", "cái")]
    );
}

#[test]
fn a_correction_deleted_from_the_settings_goes_while_learning_is_frozen() {
    // Android freezes learning after any field that may not learn, such as a password.
    let dir = TempDir::new("corrections-delete-frozen");
    let first = store(&dir.0);
    learn_two_corrections(&first);
    assert!(first.save(true));
    first.learning.set_mode(crate::typing::LearningMode::Frozen);
    first.drop_correction("cvais").unwrap();
    assert_eq!(first.learning.correction("cvais"), None);
    let again = store(&dir.0);
    load_corrections(&again.learning, &again.path);
    assert_eq!(again.learning.correction("cvais"), None);
    assert_eq!(again.learning.correction("baon").as_deref(), Some("bạn"));
}

#[test]
fn a_correction_deleted_from_the_settings_is_gone_from_the_file_at_once() {
    let dir = TempDir::new("corrections-delete");
    let first = store(&dir.0);
    learn_two_corrections(&first);
    assert!(first.save(true));
    first.drop_correction("CVAIS").unwrap();
    assert_eq!(first.learning.correction("cvais"), None);
    let again = store(&dir.0);
    load_corrections(&again.learning, &again.path);
    assert_eq!(again.learning.correction("cvais"), None);
    assert_eq!(again.learning.correction("baon").as_deref(), Some("bạn"));
}

fn keep_chat(store: &DiacriticsStore) {
    store.learning.set_kept_after(1);
    assert!(store.learning.kept("chat"));
}

#[test]
fn words_kept_as_typed_are_read_back_from_their_file() {
    for now in [false, true] {
        let dir = TempDir::new(&format!("kept-read-{now}"));
        let first = store(&dir.0);
        keep_chat(&first);
        if now {
            first.save_now(sync).unwrap();
        } else {
            assert!(first.save(true));
        }
        let again = store(&dir.0);
        load_kept(&again.learning, &again.path);
        assert!(again.learning.keeps_as_typed("chat"), "save_now: {now}");
    }
}

#[test]
fn forgetting_removes_the_words_kept_as_typed() {
    let dir = TempDir::new("kept-forget");
    let store = store(&dir.0);
    keep_chat(&store);
    assert!(store.save(true));
    assert!(kept_path(&store.path).exists());
    store.forget(|_| Ok(())).unwrap();
    assert!(!kept_path(&store.path).exists());
    assert!(!store.learning.keeps_as_typed("chat"));
}

#[test]
fn removing_the_files_removes_the_words_kept_as_typed() {
    let dir = TempDir::new("kept-remove");
    let path = dir.0.join("learned");
    crate::shorthand::write_private(&kept_path(&path), "x").unwrap();
    remove_files(&path).unwrap();
    assert!(!kept_path(&path).exists());
}

#[test]
fn the_dictionary_is_saved_now_when_the_words_kept_as_typed_cannot_be() {
    let dir = TempDir::new("kept-blocked");
    let store = store(&dir.0);
    keep_chat(&store);
    learn(&store);
    fs::create_dir(kept_path(&store.path)).unwrap();
    assert!(store.save_now(sync).is_err());
    assert!(store.path.exists(), "the dictionary is written");
}

#[test]
fn saving_the_words_kept_as_typed_alone_is_a_save() {
    let dir = TempDir::new("kept-alone");
    let store = store(&dir.0);
    keep_chat(&store);
    assert_eq!(store.save_now(sync), Ok(Saved::Written));
}

#[test]
fn a_forget_that_fails_on_another_file_still_forgets_the_words_kept_as_typed() {
    let dir = TempDir::new("kept-forget-blocked");
    let first = store(&dir.0);
    keep_chat(&first);
    assert!(first.save(true));
    let blocker = recency_path(&first.path);
    fs::create_dir_all(blocker.join("inside")).unwrap();
    assert!(first.forget(|_| Ok(())).is_err());
    fs::remove_dir_all(&blocker).unwrap();
    first.save_all(sync).unwrap();
    let again = store(&dir.0);
    load_kept(&again.learning, &again.path);
    assert!(!again.learning.keeps_as_typed("chat"));
}

#[test]
fn a_forget_that_fails_on_the_words_kept_as_typed_still_empties_the_dictionary() {
    let dir = TempDir::new("kept-tmp-blocked");
    let s = store(&dir.0);
    learn(&s);
    assert_eq!(s.save_now(sync), Ok(Saved::Written));
    let mut blocker = kept_path(&s.path).into_os_string();
    blocker.push(".tmp");
    fs::create_dir_all(Path::new(&blocker).join("inside")).unwrap();
    assert!(s.forget(sync).is_err());
    assert!(
        !s.path.exists(),
        "nothing is saved until the forget is done"
    );
}

#[test]
fn a_word_kept_while_saving_stays_kept() {
    let learning = Learning::new(true);
    learning.set_kept_after(1);
    let snapshot = learning.lists_now();
    assert!(learning.kept("chat"));
    let file = LearnedLists::default();
    learning.adopt(file.clone(), &file, &snapshot);
    assert!(learning.keeps_as_typed("chat"));
}

#[test]
fn a_word_kept_by_counts_joined_while_saving_is_learned() {
    let learning = Learning::new(true);
    learning.set_kept_after(3);
    assert!(!learning.kept("chat"));
    let snapshot = learning.lists_now();
    let mut file = LearnedLists::default();
    file.put_back.insert("chat".into(), 2);
    assert!(!learning.kept("chat"));
    assert_eq!(learning.adopt(file.clone(), &file, &snapshot), ["chat"]);
    assert!(learning.keeps_as_typed("chat"));
}

#[test]
fn a_forget_that_could_not_write_the_dictionary_is_finished_by_the_next_save() {
    let dir = TempDir::new("forget-owed");
    let s = store(&dir.0);
    let table_alone = restore(&s);
    learn(&s);
    assert_eq!(s.save_now(sync), Ok(Saved::Written));
    let blocker = dir.0.join(".learned.tmp");
    fs::create_dir_all(blocker.join("inside")).unwrap();
    assert!(s.forget(sync).is_err());
    assert!(!s.path.exists());
    assert_eq!(forgets(&s.path), "1 pending\n", "a file is left");
    assert!(s.save_now(sync).is_err());
    assert!(
        !s.path.exists(),
        "nothing is written while the forget is not done"
    );
    assert_eq!(restore(&s), table_alone, "the old file is not read back");
    fs::remove_dir_all(&blocker).unwrap();
    assert_eq!(s.save_now(sync), Ok(Saved::Written));
    assert_eq!(lines(&s.path), 1);
    assert_eq!(forgets(&s.path), "1\n");
}

#[test]
fn removing_files_that_fails_part_way_lets_no_one_write_back() {
    let dir = TempDir::new("remove-part-way");
    let (a, b) = (store(&dir.0), store(&dir.0));
    let table_alone = restore(&a);
    learn(&a);
    a.save_now(sync).unwrap();
    learn(&b);
    let blocker = recency_path(&a.path);
    fs::create_dir_all(blocker.join("inside")).unwrap();
    assert!(remove_files(&a.path).is_err());
    assert!(
        b.save_now(sync).is_err(),
        "nothing is written while the forget is not done"
    );
    fs::remove_dir_all(&blocker).unwrap();
    assert_eq!(b.reload(), Ok(()));
    assert_eq!(restore(&store(&dir.0)), table_alone);
    assert_eq!(forgets(&a.path), "1\n");
}

#[test]
fn a_forget_finished_late_is_not_undone_by_another_app() {
    let dir = TempDir::new("forget-late");
    let (a, b) = (store(&dir.0), store(&dir.0));
    let table_alone = restore(&a);
    learn(&a);
    a.save_now(sync).unwrap();
    learn(&b);
    let blocker = recency_path(&a.path);
    fs::create_dir_all(blocker.join("inside")).unwrap();
    assert!(a.forget(sync).is_err());
    let _ = b.save_now(sync);
    fs::remove_dir_all(&blocker).unwrap();
    a.save_now(sync).unwrap();
    assert_eq!(restore(&store(&dir.0)), table_alone);
}

#[test]
fn forgetting_the_files_before_their_directory_exists_reaches_an_open_store() {
    let dir = TempDir::new("forget-no-dir");
    let sub = dir.0.join("sub");
    let a = store(&sub);
    let table_alone = restore(&a);
    learn(&a);
    assert!(remove_files(&a.path).is_ok());
    let _ = a.save_now(sync);
    assert_eq!(restore(&store(&sub)), table_alone);
}

#[test]
fn the_first_reload_after_a_forget_elsewhere_tells_what_it_could_not_read() {
    let dir = TempDir::new("forget-reload-unread");
    let (a, b) = (store(&dir.0), store(&dir.0));
    assert_eq!(a.forget(sync), Ok(()));
    learn_correction(&a);
    a.save_now(sync).unwrap();
    let corrections = corrections_path(&a.path);
    fs::remove_file(&corrections).unwrap();
    fs::create_dir_all(corrections.join("inside")).unwrap();
    assert!(b.reload().is_err());
}

#[test]
fn a_correction_is_dropped_while_the_kept_words_cannot_be_read() {
    let dir = TempDir::new("drop-kept-unread");
    let s = store(&dir.0);
    learn_correction(&s);
    assert!(s.save(true));
    fs::create_dir_all(kept_path(&s.path).join("inside")).unwrap();
    assert_eq!(s.drop_correction("cvais"), Ok(()));
    assert!(!corrections_path(&s.path).exists());
}

#[test]
fn a_save_waits_while_another_program_holds_the_files() {
    let dir = TempDir::new("lock-wait");
    let s = store(&dir.0);
    learn(&s);
    let held = lock_files(&s.path, true).unwrap();
    std::thread::scope(|scope| {
        let saving = scope.spawn(|| s.save_now(sync));
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(!saving.is_finished(), "the save waits for the lock");
        drop(held);
        assert_eq!(saving.join().unwrap(), Ok(Saved::Written));
    });
}

#[test]
fn opening_waits_while_another_program_holds_the_files() {
    let dir = TempDir::new("lock-open");
    let path = dir.0.join("learned");
    let held = lock_files(&path, true).unwrap();
    std::thread::scope(|scope| {
        let opening = scope.spawn(|| {
            DiacriticsStore::open(
                Table::from_bytes(include_bytes!("../engine/tiny.timsen").to_vec()).unwrap(),
                path.clone(),
            )
        });
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(!opening.is_finished(), "opening waits for the lock");
        drop(held);
        opening.join().unwrap();
    });
}

#[test]
fn a_correction_is_dropped_while_the_dictionary_cannot_be_read() {
    let dir = TempDir::new("drop-broken");
    fs::write(dir.0.join("learned"), "not a dictionary\n").unwrap();
    let s = store(&dir.0);
    learn_correction(&s);
    assert!(s.save(true));
    assert_eq!(s.drop_correction("cvais"), Ok(()));
    assert!(!corrections_path(&s.path).exists());
}

#[test]
fn counts_stay_in_their_file_when_the_kept_words_cannot_be_written() {
    let dir = TempDir::new("kept-unwritten");
    let (a, b) = (store(&dir.0), store(&dir.0));
    for s in [&a, &b] {
        s.learning.set_kept_after(2);
    }
    assert!(!a.learning.kept("chat"));
    a.save_all(sync).unwrap();
    assert!(!b.learning.kept("chat"));
    let mut blocker = kept_path(&b.path).into_os_string();
    blocker.push(".tmp");
    fs::create_dir_all(Path::new(&blocker).join("inside")).unwrap();
    assert!(b.save_all(sync).is_err());
    let counts = fs::read_to_string(part_path(&b.path, Part::PutBack)).unwrap();
    assert!(counts.contains("chat\t1"), "{counts}");
}

#[test]
fn a_save_stops_when_it_cannot_tell_whether_the_files_were_forgotten() {
    let dir = TempDir::new("forgets-unreadable");
    let s = store(&dir.0);
    learn(&s);
    fs::create_dir_all(side_path(&s.path, ".forgets")).unwrap();
    assert!(s.save_now(sync).is_err());
    assert!(!s.path.exists());
}

#[test]
fn opening_while_a_forget_is_not_done_reads_none_of_it() {
    let dir = TempDir::new("open-pending");
    let s = store(&dir.0);
    learn_correction(&s);
    s.save_now(sync).unwrap();
    let blocker = recency_path(&s.path);
    fs::create_dir_all(blocker.join("inside")).unwrap();
    assert!(remove_files(&s.path).is_err());
    let tiny = || Table::from_bytes(include_bytes!("../engine/tiny.timsen").to_vec()).unwrap();
    let open = || DiacriticsStore::open(tiny(), s.path.clone());
    assert!(open().learning.corrections_list().is_empty());
    fs::remove_dir_all(&blocker).unwrap();
    assert!(open().learning.corrections_list().is_empty());
    assert!(
        !corrections_path(&s.path).exists(),
        "opening finishes the forget"
    );
}

fn restore_go_phim(store: &DiacriticsStore) -> Vec<String> {
    let personal = lock(&store.dictionary).snapshot();
    personal.restore(&["go", "phim"], ToneStyle::New)
}

#[test]
fn a_forget_left_untold_gives_way_to_a_newer_one() {
    let dir = TempDir::new("forget-untold");
    let (a, b) = (store(&dir.0), store(&dir.0));
    let table_alone = restore(&a);
    let blocker = dir.0.join("learned.forgets.tmp");
    fs::create_dir_all(blocker.join("inside")).unwrap();
    assert!(a.forget(sync).is_err());
    learn(&a);
    fs::remove_dir_all(&blocker).unwrap();
    assert_eq!(b.forget(sync), Ok(()));
    let _ = a.save_now(sync);
    assert_eq!(restore(&store(&dir.0)), table_alone);
}

#[test]
fn what_is_learned_while_a_forget_waits_for_the_files_is_kept() {
    let dir = TempDir::new("forget-waits");
    let a = store(&dir.0);
    let table_alone = (restore(&a), restore_go_phim(&a));
    learn(&a);
    a.save_now(sync).unwrap();
    let blocker = recency_path(&a.path);
    fs::create_dir_all(blocker.join("inside")).unwrap();
    let held = lock_files(&a.path, true).unwrap();
    std::thread::scope(|scope| {
        let forgetting = scope.spawn(|| a.forget(sync));
        std::thread::sleep(std::time::Duration::from_millis(100));
        lock(&a.dictionary).learn(&[Some("gỏ"), Some("phìm")]);
        assert_ne!(
            restore_go_phim(&a),
            table_alone.1,
            "learning changes the guess"
        );
        drop(held);
        assert!(forgetting.join().unwrap().is_err());
    });
    fs::remove_dir_all(&blocker).unwrap();
    a.save_now(sync).unwrap();
    let again = store(&dir.0);
    assert_eq!(restore(&again), table_alone.0);
    assert_eq!(restore_go_phim(&again), ["gỏ", "phìm"]);
}

#[test]
fn removing_a_file_whose_unfinished_save_is_stuck_keeps_it() {
    let dir = TempDir::new("remove-stuck");
    let path = dir.0.join("learned.corrections");
    fs::write(&path, "x").unwrap();
    fs::create_dir_all(dir.0.join("learned.corrections.tmp/inside")).unwrap();
    assert!(crate::shorthand::remove_file(&path).is_err());
    assert!(path.exists());
}

#[test]
fn a_correction_dropped_after_a_forget_elsewhere_stays_dropped() {
    let dir = TempDir::new("drop-after-forget");
    let (a, b) = (store(&dir.0), store(&dir.0));
    learn_correction(&a);
    a.save_now(sync).unwrap();
    assert_eq!(b.forget(sync), Ok(()));
    learn_correction(&b);
    b.save_now(sync).unwrap();
    assert_eq!(a.drop_correction("cvais"), Ok(()));
    assert!(a.learning.corrections_list().is_empty());
    assert!(!corrections_path(&a.path).exists());
}

#[test]
fn a_clean_save_in_a_read_only_directory_is_unchanged() {
    // SAFETY: geteuid has no preconditions.
    if unsafe { libc::geteuid() } == 0 {
        return; // root writes anyway
    }
    let dir = TempDir::new("clean-read-only");
    let s = store(&dir.0);
    learn(&s);
    s.save_now(sync).unwrap();
    fs::remove_file(dir.0.join("learned.lock")).unwrap();
    fs::set_permissions(&dir.0, std::os::unix::fs::PermissionsExt::from_mode(0o500)).unwrap();
    assert_eq!(store(&dir.0).save_now(sync), Ok(Saved::Unchanged));
}

#[test]
fn an_untold_forget_is_not_covered_by_an_older_one() {
    let dir = TempDir::new("forget-older");
    let (a, b) = (store(&dir.0), store(&dir.0));
    let table_alone = restore(&a);
    assert_eq!(b.forget(sync), Ok(()));
    learn(&b);
    b.save_now(sync).unwrap();
    let blocker = dir.0.join("learned.forgets.tmp");
    fs::create_dir_all(blocker.join("inside")).unwrap();
    assert!(a.forget(sync).is_err());
    fs::remove_dir_all(&blocker).unwrap();
    let _ = a.save_now(sync);
    assert_eq!(restore(&store(&dir.0)), table_alone);
}

#[test]
fn recency_unread_after_a_forget_elsewhere_is_not_written_over() {
    // SAFETY: geteuid has no preconditions.
    if unsafe { libc::geteuid() } == 0 {
        return; // root reads anyway
    }
    let dir = TempDir::new("recency-unread");
    let (a, b) = (store(&dir.0), store(&dir.0));
    b.learning.teach(&mut lock(&b.dictionary), &[Some("ngó")]);
    assert_eq!(a.forget(sync), Ok(()));
    a.learning.teach(&mut lock(&a.dictionary), &[Some("sen")]);
    a.save_all(sync).unwrap();
    let recent = recency_path(&a.path);
    let mode = |m| fs::set_permissions(&recent, std::os::unix::fs::PermissionsExt::from_mode(m));
    mode(0o000).unwrap();
    let _ = b.reload();
    mode(0o600).unwrap();
    let _ = b.save_all(sync);
    assert!(recent.exists());
}

#[test]
fn a_forget_that_could_not_lock_is_covered_by_a_newer_one() {
    let dir = TempDir::new("forget-unlocked");
    let (a, b) = (store(&dir.0), store(&dir.0));
    let table_alone = restore(&a);
    let held = dir.0.join("learned.lock");
    fs::create_dir_all(held.join("inside")).unwrap();
    assert!(a.forget(sync).is_err());
    learn(&a);
    fs::remove_dir_all(&held).unwrap();
    assert_eq!(b.forget(sync), Ok(()));
    lock(&b.dictionary).learn(&[Some("gỏ"), Some("phìm")]);
    b.save_now(sync).unwrap();
    let _ = a.save_now(sync);
    let again = store(&dir.0);
    assert_eq!(restore(&again), table_alone);
    assert_eq!(restore_go_phim(&again), ["gỏ", "phìm"]);
}

#[test]
fn a_forget_owed_is_not_covered_when_the_mark_went_back() {
    let dir = TempDir::new("forget-mark-back");
    let s = store(&dir.0);
    let table_alone = restore(&s);
    fs::write(side_path(&s.path, ".forgets"), "2\n").unwrap();
    let _ = s.save_now(sync);
    learn(&s);
    s.save_now(sync).unwrap();
    assert_ne!(restore(&store(&dir.0)), table_alone, "the file holds it");
    let held = dir.0.join("learned.lock");
    fs::remove_file(&held).unwrap();
    fs::create_dir_all(held.join("inside")).unwrap();
    assert!(s.forget(sync).is_err());
    fs::remove_dir_all(&held).unwrap();
    fs::remove_file(side_path(&s.path, ".forgets")).unwrap();
    let _ = s.save_now(sync);
    let again = store(&dir.0);
    assert_eq!(restore(&again), table_alone);
    assert_eq!(forgets(&s.path), "1\n");
}

#[test]
fn a_word_kept_by_joining_is_not_learned_when_it_is_no_syllable() {
    let dir = TempDir::new("kept-joined-slip");
    let s = store(&dir.0);
    s.learning
        .learn_kept(&mut lock(&s.dictionary), &["ápps".into(), "chạt".into()]);
    let known = lock(&s.dictionary).snapshot();
    assert!(known.knows("chạt"), "a syllable is learned");
    assert!(!known.knows("ápps"));
}

#[test]
fn a_save_leaves_a_missing_directory_alone_when_told_to() {
    let dir = TempDir::new("no-dir");
    let sub = dir.0.join("missing");
    let s = store(&sub);
    s.set_creating_dir(false);
    learn(&s);
    assert!(s.save_now(sync).is_err());
    assert!(!sub.exists());
}

#[test]
fn a_save_makes_a_missing_directory_by_default() {
    let dir = TempDir::new("make-dir");
    let sub = dir.0.join("missing");
    let s = store(&sub);
    learn(&s);
    assert_eq!(s.save_now(sync), Ok(Saved::Written));
    assert!(sub.is_dir());
}

fn settle() {
    std::thread::sleep(crate::shorthand::SETTLED_AFTER + std::time::Duration::from_millis(100));
}

#[test]
fn an_unchanged_store_is_not_read_again() {
    let dir = TempDir::new("unchanged");
    let s = store(&dir.0);
    learn(&s);
    s.save_now(sync).unwrap();
    settle();
    assert_eq!(
        s.reload_if_changed(),
        Ok(true),
        "files just written have not settled"
    );
    assert_eq!(s.reload_if_changed(), Ok(false));
}

#[test]
fn a_store_is_read_again_when_another_saved_a_word() {
    let dir = TempDir::new("changed-word");
    let (a, b) = (store(&dir.0), store(&dir.0));
    let table_alone = restore(&a);
    a.reload().unwrap();
    learn(&b);
    b.save_now(sync).unwrap();
    assert_eq!(a.reload_if_changed(), Ok(true));
    assert_ne!(restore(&a), table_alone);
}

#[test]
fn a_store_is_read_again_when_another_saved_a_correction() {
    let dir = TempDir::new("changed-correction");
    let (a, b) = (store(&dir.0), store(&dir.0));
    a.reload().unwrap();
    learn_correction(&b);
    b.save_now(sync).unwrap();
    assert_eq!(a.reload_if_changed(), Ok(true));
    assert_eq!(a.learning.correction("cvais").as_deref(), Some("cái"));
}

#[test]
fn a_store_is_read_again_after_a_forget_elsewhere() {
    let dir = TempDir::new("changed-forget");
    let a = store(&dir.0);
    let table_alone = restore(&a);
    a.reload().unwrap();
    learn(&a);
    remove_files(&a.path).unwrap();
    assert_eq!(a.reload_if_changed(), Ok(true));
    assert_eq!(restore(&a), table_alone);
}

#[test]
fn a_list_file_of_a_newer_version_is_left_alone() {
    let dir = TempDir::new("newer-list");
    let s = store(&dir.0);
    let newer = "ngosen-corrections 2\ncvais\tcái\tsomething new\n";
    fs::write(corrections_path(&s.path), newer).unwrap();
    learn_correction(&s);
    let _ = s.save_now(sync);
    assert_eq!(
        fs::read_to_string(corrections_path(&s.path)).unwrap(),
        newer
    );
    assert!(s.save_now(sync).unwrap_err().contains("newer"));
}

#[test]
fn a_recency_file_of_a_newer_version_is_left_alone() {
    let dir = TempDir::new("newer-recency");
    let s = store(&dir.0);
    let newer = "ngosen-recency 2\nclock\t5\nsen\t5\n";
    fs::write(recency_path(&s.path), newer).unwrap();
    s.learning.teach(&mut lock(&s.dictionary), &[Some("sen")]);
    let _ = s.save_all(sync);
    assert_eq!(fs::read_to_string(recency_path(&s.path)).unwrap(), newer);
}

#[test]
fn a_list_file_with_another_first_line_is_still_written_over() {
    let dir = TempDir::new("other-list");
    let s = store(&dir.0);
    fs::write(corrections_path(&s.path), "hello\n").unwrap();
    learn_correction(&s);
    assert_eq!(s.save_now(sync), Ok(Saved::Written));
    let text = fs::read_to_string(corrections_path(&s.path)).unwrap();
    assert!(text.starts_with("ngosen-corrections 1\n"), "{text}");
}

#[test]
fn a_store_that_could_not_read_a_list_at_open_reads_it_again() {
    let dir = TempDir::new("open-unread");
    let path = dir.0.join("learned");
    fs::create_dir_all(corrections_path(&path)).unwrap();
    settle();
    let tiny = Table::from_bytes(include_bytes!("../engine/tiny.timsen").to_vec()).unwrap();
    let s = DiacriticsStore::open(tiny, path);
    assert_ne!(s.reload_if_changed(), Ok(false));
}

#[test]
fn a_recency_file_of_a_newer_version_that_is_not_text_is_left_alone() {
    let dir = TempDir::new("newer-recency-bytes");
    let s = store(&dir.0);
    let newer: &[u8] = b"ngosen-recency 2\nclock\t5\n\xff\n";
    fs::write(recency_path(&s.path), newer).unwrap();
    s.learning.teach(&mut lock(&s.dictionary), &[Some("sen")]);
    let _ = s.save_all(sync);
    assert_eq!(fs::read(recency_path(&s.path)).unwrap(), newer);
}

#[test]
fn a_store_is_read_again_when_another_replaced_a_settled_file() {
    let dir = TempDir::new("changed-settled");
    let (a, b) = (store(&dir.0), store(&dir.0));
    learn_correction(&b);
    b.save_now(sync).unwrap();
    settle();
    a.reload().unwrap();
    assert_eq!(a.reload_if_changed(), Ok(false));
    for _ in 0..2 {
        b.learning.count_typed_over("baon", "bạn");
    }
    b.save_now(sync).unwrap();
    settle();
    assert_eq!(a.reload_if_changed(), Ok(true));
    assert_eq!(a.learning.correction("baon").as_deref(), Some("bạn"));
}

fn learn_word(store: &DiacriticsStore, word: &str) {
    lock(&store.dictionary).learn(&[Some(word)]);
}

fn new_words(store: &DiacriticsStore) -> Vec<String> {
    store.new_words().into_iter().map(|(w, _)| w).collect()
}

#[test]
fn a_forgotten_word_leaves_the_file_and_other_processes() {
    let dir = TempDir::new("forget-word");
    let s = store(&dir.0);
    let other = store(&dir.0);
    learn_word(&s, "zorvek");
    learn_word(&s, "quazzle");
    assert_eq!(s.save_now(sync), Ok(Saved::Written));
    other.reload().unwrap();
    assert_eq!(new_words(&other), ["quazzle", "zorvek"]);
    assert_eq!(s.forget_word("Zorvek"), Ok(true));
    assert!(!fs::read_to_string(&s.path).unwrap().contains("zorvek"));
    assert_eq!(new_words(&s), ["quazzle"]);
    other.reload().unwrap();
    assert_eq!(new_words(&other), ["quazzle"]);
    assert_eq!(s.forget_word("zorvek"), Ok(false));
}

#[test]
fn a_forgotten_word_learned_since_the_last_save_stays_forgotten() {
    let dir = TempDir::new("forget-unsaved-word");
    let s = store(&dir.0);
    learn_word(&s, "zorvek");
    assert_eq!(s.forget_word("zorvek"), Ok(true));
    s.reload().unwrap();
    assert!(new_words(&s).is_empty());
    assert!(!fs::read_to_string(&s.path).unwrap().contains("zorvek"));
}

#[test]
fn a_forgotten_word_is_no_longer_kept_as_typed() {
    let dir = TempDir::new("forget-kept-word");
    let s = store(&dir.0);
    let other = store(&dir.0);
    // `other` kept the word, and `s` has not read that yet.
    other.learning.set_kept_after(2);
    other.learning.kept("tbong");
    other.learning.kept("tbong");
    learn_word(&other, "tbong");
    other.save_all(sync).unwrap();
    assert_eq!(s.forget_word("Tbong"), Ok(true));
    assert!(!kept_path(&s.path).exists());
    assert!(!s.learning.keeps_as_typed("tbong"));
    // Neither the next save of another process nor a fresh start brings it back.
    learn_word(&other, "quazzle");
    other.save_all(sync).unwrap();
    assert!(!other.learning.keeps_as_typed("tbong"));
    assert_eq!(new_words(&other), ["quazzle"]);
    let fresh = store(&dir.0);
    load_kept(&fresh.learning, &fresh.path);
    assert!(!fresh.learning.keeps_as_typed("tbong"));
}

#[test]
fn a_word_forgotten_elsewhere_is_dropped_before_it_was_saved() {
    let dir = TempDir::new("forget-unsaved-elsewhere");
    let s = store(&dir.0);
    let other = store(&dir.0);
    learn_word(&s, "gemini");
    s.save_all(sync).unwrap();
    other.reload().unwrap();
    other.learning.set_kept_after(1);
    other.learning.kept("gemini");
    learn_word(&other, "gemini");
    learn_word(&other, "quazzle");
    assert_eq!(s.forget_word("Gemini"), Ok(true));
    let told = fs::read_to_string(side_path(&s.path, ".forgotten")).unwrap();
    assert!(!told.contains("gemini"), "{told}");
    other.reload_if_changed().unwrap();
    other.save_all(sync).unwrap();
    assert!(!fs::read_to_string(&s.path).unwrap().contains("gemini"));
    assert!(!kept_path(&s.path).exists());
    assert_eq!(new_words(&other), ["quazzle"]);
    // Typed again later, it is learned again, here and by a process opened since.
    learn_word(&other, "gemini");
    other.save_all(sync).unwrap();
    s.reload().unwrap();
    other.reload().unwrap();
    assert_eq!(new_words(&s), ["gemini", "quazzle"]);
    assert_eq!(new_words(&other), ["gemini", "quazzle"]);
}

#[test]
fn a_put_back_count_forgotten_elsewhere_starts_again() {
    let dir = TempDir::new("forget-count");
    let s = store(&dir.0);
    s.learning.set_kept_after(2);
    s.learning.kept("tbong");
    s.save_all(sync).unwrap();
    let other = store(&dir.0);
    other.learning.set_kept_after(2);
    other.learning.kept("tbong");
    s.forget_word("tbong").unwrap();
    other.save_all(sync).unwrap();
    assert!(!kept_path(&s.path).exists());
}

#[test]
fn a_forget_is_seen_by_a_store_opened_before_the_directory_or_after_the_file_was_lost() {
    let dir = TempDir::new("forget-no-directory");
    let home = dir.0.join("none");
    let open = || {
        let tiny = Table::from_bytes(include_bytes!("../engine/tiny.timsen").to_vec()).unwrap();
        let store = DiacriticsStore::open(tiny, home.join("learned"));
        (store.learning).set_mode(crate::typing::LearningMode::Learn);
        store
    };
    let s = open();
    let other = open();
    learn_word(&other, "gemini");
    s.forget_word("gemini").unwrap();
    other.save_all(sync).unwrap();
    assert!(new_words(&other).is_empty());
    fs::remove_file(side_path(&s.path, ".forgotten")).unwrap();
    learn_word(&other, "gemini");
    s.forget_word("gemini").unwrap();
    other.save_all(sync).unwrap();
    assert!(new_words(&other).is_empty());
}

#[test]
fn a_check_with_nothing_to_save_sees_a_word_forgotten_elsewhere() {
    let dir = TempDir::new("forget-word-frozen");
    let s = store(&dir.0);
    keep_chat(&s);
    s.save_all(sync).unwrap();
    let other = store(&dir.0);
    other.reload().unwrap();
    (other.learning).set_mode(crate::typing::LearningMode::Frozen);
    assert!(other.learning.lists_now().kept.contains("chat"));
    s.forget_word("chat").unwrap();
    other.check_forgotten();
    assert!(!other.learning.lists_now().kept.contains("chat"));
}

#[test]
fn a_save_waits_while_the_forgotten_words_cannot_be_read() {
    let dir = TempDir::new("forget-unreadable-notice");
    let s = store(&dir.0);
    let other = store(&dir.0);
    other.reload().unwrap();
    learn_word(&other, "gemini");
    s.forget_word("gemini").unwrap();
    let told = side_path(&s.path, ".forgotten");
    let text = fs::read(&told).unwrap();
    fs::remove_file(&told).unwrap();
    fs::create_dir(&told).unwrap();
    assert!(other.save_all(sync).is_err());
    fs::remove_dir(&told).unwrap();
    fs::write(&told, text).unwrap();
    other.save_all(sync).unwrap();
    assert!(new_words(&other).is_empty());
}

#[test]
fn a_count_forgotten_elsewhere_is_dropped_on_focus() {
    let dir = TempDir::new("forget-count-on-focus");
    let s = store(&dir.0);
    let other = store(&dir.0);
    other.reload().unwrap();
    other.learning.set_kept_after(2);
    other.learning.kept("tbong");
    s.forget_word("tbong").unwrap();
    other.reload_if_changed().unwrap();
    other.learning.kept("tbong");
    assert!(!other.learning.lists_now().kept.contains("tbong"));
}

#[test]
fn a_forget_that_cannot_be_told_changes_nothing() {
    let dir = TempDir::new("forget-word-untold");
    let s = store(&dir.0);
    learn_word(&s, "gemini");
    s.save_all(sync).unwrap();
    fs::create_dir(side_path(&s.path, ".forgotten.tmp")).unwrap();
    assert!(s.forget_word("gemini").is_err());
    assert!(fs::read_to_string(&s.path).unwrap().contains("gemini"));
    assert_eq!(new_words(&s), ["gemini"]);
}

#[test]
fn a_word_is_forgotten_though_another_file_cannot_be_read() {
    let dir = TempDir::new("forget-word-newer-corrections");
    let s = store(&dir.0);
    learn_word(&s, "gemini");
    keep_chat(&s);
    s.save_all(sync).unwrap();
    fs::write(corrections_path(&s.path), "ngosen-corrections 2\n").unwrap();
    assert_eq!(s.forget_word("gemini"), Ok(true));
    assert_eq!(s.forget_word("chat"), Ok(true));
    assert!(
        !fs::read_to_string(&s.path)
            .unwrap_or_default()
            .contains("gemini")
    );
    // The words kept as typed are what the forget is about.
    fs::write(kept_path(&s.path), "ngosen-kept 2\n").unwrap();
    assert!(s.forget_word("chat").is_err());
}

#[test]
fn a_forget_of_everything_starts_the_forgotten_words_again() {
    let dir = TempDir::new("forget-all-after-word");
    let s = store(&dir.0);
    let other = store(&dir.0);
    for word in ["gemini", "quazzle"] {
        learn_word(&s, word);
        s.forget_word(word).unwrap();
    }
    other.reload().unwrap();
    s.forget(sync).unwrap();
    assert!(!side_path(&s.path, ".forgotten").exists());
    other.reload().unwrap();
    learn_word(&other, "zorvek");
    learn_word(&s, "zorvek");
    s.forget_word("zorvek").unwrap();
    other.save_all(sync).unwrap();
    assert!(new_words(&other).is_empty());
}

#[test]
fn a_word_only_kept_as_typed_can_be_forgotten() {
    let dir = TempDir::new("forget-only-kept");
    let s = store(&dir.0);
    keep_chat(&s);
    assert_eq!(s.forget_word("chat"), Ok(true));
    assert!(!s.learning.keeps_as_typed("chat"));
    s.reload().unwrap();
    assert!(!s.learning.keeps_as_typed("chat"));
    assert_eq!(s.forget_word("chat"), Ok(false));
}

#[test]
fn a_forgotten_word_starts_its_put_back_count_again() {
    let dir = TempDir::new("forget-put-back");
    let s = store(&dir.0);
    s.learning.set_kept_after(2);
    assert!(!s.learning.kept("tbong"));
    s.save_all(sync).unwrap();
    s.forget_word("tbong").unwrap();
    s.reload().unwrap();
    assert!(!s.learning.kept("tbong"), "counted from before the forget");
}

#[test]
fn taking_in_the_same_file_twice_counts_it_once() {
    let dir = TempDir::new("take-in");
    let s = store(&dir.0);
    let text = "timsen-personal 1\n1\t5\tzorvek\n";
    s.take_in(text).unwrap();
    s.take_in(text).unwrap();
    assert_eq!(s.new_words(), [("zorvek".to_string(), 5)]);
    assert!(
        fs::read_to_string(&s.path)
            .unwrap()
            .contains("1\t5\tzorvek\n")
    );
    assert!(s.take_in("not a dictionary\n").is_err());
    assert_eq!(s.new_words(), [("zorvek".to_string(), 5)]);
}

#[test]
fn the_users_own_words_are_offered_and_outlast_forgetting() {
    let dir = TempDir::new("mine");
    let s = store(&dir.0);
    fs::write(mine_path(&s.path), "ngosen-my-words 1\nZorvek quazzle\n\n").unwrap();
    s.load_mine().unwrap();
    let counted = |s: &DiacriticsStore| s.new_words().into_iter().map(|(_, c)| c).min();
    assert_eq!(new_words(&s), ["quazzle", "zorvek"]);
    assert_eq!(counted(&s), Some(timsen::MIN_LEARNED_COUNT));
    s.load_mine().unwrap();
    assert_eq!(
        counted(&s),
        Some(timsen::MIN_LEARNED_COUNT),
        "loading again adds nothing"
    );
    assert_eq!(s.forget(sync), Ok(()));
    assert_eq!(new_words(&s), ["quazzle", "zorvek"]);
    assert!(fs::read_to_string(&s.path).unwrap().contains("zorvek"));
    assert!(mine_path(&s.path).exists());
}

#[test]
fn own_words_learned_already_are_loaded_without_writing() {
    // Android loads them each time its keyboard process starts, which is often.
    let dir = TempDir::new("mine-no-write");
    let s = store(&dir.0);
    fs::write(mine_path(&s.path), "ngosen-my-words 1\nZorvek quazzle\n").unwrap();
    s.load_mine().unwrap();
    fs::remove_file(&s.path).unwrap();
    s.load_mine().unwrap();
    assert!(!s.path.exists(), "nothing new to write");
    assert_eq!(new_words(&s), ["quazzle", "zorvek"]);
}

#[test]
fn a_byte_order_mark_does_not_hide_own_words() {
    let dir = TempDir::new("mine-bom");
    let s = store(&dir.0);
    fs::write(mine_path(&s.path), "\u{feff}ngosen-my-words 1\nzorvek\n").unwrap();
    s.load_mine().unwrap();
    assert_eq!(new_words(&s), ["zorvek"]);
}

#[test]
fn a_file_of_own_words_without_its_header_adds_nothing() {
    let dir = TempDir::new("mine-no-header");
    let s = store(&dir.0);
    fs::write(mine_path(&s.path), "zorvek\n").unwrap();
    s.load_mine().unwrap();
    assert!(new_words(&s).is_empty());
}

#[test]
fn a_forgotten_word_leaves_the_file_of_words_used_lately() {
    let dir = TempDir::new("forget-word-recent");
    let s = store(&dir.0);
    s.learning
        .teach(&mut lock(&s.dictionary), &[Some("zorvek"), Some("quazzle")]);
    s.save_all(sync).unwrap();
    let recent = || fs::read_to_string(recency_path(&s.path)).unwrap_or_default();
    assert!(recent().contains("zorvek"));
    assert_eq!(s.forget_word("zorvek"), Ok(true));
    assert!(!recent().contains("zorvek"), "{}", recent());
    assert!(recent().contains("quazzle"));
}
