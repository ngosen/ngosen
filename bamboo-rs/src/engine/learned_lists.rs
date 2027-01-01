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
const BIAN_KEYS_HEADER: &str = "ngosen-bian-keys 1";

/// One of the files the lists are kept in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The corrections and the counts toward them.
    Corrections,
    Kept,
    PutBack,
    BianKeys,
}

impl Part {
    pub const ALL: [Part; 4] = [Part::Corrections, Part::Kept, Part::PutBack, Part::BianKeys];
}

fn header(part: Part) -> &'static str {
    match part {
        Part::Corrections => CORRECTIONS_HEADER,
        Part::Kept => KEPT_HEADER,
        Part::PutBack => PUT_BACK_HEADER,
        Part::BianKeys => BIAN_KEYS_HEADER,
    }
}

/// Whether `text` begins with `header` of a later version, which only a newer Ngó Sen reads: its
/// file is left alone rather than read as empty and written over.
pub(super) fn newer_format(text: &str, header: &str) -> bool {
    let version = |line: &str| {
        let (name, version) = line.rsplit_once(' ')?;
        Some((name.to_string(), version.parse::<u32>().ok()?))
    };
    match (version(header), text.lines().next().and_then(version)) {
        (Some((name, ours)), Some((their_name, theirs))) => name == their_name && theirs > ours,
        _ => false,
    }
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
    /// The words given back as typed in BiAn, in lower case: BiAn leaves their keys as they are.
    pub bian_keys: BTreeSet<String>,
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
            Part::BianKeys => self.bian_keys.is_empty(),
        }
    }

    pub fn same(&self, other: &LearnedLists, part: Part) -> bool {
        match part {
            Part::Corrections => {
                self.corrections == other.corrections && self.typed_over == other.typed_over
            }
            Part::Kept => self.kept == other.kept,
            Part::PutBack => self.put_back == other.put_back,
            Part::BianKeys => self.bian_keys == other.bian_keys,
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
            Part::BianKeys => self.bian_keys = from.bian_keys.clone(),
        }
    }

    /// Drops the words `forgotten` picks from those kept as typed and their counts; returns
    /// whether any was kept.
    pub fn drop_kept(&mut self, forgotten: impl Fn(&str) -> bool) -> bool {
        let count = |lists: &Self| lists.kept.len() + lists.bian_keys.len();
        let before = count(self);
        self.kept.retain(|word| !forgotten(word));
        self.bian_keys.retain(|word| !forgotten(word));
        self.put_back.retain(|word, _| !forgotten(word));
        count(self) < before
    }

    /// Whether `text`, a file of `part`, was written by a newer version.
    pub fn is_newer(part: Part, text: &str) -> bool {
        newer_format(text, header(part))
    }

    /// Takes in a file's text in place of `part`; anything but what [`LearnedLists::text`] writes
    /// reads as nothing.
    pub fn read(&mut self, part: Part, text: &str) {
        self.take_part(&LearnedLists::default(), part);
        let mut lines = text.lines();
        if lines.next() != Some(header(part)) {
            return;
        }
        match part {
            Part::Corrections => self.read_corrections(lines),
            Part::Kept => self.kept = read_words(lines),
            Part::BianKeys => self.bian_keys = read_words(lines),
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
            .retain(|typed, (meant, _)| corrections.get(typed) != Some(meant));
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
            Part::BianKeys => self.bian_keys.iter().cloned().collect(),
            Part::PutBack => {
                let mut counts: Vec<_> = (self.put_back.iter())
                    .map(|(w, n)| format!("{w}\t{n}"))
                    .collect();
                counts.sort_unstable();
                counts
            }
        };
        lines.insert(0, header(part).to_string());
        lines.iter().map(|line| format!("{line}\n")).collect()
    }

    /// `file` with the changes from `base` to `local`: counts move by as much as they moved here,
    /// anything else changed takes `local`'s value, and what was left alone keeps the file's.
    /// A word is kept by a merge only when other processes added to its count.
    pub fn merged(file: &Self, base: &Self, local: &Self, kept_after: u8) -> LearnedLists {
        let mut out = file.clone();
        overlay(&mut out.corrections, &base.corrections, &local.corrections);
        for typed in changed(&base.typed_over, &local.typed_over) {
            let theirs = |meant: &str| {
                (out.typed_over.get(typed))
                    .filter(|(m, _)| m == meant)
                    .map(|(_, t)| *t)
            };
            let Some((meant, n)) = local.typed_over.get(typed) else {
                // Only this process's count goes; another process's toward another word stays.
                if let Some((meant, b)) = base.typed_over.get(typed)
                    && let Some(t) = theirs(meant)
                {
                    let left = t.saturating_sub(*b);
                    set(
                        &mut out.typed_over,
                        typed,
                        (left > 0).then(|| (meant.clone(), left)),
                    );
                }
                continue;
            };
            // A count toward another word than before starts from nothing.
            let had = (base.typed_over.get(typed))
                .filter(|(m, _)| m == meant)
                .map_or(0, |(_, b)| *b);
            if *n < had {
                if let Some(t) = theirs(meant) {
                    let left = t.saturating_sub(had - n);
                    set(
                        &mut out.typed_over,
                        typed,
                        (left > 0).then(|| (meant.clone(), left)),
                    );
                }
                continue;
            }
            let count = theirs(meant).unwrap_or(0).saturating_add(n - had);
            if count >= CORRECTED_AFTER {
                out.typed_over.remove(typed);
                out.corrections.insert(typed.clone(), meant.clone());
            } else {
                out.typed_over.insert(typed.clone(), (meant.clone(), count));
            }
        }
        let corrections = &out.corrections;
        // A count toward another word than the correction may still replace it.
        out.typed_over
            .retain(|typed, (meant, _)| corrections.get(typed) != Some(meant));

        overlay_words(&mut out.kept, &base.kept, &local.kept);
        overlay_words(&mut out.bian_keys, &base.bian_keys, &local.bian_keys);
        for word in changed(&base.put_back, &local.put_back) {
            let had = base.put_back.get(word).copied().unwrap_or(0);
            let n = local.put_back.get(word).copied().unwrap_or(0);
            let Some(&theirs) = out.put_back.get(word).or((n > had).then_some(&0)) else {
                continue;
            };
            if n < had {
                let left = theirs.saturating_sub(had - n);
                set(&mut out.put_back, word, (left > 0).then_some(left));
                continue;
            }
            let count = theirs.saturating_add(n - had);
            // A count reached here alone was kept, or not, as it was put back.
            if kept_after > 0 && count >= kept_after && theirs > had {
                out.put_back.remove(word);
                out.kept.insert(word.clone());
            } else {
                out.put_back.insert(word.clone(), count);
            }
        }
        let kept = &out.kept;
        out.put_back.retain(|word, _| !kept.contains(word));
        out
    }
}

