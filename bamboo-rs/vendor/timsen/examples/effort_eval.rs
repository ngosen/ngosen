//! The keys a typist presses and the keys spent putting wrong text right, with and without the
//! suggestion box, and with and without learning the words picked from it.
//!
//! usage: cargo run --release --example effort_eval TABLE RUNS TRUTH CODES [LIST...]
//!        [--junk FILE] [--rows N] [--takes SHARE] [--left SHARE] [--unfixed SHARE]
//!        [--learn none] [--guess off] [--seed N] [--seen K] [--follows SHARE]
//!        [--sure P] [--oracle] [--pairs-of-text] [--after-one N] [--raw FILE]
//!        [--slips SHARE] [--habits] [--forget TIMES,SHARE] [--recency H,BETA]
//! RUNS and TRUTH come from `research.crosscheck`, oldest first; CODES is Ngó Sen's
//! `chat-shorthand.tsv`. With a LIST the box offers a word of the table only if it is in a list and
//! not in `--junk`.
//!
//! One typist types no marks, the other Telex through bamboo-core. Both glance at a box of N words
//! (3) after each of the first three keys and take the word wanted the first time it is there, for
//! one key that also types the space, in SHARE of the chances (`--takes`, 1). In the share `--left` (0)
//! of the picks with another row beside it, that row is taken instead, unnoticed. `--seed` draws these
//! choices, one for each place in the text, so every arm makes the same one there. Every word costs its
//! keys and one more, or a code's; a pick that ends a run still needs the key that ends it. Each typist
//! goes through the text four times, learning as it goes: with no box; with picked words a gap in what
//! is learned; with picked words learned as they stand, among the words known to be right when the run
//! ends; and among the guesses left alone, which Ngó Sen learns once the next run has ended.
//!
//! The run is shown as Ngó Sen shows it: restored, with no marks added to a first word that was
//! typed. A word shown wrong costs the letters from the first that differs, deleted, and the Telex
//! keys of what replaces them. `--unfixed` (0.25) of those words is left wrong, which only changes
//! what is learned: each is still counted as owed. The rest is put right once the run has ended and
//! learned alone; what else Ngó Sen learns is learned as it does, fading included. `--learn none` learns nothing; with `--guess off` words are shown as typed.
//!
//! With `--seen K` a box also offers a phrase in its last row: the first of its words that was
//! followed by another among the learned words K times or more, and in `--follows` (0.5) of the times
//! it was followed by a learned word. Then the arms are no box, picks a gap, and phrases with picks a
//! gap; the phrase is taken when both its words are the ones wanted next. `--sure P` offers instead
//! the phrase whose two words are the surest together, by the learned words alone, if by P or more. `--oracle` shows a phrase
//! only where it is wanted, beside the words and not in place of one, and `--pairs-of-text` learns
//! the pairs of all the text, picks included: with both, the most that such phrases could save.
//!
//! Slips put right at once are not drawn: with a slip in a share of the keys, each costs a Backspace
//! and a key, so their cost follows from the keys printed; so does that of picks seen to be wrong.
//! `--slips SHARE` draws slips left in the text, a letter doubled or taken for a key next to it, in
//! that share of the words; with `--habits`, in that share of the different words, each slipped the
//! same way in half of the times it is typed. `--forget TIMES,SHARE` adds an arm that forgets a learned
//! word the table lacks once a box showed it TIMES times while another word was typed, if it was
//! wanted in less than SHARE of the times it was shown or wanted.
//!
//! With `--recency H,BETA` an arm adds `ln(1 + BETA·e^(−d/H))` to the score of each word the box
//! offers that was learned or picked before, `d` words learned or picked ago.
//!
//! With `--after-one N` only the first N rows can be taken while the word shown has one letter, as if
//! the digits of the others typed themselves there. Looks count every row.
//!
//! With `--raw`, the tokens of `FILE` that are letters then one digit from 2 to 6 (`t5`) are counted
//! by digit, with those a box of six would take for a pick, and how many of each have one letter.
//! Tokens with more digits after that one (`a52`) and those with a marked letter (`đ5`) are counted
//! apart.

use std::collections::{BTreeMap, HashMap, HashSet};

use bamboo_core::Mode;
use timsen::{
    Change, Completer, FIX_MARGIN, Personal, RAW_CONFIDENCE, Reach, Run, Table, ToneStyle, Typing,
};

#[path = "shared/telex.rs"]
mod telex;
use telex::{letter, telex_engine, telex_keys};

const GLANCES: usize = 3;
const STYLE: ToneStyle = ToneStyle::New;
/// Ngó Sen's: times a plain word nothing knows is left alone, or a marked one put back, before it is
/// learned, and the cap on learned words the table lacks.
const MEANT_AFTER: usize = 3;
const NEW_WORDS_CAP: u64 = 260;
/// The most words a box can be asked to show for `--raw`.
const MOST_ROWS: usize = 6;

type Codes = HashMap<Vec<String>, usize>;

/// What a draw decides.
#[derive(Clone, Copy)]
enum Draw {
    Takes,
    Left,
    Unfixed,
    Slip,
    SlipAt,
}

/// A number from 0 to 1 for word `word` of run `run`, by the splitmix64 mix: each arm then makes the
/// same choice at the same place.
fn draw(seed: u64, what: Draw, run: usize, word: usize) -> f64 {
    let mut z = 0u64;
    for part in [seed, what as u64, run as u64, word as u64] {
        z = z.wrapping_add(part).wrapping_add(0x9e37_79b9_7f4a_7c15);
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^= z >> 31;
    }
    (z >> 11) as f64 / (1u64 << 53) as f64
}

/// Whether a picked word is learned, and with which words of its run: Ngó Sen learns the words known
/// to be right when the run ends, and the guesses left alone once the next run has ended.
#[derive(Clone, Copy, PartialEq)]
enum Picks {
    Gap,
    WithTyped,
    WithGuesses,
}

