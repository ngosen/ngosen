//! Keys a word-suggestion box saves, against typing without marks plus chat shorthand codes.
//!
//! usage: cargo run --release --example completion_eval TABLE RUNS TRUTH CODES [RAWTEST]
//!        ... completion_eval TABLE RUNS TRUTH CODES --learned empty|folds|order
//!        ... completion_eval TABLE RUNS TRUTH CODES --phrases SHARE
//! RUNS and TRUTH come from `research.crosscheck`; CODES is Ngó Sen's `chat-shorthand.tsv` (key, tab,
//! expansion). The typist types letters without marks and glances at the box after the first, second
//! and third letter; the context is the words restoring has shown. Picking a word costs one key
//! (Tab for the first, a digit for the second or third) and adds its space. Every word costs its
//! letters plus one key for the space or punctuation after it, or a code's keys plus one when a
//! code spells it. With RAWTEST, tokens of letters then a digit (`q3`) whose digit the box would take
//! for a pick are counted as wrong picks. Every call is timed, at every letter of every word.
//!
//! With `--learned`, the context is restored with a personal dictionary and two boxes are scored on
//! it: the box from the table, and the box from the table with the learned counts. `folds` learns
//! the other four contiguous fifths of the runs, `order` learns each run after scoring it, `empty`
//! learns nothing and must give the table box's numbers twice. `folds` and `order` learn every word;
//! with `-marked` after either, only what an input method learns from a typist who types the
//! marks, and with `-meant` also every later occurrence of a word without marks the table lacks.
//! With `-counted`, what Ngó Sen learns once it goes on counting a word without marks it has
//! learned: as `-marked`, and such a word every time for as long as the dictionary holds it.
//!
//! With `--fade CAP` after an `order` way, the text is also scored with a second dictionary that
//! is faded whenever it weighs more than CAP: every count halved until it does not. The weight is
//! the count of learned words still counted. `--from WEIGHT` lets that dictionary grow to WEIGHT
//! before fading starts, and `--probe` follows twenty invented words through the fades. With
//! `--only-new`, only the words the table lacks are weighed and faded, with every line they are
//! in; the rest of what was learned is kept whole. Each fade is timed 30 times, or `--samples N`.
//! Besides the boxes, both dictionaries are scored on the marks restoring gets right and on the
//! words typed right without marks that nothing knows.
//!
//! With `--phrases`, the table box may also offer its first word together with the word that most
//! often follows it, when that word's share after the two words before it is at least SHARE. Three
//! boxes are scored: today's; B, with the phrase in the second slot; A, with the phrase in the
//! first. A phrase is picked only when both words are the next two of the run, and then pays for
//! both. Each run is typed with the fewest keys.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use timsen::{Completer, FIX_MARGIN, Personal, RAW_CONFIDENCE, Run, Table, ToneStyle, Typing};

#[path = "shared/fade.rs"]
mod fade;
#[path = "shared/fade_run.rs"]
mod fade_run;

const GLANCES: usize = 3;
const BOX: usize = 3;
const FOLDS: usize = 5;
/// Enough to list every word the table box can offer for a start.
const EVERY: usize = 100_000;
/// Times a word without marks that nothing knows is typed before it is learned.
const MEANT_AFTER: usize = 3;
/// Keys a wrong digit pick costs: one to undo it, one to type the digit again.
const WRONG_PICK_KEYS: usize = 2;

fn read_runs(path: &str) -> std::io::Result<Vec<Vec<String>>> {
    let text = std::fs::read_to_string(path)?;
    Ok(text
        .lines()
        .map(|l| l.split(' ').map(str::to_string).collect())
        .collect())
}

