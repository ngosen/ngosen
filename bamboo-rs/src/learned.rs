// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! Đoán dấu's personal dictionary: opening, saving and forgetting what it learned.
//!
//! Several processes may keep their learning in the same files, as every app does on Windows.
//! Each save takes the lock file beside them, reads what the others saved, joins in only what
//! this process learned since it last read them, and takes the result in. A forget writes its
//! number into the `.forgets` file marked pending before it removes any file, and unmarks it once
//! all are gone; whoever takes the lock and sees the mark finishes the forget before anything
//! else, and a process that sees the number change drops all it learned. Forgetting one word adds
//! it to the `.forgotten` file, and a process that sees a new entry drops that word.

use std::fs::{self, File};
use std::io::{self, ErrorKind};
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use timsen::SyncJob;

use crate::engine::{LearnedLists, Learning, Part, fading};

/// Đoán dấu's personal dictionary, which every field shares, and the save writing it, if any.
pub struct DiacriticsStore {
    files: Arc<Files>,
    pub saving: Mutex<Option<std::thread::JoinHandle<()>>>,
    /// The user's own words as a saved dictionary, at the counts that get them offered.
    mine: Mutex<Vec<u8>>,
}

/// What was learned and the files it is kept in.
pub struct Files {
    pub dictionary: Arc<Mutex<timsen::Dictionary>>,
    /// The file the dictionary is kept in.
    pub path: PathBuf,
    pub learning: Arc<Learning>,
    /// The `.forgets` file as last read.
    forgets_seen: Mutex<String>,
    /// The number of the last forgotten word seen in the `.forgotten` file, None until it is read.
    words_seen: Mutex<Option<u64>>,
    /// A forget here has not emptied the files yet.
    forget_owed: AtomicBool,
    /// The `.forgets` count read when a forget here could not tell it: a later one covers it.
    forget_owed_after: Mutex<Option<String>>,
    saves_recency: AtomicBool,
    creates_dir: AtomicBool,
    /// The files as this store last read or wrote them all, if it can tell.
    seen: Mutex<Option<Seen>>,
}

/// What tells one state of the files from another.
#[derive(PartialEq)]
struct Seen {
    forgets: String,
    /// The dictionary's file, the forgotten words' and each list's, None when it is not there.
    files: Vec<Option<crate::shorthand::Stamp>>,
}

impl Seen {
    /// The files at `path` as they are now; None while one changed too lately for a change after
    /// it to show.
    fn now(path: &Path) -> Option<Seen> {
        let now = std::time::SystemTime::now();
        let paths = [path.to_path_buf(), side_path(path, ".forgotten")]
            .into_iter()
            .chain(Part::ALL.map(|p| part_path(path, p)));
        let files = paths
            .map(|file| match fs::metadata(file) {
                Err(e) if e.kind() == ErrorKind::NotFound => Some(None),
                meta => crate::shorthand::settled(meta, now).map(Some),
            })
            .collect::<Option<_>>()?;
        // Read last: a forget that removed files before their stamps were taken has marked it.
        let forgets = match fs::read_to_string(side_path(path, ".forgets")) {
            Err(e) if e.kind() == ErrorKind::NotFound => String::new(),
            read => read.ok()?,
        };
        Some(Seen { forgets, files })
    }
}

impl Deref for DiacriticsStore {
    type Target = Files;

