// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! Short typing: one key for a final that takes two, `g` for ng, `h` for nh and `k` for ch
//! (`khoog` for không, `saks` for sách); and one for an onset that takes two, `z` for đ, `f` for ph,
//! `j` for gi and `q` for qu (`zuowcj` for được). The tone key can also end the word (`cosnhaf` for
//! có nhà).

use super::*;
use bamboo_core::BracketMode;

/// Keys of common Vietnamese words that also spell a listed English word, which Vietnamese text
/// has far less often.
const ENDS_OVER_ENGLISH: [&str; 4] = ["cos", "nos", "sex", "tar"];

fn cased(key: char, capital: bool) -> char {
    if capital {
        key.to_ascii_uppercase()
    } else {
        key
    }
}

/// A key typed for others.
#[derive(Clone, Copy)]
struct ShortKey {
    /// Its place among the keys typed.
    at: usize,
    full: (char, Option<char>),
}

/// A short word the last keys broke, for Backspace to go back to.
#[derive(Clone)]
pub(super) struct BrokenWord {
    shown: String,
    /// How many keys typed it.
    keys: usize,
    /// What was settled of it then.
    settled_keys: usize,
    settled_word: String,
}

/// A word typed with a short onset or final, as the same word typed in full.
pub(super) struct ShortWord {
    pub(super) text: String,
    /// Whether it is a word by itself, not only the start of one (`tiêng` of tiếng).
    whole: bool,
    /// In the order typed.
    short: Vec<ShortKey>,
    composed: Engine,
}

impl BambooEngine {
    /// The input methods with a short spelling.
    fn has_short_typing(&self) -> bool {
        matches!(self.preeditor.input_method().name, "Telex" | "VNI")
    }

    fn is_vni(&self) -> bool {
        self.preeditor.input_method().name == "VNI"
    }

    /// Whether the key gives a word a tone.
    pub(super) fn gives_tone(&self, key: char) -> bool {
        self.is_tone_key(key) && !self.takes_tone_off(key)
    }

    fn takes_tone_off(&self, key: char) -> bool {
        self.is_tone_key(key) && matches!(key, 'z' | 'Z' | '0')
    }

    fn is_tone_key(&self, key: char) -> bool {
        let tones = self.preeditor.input_method().tone_keys();
        tones.contains(&key.to_ascii_lowercase())
    }

    /// The word the keys type when their onset or final is read as a short one, or None when that
    /// reading is no word or the keys are the user's own.
    pub(super) fn short_word(&self) -> Option<ShortWord> {
        (self.short_readings().into_iter())
            .find(|word| word.whole || self.starts_word_in_full(word))
    }

    /// Whether the word typed so far may grow into a dictionary word. Without a mark it may as
    /// well be English, as `sak` of `sake`, unless its last key took a tone off.
    fn starts_word_in_full(&self, word: &ShortWord) -> bool {
        let untoned = self.raw_text().ends_with(|key| self.takes_tone_off(key));
        (untoned || has_any_vietnamese_rune(&word.text))
            && word.composed.is_vietnamese_prefix()
            && (!self.spell_check_with_dicts
                || self.dictionary.starts_word(&word.text.to_lowercase()))
    }

