//! Marks for a run the user selected, typed with some marks or none; see [`Table::restore_selection`].

use super::Typing;
use crate::table::UNK;
use crate::{Personal, Table, ToneStyle, tone};

/// What keeping a word as typed is worth, in nats: a plain word in a run at least half marked (in a
/// run with fewer marks a plain word says nothing), a marked word that only gains marks, and one whose
/// typed marks would change.
const PLAIN: f64 = 4.0;
const ADD: f64 = 4.0;
const CHANGE: f64 = 10.0;
/// Spellings that drop a typed letter mark stay in the lattice, so the word still gives its
/// neighbours context, but never win.
const DROPPED: f64 = -1e6;

/// How sure the model must be of a word to change it without asking: the share of the probability
/// its best spelling holds.
pub const SURE_CONFIDENCE: f64 = 0.98;

/// One word of a selected run, as [`Table::restore_selection`] leaves it.
#[derive(Clone, Debug, PartialEq)]
pub struct Selected {
    /// What to write at once, sure or not: the best spelling when it only adds marks, else the word
    /// as typed, so a typed tone changes only when the user picks another.
    pub shown: String,
    pub best: String,
    /// Whether `shown` may stay without asking the user.
    pub sure: bool,
    /// At most three spellings to offer, `best` first, the word as typed among them (in `style`'s
    /// tone placement when the table holds it). None drops a typed letter mark.
    pub choices: Vec<String>,
    /// The share of the probability the best spelling holds, each spelling scored by its best path;
    /// 1 for a word with nothing to choose from or with two tones.
    pub confidence: f64,
}

impl Table {
    /// Marks for a run the user selected and typed with some marks or none, such as the words between
    /// two punctuation marks. A letter mark the user typed (đ, â, ơ...) is never dropped. A word is
    /// `sure` when its best spelling holds at least [`SURE_CONFIDENCE`] and only adds marks; a typed
    /// mark is never changed without asking. A word with nothing to choose from (unknown to the table,
    /// or no spelling keeps its typed letter marks) or with two tones stays as typed, sure. Words are
    /// read precomposed (NFC), as the rest of the crate reads them. Picks the same as
    /// `research.selection`, which takes lowercase words and reads no extras file.
    pub fn restore_selection(&self, run: &[&str], style: ToneStyle) -> Vec<Selected> {
        select(Typing::new(self), run, style)
    }
}

impl Personal<'_> {
    /// [`Table::restore_selection`] with the learned counts on top of the table's.
    pub fn restore_selection(&self, run: &[&str], style: ToneStyle) -> Vec<Selected> {
        select(Typing::with_personal(self), run, style)
    }
}

/// A word's tone and its letters without it.
type Shape = (u8, String);

fn is_marked(word: &str) -> bool {
    tone::strip(word) != word
}

/// Whether `letters` keeps every letter mark of `typed`, adding marks at most.
fn keeps_letters(typed: &str, letters: &str) -> bool {
    typed.chars().count() == letters.chars().count()
        && (typed.chars().zip(letters.chars()))
            .all(|(x, y)| x == y || tone::strip(&y.to_string()) == x.to_string())
}

/// Whether `word` is `typed` with marks added and none changed or dropped.
fn only_adds(typed: &Shape, word: &Shape) -> bool {
    (typed.0 == 0 || typed.0 == word.0) && keeps_letters(&typed.1, &word.1)
}

/// How many tones a word carries; more than one makes it no Vietnamese word.
fn tones(word: &str) -> usize {
    (word.chars())
        .filter(|c| tone::split_tone(&c.to_string()).0 != 0)
        .count()
}

/// One word of the run as the lattice holds it.
struct Word {
    typed: Shape,
    own: Vec<Shape>,
    /// The candidates that keep the typed letter marks.
    keeps: Vec<usize>,
    /// Kept as typed without asking: nothing to choose from, or two tones.
    as_typed: bool,
}

