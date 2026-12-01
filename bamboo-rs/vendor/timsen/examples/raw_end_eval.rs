//! Word-end decisions that agree with the keys shown while a word is typed.
//!
//! usage: cargo run --release --example raw_end_eval TABLE READINGS
//! READINGS as for `raw_prefix_eval`. Four policies, each word decided at its end and again while it
//! stays in `Run`'s window of later words, as `Run` does:
//! - today: no keys shown early; the raw reading whenever `Choices::takes_raw` at 0.99 says so;
//! - prefix: keys shown early when `Completer::raw_share` reaches 0.99, the word end as today;
//! - sticky (A): keys shown early as in prefix; the word end and later decisions keep what is shown
//!   unless the other reading wins with 0.99;
//! - share (B): keys shown early as in prefix; the word end shows the keys when the share of the
//!   whole keys against the whole composed word reaches 0.99; later decisions as in sticky;
//! - hysteresis (H): as sticky, but once the keys show at a key they stay at later keys unless the
//!   composed side wins with 0.99 (a share of 0.01 or less);
//! - hold (H2): as sticky, but once the keys show at a key they stay until the word ends.
//!
//! A crude word needs `SENSITIVE_CONFIDENCE` to be shown, either way and under each policy. Every
//! policy but share is checked against `Run` itself, word for word after every push: sticky,
//! hysteresis and hold with `Run::keeping_shown`, and a word whose last key showed the keys pushed
//! with `Run::push_either_keys`. Hysteresis calls `Completer::shows_keys` at each key.

use std::collections::HashMap;

use timsen::{Choices, Completer, Reach, Run, SENSITIVE_CONFIDENCE, Table, ToneStyle, Typing};

const THRESHOLD: f64 = 0.99;
/// `Run`'s window: the words after the last decided one that are weighed again.
const WINDOW: usize = 4;
/// Crude words, as `Choices::takes_raw` lists them.
const CRUDE: [&str; 4] = ["ass", "piss", "sex", "tits"];
const WATCHED: [&str; 6] = ["test", "is", "this", "room", "there", "too"];
const LISTED: usize = 20;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Policy {
    Today,
    Prefix,
    Sticky,
    Share,
    Hysteresis,
    Hold,
}
const POLICIES: [Policy; 6] = [
    Policy::Today,
    Policy::Prefix,
    Policy::Sticky,
    Policy::Share,
    Policy::Hysteresis,
    Policy::Hold,
];

