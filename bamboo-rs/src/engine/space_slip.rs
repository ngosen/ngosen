// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! Space typed one key early or late, so a key of one word lands in the next: `truowc sddi` for
//! trước đi, `lamfv ieecj` for làm việc.

use super::nearby::chat_word_slipped;
use std::sync::Arc;

use super::{BambooEngine, KEY_SPACE, diacritics, key_char};
use crate::dry::Dry;
use crate::text::{is_word_break_symbol, only_adds_tone};
use bamboo_core::OutputOptions;

/// Keys that, typed right after the Space, go back to a word left wrong at once: Telex's tone
/// keys and `w`, which start no word of their own, and the final consonants of one key.
const KEYS_THAT_GO_BACK: &str = "sfrxjwcmnpt";

#[derive(Clone, Default)]
pub(crate) struct SpaceSlip {
    /// Keys typed right after the Space may go back to the word before it at once. Only a front
    /// end that applies `pull_field_change` after a key that commits nothing may allow it.
    pub(crate) at_once: bool,
    /// The front end cannot check the words before the cursor, so it could not take a move.
    pub(crate) off: bool,
    /// The last commit, while the keys typed since go on from it.
    last: Option<Committed>,
    /// Retyping the words moved, which must not move keys again.
    busy: bool,
    /// The change the field has not been given yet.
    change: Option<(String, String)>,
    undo: Option<Undo>,
    /// The key typed after the Space that went back to the word before at once, which may still
    /// start the word typed now, with the keys of that word before it.
    taken: Option<(char, String)>,
    /// The key Backspace put back after it moved at once: the word it starts stays as typed.
    key_put_back: Option<char>,
}

#[derive(Clone)]
struct Committed {
    /// What the commit put in the field, the Space after it included.
    text: String,
    keys: String,
    /// How many of the last keys may have been dropped as stray.
    stray_keys: usize,
    /// Typed as keys, not by a macro, a pick or a correction, and never reopened.
    typed: bool,
    /// Put back as typed after a move, so it keeps its keys.
    kept: bool,
    /// Begun by a key Backspace put back, so it stays as typed.
    begun_by_key_put_back: bool,
}

#[derive(Clone)]
struct Undo {
    /// The engine before the key that moved a key, to type that key again as it came.
    before: Arc<BambooEngine>,
    key: u32,
    state: u32,
    /// What the field shows from the first word changed to the cursor.
    shown: String,
    /// What it showed there before, up to the text the key itself committed.
    typed_before: String,
    /// Backspace may still put the move back; a field that drops the change always does.
    by_backspace: bool,
    /// The key moved as soon as it came, with nothing learned from it.
    at_once: bool,
}

/// Where each word of `text` starts.
fn word_starts(text: &str) -> Vec<usize> {
    let mut gap = true;
    let mut starts = Vec::new();
    for (i, c) in text.char_indices() {
        if !c.is_whitespace() && gap {
            starts.push(i);
        }
        gap = c.is_whitespace();
    }
    starts
}

/// The change `first` gives followed by `then`, which was made for the field as `first` left it.
fn compose(first: (String, String), then: (String, String)) -> Option<(String, String)> {
    let ((old, new), (then_old, then_new)) = (first, then);
    if let Some(before) = then_old.strip_suffix(new.as_str()) {
        return Some((before.to_string() + &old, then_new));
    }
    let kept = new.strip_suffix(then_old.as_str())?;
    Some((old, kept.to_string() + &then_new))
}

/// Whether the first word of `old` is a chat word that `new` starts with the slip of.
fn puts_chat_word_back(old: &str, new: &str) -> bool {
    let first = |text: &str| text.split(' ').next().unwrap_or_default().to_lowercase();
    chat_word_slipped(&first(new)).is_some_and(|meant| meant == first(old))
}

/// `word` with a capital first letter when `keys` begin with one.
fn cased(word: &str, keys: &str) -> String {
    if !keys.starts_with(|c: char| c.is_uppercase()) {
        return word.to_string();
    }
    let mut chars = word.chars();
    chars.next().map_or_else(String::new, |c| {
        c.to_uppercase().chain(chars).collect::<String>()
    })
}

