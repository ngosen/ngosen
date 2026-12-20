//! Restoring a run while it is typed, one syllable at a time.

use std::sync::Arc;

use crate::extras::{Case, Extras, case_of};
use crate::shared::Shared;
use crate::table::{BOS, EOS, UNK};
use crate::{Counts, Personal, Table, ToneStyle, tone};

const START: [u32; 1] = [BOS];

mod fix;
mod selection;

pub use fix::{FIX_MARGIN, Fix, FixScoring, MARKS_MARGIN, MAX_KEEP_PENALTY, NEARBY_SHARE, Nearby};
pub use selection::{SURE_CONFIDENCE, Selected};

/// Where words and counts come from.
#[derive(Clone)]
enum Source<'t> {
    Table(Shared<'t, Table>),
    Personal(Shared<'t, Personal<'t>>),
}

impl<'t> Source<'t> {
    fn table(&self) -> &Table {
        match self {
            Source::Table(t) => t,
            Source::Personal(p) => p.table(),
        }
    }

    fn options(&self, plain: &str) -> Option<Vec<u32>> {
        match self {
            Source::Table(t) => t.options(plain).map(Iterator::collect),
            Source::Personal(p) => p.options(plain),
        }
    }

    fn word(&self, id: u32) -> &str {
        match self {
            Source::Table(t) => t.word(id),
            Source::Personal(p) => p.word(id),
        }
    }

    fn logp(&self, u: u32, v: u32, w: u32) -> f64 {
        match self {
            Source::Table(t) => t.logp(u, v, w),
            Source::Personal(p) => p.logp(u, v, w),
        }
    }

    fn context_left(&self, u: u32, v: u32) -> f64 {
        match self {
            Source::Table(t) => t.context_left(u, v),
            Source::Personal(p) => p.context_left(u, v),
        }
    }

    fn logp_left(&self, u: u32, v: u32, w: u32, left: f64) -> f64 {
        match self {
            Source::Table(t) => t.logp_left(u, v, w, left),
            Source::Personal(p) => p.logp_left(u, v, w, left),
        }
    }

    /// The id of a word as typed, in either tone placement, or `UNK`.
    fn id_of(&self, word: &str) -> u32 {
        let word = tone::stored_spelling(word);
        let t = self.table();
        let known = t
            .options(&tone::strip(&word))
            .and_then(|mut o| o.find(|&id| t.word(id) == word));
        let learned = || match self {
            Source::Personal(p) => p.new_id(&word),
            Source::Table(_) => None,
        };
        known.or_else(learned).unwrap_or(UNK)
    }
}

/// A run being typed. Each syllable adds one step to the Viterbi lattice, so asking for the best
/// spelling after every syllable costs one step, not a new search over the whole run. A clone shares
/// the table and the personal dictionary, and goes on independently.
#[derive(Clone)]
pub struct Typing<'t> {
    src: Source<'t>,
    /// The table's extras when this typing began.
    extras: Arc<Extras>,
    typed: Vec<String>,
    opts: Vec<Vec<u32>>,
    /// `kept[i][k]`: the text candidate k of syllable i stands for when the user typed it that way,
    /// or `None` when it is a guess spelled from the table.
    kept: Vec<Vec<Option<String>>>,
    /// `bonus[i][k]`: added to the score of candidate k of syllable i, as evidence from how it was
    /// typed ([`Table::restore_selection`]); zero elsewhere.
    bonus: Vec<Vec<f64>>,
    /// `scores[i][a * opts[i].len() + b]`: best path through syllable i ending with candidate a of
    /// syllable i - 1 and candidate b of syllable i.
    scores: Vec<Vec<f64>>,
    /// `back[i]`, same shape: the candidate of syllable i - 2 on that path.
    back: Vec<Vec<usize>>,
    /// What the case of each syllable as typed says; see [`Typing::mid_sentence`].
    case: Vec<Case>,
    starts_sentence: bool,
    /// Words that may be meant as typed though the table reads them with marks, and what that
    /// reading loses; see [`Typing::or_as_typed`].
    as_typed: Option<AsTyped>,
}

/// What reading a syllable typed without marks as typed loses against a word the table does not
/// know, given the syllable typed before it, if any, and this one, both in lowercase; `None` where
/// it is never read so.
pub type AsTyped = Arc<dyn Fn(Option<&str>, &str) -> Option<f64> + Send + Sync>;

