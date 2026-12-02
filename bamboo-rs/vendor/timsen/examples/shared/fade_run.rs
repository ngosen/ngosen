//! `completion_eval --learned order-… --fade CAP`: the text scored with two dictionaries that
//! learn it run by run, one of them faded whenever it weighs more than CAP.
//!
//! A fade is done with the public API: the dictionary is saved, its text halved (`fade.rs`) and
//! loaded again. Each run is scored with both dictionaries before either learns it, and the scores
//! are kept per stretch of text between two fades, so a stretch is compared on the same words.

use std::error::Error;
use std::time::{Duration, Instant};

use timsen::{FIX_MARGIN, Personal, RAW_CONFIDENCE, Run, Table, ToneStyle, Typing};

use super::fade::{self, Only, Size};
use super::{EVERY, Keys, Learner, Learns, Seen, Text, percentile};

/// Times each invented word is learned: over the count the box asks for.
const PROBE_TIMES: usize = 5;
/// Invented words and their plain forms: ten shaped like a syllable, ten in ASCII with a vowel.
const PROBES: [(&str, &str); 20] = [
    ("ghoẹp", "ghoep"),
    ("khuỵc", "khuyc"),
    ("ngoẻm", "ngoem"),
    ("phoẵng", "phoang"),
    ("xoỉm", "xoim"),
    ("nghuệp", "nghuep"),
    ("thoẫm", "thoam"),
    ("gioẻng", "gioeng"),
    ("truỗm", "truom"),
    ("choạnh", "choanh"),
    ("zorvek", "zorvek"),
    ("blixtam", "blixtam"),
    ("quazzle", "quazzle"),
    ("tirnok", "tirnok"),
    ("vexlum", "vexlum"),
    ("drupiq", "drupiq"),
    ("mobrix", "mobrix"),
    ("fyzeta", "fyzeta"),
    ("jolkup", "jolkup"),
    ("wembru", "wembru"),
];

pub struct Options {
    pub cap: u64,
    /// The weight the dictionary grows to before fading starts: a dictionary that was there
    /// before fading was.
    pub from: u64,
    /// Learn the invented words first and follow them through the fades.
    pub probe: bool,
    /// Fade only the words the table lacks, and weigh only those.
    pub only_new: bool,
    /// Times each fade is repeated to time it; a run with many fades needs fewer.
    pub samples: usize,
    /// Fade with `Personal::faded` and time that, once it is found to save the same text as the
    /// save, halve and load of this tool.
    pub library: bool,
}

/// What a stretch of the text scored with one dictionary.
#[derive(Default)]
struct Score {
    /// The table box and the box with the learned counts.
    keys: [Keys; 2],
    /// Words restoring gives the right marks.
    restored: usize,
    /// Words right as typed, without marks, that nothing knows.
    unknown: usize,
}

impl Score {
    fn add(&mut self, other: &Score) {
        for (k, o) in self.keys.iter_mut().zip(&other.keys) {
            k.words += o.words;
            k.base += o.base;
            k.tab += o.tab;
            k.digits += o.digits;
        }
        self.restored += other.restored;
        self.unknown += other.unknown;
    }

    fn words(&self) -> usize {
        self.keys[0].words
    }

    fn share(&self, n: usize) -> f64 {
        100.0 * n as f64 / self.words().max(1) as f64
    }

    /// Keys picking the first word of box `b` saves, in percent.
    fn tab(&self, b: usize) -> f64 {
        let base = self.keys[0].base;
        100.0 * (base - self.keys[b].tab) as f64 / base.max(1) as f64
    }

    fn line(&self) -> String {
        format!(
            "marks right {:.3}%, unknown plain {:.3}%, A {:.3}%, B {:.3}%",
            self.share(self.restored),
            self.share(self.unknown),
            self.tab(0),
            self.tab(1)
        )
    }
}

/// A dictionary learning the text, and what the text scored with it.
struct Side<'t> {
    personal: Personal<'t>,
    learner: Learner<'t>,
    seen: Seen,
    /// One score per stretch of the text between two fades.
    scores: Vec<Score>,
    /// The least and the most the learned counts weighed against the table's.
    weights: (f64, f64),
}