#[derive(Clone)]
struct Options {
    rows: usize,
    takes: f64,
    left: f64,
    unfixed: f64,
    learns: bool,
    guesses: bool,
    seed: u64,
    /// A phrase of two is offered when its second word was learned after the first this many times
    /// and in this share of the times.
    phrases: Option<(usize, f64)>,
    /// The phrase is shown only where it is wanted and takes no row: the most any box could do.
    oracle: bool,
    /// A phrase is offered only if its two words are this sure together, instead of `--follows`.
    sure: Option<f64>,
    /// Pairs are learned from all the text wanted, not only from what Ngó Sen learns.
    pairs_of_text: bool,
    /// The rows that can be taken while the word shown has one letter.
    after_one: usize,
    /// The rows that can be taken before the first letter, from `Completer::next_words`; 0 shows
    /// no box there.
    next: usize,
    /// How high the first of those words must score for that box to show.
    next_share: f64,
    /// Share of the words typed with one slip of the finger and left so; with `habits`, the share of
    /// the words the typist slips on by habit, always the same way, in half of the times typed.
    slips: f64,
    habits: bool,
    /// A learned word the table lacks is forgotten once shown this many times without being wanted,
    /// if it was wanted in less than this share of the times it was shown or wanted.
    forget: Option<(usize, f64)>,
    /// The words learned or picked lately rank higher, by `H` and `BETA` of `--recency`.
    recency: Option<(f64, f64)>,
}

/// How a word of a run got there.
enum Entry {
    /// Typed, as these letters.
    Typed(String),
    Code,
    Picked(String),
}

#[derive(Default, Clone, Copy)]
struct Totals {
    words: usize,
    keys: usize,
    picks: usize,
    /// Picks of the row beside the word wanted, left in the text.
    left: usize,
    /// Words shown wrong, the letters deleted for them and the keys typed in their place.
    wrong: usize,
    deleted: usize,
    retyped: usize,
    /// Words the whole run restored without a box gets right.
    restored: usize,
    learned: usize,
    /// Looks at a box with something in it, and those with what is wanted in it.
    looks: usize,
    looks_right: usize,
    /// Phrases seen, those whose first word is wanted, whose two words are, and those taken.
    phrases: usize,
    phrases_first: usize,
    phrases_right: usize,
    phrases_taken: usize,
    /// Learned words the table lacks shown in a box while another word is typed, once per word typed;
    /// those that are slips; words forgotten, those that are not slips, and words wanted that were
    /// forgotten before and are not slips.
    new_shown: usize,
    slips_shown: usize,
    forgets: usize,
    forgets_real: usize,
    wanted_forgotten: usize,
    /// Before the first letter: boxes shown, with the word wanted in the first row, in the rows that
    /// can be taken, and words taken there.
    next_looks: usize,
    next_top: usize,
    next_right: usize,
    next_taken: usize,
}

impl Totals {
    fn add(&mut self, o: &Totals) {
        self.words += o.words;
        self.keys += o.keys;
        self.picks += o.picks;
        self.left += o.left;
        self.wrong += o.wrong;
        self.deleted += o.deleted;
        self.retyped += o.retyped;
        self.restored += o.restored;
        self.learned += o.learned;
        self.looks += o.looks;
        self.looks_right += o.looks_right;
        self.phrases += o.phrases;
        self.phrases_first += o.phrases_first;
        self.phrases_right += o.phrases_right;
        self.phrases_taken += o.phrases_taken;
        self.new_shown += o.new_shown;
        self.slips_shown += o.slips_shown;
        self.forgets += o.forgets;
        self.forgets_real += o.forgets_real;
        self.wanted_forgotten += o.wanted_forgotten;
        self.next_looks += o.next_looks;
        self.next_top += o.next_top;
        self.next_right += o.next_right;
        self.next_taken += o.next_taken;
    }
}

/// What one typed word teaches: with the words known to be right, with the guesses left alone, or,
/// typed again after its run was learned, alone.
#[derive(Default)]
struct Lesson {
    known: Option<String>,
    guess: Option<String>,
    alone: Option<String>,
}

/// The learned words by the learned word right before them. Unlike what Ngó Sen learns, it never fades.
#[derive(Default)]
struct Pairs {
    after: HashMap<String, HashMap<String, usize>>,
    /// Times each word was learned, by the word without marks and then the word.
    words: BTreeMap<(String, String), usize>,
}

impl Pairs {
    fn learn(&mut self, run: &[Option<String>]) {
        for word in run.iter().flatten() {
            let key = (without_marks(word), word.clone());
            *self.words.entry(key).or_default() += 1;
        }
        for pair in run.windows(2) {
            if let [Some(a), Some(b)] = pair {
                let after = self.after.entry(a.clone()).or_default();
                *after.entry(b.clone()).or_default() += 1;
            }
        }
    }

    fn count(&self, a: &str, b: &str) -> usize {
        self.after
            .get(a)
            .and_then(|after| after.get(b))
            .copied()
            .unwrap_or(0)
    }

    /// How sure `word` is among the learned words that begin with the letters `plain`, after `before`:
    /// its share there, with its share among all learned words for two more sightings.
    fn sure(&self, before: Option<&str>, plain: &str, word: &str) -> f64 {
        let (mut all, mut this) = (0, 0);
        let from = (plain.to_string(), String::new());
        for ((bare, learned), &count) in self.words.range(from..) {
            if !bare.starts_with(plain) {
                break;
            }
            all += count;
            this += if learned == word { count } else { 0 };
        }
        let share = this as f64 / all.max(1) as f64;
        let (mut all, mut this) = (0, 0);
        for (learned, &count) in before.and_then(|b| self.after.get(b)).into_iter().flatten() {
            if without_marks(learned).starts_with(plain) {
                all += count;
                this += if learned == word { count } else { 0 };
            }
        }
        (this as f64 + 2.0 * share) / (all as f64 + 2.0)
    }

    /// Of the words `rows`, the one that is surest together with the word learned most often after
    /// it, which was learned there at least `seen` times, if the two are at least `sure`.
    fn surest(
        &self,
        before: Option<&str>,
        plain: &str,
        rows: &[String],
        (seen, sure): (usize, f64),
    ) -> Option<(String, &str)> {
        let both = |word: &String| {
            let next = self.next(word, seen, 0.0)?;
            let all: usize = self.after.get(word)?.values().sum();
            let share = self.count(word, next) as f64 / all as f64;
            Some((share * self.sure(before, plain, word), word.clone(), next))
        };
        (rows.iter().filter_map(both))
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .filter(|best| best.0 >= sure)
            .map(|(_, word, next)| (word, next))
    }