impl Typing<'static> {
    /// A run that shares the table instead of borrowing it, so it can be kept anywhere.
    pub fn shared(table: Arc<Table>) -> Typing<'static> {
        Typing::from_source(Source::Table(Shared::Owned(table)))
    }

    /// Like [`Typing::with_personal`], sharing the dictionary.
    pub fn with_shared_personal(personal: Arc<Personal<'static>>) -> Typing<'static> {
        Typing::from_source(Source::Personal(Shared::Owned(personal)))
    }
}

impl<'t> Typing<'t> {
    pub fn new(table: &'t Table) -> Typing<'t> {
        Typing::from_source(Source::Table(Shared::Borrowed(table)))
    }

    /// Typing with the user's learned counts on top of the table's.
    pub fn with_personal(personal: &'t Personal<'t>) -> Typing<'t> {
        Typing::from_source(Source::Personal(Shared::Borrowed(personal)))
    }

    /// Adds a syllable that only serves as context, as it is: never guessed again.
    pub(crate) fn push_context(&mut self, word: &str) {
        self.push_kept(word, &[word]);
    }

    fn from_source(src: Source<'t>) -> Typing<'t> {
        Typing {
            extras: src.table().extras(),
            src,
            typed: Vec::new(),
            opts: Vec::new(),
            kept: Vec::new(),
            bonus: Vec::new(),
            scores: Vec::new(),
            back: Vec::new(),
            case: Vec::new(),
            starts_sentence: true,
            as_typed: None,
        }
    }

    /// Lets a syllable typed without marks for which `cost` gives one, such as an English word,
    /// also be read as typed: one more candidate, scored as a word the table does not know less
    /// that cost, so that the words around it decide between it and the table's spellings.
    pub fn or_as_typed(mut self, cost: AsTyped) -> Typing<'t> {
        self.as_typed = Some(cost);
        self
    }

