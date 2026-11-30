//! Keys a word-suggestion box saves, against typing without marks plus chat shorthand codes.
//!
//! usage: cargo run --release --example completion_eval TABLE RUNS TRUTH CODES [RAWTEST]
//! RUNS and TRUTH come from `research.crosscheck`; CODES is Ngó Sen's `chat-shorthand.tsv` (key, tab,
//! expansion). The typist types letters without marks and glances at the box after the first, second
//! and third letter; the context is the words restoring has shown. Picking a word costs one key
//! (Tab for the first, a digit for the second or third) and adds its space. Every word costs its
//! letters plus one key for the space or punctuation after it, or a code's keys plus one when a
//! code spells it. With RAWTEST, tokens of letters then a digit (`q3`) whose digit the box would take
//! for a pick are counted as wrong picks. Every call is timed, at every letter of every word.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use timsen::{Completer, Table, ToneStyle, Typing};

const GLANCES: usize = 3;
const BOX: usize = 3;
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

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (table, runs, truth, codes, raw) = match &args[..] {
        [t, r, u, c] => (t, r, u, c, None),
        [t, r, u, c, raw] => (t, r, u, c, Some(raw)),
        _ => return Err("usage: completion_eval TABLE RUNS TRUTH CODES [RAWTEST]".into()),
    };
    let table = Table::open(table)?;
    let (runs, truth, codes) = (read_runs(runs)?, read_runs(truth)?, read_codes(codes)?);
    let longest_code = codes.keys().map(Vec::len).max().unwrap_or(1);
    let start = Instant::now();
    let completer = Completer::new(&table);
    let built = start.elapsed();
    let mut times = Vec::new();
    let mut k = Keys::default();
    for (plain, truth) in runs.iter().zip(&truth) {
        let mut typing = Typing::new(&table);
        let mut i = 0;
        while i < plain.len() {
            // A code that spells several words is typed as the code.
            let group = (2..=longest_code.min(plain.len() - i))
                .rev()
                .find_map(|n| codes.get(&truth[i..i + n]).map(|&c| (n, c)));
            if let Some((n, keys)) = group {
                for (j, p) in plain[i..i + n].iter().enumerate() {
                    let cost = if j == 0 { keys + 1 } else { 0 };
                    k.base += cost;
                    k.tab += cost;
                    k.digits += cost;
                    k.words += 1;
                    typing.push(p);
                }
                i += n;
                continue;
            }
            let (word, want) = (&plain[i], &truth[i]);
            let letters: Vec<char> = word.chars().collect();
            let code = codes.get(std::slice::from_ref(want)).copied();
            let base = code.map_or(letters.len(), |c| c.min(letters.len())) + 1;
            let shown = typing.guess(ToneStyle::New);
            let context: Vec<&str> = shown.iter().map(String::as_str).collect();
            let (mut tab, mut digits) = (base, base);
            for typed in 1..letters.len() {
                let prefix: String = letters[..typed].iter().collect();
                let t = Instant::now();
                let offered =
                    completer.complete(&table, &context, &prefix, &prefix, BOX, ToneStyle::New);
                times.push(t.elapsed());
                if typed <= GLANCES {
                    if offered.first() == Some(want) {
                        tab = tab.min(typed + 1);
                    }
                    if offered.contains(want) {
                        digits = digits.min(typed + 1);
                    }
                }
            }
            k.words += 1;
            k.base += base;
            k.tab += tab;
            k.digits += digits;
            typing.push(word);
            i += 1;
        }
    }
    let saved = |keys: usize| 100.0 * (k.base - keys) as f64 / k.base as f64;
    println!(
        "words {}  keys {}  Tab saves {:.2}%  Tab or digit saves {:.2}%  digits add {:.2} points",
        k.words,
        k.base,
        saved(k.tab),
        saved(k.digits),
        saved(k.digits) - saved(k.tab)
    );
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
        "built in {:.1} ms; calls {}, first {:.3} ms, p50 {:.3} ms, p99 {:.3} ms, max {:.3} ms",
        built.as_secs_f64() * 1e3,
        times.len(),
        first.as_secs_f64() * 1e3,
        percentile(&times, 0.5),
        percentile(&times, 0.99),
        times[times.len() - 1].as_secs_f64() * 1e3
    );
    Ok(())
}
