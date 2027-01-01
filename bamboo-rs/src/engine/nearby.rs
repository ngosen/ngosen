// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! The key strings one slip of the fingers away from the keys of a word, for Đoán dấu to ask
//! which words those would have typed.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use bamboo_core::{Engine, Mode, OutputOptions};
use timsen::{Nearby, Table};

use super::{BambooEngine, Learning, offered};
use crate::spelling::VietnameseSpelling;
use crate::text::{has_any_vietnamese_vowel, without_diacritics};

/// Each row of letter keys with how far it is shifted to the right of the top row, in key widths.
const ROWS: [(&str, f32); 3] = [("qwertyuiop", 0.0), ("asdfghjkl", 0.25), ("zxcvbnm", 0.75)];

/// The cost, in timsen's units, of a slip made easily: a neighbouring key, two keys in the wrong
/// order or one key two places off, a key hit twice or once for twice, an extra key beside the
/// one meant.
const EASY: f64 = 1.0;
/// The fewest keys a word erased and typed over must have for two slips to count as a typo.
const TWO_SLIPS_KEYS: usize = 4;

/// An extra key that is neither a repeat nor beside the key before or after it.
const STRAY: f64 = 4.0;

/// How far a word that keys typed in the wrong order would have made beats keeping the word
/// typed, in timsen's units: a swap seldom makes another word.
const SWAP_BONUS: f64 = 8.0;

/// How far a word that the keys without an extra key beside its neighbour would have made beats
/// keeping the word typed, once the next word ends: the next word has to agree, since such a key
/// often makes another word.
pub(crate) const BESIDE_BONUS: f64 = 8.0;

/// The highest fixing margin the extra key beside its neighbour earns its bonus at: the cautious
/// margin fixes only what is sure on its own, and a bolder one must fix at least what this one does.
pub(crate) const BESIDE_BONUS_MARGIN: f64 = 3.0;

/// How far a word with one key swapped for a key its touch may have meant beats keeping the word
/// typed, in timsen's units: keys a phone takes from touches are far more often slips than words
/// meant as typed. How likely that key was is in the slip's cost.
const TOUCH_BONUS: f64 = 8.0;

/// How much further a touched slip beats keeping keys that start no Vietnamese syllable and spell
/// no listed word (`rheem`): those are seldom meant when a touch says the finger was near a word.
const NO_ONSET_BONUS: f64 = 4.0;

/// The odds below which a touch is no evidence for a key: the bonus no longer covers the cost
/// they add, which timsen counts twice.
const MIN_TOUCH_ODDS: f64 = 0.02;

/// The least odds of a touch, against the key it took, for a known word to be fixed to the word
/// that key would have typed. Most touches outside the key chooser's core reach a neighbour at
/// odds of 0.75 or more, so a lower bound fixes right words typed with an ordinary touch near an
/// edge. On the Android tap bench 0.8 rescued about a quarter more real-word slips than 0.932 for
/// one or two more broken words in 200,000; 0.65 rescued about seven per broken word.
const SLIP_TOUCH_ODDS: f64 = 0.8;

/// Words that one key beside the one meant types in place of a chat word no Vietnamese list holds,
/// each with that chat word.
const CHAT_SLIPS: &[(&str, &str)] = &[("om", "ok")];

/// The chat word that `word` is typed for when one key slips.
pub(crate) fn chat_word_slipped(word: &str) -> Option<&'static str> {
    let word = word.to_lowercase();
    (CHAT_SLIPS.iter()).find_map(|&(typed, meant)| (typed == word).then_some(meant))
}

/// A chat word the keys of a word may have slipped from.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ChatSlip {
    pub word: &'static str,
    /// Whether the touch was near enough the key meant to fix the word unasked.
    pub touched: bool,
}

/// How far the word a slip gives must beat keeping the keys typed on a command line, in timsen's
/// units: the cautious fixing margin.
const SHELL_FIX_MARGIN: f64 = 4.0;

/// The cheapest slip that leads to a key string or a word, and whether keys typed in the
/// wrong order, or an extra key beside its neighbour that is not a mark key, is such a slip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slip {
    pub cost: f64,
    pub swapped: bool,
    pub beside: bool,
    /// A key swapped for one its touch may have meant.
    pub touched: bool,
    /// A touched slip of keys that start no Vietnamese syllable and spell no listed word.
    pub no_onset: bool,
    /// The bonus a dearer touch to the same word still earns once its extra cost is paid.
    pub carried: f64,
    /// A tone key typed where no syllable goes on, swapped for its neighbour: the key that broke
    /// the word is the likeliest slip.
    pub mends: bool,
}

impl Slip {
    /// Keys typed in the wrong order: two neighbours swapped, or one key two places off.
    fn swapped() -> Slip {
        Slip {
            cost: EASY,
            swapped: true,
            beside: false,
            touched: false,
            no_onset: false,
            carried: 0.0,
            mends: false,
        }
    }

    /// Keys swapped for their neighbours, costing `cost` in all.
    fn changed(cost: f64) -> Slip {
        Slip {
            cost,
            ..Slip::easy()
        }
    }

    fn easy() -> Slip {
        Slip {
            cost: EASY,
            swapped: false,
            beside: false,
            touched: false,
            no_onset: false,
            carried: 0.0,
            mends: false,
        }
    }

    /// A key swapped for one its touch may have meant, `odds` as likely as the key taken. The less
    /// likely, the dearer: a touch far from a key gives no word near a strong rival.
    fn touched(odds: f64) -> Slip {
        Slip {
            cost: EASY - odds.ln(),
            touched: odds >= MIN_TOUCH_ODDS,
            ..Slip::easy()
        }
    }

    /// How far the slip itself makes its word beat keeping the keys typed, in timsen's units.
    pub(crate) fn bonus(&self) -> f64 {
        let swap = if self.swapped { SWAP_BONUS } else { 0.0 };
        let touch = match (self.touched, self.no_onset) {
            (true, true) => TOUCH_BONUS + NO_ONSET_BONUS,
            (true, false) => TOUCH_BONUS,
            (false, _) => 0.0,
        };
        swap.max(touch).max(self.carried)
    }

    /// The slip to keep for a word two slips lead to. A touch costs less than its bonus, so it
    /// beats a slip with none; a key beside its neighbour has one only at a bold margin.
    fn cheaper(self, other: Slip) -> Slip {
        // Two spellings of one word (luoon, lwoon) keep the repair either of them makes.
        Slip {
            mends: self.mends || other.mends,
            ..self.cheaper_slip(other)
        }
    }

    fn cheaper_slip(self, other: Slip) -> Slip {
        let plain = |s: &Slip| !(s.swapped || s.touched);
        if self.touched && plain(&other) {
            return self;
        }
        if other.touched && plain(&self) {
            return other;
        }
        // Rivals are weighed by cost alone, keeping the keys by cost and bonus, which timsen
        // counts twice: a touch dearer than a swap to the same word keeps the swap's cost.
        let with_touch = |cheap: Slip, dear: Slip| match cheap.swapped && dear.touched {
            true => Slip {
                carried: (dear.bonus() - 2.0 * (dear.cost - cheap.cost)).max(cheap.carried),
                ..cheap
            },
            false => cheap,
        };
        match self.cost.total_cmp(&other.cost) {
            std::cmp::Ordering::Less => with_touch(self, other),
            std::cmp::Ordering::Greater => with_touch(other, self),
            std::cmp::Ordering::Equal => Slip {
                cost: self.cost,
                swapped: self.swapped || other.swapped,
                beside: self.beside || other.beside,
                touched: self.touched || other.touched,
                no_onset: self.no_onset || other.no_onset,
                carried: self.carried.max(other.carried),
                mends: self.mends || other.mends,
            },
        }
    }
}