    /// Says the run goes on a sentence already begun, as after a comma: a capital on its first
    /// syllable then marks a name, as on any later one. By default a run starts a sentence, whose
    /// first capital says nothing. Only a table with extras ([`Table::load_extras`]) reads capitals.
    pub fn mid_sentence(mut self) -> Typing<'t> {
        self.starts_sentence = false;
        self
    }

    /// What a capital adds to candidate `w` of a syllable whose case is `case`.
    fn capital(&self, case: Case, w: u32) -> f64 {
        if case == Some(true) {
            self.extras.capital(w)
        } else {
            0.0
        }
    }

    /// Adds the next syllable. One typed without marks is guessed; one typed with marks is kept as
    /// typed and only serves as context.
    pub fn push(&mut self, syllable: &str) {
        let plain = syllable.to_lowercase();
        if tone::strip(&plain) != plain {
            return self.push_kept(syllable, &[syllable]);
        }
        let mut o = self.src.options(&plain).unwrap_or_else(|| vec![UNK]);
        let mut kept = vec![None; o.len()];
        let mut bonus = vec![0.0; o.len()];
        // A word the table does not know is already read as typed.
        if o != [UNK]
            && let Some(cost) = &self.as_typed
            && let Some(cost) = cost(
                self.typed.last().map(|w| w.to_lowercase()).as_deref(),
                &plain,
            )
        {
            o.push(UNK);
            kept.push(Some(syllable.to_string()));
            bonus.push(-cost);
        }
        self.push_options(syllable, o, kept, bonus);
    }

    /// Adds a word the input method could read two ways: as it interpreted the keys (`tét`) and as
    /// the raw letters (`test`). Both are kept as typed; the context chooses, and an equal score
    /// keeps the interpreted one. Raw letters the table does not know are never chosen: unknown
    /// words share one pooled count, which would let any string of keys outscore a real word.
    pub fn push_either(&mut self, interpreted: &str, raw: &str) {
        if interpreted.to_lowercase() == raw.to_lowercase() || self.id_of(raw) == UNK {
            return self.push_kept(interpreted, &[interpreted]);
        }
        self.push_kept(interpreted, &[interpreted, raw]);
    }

    fn push_kept(&mut self, typed: &str, readings: &[&str]) {
        let o = readings.iter().map(|r| self.id_of(r)).collect();
        let kept = readings.iter().map(|r| Some(r.to_string())).collect();
        let bonus = vec![0.0; readings.len()];
        self.push_options(typed, o, kept, bonus);
    }

    fn id_of(&self, word: &str) -> u32 {
        self.src.id_of(word)
    }

    /// Adds a syllable guessed among `o`, candidate k scoring `bonus[k]` more.
    pub(crate) fn push_weighed(&mut self, typed: &str, o: Vec<u32>, bonus: Vec<f64>) {
        let kept = vec![None; o.len()];
        self.push_options(typed, o, kept, bonus);
    }

    fn push_options(
        &mut self,
        typed: &str,
        o: Vec<u32>,
        kept: Vec<Option<String>>,
        bonus: Vec<f64>,
    ) {
        let n = self.opts.len();
        let before = self.typed.last().map(String::as_str);
        let case = case_of(typed, n == 0 && self.starts_sentence, before);
        let capital: Vec<f64> = (o.iter().zip(&bonus))
            .map(|(&w, &b)| self.capital(case, w) + b)
            .collect();
        let (pp, prev) = (self.opts_at(n, 2), self.opts_at(n, 1));
        let score: &[f64] = if n == 0 { &[0.0] } else { &self.scores[n - 1] };
        let mut next = vec![f64::NEG_INFINITY; prev.len() * o.len()];
        let mut bp = vec![0; prev.len() * o.len()];
        let left: Vec<f64> = (prev.iter())
            .flat_map(|&v| pp.iter().map(move |&u| (u, v)))
            .map(|(u, v)| self.src.context_left(u, v))
            .collect();
        for (b, &v) in prev.iter().enumerate() {
            for (c, &w) in o.iter().enumerate() {
                let cell = b * o.len() + c;
                for (a, &u) in pp.iter().enumerate() {
                    let l = left[b * pp.len() + a];
                    let s = score[a * prev.len() + b] + self.src.logp_left(u, v, w, l) + capital[c];
                    // Strictly greater keeps the first best, as numpy's argmax does.
                    if a == 0 || s > next[cell] {
                        next[cell] = s;
                        bp[cell] = a;
                    }
                }
            }
        }
        self.typed.push(typed.to_string());
        self.opts.push(o);
        self.kept.push(kept);
        self.bonus.push(bonus);
        self.scores.push(next);
        self.back.push(bp);
        self.case.push(case);
    }

    /// Removes the last syllable, as backspace over a whole syllable would.
    pub fn pop(&mut self) {
        self.typed.pop();
        self.opts.pop();
        self.kept.pop();
        self.bonus.pop();
        self.scores.pop();
        self.back.pop();
        self.case.pop();
    }

    pub fn len(&self) -> usize {
        self.typed.len()
    }

    pub fn is_empty(&self) -> bool {
        self.typed.is_empty()
    }

    /// Best spelling of every syllable so far, for a run that may still go on. Earlier words can
    /// change as later ones arrive.
    pub fn guess(&self, style: ToneStyle) -> Vec<String> {
        self.spell(&self.best_path(false), style)
    }

    /// Best spelling of the run once it has ended; the same as [`Table::restore`].
    pub fn finish(&self, style: ToneStyle) -> Vec<String> {
        self.spell(&self.best_path(true), style)
    }

    /// Candidates of syllable `n - back`, or `<s>` before the run.
    fn opts_at(&self, n: usize, back: usize) -> &[u32] {
        if n >= back {
            &self.opts[n - back]
        } else {
            &START
        }
    }

    fn best_path(&self, ended: bool) -> Vec<usize> {
        let n = self.opts.len();
        if n == 0 {
            return Vec::new();
        }
        let (pp, prev, score) = (self.opts_at(n, 2), self.opts_at(n, 1), &self.scores[n - 1]);
        let (mut best, mut a, mut b) = (f64::NEG_INFINITY, 0, 0);
        for (i, &u) in pp.iter().enumerate() {
            for (j, &v) in prev.iter().enumerate() {
                let end = if ended { self.src.logp(u, v, EOS) } else { 0.0 };
                let s = score[i * prev.len() + j] + end;
                if (i == 0 && j == 0) || s > best {
                    (best, a, b) = (s, i, j);
                }
            }
        }
        let mut picks = vec![b, a];
        for k in (2..n).rev() {
            (a, b) = (self.back[k][a * self.opts[k].len() + b], a);
            picks.push(a);
        }
        picks.truncate(n);
        picks.reverse();
        picks
    }

    /// The picks spelled, then respelled where the run types a listed name or saying.
    fn spell(&self, picks: &[usize], style: ToneStyle) -> Vec<String> {
        let mut out: Vec<String> = (picks.iter().enumerate())
            .map(|(i, &k)| self.spell_one(i, k, style))
            .collect();
        for (i, word) in self.list_words(picks).into_iter().enumerate() {
            if let Some(word) = word {
                out[i] = tone::apply_case(&self.typed[i], &tone::with_style(&word, style));
            }
        }
        out
    }

    /// The words the lists give the picks; a syllable typed with marks keeps them.
    fn list_words(&self, picks: &[usize]) -> Vec<Option<String>> {
        let extras = &self.extras;
        if !extras.has_lists() {
            return vec![None; picks.len()];
        }
        let plain: Vec<String> = self.typed.iter().map(|t| tone::strip(t)).collect();
        let mut words = extras.respell(&plain, &self.case);
        for (i, word) in words.iter_mut().enumerate() {
            if self.kept[i][picks[i]].is_some() {
                *word = None;
            }
        }
        words
    }

    /// Which syllables of [`Typing::guess`], or of [`Typing::finish`] when `ended`, a listed name or
    /// saying spells, so a caller can trust them where it would not trust a guess, such as at the
    /// start of a sentence.
    pub fn listed(&self, ended: bool) -> Vec<bool> {
        let picks = self.best_path(ended);
        self.list_words(&picks)
            .iter()
            .map(Option::is_some)
            .collect()
    }

    /// Candidate k of syllable i, spelled for output.
    fn spell_one(&self, i: usize, k: usize, style: ToneStyle) -> String {
        if let Some(text) = &self.kept[i][k] {
            return text.clone();
        }
        let (id, typed) = (self.opts[i][k], &self.typed[i]);
        if id == UNK {
            return typed.clone();
        }
        tone::apply_case(typed, &tone::with_style(self.src.word(id), style))
    }

    /// Spellings of each of the last `last` syllables, best first, with how sure the model is of the
    /// best one. `ended` says whether the run is over, as for [`Typing::finish`].
    pub fn choices(&self, last: usize, ended: bool, style: ToneStyle) -> Vec<Choices> {
        let from = self.opts.len().saturating_sub(last);
        self.max_marginals(from, ended)
            .iter()
            .enumerate()
            .map(|(j, mm)| {
                let i = from + j;
                let mut order: Vec<usize> = (0..mm.len()).collect();
                order.sort_by(|&x, &y| mm[y].total_cmp(&mm[x]));
                let top = mm[order[0]];
                let mass: f64 = mm.iter().map(|&m| (m - top).exp()).sum();
                Choices {
                    spellings: order
                        .iter()
                        .take(3)
                        .map(|&k| self.spell_one(i, k, style))
                        .collect(),
                    confidence: 1.0 / mass,
                }
            })
            .collect()
    }

    /// For syllables `from..`, the score of the best path through each of their candidates. A
    /// backward pass over those syllables meets the stored forward scores.
    fn max_marginals(&self, from: usize, ended: bool) -> Vec<Vec<f64>> {
        let n = self.opts.len();
        if from >= n {
            return Vec::new();
        }
        let (pp, prev) = (self.opts_at(n, 2), self.opts_at(n, 1));
        // beta[a * cur.len() + b]: best score of the rest of the run after candidates a, b
        let mut beta: Vec<f64> = (0..pp.len() * prev.len())
            .map(|c| {
                if ended {
                    self.src.logp(pp[c / prev.len()], prev[c % prev.len()], EOS)
                } else {
                    0.0
                }
            })
            .collect();
        let mut out = Vec::with_capacity(n - from);
        for i in (from..n).rev() {
            let (left, cur) = (self.opts_at(i, 1), &self.opts[i]);
            let width = cur.len();
            out.push(
                (0..width)
                    .map(|b| {
                        (0..left.len())
                            .map(|a| self.scores[i][a * width + b] + beta[a * width + b])
                            .fold(f64::NEG_INFINITY, f64::max)
                    })
                    .collect(),
            );
            if i == from {
                break;
            }
            let left2 = self.opts_at(i, 2);
            let mut next = vec![f64::NEG_INFINITY; left2.len() * left.len()];
            for (x, &u) in left2.iter().enumerate() {
                for (a, &v) in left.iter().enumerate() {
                    let l = self.src.context_left(u, v);
                    for (b, &w) in cur.iter().enumerate() {
                        let s = self.src.logp_left(u, v, w, l)
                            + self.capital(self.case[i], w)
                            + self.bonus[i][b]
                            + beta[a * width + b];
                        let cell = &mut next[x * left.len() + a];
                        *cell = cell.max(s);
                    }
                }
            }
            beta = next;
        }
        out.reverse();
        out
    }
}

