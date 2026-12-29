// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! The suggestion box: words the one being typed may grow into, and picking one.

use super::diacritics::{Diacritics, MarkedWord, in_capitals};
use super::offered::{english_words, is_built_in};
use super::{BambooEngine, CountedOver, PickReplaced, PickedFrom};

/// The most words the box can show; the front end shows as many of the first ones as is set.
pub const SUGGESTIONS: usize = 6;

/// The most phrases the box shows: all its rows but the first, which keeps the best single word.
const PHRASES: usize = 4;

/// The share of the table's weight a run's first word typed so far must hold as a whole word, not
/// the start of a longer one, for its spelling with marks to come first.
const WHOLE_FIRST: f64 = 0.2;

/// The shares a word within a run needs for its spelling with marks to come first, second and
/// third; below them it comes last. They are higher than `WHOLE_FIRST` as the words before it make
/// the longer words offered likelier to be right.
const WHOLE_WITHIN_RUN: [f64; 3] = [0.9, 0.7, 0.5];

impl BambooEngine {
    /// Turns the suggestion box's words on or off for this field. Needs Đoán dấu, typo fixing or learning.
    pub fn set_suggesting(&mut self, on: bool) {
        self.suggesting = on;
        self.suggested.clear();
        if let Some(words) = &mut self.bian_words {
            words.set_offering(on && self.bian_offers_words);
        }
        if let Some(d) = self.diacritics_mut() {
            d.set_suggesting(on);
        }
    }

    /// Lets the box offer phrases of up to `words` words beginning with the word being typed;
    /// under 2 offers none.
    pub fn set_phrase_words(&mut self, words: usize) {
        self.phrase_words = words;
        self.suggested.clear();
    }

    /// Lets the box offer English words where it would be empty.
    pub fn set_offering_english(&mut self, on: bool) {
        self.offers_english = on;
        self.suggested.clear();
    }

    /// Lets the box offer every word typed without marks its spellings with them, not only a run's
    /// first one, while no marks are added.
    pub fn set_offering_marks(&mut self, on: bool) {
        self.offers_marks = on;
        self.suggested.clear();
    }

    /// Up to `SUGGESTIONS` words the word being typed may grow into, best first; with nothing
    /// typed yet after a word and a space, the words likely to come next. Empty in a private field, with the box off, in a legacy charset, whose text a
    /// take-back cannot rebuild, or while the field shows other than the word composed, unless it
    /// shows the keys and English words are on. A run's
    /// first word typed without marks, which Đoán dấu leaves plain, also gets its spellings with marks,
    /// as every such word does with `set_offering_marks`.
    /// With English words on, a box left empty gets listed ones. A word kept as English over a
    /// syllable offers that syllable first, and a syllable shown over an English word that word.
    pub fn suggestions(&mut self) -> Vec<String> {
        if self.bian_open().is_some() {
            self.suggested = self.bian_suggestions();
            return self.suggested.clone();
        }
        // Read before the lists are made, so a forget in between makes them stale.
        let forgets = self.diacritics.as_ref().map_or(0, |d| d.forgets());
        let other = (self.syllable_kept_as_english()).or_else(|| self.english_under_syllable());
        let known = self.known_suggestions();
        if !known.is_empty() && other.is_none() {
            return known;
        }
        if known.is_empty() {
            self.suggested = self.listed_english_words();
        }
        if let Some(other) = other {
            self.suggested.retain(|w| *w != other);
            self.suggested.insert(0, other);
            self.suggested.truncate(SUGGESTIONS);
        }
        if !self.suggested.is_empty() {
            self.suggested_for = (self.word_in_full().0, forgets);
        }
        self.suggested.clone()
    }

    fn known_suggestions(&mut self) -> Vec<String> {
        self.suggested.clear();
        let (typed, keys) = self.word_in_full();
        if self.private_field || self.output_charset != "Unicode" {
            return Vec::new();
        }
        // A syllable only the dictionary rejects, slang it lacks, is offered for the user to choose:
        // whether the field shows its keys (`nhinhj`) or shows it until Space puts the keys back (`cụa`).
        let spelled = (self.diacritics.is_some() && self.suggesting)
            .then(|| self.rule_spelling())
            .flatten();
        if let Some(spelled) = spelled
            .as_ref()
            .filter(|_| self.preedit_text == self.raw_text())
        {
            self.suggested_for = (typed, self.diacritics.as_ref().map_or(0, |d| d.forgets()));
            self.suggested = vec![spelled.clone()];
            return self.suggested.clone();
        }
        if self.preedit_text != typed {
            if self.offers_english && self.preedit_text == self.raw_text() {
                self.suggested_for = (typed, self.diacritics.as_ref().map_or(0, |d| d.forgets()));
                self.suggested = self.words_from_keys();
            }
            return self.suggested.clone();
        }
        let keys = keys.to_lowercase();
        if let Some(d) = &self.diacritics {
            self.suggested_for = (typed.clone(), d.forgets());
            let style = self.guess_style();
            if typed.is_empty() {
                self.suggested = d.next_words(SUGGESTIONS, style);
                return self.suggested.clone();
            }
            let before = d.words_before(style);
            self.suggested = d.suggestions(&before, &typed, &keys, SUGGESTIONS, style);
            // Tab would pick a mark instead of expanding the user's own macro.
            if !self.types_macro() {
                let marked = d.marked_word(&before, &typed, self.offers_marks, style);
                add_marked(&mut self.suggested, marked);
                // One letter begins too many words for a phrase to be worth its row.
                if self.phrase_words >= 2 && typed.chars().count() >= 2 {
                    let most = self.phrase_words;
                    let phrases = d.phrases(&before, &typed, &keys, most, PHRASES, style);
                    add_phrases(&mut self.suggested, phrases);
                }
            }
        }
        if let Some(spelled) = spelled {
            self.suggested.retain(|w| *w != spelled);
            self.suggested.insert(0, spelled);
            self.suggested.truncate(SUGGESTIONS);
        }
        self.suggested.clone()
    }

