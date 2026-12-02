//! What a spelling rule takes out of the suggestion box.
//!
//! usage: cargo run --release --example rule_eval TABLE RUNS TRUTH OUT SEED LIST... [--junk FILE]
//!        [--meant FILE]
//! RUNS and TRUTH come from `research.crosscheck`. A word of the table shows if it is in a LIST, in
//! either tone placement, and not in `--junk`. Nothing is learned. Two typists look at the box after
//! every key. One types no marks and reads the context as restored. The other types Telex through
//! bamboo-core, shapes right after their letters and the tone last, and reads the context as written.
//!
//! For each typist it counts boxes, boxes of `Completer::new` with a hidden word, boxes with two
//! rows alike but for tone place or y and i and, for the first typist, the restored words the rule hides. Words of
//! `--meant` are hidden on purpose and counted apart. It writes to OUT, per typist, every hidden
//! word and every word the ruled box shows with its count, and 300 random hidden words, one unit
//! for each time a box showed one, drawn with SEED.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::time::{Duration, Instant};

use bamboo_core::{Config, Engine, InputMethod, Mode, W2uMode};
use timsen::{Completer, Table, ToneStyle, Typing};

const BOX: usize = 3;
const SAMPLE: usize = 300;
/// Times each completer is built to time it, one after the other.
const BUILDS: usize = 100;
/// Enough to list every word a box can offer.
const EVERY: usize = 100_000;

/// Each vowel with a shape, its six tones in Telex order, its plain letter and the key of its shape.
const VOWELS: [(&str, char, Option<char>); 12] = [
    ("aàáảãạ", 'a', None),
    ("ăằắẳẵặ", 'a', Some('w')),
    ("âầấẩẫậ", 'a', Some('a')),
    ("eèéẻẽẹ", 'e', None),
    ("êềếểễệ", 'e', Some('e')),
    ("iìíỉĩị", 'i', None),
    ("oòóỏõọ", 'o', None),
    ("ôồốổỗộ", 'o', Some('o')),
    ("ơờớởỡợ", 'o', Some('w')),
    ("uùúủũụ", 'u', None),
    ("ưừứửữự", 'u', Some('w')),
    ("yỳýỷỹỵ", 'y', None),
];
const TONES: [Option<char>; 6] = [None, Some('f'), Some('s'), Some('r'), Some('x'), Some('j')];

/// A letter without its tone, and the Telex keys of its plain letter, its shape and its tone.
fn letter(c: char) -> (char, char, Option<char>, Option<char>) {
    if c == 'đ' {
        return (c, 'd', Some('d'), None);
    }
    VOWELS
        .iter()
        .find_map(|&(group, base, shape)| {
            let tone = group.chars().position(|g| g == c)?;
            Some((group.chars().next()?, base, shape, TONES[tone]))
        })
        .unwrap_or((c, c, None, None))
}

/// The Telex keys of a word: shapes right after their letters, the tone last.
fn telex_keys(word: &str) -> String {
    let letters: Vec<char> = word.chars().collect();
    let mut keys = String::new();
    let mut i = 0;
    while i < letters.len() {
        let (toneless, base, shape, _) = letter(letters[i]);
        // `uow` gives both marks of `ươ`, as it is usually typed, once a letter follows.
        if toneless == 'ư' && letters.get(i + 1).is_some_and(|&c| letter(c).0 == 'ơ') {
            keys.push_str(if i + 2 == letters.len() {
                "uoww"
            } else {
                "uow"
            });
            i += 2;
            continue;
        }
        keys.push(base);
        keys.extend(shape);
        i += 1;
    }
    keys.extend(letters.iter().find_map(|&c| letter(c).3));
    keys
}

/// Set up as Ngó Sen does, but with the tone placement of the test sets (`hoà`).
fn telex_engine() -> Engine {
    let config = Config::builder()
        .free_tone_marking(true)
        .std_tone_style(false)
        .auto_correct(false)
        .w2u_mode(W2uMode::Everywhere)
        .build();
    Engine::with_config(InputMethod::telex(), config)
}

