// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! Teencode mode: a syllable written the way people type online (`zậy`, `fải`, `đag`) keeps
//! its marks instead of showing the keys, though no dictionary has it.

use super::*;

/// Loanwords written as one word (`moto`, `caosu`), which would read as one teencode syllable.
const TYPED_WORDS: &str = include_str!("teencode-typed-words.txt");

/// Words Vietnamese text writes without marks (`axit`, `osin`), which stay as typed like English.
const WRITTEN_WORDS: &str = include_str!("../../../misc/keep-words-written.txt");

/// Words English text uses that the list of English words lacks (`wifi`, `nasa`).
const ALSO_ENGLISH: &str = include_str!("teencode-also-english.txt");

const VOWELS: &str = "aăâeêioôơuưy";

const CONSONANT_KEYS: &str = "bcdfghjklmnpqrstvxz";

/// Consonant pairs that start English words (`blast`, `stan`), so they start no abbreviation.
const ENGLISH_ONSETS: &[&str] = &[
    "bl", "br", "cl", "cr", "dr", "fl", "fr", "gl", "gr", "pl", "pr", "sc", "sk", "sl", "sm", "sn",
    "sp", "st", "sw", "tw", "kl", "kr", "wr", "sh", "chl", "chr", "gn", "kn",
];

const ONSETS: &[&str] = &[
    "", "b", "c", "ch", "d", "đ", "g", "gh", "gi", "h", "k", "kh", "l", "m", "n", "ng", "ngh",
    "nh", "p", "ph", "q", "qu", "r", "s", "t", "th", "tr", "v", "x", "z", "dz", "j", "f", "w",
    "ck", "nk", "dh", "bh",
];

const FINALS: &[&str] = &[
    "", "c", "ch", "m", "n", "ng", "nh", "p", "t", "g", "k", "nk", "h", "ck", "q", "nq", "x", "z",
    "j", "w",
];

/// What an onset, rime or final written in teencode stands for in a dictionary word.
const ONSET_SWAPS: &[(&str, &[&str])] = &[
    ("z", &["v", "d", "gi", "r"]),
    ("dz", &["v", "d", "gi"]),
    ("p", &["b"]),
    ("ch", &["tr"]),
    ("tr", &["ch"]),
    ("g", &["r"]),
    ("q", &["qu"]),
    ("j", &["gi"]),
    ("f", &["ph"]),
    ("k", &["c", "kh"]),
    ("d", &["v"]),
    ("c", &["k"]),
    ("w", &["qu"]),
];

const RIME_SWAPS: &[(&str, &[&str])] = &[
    ("ưi", &["ươi"]),
    ("iu", &["iêu"]),
    ("oi", &["ôi"]),
    ("oy", &["ôi", "oi"]),
    ("ôy", &["ôi"]),
    ("ui", &["ôi", "uôi"]),
    ("oa", &["o", "a"]),
    ("oe", &["e", "eo"]),
    ("ia", &["e"]),
    ("ê", &["i"]),
    ("i", &["y", "iê"]),
    ("u", &["ươ", "uô"]),
    ("ư", &["ươ", "i"]),
    ("ơ", &["ươ"]),
    ("e", &["a", "ê"]),
    ("y", &["i"]),
    ("uy", &["i"]),
    ("o", &["ô", "u"]),
];

const FINAL_SWAPS: &[(&str, &[&str])] = &[
    ("g", &["ng"]),
    ("k", &["c", "ch"]),
    ("nk", &["nh", "ng"]),
    ("h", &["nh", ""]),
    ("m", &["ng"]),
    ("n", &["ng", "nh"]),
    ("ck", &["c", "ch"]),
];

/// The onset, vowels and final of one syllable without tones, or None if it is not one.
fn syllable_parts(plain: &str) -> Option<(String, String, String)> {
    let chars: Vec<char> = plain.chars().collect();
    let start = chars.iter().position(|c| VOWELS.contains(*c))?;
    let end = start
        + chars[start..]
            .iter()
            .take_while(|c| VOWELS.contains(**c))
            .count();
    if chars[end..].iter().any(|c| VOWELS.contains(*c)) {
        return None;
    }
    let mut onset: String = chars[..start].iter().collect();
    let mut vowels: String = chars[start..end].iter().collect();
    // gi and qu read as onsets when another vowel follows.
    for (letter, glide) in [("g", 'i'), ("q", 'u')] {
        if onset == letter && vowels.chars().count() > 1 && vowels.starts_with(glide) {
            onset.push(glide);
            vowels.remove(0);
        }
    }
    Some((onset, vowels, chars[end..].iter().collect()))
}

