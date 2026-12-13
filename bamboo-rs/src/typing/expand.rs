// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! What a word typed becomes when it ends: the user's macros and the chat abbreviations.

use std::io;
use std::path::Path;
use std::sync::Arc;

use crate::macro_table::MacroTable;
use crate::shorthand::Shorthand;

const CHAT_SHORTHAND: &str = include_str!("../../../data/chat-shorthand.tsv");

/// The user's macros: a key typed as a word, then Space, punctuation or Enter, becomes its text.
/// Share one among all fields.
#[derive(Clone)]
pub struct Macros {
    pub(super) table: Arc<MacroTable>,
    pub(super) capitalize: bool,
}

impl Macros {
    /// Takes key and text pairs. Of keys that differ only in case, one in small letters wins,
    /// else the first. `$TIME` and `$DATE` in a text become the time and date. With
    /// `capitalize`, as the Linux addon has by default, a key typed with capitals sets the case of
    /// the text: "vn" gives "Việt Nam" as written, "Kg" "Khô gà" and "VN" "VIỆT NAM".
    pub fn new<K, T>(pairs: impl IntoIterator<Item = (K, T)>, capitalize: bool) -> Macros
    where
        K: Into<String>,
        T: Into<String>,
    {
        let pairs = pairs.into_iter().map(|(k, t)| (k.into(), t.into()));
        Macros {
            table: Arc::new(MacroTable::new(pairs)),
            capitalize,
        }
    }
}

/// The chat abbreviations Ngó Sen ships ("ko" for "không"), expanded at Space and punctuation,
/// and those the user keeps as typed, picked in the settings window. Backspace right after an
/// expansion gives back what was typed, that once. Share one among all fields.
#[derive(Clone)]
pub struct ChatShorthand(pub(super) Arc<Shorthand>);

impl ChatShorthand {
    /// Keeps the keys kept as typed in the file at `path`, starting from what it holds, or in
    /// memory only, where only this one's `forget` reaches them.
    pub fn open(path: Option<&Path>) -> ChatShorthand {
        let pairs = CHAT_SHORTHAND.lines().filter_map(|line| {
            let (key, text) = line.split_once('\t')?;
            Some((key.to_string(), text.to_string()))
        });
        let shorthand = Shorthand::new(MacroTable::new(pairs));
        if let Some(path) = path {
            shorthand.keep_in(path);
        }
        ChatShorthand(Arc::new(shorthand))
    }

    /// Lets every abbreviation expand again, in memory and in the file; other programs sharing the
    /// file drop the keys they could not write. The user picked them, so forgetting what was
    /// learned leaves them.
    pub fn forget(&self) -> io::Result<()> {
        self.0.forget()
    }

    /// Does nothing: taking an abbreviation back is no longer counted, and the user keeps one as
    /// typed with [`ChatShorthand::keep_as_typed`].
    #[deprecated(note = "taking an abbreviation back counts nothing; use keep_as_typed")]
    pub fn set_learning(&self, _on: bool) {}

    /// Whether a count makes the directory of the file when it is missing; on by default.
    pub fn set_creating_dir(&self, on: bool) {
        self.0.set_creating_dir(on);
    }

    /// Whether a count makes the file when it is missing; on by default. Off, as for a packaged
    /// Windows app, whose new file only it would see, counts wait in memory until another program
    /// makes the file, then go into it. Its `forget` fails while `<file>.forgets` is missing, as
    /// it may not make that either.
    pub fn set_creating_file(&self, on: bool) {
        self.0.set_creating_file(on);
    }

    /// Forgets the counts kept in the file at `path` without opening it, emptying the file in
    /// place, and tells the programs that have it open, those waiting for the file included. Only
    /// `<path>.forgets` may be made, never the file or the directory; fails when that cannot be
    /// written, as with no directory.
    pub fn forget_file(path: &Path) -> io::Result<()> {
        crate::shorthand::forget_file(path)
    }

    /// Every abbreviation with its text and whether the user keeps it as typed, by key, as the
    /// file holds them now.
    pub fn list(&self) -> Vec<(String, String, bool)> {
        self.0.list()
    }

    /// Keeps `word` as typed from now on, in every program that shares the file. Fails for a key
    /// not in the list. When the file cannot take it, it holds here until a later change goes in.
    pub fn keep_as_typed(&self, word: &str) -> io::Result<()> {
        self.0.keep_as_typed(word)
    }

    /// Expands `word` again from now on, in every program that shares the file.
    pub fn expand_again(&self, word: &str) -> io::Result<()> {
        self.0.expand_again(word)
    }

    /// Reads the file again, which another program may have changed.
    pub fn reload(&self) {
        self.0.reload()
    }
}