    /// The keys with a short onset and final typed in full, word or not. Both come first: without
    /// the final, `zawks` is đắk.
    fn short_readings(&self) -> Vec<ShortWord> {
        if !self.short_finals && !self.short_onsets || self.kept.is_some() || self.retyping_kept {
            return Vec::new();
        }
        if !self.has_short_typing() {
            return Vec::new();
        }
        let raw = self.raw_text();
        let keys: Vec<char> = raw.chars().collect();
        let onset = self.short_onset(&keys);
        // Letters left by Backspace or read from the field stay as shown: `dogma` leaves `dog`.
        let last = (self.short_final(&keys)).filter(|key| key.at >= self.settled_keys);
        if onset.is_none() && last.is_none() {
            return Vec::new();
        }
        // Keys composed in parts, as after a digit, can't be typed again. A bracket after an onset
        // no word has (`f][`) starts a part only until that onset is read as ph.
        let marks = self.preeditor.input_method().keys();
        let letters = |c: char| c.is_ascii_alphabetic() || "[]{}".contains(c) || marks.contains(&c);
        let in_parts = self.get_processed_string(OutputOptions::RAW) != raw
            && !(onset.is_some() && raw.chars().all(letters));
        if in_parts || self.keys_are_own(&raw) {
            return Vec::new();
        }
        let both = (onset.is_some() && last.is_some()).then_some([onset, last]);
        (both.into_iter().chain([[onset, None], [None, last]]))
            .map(|short| short.into_iter().flatten().collect::<Vec<_>>())
            .filter(|short| !short.is_empty())
            .filter_map(|short| self.read_in_full(&keys, short))
            .collect()
    }

    fn read_in_full(&self, keys: &[char], short: Vec<ShortKey>) -> Option<ShortWord> {
        let starts_short = short.first().is_some_and(|key| key.at == 0);
        let settled = if starts_short { 0 } else { self.settled_keys };
        let mut composed = self.typed_alone(keys[..settled].iter().copied());
        // A word read from the field has its plain letters for keys.
        if settled > 0 && composed.get_processed_str(OutputOptions::NONE) != self.settled_word {
            composed.rebuild_from_text(&self.settled_word);
        }
        let last = short.last().filter(|key| key.at > 0).map(|key| key.at);
        let mut toned_before = false;
        for (at, key) in keys.iter().enumerate().skip(settled) {
            if last == Some(at) {
                let word = composed.get_processed_str(OutputOptions::LOWER_CASE);
                toned_before = without_tones(&word).1 > 0;
            }
            match short.iter().find(|short| short.at == at) {
                Some(short) => {
                    for key in std::iter::once(short.full.0).chain(short.full.1) {
                        composed.process_key(key, Mode::Vietnamese);
                    }
                }
                None => composed.process_key(*key, Mode::Vietnamese),
            }
        }
        let text = composed.get_processed_str(OutputOptions::NONE);
        if composed.get_processed_str(OutputOptions::FULL_TEXT) != text {
            return None;
        }
        // A vowel doubled over the final, as in `logo` and `siege`, or a second tone, as in
        // `xargs`, is more likely English.
        let tones = self.preeditor.input_method().tone_keys();
        let english_like = last.is_some_and(|at| {
            (keys[at + 1..].iter()).any(|key| {
                let key = key.to_ascii_lowercase();
                "aeo".contains(key) || toned_before && tones.contains(&key)
            })
        });
        let lower = keys.iter().collect::<String>().to_lowercase();
        if english_like && (self.english_words.contains(&lower) || self.keep_guard.contains(&lower))
        {
            return None;
        }
        let whole = self.is_known_word(&composed) && !self.leaves_digit(&text);
        Some(ShortWord {
            text,
            whole,
            short,
            composed,
        })
    }

    /// Whether a digit marks nothing in the word read in full, as in `fat2`. One after a word with
    /// marks is a number.
    fn leaves_digit(&self, text: &str) -> bool {
        text.find(|c: char| c.is_ascii_digit()).is_some_and(|at| {
            let word = text[..at].to_lowercase();
            !has_any_vietnamese_rune(&word) || !self.dictionary.contains(&word)
        })
    }