fn read_words<'a>(lines: impl Iterator<Item = &'a str>) -> BTreeSet<String> {
    let words = lines.map(str::to_lowercase);
    words.filter(|word| !word.is_empty()).collect()
}

/// Adds to `out` what `local` has over `base`, and takes out what it lacks.
fn overlay_words(out: &mut BTreeSet<String>, base: &BTreeSet<String>, local: &BTreeSet<String>) {
    for word in base.symmetric_difference(local) {
        if local.contains(word) {
            out.insert(word.clone());
        } else {
            out.remove(word);
        }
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
        match local.get(key) {
            Some(value) => out.insert(key.clone(), value.clone()),
            // Only what this process had goes, not what another process saved since.
            None if out.get(key) == base.get(key) => out.remove(key),
            None => None,
        };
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
        l.bian_keys.insert("uesugi".into());
        l.corrections.insert("cvais".into(), "cái".into());
        l.typed_over.insert("ohim".into(), ("phím".into(), 1));
        let mut back = LearnedLists::default();
        for part in Part::ALL {
            back.read(part, &l.text(part));
        }
        assert_eq!(back, l);
    }

    fn typed_over(typed: &str, meant: &str, n: u8) -> LearnedLists {
        let mut l = LearnedLists::default();
        l.typed_over.insert(typed.into(), (meant.into(), n));
        l
    }

    #[test]
    fn counts_toward_the_same_new_word_add_up() {
        let file = typed_over("ohim", "phím", 1);
        let base = typed_over("ohim", "phim", 1);
        let merged = LearnedLists::merged(&file, &base, &file, 2);
        assert_eq!(
            merged.corrections.get("ohim").map(String::as_str),
            Some("phím")
        );
    }

    #[test]
    fn a_count_toward_another_word_than_the_correction_stays() {
        let mut local = typed_over("ohim", "phím", 1);
        local.corrections.insert("ohim".into(), "phim".into());
        let merged = LearnedLists::merged(
            &LearnedLists::default(),
            &LearnedLists::default(),
            &local,
            2,
        );
        assert_eq!(merged, local);
    }

    #[test]
    fn a_count_toward_another_word_than_the_correction_is_read_back() {
        let mut l = typed_over("ohim", "phím", 1);
        l.corrections.insert("ohim".into(), "phim".into());
        let mut back = LearnedLists::default();
        back.read(Part::Corrections, &l.text(Part::Corrections));
        assert_eq!(back, l);
    }

    #[test]
    fn taking_back_a_count_leaves_another_apps_count_alone() {
        let file = typed_over("ohim", "phím", 1);
        let base = typed_over("ohim", "phim", 1);
        let merged = LearnedLists::merged(&file, &base, &LearnedLists::default(), 2);
        assert_eq!(merged, file);
    }

    #[test]
    fn taking_back_counts_keeps_the_ones_from_other_apps() {
        let merged = LearnedLists::merged(
            &lists(&[("chat", 2)]),
            &lists(&[("chat", 1)]),
            &LearnedLists::default(),
            3,
        );
        assert_eq!(merged, lists(&[("chat", 1)]));
    }

    #[test]
    fn counts_from_this_app_alone_are_not_kept_by_a_save() {
        let local = lists(&[("chat", 2)]);
        let none = LearnedLists::default();
        assert_eq!(LearnedLists::merged(&none, &none, &local, 2), local);
    }

    #[test]
    fn taking_back_a_correction_leaves_another_apps_alone() {
        let mut file = LearnedLists::default();
        file.corrections.insert("ohim".into(), "phím".into());
        let mut base = LearnedLists::default();
        base.corrections.insert("ohim".into(), "phim".into());
        let merged = LearnedLists::merged(&file, &base, &LearnedLists::default(), 2);
        assert_eq!(merged, file);
    }

    #[test]
    fn a_count_no_merge_changed_is_not_kept_by_a_lower_setting() {
        let counts = lists(&[("chat", 2)]);
        let merged = LearnedLists::merged(&counts, &counts, &counts, 2);
        assert_eq!(merged, counts);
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
