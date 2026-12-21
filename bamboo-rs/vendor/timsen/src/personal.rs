//! The personal dictionary: n-gram counts learned from the user's own text, added on top of a table.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{BufRead, Write};
use std::ops::Bound;
use std::sync::Arc;

use crate::shared::Shared;
use crate::table::{BOS, EOS, MAX_SPELLINGS, SHIFT, UNK};
use crate::{Error, Table, tone};

/// The most one learned n-gram weighs against one seen in the corpora.
pub const MAX_WEIGHT: f64 = 3000.0;

/// How much one learned n-gram weighs: at most `MAX_WEIGHT`, and less once the learned text would
/// outweigh the whole table, so a large dictionary does not drown it.
pub fn weight(table_total: f64, tokens: u64) -> f64 {
    if tokens == 0 {
        MAX_WEIGHT
    } else {
        (table_total / tokens as f64).min(MAX_WEIGHT)
    }
}

const HEADER: &str = "timsen-personal 1";
const MAX_ID: u32 = (1 << SHIFT) - 1;
/// Largest count a saved file may give one n-gram; far more than anyone types, and small enough
/// that sums of counts stay exact in an `f64`.
const MAX_COUNT: u64 = 1 << 40;

/// Counts learned from text known to be right, for one table. Words the table lacks get ids after
/// the table's own, so they can be guessed too; the saved file names words by their spelling, so it
/// survives a new table.
#[derive(Clone)]
pub struct Personal<'t> {
    table: Shared<'t, Table>,
    /// Word `table.len() + i` is `new_words[i]`, its unmarked form `new_plain[i]`. `new_share[i]` is
    /// its log share of the learned spellings of that form when the table does not offer the form at
    /// all, and `None` when it does.
    new_words: Vec<String>,
    new_plain: Vec<String>,
    new_share: Vec<Option<f64>>,
    new_ids: HashMap<String, u32>,
    /// Learned words an unmarked form does not already offer in the table; ordered, so the forms
    /// that start alike are found together.
    extra: BTreeMap<String, Vec<u32>>,
    uni: HashMap<u32, u64>,
    bi: HashMap<u64, u64>,
    tri: HashMap<u64, u64>,
    /// Per word as a context, the words learned right after it: the second words of `bi`, with
    /// those after any word the table lacks under `<unk>`, as `unk_bi` counts them.
    after: HashMap<u32, Vec<u32>>,
    /// The same n-grams with each learned word the table lacks read as `<unk>` where it is a context,
    /// as the table counts such words. Kept apart so a saved file names only real words; every key
    /// holds `<unk>`, so other lookups skip these maps.
    unk_uni: u64,
    unk_bi: HashMap<u64, u64>,
    unk_tri: HashMap<u64, u64>,
    /// Learned words the table knows, and run ends: the table's total leaves `<unk>` out.
    tokens: u64,
    /// Lines of the loaded file this table could not take, written back unchanged by `save`.
    kept: Vec<String>,
}

fn key2(v: u32, w: u32) -> u64 {
    (u64::from(v) << SHIFT) | u64::from(w)
}

fn key3(u: u32, v: u32, w: u32) -> u64 {
    (u64::from(u) << (2 * SHIFT)) | key2(v, w)
}

fn get(map: &HashMap<u64, u64>, k: u64) -> u64 {
    map.get(&k).copied().unwrap_or(0)
}

fn bump(count: &mut u64, by: u64) {
    *count = count.saturating_add(by);
}

/// Whether a word can be learned and saved: one line of the file holds words between tabs, and
/// `<s>` and `</s>` stand for run boundaries there.
fn savable(word: &str) -> bool {
    !word.is_empty()
        && word != "<s>"
        && word != "</s>"
        && !word.chars().any(|c| c.is_whitespace() || c.is_control())
}

impl Personal<'static> {
    /// A dictionary that shares the table instead of borrowing it, so it can be kept anywhere.
    pub fn shared(table: Arc<Table>) -> Personal<'static> {
        Personal::empty(Shared::Owned(table))
    }

    /// Like [`Personal::load`], sharing the table.
    pub fn load_shared(table: Arc<Table>, input: impl BufRead) -> Result<Personal<'static>, Error> {
        Personal::read(Shared::Owned(table), input)
    }
}