/// Codes by the words they spell, each with its cost in Telex keys (đ is two).
fn read_codes(path: &str) -> std::io::Result<HashMap<Vec<String>, usize>> {
    let mut codes = HashMap::new();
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

fn percentile(sorted: &[Duration], p: f64) -> f64 {
    let i = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[i].as_secs_f64() * 1e3
}

#[derive(Default)]
struct Keys {
    words: usize,
    base: usize,
    tab: usize,
    digits: usize,
}

/// Letters then digits, such as `mp3`: the digit the box could take, if it is 1 to 3.
fn digit_token(token: &str) -> Option<(&str, usize)> {
    let split = token.find(|c: char| c.is_ascii_digit())?;
    let (letters, digits) = token.split_at(split);
    let ok = !letters.is_empty()
        && letters.bytes().all(|b| b.is_ascii_lowercase())
        && digits.bytes().all(|b| b.is_ascii_digit());
    let d = usize::from(digits.as_bytes()[0] - b'0');
    (ok && (1..=BOX).contains(&d)).then_some((letters, d))
}

/// What is typed and what the boxes are asked for.
struct Text<'a> {
    table: &'a Table,
    completer: &'a Completer,
    codes: &'a HashMap<Vec<String>, usize>,
    longest_code: usize,
}

/// What the calls showed besides the keys they save.
#[derive(Default)]
struct Seen {
    times: Vec<Duration>,
    calls: usize,
    /// Calls where the box with the learned counts offers something else than the table's.
    differ: usize,
    /// Words that box offered which the table box never offers for the same start.
    new_offers: usize,
    new_words: HashSet<String>,
    /// Per start, every word the table box can offer.
    table_words: HashMap<String, HashSet<String>>,
}

impl Text<'_> {
    /// The boxes for `prefix` after `context`: the table's, then with `personal` the one that
    /// reads the learned counts too. The last box is the one timed.
    fn boxes(
        &self,
        personal: Option<&Personal>,
        context: &[&str],
        prefix: &str,
        seen: &mut Seen,
    ) -> Vec<Vec<String>> {
        let style = ToneStyle::New;
        let t = Instant::now();
        let table_box = self
            .completer
            .complete(self.table, context, prefix, prefix, BOX, style);
        let Some(personal) = personal else {
            seen.times.push(t.elapsed());
            seen.calls += 1;
            return vec![table_box];
        };
        let t = Instant::now();
        let learned = self
            .completer
            .complete_learned(personal, context, prefix, prefix, BOX, style);
        seen.times.push(t.elapsed());
        seen.calls += 1;
        if learned != table_box {
            seen.differ += 1;
            let known = seen
                .table_words
                .entry(prefix.to_lowercase())
                .or_insert_with_key(|start| {
                    self.completer
                        .complete(self.table, &[], start, start, EVERY, style)
                        .into_iter()
                        .collect()
                });
            for word in &learned {
                let word = word.to_lowercase();
                if !known.contains(&word) {
                    seen.new_offers += 1;
                    seen.new_words.insert(word);
                }
            }
        }
        vec![table_box, learned]
    }

    /// Types one run, adding its keys to `keys`, one entry per box.
    fn type_run(
        &self,
        personal: Option<&Personal>,
        plain: &[String],
        truth: &[String],
        keys: &mut [Keys],
        seen: &mut Seen,
    ) {
        let mut typing = match personal {
            Some(personal) => Typing::with_personal(personal),
            None => Typing::new(self.table),
        };
        let mut i = 0;
        while i < plain.len() {
            // A code that spells several words is typed as the code.
            let group = (2..=self.longest_code.min(plain.len() - i))
                .rev()
                .find_map(|n| self.codes.get(&truth[i..i + n]).map(|&c| (n, c)));
            if let Some((n, code_keys)) = group {
                for (j, p) in plain[i..i + n].iter().enumerate() {
                    let cost = if j == 0 { code_keys + 1 } else { 0 };
                    for k in keys.iter_mut() {
                        k.base += cost;
                        k.tab += cost;
                        k.digits += cost;
                        k.words += 1;
                    }
                    typing.push(p);
                }
                i += n;
                continue;
            }
            let (word, want) = (&plain[i], &truth[i]);
            let letters: Vec<char> = word.chars().collect();
            let code = self.codes.get(std::slice::from_ref(want)).copied();
            let base = code.map_or(letters.len(), |c| c.min(letters.len())) + 1;
            let shown = typing.guess(ToneStyle::New);
            let context: Vec<&str> = shown.iter().map(String::as_str).collect();
            let mut best = vec![(base, base); keys.len()];
            for typed in 1..letters.len() {
                let prefix: String = letters[..typed].iter().collect();
                let offered = self.boxes(personal, &context, &prefix, seen);
                if typed <= GLANCES {
                    for ((tab, digits), offered) in best.iter_mut().zip(&offered) {
                        if offered.first() == Some(want) {
                            *tab = (*tab).min(typed + 1);
                        }
                        if offered.contains(want) {
                            *digits = (*digits).min(typed + 1);
                        }
                    }
                }
            }
            for (k, (tab, digits)) in keys.iter_mut().zip(best) {
                k.words += 1;
                k.base += base;
                k.tab += tab;
                k.digits += digits;
            }
            typing.push(word);
            i += 1;
        }
    }
}