impl BambooEngine {
    /// Whether keys typed on the wrong side of a Space go back to their word here.
    fn moves_slipped_keys(&self) -> bool {
        !self.private_field
            && !self.space_slip.off
            && !self.space_slip.busy
            && self.preeditor.input_method().name == "Telex"
            && (self.diacritics.as_ref()).is_some_and(|d| d.fixes() && !d.has_changes())
    }

    /// What the last commit typed, for keys typed next to move into or out of it.
    pub(super) fn note_committed(&mut self, text: &str, keys: &str, typed: bool) {
        // The keys end with the one that ended the word.
        let keys = keys.trim_end_matches(|c: char| !c.is_alphanumeric());
        self.space_slip.last = (!text.is_empty()).then(|| Committed {
            text: text.to_string(),
            keys: keys.to_string(),
            stray_keys: self.stray_keys,
            typed,
            // A word begun by a key put back takes no key from the next one either.
            kept: self.starts_with_key_put_back(),
            begun_by_key_put_back: self.starts_with_key_put_back(),
        });
        self.space_slip.taken = None;
        self.space_slip.key_put_back = None;
    }

    /// The keys typed next no longer go on from the last commit.
    pub(super) fn forget_committed(&mut self) {
        self.space_slip.last = None;
        // Backspace inside the word typed now leaves it the key it may share.
        if self.preedit_text.chars().count() <= 1 {
            self.space_slip.taken = None;
        }
    }

    /// The field no longer holds the words a move changed.
    pub(super) fn forget_slips(&mut self) {
        self.space_slip.last = None;
        self.space_slip.change = None;
        self.space_slip.undo = None;
        self.space_slip.taken = None;
        self.space_slip.key_put_back = None;
    }

    /// The key put back that began `text`, when it is the last commit's word.
    pub(super) fn word_put_back(&self, text: &str) -> Option<char> {
        let last = self.space_slip.last.as_ref()?;
        let word = last.text.trim_end_matches(|c: char| !c.is_alphanumeric());
        (last.begun_by_key_put_back && word == text).then(|| text.chars().next())?
    }

    /// Whether the word typed now starts with the key Backspace put back after it moved at once.
    pub(super) fn starts_with_key_put_back(&self) -> bool {
        let keys = self.raw_text();
        (self.space_slip.key_put_back).is_some_and(|key| {
            keys.chars()
                .next()
                .is_some_and(|c| c.eq_ignore_ascii_case(&key))
        })
    }

    /// The key put back, when `text` rebuilds the word it starts: emptied for its keys to be
    /// typed again, or cut short by Backspace.
    pub(super) fn key_put_back_kept_by(&self, text: &str) -> Option<char> {
        let plain = |t: &str| crate::text::without_diacritics(&t.to_lowercase());
        let same_word = text.is_empty() || plain(&self.preedit_text).starts_with(&plain(text));
        self.space_slip
            .key_put_back
            .filter(|_| same_word && self.starts_with_key_put_back())
    }

    /// Holds the word rebuilt now as one begun by a key put back: its first key stands for it.
    pub(super) fn hold_rebuilt_word(&mut self, key: Option<char>) {
        self.space_slip.key_put_back = key.map(|key| self.raw_text().chars().next().unwrap_or(key));
    }

    /// The key put back holds only for the word it starts: any other key starting a word ends it.
    pub(super) fn drop_key_put_back_unless_first(&mut self, key_val: u32, state: u32) {
        let key = key_char(key_val);
        let first =
            |put_back: &char| Self::is_valid_state(state) && key.eq_ignore_ascii_case(put_back);
        if self.preedit_text.is_empty() && !self.space_slip.key_put_back.as_ref().is_some_and(first)
        {
            self.space_slip.key_put_back = None;
        }
    }

    /// A macro of the user's own or a chat abbreviation may begin with `key`, which waits for
    /// the word to end.
    fn starts_macro(&self, key: char) -> bool {
        let own = self.macro_enabled
            && (self.macro_table.entries()).any(|(k, _)| k.to_lowercase().starts_with(key));
        own || self.shorthand.may_start_with(key)
    }

    /// Settings changed: putting a move back would bring back the old ones with it.
    pub(crate) fn forget_slip_undo(&mut self) {
        if let Some(undo) = self.space_slip.undo.as_mut() {
            undo.by_backspace = false;
        }
    }