    fn deref(&self) -> &Files {
        &self.files
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Saved {
    Written,
    Unchanged,
}

#[cfg(all(test, unix))]
mod tests;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl DiacriticsStore {
    /// The shipped `table` with the personal dictionary kept in `path`, which learns nothing until
    /// learning is turned on. A file that does not load leaves the dictionary empty and never
    /// written over; `problem` says why.
    pub fn open(table: timsen::Table, path: PathBuf) -> DiacriticsStore {
        // Read under the lock, so a forget in another process is seen whole or not at all.
        let dir = path.parent().filter(|d| !d.as_os_str().is_empty());
        let held = dir
            .is_none_or(Path::is_dir)
            .then(|| lock_files(&path, false));
        let forgets_read = read_forgets(&path);
        // A check on focus may skip only what was read whole.
        let mut read_whole = matches!(held, Some(Ok(_))) && forgets_read.is_ok();
        let mut forgets = forgets_read.unwrap_or_default();
        if forgets.pending
            && matches!(held, Some(Ok(_)))
            && finish_forget(&path, &forgets.count).is_ok()
        {
            forgets.pending = false;
        }
        let mut dictionary = fading(timsen::Dictionary::open(Arc::new(table), &path));
        let learning = Learning::new(false);
        if forgets.pending {
            // The files may still hold what was forgotten.
            dictionary.clear();
        } else {
            load_recency(&learning, &path);
            let (lists, unread) = read_lists(&path);
            read_whole &= unread.is_empty() && dictionary.problem().is_none();
            learning.take_in(lists);
        }
        // Without the directory there is nothing to have missed.
        let words_seen = (matches!(held, None | Some(Ok(_))) && !forgets.pending)
            .then(|| read_forgotten(&path).ok().map(|words| last_word(&words)))
            .flatten();
        let seen = (read_whole && !forgets.pending)
            .then(|| Seen::now(&path))
            .flatten();
        drop(held);
        let store = DiacriticsStore::new(dictionary, learning, path);
        *lock(&store.seen) = seen;
        *lock(&store.forgets_seen) = forgets.count;
        *lock(&store.words_seen) = words_seen;
        store
    }

    /// A store of `dictionary` and `learning` as they are, kept in `path`.
    pub fn new(dictionary: timsen::Dictionary, learning: Learning, path: PathBuf) -> Self {
        DiacriticsStore {
            files: Arc::new(Files {
                dictionary: Arc::new(Mutex::new(dictionary)),
                path,
                learning: Arc::new(learning),
                forgets_seen: Mutex::default(),
                words_seen: Mutex::default(),
                forget_owed: AtomicBool::new(false),
                forget_owed_after: Mutex::default(),
                saves_recency: AtomicBool::new(true),
                creates_dir: AtomicBool::new(true),
                seen: Mutex::default(),
            }),
            saving: Mutex::default(),
            mine: Mutex::default(),
        }
    }

    /// Why the dictionary file did not load; None when it did.
    pub fn problem(&self) -> Option<String> {
        lock(&self.dictionary).problem().map(|p| p.to_string())
    }

    /// Whether saves write when each word was last learned.
    pub fn set_saving_recency(&self, on: bool) {
        self.saves_recency.store(on, Ordering::SeqCst);
    }

    /// Whether saving and forgetting make the directory of the files when it is missing.
    pub fn set_creating_dir(&self, on: bool) {
        self.creates_dir.store(on, Ordering::SeqCst);
    }

    /// `reload` unless the files are as this store last read or wrote them; returns whether it
    /// read them.
    pub fn reload_if_changed(&self) -> Result<bool, String> {
        let unchanged = lock(&self.seen)
            .as_ref()
            .is_some_and(|seen| Some(seen) == Seen::now(&self.path).as_ref());
        if unchanged {
            return Ok(false);
        }
        self.reload().map(|()| true)
    }

    /// Saves what was learned since the last save, writing on another thread so typing never
    /// waits for the disk; with `wait`, as at exit, returns once everything learned is written, a
    /// save already running included. Returns whether there was anything to save. With nothing to
    /// save, it still drops what was learned when another process forgot it.
    pub fn save(&self, wait: bool) -> bool {
        let mut saving = match self.saving.try_lock() {
            Ok(saving) => saving,
            Err(std::sync::TryLockError::Poisoned(e)) => e.into_inner(),
            // A save or forget is writing for someone who waits; the next save catches up.
            Err(std::sync::TryLockError::WouldBlock) if !wait => return false,
            Err(std::sync::TryLockError::WouldBlock) => lock(&self.saving),
        };
        if wait && let Some(running) = saving.take() {
            let _ = running.join();
        }
        // Forget waits only for the save it holds, so a second one must not take its place.
        if saving.as_ref().is_some_and(|s| !s.is_finished()) {
            return false;
        }
        let owed = self.owes_save();
        let files = Arc::clone(&self.files);
        let save = std::thread::spawn(move || {
            if owed {
                let _ = files.sync(Pass::Write { recency: true }, &SyncJob::sync);
            } else {
                files.check_forgotten();
            }
        });
        if wait {
            let _ = save.join();
        } else {
            *saving = Some(save);
        }
        owed
    }

    /// Writes what was learned and returns once it is on the disk, a save already running first.
    /// `sync` syncs the directory, as `SyncJob::sync` does.
    pub fn save_now(&self, sync: impl Fn(&SyncJob) -> io::Result<()>) -> Result<Saved, String> {
        let _saving = self.join_save();
        self.sync(Pass::Write { recency: false }, &sync)
    }

    /// `save_now` that also writes when each word was last learned, as `save` does.
    pub fn save_all(&self, sync: impl Fn(&SyncJob) -> io::Result<()>) -> Result<Saved, String> {
        let _saving = self.join_save();
        self.sync(Pass::Write { recency: true }, &sync)
    }

    /// Takes in what other processes saved, or drops everything learned when one forgot it.
    pub fn reload(&self) -> Result<(), String> {
        let _saving = self.join_save();
        self.sync(Pass::Read, &|_| Ok(())).map(|_| ())
    }

    /// Holds off other saves, once the one running is done.
    fn join_save(&self) -> MutexGuard<'_, Option<std::thread::JoinHandle<()>>> {
        let mut saving = lock(&self.saving);
        if let Some(running) = saving.take() {
            let _ = running.join();
        }
        saving
    }

    /// Forgets everything learned, in memory and in the files, and removes the unreadable files
    /// set aside beside them. Runs open in a field learn nothing and stop guessing with it, and
    /// other processes drop what they learned when they next read the files. When the files
    /// cannot all be removed, whichever process next takes the lock finishes the job first.
    pub fn forget(&self, sync: impl Fn(&SyncJob) -> io::Result<()>) -> Result<(), String> {
        let _saving = self.join_save();
        {
            let mut dictionary = lock(&self.dictionary);
            dictionary.clear();
            self.learning.forgot();
            for part in Part::ALL {
                self.learning.part_emptied(part);
            }
            // Forgotten already, so nothing is left for a save to write.
            let _ = self.learning.recency_to_save(&dictionary.snapshot());
        }
        *lock(&self.seen) = None;
        // Read before the lock too, for when the lock cannot be had.
        *lock(&self.forget_owed_after) = read_forgets(&self.path).ok().map(|f| f.count);
        self.forget_owed.store(true, Ordering::SeqCst);
        let _held = lock_files(&self.path, self.creates_dir.load(Ordering::SeqCst))
            .map_err(|e| format!("could not lock the files: {e}"))?;
        if let Ok(forgets) = read_forgets(&self.path) {
            *lock(&self.forget_owed_after) = Some(forgets.count);
        }
        let count = self.announce_forget()?;
        let mut errors = Vec::new();
        {
            let mut dictionary = lock(&self.dictionary);
            // An unreadable file stops every save, so it is moved away to save the empty one.
            if dictionary.problem().is_some()
                && let Err(e) = dictionary.start_empty()
            {
                errors.push(format!("could not move the unreadable file away: {e}"));
            }
        }
        if let Err(e) = finish_forget(&self.path, &count) {
            // Learned while waiting for the lock: kept for the save that finishes the forget.
            errors.push(format!("could not remove the files: {e}"));
            return told(errors);
        }
        // The user's own words are not what was learned, so they stay.
        let mine = lock(&self.mine).clone();
        if !mine.is_empty() {
            let _ = lock(&self.dictionary).take_in(&mine[..]);
        }
        if let Err(e) = self.files.write_dictionary(&sync) {
            errors.push(e);
        }
        told(errors)
    }

    /// Stops correcting `typed` and writes the corrections left at once, so a restart does not
    /// bring it back.
    pub fn drop_correction(&self, typed: &str) -> Result<(), String> {
        // A save running holds the corrections as they were, the dropped one included.
        let _saving = self.join_save();
        let typed = typed.to_lowercase();
        let corrects = || (self.learning.corrections_list().iter()).any(|(t, _)| *t == typed);
        self.learning.drop_correction_asked(&typed);
        let mut saved = self.sync(Pass::Lists, &SyncJob::sync);
        // Taken in again from the files when the save caught up with a forget elsewhere.
        if corrects() {
            self.learning.drop_correction_asked(&typed);
            saved = self.sync(Pass::Lists, &SyncJob::sync);
        }
        saved.map(|_| ())
    }

    /// Forgets a learned word the table lacks or barely holds and every n-gram holding it, and
    /// writes the file at once, so neither a restart nor another process brings it back. The word is no longer kept
    /// as typed either. Returns whether it was learned or kept.
    pub fn forget_word(&self, word: &str) -> Result<bool, String> {
        let id = word_id(word);
        let (learned, kept) = self.change_files(|| {
            let kept_words = read_kept(&self.path)?;
            // Told before anything goes, so no process that learned the word and has not saved it
            // yet can miss a forget that went through.
            let seq = announce_word(&self.path, id)
                .map_err(|e| format!("could not tell other programs: {e}"))?;
            *lock(&self.words_seen) = Some(seq);
            // Held from here, so no run learns the word across the forget.
            let mut dictionary = lock(&self.dictionary);
            let kept = self.drop_kept(id, &kept_words)?;
            (dictionary.reload_file()).map_err(|e| format!("the file could not be read: {e}"))?;
            let learned = dictionary.forget_word(word) || forget_rare(&mut dictionary, word)?;
            Ok((learned, kept))
        })?;
        if learned {
            // The file of words used lately names it too, and keeps only words still known. The
            // word is gone already, so a file that cannot be written waits for the next save.
            self.learning.recency_unsaved();
            let _ = self.save_all(SyncJob::sync);
        }
        Ok(learned || kept)
    }

    /// Takes in a saved dictionary, each n-gram at the larger of its count here and there, and
    /// writes the file.
    pub fn take_in(&self, text: &str) -> Result<(), String> {
        self.change_and_write(|dictionary| dictionary.take_in(text.as_bytes()))?
            .map_err(|e| format!("not a saved dictionary: {e}"))
    }

    /// The learned words the table lacks or barely holds, with how many times each was learned.
    pub fn new_words(&self) -> Vec<(String, u64)> {
        let snapshot = lock(&self.dictionary).snapshot();
        let mut words = snapshot.new_words();
        words.extend(rare_learned(&snapshot));
        words.sort_unstable();
        (words.into_iter())
            .map(|(word, count)| (word.to_string(), count))
            .collect()
    }

    /// The words typed without marks, letters only, that were learned, with how many times each
    /// was, whether the table has them or not.
    pub fn plain_learned_words(&self) -> Vec<(String, u64)> {
        let snapshot = lock(&self.dictionary).snapshot();
        (snapshot.learned_words().into_iter())
            .filter(|(word, _)| word.bytes().all(|b| b.is_ascii_lowercase()))
            .map(|(word, count)| (word.to_string(), count))
            .collect()
    }

    /// Reads the user's own words from the file beside the dictionary: they never fade, and each
    /// phrase is learned as often as it takes to be offered.
    pub fn load_mine(&self) -> Result<(), String> {
        let text = match fs::read_to_string(mine_path(&self.path)) {
            Err(e) if e.kind() == ErrorKind::NotFound => String::new(),
            read => read.map_err(|e| format!("could not read your words: {e}"))?,
        };
        let phrases = mine_phrases(&text);
        let table = Arc::clone(lock(&self.dictionary).table());
        let mut counts = timsen::Personal::shared(table);
        for phrase in &phrases {
            let run: Vec<Option<&str>> = phrase.iter().map(|w| Some(w.as_str())).collect();
            for _ in 0..timsen::MIN_LEARNED_COUNT {
                counts.learn(&run);
            }
        }
        let mut saved = Vec::new();
        if !counts.is_empty() {
            counts.save(&mut saved).map_err(|e| e.to_string())?;
        }
        lock(&self.dictionary).set_pinned(phrases.iter().flatten());
        *lock(&self.mine) = saved.clone();
        if saved.is_empty() || self.holds_already(&counts) {
            return Ok(());
        }
        self.take_in(&String::from_utf8_lossy(&saved))
    }

    /// Whether joining `counts` would leave what is learned as it is, so there is nothing to
    /// write: loading the user's own words again at every start then costs no write.
    fn holds_already(&self, counts: &timsen::Personal<'_>) -> bool {
        let snapshot = lock(&self.dictionary).snapshot();
        let (mut now, mut joined) = (Vec::new(), Vec::new());
        snapshot.save(&mut now).is_ok()
            && snapshot.joined(counts).save(&mut joined).is_ok()
            && now == joined
    }

    /// Changes the dictionary on what the files hold now, under the lock other processes take,
    /// and writes the result at once.
    fn change_and_write<T>(
        &self,
        change: impl FnOnce(&mut timsen::Dictionary) -> T,
    ) -> Result<T, String> {
        self.change_files(|| {
            let mut dictionary = lock(&self.dictionary);
            (dictionary.reload_file()).map_err(|e| format!("the file could not be read: {e}"))?;
            Ok(change(&mut dictionary))
        })
    }

    /// Runs `change` under the lock other processes take, then writes the dictionary.
    fn change_files<T>(&self, change: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
        let _saving = self.join_save();
        let _held = lock_files(&self.path, self.creates_dir.load(Ordering::SeqCst))
            .map_err(|e| format!("could not lock the files: {e}"))?;
        self.catch_up()?;
        let out = change()?;
        // The lists were not read again, so the next check reads everything.
        *lock(&self.seen) = None;
        self.files.write_dictionary(&SyncJob::sync)?;
        Ok(out)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Pass {
    /// Takes in what the files hold without writing them.
    Read,
    /// Writes the corrections only.
    Lists,
    Write {
        recency: bool,
    },
}

impl Files {
    fn owes_save(&self) -> bool {
        self.forget_owed.load(Ordering::SeqCst)
            || lock(&self.dictionary).is_dirty()
            || self.learning.lists_unsaved()
            || (self.saves_recency.load(Ordering::SeqCst) && self.learning.recency_changed())
    }

    /// Joins what was learned with what the files hold, under the lock other processes take, and
    /// takes the result in; unless `Pass::Read`, writes it too.
    fn sync(&self, how: Pass, sync: &dyn Fn(&SyncJob) -> io::Result<()>) -> Result<Saved, String> {
        let _held = match lock_files(&self.path, self.creates_dir.load(Ordering::SeqCst)) {
            Ok(held) => held,
            // Nothing to write, as in a directory this user may only read.
            Err(_) if how != Pass::Read && !self.owes_save() => return Ok(Saved::Unchanged),
            Err(e) => return Err(format!("could not lock the files: {e}")),
        };
        let synced = self.sync_locked(how, sync);
        // A pass that leaves the dictionary unread cannot tell what its file holds.
        *lock(&self.seen) = match synced {
            Ok(_) if how != Pass::Lists => Seen::now(&self.path),
            _ => None,
        };
        synced
    }

    fn sync_locked(
        &self,
        how: Pass,
        sync: &dyn Fn(&SyncJob) -> io::Result<()>,
    ) -> Result<Saved, String> {
        if self.catch_up()? {
            return Ok(Saved::Unchanged);
        }
        let mut errors = Vec::new();
        let mut written = self.sync_lists(how, &mut errors);
        if how != Pass::Lists {
            let reloaded = lock(&self.dictionary)
                .reload_file()
                .map_err(|e| e.to_string());
            if how == Pass::Read {
                if let Err(e) = reloaded {
                    errors.push(format!("the file could not be read: {e}"));
                }
            } else {
                // An unreadable file is told by the write.
                match self.write_dictionary(sync) {
                    Ok(saved) => written |= saved == Saved::Written,
                    Err(e) => errors.push(e),
                }
            }
        }
        if let Pass::Write { recency: true } = how
            && self.saves_recency.load(Ordering::SeqCst)
        {
            // Under the dictionary's lock, so a word learned meanwhile is not taken as unknown.
            let text = {
                let dictionary = lock(&self.dictionary);
                self.learning.recency_to_save(&dictionary.snapshot())
            };
            let path = recency_path(&self.path);
            let newer = || {
                fs::read(&path)
                    .is_ok_and(|b| Learning::recency_is_newer(&String::from_utf8_lossy(&b)))
            };
            if let Some(text) = text {
                let saved = match newer() {
                    true => Err(io::Error::new(ErrorKind::InvalidData, NEWER)),
                    false => crate::shorthand::write_private(&path, &text),
                };
                match saved {
                    Ok(()) => written = true,
                    Err(e) => {
                        self.learning.recency_unsaved();
                        errors.push(format!("could not write what was used lately: {e}"));
                    }
                }
            }
        }
        told(errors).map(|_| {
            if written {
                Saved::Written
            } else {
                Saved::Unchanged
            }
        })
    }

    /// Joins the lists with their files; returns whether any file was written.
    fn sync_lists(&self, how: Pass, errors: &mut Vec<String>) -> bool {
        let writes: &[Part] = match how {
            Pass::Read => &[],
            Pass::Lists => &[Part::Corrections],
            Pass::Write { .. } => &Part::ALL,
        };
        let snapshot = self.learning.lists_now();
        let saved = self.learning.lists_saved();
        let (on_disk, unread) = read_lists(&self.path);
        // A file that cannot be read is left alone, and this process's part of it stays owed.
        let mut file = on_disk;
        let mut failed: Vec<Part> = Vec::new();
        for (part, e) in &unread {
            file.take_part(&saved, *part);
            failed.push(*part);
            if how != Pass::Lists || writes.contains(part) {
                errors.push(format!("could not read {}: {e}", part_name(*part)));
            }
        }
        let merged = LearnedLists::merged(&file, &saved, &snapshot, self.learning.kept_after());
        let mut after = file.clone();
        let mut written = false;
        for &part in writes {
            // Counts that keep a word leave their file only once the word is in its own.
            let held = part == Part::PutBack && failed.contains(&Part::Kept);
            if held || failed.contains(&part) || merged.same(&file, part) {
                continue;
            }
            match crate::shorthand::write_private(&part_path(&self.path, part), &merged.text(part))
            {
                Ok(()) => {
                    after.take_part(&merged, part);
                    written = true;
                }
                Err(e) => {
                    failed.push(part);
                    errors.push(format!("could not write {}: {e}", part_name(part)));
                }
            }
        }
        let mut kept_here = self.learning.adopt(after, &merged, &snapshot);
        kept_here.extend(
            (merged.kept.iter())
                .filter(|w| !file.kept.contains(*w) && !snapshot.kept.contains(*w))
                .cloned(),
        );
        if !kept_here.is_empty() {
            self.learning
                .learn_kept(&mut lock(&self.dictionary), &kept_here);
        }
        written
    }

    /// Tells other processes of a forget here, which is not done until the files are removed.
    /// Called with the lock held; returns the forget's count.
    fn announce_forget(&self) -> Result<String, String> {
        let count =
            begin_forget(&self.path).map_err(|e| format!("could not tell other programs: {e}"))?;
        *lock(&self.forgets_seen) = count.clone();
        // Its file goes too, and the next one counts from the start.
        *lock(&self.words_seen) = Some(0);
        self.forget_owed.store(false, Ordering::SeqCst);
        Ok(count)
    }

    /// Catches up with the forgets: tells one made here, finishes one not done, and drops what
    /// was learned when another process forgot it, unsaved learning included, which must not be
    /// written back. Returns whether it dropped. Called with the lock held.
    fn catch_up(&self) -> Result<bool, String> {
        let read = || {
            read_forgets(&self.path)
                .map_err(|e| format!("could not read whether it was forgotten: {e}"))
        };
        let mut forgets = read()?;
        if self.forget_owed.load(Ordering::SeqCst) {
            let count = |c: &str| c.parse::<u64>().ok();
            // Only a higher count is a later forget; a lost or restored mark is not.
            if lock(&self.forget_owed_after)
                .as_ref()
                .is_some_and(|c| count(&forgets.count) > count(c))
            {
                // A forget elsewhere since then covers the one asked for here.
                self.forget_owed.store(false, Ordering::SeqCst);
            } else {
                self.announce_forget()?;
                forgets = read()?;
            }
        }
        let finished = match forgets.pending {
            true => finish_forget(&self.path, &forgets.count)
                .map_err(|e| format!("could not finish forgetting: {e}")),
            false => Ok(()),
        };
        let elsewhere = {
            let mut seen = lock(&self.forgets_seen);
            std::mem::replace(&mut *seen, forgets.count) != *seen
        };
        if elsewhere {
            *lock(&self.words_seen) = (read_forgotten(&self.path).ok()).map(|w| last_word(&w));
            self.drop_learning(finished.is_ok())?;
        } else {
            self.drop_forgotten_words()?;
        }
        finished.map(|_| elsewhere)
    }

    /// Drops the words other processes forgot since this one last looked, the runs learned and not
    /// saved yet included, which a save would write back. Called with the lock held.
    fn drop_forgotten_words(&self) -> Result<(), String> {
        let words = read_forgotten(&self.path)
            .map_err(|e| format!("could not read which words were forgotten: {e}"))?;
        let last = last_word(&words);
        let Some(before) = lock(&self.words_seen).replace(last) else {
            return Ok(());
        };
        // Numbers that went back count from a new file, so all of it is news.
        let before = if last < before { 0 } else { before };
        let new: Vec<u64> = (words.iter())
            .filter(|(seq, _)| *seq > before)
            .map(|&(_, id)| id)
            .collect();
        if new.is_empty() {
            return Ok(());
        }
        let forgotten = |word: &str| new.contains(&word_id(word));
        // Locked first, so no run learns one of them across the forget.
        let mut dictionary = lock(&self.dictionary);
        self.learning.drop_kept(forgotten);
        let snapshot = dictionary.snapshot();
        for (word, _) in snapshot.new_words() {
            if forgotten(word) {
                dictionary.forget_word(word);
            }
        }
        let rare: Vec<String> = (rare_learned(&snapshot).into_iter())
            .filter(|(word, _)| forgotten(word))
            .map(|(word, _)| word.to_string())
            .collect();
        if rare.is_empty() {
            return Ok(());
        }
        // The file lacks them already; only runs not saved yet may still hold them.
        (dictionary.reload_file()).map_err(|e| format!("the file could not be read: {e}"))?;
        let mut dropped = false;
        for word in &rare {
            dropped |= forget_rare(&mut dictionary, word)?;
        }
        drop(dictionary);
        if dropped {
            // Reading the file again would lose the other runs not saved yet.
            self.write_dictionary(&SyncJob::sync)?;
        }
        Ok(())
    }

    /// Takes the word of `id` out of the files of words kept as typed, which hold `on_disk`, and
    /// of memory; returns whether it was kept. Called with the lock held.
    fn drop_kept(&self, id: u64, on_disk: &LearnedLists) -> Result<bool, String> {
        let forgotten = |word: &str| word_id(word) == id;
        let mut left = on_disk.clone();
        let kept = left.drop_kept(forgotten);
        for part in [Part::PutBack, Part::Kept] {
            if !left.same(on_disk, part) {
                crate::shorthand::write_private(&part_path(&self.path, part), &left.text(part))
                    .map_err(|e| format!("could not write {}: {e}", part_name(part)))?;
            }
        }
        Ok(self.learning.drop_kept(forgotten) || kept)
    }

    /// Drops what was learned and, once the forget is done, takes in what the files hold now.
    fn drop_learning(&self, read: bool) -> Result<(), String> {
        let mut errors = Vec::new();
        let mut dictionary = lock(&self.dictionary);
        // Under the dictionary's lock, as a forget here is, so no run learns across it.
        dictionary.clear();
        self.learning.forgot();
        for part in Part::ALL {
            self.learning.part_emptied(part);
        }
        // Forgotten elsewhere, so not for this process to write, even if the file cannot be read.
        let _ = self.learning.recency_to_save(&dictionary.snapshot());
        if read {
            if let Err(e) = dictionary.reload_file() {
                errors.push(format!("the file could not be read: {e}"));
            }
            let (lists, unread) = read_lists(&self.path);
            self.learning.take_in(lists);
            for (part, e) in unread {
                errors.push(format!("could not read {}: {e}", part_name(part)));
            }
            load_recency(&self.learning, &self.path);
        }
        told(errors)
    }

    /// `catch_up` when nothing else needs the lock: reading the mark costs little.
    fn check_forgotten(&self) {
        let behind = self.forget_owed.load(Ordering::SeqCst)
            || read_forgets(&self.path)
                .is_ok_and(|f| f.pending || f.count != *lock(&self.forgets_seen))
            || read_forgotten(&self.path).is_ok_and(|words| {
                (*lock(&self.words_seen)).is_some_and(|seen| seen != last_word(&words))
            });
        if behind && let Ok(_held) = lock_files(&self.path, self.creates_dir.load(Ordering::SeqCst))
        {
            let _ = self.catch_up();
        }
    }

    fn write_dictionary(&self, sync: &dyn Fn(&SyncJob) -> io::Result<()>) -> Result<Saved, String> {
        let job = {
            let mut dictionary = lock(&self.dictionary);
            if let Some(problem) = dictionary.problem() {
                return Err(format!("the file could not be read: {problem}"));
            }
            match dictionary.begin_save() {
                Some(job) => job,
                None => return Ok(Saved::Unchanged),
            }
        };
        let written = job.write();
        let job = match lock(&self.dictionary).finish_save(job, written) {
            Ok(Some(job)) => job,
            Ok(None) => return Err("the dictionary was replaced while saving".to_string()),
            Err(e) => return Err(format!("could not write: {e}")),
        };
        let synced = sync(&job);
        (lock(&self.dictionary).finish_sync(job, synced))
            .map_err(|e| format!("could not sync the directory: {e}"))?;
        Ok(Saved::Written)
    }
}

/// The learned words the table barely holds, with how many times each was learned.
fn rare_learned<'a>(personal: &'a timsen::Personal<'_>) -> Vec<(&'a str, u64)> {
    (personal.learned_words().into_iter())
        .filter(|(word, _)| crate::engine::rare_in(personal.table(), word))
        .collect()
}

/// Forgets what was learned of a word the table barely holds, which `timsen` never takes out on
/// its own; the table's counts stay. Returns whether it was learned. What was learned and not
/// saved yet is then only in memory, so the caller writes the file before reading it again.
fn forget_rare(dictionary: &mut timsen::Dictionary, word: &str) -> Result<bool, String> {
    let word = timsen::stored_spelling(&word.to_lowercase());
    let snapshot = dictionary.snapshot();
    if snapshot.learned_count(&word) == 0 || !crate::engine::rare_in(snapshot.table(), &word) {
        return Ok(false);
    }
    let mut saved = Vec::new();
    snapshot.save(&mut saved).map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&saved);
    let holds = |line: &str| (line.split('\t').skip(2)).any(|w| timsen::stored_spelling(w) == word);
    let left: String = (text.split_inclusive('\n'))
        .filter(|line| !holds(line.trim_end_matches('\n')))
        .collect();
    (dictionary.reload(left.as_bytes())).map_err(|e| e.to_string())?;
    Ok(true)
}

fn told(errors: Vec<String>) -> Result<(), String> {
    match errors.is_empty() {
        true => Ok(()),
        false => Err(errors.join("; ")),
    }
}

/// Opens the lock file beside the dictionary at `path`, held against every other process until
/// it is dropped.
fn lock_files(path: &Path, make_dir: bool) -> io::Result<File> {
    crate::shorthand::lock_file(&side_path(path, ".lock"), make_dir)
}

const NEWER: &str = "written by a newer version of Ngó Sen";

/// What the `.forgets` file says: how many forgets there were, and whether the last is not done.
#[derive(Default)]
struct Forgets {
    count: String,
    pending: bool,
}

fn read_forgets(path: &Path) -> io::Result<Forgets> {
    let text = match fs::read_to_string(side_path(path, ".forgets")) {
        Err(e) if e.kind() == ErrorKind::NotFound => String::new(),
        read => read?,
    };
    let mut words = text.split_whitespace();
    let count = words.next().unwrap_or_default().to_string();
    let pending = words.next() == Some("pending");
    Ok(Forgets { count, pending })
}

/// Counts one more forget, not done until `finish_forget`, and returns its count.
fn begin_forget(path: &Path) -> io::Result<String> {
    let count: u64 = read_forgets(path)?.count.parse().unwrap_or(0);
    let count = count.wrapping_add(1).to_string();
    crate::shorthand::write_private(&side_path(path, ".forgets"), &format!("{count} pending\n"))?;
    Ok(count)
}

/// Removes the files of the forget numbered `count`, then marks it done.
fn finish_forget(path: &Path, count: &str) -> io::Result<()> {
    remove_learned(path)?;
    crate::shorthand::write_private(&side_path(path, ".forgets"), &format!("{count}\n"))
}

const FORGOTTEN_HEADER: &str = "ngosen-forgotten 1";
/// How many forgotten words the file tells of. A process further behind than that may write one of
/// the older ones back.
const FORGOTTEN_TOLD: usize = 64;

/// A number for `word` that stays the same in every build: the file of forgotten words must not
/// spell what the user asked to forget. FNV-1a.
fn word_id(word: &str) -> u64 {
    (timsen::stored_spelling(&word.to_lowercase()).bytes()).fold(0xcbf2_9ce4_8422_2325, |id, b| {
        (id ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// The words forgotten one at a time, oldest first: each forget's number and the word's id.
fn read_forgotten(path: &Path) -> io::Result<Vec<(u64, u64)>> {
    let text = match fs::read_to_string(side_path(path, ".forgotten")) {
        Err(e) if e.kind() == ErrorKind::NotFound => String::new(),
        read => read?,
    };
    let mut lines = text.lines();
    if lines.next() != Some(FORGOTTEN_HEADER) {
        return Ok(Vec::new());
    }
    Ok((lines.filter_map(|line| {
        let (seq, id) = line.split_once('\t')?;
        Some((seq.parse().ok()?, u64::from_str_radix(id, 16).ok()?))
    }))
    .collect())
}

fn last_word(words: &[(u64, u64)]) -> u64 {
    words.last().map_or(0, |&(seq, _)| seq)
}

/// Tells other processes that the word of `id` was forgotten; returns the forget's number. Called
/// with the lock held.
fn announce_word(path: &Path, id: u64) -> io::Result<u64> {
    let mut words = read_forgotten(path)?;
    // From the clock, so a file begun again after one was lost never repeats a number.
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let now = now.map_or(0, |t| u64::try_from(t.as_micros()).unwrap_or(0));
    let seq = now.max(last_word(&words) + 1);
    words.push((seq, id));
    let told = &words[words.len().saturating_sub(FORGOTTEN_TOLD)..];
    let mut text = format!("{FORGOTTEN_HEADER}\n");
    for (seq, id) in told {
        text.push_str(&format!("{seq}\t{id:016x}\n"));
    }
    crate::shorthand::write_private(&side_path(path, ".forgotten"), &text)?;
    Ok(seq)
}

/// The words kept as typed and their counts, as the files beside the dictionary at `path` hold
/// them.
fn read_kept(path: &Path) -> Result<LearnedLists, String> {
    let (lists, unread) = read_lists(path);
    match (unread.iter()).find(|(part, _)| *part != Part::Corrections) {
        Some((part, e)) => Err(format!("could not read {}: {e}", part_name(*part))),
        None => Ok(lists),
    }
}

/// The lists the files beside the dictionary at `path` hold, and the parts that could not be read.
fn read_lists(path: &Path) -> (LearnedLists, Vec<(Part, io::Error)>) {
    let mut lists = LearnedLists::default();
    let mut unread = Vec::new();
    for part in Part::ALL {
        match fs::read_to_string(part_path(path, part)) {
            Ok(text) if LearnedLists::is_newer(part, &text) => {
                unread.push((part, io::Error::new(ErrorKind::InvalidData, NEWER)));
            }
            Ok(text) => lists.read(part, &text),
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => unread.push((part, e)),
        }
    }
    (lists, unread)
}

fn part_path(path: &Path, part: Part) -> PathBuf {
    match part {
        Part::Corrections => corrections_path(path),
        Part::Kept => kept_path(path),
        Part::PutBack => side_path(path, ".put-back"),
    }
}

fn part_name(part: Part) -> &'static str {
    match part {
        Part::Corrections => "the corrections",
        Part::Kept => "the words kept as typed",
        Part::PutBack => "the counts of words put back",
    }
}

fn side_path(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

/// The file that keeps when each word learned into the dictionary at `path` was last learned.
pub fn recency_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".recent");
    PathBuf::from(name)
}

/// Takes in when each word was last learned, kept beside the dictionary at `path`, if it is there.
pub fn load_recency(learning: &Learning, path: &Path) {
    if let Ok(text) = fs::read_to_string(recency_path(path)) {
        learning.load_recency(&text);
    }
}

/// The file that keeps the words typed over often enough and what each becomes, for the
/// dictionary at `path`.
pub fn corrections_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".corrections");
    PathBuf::from(name)
}

/// The file that keeps the words put back as typed often enough, for the dictionary at `path`.
pub fn kept_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".kept");
    PathBuf::from(name)
}

