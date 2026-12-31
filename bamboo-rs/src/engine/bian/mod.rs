// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! The BiAn typing method: one key each for the onset, the vowels and the final of a syllable, then
//! Space or a tone key to end it (`vvtj` is việt).

use bamboo_core::ToneStyle;

use super::letter_case::capitalize_first;
use super::offered::is_built_in;
use crate::text::{with_tone, without_tones};
use layout::BianLayout;
use shortcuts::{BianLevel, shortcut};
use typing::TONE_KEYS;

pub(crate) mod english_lists;
pub(crate) mod hints;
pub(crate) mod layout;
pub(crate) mod shortcuts;
#[cfg(test)]
mod tests;
pub(crate) mod typing;
mod unlisted;
pub(crate) mod word_keys;

/// Place names use it, and the spelling list lacks it.
const UNLISTED: &str = "kon";

/// Onsets y alone may follow, as in Mỹ; names such as Vy and Thy count.
const ENDS_IN_Y: [&str; 10] = ["c", "h", "k", "l", "m", "n", "s", "t", "th", "v"];

/// Syllables usually written with y, which `Spelling::y` types where i is meant and the reverse.
const WRITTEN_WITH_Y: [&str; 14] = [
    "hy", "ký", "kỳ", "kỷ", "kỹ", "kỵ", "ly", "lý", "lỹ", "lỵ", "mỹ", "ty", "tỳ", "tỷ",
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Spelling {
    pub(crate) tone_style: ToneStyle,
    /// The keys of `lí` type `lý`, and those of `lý` type `lí`.
    pub(crate) y: bool,
    pub(crate) level: BianLevel,
    pub(crate) layout: BianLayout,
}

const fn onset(key: char) -> Option<&'static str> {
    Some(match key {
        'a' => "ch",
        'b' => "b",
        'c' => "c",
        'd' => "đ",
        'e' => "ng",
        'f' => "ph",
        'g' => "g",
        'h' => "h",
        'i' => "nh",
        'j' => "gi",
        'k' => "kh",
        'l' => "l",
        'm' => "m",
        'n' => "n",
        'o' => "th",
        'p' => "p",
        'q' => "k",
        'r' => "r",
        's' => "s",
        't' => "t",
        'u' => "tr",
        'v' => "v",
        'w' => "qu",
        'x' => "x",
        'y' => "",
        'z' => "d",
        _ => return None,
    })
}

const fn vowels(key: char) -> Option<&'static str> {
    Some(match key {
        'a' => "a",
        'b' => "uô",
        'c' => "uyê",
        'd' => "ê",
        'e' => "e",
        'g' => "oă",
        'h' => "oa",
        'i' => "i",
        'k' => "oe",
        'l' => "ô",
        'm' => "uê",
        'n' => "ươ",
        'o' => "o",
        'p' => "ơ",
        'q' => "ă",
        't' => "uâ",
        'u' => "u",
        'v' => "iê",
        'w' => "ư",
        'y' => "uy",
        'z' => "â",
        _ => return None,
    })
}

/// The final for `key` after `vowels`; a glide only where some word has it.
fn last(vowels: &str, key: char) -> Option<&'static str> {
    let glide = |after: &[&str], glide| after.contains(&vowels).then_some(glide);
    match key {
        'c' => Some("c"),
        'g' => Some("ng"),
        'h' => Some("nh"),
        // Only front vowels take ch; after the others the key writes the k of Đắk Lắk.
        'k' if vowels.ends_with(['a', 'ê', 'i', 'y']) => Some("ch"),
        'k' => Some("k"),
        'm' => Some("m"),
        'n' => Some("n"),
        'p' => Some("p"),
        't' => Some("t"),
        'i' => glide(
            &[
                "a", "uô", "ê", "e", "oa", "oe", "ô", "uê", "ươ", "o", "ơ", "u", "iê", "ư", "uy",
            ],
            "i",
        ),
        'o' => glide(&["a", "e", "oa", "oe"], "o"),
        'u' => glide(&["a", "ê", "i", "ươ", "iê", "ư", "uy", "â"], "u"),
        'y' => glide(&["a", "oa", "uâ", "â"], "y"),
        _ => None,
    }
}