    fn known(&self, word: &str) -> bool {
        self.dictionary.contains(&word.to_lowercase())
    }

    fn listed_apart(&self, keys: &str) -> bool {
        let keys = keys.to_lowercase();
        self.english_words.contains(&keys) || self.keep_guard.contains(&keys)
    }

    /// Whether `keys`, composing `shown`, type a word kept as typed that needs its first key:
    /// `figma`, or `sen` once the user adds it, but not the built-in `sba`, which leaves `ba`.
    fn types_kept_word(&self, keys: &str, shown: &str) -> bool {
        let Some(rest) = keys.get(1..).filter(|rest| !rest.is_empty()) else {
            return false;
        };
        [keys, shown].into_iter().any(|word| {
            let word = word.to_lowercase();
            self.is_own_word(&word)
                || self.keep_guard.contains(&word) && self.word_typed_in_full(rest).is_none()
        })
    }

    /// `types_kept_word` for keys not being typed now.
    fn would_type_kept_word(&self, keys: &str) -> bool {
        let shown = self.typing_alone().word_typed(keys).unwrap_or_default();
        self.types_kept_word(keys, &shown)
    }

    /// Whether `word` is what `keys` should have typed, `kept` when they type a word kept as typed.
    fn is_word_of(&self, word: &str, keys: &str, kept: bool) -> bool {
        let word = word.to_lowercase();
        self.word_of(keys).is_some_and(|w| w == word)
            || kept && (self.keep_guard.contains(&word) || self.is_own_word(&word))
    }

    /// The word `keys` type alone, when it is one the spelling list holds.
    fn word_of(&self, keys: &str) -> Option<String> {
        let word = self.typing_alone().word_typed(keys)?;
        self.known(&word).then_some(word)
    }

    /// `word_of` without short typing, which reads the end of `prog` as rong.
    fn word_typed_in_full(&self, keys: &str) -> Option<String> {
        let mut alone = self.typing_alone();
        alone.short_finals = false;
        alone.short_onsets = false;
        let word = alone.word_typed(keys)?;
        self.known(&word).then_some(word)
    }

    /// Whether `last` was typed as keys, one of them making a mark, that the word lists do not
    /// keep apart, and ends with one Space.
    fn typed_with_marks(&self, last: &Committed) -> bool {
        let method = self.preeditor.input_method();
        let lower_after_first = last.keys.chars().skip(1).all(|c| !c.is_uppercase());
        last.typed
            && !last.kept
            && !crate::chat_words::holds(last.text.trim_end())
            && !last.keys.is_empty()
            && last.keys.chars().all(|c| c.is_ascii_alphabetic())
            && lower_after_first
            && last.text.ends_with(' ')
            && !last.text.ends_with("  ")
            && diacritics::keys_type_marks(&last.keys, method.keys(), method.tone_keys())
            && !self.listed_apart(&last.keys)
    }

    /// The last word as the field shows it, which Đoán dấu may have changed since its commit,
    /// and the text after it.
    fn last_shown(&self) -> Option<String> {
        self.diacritics.as_ref()?.last_shown()
    }

    /// The last commit, when it is one word typed with marks that the field still shows as no
    /// word.
    fn slipped_word(&self) -> Option<&Committed> {
        let last = self.space_slip.last.as_ref()?;
        let shown = self.last_shown()?;
        let one_word = diacritics::words_of(&last.text).len() == 1;
        (one_word && !self.known(shown.trim_end()) && self.typed_with_marks(last)).then_some(last)
    }

    /// For a key that ends a word or starts one: moves a key typed on the wrong side of the Space
    /// back where it belongs, as the keys typed in the right order would have typed. Returns what
    /// `process_key_event` returns when it did.
    pub(super) fn move_slipped_key(&mut self, key_val: u32, state: u32) -> Option<bool> {
        if !Self::is_valid_state(state) || !self.moves_slipped_keys() {
            return None;
        }
        // Not Tab or Enter, which often move on or send the text before a change could follow.
        let ends_word = key_val == KEY_SPACE || is_word_break_symbol(key_char(key_val));
        if self.preedit_text.is_empty() {
            self.move_key_back_at_once(key_val)
        } else if ends_word {
            (self.give_back_key_taken_at_once(key_val, state))
                .or_else(|| self.share_key_taken_at_once(key_val, state))
                .or_else(|| self.move_key_as_word_ends(key_val, state))
        } else {
            None
        }
    }

