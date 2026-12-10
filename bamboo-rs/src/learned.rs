// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! Đoán dấu's personal dictionary: opening, saving and forgetting what it learned.

use std::fs::{self, File};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use timsen::SyncJob;

use crate::engine::{Learning, fading};

/// Đoán dấu's personal dictionary, which every field shares, and the save writing it, if any.
pub struct DiacriticsStore {
    pub dictionary: Arc<Mutex<timsen::Dictionary>>,
    /// The file the dictionary is kept in.
    pub path: PathBuf,
    pub learning: Arc<Learning>,
    /// The extras file loaded with the table.
    pub extras: Mutex<String>,
    pub saving: Mutex<Option<std::thread::JoinHandle<()>>>,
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
    /// written over; `problem` says why. `extras` names the extras file loaded into the table.
    pub fn open(table: timsen::Table, extras: String, path: PathBuf) -> DiacriticsStore {
        let dictionary = fading(timsen::Dictionary::open(Arc::new(table), &path));
        let learning = Learning::new(false);
        load_recency(&learning, &path);
        load_corrections(&learning, &path);
        load_kept(&learning, &path);
        DiacriticsStore {
            dictionary: Arc::new(Mutex::new(dictionary)),
            path,
            learning: Arc::new(learning),
            saving: Mutex::default(),
            extras: Mutex::new(extras),
        }
    }

    /// Why the dictionary file did not load; None when it did.
    pub fn problem(&self) -> Option<String> {
        lock(&self.dictionary).problem().map(|p| p.to_string())
    }

