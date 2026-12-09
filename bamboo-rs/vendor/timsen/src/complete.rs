//! Word completion: the words a typist most likely means from the first letters of a word.

use std::cmp::Ordering;
use std::collections::HashMap;

use crate::table::{BOS, EOS, UNK};
use crate::typing::needed;
use crate::{Counts, MIN_COUNT, Personal, RAW_CONFIDENCE, Table, ToneStyle, tone};

/// A word that is not a syllable is offered only if the table saw it this often.
pub const MIN_FOREIGN_COUNT: f64 = 500.0;

/// A learned word the table lacks is offered only once learned this often, so one slip is not
/// offered back.
pub const MIN_LEARNED_COUNT: u64 = 3;

/// The first words [`Completer::phrases`] goes on from: what was typed rarely means more of them.
const PHRASE_FIRST: usize = 3;

/// The runs [`Completer::phrases`] makes from one first word, so one word does not fill the box.
const PHRASE_NEXT: usize = 2;

const ONSETS: [&str; 26] = [
    "ngh", "ng", "nh", "ch", "gh", "gi", "kh", "ph", "qu", "th", "tr", "b", "c", "d", "g", "h",
    "k", "l", "m", "n", "p", "r", "s", "t", "v", "x",
];
const CODAS: [&str; 8] = ["ch", "ng", "nh", "c", "m", "n", "p", "t"];
const VOWELS: &[u8] = b"aeiouy";

/// Completes words from the table. Built once when completion is turned on, since it sorts the
/// whole vocabulary; each call then reads only the words that start with what was typed.
pub struct Completer {
    /// Per id, the word in lower case without marks, or empty for words never offered.
    plain: Vec<Box<str>>,
    /// Offered ids sorted by unmarked form.
    by_plain: Vec<u32>,
    /// What [`Completer::with_rule`] was given, if anything.
    rule: Option<Rule>,
    /// The other spelling of each word of [`Completer::with_twins`], both ways.
    twins: HashMap<u32, u32>,
    /// What [`Completer::with_floor`] was given, or 0 for none.
    floor: f64,
}

type Keeps = dyn Fn(&str, &str) -> bool + Send + Sync;

/// Which words the box may offer, of those it offers without a rule.
struct Rule {
    /// Per id, whether the word is offered without being learned.
    shows: Vec<bool>,
    /// Whether any other word is offered once learned [`MIN_LEARNED_COUNT`] times.
    keeps: Box<Keeps>,
}

impl Completer {
    /// Indexes the words of `table` worth offering: those shaped like a Vietnamese syllable, and
    /// other words of ASCII letters with a vowel seen at least [`MIN_FOREIGN_COUNT`] times.
    pub fn new(table: &Table) -> Completer {
        let plain: Vec<Box<str>> = (0..table.len() as u32)
            .map(|id| {
                let p = tone::strip(table.word(id));
                let offered = id > UNK && (is_syllable(&p) || is_foreign(&p, table.uni(id)));
                if offered { p.into() } else { "".into() }
            })
            .collect();
        let mut by_plain: Vec<u32> = (0..plain.len() as u32)
            .filter(|&id| !plain[id as usize].is_empty())
            .collect();
        by_plain.sort_by(|&a, &b| plain[a as usize].cmp(&plain[b as usize]));
        Completer {
            plain,
            by_plain,
            rule: None,
            twins: HashMap::new(),
            floor: 0.0,
        }
    }

    /// [`Completer::new`] for a caller that knows how words are spelled, since the table counts
    /// typos too. The rule only takes words away: one that [`Completer::new`] never offers stays
    /// out. Both functions get a lowercase word in the new tone placement and in the old one
    /// (`hoà`, `hòa`). `shows` says whether a word of the table is offered; it is asked once for
    /// each, here. `keeps` says whether a word it turns down, or one the table lacks, is offered
    /// once learned [`MIN_LEARNED_COUNT`] times; it is asked while completing.
    /// [`Completer::raw_share`] gives the same with a rule as without.
    pub fn with_rule(
        table: &Table,
        shows: impl Fn(&str, &str) -> bool,
        keeps: impl Fn(&str, &str) -> bool + Send + Sync + 'static,
    ) -> Completer {
        let mut completer = Completer::new(table);
        let shows = (completer.plain.iter().zip(0u32..))
            .map(|(plain, id)| !plain.is_empty() && in_both_styles(table.word(id), &shows))
            .collect();
        completer.rule = Some(Rule {
            shows,
            keeps: Box::new(keeps),
        });
        completer
    }

    /// Offers one row for each of `pairs`, two spellings of one word (`lý`, `lí`): the spelling
    /// that ranks higher, and another word takes the free row if there is one. Pairs are
    /// taken in order, and one is skipped if a word of it is already paired or the table lacks it.
    /// `table` is the one the completer was built from. Only [`Completer::complete`],
    /// [`Completer::complete_learned`] and [`Completer::complete_boosted`] change; a boost can make
    /// either spelling the one that ranks higher.
    pub fn with_twins(mut self, table: &Table, pairs: &[(&str, &str)]) -> Completer {
        for (a, b) in pairs {
            let (a, b) = (id_of(table, a), id_of(table, b));
            let free = |id| id != UNK && !self.twins.contains_key(&id);
            if a != b && free(a) && free(b) {
                self.twins.extend([(a, b), (b, a)]);
            }
        }
        self
    }

