// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! Đoán dấu for one field: the run of words since it started, guessed by the personal dictionary
//! every field shares, and the changes the front end applies to what the field shows.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, Weak};

use bamboo_core::advanced::{EffectType, Rule};
use timsen::{
    Change, Completer, Dictionary, FIX_MARGIN, FixScoring, Held, NEARBY_SHARE, Nearby,
    RAW_CONFIDENCE, Reach, Run, Table, ToneStyle, shows_keys_at, stored_spelling,
};

use super::learned_lists::{CORRECTED_AFTER, LearnedLists, Part, could_be_corrected};
use super::nearby::{BESIDE_BONUS, BESIDE_BONUS_MARGIN, ChatSlip, WordNear, chat_word_slipped};
use super::offered;
use super::recency::Recency;
use crate::dry::is_dry;
use crate::syllable::misspells_syllable;
use crate::text::{
    has_any_vietnamese_rune, has_any_vietnamese_vowel, only_adds_tone, tone_of, without_diacritics,
};

/// How often a word without marks that nothing knows is typed and left alone before it is learned
/// as meant.
const MEANT_AFTER: u8 = 2;
/// Below this count a table word that is no syllable is rare enough that typing it by hand says
/// the user means it, as a name the corpora barely hold.
const RARE_TABLE_COUNT: f64 = 1000.0;
/// How many times a fixed word is put back as typed before it is learned so, unless set otherwise:
/// Backspace right after a fix may just be deleting the word.
const KEPT_AFTER: u8 = 2;
/// What the counts of the learned words the table lacks may add up to before they are halved: a
/// slip left alone fades, while a word typed on is learned again.
pub const NEW_WORDS_CAP: u64 = 260;

/// The dictionary every field shares, fading the words the table lacks past `NEW_WORDS_CAP`.
pub fn fading(mut dictionary: timsen::Dictionary) -> timsen::Dictionary {
    dictionary.set_fade(Some(NEW_WORDS_CAP));
    dictionary
}

/// The confidence under which the revert key's `RevertScope::Unsure` counts a guess as unsure.
/// Wrong guesses often score above 0.9, so a lower bar leaves them in place.
const UNSURE: f64 = 0.99;

/// Keys that spell an English word show as typed once the table finds them the likelier reading:
/// test alone stays test, while cais rest still gives cái rét.
const ENGLISH_SHARE: f64 = 0.5;

/// How many of the run's last words the box reads with marks: it looks back two, and the rest
/// steer their reading.
const READ_BACK: usize = 6;

/// How likely the first word after a space must be for the box to show before a letter: below
/// it the box mostly offers words the user did not mean.
const NEXT_SURE: f64 = 0.2;

/// How likely the word after a run's first word must be for the box to offer the name the two make.
const PAIR_SURE: f64 = 0.4;

/// How likely a phrase's second word must be after its first: low, since a phrase takes a row
/// of its own and a wrong one is passed over, not committed.
const PHRASE_NEXT: f64 = 0.08;

/// How likely a phrase's third word must be after the two before it.
const PHRASE_THIRD: f64 = 0.3;

/// Runs whose guesses left alone can wait to be learned; past that the oldest is learned.
pub(crate) const MAX_LEFT_RUNS: usize = 16;

/// Which of the words Đoán dấu changed in the run the revert key puts back as typed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RevertScope {
    /// All of them.
    Run,
    /// Those among the last words of the run, this many.
    LastWords(usize),
    /// Those it fixed, and those it guessed with a confidence under `UNSURE`.
    Unsure,
}

/// Words Đoán dấu marked that the user left so, `None` for the others of their run, with the
/// learning epoch and forget count of that run.
#[derive(Clone)]
struct LeftGuesses {
    words: Vec<Option<String>>,
    epoch: u64,
    forgets: u64,
}

/// Words the revert key put back as typed, with what Đoán dấu showed from the first to the last.
#[derive(Clone)]
struct Reverted {
    held: Vec<Held>,
    first: usize,
    guessed: Vec<String>,
}

/// A word start no learning epoch or forget count matches.
const BEFORE_ANY: (u64, u64) = (u64::MAX, u64::MAX);

/// Whether keys hold a mark key after a vowel, as those of a word the engine took back do.
fn carries_mark_key(keys: &str) -> bool {
    let vowel = keys.find(|c: char| "aeiouyAEIOUY".contains(c));
    vowel.is_some_and(|i| keys[i..].contains(|c: char| "sfrxjwSFRXJW".contains(c)))
}

/// Whether a word could be meant as typed: plain letters, neither one alone nor a long string.
/// Whether `word` cannot be read as one Vietnamese syllable, as `gpt` or `vscode`.
pub(crate) fn no_syllable(word: &str) -> bool {
    !has_any_vietnamese_vowel(word) || misspells_syllable(word)
}

/// Whether `word` is a word of `table` that is no syllable and the table barely holds.
pub(crate) fn rare_in(table: &timsen::Table, word: &str) -> bool {
    let count = table.count(word);
    count > 0.0 && count < RARE_TABLE_COUNT && no_syllable(word)
}

fn could_be_meant(word: &str) -> bool {
    (2..=10).contains(&word.len()) && word.bytes().all(|b| b.is_ascii_alphabetic())
}

/// Word `typed` was reopened and committed again as `meant`: counted as a correction when the two
/// are a slip or two apart, or `near` says the keys of `typed` slipped from `meant`, and only
/// `meant` is a word in `spelling`.
pub(crate) fn typed_over(
    learning: &Learning,
    spelling: &super::Dictionary,
    typed: &str,
    meant: &str,
    near: bool,
) {
    let (typed, meant) = (typed.to_lowercase(), meant.to_lowercase());
    let (from, to) = (without_diacritics(&typed), without_diacritics(&meant));
    let slips = slips_apart(&from, &to);
    let corrects = could_be_corrected(&typed)
        && could_be_corrected(&meant)
        && !spelling.contains(&typed)
        && spelling.contains(&meant)
        && (near
            || slips > 0
                && slips <= 2
                && slips * 2 <= from.chars().count().max(to.chars().count()));
    if corrects {
        learning.count_typed_over(&typed, &meant);
    } else {
        learning.uncount_typed_over(&typed);
    }
}

/// The fewest letters to add, drop, change or swap with the next one to turn `a` into `b`.
fn slips_apart(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut d = vec![vec![0; b.len() + 1]; a.len() + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in d[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let change = usize::from(a[i - 1] != b[j - 1]);
            let mut best = (d[i - 1][j] + 1)
                .min(d[i][j - 1] + 1)
                .min(d[i - 1][j - 1] + change);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(d[i - 2][j - 2] + 1);
            }
            d[i][j] = best;
        }
    }
    d[a.len()][b.len()]
}

/// What the box offers for a whole word typed without marks.
#[derive(Default)]
pub struct MarkedWord {
    /// Its spellings with marks, best first.
    pub marks: Vec<String>,
    /// The share of `Completer::whole_words`.
    pub whole: f64,
    /// The listed name the best spelling begins (`Việt Nam`), with capitals.
    pub name: Option<String>,
    /// Whether the word was read as a run's first, with no words before it.
    pub starts_run: bool,
}

/// A change and where it sits in the field: `after` committed words lie between it and the
/// cursor. The front end checks `change.old` there before it replaces anything, and applies the
/// changes before it forwards the key that produced them.
#[cfg(test)]
#[derive(Debug)]
pub struct FieldChange {
    pub change: Change,
    pub after: usize,
}

/// The text the field shows from the first word changed to the cursor, and the text to show
/// there instead.
pub type Replacement = (String, String);

/// How far below a real word keeping a syllable nothing knows scores under wide fixing, in
/// timsen's units: such a syllable is taken as mistyped, as phone keyboards take it.
const WIDE_KEEP_PENALTY: f64 = 6.0;

/// How far below the best word another may score and still be offered beside it.
const CHOICE_GAP: f64 = FIX_MARGIN;

/// How far keeping a slip may score above the best word it may be, for that word to be offered.
const CHOICE_FLOOR: f64 = FIX_MARGIN;

/// How far a chat word may score below the word typed and still be what was meant, as the first or
/// second word of a run: a short answer (`ừ ok`), which the table has seldom seen.
const CHAT_SLIP_START_MARGIN: f64 = -1.5;

/// [`CHAT_SLIP_START_MARGIN`] further on, where a word before that the table never saw with
/// either (`cá lăng om`) must not be enough.
const CHAT_SLIP_MARGIN: f64 = -0.5;

/// How far behind the word typed the next word must leave a chat word for its fix to be undone.
/// `om sòm` and `om chặt` are past it, while `ok a`, common in chats and rare in the table, is not.
const CHAT_SLIP_UNDO_MARGIN: f64 = -7.0;

/// Stands for a word nothing knows, for another to be weighed against. A control character is
/// never learned.
const UNKNOWN_WORD: &str = "\u{1}";

/// The words a suggestion strip has room for.
const MAX_CHOICES: usize = 3;

/// How far the only word a slip may be is raised over keeping the slip, so that it is made: far
/// above any margin, as a tap on it would make it.
const ONLY_CHOICE_BONUS: f64 = 100.0;

/// What reading a listed English word typed without marks as typed loses against a word the table
/// does not know. The words around it then decide: `it` after `hear` stays, after `toi` it is ít.
const ENGLISH_AS_TYPED_COST: f64 = 6.0;

/// How far a fix must beat keeping a syllable nothing knows under wide fixing. The next best word
/// still needs the full margin, so near ties among real words stay as typed.
const WIDE_KEEP_MARGIN: f64 = 0.0;

/// How far, under wide fixing, swapping the tone key that broke a syllable beats keeping the keys,
/// in timsen's units. That swap also costs nothing, so a rival two keys off loses by its cost.
const WIDE_MEND_BONUS: f64 = 2.0;

/// The words near the keys as a run fixing by `margin` weighs them against the word typed.
fn weighed(words: &[WordNear], margin: Option<f64>, wide: bool) -> Vec<Nearby<'_>> {
    let beside = if margin.is_some_and(|m| m <= BESIDE_BONUS_MARGIN) {
        BESIDE_BONUS
    } else {
        0.0
    };
    (words.iter())
        .map(|w| {
            let later = if w.slip.beside { beside } else { 0.0 };
            let (cost, bonus) = match wide && w.slip.mends {
                true => (0.0, w.slip.bonus().max(WIDE_MEND_BONUS)),
                false => (w.slip.cost, w.slip.bonus()),
            };
            Nearby {
                word: &w.word,
                cost,
                keep_bonus: bonus,
                later_bonus: bonus.max(later),
            }
        })
        .collect()
}

/// Gives, for the keys of a word, the words that keys one slip away would have typed, each with
/// the cheapest slip, its cost in timsen's units.
pub type WordsNear<'a> = &'a dyn Fn(&str) -> Vec<WordNear>;

/// Gives, for the keys of a word and the word they typed, the words near them that differ from it
/// only in marks, each with the cheapest slip.
pub type MarksNear<'a> = &'a dyn Fn(&str, &str) -> Vec<WordNear>;

/// How the fields treat what was learned. The words learned guide Đoán dấu in every mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LearningMode {
    /// Learns, and applies the words kept as typed and the corrections.
    Learn,
    /// Applies them, but learns nothing and drops nothing learned, so a save has nothing of its
    /// own to write.
    Frozen,
    /// Applies neither, learns nothing, and drops the counts toward them.
    Off,
}

/// Whether the fields learn, shared by all of them. `epoch` moves on every change and every
/// forget, so a run that was open across one learns nothing, even when learning is back on by its
/// end. `forgets` moves on every forget only: a run open across one is dropped, since it still
/// guesses with what was forgotten.
pub struct Learning {
    on: AtomicBool,
    /// Off, but still applying what was learned.
    frozen: AtomicBool,
    epoch: AtomicU64,
    forgets: AtomicU64,
    /// How often each word that could be meant was left alone. Kept in memory only, so a word
    /// typed once or twice never reaches the file.
    left_alone: Mutex<HashMap<String, u8>>,
    /// How many of those it takes to learn the word as typed; 0 never learns it.
    kept_after: AtomicU8,
    lists: Mutex<Lists>,
    /// When each learned word was last learned, for the suggestion box.
    recency: Mutex<Recency>,
    /// The words of the user's own file, in lowercase.
    own_words: Mutex<HashSet<String>>,
    /// Those the user added on their own, not in a phrase.
    own_alone: Mutex<HashSet<String>>,
}

/// The lists as this process has them, and as their files held them when last read or written:
/// a save joins only the difference into what other processes saved since.
#[derive(Default)]
struct Lists {
    now: LearnedLists,
    saved: LearnedLists,
}

/// A word's count toward a correction, and the correction itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TypedOver {
    count: Option<(String, u8)>,
    correction: Option<String>,
}

impl Learning {
    pub fn new(on: bool) -> Learning {
        Learning {
            on: AtomicBool::new(on),
            frozen: AtomicBool::new(false),
            epoch: AtomicU64::new(0),
            forgets: AtomicU64::new(0),
            left_alone: Mutex::default(),
            kept_after: AtomicU8::new(KEPT_AFTER),
            lists: Mutex::default(),
            recency: Mutex::default(),
            own_words: Mutex::default(),
            own_alone: Mutex::default(),
        }
    }

    pub fn set_own_words(&self, phrases: &[Vec<String>]) {
        let key = |word: &String| crate::text::without_tone_position(&word.to_lowercase());
        let words = phrases.iter().flatten().map(key).collect();
        let alone = phrases.iter().filter(|phrase| phrase.len() == 1);
        let alone = alone.flatten().map(key).collect();
        *(self.own_words.lock()).unwrap_or_else(|e| e.into_inner()) = words;
        *(self.own_alone.lock()).unwrap_or_else(|e| e.into_inner()) = alone;
    }

    /// Whether the user added `word` itself, not only a phrase with it.
    pub fn has_own_word_alone(&self, word: &str) -> bool {
        (self.own_alone.lock())
            .unwrap_or_else(|e| e.into_inner())
            .contains(&crate::text::without_tone_position(word))
    }

    pub fn has_own_word(&self, word: &str) -> bool {
        (self.own_words.lock())
            .unwrap_or_else(|e| e.into_inner())
            .contains(&crate::text::without_tone_position(word))
    }

    fn recency(&self) -> MutexGuard<'_, Recency> {
        self.recency.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Takes in what [`Learning::recency_to_save`] gave in an earlier session.
    pub fn load_recency(&self, text: &str) {
        *self.recency() = Recency::read(text);
    }

    /// The text to keep the recency of learned words in, if it changed since the last call; empty
    /// when there is none.
    pub fn recency_to_save(&self, dictionary: &timsen::Personal) -> Option<String> {
        // The table still knows a rare word the user forgot.
        let forgotten =
            |word: &str| dictionary.learned_count(word) == 0 && rare_in(dictionary.table(), word);
        self.recency()
            .take_text(|word| dictionary.knows(word) && !forgotten(word))
    }

    /// Whether [`Learning::recency_to_save`] has anything to give.
    pub fn recency_changed(&self) -> bool {
        self.recency().is_changed()
    }

    /// Whether `text`, a file [`Learning::recency_to_save`] wrote, is of a newer version.
    pub fn recency_is_newer(text: &str) -> bool {
        Recency::is_newer(text)
    }

    /// What [`Learning::recency_to_save`] gave could not be written.
    pub fn recency_unsaved(&self) {
        self.recency().unsaved();
    }

    /// Learns `run` into `dictionary`, noting its words as used now.
    pub(crate) fn teach(&self, dictionary: &mut Dictionary, run: &[Option<&str>]) {
        if is_dry() {
            return;
        }
        dictionary.learn(run);
        self.recency().note(run.iter().flatten().copied());
    }

    /// How many times a word must be put back as typed before it is learned so; 0 for never.
    pub fn set_kept_after(&self, times: u8) {
        self.kept_after.store(times, Ordering::SeqCst);
    }

    pub fn kept_after(&self) -> u8 {
        self.kept_after.load(Ordering::SeqCst)
    }

    fn left_alone(&self) -> MutexGuard<'_, HashMap<String, u8>> {
        self.left_alone.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn lists(&self) -> MutexGuard<'_, Lists> {
        self.lists.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Counts a fixed word put back as typed; true once that happened often enough to keep it so.
    pub(crate) fn kept(&self, word: &str) -> bool {
        let after = self.kept_after();
        if after == 0 {
            return false;
        }
        let word = word.to_lowercase();
        let mut lists = self.lists();
        let count = (lists.now.put_back.get(&word).copied())
            .unwrap_or(0)
            .saturating_add(1);
        let kept = count >= after;
        if is_dry() {
            return kept;
        }
        if kept {
            lists.now.put_back.remove(&word);
            lists.now.kept.insert(word);
        } else {
            lists.now.put_back.insert(word, count);
        }
        kept
    }

    /// Learns `words` as typed, kept so only by joining counts from other processes, as the last
    /// put-back here would have. Frozen learns them too: only counts made here while learning
    /// join into a word kept, and no later save would learn it.
    pub fn learn_kept(&self, dictionary: &mut Dictionary, words: &[String]) {
        if !self.applies() {
            return;
        }
        // Without a field's English list, every marked non-syllable is left out, as English
        // slips such as `ápps` are; the word is still kept as typed.
        let slip = |w: &str| crate::text::without_diacritics(w) != w && misspells_syllable(w);
        for word in words.iter().filter(|w| !slip(w)) {
            self.teach(dictionary, &[Some(word)]);
        }
    }

    /// Whether `word` was put back as typed often enough to stay so.
    pub(crate) fn keeps_as_typed(&self, word: &str) -> bool {
        self.applies() && self.lists().now.kept.contains(&word.to_lowercase())
    }

    /// Keeps `keys`, in lower case, as typed in BiAn from now on, or no longer.
    pub(crate) fn keep_bian_keys(&self, keys: &str, on: bool) {
        if is_dry() || !self.on.load(Ordering::SeqCst) {
            return;
        }
        let kept = &mut self.lists().now.bian_keys;
        if !on {
            kept.remove(keys);
        } else if self.kept_after() > 0 {
            kept.insert(keys.to_owned());
        }
    }