    /// `truowc s` to `trước `: the key goes back to the word before the Space at once.
    fn move_key_back_at_once(&mut self, key_val: u32) -> Option<bool> {
        let key = key_char(key_val);
        if !self.space_slip.at_once || !KEYS_THAT_GO_BACK.contains(key) || self.starts_macro(key) {
            return None;
        }
        let last = self.slipped_word()?;
        let keys = format!("{}{key}", last.keys);
        let word = cased(&self.word_of(&keys)?, &keys) + " ";
        let typed_before = self.last_shown()?;
        let mut moved = self.clone();
        moved.space_slip.busy = true;
        // Nothing is learned from the words moved until the field shows them.
        let dry = Dry::enter();
        if !moved.diacritics_mut()?.drop_last_word() || moved.type_word(&keys) != word {
            return None;
        }
        drop(dry);
        moved.commit_text.clear();
        moved.space_slip.busy = false;
        moved.space_slip.taken = Some((key, last.keys.clone()));
        moved.space_slip.change = Some((typed_before.clone(), word.clone()));
        moved.space_slip.undo = Some(Undo {
            before: Arc::new(self.clone()),
            key: key_val,
            state: 0,
            shown: word,
            typed_before,
            by_backspace: true,
            at_once: true,
        });
        *self = moved;
        Some(true)
    }

    /// Whether `keys` type a syllable with no tone that no word list holds, but one tone key
    /// more types a word that reads at least as well after `kept`, the word before as it stays,
    /// as the word left without the first key reads after `moved`, the word before with it:
    /// `rooi` for rồi after hieeu, not `sem` for sém after truowc.
    fn lacks_only_a_tone(&self, kept: &str, moved: &str, keys: &str) -> bool {
        let Some(d) = self
            .diacritics
            .as_ref()
            .filter(|_| self.word_of(keys).is_none())
        else {
            return false;
        };
        let composed = self
            .typed_alone(keys.chars())
            .get_processed_str(OutputOptions::LOWER_CASE);
        let weight =
            |before: &str, word: &str| d.weight_after(&before.trim_end().to_lowercase(), word);
        let Some(best) = ("sfrxj".chars())
            .filter_map(|tone| self.word_of(&format!("{keys}{tone}")))
            .filter(|word| only_adds_tone(&composed, word))
            .map(|word| weight(kept, &word))
            .reduce(f64::max)
        else {
            return false;
        };
        (keys.get(1..).and_then(|rest| self.word_of(rest)))
            .is_none_or(|rest| best >= weight(moved, &rest))
    }

    /// `hieeu rooi ` stays so, not `hiểu ôi `: the key that went back at once returns to the word
    /// after it, which only lacks a tone with it.
    fn give_back_key_taken_at_once(&mut self, key_val: u32, state: u32) -> Option<bool> {
        let (key, before) = self.space_slip.taken.clone()?;
        let keys = format!("{key}{}", self.raw_text());
        let typed_before = self.last_shown()?;
        if !keys.chars().all(|c| c.is_ascii_lowercase())
            || self.would_type_kept_word(&keys)
            || !self.lacks_only_a_tone(
                &self.typing_alone().word_typed(&before)?,
                &typed_before,
                &keys,
            )
        {
            return None;
        }
        let dry = Dry::enter();
        let mut plain = self.clone();
        plain.space_slip.busy = true;
        plain.handle_key_event(key_val, state);
        drop(dry);
        // Only a key that ends the word, and not into a macro or an abbreviation.
        let expanded = |e: &BambooEngine| e.last_commit_macro || e.last_commit_abbreviation;
        if plain.commit_text.is_empty() || expanded(&plain) {
            return None;
        }
        // The word before comes back as its keys type it alone, not as a macro, checked on a
        // trial so nothing is learned from a replay that is dropped.
        let as_alone = cased(&self.typing_alone().word_typed(&before)?, &before) + " ";
        let before = Some(before);
        let dry = Dry::enter();
        let (trial, trial_before, trial_commit, _) =
            self.retyped(&before, &keys, key_val, state)?;
        drop(dry);
        if expanded(&trial) || trial_before != as_alone {
            return None;
        }
        let (mut back, word_before, commit, used) = self.retyped(&before, &keys, key_val, state)?;
        if (&word_before, &commit) != (&trial_before, &trial_commit) {
            return None;
        }
        let as_typed = plain.commit_text;
        back.commit_text = as_typed.clone();
        back.space_slip.busy = false;
        back.space_slip.change = Some((
            typed_before.clone() + &as_typed,
            word_before.clone() + &commit,
        ));
        back.space_slip.undo = Some(Undo {
            before: Arc::new(self.clone()),
            key: key_val,
            state,
            shown: word_before + &commit,
            typed_before,
            by_backspace: false,
            at_once: false,
        });
        *self = back;
        Some(used)
    }