    /// Leaves out, when what was typed is itself a word the box offers, the words counted fewer
    /// than `1 / ratio` times as often as it (`nhân` → nhâng), so a finished word is not shown
    /// rare longer ones. Words seen after the context stay. Only [`Completer::complete`],
    /// [`Completer::complete_learned`] and [`Completer::complete_boosted`] change; a ratio that is
    /// not positive leaves out nothing.
    pub fn with_floor(mut self, ratio: f64) -> Completer {
        self.floor = if ratio > 0.0 { ratio } else { 0.0 };
        self
    }

    /// Up to `n` words that `typed` can grow into, most likely first after `context`, the words
    /// shown before it (as restored, not as typed). `typed` is the word so far as the input method
    /// composed it (`tié`), `keys` the keys pressed for it (`ties`), so a word spelled by its keys,
    /// such as `test`, matches too. A word is offered only if it is longer than what was typed.
    /// Words take the case of `typed`: a capital first letter, or all capitals, and the tone
    /// placement of `style`.
    pub fn complete(
        &self,
        table: &Table,
        context: &[&str],
        typed: &str,
        keys: &str,
        n: usize,
        style: ToneStyle,
    ) -> Vec<String> {
        self.offer(Source::Table(table), context, typed, keys, n, style, None)
    }

    /// [`Completer::complete`] with the learned counts on top of the table's: words learned after
    /// the context are candidates too, as are learned words the table lacks once learned
    /// [`MIN_LEARNED_COUNT`] times. Words are scored as restoring scores them, except that a
    /// learned word the table lacks scores by its own counts and not as `<unk>`. `self` must be
    /// built for `personal`'s table.
    pub fn complete_learned(
        &self,
        personal: &Personal,
        context: &[&str],
        typed: &str,
        keys: &str,
        n: usize,
        style: ToneStyle,
    ) -> Vec<String> {
        self.offer(
            Source::Learned(personal),
            context,
            typed,
            keys,
            n,
            style,
            None,
        )
    }

    /// [`Completer::complete_learned`] with `boost` of each word, spelled as the table or the
    /// learned counts hold it, added to its score, the model's log score, so the caller can rank
    /// words by what it knows of them, such as when each was last used. A boost that is not finite
    /// counts as none. Only words that fit what was typed and that the completer's rule shows are
    /// scored: every one seen after the context, and of the rest those with the `4 * n` highest
    /// counts (`8 * n` with twins), so a boost can lift a word its count alone leaves out of the
    /// box, but not one further down.
    #[allow(clippy::too_many_arguments)]
    pub fn complete_boosted(
        &self,
        personal: &Personal,
        context: &[&str],
        typed: &str,
        keys: &str,
        n: usize,
        style: ToneStyle,
        boost: &dyn Fn(&str) -> f64,
    ) -> Vec<String> {
        let source = Source::Learned(personal);
        self.offer(source, context, typed, keys, n, style, Some(boost))
    }

    /// Up to `n` words the box offers that were seen after `context`, by the table and what was
    /// learned, each with its score after the context, best first; none with no context or after
    /// an unknown word. For the box before a letter is typed: the caller decides how high the
    /// first must score. Scores back off from trigrams to bigrams, so they need not sum to one.
    pub fn next_words(
        &self,
        personal: &Personal,
        context: &[&str],
        n: usize,
        style: ToneStyle,
    ) -> Vec<(String, f64)> {
        let source = Source::Learned(personal);
        let table = source.table();
        if n == 0 || context.is_empty() || self.plain.len() != table.len() {
            return Vec::new();
        }
        let (u, v) = source.context_ids(context);
        // Unknown words share one id, so their followers belong to none of them.
        if v == UNK {
            return Vec::new();
        }
        let mut words: Vec<(u32, f64)> = Vec::new();
        for (p, id) in self.scored_after(source, u, v) {
            if words.len() == n {
                break;
            }
            if self
                .twins
                .get(&id)
                .is_none_or(|t| words.iter().all(|w| w.0 != *t))
            {
                words.push((id, p));
            }
        }
        words
            .into_iter()
            .map(|(id, p)| (tone::with_style(source.word(id), style), p))
            .collect()
    }

