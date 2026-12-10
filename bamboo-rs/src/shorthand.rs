// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! The chat abbreviations every field shares, and which of them the user keeps as typed.
//!
//! The counts file has one line per abbreviation taken back, `key\tcount\n`: the key in lower
//! case, the count 1 or 2, and 2 keeps it as typed. Several programs may share it, as every app
//! does on Windows, so each locks it to read it and to change it: with `flock` on Unix, and on
//! Windows by opening it with no sharing, trying again while another program has it open. It is
//! written in place and never removed, since a packaged Windows app cannot create files that
//! other programs see.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, ErrorKind, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, SystemTime};

use crate::dry::is_dry;
use crate::macro_table::MacroTable;

/// Taken back this many times in a row, an abbreviation stays as typed from then on.
const KEEP_AFTER: u8 = 2;

/// A file changed less than this long before it was read may change again with the same time and
/// length, as file times move in steps of a few milliseconds.
const SETTLED_AFTER: Duration = Duration::from_secs(2);

#[derive(Default)]
pub struct Shorthand {
    table: MacroTable,
    kept: Mutex<Kept>,
}

#[derive(Default)]
struct Kept {
    /// The file the counts are kept in, once the front end names one.
    path: Option<PathBuf>,
    learning: bool,
    /// How many times in a row each abbreviation was taken back.
    taken_back: BTreeMap<String, u8>,
    /// Changes the file could not take, made again on whatever it holds until it takes them.
    unsaved: Unsaved,
    /// The time and length of the file when it was last read, once it had settled.
    read_at: Option<(SystemTime, u64)>,
    /// Whether the front end waits to hear of an expansion.
    awaits_use: bool,
    /// The expansion it waits for, once there is one: what was typed and what it became.
    first_use: Option<(String, String)>,
}

#[derive(Clone, Copy)]
enum Step {
    TakenBack,
    Accepted,
    ExpandAgain,
}

impl Step {
    fn next(self, n: u8) -> u8 {
        match self {
            Step::TakenBack => (n + 1).min(KEEP_AFTER),
            // Another field may have kept it since this one expanded it.
            Step::Accepted if n < KEEP_AFTER => 0,
            Step::Accepted => n,
            Step::ExpandAgain => 0,
        }
    }
}

enum Change {
    Count(String, Step),
    Forget,
}

impl Change {
    fn apply_to(&self, counts: &mut BTreeMap<String, u8>) {
        match self {
            Change::Forget => counts.clear(),
            Change::Count(key, step) => {
                let n = counts.get(key).copied().unwrap_or(0);
                set_count(counts, key, step.next(n));
            }
        }
    }
}

/// The count a key ends with, for each count it could start from.
type Steps = [u8; KEEP_AFTER as usize + 1];

/// Changes not yet in the file, kept as what they do to whatever it holds by then: whether every
/// count was forgotten, then what each key's count becomes. Counts another program writes in the
/// meantime stay, and the changes take no more room however many there are.
#[derive(Default)]
struct Unsaved {
    forget: bool,
    keys: BTreeMap<String, Steps>,
}

impl Unsaved {
    fn add(&mut self, change: &Change) {
        match change {
            Change::Forget => {
                self.forget = true;
                self.keys.clear();
            }
            Change::Count(key, step) => {
                let row = (self.keys.entry(key.clone()))
                    .or_insert_with(|| std::array::from_fn(|n| n as u8));
                row.iter_mut().for_each(|n| *n = step.next(*n));
            }
        }
    }

    fn apply_to(&self, counts: &mut BTreeMap<String, u8>) {
        if self.forget {
            counts.clear();
        }
        for (key, row) in &self.keys {
            let n = counts.get(key).copied().unwrap_or(0);
            set_count(counts, key, row[usize::from(n.min(KEEP_AFTER))]);
        }
    }
}

fn set_count(counts: &mut BTreeMap<String, u8>, key: &str, n: u8) {
    match n {
        0 => counts.remove(key),
        n => counts.insert(key.to_string(), n),
    };
}