impl<'t> Personal<'t> {
    pub fn new(table: &'t Table) -> Personal<'t> {
        Personal::empty(Shared::Borrowed(table))
    }

    fn empty(table: Shared<'t, Table>) -> Personal<'t> {
        Personal {
            table,
            new_words: Vec::new(),
            new_plain: Vec::new(),
            new_share: Vec::new(),
            new_ids: HashMap::new(),
            extra: BTreeMap::new(),
            uni: HashMap::new(),
            bi: HashMap::new(),
            tri: HashMap::new(),
            after: HashMap::new(),
            unk_uni: 0,
            unk_bi: HashMap::new(),
            unk_tri: HashMap::new(),
            tokens: 0,
            kept: Vec::new(),
        }
    }

    pub fn table(&self) -> &Table {
        &self.table
    }

    pub fn is_empty(&self) -> bool {
        self.tokens == 0
    }

    /// Whether `word` is one of the table's or still has a learned count, so a caller keeping its
    /// own data by word can drop what these counts dropped, as a word faded to nothing.
    pub fn knows(&self, word: &str) -> bool {
        let word = tone::stored_spelling(word);
        let mut offered = self
            .table
            .options(&tone::strip(&word))
            .into_iter()
            .flatten();
        offered.any(|id| self.table.word(id) == word)
            || self.new_id(&word).is_some_and(|id| self.learned(id) > 0)
    }

    /// Forgets everything learned.
    pub fn clear(&mut self) {
        *self = Personal::empty(self.table.clone());
    }

    /// Learns a run of words known to be right: typed with marks, or a guess the user corrected.
    /// `None` stands for a word that is not known to be right; no n-gram is learned across it.
    pub fn learn(&mut self, run: &[Option<&str>]) {
        let ids: Vec<Option<u32>> = run.iter().map(|w| w.and_then(|w| self.intern(w))).collect();
        if ids.iter().all(Option::is_none) {
            return;
        }
        let seq: Vec<Option<u32>> = [Some(BOS), Some(BOS)]
            .into_iter()
            .chain(ids)
            .chain([Some(EOS)])
            .collect();
        for &id in seq[2..].iter().flatten() {
            self.add(&[id], 1);
        }
        for i in 2..seq.len() {
            if let (Some(v), Some(w)) = (seq[i - 1], seq[i]) {
                self.add(&[v, w], 1);
                if let Some(u) = seq[i - 2] {
                    self.add(&[u, v, w], 1);
                }
            }
        }
    }

    /// Learns a run as [`Personal::learn`] does, then fades as [`Personal::faded`] does when `fade`
    /// holds a cap.
    pub(crate) fn learn_fading(
        &mut self,
        run: &[Option<&str>],
        fade: Option<u64>,
        pinned: &HashSet<String>,
    ) {
        self.learn(run);
        if let Some(faded) = fade.and_then(|cap| self.faded_sparing(cap, pinned)) {
            *self = faded;
        }
    }

    /// How many times the learned words the table lacks were learned, all together: what a cap on
    /// them is set against.
    pub fn new_weight(&self) -> u64 {
        self.unk_uni
    }

    /// These counts with every n-gram that holds a word the table lacks halved, as many times as it
    /// takes for those words to weigh `cap` at most; `None` when they already do. Counts that reach
    /// 0 are dropped, so a word with none left is forgotten, and a slip left alone fades while the
    /// table's words, and the n-grams made only of them, keep every count. Lines kept for another
    /// table are not halved; as on reloading the file, one comes back once forgotten spellings
    /// leave room for its word, and may take the weight over `cap` until the next fade.
    pub fn faded(&self, cap: u64) -> Option<Personal<'t>> {
        self.faded_sparing(cap, &HashSet::new())
    }

    /// [`Personal::faded`] that keeps every count of the n-grams whose new words are all in
    /// `pinned`, and leaves those words out of the weight set against `cap`: words the user added
    /// on purpose never fade, and never crowd out the rest. `pinned` holds stored spellings.
    pub fn faded_sparing(&self, cap: u64, pinned: &HashSet<String>) -> Option<Personal<'t>> {
        if self.unk_uni <= cap {
            return None;
        }
        let spared = |id: u32| self.own(id) || pinned.contains(self.word(id));
        let weight = |by: u32| -> u64 {
            let new = self.uni.iter().filter(|&(&w, _)| !spared(w));
            // Saturating, as the counts are: a file may hold counts near the largest.
            new.fold(0u64, |sum, (_, &c)| {
                sum.saturating_add(c.checked_shr(by).unwrap_or(0))
            })
        };
        if weight(0) <= cap {
            return None;
        }
        let by = (1..u64::BITS)
            .find(|&by| weight(by) <= cap)
            .unwrap_or(u64::BITS);
        Some(self.halved(by, spared))
    }