    /// The word the table saw most often after the last word of `context` and then `word`, with
    /// the share of the times it saw `word` there that this word came next. `None` when no word
    /// the box offers was seen there. Only `completion_eval --phrases` reads it; the box itself
    /// offers single words.
    #[doc(hidden)]
    pub fn follower(&self, table: &Table, context: &[&str], word: &str) -> Option<(String, f64)> {
        if self.plain.len() != table.len() {
            return None;
        }
        let (_, v) = context_ids(table, context);
        let w = id_of(table, word);
        let seen = table.bigram(v, w);
        if w == UNK || seen <= 0.0 {
            return None;
        }
        let (count, x) = table
            .trigram_next(v, w)
            .filter(|&x| self.plain.get(x as usize).is_some_and(|p| !p.is_empty()))
            .filter(|&x| self.allows(Source::Table(table), x))
            .map(|x| (table.trigram(v, w, x), x))
            .max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)))?;
        Some((table.word(x).to_string(), (count / seen).min(1.0)))
    }

    /// Up to `n` runs of `words` words (2 or 3) that begin with a word `typed` is or grows into
    /// (`cong` → công ty, `troi` → trời ơi, trời đất), best first by how likely the whole run is
    /// after `context`, by the table and what was learned. `typed` and `keys` are as for
    /// [`Completer::complete`]. Each word after the first must take at least `least[0]` of what
    /// follows the words before it; a third word that takes less than `least[1]` leaves the run at
    /// two. Runs take the case of `typed` and the tone placement of `style`.
    #[allow(clippy::too_many_arguments)]
    pub fn phrases(
        &self,
        personal: &Personal,
        context: &[&str],
        typed: &str,
        keys: &str,
        words: usize,
        n: usize,
        least: [f64; 2],
        style: ToneStyle,
    ) -> Vec<String> {
        let source = Source::Learned(personal);
        if n == 0 || words < 2 || typed.is_empty() || self.plain.len() != source.table().len() {
            return Vec::new();
        }
        let (u, v) = source.context_ids(context);
        let mut runs: Vec<(f64, Vec<u32>)> = Vec::new();
        for (p1, w) in self.first_words(source, u, v, typed, keys) {
            for (p2, x) in self.scored_after(source, v, w) {
                if p2 < least[0] || runs.iter().filter(|r| r.1[0] == w).count() == PHRASE_NEXT {
                    break;
                }
                let third = (words >= 3)
                    .then(|| self.scored_after(source, w, x).into_iter().next())
                    .flatten()
                    .filter(|&(p3, _)| p3 >= least[1]);
                let p3 = third.map_or(1.0, |t| t.0);
                runs.push((
                    p1 * p2 * p3,
                    [w, x].into_iter().chain(third.map(|t| t.1)).collect(),
                ));
            }
        }
        runs.sort_by(|a, b| b.0.total_cmp(&a.0));
        runs.truncate(n);
        (runs.into_iter())
            .map(|(_, run)| {
                let spelled: Vec<String> = (run.iter())
                    .map(|&id| tone::with_style(source.word(id), style))
                    .collect();
                with_case(typed, &spelled.join(" "))
            })
            .collect()
    }

    /// The words of the table `typed` is or grows into that score highest after `u v`, at most
    /// [`PHRASE_FIRST`], each with its score.
    fn first_words(
        &self,
        source: Source,
        u: u32,
        v: u32,
        typed: &str,
        keys: &str,
    ) -> Vec<(f64, u32)> {
        let typed_low = typed.to_lowercase();
        let keys = keys.to_lowercase();
        let tones = tones(&typed_low);
        let typed_len = typed_low.chars().count();
        let first = tone::strip(&typed_low);
        let fits = |id: u32| {
            let word = source.word(id);
            let composed = word.chars().count() >= typed_len
                && (tones.is_empty() || tones == self::tones(word))
                && typed_low
                    .chars()
                    .zip(word.chars())
                    .all(|(t, w)| covers(t, w));
            composed || (!keys.is_empty() && word.starts_with(&keys))
        };
        let mut ids: Vec<u32> = self.starting_with(&first).to_vec();
        if !keys.is_empty() && keys != first {
            ids.extend_from_slice(self.starting_with(&keys));
        }
        ids.sort_unstable();
        ids.dedup();
        let mut scored: Vec<(f64, u32)> = (ids.into_iter())
            .filter(|&id| fits(id) && self.allows(source, id))
            .map(|id| (source.logp(u, v, id).exp(), id))
            .collect();
        scored.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| source.order(a.1, b.1)));
        scored.truncate(PHRASE_FIRST);
        scored
    }

    /// The words the box offers that were seen after `u v`, by the table and what was learned,
    /// each with its score after them, best first.
    fn scored_after(&self, source: Source, u: u32, v: u32) -> Vec<(f64, u32)> {
        let table = source.table();
        let offered = |id: u32| match self.plain.get(id as usize) {
            Some(p) => !p.is_empty(),
            None => !source.new_plain(id).is_empty(),
        };
        let mut ids: Vec<u32> = table
            .bigram_next(source.in_table(v))
            .chain(table.trigram_next(source.in_table(u), source.in_table(v)))
            .chain(source.after(v).iter().copied())
            .filter(|&id| id > UNK && offered(id) && self.allows(source, id))
            .collect();
        ids.sort_unstable();
        ids.dedup();
        let mut scored: Vec<(f64, u32)> = ids
            .into_iter()
            .map(|id| (source.logp(u, v, id).exp(), id))
            .collect();
        scored.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| source.order(a.1, b.1)));
        scored
    }

    #[allow(clippy::too_many_arguments)]
    fn offer(
        &self,
        source: Source,
        context: &[&str],
        typed: &str,
        keys: &str,
        n: usize,
        style: ToneStyle,
        boost: Option<&dyn Fn(&str) -> f64>,
    ) -> Vec<String> {
        let table = source.table();
        if n == 0 || typed.is_empty() || self.plain.len() != table.len() {
            return Vec::new();
        }
        let typed_low = typed.to_lowercase();
        let keys = keys.to_lowercase();
        let tones = tones(&typed_low);
        let typed_len = typed_low.chars().count();
        let first = tone::strip(&typed_low);
        let fits = |id: u32| {
            let p = match self.plain.get(id as usize) {
                Some(p) => &**p,
                None => source.new_plain(id),
            };
            // Both ways to match need the unmarked form to start alike; checking that first keeps
            // the long follower lists of common words cheap.
            if p.is_empty()
                || !(p.starts_with(first.as_str()) || !keys.is_empty() && p.starts_with(&keys))
            {
                return false;
            }
            let word = source.word(id);
            let grows = word.chars().count() > typed_len
                && (tones.is_empty() || tones == self::tones(word))
                && typed_low
                    .chars()
                    .zip(word.chars())
                    .all(|(t, w)| covers(t, w));
            grows || (!keys.is_empty() && word.len() > keys.len() && word.starts_with(&keys))
        };
        let (u, v) = source.context_ids(context);

        // Words seen after the context, scored with the context.
        let mut followers: Vec<u32> = table
            .bigram_next(source.in_table(v))
            .chain(table.trigram_next(source.in_table(u), source.in_table(v)))
            .chain(source.after(v).iter().copied())
            .filter(|&id| id > UNK && fits(id))
            .collect();
        followers.sort_unstable();
        followers.dedup();
        // Any other word scores by its own count alone, so the n most frequent are enough, or twice
        // as many where one of two may go.
        let most = if self.twins.is_empty() {
            n
        } else {
            n.saturating_mul(2)
        };
        // A boost can lift a word that its count alone leaves out.
        let most = if boost.is_some() {
            most.saturating_mul(4)
        } else {
            most
        };
        // The floor weighs only words offered for their count alone: one seen after the context has
        // more to say for it.
        let least = self.least_count(source, &typed_low);
        let mut others: Vec<(f64, u32)> = Vec::new();
        let second = if keys == first { "" } else { keys.as_str() };
        for prefix in [first.as_str(), second] {
            if prefix.is_empty() {
                continue;
            }
            let known = self.starting_with(prefix).iter().copied();
            for id in known.chain(source.new_starting(prefix)) {
                // Scoring floors small counts, so words it cannot tell apart tie here too.
                let count = source.uni(id).max(MIN_COUNT);
                let rank = others.partition_point(|&(c, o)| {
                    c > count || (c == count && source.order(o, id).is_lt())
                });
                if rank >= most
                    || others.iter().any(|&(_, o)| o == id)
                    || followers.binary_search(&id).is_ok()
                    || !fits(id)
                    || source.uni(id) < least
                    || !self.allows(source, id)
                {
                    continue;
                }
                others.insert(rank, (count, id));
                others.truncate(most);
            }
        }

        // Only now, so the loop above passes over every follower and the rule is not asked again.
        followers.retain(|&id| self.allows(source, id));

        // Two counts can round to one score, so equal scores go by count, as the cut above did.
        let mut scored: Vec<(f64, f64, u32)> = followers
            .into_iter()
            .chain(others.into_iter().map(|(_, id)| id))
            .map(|id| {
                let lift = boost.map_or(0.0, |b| b(source.word(id)));
                let lift = if lift.is_finite() { lift } else { 0.0 };
                (
                    source.logp(u, v, id) + lift,
                    source.uni(id).max(MIN_COUNT),
                    id,
                )
            })
            .collect();
        scored.sort_by(|a, b| {
            (b.0.total_cmp(&a.0))
                .then(b.1.total_cmp(&a.1))
                .then_with(|| source.order(a.2, b.2))
        });
        let mut offered: Vec<u32> = Vec::new();
        for (_, _, id) in scored {
            if offered.len() == n {
                break;
            }
            if self.twins.get(&id).is_none_or(|t| !offered.contains(t)) {
                offered.push(id);
            }
        }
        offered
            .into_iter()
            .map(|id| with_case(typed, &tone::with_style(source.word(id), style)))
            .collect()
    }

    /// How much of the table's weight after `context` goes to words that grow from the keys as
    /// pressed (`tes` → test, testing), among those and the words that grow from what the input
    /// method composed of them (`té` → tét, tế); `None` when neither side has a word. A word may
    /// also be just what was typed. Words count as for [`Completer::complete`], each once, by its
    /// score after the context.
    pub fn raw_share(
        &self,
        table: &Table,
        context: &[&str],
        typed: &str,
        keys: &str,
    ) -> Option<f64> {
        let (raw, all) = self.prefix_sums(Source::Table(table), context, typed, keys)?;
        (all > 0.0).then(|| raw / all)
    }

    /// The weight after `context` of every word that grows from the keys as pressed or from what
    /// the input method composed of them, counted as [`Completer::raw_share`] counts its whole, but
    /// not divided: so a rare start weighs little even where all of its words grow from the keys.
    /// With `personal`, built on `table`, learned counts weigh in as [`Completer::complete_learned`]
    /// scores them, and learned words the table lacks count once the box would offer them, by the
    /// rule of [`Completer::with_rule`] too; words of the table count as for
    /// [`Completer::raw_share`], with a rule as without. 0 when no
    /// word grows from either, or when `typed` or `keys` is empty. Only weights after one context
    /// compare: they back off from trigrams to bigrams, so they need not sum to one.
    pub fn prefix_weight(
        &self,
        table: &Table,
        personal: Option<&Personal>,
        context: &[&str],
        typed: &str,
        keys: &str,
    ) -> f64 {
        let source = personal.map_or(Source::Table(table), Source::Learned);
        self.prefix_sums(source, context, typed, keys)
            .map_or(0.0, |(_, all)| all)
    }

    /// The weight after `context` of the words that are `typed` and no more (`kí`, not kích or
    /// kín), counted as [`Completer::prefix_weight`] counts each word, so the two compare after one
    /// context: a word counts when it has as many letters as `typed` and grows from it, case and
    /// tone placement aside (`hoà` is `hòa`); `typed` without a tone counts every tone (`ki`: kì,
    /// kí, kị). 0 when there is none, or when `typed` is empty. `self` must be built from `table`,
    /// and `personal` on it.
    pub fn word_weight(
        &self,
        table: &Table,
        personal: Option<&Personal>,
        context: &[&str],
        typed: &str,
    ) -> f64 {
        self.whole_weight(table, personal, context, typed, Composed::is)
    }

    /// The weight after `context` of the word that is exactly `typed`, marks and tone included
    /// (`ca`: ca only, not cá, cả or câ), counted as [`Completer::word_weight`] counts each word,
    /// so a bare word's [`Completer::word_weight`] is the sum of this over every form it covers.
    /// Case and tone placement aside (`hoà` is `hòa`); no tone is a tone of its own. 0 when there
    /// is none, or when `typed` is empty. `self` must be built from `table`, and `personal` on it.
    pub fn exact_word_weight(
        &self,
        table: &Table,
        personal: Option<&Personal>,
        context: &[&str],
        typed: &str,
    ) -> f64 {
        self.whole_weight(table, personal, context, typed, Composed::is_exactly)
    }

    /// The weight after `context` of the words of the letters of `typed` that `fits` keeps.
    fn whole_weight(
        &self,
        table: &Table,
        personal: Option<&Personal>,
        context: &[&str],
        typed: &str,
        fits: fn(&Composed, &str) -> bool,
    ) -> f64 {
        let source = personal.map_or(Source::Table(table), Source::Learned);
        if typed.is_empty() || self.plain.len() != source.table().len() {
            return 0.0;
        }
        let typed = Composed::new(typed);
        let (u, v) = source.context_ids(context);
        // Only words of exactly these letters can count, so read those and not every longer one.
        let plain = typed.plain.as_str();
        let learned = (source.new_spelled(plain).iter().copied())
            .filter(|&id| !source.new_plain(id).is_empty() && self.allows(source, id));
        let mut ids: Vec<u32> = self.spelled(plain).iter().copied().chain(learned).collect();
        // Added in id order, as prefix_sums adds them, so the same words give the same sum.
        ids.sort_unstable();
        (ids.into_iter())
            .filter(|&id| fits(&typed, source.word(id)))
            .fold(0.0, |all, id| all + source.logp(u, v, id).exp())
    }

    /// The weight after `context` of the words that grow from `keys`, and of those with the words
    /// that grow from `typed`; `None` when there is nothing to weigh.
    fn prefix_sums(
        &self,
        source: Source,
        context: &[&str],
        typed: &str,
        keys: &str,
    ) -> Option<(f64, f64)> {
        if typed.is_empty() || keys.is_empty() || self.plain.len() != source.table().len() {
            return None;
        }
        let typed = Composed::new(typed);
        let keys = keys.to_lowercase();
        let (u, v) = source.context_ids(context);
        // Typed without marks, both are one prefix: read its words once.
        let second = if keys == typed.plain {
            ""
        } else {
            keys.as_str()
        };
        let (mut raw, mut all) = (0.0, 0.0);
        for id in self.candidates(source, [typed.plain.as_str(), second]) {
            let word = source.word(id);
            let from_keys = word.starts_with(&keys);
            if from_keys || typed.grows_into(word) {
                let p = source.logp(u, v, id).exp();
                all += p;
                if from_keys {
                    raw += p;
                }
            }
        }
        Some((raw, all))
    }

    /// The words the box offers with the letters of `typed` and no more (`ha` → hà, hạ), tones
    /// placed as `style` says, and their share of the weight after `context` among the words the
    /// box offers that grow from those letters (hai, hay), by the table and what was learned.
    /// `None` when the box offers none.
    pub fn whole_words(
        &self,
        personal: &Personal,
        context: &[&str],
        typed: &str,
        style: ToneStyle,
    ) -> Option<(Vec<String>, f64)> {
        let source = Source::Learned(personal);
        if typed.is_empty() || self.plain.len() != source.table().len() {
            return None;
        }
        let plain = tone::strip(&typed.to_lowercase());
        let (u, v) = context_ids(source.table(), context);
        let (mut words, mut whole, mut all) = (Vec::new(), 0.0, 0.0);
        for &id in self.starting_with(&plain) {
            if !self.allows(source, id) {
                continue;
            }
            let p = source.logp(u, v, id).exp();
            all += p;
            if tone::strip(source.word(id)) == plain {
                whole += p;
                words.push(tone::with_style(source.word(id), style));
            }
        }
        (all > 0.0).then(|| (words, whole / all))
    }

    /// The words whose unmarked form starts with either prefix (an empty one adds none), each once:
    /// the table's that the completer offers, and learned words the table lacks where the box would
    /// offer them.
    fn candidates(&self, source: Source, prefixes: [&str; 2]) -> Vec<u32> {
        let mut ids: Vec<u32> = Vec::new();
        for prefix in prefixes.into_iter().filter(|p| !p.is_empty()) {
            ids.extend_from_slice(self.starting_with(prefix));
            ids.extend(source.new_starting(prefix));
        }
        ids.sort_unstable();
        ids.dedup();
        // Deduplicated first, so the rule is asked once for each.
        let in_table = self.plain.len();
        ids.retain(|&id| {
            (id as usize) < in_table || !source.new_plain(id).is_empty() && self.allows(source, id)
        });
        ids
    }

    /// Whether the keys pressed so far for a word should show after this key instead of what the
    /// input method composed of them, given whether they show now: [`shows_keys_at`] with
    /// [`Completer::raw_share`]. Where the two are the same, what shows stays.
    pub fn shows_keys(
        &self,
        table: &Table,
        context: &[&str],
        typed: &str,
        keys: &str,
        showing: bool,
    ) -> bool {
        if typed == keys {
            return showing;
        }
        shows_keys_at(self.raw_share(table, context, typed, keys), keys, showing)
    }

    /// The fewest counts a word must have to be offered after `typed`, by [`Completer::with_floor`].
    fn least_count(&self, source: Source, typed: &str) -> f64 {
        let own = id_of(source.table(), typed);
        let offered = self.plain.get(own as usize).is_some_and(|p| !p.is_empty());
        if self.floor == 0.0 || !offered || !self.allows(source, own) {
            return 0.0;
        }
        source.uni(own) / self.floor
    }

    /// Whether the rule lets the box offer a word.
    fn allows(&self, source: Source, id: u32) -> bool {
        let Some(rule) = &self.rule else {
            return true;
        };
        rule.shows.get(id as usize).is_some_and(|&shows| shows)
            || source.learned(id) >= MIN_LEARNED_COUNT
                && in_both_styles(source.word(id), &rule.keeps)
    }

    /// Offered ids whose unmarked form is `plain`.
    fn spelled(&self, plain: &str) -> &[u32] {
        let form = |id: &u32| &*self.plain[*id as usize];
        let lo = self.by_plain.partition_point(|id| form(id) < plain);
        let len = self.by_plain[lo..].partition_point(|id| form(id) == plain);
        &self.by_plain[lo..lo + len]
    }

    /// Offered ids whose unmarked form starts with `prefix`.
    fn starting_with(&self, prefix: &str) -> &[u32] {
        let plain = |id: &u32| &*self.plain[*id as usize];
        let lo = self.by_plain.partition_point(|id| plain(id) < prefix);
        let len = self.by_plain[lo..].partition_point(|id| plain(id).starts_with(prefix));
        &self.by_plain[lo..lo + len]
    }
}