    /// The key that starts the word for two, once a vowel follows: before that it may be a letter
    /// alone, or start a name of its own as `js` does.
    fn short_onset(&self, keys: &[char]) -> Option<ShortKey> {
        if !self.short_onsets || !self.has_short_typing() || !self.goes_on_from_keys(keys) {
            return None;
        }
        let (first, rest) = keys.split_first()?;
        let next = rest.first()?;
        // Brackets are among the keys only while they type ơ and ư.
        let is_vowel = |key: char| "aeiouyw[]{}".contains(key.to_ascii_lowercase());
        let full = match (first.to_ascii_lowercase(), next.to_ascii_lowercase()) {
            (_, next) if !is_vowel(next) => return None,
            ('z', _) if self.is_vni() => ('d', Some('9')),
            ('z', _) => ('d', Some('d')),
            ('f', _) => ('p', Some('h')),
            // The i of gì and giêng stands for both; giả is `jar`, so `jira` is no word.
            ('j', 'i')
                if (rest.iter().skip(1).find(|key| is_vowel(**key)))
                    .is_some_and(|key| !key.eq_ignore_ascii_case(&'e')) =>
            {
                return None;
            }
            ('j', 'i') => ('g', None),
            ('j', _) => ('g', Some('i')),
            ('q', next) if next != 'u' => ('q', Some('u')),
            _ => return None,
        };
        let capital = first.is_ascii_uppercase();
        let all_caps = capital && (next.is_ascii_uppercase() || "{}".contains(*next));
        Some(ShortKey {
            at: 0,
            full: (
                cased(full.0, capital),
                full.1.map(|key| cased(key, all_caps)),
            ),
        })
    }

    pub(super) fn is_short_onset(&self, keys: &str) -> bool {
        self.short_onset(&keys.chars().collect::<Vec<_>>())
            .is_some()
    }

    /// Whether more was typed after Backspace left the word, if it did, and keys alone gave that
    /// word: one read from the field may have marks they lack.
    fn goes_on_from_keys(&self, keys: &[char]) -> bool {
        let settled = self.settled_keys;
        settled == 0
            || keys.len() > settled
                && (self.typed_alone(keys[..settled].iter().copied()))
                    .get_processed_str(OutputOptions::NONE)
                    == self.settled_word
    }

    /// The key that ends the word for two. Only keys that mark a vowel or the d before it may
    /// follow it.
    fn short_final(&self, keys: &[char]) -> Option<ShortKey> {
        if !self.short_finals {
            return None;
        }
        let marks = self.preeditor.input_method().keys();
        let at = keys
            .iter()
            .rposition(|key| !in_key_list(marks, key.to_ascii_lowercase()))?;
        let full = match keys[at].to_ascii_lowercase() {
            'g' => ('n', 'g'),
            'h' => ('n', 'h'),
            'k' => ('c', 'h'),
            _ => return None,
        };
        let before = self
            .typed_alone(keys[..at].iter().copied())
            .get_processed_str(OutputOptions::NONE);
        let after_vowel = before
            .chars()
            .last()
            .is_some_and(|c| has_any_vietnamese_vowel(&c.to_lowercase().to_string()));
        let capital = keys[at].is_ascii_uppercase();
        after_vowel.then(|| ShortKey {
            at,
            full: (cased(full.0, capital), Some(cased(full.1, capital))),
        })
    }

    /// Whether the user gave these keys a meaning: a macro, a chat abbreviation, or a word added
    /// to the dictionary.
    fn keys_are_own(&self, raw: &str) -> bool {
        let lower = raw.to_lowercase();
        self.is_own_macro(raw)
            || self.abbreviation_text(raw).is_some()
            || self.kept_spelling(raw)
            || self.dictionary.contains(&lower) && !offered::is_built_in(&lower)
    }

    fn ends_short(&self, keys: &str) -> bool {
        self.has_short_typing() && (self.short_final(&keys.chars().collect::<Vec<_>>())).is_some()
    }

    /// Whether the keys mean something else although a short final made `old_text` of `old_keys`,
    /// all but the last: the macro `bah1a` goes on past bánh, and `ca1kg` ends in a unit. The k of
    /// Lắk is no short final, nor is a letter settled before.
    pub(super) fn goes_on_past_short_final(&self, old_text: &str, old_keys: &str) -> bool {
        if !self.ends_short(old_keys) {
            return false;
        }
        let raw = self.raw_text();
        let before_g = old_keys.ends_with(['k', 'K'])
            && raw.ends_with(['g', 'G'])
            && old_keys.chars().count() > self.settled_keys;
        let in_full = self.typed_alone(old_keys.chars());
        self.keys_are_own(&raw)
            || before_g && in_full.get_processed_str(OutputOptions::NONE) != old_text
    }