/// The time and length of a file, if it changed long enough before `now` that any later change
/// shows in them.
fn settled(meta: io::Result<fs::Metadata>, now: SystemTime) -> Option<(SystemTime, u64)> {
    let meta = meta.ok()?;
    let changed = meta.modified().ok()?;
    let age = now.duration_since(changed).ok()?;
    (age >= SETTLED_AFTER).then_some((changed, meta.len()))
}

impl Shorthand {
    pub fn new(table: MacroTable) -> Self {
        Self {
            table,
            kept: Mutex::default(),
        }
    }

    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// What `word` stands for, unless the user keeps it as typed.
    pub fn get(&self, word: &str) -> Option<&str> {
        let text = self.table.get(word)?;
        (!self.keeps(word)).then_some(text)
    }

    /// Whether `word` is an abbreviation the user keeps as typed.
    pub fn keeps(&self, word: &str) -> bool {
        if self.table.get(word).is_none() {
            return false;
        }
        let mut kept = self.kept();
        // Another program may have kept it, or let it expand again, since.
        self.read_back(&mut kept, false);
        let count = kept.taken_back.get(&word.to_lowercase()).copied();
        count.unwrap_or(0) >= KEEP_AFTER
    }

    /// Whether taking an abbreviation back is counted. Those already kept stay so.
    pub fn set_learning(&self, on: bool) {
        self.kept().learning = on;
    }

    /// Holds the next expansion for `take_first_use`.
    pub fn await_use(&self) {
        self.kept().awaits_use = true;
    }

    /// `word` was expanded to `text` in a field.
    pub fn expanded(&self, word: &str, text: &str) {
        if is_dry() {
            return;
        }
        let mut kept = self.kept();
        if std::mem::take(&mut kept.awaits_use) {
            kept.first_use = Some((word.to_string(), text.to_string()));
        }
    }

    /// The expansion `await_use` asked for, once.
    pub fn take_first_use(&self) -> Option<(String, String)> {
        self.kept().first_use.take()
    }

    /// Reads the counts in `path` and keeps them there from now on.
    pub fn keep_in(&self, path: &Path) {
        let mut kept = self.kept();
        kept.path = Some(path.to_path_buf());
        self.read_back(&mut kept, true);
    }

    /// Reads the counts again, which another program may have changed.
    pub fn reload(&self) {
        self.read_back(&mut self.kept(), true);
    }

    /// Reads the counts from the file, unless `again` is false and the file has not changed since
    /// it was last read: every abbreviation typed asks, and the file seldom changes.
    fn read_back(&self, kept: &mut Kept, again: bool) {
        let Some(path) = kept.path.clone() else {
            return;
        };
        if !again
            && kept.read_at.is_some()
            && settled(fs::metadata(&path), SystemTime::now()) == kept.read_at
        {
            return;
        }
        kept.read_at = None;
        // Without the file, the counts known so far are the best guess.
        let Ok(mut file) = open_locked(&path, false, false) else {
            return;
        };
        if let Ok(text) = read_all(&mut file) {
            kept.taken_back = self.with_unsaved(kept, &text);
            // Taken while the lock still holds the file as it was read.
            kept.read_at = settled(file.metadata(), SystemTime::now());
        }
    }

    /// The counts in `text` with the changes it lacks.
    fn with_unsaved(&self, kept: &Kept, text: &str) -> BTreeMap<String, u8> {
        let mut counts = self.counts_in(text);
        kept.unsaved.apply_to(&mut counts);
        counts
    }

    fn counts_in(&self, text: &str) -> BTreeMap<String, u8> {
        (text.lines())
            .filter_map(|line| {
                let (key, count) = line.split_once('\t')?;
                let count = count.parse::<u8>().ok()?.min(KEEP_AFTER);
                // The list may have lost the key since the file was written.
                (count > 0 && self.table.get(key).is_some()).then(|| (key.to_lowercase(), count))
            })
            .collect()
    }