    /// The word learned most often after `word`, if that was at least `seen` times and `share` of
    /// the times a learned word followed it.
    fn next(&self, word: &str, seen: usize, share: f64) -> Option<&str> {
        let after = self.after.get(word)?;
        let all: usize = after.values().sum();
        let (next, &count) = after.iter().max_by_key(|&(w, &count)| (count, w))?;
        (count >= seen && count as f64 >= share * all as f64).then_some(next)
    }
}

/// What the typist takes from the box: one word, or two that follow each other.
struct Taken {
    words: Vec<String>,
    keys: usize,
}

/// One typist going through the text once.
struct Pass<'a> {
    table: &'a Table,
    completer: &'a Completer,
    codes: &'a Codes,
    options: Options,
    telex: bool,
    picks: Picks,
    left_alone: HashMap<String, usize>,
    put_back: HashMap<String, usize>,
    pairs: Pairs,
    /// The run being typed, and what was left of the one before, to be learned when this ends.
    run: usize,
    held: Vec<Option<String>>,
    /// The words the slips made, and whether this arm forgets learned words shown and not wanted.
    slip_words: &'a HashSet<String>,
    forgets: bool,
    /// Per learned word the table lacks: times shown without being wanted, and times wanted.
    shown_unwanted: HashMap<String, (usize, usize)>,
    forgotten: HashSet<String>,
    /// Learned words the table lacks, not slips, that a box showed, and those forgotten.
    real_shown: HashSet<String>,
    real_forgotten: HashSet<String>,
    /// Words learned or picked so far, and when each last was.
    clock: usize,
    last_used: HashMap<String, usize>,
}

fn without_marks(word: &str) -> String {
    word.chars().map(|c| letter(c).1).collect()
}

/// Letters deleted from `shown` and Telex keys typed to make it `want`.
fn repair(shown: &str, want: &str) -> (usize, usize) {
    let common = (shown.chars().zip(want.chars()))
        .take_while(|(a, b)| a == b)
        .count();
    let added: String = want.chars().skip(common).collect();
    (
        shown.chars().count() - common,
        telex_keys(&added).chars().count(),
    )
}

/// Counts `word`; true at every `MEANT_AFTER`th time.
fn often_enough(counts: &mut HashMap<String, usize>, word: &str) -> bool {
    let count = counts.entry(word.to_string()).or_default();
    *count += 1;
    let enough = *count >= MEANT_AFTER;
    if enough {
        counts.remove(word);
    }
    enough
}

