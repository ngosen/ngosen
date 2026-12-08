//! What restore takes beside the table, from the extras file `research.extras` writes: how often a
//! word is written with a capital mid-sentence, and lists of sayings and names whose marks a run
//! takes when it types them.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::BufRead;

use crate::table::{Error, UNK};
use crate::{Table, tone};

const MAGIC: &str = "timsen-extras 1";
/// More lines than any real list holds; bounds what a broken header can make us allocate.
const MAX_LINES: usize = 10_000_000;
/// The most ways a saying's words may go on for each to be offered; more mark words common to
/// many lines, not the start of one.
pub const MAX_SAYING_RESTS: usize = 3;

/// The case of a syllable as typed: `Some(true)` for a capital mid-sentence, `Some(false)` for lower
/// case mid-sentence, `None` when its case says nothing (it starts a sentence, or is all capitals).
pub(crate) type Case = Option<bool>;

/// Whether a word of two letters or more is written in capitals.
fn in_capitals(word: &str) -> bool {
    word.chars().count() > 1
        && word.chars().all(|c| !c.is_lowercase())
        && word.chars().any(char::is_uppercase)
}

/// The case of `typed`, after the syllable `before` in the same run, if any.
pub(crate) fn case_of(typed: &str, starts_sentence: bool, before: Option<&str>) -> Case {
    let first = typed.chars().next()?;
    // A one-letter capital after a word in capitals is part of a heading (`CHÚ Ý`).
    let heading =
        typed.chars().count() == 1 && first.is_uppercase() && before.is_some_and(in_capitals);
    if starts_sentence || in_capitals(typed) || heading {
        return None;
    }
    Some(first.is_uppercase())
}

/// A list of runs, indexed by their letters without marks.
#[derive(Default)]
pub(crate) struct Phrases {
    /// Each run with its words split by single spaces: one allocation a run, not one a word.
    runs: Vec<Box<str>>,
    /// Hash of the unmarked words -> where the marked words are: run and first word. `None` when two
    /// entries read the same letters differently, or two letter sequences share the hash.
    index: HashMap<u64, Option<(u32, u32)>>,
    /// For unmarked words found with the same marks in places that go on differently, those other
    /// places, one for each other way they go on, up to one more than [`MAX_SAYING_RESTS`].
    others: HashMap<u64, Vec<(u32, u32)>>,
    /// Lengths matched, longest first.
    lengths: Vec<usize>,
}

fn key(plain: &[String]) -> u64 {
    let mut h = DefaultHasher::new();
    plain.hash(&mut h);
    h.finish()
}

impl Phrases {
    /// Every `k`-word window of every run, or with `k` of `None` every whole run.
    fn new(runs: Vec<Box<str>>, k: Option<usize>) -> Phrases {
        let mut p = Phrases {
            runs,
            ..Phrases::default()
        };
        let mut lengths = Vec::new();
        for (r, run) in p.runs.iter().enumerate() {
            let run: Vec<&str> = run.split(' ').collect();
            let n = k.unwrap_or(run.len());
            if n == 0 || run.len() < n {
                continue;
            }
            for start in 0..=run.len() - n {
                let marked = &run[start..start + n];
                let plain: Vec<String> = marked.iter().map(|w| tone::strip(w)).collect();
                let at = Some((r as u32, start as u32));
                match p.index.entry(key(&plain)) {
                    Entry::Vacant(e) => {
                        e.insert(at);
                    }
                    Entry::Occupied(mut e) => {
                        let same = e.get().is_some_and(|(r0, s0)| {
                            let (r0, s0) = (r0 as usize, s0 as usize);
                            p.runs[r0]
                                .split(' ')
                                .skip(s0)
                                .take(n)
                                .eq(marked.iter().copied())
                        });
                        if same {
                            let goes_on = |&(r, s): &(u32, u32)| {
                                let after = p.runs[r as usize].split(' ').skip(s as usize + n);
                                after.eq(run[start + n..].iter().copied())
                            };
                            let first = e.get().expect("same needs a place");
                            let known = p.others.get(e.key()).map_or(&[][..], Vec::as_slice);
                            if !goes_on(&first)
                                && !known.iter().any(goes_on)
                                && known.len() <= MAX_SAYING_RESTS
                            {
                                let others = p.others.entry(*e.key()).or_default();
                                others.push((r as u32, start as u32));
                            }
                        } else {
                            e.insert(None);
                        }
                    }
                }
                lengths.push(n);
            }
        }
        lengths.sort_unstable_by(|a, b| b.cmp(a));
        lengths.dedup();
        p.lengths = lengths;
        p
    }