    /// `hieeu rooif ` to `hiểu rồi `: the key that went back at once also starts the word after
    /// it, as the word before was left wrong without it.
    fn share_key_taken_at_once(&mut self, key_val: u32, state: u32) -> Option<bool> {
        let key = self.space_slip.taken.as_ref()?.0;
        let keys = format!("{key}{}", self.raw_text());
        let kept = self.would_type_kept_word(&keys);
        if !keys.chars().all(|c| c.is_ascii_lowercase()) || !kept && self.listed_apart(&keys) {
            return None;
        }
        let typed_before = self.last_shown()?;
        if !kept && !self.reads_better(typed_before.trim_end(), &keys, &keys[1..]) {
            return None;
        }
        let dry = Dry::enter();
        let mut plain = self.clone();
        plain.space_slip.busy = true;
        plain.handle_key_event(key_val, state);
        let (trial, _, trial_commit) = self.shared_with(&keys, key_val, state)?;
        drop(dry);
        let expanded = |e: &BambooEngine| e.last_commit_macro || e.last_commit_abbreviation;
        let trial_word = trial_commit.trim_end_matches(|c: char| !c.is_alphabetic());
        if expanded(&plain) || expanded(&trial) || !self.is_word_of(trial_word, &keys, kept) {
            return None;
        }
        // Typed again for real once it passed, so a key that ends the run learns it once.
        let (mut shared, used, commit) = self.shared_with(&keys, key_val, state)?;
        if commit != trial_commit {
            return None;
        }
        let as_typed = plain.commit_text;
        shared.commit_text = as_typed.clone();
        shared.space_slip.busy = false;
        shared.space_slip.change = Some((
            typed_before.clone() + &as_typed,
            typed_before.clone() + &commit,
        ));
        shared.space_slip.undo = Some(Undo {
            before: Arc::new(self.clone()),
            key: key_val,
            state,
            shown: typed_before.clone() + &commit,
            typed_before,
            by_backspace: true,
            at_once: false,
        });
        *self = shared;
        Some(used)
    }

    /// A copy with the word being typed typed again as `keys`, then the key: the copy, whether it
    /// took the key, and the key's commit. That word is not learned until the field shows it.
    fn shared_with(
        &self,
        keys: &str,
        key_val: u32,
        state: u32,
    ) -> Option<(BambooEngine, bool, String)> {
        let mut shared = self.clone();
        shared.space_slip.busy = true;
        shared.drop_word_being_typed();
        shared.diacritics_mut()?.not_sure_of_next(1);
        for c in keys.chars() {
            shared.handle_key_event(c as u32, 0);
        }
        let used = shared.handle_key_event(key_val, state);
        let commit = shared.commit_text.clone();
        Some((shared, used, commit))
    }