impl Pass<'_> {
    fn draw(&self, what: Draw, word: usize) -> f64 {
        draw(self.options.seed, what, self.run, word)
    }

    /// The keys of a word and what they have composed after each.
    fn composed(&self, plain: &str, want: &str) -> Vec<(String, String)> {
        let keys = if self.telex {
            telex_keys(want)
        } else {
            plain.to_string()
        };
        let mut engine = telex_engine();
        (keys.char_indices())
            .map(|(at, key)| {
                let pressed = &keys[..at + key.len_utf8()];
                let typed = if self.telex {
                    engine.process(&key.to_string(), Mode::Vietnamese)
                } else {
                    pressed.to_string()
                };
                (typed, pressed.to_string())
            })
            .collect()
    }

    /// The phrase a box with the words `offered` adds; `wanted` are the word wanted and the next one.
    fn phrase<'a>(
        &'a self,
        context: &[&str],
        shown: &str,
        offered: &[String],
        (want, next): (&str, Option<&'a str>),
    ) -> Option<(String, &'a str)> {
        let (seen, share) = self.options.phrases?;
        if self.options.oracle {
            let learned = self.pairs.count(want, next?) >= seen;
            return (learned && offered.iter().any(|w| w == want))
                .then_some((want.to_string(), next?));
        }
        if let Some(sure) = self.options.sure {
            let before = context.last().copied();
            return (self.pairs).surest(before, &without_marks(shown), offered, (seen, sure));
        }
        (offered.iter()).find_map(|w| Some((w.clone(), self.pairs.next(w, seen, share)?)))
    }

    /// Counts a pick; the row beside `wanted` if that is taken instead.
    fn beside<'a>(
        &self,
        offered: &'a [String],
        wanted: usize,
        at: usize,
        t: &mut Totals,
    ) -> Option<&'a String> {
        t.picks += 1;
        if offered.len() < 2 || self.draw(Draw::Left, at) >= self.options.left {
            return None;
        }
        t.left += 1;
        offered.get(wanted + 1).or_else(|| offered.get(wanted - 1))
    }

    /// The keys of a word without the box, the one that ends it included.
    fn base(&self, plain: &str, want: &String) -> usize {
        let typed = self.composed(plain, want).len();
        let code = self.codes.get(std::slice::from_ref(want));
        code.map_or(typed, |&c| c.min(typed)) + 1
    }

    /// The longest code of several words that starts at word `i`, with its keys, if it is cheaper than
    /// typing them.
    fn long_code(&self, plain: &[String], truth: &[String], i: usize) -> Option<(usize, usize)> {
        let longest = self.codes.keys().map(Vec::len).max().unwrap_or(1);
        (2..=longest.min(plain.len() - i))
            .rev()
            .find_map(|n| self.codes.get(&truth[i..i + n]).map(|&c| (n, c)))
            .filter(|&(n, code)| {
                let typed = |j: usize| self.composed(&plain[j], &truth[j]).len() + 1;
                code + 1 < (i..i + n).map(typed).sum()
            })
    }

    /// What is taken from the box, if the typist takes anything. The pick types a space, so the last
    /// word of a run still needs the mark or Enter after it. `bases` are the keys of the word at `at`
    /// and of the next one without the box. A phrase takes the last row, after the first word of the
    /// box that has a next one.
    fn pick(
        &self,
        personal: &Personal,
        context: &[&str],
        keys: &[(String, String)],
        (at, truth): (usize, &[String]),
        bases: (usize, Option<usize>),
        (rows_seen, t): (&mut Vec<String>, &mut Totals),
    ) -> Option<Taken> {
        let want = &truth[at];
        let ending = |words: usize| usize::from(at + words == truth.len());
        if let Some(taken) = self.pick_next(personal, context, (at, truth), bases.0, (rows_seen, t))
        {
            return Some(taken);
        }
        let last = keys.len().min(GLANCES + 1);
        let mut declined = false;
        for (typed, (shown, pressed)) in keys.iter().enumerate().take(last.saturating_sub(1)) {
            let rows = self.options.rows;
            let mut offered = match self.options.recency {
                None => (self.completer)
                    .complete_learned(personal, context, shown, pressed, rows, STYLE),
                Some((h, beta)) => {
                    let boost = |w: &str| {
                        self.last_used.get(w).map_or(0.0, |&at| {
                            let d = (self.clock - at) as f64;
                            (beta * (-d / h).exp()).ln_1p()
                        })
                    };
                    (self.completer)
                        .complete_boosted(personal, context, shown, pressed, rows, STYLE, &boost)
                }
            };
            let next = truth.get(at + 1).map(String::as_str);
            let phrase = self.phrase(context, shown, &offered, (want, next));
            if phrase.is_some() && offered.len() == rows && !self.options.oracle {
                offered.pop();
            }
            rows_seen.extend(offered.iter().cloned());
            let row = offered.iter().position(|w| w == want);
            let both = (phrase.as_ref()).is_some_and(|(a, b)| a == want && next == Some(*b));
            t.looks += usize::from(phrase.is_some() || !offered.is_empty());
            t.looks_right += usize::from(both || row.is_some());
            t.phrases += usize::from(phrase.is_some());
            t.phrases_first += usize::from(phrase.as_ref().is_some_and(|(a, _)| a == want));
            t.phrases_right += usize::from(both);
            let row = if shown.chars().count() == 1 {
                offered.truncate(self.options.after_one);
                row.filter(|&row| row < offered.len())
            } else {
                row
            };
            if declined || !both && row.is_none() {
                continue;
            }
            let words = 1 + usize::from(both);
            let cost = typed + 2 + ending(words);
            let base = bases.0 + if both { bases.1.unwrap_or(0) } else { 0 };
            if cost >= base || self.draw(Draw::Takes, at) >= self.options.takes {
                // Looked at to the end for the counts, though nothing is taken.
                declined = true;
                continue;
            }
            t.phrases_taken += usize::from(both);
            // A phrase in the row beside counts as its first word only.
            let wanted = row.filter(|_| !both).unwrap_or(offered.len());
            offered.extend(phrase.map(|(a, _)| a));
            let beside = self.beside(&offered, wanted, at, t);
            return Some(Taken {
                keys: beside.map_or(cost, |_| typed + 2 + ending(1)),
                words: beside.map_or_else(|| truth[at..at + words].to_vec(), |w| vec![w.clone()]),
            });
        }
        None
    }

    /// The box before the first letter: the word taken there, if any, for one key and its space.
    fn pick_next(
        &self,
        personal: &Personal,
        context: &[&str],
        (at, truth): (usize, &[String]),
        base: usize,
        (rows_seen, t): (&mut Vec<String>, &mut Totals),
    ) -> Option<Taken> {
        // The arm with no box has none before a letter either.
        if self.options.next == 0 || self.options.rows == 0 {
            return None;
        }
        let next = (self.completer).next_words(personal, context, self.options.next, STYLE);
        if next.first().is_none_or(|w| w.1 < self.options.next_share) {
            return None;
        }
        let offered: Vec<String> = next.into_iter().map(|w| w.0).collect();
        rows_seen.extend(offered.iter().cloned());
        let row = offered.iter().position(|w| *w == truth[at]);
        t.next_looks += 1;
        t.next_top += usize::from(row == Some(0));
        t.next_right += usize::from(row.is_some());
        row?;
        let cost = 1 + usize::from(at + 1 == truth.len());
        if cost >= base || self.draw(Draw::Takes, at) >= self.options.takes {
            return None;
        }
        t.next_taken += 1;
        Some(Taken {
            keys: cost,
            words: vec![truth[at].clone()],
        })
    }

    /// Types a run: how each word got there, and the run as typing shows it at its end.
    fn type_run(
        &mut self,
        personal: &Personal,
        plain: &[String],
        truth: &[String],
        t: &mut Totals,
    ) -> (Vec<Entry>, Vec<String>) {
        let mut run = new_run(personal);
        let mut entries: Vec<Entry> = Vec::with_capacity(plain.len());
        while entries.len() < plain.len() {
            let i = entries.len();
            if let Some((n, code)) = self.long_code(plain, truth, i) {
                t.keys += code + 1;
                for w in &truth[i..i + n] {
                    run.push_as_typed(w);
                    entries.push(Entry::Code);
                }
                if entries.len() < plain.len() {
                    self.show(&mut run, false);
                }
                continue;
            }
            let want = &truth[i];
            let keys = self.composed(&plain[i], want);
            let code = self.codes.get(std::slice::from_ref(want)).copied();
            let base = self.base(&plain[i], want);
            let next = truth.get(i + 1).map(|next| self.base(&plain[i + 1], next));
            let context: Vec<&str> = run.shown().iter().map(String::as_str).collect();
            let mut rows_seen = Vec::new();
            let seen = (&mut rows_seen, &mut *t);
            let picked = self.pick(personal, &context, &keys, (i, truth), (base, next), seen);
            // A typist who types a code instead sees no box for the word's own letters.
            let by_code = picked.is_none() && code.is_some_and(|c| c < keys.len());
            if !by_code {
                self.note_shown(personal, rows_seen, want, t);
            }
            t.keys += picked.as_ref().map_or(base, |p| p.keys);
            if let Some(taken) = picked {
                for word in taken.words {
                    run.push_as_typed(&word);
                    entries.push(Entry::Picked(word));
                }
            } else if code.is_some_and(|c| c < keys.len()) {
                run.push_as_typed(want);
                entries.push(Entry::Code);
            } else {
                // As Ngó Sen: keys that composed marks are the word's second reading.
                let (typed, pressed) = keys.last().cloned().unwrap_or_default();
                if without_marks(&typed) != typed {
                    run.push_either(&typed, &pressed);
                } else {
                    run.push(&typed);
                }
                entries.push(Entry::Typed(typed));
            }
            // A mark or Enter right after a typed word ends the run at once; a pick types a space first.
            if entries.len() < plain.len() || matches!(entries.last(), Some(Entry::Picked(_))) {
                self.show(&mut run, false);
            }
        }
        self.show(&mut run, true);
        (entries, run.shown().to_vec())
    }

    /// Counts the learned words the table lacks among `rows`, shown while `want` is typed.
    fn note_shown(
        &mut self,
        personal: &Personal,
        mut rows: Vec<String>,
        want: &str,
        t: &mut Totals,
    ) {
        let known = new_run(personal);
        if self.forgotten.contains(want) && !self.slip_words.contains(want) {
            t.wanted_forgotten += 1;
        }
        // Every use counts toward the share, from the first one the box could have shown.
        if self.forgets && known.learned_only(want) {
            self.shown_unwanted.entry(want.to_string()).or_default().1 += 1;
        }
        rows.sort_unstable();
        rows.dedup();
        for word in rows.iter().filter(|w| *w != want && known.learned_only(w)) {
            t.new_shown += 1;
            if self.slip_words.contains(word) {
                t.slips_shown += 1;
            } else {
                self.real_shown.insert(word.clone());
            }
            if self.forgets {
                self.shown_unwanted.entry(word.clone()).or_default().0 += 1;
            }
        }
    }

    /// Forgets the learned words shown often enough and wanted seldom enough.
    fn forget(&mut self, personal: &mut Personal, t: &mut Totals) {
        let Some((times, share)) = self.options.forget.filter(|_| self.forgets) else {
            return;
        };
        let due: Vec<String> = (self.shown_unwanted.iter())
            .filter(|&(_, &(shown, wanted))| {
                shown >= times && (wanted as f64) < share * (shown + wanted) as f64
            })
            .map(|(w, _)| w.clone())
            .collect();
        for word in due {
            self.shown_unwanted.remove(&word);
            let Some(forgot) = personal.forgot(&word) else {
                continue;
            };
            *personal = forgot;
            t.forgets += 1;
            if !self.slip_words.contains(&word) {
                t.forgets_real += 1;
                self.real_forgotten.insert(word.clone());
            }
            self.forgotten.insert(word);
        }
    }

    fn show(&self, run: &mut Run, ended: bool) {
        let change = run
            .change(ended, Reach::Run, STYLE)
            .and_then(unmarked_first);
        if let Some(change) = change.filter(|_| self.options.guesses) {
            assert!(run.apply(&change));
        }
    }

    /// What Ngó Sen learns of a typed word that is wanted as `want` and shown as `shown` when its
    /// run ends. The typist puts a wrong word right after that.
    fn lesson(
        &mut self,
        personal: &Personal,
        typed: &str,
        shown: &str,
        want: &str,
        at: usize,
    ) -> Lesson {
        let plain = without_marks(typed) == typed;
        let mut lesson = Lesson::default();
        if shown == typed && (!plain || self.meant(personal, typed)) {
            lesson.known = Some(typed.to_string());
        }
        if shown == want || self.draw(Draw::Unfixed, at) < self.options.unfixed {
            lesson.guess = (plain && shown != typed).then(|| shown.to_string());
        } else if without_marks(want) != want
            || typed == want && often_enough(&mut self.put_back, want)
        {
            lesson.alone = Some(want.to_string());
        }
        lesson
    }

    /// Whether a word typed without marks and shown so was meant.
    fn meant(&mut self, personal: &Personal, typed: &str) -> bool {
        let run = new_run(personal).fixing(Some(FIX_MARGIN));
        (2..=10).contains(&typed.len())
            && typed.is_ascii()
            && (run.learned_only(typed)
                || run.may_fix(typed) && often_enough(&mut self.left_alone, typed))
    }

    /// Types a run, counts it and teaches it.
    fn go(&mut self, personal: &mut Personal, plain: &[String], truth: &[String], t: &mut Totals) {
        let (entries, shown) = self.type_run(personal, plain, truth, t);
        let mut typing = Typing::with_personal(personal);
        plain.iter().for_each(|p| typing.push(p));
        let restored = typing.finish(STYLE);
        t.restored += restored.iter().zip(truth).filter(|(r, w)| r == w).count();
        let mut known: Vec<Option<String>> = vec![None; truth.len()];
        let mut guesses = known.clone();
        let mut alone = Vec::new();
        for (at, (entry, want)) in entries.into_iter().zip(truth).enumerate() {
            t.words += 1;
            match entry {
                Entry::Code => {}
                Entry::Picked(word) => match self.used(&word) {
                    Picks::Gap => {}
                    Picks::WithTyped => known[at] = Some(word),
                    Picks::WithGuesses => guesses[at] = Some(word),
                },
                Entry::Typed(typed) => {
                    let shown = &shown[at];
                    if shown != want {
                        let (deleted, retyped) = repair(shown, want);
                        t.wrong += 1;
                        t.deleted += deleted;
                        t.retyped += retyped;
                    }
                    let lesson = self.lesson(personal, &typed, shown, want, at);
                    (known[at], guesses[at]) = (lesson.known, lesson.guess);
                    alone.extend(lesson.alone.map(|w| (at, w)));
                }
            }
        }
        if self.options.learns {
            let held = std::mem::replace(&mut self.held, guesses);
            t.learned += self.teach(personal, &held) + self.teach(personal, &known);
            for (at, word) in alone {
                let mut run = vec![None; truth.len()];
                run[at] = Some(word);
                t.learned += self.teach(personal, &run);
            }
            self.forget(personal, t);
        }
        if self.options.pairs_of_text {
            let text: Vec<_> = truth.iter().cloned().map(Some).collect();
            self.pairs.learn(&text);
        }
        self.run += 1;
    }

    /// Notes a word learned or picked, and gives how picks are learned.
    fn used(&mut self, word: &str) -> Picks {
        // A pick that is learned is noted once, when its run is taught.
        if self.picks == Picks::Gap {
            self.clock += 1;
            self.last_used.insert(word.to_string(), self.clock);
        }
        self.picks
    }

    /// Learns a run, fades as Ngó Sen does and gives how many words it learned.
    fn teach(&mut self, personal: &mut Personal, run: &[Option<String>]) -> usize {
        for word in run.iter().flatten() {
            self.clock += 1;
            self.last_used.insert(word.clone(), self.clock);
        }
        let words: Vec<Option<&str>> = run.iter().map(Option::as_deref).collect();
        personal.learn(&words);
        if let Some(faded) = personal.faded(NEW_WORDS_CAP) {
            *personal = faded;
        }
        if !self.options.pairs_of_text {
            self.pairs.learn(run);
        }
        words.iter().flatten().count()
    }
}

