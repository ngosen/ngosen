// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! What Đoán dấu learns beside the dictionary, as kept in the files every process shares, and how
//! one process's changes join what the others saved.

use std::collections::{BTreeSet, HashMap};
use std::hash::Hash;

/// How many times in a row a word is reopened and typed over as the same word before it is
/// corrected so at its word end.
pub(super) const CORRECTED_AFTER: u8 = 2;
const CORRECTIONS_HEADER: &str = "ngosen-corrections 1";
const KEPT_HEADER: &str = "ngosen-kept 1";
const PUT_BACK_HEADER: &str = "ngosen-put-back 1";

/// One of the files the lists are kept in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The corrections and the counts toward them.
    Corrections,
    Kept,
    PutBack,
}

impl Part {
    pub const ALL: [Part; 3] = [Part::Corrections, Part::Kept, Part::PutBack];
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LearnedLists {
    /// The words typed over often enough, and the word each becomes.
    pub corrections: HashMap<String, String>,
    /// For each word reopened and typed over, the word it became and how many times in a row.
    pub typed_over: HashMap<String, (String, u8)>,
    /// The words put back as typed often enough, in lower case: Đoán dấu leaves them as typed.
    pub kept: BTreeSet<String>,
    /// How many times each fixed word was put back as typed, short of keeping it.
    pub put_back: HashMap<String, u8>,
}

/// Whether a word reopened and typed over may be learned as a correction: letters only, neither
/// one alone nor a long string.
pub(super) fn could_be_corrected(word: &str) -> bool {
    (2..=12).contains(&word.chars().count()) && word.chars().all(char::is_alphabetic)
}

impl LearnedLists {
    pub fn is_empty(&self, part: Part) -> bool {
        match part {
            Part::Corrections => self.corrections.is_empty() && self.typed_over.is_empty(),
            Part::Kept => self.kept.is_empty(),
            Part::PutBack => self.put_back.is_empty(),
        }
    }

    pub fn same(&self, other: &LearnedLists, part: Part) -> bool {
        match part {
            Part::Corrections => {
                self.corrections == other.corrections && self.typed_over == other.typed_over
            }
            Part::Kept => self.kept == other.kept,
            Part::PutBack => self.put_back == other.put_back,
        }
    }

    pub fn take_part(&mut self, from: &LearnedLists, part: Part) {
        match part {
            Part::Corrections => {
                self.corrections = from.corrections.clone();
                self.typed_over = from.typed_over.clone();
            }
            Part::Kept => self.kept = from.kept.clone(),
            Part::PutBack => self.put_back = from.put_back.clone(),
        }
    }

    /// Takes in a file's text in place of `part`; anything but what [`LearnedLists::text`] writes
    /// reads as nothing.
    pub fn read(&mut self, part: Part, text: &str) {
        self.take_part(&LearnedLists::default(), part);
        let mut lines = text.lines();
        let header = match part {
            Part::Corrections => CORRECTIONS_HEADER,
            Part::Kept => KEPT_HEADER,
            Part::PutBack => PUT_BACK_HEADER,
        };
        if lines.next() != Some(header) {
            return;
        }
        match part {
            Part::Corrections => self.read_corrections(lines),
            Part::Kept => {
                let words = lines.map(str::to_lowercase).filter(|w| !w.is_empty());
                self.kept = words.collect();
            }
            Part::PutBack => {
                for line in lines {
                    let Some((word, count)) = line.split_once('\t') else {
                        continue;
                    };
                    if let Ok(count @ 1..) = count.parse::<u8>() {
                        self.put_back.insert(word.to_lowercase(), count);
                    }
                }
            }
        }
    }

    fn read_corrections<'a>(&mut self, lines: impl Iterator<Item = &'a str>) {
        for line in lines {
            // A third column holds a count toward a correction; older versions skip such lines.
            let mut fields = line.split('\t');
            let (Some(typed), Some(meant)) = (fields.next(), fields.next()) else {
                continue;
            };
            let (typed, meant) = (typed.to_lowercase(), meant.to_lowercase());
            if !could_be_corrected(&typed) || !could_be_corrected(&meant) || typed == meant {
                continue;
            }
            match (fields.next(), fields.next()) {
                (None, _) => {
                    self.corrections.insert(typed, meant);
                }
                (Some(count), None) => {
                    if let Ok(count @ 1..CORRECTED_AFTER) = count.parse::<u8>() {
                        self.typed_over.insert(typed, (meant, count));
                    }
                }
                _ => {}
            }
        }
        let corrections = &self.corrections;
        self.typed_over
            .retain(|typed, _| !corrections.contains_key(typed));
    }