    /// Whether the keys are the user's own although a short final made the word kept.
    pub(super) fn are_own_past_kept_short_final(&self) -> bool {
        let Some(kept) = &self.kept else {
            return false;
        };
        let raw = self.raw_text();
        let keys: String = raw.chars().take(kept.keys).collect();
        self.ends_short(&keys) && self.keys_are_own(&raw)
    }

    /// Before Backspace leaves keys that are no longer the user's own, nor go on from some that are,
    /// keeps the word they went past again.
    pub(super) fn keep_word_before_own_keys(&mut self) {
        let Some(kept) = &self.kept_before_own else {
            return;
        };
        let raw = self.raw_text();
        let ends: Vec<usize> = raw.char_indices().map(|(at, _)| at).collect();
        if self.keys_are_own(&raw)
            && !(ends.iter().skip(kept.keys + 1)).any(|&end| self.keys_are_own(&raw[..end]))
        {
            self.kept = self.kept_before_own.take();
        }
    }

    /// Remembers the short word shown when the key just typed leaves only the keys to show. One
    /// whose vowels have no mark, as `za` of `zalo`, or whose keys go on as an English word may
    /// never have been meant.
    pub(super) fn note_broken_short_word(&mut self, old_text: &str, old_keys: &str) {
        let on = (self.short_finals || self.short_onsets) && self.has_short_typing();
        if !on || self.kept.is_some() || !self.shown_as_typed() {
            return;
        }
        let keys = self.raw_text().to_lowercase();
        if old_text == old_keys {
            if self.english_words.starts_word(&keys) {
                self.broken_short_word = None;
            }
            return;
        }
        let marked = has_any_vietnamese_rune(&old_text.replace(['đ', 'Đ'], "d"));
        let meant = marked
            && old_text.chars().all(char::is_alphabetic)
            && !self.english_words.contains(&keys);
        self.broken_short_word = meant.then(|| BrokenWord {
            shown: old_text.to_string(),
            keys: old_keys.chars().count(),
            settled_keys: self.settled_keys,
            settled_word: self.settled_word.clone(),
        });
    }

    /// Backspace over the key that broke a short word goes back to before that key, the keys left
    /// still open to what they may go on as. Returns whether it did.
    pub(super) fn bring_back_short_word(&mut self) -> bool {
        let Some(broken) = self.broken_short_word.take() else {
            return false;
        };
        // Only while the keys show does the front end rewrite the word instead of deleting a letter.
        if self.kept.is_some() || !self.shown_as_typed() {
            return false;
        }
        let mut keys = self.raw_text();
        keys.pop();
        let left = keys.chars().count();
        if left != broken.keys {
            if left > broken.keys {
                self.broken_short_word = Some(broken);
            }
            return false;
        }
        let before = self.typed_alone(keys.chars());
        let typed = std::mem::replace(&mut self.preeditor, before);
        let settled = (self.settled_keys, std::mem::take(&mut self.settled_word));
        (self.settled_keys, self.settled_word) = (broken.settled_keys, broken.settled_word);
        if (self.short_word()).is_none_or(|word| word.text != broken.shown) {
            self.preeditor = typed;
            (self.settled_keys, self.settled_word) = settled;
            return false;
        }
        self.keep_marks_until_next_key = false;
        self.keep_keys_until_next_key = false;
        self.update_preedit(&broken.shown);
        true
    }

    /// Whether `key` starts a new word because a tone key ended the one shown. The front end then
    /// types a Space before the key; any other key ends or edits the word as usual.
    pub fn tone_ends_word_before(&self, key_val: u32, state: u32) -> bool {
        let key = key_char(key_val);
        let types_vowel =
            "[]{}".contains(key) && self.preeditor.config().bracket_mode == BracketMode::Everywhere;
        Self::is_valid_state(state)
            && (key.is_ascii_alphabetic() || types_vowel)
            && self.ended_by_tone()
    }