/// What the input method composed of a word so far, in lower case, to match words against.
struct Composed {
    low: String,
    /// Its letters without marks.
    plain: String,
    tones: Vec<usize>,
    len: usize,
}

impl Composed {
    fn new(typed: &str) -> Composed {
        let low = typed.to_lowercase();
        Composed {
            plain: tone::strip(&low),
            tones: tones(&low),
            len: low.chars().count(),
            low,
        }
    }

    /// Whether `word` can be reached by adding marks and letters: every letter typed covers the
    /// word's, and a tone typed is the word's tone wherever it sits. The word may be just this.
    fn grows_into(&self, word: &str) -> bool {
        word.chars().count() >= self.len && self.covers(word)
    }

    /// Whether `word` is this and no more, marks aside.
    fn is(&self, word: &str) -> bool {
        word.chars().count() == self.len && self.covers(word)
    }

    /// Whether `word` is this, letter shapes and tone included, wherever the tone sits.
    fn is_exactly(&self, word: &str) -> bool {
        let shape = |c: char| {
            let (base, shape, _) = parts(c);
            (base, shape)
        };
        word.chars().count() == self.len
            && self.tones == tones(word)
            && (self.low.chars().zip(word.chars())).all(|(t, w)| shape(t) == shape(w))
    }

    fn covers(&self, word: &str) -> bool {
        (self.tones.is_empty() || self.tones == tones(word))
            && (self.low.chars().zip(word.chars())).all(|(t, w)| covers(t, w))
    }
}

