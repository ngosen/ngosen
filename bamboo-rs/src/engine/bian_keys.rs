// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! BiAn inside the engine: its keys skip everything that reads Telex keys.

use std::sync::Arc;

use super::bian::Spelling;
use super::bian::hints::hint;
use super::bian::typing::Typing;
use super::{BambooEngine, Dictionary, KEY_BACKSPACE, input_method_by_name};
use crate::macro_table::MacroTable;

impl BambooEngine {
    pub fn new_bian(dictionary: Arc<Dictionary>, macro_table: Arc<MacroTable>) -> Self {
        let telex = Self::new(input_method_by_name("Telex"), dictionary, macro_table);
        Self {
            bian: Some(Typing::default()),
            ..telex
        }
    }

    /// The BiAn word while BiAn reads the keys, not Telex for one word.
    pub(super) fn bian_open(&self) -> Option<&Typing> {
        self.bian.as_ref().filter(|bian| !bian.telex)
    }

    /// What to type next, for the box next to the cursor; empty while Telex has the word.
    pub fn bian_hint(&self) -> String {
        let spelling = Spelling {
            tone_style: self.preeditor.config().tone_style(),
            y: false,
        };
        (self.bian_open()).map_or_else(String::new, |bian| hint(bian.keys(), spelling))
    }

    pub(super) fn bian_key(&mut self, key_val: u32, state: u32) -> bool {
        let spelling = Spelling {
            tone_style: self.preeditor.config().tone_style(),
            y: false,
        };
        let Some(bian) = self.bian.as_mut() else {
            return false;
        };
        let step = bian.key(key_val, !Self::is_valid_state(state), spelling);
        let preedit = bian.preedit();
        self.preedit_text = self.encode_text(&preedit);
        if key_val != KEY_BACKSPACE {
            self.commit_text = step.commit;
        }
        self.bian_change = step.change;
        step.used
    }

    pub(super) fn finish_bian(&mut self) {
        if let Some(bian) = self.bian.as_mut() {
            self.commit_text = bian.preedit();
            bian.clear();
        }
        self.preedit_text.clear();
    }

    /// Returns whether BiAn had the word, leaving nothing of it for Telex to reset.
    pub(super) fn forget_bian(&mut self) -> bool {
        self.bian_change = None;
        let Some(bian) = self.bian.as_mut() else {
            return false;
        };
        let telex = bian.telex;
        bian.clear();
        if !telex {
            self.preedit_text.clear();
            self.commit_text.clear();
        }
        !telex
    }

    pub fn bian_words(&self) -> String {
        self.bian_open()
            .and_then(Typing::joined)
            .map_or_else(String::new, |(keys, text)| {
                format!("{keys}\t{}", self.encode_text(&text))
            })
    }

    pub fn type_telex_word(&mut self) {
        if let Some(bian) = self.bian.as_mut() {
            *bian = Typing::in_telex(true);
        }
    }

    /// A key of the one word typed in Telex, after which BiAn reads the keys again.
    pub(super) fn telex_word_key(&mut self, key_val: u32, state: u32) -> Option<bool> {
        self.bian.take()?;
        let used = self.process_key_event(key_val, state);
        self.bian = Some(Typing::in_telex(self.commit_text.is_empty()));
        Some(used)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::KEY_RETURN;

    /// The field after `keys`, with `<` for Backspace and `^` for the next word in Telex.
    fn field(keys: &str) -> String {
        let mut engine = BambooEngine::new_bian(Arc::default(), Arc::default());
        let mut text = String::new();
        for c in keys.chars() {
            if c == '^' {
                engine.type_telex_word();
                continue;
            }
            let key = match c {
                '<' => KEY_BACKSPACE,
                '\n' => KEY_RETURN,
                c => c as u32,
            };
            let before = engine.preedit_text.clone();
            let used = engine.process_key_event(key, 0);
            let commit = engine.pull_commit();
            if let Some((old, new)) = engine.pull_field_change() {
                text.push_str(&commit);
                assert!(text.ends_with(&old), "{text:?} should end with {old:?}");
                text.truncate(text.len() - old.len());
                text.push_str(&new);
            } else {
                text.push_str(&commit);
            }
            if !commit.is_empty() {
                engine.end_word();
            } else if !used && c != '<' {
                assert_eq!(before, "", "{keys:?} lost its word");
            }
            match c {
                '<' if !used => drop(text.pop()),
                '<' => {}
                c if !used => text.push(c),
                _ => {}
            }
        }
        text + &engine.preedit_text
    }

    #[test]
    fn hints_at_the_keys_that_lead_to_words() {
        let after = |keys: &str| {
            let mut engine = BambooEngine::new_bian(Arc::default(), Arc::default());
            for c in keys.chars() {
                engine.process_key_event(c as u32, 0);
            }
            engine.bian_hint().replace(['\u{2}', '\u{3}'], "")
        };
        assert_eq!(after("Vvt"), "Kết chữ\ns Viết    j Việt");
        assert!(after("").contains("o th (thế)"));
        assert!(after("v").contains("v iê (việc)"));
        assert!(after("kl").contains("g ng (không)"));
        assert!(after("kl").contains("Hoặc kết chữ ngay\ncách khô    s khố"));
        assert!(after("vvq").contains("không ra chữ nào"));
    }

    #[test]
    fn types_words_with_the_space_after_a_tone_added() {
        for (keys, want) in [
            ("vvt", "viêt"),
            ("vvtj", "việt "),
            ("vvtj ", "việt "),
            ("vvtj ,", "việt,"),
            ("klg , vvtj", "không, việt "),
            ("klg !", "không !"),
            ("klg  .", "không  ."),
            ("klg . ", "không. "),
            ("git add .", "git add ."),
            ("vvtj (", "việt ("),
            ("vvtj(", "việt ("),
            ("vvtjn", "việt n"),
            ("vvtjnam ", "việt nam "),
            ("Vvtj Nam ", "Việt Nam "),
            ("vvtj.", "việt."),
            ("vvtj, klg ", "việt, không "),
            ("vvtj\n", "việt \n"),
            ("j\n", "gì\n"),
            ("vvtj5 ", "việt 5 "),
            ("5 ", "5 "),
            ("github ", "github "),
            ("vvt ", "vvt "),
        ] {
            assert_eq!(field(keys), want, "{keys:?}");
        }
    }

    #[test]
    fn backspace_takes_one_key() {
        for (keys, want) in [
            ("klg<", "khô"),
            ("klg<<<", ""),
            ("klg<<<<", ""),
            ("vvtjn<", "việt "),
            ("vvtjn<<", "việt"),
            ("vvtjn<l", "việt l"),
            ("vvtj<", "việt"),
            ("vvtj<<", "việ"),
        ] {
            assert_eq!(field(keys), want, "{keys:?}");
        }
    }

    #[test]
    fn puts_back_a_known_english_word() {
        for (keys, want) in [
            ("tes", "té "),
            ("test", "té t"),
            ("test ", "test "),
            ("docs ", "docs "),
            ("Test.", "Test."),
            ("abstract\n", "abstract\n"),
            ("tes ", "té "),
        ] {
            assert_eq!(field(keys), want, "{keys:?}");
        }
    }
}