    fn ended_by_tone(&self) -> bool {
        if !self.tone_ends_word || !self.tone_just_typed || self.private_field {
            return false;
        }
        if self.kept.is_some() || !self.has_short_typing() {
            return false;
        }
        // Not the preedit, which is in the output charset.
        let word = self.get_preedit_string().to_lowercase();
        let raw = self.raw_text();
        let keys = raw.to_lowercase();
        // With a short onset the English words that spell a Vietnamese one are rare enough to lose.
        let over_english = ENDS_OVER_ENGLISH.contains(&&*keys)
            || (self.short_word()).is_some_and(|word| word.short[0].at == 0);
        // A word of other keys, as English shown as typed, has no tone to end it.
        without_tones(&word).1 > 0
            && self.dictionary.contains(&word)
            && (!self.english_words.contains(&keys) || over_english)
            && !self.keys_are_own(&raw)
    }

    /// Goes on as if the word had been typed in full, so Backspace takes one letter of it.
    pub(super) fn spell_short_word_out(&mut self) {
        if let Some(word) = self.short_word()
            && word.text == self.get_preedit_string()
        {
            self.type_in_full(word);
        }
    }

    fn type_in_full(&mut self, word: ShortWord) {
        self.preeditor = word.composed;
        self.spell_taps_out(&word.short);
    }

    /// From here on the keys typed so far show as they do now, whatever final they may be read as.
    pub(super) fn settle_keys(&mut self) {
        self.settled_keys = self.raw_text().chars().count();
        self.settled_word = self.get_processed_string(OutputOptions::NONE);
    }

    /// Keeps one touch for each key once the short ones are typed in full.
    fn spell_taps_out(&mut self, short: &[ShortKey]) {
        if short.last().is_none_or(|key| self.taps.len() <= key.at) {
            return;
        }
        self.tap_keys = self.raw_text();
        let mut added = 0;
        for key in short {
            let at = key.at + added;
            // A key no finger touched has no other key it may have meant.
            let untouched = self.taps[at].as_ref().map(|_| Vec::new());
            match (key.full.0.to_ascii_lowercase(), key.full.1) {
                // Only a key that also stands for itself keeps the keys around it.
                ('q', Some(_)) => self.taps.insert(at + 1, untouched),
                ('n', Some(_)) => self.taps.insert(at, untouched),
                (_, second) => {
                    self.taps[at] = untouched.clone();
                    if second.is_some() {
                        self.taps.insert(at, untouched);
                    }
                }
            }
            added += usize::from(key.full.1.is_some());
        }
    }

    /// The word as composed and its keys, a short final typed in full.
    pub(super) fn word_in_full(&self) -> (String, String) {
        match self.short_word() {
            Some(word) => (
                word.text,
                word.composed.get_processed_str(OutputOptions::RAW),
            ),
            None => (
                self.get_processed_string(OutputOptions::FULL_TEXT),
                self.raw_text(),
            ),
        }
    }

    /// Ends the word as if typed in full, for the rules about ending words to read. The start of a
    /// word keeps its keys, which those rules may give back.
    pub(super) fn finish_short_word(&mut self) {
        if (self.short_word())
            .is_some_and(|word| word.whole || !has_any_vietnamese_rune(&word.text))
        {
            self.spell_short_word_out();
        }
    }

    /// The word a rule about ending words makes of the keys in full, as `tiegs` ends as tiếng.
    pub(super) fn end_short_word_by_rule(&mut self) -> Option<String> {
        if self.is_known_word(&self.preeditor) {
            return None;
        }
        for word in self.short_readings().into_iter().filter(|word| !word.whole) {
            let typed = std::mem::replace(&mut self.preeditor, word.composed.clone());
            let ended = (self.retoned_word())
                .or_else(|| self.auto_marked_word())
                .or_else(|| self.late_tone_word());
            self.preeditor = typed;
            if ended.is_some() {
                self.type_in_full(word);
                return ended;
            }
        }
        None
    }
}
