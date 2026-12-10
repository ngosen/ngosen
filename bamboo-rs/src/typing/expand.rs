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
    /// `capitalize`, as the Linux addon has by default, the text takes the case the key was typed
    /// in: "vn" gives "việt nam", "Vn" "Việt Nam" and "VN" "VIỆT NAM".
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
/// and the count of those the user takes back: one taken back twice in a row stays as typed from
/// then on. Share one among all fields.
#[derive(Clone)]
pub struct ChatShorthand(pub(super) Arc<Shorthand>);

impl ChatShorthand {
    /// Keeps the counts in the file at `path`, starting from what it holds, or in memory only.
    pub fn open(path: Option<&Path>) -> ChatShorthand {
        let pairs = CHAT_SHORTHAND.lines().filter_map(|line| {
            let (key, text) = line.split_once('\t')?;
            Some((key.to_string(), text.to_string()))
        });
        let shorthand = Shorthand::new(MacroTable::new(pairs));
        shorthand.set_learning(true);
        if let Some(path) = path {
            shorthand.keep_in(path);
        }
        ChatShorthand(Arc::new(shorthand))
    }

    /// Forgets which abbreviations stay as typed, in memory and in the file.
    pub fn forget(&self) -> io::Result<()> {
        self.0.forget()
    }

    /// Every abbreviation with its text and whether the user keeps it as typed, by key, as the
    /// file holds them now.
    pub fn list(&self) -> Vec<(String, String, bool)> {
        self.0.list()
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
