// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! How a word is written in small letters and capitals, and texts written the same way.

/// How the letters of a word are written. Characters without case, such as digits, count only
/// as a first character that is no capital.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LetterCase {
    Small,
    /// Also a single capital letter.
    Capitals,
    /// A capital first, then small letters only.
    Capitalized,
    /// Anything else, a word without letters too.
    Mixed,
}

impl LetterCase {
    pub(crate) fn of(word: &str) -> Self {
        let capitals = word.chars().filter(|c| c.is_uppercase()).count();
        let has_small = word.chars().any(char::is_lowercase);
        match (capitals, has_small) {
            (0, true) => Self::Small,
            (0, false) => Self::Mixed,
            (_, false) => Self::Capitals,
            (1, true) if word.starts_with(char::is_uppercase) => Self::Capitalized,
            _ => Self::Mixed,
        }
    }

    /// Whether the word is written as any word of a sentence is; other capitals may make it a name
    /// of its own.
    pub(crate) fn is_ordinary(self) -> bool {
        matches!(self, Self::Small | Self::Capitalized)
    }
}

/// Upper-cases the first letter of text written in lower case; text with capitals, such as iPhone,
/// stays as written. A letter whose upper case is several letters (ß) stays too.
pub(crate) fn capitalize_first(s: &str) -> String {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let mut upper = first.to_uppercase();
    match (upper.next(), upper.next()) {
        (Some(u), None) if !s.chars().any(char::is_uppercase) => {
            std::iter::once(u).chain(chars).collect()
        }
        _ => s.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_how_a_word_is_written() {
        for (case, words) in [
            (LetterCase::Small, &["abc", "đ", "a1", "1a"][..]),
            (LetterCase::Capitals, &["ABC", "Đ", "A1", "1A"]),
            (LetterCase::Capitalized, &["Abc", "Được", "A1b"]),
            (
                LetterCase::Mixed,
                &["", "123", "ABc", "aBc", "abC", "1Ab", "AbC"],
            ),
        ] {
            for word in words {
                assert_eq!(LetterCase::of(word), case, "{word:?}");
            }
        }
    }

    #[test]
    fn capitalizes_only_text_in_small_letters() {
        for (text, capitalized) in [
            ("", ""),
            ("được rồi", "Được rồi"),
            ("iPhone", "iPhone"),
            ("ßa", "ßa"),
            ("1a", "1a"),
        ] {
            assert_eq!(capitalize_first(text), capitalized);
        }
    }
}
