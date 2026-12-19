// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! Short Telex: one key for a final that takes two, `g` for ng, `h` for nh and `k` for ch
//! (`khoog` for không, `saks` for sách). The tone key can also end the word (`cosnhaf` for có nhà).

use super::*;

/// Keys of common Vietnamese words that also spell a listed English word, which Vietnamese text
/// has far less often.
const ENDS_OVER_ENGLISH: [&str; 4] = ["cos", "nos", "sex", "tar"];

/// A Telex key that gives a word a tone; z only takes one off.
pub(super) fn is_tone_key(key: char) -> bool {
    matches!(key.to_ascii_lowercase(), 's' | 'f' | 'r' | 'x' | 'j')
}

/// A word typed with a short final, as the same word typed in full.
pub(super) struct ShortWord {
    pub(super) text: String,
    /// Whether it is a word by itself, not only the start of one (`tiêng` of tiếng).
    whole: bool,
    /// The place of the short final among the keys typed.
    at: usize,
    composed: Engine,
}

impl BambooEngine {
    /// The word the keys type when their final is read as a short one, or None when that reading
    /// is no word or the keys are the user's own.
    pub(super) fn short_word(&self) -> Option<ShortWord> {
        self.short_reading()
            .filter(|word| word.whole || self.starts_word_in_full(word))
    }

    /// Whether the word typed so far may grow into a dictionary word. Without a mark it may as
    /// well be English, as `sak` of `sake`, unless z took its tone off.
    fn starts_word_in_full(&self, word: &ShortWord) -> bool {
        let untoned = self.raw_text().ends_with(['z', 'Z']);
        (untoned || has_any_vietnamese_rune(&word.text))
            && word.composed.is_vietnamese_prefix()
            && (!self.spell_check_with_dicts
                || self.dictionary.starts_word(&word.text.to_lowercase()))
    }

    /// The keys with their short final typed in full, word or not.
    fn short_reading(&self) -> Option<ShortWord> {
        if !self.short_finals || self.kept.is_some() || self.retyping_kept {
            return None;
        }
        if self.preeditor.input_method().name != "Telex" {
            return None;
        }
        let raw = self.raw_text();
        let keys: Vec<char> = raw.chars().collect();
        let (at, first, second) = self.short_final(&keys)?;
        // Letters left by Backspace or read from the field stay as shown: `dogma` leaves `dog`.
        if at < self.settled_keys {
            return None;
        }
        // Keys composed in parts, as after a digit, can't be typed again.
        if self.get_processed_string(OutputOptions::RAW) != raw || self.keys_are_own(&raw) {
            return None;
        }
        let settled = self.settled_keys;
        let mut composed = self.typed_alone(keys[..settled].iter().copied());
        // A word read from the field has its plain letters for keys.
        if composed.get_processed_str(OutputOptions::NONE) != self.settled_word {
            composed.rebuild_from_text(&self.settled_word);
        }
        for key in &keys[settled..at] {
            composed.process_key(*key, Mode::Vietnamese);
        }
        let toned_before =
            without_tones(&composed.get_processed_str(OutputOptions::LOWER_CASE)).1 > 0;
        for key in [first, second].iter().chain(&keys[at + 1..]) {
            composed.process_key(*key, Mode::Vietnamese);
        }
        let text = composed.get_processed_str(OutputOptions::NONE);
        if composed.get_processed_str(OutputOptions::FULL_TEXT) != text {
            return None;
        }
        // A vowel doubled over the final, as in `logo` and `siege`, or a second tone, as in
        // `xargs`, is more likely English.
        let tones = self.preeditor.input_method().tone_keys();
        let english_like = (keys[at + 1..].iter()).any(|key| {
            let key = key.to_ascii_lowercase();
            "aeo".contains(key) || toned_before && tones.contains(&key)
        });
        let lower = raw.to_lowercase();
        if english_like && (self.english_words.contains(&lower) || self.keep_guard.contains(&lower))
        {
            return None;
        }
        let whole = self.is_known_word(&composed);
        Some(ShortWord {
            text,
            whole,
            at,
            composed,
        })
    }

    /// Where the keys have a short final, and the two keys it stands for. Only keys that mark a
    /// vowel or the d before it may follow it.
    fn short_final(&self, keys: &[char]) -> Option<(usize, char, char)> {
        let marks = self.preeditor.input_method().keys();
        let at = keys
            .iter()
            .rposition(|key| !in_key_list(marks, key.to_ascii_lowercase()))?;
        let (first, second) = match keys[at].to_ascii_lowercase() {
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
        let cased = |key: char| {
            if keys[at].is_ascii_uppercase() {
                key.to_ascii_uppercase()
            } else {
                key
            }
        };
        after_vowel.then(|| (at, cased(first), cased(second)))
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

    /// Whether `key` starts a new word because a tone key ended the one shown. The front end then
    /// types a Space before the key; any other key ends or edits the word as usual.
    pub fn tone_ends_word_before(&self, key_val: u32, state: u32) -> bool {
        Self::is_valid_state(state)
            && key_char(key_val).is_ascii_alphabetic()
            && self.ended_by_tone()
    }

    fn ended_by_tone(&self) -> bool {
        if !self.tone_ends_word || !self.tone_just_typed || self.private_field {
            return false;
        }
        if self.kept.is_some() || self.preeditor.input_method().name != "Telex" {
            return false;
        }
        // Not the preedit, which is in the output charset.
        let word = self.get_preedit_string().to_lowercase();
        let raw = self.raw_text();
        let keys = raw.to_lowercase();
        // A word of other keys, as English shown as typed, has no tone to end it.
        without_tones(&word).1 > 0
            && self.dictionary.contains(&word)
            && (!self.english_words.contains(&keys) || ENDS_OVER_ENGLISH.contains(&&*keys))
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
        self.spell_taps_out(word.at);
    }

    /// From here on the keys typed so far show as they do now, whatever final they may be read as.
    pub(super) fn settle_keys(&mut self) {
        self.settled_keys = self.raw_text().chars().count();
        self.settled_word = self.get_processed_string(OutputOptions::NONE);
    }

    /// Keeps one touch for each key once the final at `at` takes two.
    fn spell_taps_out(&mut self, at: usize) {
        if self.taps.len() <= at {
            return;
        }
        self.tap_keys = self.raw_text();
        // A key no finger touched has no other key it may have meant.
        let untouched = self.taps[at].as_ref().map(|_| Vec::new());
        self.taps.insert(at, untouched.clone());
        // The keys around k are not those around the h it stands for.
        if !matches!(self.tap_keys.chars().nth(at), Some('n' | 'N')) {
            self.taps[at + 1] = untouched;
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
        let word = self.short_reading().filter(|word| !word.whole)?;
        let typed = std::mem::replace(&mut self.preeditor, word.composed.clone());
        let ended = (self.retoned_word())
            .or_else(|| self.auto_marked_word())
            .or_else(|| self.late_tone_word());
        self.preeditor = typed;
        if ended.is_some() {
            self.type_in_full(word);
        }
        ended
    }
}