/// The letters and the tone of a word, wherever the tone sits.
fn without_place(word: &str) -> (String, Option<char>) {
    (
        word.chars().map(|c| letter(c).0).collect(),
        word.chars().find_map(|c| letter(c).3),
    )
}

/// As [`without_place`], with `i` for a `y` that is the only vowel (`lý`, `quý`), so `lý` is `lí`
/// but `hay` is not `hai`.
fn without_y(word: &str) -> (String, Option<char>) {
    let (letters, tone) = without_place(word);
    let Some(onset) = letters.strip_suffix('y') else {
        return (letters, tone);
    };
    let consonants = onset.replace("qu", "q");
    if consonants.is_empty() || consonants.contains(|c| "aăâeêioôơuưy".contains(c)) {
        return (letters, tone);
    }
    (format!("{onset}i"), tone)
}

#[derive(Default)]
struct Tally {
    boxes: usize,
    with_hidden: usize,
    hidden: usize,
    meant: usize,
    short: usize,
    /// Words whose keys leave other text than the word, as `test` leaves `tét`.
    other_text: usize,
    /// Boxes with the same word twice, without the rule and with it: by tone place, by y and i.
    same_place: [usize; 2],
    same_y: [usize; 2],
    y_pairs: HashMap<String, usize>,
    hidden_words: HashMap<String, usize>,
    shown_words: HashMap<String, usize>,
    units: Vec<String>,
    times: [Vec<Duration>; 2],
}

struct Eval<'a> {
    table: &'a Table,
    /// Without the rule, and with it.
    completers: [Completer; 2],
    /// Every word the first can offer and the second cannot.
    hidden: HashSet<String>,
    meant: HashSet<String>,
}

impl Eval<'_> {
    /// The box without the rule and with it, each timed; which goes first alternates.
    fn boxes(&self, context: &[&str], typed: &str, keys: &str, t: &mut Tally) -> [Vec<String>; 2] {
        let mut got = [Vec::new(), Vec::new()];
        let first = t.times[0].len() % 2;
        for i in [first, 1 - first] {
            let start = Instant::now();
            got[i] =
                self.completers[i].complete(self.table, context, typed, keys, BOX, ToneStyle::New);
            t.times[i].push(start.elapsed());
        }
        got
    }

    fn look(&self, context: &[&str], typed: &str, keys: &str, t: &mut Tally) {
        let [old, new] = self.boxes(context, typed, keys, t);
        if old.is_empty() {
            return;
        }
        t.boxes += 1;
        t.short += usize::from(new.len() < old.len());
        for (i, offered) in [&old, &new].into_iter().enumerate() {
            let distinct = |form: fn(&str) -> (String, Option<char>)| {
                offered
                    .iter()
                    .map(|w| form(w))
                    .collect::<HashSet<_>>()
                    .len()
            };
            let places = distinct(without_place);
            t.same_place[i] += usize::from(places < offered.len());
            if distinct(without_y) < places {
                t.same_y[i] += 1;
                if i == 1 {
                    let twins = offered.iter().filter(|w| {
                        offered
                            .iter()
                            .any(|o| o != *w && without_y(o) == without_y(w))
                    });
                    let mut pair: Vec<_> = twins.cloned().collect();
                    pair.sort_unstable();
                    *t.y_pairs.entry(pair.join(" ")).or_default() += 1;
                }
            }
        }
        let before = t.hidden + t.meant;
        for word in old.into_iter().filter(|w| self.hidden.contains(w)) {
            if self.meant.contains(&word) {
                t.meant += 1;
                continue;
            }
            t.hidden += 1;
            let last = context[context.len().saturating_sub(2)..].join(" ");
            t.units.push(format!("{word}\t{typed}\t{last}"));
            *t.hidden_words.entry(word).or_default() += 1;
        }
        t.with_hidden += usize::from(t.hidden + t.meant > before);
        for word in new {
            *t.shown_words.entry(word).or_default() += 1;
        }
    }

    /// The typist without marks; counts the restored words the rule hides into `restored`.
    fn type_plain(&self, run: &str, t: &mut Tally, restored: &mut Tally) {
        let mut typing = Typing::new(self.table);
        for word in run.split(' ') {
            let shown = typing.guess(ToneStyle::New);
            let context: Vec<&str> = shown.iter().map(String::as_str).collect();
            for (at, c) in word.char_indices() {
                let typed = &word[..at + c.len_utf8()];
                self.look(&context, typed, typed, t);
            }
            typing.push(word);
        }
        for word in typing.finish(ToneStyle::New) {
            restored.boxes += 1;
            if self.hidden.contains(&word) {
                *restored.hidden_words.entry(word).or_default() += 1;
            }
        }
    }

    fn type_telex(&self, truth: &str, t: &mut Tally) {
        let words: Vec<&str> = truth.split(' ').collect();
        let mut engine = telex_engine();
        for (i, word) in words.iter().enumerate() {
            engine.reset();
            let (keys, mut typed) = (telex_keys(word), String::new());
            for (at, key) in keys.char_indices() {
                typed = engine.process(&key.to_string(), Mode::Vietnamese);
                self.look(&words[..i], &typed, &keys[..at + key.len_utf8()], t);
            }
            t.other_text += usize::from(typed != *word);
        }
    }
}