    /// `nguoif wddi ` to `người đi `, `lamfv ieecj ` to `làm việc `: once the word after the
    /// Space ends and is no word, the key on the wrong side moves when that makes both words.
    fn move_key_as_word_ends(&mut self, key_val: u32, state: u32) -> Option<bool> {
        let last = self.space_slip.last.clone()?;
        if !self.typed_with_marks(&last) {
            return None;
        }
        let keys = self.raw_text();
        let kept = self.types_kept_word(&keys, &self.get_preedit_string());
        if !keys.chars().all(|c| c.is_ascii_lowercase())
            || !kept && self.listed_apart(&keys)
            || crate::chat_words::holds(&self.preedit_text)
        {
            return None;
        }
        // A word typed right keeps its letters: only the word after it could tell `đất trung du`
        // from `đất rung lên`.
        let typed_right = kept || self.known(&self.preedit_text) || self.word_of(&keys).is_some();
        let (before, after) = if typed_right {
            self.shared_split(&last, &keys)?
        } else {
            self.slip_split(&last, &keys)?
        };
        let typed_before = self.last_shown()?;
        let dry = Dry::enter();
        let (trial, word_before, commit, _) = self.retyped(&before, &after, key_val, state)?;
        let word_after = commit.trim_end_matches(|c: char| !c.is_alphabetic());
        let word_meant = |keys: &String| self.word_of(keys).map(|w| w + " ");
        let before_fits = (before.as_ref())
            .is_none_or(|b| word_meant(b).is_some_and(|w| w == word_before.to_lowercase()));
        if !self.is_word_of(word_after, &after, kept) || !before_fits {
            return None;
        }
        // The field gets the key's own commit, so it keeps the words as typed when it cannot
        // take the change.
        let mut plain = self.clone();
        plain.space_slip.busy = true;
        plain.handle_key_event(key_val, state);
        drop(dry);
        // A macro or an abbreviation the key expanded is what the user asked for.
        let expanded = |e: &BambooEngine| e.last_commit_macro || e.last_commit_abbreviation;
        if expanded(&plain) || expanded(&trial) {
            return None;
        }
        // Typed again for real, so a key that ends the run still learns the words around them.
        let tried = (word_before, commit);
        let (mut moved, word_before, commit, used) =
            self.retyped(&before, &after, key_val, state)?;
        if (&word_before, &commit) != (&tried.0, &tried.1) {
            return None;
        }
        let as_typed = plain.commit_text;
        moved.commit_text = as_typed.clone();
        moved.space_slip.busy = false;
        moved.space_slip.change = Some((
            typed_before.clone() + &as_typed,
            word_before.clone() + &commit,
        ));
        moved.space_slip.undo = Some(Undo {
            before: Arc::new(self.clone()),
            key: key_val,
            state,
            shown: word_before + &commit,
            typed_before,
            by_backspace: true,
            at_once: false,
        });
        *self = moved;
        Some(used)
    }

    /// A copy with the word committed last and the one being typed typed again as `before` and
    /// `after`, then the key: the copy, the word before, the key's commit, and whether it took
    /// the key. The two words are not learned until the field shows them.
    fn retyped(
        &self,
        before: &Option<String>,
        after: &str,
        key_val: u32,
        state: u32,
    ) -> Option<(BambooEngine, String, String, bool)> {
        let mut moved = self.clone();
        moved.space_slip.busy = true;
        moved.drop_word_being_typed();
        let diacritics = moved.diacritics_mut()?;
        if !diacritics.drop_last_word() {
            return None;
        }
        diacritics.not_sure_of_next(1 + usize::from(before.is_some()));
        // Of a commit the dropped tail split, only the second word changes.
        let word_before = before
            .as_ref()
            .map_or_else(String::new, |keys| moved.type_word(keys));
        for c in after.chars() {
            moved.handle_key_event(c as u32, 0);
        }
        let used = moved.handle_key_event(key_val, state);
        let commit = moved.commit_text.clone();
        Some((moved, word_before, commit, used))
    }