/// Whether a lower-case word reads as one syllable typed in teencode.
fn is_teencode_shaped(word: &str) -> bool {
    let (plain, tones) = without_tones(word);
    let tripled = plain
        .chars()
        .collect::<Vec<_>>()
        .windows(3)
        .any(|w| w[0] == w[1] && w[1] == w[2]);
    if tones > 1 || tripled || word.is_ascii() {
        return false;
    }
    syllable_parts(&plain).is_some_and(|(onset, vowels, last)| {
        ONSETS.contains(&onset.as_str())
            && FINALS.contains(&last.as_str())
            && vowels.chars().count() <= 3
    })
}

/// Whether the word spends every key: each letter comes from a key, in order, and no key is left
/// over beyond those the marks and the tone take. A tangle such as `caras` for cấ loses the `r`.
pub(super) fn spends_every_key(keys: &str, word: &str) -> bool {
    let (letters, tones) = without_tones(word);
    let plain = without_diacritics(&letters);
    let marks = letters
        .chars()
        .zip(plain.chars())
        .filter(|(a, b)| a != b)
        .count();
    let mut rest = keys.chars();
    plain.chars().all(|letter| rest.any(|key| key == letter))
        && keys.chars().count() <= plain.chars().count() + marks + tones
}

/// `oy` stands for ôi (`gòy` for rồi), so its tone belongs on the o, not on the y where a tone
/// key after an unknown rime lands.
fn with_tone_on_o_before_y(word: &str) -> String {
    const TONED_Y: &str = "ỳýỷỹỵỲÝỶỸỴ";
    const TONED_O: &str = "òóỏõọÒÓỎÕỌ";
    let mut letters: Vec<char> = word.chars().collect();
    if let [.., o @ ('o' | 'O'), y] = letters.as_mut_slice()
        && let Some(tone) = TONED_Y.chars().position(|toned| toned == *y)
    {
        let upper_o = usize::from(*o == 'O') * 5;
        let upper_y = tone / 5 * 5;
        *o = TONED_O.chars().nth(tone % 5 + upper_o).unwrap_or(*o);
        *y = ['y', 'Y'][upper_y / 5];
    }
    letters.into_iter().collect()
}

impl BambooEngine {
    /// The teencode word the keys type, when the mode is on and nothing else claims them.
    pub(super) fn teencode_word(&self) -> Option<String> {
        self.teencode_reading(true)
    }

    /// The teencode word of keys an English word may share, for a key that asks for it.
    pub(super) fn teencode_word_over_english(&self) -> Option<String> {
        self.teencode_reading(false)
    }

    fn teencode_reading(&self, typed_word_wins: bool) -> Option<String> {
        if !self.teencode || !self.auto_non_vn_restore {
            return None;
        }
        let raw = self.raw_text();
        if !raw.chars().all(|c| c.is_alphabetic())
            || self.get_processed_string(OutputOptions::RAW) != raw
        {
            return None;
        }
        if self.is_own_macro(&self.last_spaced_word()) {
            return None;
        }
        // A dictionary word the keys ask for wins: `tienf` is tiền, not tìen.
        if self.retoned_word().is_some()
            || self.auto_marked_word().is_some()
            || self.late_tone_word().is_some()
        {
            return None;
        }
        let keys = raw.to_lowercase();
        let english =
            self.english_words.contains(&keys) || ALSO_ENGLISH.lines().any(|also| also == keys);
        let written = || WRITTEN_WORDS.lines().any(|word| word == keys);
        if typed_word_wins && (english || written()) {
            return None;
        }
        let learned = || (self.my_words.as_ref()).is_some_and(|mine| mine.has_own_word(&keys));
        if typed_word_wins && (self.is_own_word(&keys) || learned()) {
            return None;
        }
        if !self.held_vowel_types_english(&raw)
            && let Some(word) = self.stretched_word(&raw)
        {
            return Some(word);
        }
        let Some(word) = self
            .shaped_word_of(raw.chars().collect())
            .or_else(|| self.shaped_word_with_late_tone(&raw))
        else {
            return self.abbreviated_word(&raw);
        };
        if TYPED_WORDS.lines().any(|typed| typed == keys) {
            return None;
        }
        // A doubled a, e or o at the end (`nhaa`) more likely stretches the word, unless the word
        // swaps letters of a dictionary word as teencode does (`zoo` for vô).
        let stretched = ["aa", "ee", "oo"].iter().any(|end| keys.ends_with(end));
        if stretched && !self.stands_for_word(&word.to_lowercase()) {
            return None;
        }
        Some(with_tone_on_o_before_y(&word))
    }

