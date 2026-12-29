// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

/// Which keys type the vowels of BiAn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum BianLayout {
    #[default]
    Standard,
    /// ô on `k` and ơ on `g`, nearer the middle of the keyboard, and in turn oe on `l` and oă on
    /// `p`.
    ShortReach,
}

impl BianLayout {
    /// The key whose vowels `key` types in the standard layout, and the reverse.
    pub(super) fn vowel_key(self, key: char) -> char {
        match (self, key) {
            (Self::ShortReach, 'k') => 'l',
            (Self::ShortReach, 'l') => 'k',
            (Self::ShortReach, 'g') => 'p',
            (Self::ShortReach, 'p') => 'g',
            _ => key,
        }
    }

    /// The keys, all lowercase, that type the same in the standard layout: the second one is that
    /// of the vowels.
    pub(super) fn standard(self, keys: &str) -> String {
        let key = |(at, key)| if at == 1 { self.vowel_key(key) } else { key };
        keys.chars().enumerate().map(key).collect()
    }
}
