// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! Words commonly written with the tone hỏi for ngã or the other way round, and what they stand for.

use std::collections::HashMap;
use std::sync::OnceLock;

use super::Dictionary;
use super::offered::is_built_in;
use super::{BambooEngine, MacroCase, WORD_ENDS, capitalize_first, determine_macro_case};

const MISSPELLINGS: &str = include_str!("../../../data/misspellings.tsv");

/// More misspellings than this in a spelling list come with it: nobody adds so many by hand.
const MOST_ADDED_BY_HAND: usize = 30;

fn table() -> &'static HashMap<&'static str, &'static str> {
    static TABLE: OnceLock<HashMap<&str, &str>> = OnceLock::new();
    TABLE.get_or_init(|| {
        (MISSPELLINGS.lines())
            .filter_map(|line| line.split_once('\t'))
            .collect()
    })
}

/// The word meant by `word`, given in lower case.
fn meant_by(word: &str) -> Option<&'static str> {
    table().get(word).copied()
}

/// Whether the user added `word` to `dictionary`. Changing the list on Linux copies it whole, and
/// a copy of an older one lists many misspellings as right.
fn added_to(dictionary: &Dictionary, word: &str) -> bool {
    dictionary.contains(word)
        && !is_built_in(word)
        && (table().keys())
            .filter(|word| dictionary.contains(word))
            .count()
            <= MOST_ADDED_BY_HAND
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
            _ => return None,
        };
        let keys = self.raw_text().to_lowercase();
        let left_alone = self.taken_back.as_deref() == Some(word.as_str())
            || self.keep_guard.contains(&lower)
            || self.keep_guard.contains(&keys)
            || self.english_words.contains(&keys)
            || added_to(&self.dictionary, &lower);
        (!left_alone).then_some((word, meant))
    }

    /// Whether the word was fixed and Backspace gave it back, so it stays as shown.
    pub(super) fn keeps_misspelling(&self, shown: &str) -> bool {
        self.taken_back.as_deref() == Some(shown) && meant_by(&shown.to_lowercase()).is_some()
    }

    /// Notes whether `text`, now in the field, leaves the next word inside a sentence.
    pub(super) fn note_sentence(&mut self, text: &str) {
        if let Some(last) = text.trim_end_matches(' ').chars().last() {
            self.inside_sentence = !".!?…:\n".contains(last);
        }
    }
}