    /// Makes `change` in the file as it is now and in memory. When the file cannot take it,
    /// memory changes only with `hold`, and the file gets it with the next change it takes.
    fn change(&self, kept: &mut Kept, hold: bool, change: Change) -> io::Result<()> {
        let Some(path) = kept.path.clone() else {
            change.apply_to(&mut kept.taken_back);
            return Ok(());
        };
        kept.read_at = None;
        // None when there is no file, as when it was removed while counting.
        let file = match open_locked(&path, true, false) {
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            opened => opened.and_then(|mut file| Ok(Some((read_all(&mut file)?, file)))),
        };
        let mut counts = match &file {
            Ok(Some((text, _))) => self.with_unsaved(kept, text),
            _ => kept.taken_back.clone(),
        };
        change.apply_to(&mut counts);
        let new: String = (counts.iter())
            .map(|(key, n)| format!("{key}\t{n}\n"))
            .collect();
        let saved = file.and_then(|file| match file {
            Some((text, _)) if text == new => Ok(()),
            Some((_, file)) => write_over(file, &new),
            None if new.is_empty() => Ok(()),
            None => write_over(open_locked(&path, true, true)?, &new),
        });
        if saved.is_ok() {
            kept.taken_back = counts;
            kept.unsaved = Unsaved::default();
        } else if hold {
            kept.taken_back = counts;
            kept.unsaved.add(&change);
        }
        saved
    }

    /// The user took the expansion of `word` back with Backspace.
    pub fn taken_back(&self, word: &str) {
        self.count(word, Step::TakenBack);
    }

    /// The user typed on after the expansion of `word`.
    pub fn accepted(&self, word: &str) {
        self.count(word, Step::Accepted);
    }

    fn count(&self, word: &str, step: Step) {
        let mut kept = self.kept();
        if !kept.learning || is_dry() || self.table.get(word).is_none() {
            return;
        }
        // A count that could not be written still holds until the program quits.
        let _ = self.change(&mut kept, true, Change::Count(word.to_lowercase(), step));
    }

    /// Every abbreviation with its text and whether the user keeps it as typed, by key.
    pub fn list(&self) -> Vec<(String, String, bool)> {
        let mut kept = self.kept();
        self.read_back(&mut kept, true);
        let mut list: Vec<_> = self
            .table
            .entries()
            .map(|(key, text)| {
                let count = kept.taken_back.get(key).copied().unwrap_or(0);
                (key.to_string(), text.to_string(), count >= KEEP_AFTER)
            })
            .collect();
        list.sort();
        list
    }

    /// Expands `word` again, whatever the learning switch says: the user asked for this one.
    pub fn expand_again(&self, word: &str) -> io::Result<()> {
        let key = word.to_lowercase();
        // Held, the key would come back as kept with the file, with nothing left to retry.
        self.change(
            &mut self.kept(),
            false,
            Change::Count(key, Step::ExpandAgain),
        )
    }

    /// Forgets every count, in memory and in the file.
    pub fn forget(&self) -> io::Result<()> {
        self.change(&mut self.kept(), true, Change::Forget)?;
        match self
            .kept()
            .path
            .as_deref()
            .map(|path| fs::remove_file(unfinished(path)))
        {
            Some(Err(e)) if e.kind() != ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }
}

/// Opens the counts file to read, and to `change`, locked against every other program that keeps
/// counts in it until the file is dropped.
fn open_locked(path: &Path, change: bool, create: bool) -> io::Result<fs::File> {
    if create {
        make_private_dir(path)?;
    }
    let mut options = fs::OpenOptions::new();
    options
        .read(true)
        .write(change)
        .create(create)
        .truncate(false);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    open_alone(&options, path)
}

#[cfg(unix)]
fn open_alone(options: &fs::OpenOptions, path: &Path) -> io::Result<fs::File> {
    use std::os::fd::AsRawFd;
    let file = options.open(path)?;
    loop {
        // SAFETY: the descriptor stays open as long as `file`, which closing unlocks.
        if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) } == 0 {
            return Ok(file);
        }
        let e = io::Error::last_os_error();
        if e.kind() != ErrorKind::Interrupted {
            return Err(e);
        }
    }
}