    /// Whether the word of `keys`, in lower case, was given back as typed in BiAn.
    pub(crate) fn keeps_bian_keys(&self, keys: &str) -> bool {
        self.applies() && self.lists().now.bian_keys.contains(keys)
    }

    /// Takes in a file's text in place of `part`, as the file holds it.
    #[cfg(test)]
    pub fn load(&self, part: Part, text: &str) {
        let mut lists = self.lists();
        lists.now.read(part, text);
        let now = lists.now.clone();
        lists.saved.take_part(&now, part);
    }

    /// Takes in `lists`, as the files hold them, in place of everything known.
    pub fn take_in(&self, lists: LearnedLists) {
        *self.lists() = Lists {
            now: lists.clone(),
            saved: lists,
        };
    }

    /// The lists as this process has them.
    pub fn lists_now(&self) -> LearnedLists {
        self.lists().now.clone()
    }

    /// The lists as their files held them when last read or written.
    pub fn lists_saved(&self) -> LearnedLists {
        self.lists().saved.clone()
    }

    /// Whether this process changed the lists since they were last read or written.
    pub fn lists_unsaved(&self) -> bool {
        let lists = self.lists();
        Part::ALL
            .iter()
            .any(|&part| !lists.now.same(&lists.saved, part))
    }

    /// The files now hold `on_disk`, and `merged` is what this process had at `snapshot` joined
    /// with them: memory takes `merged` with the changes made since `snapshot`. Returns the words
    /// only that join keeps as typed, which still need learning.
    pub fn adopt(
        &self,
        on_disk: LearnedLists,
        merged: &LearnedLists,
        snapshot: &LearnedLists,
    ) -> Vec<String> {
        let mut lists = self.lists();
        let now = LearnedLists::merged(merged, snapshot, &lists.now, self.kept_after());
        let kept_by_joining = (now.kept.iter())
            .filter(|w| !merged.kept.contains(*w) && !lists.now.kept.contains(*w))
            .cloned()
            .collect();
        *lists = Lists {
            now,
            saved: on_disk,
        };
        kept_by_joining
    }

    /// The file of `part` now holds nothing.
    pub fn part_emptied(&self, part: Part) {
        self.lists().saved.take_part(&LearnedLists::default(), part);
    }

    /// Each word typed over often enough with the word it becomes, by the word typed.
    pub fn corrections_list(&self) -> Vec<(String, String)> {
        let mut list: Vec<_> = (self.lists().now.corrections.iter())
            .map(|(typed, meant)| (typed.clone(), meant.clone()))
            .collect();
        list.sort_unstable();
        list
    }

    /// Counts `typed` reopened and typed over as `meant`, both lower case; corrected so once that
    /// happened often enough in a row.
    pub(crate) fn count_typed_over(&self, typed: &str, meant: &str) {
        if !self.on.load(Ordering::SeqCst) || is_dry() {
            return;
        }
        let mut lists = self.lists();
        let now = &mut lists.now;
        let entry =
            (now.typed_over.entry(typed.to_string())).or_insert_with(|| (meant.to_string(), 0));
        if entry.0 != meant {
            *entry = (meant.to_string(), 0);
        }
        entry.1 += 1;
        if entry.1 >= CORRECTED_AFTER {
            now.typed_over.remove(typed);
            now.corrections.insert(typed.to_string(), meant.to_string());
        }
    }

    /// `typed` was reopened and committed some other way: the count starts again.
    pub(crate) fn uncount_typed_over(&self, typed: &str) {
        if is_dry() || !self.on.load(Ordering::SeqCst) {
            return;
        }
        self.lists().now.typed_over.remove(typed);
    }

    /// Where `typed`, in lower case, stands toward a correction, to put back with
    /// [`Learning::restore_typed_over`] when what counted it is undone.
    pub(crate) fn typed_over_state(&self, typed: &str) -> TypedOver {
        let lists = self.lists();
        TypedOver {
            count: lists.now.typed_over.get(typed).cloned(),
            correction: lists.now.corrections.get(typed).cloned(),
        }
    }

    /// Puts `typed` back to `before` if it still stands at `after`: a forget, or the word learned
    /// in another field since, is left as it is.
    pub(crate) fn restore_typed_over(&self, typed: &str, after: &TypedOver, state: TypedOver) {
        if is_dry() {
            return;
        }
        let mut lists = self.lists();
        let now = &mut lists.now;
        if now.typed_over.get(typed) != after.count.as_ref()
            || now.corrections.get(typed) != after.correction.as_ref()
        {
            return;
        }
        match state.count {
            Some(count) => now.typed_over.insert(typed.to_string(), count),
            None => now.typed_over.remove(typed),
        };
        match state.correction {
            Some(meant) => now.corrections.insert(typed.to_string(), meant),
            None => now.corrections.remove(typed),
        };
    }

    /// The word `typed`, in lower case, was corrected to.
    pub(crate) fn correction(&self, typed: &str) -> Option<String> {
        if !self.applies() {
            return None;
        }
        self.lists().now.corrections.get(typed).cloned()
    }

    pub(crate) fn drop_correction(&self, typed: &str) {
        if self.frozen.load(Ordering::SeqCst) {
            return;
        }
        self.drop_correction_asked(typed);
    }

    /// Stops correcting `typed` because the user asked to, in the settings: unlike Backspace in a
    /// field, it is not learning, so it goes while learning is frozen too.
    pub(crate) fn drop_correction_asked(&self, typed: &str) {
        if is_dry() {
            return;
        }
        let mut lists = self.lists();
        lists.now.typed_over.remove(typed);
        lists.now.corrections.remove(typed);
    }

    /// Stops keeping the words `forgotten` picks as typed, with the counts toward that and toward
    /// learning them, once the files hold them no more; returns whether any was kept. A run open
    /// across it learns nothing, as it may hold one of them.
    pub(crate) fn drop_kept(&self, forgotten: impl Fn(&str) -> bool) -> bool {
        self.epoch.fetch_add(1, Ordering::SeqCst);
        self.left_alone().retain(|word, _| !forgotten(word));
        let mut lists = self.lists();
        lists.saved.drop_kept(&forgotten);
        lists.now.drop_kept(&forgotten)
    }

    /// Counts a word typed and left alone; true once that happened often enough to mean it.
    fn means(&self, word: &str) -> bool {
        let word = word.to_lowercase();
        let mut counts = self.left_alone();
        if is_dry() {
            return counts.get(&word).copied().unwrap_or(0) + 1 >= MEANT_AFTER;
        }
        let count = counts.entry(word.clone()).or_default();
        *count += 1;
        let meant = *count >= MEANT_AFTER;
        if meant {
            counts.remove(&word);
        }
        meant
    }

    /// Takes back the last count of a word that was reopened: it counts when it ends again.
    fn uncount(&self, word: &str) {
        if is_dry() {
            return;
        }
        let word = word.to_lowercase();
        let mut counts = self.left_alone();
        if let Some(count) = counts.get_mut(&word) {
            *count -= 1;
            if *count == 0 {
                counts.remove(&word);
            }
        }
    }

    /// Everything learned was just forgotten. The files are still to follow.
    pub fn forgot(&self) {
        self.left_alone().clear();
        self.lists().now = LearnedLists::default();
        self.recency().clear();
        self.forgets.fetch_add(1, Ordering::SeqCst);
        self.epoch.fetch_add(1, Ordering::SeqCst);
    }

    pub(super) fn forgets(&self) -> u64 {
        self.forgets.load(Ordering::SeqCst)
    }

    pub fn set(&self, on: bool) {
        self.set_mode(match on {
            true => LearningMode::Learn,
            false => LearningMode::Off,
        });
    }

    pub fn set_mode(&self, mode: LearningMode) {
        // Turned on, it keeps the counts read from the file, which learning starts off for.
        // Frozen keeps them too: a save would take any count dropped here out of the files.
        if mode == LearningMode::Off {
            let mut lists = self.lists();
            lists.now.typed_over.clear();
            lists.now.put_back.clear();
        }
        self.frozen
            .store(mode == LearningMode::Frozen, Ordering::SeqCst);
        let on = mode == LearningMode::Learn;
        // A frozen field only pauses counting: the sightings other fields made stay.
        if mode == LearningMode::Off {
            self.left_alone().clear();
        }
        if self.on.swap(on, Ordering::SeqCst) != on {
            self.epoch.fetch_add(1, Ordering::SeqCst);
        }
    }

    /// Whether what was learned is applied.
    fn applies(&self) -> bool {
        self.on.load(Ordering::SeqCst) || self.frozen.load(Ordering::SeqCst)
    }

    pub(crate) fn epoch(&self) -> u64 {
        self.epoch.load(Ordering::SeqCst)
    }

    pub(crate) fn allows(&self, epoch: u64) -> bool {
        self.on.load(Ordering::SeqCst) && self.epoch() == epoch
    }
}

/// What a key tried would do to the word.
pub enum Tried {
    Grows(TriedWord),
    /// Space ends `word`, which the field gets as this unless Đoán dấu, when `guessed`, marks it.
    Ends {
        word: String,
        guessed: bool,
    },
}

/// The word a key tried would make, as composed and as its keys.
pub struct TriedWord {
    pub typed: String,
    pub keys: String,
    /// The key only added a tone. That weighs mostly the word it ends (`kí`) and the words its
    /// keys spell (`kis`, toward `kiss`), and only a share of the words that grow from it (kích,
    /// kín…).
    pub tone_only: bool,
}

/// How much a tone typed mid-word counts the words that grow from it: many put the tone last, but
/// those who type it after its vowel (`nguowfi`) must not see it score nothing.
const TONE_MID_WORD_SHARE: f64 = 0.03;

#[derive(Clone)]
pub struct Diacritics {
    dictionary: Arc<Mutex<Dictionary>>,
    /// Spellings a word typed without marks may mean as it is.
    spelling: Arc<super::Dictionary>,
    english: Arc<super::WordList>,
    learning: Arc<Learning>,
    /// The learning epoch when the run started.
    run_epoch: u64,
    /// The forget count when the run started.
    run_forgets: u64,
    /// The learning epoch and forget count when the word being typed began.
    word_since: Option<(u64, u64)>,
    /// The fixing margin the run started with, which it keeps when the setting changes.
    run_margin: Option<f64>,
    run: Option<Run<'static>>,
    /// The run began with nothing before it, so its first word is not given marks.
    starts_bare: bool,
    /// The run's words as committed: one typed with marks is known to be right and is learned.
    typed: Vec<String>,
    /// Where in `typed` the words whose keys made a mark are.
    typed_marks: Vec<usize>,
    /// Where in `typed` the words are whose only mark keys are tone keys that made no tone, with
    /// the tones of those keys: they may be slips (`jhong` for khong).
    unmade_tones: Vec<(usize, Vec<u8>)>,
    /// Where in `typed` the words whose keys compose a syllable with no tone are, with it.
    toneless: Vec<(usize, String)>,
    /// What the keys of the next word pushed compose, when it has no tone.
    next_toneless: Option<String>,
    /// Where in `typed` the words to leave as typed are: begun by a key Backspace put back.
    left_typed: Vec<usize>,
    /// The words of the run shown as a misspelling, each with the keys the run weighs instead.
    misspelt: Vec<(usize, String)>,
    /// The keys of the word about to be committed, when it is such a misspelling.
    misspelt_keys: Option<String>,
    /// The misspellings of the commit being taken in that are not weighed by their keys.
    unweighed_misspelt: Vec<String>,
    /// The next word pushed is left as typed.
    leave_next_typed: bool,
    next_not_as_keys: bool,
    /// The words of the commit being taken in that are left as typed, in lowercase.
    leave_words: Vec<String>,
    /// How many words of the run came before the last commit's: their own end is past, so no
    /// change gives them marks.
    own_ends: usize,
    /// The input method's keys with rules and its tone keys, which tell those words.
    rule_keys: Vec<char>,
    tone_keys: Vec<char>,
    /// The tones `tone_keys` make.
    key_tones: Vec<(char, u8)>,
    /// Changes not pulled yet, each with the count of words committed when its part ended.
    changes: Vec<(Change, usize)>,
    /// The changes the front end last pulled, which it may still fail to show.
    pulled: Vec<(Change, usize)>,
    /// The forget count when the changes not pulled were made.
    changes_forgets: u64,
    /// Words committed since the field last moved its cursor; changes are placed from it.
    words: usize,
    /// The run ended and was learned, and is kept only so the fix of its last word can still be
    /// undone, until the next word.
    over: bool,
    /// How many of the run's words are learned already, all of them once it is over.
    learned: usize,
    /// How many of the run's words can be a guess left alone: the last only once typed on.
    guess_end: usize,
    /// Words of the run whose guess the user changed or erased.
    changed_guesses: Vec<usize>,
    /// A change of the run may never have reached the field, so none of its guesses is trusted.
    unshown: bool,
    /// Guesses left alone in runs that are over, learned when the user next ends a run by typing:
    /// until then Cứu dấu or a Backspace may still put one right.
    left_guesses: Vec<LeftGuesses>,
    /// Words of the run committed again as typed after their fix was undone: learned as typed.
    undone: Vec<usize>,
    /// Words of the run put back as typed too few times to learn: not learned at all.
    held: Vec<usize>,
    /// Words of the run a macro put there: the user did not type them, so they are never learned.
    from_macro: Vec<usize>,
    /// Words of the run begun before a forget or a change to learning: never learned.
    begun_before: Vec<usize>,
    /// When each word of the run began, as `word_since` was then.
    began: Vec<(u64, u64)>,
    /// When the word the front end took back began, for the word it reopens as.
    reopened_since: Option<(u64, u64)>,
    /// Words of the run picked from the suggestion box: learned as words typed with marks are,
    /// but the last only once typed on.
    picked: Vec<usize>,
    /// How many words the last pick committed, for Backspace to take them all back.
    last_pick: usize,
    /// Whether a run end split the last pick, so Backspace could not reopen all of it.
    pick_split: bool,
    /// Words of the run typed without marks that nothing knew, or only learning knew: one left
    /// alone often enough, or already learned, is learned as meant.
    plain: Vec<usize>,
    /// Whether this field counts those words.
    counts_plain: bool,
    /// A word typed without marks that is a word as it is was meant so: it keeps no added marks
    /// and is learned as typed.
    plain_meant: bool,
    /// A run's first word gets marks too, though nothing comes before it.
    first_marked: bool,
    /// The words likely to come next are offered however unsure the first is.
    next_always: bool,
    /// Only the key right after a word may change it, not one typed after its space.
    space_settles: bool,
    /// No word changes: Đoán dấu only learns and offers words.
    changes_nothing: bool,
    /// Marks are added to words typed without them; off, only mistyped syllables change.
    adds_marks: bool,
    /// The last word of the run that just ended, when it was counted as left alone: Backspace may
    /// still reopen it. It is kept with the forget count then, as a forget clears what it counted.
    counted_last: Option<(String, u64)>,
    /// The word an undo took back, as typed, and whether a macro put it there: committed again
    /// unchanged, it stays so.
    reopened: Option<(String, bool)>,
    /// What the last commit put after its last word, until anything else is committed or a key
    /// ends the run: only then can that word's fix be undone.
    tail: Option<String>,
    /// The last word committed made the word before it fixed.
    later_fix: bool,
    /// What the revert key just put back, until a second press brings the guess back or anything
    /// else settles it.
    reverted: Option<Reverted>,
    /// How far a fix must score above the rest before it is made; None makes none.
    fix_margin: Option<f64>,
    wide: bool,
    /// The margin a known word is fixed by to a word a near touch would have typed; None for none.
    slip_margin: Option<f64>,
    /// The margin by which the word after one such word left as typed offers its fix.
    slip_offer_margin: Option<f64>,
    /// The words a near touch would have typed in place of the word being committed.
    slip_near: Vec<WordNear>,
    /// The chat word the keys of the next word may have slipped from.
    chat_slip: Option<ChatSlip>,
    /// The next word without the stray key that ends it, made when no other fix is sure.
    without_stray_key: Option<String>,
    /// Whether the words committed next may come from one word split in two.
    split_word: bool,
    /// Whether the next word's keys start no Vietnamese word: the table may still know it.
    unspelled: bool,
    /// Words a key beside one typed would have typed where its touch did not reach: offered only.
    unreached_near: Vec<WordNear>,
    /// Whether a slip left as typed offers the words it may be.
    choosing: bool,
    /// Those words for the last word committed, best first, and where that word is in the run.
    choices: Vec<String>,
    choice_at: usize,
    /// The forget count they were weighed at: a forget since leaves them stale.
    choices_forgets: u64,
    /// Words of the run that a near touch's word scored above, though not by the margin: they may
    /// be slips no one noticed, so they are not learned.
    slip_close: Vec<usize>,
    /// How many of the next words committed are left out of learning as `slip_close` words are.
    unsure_next: usize,
    reach: Reach,
    style: ToneStyle,
    /// What the field shows of the words committed since the cursor moved, each with the text
    /// committed after it, from word `field_start` on: a change is applied as the text from its
    /// first word to the cursor.
    field: Vec<(String, String)>,
    field_start: usize,
    /// Word completion for the suggestion box, while it is on in this field.
    completer: Option<Arc<Completer>>,
    /// The words the keys being typed may grow into, read to tell whether they show as typed.
    growths: OnceLock<Arc<Completer>>,
}

/// A poisoned lock still holds a usable dictionary: a panic elsewhere must not stop typing.
fn lock(dictionary: &Mutex<Dictionary>) -> MutexGuard<'_, Dictionary> {
    dictionary.lock().unwrap_or_else(|e| e.into_inner())
}

/// The completer for `table`, built once for all fields: building it reads the whole table.
pub(super) fn shared_completer(table: &Arc<Table>) -> Arc<Completer> {
    static SHARED: Mutex<Option<(Weak<Table>, Arc<Completer>)>> = Mutex::new(None);
    let mut shared = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((built_for, completer)) = shared.as_ref()
        && built_for.upgrade().is_some_and(|t| Arc::ptr_eq(&t, table))
    {
        return Arc::clone(completer);
    }
    let completer = Arc::new(offered::completer(table));
    *shared = Some((Arc::downgrade(table), Arc::clone(&completer)));
    completer
}