/// c, g and ng as written before e, ê, i and y.
fn before_front_vowel(onset: &'static str) -> &'static str {
    match onset {
        "c" => "k",
        "g" => "gh",
        "ng" => "ngh",
        _ => onset,
    }
}

/// The syllable `keys` stand for, without its tone. It need not be a word.
fn syllable(keys: &[char]) -> Option<String> {
    let (&first, rest) = keys.split_first()?;
    let onset = onset(first)?;
    let joined = |rime: &str| {
        let front = rime.starts_with(['e', 'ê', 'i', 'y']);
        let onset = if front {
            before_front_vowel(onset)
        } else {
            onset
        };
        Some(format!("{onset}{rime}"))
    };
    match *rest {
        ['n', 'o'] => return joined("uơ"),
        ['o', 'o'] => return joined("oo"),
        ['o', 'o', 'c'] => return joined("ooc"),
        ['o', 'o', 'g'] => return joined("oong"),
        ['i', 'i'] if onset.is_empty() => return joined("i"),
        ['i', 'y'] if ENDS_IN_Y.contains(&onset) => return joined("y"),
        _ => {}
    }
    let (vowels, last) = match *rest {
        [v] => (vowels(v)?, ""),
        [v, l] => {
            let vowels = vowels(v)?;
            (vowels, last(vowels, l)?)
        }
        _ => return None,
    };
    let vowels = match (vowels, last) {
        ("iê", "") => "ia",
        ("uô", "") => "ua",
        ("ươ", "") => "ưa",
        ("uyê", "") => "uya",
        (vowels, _) => vowels,
    };
    match onset {
        "" => match vowels {
            "i" if last.is_empty() => Some("y".to_owned()),
            "iê" => Some(format!("yê{last}")),
            _ => joined(&format!("{vowels}{last}")),
        },
        // The u of qu is the glide, so uy, uyê and u are typed without it.
        "qu" => match vowels {
            "i" => Some(format!("quy{last}")),
            "ia" => Some("quya".to_owned()),
            "iê" => Some(format!("quyê{last}")),
            "uy" => Some(format!("qui{last}")),
            "u" if last != "i" => Some(format!("qu{last}")),
            _ if vowels.starts_with(['u', 'o']) => None,
            _ => joined(&format!("{vowels}{last}")),
        },
        // gi and i share one i. giê and giu are typed with ê and iu, so each word has one code.
        "gi" => match vowels {
            "i" => Some(format!("gi{last}")),
            "ia" | "iê" => None,
            "u" if last.is_empty() => None,
            _ => Some(format!("gi{vowels}{last}")),
        },
        _ => joined(&format!("{vowels}{last}")),
    }
}

/// Puts the tone of `key` on `syllable`; None when `key` is no tone key.
fn with_tone_key(syllable: &str, key: char, style: ToneStyle) -> Option<String> {
    let tone = match key {
        'f' => 1,
        's' => 2,
        'r' => 3,
        'x' => 4,
        'j' => 5,
        _ => return None,
    };
    let mut letters: Vec<char> = syllable.chars().collect();
    let place = tone_place(&letters, style)?;
    letters[place] = with_tone(letters[place], tone)?;
    Some(letters.into_iter().collect())
}

fn tone_place(letters: &[char], style: ToneStyle) -> Option<usize> {
    let vowel = |c: &char| "aăâeêioôơuưy".contains(*c);
    // The i of gi and the u of qu belong to the onset when another vowel follows.
    let onset = match letters {
        ['g', 'i', next, ..] if vowel(next) => 2,
        ['q', 'u', ..] => 2,
        _ => letters.iter().position(vowel)?,
    };
    let count = letters[onset..].iter().take_while(|c| vowel(c)).count();
    let vowels = &letters[onset..onset + count];
    // The last one, as ươ takes the tone on ơ.
    let marked = vowels.iter().rposition(|c| "ăâêôơư".contains(*c));
    let place = match (marked, vowels) {
        (Some(marked), _) => marked,
        (None, []) => return None,
        (None, _) if onset + count < letters.len() => count - 1,
        (None, ['o', 'a' | 'e'] | ['u', 'y']) if style == ToneStyle::Traditional => 1,
        (None, [_] | [_, _]) => 0,
        (None, _) => 1,
    };
    Some(onset + place)
}

/// The word `keys` type, all lowercase, ended by a tone key or, without one, by anything else.
pub(crate) fn word(keys: &str, tone: Option<char>, spelling: Spelling) -> Option<String> {
    if keys == "j" && matches!(tone, None | Some('f')) {
        return Some("gì".to_owned());
    }
    if spelling.level >= BianLevel::Shortcuts
        && let Some(word) = shortcut(keys, tone)
    {
        return Some(word.to_owned());
    }
    let keys: Vec<char> = spelling.layout.standard(keys).chars().collect();
    let syllable = syllable(&keys)?;
    let word = match tone {
        Some(key) => with_tone_key(&syllable, key, spelling.tone_style)?,
        None => syllable,
    };
    if !is_built_in(&word) && word != UNLISTED {
        return None;
    }
    Some(if spelling.y { with_other_i(word) } else { word })
}

/// The full code of `word`, all lowercase, and whether it ends with a tone key.
pub(crate) fn code_of(word: &str, spelling: Spelling) -> Option<(String, bool)> {
    let word = if spelling.y {
        with_other_i(word.to_owned())
    } else {
        word.to_owned()
    };
    let (toneless, tones) = without_tones(&word);
    let tone = match tones {
        0 => None,
        _ => Some(TONE_KEYS.chars().find(|key| {
            with_tone_key(&toneless, *key, spelling.tone_style).is_some_and(|toned| toned == word)
        })?),
    };
    let keys = keys_of(&toneless)?;
    let mut code = spelling.layout.standard(&keys);
    code.extend(tone);
    Some((code, tone.is_some()))
}

/// The keys that spell `toneless` in the standard layout, the fewest there are.
fn keys_of(toneless: &str) -> Option<String> {
    let spells = |keys: &[char]| syllable(keys).is_some_and(|spelled| spelled == toneless);
    let starts = |key: &char| {
        onset(*key).is_some_and(|onset| {
            toneless.starts_with(onset) || toneless.starts_with(before_front_vowel(onset))
        })
    };
    let onsets: Vec<char> = ('a'..='z').filter(starts).collect();
    let mut stems: Vec<Vec<char>> = onsets.into_iter().map(|key| vec![key]).collect();
    // The fourth key ends the two oong and ooc rimes.
    for _ in 0..3 {
        stems = (stems.iter())
            .flat_map(|stem| ('a'..='z').map(|key| [stem.as_slice(), &[key]].concat()))
            .filter(|stem| stem.len() < 4 || stem[1..3] == ['o', 'o'])
            .collect();
        if let Some(found) = stems.iter().find(|stem| spells(stem)) {
            return Some(found.iter().collect());
        }
    }
    None
}

fn with_other_i(word: String) -> String {
    for y in WRITTEN_WITH_Y {
        let i = with_i(y);
        if word == y {
            return i;
        } else if word == i {
            return y.to_owned();
        }
    }
    word
}

fn with_i(word: &str) -> String {
    let i = |c| match c {
        'y' => 'i',
        'ỳ' => 'ì',
        'ý' => 'í',
        'ỷ' => 'ỉ',
        'ỹ' => 'ĩ',
        'ỵ' => 'ị',
        _ => c,
    };
    word.chars().map(i).collect()
}

fn is_word_in_some_tone(syllable: &str) -> bool {
    let toned =
        (TONE_KEYS.chars()).filter_map(|key| with_tone_key(syllable, key, ToneStyle::Modern));
    syllable == UNLISTED
        || is_built_in(syllable)
        || toned.into_iter().any(|word| is_built_in(&word))
}

/// What the field shows while `keys`, all lowercase, are typed. Never empty for typed keys, as an
/// empty text means no word is open: an onset that is silent shows its key. Three keys no tone makes
/// a word of, as `kkk`, show as they are.
pub(crate) fn shown(keys: &str, layout: BianLayout) -> String {
    let typed: Vec<char> = layout.standard(keys).chars().collect();
    let parts = match *typed.as_slice() {
        [first] => onset(first).filter(|o| !o.is_empty()).map(str::to_owned),
        [first, second] => {
            syllable(&typed).or_else(|| Some(format!("{}{}", onset(first)?, vowels(second)?)))
        }
        _ => syllable(&typed).filter(|syllable| is_word_in_some_tone(syllable)),
    };
    parts.unwrap_or_else(|| abbreviation(keys).unwrap_or_else(|| keys.to_owned()))
}

/// `ddk` as đk, `sddt` as sđt: `dd` before a consonant, in keys with none of a e i o u, is
/// the đ of Telex. `hdd` stays.
pub(crate) fn abbreviation(keys: &str) -> Option<String> {
    let consonants = keys
        .bytes()
        .all(|key| key.is_ascii_lowercase() && !b"aeiou".contains(&key));
    let (_, after) = keys.split_once("dd")?;
    (consonants && after.starts_with(|key| key != 'd')).then(|| keys.replacen("dd", "đ", 1))
}

/// Gives `word` the case of the keys that typed it, the tone key included.
pub(crate) fn with_case_of(word: &str, keys: &str) -> String {
    let letters = || keys.chars().filter(|c| c.is_alphabetic());
    if letters().nth(1).is_some() && letters().all(char::is_uppercase) {
        word.to_uppercase()
    } else if letters().next().is_some_and(char::is_uppercase) {
        capitalize_first(word)
    } else {
        word.to_owned()
    }
}