    /// The teencode-shaped syllable `keys` compose, unless it is a dictionary word.
    fn shaped_word_of(&self, keys: Vec<char>) -> Option<String> {
        let typed_keys = self.without_replaced_tone(&keys);
        let typed = self.typed_alone(keys);
        let text = typed.get_processed_str(OutputOptions::NONE);
        let lower = text.to_lowercase();
        (typed.get_processed_str(OutputOptions::FULL_TEXT) == text
            && is_teencode_shaped(&lower)
            && spends_every_key(&typed_keys, &lower)
            && !self.dictionary.contains(&lower))
        .then_some(text)
    }

    /// `keys` in lower case without the tone key the last one replaced (`gor` for `gofr`): a tone
    /// changed once at the end of the word leaves no key over. Listed words such as `towers` keep
    /// their keys, as does a tone changed again: `cerfs` is English.
    fn without_replaced_tone(&self, keys: &[char]) -> String {
        let mut typed: String = keys.iter().map(char::to_ascii_lowercase).collect();
        let tone_keys = self.preeditor.input_method().tone_keys();
        if let [.., replaced, last] = typed.chars().collect::<Vec<_>>()[..]
            && replaced != last
            && tone_keys.contains(&replaced)
            && tone_keys.contains(&last)
            && !self.keep_guard.contains(&typed)
        {
            typed.truncate(typed.len() - replaced.len_utf8() - last.len_utf8());
            typed.push(last);
        }
        typed
    }

    /// A word with one letter held (`chaiiif` for chàiii, `nhaaa`): the word typed with that
    /// letter once, then the extra copies. A tone key typed after them still counts.
    pub(super) fn stretched_word(&self, raw: &str) -> Option<String> {
        let keys: Vec<char> = raw.chars().collect();
        let tone_keys = self.preeditor.input_method().tone_keys();
        let (body, tone) = match keys.split_last() {
            // In capitals the last letter more likely ends an acronym (`AAAS`) than adds a tone.
            Some((tone, rest))
                if !is_all_caps(keys.iter().copied())
                    && tone_keys.contains(&tone.to_ascii_lowercase())
                    && rest.last().is_some_and(|c| !c.eq_ignore_ascii_case(tone)) =>
            {
                (rest, Some(*tone))
            }
            _ => (&keys[..], None),
        };
        let held = *body.last()?;
        let run = body
            .iter()
            .rev()
            .take_while(|c| c.eq_ignore_ascii_case(&held))
            .count();
        if run < 3 {
            return None;
        }
        let (base, copies) = body.split_at(body.len() - run + 1);
        let mut base = base.to_vec();
        base.extend(tone);
        let base_keys: String = base.iter().collect::<String>().to_lowercase();
        let typed = self.typed_alone(base);
        let word = typed.get_processed_str(OutputOptions::NONE);
        let lower = word.to_lowercase();
        let known = self.dictionary.contains(&lower)
            || (is_teencode_shaped(&lower) && spends_every_key(&base_keys, &lower));
        let ends_held = without_diacritics(&lower)
            .chars()
            .last()
            .is_some_and(|c| c.eq_ignore_ascii_case(&held));
        (typed.get_processed_str(OutputOptions::FULL_TEXT) == word && known && ends_held)
            .then(|| word + &copies.iter().collect::<String>())
    }

    /// Whether the third a, e or o takes the hat off for an English word, as it does without
    /// teencode: `teee` is tee, while nhaa starts no such word and `nhaaa` stays.
    fn held_vowel_types_english(&self, raw: &str) -> bool {
        let keys: Vec<char> = raw.to_lowercase().chars().collect();
        let Some(end) = (keys.windows(3))
            .position(|w| "aeo".contains(w[0]) && w[0] == w[1] && w[1] == w[2])
            .filter(|at| *at > 0)
            .map(|at| at + 2)
        else {
            return false;
        };
        // Held on, as in `toooo`, it follows what the third one showed.
        let rest = &keys[end + 1..];
        if rest.iter().all(|key| *key == keys[end]) {
            let word: String = keys[..end].iter().collect();
            return self.english_words.starts_word(&word);
        }
        // A tone key more likely marks the held word, unless it spells a whole English one.
        let word: String = keys[..end].iter().chain(rest).collect();
        self.english_words.contains(&word)
    }

