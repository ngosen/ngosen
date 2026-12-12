// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! A word that starts with `/`, such as a chat command or a path, typed as it is: the Linux
//! addon's "Type a word that starts with / as is".

use super::Key;

/// Where the keys stand against a word that starts with `/`.
#[derive(Clone, Copy, Debug)]
pub(super) struct RawWord {
    /// The keys typed into the word after its `/`, while one is being typed.
    typed: Option<usize>,
    /// The last key ended a word, so a `/` now starts one.
    at_word_start: bool,
    /// Nothing typed since the field was new, so Backspace there deleted none of the user's text.
    typed_since_new: bool,
}

/// What `RawWord::step` makes of a key.
pub(super) enum Step {
    /// The key goes to the app as typed.
    PassOn,
    /// The `/` starts a word, which goes to the app as typed.
    Start,
    /// The engine types the key.
    Type,
}

fn continues_word(c: char) -> bool {
    c > ' ' && c < '\u{7f}'
}

fn ends_word(key: Key) -> bool {
    matches!(key, Key::Char(' ' | '\t') | Key::Enter)
}

/// May come before the `/` of a path or command: `./x`, `../x`, `~/x`, `` `/cost` ``, `(/x)`.
fn leads_word(key: Key) -> bool {
    matches!(key, Key::Char('.' | '~' | '`' | '(' | '"' | '\''))
}

impl RawWord {
    pub(super) fn new() -> RawWord {
        RawWord {
            typed: None,
            at_word_start: true,
            typed_since_new: false,
        }
    }

    /// The cursor moved, to where a `/` starts a word only if `at_word_start`.
    pub(super) fn moved(&mut self, at_word_start: bool) {
        self.typed = None;
        self.at_word_start = at_word_start;
    }

    /// Takes `key`; `in_word` says the engine is typing a word, inside which a `/` is Vietnamese
    /// text, as in `và/hoặc`.
    pub(super) fn step(&mut self, key: Key, in_word: bool) -> Step {
        if let Some(typed) = self.typed {
            match key {
                Key::Backspace if typed == 0 => self.typed = None,
                Key::Backspace => self.typed = Some(typed - 1),
                Key::Char(c) if continues_word(c) => self.typed = Some(typed + 1),
                _ => {
                    self.typed = None;
                    self.at_word_start = ends_word(key);
                    return Step::Type;
                }
            }
            self.typed_since_new = true;
            return Step::PassOn;
        }
        if key == Key::Char('/') && !in_word && self.at_word_start {
            self.typed = Some(0);
            self.typed_since_new = true;
            return Step::Start;
        }
        if key != Key::Backspace || self.typed_since_new {
            self.at_word_start = ends_word(key) || (self.at_word_start && leads_word(key));
            self.typed_since_new = true;
        }
        Step::Type
    }
}