    /// The syllable the keys compose where the field shows them as an English word: í for `is`.
    fn syllable_kept_as_english(&self) -> Option<String> {
        if !self.suggesting
            || self.diacritics.is_none()
            || self.private_field
            || self.output_charset != "Unicode"
            || self.preedit_text != self.raw_text()
            || self.types_macro()
            || !self.keys_spell_english_over_syllable()
            || !self.is_known_word(&self.preeditor)
        {
            return None;
        }
        let syllable = self.composed_text();
        (!syllable.is_empty() && syllable != self.preedit_text).then_some(syllable)
    }

    /// The English word the keys spell where the field shows the syllable they compose: `now` for nơ.
    fn english_under_syllable(&self) -> Option<String> {
        if !self.suggesting
            || self.diacritics.is_none()
            || self.private_field
            || self.output_charset != "Unicode"
            || self.preedit_text != self.composed_text()
            || self.types_macro()
            || !self.keys_spell_either()
        {
            return None;
        }
        let english = self.raw_text();
        (english != self.preedit_text).then_some(english)
    }

    /// The words that begin with the keys the field shows, which compose no word.
    fn words_from_keys(&self) -> Vec<String> {
        let shown = &self.preedit_text;
        let keys = shown.to_lowercase();
        let Some(d) = self.diacritics.as_ref().filter(|_| !self.types_macro()) else {
            return Vec::new();
        };
        let style = self.guess_style();
        let before = d.words_before(style);
        let mut words = d.suggestions(&before, shown, &keys, SUGGESTIONS, style);
        words.retain(|w| w.to_lowercase().starts_with(&keys));
        words
    }

    /// Common English words that begin with the keys typed, unless the field shows a whole
    /// Vietnamese word.
    fn listed_english_words(&self) -> Vec<String> {
        let (typed, raw) = (self.word_in_full().0, self.raw_text());
        let shown = &self.preedit_text;
        if !self.offers_english
            || !self.suggesting
            || self.diacritics.is_none()
            || self.private_field
            || self.output_charset != "Unicode"
            || (*shown != typed && *shown != raw)
            || is_built_in(&shown.to_lowercase())
            || self.types_macro()
        {
            return Vec::new();
        }
        let keys = raw.to_lowercase();
        let words = english_words(&keys);
        let cased = |word: &str| match raw.chars().next() {
            _ if in_capitals(&raw) => word.to_uppercase(),
            Some(c) if c.is_uppercase() => super::capitalize_first(word),
            _ => word.to_string(),
        };
        words.take(SUGGESTIONS).map(cased).collect()
    }

    /// Whether the word typed so far is a macro of the user's, which Space expands.
    fn types_macro(&self) -> bool {
        self.expands_macros() && self.macro_table.get(&self.macro_word()).is_some()
    }

    /// `pick` with the word written as `text`, which may differ from it only in case. BiAn only.
    pub fn pick_as(&mut self, i: usize, text: &str) -> bool {
        let same = (self.suggested.get(i)).is_some_and(|w| w.to_lowercase() == text.to_lowercase());
        if !same || self.bian_open().is_none() {
            return false;
        }
        self.suggested.clear();
        self.pick_bian(text)
    }