/// The spellings of one syllable, best first (at most three), and the model's confidence in the
/// first: its share of the probability over all spellings, each scored by its best path.
#[derive(Clone, Debug, PartialEq)]
pub struct Choices {
    pub spellings: Vec<String>,
    pub confidence: f64,
}

/// Confidence a crude raw reading needs before it replaces the interpreted one: turning `sẽ` into
/// `sex` costs far more than leaving an English word as the input method read it.
pub const SENSITIVE_CONFIDENCE: f64 = 0.9999;

/// Confidence one reading of the keys needs to replace the other: the raw reading at a word's end
/// ([`crate::Run::new`]), and the keys shown while a word is typed ([`crate::shows_keys_at`]).
pub const RAW_CONFIDENCE: f64 = 0.99;

/// Crude English words whose keys an input method turns into a Vietnamese or a shorter word.
const SENSITIVE: [&str; 4] = ["ass", "piss", "sex", "tits"];

/// The confidence `raw` needs to be shown: `threshold`, or [`SENSITIVE_CONFIDENCE`] for a crude word.
pub(crate) fn needed(raw: &str, threshold: f64) -> f64 {
    if SENSITIVE.contains(&raw.to_lowercase().as_str()) {
        threshold.max(SENSITIVE_CONFIDENCE)
    } else {
        threshold
    }
}

