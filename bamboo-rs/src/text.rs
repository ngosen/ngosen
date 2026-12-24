// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! Reading Vietnamese text letter by letter: plain letter, mark and tone.

/// Every vowel, one row per toneless form, one column per tone number.
const VOWELS: [[char; 6]; 12] = [
    ['a', 'à', 'á', 'ả', 'ã', 'ạ'],
    ['ă', 'ằ', 'ắ', 'ẳ', 'ẵ', 'ặ'],
    ['â', 'ầ', 'ấ', 'ẩ', 'ẫ', 'ậ'],
    ['e', 'è', 'é', 'ẻ', 'ẽ', 'ẹ'],
    ['ê', 'ề', 'ế', 'ể', 'ễ', 'ệ'],
    ['i', 'ì', 'í', 'ỉ', 'ĩ', 'ị'],
    ['o', 'ò', 'ó', 'ỏ', 'õ', 'ọ'],
    ['ô', 'ồ', 'ố', 'ổ', 'ỗ', 'ộ'],
    ['ơ', 'ờ', 'ớ', 'ở', 'ỡ', 'ợ'],
    ['u', 'ù', 'ú', 'ủ', 'ũ', 'ụ'],
    ['ư', 'ừ', 'ứ', 'ử', 'ữ', 'ự'],
    ['y', 'ỳ', 'ý', 'ỷ', 'ỹ', 'ỵ'],
];

/// The plain letter of each row of `VOWELS`.
const PLAIN: [char; 12] = ['a', 'a', 'a', 'e', 'e', 'i', 'o', 'o', 'o', 'u', 'u', 'y'];

/// One character in lower case, taken apart.
#[derive(Clone, Copy)]
struct Letter {
    /// Without tone and mark.
    plain: char,
    /// Without tone, mark kept.
    toneless: char,
    tone: u8,
}

impl Letter {
    const fn ordinary(c: char) -> Self {
        Self {
            plain: c,
            toneless: c,
            tone: 0,
        }
    }

    fn of(c: char) -> Self {
        if c.is_ascii() {
            return Self::ordinary(c.to_ascii_lowercase());
        }
        slot(c)
            .and_then(|i| ACCENTED[i])
            .unwrap_or_else(|| Self::ordinary(c.to_lowercase().next().unwrap_or(c)))
    }

    fn is_vowel(self) -> bool {
        matches!(self.plain, 'a' | 'e' | 'i' | 'o' | 'u' | 'y')
    }

    fn has_mark(self) -> bool {
        self.plain != self.toneless
    }

    /// Whether adding a mark, or nothing, turns this letter into `other`, tones aside.
    fn fits(self, other: Self) -> bool {
        self.toneless == other.toneless || self.toneless == other.plain
    }
}

// The accented letters, in both cases, live in two short stretches of Unicode.
const LATIN: u32 = 0xC0;
const LATIN_LEN: u32 = 0x1B1 - LATIN;
const VIETNAMESE: u32 = 0x1EA0;
const VIETNAMESE_LEN: u32 = 0x1EFA - VIETNAMESE;
const SLOTS: usize = (LATIN_LEN + VIETNAMESE_LEN) as usize;

static ACCENTED: [Option<Letter>; SLOTS] = accented_letters();

const fn slot(c: char) -> Option<usize> {
    let code = c as u32;
    if code >= LATIN && code < LATIN + LATIN_LEN {
        Some((code - LATIN) as usize)
    } else if code >= VIETNAMESE && code < VIETNAMESE + VIETNAMESE_LEN {
        Some((code - VIETNAMESE + LATIN_LEN) as usize)
    } else {
        None
    }
}

const fn accented_letters() -> [Option<Letter>; SLOTS] {
    let mut table = [None; SLOTS];
    let d = Letter {
        plain: 'd',
        toneless: 'đ',
        tone: 0,
    };
    add_both_cases(&mut table, 'đ', d);
    let mut row = 0;
    while row < VOWELS.len() {
        let mut tone = 0;
        while tone < 6 {
            let letter = Letter {
                plain: PLAIN[row],
                toneless: VOWELS[row][0],
                tone: tone as u8,
            };
            add_both_cases(&mut table, VOWELS[row][tone], letter);
            tone += 1;
        }
        row += 1;
    }
    table
}

const fn add_both_cases(table: &mut [Option<Letter>; SLOTS], c: char, letter: Letter) {
    if let Some(i) = slot(c) {
        table[i] = Some(letter);
        // Latin-1 keeps capitals 32 places earlier, the later blocks right before.
        let capital = if (c as u32) < 0x100 { 32 } else { 1 };
        table[i - capital] = Some(letter);
    }
}

fn letters(word: &str) -> impl Iterator<Item = Letter> {
    word.chars().map(Letter::of)
}

fn tones(word: &str) -> impl Iterator<Item = u8> {
    letters(word).map(|l| l.tone).filter(|&tone| tone != 0)
}