    /// Where the Space between the last commit and `keys` belongs: the keys of the word before
    /// it, or None when that word stays as the field shows it, and the keys after it. Only one
    /// move may make two words.
    fn slip_split(&self, last: &Committed, keys: &str) -> Option<(Option<String>, String)> {
        let words = diacritics::words_of(&last.text);
        let slipped = self.slipped_word().is_some();
        let mut moves = Vec::new();
        if words.len() == 1 && !keys.is_empty() {
            let before = format!("{}{}", last.keys, &keys[..1]);
            // A key that leaves a right word as it is, as `w` after người, may go back to it too.
            let shown = self
                .last_shown()
                .unwrap_or_default()
                .trim_end()
                .to_lowercase();
            let keeps_word = || self.word_of(&before).is_some_and(|w| w == shown);
            // A word that only lacks its tone, as `rooi` for rồi, keeps its first key.
            let fixed = self.word_of(&before).unwrap_or_default();
            if (slipped || keeps_word()) && !self.lacks_only_a_tone(&shown, &fixed, keys) {
                moves.push((Some(before), keys[1..].to_string()));
            }
        }
        if last.keys.len() > 1 {
            let at = last.keys.len() - 1;
            let (before, moved) = last.keys.split_at(at);
            let after = format!("{moved}{keys}");
            // A dropped tail made a word of the last key: only that word changes.
            let tail_split = words.len() == 2
                && words[1] == moved
                && self
                    .word_of(before)
                    .is_some_and(|w| w == words[0].to_lowercase());
            if let Some(before) = self.keys_without_stray(last) {
                moves.push((Some(before), after));
            } else if slipped {
                moves.push((Some(before.to_string()), after));
            } else if tail_split {
                moves.push((None, after));
            }
        }
        let mut fits = moves.into_iter().filter(|(before, after)| {
            !after.is_empty()
                && before.as_deref().is_none_or(|b| self.word_of(b).is_some())
                && self.word_of(after).is_some()
        });
        let fit = fits.next()?;
        fits.next().is_none().then_some(fit)
    }

    /// The keys of the last word without the stray ones dropped after it, when the field shows it
    /// so.
    fn keys_without_stray(&self, last: &Committed) -> Option<String> {
        let at = (last.keys.len().checked_sub(last.stray_keys)).filter(|_| last.stray_keys > 0)?;
        let keys = last.keys.get(..at)?;
        let shown = self.last_shown()?.trim_end().to_lowercase();
        (self.word_of(keys)? == shown).then(|| keys.to_string())
    }

    /// Whether the word `keys` type, as typed, reads about as well after `before` as the one
    /// `rest` types alone, when that is a word too: a letter goes only for a clear win.
    fn reads_better(&self, before: &str, keys: &str, rest: &str) -> bool {
        let (Some(word), Some(d)) = (self.word_of(keys), self.diacritics.as_ref()) else {
            return false;
        };
        let Some(alone) = self.word_of(rest) else {
            return true;
        };
        let before = before.to_lowercase();
        const CLEAR_WIN: f64 = 2.0;
        d.weight_after(&before, &word) * CLEAR_WIN >= d.weight_after(&before, &alone)
    }

    /// `truowc sau `: the word before was left wrong and takes the first key of the word after
    /// as its own too, which stays as typed.
    fn shared_split(&self, last: &Committed, keys: &str) -> Option<(Option<String>, String)> {
        let first = keys.chars().next()?;
        if self.slipped_word().is_none() || first == 'w' || !KEYS_THAT_GO_BACK.contains(first) {
            return None;
        }
        let before = format!("{}{first}", last.keys);
        self.word_of(&before)?;
        Some((Some(before), keys.to_string()))
    }

    /// Types `keys` and a Space as a word of its own, returning what that committed.
    fn type_word(&mut self, keys: &str) -> String {
        for c in keys.chars() {
            self.handle_key_event(c as u32, 0);
        }
        self.handle_key_event(KEY_SPACE, 0);
        std::mem::take(&mut self.commit_text)
    }

    pub(super) fn drop_word_being_typed(&mut self) {
        self.preedit_text.clear();
        self.preeditor.reset();
        self.settled_keys = 0;
        self.settled_word.clear();
        self.broken_short_word = None;
        self.kept_before_own = None;
        self.kept = None;
        self.unmarked = None;
        self.keys_by_context = false;
        self.keep_marks_until_next_key = false;
        self.keep_keys_until_next_key = false;
    }

    /// The change a moved key made, for `pull_field_change` to give before Đoán dấu's.
    pub(super) fn take_slip_change(
        &mut self,
        then: Option<(String, String)>,
    ) -> Option<(String, String)> {
        let Some(first) = self.space_slip.change.take() else {
            return then;
        };
        let Some(composed) = then.and_then(|then| compose(first.clone(), then)) else {
            return Some(first);
        };
        // Backspace checks the words moved as the field will show them.
        if let Some(undo) = self.space_slip.undo.as_mut() {
            // The moved key made the next word put a chat word back: undone, it is no reason to.
            let earlier = (composed.0.strip_suffix(first.0.as_str()))
                .filter(|earlier| puts_chat_word_back(earlier, &composed.1));
            if let Some(earlier) = earlier {
                undo.shown.clone_from(&composed.1);
                undo.typed_before.insert_str(0, earlier);
                return Some(composed);
            }
            let starts = word_starts(&composed.1);
            if let Some(&at) = (starts.len().checked_sub(word_starts(&undo.shown).len()))
                .and_then(|k| starts.get(k))
            {
                undo.shown = composed.1[at..].to_string();
            }
        }
        Some(composed)
    }