/// Takes in the words kept as typed beside the dictionary at `path`, if they are there.
#[cfg(test)]
pub fn load_kept(learning: &Learning, path: &Path) {
    if let Ok(text) = fs::read_to_string(kept_path(path)) {
        learning.load(Part::Kept, &text);
    }
}

/// Takes in the corrections kept beside the dictionary at `path`, if they are there.
#[cfg(test)]
pub fn load_corrections(learning: &Learning, path: &Path) {
    if let Ok(text) = fs::read_to_string(corrections_path(path)) {
        learning.load(Part::Corrections, &text);
    }
}

/// Removes the files `start_empty` set aside beside `path` (`<name>.broken`, `<name>.broken.1`,
/// ...) and syncs the directory. Also for when no Đoán dấu is open, with the file itself.
pub fn remove_set_aside(path: &Path) -> io::Result<()> {
    let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
        return Ok(());
    };
    let dir = if dir.as_os_str().is_empty() {
        Path::new(".")
    } else {
        dir
    };
    let prefix = format!("{}.broken", name.to_string_lossy());
    let entries = match fs::read_dir(dir) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        entries => entries?,
    };
    let mut removed = false;
    for entry in entries {
        let entry = entry?;
        let file = entry.file_name();
        let Some(rest) = file.to_str().and_then(|f| f.strip_prefix(&prefix)) else {
            continue;
        };
        let numbered = (rest.strip_prefix('.'))
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
        if rest.is_empty() || numbered {
            match fs::remove_file(entry.path()) {
                Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
                _ => removed = true,
            }
        }
    }
    if removed {
        sync_directory(dir)?;
    }
    Ok(())
}

