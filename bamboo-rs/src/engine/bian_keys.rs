// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! BiAn inside the engine: its keys skip everything that reads Telex keys.

use std::sync::{Arc, Mutex, Weak};

use timsen::{Completer, ToneStyle};

use super::bian::english_lists;
use super::bian::hints::{KeyHints, hints, hints_again};
use super::bian::typing::{Rules, ShorterWay, Typing};
use super::bian::word_keys::WordKeys;
use super::bian::{Spelling, with_case_of};
use super::diacritics::{Learning, fitting_words_after, next_words_after, shared_completer};
use super::letter_case::capitalize_first;
use super::offered::is_built_in;
use super::suggest::SUGGESTIONS;
use super::{BambooEngine, Dictionary, KEY_BACKSPACE, input_method_by_name, typed_char};
use crate::macro_table::MacroTable;

const SPACE: u32 = 0x20;

/// Tim Sen's table with what was learned, read here only to offer words and to weigh keys.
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

    fn after(
        &self,
        context: &[&str],
        keys: &str,
        style: ToneStyle,
        spelling: Spelling,
    ) -> Vec<String> {
        let Some(completer) = &self.completer else {
            return Vec::new();
        };
        let lower = keys.to_lowercase();
        let Some(onset) = lower.chars().next() else {
            return next_words_after(
                &self.dictionary,
                completer,
                context,
                SUGGESTIONS,
                style,
                0.0,
            );
        };
        let onset_words = self.onset_words(completer, onset, spelling);
        let words = fitting_words_after(
            &self.dictionary,
            completer,
            context,
            SUGGESTIONS,
            style,
            |word| onset_words.keys.saves(&lower, word),
            onset_words.by_use.iter().map(String::as_str),
        );
        let capital = keys.starts_with(char::is_uppercase);
        (words.into_iter())
            .map(|word| {
                if capital {
                    capitalize_first(&word)
                } else {
                    word
                }
            })
            .collect()
    }

    /// How likely each of `tried` is after `keys`, by the words it can go on to or end after
    /// `context`; all 0 before a first key. `keys` are lowercase, and so are `tried`.
    fn key_weights(
        &self,
        context: &[&str],
        keys: &str,
        tried: &[char],
        learned: bool,
        spelling: Spelling,
    ) -> Vec<f64> {
        let mut weights = vec![0.0; tried.len()];
        let Some(onset) = keys.chars().next() else {
            return weights;
        };
        let (table, learned, completer) = {
            let dictionary = self.dictionary.lock().unwrap_or_else(|e| e.into_inner());
            let table = Arc::clone(dictionary.table());
            let completer = shared_completer(&table);
            (table, learned.then(|| dictionary.snapshot()), completer)
        };
        let weigh =
            |word: &str| completer.exact_word_weight(&table, learned.as_deref(), context, word);
        let words = self.onset_words(&completer, onset, spelling);
        for word in &words.by_use {
            let next: Vec<char> = words.keys.next_keys(keys, word).collect();
            if !tried.iter().any(|key| next.contains(key)) {
                continue;
            }
            let word_weight = weigh(word);
            for (key, weight) in tried.iter().zip(&mut weights) {
                if next.contains(key) {
                    *weight += word_weight;
                }
            }
        }
        weights
    }

    /// Made when its key is first typed and shared by all fields: listing its codes takes a while.
    fn onset_words(
        &self,
        completer: &Completer,
        onset: char,
        spelling: Spelling,
    ) -> Arc<OnsetWords> {
        static SHARED: Mutex<Vec<Arc<OnsetWords>>> = Mutex::new(Vec::new());
        let table = {
            let dictionary = self.dictionary.lock().unwrap_or_else(|e| e.into_inner());
            Arc::clone(dictionary.table())
        };
        let mut shared = SHARED.lock().unwrap_or_else(|e| e.into_inner());
        let of_table = |words: &OnsetWords| Weak::as_ptr(&words.table) == Arc::as_ptr(&table);
        let found = (shared.iter())
            .find(|words| words.onset == onset && words.spelling == spelling && of_table(words));
        if let Some(found) = found {
            return Arc::clone(found);
        }
        // Those of a closed store or of the settings before are of no more use.
        shared.retain(|words| {
            words.table.strong_count() > 0 && (!of_table(words) || words.spelling == spelling)
        });
        let keys = WordKeys::of(onset, spelling);
        let mut by_use: Vec<(f64, &String)> = (keys.words())
            .map(|word| (completer.exact_word_weight(&table, None, &[], word), word))
            .filter(|(weight, _)| *weight > 0.0)
            .collect();
        by_use.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(b.1)));
        let made = Arc::new(OnsetWords {
            table: Arc::downgrade(&table),
            spelling,
            onset,
            by_use: by_use.into_iter().map(|(_, word)| word.clone()).collect(),
            keys,
        });
        shared.push(Arc::clone(&made));
        made
    }
}

