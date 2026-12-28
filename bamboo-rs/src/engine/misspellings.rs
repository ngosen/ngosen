// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! Words commonly written with the tone hỏi for ngã or the other way round, and what they stand for.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, OnceLock};

use crate::text::without_tone_position;

use super::offered::is_built_in;
use super::{BambooEngine, LetterCase, WORD_ENDS, capitalize_first};
use super::{Diacritics, Dictionary, Learning};

const MISSPELLINGS: &str = include_str!("../../../data/misspellings.tsv");
const KEPT_MISSPELLINGS: &str = include_str!("../../../data/kept-misspellings.txt");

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
    let older = table().get(word).is_some_and(|(_, older)| *older);
    dictionary.contains(word) && !is_built_in(word) && !(older && is_copy_of_older(dictionary))
}

/// Whether `dictionary` is a user's copy of the spelling list of earlier versions.
fn is_copy_of_older(dictionary: &Dictionary) -> bool {
    let words = table().iter().filter(|(_, (_, older))| *older);
    let (listed, missing): (Vec<&str>, Vec<&str>) =
        (words.map(|(word, _)| *word)).partition(|word| dictionary.contains(word));
    listed.len() > missing.len()
}

/// Common misspellings (`phầm`) that stay as written: going back to the keys would make the user
/// type the word again.
static KEPT: LazyLock<Dictionary> =
    LazyLock::new(|| KEPT_MISSPELLINGS.lines().map(str::to_string).collect());

impl BambooEngine {
    /// Whether `syllable` is a misspelling to leave as written.
    pub(super) fn is_kept_misspelling(&self, syllable: &str) -> bool {
        KEPT.contains(syllable) && self.keeps_misspellings(syllable)
    }

    /// Whether `word`, in lowercase, is spelt right by no list and would go back to its keys.
    pub(super) fn is_only_misspelling(&self, word: &str) -> bool {
        self.auto_non_vn_restore
            && self.spell_check_with_dicts
            && KEPT.contains(word)
            && !self.dictionary.contains(word)
    }

    /// Whether `word` would show as `keys`, which typed it, were it not a misspelling to leave as
    /// written.
    pub(super) fn shown_only_as_misspelling(&self, word: &str, keys: &str) -> bool {
        let lower = word.to_lowercase();
        let listed = |words: &Arc<Learning>| words.has_own_word(&lower);
        self.is_only_misspelling(&lower)
            && word != keys
            && !self.my_words.as_ref().is_some_and(listed)
            && !keys.is_empty()
            && self.is_kept_misspelling(&lower)
            && !(self.dd_free_style && lower.contains('đ'))
    }

    pub(super) fn starts_kept_misspelling(&self, typed: &str) -> bool {
        KEPT.starts_word(typed) && self.keeps_misspellings(typed)
    }

    /// Whether the user's own words let `shown` be kept. A copy of the older list has every
    /// misspelling, so one it lacks was removed by the user.
    fn keeps_misspellings(&self, shown: &str) -> bool {
        !self.keys_win()
            && !self.user_taught(&self.raw_text().to_lowercase())
            && !(self.dictionary.removed).contains(&without_tone_position(shown))
            && !is_copy_of_older(&self.dictionary)
    }

    /// Whether the user added `keys` as a word, kept them as typed or had them corrected.
    fn user_taught(&self, keys: &str) -> bool {
        let corrected = |d: &Diacritics| d.correction(keys).is_some();
        self.is_own_word(keys)
            || self
                .my_words
                .as_ref()
                .is_some_and(|words| words.has_own_word(keys) || words.keeps_as_typed(keys))
            || self.corrects && self.learned().is_some_and(corrected)
            || self.shell_correction_text(keys).is_some()
    }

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
        let meant = match LetterCase::of(&word) {
            LetterCase::Small => meant.to_string(),
            // A capital inside a sentence begins a name, which may be spelt its own way.
            LetterCase::Capitalized if !self.inside_sentence => capitalize_first(meant),
            // One letter, as Ỡ, looks the same as a word all in capitals.
            LetterCase::Capitals if !self.inside_sentence && word.chars().count() == 1 => {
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

    /// Whether the word was fixed and Backspace gave it back, so it stays as shown.
    pub(super) fn keeps_misspelling(&self, shown: &str) -> bool {
        self.taken_back.as_deref() == Some(shown) && meant_by(&shown.to_lowercase()).is_some()
    }

    /// Notes whether `text`, now in the field, leaves the next word inside a sentence.
    pub(crate) fn note_sentence(&mut self, text: &str) {
        if let Some(inside) = leaves_sentence_open(text) {
            self.inside_sentence = inside;
            self.erased_words = false;
            self.may_start_sentence = !inside;
        }
    }

    /// Notes what the field shows before the word about to be typed, which the engine may not
    /// have typed. The report may lag behind, so it only keeps a word from being fixed, except
    /// after Backspace, when what lags is the longer text. An empty report tells nothing: some
    /// terminals never give another.
    pub(crate) fn note_text_before(&mut self, text: &str) {
        self.note_text_before_bian(text);
        let open = leaves_sentence_open(text) == Some(true);
        // A report from before the full stop was typed still shows the sentence open.
        if self.erased_words {
            self.may_start_sentence &= !open;
        }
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