/// The words of a list, one a line; `#` starts a comment line.
fn read_words(path: &str) -> std::io::Result<HashSet<String>> {
    let text = std::fs::read_to_string(path)?;
    let words = text.lines().map(|l| l.trim().to_lowercase());
    Ok(words
        .filter(|w| !w.is_empty() && !w.starts_with('#'))
        .collect())
}

/// `n` of `units`, each as likely, by the splitmix64 sequence of `seed`.
fn sample(mut units: Vec<String>, n: usize, mut seed: u64) -> Vec<String> {
    let mut next = || {
        seed = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = seed;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    };
    let n = n.min(units.len());
    for i in 0..n {
        let left = (units.len() - i) as u64;
        units.swap(i, i + (next() % left) as usize);
    }
    units.truncate(n);
    units
}

/// Words with their counts, most frequent first.
fn counted(words: &HashMap<String, usize>) -> String {
    let mut sorted: Vec<(&String, &usize)> = words.iter().collect();
    sorted.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    sorted.iter().fold(String::new(), |mut out, (word, count)| {
        writeln!(out, "{word}\t{count}").unwrap();
        out
    })
}

fn percentiles(mut times: Vec<Duration>) -> String {
    times.sort_unstable();
    let at = |p: f64| times[((times.len() - 1) as f64 * p).round() as usize].as_secs_f64() * 1e3;
    let parts = [("p50", 0.5), ("p95", 0.95), ("p99", 0.99), ("max", 1.0)]
        .map(|(name, p)| format!("{name} {:.3} ms", at(p)));
    format!("{} timed: {}", times.len(), parts.join(", "))
}

fn report(name: &str, out: &str, seed: u64, t: Tally) -> std::io::Result<()> {
    let share = |n: usize| format!("{n} ({:.3}%)", 100.0 * n as f64 / t.boxes as f64);
    println!("{name}: {} boxes", t.boxes);
    println!("  with a hidden word: {}", share(t.with_hidden));
    println!("  hidden words: {}, and {} meant", t.hidden, t.meant);
    println!("  fewer words with the rule: {}", share(t.short));
    println!("  words that end as other text: {}", t.other_text);
    for (i, rule) in ["without", "with"].into_iter().enumerate() {
        println!("  {rule} the rule:");
        println!(
            "    same word, other tone place: {}",
            share(t.same_place[i])
        );
        println!(
            "    two words alike but for y and i: {}",
            share(t.same_y[i])
        );
        println!("    {}", percentiles(t.times[i].clone()));
    }
    std::fs::write(format!("{out}/{name}.hidden"), counted(&t.hidden_words))?;
    std::fs::write(format!("{out}/{name}.shown"), counted(&t.shown_words))?;
    std::fs::write(format!("{out}/{name}.y-pairs"), counted(&t.y_pairs))?;
    let drawn = sample(t.units, SAMPLE, seed).join("\n");
    std::fs::write(format!("{out}/{name}.sample"), drawn + "\n")
}