/// A word that keys one slip away from the ones typed would have made.
#[derive(Clone, Debug, PartialEq)]
pub struct WordNear {
    pub word: String,
    pub slip: Slip,
}

/// `words_near` for the keys of the word being committed, kept so the steps of one commit that
/// ask about the same keys type their slips once.
#[derive(Default)]
pub(crate) struct NearOnce {
    done: RefCell<Option<(String, Vec<WordNear>)>>,
    ahead: RefCell<Option<SlipsAhead>>,
}

impl NearOnce {
    /// Starting from the search `prepare_slips` got through before the commit.
    pub(crate) fn with_ahead(ahead: Option<SlipsAhead>) -> NearOnce {
        NearOnce {
            done: RefCell::default(),
            ahead: RefCell::new(ahead),
        }
    }
}

/// What the slip search reads besides the keys and their taps: a search begun under other
/// settings or lists is not the one the commit would make.
#[derive(Clone, PartialEq)]
struct SearchInputs {
    config: bamboo_core::Config,
    lists: [usize; 3],
    flags: [bool; 8],
}

/// `words_near` for the word being typed, run a few slips at a time before the key that ends it.
#[derive(Clone)]
pub(crate) struct SlipsAhead {
    keys: String,
    taps: Vec<Option<Vec<(u8, f64)>>>,
    inputs: SearchInputs,
    slips: std::vec::IntoIter<(String, Slip)>,
    alone: Box<BambooEngine>,
    words: BTreeMap<String, Slip>,
}

impl SlipsAhead {
    fn serves(&self, engine: &BambooEngine, keys: &str) -> bool {
        self.keys == keys && self.taps == engine.taps && self.inputs == engine.search_inputs()
    }

    fn step(&mut self) -> bool {
        let Some((keys, slip)) = self.slips.next() else {
            return false;
        };
        type_slip(&mut self.alone, &mut self.words, &keys, slip);
        true
    }

    fn finish(mut self) -> Vec<WordNear> {
        while self.step() {}
        words_near_of(self.words)
    }
}

/// The search ahead belongs to the engine that typed its keys: a clone trying keys starts without.
#[derive(Default)]
pub(crate) struct AheadSlot(Mutex<Option<SlipsAhead>>);

impl AheadSlot {
    pub(crate) fn take(&self) -> Option<SlipsAhead> {
        (self.0.lock().unwrap_or_else(PoisonError::into_inner)).take()
    }

    fn put(&self, ahead: SlipsAhead) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(ahead);
    }
}

impl Clone for AheadSlot {
    fn clone(&self) -> AheadSlot {
        AheadSlot::default()
    }
}

fn type_slip(alone: &mut BambooEngine, words: &mut BTreeMap<String, Slip>, keys: &str, slip: Slip) {
    #[cfg(test)]
    super::SLIPS_TYPED.with(|n| n.set(n.get() + 1));
    // Keys that took marks away (z, a tone key typed twice) ask for the word bare; read as a word
    // without marks it would stand for every spelling of it.
    // One of short keys has more letters than they are (`fai` for phai).
    let bare = |word: &String| {
        without_diacritics(word) == *word && *word != keys && word.len() <= keys.len()
    };
    if let Some(word) =
        (alone.word_typed(keys)).filter(|w| !bare(w) && !alone.is_only_misspelling(w))
    {
        let least = words.entry(word).or_insert(slip);
        *least = least.cheaper(slip);
    }
}

fn words_near_of(words: BTreeMap<String, Slip>) -> Vec<WordNear> {
    (words.into_iter())
        .map(|(word, slip)| WordNear { word, slip })
        .collect()
}

/// The keys that add a mark to the letters typed before them: a tone, or w for a horn or breve.
const MARK_KEYS: &[u8] = b"sfrxjw";

/// The fewest keys whose broken onset is taken as a slip: shorter ones are mostly commands and
/// abbreviations typed as meant (df, src).
const MEND_LEAST_KEYS: usize = 4;

/// The keys a syllable starts with before its vowel, typed in Telex.
const ONSETS: &[&str] = &[
    "b", "c", "ch", "d", "dd", "g", "gh", "h", "k", "kh", "l", "m", "n", "ng", "ngh", "nh", "p",
    "ph", "q", "qu", "r", "s", "t", "th", "tr", "v", "x", "kr",
];

/// Whether `keys[i]` is a tone key that breaks the syllable: typed after keys that start one,
/// before any vowel, where no onset goes on (the s of cswsn, the f of fipj).
fn breaks_onset(keys: &[u8], i: usize) -> bool {
    let onset = |k: &[u8]| k.is_empty() || ONSETS.iter().any(|o| o.as_bytes() == k);
    b"sfrxj".contains(&keys[i]) && onset(&keys[..i]) && !onset(&keys[..=i])
}

/// Every further key of a word is some ten more key strings to type through the engine, and no
/// syllable takes more keys than this, even with one too many.
const LONGEST: usize = 12;

fn place(key: u8) -> Option<(usize, f32)> {
    ROWS.iter().enumerate().find_map(|(row, (keys, shift))| {
        let i = keys.bytes().position(|k| k == key)?;
        Some((row, i as f32 + shift))
    })
}

fn near(a: u8, b: u8) -> bool {
    let (Some((row_a, x_a)), Some((row_b, x_b))) = (place(a), place(b)) else {
        return false;
    };
    a != b && row_a.abs_diff(row_b) <= 1 && (x_a - x_b).abs() <= 1.0
}

/// The slip of typing `here` between `prev` and `next` by mistake. A mark key is not counted as
/// beside its neighbour, as one is mostly typed for its mark.
fn extra_key(prev: Option<u8>, here: u8, next: Option<u8>) -> Slip {
    let repeat = prev == Some(here) || next == Some(here);
    let beside = [prev, next].iter().flatten().any(|&k| near(k, here));
    Slip {
        cost: if repeat || beside { EASY } else { STRAY },
        swapped: false,
        beside: beside && !repeat && !MARK_KEYS.contains(&here),
        touched: false,
        no_onset: false,
        carried: 0.0,
        mends: false,
    }
}

