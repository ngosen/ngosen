// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! BiAn inside the engine: its keys skip everything that reads Telex keys.

use std::sync::{Arc, Mutex};

use timsen::{Completer, ToneStyle};

use super::bian::Spelling;
use super::bian::hints::{KeyHints, hints};
use super::bian::typing::{Rules, ShorterWay, Typing};
use super::diacritics::{Learning, next_words_after, shared_completer};
use super::offered::is_built_in;
use super::suggest::SUGGESTIONS;
use super::{BambooEngine, Dictionary, KEY_BACKSPACE, input_method_by_name, typed_char};
use crate::macro_table::MacroTable;

const SPACE: u32 = 0x20;

/// Tim Sen's table with what was learned, read here only to offer words.
#[derive(Clone)]
pub(super) struct BianWords {
    dictionary: Arc<Mutex<timsen::Dictionary>>,
    learning: Arc<Learning>,
    /// Some while words are offered. Made then, as the first one reads the whole table.
    completer: Option<Arc<Completer>>,
}

impl BianWords {
    pub(super) fn new(
        dictionary: Arc<Mutex<timsen::Dictionary>>,
        learning: Arc<Learning>,
        offers: bool,
    ) -> Self {
        let mut words = Self {
            dictionary,
            learning,
            completer: None,
        };
        words.set_offering(offers);
        words
    }

    pub(super) fn set_offering(&mut self, on: bool) {
        self.completer = on.then(|| {
            let dictionary = self.dictionary.lock().unwrap_or_else(|e| e.into_inner());
            shared_completer(dictionary.table())
        });
    }

    fn after(&self, context: &[&str], style: ToneStyle) -> Vec<String> {
        let Some(completer) = &self.completer else {
            return Vec::new();
        };
        next_words_after(
            &self.dictionary,
            completer,
            context,
            SUGGESTIONS,
            style,
            0.0,
        )
    }
}

impl BambooEngine {
    /// An engine for the BiAn typing method. Macros, abbreviations and guesses do not work
    /// with it yet.
    pub fn new_bian(dictionary: Arc<Dictionary>, macro_table: Arc<MacroTable>) -> Self {
        let telex = Self::new(input_method_by_name("Telex"), dictionary, macro_table);
        Self {
            bian: Some(Typing::default()),
            ..telex
        }
    }

    /// The BiAn word while BiAn reads the keys, not Telex for one word.
    pub(super) fn bian_open(&self) -> Option<&Typing> {
        self.bian.as_ref().filter(|bian| !bian.telex)
    }

    pub(crate) fn types_bian(&self) -> bool {
        self.bian.is_some()
    }