    /// The marked words for `plain`, unless no entry or two entries read them.
    fn get(&self, plain: &[String]) -> Option<Vec<&str>> {
        let (r, s) = (*self.index.get(&key(plain))?)?;
        let run = self.runs[r as usize].split(' ');
        let marked: Vec<&str> = run.skip(s as usize).take(plain.len()).collect();
        let same = marked.len() == plain.len()
            && marked.iter().zip(plain).all(|(m, p)| tone::strip(m) == *p);
        same.then_some(marked)
    }

    /// The ways the words after `marked`, whose letters are `plain`, go on where they are found,
    /// in list order; none when they are found nowhere, end every run they are in, or go on more
    /// than [`MAX_SAYING_RESTS`] ways.
    fn rests(&self, plain: &[String], marked: &[String]) -> Vec<Vec<&str>> {
        let k = key(plain);
        let Some(Some(first)) = self.index.get(&k).copied() else {
            return Vec::new();
        };
        let mut run = self.runs[first.0 as usize]
            .split(' ')
            .skip(first.1 as usize);
        let window: Vec<&str> = run.by_ref().take(plain.len()).collect();
        if window.len() != marked.len() || window.iter().zip(marked).any(|(w, m)| w != m) {
            return Vec::new();
        }
        let places = std::iter::once(&first).chain(self.others.get(&k).into_iter().flatten());
        let rests: Vec<Vec<&str>> = places
            .map(|&(r, s)| {
                let run = self.runs[r as usize].split(' ');
                run.skip(s as usize + plain.len()).collect::<Vec<&str>>()
            })
            .filter(|rest| !rest.is_empty())
            .collect();
        if rests.len() > MAX_SAYING_RESTS {
            return Vec::new();
        }
        rests
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.index.is_empty()
    }
}

/// Capital evidence, sayings and names, for one table.
#[derive(Default)]
pub(crate) struct Extras {
    /// Per table id, the log share of its mid-sentence uses written with a capital.
    cap_logp: Vec<f64>,
    /// For words the extras file does not list.
    cap_default: f64,
    sayings: Phrases,
    /// Words in a row a saying must match.
    min_match: usize,
    names: Phrases,
}

struct Lines<R> {
    input: R,
    buf: String,
}

impl<R: BufRead> Lines<R> {
    fn next(&mut self) -> Result<&str, Error> {
        self.buf.clear();
        if self.input.read_line(&mut self.buf)? == 0 {
            return Err(Error::Format("extras file ends early"));
        }
        Ok(self.buf.trim_end_matches(['\n', '\r']))
    }

    /// A header line `name field...`, its fields.
    fn header(&mut self, name: &str, fields: usize) -> Result<Vec<String>, Error> {
        let line = self.next()?;
        let mut parts = line.split(' ');
        if parts.next() != Some(name) {
            return Err(Error::Format("extras section missing"));
        }
        let out: Vec<String> = parts.map(str::to_string).collect();
        if out.len() != fields {
            return Err(Error::Format("bad extras section header"));
        }
        Ok(out)
    }

    fn runs(&mut self, n: usize) -> Result<Vec<Box<str>>, Error> {
        (0..n).map(|_| Ok(self.next()?.into())).collect()
    }
}

fn count(field: &str) -> Result<usize, Error> {
    match field.parse::<usize>() {
        Ok(n) if n <= MAX_LINES => Ok(n),
        _ => Err(Error::Format("bad extras count")),
    }
}

fn log_share(field: &str) -> Result<f64, Error> {
    match field.parse::<f64>() {
        Ok(v) if v.is_finite() && v <= 0.0 => Ok(v),
        _ => Err(Error::Format("bad capital share")),
    }
}

fn id_of(table: &Table, word: &str) -> Option<u32> {
    table
        .options(&tone::strip(word))?
        .find(|&id| table.word(id) == word)
}

impl Extras {
    pub(crate) fn read(table: &Table, input: impl BufRead) -> Result<Extras, Error> {
        let mut lines = Lines {
            input,
            buf: String::new(),
        };
        if lines.next()? != MAGIC {
            return Err(Error::Format("not an extras file"));
        }
        let h = lines.header("capitals", 2)?;
        let (n, cap_default) = (count(&h[0])?, log_share(&h[1])?);
        let mut cap_logp = vec![cap_default; table.len()];
        for _ in 0..n {
            let line = lines.next()?;
            let (word, v) = line
                .split_once('\t')
                .ok_or(Error::Format("bad capital line"))?;
            let v = log_share(v)?;
            // A word the table lacks has no candidate to score; it may come from another table.
            if let Some(id) = id_of(table, word) {
                cap_logp[id as usize] = v;
            }
        }
        let h = lines.header("sayings", 2)?;
        let (min_match, n) = (count(&h[0])?, count(&h[1])?);
        if min_match == 0 {
            return Err(Error::Format("sayings must match at least one word"));
        }
        let sayings = Phrases::new(lines.runs(n)?, Some(min_match));
        let n = count(&lines.header("names", 1)?[0])?;
        let names = Phrases::new(lines.runs(n)?, None);
        if (lines.input.read_line(&mut lines.buf)?) != 0 {
            return Err(Error::Format("extras file goes on after its lists"));
        }
        Ok(Extras {
            cap_logp,
            cap_default,
            sayings,
            min_match,
            names,
        })
    }

