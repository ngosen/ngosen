// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! Words a touch keyboard decodes from a swipe, put in as the word being typed.

use super::BambooEngine;

impl BambooEngine {
    /// Makes `word` the word being typed, open as if its keys were typed, without ending the
    /// sentence Đoán dấu guesses. False, changing nothing, while a word is being typed or a commit
    /// is still to be pulled, in a private field, in a legacy charset, or when `word` composes to
    /// other text.
    pub fn put_swiped(&mut self, word: &str, chosen: bool) -> bool {
        if self.bian_open().is_some()
            || word.is_empty()
            || !self.preedit_text.is_empty()
            || !self.commit_text.is_empty()
            || self.private_field
            || self.output_charset != "Unicode"
        {
            return false;
        }
        let opens = self.opens_word();
        self.rebuild_preedit(word);
        if self.preedit_text != word {
            self.preeditor.reset();
            self.preedit_text.clear();
            return false;
        }
        // Not a key, so what the last key left to take back or count ends here.
        self.forget_slips();
        self.forget_slip_undo();
        self.dropped_word.clear();
        self.tail_dropped_from.clear();
        self.expanded_from.clear();
        self.expanded_correction = false;
        self.accept_expansion();
        self.picked_from = None;
        self.pick_replaced = None;
        self.choice_counted = None;
        self.suggested.clear();
        self.fix_undoable = false;
        self.earlier_fix_undoable = false;
        self.slip_offerable = false;
        self.revertable = false;
        self.committed_now = false;
        self.erasing = None;
        self.taken_back = None;
        // The decoder's word replaces no slip of the user's.
        self.reopened_word = None;
        self.erased_word = None;
        self.erase_seen = true;
        self.word_may_start(opens);
        self.commits_swipe = Some(chosen);
        self.swipe_shown = Some(word.to_string());
        true
    }

    /// Drops the word just swiped, nothing typed into it since. Returns the preedit it showed.
    pub fn take_back_swipe(&mut self) -> Option<String> {
        let shown = self.swipe_shown.take()?;
        if self.preedit_text != shown {
            return None;
        }
        // As Backspace emptying a typed word, which commits nothing.
        self.commits_swipe = None;
        self.commit_preedit_and_reset(String::new());
        self.committed_now = false;
        Some(shown)
    }

    /// Whether the word being typed was swiped, so Đoán dấu leaves it as it is.
    pub(crate) fn swiped_open(&self) -> bool {
        self.commits_swipe.is_some()
    }
}