    fn bian_rules(&self) -> Rules<'_> {
        Rules {
            spelling: Spelling {
                tone_style: self.preeditor.config().tone_style(),
                y: self.bian_writes_y,
                level: self.bian_level,
                layout: self.bian_layout,
            },
            adds_missing_tone: self.bian_adds_missing_tone,
            engine: self,
        }
    }

    /// Whether the user added `keys` as a word of its own, which then wins over the Vietnamese they
    /// type.
    pub(super) fn bian_keeps_own_word(&self, keys: &str) -> bool {
        let added = |words: &Arc<Learning>| words.has_own_word_alone(keys);
        (self.is_own_word(keys) || self.my_words.as_ref().is_some_and(added)) && !is_built_in(keys)
    }

    /// What to type next; None while Telex has the word, and in an English one opened again.
    pub fn bian_hints(&self) -> Option<KeyHints> {
        let bian = self.bian_open().filter(|bian| !bian.in_english())?;
        Some(hints(bian.keys(), self.bian_rules().spelling))
    }

    /// A shorter way to type the word just ended, at the level set.
    pub fn bian_shorter_way(&self) -> Option<ShorterWay> {
        self.bian_open()?.shorter_way(self.bian_level)
    }

    /// The words likely to follow the one just ended, best first.
    pub(super) fn bian_suggestions(&mut self) -> Vec<String> {
        let reads_field = !self.private_field && self.output_charset == "Unicode";
        if !reads_field {
            return Vec::new();
        }
        let style = self.guess_style();
        let before = self.bian_open().and_then(Typing::words_before_next);
        let (Some(before), Some(words)) = (before, &self.bian_words) else {
            return Vec::new();
        };
        let offered = words.after(&before, style);
        let before = before.into_iter().map(str::to_owned).collect();
        self.bian_suggested_for = (before, words.learning.forgets());
        offered
    }

    /// Commits `word` of the last list; false where the list was for other words, or older than a
    /// forget.
    pub(super) fn pick_bian(&mut self, word: &str) -> bool {
        let (before, forgets) = std::mem::take(&mut self.bian_suggested_for);
        let same = (self.bian_open().and_then(Typing::words_before_next))
            .is_some_and(|now| now.iter().eq(&before));
        let learned = (self.bian_words.as_ref()).is_some_and(|w| w.learning.forgets() == forgets);
        if self.private_field || !same || !learned {
            return false;
        }
        let spelling = self.bian_rules().spelling;
        let Some(bian) = self.bian.as_mut() else {
            return false;
        };
        bian.layout = spelling.layout;
        self.commit_text = bian.pick(word, spelling).commit;
        self.bian_change = None;
        self.show_bian();
        true
    }

    fn show_bian(&mut self) {
        let shown = self.bian.as_ref().map(Typing::preedit);
        self.preedit_text = self.encode_text(&shown.unwrap_or_default());
    }

    pub(super) fn bian_key(&mut self, key_val: u32, state: u32) -> bool {
        let Some(mut bian) = self.bian.take() else {
            return false;
        };
        let c = match key_val {
            SPACE => Some(' '),
            _ => typed_char(key_val),
        };
        bian.layout = self.bian_layout;
        let step = bian.key(key_val, c, !Self::is_valid_state(state), self.bian_rules());
        self.bian = Some(bian);
        if key_val != KEY_BACKSPACE {
            self.commit_text = step.commit;
        }
        self.bian_change = step.change;
        self.show_bian();
        step.used
    }

    pub(super) fn finish_bian(&mut self) {
        if let Some(bian) = self.bian.as_mut() {
            self.commit_text = bian.preedit();
            bian.clear();
        }
        self.preedit_text.clear();
    }

    /// The word or phrase `reopen_committed` would open now, once Backspace took the Space after it.
    pub fn bian_last_ended(&self) -> Option<String> {
        let last = self.bian_open()?.last_ended()?;
        Some(self.encode_text(last))
    }

    /// As `bian_last_ended` where Backspace took letters off that word: the front end opens it before
    /// the next letter, which then goes on with its keys.
    pub fn bian_cut_word(&self) -> Option<String> {
        let word = self.bian_open()?.cut_word()?;
        Some(self.encode_text(word))
    }

    /// The end of the text the field got before the open word, empty when none is known.
    pub fn bian_tail(&self) -> String {
        let tail = self.bian_open().map(Typing::tail);
        self.encode_text(&tail.unwrap_or_default())
    }

    /// The end of the text before the cursor, for a word typed where BiAn typed none before it.
    pub(super) fn note_text_before_bian(&mut self, text: &str) {
        if let Some(mut bian) = self.bian.take() {
            if !bian.telex {
                bian.layout = self.bian_layout;
                bian.note_text_before(text, self.bian_rules());
            }
            self.bian = Some(bian);
        }
    }

    /// Opens the word ended last again. The front end calls this only after Backspace took the
    /// Space after that word, with the field ending in `text`.
    pub(super) fn reopen_bian(&mut self, text: &str) {
        self.commit_text.clear();
        self.bian_change = None;
        let last = self.bian_open().and_then(Typing::last_ended);
        let last = last.filter(|last| self.encode_text(last) == text);
        let last = last.map_or_else(|| text.to_owned(), str::to_owned);
        let layout = self.bian_layout;
        if let Some(bian) = self.bian.as_mut() {
            bian.layout = layout;
            bian.reopen(&last);
        }
        self.show_bian();
    }

    /// Returns whether BiAn had the word, leaving nothing of it for Telex to reset.
    pub(super) fn forget_bian(&mut self) -> bool {
        self.bian_change = None;
        let Some(bian) = self.bian.as_mut() else {
            return false;
        };
        let telex = bian.telex;
        bian.clear();
        if !telex {
            self.preedit_text.clear();
            self.commit_text.clear();
        }
        !telex
    }

    /// The keys of the words tone keys joined, the open one included, and the text the field shows
    /// for them; None when there are none.
    pub fn bian_words(&self) -> Option<(String, String)> {
        let (keys, text) = self.bian_open()?.joined()?;
        Some((keys, self.encode_text(&text)))
    }

    /// The word the last key kept as English and the Vietnamese word or words its keys type, each
    /// with the Space or mark after it; None when there is none.
    pub fn bian_kept_english(&self) -> Option<(String, String)> {
        let (english, vietnamese) = self.bian_open()?.kept_english()?;
        Some((self.encode_text(english), self.encode_text(vietnamese)))
    }

    pub(super) fn bian_change_not_shown(&mut self) {
        if let Some(bian) = &mut self.bian {
            bian.change_not_shown();
            self.show_bian();
        }
    }

    /// Types the next word in Telex, for names and loans BiAn has no code for. An open word or Space
    /// is committed first.
    pub fn type_telex_word(&mut self) {
        if self.bian_open().is_some() {
            self.finish_bian();
            self.bian = Some(Typing::in_telex(true));
        }
    }

    /// A key of the one word typed in Telex, after which BiAn reads the keys again.
    pub(super) fn telex_word_key(&mut self, key_val: u32, state: u32) -> Option<bool> {
        self.bian.take()?;
        let used = self.process_key_event(key_val, state);
        self.bian = Some(Typing::in_telex(self.commit_text.is_empty()));
        Some(used)
    }
}

#[cfg(test)]
mod tests;