    /// A copy without `word` and every n-gram that holds it, if it is a learned word the table
    /// lacks; `None` otherwise. The table's words are never taken out one by one: restoring leans
    /// on them, and they only fade with the rest.
    pub fn forgot(&self, word: &str) -> Option<Personal<'t>> {
        let word = tone::stored_spelling(word);
        self.without(&word, self.new_id(&word)?)
    }

    /// [`Personal::forgot`] for the table's words too: what was learned of one goes, and the
    /// table's own counts stay. For a word the table barely holds, such as a name, that the user
    /// no longer wants; what a common word taught is worth keeping.
    pub fn forgot_learned(&self, word: &str) -> Option<Personal<'t>> {
        let word = tone::stored_spelling(word);
        self.without(&word, self.any_id(&word)?)
    }

    /// A copy without the n-grams that hold `gone`, the id of `word`, if it was learned.
    fn without(&self, word: &str, gone: u32) -> Option<Personal<'t>> {
        self.uni.get(&gone)?;
        let other =
            |line: &str| (line.split('\t').skip(2)).all(|w| tone::stored_spelling(w) != word);
        Some(self.rebuilt(|ids, c| (!ids.contains(&gone)).then_some(c), other))
    }

    /// The id of a word in its stored spelling, the table's or a learned one.
    fn any_id(&self, word: &str) -> Option<u32> {
        let mut offered = (self.table.options(&tone::strip(word)).into_iter()).flatten();
        (offered.find(|&id| self.table.word(id) == word)).or_else(|| self.new_id(word))
    }

    /// How many times `word` was learned alone, whether the table has it or not.
    pub fn learned_count(&self, word: &str) -> u64 {
        let word = tone::stored_spelling(word);
        self.any_id(&word).map_or(0, |id| self.learned(id))
    }

    /// The learned words the table lacks, with how many times each was learned, by spelling.
    pub fn new_words(&self) -> Vec<(&str, u64)> {
        let mut words: Vec<(&str, u64)> = (self.new_words.iter())
            .filter_map(|w| Some((w.as_str(), self.learned(self.new_id(w)?))))
            .filter(|&(_, c)| c > 0)
            .collect();
        words.sort_unstable();
        words
    }

    /// Every learned word, the table's and new ones, with how many times each was learned, by
    /// spelling.
    pub fn learned_words(&self) -> Vec<(&str, u64)> {
        let mut words: Vec<(&str, u64)> = (self.uni.iter())
            .filter(|&(&id, &c)| c > 0 && id != BOS && id != EOS && id != UNK)
            .map(|(&id, &c)| (self.word(id), c))
            .collect();
        words.sort_unstable();
        words
    }

    /// These counts joined with `other`'s, each n-gram at the larger of its two counts, so joining
    /// the same counts twice adds nothing. Joined by stored spelling, so `other` may be for another
    /// table.
    pub fn joined(&self, other: &Personal<'_>) -> Personal<'t> {
        let mut most: BTreeMap<(String, String), u64> = BTreeMap::new();
        for line in self.lines().into_iter().chain(other.lines()) {
            let mut fields = line.splitn(3, '\t');
            let (Some(n), Some(c), Some(words)) = (fields.next(), fields.next(), fields.next())
            else {
                continue;
            };
            let Ok(c) = c.parse::<u64>() else {
                continue;
            };
            // A line kept for another table is as it was read, not as it is stored.
            let words: Vec<String> = (words.split('\t'))
                .map(|w| match w {
                    "<s>" | "</s>" => w.to_string(),
                    w => tone::stored_spelling(w),
                })
                .collect();
            let count = most.entry((n.to_string(), words.join("\t"))).or_default();
            // Loading sums repeated lines, which may go past what one line may hold.
            *count = (*count).max(c).min(MAX_COUNT);
        }
        let mut p = Personal::empty(self.table.clone());
        for ((n, words), c) in most {
            // Both sides wrote these lines, so each reads back.
            let _ = p.read_line(format!("{n}\t{c}\t{words}"));
        }
        p
    }

    /// A copy with each n-gram that holds a word the table lacks divided by `2^by`, rounded down.
    /// Those `spared` says to keep are kept whole.
    fn halved(&self, by: u32, spared: impl Fn(u32) -> bool) -> Personal<'t> {
        let keep = |ids: &[u32], c: u64| {
            if ids.iter().all(|&id| spared(id)) {
                return Some(c);
            }
            // Only what faded to 0 goes: a line loaded at 0 stays, as a reload keeps it.
            Some(c.checked_shr(by).unwrap_or(0)).filter(|&c| c > 0)
        };
        self.rebuilt(keep, |_| true)
    }

    /// A copy built by learning, as loading a file does, the count `keep` gives each n-gram; one it
    /// gives none is left out, as is a line kept from the file that `kept_line` refuses.
    fn rebuilt(
        &self,
        keep: impl Fn(&[u32], u64) -> Option<u64>,
        kept_line: impl Fn(&str) -> bool,
    ) -> Personal<'t> {
        let mut p = Personal::empty(self.table.clone());
        let mut renamed: HashMap<u32, u32> = HashMap::new();
        'ngrams: for (ids, n, c) in self.ngrams() {
            let ids = &ids[..n];
            let Some(c) = keep(ids, c) else {
                continue;
            };
            let mut to = [0; 3];
            for (to, &id) in to.iter_mut().zip(ids) {
                *to = if self.own(id) {
                    id
                } else if let Some(&new) = renamed.get(&id) {
                    new
                } else {
                    // `p` holds some of these words and no others, so each is taken again.
                    let Some(new) = p.intern(self.word(id)) else {
                        continue 'ngrams;
                    };
                    renamed.insert(id, new);
                    new
                };
            }
            p.add(&to[..n], c);
        }
        // Forgotten spellings may leave room for a kept line, as reloading the file would.
        for line in self.kept.iter().filter(|l| kept_line(l)) {
            if p.read_line(line.clone()).is_err() {
                p.kept.push(line.clone());
            }
        }
        p
    }

    /// Every n-gram learned, as its ids, how many of them there are, and its count.
    fn ngrams(&self) -> impl Iterator<Item = ([u32; 3], usize, u64)> + '_ {
        let mask = u64::from(MAX_ID);
        let uni = self.uni.iter().map(|(&w, &c)| ([w, 0, 0], 1, c));
        let bi = self
            .bi
            .iter()
            .map(move |(&k, &c)| ([(k >> SHIFT) as u32, (k & mask) as u32, 0], 2, c));
        let tri = self.tri.iter().map(move |(&k, &c)| {
            let ids = [
                (k >> (2 * SHIFT)) as u32,
                ((k >> SHIFT) & mask) as u32,
                (k & mask) as u32,
            ];
            (ids, 3, c)
        });
        uni.chain(bi).chain(tri)
    }

    /// Counts an n-gram `c` times, and again with words the table lacks read as `<unk>`: in context
    /// position always, and as the last word for the n-grams that serve as a longer one's context.
    fn add(&mut self, ids: &[u32], c: u64) {
        match *ids {
            [w] => {
                bump(self.uni.entry(w).or_default(), c);
                if self.own(w) {
                    bump(&mut self.tokens, c);
                } else {
                    bump(&mut self.unk_uni, c);
                    self.share(w);
                }
            }
            [v, w] => {
                let from = self.context(v);
                let seen = if from == v {
                    self.bi.contains_key(&key2(v, w))
                } else {
                    self.unk_bi.contains_key(&key2(UNK, w))
                };
                if !seen {
                    self.after.entry(from).or_default().push(w);
                }
                bump(self.bi.entry(key2(v, w)).or_default(), c);
                let mut keys = Vec::new();
                if !self.own(v) {
                    keys.push(key2(UNK, w));
                }
                if !self.own(w) {
                    keys.push(key2(self.context(v), UNK));
                }
                for k in keys {
                    bump(self.unk_bi.entry(k).or_default(), c);
                }
            }
            [u, v, w] => {
                bump(self.tri.entry(key3(u, v, w)).or_default(), c);
                let mut keys = Vec::new();
                if !self.own(u) || !self.own(v) {
                    keys.push(key3(self.context(u), self.context(v), w));
                }
                if !self.own(w) {
                    keys.push(key3(self.context(u), self.context(v), UNK));
                }
                for k in keys {
                    bump(self.unk_tri.entry(k).or_default(), c);
                }
            }
            _ => unreachable!("n-grams are one to three words"),
        }
    }

    /// The id a word stands for as a context: words the table lacks are `<unk>` there, so they share
    /// what the table and the other learned words say about unknown words.
    pub(crate) fn context(&self, id: u32) -> u32 {
        if self.own(id) { id } else { UNK }
    }

    /// A new word whose unmarked form the table does not offer never competes with a table spelling,
    /// so it is scored as `<unk>`, as the table scores such words, split among the learned spellings
    /// of that form by their counts. Other words keep their own counts.
    pub(crate) fn predicted(&self, id: u32) -> (u32, f64) {
        let Some(i) = (id as usize).checked_sub(self.table.len()) else {
            return (id, 0.0);
        };
        match self.new_share[i] {
            Some(share) => (UNK, share),
            None => (id, 0.0),
        }
    }

    /// Refreshes the shares of the spellings of new word `id`'s unmarked form after its count moved.
    fn share(&mut self, id: u32) {
        let i = id as usize - self.table.len();
        if self.new_share[i].is_none() {
            return;
        }
        let ids = &self.extra[&self.new_plain[i]];
        let count = |id: &u32| self.uni.get(id).copied().unwrap_or(0) as f64;
        let sum: f64 = ids.iter().map(count).sum();
        let shares: Vec<(usize, f64)> = ids
            .iter()
            .map(|id| {
                let share = if ids.len() == 1 {
                    0.0
                } else {
                    (count(id).max(0.5) / sum.max(1.0)).ln()
                };
                (*id as usize - self.table.len(), share)
            })
            .collect();
        for (j, share) in shares {
            self.new_share[j] = Some(share);
        }
    }

    /// The id of a word as typed, adding it if the table lacks it; `None` for a word that cannot be
    /// saved, once ids run out, or once its unmarked form has `MAX_SPELLINGS` spellings.
    fn intern(&mut self, word: &str) -> Option<u32> {
        let word = tone::stored_spelling(word);
        if !savable(&word) {
            return None;
        }
        let plain = tone::strip(&word);
        let offered: Vec<u32> = self.table.options(&plain).into_iter().flatten().collect();
        if let Some(&id) = offered.iter().find(|&&id| self.table.word(id) == word) {
            return Some(id);
        }
        if let Some(&id) = self.new_ids.get(&word) {
            return Some(id);
        }
        let id = u32::try_from(self.table.len() + self.new_words.len()).ok()?;
        let learned = self.extra.get(&plain).map_or(0, Vec::len);
        if id > MAX_ID || offered.len() + learned >= MAX_SPELLINGS {
            return None;
        }
        self.new_ids.insert(word.clone(), id);
        self.new_words.push(word);
        self.new_share.push(offered.is_empty().then_some(0.0));
        self.new_plain.push(plain.clone());
        // Ordered by spelling, not by when they were learned, so a reloaded file breaks ties alike.
        let ids = self.extra.entry(plain).or_default();
        let at = ids.partition_point(|&i| {
            self.new_words[i as usize - self.table.len()]
                < self.new_words[id as usize - self.table.len()]
        });
        ids.insert(at, id);
        Some(id)
    }

    /// Spellings of an unmarked syllable: the table's, then learned words it lacks.
    pub(crate) fn options(&self, plain: &str) -> Option<Vec<u32>> {
        let mut ids: Vec<u32> = self.table.options(plain).into_iter().flatten().collect();
        ids.extend(self.extra.get(plain).into_iter().flatten());
        (!ids.is_empty()).then_some(ids)
    }

    /// The words learned right after `v`; after any word the table lacks, for one of those.
    pub(crate) fn after(&self, v: u32) -> &[u32] {
        let from = self.context(v);
        self.after.get(&from).map_or(&[], Vec::as_slice)
    }

    /// Learned words the table lacks whose unmarked form starts with `prefix`.
    pub(crate) fn new_starting<'a>(&'a self, prefix: &'a str) -> impl Iterator<Item = u32> + 'a {
        self.extra
            .range::<str, _>((Bound::Included(prefix), Bound::Unbounded))
            .take_while(move |(plain, _)| plain.starts_with(prefix))
            .flat_map(|(_, ids)| ids.iter().copied())
    }

    /// Learned words the table lacks whose unmarked form is `plain`.
    pub(crate) fn new_spelled(&self, plain: &str) -> &[u32] {
        self.extra.get(plain).map_or(&[], Vec::as_slice)
    }

    /// The unmarked form of a learned word the table lacks.
    pub(crate) fn new_plain(&self, id: u32) -> Option<&str> {
        let i = (id as usize).checked_sub(self.table.len())?;
        self.new_plain.get(i).map(String::as_str)
    }

    /// How many times a word was learned.
    pub(crate) fn learned(&self, id: u32) -> u64 {
        self.uni.get(&id).copied().unwrap_or(0)
    }

    /// The id of a learned word the table lacks, if it was learned.
    pub(crate) fn new_id(&self, word: &str) -> Option<u32> {
        self.new_ids.get(word).copied()
    }

    pub(crate) fn word(&self, id: u32) -> &str {
        match (id as usize).checked_sub(self.table.len()) {
            Some(i) => &self.new_words[i],
            None => self.table.word(id),
        }
    }

    fn own(&self, id: u32) -> bool {
        (id as usize) < self.table.len()
    }

    pub(crate) fn uni(&self, id: u32) -> f64 {
        let id = if id == BOS { EOS } else { id };
        let base = if self.own(id) {
            self.table.uni(id)
        } else {
            0.0
        };
        let unk = if id == UNK { self.unk_uni } else { 0 };
        base + self.weight() * self.uni.get(&id).copied().unwrap_or(0).saturating_add(unk) as f64
    }

    pub(crate) fn bigram(&self, v: u32, w: u32) -> f64 {
        let base = if self.own(v) && self.own(w) {
            self.table.bigram(v, w)
        } else {
            0.0
        };
        let k = key2(v, w);
        let unk = if v == UNK || w == UNK {
            get(&self.unk_bi, k)
        } else {
            0
        };
        base + self.weight() * get(&self.bi, k).saturating_add(unk) as f64
    }

    pub(crate) fn trigram(&self, u: u32, v: u32, w: u32) -> f64 {
        let own = self.own(u) && self.own(v) && self.own(w);
        let base = if own {
            self.table.trigram(u, v, w)
        } else {
            0.0
        };
        let k = key3(u, v, w);
        let unk = if u == UNK || v == UNK || w == UNK {
            get(&self.unk_tri, k)
        } else {
            0
        };
        base + self.weight() * get(&self.tri, k).saturating_add(unk) as f64
    }

    pub(crate) fn total(&self) -> f64 {
        self.table.total() + self.weight() * self.tokens as f64
    }

    pub fn weight(&self) -> f64 {
        weight(self.table.total(), self.tokens)
    }

    /// The table's shares: learned counts do not change them.
    pub(crate) fn left(&self, u: u32, v: u32) -> f64 {
        if self.own(u) && self.own(v) {
            self.table.left(u, v)
        } else {
            0.0
        }
    }

    pub(crate) fn left_uni(&self, v: u32) -> f64 {
        if self.own(v) {
            self.table.left_uni(v)
        } else {
            0.0
        }
    }

    pub(crate) fn segments(&self) -> f64 {
        self.uni(EOS)
    }

    /// Writes what was learned, one n-gram per line with words by spelling.
    pub fn save(&self, out: &mut impl Write) -> std::io::Result<()> {
        let mut lines = self.lines();
        lines.sort();
        writeln!(out, "{HEADER}")?;
        for line in lines {
            writeln!(out, "{line}")?;
        }
        Ok(())
    }

    /// The lines of the saved file after its header, unordered.
    fn lines(&self) -> Vec<String> {
        let name = |id: u32| match id {
            BOS => "<s>",
            EOS => "</s>",
            _ => self.word(id),
        };
        let mut lines: Vec<String> = Vec::new();
        for (&id, &c) in &self.uni {
            lines.push(format!("1\t{c}\t{}", name(id)));
        }
        let mask = u64::from(MAX_ID);
        for (&k, &c) in &self.bi {
            let (v, w) = ((k >> SHIFT) as u32, (k & mask) as u32);
            lines.push(format!("2\t{c}\t{}\t{}", name(v), name(w)));
        }
        for (&k, &c) in &self.tri {
            let (u, v, w) = (
                (k >> (2 * SHIFT)) as u32,
                ((k >> SHIFT) & mask) as u32,
                (k & mask) as u32,
            );
            lines.push(format!("3\t{c}\t{}\t{}\t{}", name(u), name(v), name(w)));
        }
        lines.extend(self.kept.iter().cloned());
        lines
    }

    /// Reads a file written by [`Personal::save`], for this table.
    pub fn load(table: &'t Table, input: impl BufRead) -> Result<Personal<'t>, Error> {
        Personal::read(Shared::Borrowed(table), input)
    }

    fn read(table: Shared<'t, Table>, input: impl BufRead) -> Result<Personal<'t>, Error> {
        let mut p = Personal::empty(table);
        let mut lines = input.lines();
        if lines.next().transpose()?.as_deref() != Some(HEADER) {
            return Err(Error::Format("not a personal dictionary"));
        }
        for line in lines {
            p.read_line(line?)?;
        }
        Ok(p)
    }

    /// Learns one line of a saved file, or keeps it when this table cannot take one of its words.
    fn read_line(&mut self, line: String) -> Result<(), Error> {
        let fields: Vec<&str> = line.split('\t').collect();
        let (Some(n), Some(c)) = (fields.first(), fields.get(1)) else {
            return Err(Error::Format("bad personal dictionary line"));
        };
        let c: u64 = c
            .parse()
            .ok()
            .filter(|&c| c <= MAX_COUNT)
            .ok_or(Error::Format("bad count in personal dictionary"))?;
        let words = &fields[2..];
        if n.parse::<usize>().ok() != Some(words.len()) || !(1..=3).contains(&words.len()) {
            return Err(Error::Format("bad personal dictionary line"));
        }
        let mut ids = Vec::with_capacity(words.len());
        for w in words {
            ids.push(match *w {
                "<s>" => BOS,
                "</s>" => EOS,
                // A word this table cannot take any more, as `learn` would have dropped it;
                // the line is kept so a table that can take it finds it again.
                w => match self.intern(w) {
                    Some(id) => id,
                    None => {
                        self.kept.push(line);
                        return Ok(());
                    }
                },
            });
        }
        self.add(&ids, c);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ToneStyle;

    fn table() -> Table {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/tiny.timsen");
        Table::open(path).unwrap()
    }

    fn learn(p: &mut Personal, text: &str) {
        let run: Vec<Option<&str>> = text.split(' ').map(Some).collect();
        p.learn(&run);
    }

    #[test]
    fn counts_a_learned_word_the_table_has_or_lacks() {
        let t = table();
        let mut p = Personal::new(&t);
        assert!(p.knows("gõ"), "a word the table has");
        assert_eq!(p.learned_count("gõ"), 0);
        learn(&mut p, "gõ");
        learn(&mut p, "gõ sen");
        assert_eq!(p.learned_count("gõ"), 2);
        learn(&mut p, "ngó sen");
        assert_eq!(p.learned_count("ngó"), 1);
        learn(&mut p, "hoà");
        assert_eq!(p.learned_count("hòa"), 1, "in either tone place");
    }

    #[test]
    fn a_word_the_table_lacks_can_be_guessed() {
        let t = table();
        let mut p = Personal::new(&t);
        assert_eq!(p.restore(&["ngo", "sen"], ToneStyle::New), ["ngo", "sen"]);
        learn(&mut p, "ngó sen");
        assert_eq!(p.restore(&["Ngo", "sen"], ToneStyle::New), ["Ngó", "sen"]);
    }

    #[test]
    fn a_learned_unmarked_word_competes_with_the_tables_spellings() {
        let t = table();
        let mut p = Personal::new(&t);
        assert_ne!(p.restore(&["let", "go"], ToneStyle::New)[1], "go");
        learn(&mut p, "let go");
        assert_eq!(p.restore(&["let", "go"], ToneStyle::New)[1], "go");
        assert_eq!(p.restore(&["toi", "go", "phim"], ToneStyle::New)[1], "gõ");
    }

    #[test]
    fn a_new_context_word_shares_what_other_new_words_were_followed_by() {
        let t = table();
        let mut p = Personal::new(&t);
        for _ in 0..3 {
            learn(&mut p, "gõ");
        }
        learn(&mut p, "abc gỗ");
        learn(&mut p, "def gỗ");
        learn(&mut p, "ghi");
        assert_eq!(p.restore(&["ghi", "go"], ToneStyle::New), ["ghi", "gỗ"]);
    }

    #[test]
    fn a_new_word_alone_in_its_form_is_scored_as_unknown_after_its_context() {
        let t = table();
        let mut p = Personal::new(&t);
        for _ in 0..3 {
            learn(&mut p, "gõ");
        }
        learn(&mut p, "gỗ abc nhà");
        learn(&mut p, "gỗ def nhà");
        learn(&mut p, "ghi");
        assert_eq!(p.restore(&["go", "ghi"], ToneStyle::New), ["gỗ", "ghi"]);
    }

    #[test]
    fn new_spellings_of_one_form_split_by_how_often_they_were_learned() {
        let t = table();
        let mut p = Personal::new(&t);
        learn(&mut p, "ngộ");
        learn(&mut p, "ngó");
        learn(&mut p, "ngó");
        assert_eq!(p.restore(&["ngo"], ToneStyle::New), ["ngó"]);
    }

    #[test]
    fn nothing_is_learned_across_an_unknown_word() {
        let t = table();
        let mut p = Personal::new(&t);
        p.learn(&[Some("nhà"), None, Some("gõ")]);
        let (nha, go) = (p.intern("nhà").unwrap(), p.intern("gõ").unwrap());
        assert_eq!(p.uni[&nha], 1);
        assert_eq!(p.uni[&go], 1);
        assert!(p.bi.keys().all(|&k| k != key2(nha, go)));
        p.learn(&[None, None]);
        assert_eq!(p.uni[&EOS], 1);
    }

    #[test]
    fn counts_that_overflow_are_an_error() {
        let t = table();
        let text = "timsen-personal 1\n1\t18446744073709551615\t</s>\n1\t1\t</s>\n";
        assert!(Personal::load(&t, text.as_bytes()).is_err());
    }

    #[test]
    fn words_a_saved_file_cannot_hold_are_not_learned() {
        let t = table();
        let mut p = Personal::new(&t);
        p.learn(&[
            Some("nhà"),
            Some("a\tb"),
            Some("ta"),
            Some("x\ny"),
            Some("<s>"),
        ]);
        p.learn(&[Some("</s>"), Some("có"), Some("<S>")]);
        let mut file = Vec::new();
        p.save(&mut file).unwrap();
        let q = Personal::load(&t, file.as_slice()).unwrap();
        let mut again = Vec::new();
        q.save(&mut again).unwrap();
        assert_eq!(file, again);
        let text = String::from_utf8(file).unwrap();
        assert!(text.contains("\tnhà\n") && text.contains("\tcó\n"));
        // A learned "<s>" would end a line; as a run boundary it never does.
        assert!(!text.contains("a\tb") && !text.contains("x\n") && !text.contains("\t<s>\n"));
    }

    #[test]
    fn lines_with_a_word_the_table_cannot_take_are_written_back() {
        let t = table();
        let a: Vec<char> = "aàáảãạăằắẳẵặâầấẩẫậ".chars().collect();
        let mut text = format!("{HEADER}\n");
        let mut words: Vec<String> = (a.iter())
            .flat_map(|x| a.iter().map(move |y| format!("{x}{y}")))
            .collect();
        words.sort();
        for w in &words {
            text.push_str(&format!("1\t1\t{w}\n"));
        }
        let p = Personal::load(&t, text.as_bytes()).unwrap();
        assert!(
            p.options("aa").unwrap().len() < words.len(),
            "some words must be refused"
        );
        let mut file = Vec::new();
        p.save(&mut file).unwrap();
        assert_eq!(String::from_utf8(file).unwrap(), text);
    }

    #[test]
    fn clear_drops_the_lines_kept_from_the_file() {
        let t = table();
        let text = format!("{HEADER}\n1\t1\tx\ry\n");
        let mut p = Personal::load(&t, text.as_bytes()).unwrap();
        p.clear();
        let mut file = Vec::new();
        p.save(&mut file).unwrap();
        assert_eq!(String::from_utf8(file).unwrap(), format!("{HEADER}\n"));
    }

    #[test]
    fn saving_and_loading_keeps_ties_between_new_spellings() {
        let t = table();
        for words in [["ngó", "ngò"], ["ngò", "ngó"]] {
            let mut p = Personal::new(&t);
            for w in words {
                learn(&mut p, w);
            }
            let mut file = Vec::new();
            p.save(&mut file).unwrap();
            let q = Personal::load(&t, file.as_slice()).unwrap();
            let run = ["ngo"];
            assert_eq!(
                q.restore(&run, ToneStyle::New),
                p.restore(&run, ToneStyle::New)
            );
        }
    }

    #[test]
    fn a_form_keeps_at_most_max_spellings() {
        let t = table();
        let mut p = Personal::new(&t);
        let a: Vec<char> = "aàáảãạăằắẳẵặâầấẩẫậ".chars().collect();
        for x in &a {
            for y in &a {
                learn(&mut p, &format!("{x}{y}"));
            }
        }
        assert!(p.options("aa").unwrap().len() <= crate::table::MAX_SPELLINGS);
    }

    #[test]
    fn saving_and_loading_keeps_what_was_learned() {
        let t = table();
        let mut p = Personal::new(&t);
        learn(&mut p, "nhà ta có gõ quý");
        learn(&mut p, "ngó sen");
        let mut file = Vec::new();
        p.save(&mut file).unwrap();
        let text = String::from_utf8(file.clone()).unwrap();
        assert!(text.contains("\tngó\tsen") && text.starts_with(HEADER));
        let q = Personal::load(&t, file.as_slice()).unwrap();
        for run in [&["nha", "ta", "co", "go", "quy"][..], &["ngo", "sen"]] {
            assert_eq!(
                q.restore(run, ToneStyle::New),
                p.restore(run, ToneStyle::New)
            );
        }
        assert_eq!(q.total(), p.total());
    }

    #[test]
    fn the_total_adds_learned_known_words_and_run_ends() {
        let t = table();
        let mut p = Personal::new(&t);
        learn(&mut p, "nhà ta");
        learn(&mut p, "ngó");
        // The tiny table's total is small, so four learned tokens already lower the weight.
        assert_eq!(p.weight(), t.total() / 4.0);
        assert_eq!(p.total(), t.total() + p.weight() * (3.0 + 1.0));
    }

    #[test]
    fn the_weight_falls_once_learned_text_outweighs_the_table() {
        assert_eq!(weight(1e9, 0), MAX_WEIGHT);
        assert_eq!(weight(1e9, 10), MAX_WEIGHT);
        assert_eq!(weight(6e8, 2_000_000), 300.0);
    }

    #[test]
    fn clear_forgets_everything() {
        let t = table();
        let mut p = Personal::new(&t);
        learn(&mut p, "ngó sen");
        p.clear();
        assert!(p.is_empty());
        assert_eq!(p.restore(&["ngo"], ToneStyle::New), ["ngo"]);
    }

    fn saved(p: &Personal) -> String {
        let mut file = Vec::new();
        p.save(&mut file).unwrap();
        String::from_utf8(file).unwrap()
    }

    fn learned_only(p: &Personal, word: &str) -> bool {
        crate::Run::new(crate::Typing::with_personal(p), crate::RAW_CONFIDENCE).learned_only(word)
    }

    #[test]
    fn a_fade_waits_until_the_new_words_weigh_more_than_the_cap() {
        let t = table();
        let mut p = Personal::new(&t);
        for _ in 0..3 {
            learn(&mut p, "zorvek");
        }
        assert_eq!(p.new_weight(), 3);
        assert!(p.faded(3).is_none());
        let f = p.faded(2).unwrap();
        assert_eq!(f.new_weight(), 1);
        assert!(saved(&f).contains("1\t1\tzorvek\n"));
    }

    #[test]
    fn a_fade_halves_only_the_lines_of_new_words_as_often_as_it_takes() {
        let t = table();
        let mut p = Personal::new(&t);
        for _ in 0..5 {
            learn(&mut p, "nhà zorvek");
        }
        learn(&mut p, "nhà gõ");
        assert!(!learned_only(&p, "nhà") && !learned_only(&p, "gõ"));
        assert_eq!(p.new_weight(), 5);
        // 5 halved once is 2, still over 1, and twice is 1.
        let f = p.faded(1).unwrap();
        let text = saved(&f);
        for line in [
            "1\t1\tzorvek",
            "2\t1\tnhà\tzorvek",
            "2\t1\tzorvek\t</s>",
            "3\t1\t<s>\tnhà\tzorvek",
            "3\t1\tnhà\tzorvek\t</s>",
            "1\t6\tnhà",
            "1\t1\tgõ",
            "1\t6\t</s>",
            "2\t6\t<s>\tnhà",
            "2\t1\tnhà\tgõ",
            "3\t1\tnhà\tgõ\t</s>",
        ] {
            assert!(
                text.contains(&format!("{line}\n")),
                "{line} missing from\n{text}"
            );
        }
        assert_eq!(f.new_weight(), 1);
    }

    #[test]
    fn a_word_faded_to_nothing_is_no_longer_known() {
        let t = table();
        let mut p = Personal::new(&t);
        assert!(p.knows("Nhà"), "a word of the table");
        assert!(!p.knows("zorvek"), "never learned");
        assert!(!p.knows("go"), "only other spellings in the table");
        learn(&mut p, "nhà zorvek");
        assert!(p.knows("Zorvek"));
        assert!(!p.faded(0).unwrap().knows("zorvek"));
    }

    #[test]
    fn a_word_kept_with_no_count_is_not_known() {
        let t = table();
        let text = format!("{HEADER}\n1\t0\tzorvek\n");
        let p = Personal::load(&t, text.as_bytes()).unwrap();
        assert!(!p.knows("zorvek"));
    }

    #[test]
    fn a_word_whose_counts_all_fade_is_forgotten() {
        let t = table();
        let mut p = Personal::new(&t);
        learn(&mut p, "nhà zorvek");
        for _ in 0..4 {
            learn(&mut p, "nhà");
        }
        assert!(learned_only(&p, "zorvek"));
        let f = p.faded(0).unwrap();
        assert!(!learned_only(&f, "zorvek"));
        assert!(!saved(&f).contains("zorvek"));
        assert_eq!(f.new_weight(), 0);
        assert!(saved(&f).contains("1\t5\tnhà\n"));
        let mut again = f.clone();
        learn(&mut again, "zorvek");
        assert!(learned_only(&again, "zorvek"));
    }

    #[test]
    fn the_largest_counts_fade_without_overflow() {
        let t = table();
        let text = format!("{HEADER}\n1\t{MAX_COUNT}\tzorvek\n");
        let p = Personal::load(&t, text.as_bytes()).unwrap();
        assert_eq!(p.faded(1).unwrap().new_weight(), 1);
        assert_eq!(p.faded(0).unwrap().new_weight(), 0);
    }

    #[test]
    fn the_largest_counts_of_many_words_fade_without_overflow() {
        let t = table();
        let mut p = Personal::new(&t);
        for w in ["zorvek", "blixtam", "quazzle", "tirnok", "vexlum"] {
            let id = p.intern(w).unwrap();
            p.add(&[id], u64::MAX / 2);
        }
        assert_eq!(p.new_weight(), u64::MAX);
        assert_eq!(p.faded(0).unwrap().new_weight(), 0);
        assert!(p.faded(u64::MAX).is_none());
    }

    #[test]
    fn a_line_loaded_at_zero_stays_through_a_fade() {
        let t = table();
        let text = format!("{HEADER}\n1\t1\tzorvek\n2\t0\tnhà\tgõ\n");
        let p = Personal::load(&t, text.as_bytes()).unwrap();
        assert_eq!(
            saved(&p.faded(0).unwrap()),
            format!("{HEADER}\n2\t0\tnhà\tgõ\n")
        );
    }

    #[test]
    fn a_fade_takes_a_kept_line_as_reloading_its_file_would() {
        let t = table();
        let a: Vec<char> = "aàáảãạăằắẳẵặâầấẩẫậ".chars().collect();
        let mut text = format!("{HEADER}\n");
        let mut lines: Vec<String> = (a.iter())
            .flat_map(|x| a.iter().map(move |y| format!("1\t1\t{x}{y}")))
            .collect();
        lines.sort();
        for line in &lines {
            text.push_str(&format!("{line}\n"));
        }
        let p = Personal::load(&t, text.as_bytes()).unwrap();
        let f = p.faded(0).unwrap();
        let again = Personal::load(&t, saved(&f).as_bytes()).unwrap();
        assert!(f.new_weight() > 0, "a kept line must come back");
        assert_eq!(f.new_weight(), again.new_weight());
        assert_eq!(saved(&f), saved(&again));
    }

    #[test]
    fn a_pinned_word_keeps_its_counts_and_weighs_nothing_against_the_cap() {
        let t = table();
        let mut p = Personal::new(&t);
        for _ in 0..5 {
            learn(&mut p, "zorvek");
            learn(&mut p, "quazzle");
        }
        let pinned = HashSet::from(["zorvek".to_string()]);
        // Only quazzle weighs: 5 halved twice is 1.
        let f = p.faded_sparing(1, &pinned).unwrap();
        let text = saved(&f);
        assert!(text.contains("1\t5\tzorvek\n"), "{text}");
        assert!(text.contains("1\t1\tquazzle\n"), "{text}");
        assert!(p.faded_sparing(5, &pinned).is_none());
    }

    #[test]
    fn joining_takes_the_larger_count_so_joining_again_changes_nothing() {
        let t = table();
        let (mut p, mut q) = (Personal::new(&t), Personal::new(&t));
        for _ in 0..3 {
            learn(&mut p, "nhà zorvek");
        }
        for _ in 0..5 {
            learn(&mut q, "nhà zorvek");
        }
        learn(&mut q, "gõ");
        let j = p.joined(&q);
        let text = saved(&j);
        for line in ["1\t5\tzorvek", "2\t5\tnhà\tzorvek", "1\t1\tgõ"] {
            assert!(
                text.contains(&format!("{line}\n")),
                "{line} missing from\n{text}"
            );
        }
        assert_eq!(saved(&j.joined(&q)), text);
        assert_eq!(saved(&q.joined(&p)), text);
    }

    #[test]
    fn joining_counts_a_kept_line_once_whatever_its_case() {
        let t = table();
        let a: Vec<char> = "aàáảãạăằắẳẵặâầấẩẫậ".chars().collect();
        let mut lines: Vec<String> = (a.iter())
            .flat_map(|x| a.iter().map(move |y| format!("1\t1\t{x}{y}")))
            .collect();
        // Past the cap on spellings of `aa`, so loading keeps the line as read.
        lines.push("2\t7\tZorvek\tẶẶ".into());
        lines.push("1\t3\tzorvek".into());
        lines.sort();
        let text = format!("{HEADER}\n{}\n", lines.join("\n"));
        let p = Personal::load(&t, text.as_bytes()).unwrap();
        let other = Personal::load(&t, format!("{HEADER}\n2\t7\tzorvek\tặặ\n").as_bytes()).unwrap();
        assert!(saved(&p).contains("Zorvek\tẶẶ"), "kept as read");
        let joined = saved(&p.joined(&other)).to_lowercase();
        assert_eq!(joined.matches("zorvek\tặặ").count(), 1, "{joined}");
        let forgot = saved(&p.forgot("zorvek").unwrap()).to_lowercase();
        assert!(!forgot.contains("zorvek"), "{forgot}");
    }

    #[test]
    fn joining_keeps_a_count_too_large_for_one_line_at_the_largest() {
        let t = table();
        let big = format!("{HEADER}\n1\t{MAX_COUNT}\tzorvek\n1\t1\tzorvek\n");
        let p = Personal::load(&t, big.as_bytes()).unwrap();
        let joined = p.joined(&Personal::new(&t));
        assert_eq!(joined.new_words(), vec![("zorvek", MAX_COUNT)]);
    }

    #[test]
    fn new_words_are_the_learned_words_the_table_lacks() {
        let t = table();
        let mut p = Personal::new(&t);
        learn(&mut p, "nhà zorvek");
        learn(&mut p, "zorvek");
        assert_eq!(p.new_words(), vec![("zorvek", 2)]);
        assert!(p.forgot("nhà").is_none());
        assert!(p.forgot("Zorvek").unwrap().new_words().is_empty());
    }

    #[test]
    fn learned_words_hold_the_table_words_too() {
        let t = table();
        let mut p = Personal::new(&t);
        learn(&mut p, "nhà zorvek");
        learn(&mut p, "zorvek");
        assert_eq!(p.learned_words(), vec![("nhà", 1), ("zorvek", 2)]);
        assert_eq!(
            p.forgot("zorvek").unwrap().learned_words(),
            vec![("nhà", 1)]
        );
    }

    #[test]
    fn forgetting_a_word_drops_its_kept_lines_too() {
        let t = table();
        let a: Vec<char> = "aàáảãạăằắẳẵặâầấẩẫậ".chars().collect();
        let mut text = format!("{HEADER}\n");
        let mut lines: Vec<String> = (a.iter())
            .flat_map(|x| a.iter().map(move |y| format!("1\t1\t{x}{y}")))
            .collect();
        lines.push("1\t1\tzorvek".into());
        // Past the cap on spellings of `aa`, so loading keeps it.
        lines.push("2\t1\tzorvek\tặặ".into());
        lines.sort();
        for line in &lines {
            text.push_str(&format!("{line}\n"));
        }
        let p = Personal::load(&t, text.as_bytes()).unwrap();
        assert!(saved(&p).contains("zorvek\tặặ"));
        let f = p.forgot("zorvek").unwrap();
        assert!(!saved(&f).contains("zorvek"));
        assert!(f.new_id("zorvek").is_none_or(|id| f.learned(id) == 0));
    }

    #[test]
    fn lines_kept_for_another_table_are_not_halved() {
        let t = table();
        let a: Vec<char> = "aàáảãạăằắẳẵặâầấẩẫậ".chars().collect();
        let mut text = format!("{HEADER}\n");
        let mut lines: Vec<String> = (a.iter())
            .flat_map(|x| a.iter().map(move |y| format!("1\t4\t{x}{y}")))
            .collect();
        lines.push("1\t4\tzorvek".into());
        lines.sort();
        for line in &lines {
            text.push_str(&format!("{line}\n"));
        }
        let p = Personal::load(&t, text.as_bytes()).unwrap();
        let f = p.faded(0).unwrap();
        assert!(!saved(&f).contains("zorvek"));
        let text = saved(&f);
        let kept: Vec<String> = text.lines().skip(1).map(str::to_string).collect();
        assert!(!kept.is_empty(), "some lines must be kept");
        assert!(kept.iter().all(|l| lines.contains(l)));
    }

    #[test]
    fn a_broken_file_is_an_error() {
        let t = table();
        for text in [
            "",
            "something else\n",
            "timsen-personal 1\n2\t1\tgõ\n",
            "timsen-personal 1\n1\tx\tgõ\n",
        ] {
            assert!(Personal::load(&t, text.as_bytes()).is_err(), "{text:?}");
        }
    }
}