/// Where candidates and their scores come from: the table, or the table with what was learned.
#[derive(Clone, Copy)]
enum Source<'a> {
    Table(&'a Table),
    Learned(&'a Personal<'a>),
}

impl<'a> Source<'a> {
    fn table(self) -> &'a Table {
        match self {
            Source::Table(t) => t,
            Source::Learned(p) => p.table(),
        }
    }

    fn word(self, id: u32) -> &'a str {
        match self {
            Source::Table(t) => t.word(id),
            Source::Learned(p) => p.word(id),
        }
    }

    fn uni(self, id: u32) -> f64 {
        match self {
            Source::Table(t) => t.uni(id),
            Source::Learned(p) => p.uni(id),
        }
    }

    fn logp(self, u: u32, v: u32, w: u32) -> f64 {
        match self {
            Source::Table(t) => t.logp(u, v, w),
            // A learned word the table lacks competes here with words spelled otherwise, so it
            // scores by its own counts and not as `<unk>`.
            Source::Learned(p) => p.logp_of(p.context(u), p.context(v), w, p.context_left(u, v)),
        }
    }

    /// How many times a word was learned.
    fn learned(self, id: u32) -> u64 {
        match self {
            Source::Table(_) => 0,
            Source::Learned(p) => p.learned(id),
        }
    }

    /// The order of two words that score alike. Ids of learned words the table lacks follow the
    /// order they were learned or loaded in, so those go by spelling, after the table's words.
    fn order(self, a: u32, b: u32) -> Ordering {
        let len = self.table().len();
        let new = |id: u32| id as usize >= len;
        match (new(a), new(b)) {
            (true, true) => self.word(a).cmp(self.word(b)),
            (a_new, b_new) => a_new.cmp(&b_new).then(a.cmp(&b)),
        }
    }

    /// The id the table knows a word by: `<unk>` for a learned word it lacks.
    fn in_table(self, id: u32) -> u32 {
        match self {
            Source::Table(_) => id,
            Source::Learned(p) => p.context(id),
        }
    }

    /// The words learned right after `v`.
    fn after(self, v: u32) -> &'a [u32] {
        match self {
            Source::Table(_) => &[],
            Source::Learned(p) => p.after(v),
        }
    }

    /// Learned words the table lacks whose unmarked form is `plain`.
    fn new_spelled(self, plain: &str) -> &'a [u32] {
        match self {
            Source::Table(_) => &[],
            Source::Learned(p) => p.new_spelled(plain),
        }
    }

    /// Learned words the table lacks whose unmarked form starts with `prefix`.
    fn new_starting(self, prefix: &'a str) -> Box<dyn Iterator<Item = u32> + 'a> {
        match self {
            Source::Table(_) => Box::new(std::iter::empty()),
            Source::Learned(p) => Box::new(p.new_starting(prefix)),
        }
    }

    /// The unmarked form of a learned word the table lacks if it is worth offering, else empty:
    /// shaped like a syllable or made of ASCII letters with a vowel, and learned
    /// [`MIN_LEARNED_COUNT`] times.
    fn new_plain(self, id: u32) -> &'a str {
        let Source::Learned(p) = self else {
            return "";
        };
        match p.new_plain(id) {
            Some(plain)
                if p.learned(id) >= MIN_LEARNED_COUNT
                    && (is_syllable(plain) || is_foreign(plain, MIN_FOREIGN_COUNT)) =>
            {
                plain
            }
            _ => "",
        }
    }

    /// The ids of the last two words of `context`, `<s>` where it has fewer.
    fn context_ids(self, context: &[&str]) -> (u32, u32) {
        let mut last = context.iter().rev().map(|w| {
            let known = id_of(self.table(), w);
            match self {
                Source::Learned(p) if known == UNK => {
                    p.new_id(&tone::stored_spelling(w)).unwrap_or(UNK)
                }
                _ => known,
            }
        });
        let v = last.next().unwrap_or(BOS);
        (last.next().unwrap_or(BOS), v)
    }
}

