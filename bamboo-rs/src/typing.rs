// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! The typing engine for programs that take the crate as Rust, such as a touch keyboard: the
//! rules the C interface applies, without handles or file descriptors.

use std::sync::Arc;

use bamboo_core::{Config, ToneStyle, W2uMode};

use crate::engine::{
    BambooEngine, Dictionary, INPUT_METHOD_NAMES, KEY_BACKSPACE, KEY_RETURN, LISTED_WORDS,
    WordList, input_method_by_name,
};
use crate::macro_table::MacroTable;

mod store;
pub use store::Store;

/// The names `Settings::input_method` takes, in the order the Linux addon lists them.
pub const INPUT_METHODS: [&str; 7] = INPUT_METHOD_NAMES;

/// The word lists engines share, built once and cheap to clone.
#[derive(Clone)]
pub struct Lists {
    dictionary: Arc<Dictionary>,
    english: Arc<WordList>,
    keep: Arc<WordList>,
}

impl Lists {
    /// `english` and `keep` hold one word per line, as `data/english-common.txt` and
    /// `data/keep-words.txt` do; empty text leaves that list out. The Vietnamese spelling list is
    /// built in.
    pub fn new(english: &str, keep: &str) -> Lists {
        Lists {
            dictionary: Arc::new(words_of(LISTED_WORDS).collect()),
            english: Arc::new(words_of(english).collect()),
            keep: Arc::new(words_of(keep).collect()),
        }
    }
}

/// Lines as the C interface reads a word file, so both build the same lists.
fn words_of(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .filter(|line| !line.is_empty())
        .map(str::to_lowercase)
}

/// What the user can choose. Everything else is as the Linux addon sets it by default.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// One of the names the Linux addon lists, such as "Telex" or "VNI". Any other name gives an
    /// input method without rules.
    pub input_method: String,
    /// Tone marks on the old place, as in "hoà", rather than "hòa".
    pub old_tone_place: bool,
    pub teencode: bool,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            input_method: "Telex".to_string(),
            old_tone_place: true,
            teencode: false,
        }
    }
}

/// A key the engine may take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// A typed character, Space and punctuation included.
    Char(char),
    Backspace,
    Enter,
}

impl Key {
    fn key_value(self) -> u32 {
        match self {
            // U+FF00..U+FFFF would read as function keys such as BackSpace; X11 sends them so.
            Key::Char(c @ '\u{ff00}'..='\u{ffff}') => 0x0100_0000 | c as u32,
            Key::Char(c) => c as u32,
            Key::Backspace => KEY_BACKSPACE,
            Key::Enter => KEY_RETURN,
        }
    }
}

/// The engine of one text field. Make a new one for each field: a field that turns private keeps
/// its engine private.
pub struct Typing {
    engine: BambooEngine,
    settings: Settings,
    lists: Lists,
    /// What was done to the engine since the word shown began, for a scratch engine to do again.
    /// Nothing before it changes what the keys type: macros and abbreviations are off, and a
    /// peek leaves Đoán dấu out.
    steps: Vec<Step>,
    /// The store set, and how many times it had forgotten then.
    store: Option<(Store, u64)>,
}

/// One thing done to the engine, to do again on a scratch engine.
#[derive(Clone, Debug)]
enum Step {
    /// A key, and whether Space could drop a kept tail then.
    Key(Key, bool),
    CommitWord,
    Rebuild(String),
    Reopen(String),
}

/// What a key would do, as `Typing::key`, `preedit` and `take_commit` would then tell.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Peek {
    pub took: bool,
    pub preedit: String,
    pub commit: String,
}

fn new_engine(settings: &Settings, lists: &Lists) -> BambooEngine {
    let mut engine = BambooEngine::new(
        input_method_by_name(&settings.input_method),
        Arc::clone(&lists.dictionary),
        Arc::new(MacroTable::new(std::iter::empty())),
    );
    engine.english_words = Arc::clone(&lists.english);
    engine.keep_guard = Arc::clone(&lists.keep);
    engine.teencode = settings.teencode;
    // Macros are on by default on Linux; with no table that only keeps digits in the word.
    engine.macro_enabled = true;
    engine.auto_capitalize_macro = true;
    engine.preeditor.set_config(config(settings));
    engine
}

fn apply(engine: &mut BambooEngine, step: &Step) -> bool {
    match step {
        Step::Key(key, drop) => {
            engine.drop_kept_tail = *drop;
            engine.process_key_event(key.key_value(), 0)
        }
        Step::CommitWord => {
            engine.commit_preedit();
            false
        }
        Step::Rebuild(word) => {
            engine.rebuild_from_text(word);
            false
        }
        Step::Reopen(word) => {
            engine.reopen_committed(word);
            false
        }
    }
}

impl Typing {
    pub fn new(settings: &Settings, lists: &Lists) -> Typing {
        Typing {
            engine: new_engine(settings, lists),
            settings: settings.clone(),
            lists: lists.clone(),
            steps: Vec::new(),
            store: None,
        }
    }

    fn step(&mut self, step: Step) -> bool {
        let took = apply(&mut self.engine, &step);
        self.steps.push(step);
        // A word finished or erased leaves nothing the next keys depend on.
        if self.engine.preedit_text.is_empty() {
            self.steps.clear();
        }
        took
    }

