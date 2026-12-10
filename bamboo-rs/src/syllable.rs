// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! Whether a text is one correctly spelled Vietnamese syllable.

use bamboo_core::{Engine, InputMethod, OutputOptions};

use crate::engine::default_config;
use crate::spelling::VietnameseSpelling;

/// True for one syllable exactly as written, so `cho` is one and `cuoi`, which needs a mark, is
/// not. The tone must stand where `default_config` places it (`hòa`).
pub(crate) fn is_syllable(text: &str) -> bool {
    let mut engine = Engine::with_config(InputMethod::default(), default_config());
    engine.rebuild_from_text(text);
    engine.get_processed_str(OutputOptions::NONE) == text
        && has_vowel(text)
        && engine.is_vietnamese_word()
        && stop_final_has_tone(text)
}

/// True for a word with vowels that is no syllable, wherever its tone stands (`ápps`, `bôp`, not
/// `hoà`); consonants alone, as chat shorthand `đc`, are not taken for one.
pub(crate) fn misspells_syllable(text: &str) -> bool {
    if !has_vowel(text) {
        return false;
    }
    let mut engine = Engine::with_config(InputMethod::default(), default_config());
    engine.rebuild_from_text(text);
    !engine.is_vietnamese_word() || !stop_final_has_tone(text)
}

/// The engine also accepts a lone onset such as `ngh`, a syllable still being typed.
fn has_vowel(text: &str) -> bool {
    crate::text::without_diacritics(text)
        .to_lowercase()
        .contains(['a', 'e', 'i', 'o', 'u', 'y'])
}

/// A syllable ending in c, ch, p or t is only ever spoken with the sắc or nặng tone.
fn stop_final_has_tone(text: &str) -> bool {
    let lower = text.to_lowercase();
    if !["c", "ch", "p", "t"].iter().any(|f| lower.ends_with(f)) {
        return true;
    }
    lower
        .chars()
        .any(|c| "áắấéếíóốớúứýạặậẹệịọộợụựỵ".contains(c))
}

#[cfg(test)]
mod tests {
    use super::misspells_syllable;

    #[test]
    fn misspelled_syllables_need_a_vowel() {
        for word in ["ápps", "đuong", "uỏng", "đẻee", "bôp"] {
            assert!(misspells_syllable(word), "{word}");
        }
        for word in [
            "hòa",
            "hoà",
            "Hà",
            "cười",
            "ĐƯỜNG",
            "khóc",
            "đạp",
            "đc",
            "hđld",
        ] {
            assert!(!misspells_syllable(word), "{word}");
        }
    }
}