/// Asks a [`Completer::with_rule`] function about a word in the table's tone placement.
fn in_both_styles(word: &str, rule: &dyn Fn(&str, &str) -> bool) -> bool {
    rule(word, &tone::with_style(word, ToneStyle::Old))
}

/// Whether the keys should show, from the share [`Completer::raw_share`] gives them. They show once
/// the share reaches [`RAW_CONFIDENCE`] ([`crate::SENSITIVE_CONFIDENCE`] for a crude word), and
/// stay until the composed side has that confidence. Holding them keeps a word from switching
/// back and forth while its share hovers near the threshold. With no share, what shows stays.
pub fn shows_keys_at(share: Option<f64>, keys: &str, showing: bool) -> bool {
    match share {
        None => showing,
        Some(share) if showing => share > 1.0 - RAW_CONFIDENCE,
        Some(share) => share >= needed(keys, RAW_CONFIDENCE),
    }
}

/// The ids of the last two words of `context`, `<s>` where it has fewer.
fn context_ids(table: &Table, context: &[&str]) -> (u32, u32) {
    let mut last = context.iter().rev().map(|w| id_of(table, w));
    let v = last.next().unwrap_or(BOS);
    (last.next().unwrap_or(BOS), v)
}

/// The id of a restored word, or `<unk>` for a word the table does not know.
fn id_of(table: &Table, word: &str) -> u32 {
    let low = tone::stored_spelling(word);
    table
        .options(&tone::strip(&low))
        .and_then(|mut ids| ids.find(|&id| table.word(id) == low))
        .filter(|&id| id != EOS)
        .unwrap_or(UNK)
}