/// The key strings that `keys`, lowercase letters, are one slip away from, each with the cost of
/// the cheapest slip that leads there. A key hit for one far from it and a key left out are not
/// tried, unless the key left out is one of a doubled pair or, with `marks`, a mark key: any other
/// takes a string for every letter at every place.
pub(crate) fn one_slip_away(keys: &str, marks: bool) -> Vec<(String, Slip)> {
    let typed = keys.as_bytes();
    if typed.len() > LONGEST || !typed.iter().all(u8::is_ascii_lowercase) {
        return Vec::new();
    }
    let mut out: BTreeMap<Vec<u8>, Slip> = BTreeMap::new();
    let mut add = |keys: Vec<u8>, slip: Slip| {
        let least = out.entry(keys).or_insert(slip);
        *least = least.cheaper(slip);
    };
    for i in 0..typed.len() {
        let (before, after) = typed.split_at(i);
        let (here, rest) = (after[0], &after[1..]);
        let (prev, next) = (before.last().copied(), rest.first().copied());
        add([before, &[here], after].concat(), Slip::easy());
        // After a or o, the letter again and w each add a mark, and one is typed for the other.
        let marks = |key: u8| {
            prev.is_some_and(|p| {
                b"ao".contains(&p) && [here, key].contains(&p) && [here, key].contains(&b'w')
            })
        };
        let mends = typed.len() >= MEND_LEAST_KEYS && breaks_onset(typed, i);
        for key in (b'a'..=b'z').filter(|&k| k != here && (near(k, here) || marks(k))) {
            let slip = Slip {
                mends,
                ..Slip::easy()
            };
            add([before, &[key], rest].concat(), slip);
        }
        add([before, rest].concat(), extra_key(prev, here, next));
        if let Some(next) = next.filter(|&n| n != here) {
            add(
                [before, &[next, here], &rest[1..]].concat(),
                Slip::swapped(),
            );
        }
    }
    for keys in two_places_off(typed) {
        add(keys, Slip::swapped());
    }
    // A mark key left out may belong after the last key typed too.
    for i in (0..=typed.len()).filter(|_| marks) {
        let (before, after) = typed.split_at(i);
        for &key in MARK_KEYS {
            add([before, &[key], after].concat(), Slip::easy());
        }
    }
    out.remove(typed);
    (out.into_iter())
        .filter_map(|(keys, slip)| Some((String::from_utf8(keys).ok()?, slip)))
        .collect()
}

/// The key strings with one key of `keys` swapped for another its touch in `taps` may have meant.
fn touched_slips(keys: &str, taps: &[Option<Vec<(u8, f64)>>]) -> Vec<(String, Slip)> {
    let typed = keys.as_bytes();
    if typed.len() != taps.len() || typed.len() > LONGEST {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (i, near) in taps.iter().enumerate() {
        for &(key, odds) in near.iter().flatten().filter(|(k, _)| *k != typed[i]) {
            let keys = [&typed[..i], &[key], &typed[i + 1..]].concat();
            if let Ok(keys) = String::from_utf8(keys) {
                out.push((keys, Slip::touched(odds)));
            }
        }
    }
    out
}

/// The one place where `near` has another key than `typed`, when that is all that differs.
fn swapped_at(typed: &[u8], near: &[u8]) -> Option<usize> {
    if typed.len() != near.len() {
        return None;
    }
    let mut differ = (0..typed.len()).filter(|&i| typed[i] != near[i]);
    let at = differ.next()?;
    differ.next().is_none().then_some(at)
}

/// The key strings with two neighbouring keys put back in order, a key two places off put back,
/// or one key left out. A key typed twice keeps both: `less` is no slip.
fn swapped_or_stray(keys: &str) -> Vec<(String, Slip)> {
    let k = keys.as_bytes();
    let mut out = Vec::new();
    for i in 0..k.len() {
        let doubled = (i > 0 && k[i - 1] == k[i]) || k.get(i + 1) == Some(&k[i]);
        if !doubled && k.len() > 1 {
            out.push(([&k[..i], &k[i + 1..]].concat(), Slip::easy()));
        }
        if k.get(i + 1).is_some_and(|&next| next != k[i]) {
            let mut swapped = k.to_vec();
            swapped.swap(i, i + 1);
            out.push((swapped, Slip::swapped()));
        }
    }
    out.extend(two_places_off(k).map(|keys| (keys, Slip::swapped())));
    (out.into_iter())
        .filter_map(|(keys, slip)| Some((String::from_utf8(keys).ok()?, slip)))
        .collect()
}

/// The key strings with one key of `keys` moved two places, as a key typed ahead of the two keys
/// before it or after the two keys that follow it.
fn two_places_off(keys: &[u8]) -> impl Iterator<Item = Vec<u8>> + '_ {
    (0..keys.len()).flat_map(move |from| {
        [from.checked_sub(2), Some(from + 2)]
            .into_iter()
            .flatten()
            .filter(move |&to| to < keys.len() && keys[to] != keys[from])
            .map(move |to| {
                let mut moved = keys.to_vec();
                let key = moved.remove(from);
                moved.insert(to, key);
                moved
            })
    })
}

/// The letters `keys` type whatever their marks: without the mark keys after a vowel, with each
/// doubled a, e, o or d typed once, and a w with no vowel before it as the u of ư.
fn letters_of(keys: &[u8]) -> Vec<u8> {
    letters_at(keys)
        .into_iter()
        .map(|(letter, _)| letter)
        .collect()
}

/// The letters `letters_of` reads from `keys`, each with the places of the keys that type it.
fn letters_at(keys: &[u8]) -> Vec<(u8, Vec<usize>)> {
    let mut out: Vec<(u8, Vec<usize>)> = Vec::with_capacity(keys.len());
    let mut vowel = false;
    for (place, &key) in keys.iter().enumerate() {
        let key = if key == b'w' && !vowel { b'u' } else { key };
        match out.last_mut() {
            Some((last, places)) if *last == key && b"aeod".contains(&key) => places.push(place),
            _ if vowel && MARK_KEYS.contains(&key) => {}
            _ => {
                vowel |= b"aeiouy".contains(&key);
                out.push((key, vec![place]));
            }
        }
    }
    out
}

/// Whether each key of `keys` comes after a vowel, where a mark key marks rather than spells.
fn after_vowel(keys: &[u8]) -> Vec<bool> {
    let mut vowel = false;
    (keys.iter())
        .map(|&key| {
            let after = vowel;
            vowel |= b"aeiouy".contains(&key) || key == b'w';
            after
        })
        .collect()
}

/// The most keys of a word wide fixing changes: two, three from seven keys, and fewer than half.
fn most_changed(keys: usize) -> usize {
    (if keys >= 7 { 3 } else { 2 }).min(keys.saturating_sub(1) / 2)
}

fn neighbours(key: u8) -> impl Iterator<Item = u8> {
    (b'a'..=b'z').filter(move |&k| near(k, key))
}

/// The letter `key` types: a w with no vowel before it is the u of ư.
fn letter_typed(key: u8, after_vowel: bool) -> u8 {
    if key == b'w' && !after_vowel {
        b'u'
    } else {
        key
    }
}

/// `keys` with one key swapped for a neighbour that changes how many letters the keys spell, each
/// with the place swapped: a letter turned into a mark key or back, or a vowel after which later
/// keys mark.
fn reading_swaps(keys: &[u8]) -> Vec<(Vec<u8>, usize)> {
    let letters = letters_at(keys).len();
    let mut out = Vec::new();
    for (place, &key) in keys.iter().enumerate() {
        for other in neighbours(key) {
            let mut swapped = keys.to_vec();
            swapped[place] = other;
            if letters_at(&swapped).len() != letters {
                out.push((swapped, place));
            }
        }
    }
    out
}