impl Choices {
    /// Whether the raw reading should replace the interpreted one: it ranks first with at least
    /// `threshold` confidence, or [`SENSITIVE_CONFIDENCE`] when it is a crude word.
    pub fn takes_raw(&self, raw: &str, threshold: f64) -> bool {
        self.spellings.len() >= 2
            && self.spellings[0] == raw
            && self.confidence >= needed(raw, threshold)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> Table {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/tiny.timsen");
        Table::open(path).unwrap()
    }

    fn path_score(t: &Table, path: &[u32], ended: bool) -> f64 {
        let mut ctx = (BOS, BOS);
        let mut s = 0.0;
        for &w in path {
            s += t.logp(ctx.0, ctx.1, w);
            ctx = (ctx.1, w);
        }
        if ended {
            s + t.logp(ctx.0, ctx.1, EOS)
        } else {
            s
        }
    }

    /// Best score over every combination of candidates, for checking the lattice. Paths are not
    /// compared because equal scores may break either way.
    fn brute_force(t: &Table, opts: &[Vec<u32>], ended: bool) -> f64 {
        let mut best = f64::NEG_INFINITY;
        let mut idx = vec![0; opts.len()];
        loop {
            let path: Vec<u32> = idx.iter().zip(opts).map(|(&k, o)| o[k]).collect();
            best = best.max(path_score(t, &path, ended));
            let mut i = opts.len();
            loop {
                if i == 0 {
                    return best;
                }
                i -= 1;
                idx[i] += 1;
                if idx[i] < opts[i].len() {
                    break;
                }
                idx[i] = 0;
            }
        }
    }

    fn restored(typing: Typing, keys: &str) -> String {
        let mut typing = typing;
        for w in keys.split(' ') {
            typing.push(w);
        }
        typing.finish(ToneStyle::New).join(" ")
    }

    #[test]
    fn a_word_read_as_typed_competes_at_its_cost() {
        let t = table();
        let keys = "toi go phim rat nhanh";
        let plain = restored(Typing::new(&t), keys);
        assert!(plain.contains("rất"), "{plain}");
        let costing = |cost: f64| {
            let at: AsTyped = Arc::new(move |_, w| (w == "rat").then_some(cost));
            restored(Typing::new(&t).or_as_typed(at), keys)
        };
        // Far cheaper than any reading the table has: kept as typed.
        assert_eq!(costing(-100.0), plain.replace("rất", "rat"));
        // Far dearer: the table's reading, as without it.
        assert_eq!(costing(100.0), plain);
    }

    #[test]
    fn no_cost_leaves_the_guess_as_it_was_and_the_word_before_is_given() {
        let t = table();
        let keys = "toi go phim rat nhanh";
        let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
        let log = Arc::clone(&seen);
        let at: AsTyped = Arc::new(move |before: Option<&str>, w: &str| {
            log.lock()
                .unwrap()
                .push((before.map(str::to_string), w.to_string()));
            None
        });
        assert_eq!(
            restored(Typing::new(&t).or_as_typed(at), keys),
            restored(Typing::new(&t), keys)
        );
        let seen = seen.lock().unwrap();
        assert_eq!(seen[0], (None, "toi".to_string()));
        assert_eq!(seen[3], (Some("phim".to_string()), "rat".to_string()));
    }

    #[test]
    fn every_prefix_matches_exhaustive_search() {
        let t = table();
        let runs = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/tiny.runs"
        ));
        for run in runs.unwrap().lines() {
            let mut typing = Typing::new(&t);
            for w in run.split(' ') {
                typing.push(w);
                for ended in [false, true] {
                    let ids: Vec<u32> = typing
                        .best_path(ended)
                        .iter()
                        .enumerate()
                        .map(|(i, &k)| typing.opts[i][k])
                        .collect();
                    let got = path_score(&t, &ids, ended);
                    assert_eq!(
                        got,
                        brute_force(&t, &typing.opts, ended),
                        "{run} ended={ended}"
                    );
                }
            }
        }
    }

    /// Best score over all paths that put candidate k at syllable i.
    fn brute_marginal(t: &Table, opts: &[Vec<u32>], i: usize, k: usize, ended: bool) -> f64 {
        let mut fixed = opts.to_vec();
        fixed[i] = vec![opts[i][k]];
        brute_force(t, &fixed, ended)
    }

    #[test]
    fn choices_match_exhaustive_search() {
        let t = table();
        let runs = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/tiny.runs"
        ));
        for run in runs.unwrap().lines() {
            let mut typing = Typing::new(&t);
            for w in run.split(' ') {
                typing.push(w);
                for ended in [false, true] {
                    let from = typing.len().saturating_sub(3);
                    for (j, mm) in typing.max_marginals(from, ended).iter().enumerate() {
                        for (k, &m) in mm.iter().enumerate() {
                            let want = brute_marginal(&t, &typing.opts, from + j, k, ended);
                            assert!(
                                (m - want).abs() < 1e-9,
                                "{run} ended={ended} syllable {} candidate {k}",
                                from + j
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn choices_lead_with_the_guess() {
        let t = table();
        let mut typing = Typing::new(&t);
        for w in ["nguoi", "ta", "co", "go", "cua"] {
            typing.push(w);
        }
        let choices = typing.choices(3, false, ToneStyle::New);
        assert_eq!(choices.len(), 3);
        let guess = typing.guess(ToneStyle::New);
        for (c, g) in choices.iter().zip(&guess[2..]) {
            assert_eq!(&c.spellings[0], g);
            assert!(c.confidence > 0.0 && c.confidence <= 1.0);
        }
        assert!(choices[1].spellings.contains(&"gỗ".to_string()));
    }

    #[test]
    fn a_word_with_one_spelling_is_certain() {
        let t = table();
        let mut typing = Typing::new(&t);
        for w in ["nha", "xyzzy"] {
            typing.push(w);
        }
        let last = &typing.choices(1, true, ToneStyle::New)[0];
        assert_eq!(last.spellings, ["xyzzy"]);
        assert_eq!(last.confidence, 1.0);
    }

    #[test]
    fn pop_undoes_push() {
        let t = table();
        let mut typing = Typing::new(&t);
        for w in ["nha", "ta", "co", "go"] {
            typing.push(w);
        }
        let before = typing.guess(ToneStyle::New);
        typing.push("quy");
        typing.pop();
        assert_eq!(typing.guess(ToneStyle::New), before);
        assert_eq!(typing.len(), 4);
    }

    #[test]
    fn an_open_run_and_an_ended_one_can_differ() {
        let t = table();
        let mut typing = Typing::new(&t);
        for w in ["ban", "thich", "go"] {
            typing.push(w);
        }
        assert_eq!(typing.guess(ToneStyle::New)[2], "gõ");
        assert_eq!(typing.finish(ToneStyle::New)[2], "gỗ");
    }

    #[test]
    fn a_later_word_changes_an_earlier_guess() {
        let t = table();
        let mut typing = Typing::new(&t);
        for w in ["nguoi", "ta", "co", "go"] {
            typing.push(w);
        }
        typing.push("quy");
        assert_eq!(typing.guess(ToneStyle::New)[3], "gỗ");
        typing.pop();
        typing.push("cua");
        assert_eq!(typing.guess(ToneStyle::New)[3], "gõ");
    }

    #[test]
    fn a_marked_word_is_kept_and_steers_its_neighbours() {
        let t = table();
        for (last, want) in [("quý", "gỗ"), ("cửa", "gõ")] {
            let mut typing = Typing::new(&t);
            for w in ["nguoi", "ta", "co", "go", last] {
                typing.push(w);
            }
            assert_eq!(typing.finish(ToneStyle::New)[3..], [want, last]);
        }
    }

    #[test]
    fn a_marked_word_is_found_in_either_tone_placement() {
        let t = table();
        let mut typing = Typing::new(&t);
        typing.push("Hòa");
        assert_eq!(typing.guess(ToneStyle::New), ["Hòa"]);
        assert_ne!(typing.opts[0][0], UNK);
        assert_eq!(typing.id_of("hoà"), typing.opts[0][0]);
    }

    #[test]
    fn an_unknown_raw_reading_never_wins() {
        let t = table();
        let mut typing = Typing::new(&t);
        for w in ["nhà", "ta", "có"] {
            typing.push(w);
        }
        typing.push_either("gỗ", "goox");
        typing.push_either("quý", "quys");
        // Unknown words share one pooled count, which on a real table outscores most real words.
        let ids = [[typing.id_of("gỗ")], [typing.id_of("quý")]];
        assert_eq!(typing.opts[3..], ids);
        assert_eq!(typing.finish(ToneStyle::New)[3..], ["gỗ", "quý"]);
    }

    #[test]
    fn either_reading_follows_the_context() {
        let t = table();
        let mut typing = Typing::new(&t);
        typing.push("mở");
        typing.push_either("fìle", "file");
        typing.push("code");
        assert_eq!(typing.finish(ToneStyle::New), ["mở", "file", "code"]);
        typing.pop();
        typing.pop();
        typing.push_either("tét", "test");
        assert_eq!(typing.finish(ToneStyle::New)[1], "tét");
    }

    fn ranked(first: &str, second: &str, confidence: f64) -> Choices {
        let spellings = vec![first.to_string(), second.to_string()];
        Choices {
            spellings,
            confidence,
        }
    }

    #[test]
    fn raw_reading_needs_to_rank_first_with_the_threshold() {
        assert!(ranked("test", "tét", 0.995).takes_raw("test", 0.99));
        assert!(!ranked("test", "tét", 0.98).takes_raw("test", 0.99));
        assert!(!ranked("tét", "test", 0.995).takes_raw("test", 0.99));
        let alone = Choices {
            spellings: vec!["test".to_string()],
            confidence: 1.0,
        };
        assert!(!alone.takes_raw("test", 0.99));
    }

    #[test]
    fn crude_raw_reading_needs_near_certainty() {
        assert!(!ranked("sex", "sẽ", 0.9988).takes_raw("sex", 0.99));
        assert!(!ranked("Sex", "Sẽ", 0.9988).takes_raw("Sex", 0.99));
        assert!(ranked("sex", "sẽ", SENSITIVE_CONFIDENCE).takes_raw("sex", 0.99));
        // A caller asking for more than the floor still gets what it asked for.
        assert!(!ranked("sex", "sẽ", 0.99995).takes_raw("sex", 0.99999));
    }
}