fn new_run<'t>(personal: &'t Personal<'t>) -> Run<'t> {
    Run::new(Typing::with_personal(personal), RAW_CONFIDENCE).keeping_shown(true)
}

/// As Ngó Sen's: `change` without the marks it would add to the first word of the run.
fn unmarked_first(mut change: Change) -> Option<Change> {
    let gives_marks = |old: &str, new: &str| without_marks(new) == old && new != old;
    if change.first == 0 && gives_marks(&change.old[0], &change.new[0]) {
        let same = (change.old.iter().zip(&change.new).skip(1))
            .take_while(|(old, new)| old == new)
            .count();
        change.first = 1 + same;
        change.old.drain(..change.first);
        change.new.drain(..change.first);
    }
    (!change.old.is_empty()).then_some(change)
}

fn read_runs(path: &str) -> std::io::Result<Vec<Vec<String>>> {
    let text = std::fs::read_to_string(path)?;
    let words = |l: &str| l.split(' ').map(str::to_lowercase).collect();
    let runs: Vec<Vec<String>> = text.lines().map(words).collect();
    if runs.iter().flatten().any(String::is_empty) {
        return Err(std::io::Error::other(format!("{path} has an empty word")));
    }
    Ok(runs)
}

/// Codes by the words they spell, each with its cost in Telex keys (đ is two).
fn read_codes(path: &str) -> std::io::Result<Codes> {
    let mut codes = Codes::new();
    for line in std::fs::read_to_string(path)?.lines() {
        if let Some((key, expansion)) = line.split_once('\t') {
            let words = expansion.split(' ').map(str::to_lowercase).collect();
            let keys = key.chars().count() + key.matches('đ').count();
            let best = codes.entry(words).or_insert(keys);
            *best = (*best).min(keys);
        }
    }
    Ok(codes)
}