/// The key strings with two or more keys of `keys` swapped for neighbours that spell a syllable
/// `table` knows, each costing an easy slip per key. Only the letters are searched, so the mark
/// keys typed still mark the syllable found.
pub(crate) fn keys_changed(keys: &str, table: &Table) -> Vec<(String, Slip)> {
    let typed = keys.as_bytes();
    let most = most_changed(typed.len());
    if most < 2 || typed.len() > LONGEST || !typed.iter().all(u8::is_ascii_lowercase) {
        return Vec::new();
    }
    let starts = std::iter::once((typed.to_vec(), None))
        .chain((reading_swaps(typed).into_iter()).map(|(keys, place)| (keys, Some(place))));
    let mut out = Vec::new();
    for (start, swapped) in starts {
        let used = usize::from(swapped.is_some());
        let letters = letters_at(&start);
        let after = after_vowel(&start);
        // Each letter's neighbouring keys with the letter they type; a key is changed once, and a
        // mark key after a vowel marks rather than spells, which the swaps above try.
        let options: Vec<Vec<(u8, u8)>> = (letters.iter())
            .map(
                |(_, places)| match swapped.is_some_and(|p| places.contains(&p)) {
                    true => Vec::new(),
                    false => (neighbours(start[places[0]]))
                        .filter(|k| !(after[places[0]] && MARK_KEYS.contains(k)))
                        .map(|k| (k, letter_typed(k, after[places[0]])))
                        .collect(),
                },
            )
            .collect();
        let plain: Vec<char> = letters.iter().map(|(l, _)| char::from(*l)).collect();
        let alternatives: Vec<Vec<(char, f64)>> = (options.iter().zip(&letters))
            .map(|(keys, (_, places))| {
                let cost = places.len() as f64 * EASY;
                keys.iter().map(|&(_, l)| (char::from(l), cost)).collect()
            })
            .collect();
        for found in table.near_plain(&plain, &alternatives, most - used) {
            let spelled: Vec<char> = found.plain.chars().collect();
            let changes = used
                + (found.changed.iter())
                    .map(|&i| letters[i].1.len())
                    .sum::<usize>();
            if spelled.len() != letters.len() || !(2..=most).contains(&changes) {
                continue;
            }
            let keys = found
                .changed
                .iter()
                .try_fold(start.clone(), |mut keys, &i| {
                    let &(key, _) =
                        (options[i].iter()).find(|(_, l)| char::from(*l) == spelled[i])?;
                    for &place in &letters[i].1 {
                        keys[place] = key;
                    }
                    Some(keys)
                });
            if let Some(keys) = keys.and_then(|keys| String::from_utf8(keys).ok()) {
                out.push((keys, Slip::changed(changes as f64 * EASY)));
            }
        }
    }
    out
}

impl BambooEngine {
    /// An engine that types as this one does, with no macros and no Đoán dấu: it shows only what
    /// the keys themselves type.
    pub(super) fn typing_alone(&self) -> BambooEngine {
        let method = self.preeditor.input_method();
        let dictionary = Arc::clone(&self.dictionary);
        let mut alone = BambooEngine::new(method.clone(), dictionary, Arc::default());
        alone.preeditor = Engine::with_config(method.clone(), self.preeditor.config());
        alone.english_words = Arc::clone(&self.english_words);
        alone.keep_guard = Arc::clone(&self.keep_guard);
        alone.auto_non_vn_restore = self.auto_non_vn_restore;
        alone.prefers_english = self.prefers_english;
        alone.dd_free_style = self.dd_free_style;
        alone.spell_check_with_dicts = self.spell_check_with_dicts;
        alone.teencode = self.teencode;
        alone.short_finals = self.short_finals;
        alone.short_onsets = self.short_onsets;
        alone
    }

    /// The word in the field once `keys` and a space are typed, lowercase, or None when they
    /// leave anything but one word there.
    pub(super) fn word_typed(&mut self, keys: &str) -> Option<String> {
        self.reset();
        for key in keys.chars().chain([' ']) {
            self.process_key_event(key as u32, 0);
        }
        if self.commit_text.is_empty() {
            self.commit_preedit();
        }
        let text = std::mem::take(&mut self.commit_text);
        let word = text.trim_end();
        (!word.is_empty() && word.chars().all(char::is_alphabetic)).then(|| word.to_lowercase())
    }

    /// The table and what the user taught that fix words on a command line; None stops it.
    pub(crate) fn set_shell_fixing(
        &mut self,
        with: Option<(Arc<Mutex<timsen::Dictionary>>, Arc<Learning>)>,
    ) {
        (self.shell_fixing, self.shell_learning) = with.unzip();
        self.shell_context.clear();
    }