fn select(mut typing: Typing<'_>, run: &[&str], style: ToneStyle) -> Vec<Selected> {
    let lower: Vec<String> = run.iter().map(|w| w.to_lowercase()).collect();
    let marked = lower.iter().filter(|w| is_marked(w)).count();
    let plain_bonus = if 2 * marked >= run.len() { PLAIN } else { 0.0 };
    let words: Vec<Word> = (run.iter().zip(&lower))
        .map(|(word, low)| push_word(&mut typing, word, low, plain_bonus))
        .collect();
    let path = typing.best_path(true);
    let marginals = typing.max_marginals(0, true);
    (words.iter().enumerate())
        .map(|(i, w)| {
            if w.as_typed {
                let word = run[i].to_string();
                let choices = vec![word.clone()];
                Selected {
                    shown: word.clone(),
                    best: word,
                    sure: true,
                    choices,
                    confidence: 1.0,
                }
            } else {
                pick(w, run[i], path[i], &marginals[i], |k| {
                    typing.spell_one(i, k, style)
                })
            }
        })
        .collect()
}

/// Pushes a word with the bonus each candidate takes for how it was typed.
fn push_word(typing: &mut Typing<'_>, word: &str, low: &str, plain_bonus: f64) -> Word {
    let typed = tone::split_tone(low);
    let plain = tone::strip(low);
    let o = typing.src.options(&plain).unwrap_or_else(|| vec![UNK]);
    let own: Vec<Shape> = (o.iter())
        .map(|&id| {
            tone::split_tone(if id == UNK {
                &plain
            } else {
                typing.src.word(id)
            })
        })
        .collect();
    let keeps: Vec<usize> = (0..own.len())
        .filter(|&k| keeps_letters(&typed.1, &own[k].1))
        .collect();
    // With nothing to choose from, the candidates only give the other words context.
    let unknown = (o.len() == 1 && o[0] == UNK) || keeps.is_empty();
    let bonus = (0..own.len())
        .map(|k| match &own[k] {
            s if unknown || *s == typed => 0.0,
            _ if !keeps.contains(&k) => DROPPED,
            _ if !is_marked(low) => -plain_bonus,
            s if only_adds(&typed, s) => -ADD,
            _ => -CHANGE,
        })
        .collect();
    typing.push_weighed(word, o, bonus);
    let as_typed = unknown || tones(low) > 1;
    Word {
        typed,
        own,
        keeps,
        as_typed,
    }
}

