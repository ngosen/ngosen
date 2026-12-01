//! Showing the keys as pressed while a word is typed, when the table expects a word spelled by them.
//!
//! usage: cargo run --release --example raw_prefix_eval TABLE READINGS
//! READINGS comes from `research.mixed_readings` with a driver that prints what the core shows after
//! each key. At each key where that differs from the keys pressed (`tes` shown as `té`), the rule
//! shows the keys when `Completer::raw_share` after the two words shown before reaches a threshold.
//! The word-end decision is today's: the raw reading when `Choices::takes_raw` at 0.99 says so.
//! Prints, for today and each threshold: English words (typed as written, composed into something
//! else on the way) by when they first show as typed; Vietnamese words shown as keys at some key;
//! changes to text already shown, each a delete and retype in an app without preedit; words whose
//! display switches between keys and composed text more than once; and English word types whose
//! keys compose a Vietnamese word the table knows.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use timsen::{Completer, Table, ToneStyle, Typing};

const THRESHOLDS: [f64; 3] = [0.9, 0.99, 0.999];
const END_THRESHOLD: f64 = 0.99;
const LISTED: usize = 20;
const LISTED_TYPES: usize = 30;

struct Reading {
    truth: String,
    interpreted: String,
    raw: String,
    /// What the core shows after each key.
    shown: Vec<String>,
}

fn read_runs(path: &str) -> std::io::Result<Vec<Vec<Reading>>> {
    let text = std::fs::read_to_string(path)?;
    let mut runs = vec![Vec::new()];
    for line in text.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() < 3 {
            runs.push(Vec::new());
            continue;
        }
        runs.last_mut().unwrap().push(Reading {
            truth: f[0].to_string(),
            interpreted: f[1].to_string(),
            raw: f[2].to_string(),
            shown: f[3..].iter().map(|s| s.to_string()).collect(),
        });
    }
    Ok(runs)
}

/// Changes to text already on screen: a step that does not only add letters at the end.
fn changes(seq: &[&str]) -> usize {
    seq.windows(2).filter(|w| !w[1].starts_with(w[0])).count()
}

/// Times the display switches between the keys and the composed text, at the keys where the two
/// differ and at the word's end.
fn flips(sources: &[bool]) -> usize {
    sources.windows(2).filter(|w| w[0] != w[1]).count()
}

#[derive(Default)]
struct When {
    first: usize,
    later: usize,
    end: usize,
    never: usize,
}