/// Whether each letter of `before` fits the one at the same place in `after`.
fn letters_fit(before: &str, after: &str) -> bool {
    let mut after = letters(after);
    letters(before).all(|b| after.next().is_some_and(|a| b.fits(a)))
}

pub fn is_word_break_symbol(c: char) -> bool {
    c == ' ' || c.is_ascii_digit() || c.is_ascii_punctuation()
}

/// Whether some letter has a tone or a mark, đ included.
pub fn has_any_vietnamese_rune(word: &str) -> bool {
    letters(word).any(|l| l.tone != 0 || l.has_mark())
}

pub fn has_any_vietnamese_vowel(word: &str) -> bool {
    letters(word).any(Letter::is_vowel)
}

pub fn vowel_count(word: &str) -> usize {
    letters(word).filter(|l| l.is_vowel()).count()
}

/// Puts a tone on a lower-case vowel that has none.
pub fn with_tone(vowel: char, tone: u32) -> Option<char> {
    let row = VOWELS.iter().find(|row| row[0] == vowel)?;
    row.get(usize::try_from(tone).ok()?).copied()
}

/// The lower-case word without tones, and its tones as digits.
pub(crate) fn split_tones(word: &str) -> (String, String) {
    let mut toneless = String::with_capacity(word.len());
    let mut digits = String::new();
    for letter in letters(word) {
        toneless.push(letter.toneless);
        if letter.tone != 0 {
            digits.push(char::from(b'0' + letter.tone));
        }
    }
    (toneless, digits)
}

/// The lower-case word without tones, and how many it had.
pub fn without_tones(word: &str) -> (String, usize) {
    let (toneless, digits) = split_tones(word);
    (toneless, digits.len())
}

/// Equal for spellings that differ only in where the tone sits, as hoà and hòa.
pub fn without_tone_position(word: &str) -> String {
    let (mut key, digits) = split_tones(word);
    key.push_str(&digits);
    key
}

/// The lower-case word without marks, tones kept.
pub fn without_marks(word: &str) -> String {
    letters(word)
        .map(|l| match l.tone {
            0 => l.plain,
            tone => with_tone(l.plain, tone.into()).unwrap_or(l.plain),
        })
        .collect()
}

/// The text in plain letters, case and everything else kept.
pub fn without_diacritics(text: &str) -> String {
    text.chars()
        .filter(|c| !matches!(c, '\u{300}'..='\u{36F}'))
        .map(|c| {
            let letter = Letter::of(c);
            if !letter.is_vowel() && !letter.has_mark() {
                c
            } else if c.is_uppercase() {
                letter.plain.to_ascii_uppercase()
            } else {
                letter.plain
            }
        })
        .collect()
}

/// The tone of the last letter that has one, or 0.
pub fn tone_of(word: &str) -> u8 {
    tones(word).last().unwrap_or(0)
}

pub fn only_adds_tone(before: &str, after: &str) -> bool {
    tones(before).next().is_none()
        && tones(after).next().is_some()
        && letters(before)
            .map(|l| l.toneless)
            .eq(letters(after).map(|l| l.toneless))
}

/// Whether `after` is `before` with marks, a first tone or more letters added.
pub fn only_adds_marks(before: &str, after: &str) -> bool {
    if after.chars().count() > before.chars().count() {
        return true;
    }
    let keeps_tones = tones(before).next().is_none() || tones(before).eq(tones(after));
    keeps_tones && letters_fit(before, after)
}

/// The keys typed so far, to compare with many words.
pub struct Typed<'a> {
    text: &'a str,
    has_tone: bool,
}

impl<'a> Typed<'a> {
    pub fn new(text: &'a str) -> Self {
        Self {
            text,
            has_tone: tones(text).next().is_some(),
        }
    }

