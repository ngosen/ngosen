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
//!
//! A forget also adds a line to `<file>.forgets`, which only grows. A program that holds counts the
//! file lacks, as when its last save failed, drops them when that file's length changes rather than
//! write them back.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, ErrorKind, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};

use crate::dry::is_dry;
use crate::macro_table::MacroTable;

/// Taken back this many times in a row, an abbreviation stays as typed from then on.
const KEEP_AFTER: u8 = 2;

/// A file changed less than this long before it was read may change again with the same time and
/// length, as file times move in steps of a few milliseconds.
pub(crate) const SETTLED_AFTER: Duration = Duration::from_secs(2);

/// However settled the file looks, it is read again this long after it was last read. Tests
/// that hold the file must not see a slow machine cross it.
const REREAD_AFTER: Duration = Duration::from_secs(if cfg!(test) { 600 } else { 10 });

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
    /// A save failed half-way: until a save works, the file holds neither the counts before nor
    /// after, and memory knows better.
    torn: bool,
    /// The stamp of the file when it was last read, once it had settled, and when that was.
    read_at: Option<(Stamp, Instant)>,
    /// A count fails rather than make the directory of the file.
    leaves_dir: bool,
    /// With no file, counts wait in memory for one another program makes.
    leaves_file: bool,
    /// The length of the forgets file as last read, None until it is.
    forgets_seen: Option<u64>,
    /// Whether the front end waits to hear of an expansion.
    awaits_use: bool,
    /// The expansion it waits for, once there is one: what was typed and what it became.
    first_use: Option<(String, String)>,
}

impl Kept {
    /// Drops the counts memory holds beyond the file once another program forgot them. Called
    /// with the file locked, when there is one; returns whether it dropped.
    fn catch_up(&mut self, path: &Path) -> io::Result<bool> {
        let mark = read_forgets(path)?;
        let forgotten = match self.forgets_seen {
            Some(seen) => seen != mark,
            // Counts made while the file could not be read may be from before a forget, if any.
            None => mark > 0 && (self.torn || !self.unsaved.keys.is_empty()),
        };
        if forgotten {
            self.taken_back.clear();
            self.unsaved = Unsaved::default();
            self.torn = false;
        }
        self.forgets_seen = Some(mark);
        Ok(forgotten)
    }