/// The boxes `--phrases` scores.
const TODAY: usize = 0;
const SECOND: usize = 1;
const FIRST: usize = 2;
const PHRASE_BOXES: usize = 3;
const NEVER: usize = usize::MAX / 2;

/// The fewest keys for one word of a run in each box: alone, or as the first word of a phrase
/// that also pays for the next word. A code of several words is `alone` at its first word.
#[derive(Clone, Copy)]
struct Ways {
    words: usize,
    base: usize,
    alone: [(usize, usize); PHRASE_BOXES],
    pair: [(usize, usize); PHRASE_BOXES],
}

#[derive(Default)]
struct Phrases {
    /// Glances where a phrase showed, where its first word was the word wanted, and where its
    /// second word was the next word too.
    shown: usize,
    first_right: usize,
    both_right: usize,
    glances: usize,
    /// Phrase picks of the typist using Tab and digits, per box.
    picks: [usize; PHRASE_BOXES],
    /// Keys of the typist using Tab and digits in box B when no phrase is ever picked: what the
    /// slot the phrase takes costs.
    second_alone: usize,
}

impl Text<'_> {
    /// Types one run with phrases at `share`, adding the fewest keys per box to `keys`.
    fn type_run_phrases(
        &self,
        share: f64,
        plain: &[String],
        truth: &[String],
        keys: &mut [Keys],
        phrases: &mut Phrases,
    ) {
        let style = ToneStyle::New;
        let mut typing = Typing::new(self.table);
        let mut ways: Vec<Ways> = Vec::with_capacity(plain.len());
        let mut i = 0;
        while i < plain.len() {
            let group = (2..=self.longest_code.min(plain.len() - i))
                .rev()
                .find_map(|n| self.codes.get(&truth[i..i + n]).map(|&c| (n, c)));
            if let Some((n, code_keys)) = group {
                let cost = code_keys + 1;
                ways.push(Ways {
                    words: n,
                    base: cost,
                    alone: [(cost, cost); PHRASE_BOXES],
                    pair: [(NEVER, NEVER); PHRASE_BOXES],
                });
                for p in &plain[i..i + n] {
                    typing.push(p);
                }
                i += n;
                continue;
            }
            let (word, want) = (&plain[i], &truth[i]);
            let letters: Vec<char> = word.chars().collect();
            let code = self.codes.get(std::slice::from_ref(want)).copied();
            let base = code.map_or(letters.len(), |c| c.min(letters.len())) + 1;
            let shown = typing.guess(style);
            let context: Vec<&str> = shown.iter().map(String::as_str).collect();
            let mut way = Ways {
                words: 1,
                base,
                alone: [(base, base); PHRASE_BOXES],
                pair: [(NEVER, NEVER); PHRASE_BOXES],
            };
            for typed in 1..letters.len().min(GLANCES + 1) {
                let prefix: String = letters[..typed].iter().collect();
                let offered = self
                    .completer
                    .complete(self.table, &context, &prefix, &prefix, BOX, style);
                let cost = typed + 1;
                let top = offered.first() == Some(want);
                let second = offered.get(1) == Some(want);
                let today = &mut way.alone[TODAY];
                if top {
                    today.0 = today.0.min(cost);
                }
                if offered.contains(want) {
                    today.1 = today.1.min(cost);
                }
                let next = offered
                    .first()
                    .and_then(|w| self.completer.follower(self.table, &context, w))
                    .filter(|&(_, s)| s >= share);
                phrases.glances += 1;
                let Some((next, _)) = next else {
                    for b in [SECOND, FIRST] {
                        if top {
                            way.alone[b].0 = way.alone[b].0.min(cost);
                        }
                        if offered.contains(want) {
                            way.alone[b].1 = way.alone[b].1.min(cost);
                        }
                    }
                    continue;
                };
                let both = top && truth.get(i + 1) == Some(&next);
                phrases.shown += 1;
                phrases.first_right += usize::from(top);
                phrases.both_right += usize::from(both);
                // B: the word, the phrase, the second word. Tab still takes the word.
                if top {
                    way.alone[SECOND].0 = way.alone[SECOND].0.min(cost);
                }
                if top || second {
                    way.alone[SECOND].1 = way.alone[SECOND].1.min(cost);
                }
                if both {
                    way.pair[SECOND].1 = way.pair[SECOND].1.min(cost);
                }
                // A: the phrase, the word, the second word. Tab takes the phrase.
                if top || second {
                    way.alone[FIRST].1 = way.alone[FIRST].1.min(cost);
                }
                if both {
                    way.pair[FIRST].0 = way.pair[FIRST].0.min(cost);
                    way.pair[FIRST].1 = way.pair[FIRST].1.min(cost);
                }
            }
            ways.push(way);
            typing.push(word);
            i += 1;
        }
        for (b, k) in keys.iter_mut().enumerate() {
            let tab = fewest(&ways, |w| (w.alone[b].0, w.pair[b].0));
            let digits = fewest(&ways, |w| (w.alone[b].1, w.pair[b].1));
            k.words += ways.iter().map(|w| w.words).sum::<usize>();
            k.base += ways.iter().map(|w| w.base).sum::<usize>();
            k.tab += tab.0;
            k.digits += digits.0;
            phrases.picks[b] += digits.1;
        }
        phrases.second_alone += fewest(&ways, |w| (w.alone[SECOND].1, NEVER)).0;
    }
}