impl<'t> Side<'t> {
    fn new(table: &'t Table, learns: Learns) -> Side<'t> {
        Side {
            personal: Personal::new(table),
            learner: Learner::new(table, learns),
            seen: Seen::default(),
            scores: vec![Score::default()],
            weights: (f64::INFINITY, 0.0),
        }
    }

    /// Scores a run, then learns it. Gives the words learned, and of those the words the table
    /// lacks.
    fn read(&mut self, text: &Text, plain: &[String], truth: &[String]) -> (usize, usize) {
        let score = self.scores.last_mut().expect("a stretch is open");
        let personal = &self.personal;
        text.type_run(
            Some(personal),
            plain,
            truth,
            &mut score.keys,
            &mut self.seen,
        );
        let words: Vec<&str> = plain.iter().map(String::as_str).collect();
        let restored = personal.restore(&words, ToneStyle::New);
        score.restored += truth.iter().zip(&restored).filter(|(w, g)| w == g).count();
        let run =
            Run::new(Typing::with_personal(personal), RAW_CONFIDENCE).fixing(Some(FIX_MARGIN));
        let right = plain.iter().zip(truth).filter(|(p, w)| p == w);
        score.unknown += right.filter(|(_, w)| run.may_fix(w)).count();
        drop(run);
        let learned = self.learner.learn(&mut self.personal, plain, truth);
        let known = Run::new(Typing::with_personal(&self.personal), RAW_CONFIDENCE);
        // The spelling learned, which a typist who left a wrong guess learned in place of the truth.
        let new = (learned.iter().flatten())
            .filter(|w| known.learned_only(w))
            .count();
        let weight = self.personal.weight();
        self.weights = (self.weights.0.min(weight), self.weights.1.max(weight));
        (learned.iter().flatten().count(), new)
    }

    fn total(&self, from: usize) -> Score {
        let mut total = Score::default();
        for score in &self.scores[from.min(self.scores.len())..] {
            total.add(score);
        }
        total
    }
}

struct Event {
    run: usize,
    read: usize,
    before: Size,
    after: Size,
    halvings: usize,
    times: Vec<Duration>,
}

struct Fader {
    cap: u64,
    from: u64,
    armed: bool,
    only_new: bool,
    samples: usize,
    library: bool,
    /// With `library`, how long copying the dictionary took at each fade: `Dictionary::learn`
    /// copies it first while a run holds the snapshot.
    copies: Vec<Duration>,
    /// What the dictionary weighs: every word learned that counts adds one.
    weight: u64,
    events: Vec<Event>,
}

fn saved(personal: &Personal) -> Result<String, Box<dyn Error>> {
    let mut text = Vec::new();
    personal.save(&mut text)?;
    Ok(String::from_utf8(text)?)
}

impl Fader {
    fn due(&self) -> bool {
        self.weight > self.cap && (self.armed || self.weight >= self.from)
    }

    /// Fades `personal` if it weighs more than the cap. `at` is the run and the words read.
    fn step<'t>(
        &mut self,
        table: &'t Table,
        personal: &mut Personal<'t>,
        at: (usize, usize),
    ) -> Result<bool, Box<dyn Error>> {
        if !self.due() {
            return Ok(false);
        }
        // Whether the table lacks a word does not change, so the dictionary before the fade
        // answers it for the whole fade.
        let known = Run::new(Typing::with_personal(personal), RAW_CONFIDENCE);
        let is_new = |w: &str| known.learned_only(w);
        let only: Only = self.only_new.then_some(&is_new as &dyn Fn(&str) -> bool);
        let before = fade::size(&saved(personal)?, only)?;
        self.weight = before.weight;
        if !self.due() {
            return Ok(false);
        }
        self.armed = true;
        let (text, halvings) = fade::fade(saved(personal)?, self.cap, only)?;
        let loaded = Personal::load(table, text.as_bytes())?;
        let mut times = Vec::with_capacity(self.samples);
        let faded = if self.library {
            let mut faded = None;
            for _ in 0..self.samples {
                let t = Instant::now();
                faded = personal.faded(self.cap);
                times.push(t.elapsed());
            }
            for _ in 0..self.samples {
                let t = Instant::now();
                let copy = personal.clone();
                self.copies.push(t.elapsed());
                drop(copy);
            }
            let faded = faded.ok_or("the library did not fade")?;
            if saved(&faded)? != saved(&loaded)? {
                return Err("the library faded to other counts".into());
            }
            faded
        } else {
            for _ in 0..self.samples {
                let t = Instant::now();
                let (text, _) = fade::fade(saved(personal)?, self.cap, only)?;
                Personal::load(table, text.as_bytes())?;
                times.push(t.elapsed());
            }
            loaded
        };
        let after = fade::size(&text, only)?;
        *personal = faded;
        self.weight = after.weight;
        self.events.push(Event {
            run: at.0,
            read: at.1,
            before,
            after,
            halvings,
            times,
        });
        Ok(true)
    }
}

