// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! Which words the suggestion box offers: timsen's table counts typos as well as words.

use std::collections::HashSet;
use std::sync::LazyLock;

use timsen::{Completer, Table};

use crate::syllable::is_syllable;

const LISTED: &str = include_str!("../../../data/dictionaries/vietnamese.cm.dict");
/// Right words the list lacks.
const KEEP: &str = include_str!("suggest-keep.txt");
/// Listed forms that are no words.
const JUNK: &str = include_str!("suggest-junk.txt");

static WORDS: LazyLock<HashSet<&str>> =
    LazyLock::new(|| LISTED.lines().chain(KEEP.lines()).collect());
static JUNK_WORDS: LazyLock<HashSet<&str>> = LazyLock::new(|| JUNK.lines().collect());

/// `word` in the new tone placement and in the old one: either may be the listed spelling.
fn is_listed(new: &str, old: &str) -> bool {
    let has = |words: &HashSet<&str>| words.contains(new) || words.contains(old);
    has(&WORDS) && !has(&JUNK_WORDS)
}

/// `is_syllable` also takes `quâ`, though ă and â never end a word.
fn could_be_word(text: &str) -> bool {
    !text.ends_with(|c| "ăắằẳẵặâấầẩẫậ".contains(c)) && is_syllable(text)
}

/// The box's completer. A word with marks must be listed; once learned, being a syllable will do,
/// so `zậy` can come back but a slip such as `trờii` cannot.
pub(super) fn completer(table: &Table) -> Completer {
    Completer::with_rule(
        table,
        |new, old| new.is_ascii() || is_listed(new, old),
        |new, old| {
            new.is_ascii() || is_listed(new, old) || could_be_word(new) || could_be_word(old)
        },
    )
}
