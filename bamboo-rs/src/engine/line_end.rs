// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! The end of a command line as typed, to tell whether the next letters go on a name there.

/// Characters after which letters go on the same file name, option or address (`foo.ko`, `-ko`).
const NAME_JOINERS: &str = "./\\-_:@=~+#$%&*^";

/// Enough for any name still being typed.
const LONGEST: usize = 64;

/// What the field holds before the word being typed, as far back as is known; empty when nothing is.
#[derive(Clone, Debug, Default)]
pub(crate) struct LineEnd {
    text: String,
    /// Backspace went past what is known, so the character now before the cursor may be any.
    erased_past: bool,
}

impl LineEnd {
    pub(crate) fn push(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        self.erased_past = false;
        self.text.push_str(text);
        if let Some(extra) = self.text.chars().count().checked_sub(LONGEST) {
            self.text = self.text.chars().skip(extra).collect();
        }
    }

    /// Backspace took the last character.
    pub(crate) fn erase(&mut self) {
        self.text.pop();
        self.erased_past = self.text.is_empty();
    }

    pub(crate) fn clear(&mut self) {
        *self = LineEnd::default();
    }

    /// `word`, or what it was changed to, is being typed again.
    pub(crate) fn reopen(&mut self, word: &str) {
        if word.is_empty() {
            return;
        }
        let ended = (self.text).trim_end_matches(|c: char| !c.is_alphanumeric());
        let before = (ended.strip_suffix(word))
            .unwrap_or_else(|| ended.trim_end_matches(char::is_alphanumeric));
        self.text.truncate(before.len());
    }

    /// Whether letters typed now go on the name before them.
    pub(crate) fn joins(&self) -> bool {
        (self.text.chars().next_back())
            .is_some_and(|c| c.is_alphanumeric() || NAME_JOINERS.contains(c))
    }

    /// Whether they may, as after a Backspace into text typed elsewhere.
    pub(crate) fn may_join(&self) -> bool {
        self.erased_past || self.joins()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str) -> LineEnd {
        let mut line = LineEnd::default();
        line.push(text);
        line
    }

    #[test]
    fn a_word_reopened_leaves_what_came_before_it() {
        for (text, word, left) in [
            ("ls foo.ko ", "ko", "ls foo."),
            ("ls ko ", "ko", "ls "),
            ("xin chào ", "hcaof", "xin "),
            ("foo.", "foo", ""),
            ("ls foo.ko không ", "ko", "ls foo.ko "),
            ("", "ko", ""),
            ("foo ", "", "foo "),
        ] {
            let mut line = line(text);
            line.reopen(word);
            assert_eq!(line.text, left, "{text:?}");
        }
    }

    #[test]
    fn only_the_end_of_a_long_line_is_kept() {
        let line = line(&"đ".repeat(LONGEST + 9));
        assert_eq!(line.text.chars().count(), LONGEST);
    }
}