    /// A phrase shortened to the first letters of its first syllables (`cgái` for con gái,
    /// `bthường`, `đthoại`): up to three consonant keys, then a dictionary word with a mark.
    fn abbreviated_word(&self, raw: &str) -> Option<String> {
        let keys: Vec<char> = raw.chars().collect();
        // A capital after the first letter marks an acronym or title (`CMOS`, `BPharm`).
        if keys.iter().skip(1).any(|c| c.is_uppercase()) {
            return None;
        }
        let whole = self
            .typed_alone(keys.clone())
            .get_processed_str(OutputOptions::NONE);
        if self.dictionary.contains(&whole.to_lowercase()) {
            return None;
        }
        (1..=3).filter(|n| keys.len() > n + 1).find_map(|n| {
            let (prefix, rest) = keys.split_at(n);
            if !prefix
                .iter()
                .all(|c| CONSONANT_KEYS.contains(c.to_ascii_lowercase()))
            {
                return None;
            }
            let shown_prefix = self
                .typed_alone(prefix.to_vec())
                .get_processed_str(OutputOptions::NONE);
            let rest_keys: String = rest.iter().collect::<String>().to_lowercase();
            let typed = self.typed_alone(rest.to_vec());
            let word = typed.get_processed_str(OutputOptions::NONE);
            let lower = word.to_lowercase();
            let (onset, _, _) = syllable_parts(&without_tones(&lower).0)?;
            let joined = format!("{}{onset}", shown_prefix.to_lowercase());
            (typed.get_processed_str(OutputOptions::FULL_TEXT) == word
                && !lower.is_ascii()
                && !onset.is_empty()
                && !ENGLISH_ONSETS.iter().any(|en| joined.contains(en))
                && self.dictionary.contains(&lower)
                && spends_every_key(&rest_keys, &lower))
            .then(|| shown_prefix + &word)
        })
    }

    /// A tone typed after a final only teencode uses (`nhuwgx` for nhữg) is moved before it,
    /// since the crate takes no tone after such a final.
    fn shaped_word_with_late_tone(&self, raw: &str) -> Option<String> {
        let keys: Vec<char> = raw.chars().collect();
        let (tone, rest) = keys.split_last()?;
        if !self
            .preeditor
            .input_method()
            .tone_keys()
            .contains(&tone.to_ascii_lowercase())
        {
            return None;
        }
        let lower: String = rest.iter().collect::<String>().to_lowercase();
        let last = ["nk", "g", "k", "h"]
            .iter()
            .find(|last| lower.ends_with(*last))?;
        let mut moved = rest.to_vec();
        moved.insert(rest.len() - last.len(), *tone);
        self.shaped_word_of(moved)
            .filter(|word| without_tones(word).1 == 1)
    }

    /// Whether swapping one onset, rime or final as teencode does gives a dictionary word.
    fn stands_for_word(&self, word: &str) -> bool {
        let (plain, _) = without_tones(word);
        let Some((onset, vowels, last)) = syllable_parts(&plain) else {
            return false;
        };
        let swaps = |table: &[(&str, &[&'static str])], part: &str| -> Vec<&'static str> {
            table
                .iter()
                .find(|(from, _)| *from == part)
                .map_or(Vec::new(), |(_, to)| to.to_vec())
        };
        let mut candidates = Vec::new();
        for o in swaps(ONSET_SWAPS, &onset) {
            candidates.push(format!("{o}{vowels}{last}"));
        }
        for v in swaps(RIME_SWAPS, &vowels) {
            candidates.push(format!("{onset}{v}{last}"));
        }
        for f in swaps(FINAL_SWAPS, &last) {
            candidates.push(format!("{onset}{vowels}{f}"));
        }
        let tone = without_tone_position(word)
            .chars()
            .last()
            .and_then(|c| c.to_digit(10));
        candidates
            .iter()
            .any(|candidate| self.is_dictionary_spelling(candidate, tone))
    }

    /// Whether `plain` with `tone` on one of its vowels is a dictionary word; trying each vowel
    /// matches whichever tone style the dictionary uses.
    fn is_dictionary_spelling(&self, plain: &str, tone: Option<u32>) -> bool {
        let Some(tone) = tone else {
            return self.dictionary.contains(plain);
        };
        let chars: Vec<char> = plain.chars().collect();
        (0..chars.len()).any(|at| {
            with_tone(chars[at], tone).is_some_and(|toned| {
                let mut word = chars.clone();
                word[at] = toned;
                self.dictionary.contains(&word.iter().collect::<String>())
            })
        })
    }
}