/// Up to `n` words likely to follow `context`, best first, when the first scores `least`.
pub(super) fn next_words_after(
    dictionary: &Mutex<Dictionary>,
    completer: &Completer,
    context: &[&str],
    n: usize,
    style: ToneStyle,
    least: f64,
) -> Vec<String> {
    let (learned, table) = {
        let dictionary = lock(dictionary);
        (dictionary.snapshot(), Arc::clone(dictionary.table()))
    };
    let mut words = completer.next_words(&learned, context, n, style);
    if words.first().is_none_or(|w| w.1 < least) {
        words.clear();
    }
    with_name_capitals(&table, context, words)
}

/// Up to `n` words `fits` takes, best first after `context`: those seen there, and `common` ones,
/// the most used first, which take the places left.
pub(super) fn fitting_words_after<'a>(
    dictionary: &Mutex<Dictionary>,
    completer: &Completer,
    context: &[&str],
    n: usize,
    style: ToneStyle,
    fits: impl Fn(&str) -> bool,
    common: impl Iterator<Item = &'a str>,
) -> Vec<String> {
    let (learned, table) = {
        let dictionary = lock(dictionary);
        (dictionary.snapshot(), Arc::clone(dictionary.table()))
    };
    let mut words = completer.next_words(&learned, context, usize::MAX, style);
    words.retain(|(word, _)| fits(word));
    words.truncate(n);
    let seen = words.len();
    for word in common.filter(|word| fits(word)) {
        if words.len() == seen + n {
            break;
        }
        if words
            .iter()
            .any(|(w, _)| w == word || offered::are_twins(w, word))
        {
            continue;
        }
        let weight = completer.exact_word_weight(&table, Some(&learned), context, word);
        if weight > 0.0 {
            words.push((word.to_owned(), weight));
        }
    }
    words.sort_by(|a, b| b.1.total_cmp(&a.1));
    words.truncate(n);
    with_name_capitals(&table, context, words)
}

/// The words without their scores, with a capital where they make a name.
fn with_name_capitals(
    table: &timsen::Table,
    context: &[&str],
    words: Vec<(String, f64)>,
) -> Vec<String> {
    // After a word written with a capital, a word that makes a listed name with it gets one too.
    // A word in capitals is a heading's, whose words keep the case the user gives them.
    let heading = context.iter().rev().take(2).any(|w| in_capitals(w));
    let last =
        (context.last()).filter(|w| !heading && w.chars().next().is_some_and(char::is_uppercase));
    (words.into_iter())
        .map(|(word, _)| match last {
            Some(last) if makes_name(table, last, &word) => super::capitalize_first(&word),
            _ => word,
        })
        .collect()
}

/// Text cut into stretches of words that only whitespace separates, as a sentence reads: each holds its
/// words and the text after each word. Text before the first word comes as a stretch with no words
/// and that text as its one gap.
fn stretches(text: &str) -> Vec<(Vec<&str>, Vec<&str>)> {
    let mut out = Vec::new();
    let (mut words, mut gaps) = (Vec::new(), Vec::new());
    let mut rest = text;
    while !rest.is_empty() {
        let (word, after) = rest.split_at(
            rest.find(|c: char| !c.is_alphabetic())
                .unwrap_or(rest.len()),
        );
        let (gap, next) = after.split_at(after.find(char::is_alphabetic).unwrap_or(after.len()));
        if word.is_empty() {
            out.push((Vec::new(), vec![gap]));
        } else {
            words.push(word);
            gaps.push(gap);
        }
        if !words.is_empty() && (!gap.chars().all(char::is_whitespace) || next.is_empty()) {
            out.push((std::mem::take(&mut words), std::mem::take(&mut gaps)));
        }
        rest = next;
    }
    out
}

/// Restores each stretch of words that only spaces separate as one run, as a sentence reads, and
/// keeps everything between the words as it is.
pub(crate) fn restore_runs(text: &str, restore: impl Fn(&[&str]) -> Vec<String>) -> String {
    let mut out = String::new();
    for (words, gaps) in stretches(text) {
        let restored = if words.is_empty() {
            Vec::new()
        } else {
            restore(&words)
        };
        let restored = if restored.len() == words.len() {
            restored
        } else {
            words.iter().map(|w| (*w).to_string()).collect()
        };
        for (i, gap) in gaps.iter().enumerate() {
            out.push_str(restored.get(i).map_or("", String::as_str));
            out.push_str(gap);
        }
    }
    out
}

/// Whether `a` then `b` make a listed name, case aside, whichever tone style their marks are in.
pub(super) fn makes_name(table: &timsen::Table, a: &str, b: &str) -> bool {
    is_listed_name(table, &[a, b])
}

/// Whether `words`, case aside, are a listed name.
fn is_listed_name(table: &timsen::Table, words: &[&str]) -> bool {
    let low: Vec<String> = words.iter().map(|w| w.to_lowercase()).collect();
    let low: Vec<&str> = low.iter().map(String::as_str).collect();
    let styles = [ToneStyle::New, ToneStyle::Old].map(|style| table.listed_name(&low, style));
    // Each word may be marked in either style, so they are matched one by one.
    let matches = |i: usize, word: &str| styles.iter().flatten().any(|name| name[i] == word);
    low.iter().enumerate().all(|(i, w)| matches(i, w))
}

/// Whether a word of two letters or more is written in capitals.
pub(super) fn in_capitals(word: &str) -> bool {
    word.chars().count() > 1 && !word.chars().any(char::is_lowercase)
}

/// `change` reaching back to the run's first word when `shown` gives it marks it was not typed with,
/// which a name gave it before it stopped matching: the guess may want those marks too.
fn with_first(shown: &[String], change: Option<Change>, typed: &str) -> Option<Change> {
    let first = shown.first()?;
    let stale = first != typed && without_diacritics(first) == without_diacritics(typed);
    if !stale || change.as_ref().is_some_and(|c| c.first == 0) {
        return change;
    }
    let (from, mut old, mut new) =
        change.map_or((1, Vec::new(), Vec::new()), |c| (c.first, c.old, c.new));
    old.splice(0..0, shown[..from].iter().cloned());
    new.splice(0..0, shown[..from].iter().cloned());
    Some(Change { first: 0, old, new })
}

/// `change` with the run's first word, `typed`, left as typed where a guess would give it marks:
/// with no word before it, the guess has nothing to go on. A slip or the raw letters still change
/// it, and marks a name gave it go once the name no longer matches.
pub(super) fn unmarked_first(mut change: Change, typed: &str) -> Option<Change> {
    if change.first == 0 {
        let plain = without_diacritics(&change.new[0]);
        if plain != change.new[0] && without_diacritics(&change.old[0]) == plain {
            let as_typed = without_diacritics(typed) == plain;
            change.new[0] = if as_typed { typed } else { &change.old[0] }.to_string();
        }
        let same = (change.old.iter().zip(&change.new))
            .take_while(|(old, new)| old == new)
            .count();
        change.first = same;
        change.old.drain(..same);
        change.new.drain(..same);
    }
    (!change.old.is_empty()).then_some(change)
}

/// Whether `keys` hold one that makes a mark in an input method whose keys with rules are
/// `rule_keys` and tone keys `tone_keys`. A tone letter counts after a vowel, or anywhere when no
/// syllable begins with it (`lfam`); another rule key counts when it is no letter of a syllable
/// (`w`, a VNI digit) or repeats one typed before it (`dd`, `aa`).
pub(crate) fn keys_type_marks(keys: &str, rule_keys: &[char], tone_keys: &[char]) -> bool {
    !mark_keys_of(keys, rule_keys, tone_keys).is_empty()
}

/// The keys of `keys` that make a mark, as `keys_type_marks` tells them.
fn mark_keys_of(keys: &str, rule_keys: &[char], tone_keys: &[char]) -> Vec<char> {
    const SPELLED: &str = "abcdeghiklmnopqrstuvxy";
    let keys: Vec<char> = keys.to_lowercase().chars().collect();
    let marks = |&(i, &c): &(usize, &char)| {
        let before = &keys[..i];
        rule_keys.contains(&c)
            && if tone_keys.contains(&c) {
                !SPELLED.contains(c) || before.iter().any(|b| "aeiouy".contains(*b))
            } else {
                !SPELLED.contains(c) || before.contains(&c)
            }
    };
    (keys.iter().enumerate().filter(marks))
        .map(|(_, &c)| c)
        .collect()
}

/// `change` with the words `keep` names left as they are.
fn keeping(change: Change, keep: impl Fn(usize) -> bool) -> Option<Change> {
    let Change {
        first,
        old,
        mut new,
    } = change;
    for (k, (old, new)) in old.iter().zip(&mut new).enumerate() {
        if keep(first + k) {
            new.clone_from(old);
        }
    }
    let same = |(old, new): &(&String, &String)| old == new;
    let head = old.iter().zip(&new).take_while(same).count();
    let tail = old.iter().zip(&new).rev().take_while(same).count();
    let end = old.len().checked_sub(tail).filter(|&end| end > head)?;
    Some(Change {
        first: first + head,
        old: old[head..end].to_vec(),
        new: new[head..end].to_vec(),
    })
}

/// Whether `new` only adds a tone to word `k`, whose keys composed a syllable with none.
fn adds_only_a_tone(toneless: &[(usize, String)], k: usize, new: &str) -> bool {
    (toneless.iter())
        .any(|(at, composed)| *at == k && only_adds_tone(composed, &new.to_lowercase()))
}

/// `change` without the marks typing did not give: a word whose letters stay keeps what the field
/// shows, and a fix of a word typed with no mark key comes without marks (`phmi` to `phim`), as
/// does one whose tone is none of those its tone keys make. The letters of a word shown as a
/// misspelling are its keys.
fn with_typed_marks(
    change: Change,
    misspelt: impl Fn(usize) -> bool,
    marked: impl Fn(usize, &str) -> bool,
    lacks_tone: impl Fn(usize, &str) -> bool,
) -> Option<Change> {
    let Change { first, old, new } = change;
    let new: Vec<String> = (old.iter().zip(new).enumerate())
        .map(|(k, (old, new))| {
            let plain = without_diacritics(&new);
            let letters_stay = !misspelt(first + k)
                && without_diacritics(old).to_lowercase() == plain.to_lowercase();
            if letters_stay || lacks_tone(first + k, &new) {
                old.clone()
            } else if marked(first + k, &new) {
                new
            } else {
                plain
            }
        })
        .collect();
    let same = |(old, new): &(&String, &String)| old == new;
    let head = old.iter().zip(&new).take_while(same).count();
    let tail = old.iter().zip(&new).rev().take_while(same).count();
    let end = old.len().checked_sub(tail).filter(|&end| end > head)?;
    Some(Change {
        first: first + head,
        old: old[head..end].to_vec(),
        new: new[head..end].to_vec(),
    })
}

/// `change` without marks given to a word before `own_ends` that shows none, unless `exempt`: the
/// user moved on from it plain. Such a word may still get other letters without marks, and a word
/// with marks may still change.
fn without_marks_added_before(
    change: Change,
    own_ends: usize,
    exempt: impl Fn(usize) -> bool,
) -> Option<Change> {
    let Change { first, old, new } = change;
    let new: Vec<String> = (old.iter().zip(new).enumerate())
        .map(|(k, (old, new))| {
            let left_plain =
                first + k < own_ends && without_diacritics(old) == *old && !exempt(first + k);
            if left_plain && without_diacritics(&new) != new {
                old.clone()
            } else {
                new
            }
        })
        .collect();
    let same = |(old, new): &(&String, &String)| old == new;
    let head = old.iter().zip(&new).take_while(same).count();
    let tail = old.iter().zip(&new).rev().take_while(same).count();
    let end = old.len().checked_sub(tail).filter(|&end| end > head)?;
    Some(Change {
        first: first + head,
        old: old[head..end].to_vec(),
        new: new[head..end].to_vec(),
    })
}

/// The words of committed text: letters only, as a run splits at digits and symbols.
pub(crate) fn words_of(text: &str) -> Vec<&str> {
    text.split(|c: char| !c.is_alphabetic())
        .filter(|w| !w.is_empty())
        .collect()
}

impl Diacritics {
    pub fn new(dictionary: Arc<Mutex<Dictionary>>, learning: Arc<Learning>) -> Diacritics {
        let (run_epoch, run_forgets) = (learning.epoch(), learning.forgets());
        Diacritics {
            dictionary,
            spelling: Arc::default(),
            english: Arc::default(),
            learning,
            run_epoch,
            run_forgets,
            word_since: None,
            run_margin: None,
            run: None,
            starts_bare: false,
            typed: Vec::new(),
            typed_marks: Vec::new(),
            unmade_tones: Vec::new(),
            toneless: Vec::new(),
            next_toneless: None,
            left_typed: Vec::new(),
            misspelt: Vec::new(),
            misspelt_keys: None,
            unweighed_misspelt: Vec::new(),
            leave_next_typed: false,
            next_not_as_keys: false,
            leave_words: Vec::new(),
            own_ends: 0,
            rule_keys: Vec::new(),
            tone_keys: Vec::new(),
            key_tones: Vec::new(),
            changes: Vec::new(),
            pulled: Vec::new(),
            changes_forgets: run_forgets,
            words: 0,
            over: false,
            learned: 0,
            guess_end: 0,
            changed_guesses: Vec::new(),
            unshown: false,
            left_guesses: Vec::new(),
            undone: Vec::new(),
            held: Vec::new(),
            from_macro: Vec::new(),
            begun_before: Vec::new(),
            began: Vec::new(),
            reopened_since: None,
            picked: Vec::new(),
            slip_close: Vec::new(),
            unsure_next: 0,
            last_pick: 0,
            pick_split: false,
            plain: Vec::new(),
            counts_plain: false,
            plain_meant: false,
            first_marked: false,
            next_always: false,
            space_settles: false,
            changes_nothing: false,
            adds_marks: true,
            counted_last: None,
            reopened: None,
            tail: None,
            later_fix: false,
            completer: None,
            growths: OnceLock::new(),
            reverted: None,
            fix_margin: Some(FIX_MARGIN),
            wide: false,
            slip_margin: None,
            slip_offer_margin: None,
            slip_near: Vec::new(),
            chat_slip: None,
            without_stray_key: None,
            split_word: false,
            unspelled: false,
            unreached_near: Vec::new(),
            choosing: false,
            choices: Vec::new(),
            choice_at: 0,
            choices_forgets: 0,
            reach: Reach::Run,
            style: ToneStyle::New,
            field: Vec::new(),
            field_start: 0,
        }
    }

    /// Whether typing taught `word`, a syllable the table lacks: slang picked from the box once
    /// is spelled with its marks from then on.
    pub fn learned_new(&self, word: &str) -> bool {
        // The table may have it too: the spelling dictionary is what lacks it.
        lock(&self.dictionary).snapshot().learned_count(word) > 0
    }

    /// Whether a syllable typing taught, as [`Diacritics::learned_new`] says, starts with `prefix`.
    pub fn learned_new_starts(&self, prefix: &str) -> bool {
        let prefix = prefix.to_lowercase();
        // Learned words are stored in the new tone place, whichever the user types in.
        let stored = stored_spelling(&prefix);
        let personal = lock(&self.dictionary).snapshot();
        personal.learned_count(&prefix) > 0
            || (personal.new_words().iter())
                .any(|(w, _)| w.starts_with(&prefix) || w.starts_with(&stored))
    }

    pub fn set_spelling(&mut self, spelling: Arc<super::Dictionary>) {
        self.spelling = spelling;
    }

    pub fn set_english(&mut self, english: Arc<super::WordList>) {
        self.english = english;
    }

    /// Learns `run`, less the marked words that are no syllable and English without their marks:
    /// a slip such as `ápps`, which would otherwise mark `apps` each time it is typed again.
    fn teach(&self, dictionary: &mut Dictionary, run: &[Option<&str>]) {
        let english_slip = |w: &str| {
            let plain = without_diacritics(w);
            plain != w
                && self.english.contains(&plain.to_lowercase())
                && !self.spelling.contains(&w.to_lowercase())
                && misspells_syllable(w)
        };
        let run: Vec<Option<&str>> = run.iter().map(|w| w.filter(|w| !english_slip(w))).collect();
        // Nothing left to learn must not mark the saved dictionary as changed.
        if run.iter().any(Option::is_some) {
            self.learning.teach(dictionary, &run);
        }
    }

    /// Whether `word` is a table word that is no syllable and the table barely holds.
    fn rare(&self, word: &str) -> bool {
        rare_in(lock(&self.dictionary).table(), word)
    }

    /// Whether `word` is a rare table word typing taught already, so each sighting counts.
    fn learned_rare(&self, word: &str) -> bool {
        self.rare(word) && lock(&self.dictionary).snapshot().learned_count(word) > 0
    }

    /// The margin runs started from now on fix syllables the table does not know by, or None
    /// for no fixing.
    pub fn set_fixing(&mut self, margin: Option<f64>) {
        self.fix_margin = margin;
    }

    /// Whether runs started from now fix as wide fixing does; see `BambooEngine::set_wide_fixing`.
    pub fn set_wide(&mut self, on: bool) {
        if on != self.wide {
            self.wide = on;
            // The words still to come are weighed as the candidates for them are found.
            if let Some(run) = self.run.take() {
                self.run = Some(self.fixing(run, self.run_margin));
            }
        }
    }

    /// The margin runs fix a known word by to a word a near touch would have typed; see
    /// `BambooEngine::set_slip_fixing`.
    pub fn set_slip_margin(&mut self, margin: Option<f64>) {
        self.slip_margin = margin;
    }

    /// The margin by which the word after a known word a near touch may have typed offers its
    /// fix; see `BambooEngine::set_slip_offering`.
    pub fn set_slip_offer_margin(&mut self, margin: Option<f64>) {
        self.slip_offer_margin = margin;
    }

    /// Whether a slip left as typed offers the words it may be; see
    /// `BambooEngine::set_slip_choosing`.
    pub fn set_slip_choosing(&mut self, on: bool) {
        self.choosing = on;
    }

    /// The words a near touch would have typed in place of the next word committed.
    pub(crate) fn set_slip_near(&mut self, words: Vec<WordNear>) {
        self.slip_near = words;
    }

    /// The chat word the keys of the next word committed may have slipped from.
    pub(crate) fn set_chat_slip(&mut self, slip: Option<ChatSlip>) {
        self.chat_slip = slip;
    }

    pub(crate) fn set_split_word(&mut self, on: bool) {
        self.split_word = on;
    }

