// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! The suggestion box: words the one being typed may grow into, and picking one.

use bamboo_core::OutputOptions;

use super::BambooEngine;

/// How many words the box shows.
pub const SUGGESTIONS: usize = 3;

impl BambooEngine {
    /// Turns the suggestion box's words on or off for this field. Needs Đoán dấu.
    pub fn set_suggesting(&mut self, on: bool) {
        self.suggesting = on;
        self.suggested.clear();
        if let Some(d) = &mut self.diacritics {
            d.set_suggesting(on);
        }
    }

    /// Up to `SUGGESTIONS` words the word being typed may grow into, best first, in the output
    /// charset. Empty with nothing typed, in a private field, or with the box off.
    pub fn suggestions(&mut self) -> Vec<String> {
        self.suggested.clear();
        let typed = self.get_processed_string(OutputOptions::FULL_TEXT);
        if typed.is_empty() || self.private_field {
            return Vec::new();
        }
        let keys = self.raw_text().to_lowercase();
        if let Some(d) = &self.diacritics {
            self.suggested = d.suggestions(&typed, &keys, SUGGESTIONS);
        }
        self.suggested.iter().map(|w| self.encode_text(w)).collect()
    }

    /// Commits word `i` of the last `suggestions` and a space in place of the word being typed,
    /// as a chat abbreviation's text: the words after it read it, but it is never guessed or
    /// learned. The front end pulls the commit as after a key. False when there is no such word.
    pub fn pick(&mut self, i: usize) -> bool {
        let Some(word) = self.suggested.get(i).cloned() else {
            return false;
        };
        let typed = self.get_processed_string(OutputOptions::FULL_TEXT);
        self.suggested.clear();
        self.fix_undoable = false;
        self.earlier_fix_undoable = false;
        self.revertable = false;
        self.preeditor.reset();
        self.commits_macro = true;
        self.commits_abbreviation = true;
        self.commit_preedit_and_reset(format!("{word} "));
        self.picked_from = Some(typed);
        true
    }

    /// For Backspace right after a pick: takes the picked word out of Đoán dấu's run and reopens
    /// what was typed before it. Returns what the field shows from the picked word to the cursor,
    /// for the front end to replace with the reopened word. None on any later key.
    pub fn take_back_pick(&mut self) -> Option<String> {
        let typed = self.picked_from.take()?;
        let shown = self.diacritics.as_mut()?.take_back_pick()?;
        self.rebuild_preedit(&typed);
        Some(self.encode_text(&shown))
    }
}