/// The fewest keys for a run and the phrase picks that takes, with `cost` giving a word's keys
/// alone and as the first word of a phrase. A phrase needs a single word after it.
fn fewest(ways: &[Ways], cost: impl Fn(&Ways) -> (usize, usize)) -> (usize, usize) {
    let mut best = vec![(0, 0); ways.len() + 2];
    for i in (0..ways.len()).rev() {
        let (alone, pair) = cost(&ways[i]);
        let one = (alone + best[i + 1].0, best[i + 1].1);
        let two = (pair + best[i + 2].0, best[i + 2].1 + 1);
        let single_next = ways.get(i + 1).is_some_and(|w| w.words == 1);
        best[i] = if single_next && ways[i].words == 1 && two.0 < one.0 {
            two
        } else {
            one
        };
    }
    best[0]
}

fn phrases_main(text: &Text, share: f64, runs: &[Vec<String>], truth: &[Vec<String>]) {
    let mut keys: Vec<Keys> = (0..PHRASE_BOXES).map(|_| Keys::default()).collect();
    let mut phrases = Phrases::default();
    for (plain, truth) in runs.iter().zip(truth) {
        text.type_run_phrases(share, plain, truth, &mut keys, &mut phrases);
    }
    let base = keys[TODAY].base;
    let saved = |k: usize| 100.0 * (base - k) as f64 / base as f64;
    for (name, b) in [
        ("today", TODAY),
        ("B, phrase second", SECOND),
        ("A, phrase first", FIRST),
    ] {
        println!(
            "{name}: words {}  keys {}  Tab saves {:.2}%  Tab or digit saves {:.2}%  phrase picks {}",
            keys[b].words,
            keys[b].base,
            saved(keys[b].tab),
            saved(keys[b].digits),
            phrases.picks[b]
        );
    }
    println!(
        "share {share}: a phrase shows at {} of {} glances; its first word is the word wanted at \
         {}, and then its second word is right at {} ({:.1}%)",
        phrases.shown,
        phrases.glances,
        phrases.first_right,
        phrases.both_right,
        100.0 * phrases.both_right as f64 / phrases.first_right.max(1) as f64
    );
    println!(
        "B with no phrase picked: Tab or digit saves {:.2}%",
        saved(phrases.second_alone)
    );
}