    /// The next word committed without the stray key that ends it.
    pub(crate) fn set_without_stray_key(&mut self, word: Option<String>) {
        self.without_stray_key = word;
    }

    /// Whether the user means `word` as it is: listed, kept as typed or learned.
    pub(crate) fn means(&self, word: &str) -> bool {
        self.learning.has_own_word(word)
            || self.learning.keeps_as_typed(word)
            || self.learned_new(word)
    }

    /// The keys of the next word, if it is a misspelling shown as written.
    pub(crate) fn set_misspelt_keys(&mut self, keys: Option<String>) {
        self.misspelt_keys = keys;
    }

    /// The misspellings of the next commit whose keys are not weighed: they may be slips, so they
    /// are not learned where typos are fixed.
    pub(crate) fn set_unweighed_misspelt(&mut self, words: Vec<String>) {
        self.unweighed_misspelt = words;
    }

    /// Whether the next word's keys start no Vietnamese word and are no word of another list.
    pub(crate) fn set_unspelled(&mut self, unspelled: bool) {
        self.unspelled = unspelled;
    }

    /// What the keys of the word about to be committed compose, if it has no tone: a fix keeps
    /// that, as no tone was typed (`hieeu` stays, not hiệu).
    pub(crate) fn set_typed_toneless(&mut self, composed: Option<String>) {
        self.next_toneless = composed;
    }

    /// Whether the word about to be committed is left as typed: no fix or guess changes it.
    pub(crate) fn set_leaving_next_typed(&mut self, leave: bool) {
        self.leave_next_typed = leave;
    }

    /// Whether the word about to be committed, with none before it, is never read as its keys, even
    /// where they spell a likelier English word.
    pub(crate) fn set_next_not_as_keys(&mut self, on: bool) {
        self.next_not_as_keys = on;
    }

    /// The words of the text about to be committed that are left as typed, in lowercase.
    pub(crate) fn set_leaving_words(&mut self, words: Vec<String>) {
        self.leave_words = words;
    }

    /// The words keys beside the next word's would have typed where their touches did not reach.
    pub(crate) fn set_unreached_near(&mut self, words: Vec<WordNear>) {
        self.unreached_near = words;
    }

    /// The table to search for syllables several keys away, while wide fixing is on.
    pub(crate) fn wide_table(&self) -> Option<Arc<Table>> {
        (self.wide && self.fix_margin.is_some()).then(|| Arc::clone(lock(&self.dictionary).table()))
    }

    /// `run` fixing by `margin` as wide fixing sets it.
    fn fixing(&self, run: Run<'static>, margin: Option<f64>) -> Run<'static> {
        let run = run.fixing(margin);
        match margin.filter(|_| self.wide) {
            Some(m) => {
                (run.fixing_split(WIDE_KEEP_MARGIN, m)).keep_penalty(Some(WIDE_KEEP_PENALTY))
            }
            None => run.keep_penalty(None),
        }
    }

    fn new_run(&self) -> Run<'static> {
        let typing = self.or_as_typed(lock(&self.dictionary).typing());
        self.fixing(
            Run::new(typing, RAW_CONFIDENCE).keeping_shown(true),
            self.margin(),
        )
    }

    /// How far ahead of a word the table does not know it reads `second` after `first`.
    pub(crate) fn pair_margin(&self, first: &str, second: &str) -> f64 {
        let mut typing = lock(&self.dictionary).typing();
        typing.push(first);
        typing.push(UNKNOWN_WORD);
        (typing.fix_marks(1, false, &[plain_nearby(second)]))
            .map_or(f64::NEG_INFINITY, |fix| fix.margin)
    }

    /// Whether `word`, a word nothing knows, would be fixed to one of `words` if committed now.
    pub(crate) fn would_fix(&self, word: &str, words: &[WordNear]) -> bool {
        let going = (self.run.as_ref()).filter(|run| !self.over && !run.is_full());
        let (mut run, margin) = match going {
            Some(run) => (run.clone(), self.run_margin),
            None => (self.new_run(), self.margin()),
        };
        let before: Vec<String> = run.context().iter().chain(run.shown()).cloned().collect();
        run.push_nearby(word, &weighed(words, margin, self.wide));
        if run.last_fix() == run.len().checked_sub(1) {
            return true;
        }
        // The only word it may be is made too.
        let choosing = Choosing {
            dictionary: &self.dictionary,
            margin,
            wide: self.wide,
            style: self.style,
        };
        let before: Vec<&String> = before.iter().collect();
        self.choosing && choosing.choices(&before, word, words).len() == 1
    }

    /// Whether words without marks that nothing knows count here toward being learned as meant.
    pub fn set_counting_plain(&mut self, on: bool) {
        self.counts_plain = on;
        if !on {
            self.plain.clear();
        }
    }

    /// Whether a word typed without marks that is a word as it is was meant so.
    pub fn set_plain_meant(&mut self, on: bool) {
        self.plain_meant = on;
    }

    /// Whether a run's first word gets marks too, though nothing comes before it.
    pub fn set_first_marked(&mut self, on: bool) {
        self.first_marked = on;
    }

    /// Whether the words likely to come next are offered however unsure the first is.
    pub fn set_next_always(&mut self, on: bool) {
        self.next_always = on;
    }

    /// Whether a key typed after a word's space leaves that word alone.
    pub fn set_space_settles(&mut self, on: bool) {
        self.space_settles = on;
    }

    /// Whether every word stays as typed, for a field that only wants words offered.
    pub fn set_changes_nothing(&mut self, on: bool) {
        self.changes_nothing = on;
    }

    /// Whether marks are added to words typed without them; see [`Diacritics::change`].
    pub fn set_adding_marks(&mut self, on: bool) {
        self.adds_marks = on;
    }

    /// Whether words typed without marks get them in the field.
    fn marks_words(&self) -> bool {
        self.adds_marks && !self.changes_nothing
    }

    /// Whether `keys` hold a key of the input method that is no letter, as a VNI digit: the field
    /// shows it apart from the word's letters.
    fn has_mark_key_apart(&self, keys: &str) -> bool {
        keys.chars()
            .any(|c| !c.is_alphabetic() && self.rule_keys.contains(&c))
    }

    /// The input method's keys with rules and its tone keys, which tell which keys made a mark.
    pub fn set_mark_keys(&mut self, rule_keys: &[char], tone_keys: &[char], rules: &[Rule]) {
        if self.rule_keys != rule_keys || self.tone_keys != tone_keys {
            self.rule_keys = rule_keys.to_vec();
            self.tone_keys = tone_keys.to_vec();
            self.key_tones = (rules.iter())
                .filter(|r| r.effect_type == EffectType::ToneTransformation && r.effect != 0)
                .map(|r| (r.key, r.effect))
                .collect();
        }
    }

    /// How far back a change may reach.
    pub fn set_reach(&mut self, reach: Reach) {
        self.reach = reach;
    }

    /// The tone placement the changes follow, as the engine's own words do.
    pub fn set_style(&mut self, style: ToneStyle) {
        self.style = style;
    }

    /// Text typed without marks with the marks the dictionary gives it, learning nothing.
    pub fn restore(&self, text: &str, style: ToneStyle) -> String {
        let personal = lock(&self.dictionary).snapshot();
        restore_runs(text, |words| personal.restore(words, style))
    }

    fn margin(&self) -> Option<f64> {
        self.fix_margin
    }

    /// Whether the last commit ended in a word Đoán dấu fixed or marked, so that it shows other
    /// than typed: an undo would take that back. A fix the word made before it goes first, being
    /// the likelier mistake.
    pub fn can_undo(&self) -> bool {
        self.tail.is_some()
            && (self.run.as_ref()).is_some_and(|run| {
                let last = run.len().checked_sub(1);
                last.is_some_and(|k| {
                    !self.fix_held_back(k)
                        && (run.last_fix() == Some(k)
                            || run.shown().get(k) != self.typed.get(k) && !self.can_undo_earlier())
                })
            })
    }

    /// Word `typed` was reopened and committed again as `meant`: a correction when the two are a
    /// slip or two apart and only `meant` is a word. A word that is one was rewritten on purpose.
    /// Words that differ only in marks are Đoán dấu's to tell apart by the words around them.
    pub fn typed_over(&self, typed: &str, meant: &str, near: bool) {
        typed_over(&self.learning, &self.spelling, typed, meant, near);
    }

    /// What a word reopened now must carry for [`Diacritics::learns_since`].
    pub fn learning_epoch(&self) -> u64 {
        self.learning.epoch()
    }

    /// Whether learning is on and was neither turned off nor forgotten since `epoch`.
    pub fn learns_since(&self, epoch: u64) -> bool {
        self.learning.allows(epoch)
    }

    /// Where `typed` stands toward a correction, before something that may be taken back counts it.
    pub fn typed_over_state(&self, typed: &str) -> TypedOver {
        self.learning.typed_over_state(&typed.to_lowercase())
    }

    pub fn restore_typed_over(&self, typed: &str, after: &TypedOver, before: TypedOver) {
        self.learning
            .restore_typed_over(&typed.to_lowercase(), after, before);
    }

    /// Word `typed` was reopened and replaced by something other than one typed word.
    pub fn not_typed_over(&self, typed: &str) {
        self.learning.uncount_typed_over(&typed.to_lowercase());
    }

    /// The word `typed` became when it was typed over often enough.
    pub fn correction(&self, typed: &str) -> Option<String> {
        self.learning.correction(&typed.to_lowercase())
    }

    /// Backspace took a correction of `typed` back: it stays as typed.
    pub fn correction_taken_back(&self, typed: &str) {
        self.learning.drop_correction(&typed.to_lowercase());
    }

    /// Takes the last word committed out of the run when it was fixed, for the engine to reopen
    /// as typed. Returns the text the field shows from that word on, which the commit ended, and
    /// the word as typed. Committed again unchanged, it stays as typed and is learned so.
    pub fn has_changes(&self) -> bool {
        !self.changes.is_empty()
    }

    /// Takes the fix of the last word back: the text the field shows from it on, the word as
    /// typed, and the digits typed onto it (`1` in `chat1 `), which reopen with it.
    pub fn undo_fix(&mut self) -> Option<(String, String, String)> {
        self.settle_revert();
        // Until the front end applies the changes, the field does not show the fix.
        if !self.can_undo() || !self.changes.is_empty() {
            return None;
        }
        let tail = self.tail.clone().unwrap_or_default();
        // A macro's own digits and punctuation are no key typed after it.
        let macro_word = self
            .from_macro
            .last()
            .is_some_and(|&at| at + 1 == self.typed.len());
        let (shown, typed, from_macro) = self.pop_last_word(!macro_word)?;
        self.reopened = Some((typed.clone(), from_macro));
        let digits = tail
            .chars()
            .take(tail.chars().count().saturating_sub(1))
            .collect();
        Some((shown, typed, digits))
    }

    /// The last word the field shows, with the text after it.
    pub(crate) fn last_shown(&self) -> Option<String> {
        self.field
            .last()
            .map(|(word, after)| format!("{word}{after}"))
    }

    /// Whether mistyped syllables are fixed in this field.
    pub fn fixes(&self) -> bool {
        self.fix_margin.is_some() && !self.changes_nothing
    }

    /// Whether the run the next word joins fixes mistyped syllables: one going on keeps the
    /// level it began with.
    pub(crate) fn fixes_next_word(&self) -> bool {
        let going_on = |run: &&Run| !self.over && !run.is_full();
        let margin = match self.run.as_ref().filter(going_on) {
            Some(_) => self.run_margin,
            None => self.margin(),
        };
        margin.is_some() && !self.changes_nothing
    }

    /// Whether committing `word`, typed as the plain letters `keys`, may search the slips of the
    /// keys: only a word the table knows by neither reading can be a slip.
    pub(crate) fn may_search_slips(&self, word: &str, keys: &str) -> bool {
        let run = Run::new(lock(&self.dictionary).typing(), RAW_CONFIDENCE);
        let run = self.fixing(run, self.margin());
        self.fixes()
            && run.may_fix(word)
            && (keys == word || !has_any_vietnamese_rune(word) || run.may_fix(keys))
    }

    /// Takes the last word committed out of the run, for the engine to commit another in its
    /// place. False, changing nothing, when anything but its Space follows it.
    pub(crate) fn drop_last_word(&mut self) -> bool {
        self.pop_last_word(false).is_some()
    }

    /// The next `words` committed are not learned: the field may still keep what was typed.
    pub(crate) fn not_sure_of_next(&mut self, words: usize) {
        self.unsure_next = words;
    }

    /// Takes the last word committed out of the run for the engine to reopen: the text the field
    /// shows from it on, the word as committed, and whether a macro put it there.
    /// With `digits`, digits typed onto the word may come before the key that ended it.
    fn pop_last_word(&mut self, digits: bool) -> Option<(String, String, bool)> {
        // Only the key that ended the word may follow it, since the word reopens as letters
        // alone and anything else after it would be lost; digits reopen with it when the caller
        // keeps them.
        let kept_before_end = |t: &String| {
            let mut before = t.chars().rev().skip(1).peekable();
            before.peek().is_none() || digits && before.all(|c| c.is_ascii_digit())
        };
        if self.tail.as_ref().is_some_and(|t| !kept_before_end(t)) {
            return None;
        }
        let tail = self.tail.take()?;
        let run = self.run.as_mut()?;
        let shown = run.shown().last()?.clone() + &tail;
        run.pop();
        let run_len = run.len();
        let typed = self.typed.pop()?;
        let from_macro = self.from_macro.last() == Some(&self.typed.len());
        if from_macro {
            self.from_macro.pop();
        }
        let since = self.pop_began();
        // The word reopens as it began, so one begun before a forget stays out of learning.
        self.word_since = Some(since);
        self.picked.retain(|&k| k < self.typed.len());
        self.slip_close.retain(|&k| k < self.typed.len());
        self.plain.retain(|&k| k < self.typed.len());
        self.typed_marks.retain(|&k| k < self.typed.len());
        self.unmade_tones.retain(|(k, _)| *k < self.typed.len());
        self.toneless.retain(|&(k, _)| k < self.typed.len());
        self.left_typed.retain(|&k| k < self.typed.len());
        self.misspelt.retain(|(k, _)| *k < self.typed.len());
        self.own_ends = self.own_ends.min(self.typed.len());
        self.words -= 1;
        self.field.pop();
        self.over = false;
        self.learned = self.learned.min(run_len);
        // Every word before the one taken back was typed on.
        self.guess_end = run_len;
        self.changed_guesses.retain(|&k| k < run_len);
        self.later_fix = false;
        Some((shown, typed, from_macro))
    }

    /// How many times what was learned has been forgotten, to tell a word offered before.
    pub fn forgets(&self) -> u64 {
        self.learning.forgets()
    }

    /// Turns word completion on or off for this field.
    pub fn set_suggesting(&mut self, on: bool) {
        self.completer = on.then(|| shared_completer(lock(&self.dictionary).table()));
    }

    /// The words the run shows before the one being typed, as the box reads them; a run that ended
    /// leaves a sentence start. Costly, so a key reads them once for all the box offers.
    pub fn words_before(&self, style: ToneStyle) -> Vec<String> {
        if self.completer.is_none() {
            return Vec::new();
        }
        self.read_with_marks(self.shown_before(), style)
    }

    /// Up to `n` words that a word begun as `typed`, with keys `keys`, may grow into after
    /// `before`, the run's `words_before`, by the table and what was learned. Words have their
    /// tones placed as `style` says.
    pub fn suggestions(
        &self,
        before: &[String],
        typed: &str,
        keys: &str,
        n: usize,
        style: ToneStyle,
    ) -> Vec<String> {
        let Some(completer) = &self.completer else {
            return Vec::new();
        };
        let learned = lock(&self.dictionary).snapshot();
        let context: Vec<&str> = before.iter().map(String::as_str).collect();
        let recency = self.learning.recency();
        let lift = |word: &str| recency.lift(word);
        completer.complete_boosted(&learned, &context, typed, keys, n, style, &lift)
    }

    /// Up to `n` runs of up to `words` words that begin with a word begun as `typed`, with keys
    /// `keys`, after `before`, the run's `words_before`, best first; a run that makes a listed
    /// name gets its capitals (`viet` → `Việt Nam`).
    pub fn phrases(
        &self,
        before: &[String],
        typed: &str,
        keys: &str,
        words: usize,
        n: usize,
        style: ToneStyle,
    ) -> Vec<String> {
        let Some(completer) = &self.completer else {
            return Vec::new();
        };
        let (learned, table) = {
            let dictionary = lock(&self.dictionary);
            (dictionary.snapshot(), Arc::clone(dictionary.table()))
        };
        let mut context: Vec<&str> = before.iter().map(String::as_str).collect();
        // A first word left plain on purpose leads the table to runs it saw typed without marks.
        if self.starts_bare && context.first().is_some_and(|w| without_diacritics(w) == *w) {
            context.remove(0);
        }
        let least = [PHRASE_NEXT, PHRASE_THIRD];
        let runs = completer.phrases(&learned, &context, typed, keys, words, n, least, style);
        (runs.into_iter())
            .map(|run| {
                let parts: Vec<&str> = run.split(' ').collect();
                // The longest name the run begins with gets its capitals.
                let name = (2..=parts.len())
                    .rev()
                    .find(|&k| !in_capitals(typed) && is_listed_name(&table, &parts[..k]));
                let Some(k) = name else {
                    return run;
                };
                let capitals: Vec<String> = (parts.iter().enumerate())
                    .map(|(i, w)| {
                        if i < k {
                            super::capitalize_first(w)
                        } else {
                            w.to_string()
                        }
                    })
                    .collect();
                capitals.join(" ")
            })
            .collect()
    }

    /// Up to `n` words likely to follow the run's words, best first, for the box before a letter is
    /// typed: only right after a word and a space, and only when the first is likely enough.
    pub fn next_words(&self, n: usize, style: ToneStyle) -> Vec<String> {
        let Some(completer) = &self.completer else {
            return Vec::new();
        };
        if self.over || self.tail.as_deref() != Some(" ") {
            return Vec::new();
        }
        let shown = self.run.as_ref().map_or(&[][..], Run::shown);
        let read = self.read_with_marks(shown, style);
        let context: Vec<&str> = read.iter().map(String::as_str).collect();
        let least = if self.next_always { 0.0 } else { NEXT_SURE };
        next_words_after(&self.dictionary, completer, &context, n, style, least)
    }

