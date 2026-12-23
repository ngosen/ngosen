// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! Words commonly written with the tone hỏi for ngã or the other way round, and what they stand for.

use std::collections::HashMap;
use std::sync::OnceLock;

use bamboo_core::OutputOptions;

use crate::spelling::VietnameseSpelling;
use crate::text::{without_diacritics, without_marks, without_tone_position, without_tones};

use super::Dictionary;
use super::offered::is_built_in;
use super::teencode::{is_also_english, spends_every_key};
use super::{BambooEngine, MacroCase, WORD_ENDS, WordList, capitalize_first, determine_macro_case};

const MISSPELLINGS: &str = include_str!("../../../data/misspellings.tsv");

/// The words meant, by misspelling, each with whether an older spelling list had the misspelling.
fn table() -> &'static HashMap<&'static str, (&'static str, bool)> {
    static TABLE: OnceLock<HashMap<&str, (&str, bool)>> = OnceLock::new();
    TABLE.get_or_init(|| {
        (MISSPELLINGS.lines())
            .filter_map(|line| {
                let mut fields = line.split('\t');
                Some((fields.next()?, (fields.next()?, fields.next().is_some())))
            })
            .collect()
    })
}

/// The word meant by `word`, given in lower case.
fn meant_by(word: &str) -> Option<&'static str> {
    table().get(word).map(|(meant, _)| *meant)
}

/// Whether the user added the misspelling `word` to `dictionary`. Changing the list on Linux
/// copies it whole, and a copy of an older one has some of them that the user did not add.
fn added_to(dictionary: &Dictionary, word: &str) -> bool {
    let older = |word: &str| table().get(word).is_some_and(|(_, older)| *older);
    let copy_of_older = || {
        let words = table().keys().filter(|word| older(word));
        let (listed, missing): (Vec<&str>, Vec<&str>) = words.partition(|w| dictionary.contains(w));
        listed.len() > missing.len()
    };
    dictionary.contains(word) && !is_built_in(word) && !(older(word) && copy_of_older())
}

impl BambooEngine {
    /// The misspelt word the keys compose and the word meant, when the key ending it, None for
    /// Enter, may replace it.
    pub(super) fn fixed_misspelling(&self, end: Option<char>) -> Option<(String, String)> {
        // Backspace gives the word back by rebuilding it, which only Unicode allows.
        if !self.fix_misspellings
            || !self.drop_kept_tail
            || self.private_field
            || self.kept.is_some()
            || self.output_charset != "Unicode"
            || end.is_some_and(|key| !WORD_ENDS.contains(key))
            || self.starts_with_key_put_back()
        {
            return None;
        }
        let word = self.shown_as_composed();
        let lower = word.to_lowercase();
        let meant = meant_by(&lower)?;
        let meant = match determine_macro_case(&word) {
            MacroCase::AllSmall => meant.to_string(),
            // A capital inside a sentence begins a name, which may be spelt its own way.
            MacroCase::Capitalized if !self.inside_sentence => capitalize_first(meant),
            // One letter, as Ỡ, looks the same as a word all in capitals.
            MacroCase::AllCapital if !self.inside_sentence && word.chars().count() == 1 => {
                capitalize_first(meant)
            }
            _ => return None,
        };
        let keys = self.raw_text().to_lowercase();
        let left_alone = self.taken_back.as_deref() == Some(word.as_str())
            || self.keep_guard.contains(&lower)
            || self.own_words.iter().any(|own| same_word(own, &lower))
            || self.keep_guard.contains(&keys)
            || self.english_words.contains(&keys)
            || self
                .my_words
                .as_ref()
                .is_some_and(|words| words.has_own_word(&lower))
            || added_to(&self.dictionary, &lower);
        (!left_alone).then_some((word, meant))
    }

    /// Whether the keys were meant as Vietnamese though the spelling list lacks the word (`phầm`):
    /// it stays as written, so a misspelling need not be typed again.
    pub(super) fn is_misspelt_word(&self) -> bool {
        let raw = self.raw_text();
        let keys = raw.to_lowercase();
        let shown = (self.preeditor).get_processed_str(OutputOptions::LOWER_CASE);
        // A listed word the dictionary lacks is one the user removed.
        !is_built_in(&shown)
            && self.preeditor.is_vietnamese_word()
            && self.keys_mean_vietnamese(&raw, &shown, |words| words.contains(&keys))
    }