/// The pick for a word with candidates to choose from, `best` its candidate on the best path and
/// `mm` the best score through each candidate.
fn pick(
    w: &Word,
    word: &str,
    best: usize,
    mm: &[f64],
    spell: impl Fn(usize) -> String,
) -> Selected {
    // Scores apart only by rounding are a tie, which table order breaks, as in research.selection.
    let key = |k: usize| (mm[k] * 1e9).round_ties_even();
    let mut order = w.keeps.clone();
    order.sort_by(|&x, &y| key(y).total_cmp(&key(x)));
    // The path never ends on a dropped mark unless extras outweigh the penalty; the box never does.
    let best = if w.keeps.contains(&best) {
        best
    } else {
        order[0]
    };
    // Each spelling counts once, by its best candidate: two placements of one tone are one choice.
    let mut ranked: Vec<(usize, &Shape)> = vec![(best, &w.own[best])];
    let mut spellings: Vec<(&Shape, f64)> = Vec::new();
    for &k in &order {
        if !ranked.iter().any(|r| *r.1 == w.own[k]) {
            ranked.push((k, &w.own[k]));
        }
        match spellings.iter_mut().find(|s| *s.0 == w.own[k]) {
            Some(s) => s.1 = s.1.max(mm[k]),
            None => spellings.push((&w.own[k], mm[k])),
        }
    }
    let lead = mm[order[0]];
    let confidence = 1.0 / spellings.iter().map(|s| (s.1 - lead).exp()).sum::<f64>();
    let mut choices: Vec<String> = ranked.iter().take(3).map(|r| spell(r.0)).collect();
    if !ranked.iter().take(3).any(|r| *r.1 == w.typed) {
        choices.truncate(2);
        choices.push(word.to_string());
    }
    let adds = only_adds(&w.typed, &w.own[best]);
    let best = spell(best);
    Selected {
        shown: if adds { best.clone() } else { word.to_string() },
        best,
        sure: adds && confidence >= SURE_CONFIDENCE,
        choices,
        confidence,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> Table {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/tiny.timsen");
        Table::open(path).unwrap()
    }

    #[test]
    fn a_plain_run_takes_the_marks_restore_gives() {
        let t = table();
        let run = ["toi", "da", "go", "phim"];
        let picked: Vec<String> = (t.restore_selection(&run, ToneStyle::New).into_iter())
            .map(|s| s.best)
            .collect();
        assert_eq!(picked, t.restore(&run, ToneStyle::New));
    }

    #[test]
    fn a_mistyped_tone_is_asked_about_and_kept_until_then() {
        // Pinned on the same run in tests/test_selection.py.
        let picks = table().restore_selection(&["tôi", "da", "gỏ", "phim"], ToneStyle::New);
        let shown: Vec<&str> = picks.iter().map(|p| p.shown.as_str()).collect();
        assert_eq!(shown, ["tôi", "da", "gỏ", "phím"]);
        let sure: Vec<bool> = picks.iter().map(|p| p.sure).collect();
        assert_eq!(sure, [true, true, false, true]);
        assert_eq!(picks[2].choices, ["gõ", "gỗ", "gỏ"]);
    }

    #[test]
    fn the_box_never_drops_a_typed_letter_mark() {
        let picked = table().restore_selection(&["gố"], ToneStyle::New);
        let letters = |w: &str| tone::split_tone(w).1;
        assert!(
            picked[0].choices.iter().all(|c| letters(c) == "gô"),
            "{:?}",
            picked[0]
        );
    }

    #[test]
    fn a_word_with_nothing_to_choose_from_is_kept_without_asking() {
        let picked = table().restore_selection(&["gơ", "go"], ToneStyle::New);
        let want = Selected {
            shown: "gơ".into(),
            best: "gơ".into(),
            sure: true,
            choices: vec!["gơ".into()],
            confidence: 1.0,
        };
        assert_eq!(picked[0], want);
    }

    #[test]
    fn a_word_with_nothing_to_choose_from_does_not_tip_a_tie() {
        // Pinned on the same run in tests/test_selection.py.
        let run = ["nguoi", "tôi", "go", "quy", "gơ"];
        let picked = table().restore_selection(&run, ToneStyle::New);
        assert_eq!(picked[2].choices, ["gỗ", "gõ", "go"]);
    }

    #[test]
    fn a_word_with_two_tones_is_kept_as_typed() {
        let picked = table().restore_selection(&["Hòá"], ToneStyle::New);
        assert_eq!((picked[0].shown.as_str(), picked[0].sure), ("Hòá", true));
        assert_eq!(picked[0].choices, ["Hòá"]);
    }

    #[test]
    fn a_typed_letter_mark_is_never_dropped() {
        let t = table();
        for s in t.restore_selection(&["tôi", "đa", "go"], ToneStyle::New) {
            for word in [&s.shown, &s.best] {
                assert!(!word.is_empty());
            }
        }
        let picked = t.restore_selection(&["đa"], ToneStyle::New);
        assert!(picked[0].best.starts_with('đ'));
        assert!(picked[0].choices.iter().all(|c| c.starts_with('đ')));
    }

    #[test]
    fn the_word_as_typed_is_always_offered() {
        let t = table();
        for run in [
            &["toi", "da", "go", "phim"][..],
            &["tối", "đà"],
            &["xyz", "da"],
        ] {
            for (s, word) in t.restore_selection(run, ToneStyle::New).iter().zip(run) {
                assert!(s.choices.len() <= 3);
                assert!(
                    s.choices.iter().any(|c| c == word),
                    "{word}: {:?}",
                    s.choices
                );
            }
        }
    }

    #[test]
    fn a_typed_tone_is_never_changed_without_asking() {
        let t = table();
        for s in t.restore_selection(&["tối", "đá", "gỏ", "phím"], ToneStyle::New) {
            let (typed_tone, _) = tone::split_tone(&s.shown);
            assert!(typed_tone != 0, "{:?}", s);
        }
    }

    #[test]
    fn an_unknown_word_stays_as_typed() {
        let t = table();
        let picked = t.restore_selection(&["Xyz", "da"], ToneStyle::New);
        assert_eq!(picked[0].shown, "Xyz");
        assert_eq!(picked[0].best, "Xyz");
        assert!(picked[0].sure);
    }
}