    /// Whether memory holds counts the file at hand lacks, which a forget elsewhere would drop.
    fn holds_more(&self, has_file: bool) -> bool {
        self.torn || !self.unsaved.keys.is_empty() || (!has_file && !self.taken_back.is_empty())
    }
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

/// The counts as the file holds them.
fn lines(counts: &BTreeMap<String, u8>) -> String {
    (counts.iter())
        .map(|(key, n)| format!("{key}\t{n}\n"))
        .collect()
}

fn set_count(counts: &mut BTreeMap<String, u8>, key: &str, n: u8) {
    match n {
        0 => counts.remove(key),
        n => counts.insert(key.to_string(), n),
    };
}

/// What tells one state of the file from another, and when it last changed.
#[cfg(unix)]
pub(crate) type Stamp = (u64, u64, i64, i64, u64);

/// The file, its change time and its length. Unlike the modification time, no program can set
/// the change time, so a copy that keeps the time of the file it replaces still shows.
#[cfg(unix)]
fn stamp(meta: &fs::Metadata) -> Option<(Stamp, SystemTime)> {
    use std::os::unix::fs::MetadataExt;
    let (secs, nanos) = (meta.ctime(), meta.ctime_nsec());
    let changed = Duration::new(u64::try_from(secs).ok()?, u32::try_from(nanos).ok()?);
    let stamp = (meta.dev(), meta.ino(), secs, nanos, meta.len());
    Some((stamp, SystemTime::UNIX_EPOCH.checked_add(changed)?))
}

#[cfg(not(unix))]
pub(crate) type Stamp = (SystemTime, u64);

/// The modification time and length: the change time needs more than std gives elsewhere, so
/// `REREAD_AFTER` bounds how long a copy that keeps the time can go unseen.
#[cfg(not(unix))]
fn stamp(meta: &fs::Metadata) -> Option<(Stamp, SystemTime)> {
    let changed = meta.modified().ok()?;
    Some(((changed, meta.len()), changed))
}

/// The stamp of a file, if it changed long enough before `now` that any later change shows in it.
pub(crate) fn settled(meta: io::Result<fs::Metadata>, now: SystemTime) -> Option<Stamp> {
    let (stamp, changed) = stamp(&meta.ok()?)?;
    let age = now.duration_since(changed).ok()?;
    (age >= SETTLED_AFTER).then_some(stamp)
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

    /// Whether a count makes the directory of the file when it is missing.
    pub fn set_creating_dir(&self, on: bool) {
        self.kept().leaves_dir = !on;
    }

    /// Whether a count makes the file when it is missing.
    pub fn set_creating_file(&self, on: bool) {
        self.kept().leaves_file = !on;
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
        if kept.path.as_deref() != Some(path) {
            // What another file could not take is no change to this one.
            kept.unsaved = Unsaved::default();
            kept.torn = false;
            kept.read_at = None;
            kept.forgets_seen = None;
        }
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
        // Memory holding more than the file must see a forget that left the file as it was.
        if !again
            && !kept.holds_more(true)
            && let Some((stamp, at)) = &kept.read_at
            && at.elapsed() < REREAD_AFTER
            && settled(fs::metadata(&path), SystemTime::now()).as_ref() == Some(stamp)
        {
            return;
        }
        kept.read_at = None;
        let file = open_locked(&path, false, false);
        // A forgets file that cannot be read leaves the counts known so far.
        let _ = kept.catch_up(&path);
        if kept.torn {
            return;
        }
        // Without the file, the counts known so far are the best guess.
        let Ok(mut file) = file else {
            return;
        };
        if let Ok(text) = read_all(&mut file) {
            kept.taken_back = self.with_unsaved(kept, &text);
            // Taken while the lock still holds the file as it was read.
            let stamp = settled(file.metadata(), SystemTime::now());
            kept.read_at = stamp.map(|stamp| (stamp, Instant::now()));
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
            opened => opened.map(Some),
        };
        let has_file = matches!(file, Ok(Some(_)));
        if let Err(e) = kept.catch_up(&path)
            && kept.holds_more(has_file)
        {
            // What memory holds may have been forgotten, so it waits until that can be told.
            match change {
                // A clear held for the file would also wipe counts written after it.
                Change::Forget => {
                    kept.taken_back.clear();
                    kept.unsaved = Unsaved::default();
                    kept.torn = false;
                }
                Change::Count(..) if hold => {
                    change.apply_to(&mut kept.taken_back);
                    kept.unsaved.add(&change);
                }
                Change::Count(..) => {}
            }
            return Err(e);
        }
        let told = match change {
            Change::Forget => self.tell_own_forget(kept, &path, has_file),
            Change::Count(..) => Ok(()),
        };
        let file = match (file, &change) {
            // A file made since it was found missing may hold counts from before the forget.
            (Ok(None), Change::Forget) => match open_locked(&path, true, false) {
                Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
                opened => opened.map(Some),
            },
            (file, _) => file,
        };
        let file = file.and_then(|file| match file {
            None => Ok(None),
            Some(mut file) => match read_all(&mut file) {
                Ok(text) => Ok(Some((Some(text), file))),
                // A torn file is written over from memory, unread.
                Err(_) if kept.torn => Ok(Some((None, file))),
                Err(e) => Err(e),
            },
        });
        let mut before = match &file {
            Ok(Some((Some(text), _))) if !kept.torn => self.with_unsaved(kept, text),
            _ => kept.taken_back.clone(),
        };
        let mut counts = before.clone();
        change.apply_to(&mut counts);
        if matches!(file, Ok(None)) && kept.leaves_file {
            kept.taken_back = counts;
            match &change {
                // With no file, nothing is left for one made later to lose.
                Change::Forget => {
                    kept.unsaved = Unsaved::default();
                    kept.torn = false;
                }
                // Made into the file once another program makes it.
                Change::Count(..) if hold => kept.unsaved.add(&change),
                // Not held, so the key's own steps go too, or they would make it again.
                Change::Count(key, _) => {
                    kept.unsaved.keys.remove(key);
                }
            }
            return told;
        }
        let mut torn = false;
        let saved = match file {
            Err(e) => Err(e),
            Ok(Some((Some(text), _))) if text == lines(&counts) => Ok(()),
            Ok(Some((_, mut file))) => write_over(&mut file, &lines(&counts), &mut torn),
            Ok(None) if counts.is_empty() => Ok(()),
            Ok(None) => match kept.leaves_dir {
                true => Ok(()),
                false => make_private_dir(&path),
            }
            .and_then(|()| open_locked(&path, true, true))
            .and_then(|mut file| {
                // Since the file was found missing, another program may have forgotten the counts,
                // or made the file and written it first.
                match kept.catch_up(&path) {
                    Ok(true) => before.clear(),
                    Err(e) if kept.holds_more(false) => {
                        // The file this save created holds no counts, as memory knows.
                        torn = true;
                        return Err(e);
                    }
                    _ => {}
                }
                let text = read_all(&mut file)?;
                if !text.is_empty() {
                    before = self.with_unsaved(kept, &text);
                }
                counts = before.clone();
                change.apply_to(&mut counts);
                // The file this save created holds no counts until it works, whatever fails.
                torn = text.is_empty();
                write_over(&mut file, &lines(&counts), &mut torn)
            }),
        };
        if saved.is_ok() {
            kept.taken_back = counts;
            kept.unsaved = Unsaved::default();
            kept.torn = false;
            return told;
        }
        // Part of a save holds part of the changes, which made again would count twice. Rather
        // than put the file back, which can fail the same way, memory is the counts until a save
        // works: another program's counts in the meantime can then be lost, as before.
        kept.torn |= torn;
        kept.taken_back = before;
        if hold {
            change.apply_to(&mut kept.taken_back);
            kept.unsaved.add(&change);
        }
        saved
    }

    /// Counts a forget made here beside the file at `path`, so that other programs drop what they
    /// hold.
    fn tell_own_forget(&self, kept: &mut Kept, path: &Path, has_file: bool) -> io::Result<()> {
        match tell_forget(path, !kept.leaves_file) {
            Ok(mark) => {
                kept.forgets_seen = Some(mark);
                Ok(())
            }
            // With neither file there and none to be made, no program saved counts to forget.
            Err(_) if !has_file && !kept.leaves_file && !forgets_path(path).exists() => Ok(()),
            Err(e) => Err(e),
        }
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
    let mut options = fs::OpenOptions::new();
    options
        .read(true)
        .write(change)
        .create(create)
        .truncate(false);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    open_alone(&options, path, KEY_TRIES)
}

/// Another program holds the file only to change a line; a key must not wait much longer.
const KEY_TRIES: u32 = 20;

/// Opens the file at `path`, creating it, and its directory with `make_dir`, as a lock against
/// every other program that opens it so, until the file is dropped. Waits longer than a count
/// does, as a save may hold it a while.
pub(crate) fn lock_file(path: &Path, make_dir: bool) -> io::Result<fs::File> {
    if make_dir {
        make_private_dir(path)?;
    }
    let mut options = fs::OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    open_alone(&options, path, 400)
}

#[cfg(unix)]
fn open_alone(options: &fs::OpenOptions, path: &Path, _tries: u32) -> io::Result<fs::File> {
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
fn open_alone(options: &fs::OpenOptions, path: &Path, tries: u32) -> io::Result<fs::File> {
    const ERROR_SHARING_VIOLATION: i32 = 32;
    let mut options = options.clone();
    std::os::windows::fs::OpenOptionsExt::share_mode(&mut options, 0);
    for _ in 0..tries {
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
fn open_alone(options: &fs::OpenOptions, path: &Path, _tries: u32) -> io::Result<fs::File> {
    options.open(path)
}

/// Writes `text` over the file; `torn` tells whether a failure left part of it there.
fn write_over(file: &mut fs::File, text: &str, torn: &mut bool) -> io::Result<()> {
    file.seek(SeekFrom::Start(0))?;
    file.set_len(0)?;
    *torn = true;
    file.write_all(text.as_bytes())?;
    *torn = false;
    Ok(())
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
    // Not even asked for when it exists: a packaged Windows app's new directory is its own.
    if dir.is_dir() {
        return Ok(());
    }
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

/// Empties the counts file at `path` in place, as `Shorthand::forget` does, without making it or
/// its directory, and counts the forget beside it, making the forgets file if need be. Fails when
/// that cannot be counted, as programs waiting for the file would keep their counts.
pub fn forget_file(path: &Path) -> io::Result<()> {
    let locked = |path| match open_locked(path, true, false) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        opened => opened.map(Some),
    };
    // Counted under the file's lock, so that a program reading or saving sees both or neither.
    let file = locked(path)?;
    let told = tell_forget(path, true);
    // A file made since it was found missing may hold counts from before the forget.
    let file = match file {
        None => locked(path)?,
        file => file,
    };
    if let Some(mut file) = file {
        write_over(&mut file, "", &mut false)?;
    }
    told?;
    match fs::remove_file(unfinished(path)) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// The file that counts the forgets of the counts file at `path`.
fn forgets_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".forgets");
    PathBuf::from(name)
}

/// The length of the forgets file of the counts file at `path`, 0 when there is none.
fn read_forgets(path: &Path) -> io::Result<u64> {
    match fs::metadata(forgets_path(path)) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(0),
        Ok(meta) if !meta.is_file() => Err(io::Error::new(ErrorKind::InvalidData, "not a file")),
        meta => meta.map(|meta| meta.len()),
    }
}

/// Adds a forget to the counts file at `path`, making the forgets file only with `create`, and
/// never its directory. A single byte is written whole or not at all, so the length only grows.
/// Returns the new length.
fn tell_forget(path: &Path, create: bool) -> io::Result<u64> {
    let mut options = fs::OpenOptions::new();
    options.append(true).create(create);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(forgets_path(path))?;
    file.write_all(b"\n")?;
    Ok(file.metadata()?.len())
}

/// Removes the file the counts are kept in and a save of it left half-way; what is not there is
/// already forgotten.
pub fn remove_file(path: &Path) -> io::Result<()> {
    // The unfinished one first: a failure then leaves the file and what was saved in step.
    for each in [&unfinished(path), path] {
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
    fn a_count_leaves_a_missing_directory_alone_when_told_to() {
        let dir = TempDir::new("kept-no-dir");
        let s = shorthand(true);
        s.set_creating_dir(false);
        s.keep_in(&dir.0.join("kept"));
        s.taken_back("ko");
        s.taken_back("ko");
        assert!(!dir.0.exists());
        assert_eq!(s.get("ko"), None, "held in memory");
    }

    #[test]
    fn counts_wait_in_memory_for_a_file_another_program_makes() {
        let dir = TempDir::new("kept-not-made");
        let path = dir.0.join("kept");
        fs::create_dir_all(&dir.0).unwrap();
        let s = shorthand(true);
        s.set_creating_file(false);
        s.keep_in(&path);
        s.taken_back("ko");
        s.taken_back("ko");
        assert_eq!(s.get("ko"), None, "held in memory");
        assert!(!path.exists());
        fs::write(&path, "dc\t1\n").unwrap();
        s.taken_back("dc");
        assert_eq!(fs::read_to_string(&path).unwrap(), "dc\t2\nko\t2\n");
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
    fn counts_another_file_could_not_take_stay_out_of_a_new_one() {
        let dir = TempDir::new("kept-switch");
        let (old, new) = (dir.0.join("old"), dir.0.join("new"));
        // A directory where the file should be fails every save, even as root.
        fs::create_dir_all(&old).unwrap();
        fs::write(&new, "ko\t1\n").unwrap();
        let s = shorthand(true);
        s.keep_in(&old);
        s.taken_back("ko");
        s.keep_in(&new);
        s.taken_back("dc");
        assert_eq!(fs::read_to_string(&new).unwrap(), "dc\t1\nko\t1\n");
    }

    #[test]
    fn a_count_that_could_not_be_written_leaves_newer_counts_alone() {
        let dir = TempDir::new("kept-replay");
        let path = dir.0.join("kept");
        // A directory where the file should be fails every save, even as root.
        fs::create_dir_all(&path).unwrap();
        let s = shorthand(true);
        s.keep_in(&path);
        s.taken_back("ko");
        // Another program keeps `dc` once the file takes changes again.
        fs::remove_dir(&path).unwrap();
        fs::write(&path, "dc\t2\n").unwrap();
        assert_eq!(s.get("dc"), None, "the newer count is read back");
        s.taken_back("ko");
        assert_eq!(fs::read_to_string(&path).unwrap(), "dc\t2\nko\t2\n");
        assert_eq!(s.get("ko"), None);
    }

    #[test]
    #[cfg(unix)]
    fn a_settled_file_is_not_opened_again_until_it_is_replaced() {
        let dir = TempDir::new("kept-stamp");
        let path = dir.0.join("kept");
        fs::create_dir_all(&dir.0).unwrap();
        fs::write(&path, "ko\t2\n").unwrap();
        let old = SystemTime::now() - Duration::from_secs(3600);
        let set_old = |path: &Path| {
            let file = fs::OpenOptions::new().write(true).open(path).unwrap();
            file.set_modified(old).unwrap();
        };
        set_old(&path);
        std::thread::sleep(SETTLED_AFTER + Duration::from_millis(100));
        let s = std::sync::Arc::new(shorthand(true));
        s.keep_in(&path);

        // Reading would wait for the lock held here.
        let held = open_locked(&path, false, false).unwrap();
        let (sent, got) = std::sync::mpsc::channel();
        let looked = {
            let s = std::sync::Arc::clone(&s);
            std::thread::spawn(move || sent.send(s.get("ko").is_none()).unwrap())
        };
        let kept = got.recv_timeout(Duration::from_secs(1));
        drop(held);
        looked.join().unwrap();
        assert_eq!(kept, Ok(true), "an unchanged file is not opened again");

        // A copy that keeps the time and length of the file it replaces is still read.
        let copy = dir.0.join("copy");
        fs::write(&copy, "dc\t2\n").unwrap();
        set_old(&copy);
        fs::rename(&copy, &path).unwrap();
        assert_eq!(s.get("ko"), Some("không"));
        assert_eq!(s.get("dc"), None);
    }

    #[test]
    fn a_file_changed_within_the_last_seconds_has_not_settled() {
        let dir = TempDir::new("kept-settled");
        let path = dir.0.join("kept");
        fs::create_dir_all(&dir.0).unwrap();
        fs::write(&path, "ko\t1\n").unwrap();
        // Timed from the change itself, so that a slow machine makes no difference.
        let (_, changed) = stamp(&fs::metadata(&path).unwrap()).unwrap();
        let almost = SETTLED_AFTER - Duration::from_millis(1);
        assert_eq!(settled(fs::metadata(&path), changed + almost), None);
        assert!(settled(fs::metadata(&path), changed + SETTLED_AFTER).is_some());
    }

    const CHILD: &str = "NGOSEN_SHORTHAND_TEST_CHILD";

    /// Runs the test named `name` alone in a process of its own, so that it can change limits
    /// that every test in this process would feel. True in that process.
    #[cfg(unix)]
    fn in_own_process(name: &str) -> bool {
        if std::env::var(CHILD).as_deref() == Ok(name) {
            return true;
        }
        let ran = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", name, "--test-threads=1"])
            .env(CHILD, name)
            .output()
            .unwrap();
        let out = String::from_utf8_lossy(&ran.stdout);
        assert!(
            ran.status.success(),
            "{name} failed in its own process:\n{out}"
        );
        // A name that matches no test runs none, and passes.
        assert!(out.contains("1 passed"), "{name} did not run:\n{out}");
        false
    }

    /// Runs `f` with files allowed to grow to `bytes` only, as on a full disk.
    #[cfg(unix)]
    fn with_files_up_to(bytes: libc::rlim_t, f: impl FnOnce()) {
        assert!(
            std::env::var_os(CHILD).is_some(),
            "only in a process of its own"
        );
        let mut was = libc::rlimit {
            rlim_cur: 0,
            rlim_max: 0,
        };
        // SAFETY: plain calls on this process, which runs one test alone.
        unsafe {
            libc::signal(libc::SIGXFSZ, libc::SIG_IGN);
            assert_eq!(libc::getrlimit(libc::RLIMIT_FSIZE, &mut was), 0);
            let small = libc::rlimit {
                rlim_cur: bytes,
                rlim_max: was.rlim_max,
            };
            assert_eq!(libc::setrlimit(libc::RLIMIT_FSIZE, &small), 0);
        }
        f();
        // SAFETY: as above.
        unsafe { assert_eq!(libc::setrlimit(libc::RLIMIT_FSIZE, &was), 0) };
    }

    #[test]
    #[cfg(unix)]
    fn a_save_cut_short_counts_once() {
        if !in_own_process("shorthand::tests::a_save_cut_short_counts_once") {
            return;
        }
        let dir = TempDir::new("kept-short");
        let path = dir.0.join("kept");
        fs::create_dir_all(&dir.0).unwrap();
        fs::write(&path, "ko\t1\n").unwrap();
        let s = shorthand(true);
        s.keep_in(&path);
        // `dc\t1\nko\t1\n` stops after `dc\t1\n`.
        with_files_up_to(5, || s.taken_back("dc"));
        assert_eq!(s.get("dc"), Some("được"), "taken back once only");
        s.taken_back("ko");
        assert_eq!(fs::read_to_string(&path).unwrap(), "dc\t1\nko\t2\n");
    }

    #[test]
    #[cfg(unix)]
    fn a_save_cut_short_keeps_the_counts_it_read() {
        if !in_own_process("shorthand::tests::a_save_cut_short_keeps_the_counts_it_read") {
            return;
        }
        let dir = TempDir::new("kept-short-read");
        let path = dir.0.join("kept");
        fs::create_dir_all(&dir.0).unwrap();
        fs::write(&path, "ko\t2\n").unwrap();
        let s = shorthand(true);
        s.keep_in(&path);
        // Another program keeps `dc`; this one reads it while saving, and the save stops short.
        fs::write(&path, "dc\t2\nko\t2\n").unwrap();
        with_files_up_to(3, || assert!(s.expand_again("ko").is_err()));
        assert_eq!(s.get("dc"), None, "the count read stays");
        s.expand_again("ko").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "dc\t2\n");
    }

    #[test]
    #[cfg(unix)]
    fn a_forget_elsewhere_drops_a_save_cut_short() {
        if !in_own_process("shorthand::tests::a_forget_elsewhere_drops_a_save_cut_short") {
            return;
        }
        let dir = TempDir::new("kept-short-forgot");
        let path = dir.0.join("kept");
        fs::create_dir_all(&dir.0).unwrap();
        fs::write(&path, "dc\t1\n").unwrap();
        let s = shorthand(true);
        s.keep_in(&path);
        // Each save of `ko` stops after `dc\t1\n`.
        with_files_up_to(5, || {
            s.taken_back("ko");
            s.taken_back("ko");
        });
        assert_eq!(s.get("ko"), None);
        forget_file(&path).unwrap();
        // Another program keeps `dc` after the forget.
        fs::write(&path, "dc\t2\n").unwrap();
        s.taken_back("ko");
        assert_eq!(fs::read_to_string(&path).unwrap(), "dc\t2\nko\t1\n");
        assert_eq!(s.get("ko"), Some("không"));
    }

    #[test]
    fn a_forget_without_a_file_leaves_counts_made_later() {
        let dir = TempDir::new("kept-forgot-before-file");
        let path = dir.0.join("kept");
        fs::create_dir_all(&dir.0).unwrap();
        // Made by the program that may make files.
        fs::write(forgets_path(&path), "").unwrap();
        let s = shorthand(true);
        s.set_creating_file(false);
        s.keep_in(&path);
        s.taken_back("ko");
        s.taken_back("ko");
        s.forget().unwrap();
        // Another program makes the file after the forget.
        fs::write(&path, "dc\t2\n").unwrap();
        assert_eq!(s.get("dc"), None);
        s.taken_back("ko");
        assert_eq!(fs::read_to_string(&path).unwrap(), "dc\t2\nko\t1\n");
    }

    #[test]
    #[cfg(unix)]
    fn a_forget_retried_after_its_count_failed_still_shows() {
        if !in_own_process("shorthand::tests::a_forget_retried_after_its_count_failed_still_shows")
        {
            return;
        }
        let dir = TempDir::new("kept-forgets-short");
        let path = dir.0.join("kept");
        fs::create_dir_all(&dir.0).unwrap();
        forget_file(&path).unwrap();
        // A directory where the file should be fails every save, even as root.
        fs::create_dir(&path).unwrap();
        let s = shorthand(true);
        s.keep_in(&path);
        s.taken_back("ko");
        s.taken_back("ko");
        fs::remove_dir(&path).unwrap();
        with_files_up_to(0, || assert!(forget_file(&path).is_err()));
        forget_file(&path).unwrap();
        s.taken_back("dc");
        assert_eq!(fs::read_to_string(&path).unwrap(), "dc\t1\n");
    }

    #[test]
    fn counts_made_while_the_forgets_file_was_unreadable_are_dropped() {
        let dir = TempDir::new("kept-forgets-unknown");
        let path = dir.0.join("kept");
        // A directory where the forgets file goes cannot be read, even as root.
        fs::create_dir_all(forgets_path(&path)).unwrap();
        let s = shorthand(true);
        s.set_creating_file(false);
        s.keep_in(&path);
        s.taken_back("ko");
        s.taken_back("ko");
        fs::remove_dir(forgets_path(&path)).unwrap();
        forget_file(&path).unwrap();
        assert_eq!(s.get("ko"), Some("không"));
    }

    #[test]
    fn counts_made_while_the_forgets_file_was_unreadable_stay_with_no_forget() {
        let dir = TempDir::new("kept-forgets-none-yet");
        let path = dir.0.join("kept");
        fs::create_dir_all(forgets_path(&path)).unwrap();
        let s = shorthand(true);
        s.set_creating_file(false);
        s.keep_in(&path);
        s.taken_back("ko");
        s.taken_back("ko");
        fs::remove_dir(forgets_path(&path)).unwrap();
        assert_eq!(s.get("ko"), None);
    }

    #[test]
    fn a_forget_that_may_not_make_the_forgets_file_fails_beside_counts() {
        let dir = TempDir::new("kept-forgets-not-made");
        let path = dir.0.join("kept");
        fs::create_dir_all(&dir.0).unwrap();
        fs::write(&path, "ko\t2\n").unwrap();
        let s = shorthand(true);
        s.set_creating_file(false);
        s.keep_in(&path);
        assert!(
            s.forget().is_err(),
            "a program holding counts could not be told"
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), "");
    }

    #[test]
    fn a_failed_forget_without_a_file_leaves_counts_made_later() {
        let dir = TempDir::new("kept-forget-failed");
        let path = dir.0.join("kept");
        fs::create_dir_all(forgets_path(&path)).unwrap();
        let s = shorthand(true);
        s.set_creating_file(false);
        s.keep_in(&path);
        s.taken_back("ko");
        s.taken_back("ko");
        assert!(s.forget().is_err());
        fs::remove_dir(forgets_path(&path)).unwrap();
        // Another program makes the file after the forget.
        fs::write(&path, "dc\t2\n").unwrap();
        assert_eq!(s.get("dc"), None);
    }

    #[test]
    fn expanding_again_without_a_file_leaves_counts_made_later() {
        let dir = TempDir::new("kept-expand-no-file");
        let path = dir.0.join("kept");
        fs::create_dir_all(&dir.0).unwrap();
        let s = shorthand(true);
        s.set_creating_file(false);
        s.keep_in(&path);
        s.taken_back("ko");
        s.taken_back("ko");
        s.expand_again("ko").unwrap();
        assert_eq!(s.get("ko"), Some("không"));
        // Another program keeps it after that.
        fs::write(&path, "ko\t2\n").unwrap();
        assert_eq!(s.get("ko"), None);
    }

    #[test]
    fn a_forget_that_cannot_count_itself_fails_without_a_file() {
        let dir = TempDir::new("kept-forgets-unwritable");
        let path = dir.0.join("kept");
        // A directory where the forgets file goes cannot be read or written, even as root.
        fs::create_dir_all(forgets_path(&path)).unwrap();
        let s = shorthand(true);
        s.set_creating_file(false);
        s.keep_in(&path);
        assert!(s.forget().is_err());
    }

    #[test]
    fn a_forget_that_leaves_the_file_as_it_was_shows_at_the_next_word() {
        let dir = TempDir::new("kept-forgot-settled");
        let path = dir.0.join("kept");
        // A directory where the file should be fails every save, even as root.
        fs::create_dir_all(&path).unwrap();
        let s = shorthand(true);
        s.keep_in(&path);
        s.taken_back("ko");
        s.taken_back("ko");
        fs::remove_dir(&path).unwrap();
        fs::write(&path, "").unwrap();
        std::thread::sleep(SETTLED_AFTER + Duration::from_millis(100));
        assert_eq!(s.get("ko"), None, "read back with the count it lacks");
        let other = shorthand(true);
        other.keep_in(&path);
        other.forget().unwrap();
        assert_eq!(s.get("ko"), Some("không"));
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
