// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

use std::panic::RefUnwindSafe;
use std::path::PathBuf;
use std::sync::Arc;

use super::LearningMode;
use crate::learned::DiacriticsStore;

/// Đoán dấu's word table and what it learned from the user, which every field shares. Cheap to
/// clone; clones share one store.
#[derive(Clone)]
pub struct Store(pub(super) Arc<DiacriticsStore>);

impl Store {
    /// `table` holds the shipped `diacritics.timsen`, `extras` the `diacritics.names` or
    /// `diacritics.sayings` beside it, or nothing. What is learned is kept in the file `path`,
    /// with files of its own beside it, in a directory that exists. Learning starts off.
    ///
    /// Fails when `table` does not load or `path` is a directory. A personal file that does not
    /// load leaves the store empty and never written over; `problem` says why.
    pub fn open(table: Vec<u8>, extras: &[u8], path: impl Into<PathBuf>) -> Result<Store, String> {
        Store::open_with(|| timsen::Table::from_bytes(table), extras, path.into())
    }

    /// Like [`Store::open`], with `table` shared between processes, such as a view of the file
    /// each one maps, instead of a copy of its own. The store keeps `table` and reads it on every
    /// lookup, so for as long as the store lives the bytes must not change and `as_ref` must
    /// return the same slice on every call; a lookup may panic otherwise.
    pub fn open_shared(
        table: Arc<dyn AsRef<[u8]> + Send + Sync + RefUnwindSafe>,
        extras: &[u8],
        path: impl Into<PathBuf>,
    ) -> Result<Store, String> {
        Store::open_with(|| timsen::Table::from_shared(table), extras, path.into())
    }

    /// `table` is read only once `path` is known to be usable.
    fn open_with(
        table: impl FnOnce() -> Result<timsen::Table, timsen::Error>,
        extras: &[u8],
        path: PathBuf,
    ) -> Result<Store, String> {
        // Recovering from a file that does not load moves it aside, which must not take a
        // directory's files with it.
        if path.is_dir() {
            return Err(format!("{} is a directory", path.display()));
        }
        let mut table = table().map_err(|e| e.to_string())?;
        // A list that does not load leaves the table as it was, as on Linux.
        if !extras.is_empty() {
            let _ = table.load_extras(extras);
        }
        let store = DiacriticsStore::open(table, String::new(), path);
        Ok(Store(Arc::new(store)))
    }

    /// Loads `extras` in place of the list loaded now; a sentence already begun keeps the old
    /// one. False, leaving the list as it was, when `extras` does not load.
    pub fn set_extras(&self, extras: &[u8]) -> bool {
        let table = Arc::clone(lock(&self.0.dictionary).table());
        table.set_extras(extras).is_ok()
    }

    /// Turns learning on or off in every field, as [`Store::set_learning_mode`] with
    /// [`LearningMode::Learn`] or [`LearningMode::Off`]. The Linux addon learns while its learning
    /// switch is on and Đoán dấu or slip fixing is on.
    pub fn set_learning(&self, on: bool) {
        self.0.learning.set(on);
    }

    /// Sets how every field treats what was learned; a sentence begun while learning starts or
    /// stops learns nothing. Off drops this store's counts toward keeping a word as typed and
    /// toward a correction, which its next save takes out of the files, so only one store on
    /// them should use it. Where several do, as one per app on Windows, use
    /// [`LearningMode::Learn`] while the user's learning switch is on, and
    /// [`LearningMode::Frozen`] while it is off, in apps that never learn and before the settings
    /// are read; the two can change places any number of times.
    pub fn set_learning_mode(&self, mode: LearningMode) {
        self.0.learning.set_mode(mode);
    }

    /// Why the personal file did not load; None when it did.
    pub fn problem(&self) -> Option<String> {
        self.0.problem()
    }

    /// Saves what was learned on another thread, so typing never waits for the disk, joining it
    /// with what other processes saved to the same files and taking theirs in. Returns whether
    /// there was anything to save; with nothing, it still drops what another process forgot.
    pub fn save(&self) -> bool {
        self.0.save(false)
    }

    /// Saves what was learned and returns once it is written, a save already running
    /// included, as when the program is about to stop. An error means some of it was not saved;
    /// a personal file that did not load is never saved over.
    pub fn save_and_wait(&self) -> Result<(), String> {
        self.0.save_all(timsen::SyncJob::sync).map(|_| ())
    }

    /// How many times a word must be put back as typed, with `Typing::undo_fix`, before it is
    /// learned so; 0 for never.
    pub fn set_kept_after(&self, times: u8) {
        self.0.learning.set_kept_after(times);
    }

    /// Forgets everything learned, in memory and on the disk. Sentences open in a field learn
    /// nothing and stop guessing with it; stores in other processes drop what they learned when
    /// they next save or reload. The Linux addon's forget also calls
    /// [`super::ChatShorthand::forget`].
    pub fn forget(&self) -> Result<(), String> {
        self.0.forget(timsen::SyncJob::sync)
    }

    /// Takes in what other processes saved to the same files, or, when one forgot, drops
    /// everything learned here, what was not saved yet included. Reads the files, so it may wait
    /// for the disk and for another process's save.
    pub fn reload(&self) -> Result<(), String> {
        self.0.reload()
    }

    /// Whether saves write when each word was last learned, which only the suggestion box uses;
    /// on by default. Several processes would each write their own over the others'.
    pub fn set_saving_recency(&self, on: bool) {
        self.0.set_saving_recency(on);
    }

    /// Whether saving and forgetting make the directory the files go in when it is missing; on by
    /// default.
    pub fn set_creating_dir(&self, on: bool) {
        self.0.set_creating_dir(on);
    }

    /// Like [`Store::reload`], but only when the files changed since this store last read or
    /// wrote them; returns whether it read them. It never waits for a save in another process,
    /// which shows at a later call once written.
    pub fn reload_if_changed(&self) -> Result<bool, String> {
        self.0.reload_if_changed()
    }

    /// Like [`Store::forget_files`], but fails when the directory of `path` is missing.
    pub fn forget_files_in_existing_dir(path: impl AsRef<std::path::Path>) -> Result<(), String> {
        crate::learned::remove_files_in_existing_dir(path.as_ref()).map_err(|e| e.to_string())
    }

    /// Forgets what was learned into the file `path` without opening it, as a settings window
    /// does; stores open on it in other processes drop what they learned when they next save or
    /// reload.
    pub fn forget_files(path: impl AsRef<std::path::Path>) -> Result<(), String> {
        crate::learned::remove_files(path.as_ref()).map_err(|e| e.to_string())
    }
}

fn lock<T>(m: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