    /// The text to keep `part` in; empty when there is nothing, so the file goes.
    pub fn text(&self, part: Part) -> String {
        if self.is_empty(part) {
            return String::new();
        }
        let mut lines: Vec<String> = match part {
            Part::Corrections => {
                let words = (self.corrections.iter()).map(|(t, m)| format!("{t}\t{m}"));
                let counts = (self.typed_over.iter()).map(|(t, (m, n))| format!("{t}\t{m}\t{n}"));
                let (mut words, mut counts): (Vec<_>, Vec<_>) = (words.collect(), counts.collect());
                words.sort_unstable();
                counts.sort_unstable();
                words.extend(counts);
                words
            }
            Part::Kept => self.kept.iter().cloned().collect(),
            Part::PutBack => {
                let mut counts: Vec<_> = (self.put_back.iter())
                    .map(|(w, n)| format!("{w}\t{n}"))
                    .collect();
                counts.sort_unstable();
                counts
            }
        };
        let header = match part {
            Part::Corrections => CORRECTIONS_HEADER,
            Part::Kept => KEPT_HEADER,
            Part::PutBack => PUT_BACK_HEADER,
        };
        lines.insert(0, header.to_string());
        lines.iter().map(|line| format!("{line}\n")).collect()
    }

    /// `file` with the changes from `base` to `local`: counts that went up add to the file's,
    /// anything else changed takes `local`'s value, and what was left alone keeps the file's.
    pub fn merged(file: &Self, base: &Self, local: &Self, kept_after: u8) -> LearnedLists {
        let mut out = file.clone();
        overlay(&mut out.corrections, &base.corrections, &local.corrections);
        for typed in changed(&base.typed_over, &local.typed_over) {
            let value = match (base.typed_over.get(typed), local.typed_over.get(typed)) {
                (before, Some((meant, n))) if before.is_none_or(|(m, b)| m == meant && b < n) => {
                    let had = before.map_or(0, |(_, b)| *b);
                    let theirs = (out.typed_over.get(typed))
                        .filter(|(m, _)| m == meant)
                        .map_or(0, |(_, t)| *t);
                    Some((meant.clone(), theirs.saturating_add(n - had)))
                }
                (_, now) => now.cloned(),
            };
            set(&mut out.typed_over, typed, value);
        }
        let reached: Vec<_> = (out.typed_over.iter())
            .filter(|(_, (_, n))| *n >= CORRECTED_AFTER)
            .map(|(typed, (meant, _))| (typed.clone(), meant.clone()))
            .collect();
        out.corrections.extend(reached);
        let corrections = &out.corrections;
        out.typed_over
            .retain(|typed, _| !corrections.contains_key(typed));

        for word in base.kept.symmetric_difference(&local.kept) {
            if local.kept.contains(word) {
                out.kept.insert(word.clone());
            } else {
                out.kept.remove(word);
            }
        }
        for word in changed(&base.put_back, &local.put_back) {
            let value = match (base.put_back.get(word), local.put_back.get(word)) {
                (before, Some(&n)) if before.is_none_or(|&b| b < n) => {
                    let theirs = out.put_back.get(word).copied().unwrap_or(0);
                    Some(theirs.saturating_add(n - before.copied().unwrap_or(0)))
                }
                (_, now) => now.copied(),
            };
            set(&mut out.put_back, word, value);
        }
        if kept_after > 0 {
            let reached = (out.put_back.iter()).filter(|(_, n)| **n >= kept_after);
            let reached: Vec<_> = reached.map(|(word, _)| word.clone()).collect();
            out.kept.extend(reached);
        }
        let kept = &out.kept;
        out.put_back.retain(|word, _| !kept.contains(word));
        out
    }
}

/// The keys whose value differs between `a` and `b`.
fn changed<'a, K: Eq + Hash, V: PartialEq>(
    a: &'a HashMap<K, V>,
    b: &'a HashMap<K, V>,
) -> Vec<&'a K> {
    let mut seen = std::collections::HashSet::new();
    (a.keys().chain(b.keys()))
        .filter(|k| a.get(k) != b.get(k) && seen.insert(*k))
        .collect()
}

fn set<K: Eq + Hash + Clone, V>(map: &mut HashMap<K, V>, key: &K, value: Option<V>) {
    match value {
        Some(v) => map.insert(key.clone(), v),
        None => map.remove(key),
    };
}

/// Makes `out` take `local`'s value wherever it differs from `base`'s.
fn overlay(
    out: &mut HashMap<String, String>,
    base: &HashMap<String, String>,
    local: &HashMap<String, String>,
) {
    for key in changed(base, local) {
        set(out, key, local.get(key).cloned());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lists(put_back: &[(&str, u8)]) -> LearnedLists {
        LearnedLists {
            put_back: (put_back.iter())
                .map(|(w, n)| (w.to_string(), *n))
                .collect(),
            ..LearnedLists::default()
        }
    }

    #[test]
    fn each_part_reads_back_what_it_wrote() {
        let mut l = lists(&[("chat", 1)]);
        l.kept.insert("di".into());
        l.corrections.insert("cvais".into(), "cái".into());
        l.typed_over.insert("ohim".into(), ("phím".into(), 1));
        let mut back = LearnedLists::default();
        for part in Part::ALL {
            back.read(part, &l.text(part));
        }
        assert_eq!(back, l);
    }

    #[test]
    fn a_count_lowered_takes_the_local_value() {
        let merged = LearnedLists::merged(
            &lists(&[("chat", 1)]),
            &lists(&[("chat", 1)]),
            &lists(&[]),
            2,
        );
        assert_eq!(merged, lists(&[]));
    }
}