    /// Commits word `i` of the last `suggestions` and a space in place of the word being typed:
    /// never guessed, and learned with its run as a word typed with marks is. The front end pulls
    /// the commit as after a key. False when there is no such word.
    pub fn pick(&mut self, i: usize) -> bool {
        let Some(word) = self.suggested.get(i).cloned() else {
            return false;
        };
        if self.bian_open().is_some() {
            self.suggested.clear();
            return self.pick_bian(&word);
        }
        let (typed, _) = self.word_in_full();
        // A syllable the dictionary lacks shows its keys, and shows them again when taken back.
        let keys_shown = (self.preedit_text != typed).then(|| self.preedit_text.clone());
        self.suggested.clear();
        // A list shown for another word, before a forget, or before the field turned private.
        let (shown_for, forgets) = &self.suggested_for;
        let current = (self.diacritics.as_ref()).is_some_and(|d| d.forgets() == *forgets);
        if self.private_field || !current || *shown_for != typed {
            return false;
        }
        self.fix_undoable = false;
        self.earlier_fix_undoable = false;
        self.slip_offerable = false;
        self.revertable = false;
        self.choice_counted = None;
        self.forget_slip_undo();
        self.preeditor.reset();
        self.commits_macro = true;
        self.commits_abbreviation = true;
        self.commits_pick = true;
        let reopened = self.reopened_word.clone();
        let before = reopened.as_ref().and_then(|w| {
            let d = self.diacritics.as_ref()?;
            Some((w.clone(), self.reopened_since, d.typed_over_state(w)))
        });
        let from = PickedFrom {
            typed,
            keys_shown,
            word_before: self.word_before.clone(),
            inside_sentence: self.inside_sentence,
            erased_words: self.erased_words,
            may_start_sentence: self.may_start_sentence,
        };
        self.commit_preedit_and_reset(format!("{word} "));
        self.picked_from = Some(from);
        self.pick_replaced = before.and_then(|(word, since, before)| {
            let d = self.diacritics.as_ref()?;
            let (after, epoch) = (d.typed_over_state(&word), d.learning_epoch());
            Some(PickReplaced {
                since,
                counted: CountedOver {
                    word,
                    epoch,
                    before,
                    after,
                },
            })
        });
        // As after a key that ends a word: what the pick made Đoán dấu change before it can go back.
        self.revertable = !self.private_field;
        self.earlier_fix_undoable =
            self.revertable && (self.diacritics.as_ref()).is_some_and(|d| d.can_undo_earlier());
        self.slip_offerable = self.revertable;
        true
    }

    /// For a closing mark typed right after a pick, which takes the place of the space the pick
    /// added: the key goes to the engine as if typed after the word. False, doing nothing, on any
    /// later key or when Đoán dấu does not hold that space.
    pub fn close_pick(&mut self, key_val: u32) -> bool {
        if self.picked_from.is_none() || !self.preedit_text.is_empty() {
            return false;
        }
        if !self
            .diacritics_mut()
            .is_some_and(Diacritics::drop_space_after_last)
        {
            return false;
        }
        self.process_key_event(key_val, 0);
        true
    }

    /// For Backspace right after a pick: takes the picked word out of Đoán dấu's run and reopens
    /// what was typed before it. Returns what the field shows from the picked word to the cursor,
    /// for the front end to replace with the reopened word. None on any later key.
    pub fn take_back_pick(&mut self) -> Option<String> {
        let from = self.picked_from.take()?;
        let replaced = self.pick_replaced.take();
        let shown = self.diacritics_mut()?.take_back_pick()?;
        self.rebuild_preedit(&from.typed);
        if let Some(keys) = from.keys_shown {
            // Rebuilding `gôg` keeps the word gô, which the keys never showed.
            self.kept = None;
            self.retype_keys(&keys, false);
            self.preedit_text = keys;
            // Only the user's own keys may be read as English for what stands before them: a
            // rebuilt word has made-up ones.
            self.word_before = from.word_before;
            self.inside_sentence = from.inside_sentence;
            self.erased_words = from.erased_words;
            self.may_start_sentence = from.may_start_sentence;
        }
        // The word typed instead of the pick replaces the reopened word as the pick would have.
        if let Some(r) = replaced {
            let word = r.counted.word.clone();
            self.uncount(r.counted);
            // Begun before a forget, the word still counts nothing.
            self.reopened_since = r.since;
            self.reopened_word = Some(word);
        }
        Some(self.encode_text(&shown))
    }
}

/// Puts phrases right after the first word offered, where Tab picks the first of them.
fn add_phrases(words: &mut Vec<String>, phrases: Vec<String>) {
    let mut at = words.len().min(1);
    for phrase in phrases {
        // A phrase already offered, as a name may be, moves to its rank among the phrases.
        if let Some(i) = words.iter().position(|w| *w == phrase) {
            words.remove(i);
            at -= usize::from(i < at);
        }
        words.insert(at, phrase);
        at += 1;
    }
    words.truncate(SUGGESTIONS);
}

/// Adds a word's spellings with marks, best first, and the name the best one begins, to the longer
/// words offered.
fn add_marked(words: &mut Vec<String>, marked: MarkedWord) {
    let Some((best, others)) = marked.marks.split_first() else {
        return;
    };
    // Letters that more often begin a longer word leave the rows ; and Tab pick to that word.
    let row = if marked.starts_run {
        if marked.whole >= WHOLE_FIRST { 0 } else { 2 }
    } else {
        (WHOLE_WITHIN_RUN.iter())
            .position(|&share| marked.whole >= share)
            .unwrap_or(SUGGESTIONS - 1)
    };
    let at = row.min(words.len());
    words.insert(at, best.clone());
    if let Some(name) = marked.name {
        words.insert(at + 1, name);
    }
    words.extend(others.iter().cloned());
    words.truncate(SUGGESTIONS);
}