    /// The same while the word is typed: keys an English word starts with may still become it.
    pub(super) fn starts_misspelt_word(&self) -> bool {
        let raw = self.raw_text();
        let keys = raw.to_lowercase();
        let shown = (self.preeditor).get_processed_str(OutputOptions::LOWER_CASE);
        self.keys_mean_vietnamese(&raw, &shown, |words| words.starts_word(&keys))
    }

    /// Whether the keys mark the word as someone writing Vietnamese does, `kept_apart` telling
    /// whether a list of words to leave as typed claims them. English and foreign names rarely
    /// double a vowel in place and never end in the keys of huyền and nặng, but often have the
    /// same vowel twice (`Sapa`) or end in s, r or x.
    fn keys_mean_vietnamese(
        &self,
        raw: &str,
        shown: &str,
        kept_apart: impl Fn(&WordList) -> bool,
    ) -> bool {
        if self.private_field || !self.spell_check_with_dicts {
            return false;
        }
        let keys = raw.to_lowercase();
        // A word taken back from the field has marks no key typed: going back to its keys would
        // lose them.
        if has_marks_without_keys(&keys, shown) {
            return true;
        }
        if kept_apart(&self.english_words)
            || kept_apart(&self.keep_guard)
            || is_also_english(&keys)
            || self.is_own_macro(raw)
            || !spends_every_key(&keys, shown)
        {
            return false;
        }
        let mark_keys = self.preeditor.input_method().keys();
        if keys
            .chars()
            .any(|key| key.is_ascii_digit() && mark_keys.contains(&key))
        {
            return true;
        }
        if without_marks(shown) == shown {
            return without_tones(shown).1 == 1 && keys.ends_with(['f', 'j']);
        }
        let keys: Vec<char> = keys.chars().collect();
        keys.windows(2).any(|pair| {
            matches!(
                pair,
                ['a', 'a'] | ['e', 'e'] | ['o', 'o'] | ['d', 'd'] | ['a' | 'o' | 'u', 'w']
            )
        })
    }

    /// Whether the word was fixed and Backspace gave it back, so it stays as shown.
    pub(super) fn keeps_misspelling(&self, shown: &str) -> bool {
        self.taken_back.as_deref() == Some(shown) && meant_by(&shown.to_lowercase()).is_some()
    }

    /// Notes whether `text`, now in the field, leaves the next word inside a sentence.
    pub(crate) fn note_sentence(&mut self, text: &str) {
        if let Some(inside) = leaves_sentence_open(text) {
            self.inside_sentence = inside;
            self.erased_words = false;
        }
    }

    /// Notes what the field shows before the word about to be typed, which the engine may not
    /// have typed. The report may lag behind, so it only keeps a word from being fixed, except
    /// after Backspace, when what lags is the longer text. An empty report tells nothing: some
    /// terminals never give another.
    pub(crate) fn note_text_before(&mut self, text: &str) {
        let open = leaves_sentence_open(text) == Some(true);
        self.inside_sentence =
            open || self.inside_sentence && (!self.erased_words || text.is_empty());
    }
}

/// None when `text` holds only spaces, quotes and the like, which tell nothing.
fn leaves_sentence_open(text: &str) -> Option<bool> {
    let ends = |c: char| ".!?…:\n".contains(c);
    let last = text
        .chars()
        .rev()
        .find(|&c| c.is_alphanumeric() || ends(c))?;
    Some(!ends(last))
}

/// Whether the words differ at most in which vowel carries the tone.
fn same_word(a: &str, b: &str) -> bool {
    a == b || without_tone_position(a) == without_tone_position(b)
}

/// Whether `shown` has marks or tones though `keys` hold only its letters.
fn has_marks_without_keys(keys: &str, shown: &str) -> bool {
    !shown.is_empty() && !shown.is_ascii() && without_diacritics(keys) == without_diacritics(shown)
}