struct Reading {
    truth: String,
    interpreted: String,
    raw: String,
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

fn needed(word: &str) -> f64 {
    if CRUDE.contains(&word) {
        THRESHOLD.max(SENSITIVE_CONFIDENCE)
    } else {
        THRESHOLD
    }
}

/// Whether `word` wins the choice with the confidence it needs.
fn wins(c: &Choices, word: &str) -> bool {
    c.takes_raw(word, THRESHOLD)
}

/// One word on screen under a policy: what it shows and every change to that.
struct Word {
    raw: bool,
    /// The display's source at each step where the two readings differ: keys or composed.
    sources: Vec<bool>,
    changes: usize,
    /// Switches while the keys are typed, before the word end.
    key_switches: usize,
    /// Whether the keys showed at each key where they differed from the core's text.
    key_sources: Vec<bool>,
    end_raw: bool,
    at_end: bool,
    revisits: usize,
}

impl Word {
    fn set(&mut self, raw: bool, differ: bool) {
        if differ && raw != self.raw {
            self.revisits += 1;
        }
        self.raw = raw;
        if differ {
            self.sources.push(raw);
        }
    }
}

#[derive(Default)]
struct Tally {
    english_end: usize,
    english_final: usize,
    vietnamese_end_wrong: HashMap<String, usize>,
    vietnamese_final_wrong: usize,
    changes: usize,
    flipping: usize,
    flipping_keys: usize,
    /// English words by when the keys first show: first differing key, later key, end, never.
    english_when: [usize; 4],
    vietnamese_keys: HashMap<String, usize>,
    revisited: usize,
    revisits: usize,
    watched: HashMap<&'static str, (usize, usize)>,
}

/// The display after each key, whether it shows the keys, and whether the keys and the core's text
/// differ there; the keys are shown early where the policy says so.
fn key_steps(
    policy: Policy,
    r: &Reading,
    completer: &Completer,
    table: &Table,
    context: &[&str],
) -> Vec<(String, bool, bool)> {
    let keys: Vec<char> = r.raw.chars().collect();
    if r.shown.len() != keys.len() {
        return Vec::new();
    }
    // Whether the keys showed at the last key where they differed from the core's text.
    let mut keeping = false;
    (r.shown.iter().enumerate())
        .map(|(k, shown)| {
            let pressed: String = keys[..=k].iter().collect();
            let differ = *shown != pressed;
            let share = || completer.raw_share(table, context, shown, &pressed);
            let early = differ
                && match policy {
                    Policy::Today => false,
                    Policy::Hold if keeping => true,
                    // Composed wins with the same confidence: the share is 1 - 0.99 or less.
                    Policy::Hysteresis => {
                        completer.shows_keys(table, context, shown, &pressed, keeping)
                    }
                    _ => share().is_some_and(|s| s >= needed(&pressed)),
                };
            if differ {
                keeping = early;
            }
            if early || !differ {
                (pressed, true, differ)
            } else {
                (shown.clone(), false, differ)
            }
        })
        .collect()
}

fn changes(seq: &[&str]) -> usize {
    seq.windows(2).filter(|w| !w[1].starts_with(w[0])).count()
}

/// Decides word `i` again from `c`, the choice with the words after it as context.
fn revisit(policy: Policy, w: &mut Word, r: &Reading, c: &Choices) {
    let differ = r.interpreted != r.raw;
    let raw = match policy {
        Policy::Today | Policy::Prefix => wins(c, &r.raw),
        Policy::Sticky | Policy::Share | Policy::Hysteresis | Policy::Hold => {
            if w.raw {
                !wins(c, &r.interpreted)
            } else {
                wins(c, &r.raw)
            }
        }
    };
    w.set(raw && differ, differ);
}

fn simulate(
    policy: Policy,
    run: &[Reading],
    table: &Table,
    completer: &Completer,
    check: bool,
    tally: &mut Tally,
) {
    let mut typing = Typing::new(table);
    let mut words: Vec<Word> = Vec::new();
    let keeping = matches!(policy, Policy::Sticky | Policy::Hysteresis | Policy::Hold);
    let mut real = check.then(|| Run::new(Typing::new(table), THRESHOLD).keeping_shown(keeping));
    let display = |words: &[Word], k: usize| {
        let r: &Reading = &run[k];
        if words[k].raw {
            r.raw.clone()
        } else {
            r.interpreted.clone()
        }
    };
    for (n, r) in run.iter().enumerate() {
        let context: Vec<String> = (0..n).map(|k| display(&words, k)).collect();
        let context: Vec<&str> = context.iter().map(String::as_str).collect();
        let steps = key_steps(policy, r, completer, table, &context);
        let differ = r.interpreted != r.raw;
        typing.push_either(&r.interpreted, &r.raw);
        // Only keys held by the rule count, as Ngó Sen pushes them: where the core shows the keys
        // itself, the word may still take marks.
        let last_raw = steps.last().is_some_and(|s| s.1 && s.2);
        let mut w = Word {
            raw: false,
            sources: steps.iter().filter(|s| s.2).map(|s| s.1).collect(),
            changes: 0,
            key_switches: 0,
            key_sources: Vec::new(),
            end_raw: false,
            at_end: false,
            revisits: 0,
        };
        // The word's first decision, at its end.
        let live = (n + 1).saturating_sub(WINDOW);
        if n + 1 > WINDOW {
            let c = typing.choices(WINDOW + 1, false, ToneStyle::New);
            let j = n - WINDOW;
            revisit(policy, &mut words[j], &run[j], &c[0]);
        }
        let choices = typing.choices(n + 1 - live, false, ToneStyle::New);
        let mine = choices.last().unwrap();
        let raw = differ
            && match policy {
                Policy::Today | Policy::Prefix => wins(mine, &r.raw),
                Policy::Sticky | Policy::Hysteresis | Policy::Hold => {
                    if last_raw {
                        !wins(mine, &r.interpreted)
                    } else {
                        wins(mine, &r.raw)
                    }
                }
                Policy::Share => completer
                    .raw_share(table, &context, &r.interpreted, &r.raw)
                    .is_some_and(|s| s >= needed(&r.raw)),
            };
        w.key_switches = w.sources.windows(2).filter(|p| p[0] != p[1]).count();
        w.key_sources = w.sources.clone();
        w.end_raw = raw;
        w.raw = raw;
        if differ {
            w.sources.push(raw);
        }
        let mut seq: Vec<&str> = steps.iter().map(|s| s.0.as_str()).collect();
        let end = if raw { &r.raw } else { &r.interpreted };
        seq.push(end);
        w.changes = changes(&seq);
        w.at_end = *end == r.truth;
        for k in live..n {
            revisit(policy, &mut words[k], &run[k], &choices[k - live]);
        }
        words.push(w);
        if let Some(real) = real.as_mut() {
            if policy != Policy::Today && last_raw {
                real.push_either_keys(&r.interpreted, &r.raw);
            } else {
                real.push_either(&r.interpreted, &r.raw);
            }
            if let Some(c) = real.change(false, Reach::Run, ToneStyle::New) {
                assert!(real.apply(&c));
            }
            let mine: Vec<String> = (0..=n).map(|k| display(&words, k)).collect();
            assert_eq!(
                real.shown(),
                mine.as_slice(),
                "{policy:?} against Run, word {n}"
            );
        }
    }
    // The run ends: the words still in the window are decided once more.
    let n = run.len();
    let live = n.saturating_sub(WINDOW);
    let choices = typing.choices(n - live, true, ToneStyle::New);
    for k in live..n {
        revisit(policy, &mut words[k], &run[k], &choices[k - live]);
    }
    if let Some(real) = real.as_mut() {
        if let Some(c) = real.change(true, Reach::Run, ToneStyle::New) {
            assert!(real.apply(&c));
        }
        let mine: Vec<String> = (0..n).map(|k| display(&words, k)).collect();
        assert_eq!(
            real.shown(),
            mine.as_slice(),
            "{policy:?} against Run, run end"
        );
    }
    for (r, w) in run.iter().zip(&words) {
        let keys: Vec<char> = r.raw.chars().collect();
        let english = r.truth == r.raw
            && (r.shown.iter().enumerate()).any(|(k, s)| {
                keys.get(..=k)
                    .is_some_and(|p| *s != p.iter().collect::<String>())
            });
        let vietnamese = r.truth != r.raw && r.interpreted == r.truth;
        let fin = if w.raw { &r.raw } else { &r.interpreted };
        if english {
            tally.english_end += usize::from(w.at_end);
            tally.english_final += usize::from(*fin == r.truth);
            let when = if w.key_sources.first() == Some(&true) {
                0
            } else if w.key_sources.contains(&true) {
                1
            } else if w.end_raw {
                2
            } else {
                3
            };
            tally.english_when[when] += 1;
            if let Some(&t) = WATCHED.iter().find(|&&t| t == r.truth) {
                let e = tally.watched.entry(t).or_default();
                e.0 += 1;
                e.1 += usize::from(w.at_end);
            }
        }
        if vietnamese {
            if w.key_sources.contains(&true) {
                *tally.vietnamese_keys.entry(r.truth.clone()).or_default() += 1;
            }
            if !w.at_end {
                *tally
                    .vietnamese_end_wrong
                    .entry(r.truth.clone())
                    .or_default() += 1;
            }
            tally.vietnamese_final_wrong += usize::from(*fin != r.truth);
        }
        tally.changes += w.changes + w.revisits;
        tally.flipping += usize::from(w.sources.windows(2).filter(|p| p[0] != p[1]).count() > 1);
        tally.flipping_keys += usize::from(w.key_switches > 1);
        tally.revisited += usize::from(w.revisits > 0);
        tally.revisits += w.revisits;
    }
}

/// The most frequent words of a count, with their counts.
fn listed(counts: &HashMap<String, usize>) -> String {
    let mut top: Vec<_> = counts.iter().collect();
    top.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    let top: Vec<String> = (top.iter().take(LISTED))
        .map(|(w, n)| format!("{w}×{n}"))
        .collect();
    top.join(", ")
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [table, readings] = &args[..] else {
        return Err("usage: raw_end_eval TABLE READINGS".into());
    };
    let table = Table::open(table)?;
    let completer = Completer::new(&table);
    let runs = read_runs(readings)?;
    let runs: Vec<&Vec<Reading>> = runs.iter().filter(|r| !r.is_empty()).collect();
    let words: usize = runs.iter().map(|r| r.len()).sum();
    let core_keys = (runs.iter().flat_map(|r| r.iter()))
        .filter(|r| r.interpreted != r.raw && r.shown.last() == Some(&r.raw))
        .count();
    println!("words read two ways whose last key the core showed as the keys: {core_keys}");
    for policy in POLICIES {
        let mut t = Tally::default();
        for run in &runs {
            simulate(
                policy,
                run,
                &table,
                &completer,
                policy != Policy::Share,
                &mut t,
            );
        }
        let wrong: usize = t.vietnamese_end_wrong.values().sum();
        let top = listed(&t.vietnamese_end_wrong);
        let keyed: usize = t.vietnamese_keys.values().sum();
        let watched: Vec<String> = WATCHED
            .iter()
            .map(|w| {
                let (n, right) = t.watched.get(w).copied().unwrap_or_default();
                format!("{w} {right}/{n}")
            })
            .collect();
        println!(
            "{policy:?}: English right at the end {} (after later decisions {}); Vietnamese wrong at the \
             end {wrong} (after {}); words switching more than once {} (while typing the keys {}); changes per 1,000 words {:.1}; \
             words changed after their end {} ({} changes)",
            t.english_end,
            t.english_final,
            t.vietnamese_final_wrong,
            t.flipping,
            t.flipping_keys,
            1000.0 * t.changes as f64 / words as f64,
            t.revisited,
            t.revisits
        );
        let [first, later, end, never] = t.english_when;
        println!("  English first key / later / end / never: {first} / {later} / {end} / {never}");
        println!(
            "  switching more than once at the end or later {}",
            t.flipping - t.flipping_keys
        );
        println!(
            "  Vietnamese shown as keys at some key {keyed}: {}",
            listed(&t.vietnamese_keys)
        );
        println!("  watched, right at the end: {}", watched.join(", "));
        println!("  Vietnamese wrong at the end: {top}");
    }
    println!(
        "all but share matched Run after every push in all {} runs",
        runs.len()
    );
    Ok(())
}