/// Of the invented words: those the box lists, those nothing knows, those known only by learning.
fn probes(text: &Text, personal: &Personal) -> [usize; 3] {
    let run = Run::new(Typing::with_personal(personal), RAW_CONFIDENCE).fixing(Some(FIX_MARGIN));
    let mut counts = [0; 3];
    for (word, plain) in PROBES {
        let start = &plain[..plain.len() - 1];
        let listed =
            text.completer
                .complete_learned(personal, &[], start, start, EVERY, ToneStyle::New);
        counts[0] += usize::from(listed.iter().any(|w| w == word));
        counts[1] += usize::from(run.may_fix(word));
        counts[2] += usize::from(run.learned_only(word));
    }
    counts
}

/// Prints where the invented words stand, in `personal` and in what loading its file gives.
fn print_probes(text: &Text, personal: &Personal, when: &str) -> Result<(), Box<dyn Error>> {
    let loaded = Personal::load(text.table, saved(personal)?.as_bytes())?;
    let (now, again) = (probes(text, personal), probes(text, &loaded));
    println!(
        "invented words {when}: the box lists {}, nothing knows {}, known only by learning {} of \
         {}; after saving and loading {}, {}, {}",
        now[0],
        now[1],
        now[2],
        PROBES.len(),
        again[0],
        again[1],
        again[2]
    );
    Ok(())
}

/// Teaches both dictionaries the invented words, which must be new to the table and the text.
fn teach_probes(
    text: &Text,
    truth: &[Vec<String>],
    sides: [&mut Personal; 2],
) -> Result<u64, Box<dyn Error>> {
    let known = PROBES.len() - probes(text, &*sides[0])[1];
    let in_text = PROBES
        .iter()
        .filter(|(word, _)| truth.iter().flatten().any(|w| w.to_lowercase() == *word))
        .count();
    if known > 0 || in_text > 0 {
        return Err(format!(
            "{known} invented words are known to the table and {in_text} are in the text"
        )
        .into());
    }
    for personal in sides {
        for (word, _) in PROBES {
            for _ in 0..PROBE_TIMES {
                personal.learn(&[Some(word)]);
            }
        }
    }
    Ok((PROBES.len() * PROBE_TIMES) as u64)
}

pub fn run(
    text: &Text,
    runs: &[Vec<String>],
    truth: &[Vec<String>],
    learns: Learns,
    options: &Options,
) -> Result<(), Box<dyn Error>> {
    let table = text.table;
    let (mut whole, mut faded) = (Side::new(table, learns), Side::new(table, learns));
    let mut fader = Fader {
        cap: options.cap,
        from: options.from,
        armed: false,
        only_new: options.only_new,
        samples: options.samples,
        library: options.library,
        copies: Vec::new(),
        weight: 0,
        events: Vec::new(),
    };
    if options.probe {
        fader.weight += teach_probes(text, truth, [&mut whole.personal, &mut faded.personal])?;
        print_probes(text, &faded.personal, "once learned")?;
    }
    let mut read = 0;
    for (k, (plain, truth)) in runs.iter().zip(truth).enumerate() {
        whole.read(text, plain, truth);
        let (all, new) = faded.read(text, plain, truth);
        fader.weight += if options.only_new { new } else { all } as u64;
        read += plain.len();
        if fader.step(table, &mut faded.personal, (k, read))? {
            whole.scores.push(Score::default());
            faded.scores.push(Score::default());
            if options.probe {
                let when = format!("after fade {}", fader.events.len());
                print_probes(text, &faded.personal, &when)?;
            }
        }
    }
    report(&whole, &faded, &fader)
}