/// Whether an unmarked lowercase word has the shape of one Vietnamese syllable: an optional onset,
/// one to three vowels and an optional coda, loose like `research.text.is_syllable`.
pub(crate) fn is_syllable(plain: &str) -> bool {
    std::iter::once("").chain(ONSETS).any(|onset| {
        plain.strip_prefix(onset).is_some_and(|rest| {
            let vowels = rest.bytes().take_while(|b| VOWELS.contains(b)).count();
            (1..=3).contains(&vowels) && (rest.len() == vowels || CODAS.contains(&&rest[vowels..]))
        })
    })
}

fn is_foreign(plain: &str, count: f64) -> bool {
    count >= MIN_FOREIGN_COUNT
        && plain.bytes().all(|b| b.is_ascii_lowercase())
        && plain.bytes().any(|b| VOWELS.contains(&b))
}

/// Base letter, letter shape (0 for the plain letter, then hat, breve or horn, or đ) and tone of a
/// lowercase letter.
fn parts(c: char) -> (char, usize, usize) {
    for group in [
        "aàáảãạăằắẳẵặâầấẩẫậ",
        "eèéẻẽẹêềếểễệ",
        "iìíỉĩị",
        "oòóỏõọôồốổỗộơờớởỡợ",
        "uùúủũụưừứửữự",
        "yỳýỷỹỵ",
    ] {
        if let Some(i) = group.chars().position(|g| g == c) {
            return (group.chars().next().unwrap(), i / 6, i % 6);
        }
    }
    if c == 'đ' { ('d', 1, 0) } else { (c, 0, 0) }
}

