// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! The suggestion box: words the one being typed may grow into, and picking one.

use bamboo_core::OutputOptions;

use super::BambooEngine;
use super::diacritics::Diacritics;

/// The most words the box can show; the front end shows as many of the first ones as is set.
pub const SUGGESTIONS: usize = 6;

impl BambooEngine {
    /// Turns the suggestion box's words on or off for this field. Needs Đoán dấu.
    pub fn set_suggesting(&mut self, on: bool) {
        self.suggesting = on;
        self.suggested.clear();
        if let Some(d) = &mut self.diacritics {
            d.set_suggesting(on);
        }
    }

    /// Up to `SUGGESTIONS` words the word being typed may grow into, best first. Empty with
    /// nothing typed, in a private field, with the box off, in a legacy charset, whose text a
    /// take-back cannot rebuild, or while the field shows other than the word composed.
    pub fn suggestions(&mut self) -> Vec<String> {
        self.suggested.clear();
        let typed = self.get_processed_string(OutputOptions::FULL_TEXT);
        if typed.is_empty()
            || self.private_field
            || self.output_charset != "Unicode"
            || self.preedit_text != typed
        {
            return Vec::new();
        }
        let keys = self.raw_text().to_lowercase();
        if let Some(d) = &self.diacritics {
            self.suggested = d.suggestions(&typed, &keys, SUGGESTIONS, self.guess_style());
        }
        self.suggested.clone()
    }

    /// Commits word `i` of the last `suggestions` and a space in place of the word being typed:
    /// never guessed, and learned with its run as a word typed with marks is. The front end pulls
    /// the commit as after a key. False when there is no such word.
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
        self.commits_pick = true;
        self.commit_preedit_and_reset(format!("{word} "));
        self.picked_from = Some(typed);
        // As after a key that ends a word: what the pick made Đoán dấu change before it can go back.
        self.revertable = !self.private_field;
        self.earlier_fix_undoable =
            self.revertable && (self.diacritics.as_ref()).is_some_and(Diacritics::can_undo_earlier);
        true
    }

    /// For a closing mark typed right after a pick, which takes the place of the space the pick
    /// added: the key goes to the engine as if typed after the word. False, doing nothing, on any
    /// later key or when Đoán dấu does not hold that space.
    pub fn close_pick(&mut self, key_val: u32) -> bool {
        if self.picked_from.is_none() || !self.preedit_text.is_empty() {
            return false;
        }
        if !(self.diacritics.as_mut()).is_some_and(Diacritics::drop_space_after_last) {
            return false;
        }
        self.process_key_event(key_val, 0);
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