/// The words of a list, one a line; `#` starts a comment line.
fn read_words(path: &str) -> std::io::Result<HashSet<String>> {
    let text = std::fs::read_to_string(path)?;
    let words = text.lines().map(|l| l.trim().to_lowercase());
    Ok(words
        .filter(|w| !w.is_empty() && !w.starts_with('#'))
        .collect())
}

/// Of the tokens of letters then a digit: all, those with one letter, and the same two counts of
/// those a box of six would take.
type Digits = [[usize; 4]; MOST_ROWS + 1];

/// Tokens of letters then one digit from 2 to 6, by digit, those with more digits after it and
/// those with a marked letter and one digit.
fn digit_tokens(completer: &Completer, table: &Table, text: &str) -> [Digits; 3] {
    let mut found = [Digits::default(); 3];
    for token in text.split_whitespace() {
        let token = (token.trim_matches(|c: char| !c.is_alphanumeric())).to_lowercase();
        let letters = token.trim_end_matches(|c: char| c.is_ascii_digit());
        let digits = &token[letters.len()..];
        let Some(digit) = digits.chars().next().and_then(|c| c.to_digit(10)) else {
            continue;
        };
        let digit = digit as usize;
        if letters.is_empty()
            || !letters.chars().all(char::is_alphabetic)
            || !(2..=MOST_ROWS).contains(&digit)
        {
            continue;
        }
        let pressed = telex_keys(letters);
        let rows = completer.complete(table, &[], letters, &pressed, MOST_ROWS, STYLE);
        let (one, taken) = (letters.chars().count() == 1, rows.len() >= digit);
        let group = match (digits.len() > 1, letters.is_ascii()) {
            (true, _) => 1,
            (false, true) => 0,
            (false, false) => 2,
        };
        let counts = &mut found[group][digit];
        for (count, is) in counts.iter_mut().zip([true, one, taken, one && taken]) {
            *count += usize::from(is);
        }
    }
    found
}

fn report_next(half: &str, t: &Totals) {
    let share = |n: usize, of: usize| 100.0 * n as f64 / of.max(1) as f64;
    if t.next_looks > 0 {
        println!(
            "  before a letter, {half}: shown {} ({:.1}% of words)  first row right {} ({:.2}%)  \
             takeable rows right {} ({:.2}%)  taken {} ({:.2}% of words)",
            t.next_looks,
            share(t.next_looks, t.words),
            t.next_top,
            share(t.next_top, t.next_looks),
            t.next_right,
            share(t.next_right, t.next_looks),
            t.next_taken,
            share(t.next_taken, t.words),
        );
    }
}

fn report(name: &str, half: &str, t: &Totals, base: &Totals) {
    report_next(half, t);
    if t.words == 0 {
        return;
    }
    let per_thousand = |n: usize| 1000.0 * n as f64 / t.words as f64;
    println!(
        "{name}, {half}: words {}  keys {} ({:.2}% saved)  picks {} ({} left wrong)  wrong {}  \
         deleted {} retyped {} ({:.1} keys per 1,000 words)  restored {} ({:.3}%)  learned {}",
        t.words,
        t.keys,
        100.0 * (base.keys as f64 - t.keys as f64) / base.keys as f64,
        t.picks,
        t.left,
        t.wrong,
        t.deleted,
        t.retyped,
        per_thousand(t.deleted + t.retyped),
        t.restored,
        per_thousand(t.restored) / 10.0,
        t.learned,
    );
    let share = |n: usize, of: usize| 100.0 * n as f64 / of.max(1) as f64;
    println!(
        "  box, {half}: looks {}  right {} ({:.2}%)  phrases {}  first right {}  \
         both right {} ({:.2}%)  taken {}",
        t.looks,
        t.looks_right,
        share(t.looks_right, t.looks),
        t.phrases,
        t.phrases_first,
        t.phrases_right,
        share(t.phrases_right, t.phrases),
        t.phrases_taken,
    );
    println!(
        "  learned new words, {half}: shown unwanted {} ({:.2} per 1,000 words)  slips {} ({:.2})  \
         forgotten {} ({} not slips)  wanted after forgotten {}",
        t.new_shown,
        per_thousand(t.new_shown),
        t.slips_shown,
        per_thousand(t.slips_shown),
        t.forgets,
        t.forgets_real,
        t.wanted_forgotten,
    );
}