fn report(whole: &Side, faded: &Side, fader: &Fader) -> Result<(), Box<dyn Error>> {
    println!(
        "cap {}{}, fading from weight {}: faded {} times",
        fader.cap,
        if fader.only_new {
            " on the words the table lacks"
        } else {
            ""
        },
        fader.from,
        fader.events.len()
    );
    let mut times = print_fades(&fader.events);
    for (i, (w, f)) in whole.scores.iter().zip(&faded.scores).enumerate() {
        println!("stretch {i}, {} words", w.words());
        println!("  not faded: {}", w.line());
        println!("  faded:     {}", f.line());
    }
    compare("the whole text", &whole.total(0), &faded.total(0));
    compare("after the first fade", &whole.total(1), &faded.total(1));
    let kept = saved(&whole.personal)?;
    let known = Run::new(Typing::with_personal(&whole.personal), RAW_CONFIDENCE);
    let is_new = |w: &str| known.learned_only(w);
    let (all, new) = (fade::size(&kept, None)?, fade::size(&kept, Some(&is_new))?);
    println!(
        "learned {} words not faded and {} faded, of {} read; the dictionary not faded weighs {} \
         in its file, {} of it in {} words the table lacks",
        whole.learner.learned,
        faded.learner.learned,
        whole.learner.read,
        all.weight,
        new.weight,
        new.words
    );
    println!(
        "weight of a learned count against the table's: {} to {} not faded, {} to {} faded",
        whole.weights.0, whole.weights.1, faded.weights.0, faded.weights.1
    );
    if !times.is_empty() {
        times.sort();
        let how = if fader.library {
            "by the library"
        } else {
            "saved, halved and loaded"
        };
        println!(
            "one fade, {how} ({} samples): p50 {:.2} ms, p95 {:.2} ms, p99 \
             {:.2} ms, max {:.2} ms",
            times.len(),
            percentile(&times, 0.5),
            percentile(&times, 0.95),
            percentile(&times, 0.99),
            percentile(&times, 1.0)
        );
    }
    let mut copies = fader.copies.clone();
    if !copies.is_empty() {
        copies.sort();
        println!(
            "one copy of the dictionary at a fade, as learning makes while a run holds the snapshot \
             ({} samples): p50 {:.2} ms, p95 {:.2} ms, p99 {:.2} ms, max {:.2} ms",
            copies.len(),
            percentile(&copies, 0.5),
            percentile(&copies, 0.95),
            percentile(&copies, 0.99),
            percentile(&copies, 1.0)
        );
    }
    Ok(())
}

/// Prints each fade. Gives the times of them all.
fn print_fades(events: &[Event]) -> Vec<Duration> {
    let mut times = Vec::new();
    for (i, e) in events.iter().enumerate() {
        let mut sorted = e.times.clone();
        sorted.sort();
        println!(
            "fade {} after run {} ({} words read): weight {} to {}, lines {} to {} ({} and {} \
             left alone), words {} to {}, halved {} times; p50 {:.2} ms, max {:.2} ms",
            i + 1,
            e.run + 1,
            e.read,
            e.before.weight,
            e.after.weight,
            e.before.lines,
            e.after.lines,
            e.before.untouched,
            e.after.untouched,
            e.before.words,
            e.after.words,
            e.halvings,
            percentile(&sorted, 0.5),
            percentile(&sorted, 1.0)
        );
        times.extend(sorted);
    }
    times
}

fn compare(name: &str, whole: &Score, faded: &Score) {
    println!("{name}, {} words", whole.words());
    println!("  not faded: {}", whole.line());
    println!("  faded:     {}", faded.line());
    println!(
        "  faded against not faded, in points: marks right {:+.3}, unknown plain {:+.3}, B {:+.3}",
        faded.share(faded.restored) - whole.share(whole.restored),
        faded.share(faded.unknown) - whole.share(whole.unknown),
        faded.tab(1) - whole.tab(1)
    );
}