/// Which words of a run teach the dictionary.
#[derive(Clone, Copy, PartialEq)]
enum Learns {
    Every,
    /// A word with a mark, and a word without one that nothing knows, once.
    Marked,
    /// As `Marked`, and a word without marks the table lacks every time it is meant.
    Meant,
    /// As `Marked`, and a word without marks every time while the dictionary alone knows it.
    Counted,
}

struct Learner<'t> {
    table: &'t Table,
    learns: Learns,
    left_alone: HashMap<String, usize>,
    learned: usize,
    read: usize,
}

impl<'t> Learner<'t> {
    fn new(table: &'t Table, learns: Learns) -> Learner<'t> {
        Learner {
            table,
            learns,
            left_alone: HashMap::new(),
            learned: 0,
            read: 0,
        }
    }

    /// Teaches `personal` a run. Gives which of its words were learned.
    fn learn(&mut self, personal: &mut Personal, plain: &[String], truth: &[String]) -> Vec<bool> {
        let unknown = |typing: Typing, word: &str| {
            Run::new(typing, RAW_CONFIDENCE)
                .fixing(Some(FIX_MARGIN))
                .may_fix(word)
        };
        let mut written = Vec::with_capacity(truth.len());
        for (p, w) in plain.iter().zip(truth) {
            let right = match self.learns {
                Learns::Every => true,
                _ if p != w => true,
                Learns::Marked => unknown(Typing::with_personal(personal), w) && self.meant(w),
                Learns::Meant => unknown(Typing::new(self.table), w) && self.meant(w),
                Learns::Counted => {
                    Run::new(Typing::with_personal(personal), RAW_CONFIDENCE).learned_only(w)
                        || (unknown(Typing::with_personal(personal), w) && self.meant(w))
                }
            };
            written.push(right.then_some(w.as_str()));
        }
        self.read += written.len();
        self.learned += written.iter().flatten().count();
        personal.learn(&written);
        written.iter().map(Option::is_some).collect()
    }

    /// Counts a word that could be meant as typed; true once it was typed often enough. Unless
    /// with `Meant`, the count starts again, as the word is then learned and known.
    fn meant(&mut self, word: &str) -> bool {
        if !(2..=10).contains(&word.len()) || !word.bytes().all(|b| b.is_ascii_alphabetic()) {
            return false;
        }
        let word = word.to_lowercase();
        let count = self.left_alone.entry(word.clone()).or_default();
        *count += 1;
        let meant = *count >= MEANT_AFTER;
        if meant && self.learns != Learns::Meant {
            self.left_alone.remove(&word);
        }
        meant
    }
}

/// What follows `--learned MODE`: nothing, or `--fade CAP` with `--from WEIGHT`, `--probe`,
/// `--only-new`, `--library` and `--samples N`.
fn fade_options(args: &[String]) -> Result<Option<fade_run::Options>, Box<dyn std::error::Error>> {
    let mut options = fade_run::Options {
        cap: 0,
        from: 0,
        probe: false,
        only_new: false,
        samples: 30,
        library: false,
    };
    let mut fade = false;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let mut number = || rest.next().ok_or(format!("{arg} takes a number"));
        match arg.as_str() {
            "--fade" => {
                options.cap = number()?.parse()?;
                fade = true;
            }
            "--from" => options.from = number()?.parse()?,
            "--samples" => {
                options.samples = number()?.parse()?;
                if !(1..=1000).contains(&options.samples) {
                    return Err("--samples takes 1 to 1000".into());
                }
            }
            "--probe" => options.probe = true,
            "--only-new" => options.only_new = true,
            "--library" => options.library = true,
            _ => return Err(format!("{arg} is not an option of --learned").into()),
        }
    }
    if !fade && !args.is_empty() {
        return Err("--from, --probe, --only-new, --library and --samples go with --fade".into());
    }
    if options.library && !options.only_new {
        return Err(
            "the library fades only the words the table lacks: --library needs --only-new".into(),
        );
    }
    Ok(fade.then_some(options))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut share = None;
    let (table, runs, truth, codes, raw, learned) = match &args[..] {
        [t, r, u, c] => (t, r, u, c, None, None),
        [t, r, u, c, flag, s] if flag == "--phrases" => {
            share = Some(s.parse::<f64>()?);
            (t, r, u, c, None, None)
        }
        [t, r, u, c, flag, mode, ..] if flag == "--learned" => {
            (t, r, u, c, None, Some(mode.as_str()))
        }
        [t, r, u, c, raw] => (t, r, u, c, Some(raw), None),
        _ => {
            return Err("usage: completion_eval TABLE RUNS TRUTH CODES \
                        [RAWTEST | --learned empty|folds|order [--fade CAP [--from WEIGHT] \
                        [--probe] [--only-new [--library]] [--samples N]] | --phrases SHARE]"
                .into());
        }
    };
    let table = Table::open(table)?;
    let (runs, truth, codes) = (read_runs(runs)?, read_runs(truth)?, read_codes(codes)?);
    if runs.len() != truth.len() || runs.iter().zip(&truth).any(|(r, t)| r.len() != t.len()) {
        return Err("RUNS and TRUTH must hold the same runs, word for word".into());
    }
    let start = Instant::now();
    let completer = Completer::new(&table);
    let built = start.elapsed();
    let text = Text {
        table: &table,
        completer: &completer,
        codes: &codes,
        longest_code: codes.keys().map(Vec::len).max().unwrap_or(1),
    };
    if let Some(share) = share {
        phrases_main(&text, share, &runs, &truth);
        return Ok(());
    }
    let mut seen = Seen::default();
    let mut keys = vec![Keys::default()];
    let (learned, learns) = match learned.and_then(|mode| mode.split_once('-')) {
        Some((mode @ ("folds" | "order"), "marked")) => (Some(mode), Learns::Marked),
        Some((mode @ ("folds" | "order"), "meant")) => (Some(mode), Learns::Meant),
        Some((mode @ ("folds" | "order"), "counted")) => (Some(mode), Learns::Counted),
        Some(_) => {
            return Err(
                "--learned takes empty, or folds or order with -marked, -meant or -counted".into(),
            );
        }
        None => (learned, Learns::Every),
    };
    if let Some(options) = fade_options(args.get(6..).unwrap_or_default())? {
        if learned != Some("order") {
            return Err("--fade goes with --learned order".into());
        }
        return fade_run::run(&text, &runs, &truth, learns, &options);
    }
    let (mut words_learned, mut words_read) = (0, 0);
    match learned {
        None => {
            for (plain, truth) in runs.iter().zip(&truth) {
                text.type_run(None, plain, truth, &mut keys, &mut seen);
            }
        }
        Some("empty") => {
            keys.push(Keys::default());
            let personal = Personal::new(&table);
            for (plain, truth) in runs.iter().zip(&truth) {
                text.type_run(Some(&personal), plain, truth, &mut keys, &mut seen);
            }
        }
        Some("folds") => {
            keys.push(Keys::default());
            let size = runs.len() / FOLDS + 1;
            for f in 0..FOLDS {
                let (lo, hi) = ((f * size).min(runs.len()), ((f + 1) * size).min(runs.len()));
                let mut personal = Personal::new(&table);
                let mut learner = Learner::new(&table, learns);
                for k in (0..lo).chain(hi..runs.len()) {
                    learner.learn(&mut personal, &runs[k], &truth[k]);
                }
                words_learned += learner.learned;
                words_read += learner.read;
                for (plain, truth) in runs[lo..hi].iter().zip(&truth[lo..hi]) {
                    text.type_run(Some(&personal), plain, truth, &mut keys, &mut seen);
                }
            }
        }
        Some("order") => {
            keys.push(Keys::default());
            let mut personal = Personal::new(&table);
            let mut learner = Learner::new(&table, learns);
            for (plain, truth) in runs.iter().zip(&truth) {
                text.type_run(Some(&personal), plain, truth, &mut keys, &mut seen);
                learner.learn(&mut personal, plain, truth);
            }
            words_learned = learner.learned;
            words_read = learner.read;
        }
        Some(_) => return Err("--learned takes empty, folds or order".into()),
    }
    let k = &keys[0];
    let saved = |keys: usize| 100.0 * (k.base - keys) as f64 / k.base as f64;
    println!(
        "words {}  keys {}  Tab saves {:.2}%  Tab or digit saves {:.2}%  digits add {:.2} points",
        k.words,
        k.base,
        saved(k.tab),
        saved(k.digits),
        saved(k.digits) - saved(k.tab)
    );
    if let Some(b) = keys.get(1) {
        println!(
            "with the learned counts: Tab saves {:.2}%  Tab or digit saves {:.2}%  \
             ({} and {} keys against {} and {})",
            saved(b.tab),
            saved(b.digits),
            b.tab,
            b.digits,
            k.tab,
            k.digits
        );
        println!(
            "calls {}, the two boxes differ in {}; words only the learned counts offer: {} offers \
             of {} words",
            seen.calls,
            seen.differ,
            seen.new_offers,
            seen.new_words.len()
        );
        println!("learned {words_learned} of {words_read} words read");
    }
    let times = &mut seen.times;
    if let Some(raw) = raw {
        let (mut tokens, mut wrong) = (0, 0);
        for token in std::fs::read_to_string(raw)?.split_whitespace() {
            let token = token
                .trim_matches(|c: char| !c.is_alphanumeric())
                .to_lowercase();
            let Some((letters, d)) = digit_token(&token) else {
                continue;
            };
            tokens += 1;
            wrong += usize::from(
                completer
                    .complete(&table, &[], letters, letters, BOX, ToneStyle::New)
                    .len()
                    >= d,
            );
        }
        let gain = 100.0 * (k.tab as f64 - k.digits as f64 - (WRONG_PICK_KEYS * wrong) as f64)
            / k.base as f64;
        println!(
            "letter+digit tokens {tokens}, taken by the box {wrong}; digits add {gain:.2} points after wrong picks"
        );
    }
    let first = times[0];
    times.sort();
    println!(
        "built in {:.1} ms; calls {}, first {:.3} ms, p50 {:.3} ms, p95 {:.3} ms, p99 {:.3} ms, \
         max {:.3} ms",
        built.as_secs_f64() * 1e3,
        times.len(),
        first.as_secs_f64() * 1e3,
        percentile(times, 0.5),
        percentile(times, 0.95),
        percentile(times, 0.99),
        times[times.len() - 1].as_secs_f64() * 1e3
    );
    Ok(())
}