#[derive(Default)]
struct Tally {
    english: When,
    english_wrong_today: When,
    vietnamese_raw: usize,
    vietnamese_raw_words: HashMap<String, usize>,
    changes: usize,
    flipping: usize,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [table, readings] = &args[..] else {
        return Err("usage: raw_prefix_eval TABLE READINGS".into());
    };
    let table = Table::open(table)?;
    let completer = Completer::new(&table);
    let runs = read_runs(readings)?;
    // Today first, then one per threshold.
    let mut tallies: Vec<Tally> = (0..=THRESHOLDS.len()).map(|_| Tally::default()).collect();
    let (mut words, mut english, mut vietnamese, mut odd) = (0, 0, 0, 0);
    let mut types: HashMap<(String, String), (usize, usize)> = HashMap::new();
    let mut times: Vec<Duration> = Vec::new();
    for run in runs.iter().filter(|r| !r.is_empty()) {
        let mut typing = Typing::new(&table);
        let mut decided: Vec<String> = Vec::new();
        for r in run {
            words += 1;
            let keys: Vec<char> = r.raw.chars().collect();
            let context: Vec<&str> = decided.iter().map(String::as_str).collect();
            // The keys pressed so far and the share of words they spell, where the core shows
            // something else.
            let mut steps: Vec<(String, &str, Option<f64>)> = Vec::new();
            if r.shown.len() == keys.len() {
                for (k, shown) in r.shown.iter().enumerate() {
                    let pressed: String = keys[..=k].iter().collect();
                    let share = if *shown != pressed {
                        let t = Instant::now();
                        let s = completer.raw_share(&table, &context, shown, &pressed);
                        times.push(t.elapsed());
                        Some(s.unwrap_or(0.0))
                    } else {
                        None
                    };
                    steps.push((pressed, shown, share));
                }
            } else {
                odd += 1;
            }
            typing.push_either(&r.interpreted, &r.raw);
            let choice = typing.choices(1, false, ToneStyle::New).pop().unwrap();
            let end_raw = r.interpreted != r.raw && choice.takes_raw(&r.raw, END_THRESHOLD);
            let end = if end_raw { &r.raw } else { &r.interpreted };
            let is_english = r.truth == r.raw && steps.iter().any(|s| s.2.is_some());
            let is_vietnamese = r.truth != r.raw && r.interpreted == r.truth;
            english += usize::from(is_english);
            vietnamese += usize::from(is_vietnamese);
            if r.truth == r.raw && r.interpreted != r.truth && !r.interpreted.is_ascii() {
                let both_known = choice.spellings.len() >= 2;
                if both_known {
                    let t = types
                        .entry((r.truth.clone(), r.interpreted.clone()))
                        .or_default();
                    t.0 += 1;
                    t.1 += usize::from(*end == r.truth);
                }
            }
            for (i, tally) in tallies.iter_mut().enumerate() {
                // Whether each step shows the keys: never today.
                let raw_at: Vec<bool> = steps
                    .iter()
                    .map(|s| i > 0 && s.2.is_some_and(|share| share >= THRESHOLDS[i - 1]))
                    .collect();
                let mut seq: Vec<&str> = steps
                    .iter()
                    .zip(&raw_at)
                    .map(|(s, &raw)| if raw { s.0.as_str() } else { s.1 })
                    .collect();
                seq.push(end);
                tally.changes += changes(&seq);
                let mut sources: Vec<bool> = steps
                    .iter()
                    .zip(&raw_at)
                    .filter(|(s, _)| s.2.is_some())
                    .map(|(_, &raw)| raw)
                    .collect();
                if r.interpreted != r.raw {
                    sources.push(end_raw);
                }
                tally.flipping += usize::from(flips(&sources) > 1);
                if is_english {
                    let first = steps.iter().position(|s| s.2.is_some()).unwrap();
                    let when = if raw_at[first] {
                        0
                    } else if raw_at.iter().any(|&r| r) {
                        1
                    } else if *end == r.raw {
                        2
                    } else {
                        3
                    };
                    for w in [&mut tally.english]
                        .into_iter()
                        .chain((r.interpreted != r.truth).then_some(&mut tally.english_wrong_today))
                    {
                        match when {
                            0 => w.first += 1,
                            1 => w.later += 1,
                            2 => w.end += 1,
                            _ => w.never += 1,
                        }
                    }
                }
                if is_vietnamese && raw_at.iter().any(|&r| r) {
                    tally.vietnamese_raw += 1;
                    *tally
                        .vietnamese_raw_words
                        .entry(r.truth.clone())
                        .or_default() += 1;
                }
            }
            decided.push(end.clone());
        }
    }
    println!(
        "{words} words; English composed on the way {english}; Vietnamese needing marks {vietnamese}; \
         per-key readings missing or of another length {odd}"
    );
    for (i, t) in tallies.iter().enumerate() {
        let label = if i == 0 {
            "today".to_string()
        } else {
            format!(">= {}", THRESHOLDS[i - 1])
        };
        let w = |w: &When| format!("{} / {} / {} / {}", w.first, w.later, w.end, w.never);
        println!(
            "  {label}: English first key / later / end / never {}; of those wrong at the end today {}; \
             Vietnamese shown as keys {}; changes per 1,000 words {:.1}; words flipping more than once {}",
            w(&t.english),
            w(&t.english_wrong_today),
            t.vietnamese_raw,
            1000.0 * t.changes as f64 / words as f64,
            t.flipping
        );
        if i > 0 {
            let mut top: Vec<_> = t.vietnamese_raw_words.iter().collect();
            top.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
            let top: Vec<String> = top
                .iter()
                .take(LISTED)
                .map(|(w, n)| format!("{w}×{n}"))
                .collect();
            println!("    Vietnamese shown as keys: {}", top.join(", "));
        }
    }
    let mut top: Vec<_> = types.iter().collect();
    top.sort_by(|a, b| b.1.0.cmp(&a.1.0).then(a.0.cmp(b.0)));
    let listed: Vec<String> = top
        .iter()
        .take(LISTED_TYPES)
        .map(|((truth, read), (n, right))| format!("{truth}→{read}×{n} ({right} right)"))
        .collect();
    println!(
        "English word types whose keys compose a Vietnamese word the table knows: {}",
        types.len()
    );
    println!("  {}", listed.join(", "));
    times.sort();
    if !times.is_empty() {
        let at = |p: f64| times[((times.len() - 1) as f64 * p) as usize].as_secs_f64() * 1e3;
        println!(
            "raw_share calls {}, p50 {:.3} ms, p99 {:.3} ms, max {:.3} ms",
            times.len(),
            at(0.5),
            at(0.99),
            at(1.0)
        );
    }
    Ok(())
}