/// Every word of two or more letters a completer can offer.
fn offered(completer: &Completer, table: &Table) -> HashSet<String> {
    ('a'..='z')
        .map(String::from)
        .flat_map(|c| completer.complete(table, &[], &c, &c, EVERY, ToneStyle::New))
        .collect()
}

/// Takes `name FILE` out of the arguments and reads the file.
fn option(args: &mut Vec<String>, name: &str) -> std::io::Result<HashSet<String>> {
    match args.iter().position(|a| a == name) {
        Some(i) if i + 1 < args.len() => read_words(&args.drain(i..i + 2).nth(1).unwrap()),
        _ => Ok(HashSet::new()),
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let junk = option(&mut args, "--junk")?;
    let meant = option(&mut args, "--meant")?;
    let [table, runs, truth, out, seed, lists @ ..] = &args[..] else {
        return Err(
            "usage: rule_eval TABLE RUNS TRUTH OUT SEED LIST... [--junk F] [--meant F]".into(),
        );
    };
    let (seed, table) = (seed.parse()?, Table::open(table)?);
    let mut listed = HashSet::new();
    for path in lists {
        listed.extend(read_words(path)?);
    }
    let has =
        |words: &HashSet<String>, new: &str, old: &str| words.contains(new) || words.contains(old);
    let shows = |new: &str, old: &str| has(&listed, new, old) && !has(&junk, new, old);
    let build = || Completer::with_rule(&table, shows, |_, _| false);
    let mut times = [Vec::new(), Vec::new()];
    for round in 0..BUILDS {
        for i in [round % 2, 1 - round % 2] {
            let start = Instant::now();
            let built = if i == 0 {
                Completer::new(&table)
            } else {
                build()
            };
            times[i].push(start.elapsed());
            drop(built);
        }
    }
    let [without, with] = times.map(percentiles);
    println!("builds without the rule, {without}\nbuilds with it, {with}");
    let (all, ruled) = (Completer::new(&table), build());

    let visible = offered(&ruled, &table);
    let hidden: HashSet<String> = &offered(&all, &table) - &visible;
    println!(
        "the rule shows {} words and hides {}",
        visible.len(),
        hidden.len()
    );
    let eval = Eval {
        table: &table,
        completers: [all, ruled],
        hidden,
        meant,
    };
    let (runs, truth) = (
        std::fs::read_to_string(runs)?,
        std::fs::read_to_string(truth)?,
    );
    if runs.lines().count() != truth.lines().count() {
        return Err("RUNS and TRUTH differ in length".into());
    }
    let (mut plain, mut marked, mut restored) = Default::default();
    for (run, truth) in runs.lines().zip(truth.lines()) {
        eval.type_plain(run, &mut plain, &mut restored);
        eval.type_telex(truth, &mut marked);
    }
    std::fs::create_dir_all(out)?;
    let hidden: usize = restored.hidden_words.values().sum();
    println!(
        "restored words: {}, hidden by the rule: {hidden}",
        restored.boxes
    );
    std::fs::write(
        format!("{out}/restored.hidden"),
        counted(&restored.hidden_words),
    )?;
    report("plain", out, seed, plain)?;
    report("telex", out, seed, marked)?;
    Ok(())
}
