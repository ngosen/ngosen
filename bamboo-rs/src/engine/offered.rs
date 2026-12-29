// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! Which words the suggestion box offers: timsen's table counts typos as well as words.

use std::collections::HashSet;
use std::sync::LazyLock;

use timsen::{Completer, Table};

use crate::syllable::is_syllable;
use crate::text::without_tone_position;

pub(crate) const LISTED: &str = include_str!("../../../data/dictionaries/vietnamese.cm.dict");
/// Right words the list lacks.
const KEEP: &str = include_str!("suggest-keep.txt");
/// English words the table lacks, the most used first.
const ENGLISH: &str = include_str!("english-suggestions.txt");
/// Fewer keys begin too many English words for the first ones to be the word meant.
const ENGLISH_KEYS: usize = 3;
/// Listed forms that are no words.
const JUNK: &str = include_str!("suggest-junk.txt");

/// Two spellings of one word, so one row is enough. Picked by hand: a rule that takes y for i would
/// also join `ty` and `ti`.
const SPELLINGS: [(&str, &str); 19] = [
    ("ký", "kí"),
    ("kỳ", "kì"),
    ("kỵ", "kị"),
    ("kỷ", "kỉ"),
    ("kỹ", "kĩ"),
    ("lý", "lí"),
    ("mỳ", "mì"),
    ("mỵ", "mị"),
    ("mỹ", "mĩ"),
    ("quy", "qui"),
    ("quý", "quí"),
    ("quỳ", "quì"),
    ("quỵ", "quị"),
    ("quỵt", "quịt"),
    ("quýt", "quít"),
    ("quỷ", "quỉ"),
    ("quỹ", "quĩ"),
    ("sỹ", "sĩ"),
    ("tỷ", "tỉ"),
];

/// Whether `a` and `b` are two spellings of one word, of which the box offers one.
pub(super) fn are_twins(a: &str, b: &str) -> bool {
    let pair = |(y, i): &(&str, &str)| (*y, *i) == (a, b) || (*y, *i) == (b, a);
    SPELLINGS.iter().any(pair)
}

/// A finished word typed hides longer words this many times rarer: the least that hid no word
/// meant on forum and chat text, and still hides `nhâng` after `nhân`.
const RARE_FLOOR: f64 = 1000.0;

static WORDS: LazyLock<HashSet<&str>> =
    LazyLock::new(|| LISTED.lines().chain(KEEP.lines()).collect());
static BUILT_IN: LazyLock<HashSet<String>> =
    LazyLock::new(|| LISTED.lines().map(without_tone_position).collect());
static JUNK_WORDS: LazyLock<HashSet<&str>> = LazyLock::new(|| JUNK.lines().collect());

/// Whether the dictionary has `word`, lowercase, before any edit of the user's.
pub(super) fn is_built_in(word: &str) -> bool {
    BUILT_IN.contains(&without_tone_position(word))
}

/// Listed English words that begin with `keys`, lowercase, and go on, the most used first.
pub(super) fn english_words(keys: &str) -> impl Iterator<Item = &'static str> {
    let enough = keys.len() >= ENGLISH_KEYS;
    (ENGLISH.lines()).filter(move |w| enough && w.len() > keys.len() && w.starts_with(keys))
}

/// `word` in the new tone placement and in the old one: either may be the listed spelling.
fn is_listed(new: &str, old: &str) -> bool {
    let has = |words: &HashSet<&str>| words.contains(new) || words.contains(old);
    has(&WORDS) && !has(&JUNK_WORDS)
}

/// `is_syllable` also takes `quâ`, though ă and â never end a word.
fn could_be_word(text: &str) -> bool {
    !text.ends_with(|c| "ăắằẳẵặâấầẩẫậ".contains(c)) && is_syllable(text)
}

/// The box's completer. A word must be listed. Once learned, one without marks always shows, and
/// one with marks if it could be a word, so `zậy` can come back but a slip such as `trờii` cannot.
pub(super) fn completer(table: &Table) -> Completer {
    Completer::with_rule(table, is_listed, |new, old| {
        new.is_ascii() || is_listed(new, old) || could_be_word(new) || could_be_word(old)
    })
    .with_twins(table, &SPELLINGS)
    .with_floor(RARE_FLOOR)
}