    /// What a capital mid-sentence adds to the score of candidate `id`: words it never saw get the
    /// default, a word the table lacks nothing.
    pub(crate) fn capital(&self, id: u32) -> f64 {
        if id == UNK {
            return 0.0;
        }
        self.cap_logp
            .get(id as usize)
            .copied()
            .unwrap_or(self.cap_default)
    }

    /// The marked words of the name with the letters `plain`.
    pub(crate) fn name(&self, plain: &[String]) -> Option<Vec<&str>> {
        self.names.get(plain)
    }

    /// The ways the sayings whose window of `min_match` words ends `words` go on, lower case with
    /// marks placed the new way.
    pub(crate) fn saying_rests(&self, words: &[String]) -> Vec<Vec<&str>> {
        let k = self.min_match;
        let Some(window) = (words.len().checked_sub(k).filter(|_| k > 0)).map(|s| &words[s..])
        else {
            return Vec::new();
        };
        let plain: Vec<String> = window.iter().map(|w| tone::strip(w)).collect();
        self.sayings.rests(&plain, window)
    }

    pub(crate) fn has_lists(&self) -> bool {
        !self.sayings.is_empty() || !self.names.is_empty()
    }

    /// The marks a run takes from the lists: each name typed whole with capitals, longest first and
    /// left to right, then each window of a saying, later windows last. `plain` is the run without
    /// marks; `out[i]` is `Some` for a word the lists respell.
    pub(crate) fn respell(&self, plain: &[String], case: &[Case]) -> Vec<Option<String>> {
        let mut out = vec![None; plain.len()];
        let mut i = 0;
        'names: while i < plain.len() {
            for &n in &self.names.lengths {
                let Some(window) = plain.get(i..i + n) else {
                    continue;
                };
                let flags = &case[i..i + n];
                let capitalized =
                    flags.iter().all(|&f| f != Some(false)) && flags.contains(&Some(true));
                if !capitalized {
                    continue;
                }
                if let Some(marked) = self.names.get(window) {
                    for (k, w) in marked.iter().enumerate() {
                        out[i + k] = Some((*w).to_string());
                    }
                    i += n;
                    continue 'names;
                }
            }
            i += 1;
        }
        let k = self.min_match;
        if !self.sayings.is_empty() && plain.len() >= k {
            for i in 0..=plain.len() - k {
                if let Some(marked) = self.sayings.get(&plain[i..i + k]) {
                    for (j, w) in marked.iter().enumerate() {
                        out[i + j] = Some((*w).to_string());
                    }
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn runs(lines: &[&str]) -> Vec<Box<str>> {
        lines.iter().map(|&l| l.into()).collect()
    }

    fn plain(s: &str) -> Vec<String> {
        s.split(' ').map(str::to_string).collect()
    }

    #[test]
    fn case_says_nothing_at_a_sentence_start_or_in_capitals() {
        assert_eq!(case_of("Nam", false, None), Some(true));
        assert_eq!(case_of("nam", false, None), Some(false));
        assert_eq!(case_of("Nam", true, None), None);
        assert_eq!(case_of("NAM", false, None), None);
        assert_eq!(case_of("A", false, None), Some(true));
        assert_eq!(case_of("A", false, Some("chu")), Some(true));
        assert_eq!(
            case_of("Y", false, Some("CHU")),
            None,
            "a letter in a heading"
        );
        assert_eq!(case_of("Y", false, Some("Chu")), Some(true));
    }

    #[test]
    fn two_readings_of_the_same_letters_match_neither() {
        let p = Phrases::new(runs(&["văn lang", "văn lãng", "nguyễn văn lang"]), None);
        assert_eq!(p.get(&plain("van lang")), None);
        assert_eq!(
            p.get(&plain("nguyen van lang")),
            Some("nguyễn văn lang".split(' ').collect())
        );
        assert_eq!(p.lengths, [3, 2]);
    }

    #[test]
    fn a_saying_is_matched_by_windows() {
        let p = Phrases::new(runs(&["có công mài sắt có ngày nên kim"]), Some(4));
        assert_eq!(
            p.get(&plain("sat co ngay nen")),
            Some("sắt có ngày nên".split(' ').collect())
        );
        assert_eq!(p.get(&plain("co cong mai")), None);
    }
}