    /// The spellings with marks of `typed`, a word without marks after `before`, the run's
    /// `words_before`: best first, with the share of `Completer::whole_words` and the listed name
    /// the best one begins when the next word is sure enough. None when the box offers no word of
    /// just those letters. A run's first word is left plain at its word end, so the box offers its
    /// marks instead; a later one gets them there, so it is offered them only `within_run` and
    /// while no marks are added.
    pub fn marked_word(
        &self,
        before: &[String],
        typed: &str,
        within_run: bool,
        style: ToneStyle,
    ) -> MarkedWord {
        // A word taken back out of a run leaves it empty, and the next word starts it anew.
        let starts_run =
            (self.run.as_ref()).is_none_or(|run| self.over || self.starts_bare && run.is_empty());
        let offered = starts_run || within_run && !self.marks_words();
        let Some(completer) = self.completer.as_ref().filter(|_| offered) else {
            return MarkedWord::default();
        };
        if without_diacritics(typed) != typed {
            return MarkedWord::default();
        }
        let context: Vec<&str> = if starts_run {
            Vec::new()
        } else {
            before.iter().map(String::as_str).collect()
        };
        let dictionary = lock(&self.dictionary);
        let learned = dictionary.snapshot();
        let table = Arc::clone(dictionary.table());
        let mut typing = dictionary.typing();
        drop(dictionary);
        let Some((words, whole)) = completer.whole_words(&learned, &context, typed, style) else {
            return MarkedWord::default();
        };
        if words.is_empty() {
            return MarkedWord::default();
        }
        for (k, word) in (context.iter().enumerate()).skip(context.len().saturating_sub(READ_BACK))
        {
            if self.kept_by_user(k, word) {
                // Two readings that are the same keep the word as it is.
                typing.push_either(word, word);
            } else {
                typing.push(word);
            }
        }
        typing.push(typed);
        let best = typing.choices(1, false, style).pop();
        let marks: Vec<String> = (best.into_iter().flat_map(|c| c.spellings))
            .filter(|s| without_diacritics(s) != *s)
            .collect();
        let name = marks.first().and_then(|first| {
            let (next, score) = (completer.next_words(&learned, &[first], 1, style)).pop()?;
            (score >= PAIR_SURE && makes_name(&table, first, &next)).then(|| {
                let name = format!("{} {next}", first.to_lowercase());
                if in_capitals(typed) {
                    name.to_uppercase()
                } else {
                    let words: Vec<String> = name.split(' ').map(super::capitalize_first).collect();
                    words.join(" ")
                }
            })
        });
        MarkedWord {
            marks,
            whole,
            name,
            starts_run: context.is_empty(),
        }
    }

    /// Whether the keys of a word being typed show as typed rather than as `composed`, after the
    /// words the run shows: `showing` says whether they do now, `english` whether the keys spell
    /// an English word.
    pub fn shows_keys(&self, composed: &str, keys: &str, showing: bool, english: bool) -> bool {
        if !self.marks_words() {
            return false;
        }
        if composed == keys {
            return showing;
        }
        let dictionary = lock(&self.dictionary);
        let growths = self
            .growths
            .get_or_init(|| shared_completer(dictionary.table()));
        let shown = self.shown_before();
        let context: Vec<&str> = shown.iter().map(String::as_str).collect();
        let share = growths.raw_share(dictionary.table(), &context, composed, keys);
        // A crude word is one the table must be surer of than RAW_CONFIDENCE: `sex` for sẽ.
        let crude = !shows_keys_at(Some(RAW_CONFIDENCE), keys, false);
        if english && !showing && !crude && share.is_some_and(|s| s >= ENGLISH_SHARE) {
            return true;
        }
        shows_keys_at(share, keys, showing)
    }

    /// Whether the words the run shows make `composed` the sure reading of `keys`, which spell an
    /// English word the table knows too: bánh before `test` asks for tét.
    pub fn syllable_follows(&self, composed: &str, keys: &str) -> bool {
        let shown = self.shown_before();
        if shown.is_empty() {
            return false;
        }
        let dictionary = lock(&self.dictionary);
        let table = dictionary.table();
        if table.count(keys) == 0.0 {
            return false;
        }
        let growths = self.growths.get_or_init(|| shared_completer(table));
        let context: Vec<&str> = shown.iter().map(String::as_str).collect();
        (growths.raw_share(table, &context, composed, keys))
            .is_some_and(|share| share <= 1.0 - RAW_CONFIDENCE)
    }

    /// How likely `word` is after the words the run shows, with `before` in place of the last:
    /// for two words that could follow the same one.
    pub(crate) fn weight_after(&self, before: &str, word: &str) -> f64 {
        let dictionary = lock(&self.dictionary);
        let growths = self
            .growths
            .get_or_init(|| shared_completer(dictionary.table()));
        let shown = self.shown_before();
        let mut context: Vec<&str> = shown.iter().map(String::as_str).collect();
        context.pop();
        context.push(before);
        growths.exact_word_weight(dictionary.table(), None, &context, word)
    }

    /// How often each of `words` occurs in the table, case and tone place aside.
    pub fn word_counts(&self, words: &[&str]) -> Vec<f64> {
        let dictionary = lock(&self.dictionary);
        let table = dictionary.table();
        words.iter().map(|w| table.count(w)).collect()
    }

    /// How likely each key tried is after the words the run shows, by the words it grows into or
    /// the word it ends, with what was learned when `learned` says so; 0 for None. All are weighed
    /// on one snapshot, so they compare. All are 0 when Space ends a bare word Đoán dấu may mark,
    /// since only its guess tells which word the field ends up with.
    pub fn key_weights(&self, tried: &[Option<Tried>], learned: bool) -> Vec<f64> {
        let dictionary = lock(&self.dictionary);
        let growths = self
            .growths
            .get_or_init(|| shared_completer(dictionary.table()));
        let personal = learned.then(|| dictionary.snapshot());
        let shown = self.shown_before();
        let context: Vec<&str> = shown.iter().map(String::as_str).collect();
        let weigh = |w: &TriedWord| {
            let (table, personal) = (dictionary.table(), personal.as_deref());
            if w.tone_only {
                growths.word_weight(table, personal, &context, &w.typed)
                    + growths.prefix_weight(table, personal, &context, &w.keys, &w.keys)
                    + TONE_MID_WORD_SHARE
                        * growths.prefix_weight(table, personal, &context, &w.typed, &w.keys)
            } else {
                growths.prefix_weight(table, personal, &context, &w.typed, &w.keys)
            }
        };
        let mut unsure = false;
        let weights = (tried.iter())
            .map(|t| match t {
                None => 0.0,
                Some(Tried::Grows(w)) => weigh(w),
                Some(Tried::Ends { word, guessed }) => {
                    let (table, personal) = (dictionary.table(), personal.as_deref());
                    let exact = growths.exact_word_weight(table, personal, &context, word);
                    unsure |= *guessed
                        && !self.changes_nothing
                        && self.adds_marks
                        && without_diacritics(word) == *word
                        && !self.keeps_plain(word)
                        && !(learned && self.learning.keeps_as_typed(word))
                        && growths.word_weight(table, personal, &context, word) > exact;
                    exact
                }
            })
            .collect();
        if unsure {
            return vec![0.0; tried.len()];
        }
        weights
    }

    /// Takes the words of the last pick back out of the run: the text the field shows from them
    /// to the cursor. None when the last words are not those, or before the changes are applied.
    pub fn take_back_pick(&mut self) -> Option<String> {
        self.settle_revert();
        if self.last_pick == 0 || self.pick_split {
            return None;
        }
        let first = self.typed.len().checked_sub(self.last_pick)?;
        let all_picked = (first..self.typed.len()).all(|k| self.picked.contains(&k));
        // A word reopens only after the one key that ended it, so check all before taking any.
        let between = self.field.len().checked_sub(self.last_pick)?..self.field.len() - 1;
        let single_keys = (self.field[between].iter()).all(|(_, after)| after.chars().count() <= 1);
        if !self.changes.is_empty() || !all_picked || !single_keys {
            return None;
        }
        let mut shown = self.pop_last_word(false)?.0;
        for _ in 1..self.last_pick {
            // The word before ends with what the field shows between the two.
            self.tail = self.field.last().map(|(_, after)| after.clone());
            shown = self.pop_last_word(false)?.0 + &shown;
        }
        self.last_pick = 0;
        Some(shown)
    }

    /// Whether the last commit ended in a word that made the word before it fixed: an undo would
    /// take that fix back.
    pub fn can_undo_earlier(&self) -> bool {
        self.later_fix
            && self.tail.is_some()
            && self.reach == Reach::Run
            && (self.run.as_ref()).is_some_and(|run| {
                let k = run.len().checked_sub(2);
                run.last_fix() == k && k.is_some_and(|k| !self.fix_held_back(k))
            })
    }

    /// Whether the fix of word `k` only added a tone and so never reached the field.
    fn fix_held_back(&self, k: usize) -> bool {
        (self.toneless.iter()).any(|(at, _)| *at == k)
            && (self.run.as_ref()).is_some_and(|run| run.shown().get(k) == self.typed.get(k))
    }

    /// The fix the last word committed offers for the word before it, once nothing follows the key
    /// that ended it: the text the field shows from that word to the cursor, and the text to show
    /// there instead.
    pub fn slip_offer(&self) -> Option<Replacement> {
        // Until the front end applies the changes, the field may not show the word.
        if self.tail.is_none() || !self.changes.is_empty() {
            return None;
        }
        let run = self.run.as_ref()?;
        let offer = run.offer(self.style)?;
        let from = self.words.checked_sub(2)?.checked_sub(self.field_start)?;
        if self.field.get(from).map(|(w, _)| w) != run.shown().get(offer.at) {
            return None;
        }
        let new = (self.field.iter().skip(from).enumerate())
            .flat_map(|(k, (word, after))| {
                [if k == 0 { &offer.word } else { word }, after].map(String::as_str)
            })
            .collect();
        Some((self.field_text(from), new))
    }

    /// The words a slip left as typed may be (`set_slip_choosing`), once nothing follows the key
    /// that ended it: for each, best first, the text the field shows from that word to the cursor
    /// and the text to show there instead.
    pub fn slip_choices(&self) -> Vec<Replacement> {
        // Until the front end applies the changes, the field may not show the word.
        let stale = self.choices_forgets != self.learning.forgets();
        if self.tail.is_none() || !self.changes.is_empty() || stale {
            return Vec::new();
        }
        let shown = self
            .run
            .as_ref()
            .and_then(|run| run.shown().get(self.choice_at));
        let from = (self.words.checked_sub(1)).and_then(|w| w.checked_sub(self.field_start));
        let Some(from) = from.filter(|&from| self.field.get(from).map(|(w, _)| w) == shown) else {
            return Vec::new();
        };
        let forwarded = self.forwarded();
        let old = self.field_text(from) + forwarded;
        (self.choices.iter())
            .map(|word| {
                let new: String = (self.field.iter().skip(from).enumerate())
                    .flat_map(|(k, (shown, after))| {
                        [if k == 0 { word } else { shown }, after].map(String::as_str)
                    })
                    .collect();
                (old.clone(), new + forwarded)
            })
            .collect()
    }

    /// Choice `i` of `slip_choices`, with the word as typed and the learning epoch it began at.
    pub fn choice_typed(&self, i: usize) -> Option<(String, String, u64)> {
        let typed = self.typed.get(self.choice_at)?.clone();
        let (epoch, _) = self.began_of(self.choice_at);
        Some((self.choices.get(i)?.clone(), typed, epoch))
    }

    /// Makes choice `i` of `slip_choices`, which the user picked: the word stays as picked.
    /// Returns what `slip_choices` gave for it, for the front end to apply.
    pub fn take_slip_choice(&mut self, i: usize) -> Option<Replacement> {
        self.settle_revert();
        let replacement = self.slip_choices().into_iter().nth(i)?;
        let word = self.choices.get(i)?.clone();
        let at = self.choice_at;
        let run = self.run.as_mut()?;
        let change = Change {
            first: at,
            old: vec![run.shown().get(at)?.clone()],
            new: vec![word.clone()],
        };
        // Kept, it is guessed no more; applied, the run knows the field shows it.
        if run.keep(at, &word).is_some() {
            if !run.apply(&change) {
                return None;
            }
        } else {
            // Kept as typed already: the word chosen, the last one, goes in anew in its place.
            run.pop();
            run.push_as_typed(&word);
        }
        let from = self.words - 1 - self.field_start;
        self.field[from].0 = word;
        self.choices.clear();
        Some(replacement)
    }

    /// The words a slip left as typed may be, best first: those scoring no more than
    /// `CHOICE_GAP` below the best, when keeping the slip beats the best by no more than
    /// `CHOICE_FLOOR`. The last words of the field are their context.
    fn choices_for(&self, typed: &str, words: &[WordNear]) -> Vec<String> {
        // The run's words before it, as for a fix: a sentence end leaves none.
        let before: Vec<&String> = (self.run.iter())
            .flat_map(|run| {
                run.context()
                    .iter()
                    .chain(&run.shown()[..run.len().saturating_sub(1)])
            })
            .collect();
        let choosing = Choosing {
            dictionary: &self.dictionary,
            margin: self.run_margin,
            wide: self.wide,
            style: self.style,
        };
        choosing.choices(&before, typed, words)
    }
}

/// `word` with the capitals of `typed`.
fn in_case_of(typed: &str, word: &str) -> String {
    match super::LetterCase::of(typed) {
        super::LetterCase::Capitalized => super::capitalize_first(word),
        super::LetterCase::Capitals => word.to_uppercase(),
        _ => word.to_string(),
    }
}

/// Adds to `words` those of `unreached` it lacks.
fn add_unreached(words: &mut Vec<WordNear>, unreached: Vec<WordNear>) {
    for far in unreached {
        if !words.iter().any(|w| w.word == far.word) {
            words.push(far);
        }
    }
}

fn plain_nearby(word: &str) -> Nearby<'_> {
    Nearby {
        word,
        cost: 0.0,
        keep_bonus: 0.0,
        later_bonus: 0.0,
    }
}

/// How far the chat word `meant` scores above `typed` after the words `before`, and before `next`
/// when that is typed already.
fn chat_word_margin(
    dictionary: &Mutex<Dictionary>,
    before: &[&String],
    typed: &str,
    meant: &str,
    next: Option<&str>,
) -> Option<f64> {
    let mut typing = lock(dictionary).typing();
    for word in &before[before.len().saturating_sub(2)..] {
        typing.push(word);
    }
    typing.push(typed);
    let at = typing.len() - 1;
    if let Some(next) = next {
        typing.push(next);
    }
    let fix = typing.fix_marks(at, false, &[plain_nearby(meant)])?;
    Some(fix.margin)
}

/// What weighing the words a slip may be reads from the engine, apart from the run, so that a
/// word may be weighed while the run takes it.
struct Choosing<'a> {
    dictionary: &'a Mutex<Dictionary>,
    margin: Option<f64>,
    wide: bool,
    style: ToneStyle,
}

impl Choosing<'_> {
    /// `Diacritics::choices_for`, after the words `before`.
    fn choices(&self, before: &[&String], typed: &str, words: &[WordNear]) -> Vec<String> {
        let nearby = weighed(words, self.margin, self.wide);
        let mut typing = lock(self.dictionary).typing();
        for word in &before[before.len().saturating_sub(2)..] {
            typing.push(word);
        }
        typing.push(UNKNOWN_WORD);
        let last = typing.len() - 1;
        // A slip offered is taken as mistyped, as wide fixing takes it.
        let scoring = FixScoring {
            keep_penalty: WIDE_KEEP_PENALTY,
            nearby_share: NEARBY_SHARE,
        };
        let mut rated: Vec<(String, f64)> = (nearby.iter())
            .filter_map(|near| {
                typing.fix_nearby_with(last, false, std::slice::from_ref(near), &scoring)
            })
            .map(|fix| (fix.word, fix.over_keep))
            .collect();
        rated.sort_by(|a, b| b.1.total_cmp(&a.1));
        let mut seen = Vec::new();
        rated.retain(|(word, _)| {
            !seen.contains(word) && {
                seen.push(word.clone());
                true
            }
        });
        let Some(&(_, best)) = rated.first().filter(|(_, best)| *best >= -CHOICE_FLOOR) else {
            return Vec::new();
        };
        (rated.into_iter())
            .take_while(|(_, score)| *score >= best - CHOICE_GAP)
            .take(MAX_CHOICES)
            .map(|(spelled, _)| {
                // The engine's own spelling of the word keeps the tone style it types in.
                let word = (words.iter())
                    .find(|w| stored_spelling(&w.word) == spelled)
                    .map_or_else(
                        || timsen::with_style(&spelled, self.style),
                        |w| w.word.clone(),
                    );
                in_case_of(typed, &word)
            })
            .collect()
    }
}

impl Diacritics {
    /// Makes the fix `slip_offer` returns, which the user picked: the word stays as picked.
    /// Returns what `slip_offer` returned, for the front end to apply.
    pub fn take_slip_offer(&mut self) -> Option<Replacement> {
        self.settle_revert();
        let replacement = self.slip_offer()?;
        let offer = self.run.as_mut()?.take_offer(self.style)?;
        let from = self.words - 2 - self.field_start;
        self.field[from].0 = offer.word;
        Some(replacement)
    }

    /// The text the field shows from the word `undo_earlier_fix` would bring back to the cursor.
    pub fn earlier_fix_shown(&self) -> Option<String> {
        // Until the front end applies the changes, the field does not show the fix.
        if !self.can_undo_earlier() || !self.changes.is_empty() {
            return None;
        }
        let from = self.words.checked_sub(2)?.checked_sub(self.field_start)?;
        Some(self.field_text(from))
    }