    /// The word keys typed in the wrong order or one key too many made of `shown`, on a command
    /// line: only one the table is sure of and whose marks the keys typed (`lmaf` for làm). `tahy`
    /// stays, as thấy needs a mark no key typed.
    pub(crate) fn shell_fix(&self, shown: &str) -> Option<String> {
        let dictionary = self.shell_fixing.as_ref()?;
        let lower = shown.to_lowercase();
        let keys = self.raw_text().to_ascii_lowercase();
        // Backspace gives the fix back by rebuilding the word, which only Unicode allows.
        if self.private_field
            || self.output_charset != "Unicode"
            || self.taken_back.as_deref() == Some(shown)
            || self.line_end.may_join()
            || !self.may_be_corrected(shown)
            || super::SHELL_COMMANDS.contains(&lower.as_str())
            // Replaying keys other than letters commits part of them early, which the fix would drop.
            || keys.len() > LONGEST
            || keys.starts_with(|c: char| c.is_ascii_digit())
            || !(keys.bytes()).all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() && self.is_vni())
        {
            return None;
        }
        let mut slips = swapped_or_stray(&keys);
        let letters = keys.bytes().filter(u8::is_ascii_lowercase).count();
        if letters < keys.len() {
            // Two letters and a number are mostly a name (`ob3`).
            if letters < 3 {
                return None;
            }
            // Leaving a letter out or moving a digit makes a word of names such as `box3` and
            // `lich52`.
            let digit = |b: u8| b.is_ascii_digit().then_some(b);
            slips.retain(|(slip, _)| slip.bytes().map(digit).eq(keys.bytes().map(digit)));
        }
        let near = self.words_of(slips);
        let nearby: Vec<Nearby> = (near.iter())
            .map(|w| Nearby {
                word: &w.word,
                cost: w.slip.cost,
                keep_bonus: 0.0,
                later_bonus: 0.0,
            })
            .collect();
        let fix = {
            let dictionary = dictionary.lock().unwrap_or_else(|e| e.into_inner());
            let mut typing = dictionary.typing().mid_sentence();
            let before = &self.shell_context[self.shell_context.len().saturating_sub(2)..];
            for word in before {
                typing.push(word);
            }
            let misspelt = self.shown_only_as_misspelling(shown, &keys);
            typing.push(if misspelt { &keys } else { shown });
            typing.fix_nearby(before.len(), false, &nearby)?
        };
        let made = near
            .iter()
            .find(|w| timsen::stored_spelling(&w.word) == fix.word)?;
        // may_be_corrected lets through only small letters or a capital first.
        (fix.margin >= SHELL_FIX_MARGIN).then(|| match super::LetterCase::of(shown) {
            super::LetterCase::Capitalized => super::capitalize_first(&made.word),
            _ => made.word.clone(),
        })
    }

    /// Keeps the last words of the line when `committed` is one word and a space, or forgets them.
    /// Three are kept, so that the two before a word Backspace reopens are still known.
    pub(crate) fn note_shell_context(&mut self, committed: &str) {
        let words = super::diacritics::words_of(committed);
        match words.as_slice() {
            [word] if committed.strip_suffix(' ') == Some(*word) => {
                self.shell_context.push(word.to_string());
                let extra = self.shell_context.len().saturating_sub(3);
                self.shell_context.drain(..extra);
            }
            _ => self.shell_context.clear(),
        }
    }

    /// Whether `typed`, taken as keys, is one slip from keys that type `meant`, or two easy slips
    /// from `meant_keys` when there are enough keys for two not to make another word.
    pub(crate) fn slips_to(&self, typed: &str, meant: &str, meant_keys: &str) -> bool {
        let (keys, meant) = (typed.to_ascii_lowercase(), meant.to_lowercase());
        if self.words_near(&keys).iter().any(|w| w.word == meant) {
            return true;
        }
        let meant_keys = meant_keys.to_ascii_lowercase();
        // A slip adds or drops at most one key.
        if keys.chars().count() < TWO_SLIPS_KEYS
            || meant_keys.is_empty()
            || keys.len().abs_diff(meant_keys.len()) > 2
        {
            return false;
        }
        let easy = |keys: &str| {
            (one_slip_away(keys, self.fix_marks).into_iter())
                .filter(|(_, slip)| slip.cost <= EASY)
                .map(|(keys, _)| keys)
                .collect::<Vec<_>>()
        };
        easy(&keys)
            .iter()
            .any(|once| easy(once).contains(&meant_keys))
    }

    /// `words_near`, shared through `once`: taps and settings stay put until the commit ends.
    pub(crate) fn words_near_once(&self, keys: &str, once: &NearOnce) -> Vec<WordNear> {
        let keys = keys.to_ascii_lowercase();
        if let Some((done, words)) = once.done.borrow().as_ref()
            && *done == keys
        {
            return words.clone();
        }
        let ahead = once.ahead.borrow_mut().take_if(|a| a.serves(self, &keys));
        let words = match ahead {
            Some(ahead) => ahead.finish(),
            None => self.words_near(&keys),
        };
        *once.done.borrow_mut() = Some((keys, words.clone()));
        words
    }

    /// The lists go by address: the search's own engine holds them, so no other list can take one
    /// while it lives.
    fn search_inputs(&self) -> SearchInputs {
        let at = |list: *const ()| list as usize;
        SearchInputs {
            config: self.preeditor.config(),
            lists: [
                at(Arc::as_ptr(&self.dictionary).cast()),
                at(Arc::as_ptr(&self.english_words).cast()),
                at(Arc::as_ptr(&self.keep_guard).cast()),
            ],
            flags: [
                self.fix_marks,
                self.auto_non_vn_restore,
                self.prefers_english,
                self.dd_free_style,
                self.spell_check_with_dicts,
                self.teencode,
                self.short_finals,
                self.short_onsets,
            ],
        }
    }

    /// Searches, for about `budget`, the slips the key ending the word being typed would search,
    /// so that key finds them done. True once nothing is left to search for the keys typed.
    pub fn prepare_slips(&mut self, budget: Duration) -> bool {
        let keys = self.raw_text();
        let keys = keys.trim_end_matches(|c: char| !c.is_ascii_alphabetic());
        let keys = keys.to_ascii_lowercase();
        // The rules' word, not the one shown: working that out reads the shorthand counts again.
        let word = self.get_processed_string(OutputOptions::LOWER_CASE);
        // Space also searches keys that start no word, to offer the word their swap types.
        let searched = (self.diacritics.as_ref())
            .is_some_and(|d| d.may_search_slips(&word, &keys) || self.starts_no_word(&keys));
        if self.private_field || !searched || keys.is_empty() {
            self.slips_ahead = AheadSlot::default();
            return true;
        }
        let deadline = Instant::now().checked_add(budget);
        let mut ahead = match self.slips_ahead.take().filter(|a| a.serves(self, &keys)) {
            Some(ahead) => ahead,
            None => self.search_for(keys),
        };
        while ahead.step() && deadline.is_none_or(|d| Instant::now() < d) {}
        let done = ahead.slips.len() == 0;
        self.slips_ahead.put(ahead);
        done
    }

    fn search_for(&self, keys: String) -> SlipsAhead {
        SlipsAhead {
            slips: self.slips_near(&keys).into_iter(),
            taps: self.taps.clone(),
            inputs: self.search_inputs(),
            alone: Box::new(self.typing_alone()),
            words: BTreeMap::new(),
            keys,
        }
    }

    /// `words_near_wide` asked before the commit, which then finds the search done.
    pub(crate) fn words_near_wide_ahead(&self, table: Option<&Table>) -> Vec<WordNear> {
        let keys = self.raw_text().to_ascii_lowercase();
        let ahead = self.slips_ahead.take().filter(|a| a.serves(self, &keys));
        let mut ahead = ahead.unwrap_or_else(|| self.search_for(keys.clone()));
        while ahead.step() {}
        let words = self.words_near_wide(&keys, table, &NearOnce::with_ahead(Some(ahead.clone())));
        self.slips_ahead.put(ahead);
        words
    }

    /// The words that keys one slip away from `keys` would have typed, each with the cheapest
    /// slip that types it. Keys that spell an English word were typed right unless a touch says
    /// another key was meant.
    pub(crate) fn words_near(&self, keys: &str) -> Vec<WordNear> {
        #[cfg(test)]
        super::WORDS_NEAR_RUNS.with(|n| n.set(n.get() + 1));
        self.words_of(self.slips_near(&keys.to_ascii_lowercase()))
    }

    /// The keys `words_near` types for `keys`, lowercase, with the slip each stands for.
    fn slips_near(&self, keys: &str) -> Vec<(String, Slip)> {
        let mut slips = if self.english_words.contains(keys) {
            Vec::new()
        } else {
            one_slip_away(keys, self.fix_marks)
        };
        // Where a touch says how likely a key was, the keyboard rows only guessed.
        let mut touched = touched_slips(keys, &self.taps);
        // Only keys with touches pay for reading how they start.
        if !touched.is_empty() && self.starts_no_word(keys) {
            for (_, slip) in &mut touched {
                slip.no_onset = slip.touched;
            }
        }
        // A touch near the key that broke the word confirms that slip; one far from it does not.
        for (keys, slip) in &mut touched {
            slip.mends = slip.touched && slips.iter().any(|(k, s)| k == keys && s.mends);
        }
        slips.retain(|(near, _)| touched.iter().all(|(t, _)| t != near));
        // A touch names every key the finger could have meant: a neighbour on the rows it did not
        // reach was not meant (`faan` with `f` beside `d` is no tân).
        if self.taps.len() == keys.len() {
            slips.retain(|(near, _)| {
                swapped_at(keys.as_bytes(), near.as_bytes()).is_none_or(|i| self.taps[i].is_none())
            });
        }
        // A key the touch rules out is no slip at all.
        slips.extend(touched.into_iter().filter(|(_, s)| s.cost.is_finite()));
        slips
    }

    /// The words that a key a touch nearly hit would have typed in place of `keys`, for fixing a
    /// word the table knows. None for keys that spell an English or kept word, or show one.
    pub(crate) fn touched_words_near(&self, keys: &str) -> Vec<WordNear> {
        let keys = keys.to_ascii_lowercase();
        let listed = |w: &str| self.english_words.contains(w) || self.keep_guard.contains(w);
        if listed(&keys) || (self.typing_alone().word_typed(&keys)).is_some_and(|w| listed(&w)) {
            return Vec::new();
        }
        let near = (touched_slips(&keys, &self.taps).into_iter())
            .filter(|(_, slip)| slip.touched && slip.cost <= EASY - SLIP_TOUCH_ODDS.ln())
            .collect();
        self.words_of(near)
    }

    /// The chat word `keys` may have slipped from. `None` for a key no touch was given for, and for
    /// one whose touch rules the chat word's key out.
    pub(crate) fn chat_slip(&self, keys: &str) -> Option<ChatSlip> {
        let keys = keys.to_ascii_lowercase();
        let word = chat_word_slipped(&keys)?;
        if self.taps.len() != keys.len() {
            return None;
        }
        let at = swapped_at(keys.as_bytes(), word.as_bytes())?;
        let near = self.taps[at].as_ref()?;
        let odds =
            (near.iter()).find_map(|&(key, odds)| (key == word.as_bytes()[at]).then_some(odds));
        (odds != Some(0.0)).then_some(ChatSlip {
            word,
            touched: odds.is_some_and(|odds| odds >= SLIP_TOUCH_ODDS),
        })
    }

    /// `keys` typed with the key at `swapped` changed, unless that key changes a letter or tone
    /// already shown or a key after it adds no letter or changes one: in `bowfow` o turns ơ into ô and w turns it back, so bờ would lose keys.
    /// Whether a key that only marks fixes a mark or starts a letter (`ddovo` is đo vo, `ddaeta` is
    /// đất) the keys cannot tell. A letter it adds may mark one before it, as n horns the u of huớ.
    fn typed_keeping_keys(&self, keys: Vec<char>, swapped: usize) -> Option<Engine> {
        let shape =
            |e: &Engine| crate::text::split_tones(&e.get_processed_str(OutputOptions::NONE));
        let plain = |c: char| without_diacritics(&c.to_string());
        let mut typed = self.typed_alone(keys[..swapped].iter().copied());
        for (at, &key) in keys.iter().enumerate().skip(swapped) {
            let (before, tones) = shape(&typed);
            typed.process_key(key, Mode::Vietnamese);
            let (after, tones_after) = shape(&typed);
            let (before, after): (Vec<char>, Vec<char>) =
                (before.chars().collect(), after.chars().collect());
            // The swapped key may only mark, as a tone key does; the keys after it add letters.
            let grows =
                after.len() > before.len() || (at == swapped && after.len() == before.len());
            let keeps = (before.iter().zip(&after))
                .all(|(&b, &a)| b == a || (plain(b) == b.to_string() && plain(a) == b.to_string()));
            // A tone may be added, but one already shown stays.
            let keeps_tone = tones.is_empty() || tones_after == tones;
            if !(grows && keeps && keeps_tone) {
                return None;
            }
        }
        Some(typed)
    }

    /// The dictionary word the keys of the word type with one key swapped for another its touch
    /// may have meant, the likeliest touch first. A key that ends a kept word asks before splitting it: `y`
    /// tapped beside `t` in `ngojy` is more likely ngọt than ngọ then y.
    pub(crate) fn touched_whole_word(&self) -> Option<String> {
        let keys: Vec<char> = self.raw_text().chars().collect();
        if keys.len() != self.taps.len() {
            return None;
        }
        let mut best: Option<(f64, String)> = None;
        for (i, near) in self.taps.iter().enumerate() {
            for &(key, odds) in near.iter().flatten() {
                let meant = key as char;
                if odds < MIN_TOUCH_ODDS
                    || meant.eq_ignore_ascii_case(&keys[i])
                    || best.as_ref().is_some_and(|(most, _)| odds <= *most)
                {
                    continue;
                }
                let mut swapped = keys.clone();
                swapped[i] = match keys[i].is_uppercase() {
                    true => meant.to_ascii_uppercase(),
                    false => meant,
                };
                let Some(typed) = self.typed_keeping_keys(swapped, i) else {
                    continue;
                };
                let text = typed.get_processed_str(OutputOptions::NONE);
                let whole = typed.get_processed_str(OutputOptions::FULL_TEXT) == text;
                if whole
                    && typed.is_vietnamese_word()
                    && self.dictionary.contains(&text.to_lowercase())
                {
                    best = Some((odds, text));
                }
            }
        }
        best.map(|(_, word)| word)
    }

    /// The dictionary word the keys of the word type with one key swapped for the tone key beside
    /// it, when exactly one such word exists: `a` typed for the `s` beside it in `huowang` is
    /// hướng, not huơ then ang. Only a key after the kept word, `kept_keys`, with more keys after
    /// it counts, and only while the kept word has no tone: a last key (`dduowjcd`, `nhuwg`) is a
    /// stray one.
    /// `name_follows` says the keys after the kept word make a word that starts a name.
    pub(crate) fn tone_key_whole_word(
        &self,
        kept_keys: usize,
        toned: bool,
        name_follows: bool,
    ) -> Option<String> {
        if toned {
            return None;
        }
        let keys: Vec<char> = self.raw_text().chars().collect();
        let tones = self.preeditor.input_method().tone_keys();
        // A tone key typed after the kept word already marks it; the slip would be a second one.
        let tail = &keys[kept_keys.min(keys.len())..];
        if tail.iter().any(|c| tones.contains(&c.to_ascii_lowercase())) {
            return None;
        }
        // A touch that names the tone key says how likely it was; one too unlikely for
        // `touched_whole_word` rules it out. A touch that leaves it out keeps the rows' guess.
        let ruled_out = |i: usize, tone: u8| {
            (self.taps.len() == keys.len())
                && (self.taps[i].iter().flatten())
                    .any(|&(k, odds)| k == tone && odds < MIN_TOUCH_ODDS)
        };
        let mut found: Option<String> = None;
        for (i, &key) in keys.iter().enumerate() {
            if i < kept_keys || i + 1 == keys.len() || !key.is_ascii_alphabetic() {
                continue;
            }
            // The key that starts a name is no tone.
            if name_follows && i == kept_keys {
                continue;
            }
            let lower = key.to_ascii_lowercase() as u8;
            for &tone in tones {
                let Ok(tone) = u8::try_from(tone) else {
                    continue;
                };
                if tone == lower
                    || !tone.is_ascii_lowercase()
                    || !near(lower, tone)
                    || ruled_out(i, tone)
                {
                    continue;
                }
                let mut swapped = keys.clone();
                swapped[i] = match key.is_uppercase() {
                    true => tone.to_ascii_uppercase() as char,
                    false => tone as char,
                };
                let Some(typed) = self.typed_keeping_keys(swapped, i) else {
                    continue;
                };
                let text = typed.get_processed_str(OutputOptions::NONE);
                let whole = typed.get_processed_str(OutputOptions::FULL_TEXT) == text;
                if !(whole
                    && typed.is_vietnamese_word()
                    && self.dictionary.contains(&text.to_lowercase()))
                {
                    continue;
                }
                match &found {
                    Some(other) if *other != text => return None,
                    _ => found = Some(text),
                }
            }
        }
        found
    }

    /// The words `words_near` gives, and with a table for wide fixing, the syllables it knows that
    /// keys two or three slips away would have typed.
    pub(crate) fn words_near_wide(
        &self,
        keys: &str,
        table: Option<&Table>,
        once: &NearOnce,
    ) -> Vec<WordNear> {
        let lower = keys.to_ascii_lowercase();
        // Under wide fixing a word on the keep list (frap, fraps) is meant as typed, however its
        // onset reads.
        if table.is_some() && self.keep_guard.contains(&lower) {
            return Vec::new();
        }
        let mut words = self.words_near_once(keys, once);
        let keys = lower;
        let Some(table) = table.filter(|_| !self.english_words.contains(&keys)) else {
            return words;
        };
        for far in self.words_of(keys_changed(&keys, table)) {
            if !words.iter().any(|w| w.word == far.word) {
                words.push(far);
            }
        }
        words
    }

    /// The words a key beside one typed would have typed where that key's touch did not reach the
    /// other: `words_near` leaves them out, as the touch says another key was meant, but a finger
    /// aimed at one key can land squarely on its neighbour (`dudownc` for được). Offered only.
    pub(crate) fn unreached_words_near(&self, keys: &str) -> Vec<WordNear> {
        let keys = keys.to_ascii_lowercase();
        if self.taps.len() != keys.len() || self.english_words.contains(&keys) {
            return Vec::new();
        }
        let slips = (one_slip_away(&keys, self.fix_marks).into_iter())
            .filter(|(near, _)| {
                swapped_at(keys.as_bytes(), near.as_bytes()).is_some_and(|i| self.taps[i].is_some())
            })
            .collect();
        self.words_of(slips)
    }

    /// Whether `keys` start no Vietnamese syllable and neither they nor the word they show are an
    /// English or kept word, nor one the user added to the dictionary, so are seldom meant as
    /// typed: the table may still know such a typo (`cso`, có with its tone key typed early, or
    /// `frong`).
    pub(crate) fn starts_no_word(&self, keys: &str) -> bool {
        let keys = &keys.to_ascii_lowercase();
        let listed = |w: &str| {
            self.english_words.contains(w)
                || self.keep_guard.contains(w)
                || self.dictionary.contains(w) && !offered::is_built_in(w)
        };
        if listed(keys) || (self.typing_alone().word_typed(keys)).is_some_and(|w| listed(&w)) {
            return false;
        }
        // Which keys type a vowel depends on the input method and its settings (a leading w).
        let mut engine = self.typed_alone(std::iter::empty());
        for key in keys.chars() {
            engine.process_key(key, Mode::Vietnamese);
            if has_any_vietnamese_vowel(&engine.get_processed_str(OutputOptions::LOWER_CASE)) {
                return false;
            }
            if !engine.is_vietnamese_prefix() {
                return true;
            }
        }
        false
    }

    /// The words that keys one slip away from `keys` would have typed and that differ from
    /// `shown`, what the keys typed, only in marks. When `shown` is the keys themselves, as for a
    /// word the engine took back to its keys, any word a slip of mark keys gives counts.
    pub(crate) fn marks_near(&self, keys: &str, shown: &str) -> Vec<WordNear> {
        let typed = keys.to_ascii_lowercase();
        let letters = letters_of(typed.as_bytes());
        let slips = (one_slip_away(&typed, true).into_iter())
            .filter(|(keys, _)| letters_of(keys.as_bytes()) == letters)
            .collect();
        let shown = shown.to_lowercase();
        let (plain, as_keys) = (without_diacritics(&shown), shown == typed);
        let mut words = self.words_of(slips);
        words.retain(|w| w.word != shown && (as_keys || without_diacritics(&w.word) == plain));
        words
    }

    /// The words `slips` type, each with the cheapest slip that types it.
    fn words_of(&self, slips: Vec<(String, Slip)>) -> Vec<WordNear> {
        if slips.is_empty() {
            return Vec::new();
        }
        let mut alone = self.typing_alone();
        let mut words: BTreeMap<String, Slip> = BTreeMap::new();
        for (keys, slip) in slips {
            type_slip(&mut alone, &mut words, &keys, slip);
        }
        words_near_of(words)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slip(typed: &str, meant: &str) -> Option<Slip> {
        (one_slip_away(typed, false).into_iter())
            .find_map(|(keys, slip)| (keys == meant).then_some(slip))
    }

    fn cost(typed: &str, meant: &str) -> Option<f64> {
        slip(typed, meant).map(|s| s.cost)
    }

    #[test]
    fn slips_made_easily_cost_one() {
        // A neighbouring key, on the row above the one meant, on its row and on the row below.
        assert_eq!(cost("jguoiwf", "nguoiwf"), Some(EASY));
        assert_eq!(cost("mguoiwf", "nguoiwf"), Some(EASY));
        assert_eq!(cost("ngjoiwf", "nguoiwf"), Some(EASY));
        // Two keys in the wrong order.
        assert_eq!(cost("nguoifw", "nguoiwf"), Some(EASY));
        // A key hit twice, and one of a doubled pair left out.
        assert_eq!(cost("nguoiwff", "nguoiwf"), Some(EASY));
        assert_eq!(cost("nguoif", "nguooif"), Some(EASY));
        // An extra key beside the one before it.
        assert_eq!(cost("nguopiwf", "nguoiwf"), Some(EASY));
        // oo for ow.
        assert_eq!(cost("nguooif", "nguowif"), Some(EASY));
        assert_eq!(cost("nguowif", "nguooif"), Some(EASY));
    }

    #[test]
    fn only_an_extra_key_beside_its_neighbour_that_marks_nothing_counts_as_beside() {
        let beside = |typed, meant| slip(typed, meant).map(|s| s.beside);
        assert_eq!(beside("cvais", "cais"), Some(true));
        assert_eq!(beside("cvvais", "cvais"), Some(false), "a repeat");
        assert_eq!(beside("lasm", "lam"), Some(false), "a mark key");
        assert_eq!(beside("cpais", "cais"), Some(false), "a stray key");
    }

    #[test]
    fn a_tone_key_breaks_the_onset_only_where_none_goes_on() {
        let breaks = |keys: &str, i| breaks_onset(keys.as_bytes(), i);
        assert!(breaks("cswsn", 1));
        assert!(breaks("fipj", 0));
        assert!(breaks("nhrs", 2));
        assert!(!breaks("sang", 0));
        assert!(!breaks("trang", 1));
        assert!(!breaks("cas", 2));
        assert!(!breaks("cdwsn", 1));
        assert!(!breaks("kreu", 1));
        assert!(breaks("qusns", 2));
    }

    #[test]
    fn an_equally_cheap_extra_key_beside_marks_the_slip_beside() {
        let beside = Slip {
            beside: true,
            ..Slip::easy()
        };
        assert!(Slip::easy().cheaper(beside).beside);
        assert!(beside.cheaper(Slip::easy()).beside);
    }

    #[test]
    fn only_two_keys_in_the_wrong_order_count_as_swapped() {
        assert_eq!(slip("lmaf", "mlaf").map(|s| s.swapped), Some(true));
        assert_eq!(slip("lmaf", "lamf").map(|s| s.swapped), Some(true));
        assert_eq!(slip("jguoiwf", "nguoiwf").map(|s| s.swapped), Some(false));
        assert_eq!(slip("cvais", "cais").map(|s| s.swapped), Some(false));
    }

    #[test]
    fn an_equally_cheap_swap_marks_the_slip_swapped() {
        let (plain, swap) = (
            Slip::easy(),
            Slip {
                cost: EASY,
                swapped: true,
                beside: false,
                touched: false,
                no_onset: false,
                carried: 0.0,
                mends: false,
            },
        );
        assert!(plain.cheaper(swap).swapped);
        assert!(swap.cheaper(plain).swapped);
        let stray = Slip {
            cost: STRAY,
            swapped: true,
            beside: false,
            touched: false,
            no_onset: false,
            carried: 0.0,
            mends: false,
        };
        assert!(!plain.cheaper(stray).swapped);
    }

    #[test]
    fn a_word_one_swap_away_is_marked_swapped() {
        let e = crate::engine::tests::new_test_engine(&[], false);
        let lam = e.words_near("lmaf").into_iter().find(|w| w.word == "làm");
        assert_eq!(lam.map(|w| w.slip.swapped), Some(true));
    }

    #[test]
    fn a_word_typed_by_a_swap_and_another_slip_alike_counts_as_swapped() {
        let e = crate::engine::tests::new_test_engine(&[], false);
        let (plain, swap) = (
            Slip::easy(),
            Slip {
                cost: EASY,
                swapped: true,
                beside: false,
                touched: false,
                no_onset: false,
                carried: 0.0,
                mends: false,
            },
        );
        for slips in [
            [("lafm", plain), ("lamf", swap)],
            [("lamf", swap), ("lafm", plain)],
        ] {
            let slips = slips.map(|(keys, slip)| (keys.to_string(), slip)).to_vec();
            let lam = WordNear {
                word: "làm".to_string(),
                slip: swap,
            };
            assert_eq!(e.words_of(slips), [lam]);
        }
    }

    #[test]
    fn a_word_typed_by_an_extra_key_beside_and_another_slip_alike_counts_as_beside() {
        let e = crate::engine::tests::new_test_engine(&[], false);
        let (plain, beside) = (
            Slip::easy(),
            Slip {
                beside: true,
                ..Slip::easy()
            },
        );
        for slips in [
            [("lafm", plain), ("lamf", beside)],
            [("lamf", beside), ("lafm", plain)],
        ] {
            let slips = slips.map(|(keys, slip)| (keys.to_string(), slip)).to_vec();
            let lam = WordNear {
                word: "làm".to_string(),
                slip: beside,
            };
            assert_eq!(e.words_of(slips), [lam]);
        }
    }

    #[test]
    fn a_key_two_places_off_is_slipped_as_easily_as_two_keys_swapped() {
        let swapped = Slip {
            cost: EASY,
            swapped: true,
            beside: false,
            touched: false,
            no_onset: false,
            carried: 0.0,
            mends: false,
        };
        assert_eq!(slip("retne", "trene"), Some(swapped));
        assert_eq!(slip("tenre", "trene"), Some(swapped));
        assert_eq!(slip("ertne", "trene"), None, "two keys off is two slips");
    }

    #[test]
    fn a_stray_extra_key_costs_more() {
        assert_eq!(cost("nguwowpif", "nguwowif"), Some(STRAY));
    }

    #[test]
    fn a_far_key_and_a_key_left_out_are_not_tried() {
        assert_eq!(cost("pguoiwf", "nguoiwf"), None);
        assert_eq!(cost("nguiwf", "nguoiwf"), None);
    }

    #[test]
    fn only_lowercase_letters_of_a_syllable_are_searched() {
        assert!(one_slip_away("nguoi72", false).is_empty());
        assert!(one_slip_away("Nguoiwf", false).is_empty());
        assert!(one_slip_away("internationalization", false).is_empty());
        assert!(!one_slip_away("nghieengs", false).is_empty());
    }

    #[test]
    fn a_mark_key_left_out_is_tried_only_when_asked() {
        let left_out = |marks| {
            (one_slip_away("nhung", marks).into_iter())
                .find_map(|(keys, slip)| (keys == "nhuwng").then_some(slip.cost))
        };
        assert_eq!(left_out(true), Some(EASY));
        assert_eq!(left_out(false), None);
    }

    #[test]
    fn the_letters_of_keys_leave_their_marks_out() {
        assert_eq!(letters_of(b"dduowcj"), b"duoc");
        assert_eq!(letters_of(b"goox"), letters_of(b"gox"));
        // Before a vowel, s and r are letters.
        assert_eq!(letters_of(b"sowr"), b"so");
        // A w with no vowel before it types ư.
        assert_eq!(letters_of(b"thwr"), letters_of(b"thuwr"));
    }

    #[test]
    fn the_keys_typed_are_not_among_them() {
        assert_eq!(cost("aab", "aab"), None);
        assert!(one_slip_away("", false).is_empty());
    }

    fn table() -> Table {
        Table::open(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../data/diacritics.timsen"
        ))
        .unwrap()
    }

    fn changed(typed: &str) -> Vec<(String, f64)> {
        (keys_changed(typed, &table()).into_iter())
            .map(|(keys, slip)| (keys, slip.cost))
            .collect()
    }

    #[test]
    fn keys_changed_swaps_two_letters_and_keeps_the_mark_keys() {
        assert!(changed("rhyws").contains(&("thuws".to_string(), 2.0 * EASY)));
        // A letter hit for a mark key changes how many letters the keys spell.
        assert!(changed("mhayt").contains(&("nhayr".to_string(), 2.0 * EASY)));
        // One change is one_slip_away's.
        assert!(changed("rhyws").iter().all(|(keys, _)| keys != "rhuws"));
    }

    #[test]
    fn keys_changed_stays_under_half_the_keys() {
        assert_eq!(most_changed(4), 1);
        assert!(changed("hrnj").is_empty(), "four keys allow one change");
        assert_eq!(
            (most_changed(5), most_changed(7), most_changed(12)),
            (2, 3, 3)
        );
        assert!(changed("nguoi72").is_empty());
        assert!(changed("internationalization").is_empty());
    }

    #[test]
    fn keys_changed_counts_every_key_it_changes() {
        // Both e of ee, y and m: four keys.
        assert!(
            !changed("eeyowmgf")
                .iter()
                .any(|(keys, _)| keys == "dduowngf")
        );
        // r to t to y is one key two places off, not two slips.
        assert!(
            !changed("chureens")
                .iter()
                .any(|(keys, _)| keys == "chuyeens")
        );
    }

    #[test]
    fn keys_changed_finds_keys_that_change_how_the_rest_reads() {
        // An a for s gives the vowel after which the last s marks.
        assert!(changed("mhsnhs").contains(&("nhanhs".to_string(), 2.0 * EASY)));
        // A w for e after a vowel marks.
        assert!(changed("mguoief").contains(&("nguoiwf".to_string(), 2.0 * EASY)));
    }
}