/// The tones of a word's letters, in order.
fn tones(word: &str) -> Vec<usize> {
    word.chars()
        .map(|c| parts(c).2)
        .filter(|&t| t > 0)
        .collect()
}

/// Whether typed letter `t` can still become the word's letter `w` by adding marks; tones are
/// compared for the whole word, as a tone key may move the mark.
fn covers(t: char, w: char) -> bool {
    let (tb, ts, _) = parts(t);
    let (wb, ws, _) = parts(w);
    tb == wb && (ts == ws || ts == 0)
}

/// `word` with the case of `typed`: all capitals if it has more than one letter, all capitals,
/// else a capital first letter if it has one.
fn with_case(typed: &str, word: &str) -> String {
    let mut letters = typed.chars().filter(|c| c.is_alphabetic());
    let first_upper = letters.next().is_some_and(char::is_uppercase);
    let rest: Vec<bool> = letters.map(char::is_uppercase).collect();
    if first_upper && !rest.is_empty() && rest.iter().all(|&u| u) {
        return word.to_uppercase();
    }
    if first_upper {
        let mut c = word.chars();
        return c
            .next()
            .map(|f| f.to_uppercase().chain(c).collect())
            .unwrap_or_default();
    }
    word.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn syllable_shapes_match_the_research_rule() {
        for w in [
            "a", "toi", "nghieng", "quyen", "gi", "gin", "khuyu", "xin", "oanh", "uong",
        ] {
            assert!(is_syllable(w), "{w}");
        }
        for w in ["test", "mp3", "ok", "aaaa", "str", "", "bnhiu", "facebook"] {
            assert!(!is_syllable(w), "{w}");
        }
    }

    #[test]
    fn typed_letters_grow_into_marked_ones() {
        assert!(covers('d', 'đ'));
        assert!(covers('a', 'ấ'));
        assert!(covers('â', 'ấ'));
        assert!(!covers('ă', 'ấ'));
        assert!(!covers('đ', 'd'));
        assert_eq!(tones("tiếng"), [2]);
    }

    #[test]
    fn case_follows_the_typed_letters() {
        assert_eq!(with_case("ti", "tiếng"), "tiếng");
        assert_eq!(with_case("Ti", "tiếng"), "Tiếng");
        assert_eq!(with_case("TI", "tiếng"), "TIẾNG");
        assert_eq!(with_case("T", "tiếng"), "Tiếng");
    }
}