/// Takes `name VALUE` out of the arguments.
fn option(args: &mut Vec<String>, name: &str) -> Result<Option<String>, String> {
    let Some(at) = args.iter().position(|a| a == name) else {
        return Ok(None);
    };
    if at + 1 >= args.len() {
        return Err(format!("{name} takes a value"));
    }
    Ok(args.drain(at..at + 2).nth(1))
}

fn share(
    args: &mut Vec<String>,
    name: &str,
    default: f64,
) -> Result<f64, Box<dyn std::error::Error>> {
    let value = option(args, name)?.map_or(Ok(default), |v| v.parse())?;
    if (0.0..=1.0).contains(&value) {
        Ok(value)
    } else {
        Err(format!("{name} takes a share from 0 to 1").into())
    }
}

fn off(args: &mut Vec<String>, name: &str, word: &str) -> Result<bool, String> {
    match option(args, name)? {
        None => Ok(false),
        Some(v) if v == word => Ok(true),
        Some(_) => Err(format!("{name} takes {word}")),
    }
}

fn flag(args: &mut Vec<String>, name: &str) -> bool {
    let before = args.len();
    args.retain(|a| a != name);
    args.len() < before
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let options = Options {
        rows: option(&mut args, "--rows")?.map_or(Ok(3), |v| v.parse())?,
        takes: share(&mut args, "--takes", 1.0)?,
        left: share(&mut args, "--left", 0.0)?,
        unfixed: share(&mut args, "--unfixed", 0.25)?,
        learns: !off(&mut args, "--learn", "none")?,
        guesses: !off(&mut args, "--guess", "off")?,
        seed: option(&mut args, "--seed")?.map_or(Ok(1), |v| v.parse())?,
        phrases: None,
        oracle: flag(&mut args, "--oracle"),
        sure: option(&mut args, "--sure")?
            .map(|v| v.parse())
            .transpose()?,
        pairs_of_text: flag(&mut args, "--pairs-of-text"),
        after_one: option(&mut args, "--after-one")?.map_or(Ok(usize::MAX), |v| v.parse())?,
        next: option(&mut args, "--next")?.map_or(Ok(0), |v| v.parse())?,
        next_share: share(&mut args, "--next-share", 0.0)?,
        slips: share(&mut args, "--slips", 0.0)?,
        habits: flag(&mut args, "--habits"),
        forget: None,
        recency: None,
    };
    let forget = match option(&mut args, "--forget")? {
        None => None,
        Some(v) => {
            let (times, share) = v.split_once(',').ok_or("--forget takes TIMES,SHARE")?;
            Some((times.parse()?, share.parse()?))
        }
    };
    let recency = match option(&mut args, "--recency")? {
        None => None,
        Some(v) => {
            let (h, beta) = v.split_once(',').ok_or("--recency takes H,BETA")?;
            let (h, beta): (f64, f64) = (h.parse()?, beta.parse()?);
            if !(h > 0.0 && h.is_finite() && beta >= 0.0 && beta.is_finite()) {
                return Err("--recency takes H above 0 and BETA not below 0".into());
            }
            Some((h, beta))
        }
    };
    let seen = option(&mut args, "--seen")?
        .map(|v| v.parse())
        .transpose()?;
    let follows = share(&mut args, "--follows", 0.5)?;
    let options = Options {
        phrases: seen.map(|seen| (seen, follows)),
        forget,
        recency,
        ..options
    };
    if options.phrases.is_some() && options.forget.is_some() {
        return Err("--forget does not go with phrases".into());
    }
    if options.phrases.is_some() && options.recency.is_some() {
        return Err("--recency does not go with phrases".into());
    }
    if options.phrases.is_some() && options.after_one != usize::MAX {
        return Err("--after-one does not hold for phrases".into());
    }
    let junk = option(&mut args, "--junk")?.map_or(Ok(HashSet::new()), |f| read_words(&f))?;
    let raw = option(&mut args, "--raw")?;
    let [table, runs, truth, codes, lists @ ..] = &args[..] else {
        return Err("usage: effort_eval TABLE RUNS TRUTH CODES [LIST...] [OPTIONS]".into());
    };
    let table = Table::open(table)?;
    let (mut runs, mut truth) = (read_runs(runs)?, read_runs(truth)?);
    let codes = read_codes(codes)?;
    if runs.len() != truth.len() || runs.iter().zip(&truth).any(|(r, t)| r.len() != t.len()) {
        return Err("RUNS and TRUTH must hold the same runs, word for word".into());
    }
    let slip_words = slip(&options, &mut runs, &mut truth);
    let mut listed = HashSet::new();
    for path in lists {
        listed.extend(read_words(path)?);
    }
    let has = |words: &HashSet<String>, a: &str, b: &str| words.contains(a) || words.contains(b);
    let completer = if lists.is_empty() {
        Completer::new(&table)
    } else {
        let shows = |new: &str, old: &str| has(&listed, new, old) && !has(&junk, new, old);
        let (kept, hidden) = (listed.clone(), junk.clone());
        let keeps = move |new: &str, old: &str| {
            new.is_ascii()
                || (kept.contains(new) || kept.contains(old))
                    && !(hidden.contains(new) || hidden.contains(old))
        };
        Completer::with_rule(&table, shows, keeps)
    };
    if let Some(raw) = raw {
        let text = std::fs::read_to_string(raw)?;
        let found = digit_tokens(&completer, &table, &text);
        for (what, found) in ["one digit", "more digits", "marked, one digit"]
            .iter()
            .zip(found)
        {
            for (digit, [all, one, taken, one_taken]) in found.iter().enumerate().skip(2) {
                println!(
                    "letters then {digit}, {what}: {all} tokens ({one} of one letter), \
                     {taken} taken by the box ({one_taken} of one letter)"
                );
            }
        }
    }
    run_all(
        &table,
        &completer,
        &codes,
        &options,
        (&runs, &truth),
        &slip_words,
    );
    Ok(())
}

/// Whether Telex keys compose `word` as it is written.
fn telex_types(word: &str) -> bool {
    let mut engine = telex_engine();
    let mut last = String::new();
    for key in telex_keys(word).chars() {
        last = engine.process(&key.to_string(), Mode::Vietnamese);
    }
    last == word
}