    /// Takes back the fix the last word committed made to the word before it, which stays as
    /// typed from then on and is learned so. Returns the text the field shows from that word to
    /// the cursor, and the text to show there instead.
    pub fn undo_earlier_fix(&mut self) -> Option<Replacement> {
        self.settle_revert();
        self.earlier_fix_shown()?;
        self.later_fix = false;
        let run = self.run.as_mut()?;
        let at = run.len() - 2;
        run.keep(at, &self.typed[at]);
        // Only this word, which is what `earlier_fix_shown` had checked: what the run now reads
        // otherwise around it changes with the next word, as any guess does.
        let change = Change {
            first: at,
            old: vec![run.shown()[at].clone()],
            new: vec![self.typed[at].clone()],
        };
        if !run.apply(&change) {
            return None;
        }
        let end = self.words - 1;
        self.queue(change, end);
        self.put_back_as_typed(at);
        self.pull_field_change()
    }

    /// The words of the run the revert key puts back as typed: those Đoán dấu changed, within
    /// `scope`. In a run typed without a single mark the guess marks nearly every word, so only
    /// fixed letters go back there; with no fixed letters the marks go back, as the run may have
    /// been meant without them (kho ca dao).
    fn revert_targets(&self, scope: RevertScope) -> Vec<usize> {
        let Some(run) = self.run.as_ref().filter(|_| self.reach == Reach::Run) else {
            return Vec::new();
        };
        let shown = run.shown();
        let words = 0..shown.len().min(self.typed.len());
        let letters_fixed = |i: usize| {
            !self.from_macro.contains(&i)
                && without_diacritics(&self.typed[i]) != without_diacritics(&shown[i])
        };
        let marks_typed = self.typed.iter().any(|w| without_diacritics(w) != *w);
        let marks_too = marks_typed || !words.clone().any(letters_fixed);
        words
            .filter(|&i| {
                let in_scope = match scope {
                    RevertScope::Run => true,
                    RevertScope::LastWords(n) => i + n >= shown.len(),
                    RevertScope::Unsure => {
                        letters_fixed(i)
                            || (run.confidence(i, self.over, self.style))
                                .is_some_and(|c| c < UNSURE)
                    }
                };
                self.typed[i] != shown[i]
                    && !self.from_macro.contains(&i)
                    && (marks_too || letters_fixed(i))
                    && in_scope
            })
            .collect()
    }

    /// Where word `at` of the run is among the words the field shows.
    fn field_index(&self, at: usize) -> Option<usize> {
        let run = self.run.as_ref()?;
        (self.words.checked_sub(run.len().checked_sub(at)?)?).checked_sub(self.field_start)
    }

    /// The text the field shows from the first word `revert` would change to the cursor, for the
    /// front end to check first; None when it would change nothing.
    pub fn revert_shown(&self, scope: RevertScope) -> Option<String> {
        // Until the front end applies the changes, the field does not show them.
        if !self.changes.is_empty() {
            return None;
        }
        let first = match &self.reverted {
            Some(reverted) => reverted.first,
            None => *self.revert_targets(scope).first()?,
        };
        Some(self.field_text(self.field_index(first)?))
    }

    /// Puts the words `revert_shown` found back as typed, where they stay; right after that, puts
    /// them back as Đoán dấu had them. Returns the text the field shows from the first of them to
    /// the cursor, and the text to show there instead.
    pub fn revert(&mut self, scope: RevertScope) -> Option<Replacement> {
        self.revert_shown(scope)?;
        let targets = self.reverted.is_none().then(|| self.revert_targets(scope));
        let reverted = self.reverted.take();
        let run = self.run.as_mut()?;
        let change = match (reverted, targets) {
            (Some(reverted), _) => {
                let end = reverted.first + reverted.guessed.len();
                let old = run.shown().get(reverted.first..end)?.to_vec();
                for held in reverted.held {
                    run.release(held);
                }
                Change {
                    first: reverted.first,
                    old,
                    new: reverted.guessed,
                }
            }
            (None, Some(targets)) => {
                let (&first, &last) = (targets.first()?, targets.last()?);
                let guessed = run.shown().get(first..=last)?.to_vec();
                let mut new = guessed.clone();
                let mut held = Vec::new();
                for i in targets {
                    if let Some(h) = run.keep(i, &self.typed[i]) {
                        new[i - first] = self.typed[i].clone();
                        held.push(h);
                    }
                }
                self.reverted = Some(Reverted {
                    held,
                    first,
                    guessed: guessed.clone(),
                });
                Change {
                    first,
                    old: guessed,
                    new,
                }
            }
            (None, None) => return None,
        };
        if !run.apply(&change) {
            self.reverted = None;
            return None;
        }
        let end = self.words - (run.len() - change.first - change.old.len());
        self.queue(change, end);
        self.later_fix = false;
        self.pull_field_change()
    }

    /// The words the revert key put back stay so: each counts toward being learned as typed.
    fn settle_revert(&mut self) {
        if let Some(reverted) = self.reverted.take() {
            for held in reverted.held {
                self.put_back_as_typed(held.at());
            }
        }
    }

    /// Word `at` of the run was put back as typed after its fix: learned so once that happened
    /// often enough, and not learned at all until then. A macro's word is never learned.
    fn put_back_as_typed(&mut self, at: usize) {
        if self.from_macro.contains(&at) || self.begun_before.contains(&at) {
            return;
        }
        let kept = {
            // Checked under the lock a forget takes, so a forget never comes between the check
            // and the word going on the list.
            let _dictionary = lock(&self.dictionary);
            self.learning.allows(self.run_epoch) && self.learning.kept(&self.typed[at])
        };
        if kept {
            self.learn_as_typed(at);
        } else {
            self.held.push(at);
        }
    }

    /// Learns word `at` of the run as typed: with the rest of the run when that is still to come,
    /// alone when the words around it are learned already.
    fn learn_as_typed(&mut self, at: usize) {
        if at >= self.learned {
            self.undone.push(at);
            return;
        }
        if self.from_macro.contains(&at) {
            return;
        }
        let mut run = vec![None; self.typed.len()];
        run[at] = Some(self.typed[at].as_str());
        // Checked under the lock a forget takes, as in `learn`.
        let mut dictionary = lock(&self.dictionary);
        if self.learning.allows(self.run_epoch) {
            self.teach(&mut dictionary, &run);
        }
    }

    /// What the engine committed at a word end, and its keys; `typed` is false for a macro's text.
    /// Anything but letters and spaces ends the run where it stands, so a macro of two sentences
    /// makes two runs. `near` is asked about a typed word nothing knows.
    pub fn committed(
        &mut self,
        text: &str,
        keys: &str,
        typed: bool,
        near: WordsNear,
        marks: Option<MarksNear>,
    ) {
        self.take_in(text, keys, typed.then_some((near, marks)), false);
    }

    /// A chat abbreviation's text: its words are context for the others, never guessed and never
    /// learned.
    pub fn committed_as_written(&mut self, text: &str) {
        self.take_in(text, "", None, true);
    }

    /// Words picked from the suggestion box and the space after them: never guessed, and learned
    /// as typed with marks, since the user chose that spelling.
    pub fn committed_as_picked(&mut self, text: &str) {
        self.take_in(text, "", None, true);
        self.last_pick = 0;
        for _ in words_of(text) {
            let Some(at) = self.typed.len().checked_sub(self.last_pick + 1) else {
                break;
            };
            let Some(i) = self.from_macro.iter().rposition(|&k| k == at) else {
                break;
            };
            self.from_macro.remove(i);
            self.picked.push(at);
            self.last_pick += 1;
        }
        self.picked.sort_unstable();
        self.pick_split = self.last_pick < words_of(text).len();
    }

    /// A word typed and committed as its keys because the words before made them sure, with
    /// what they compose: the word stays on its keys until the composed one wins as surely.
    pub fn committed_on_keys(&mut self, text: &str, keys: &str, composed: &str, near: WordsNear) {
        self.take_in_on_keys(text, keys, Some((near, None)), false, Some(composed));
    }

    fn take_in(
        &mut self,
        text: &str,
        keys: &str,
        near: Option<(WordsNear, Option<MarksNear>)>,
        written: bool,
    ) {
        self.take_in_on_keys(text, keys, near, written, None);
    }

    /// [`Diacritics::take_in`] for a word whose keys showed as typed, when `on_keys` gives what
    /// they compose.
    fn take_in_on_keys(
        &mut self,
        text: &str,
        keys: &str,
        near: Option<(WordsNear, Option<MarksNear>)>,
        written: bool,
        on_keys: Option<&str>,
    ) {
        // The keys end with the one that ended the word, and read one word only.
        let keys = keys.trim_end_matches(|c: char| !c.is_alphanumeric());
        let keys = (words_of(text).len() == 1).then_some(keys);
        let misspelt = self.misspelt_keys.take().filter(|_| keys.is_some());
        self.settle_revert();
        self.drop_forgotten_run();
        if !text.is_empty() {
            self.last_pick = 0;
        }
        self.later_fix = false;
        self.choices.clear();
        let reopened = self.reopened.take();
        let last = text.rfind(char::is_alphabetic);
        let tail = last.map(|i| text[i..].chars().skip(1).collect());
        let (mut open, mut brought_words) = (false, false);
        for piece in text.split_inclusive(|c: char| !c.is_alphabetic()) {
            let word = piece.trim_end_matches(|c: char| !c.is_alphabetic());
            let after = piece[word.len()..].to_string();
            if !word.is_empty() {
                // The words of one commit, as a macro's, end together, through the key that ends
                // them; a stop before the first is still the key after the word before.
                if !brought_words {
                    self.own_ends = self.run.as_ref().map_or(0, Run::len);
                    brought_words = true;
                }
                let taken_back = !open && reopened.as_ref().is_some_and(|(w, _)| w == word);
                let on_keys = on_keys.filter(|_| keys.is_some() && !taken_back);
                // With no keys of its own to show a slip, it was meant as it is.
                let english = self.split_word && keys.is_none() && self.is_only_english(word);
                let as_typed = written || taken_back || english;
                match misspelt.as_deref().filter(|_| !as_typed) {
                    Some(misspelt) => self.push_misspelt(word, misspelt, near),
                    None => self.push(word, keys, as_typed, on_keys, near),
                }
                if near.is_none() || taken_back && reopened.as_ref().is_some_and(|(_, m)| *m) {
                    self.from_macro.push(self.typed.len() - 1);
                }
                if taken_back {
                    self.put_back_as_typed(self.typed.len() - 1);
                }
                self.field.push((word.to_string(), after));
                open = true;
            } else if let Some((_, last)) = self.field.last_mut() {
                last.push_str(&after);
            }
            if piece.ends_with(|c: char| !c.is_alphabetic() && c != ' ') {
                // A digit after a space begins a word of its own, so the word before is not the
                // last; right after the word it is part of it.
                let apart = (self.field.last()).is_none_or(|(_, after)| after.len() > piece.len());
                let newer = !open && apart && piece.ends_with(char::is_alphanumeric);
                let settled = self.space_settles && self.space_after_last();
                if self.reach == Reach::Run || !newer && !settled {
                    self.change(true);
                }
                self.end_run(true);
                open = false;
            }
        }
        if open {
            self.change(false);
        }
        self.leave_words.clear();
        self.unweighed_misspelt.clear();
        // Only now: the run this commit's words started has forgotten the tail of the one before.
        self.tail = tail;
        self.word_since = None;
    }

    /// The field no longer shows the space the last commit ended with: a mark typed next took its
    /// place. False, changing nothing, when that commit ended with anything else.
    pub fn drop_space_after_last(&mut self) -> bool {
        match self.field.last_mut() {
            Some((_, after)) if after == " " => {
                after.clear();
                self.tail = None;
                true
            }
            _ => false,
        }
    }

    /// A character the engine forwards right after the word it committed, such as `…`: the field
    /// puts it after that word, so the run ends there as at `.`, and the fix can still be undone.
    pub fn ended_at_char(&mut self, key: char) {
        self.ended_at_key(true);
        // The changes keep to what the engine committed; the field adds the key after them.
        if let Some((_, after)) = self.field.last()
            && after.chars().all(|c| c.is_ascii_digit())
        {
            self.tail = Some(format!("{after}{key}"));
        }
    }

    /// A key the engine forwards (Enter, Tab, a symbol after a space): the run ends where it is,
    /// and the key, such as Home, may move the cursor off the last word, so its fix stays.
    /// `typed_on` is false for a key that may be about to remove that word.
    pub fn ended_at_key(&mut self, typed_on: bool) {
        self.settle_revert();
        self.drop_forgotten_run();
        let settled = self.space_settles && self.space_after_last();
        if self.reach == Reach::Run || !settled {
            self.change(true);
        }
        self.end_run(typed_on);
        self.reopened = None;
        self.tail = None;
        self.later_fix = false;
    }

    /// A key the engine never sees typed on from the last word, as Enter after a space does: the
    /// run ends there with that word left alone.
    pub fn typed_on(&mut self) {
        self.settle_revert();
        self.end_run(true);
    }

    /// The front end took `word` back from the field to type on, so it was not left alone. One not
    /// learned yet stays in the run unlearned, to be learned as what it is ended as.
    pub fn taken_back(&mut self, word: &str) {
        if self
            .counted_last
            .as_ref()
            .is_some_and(|(last, _)| last == word)
        {
            self.erased_back();
        }
        let last = self.typed.len().checked_sub(1);
        if let Some(k) = last.filter(|&k| k >= self.learned && self.typed[k] == word) {
            self.held.push(k);
        }
        if let Some(k) = last.filter(|&k| self.typed[k] == word) {
            self.reopened_since = Some(self.began_of(k));
        }
        let shown_last = self.run.as_ref().and_then(|r| r.shown().get(last?));
        if shown_last.is_some_and(|s| s == word) {
            self.changed_guesses.extend(last);
        } else if self.run.is_none() {
            self.left_guesses.clear();
        }
    }

    /// The word the front end took back is the last one with the keys its Space dropped: it reopens
    /// as that word began. The words Space made of it were not meant, so none is learned.
    pub fn taken_back_with_tail(&mut self) {
        (self.held).extend(self.own_ends.max(self.learned)..self.typed.len());
        if let Some(k) = self.typed.len().checked_sub(1) {
            self.reopened_since = Some(self.began_of(k));
        }
    }

    /// The user changed the words of `text` with Cứu dấu or typed over them, at a place it cannot
    /// tell: none of their guesses is left alone.
    pub fn guess_changed(&mut self, text: &str) {
        for word in words_of(text) {
            if let Some(run) = &self.run {
                let shown = run.shown().iter().take(self.typed.len()).enumerate();
                let changed: Vec<usize> =
                    shown.filter(|(_, s)| *s == word).map(|(k, _)| k).collect();
                self.changed_guesses.extend(changed);
            }
            for w in self
                .left_guesses
                .iter_mut()
                .flat_map(|l| l.words.iter_mut())
            {
                if w.as_deref() == Some(word) {
                    *w = None;
                }
            }
        }
    }

    /// A change was dropped before the field showed it, so what the field shows is not known.
    pub fn edit_dropped(&mut self) {
        self.unshown = true;
        self.left_guesses.clear();
    }

    /// Backspace came before any other word: it may be erasing the word that was just counted as
    /// left alone, and an app that shows none of its text cannot tell.
    pub fn erased_back(&mut self) {
        let current = self.learning.forgets();
        if let Some((word, _)) = self.counted_last.take().filter(|(_, n)| *n == current) {
            self.learning.uncount(&word);
        }
        // With the run gone, the word erased cannot be told apart, so nothing waits.
        match self.typed.len().checked_sub(1) {
            Some(last) if self.run.is_some() => self.changed_guesses.push(last),
            _ => self.left_guesses.clear(),
        }
    }

    /// The field sent its text: the run ends with its last word left alone, and nothing changes.
    pub fn sent(&mut self) {
        self.settle_revert();
        self.end_run(true);
        // Nothing sent can be erased any more, so guesses left alone count now.
        self.counted_last = None;
        self.set_aside_guesses();
        self.learn_left_guesses();
    }

    /// A reset: the cursor moved or the field lost focus, so the field no longer holds the run
    /// where its changes would go. The run ends without changing anything.
    pub fn reset(&mut self) {
        self.settle_revert();
        self.end_run(false);
        self.set_aside_guesses();
        self.forget_run();
        self.changes.clear();
        self.words = 0;
        self.field.clear();
        self.field_start = 0;
    }

    fn change(&mut self, ended: bool) {
        let Some(run) = (self.run.as_mut()).filter(|_| !self.over && !self.changes_nothing) else {
            return;
        };
        let mut change = run.change(ended, self.reach, self.style);
        if !self.misspelt.is_empty() {
            let unfixed = |k, new: &str| self.misspelt.iter().any(|(at, w)| *at == k && w == new);
            change = change.and_then(|c| {
                let new = c.new.clone();
                let first = c.first;
                keeping(c, |k| unfixed(k, &new[k - first]))
            });
        }
        // A listed name or saying is no guess, so it keeps its marks there too.
        // A misspelling differs from the word meant in its marks alone, yet is a slip.
        let slip_first = self.misspelt.iter().any(|(at, _)| *at == 0);
        if self.starts_bare && !slip_first && run.listed(ended).first() != Some(&true) {
            let typed = self.typed.first().map_or("", String::as_str);
            if self.reach == Reach::Run {
                change = with_first(run.shown(), change, typed);
            }
            change = change.and_then(|c| unmarked_first(c, typed));
        }
        if !self.left_typed.is_empty() {
            change = change.and_then(|c| keeping(c, |k| self.left_typed.contains(&k)));
        }
        let marked = |k| self.typed_marks.contains(&k);
        if !self.adds_marks {
            let lacks_tone = |k, new: &str| adds_only_a_tone(&self.toneless, k, new);
            let misspelt = |k| self.misspelt.iter().any(|(at, _)| *at == k);
            let its_marks = |k, new: &str| {
                let unmade = self.unmade_tones.iter().find(|(at, _)| *at == k);
                marked(k) && unmade.is_none_or(|(_, tones)| tones.contains(&tone_of(new)))
            };
            change = change.and_then(|c| with_typed_marks(c, misspelt, its_marks, lacks_tone));
        }
        // Only a word's own end may give it marks: later words leave a word typed plain as it is.
        // A listed name or saying is no guess, so its first words still take their marks once
        // the rest is typed. Only a whole run reaches past the last word.
        if self.reach == Reach::Run {
            let listed = run.listed(ended);
            // A macro's trigger keys are no mark typed for the words it wrote.
            let typed_with_marks = |k| marked(k) && !self.from_macro.contains(&k);
            let exempt = |k| typed_with_marks(k) || listed.get(k) == Some(&true);
            let before_last = run.len().checked_sub(2);
            let new_at = |c: &Option<Change>, k: usize| {
                c.as_ref()
                    .and_then(|c| c.new.get(k.checked_sub(c.first)?).cloned())
            };
            let meant = before_last.and_then(|k| new_at(&change, k));
            change = change.and_then(|c| without_marks_added_before(c, self.own_ends, exempt));
            // The field never shows a fix kept back, so Backspace has none to take back.
            if meant.is_some() && before_last.and_then(|k| new_at(&change, k)) != meant {
                self.later_fix = false;
            }
        }
        if let Some(change) = change
            && run.apply(&change)
        {
            let end = self.words - (run.len() - change.first - change.old.len());
            self.queue(change, end);
        }
    }