    /// Types `key`. False means the engine left the key to the caller, which then sends it to the
    /// field itself; either way, read `preedit` and `take_commit` afterwards.
    pub fn key(&mut self, key: Key) -> bool {
        let drop = self.engine.drop_kept_tail;
        self.step(Step::Key(key, drop))
    }

    /// What `key` would do, leaving this engine as it is: a scratch engine with the same settings
    /// does again what was done since the word shown began, then types `key`. Đoán dấu is left
    /// out, so with a store set the preedit and commit can differ where the words before keep a
    /// word's keys as typed (`test` after `viết`), and its changes come only from `take_change`.
    pub fn peek(&self, key: Key) -> Peek {
        let mut scratch = new_engine(&self.settings, &self.lists);
        if self.engine.private_field {
            scratch.set_private(true);
        }
        for step in &self.steps {
            apply(&mut scratch, step);
        }
        // A commit not taken yet stays until a key replaces or clears it.
        scratch.commit_text.clone_from(&self.engine.commit_text);
        scratch.drop_kept_tail = self.engine.drop_kept_tail;
        let took = scratch.process_key_event(key.key_value(), 0);
        Peek {
            took,
            preedit: scratch.preedit_text.clone(),
            commit: scratch.pull_commit(),
        }
    }

    /// Whether the input method composes words with `key`, as VNI does with digits and VIQR with
    /// marks, so a caller that sends some keys to the field itself knows to pass this one on.
    pub fn composes_with(&self, key: Key) -> bool {
        matches!(key, Key::Char(_)) && self.engine.composes_with(key.key_value())
    }

    /// The word being typed, as the field shows it before the cursor.
    pub fn preedit(&self) -> &str {
        &self.engine.preedit_text
    }

    /// The text the last key finished, which takes the place of the word shown; empty when none.
    pub fn take_commit(&mut self) -> String {
        self.engine.pull_commit()
    }

    /// The word as shown before the last key split it or dropped its tail; empty otherwise.
    pub fn take_dropped_word(&mut self) -> String {
        std::mem::take(&mut self.engine.dropped_word)
    }

    /// What Đoán dấu changed since the last call, as `(old, new)`: once the commit is in, the
    /// field ends with `old` and should end with `new`. Apply it before sending the key on.
    pub fn take_change(&mut self) -> Option<(String, String)> {
        self.engine.pull_field_change()
    }

    /// Finishes the word being typed; `take_commit` then gives its text.
    pub fn commit_word(&mut self) {
        self.step(Step::CommitWord);
    }

    /// Forgets the word being typed, as when the cursor moves away.
    pub fn reset(&mut self) {
        self.engine.reset();
        // Backspace can no longer bring it back once the cursor has left.
        self.engine.dropped_word.clear();
        self.steps.clear();
    }

    /// Makes `word`, found before the cursor, the word being typed. The preedit may then differ
    /// from `word`, as `cafe` from `café`, so compare before replacing the field's text.
    pub fn rebuild(&mut self, word: &str) {
        self.step(Step::Rebuild(word.to_string()));
    }

    /// Takes back the word the last commit ended with, without the Space or punctuation after it,
    /// to type on, as Backspace into a finished word does. The preedit may differ as in `rebuild`.
    pub fn reopen_committed(&mut self, word: &str) {
        self.step(Step::Reopen(word.to_string()));
    }

    /// A password or other private field: nothing typed here is remembered or guessed, and Space
    /// drops no keys. It cannot be undone.
    pub fn set_private(&mut self) {
        self.engine.set_private(true);
        self.engine.drop_kept_tail = false;
    }

    /// Lets Đoán dấu give marks to the words typed here, with `store`'s table and what it
    /// learned; None stops it. Only the last word typed changes, when Space, punctuation or Enter
    /// follows it, even after its Space; words before it never do, so a typo only the next word
    /// would show stays. Read `take_change` after each key.
    pub fn set_store(&mut self, store: Option<&Store>) {
        // Setting it again, as a settings refresh may, must keep the sentence being guessed.
        let same = match (store, &self.store) {
            (Some(new), Some((old, forgets))) => {
                Arc::ptr_eq(&new.0, &old.0) && new.0.learning.forgets() == *forgets
            }
            (None, None) => true,
            _ => false,
        };
        if same {
            return;
        }
        match store {
            Some(store) => {
                let (dictionary, learning) = (&store.0.dictionary, &store.0.learning);
                (self.engine).set_diacritics(Arc::clone(dictionary), Arc::clone(learning));
                self.engine.set_whole_run(false);
                self.engine.set_counting_plain_words(true);
            }
            None => self.engine.remove_diacritics(),
        }
        self.store = store.map(|s| (s.clone(), s.0.learning.forgets()));
    }

    /// Lets the next key, if it is Space, split a kept word or drop the keys typed after it. Allow
    /// it only where the word in the field can be replaced; a private field never allows it.
    pub fn set_drop_kept_tail(&mut self, on: bool) {
        self.engine.drop_kept_tail = on && !self.engine.private_field;
    }
}

/// The input method's rules as the Linux addon sets them by default.
fn config(settings: &Settings) -> Config {
    Config::builder()
        .free_tone_marking(true)
        // bamboo-core calls the old place Traditional.
        .tone_style(if settings.old_tone_place {
            ToneStyle::Traditional
        } else {
            ToneStyle::Modern
        })
        .auto_correct(false)
        .w2u_mode(W2uMode::NonStart)
        .build()
}

#[cfg(test)]
mod tests;