    /// Saves what was learned since the last save, writing on another thread so typing never
    /// waits for the disk; with `wait`, as at exit, returns once everything learned is written, a
    /// save already running included. Returns whether there was anything to save.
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
        let known = lock(&self.dictionary).snapshot();
        let recency = self.learning.recency_to_save(&known);
        let corrections = self.learning.corrections_to_save();
        let kept = self.learning.kept_to_save();
        let job = lock(&self.dictionary).begin_save();
        if job.is_none() && recency.is_none() && corrections.is_none() && kept.is_none() {
            return false;
        }
        let dictionary = Arc::clone(&self.dictionary);
        let (learning, recency_path, corrections_path, kept_path) = (
            Arc::clone(&self.learning),
            recency_path(&self.path),
            corrections_path(&self.path),
            kept_path(&self.path),
        );
        let save = std::thread::spawn(move || {
            if let Some(text) = recency
                && crate::shorthand::write_private(&recency_path, &text).is_err()
            {
                learning.recency_unsaved();
            }
            if let Some(text) = corrections
                && crate::shorthand::write_private(&corrections_path, &text).is_err()
            {
                learning.corrections_unsaved();
            }
            if let Some(text) = kept
                && crate::shorthand::write_private(&kept_path, &text).is_err()
            {
                learning.kept_unsaved();
            }
            let Some(job) = job else {
                return;
            };
            let written = job.write();
            // A failed save leaves the dictionary owing one, so the next save tries again.
            let Ok(Some(sync)) = lock(&dictionary).finish_save(job, written) else {
                return;
            };
            // The directory sync is slow on a busy disk, so it runs without holding the
            // dictionary, which every typed word needs.
            let synced = sync.sync();
            let _ = lock(&dictionary).finish_sync(sync, synced);
        });
        if wait {
            let _ = save.join();
        } else {
            *saving = Some(save);
        }
        true
    }

    /// Writes what was learned and returns once it is on the disk, a save already running first.
    /// `sync` syncs the directory, as `SyncJob::sync` does.
    pub fn save_now(&self, sync: impl FnOnce(&SyncJob) -> io::Result<()>) -> Result<Saved, String> {
        let mut saving = lock(&self.saving);
        if let Some(running) = saving.take() {
            let _ = running.join();
        }
        // A side file that fails must not keep the words themselves from being saved.
        let corrections = self.write_corrections();
        let kept = self.write_kept();
        let saved = self.write(sync)?;
        let side = corrections?.max(kept?);
        Ok(if side { Saved::Written } else { saved })
    }

    /// `save_now` that also writes when each word was last learned, as `save` does.
    pub fn save_all(&self, sync: impl FnOnce(&SyncJob) -> io::Result<()>) -> Result<Saved, String> {
        let mut saving = lock(&self.saving);
        if let Some(running) = saving.take() {
            let _ = running.join();
        }
        let known = lock(&self.dictionary).snapshot();
        let recency = match self.learning.recency_to_save(&known) {
            Some(text) => crate::shorthand::write_private(&recency_path(&self.path), &text)
                .map_err(|e| {
                    self.learning.recency_unsaved();
                    format!("could not write what was used lately: {e}")
                }),
            None => Ok(()),
        };
        // A side file that fails must not keep the words themselves from being saved.
        let corrections = self.write_corrections();
        let kept = self.write_kept();
        let saved = self.write(sync)?;
        recency.and(corrections).and(kept).map(|_| saved)
    }

    /// Whether there were corrections to write.
    fn write_corrections(&self) -> Result<bool, String> {
        let Some(text) = self.learning.corrections_to_save() else {
            return Ok(false);
        };
        crate::shorthand::write_private(&corrections_path(&self.path), &text).map_err(|e| {
            self.learning.corrections_unsaved();
            format!("could not write the corrections: {e}")
        })?;
        Ok(true)
    }

    /// Whether there were words kept as typed to write.
    fn write_kept(&self) -> Result<bool, String> {
        let Some(text) = self.learning.kept_to_save() else {
            return Ok(false);
        };
        crate::shorthand::write_private(&kept_path(&self.path), &text).map_err(|e| {
            self.learning.kept_unsaved();
            format!("could not write the words kept as typed: {e}")
        })?;
        Ok(true)
    }

    /// Forgets everything learned, in memory and in the file, and removes the unreadable files
    /// set aside beside it. Runs open in a field learn nothing and stop guessing with it.
    pub fn forget(&self, sync: impl FnOnce(&SyncJob) -> io::Result<()>) -> Result<(), String> {
        let mut saving = lock(&self.saving);
        if let Some(running) = saving.take() {
            let _ = running.join();
        }
        let set_aside = {
            let mut dictionary = lock(&self.dictionary);
            // An unreadable file stops every save, so it is moved away to save the empty one.
            let set_aside = match dictionary.problem() {
                Some(_) => dictionary.start_empty().map(|_| ()),
                None => Ok(()),
            };
            dictionary.clear();
            self.learning.forgot();
            // Taken with the lock held, so a word kept after it is still saved later.
            let _ = self.learning.kept_to_save();
            set_aside
        };
        // First, as its flag was taken with the lock: a failure below must not leave it behind.
        // Its own failure is told last, so the rest is still forgotten.
        let kept = crate::shorthand::remove_file(&kept_path(&self.path)).map_err(|e| {
            self.learning.kept_unsaved();
            format!("could not remove the words kept as typed: {e}")
        });
        // Forgotten already, so nothing is left for a save to write.
        let _ = self
            .learning
            .recency_to_save(&lock(&self.dictionary).snapshot());
        crate::shorthand::remove_file(&recency_path(&self.path))
            .map_err(|e| format!("could not remove what was used lately: {e}"))?;
        let _ = self.learning.corrections_to_save();
        crate::shorthand::remove_file(&corrections_path(&self.path)).map_err(|e| {
            // The next save removes them instead.
            self.learning.corrections_unsaved();
            format!("could not remove the corrections: {e}")
        })?;
        set_aside.map_err(|e| format!("could not move the unreadable file away: {e}"))?;
        self.write(sync)?;
        remove_set_aside(&self.path)
            .map_err(|e| format!("could not remove an unreadable copy: {e}"))?;
        kept
    }

    /// Stops correcting `typed` and writes the corrections left at once, so a restart does not
    /// bring it back.
    pub fn drop_correction(&self, typed: &str) -> Result<(), String> {
        // A save running holds the corrections as they were, the dropped one included.
        let mut saving = lock(&self.saving);
        if let Some(running) = saving.take() {
            let _ = running.join();
        }
        self.learning.drop_correction(&typed.to_lowercase());
        self.write_corrections().map(|_| ())
    }

    fn write(&self, sync: impl FnOnce(&SyncJob) -> io::Result<()>) -> Result<Saved, String> {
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
pub fn load_kept(learning: &Learning, path: &Path) {
    if let Ok(text) = fs::read_to_string(kept_path(path)) {
        learning.load_kept(&text);
    }
}

/// Takes in the corrections kept beside the dictionary at `path`, if they are there.
pub fn load_corrections(learning: &Learning, path: &Path) {
    if let Ok(text) = fs::read_to_string(corrections_path(path)) {
        learning.load_corrections(&text);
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

/// Forgets a file no Đoán dấu has open: the file, the save left half-way beside it, and the copies
/// set aside.
pub fn remove_files(path: &Path) -> io::Result<()> {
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
    crate::shorthand::remove_file(&corrections_path(path))?;
    crate::shorthand::remove_file(&kept_path(path))?;
    let dir = path.parent().filter(|d| !d.as_os_str().is_empty());
    match sync_directory(dir.unwrap_or(Path::new("."))) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        synced => synced,
    }
}