    /// Lets the run read a listed English word typed without marks as typed too, where marks are
    /// added: one more reading for the words around it to weigh, not a rule.
    fn or_as_typed(&self, typing: timsen::Typing<'static>) -> timsen::Typing<'static> {
        if !self.adds_marks {
            return typing;
        }
        let english = Arc::clone(&self.english);
        typing.or_as_typed(Arc::new(move |_, word| {
            english.contains(word).then_some(ENGLISH_AS_TYPED_COST)
        }))
    }

    fn push(
        &mut self,
        word: &str,
        keys: Option<&str>,
        as_typed: bool,
        on_keys: Option<&str>,
        near: Option<(WordsNear, Option<MarksNear>)>,
    ) {
        let (near, marks) = near.unzip();
        let leave = std::mem::take(&mut self.leave_next_typed)
            || !self.leave_words.is_empty() && self.leave_words.contains(&word.to_lowercase());
        if self.over {
            self.set_aside_guesses();
            self.forget_run();
        }
        if self.run.as_ref().is_some_and(Run::is_full) {
            // The full run ends here: its last change before the words of the next run arrive.
            // Its last word is no longer the last one typed, so only a whole-run field takes it.
            if self.reach == Reach::Run {
                self.change(true);
            }
            self.learn(true);
            self.set_aside_guesses();
            let typing = self.or_as_typed(lock(&self.dictionary).typing());
            let next = self.run.take().map(|full| full.next(typing));
            self.run = next.map(|run| self.fixing(run, self.margin()));
            self.run_margin = self.margin();
            self.starts_bare = false;
            self.run_epoch = self.learning.epoch();
            self.run_forgets = self.learning.forgets();
            self.typed.clear();
            self.typed_marks.clear();
            self.unmade_tones.clear();
            self.toneless.clear();
            self.left_typed.clear();
            self.misspelt.clear();
            self.own_ends = 0;
            self.undone.clear();
            self.held.clear();
            self.from_macro.clear();
            self.begun_before.clear();
            self.began.clear();
            self.picked.clear();
            self.slip_close.clear();
            self.plain.clear();
            self.learned = 0;
        }
        if self.run.is_none() {
            self.run_margin = self.margin();
            self.run_epoch = self.learning.epoch();
            self.run_forgets = self.learning.forgets();
            self.starts_bare = !self.first_marked;
        }
        let meant_plain = !as_typed && on_keys.is_none() && self.keeps_plain(word);
        let kept = self.learning.keeps_as_typed(word) || crate::chat_words::holds(word);
        let mark_key_apart = keys.is_some_and(|k| self.has_mark_key_apart(k));
        let rare = could_be_meant(word) && self.rare(word);
        let run = match self.run.take() {
            Some(run) => run,
            None => self.new_run(),
        };
        // A fix made after the next word changes the word before the last, and a field can start
        // to show its text during the run.
        let run = self.run.insert(
            run.fixing_again(self.reach == Reach::Run)
                .offering(self.slip_offer_margin),
        );
        let letters = keys.filter(|k| k.chars().all(|c| c.is_ascii_alphabetic()));
        // Keys that differ from the text and are plain letters are the word's second reading.
        let raw = letters.filter(|k| *k != word && has_any_vietnamese_rune(word));
        // A word neither reading of which is known was mistyped, or is new.
        let slipped = run.may_fix(word) && raw.is_none_or(|keys| run.may_fix(keys));
        // No key slipped in a macro's text: a word of it nothing knows is a name or foreign.
        let macro_unknown = near.is_none() && slipped;
        // After other words the table can tell which reading is meant.
        let not_as_keys = std::mem::take(&mut self.next_not_as_keys)
            && run.is_empty()
            && run.context().is_empty();
        let raw = raw.filter(|_| !not_as_keys);
        let typed_plain = near.is_some() && !as_typed && !mark_key_apart && could_be_meant(word);
        // As for a word nothing knows, leaving one alone says something only while typos are fixed.
        let learned_only = self.run_margin.is_some() && run.learned_only(word);
        if typed_plain
            && self.counts_plain
            && (run.may_fix(word) || learned_only || rare && self.run_margin.is_some())
        {
            self.plain.push(run.len());
        }
        // A word with marks, or keys with a mark key the engine took back, may have lost a mark
        // key; one typed with none is Đoán dấu's to mark. Only a later word can change it, so the
        // search is skipped where none may.
        let marks_near = (marks.flatten())
            .filter(|_| {
                !as_typed
                    && on_keys.is_none()
                    && !slipped
                    && self.reach == Reach::Run
                    && self.fix_margin.is_some()
                    && self.adds_marks
            })
            .zip(letters.filter(|k| !k.is_empty()))
            .filter(|(_, keys)| without_diacritics(word) != word || carries_mark_key(keys))
            .map(|(marks, keys)| marks(keys, word));
        // A word the table knows that a near touch may have typed in place of another.
        let slip_near = std::mem::take(&mut self.slip_near);
        let slip_margin = (self.slip_margin)
            .filter(|_| keys.is_some() && near.is_some() && !slip_near.is_empty())
            .filter(|_| self.fix_margin.is_some() && !slipped && !mark_key_apart)
            .filter(|_| !run.learned_only(word));
        // The table also holds typos of the texts it was made from. One whose keys start no
        // Vietnamese word is fixed as a word it does not know.
        let unspelled = std::mem::take(&mut self.unspelled)
            && self.fix_margin.is_some()
            && self.run_margin.is_some()
            && !slipped
            && !mark_key_apart
            && !run.learned_only(word)
            && lock(&self.dictionary).snapshot().learned_count(word) < timsen::MIN_LEARNED_COUNT;
        let unreached = std::mem::take(&mut self.unreached_near);
        let without_stray_key = self.without_stray_key.take();
        let chat_slip = (self.chat_slip.take())
            .filter(|_| keys.is_some() && near.is_some() && on_keys.is_none())
            .filter(|_| self.slip_margin.is_some() || self.choosing)
            .filter(|_| !(as_typed || leave || kept || self.changes_nothing))
            // Capitals past the first letter make a name or an abbreviation.
            .filter(|_| self.fix_margin.is_some() && !word.chars().skip(1).any(char::is_uppercase));
        let chat_fits = chat_slip.is_some_and(|slip| {
            let before: Vec<&String> = run.context().iter().chain(run.shown()).collect();
            let least = match before.len() {
                0 | 1 => CHAT_SLIP_START_MARGIN,
                _ => CHAT_SLIP_MARGIN,
            };
            chat_word_margin(&self.dictionary, &before, word, slip.word, None)
                .is_some_and(|margin| margin >= least)
        });
        // The run's last word is out of the next word's reach, which may have to put it back.
        let chat_fix = chat_slip.filter(|slip| {
            slip.touched
                && chat_fits
                && self.slip_margin.is_some()
                && run.len() + 1 < timsen::MAX_RUN
        });
        let (before, fixed) = (run.len().checked_sub(1), run.last_fix());
        let mut near_marks = false;
        let mut fixed_plain = false;
        let mut unsure = None;
        let mut stray_key_dropped = false;
        match (raw, letters.filter(|k| !k.is_empty()).zip(near)) {
            _ if chat_fix.is_some() => {
                let nearby = chat_fix.map(|slip| plain_nearby(slip.word));
                run.push_misspelled(word, raw, nearby.as_slice(), f64::NEG_INFINITY);
            }
            // The words after a word left as typed read it as typed; it still counts as typed plain.
            _ if as_typed
                || leave
                || meant_plain
                || kept
                || macro_unknown
                || self.changes_nothing =>
            {
                run.push_as_typed(word)
            }
            _ if on_keys.is_some() => run.push_either_keys(on_keys.unwrap_or(word), word),
            _ if marks_near.is_some() => {
                let words = marks_near.unwrap_or_default();
                let nearby: Vec<Nearby> = (words.iter())
                    .map(|w| Nearby {
                        word: &w.word,
                        cost: w.slip.cost,
                        keep_bonus: 0.0,
                        later_bonus: 0.0,
                    })
                    .collect();
                run.push_marks(word, raw, &nearby);
            }
            (_, Some((keys, near))) if slipped => {
                let words = near(keys);
                let mut offered = words.clone();
                add_unreached(&mut offered, unreached);
                // With choosing on, the only word a slip may be is made: there is nothing to
                // choose. One past the touch's reach is still only offered: the touch says no.
                // A word the spelling list holds (gòi, written so in chats) was meant.
                let listed = self.spelling.contains(&word.to_lowercase());
                let only = (self.choosing && !listed)
                    .then(|| {
                        let before: Vec<&String> =
                            run.context().iter().chain(run.shown()).collect();
                        let choosing = Choosing {
                            dictionary: &self.dictionary,
                            margin: self.run_margin,
                            wide: self.wide,
                            style: self.style,
                        };
                        choosing.choices(&before, word, &offered)
                    })
                    .and_then(|choices| match <[String; 1]>::try_from(choices) {
                        Ok([only]) => Some(only),
                        Err(_) => None,
                    })
                    .filter(|only| {
                        let spelled = stored_spelling(only);
                        words.iter().any(|w| stored_spelling(&w.word) == spelled)
                    });
                let sure = |word| Nearby {
                    word,
                    cost: 0.0,
                    keep_bonus: ONLY_CHOICE_BONUS,
                    later_bonus: ONLY_CHOICE_BONUS,
                };
                // Popping the word would lose what its end offers for the word before.
                let unpushed = without_stray_key.is_some().then(|| run.clone());
                match &only {
                    Some(only) => run.push_nearby(word, &[sure(only)]),
                    None => run.push_nearby(word, &weighed(&words, self.run_margin, self.wide)),
                }
                // A fix to a word whose marks the keys near the ones typed typed keeps them, even
                // where Đoán dấu adds none (`ueng` touched near r is ủng, its hỏi typed by r).
                near_marks = run.last_fix() == run.len().checked_sub(1)
                    && (run.change(false, Reach::LastWord, self.style))
                        .and_then(|change| change.new.last().map(|made| stored_spelling(made)))
                        .is_some_and(|made| {
                            words.iter().any(|w| {
                                without_diacritics(&w.word) != w.word
                                    && stored_spelling(&w.word) == made
                            })
                        });
                if self.choosing && run.last_fix() != run.len().checked_sub(1) {
                    unsure = Some((offered, run.len() - 1));
                }
                if let Some((meant, unpushed)) = without_stray_key.as_ref().zip(unpushed)
                    && run.last_fix() != run.len().checked_sub(1)
                {
                    *run = unpushed;
                    run.push_nearby(word, &[sure(meant)]);
                    stray_key_dropped = run.last_fix() == run.len().checked_sub(1);
                }
            }
            // A fix would change only the letters and leave mark keys such as VNI digits after them.
            _ if slipped && mark_key_apart => run.push_as_typed(word),
            (_, Some((keys, near))) if unspelled => {
                let words = near(keys);
                let nearby = weighed(&words, self.run_margin, self.wide);
                let mut tried = run.clone();
                tried.push_nearby(UNKNOWN_WORD, &nearby);
                // With no vowel it may well be an abbreviation the lists lack (`gg`, `kts`).
                let fix = (has_any_vietnamese_vowel(word)
                    && tried.last_fix() == tried.len().checked_sub(1))
                .then(|| tried.change(false, Reach::LastWord, self.style))
                .flatten()
                .and_then(|change| change.new.last().cloned())
                // With no marks to add, the keys near the ones typed must have typed the fix's.
                .filter(|fix| {
                    let spelled = stored_spelling(&fix.to_lowercase());
                    self.adds_marks || words.iter().any(|w| stored_spelling(&w.word) == spelled)
                });
                match &fix {
                    Some(fix) => {
                        run.push_misspelled(word, raw, &[plain_nearby(fix)], f64::NEG_INFINITY)
                    }
                    // Weighed again for an offer once the next word ends.
                    None => run.push_misspelled(word, raw, &nearby, f64::INFINITY),
                };
                near_marks = run.last_fix() == run.len().checked_sub(1);
                fixed_plain = near_marks
                    && !self.adds_marks
                    && fix.is_some_and(|fix| without_diacritics(&fix) == fix);
                if self.choosing && !near_marks {
                    let mut offered = words;
                    add_unreached(&mut offered, unreached);
                    unsure = Some((offered, run.len() - 1));
                }
            }
            _ if slip_margin.is_some() => {
                let nearby: Vec<Nearby> = (slip_near.iter())
                    .map(|w| Nearby {
                        word: &w.word,
                        cost: w.slip.cost,
                        keep_bonus: 0.0,
                        later_bonus: 0.0,
                    })
                    .collect();
                let margin = slip_margin.unwrap_or_default();
                let fix = run.push_slip(word, raw, &nearby, margin);
                if fix.is_some_and(|f| f.margin >= 0.0 && f.margin < margin) {
                    self.slip_close.push(self.typed.len());
                }
                // The keys near the ones typed typed the fix's marks, so it keeps them even where
                // Đoán dấu adds none.
                near_marks = run.last_fix() == run.len().checked_sub(1);
            }
            (Some(keys), _) => run.push_either(word, keys),
            _ => run.push(word),
        }
        self.later_fix = before.is_some() && run.last_fix() == before && fixed != before;
        let last = run.len() - 1;
        if let Some((words, at)) = unsure {
            // Stamped with the forget count the run was built at: a forget since leaves them stale.
            self.choices_forgets = self.run_forgets;
            self.choices = self.choices_for(word, &words);
            if stray_key_dropped {
                self.choices
                    .retain(|w| Some(w) != without_stray_key.as_ref());
            }
            self.choice_at = at;
        }
        if let Some(slip) = chat_slip.filter(|_| chat_fix.is_none()) {
            let offered = self.choosing && (chat_fits || slip.touched);
            if offered {
                self.choices_forgets = self.run_forgets;
                self.choices = vec![in_case_of(word, slip.word)];
                self.choice_at = last;
            }
            // The user may yet say what was meant, after a full stop has learned the run.
            if offered || slip.touched {
                self.slip_close.push(self.typed.len());
            }
        }
        let now = (self.learning.epoch(), self.learning.forgets());
        if self.word_since.is_some_and(|since| since != now) {
            self.begun_before.push(self.typed.len());
        }
        self.began.push(self.word_since.unwrap_or(now));
        self.reopened_since = None;
        // The slipped key may be a mark key itself (frong), which says nothing of the fix's marks.
        let marked = !fixed_plain
            && (near_marks
                || without_diacritics(word) != word
                || keys.is_some_and(|k| keys_type_marks(k, &self.rule_keys, &self.tone_keys)));
        if marked {
            self.typed_marks.push(self.typed.len());
            let typed = keys.filter(|_| !near_marks && without_diacritics(word) == word);
            let typed = typed.map(|k| mark_keys_of(k, &self.rule_keys, &self.tone_keys));
            if let Some(typed) = typed
                && typed.iter().all(|c| self.tone_keys.contains(c))
            {
                let tones: Vec<u8> = (self.key_tones.iter())
                    .filter(|(key, _)| typed.contains(key))
                    .map(|&(_, tone)| tone)
                    .collect();
                // A key that only takes tones off (z) tells nothing of the fix's.
                if !tones.is_empty() {
                    self.unmade_tones.push((self.typed.len(), tones));
                }
            }
        }
        // A fix the keys near the ones typed made brings its tone from those keys.
        if let Some(composed) = self.next_toneless.take()
            && !near_marks
        {
            self.toneless.push((self.typed.len(), composed));
        }
        if leave {
            self.left_typed.push(self.typed.len());
        }
        // The level of the run the word joins, as a digit before it may have ended the last one.
        let fixes = self.run_margin.is_some() && !self.changes_nothing;
        let maybe_slip = fixes && self.unweighed_misspelt.iter().any(|w| w == word);
        if self.unsure_next > 0 || maybe_slip {
            self.unsure_next = self.unsure_next.saturating_sub(1);
            self.slip_close.push(self.typed.len());
        }
        self.typed.push(word.to_string());
        self.words += 1;
        self.counted_last = None;
        if let Some(at) = before {
            self.undo_chat_fix(at, word);
        }
    }

    /// Pushes `keys` in place of the misspelling `word` they typed. The table knows many such
    /// words, and a word it knows is never fixed as a typo: `ninhf` before yên is bình.
    fn push_misspelt(
        &mut self,
        word: &str,
        keys: &str,
        near: Option<(WordsNear, Option<MarksNear>)>,
    ) {
        self.push(keys, Some(keys), false, None, near);
        let (Some(run), Some(typed)) = (self.run.as_mut(), self.typed.last_mut()) else {
            return;
        };
        let at = run.len() - 1;
        *typed = word.to_string();
        let shown = Change {
            first: at,
            old: vec![keys.to_string()],
            new: vec![word.to_string()],
        };
        if run.apply(&shown) {
            self.misspelt.push((self.typed.len() - 1, keys.to_string()));
        } else {
            run.pop();
            run.push_as_typed(word);
        }
    }

    /// Puts word `at` of the run back as typed when it was fixed to a chat word and the word typed
    /// after it, `next`, goes with it as typed (`om sòm`). A word the user chose stays.
    fn undo_chat_fix(&mut self, at: usize, next: &str) {
        let Some(run) = self.run.as_mut().filter(|_| !self.changes_nothing) else {
            return;
        };
        let typed = self.typed[at].clone();
        let shown = run.shown()[at].clone();
        let Some(meant) = chat_word_slipped(&typed).filter(|m| *m == shown.to_lowercase()) else {
            return;
        };
        let before: Vec<&String> = (run.context().iter()).chain(&run.shown()[..at]).collect();
        let margin = chat_word_margin(&self.dictionary, &before, &typed, meant, Some(next));
        if margin.is_none_or(|margin| margin >= CHAT_SLIP_UNDO_MARGIN)
            || run.keep(at, &typed).is_none()
        {
            return;
        }
        // Queued here, as a field where only the last word changes gets no other change to it.
        let change = Change {
            first: at,
            old: vec![shown],
            new: vec![typed],
        };
        if run.apply(&change) {
            self.queue(change, self.words - 1);
            // The field may refuse the change, and what is learned now would stay.
            self.slip_close.push(at);
        }
    }

    /// Whether `word`, typed without marks, is a word as it is and the run already has one typed
    /// with marks: someone who types marks left this one plain on purpose (thay after tôi). The
    /// marks of a macro, chat abbreviation or picked word were not typed.
    fn keeps_plain(&self, word: &str) -> bool {
        self.leaves_plain(word) || self.plain_meant && self.is_plain_word(word)
    }

    fn leaves_plain(&self, word: &str) -> bool {
        let typed_marks = |(k, w): (usize, &String)| {
            without_diacritics(w) != *w
                && !self.from_macro.contains(&k)
                && !self.picked.contains(&k)
        };
        self.is_plain_word(word) && self.typed.iter().enumerate().any(typed_marks)
    }

    /// Whether the field shows a space after the last word.
    fn space_after_last(&self) -> bool {
        (self.field.last()).is_some_and(|(_, after)| after.contains(' '))
    }

    fn is_only_english(&self, word: &str) -> bool {
        let word = word.to_lowercase();
        self.english.contains(&word) && !self.spelling.contains(&word)
    }

    /// Whether `word` has no marks and is a word as it is.
    fn is_plain_word(&self, word: &str) -> bool {
        without_diacritics(word) == word && self.spelling.contains(&word.to_lowercase())
    }

    /// Learns the words of the run not learned yet that were typed with marks, committed again as
    /// typed after an undo, or typed without marks often enough to be meant, and are still shown
    /// so; a guessed word, or one whose raw reading replaced it, is not known to be right. Nothing
    /// when learning is off, or was off at any time since the run started. The last word counts as
    /// left alone only when the user `typed_on`: a run that just stopped may lose it to Backspace.
    fn learn(&mut self, typed_on: bool) {
        // Only typing on shows the user is done with the runs before; a reset may be a selection.
        if typed_on && self.run.as_ref().is_some_and(|r| !r.is_empty()) {
            self.learn_left_guesses();
        }
        let shown = self.run.as_ref().map_or(&[][..], Run::shown);
        let left = shown.len().saturating_sub(usize::from(!typed_on));
        // Backspace may take back every word of the last pick.
        let left_picks = if typed_on {
            left
        } else {
            left.min(shown.len().saturating_sub(self.last_pick))
        };
        // Words an undo left before the last were typed on, whatever ends the run now.
        self.guess_end = self.guess_end.min(shown.len()).max(left);
        let allowed = self.learning.allows(self.run_epoch);
        let counted: Vec<usize> = (self.plain.iter().copied())
            .filter(|&k| allowed && k >= self.learned && k < left && self.typed[k] == shown[k])
            .filter(|k| !self.begun_before.contains(k))
            .collect();
        // A word only learning knows was meant before, so it counts each time, as a marked one does.
        let learned_rare: Vec<&str> = (counted.iter())
            .map(|&k| self.typed[k].as_str())
            .filter(|w| self.learned_rare(w))
            .collect();
        let learned_only = |w: &str| {
            self.run.as_ref().is_some_and(|r| r.learned_only(w)) || learned_rare.contains(&w)
        };
        // Only a sighting kept in memory is taken back by a Backspace.
        let last = counted.last().filter(|&&k| k + 1 == shown.len());
        let reopenable = (last.map(|&k| self.typed[k].clone())).filter(|w| !learned_only(w));
        self.counted_last = reopenable.map(|w| (w, self.learning.forgets()));
        let meant: Vec<usize> = (counted.into_iter())
            .filter(|&k| learned_only(&self.typed[k]) || self.learning.means(&self.typed[k]))
            .collect();
        let run: Vec<Option<&str>> = (self.typed.iter().zip(shown).enumerate())
            .map(|(k, (w, s))| {
                let known = without_diacritics(w) != *w
                    || self.plain_meant && self.is_plain_word(w)
                    || self.undone.contains(&k)
                    || self.picked.contains(&k);
                // Backspace may still take back a pick the run stopped on, and a dropped edit may
                // have kept one from the field.
                let pick_unsure = self.picked.contains(&k) && (k >= left_picks || self.unshown);
                let right = (known || meant.contains(&k))
                    && !self.slip_close.contains(&k)
                    && !self.from_macro.contains(&k)
                    && !self.begun_before.contains(&k);
                // Left as it is, a misspelling may be a slip no word around it told.
                let unsure = !self.undone.contains(&k)
                    && self.misspelt.iter().any(|(misspelt, _)| *misspelt == k);
                let right = right && !pick_unsure && !unsure;
                (k >= self.learned && right && w == s && !self.held.contains(&k))
                    .then_some(w.as_str())
            })
            .collect();
        if run.iter().any(Option::is_some) {
            // Checked under the lock a forget takes, so none comes between the check and the learning.
            let mut dictionary = lock(&self.dictionary);
            if self.learning.allows(self.run_epoch) {
                self.teach(&mut dictionary, &run);
            }
        }
        self.learned = shown.len();
    }

    /// Keeps the words of the run Đoán dấu only marked and the user left so, to be learned once
    /// the user next ends a run by typing. A guess left alone is likely right; one undone,
    /// reverted, taken back, erased or changed is not. The first word of a run started afresh
    /// shows no added marks, so it is never among them.
    fn set_aside_guesses(&mut self) {
        let (end, unshown) = (
            std::mem::take(&mut self.guess_end),
            std::mem::take(&mut self.unshown),
        );
        let changed = std::mem::take(&mut self.changed_guesses);
        let allowed = self.learning.allows(self.run_epoch);
        let Some(run) = self.run.as_ref().filter(|_| allowed && !unshown) else {
            return;
        };
        let words: Vec<Option<String>> = (run.shown().iter().enumerate())
            .map(|(k, shown)| {
                let typed = self.typed.get(k)?;
                let guessed = without_diacritics(typed) == *typed
                    && shown != typed
                    && without_diacritics(shown) == *typed;
                let left = k < end
                    && !(changed.contains(&k)
                        || self.undone.contains(&k)
                        || self.from_macro.contains(&k)
                        || self.begun_before.contains(&k));
                (guessed && left).then(|| shown.clone())
            })
            .collect();
        if words.iter().any(Option::is_some) {
            self.left_guesses.push(LeftGuesses {
                words,
                epoch: self.run_epoch,
                forgets: self.run_forgets,
            });
        }
        if self.left_guesses.len() > MAX_LEFT_RUNS {
            // Waited through many runs since; long enough to have been put right.
            let oldest = self.left_guesses.remove(0);
            self.learn_guesses(vec![oldest]);
        }
    }

    /// Learns the guesses set aside.
    fn learn_left_guesses(&mut self) {
        let left = std::mem::take(&mut self.left_guesses);
        self.learn_guesses(left);
    }

    /// Learns `left`, but the runs learning was off or forgot in since they started.
    fn learn_guesses(&self, left: Vec<LeftGuesses>) {
        let allowed =
            |l: &LeftGuesses| self.learning.allows(l.epoch) && self.learning.forgets() == l.forgets;
        if !left.iter().any(allowed) {
            return;
        }
        let mut dictionary = lock(&self.dictionary);
        for l in left.iter().filter(|l| allowed(l)) {
            let words: Vec<Option<&str>> = l.words.iter().map(Option::as_deref).collect();
            self.teach(&mut dictionary, &words);
        }
    }

    fn end_run(&mut self, typed_on: bool) {
        if self.over {
            return;
        }
        self.learn(typed_on);
        self.over = self.run.is_some();
    }

    fn forget_run(&mut self) {
        self.pulled.clear();
        self.reverted = None;
        self.run = None;
        self.over = false;
        self.typed.clear();
        self.typed_marks.clear();
        self.unmade_tones.clear();
        self.toneless.clear();
        self.misspelt.clear();
        self.left_typed.clear();
        self.own_ends = 0;
        self.undone.clear();
        self.held.clear();
        self.from_macro.clear();
        self.begun_before.clear();
        self.began.clear();
        self.picked.clear();
        self.slip_close.clear();
        self.plain.clear();
        self.learned = 0;
        self.guess_end = 0;
        self.changed_guesses.clear();
        self.unshown = false;
        self.reopened = None;
        self.tail = None;
        self.later_fix = false;
    }

    /// `shown`, the run's words, as the box reads them. With adding marks off the field keeps
    /// words typed plain, so the box reads its last few with the marks the table gives them. A
    /// run's lone first word stays plain, as Đoán dấu leaves it.
    fn read_with_marks(&self, shown: &[String], style: ToneStyle) -> Vec<String> {
        let mut read = shown.to_vec();
        let from = read.len().saturating_sub(READ_BACK);
        let any_plain = read[from..].iter().any(|w| without_diacritics(w) == *w);
        if self.marks_words() || !any_plain || read.len() < 2 {
            return read;
        }
        let words: Vec<&str> = shown[from..].iter().map(String::as_str).collect();
        let personal = lock(&self.dictionary).snapshot();
        let restored = personal.restore(&words, style);
        for (k, new) in (from..).zip(restored) {
            let word = &read[k];
            let plain = without_diacritics(word) == *word;
            let marks_only = without_diacritics(&new).to_lowercase() == word.to_lowercase();
            if plain && marks_only && !self.read_as_shown(k, word) {
                read[k] = new;
            }
        }
        read
    }

    /// Whether the box reads the run's word at `k` as shown: it was picked, put back as typed
    /// often enough to stay so, or left plain after a word the user typed with marks.
    fn read_as_shown(&self, k: usize, word: &str) -> bool {
        let typed_marks = |(i, w): (usize, &String)| {
            without_diacritics(w) != *w
                && !self.from_macro.contains(&i)
                && !self.picked.contains(&i)
        };
        let marked_before = self.typed.iter().enumerate().take(k).any(typed_marks);
        self.kept_by_user(k, word)
            || self.is_plain_word(word) && (marked_before || self.plain_meant)
    }

    /// Whether the user picked the run's word at `k`, or put it back as typed often enough.
    fn kept_by_user(&self, k: usize, word: &str) -> bool {
        self.picked.contains(&k) || self.learning.keeps_as_typed(word)
    }

    /// The words the run shows before the one being typed, if they still count.
    fn shown_before(&self) -> &[String] {
        // Words the user asked to forget must not steer the next one before the run is dropped.
        let current = |_: &&Run| !self.over && self.run_forgets == self.learning.forgets();
        self.run
            .as_ref()
            .filter(current)
            .map_or(&[][..], Run::shown)
    }

    /// A word typed partly before a forget or a change to learning is not learned.
    pub fn word_starts(&mut self) {
        self.word_since = Some((self.learning.epoch(), self.learning.forgets()));
    }

    /// Backspace showed the letters of the word being typed again: it keeps the start it has.
    pub fn word_shown_again(&mut self) {
        if self.word_since.is_none() {
            self.word_starts();
        }
    }

    /// The engine rebuilt the word taken back: it keeps the start it began with, even when it ends
    /// in a digit and so began no word on its rebuild.
    pub fn reopen_settled(&mut self) {
        if let Some(since) = self.reopened_since.take() {
            self.word_since = Some(since);
        }
    }

    /// When word `k` of the run began; one begun before a forget never matches a later stamp.
    fn began_of(&self, k: usize) -> (u64, u64) {
        if self.begun_before.contains(&k) {
            BEFORE_ANY
        } else {
            self.began.get(k).copied().unwrap_or(BEFORE_ANY)
        }
    }

    /// Drops the last word's start, as its word leaves the run.
    fn pop_began(&mut self) -> (u64, u64) {
        let k = self.typed.len();
        let since = self.began_of(k);
        if self.begun_before.last() == Some(&k) {
            self.begun_before.pop();
        }
        self.began.truncate(k);
        since
    }

    fn drop_forgotten_run(&mut self) {
        if self.run.is_some() && self.run_forgets != self.learning.forgets() {
            self.drop_run();
        }
    }

    /// A field that turned private: the run ends, and nothing it held is learned.
    pub fn drop_run(&mut self) {
        self.left_guesses.clear();
        self.forget_run();
        self.changes.clear();
        self.words = 0;
        self.field.clear();
        self.field_start = 0;
    }

    /// The changes made since the last call, oldest first, for the front end to apply.
    #[cfg(test)]
    pub fn pull_changes(&mut self) -> Vec<FieldChange> {
        (self.pull().0.into_iter())
            .map(|(change, after)| FieldChange { change, after })
            .collect()
    }

    /// `pull_changes` as one replacement: the text the field shows from the first word changed to
    /// the end of the last commit, and the text to show there instead.
    pub fn pull_field_change(&mut self) -> Option<Replacement> {
        self.pull().1
    }

    fn queue(&mut self, change: Change, end: usize) {
        self.drop_changes_before_forget();
        self.changes.push((change, end));
    }

    /// A guess made before a forget may carry a word the user asked to forget.
    fn drop_changes_before_forget(&mut self) {
        let forgets = self.learning.forgets();
        if self.changes_forgets != forgets {
            self.changes.clear();
            self.changes_forgets = forgets;
        }
    }

    fn pull(&mut self) -> (Vec<(Change, usize)>, Option<Replacement>) {
        let words = self.words;
        self.drop_changes_before_forget();
        let changes = std::mem::take(&mut self.changes);
        let first = (changes.iter())
            .map(|(change, end)| end.saturating_sub(change.old.len()))
            .min();
        let from = first.and_then(|first| first.checked_sub(self.field_start));
        let old = from.map(|from| self.field_text(from));
        if from.is_none() && first.is_some()
            || !changes.iter().all(|(change, end)| self.show(change, *end))
        {
            // Never expected: the field would no longer hold what the run shows.
            self.reset();
            return (Vec::new(), None);
        }
        let replacement = old.zip(from.map(|from| self.field_text(from)));
        self.pulled.clone_from(&changes);
        let keep = self.run.as_ref().map_or(0, Run::len);
        let gone = self.field.len().saturating_sub(keep);
        self.field.drain(..gone);
        self.field_start += gone;
        let changes = (changes.into_iter())
            .map(|(change, end)| (change, words - end))
            .collect();
        (changes, replacement)
    }

    /// The front end could not show the changes it last pulled: the field and the run show the
    /// words they replaced again, so the next change starts from what the field holds.
    pub fn unshow_pulled(&mut self) {
        for (change, end) in std::mem::take(&mut self.pulled).into_iter().rev() {
            let back = Change {
                first: change.first,
                old: change.new,
                new: change.old,
            };
            let run_back = self.run.as_mut().is_some_and(|run| run.apply(&back));
            if !run_back || !self.show(&back, end) {
                // Never expected; with no record of the field, no change can be placed.
                self.drop_run();
                return;
            }
        }
    }

    /// What the field puts after the last word committed that `field` does not hold, such as a
    /// `…` the engine forwards.
    fn forwarded(&self) -> &str {
        let after = self.field.last().map_or("", |(_, after)| after.as_str());
        (self.tail.as_deref())
            .and_then(|tail| tail.strip_prefix(after))
            .unwrap_or("")
    }

    fn field_text(&self, from: usize) -> String {
        (self.field.iter().skip(from))
            .flat_map(|(word, after)| [word.as_str(), after.as_str()])
            .collect()
    }

    /// Records in `field` a change ending at word `end`: false when the field does not hold its
    /// old words there.
    fn show(&mut self, change: &Change, end: usize) -> bool {
        let Some(first) = (end.checked_sub(change.old.len()))
            .and_then(|first| first.checked_sub(self.field_start))
        else {
            return false;
        };
        let Some(shown) = self.field.get_mut(first..first + change.old.len()) else {
            return false;
        };
        if !shown.iter().map(|(w, _)| w).eq(&change.old) || change.new.len() != change.old.len() {
            return false;
        }
        for ((word, _), new) in shown.iter_mut().zip(&change.new) {
            *word = new.clone();
        }
        true
    }

    #[cfg(test)]
    pub fn run_len(&self) -> usize {
        self.run.as_ref().filter(|_| !self.over).map_or(0, Run::len)
    }
}

#[cfg(test)]
mod dry_tests {
    use super::*;
    use crate::dry::Dry;
    use std::collections::BTreeMap;