    /// Whether the last key moved a key across a Space, with the change still to pull.
    pub fn space_slip_moved(&self) -> bool {
        self.has_slip_change()
    }

    pub(super) fn has_slip_change(&self) -> bool {
        self.space_slip.change.is_some()
    }

    /// Ends the time Backspace can put back what the last key moved.
    pub(super) fn settle_slip(&mut self) {
        self.space_slip.undo = None;
    }

    /// The field kept the words a move would have changed: the keys go back to where they were
    /// typed, to stay so.
    /// Returns whether the key had moved at once: it is then typed again as if it had not, and
    /// may still move once the next word ends.
    pub(super) fn slip_not_shown(&mut self) -> bool {
        let Some(undo) = self.space_slip.undo.take() else {
            return false;
        };
        if !undo.at_once {
            self.space_slip.undo = Some(undo);
            self.space_slip.change = None;
            let _ = self.put_slip_back();
            return false;
        }
        let mut back = (*undo.before).clone();
        back.space_slip.off = self.space_slip.off;
        back.take_field_settings(self);
        back.space_slip.at_once = false;
        back.process_key_event(undo.key, undo.state);
        back.space_slip.at_once = self.space_slip.at_once;
        *self = back;
        true
    }

    /// What the field shows from the first word `undo_space_slip` would put back to the cursor,
    /// for the front end to check first.
    pub fn space_slip_shown(&self) -> Option<&str> {
        let undo = self.space_slip.undo.as_ref().filter(|u| u.by_backspace)?;
        (!self.has_field_change()).then_some(undo.shown.as_str())
    }

    /// For Backspace right after a key that moved a key across a Space: puts the words back as
    /// typed, to stay so. Returns what the field shows from the first word changed to the
    /// cursor, and what to show there instead; the key that moved is then typed again.
    pub fn undo_space_slip(&mut self) -> Option<(String, String)> {
        if self.has_field_change() || !self.space_slip.undo.as_ref()?.by_backspace {
            return None;
        }
        self.put_slip_back()
    }

    /// Takes what the front end last said of the field, which may be newer than a saved engine.
    fn take_field_settings(&mut self, now: &BambooEngine) {
        self.dot_joins_words = now.dot_joins_words;
        self.set_in_shell(now.in_shell);
        let same = match (&self.shell_fixing, &now.shell_fixing) {
            (Some(old), Some(new)) => Arc::ptr_eq(old, new),
            (None, None) => true,
            _ => false,
        };
        if !same {
            let fixing = now.shell_fixing.clone().zip(now.shell_learning.clone());
            self.set_shell_fixing(fixing);
        }
    }

    fn put_slip_back(&mut self) -> Option<(String, String)> {
        let undo = self.space_slip.undo.take()?;
        let mut back = (*undo.before).clone();
        // Whether keys move is the front end's to say, as it says now.
        back.space_slip.off = self.space_slip.off;
        back.take_field_settings(self);
        back.space_slip.at_once = self.space_slip.at_once;
        if let Some(last) = back.space_slip.last.as_mut() {
            last.kept = true;
        }
        back.space_slip.busy = true;
        {
            // The words around were learned when the key first came.
            let _dry = Dry::enter();
            back.process_key_event(undo.key, undo.state);
        }
        back.space_slip.busy = false;
        back.space_slip.key_put_back = undo.at_once.then(|| key_char(undo.key));
        // Guesses from here on would change the words put back.
        if let Some(d) = back.diacritics_mut() {
            d.drop_run();
        }
        let commit = std::mem::take(&mut back.commit_text);
        back.space_slip.undo = None;
        *self = back;
        Some((undo.shown, undo.typed_before + &commit))
    }
}