/// Makes removals in `dir` survive a crash. Only Unix opens a directory to sync it.
fn sync_directory(dir: &Path) -> io::Result<()> {
    #[cfg(unix)]
    File::open(dir)?.sync_all()?;
    #[cfg(not(unix))]
    let _ = dir;
    Ok(())
}

/// Forgets a file without opening it: the file, the save left half-way beside it, and the copies
/// set aside. Processes that have it open drop what they learned when they next read it.
pub fn remove_files(path: &Path) -> io::Result<()> {
    remove_files_with(path, true)
}

/// `remove_files` that fails when the directory of `path` is missing.
pub fn remove_files_in_existing_dir(path: &Path) -> io::Result<()> {
    remove_files_with(path, false)
}

fn remove_files_with(path: &Path, make_dir: bool) -> io::Result<()> {
    let _held = lock_files(path, make_dir)?;
    let count = begin_forget(path)?;
    finish_forget(path, &count)
}

/// The file of the user's own words beside the dictionary at `path`. Forgetting what was learned
/// leaves it.
pub fn mine_path(path: &Path) -> PathBuf {
    path.with_file_name("my-words")
}

/// The phrases of a file of the user's own words, one per line after the header line.
fn mine_phrases(text: &str) -> Vec<Vec<String>> {
    let mut lines = text.lines();
    if lines
        .next()
        .is_none_or(|header| header.trim() != MINE_HEADER)
    {
        return Vec::new();
    }
    (lines.map(|line| {
        line.split_whitespace()
            .map(str::to_string)
            .collect::<Vec<_>>()
    }))
    .filter(|words| !words.is_empty())
    .collect()
}

const MINE_HEADER: &str = "ngosen-my-words 1";

/// Removes every file that keeps what was learned into the dictionary at `path`.
fn remove_learned(path: &Path) -> io::Result<()> {
    let mut temporary = std::ffi::OsString::from(".");
    temporary.push(path.file_name().unwrap_or_default());
    temporary.push(".tmp");
    for file in [path.to_path_buf(), path.with_file_name(temporary)] {
        match fs::remove_file(&file) {
            Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    remove_set_aside(path)?;
    crate::shorthand::remove_file(&recency_path(path))?;
    crate::shorthand::remove_file(&side_path(path, ".forgotten"))?;
    for part in Part::ALL {
        crate::shorthand::remove_file(&part_path(path, part))?;
    }
    let dir = path.parent().filter(|d| !d.as_os_str().is_empty());
    match sync_directory(dir.unwrap_or(Path::new("."))) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        synced => synced,
    }
}