/// Keys next to each letter on a QWERTY keyboard.
const NEAR: [&str; 26] = [
    "qwsz", "vghn", "xdfv", "serfcx", "wsdr", "drtgvc", "ftyhbv", "gyujnb", "ujko", "huikmn",
    "jiolm", "kop", "njk", "bhjm", "iklp", "ol", "wa", "edft", "awedxz", "rfgy", "yhji", "cfgb",
    "qase", "zsdc", "tghu", "asx",
];

/// Puts a slip of the finger into `--slips` of the words, the same in every arm: a letter typed
/// twice, or one taken for a key next to it. Gives the words the slips made.
fn slip(options: &Options, runs: &mut [Vec<String>], truth: &mut [Vec<String>]) -> HashSet<String> {
    let mut made = HashSet::new();
    let real: HashSet<String> = truth.iter().flatten().cloned().collect();
    for (r, (plain, want)) in runs.iter_mut().zip(truth.iter_mut()).enumerate() {
        for (w, (plain, want)) in plain.iter_mut().zip(want.iter_mut()).enumerate() {
            // A habit is drawn by the word, so it comes back each time the word is typed.
            let by_word = want
                .bytes()
                .fold(0usize, |h, b| h.wrapping_mul(31).wrapping_add(b.into()));
            let (slips, pick) = if options.habits {
                let habit = draw(options.seed, Draw::Slip, by_word, 0) < options.slips;
                let now = draw(options.seed, Draw::Slip, r, w) < 0.5;
                (habit && now, draw(options.seed, Draw::SlipAt, by_word, 0))
            } else {
                let now = draw(options.seed, Draw::Slip, r, w) < options.slips;
                (now, draw(options.seed, Draw::SlipAt, r, w))
            };
            if !slips {
                continue;
            }
            let chars: Vec<char> = want.chars().collect();
            let at: Vec<usize> = (0..chars.len())
                .filter(|&i| chars[i].is_ascii_lowercase())
                .collect();
            if chars.len() < 2 || at.is_empty() {
                continue;
            }
            let i = at[((pick * at.len() as f64) as usize).min(at.len() - 1)];
            let mut slipped = chars.clone();
            if pick * 2.0 % 1.0 < 0.5 {
                slipped.insert(i, chars[i]);
            } else {
                let near = NEAR[(chars[i] as u8 - b'a') as usize].as_bytes();
                slipped[i] =
                    near[(pick * 7.0 % 1.0 * near.len() as f64) as usize % near.len()] as char;
            }
            let slipped: String = slipped.into_iter().collect();
            // A slip onto a word of the text, or one Telex cannot type as it stands, is not drawn.
            if real.contains(&slipped) || !telex_types(&slipped) {
                continue;
            }
            *want = slipped;
            *plain = without_marks(want);
            made.insert(want.clone());
        }
    }
    made
}

/// Runs every typist with and without the box, at once, and prints each.
fn run_all(
    table: &Table,
    completer: &Completer,
    codes: &Codes,
    options: &Options,
    (runs, truth): (&[Vec<String>], &[Vec<String>]),
    slip_words: &HashSet<String>,
) {
    let mut arms = vec![
        ("no box", 0, Picks::Gap, None, false, None),
        ("picks a gap", options.rows, Picks::Gap, None, false, None),
    ];
    if options.phrases.is_some() {
        arms.push((
            "phrases",
            options.rows,
            Picks::Gap,
            options.phrases,
            false,
            None,
        ));
    } else if options.forget.is_some() {
        arms.push((
            "picks a gap, shown words forgotten",
            options.rows,
            Picks::Gap,
            None,
            true,
            None,
        ));
    } else if options.recency.is_some() {
        let (rows, recency) = (options.rows, options.recency);
        arms.extend([
            (
                "picks a gap, recent first",
                rows,
                Picks::Gap,
                None,
                false,
                recency,
            ),
            (
                "picks learned with the typed words",
                rows,
                Picks::WithTyped,
                None,
                false,
                None,
            ),
            (
                "picks learned, recent first",
                rows,
                Picks::WithTyped,
                None,
                false,
                recency,
            ),
        ]);
    } else {
        arms.extend([
            (
                "picks learned with the typed words",
                options.rows,
                Picks::WithTyped,
                None,
                false,
                None,
            ),
            (
                "picks learned with the guesses",
                options.rows,
                Picks::WithGuesses,
                None,
                false,
                None,
            ),
        ]);
    }
    for telex in [false, true] {
        let pass = |rows, picks, phrases, forgets, recency| {
            let mut pass = Pass {
                table,
                completer,
                codes,
                options: Options {
                    rows,
                    phrases,
                    recency,
                    ..options.clone()
                },
                telex,
                picks,
                left_alone: HashMap::new(),
                put_back: HashMap::new(),
                pairs: Pairs::default(),
                run: 0,
                held: Vec::new(),
                slip_words,
                forgets,
                shown_unwanted: HashMap::new(),
                forgotten: HashSet::new(),
                real_shown: HashSet::new(),
                real_forgotten: HashSet::new(),
                clock: 0,
                last_used: HashMap::new(),
            };
            let mut personal = Personal::new(pass.table);
            let mut halves = [Totals::default(); 2];
            for (i, (plain, truth)) in runs.iter().zip(truth).enumerate() {
                let half = usize::from(2 * i >= runs.len());
                pass.go(&mut personal, plain, truth, &mut halves[half]);
            }
            let real = (pass.real_shown.len(), pass.real_forgotten.len());
            (halves, real)
        };
        let done: Vec<([Totals; 2], (usize, usize))> = std::thread::scope(|scope| {
            let threads: Vec<_> = (arms.iter())
                .map(|&(_, rows, picks, phrases, forgets, recency)| {
                    scope.spawn(move || pass(rows, picks, phrases, forgets, recency))
                })
                .collect();
            threads.into_iter().map(|t| t.join().unwrap()).collect()
        });
        let whole = |halves: &[Totals; 2]| {
            let mut t = halves[0];
            t.add(&halves[1]);
            t
        };
        println!("{}", if telex { "Telex" } else { "no marks" });
        for ((name, ..), (halves, (shown, forgotten))) in arms.iter().zip(&done) {
            report(name, "whole", &whole(halves), &whole(&done[0].0));
            report(name, "second half", &halves[1], &done[0].0[1]);
            println!("  learned new words not slips: {shown} shown, {forgotten} of them forgotten");
        }
    }
}