/// What BiAn offered its last words for.
#[derive(Clone, Default)]
pub(super) struct SuggestedFor {
    before: Vec<String>,
    keys: String,
    forgets: u64,
    english: bool,
}

struct OnsetWords {
    table: Weak<timsen::Table>,
    spelling: Spelling,
    onset: char,
    keys: WordKeys,
    /// The most used first.
    by_use: Vec<String>,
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
            reads_english: true,
            engine: self,
        }
    }

    /// Whether the user added `keys` as a word of its own, which then wins over the Vietnamese they
    /// type.
    pub(super) fn bian_keeps_own_word(&self, keys: &str) -> bool {
        let added = |words: &Arc<Learning>| words.has_own_word_alone(keys);
        (self.is_own_word(keys) || self.my_words.as_ref().is_some_and(added)) && !is_built_in(keys)
    }

    /// Whether the word of `keys` was given back as typed before.
    pub(super) fn bian_gave_back(&self, keys: &str) -> bool {
        (self.bian_words.as_ref()).is_some_and(|words| words.learning.keeps_bian_keys(keys))
    }

    /// What to type next; None while Telex has the word, and in an English one opened again.
    pub fn bian_hints(&self) -> Option<KeyHints> {
        let bian = self.bian_open().filter(|bian| !bian.in_english())?;
        let spelling = self.bian_rules().spelling;
        Some(match bian.word_again() {
            Some(word) => hints_again(bian.keys_to_go_on(), word, spelling),
            None => hints(bian.keys(), spelling),
        })
    }

    /// A shorter way to type the word just ended, at the level set.
    pub fn bian_shorter_way(&self) -> Option<ShorterWay> {
        self.bian_open()?.shorter_way(self.bian_level)
    }

    /// The words the open keys may go on to, or with none the words likely to come next, best first.
    /// Where no Vietnamese word has a place, English ones.
    pub(super) fn bian_suggestions(&mut self) -> Vec<String> {
        let reads_field = !self.private_field && self.output_charset == "Unicode";
        if !reads_field {
            return Vec::new();
        }
        let style = self.guess_style();
        let place = self.bian_open().and_then(Typing::place);
        let (Some((before, keys)), Some(words)) = (place, &self.bian_words) else {
            return self.bian_english_suggestions();
        };
        let offered = words.after(&before, keys, style, self.bian_rules().spelling);
        self.bian_suggested_for = SuggestedFor {
            before: before.into_iter().map(str::to_owned).collect(),
            keys: keys.to_owned(),
            forgets: words.learning.forgets(),
            english: false,
        };
        offered
    }

    /// `Typing::rank_keys` for BiAn; None while another method reads the keys.
    pub(crate) fn rank_bian_keys(&self, tried: &[char], learned: bool) -> Option<Vec<f64>> {
        let bian = self.bian_open()?;
        let none = || vec![0.0; tried.len()];
        let (Some((before, keys)), Some(words)) = (bian.open_word(), &self.bian_words) else {
            return Some(none());
        };
        // Space leaves a word open again as it is, its tone included.
        let ends_as = (bian.keys().chars().last()).filter(|_| keys.len() < bian.keys().len());
        let space = ends_as.unwrap_or(' ');
        let tried: Vec<char> = (tried.iter())
            .map(|&key| if key == ' ' { space } else { key }.to_ascii_lowercase())
            .collect();
        let learned = learned && !self.private_field;
        let spelling = self.bian_rules().spelling;
        Some(words.key_weights(&before, &keys.to_lowercase(), &tried, learned, spelling))
    }

    /// Commits `word` of the last list; false where the list was for other words, or older than a
    /// forget.
    pub(super) fn pick_bian(&mut self, word: &str) -> bool {
        let list = std::mem::take(&mut self.bian_suggested_for);
        if list.english {
            return self.pick_bian_english(word, &list.keys);
        }
        let same = (self.bian_open().and_then(Typing::place))
            .is_some_and(|(before, keys)| keys == list.keys && before.iter().eq(&list.before));
        let learned =
            (self.bian_words.as_ref()).is_some_and(|w| w.learning.forgets() == list.forgets);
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

    /// English words for the open keys, where Vietnamese ones have no place.
    fn bian_english_suggestions(&mut self) -> Vec<String> {
        let offers = self.suggesting && self.bian_offers_words && self.bian_words.is_some();
        if !(self.offers_english && offers) {
            return Vec::new();
        }
        let Some(keys) = self.bian_open().and_then(Typing::english_place) else {
            return Vec::new();
        };
        let keys = keys.to_owned();
        // A client shows the words the tone keys end in the same place.
        if self
            .bian_hints()
            .is_some_and(|hints| !hints.ends.is_empty())
        {
            return Vec::new();
        }
        let lower = keys.to_lowercase();
        let offered = english_lists::offers(&lower)
            .take(SUGGESTIONS)
            .map(|word| with_case_of(word, &keys))
            .collect();
        self.bian_suggested_for = SuggestedFor {
            keys,
            english: true,
            ..SuggestedFor::default()
        };
        offered
    }

    fn pick_bian_english(&mut self, word: &str, keys: &str) -> bool {
        let bian = self.bian.as_mut().filter(|_| !self.private_field);
        let Some(bian) = bian.filter(|bian| bian.english_place() == Some(keys)) else {
            return false;
        };
        self.commit_text = bian.pick_english(word).commit;
        self.bian_change = None;
        self.show_bian();
        true
    }

    /// Learns the words left alone, for every method that shares the store.
    fn learn_bian(&mut self) {
        let Some(bian) = self.bian.as_mut() else {
            return;
        };
        let given_back = bian.take_given_back();
        let went_back = bian.take_went_back();
        let runs = bian.take_to_learn();
        let Some(words) = &self.bian_words else {
            return;
        };
        let learning = &words.learning;
        // Learning was off or forgot since these words, or their field is private.
        if self.private_field || !learning.allows(self.bian_epoch) {
            bian.drop_to_learn();
            self.bian_epoch = learning.epoch();
            return;
        }
        if let Some(keys) = went_back {
            learning.keep_bian_keys(&keys, false);
        }
        let rules = self.bian_rules();
        for keys in given_back.iter().filter(|keys| rules.can_remember(keys)) {
            learning.keep_bian_keys(keys, true);
        }
        if runs.is_empty() || !self.bian_learns_words || self.output_charset != "Unicode" {
            return;
        }
        let mut dictionary = words.dictionary.lock().unwrap_or_else(|e| e.into_inner());
        // Checked again under the lock a forget takes.
        if learning.allows(self.bian_epoch) {
            for run in &runs {
                let run: Vec<Option<&str>> = run.iter().map(Option::as_deref).collect();
                learning.teach(&mut dictionary, &run);
            }
        }
    }

    /// The field sent its text: its last word was left alone too.
    pub(super) fn bian_sent(&mut self) {
        if let Some(bian) = self.bian.as_mut() {
            bian.sent();
        }
        self.learn_bian();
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
        self.learn_bian();
        self.show_bian();
        step.used
    }

    pub(super) fn finish_bian(&mut self) {
        if let Some(mut bian) = self.bian.take() {
            // Learned with the next key or reset, or before that if the text is sent.
            self.commit_text = bian.finish(self.bian_rules());
            self.bian = Some(bian);
        }
        self.preedit_text.clear();
    }

    /// The word or phrase `reopen_committed` would open now, once Backspace took the Space after it.
    pub fn bian_last_ended(&self) -> Option<String> {
        let last = self.bian_open()?.last_ended()?;
        Some(self.encode_text(last))
    }

    /// As `bian_last_ended` where Backspace took letters off that word or the Space after a
    /// Vietnamese one: the front end opens it before the next letter, which may go on with its keys.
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
        self.learn_bian();
        if !telex {
            self.preedit_text.clear();
            self.commit_text.clear();
        }
        !telex
    }

    /// The keys of the last words a tap may give back, and the text the field shows for them, the
    /// likeliest first.
    pub fn bian_words(&self) -> Vec<(String, String)> {
        let Some(bian) = self.bian_open() else {
            return Vec::new();
        };
        let words = bian.last_words(self.bian_rules()).into_iter();
        words
            .map(|(keys, text)| (keys, self.encode_text(&text)))
            .collect()
    }

    /// Whether the word just ended is most likely Vietnamese, so that a tap is for the next one.
    pub fn bian_keeps_last_word(&self) -> bool {
        (self.bian_open()).is_some_and(|bian| bian.keeps_last_word(self.bian_rules()))
    }

    /// Letters typed next go on with `keys`, which the front end put in the field as typed.
    pub fn go_on_as_typed(&mut self, keys: &str) {
        if let Some(bian) = self.bian.as_mut().filter(|bian| !bian.telex) {
            bian.go_on_as_typed(keys);
        }
    }

    /// The front end changed the word of `keys`, which BiAn kept as typed, to Vietnamese.
    pub fn bian_went_back(&mut self, keys: &str) {
        if let Some(bian) = self.bian.as_mut().filter(|bian| !bian.telex) {
            bian.note_went_back(keys);
        }
    }

    /// Gives the last word back as typed, or keeps the next one so.
    pub fn tap_as_typed(&mut self) {
        let Some(mut bian) = self.bian.take() else {
            return;
        };
        if !bian.telex {
            bian.layout = self.bian_layout;
            let step = bian.tap_as_typed(self.bian_rules());
            self.commit_text = step.commit;
            self.bian_change = step.change;
        }
        self.bian = Some(bian);
        if self.bian_open().is_some() {
            self.show_bian();
        }
    }

    /// Whether the open word, or the next one, stays as typed.
    pub fn bian_as_typed(&self) -> bool {
        self.bian_open().is_some_and(Typing::as_typed)
    }

    /// The word the last key kept as English and the Vietnamese word or words its keys type, each
    /// with the Space or mark after it; None when there is none.
    pub fn bian_kept_english(&self) -> Option<(String, String)> {
        let (english, vietnamese) = self.bian_open()?.kept_english()?;
        Some((self.encode_text(english), self.encode_text(vietnamese)))
    }

    /// What the word just ended is in the other language, English or Vietnamese; None where the
    /// keys can be only one, or the next key came.
    pub fn bian_other_reading(&self) -> Option<String> {
        let reads_field = !self.private_field && self.output_charset == "Unicode";
        (self.bian_open().filter(|_| reads_field)?.other_reading()).map(str::to_owned)
    }

    /// Changes the word just ended to `bian_other_reading`; false when there is none.
    pub fn swap_bian_reading(&mut self) -> bool {
        if self.bian_other_reading().is_none() {
            return false;
        }
        let Some(step) = self.bian.as_mut().and_then(Typing::swap_reading) else {
            return false;
        };
        self.commit_text = step.commit;
        self.bian_change = step.change;
        self.show_bian();
        true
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
            // The words before go with the state that is replaced here.
            self.bian_sent();
            self.bian = Some(Typing::in_telex(true));
        }
    }

    /// What a tap keeps from being BiAn now: the word given back as typed, or empty for one in Telex.
    pub fn bian_tap(&self) -> Option<String> {
        let bian = self.bian.as_ref()?;
        if bian.telex {
            return Some(String::new());
        }
        bian.given_back_open()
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
