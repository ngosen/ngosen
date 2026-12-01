//! Keys a word-suggestion box saves, against typing without marks plus chat shorthand codes.
//!
//! usage: cargo run --release --example completion_eval TABLE RUNS TRUTH CODES [RAWTEST]
//!        ... completion_eval TABLE RUNS TRUTH CODES --learned empty|folds|order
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
//! learns nothing and must give the table box's numbers twice.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use timsen::{Completer, Personal, Table, ToneStyle, Typing};

const GLANCES: usize = 3;
const BOX: usize = 3;
const FOLDS: usize = 5;
/// Enough to list every word the table box can offer for a start.
const EVERY: usize = 100_000;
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

fn learn(personal: &mut Personal, run: &[String]) {
    let written: Vec<Option<&str>> = run.iter().map(|w| Some(w.as_str())).collect();
    personal.learn(&written);
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (table, runs, truth, codes, raw, learned) = match &args[..] {
        [t, r, u, c] => (t, r, u, c, None, None),
        [t, r, u, c, flag, mode] if flag == "--learned" => (t, r, u, c, None, Some(mode.as_str())),
        [t, r, u, c, raw] => (t, r, u, c, Some(raw), None),
        _ => {
            return Err("usage: completion_eval TABLE RUNS TRUTH CODES \
                        [RAWTEST | --learned empty|folds|order]"
                .into());
        }
    };
    let table = Table::open(table)?;
    let (runs, truth, codes) = (read_runs(runs)?, read_runs(truth)?, read_codes(codes)?);
    let start = Instant::now();
    let completer = Completer::new(&table);
    let built = start.elapsed();
    let text = Text {
        table: &table,
        completer: &completer,
        codes: &codes,
        longest_code: codes.keys().map(Vec::len).max().unwrap_or(1),
    };
    let mut seen = Seen::default();
    let mut keys = vec![Keys::default()];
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
                for run in truth[..lo].iter().chain(&truth[hi..]) {
                    learn(&mut personal, run);
                }
                for (plain, truth) in runs[lo..hi].iter().zip(&truth[lo..hi]) {
                    text.type_run(Some(&personal), plain, truth, &mut keys, &mut seen);
                }
            }
        }
        Some("order") => {
            keys.push(Keys::default());
            let mut personal = Personal::new(&table);
            for (plain, truth) in runs.iter().zip(&truth) {
                text.type_run(Some(&personal), plain, truth, &mut keys, &mut seen);
                learn(&mut personal, truth);
            }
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