    /// Whether `word` can still come out of the typed text.
    pub fn grows_into(&self, word: &str) -> bool {
        // Letters first: most words already differ at the first one.
        letters_fit(self.text, word) && (!self.has_tone || tones(self.text).eq(tones(word)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_breaks_are_ascii_only() {
        for c in [' ', '0', '9', '!', '/', '@', '`', '~'] {
            assert!(is_word_break_symbol(c), "{c:?}");
        }
        for c in ['a', 'Z', '\n', '\t', '\0', '\x7f', 'đ', '…', '\u{a0}', '٣'] {
            assert!(!is_word_break_symbol(c), "{c:?}");
        }
    }

    #[test]
    fn every_letter_is_read_in_both_cases() {
        for (row, plain) in VOWELS.iter().zip(PLAIN) {
            for (tone, &c) in row.iter().enumerate() {
                for c in [c, c.to_uppercase().next().unwrap()] {
                    let letter = Letter::of(c);
                    assert_eq!(letter.plain, plain, "{c}");
                    assert_eq!(letter.toneless, row[0], "{c}");
                    assert_eq!(usize::from(letter.tone), tone, "{c}");
                }
                assert_eq!(with_tone(row[0], tone as u32), Some(c));
            }
        }
    }

    #[test]
    fn other_characters_are_only_lowered() {
        let known: String = VOWELS.iter().flatten().chain(&['đ']).collect();
        for c in '\0'..='\u{1FFF}' {
            let lower = c.to_lowercase().next().unwrap();
            let letter = Letter::of(c);
            if !known.contains(lower) {
                assert_eq!((letter.plain, letter.toneless), (lower, lower), "{c:?}");
                assert_eq!(letter.tone, 0, "{c:?}");
            }
        }
    }

    #[test]
    fn finds_vietnamese_letters() {
        for word in ["đ", "Đ", "à", "xƯa", "Ỹ"] {
            assert!(has_any_vietnamese_rune(word), "{word}");
        }
        for word in ["", "hoa", "ñ", "ä", "a\u{301}"] {
            assert!(!has_any_vietnamese_rune(word), "{word}");
        }
    }

    #[test]
    fn counts_vowels() {
        assert_eq!(vowel_count("NGƯỜI yêu"), 6);
        assert_eq!(vowel_count("đ bcd ä"), 0);
        assert!(has_any_vietnamese_vowel("Y"));
        assert!(!has_any_vietnamese_vowel("đ"));
        assert!(!has_any_vietnamese_vowel(""));
    }

    #[test]
    fn puts_a_tone_on_toneless_vowels_only() {
        assert_eq!(with_tone('a', 2), Some('á'));
        assert_eq!(with_tone('ơ', 0), Some('ơ'));
        for (c, tone) in [('a', 6), ('a', u32::MAX), ('á', 1), ('A', 1), ('đ', 0)] {
            assert_eq!(with_tone(c, tone), None, "{c} {tone}");
        }
    }

    #[test]
    fn takes_tones_off() {
        assert_eq!(split_tones("Được"), ("đươc".into(), "5".into()));
        assert_eq!(split_tones("ÁÀ"), ("aa".into(), "21".into()));
        assert_eq!(without_tones("Tiếng"), ("tiêng".into(), 1));
        assert_eq!(without_tones(""), (String::new(), 0));
        assert_eq!(without_tone_position("hoà"), "hoa1");
        assert_eq!(without_tone_position("Hòa"), "hoa1");
    }

    #[test]
    fn takes_marks_off() {
        assert_eq!(without_marks("Đậu ƯỚT"), "dạu uót");
    }

    #[test]
    fn takes_diacritics_off() {
        let plain = without_diacritics("Tiếng Việt, ĐÀ NẴNG");
        assert_eq!(plain, "Tieng Viet, DA NANG");
        assert_eq!(without_diacritics("a\u{301}\u{36f}\u{370}"), "a\u{370}");
        assert_eq!(without_diacritics("Ñ ä \u{212A} 中\n"), "Ñ ä \u{212A} 中\n");
        // The lower case of İ starts with i.
        assert_eq!(without_diacritics("İstanbul"), "Istanbul");
    }

    #[test]
    fn last_tone_counts() {
        assert_eq!(tone_of("hòá"), 2);
        assert_eq!(tone_of("NẶNG"), 5);
        assert_eq!(tone_of("đươ"), 0);
    }

    #[test]
    fn adding_only_a_tone() {
        assert!(only_adds_tone("Hoa", "hoà"));
        assert!(only_adds_tone("phơ", "PHỚ"));
        for (before, after) in [("hoa", "hoa"), ("hò", "hó"), ("pho", "phớ"), ("ho", "hoá")] {
            assert!(!only_adds_tone(before, after), "{before} {after}");
        }
    }

    #[test]
    fn adding_only_marks() {
        for (before, after) in [
            ("hó", "hoá"),
            ("phơ", "phớ"),
            ("Duoc", "được"),
            ("hoà", "hòa"),
            ("x", "abc"),
            ("", ""),
        ] {
            assert!(only_adds_marks(before, after), "{before} {after}");
        }
        for (before, after) in [
            ("phơ", "phô"),
            ("phơ", "pho"),
            ("đẻ", "đẹ"),
            ("đẻ", "đe"),
            ("hoa", "ho"),
            ("a\u{301}", "ab"),
        ] {
            assert!(!only_adds_marks(before, after), "{before} {after}");
        }
    }

    #[test]
    fn typed_text_grows_into_words() {
        for (typed, word) in [
            ("khủy", "khuỷu"),
            ("O", "ô"),
            ("o", "Ớ"),
            ("d", "đi"),
            ("", "gì"),
            ("nguoi", "người"),
        ] {
            assert!(Typed::new(typed).grows_into(word), "{typed} {word}");
        }
        for (typed, word) in [
            ("cró", "crông"),
            ("ô", "ơ"),
            ("ô", "o"),
            ("hoa", "ho"),
            ("á", "à"),
            ("á", "áà"),
            ("đ", "d"),
        ] {
            assert!(!Typed::new(typed).grows_into(word), "{typed} {word}");
        }
    }
}