#[cfg(windows)]
fn open_alone(options: &fs::OpenOptions, path: &Path) -> io::Result<fs::File> {
    const ERROR_SHARING_VIOLATION: i32 = 32;
    let mut options = options.clone();
    std::os::windows::fs::OpenOptionsExt::share_mode(&mut options, 0);
    // Another program holds the file only to change a line; a key must not wait much longer.
    for _ in 0..20 {
        match options.open(path) {
            Err(e) if e.raw_os_error() == Some(ERROR_SHARING_VIOLATION) => {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            opened => return opened,
        }
    }
    options.open(path)
}

#[cfg(not(any(unix, windows)))]
fn open_alone(options: &fs::OpenOptions, path: &Path) -> io::Result<fs::File> {
    options.open(path)
}

fn write_over(mut file: fs::File, text: &str) -> io::Result<()> {
    file.seek(SeekFrom::Start(0))?;
    file.set_len(0)?;
    file.write_all(text.as_bytes())
}

/// The text of `file`, where a line that is not text is no count.
fn read_all(file: &mut fs::File) -> io::Result<String> {
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Makes the directory `path` goes in, readable by the user only.
fn make_private_dir(path: &Path) -> io::Result<()> {
    let Some(dir) = path.parent() else {
        return Ok(());
    };
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(dir)
}

/// Writes `text` to `path`, readable by the user only, in place of what was there; empty `text`
/// removes the file.
pub fn write_private(path: &Path, text: &str) -> io::Result<()> {
    if text.is_empty() {
        return remove_file(path);
    }
    make_private_dir(path)?;
    let unfinished = unfinished(path);
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&unfinished)?;
    file.write_all(text.as_bytes())?;
    drop(file);
    fs::rename(&unfinished, path)
}

/// Where a save writes before it takes the place of `path`.
fn unfinished(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".tmp");
    PathBuf::from(name)
}