    /// The counts and corrections a try could change, in a fixed order.
    fn counts(l: &Learning) -> String {
        let sorted = |m: &HashMap<String, u8>| m.clone().into_iter().collect::<BTreeMap<_, _>>();
        let now = l.lists_now();
        let over: BTreeMap<_, _> = now.typed_over.into_iter().collect();
        let fixes: BTreeMap<_, _> = now.corrections.into_iter().collect();
        let (alone, back) = (sorted(&l.left_alone()), sorted(&now.put_back));
        format!("{alone:?} {back:?} {over:?} {fixes:?}")
    }

    #[test]
    fn a_forgotten_word_is_counted_from_the_start() {
        let l = Learning::new(true);
        for _ in 1..MEANT_AFTER {
            assert!(!l.means("khum"));
        }
        l.drop_kept(|word| word == "khum");
        assert!(!l.means("khum"));
    }

    #[test]
    fn a_try_counts_nothing_but_answers_as_counting_would() {
        let l = Learning::new(true);
        l.set_kept_after(2);
        l.means("xoong");
        l.kept("di");
        l.count_typed_over("tset", "test");
        l.count_typed_over("teh", "the");
        l.count_typed_over("teh", "the");
        let before = counts(&l);
        {
            let _dry = Dry::enter();
            assert!(l.means("xoong"), "the second time is meant");
            assert!(l.kept("di"), "the second put back keeps it");
            l.uncount("xoong");
            l.count_typed_over("tset", "test");
            l.uncount_typed_over("tset");
            l.drop_correction("teh");
        }
        assert_eq!(counts(&l), before);
        assert!(l.means("xoong"));
    }
}
