// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! Short Telex: one key for a final that takes two, `g` for ng, `h` for nh and `k` for ch
//! (`khoog` for không, `saks` for sách).

use super::*;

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
        // A word taken back from the field has its plain letters for keys.
        let shown = self.get_processed_string(OutputOptions::NONE);
        let taken_back = shown != raw && without_diacritics(&shown) == raw;
        let mut composed = self.typed_alone([]);
        if taken_back {
            composed.rebuild_from_text(&shown.chars().take(at).collect::<String>());
        } else {
            composed = self.typed_alone(keys[..at].iter().copied());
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
        let lower = raw.to_lowercase();
        let kept = self.keep_guard.contains(&lower);
        // A vowel doubled over the final, as in `logo` and `siege`, is more likely English.
        let doubles_vowel =
            (keys[at + 1..].iter()).any(|key| "aeo".contains(key.to_ascii_lowercase()));
        // So is a listed name with a tone before the final, as `xargs`; `lah` is lanh.
        if doubles_vowel && (kept || self.english_words.contains(&lower)) || kept && toned_before {
            return None;
        }
        let whole = self.is_known_word(&composed);
        // Without a mark the start of a word may as well be English, as `sak` of `sake`, unless z
        // took its tone off.
        let untoned = raw.ends_with(['z', 'Z']);
        let starts = || {
            (untoned || has_any_vietnamese_rune(&text))
                && composed.is_vietnamese_prefix()
                && (!self.spell_check_with_dicts
                    || self.dictionary.starts_word(&text.to_lowercase()))
        };
        (whole || starts()).then_some(ShortWord {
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

    /// Goes on as if the word had been typed in full, so Backspace takes one letter of it.
    pub(super) fn spell_short_word_out(&mut self) {
        if let Some(word) = self.short_word()
            && word.text == self.get_preedit_string()
        {
            self.preeditor = word.composed;
            self.spell_taps_out(word.at);
        }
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

    /// Ends the word as if typed in full, for the rules about ending words to read. One that is
    /// no word by itself keeps its keys, which those rules may give back.
    pub(super) fn finish_short_word(&mut self) {
        if self.short_word().is_some_and(|word| word.whole) {
            self.spell_short_word_out();
        }
    }
}