/// Removes the file the counts are kept in and a save of it left half-way; what is not there is
/// already forgotten.
pub fn remove_file(path: &Path) -> io::Result<()> {
    for each in [path, &unfinished(path)] {
        match fs::remove_file(each) {
            Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A directory of its own, removed when the test ends.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> TempDir {
            let dir = std::env::temp_dir().join(format!("ngosen-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            TempDir(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn shorthand(learning: bool) -> Shorthand {
        let pairs = [("ko", "không"), ("dc", "được")];
        let s = Shorthand::new(MacroTable::new(
            pairs.iter().map(|&(k, v)| (k.to_string(), v.to_string())),
        ));
        s.set_learning(learning);
        s
    }

    #[test]
    fn taken_back_twice_in_a_row_keeps_the_key() {
        let s = shorthand(true);
        s.taken_back("ko");
        assert_eq!(s.get("ko"), Some("không"));
        s.taken_back("Ko");
        assert_eq!(s.get("ko"), None);
        assert_eq!(s.get("Ko"), None);
        assert_eq!(s.get("dc"), Some("được"));
    }

    #[test]
    fn an_expansion_left_in_place_starts_the_count_again() {
        let s = shorthand(true);
        s.taken_back("ko");
        s.accepted("ko");
        s.taken_back("ko");
        assert_eq!(s.get("ko"), Some("không"));
    }

    #[test]
    fn a_kept_key_stays_kept_when_another_field_accepts_it() {
        let s = shorthand(true);
        s.taken_back("ko");
        s.taken_back("ko");
        s.accepted("ko");
        assert_eq!(s.get("ko"), None);
    }

    #[test]
    fn a_try_counts_nothing_and_takes_no_first_use() {
        let s = shorthand(true);
        s.taken_back("ko");
        s.await_use();
        {
            let _dry = crate::dry::Dry::enter();
            s.taken_back("ko");
            s.accepted("dc");
            s.expanded("dc", "được");
        }
        assert_eq!(s.get("ko"), Some("không"));
        assert_eq!(s.take_first_use(), None);
        s.taken_back("ko");
        assert_eq!(s.get("ko"), None, "the count before the try still holds");
    }

    #[test]
    fn nothing_is_counted_with_learning_off() {
        let s = shorthand(false);
        s.taken_back("ko");
        s.taken_back("ko");
        assert_eq!(s.get("ko"), Some("không"));
    }

    #[test]
    fn counts_come_back_from_the_file_and_forget_empties_it() {
        let dir = TempDir::new("kept-counts");
        let path = dir.0.join("kept");
        let s = shorthand(true);
        s.keep_in(&path);
        s.taken_back("ko");
        s.taken_back("ko");
        s.taken_back("dc");
        assert_eq!(fs::read_to_string(&path).unwrap(), "dc\t1\nko\t2\n");

        let again = shorthand(true);
        again.keep_in(&path);
        assert_eq!(again.get("ko"), None);
        again.taken_back("dc");
        assert_eq!(again.get("dc"), None);

        let unfinished = dir.0.join("kept.tmp");
        fs::write(&unfinished, "ko\t2\n").unwrap();
        again.forget().unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "");
        assert!(
            !unfinished.exists(),
            "a save an older version left half-way is forgotten too"
        );
        assert_eq!(again.get("ko"), Some("không"));
        again.forget().unwrap();
    }

    #[test]
    fn a_file_removed_while_counting_gets_every_count_back() {
        let dir = TempDir::new("kept-removed");
        let path = dir.0.join("kept");
        let s = shorthand(true);
        s.keep_in(&path);
        s.taken_back("ko");
        s.taken_back("ko");
        fs::remove_file(&path).unwrap();
        s.taken_back("dc");
        assert_eq!(fs::read_to_string(&path).unwrap(), "dc\t1\nko\t2\n");
    }

    #[test]
    fn a_file_that_is_not_text_can_be_forgotten() {
        let dir = TempDir::new("kept-bytes");
        let path = dir.0.join("kept");
        fs::create_dir_all(&dir.0).unwrap();
        fs::write(&path, b"ko\t2\n\xff\n").unwrap();
        let s = shorthand(true);
        s.keep_in(&path);
        assert_eq!(s.get("ko"), None);
        s.forget().unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "");
    }

    #[test]
    #[cfg(unix)]
    fn counts_a_file_cannot_take_hold_until_the_program_quits() {
        use std::os::unix::fs::PermissionsExt;
        let dir = TempDir::new("kept-unsaved");
        let path = dir.0.join("kept");
        fs::create_dir_all(&dir.0).unwrap();
        fs::write(&path, "dc\t1\n").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o400)).unwrap();
        let s = shorthand(true);
        s.keep_in(&path);
        s.taken_back("ko");
        s.taken_back("ko");
        assert_eq!(s.get("ko"), None);
        assert_eq!(
            s.get("ko"),
            None,
            "reading the file back keeps what it lacks"
        );
        // Once the file takes changes again, it gets what it lacked, and is read back again.
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        s.taken_back("dc");
        assert_eq!(fs::read_to_string(&path).unwrap(), "dc\t2\nko\t2\n");
        fs::write(&path, "dc\t1\n").unwrap();
        assert_eq!(s.get("ko"), Some("không"));
    }

    #[test]
    #[cfg(unix)]
    fn a_count_that_could_not_be_written_leaves_newer_counts_alone() {
        use std::os::unix::fs::PermissionsExt;
        let dir = TempDir::new("kept-replay");
        let path = dir.0.join("kept");
        fs::create_dir_all(&dir.0).unwrap();
        fs::write(&path, "").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o400)).unwrap();
        let s = shorthand(true);
        s.keep_in(&path);
        s.taken_back("ko");
        // Another program keeps `dc` once the file takes changes again.
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        fs::write(&path, "dc\t2\n").unwrap();
        assert_eq!(s.get("dc"), None, "the newer count is read back");
        s.taken_back("ko");
        assert_eq!(fs::read_to_string(&path).unwrap(), "dc\t2\nko\t2\n");
        assert_eq!(s.get("ko"), None);
    }

    #[test]
    fn a_file_left_as_it_was_is_not_read_again() {
        let dir = TempDir::new("kept-stamp");
        let path = dir.0.join("kept");
        fs::create_dir_all(&dir.0).unwrap();
        fs::write(&path, "ko\t2\n").unwrap();
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
        let set_old = || {
            let file = fs::OpenOptions::new().write(true).open(&path).unwrap();
            file.set_modified(old).unwrap();
        };
        set_old();
        let s = shorthand(true);
        s.keep_in(&path);
        assert_eq!(s.get("ko"), None);
        // Same length and time: only a file read again would see the change.
        fs::write(&path, "dc\t2\n").unwrap();
        set_old();
        assert_eq!(s.get("ko"), None, "an unchanged file is not read again");
        s.reload();
        assert_eq!(s.get("ko"), Some("không"), "reload reads it all the same");
    }

    #[test]
    fn a_file_changed_just_now_is_read_again_even_at_the_same_length() {
        let dir = TempDir::new("kept-racy");
        let path = dir.0.join("kept");
        let s = shorthand(true);
        s.keep_in(&path);
        s.taken_back("ko");
        s.taken_back("ko");
        assert_eq!(s.get("ko"), None);
        // Within one tick of the file's clock, time and length can both look unchanged.
        fs::write(&path, "dc\t2\n").unwrap();
        assert_eq!(s.get("ko"), Some("không"));
        assert_eq!(s.get("dc"), None);
    }

    #[test]
    #[cfg(unix)]
    fn nothing_to_forget_needs_no_file() {
        use std::os::unix::fs::PermissionsExt;
        let dir = TempDir::new("kept-no-file");
        let path = dir.0.join("kept");
        fs::create_dir_all(&dir.0).unwrap();
        fs::set_permissions(&dir.0, fs::Permissions::from_mode(0o500)).unwrap();
        let s = shorthand(true);
        s.keep_in(&path);
        let forgot = s.forget();
        let expanded = s.expand_again("ko");
        fs::set_permissions(&dir.0, fs::Permissions::from_mode(0o700)).unwrap();
        forgot.unwrap();
        expanded.unwrap();
        assert!(!path.exists());
    }

    #[test]
    #[cfg(unix)]
    fn a_file_that_cannot_be_written_is_still_read() {
        use std::os::unix::fs::PermissionsExt;
        let dir = TempDir::new("kept-read-only");
        let path = dir.0.join("kept");
        fs::create_dir_all(&dir.0).unwrap();
        fs::write(&path, "ko\t2\n").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o400)).unwrap();
        let s = shorthand(true);
        s.keep_in(&path);
        assert_eq!(s.get("ko"), None);
    }

    #[test]
    fn the_list_marks_the_kept_keys_and_one_can_expand_again() {
        let dir = TempDir::new("kept-list");
        let path = dir.0.join("kept");
        let s = shorthand(true);
        s.keep_in(&path);
        s.taken_back("ko");
        s.taken_back("ko");
        s.taken_back("dc");
        let row = |key: &str, text: &str, kept| (key.to_string(), text.to_string(), kept);
        assert_eq!(
            s.list(),
            [row("dc", "được", false), row("ko", "không", true)]
        );

        s.set_learning(false);
        s.expand_again("Ko").unwrap();
        assert_eq!(s.get("ko"), Some("không"));
        assert_eq!(fs::read_to_string(&path).unwrap(), "dc\t1\n");
        s.expand_again("ko").unwrap();
    }

    #[test]
    fn the_first_expansion_is_held_only_when_asked_for() {
        let s = shorthand(true);
        s.expanded("ko", "không");
        assert_eq!(s.take_first_use(), None);

        s.await_use();
        assert_eq!(s.take_first_use(), None);
        s.expanded("Ko", "Không");
        s.expanded("dc", "được");
        let first = Some(("Ko".to_string(), "Không".to_string()));
        assert_eq!(s.take_first_use(), first);
        assert_eq!(s.take_first_use(), None);
        s.expanded("dc", "được");
        assert_eq!(s.take_first_use(), None);
    }

    #[test]
    fn a_key_that_could_not_be_expanded_again_stays_kept() {
        let dir = TempDir::new("kept-retry");
        let path = dir.0.join("kept");
        let s = shorthand(true);
        s.keep_in(&path);
        s.taken_back("ko");
        s.taken_back("ko");
        s.taken_back("dc");
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        assert!(s.expand_again("ko").is_err());
        assert_eq!(s.get("ko"), None);

        fs::remove_dir(&path).unwrap();
        fs::write(&path, "dc\t1\nko\t2\n").unwrap();
        s.expand_again("ko").unwrap();
        assert_eq!(s.get("ko"), Some("không"));
        assert_eq!(fs::read_to_string(&path).unwrap(), "dc\t1\n");
    }

    #[test]
    fn a_file_with_other_lines_gives_only_the_keys_of_the_list() {
        let dir = TempDir::new("kept-lines");
        let path = dir.0.join("kept");
        fs::create_dir_all(&dir.0).unwrap();
        fs::write(&path, "ko\t9\nxyz\t2\ndc\t0\nnoise\nko\n").unwrap();
        let s = shorthand(true);
        s.keep_in(&path);
        assert_eq!(s.get("ko"), None);
        assert_eq!(s.get("dc"), Some("được"));
        s.accepted("dc");
        s.taken_back("dc");
        assert_eq!(fs::read_to_string(&path).unwrap(), "dc\t1\nko\t2\n");
    }

    #[test]
    fn a_change_and_a_list_see_what_another_program_wrote() {
        let dir = TempDir::new("kept-two");
        let path = dir.0.join("kept");
        let (one, other) = (shorthand(true), shorthand(true));
        one.keep_in(&path);
        other.keep_in(&path);
        one.taken_back("dc");
        other.taken_back("ko");
        assert_eq!(fs::read_to_string(&path).unwrap(), "dc\t1\nko\t1\n");
        one.taken_back("ko");
        let kept = |s: &Shorthand| (s.list().into_iter()).any(|(key, _, kept)| key == "ko" && kept);
        assert!(kept(&other));
    }

    #[test]
    fn a_count_waits_while_another_program_holds_the_file() {
        let dir = TempDir::new("kept-lock");
        let path = dir.0.join("kept");
        let s = std::sync::Arc::new(shorthand(true));
        s.keep_in(&path);
        s.taken_back("dc");
        let held = open_locked(&path, false, false).unwrap();
        let counting = {
            let s = std::sync::Arc::clone(&s);
            std::thread::spawn(move || s.taken_back("ko"))
        };
        // Shorter than the Windows retries, long enough for an unlocked write to land.
        std::thread::sleep(std::time::Duration::from_millis(50));
        // Through the held file: Windows lets nothing else open it.
        let mut text = String::new();
        (&held).read_to_string(&mut text).unwrap();
        assert_eq!(text, "dc\t1\n");
        drop(held);
        counting.join().unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "dc\t1\nko\t1\n");
    }

    #[test]
    #[cfg(unix)]
    fn the_file_is_changed_in_place() {
        use std::os::unix::fs::MetadataExt;
        let dir = TempDir::new("kept-in-place");
        let path = dir.0.join("kept");
        let s = shorthand(true);
        s.keep_in(&path);
        s.taken_back("ko");
        let file = fs::metadata(&path).unwrap().ino();
        s.taken_back("dc");
        s.forget().unwrap();
        assert_eq!(fs::metadata(&path).unwrap().ino(), file);
    }

    #[test]
    #[cfg(unix)]
    fn the_file_is_for_its_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let dir = TempDir::new("kept-mode");
        let path = dir.0.join("kept");
        let s = shorthand(true);
        s.keep_in(&path);
        s.taken_back("ko");
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
}
