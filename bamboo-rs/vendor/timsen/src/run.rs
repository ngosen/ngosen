//! What an input method changes in the field when a word ends: the run as it is shown, against the
//! run as it is guessed.

use crate::{Choices, Fix, FixScoring, MARKS_MARGIN, Nearby, ToneStyle, Typing, tone};

/// One change to the field: syllables `first..first + old.len()` of the run read `old` and become
/// `new`, as long. The input method checks `old` against the field before it deletes anything, and
/// leaves the field alone when they differ.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub first: usize,
    pub old: Vec<String>,
    pub new: Vec<String>,
}

/// How far back a change may reach.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// Any syllable of the run: the field reports its text, so earlier words can be checked.
    Run,
    /// Only the word that just ended, for a field that does not report its text in time.
    LastWord,
}

/// The most syllables a run should hold before the input method goes on in a new one; see
/// [`Run::is_full`]. Typed text rarely gets near it, and a key stays fast well past it.
pub const MAX_RUN: usize = 200;

/// Syllables a run started by [`Run::next`] takes from the one before, as context only.
const CONTEXT: usize = 2;

/// Syllables at the end of a run whose reading is still weighed on every key. A word read two ways
/// is decided for good when it leaves them, so a key costs the same however long the run.
const WINDOW: usize = 4;

/// A syllable the input method read two ways, and the reading kept once it left the window.
#[derive(Clone)]
struct Reading {
    interpreted: String,
    raw: String,
    raw_kept: bool,
}

impl Reading {
    fn kept(&self) -> &String {
        if self.raw_kept {
            &self.raw
        } else {
            &self.interpreted
        }
    }
}

/// The fix in the case it was typed in: lowercase, capitals, or a capital first. Any other mix has
/// no place for the capitals once a letter moves, so the word is left as typed.
fn fix_case(typed: &str, plain: &str) -> Option<String> {
    let mut chars = typed.chars();
    let first = chars.next()?.is_uppercase();
    let rest: Vec<bool> = chars.map(char::is_uppercase).collect();
    match (first, rest.iter().all(|&u| u), rest.iter().any(|&u| u)) {
        (_, _, false) => Some(tone::apply_case(typed, plain)),
        (true, true, _) => Some(plain.to_uppercase()),
        _ => None,
    }
}

/// How a syllable went into the typing, so it can go in again after an earlier one changes.
#[derive(Clone)]
enum Pushed {
    /// Guessed from this text: as typed, or as fixed.
    Guessed(String),
    Either(String, String),
    /// Kept as typed, never guessed or fixed: a fix the user undid.
    Kept(String),
}

/// A syllable [`Run::keep`] holds as typed, with how it went in before.
#[derive(Clone)]
pub struct Held {
    at: usize,
    typed: String,
    pushed: Pushed,
    fixed: Option<String>,
    reading: Option<Reading>,
}

impl Held {
    /// Where the syllable is, counted from the start of the run like [`Run::shown`].
    pub fn at(&self) -> usize {
        self.at
    }
}

/// How far a fix must win over keeping the syllable, and over the next word.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Margins {
    keep: f64,
    runner: f64,
}

impl Margins {
    fn passes(&self, fix: &Fix) -> bool {
        // One margin for both reads the fix's margin, so that `fixing` decides as it always has.
        if self.keep == self.runner {
            fix.margin >= self.keep
        } else {
            fix.over_keep >= self.keep && fix.over_runner >= self.runner
        }
    }
}

/// A syllable left as typed that the next word may still fix, with the words near its keys (each
/// with its cost and its bonus for that decision), and whether those differ from it only in marks
/// ([`Run::push_marks`]).
#[derive(Clone)]
struct Waiting {
    at: usize,
    nearby: Vec<(String, f64, f64)>,
    marks: bool,
    /// Left by [`Run::push_slip`]: the word after it only offers the fix ([`Run::offer`]).
    slip: bool,
}

/// A fix the word after a known word offers for it, made only if the user takes it
/// ([`Run::take_offer`]): syllable `at` of the run, counted like [`Run::shown`], becomes `word`.
#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub at: usize,
    pub word: String,
    /// How far `word` wins over keeping the syllable, in the units of [`Fix::margin`].
    pub margin: f64,
}

/// A run on its way into a field. Each syllable is shown as typed until a [`Change`] says otherwise;
/// later syllables can change earlier ones, several at once. A clone guesses on its own, as the run
/// would from there; the table and the personal dictionary it reads are shared, not copied.
#[derive(Clone)]
pub struct Run<'t> {
    typing: Typing<'t>,
    /// Syllables from the run before, at the start of `typing`, that only serve as context.
    context: Vec<String>,
    shown: Vec<String>,
    readings: Vec<Option<Reading>>,
    pushed: Vec<Pushed>,
    /// The syllable as typed, for one that was fixed.
    fixed: Vec<Option<String>>,
    raw_confidence: f64,
    keep_shown: bool,
    fix_margin: Option<Margins>,
    scoring: FixScoring,
    fix_again: bool,
    waiting: Option<Waiting>,
    offer_margin: Option<f64>,
    /// The offer, with the fix as the table spells it, and the syllable as typed.
    offer: Option<(Offer, String)>,
}

impl<'t> Run<'t> {
    /// A run guessed by `typing`, which should be empty. A raw reading replaces the interpreted one
    /// only as [`crate::Choices::takes_raw`] allows with `raw_confidence`, usually
    /// [`crate::RAW_CONFIDENCE`].
    pub fn new(typing: Typing<'t>, raw_confidence: f64) -> Run<'t> {
        let mut run = Run {
            typing,
            context: Vec::new(),
            shown: Vec::new(),
            readings: Vec::new(),
            pushed: Vec::new(),
            fixed: Vec::new(),
            raw_confidence,
            keep_shown: false,
            fix_margin: None,
            scoring: FixScoring::default(),
            fix_again: false,
            waiting: None,
            offer_margin: None,
            offer: None,
        };
        while !run.typing.is_empty() {
            run.typing.pop();
        }
        run
    }

    /// How far a fix must win by ([`crate::Typing::fix`]), or `None`, the default, to fix nothing.
    /// [`FIX_MARGIN`] is the margin measured to be safe. Replaces margins set by
    /// [`Run::fixing_split`].
    pub fn fixing(mut self, margin: Option<f64>) -> Run<'t> {
        self.fix_margin = margin.map(|m| Margins { keep: m, runner: m });
        self
    }

    /// Turns fixing on with one margin over keeping the syllable ([`Fix::over_keep`]) and another
    /// over the next word ([`Fix::over_runner`]): with many candidates, two real words close in
    /// score should need a clear winner, while a syllable nothing knows needs little to lose.
    /// [`Run::fixing`] with `m` is both at `m`. Fixes of words that differ only in marks
    /// ([`Run::push_marks`]) still need [`MARKS_MARGIN`].
    pub fn fixing_split(mut self, keep: f64, runner: f64) -> Run<'t> {
        self.fix_margin = Some(Margins { keep, runner });
        self
    }

    /// What keeping a syllable nothing knows loses from its score when the run weighs fixing it
    /// ([`FixScoring::keep_penalty`]), or `None`, the default, for nothing.
    pub fn keep_penalty(mut self, penalty: Option<f64>) -> Run<'t> {
        self.scoring.keep_penalty = penalty.unwrap_or(0.0);
        self
    }

    /// The least share of the table's words a word given to [`Run::push_nearby`] must be to fix
    /// ([`FixScoring::nearby_share`]), or `None`, the default, for [`crate::NEARBY_SHARE`].
    pub fn nearby_share(mut self, share: Option<f64>) -> Run<'t> {
        self.scoring.nearby_share = share.unwrap_or(crate::NEARBY_SHARE);
        self
    }

    /// Whether a syllable [`Run::push_nearby`] left as typed is decided once more when the word
    /// after it ends, with that word as context too. Such a fix changes the word before the last,
    /// so it is for a field whose earlier words can change ([`Reach::Run`]). Off by default. What
    /// counts is the setting when the word after ends, so an input method may turn it on for a
    /// field that only then shows its text.
    pub fn fixing_again(mut self, again: bool) -> Run<'t> {
        self.fix_again = again;
        self
    }

    /// How far a fix of a word [`Run::push_slip`] left as typed must win, once the word after it
    /// ends, to be offered ([`Run::offer`]), or `None`, the default, to offer nothing. The word
    /// after is context the fix lacked when the word ended, so it may now win; it is offered,
    /// never made, since the user has moved on from the word. Needs fixing on.
    pub fn offering(mut self, margin: Option<f64>) -> Run<'t> {
        self.offer_margin = margin;
        self
    }

    /// Whether a word read two ways keeps the reading the field shows until the other one wins
    /// with the run's raw confidence, instead of being decided afresh each time. A word whose keys
    /// showed while it was typed ([`Run::push_either_keys`]) then stays on its keys unless the
    /// composed reading wins. Off by default.
    pub fn keeping_shown(mut self, keep: bool) -> Run<'t> {
        self.keep_shown = keep;
        self
    }

    /// A word that ended, shown as typed. A syllable nothing knows is fixed now, from the words
    /// before it, when a fix wins by the margin; a later [`Run::change`] shows it.
    pub fn push(&mut self, syllable: &str) {
        let scoring = self.scoring;
        self.push_fixing(syllable, |typing, last| {
            typing.fix_with(last, false, &scoring)
        });
    }

    /// Whether [`Run::push_nearby`] could fix `syllable`: fixing is on and nothing knows the
    /// syllable. Finding the words near its keys costs the input method time, so it asks first.
    pub fn may_fix(&self, syllable: &str) -> bool {
        self.fix_margin.is_some() && !self.typing.knows(syllable)
    }

    /// Whether the personal dictionary learned `syllable`, a word the table lacks, by the counts
    /// this run started with. An input method that counts a word typed without marks only once it
    /// is known to be meant asks this to go on counting one it has learned.
    pub fn learned_only(&self, syllable: &str) -> bool {
        self.typing.learned_only(syllable)
    }

    /// [`Run::push`] for a word whose keys the input method also read with a slip in them: `nearby`
    /// are the words that keys near the ones typed would have shown. A syllable nothing knows is
    /// fixed to one of those ([`Typing::fix_nearby`]) and to nothing else.
    pub fn push_nearby(&mut self, syllable: &str, nearby: &[Nearby<'_>]) {
        let scoring = self.scoring;
        self.push_fixing(syllable, |typing, last| {
            typing.fix_nearby_with(last, false, nearby, &scoring)
        });
        let at = self.shown.len() - 1;
        if self.fixed[at].is_none() && !nearby.is_empty() {
            let nearby = (nearby.iter())
                .map(|near| (near.word.to_string(), near.cost, near.later_bonus))
                .collect();
            self.waiting = Some(Waiting {
                at,
                nearby,
                marks: false,
                slip: false,
            });
        }
    }

    /// A word that may be known, with `raw` its second reading as for [`Run::push_either`], and
    /// `nearby` the words that keys near the ones typed would have shown and that differ from it
    /// only in marks. It is shown as typed; when the word after it ends, it is fixed to one of
    /// those that wins over keeping it by [`MARKS_MARGIN`] ([`Typing::fix_marks`]). That needs
    /// fixing on and [`Run::fixing_again`]. A syllable nothing knows is fixed as [`Run::push`]
    /// fixes it.
    pub fn push_marks(&mut self, syllable: &str, raw: Option<&str>, nearby: &[Nearby<'_>]) {
        match raw {
            Some(raw) => self.push_either(syllable, raw),
            None => self.push(syllable),
        }
        let at = self.shown.len() - 1;
        if self.fixed[at].is_none() && !nearby.is_empty() {
            let nearby = (nearby.iter())
                .map(|near| (near.word.to_string(), near.cost, near.later_bonus))
                .collect();
            self.waiting = Some(Waiting {
                at,
                nearby,
                marks: true,
                slip: false,
            });
        }
    }

    /// A word the table knows, read with a slip that typed it in place of another known word:
    /// `nearby` are the words that keys near the ones typed would have shown, `raw` its second
    /// reading as for [`Run::push_either`]. Fixed now, from the words before it only, to the one
    /// that wins over keeping it by `margin` ([`Typing::fix_marks`] scoring), when fixing is on.
    /// A word with a capital letter is left as typed: it may be a name. Returns the best fix
    /// weighed, made or not, so that the input method can tell a close call; `None` when there
    /// was none to weigh. A word left as typed is weighed again when the word after it ends, for
    /// an offer ([`Run::offering`]).
    pub fn push_slip(
        &mut self,
        syllable: &str,
        raw: Option<&str>,
        nearby: &[Nearby<'_>],
        margin: f64,
    ) -> Option<Fix> {
        self.push_slip_cased(syllable, raw, nearby, margin, false)
    }

    /// [`Run::push_slip`] for a word the table knows though its keys spell no word of the
    /// language, such as `cso` for `có` with the tone key typed early. A capital that starts it
    /// marks no name, as a keyboard capitalizes the first word: `Cso` is fixed to `Có`. A word in
    /// capitals, or with one inside, is still left as typed.
    pub fn push_misspelled(
        &mut self,
        syllable: &str,
        raw: Option<&str>,
        nearby: &[Nearby<'_>],
        margin: f64,
    ) -> Option<Fix> {
        self.push_slip_cased(syllable, raw, nearby, margin, true)
    }

    fn push_slip_cased(
        &mut self,
        syllable: &str,
        raw: Option<&str>,
        nearby: &[Nearby<'_>],
        margin: f64,
        capital_first: bool,
    ) -> Option<Fix> {
        match raw {
            Some(raw) => self.push_either(syllable, raw),
            None => self.push(syllable),
        }
        let at = self.shown.len() - 1;
        if self.fix_margin.is_none()
            || self.fixed[at].is_some()
            || (syllable.chars())
                .skip(usize::from(capital_first))
                .any(char::is_uppercase)
        {
            return None;
        }
        let fix = self
            .typing
            .fix_marks(self.typing.len() - 1, false, nearby)?;
        if fix.margin >= margin
            && let Some(word) = fix_case(syllable, &fix.word)
        {
            self.fixed[at] = Some(syllable.to_string());
            self.pushed[at] = Pushed::Guessed(word);
            self.readings[at] = None;
            self.retype_from(at);
        } else if self.offer_margin.is_some() {
            let nearby = (nearby.iter())
                .map(|near| (near.word.to_string(), near.cost, near.later_bonus))
                .collect();
            self.waiting = Some(Waiting {
                at,
                nearby,
                marks: true,
                slip: true,
            });
        }
        Some(fix)
    }

    /// The fix offered for the word before the last, once the last one ended, spelled in `style`,
    /// or `None`. It holds until the next syllable is pushed or popped.
    pub fn offer(&self, style: ToneStyle) -> Option<Offer> {
        let (offer, typed) = self.offer.as_ref()?;
        let word = fix_case(typed, &tone::with_style(&offer.word, style))?;
        Some(Offer {
            word,
            ..offer.clone()
        })
    }

    /// Makes the fix [`Run::offer`] holds, which the input method has shown in the field already:
    /// [`Run::shown`] has it, so no [`Run::change`] shows it again. The user chose the word, so it
    /// stays as it is, like a word pushed as typed, and is no fix to undo. `None`, changing nothing, when there is no offer.
    pub fn take_offer(&mut self, style: ToneStyle) -> Option<Offer> {
        let offer = self.offer(style)?;
        self.offer = None;
        self.shown[offer.at] = offer.word.clone();
        // Chosen by the user, it is guessed no more.
        self.pushed[offer.at] = Pushed::Kept(offer.word.clone());
        self.readings[offer.at] = None;
        self.retype_from(offer.at);
        Some(offer)
    }

    /// Decides the syllable before the one just pushed once more, when it waits for that.
    fn decide_waiting(&mut self) {
        self.offer = None;
        let Some(Waiting {
            at,
            nearby,
            marks,
            slip,
        }) = self.waiting.take()
        else {
            return;
        };
        if !self.fix_again && !slip {
            return;
        }
        let typed = match self.pushed.get(at) {
            Some(Pushed::Guessed(typed)) => typed,
            Some(Pushed::Either(interpreted, _)) if marks => interpreted,
            _ => return,
        };
        if at + 2 != self.shown.len() {
            return;
        }
        let typed = typed.clone();
        let nearby: Vec<Nearby> = (nearby.iter())
            .map(|(word, cost, later_bonus)| Nearby {
                word,
                cost: *cost,
                keep_bonus: *later_bonus,
                later_bonus: *later_bonus,
            })
            .collect();
        let i = self.context.len() + at;
        if slip {
            self.offer = (self.offer_margin)
                .filter(|_| self.fix_margin.is_some())
                .and_then(|m| {
                    self.typing
                        .fix_marks(i, false, &nearby)
                        .filter(|f| f.margin >= m)
                })
                .filter(|f| fix_case(&typed, &f.word).is_some())
                .map(|f| {
                    let offer = Offer {
                        at,
                        word: f.word,
                        margin: f.margin,
                    };
                    (offer, typed)
                });
            return;
        }
        let fix = (self.fix_margin)
            .and_then(|m| match marks {
                true => {
                    (self.typing.fix_marks(i, false, &nearby)).filter(|f| f.margin >= MARKS_MARGIN)
                }
                false => (self
                    .typing
                    .fix_nearby_with(i, false, &nearby, &self.scoring))
                .filter(|f| m.passes(f)),
            })
            .and_then(|f| fix_case(&typed, &f.word));
        if let Some(fix) = fix {
            self.fixed[at] = Some(typed);
            self.pushed[at] = Pushed::Guessed(fix);
            self.readings[at] = None;
            self.retype_from(at);
        }
    }

    /// Puts syllables `i..` into the typing again, after one of them changed how it goes in.
    fn retype_from(&mut self, i: usize) {
        while self.typing.len() > self.context.len() + i {
            self.typing.pop();
        }
        for pushed in &self.pushed[i..] {
            match pushed {
                Pushed::Guessed(text) => self.typing.push(text),
                Pushed::Either(interpreted, raw) => self.typing.push_either(interpreted, raw),
                Pushed::Kept(text) => self.typing.push_context(text),
            }
        }
    }

    fn push_fixing(&mut self, syllable: &str, fix: impl Fn(&Typing<'t>, usize) -> Option<Fix>) {
        self.typing.push(syllable);
        let mut fixed = None;
        let mut given = syllable.to_string();
        let last = self.typing.len() - 1;
        let fix = (self.fix_margin)
            .and_then(|m| fix(&self.typing, last).filter(|f| m.passes(f)))
            .and_then(|f| fix_case(syllable, &f.word));
        if let Some(fix) = fix {
            given = fix;
            self.typing.pop();
            self.typing.push(&given);
            fixed = Some(syllable.to_string());
        }
        self.shown.push(syllable.to_string());
        self.readings.push(None);
        self.pushed.push(Pushed::Guessed(given));
        self.fixed.push(fixed);
        self.decide_waiting();
        self.decide_leaving();
    }

    /// A word that stays as typed: neither guessed nor fixed, only context for the words around
    /// it. For a word the user took back from a fix and committed again unchanged.
    pub fn push_as_typed(&mut self, syllable: &str) {
        self.typing.push_context(syllable);
        self.shown.push(syllable.to_string());
        self.readings.push(None);
        self.pushed.push(Pushed::Kept(syllable.to_string()));
        self.fixed.push(None);
        self.decide_waiting();
        self.decide_leaving();
    }

    /// A word the input method read two ways, shown as `interpreted`.
    pub fn push_either(&mut self, interpreted: &str, raw: &str) {
        self.push_two(interpreted, raw, interpreted);
    }

    /// [`Run::push_either`] for a word that ends with its keys, `raw`, shown, as the input method
    /// showed them while it was typed ([`crate::Completer::shows_keys`]).
    pub fn push_either_keys(&mut self, interpreted: &str, raw: &str) {
        self.push_two(interpreted, raw, raw);
    }

    fn push_two(&mut self, interpreted: &str, raw: &str, shown: &str) {
        self.typing.push_either(interpreted, raw);
        self.shown.push(shown.to_string());
        self.readings.push(Some(Reading {
            interpreted: interpreted.to_string(),
            raw: raw.to_string(),
            raw_kept: false,
        }));
        self.pushed
            .push(Pushed::Either(interpreted.to_string(), raw.to_string()));
        self.fixed.push(None);
        self.decide_waiting();
        self.decide_leaving();
    }

    /// Where the latest fix still in the run is, counted from its start like [`Run::shown`], or
    /// `None`. [`Run::undo_fix`] undoes that one, so an input method that undoes only the fix just
    /// made checks first that it is the last syllable.
    pub fn last_fix(&self) -> Option<usize> {
        self.fixed.iter().rposition(Option::is_some)
    }

    /// Undoes the latest fix still in the run: the syllable goes back to what was typed and stays
    /// so, also after the run ended. Returns whether there was one; [`Run::change`] then shows it.
    /// Learning the syllable as typed afterwards keeps it from being fixed in later runs.
    pub fn undo_fix(&mut self) -> bool {
        let Some(i) = self.last_fix() else {
            return false;
        };
        let typed = self.fixed[i].take().unwrap_or_default();
        self.pushed[i] = Pushed::Kept(typed);
        self.retype_from(i);
        true
    }

    /// Keeps syllable `i` as `typed` from now on, whatever changed it, a fix or the guess: for an
    /// input method that puts words back as the user typed them. Returns what [`Run::release`]
    /// needs to take that back, or `None` when there is no syllable `i` or it is kept already.
    /// [`Run::change`] then shows it.
    pub fn keep(&mut self, i: usize, typed: &str) -> Option<Held> {
        if matches!(self.pushed.get(i)?, Pushed::Kept(_)) {
            return None;
        }
        if self.waiting.as_ref().is_some_and(|w| w.at == i) {
            self.waiting = None;
        }
        let pushed = std::mem::replace(&mut self.pushed[i], Pushed::Kept(typed.to_string()));
        let held = Held {
            at: i,
            typed: typed.to_string(),
            pushed,
            fixed: self.fixed[i].take(),
            reading: self.readings[i].take(),
        };
        self.retype_from(i);
        Some(held)
    }

    /// Takes back a [`Run::keep`]: the syllable goes in as it did before and is guessed or fixed
    /// again. Returns false, changing nothing, when the run no longer holds it as kept then.
    pub fn release(&mut self, held: Held) -> bool {
        let kept = matches!(self.pushed.get(held.at), Some(Pushed::Kept(t)) if *t == held.typed);
        if !kept {
            return false;
        }
        self.pushed[held.at] = held.pushed;
        self.fixed[held.at] = held.fixed;
        self.readings[held.at] = held.reading;
        self.retype_from(held.at);
        true
    }

    /// How sure the guess is of syllable `i`, from 0 to 1, as [`crate::Choices`] gives it with the
    /// whole run as context, or `None` when there is no syllable `i`.
    pub fn confidence(&self, i: usize, ended: bool, style: ToneStyle) -> Option<f64> {
        let last = self.shown.len().checked_sub(i).filter(|&n| n > 0)?;
        let choices = self.typing.choices(last, ended, style);
        choices.first().map(|c| c.confidence)
    }

    /// Decides the syllable that the last push moved out of the window, if it was read two ways.
    /// Backspace brings it back in, where it is weighed again until it leaves once more.
    fn decide_leaving(&mut self) {
        let n = self.shown.len();
        let Some(j) = n.checked_sub(WINDOW + 1) else {
            return;
        };
        let Some(reading) = &self.readings[j] else {
            return;
        };
        // Both readings are kept as given, so the tone style does not change them.
        let choices = self.typing.choices(WINDOW + 1, false, ToneStyle::New);
        let raw_kept = self.takes_raw(j, reading, &choices[0]);
        if let Some(reading) = &mut self.readings[j] {
            reading.raw_kept = raw_kept;
        }
    }

    /// Whether syllable `i`, read two ways, should show its raw reading after `choices`. Keeping the
    /// shown reading, a word on its raw reading leaves it only when the interpreted one wins over
    /// another spelling: one that is the only spelling the table knows (`nasau` for `nassau`)
    /// wins over nothing.
    fn takes_raw(&self, i: usize, reading: &Reading, choices: &Choices) -> bool {
        let on_raw = reading.raw != reading.interpreted && self.shown[i] == reading.raw;
        if self.keep_shown && on_raw {
            !choices.takes_raw(&reading.interpreted, self.raw_confidence)
        } else {
            choices.takes_raw(&reading.raw, self.raw_confidence)
        }
    }

    /// Removes the last syllable, as backspace into it does; the keys typed next make the syllable
    /// that replaces it.
    pub fn pop(&mut self) {
        self.offer = None;
        if self.shown.is_empty() {
            return;
        }
        self.typing.pop();
        self.shown.pop();
        self.readings.pop();
        self.pushed.pop();
        self.fixed.pop();
    }

    pub fn len(&self) -> usize {
        self.shown.len()
    }

    pub fn is_empty(&self) -> bool {
        self.shown.is_empty()
    }

    /// Whether the run holds [`MAX_RUN`] syllables. The input method then ends it (learning what it
    /// learns at a run's end) and goes on with [`Run::next`] before the next word.
    pub fn is_full(&self) -> bool {
        self.shown.len() >= MAX_RUN
    }

    /// The run that goes on after this one, guessed by `typing`, which should be empty: take it from
    /// the dictionary again, so the new run sees what was learned meanwhile. This run's last two
    /// syllables, as shown, are its context only, so they are neither shown again, changed, nor
    /// learned twice.
    pub fn next(&self, mut typing: Typing<'t>) -> Run<'t> {
        let all: Vec<&String> = self.context.iter().chain(&self.shown).collect();
        let context: Vec<String> = all[all.len().saturating_sub(CONTEXT)..]
            .iter()
            .map(|w| w.to_string())
            .collect();
        while !typing.is_empty() {
            typing.pop();
        }
        for word in &context {
            typing.push_context(word);
        }
        Run {
            typing,
            context,
            shown: Vec::new(),
            readings: Vec::new(),
            pushed: Vec::new(),
            fixed: Vec::new(),
            raw_confidence: self.raw_confidence,
            keep_shown: self.keep_shown,
            fix_margin: self.fix_margin,
            scoring: self.scoring,
            fix_again: self.fix_again,
            waiting: None,
            offer_margin: self.offer_margin,
            offer: None,
        }
    }

    /// [`Typing::listed`] for the syllables [`Run::change`] would show, counted like [`Run::shown`].
    pub fn listed(&self, ended: bool) -> Vec<bool> {
        self.typing.listed(ended).split_off(self.context.len())
    }

    /// The run as the field shows it.
    pub fn shown(&self) -> &[String] {
        &self.shown
    }

    /// The words carried from the run before as context, which `shown` leaves out: empty for a
    /// run that `Run::new` started.
    pub fn context(&self) -> &[String] {
        &self.context
    }

    /// The change that brings the field to the best guess, or `None` when it already shows it.
    /// `ended` says whether the run is over, as for [`Typing::finish`].
    pub fn change(&self, ended: bool, reach: Reach, style: ToneStyle) -> Option<Change> {
        let n = self.shown.len();
        let from = match reach {
            Reach::Run => 0,
            Reach::LastWord => n.saturating_sub(1),
        };
        let wanted = self.wanted(from, ended, style);
        let differs = |i: &usize| wanted[*i - from] != self.shown[*i];
        let first = (from..n).find(differs)?;
        let last = (from..n).rev().find(differs)?;
        Some(Change {
            first,
            old: self.shown[first..=last].to_vec(),
            new: wanted[first - from..=last - from].to_vec(),
        })
    }

    /// Records that the field now shows `change`. A change taken before the run moved on (a pop, a
    /// push, another change) no longer matches what is shown: it is refused, and nothing changes.
    #[must_use = "a refused change was not recorded"]
    pub fn apply(&mut self, change: &Change) -> bool {
        let end = change.first.checked_add(change.old.len());
        let matches = end
            .and_then(|end| self.shown.get(change.first..end))
            .is_some_and(|shown| shown == change.old.as_slice());
        if !matches || change.new.len() != change.old.len() {
            return false;
        }
        // Matching text cannot tell a word kept as typed from the one a stale change saw there.
        let alters_kept = (change.new.iter().enumerate()).any(
            |(k, new)| matches!(&self.pushed[change.first + k], Pushed::Kept(kept) if kept != new),
        );
        if alters_kept {
            return false;
        }
        let end = change.first + change.new.len();
        self.shown[change.first..end].clone_from_slice(&change.new);
        true
    }

    /// The best spelling of syllables `from..`. A syllable with two readings in the window keeps the
    /// interpreted one unless the raw one wins with the confidence asked for; one before the window
    /// keeps the reading decided when it left.
    fn wanted(&self, from: usize, ended: bool, style: ToneStyle) -> Vec<String> {
        let n = self.shown.len();
        let guess = if ended {
            self.typing.finish(style)
        } else {
            self.typing.guess(style)
        };
        let mut wanted = guess[self.context.len() + from..].to_vec();
        // A fix went in with its mark placed as the table places it, and the guess keeps marks.
        // One to the very word shown keeps the mark where the user put it.
        for (i, word) in (from..n).zip(&mut wanted) {
            if let Some(typed) = &self.fixed[i]
                && *word != self.shown[i]
                && let Some(fix) = fix_case(typed, &tone::with_style(&word.to_lowercase(), style))
            {
                *word = fix;
            }
        }
        let live = n.saturating_sub(WINDOW).max(from);
        for i in from..live {
            if let Some(reading) = &self.readings[i] {
                wanted[i - from] = reading.kept().clone();
            }
        }
        let Some(earliest) = (live..n).find(|&i| self.readings[i].is_some()) else {
            return wanted;
        };
        let choices = self.typing.choices(n - earliest, ended, style);
        for i in earliest..n {
            if let Some(reading) = &self.readings[i] {
                let takes = self.takes_raw(i, reading, &choices[i - earliest]);
                wanted[i - from] = if takes {
                    &reading.raw
                } else {
                    &reading.interpreted
                }
                .clone();
            }
        }
        wanted
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FIX_MARGIN;
    use crate::Table;

    fn table() -> Table {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/tiny.timsen");
        Table::open(path).unwrap()
    }

    fn strings(words: &[&str]) -> Vec<String> {
        words.iter().map(|w| w.to_string()).collect()
    }

    /// Pushes each word and applies the change at each word end, as an input method would.
    fn type_words(run: &mut Run, words: &[&str], reach: Reach) {
        for w in words {
            run.push(w);
            if let Some(c) = run.change(false, reach, ToneStyle::New) {
                assert!(run.apply(&c));
            }
        }
    }

    #[test]
    fn a_later_word_changes_two_syllables_in_one_batch() {
        let t = table();
        let mut run = Run::new(Typing::new(&t), 0.99);
        type_words(&mut run, &["nguoi", "ta", "co", "go"], Reach::Run);
        assert_eq!(run.shown()[3], "gõ");
        run.push("quy");
        let change = run.change(false, Reach::Run, ToneStyle::New).unwrap();
        assert_eq!(change.first, 3);
        assert_eq!(change.old, strings(&["gõ", "quy"]));
        assert_eq!(change.new, strings(&["gỗ", "quý"]));
        assert!(run.apply(&change));
        assert_eq!(run.change(false, Reach::Run, ToneStyle::New), None);
    }

    #[test]
    fn a_field_that_does_not_report_its_text_changes_only_the_last_word() {
        let t = table();
        let mut run = Run::new(Typing::new(&t), 0.99);
        type_words(&mut run, &["nguoi", "ta", "co", "go"], Reach::LastWord);
        run.push("quy");
        let change = run.change(false, Reach::LastWord, ToneStyle::New).unwrap();
        assert_eq!(change.first, 4);
        assert_eq!(change.old, strings(&["quy"]));
        assert_eq!(change.new, strings(&["quý"]));
    }

    #[test]
    fn backspace_into_a_word_then_more_keys_replaces_it() {
        let t = table();
        let mut run = Run::new(Typing::new(&t), 0.99);
        type_words(&mut run, &["nguoi", "ta", "co", "go", "quy"], Reach::Run);
        assert_eq!(run.shown()[3], "gỗ");
        run.pop();
        run.pop();
        type_words(&mut run, &["go", "cua"], Reach::Run);
        assert_eq!(run.shown()[3], "gõ");
        assert_eq!(run.len(), 5);
    }

    #[test]
    fn a_raw_reading_needs_the_confidence_asked_for() {
        let t = table();
        for (confidence, want) in [(0.0, "file"), (1.1, "fìle")] {
            let mut run = Run::new(Typing::new(&t), confidence);
            run.push("mở");
            run.push_either("fìle", "file");
            run.push("code");
            if let Some(c) = run.change(true, Reach::Run, ToneStyle::New) {
                assert!(run.apply(&c));
            }
            assert_eq!(run.shown()[1], want, "confidence {confidence}");
        }
    }

    #[test]
    fn a_raw_reading_shown_goes_back_when_the_context_turns() {
        let t = table();
        let mut run = Run::new(Typing::new(&t), 0.0);
        run.push("mở");
        run.push_either("tét", "test");
        assert!(run.apply(&Change {
            first: 1,
            old: strings(&["tét"]),
            new: strings(&["test"]),
        }));
        let change = run.change(true, Reach::Run, ToneStyle::New).unwrap();
        assert_eq!(change.old, strings(&["test"]));
        assert_eq!(change.new, strings(&["tét"]));
    }

    /// The word after "mở" as the field ends up showing it, pushed with its keys shown or not.
    fn ended(t: &Table, confidence: f64, keeping: bool, keys: bool, word: (&str, &str)) -> String {
        let mut run = Run::new(Typing::new(t), confidence).keeping_shown(keeping);
        run.push("mở");
        if keys {
            run.push_either_keys(word.0, word.1);
            assert_eq!(run.shown()[1], word.1, "the field shows the keys");
        } else {
            run.push_either(word.0, word.1);
        }
        run.push("code");
        if let Some(c) = run.change(true, Reach::Run, ToneStyle::New) {
            assert!(run.apply(&c));
        }
        run.shown()[1].clone()
    }

    #[test]
    fn a_word_ended_on_its_keys_keeps_them_unless_the_composed_reading_wins() {
        let t = table();
        // No confidence is enough for either reading: what the field shows stays.
        assert_eq!(ended(&t, 1.1, true, true, ("fìle", "file")), "file");
        assert_eq!(ended(&t, 1.1, true, false, ("fìle", "file")), "fìle");
        // The only spelling the table knows wins over nothing: the keys stay.
        assert_eq!(ended(&t, 0.0, true, true, ("tét", "test")), "test");
    }

    #[test]
    fn a_word_on_its_keys_goes_back_when_the_composed_reading_wins() {
        let t = table();
        let mut run = Run::new(Typing::new(&t), 0.99).keeping_shown(true);
        run.push_either_keys("tét", "test");
        let reading = run.readings[0].take().unwrap();
        let ranked = |first: &str, second: &str, confidence| Choices {
            spellings: strings(&[first, second]),
            confidence,
        };
        assert!(!run.takes_raw(0, &reading, &ranked("tét", "test", 0.995)));
        assert!(run.takes_raw(0, &reading, &ranked("tét", "test", 0.98)));
        assert!(run.takes_raw(0, &reading, &ranked("test", "tét", 0.6)));
    }

    #[test]
    fn without_keeping_the_shown_reading_a_word_is_decided_as_before() {
        let t = table();
        assert_eq!(ended(&t, 1.1, false, true, ("fìle", "file")), "fìle");
        assert_eq!(ended(&t, 0.0, false, true, ("fìle", "file")), "file");
        assert_eq!(ended(&t, 0.0, false, false, ("tét", "test")), "tét");
    }

    #[test]
    fn keeping_the_shown_reading_holds_a_word_the_run_took_as_keys() {
        let t = table();
        for (keeping, want) in [(true, None), (false, Some("fìle"))] {
            let mut run = Run::new(Typing::new(&t), 0.0).keeping_shown(keeping);
            run.push("mở");
            run.push_either("fìle", "file");
            let c = run.change(false, Reach::Run, ToneStyle::New).unwrap();
            assert!(run.apply(&c));
            assert_eq!(run.shown()[1], "file");
            // Now neither reading has the confidence to replace the other.
            run.raw_confidence = 1.1;
            let c = run.change(true, Reach::Run, ToneStyle::New);
            assert_eq!(
                c.map(|c| c.new[0].clone()).as_deref(),
                want,
                "keeping {keeping}"
            );
        }
    }

    #[test]
    fn a_word_on_its_keys_leaves_the_window_on_its_keys() {
        let t = table();
        for (keeping, want) in [(true, "file"), (false, "fìle")] {
            let mut run = Run::new(Typing::new(&t), 1.1).keeping_shown(keeping);
            run.push("mở");
            run.push_either_keys("fìle", "file");
            for _ in 0..WINDOW {
                run.push("ta");
            }
            assert_eq!(
                run.wanted(1, true, ToneStyle::New)[0],
                want,
                "keeping {keeping}"
            );
        }
    }

    #[test]
    fn a_change_that_no_longer_matches_is_refused() {
        let t = table();
        let mut run = Run::new(Typing::new(&t), 0.99);
        type_words(&mut run, &["nguoi", "ta", "co"], Reach::Run);
        run.push("go");
        let change = run.change(false, Reach::Run, ToneStyle::New).unwrap();
        run.pop();
        assert!(!run.apply(&change), "the syllable it replaces is gone");
        run.push("phim");
        assert!(!run.apply(&change), "another syllable stands there now");
        let shown = run.shown().to_vec();
        let wrong = Change {
            first: 0,
            old: shown[..1].to_vec(),
            new: strings(&["a", "b"]),
        };
        assert!(!run.apply(&wrong), "new must be as long as old");
        assert_eq!(run.shown(), shown);
    }

    /// What a run sees after `context` kept as shown, for the syllables after it.
    fn after(t: &Table, context: &[&str], run: &[&str]) -> Vec<String> {
        let mut typing = Typing::new(t);
        for w in context {
            // One reading given twice is kept as given, never guessed again.
            typing.push_either(w, w);
        }
        for w in run {
            typing.push(w);
        }
        typing.guess(ToneStyle::New)[context.len()..].to_vec()
    }

    #[test]
    fn the_next_run_reads_the_last_two_syllables_as_context_only() {
        let t = table();
        let mut run = Run::new(Typing::new(&t), 0.99);
        type_words(&mut run, &["nguoi", "ta", "co", "go"], Reach::Run);
        let context: Vec<String> = run.shown()[2..].to_vec();
        let mut next = run.next(Typing::new(&t));
        assert!(next.is_empty());
        assert_eq!(next.context, context);
        next.pop();
        assert_eq!(next.context, context, "backspace never reaches the context");
        type_words(&mut next, &["quy", "nha"], Reach::Run);
        let context: Vec<&str> = context.iter().map(String::as_str).collect();
        assert_eq!(next.shown(), after(&t, &context, &["quy", "nha"]));
        assert_eq!(next.len(), 2, "the context is not shown again");
    }

    #[test]
    fn the_context_is_kept_as_shown_and_not_guessed_again() {
        let t = table();
        let mut run = Run::new(Typing::new(&t), 0.99);
        // No change was applied, so `co go` stands unmarked in the field.
        for w in ["nguoi", "ta", "co", "go"] {
            run.push(w);
        }
        let next = run.next(Typing::new(&t));
        assert_eq!(next.context(), ["co", "go"]);
        assert!(run.context().is_empty());
        let mut guessed = Typing::new(&t);
        guessed.push("co");
        guessed.push("go");
        assert_ne!(guessed.guess(ToneStyle::New), ["co", "go"]);
        assert_eq!(next.typing.guess(ToneStyle::New), ["co", "go"]);
    }

    #[test]
    fn a_word_read_two_ways_is_decided_when_it_leaves_the_window() {
        let t = table();
        let mut run = Run::new(Typing::new(&t), 0.0);
        run.push("mở");
        run.push_either("fìle", "file");
        assert_eq!(run.wanted(1, false, ToneStyle::New)[0], "file");
        for _ in 0..WINDOW {
            run.push("ta");
        }
        // Out of the window, its reading no longer depends on the confidence or what comes next.
        run.raw_confidence = 1.1;
        assert_eq!(run.wanted(1, true, ToneStyle::New)[0], "file");
        run.pop();
        assert_eq!(
            run.wanted(1, true, ToneStyle::New)[0],
            "fìle",
            "back in, weighed again"
        );
    }

    #[test]
    fn a_short_run_passes_on_context_from_the_one_before() {
        let t = table();
        let mut run = Run::new(Typing::new(&t), 0.99);
        type_words(&mut run, &["nguoi", "ta", "co"], Reach::Run);
        let mut next = run.next(Typing::new(&t));
        type_words(&mut next, &["go"], Reach::Run);
        let last = run.shown()[2].clone();
        let mut third = next.next(Typing::new(&t));
        type_words(&mut third, &["quy"], Reach::Run);
        let gone = next.shown()[0].clone();
        assert_eq!(third.context, [last.clone(), gone.clone()]);
        assert_eq!(third.shown(), after(&t, &[&last, &gone], &["quy"]));
    }

    #[test]
    fn a_run_is_full_at_the_cap() {
        let t = table();
        let mut run = Run::new(Typing::new(&t), 0.99);
        for _ in 0..MAX_RUN - 1 {
            run.push("ta");
        }
        assert!(!run.is_full());
        run.push("ta");
        assert!(run.is_full());
        assert!(!run.next(Typing::new(&t)).is_full());
    }

    #[test]
    fn an_empty_run_has_nothing_to_change() {
        let t = table();
        let run = Run::new(Typing::new(&t), 0.99);
        assert!(run.is_empty());
        assert_eq!(run.change(true, Reach::LastWord, ToneStyle::New), None);
    }

    #[test]
    fn a_syllable_nothing_knows_is_fixed_when_its_word_ends() {
        let t = table();
        let mut run = Run::new(Typing::new(&t), 0.99).fixing(Some(FIX_MARGIN));
        type_words(&mut run, &["toi", "go"], Reach::Run);
        run.push("Phmi");
        let change = run.change(false, Reach::LastWord, ToneStyle::New).unwrap();
        assert_eq!(
            (change.old, change.new),
            (strings(&["Phmi"]), strings(&["Phím"]))
        );
    }

    #[test]
    fn a_fix_is_spelled_in_the_tone_style_asked_for() {
        let t = table();
        for (typed, new, old) in [
            ("khaor", "khoẻ", "khỏe"),
            ("Khaor", "Khoẻ", "Khỏe"),
            ("KHAOR", "KHOẺ", "KHỎE"),
        ] {
            let mut run = Run::new(Typing::new(&t), 0.99).fixing(Some(FIX_MARGIN));
            type_words(&mut run, &["chúc", "anh"], Reach::Run);
            let nearby = [Nearby {
                word: "khoẻ",
                cost: 1.0,
                keep_bonus: 0.0,
                later_bonus: 0.0,
            }];
            run.push_nearby(typed, &nearby);
            assert_eq!(run.last_fix(), Some(2));
            let change = run.change(false, Reach::Run, ToneStyle::New).unwrap();
            assert_eq!(change.new, strings(&[new]));
            let change = run.change(false, Reach::Run, ToneStyle::Old).unwrap();
            assert_eq!(change.new, strings(&[old]));
            assert!(run.apply(&change));
            assert_eq!(run.change(true, Reach::Run, ToneStyle::Old), None);
            assert!(run.undo_fix());
            let back = run.change(false, Reach::Run, ToneStyle::Old).unwrap();
            assert_eq!(back.new, strings(&[typed]));
        }
    }

    #[test]
    fn a_fix_to_the_word_typed_leaves_its_mark_where_the_user_put_it() {
        let t = table();
        let mut run = Run::new(Typing::new(&t), 0.99).fixing(Some(FIX_MARGIN));
        type_words(&mut run, &["chúc", "anh"], Reach::Run);
        let nearby = [Nearby {
            word: "khoe",
            cost: 1.0,
            keep_bonus: 6.0,
            later_bonus: 0.0,
        }];
        run.push_slip("khoẻ", None, &nearby, 4.0);
        assert_eq!(run.last_fix(), Some(2), "the word typed won");
        assert_eq!(run.change(false, Reach::Run, ToneStyle::Old), None);
    }

    #[test]
    fn a_fix_to_the_reading_shown_leaves_its_mark_where_the_user_put_it() {
        let t = table();
        for (interpreted, raw) in [("khoè", "khoẻ"), ("Khoè", "Khoẻ"), ("KHOÈ", "KHOẺ")] {
            let mut run = Run::new(Typing::new(&t), 0.99)
                .fixing(Some(FIX_MARGIN))
                .fixing_again(true);
            type_words(&mut run, &["chúc", "anh"], Reach::Run);
            let nearby = [Nearby {
                word: "khoẻ",
                cost: 1.0,
                keep_bonus: 0.0,
                later_bonus: 14.0,
            }];
            run.push_marks(interpreted, Some(raw), &nearby);
            if let Some(c) = run.change(false, Reach::Run, ToneStyle::Old) {
                assert!(run.apply(&c));
            }
            assert_eq!(run.shown()[2], raw);
            run.push("mạnh");
            assert_eq!(run.last_fix(), Some(2), "the reading shown won");
            assert_eq!(run.change(false, Reach::Run, ToneStyle::Old), None);
        }
    }

    #[test]
    fn a_fix_that_does_not_win_by_the_margin_is_not_made() {
        let t = table();
        // On the fixture, phmi after "ban" wins by 3.87 when its word ends.
        let mut run = Run::new(Typing::new(&t), 0.99).fixing(Some(FIX_MARGIN));
        type_words(&mut run, &["ban", "phmi"], Reach::Run);
        assert_eq!(run.shown()[1], "phmi");
        let mut run = Run::new(Typing::new(&t), 0.99).fixing(Some(3.8));
        type_words(&mut run, &["ban", "phmi"], Reach::Run);
        assert_eq!(run.shown()[1], "phím");
    }

    #[test]
    fn a_fix_keeps_a_word_typed_in_capitals_in_capitals() {
        let t = table();
        let mut run = Run::new(Typing::new(&t), 0.99).fixing(Some(FIX_MARGIN));
        type_words(&mut run, &["toi", "go", "PHM"], Reach::Run);
        assert_eq!(run.shown()[2], "PHÍM", "the added letter is a capital too");
    }

    #[test]
    fn a_word_in_mixed_case_is_left_as_typed() {
        let t = table();
        for typed in ["phM", "phMi", "pHmi"] {
            let mut run = Run::new(Typing::new(&t), 0.99).fixing(Some(FIX_MARGIN));
            type_words(&mut run, &["toi", "go", typed], Reach::Run);
            assert_eq!(run.shown()[2], typed);
        }
        let mut run = Run::new(Typing::new(&t), 0.99).fixing(Some(FIX_MARGIN));
        type_words(&mut run, &["toi", "go", "Phm"], Reach::Run);
        assert_eq!(run.shown()[2], "Phím");
    }

    #[test]
    fn a_word_with_a_letter_beyond_plain_latin_is_never_fixed() {
        let t = table();
        for typed in ["phi\u{300}m", "phi\u{1ab0}m", "phïm", "phmí\u{301}"] {
            let mut run = Run::new(Typing::new(&t), 0.99).fixing(Some(FIX_MARGIN));
            type_words(&mut run, &["toi", "go", typed], Reach::Run);
            assert_eq!(run.shown()[2], typed);
        }
    }

    #[test]
    fn a_letter_that_lowercases_to_plain_latin_is_not_plain() {
        let t = table();
        let mut run = Run::new(Typing::new(&t), 0.99).fixing(Some(FIX_MARGIN));
        // U+212A, the Kelvin sign, lowercases to an ASCII k.
        type_words(&mut run, &["chuc", "anh", "\u{212a}he"], Reach::Run);
        assert_eq!(run.shown()[2], "\u{212a}he");
    }

    #[test]
    fn a_word_of_any_length_is_pushed_without_running_out_of_memory() {
        let t = table();
        let mut run = Run::new(Typing::new(&t), 0.99).fixing(Some(FIX_MARGIN));
        let long = "x".repeat(10_000);
        type_words(&mut run, &["toi", &long], Reach::Run);
        assert_eq!(run.shown()[1], long);
    }

    #[test]
    fn fixing_is_off_by_default() {
        let t = table();
        let mut run = Run::new(Typing::new(&t), 0.99);
        type_words(&mut run, &["toi", "go", "phmi"], Reach::Run);
        assert_eq!(run.shown()[2], "phmi");
        let next = run.next(Typing::new(&t));
        assert_eq!(next.fix_margin, None, "the next run keeps the setting");
    }

    #[test]
    fn undoing_a_fix_brings_back_what_was_typed_for_good() {
        let t = table();
        let mut run = Run::new(Typing::new(&t), 0.99).fixing(Some(FIX_MARGIN));
        type_words(&mut run, &["toi", "go", "phmi", "rat"], Reach::Run);
        assert_eq!(run.shown()[2], "phím");
        assert!(run.undo_fix());
        let change = run.change(false, Reach::Run, ToneStyle::New).unwrap();
        assert_eq!((change.first, &change.new), (2, &strings(&["phmi"])));
        assert!(run.apply(&change));
        type_words(&mut run, &["nhanh"], Reach::Run);
        assert_eq!(run.shown(), strings(&["tôi", "gõ", "phmi", "rất", "nhanh"]));
        assert!(!run.undo_fix(), "nothing left to undo");
    }

    #[test]
    fn the_latest_fix_is_found_until_it_is_undone() {
        let t = table();
        let mut run = Run::new(Typing::new(&t), 0.99).fixing(Some(FIX_MARGIN));
        type_words(&mut run, &["toi", "go"], Reach::Run);
        assert_eq!(run.last_fix(), None);
        type_words(&mut run, &["phmi", "rat"], Reach::Run);
        assert_eq!(run.last_fix(), Some(2), "the fix stays found after a word");
        type_words(&mut run, &["toi", "go", "phmi"], Reach::Run);
        assert_eq!(run.last_fix(), Some(6));
        assert!(run.undo_fix());
        assert_eq!(run.last_fix(), Some(2), "the earlier fix is next");
        for _ in 0..4 {
            run.pop();
        }
        assert_eq!(run.last_fix(), Some(2));
        run.pop();
        assert_eq!(run.last_fix(), None, "popped with its word");
    }

    #[test]
    fn a_fix_is_undone_after_its_run_ended() {
        let t = table();
        let mut run = Run::new(Typing::new(&t), 0.99).fixing(Some(FIX_MARGIN));
        type_words(&mut run, &["toi", "go", "phmi"], Reach::Run);
        if let Some(c) = run.change(true, Reach::Run, ToneStyle::New) {
            assert!(run.apply(&c));
        }
        assert_eq!(run.shown()[2], "phím");
        assert!(run.undo_fix());
        let change = run.change(true, Reach::Run, ToneStyle::New).unwrap();
        assert_eq!((change.first, &change.new), (2, &strings(&["phmi"])));
        assert!(run.apply(&change));
        assert_eq!(run.shown(), strings(&["tôi", "gõ", "phmi"]));
    }

    #[test]
    fn an_undone_fix_learned_as_typed_is_not_fixed_again() {
        let mut d = crate::Dictionary::new(std::sync::Arc::new(table()));
        // As an input method learns a run: guessed words unknown, the undone one as typed.
        d.learn(&[None, None, Some("phmi")]);
        let mut run = Run::new(d.typing(), 0.99).fixing(Some(FIX_MARGIN));
        type_words(&mut run, &["toi", "go", "phmi"], Reach::Run);
        assert_eq!(run.shown()[2], "phmi");
        assert_eq!(run.last_fix(), None);
    }

    #[test]
    fn a_word_pushed_as_typed_stays_so_and_is_context() {
        let t = table();
        let mut run = Run::new(Typing::new(&t), 0.99).fixing(Some(FIX_MARGIN));
        type_words(&mut run, &["toi", "go"], Reach::Run);
        run.push_as_typed("phmi");
        assert_eq!(run.last_fix(), None, "not fixed");
        type_words(&mut run, &["rat", "nhanh"], Reach::Run);
        if let Some(c) = run.change(true, Reach::Run, ToneStyle::New) {
            assert!(run.apply(&c));
        }
        assert_eq!(run.shown(), strings(&["tôi", "gõ", "phmi", "rất", "nhanh"]));
        run.pop();
        run.pop();
        run.pop();
        assert_eq!(run.len(), 2);
    }

    #[test]
    fn a_change_taken_before_a_word_was_kept_does_not_alter_it() {
        let t = table();
        let mut run = Run::new(Typing::new(&t), 0.99).fixing(Some(FIX_MARGIN));
        type_words(&mut run, &["toi", "go"], Reach::Run);
        run.push("phmi");
        let fix = run.change(false, Reach::LastWord, ToneStyle::New).unwrap();
        assert_eq!(fix.new, strings(&["phím"]));
        run.pop();
        run.push_as_typed("phmi");
        assert!(!run.apply(&fix), "pushed as typed");
        run.pop();
        run.push("phmi");
        assert!(run.apply(&fix));
        assert!(run.undo_fix());
        let back = run.change(false, Reach::LastWord, ToneStyle::New).unwrap();
        assert!(run.apply(&back));
        assert!(!run.apply(&fix), "its fix undone");
        assert_eq!(run.shown(), strings(&["tôi", "gõ", "phmi"]));
    }

    /// Applies the change the run wants now, as an input method does after a key.
    fn show(run: &mut Run, ended: bool) -> Option<Change> {
        let change = run.change(ended, Reach::Run, ToneStyle::New)?;
        assert!(run.apply(&change));
        Some(change)
    }

    #[test]
    fn a_guessed_word_kept_as_typed_stays_so() {
        let t = table();
        let mut run = Run::new(Typing::new(&t), 0.99);
        type_words(&mut run, &["toi", "go"], Reach::Run);
        assert_eq!(run.shown(), strings(&["tôi", "gõ"]));
        let held = run.keep(1, "go").unwrap();
        assert_eq!(held.at(), 1);
        let back = show(&mut run, false).unwrap();
        assert_eq!((back.first, back.new), (1, strings(&["go"])));
        type_words(&mut run, &["rat", "nhanh"], Reach::Run);
        show(&mut run, true);
        assert_eq!(run.shown(), strings(&["tôi", "go", "rất", "nhanh"]));
        assert!(run.keep(1, "go").is_none(), "kept already");
        assert!(run.keep(4, "x").is_none(), "no such syllable");
    }

    #[test]
    fn a_kept_word_released_is_guessed_again() {
        let t = table();
        let mut run = Run::new(Typing::new(&t), 0.99);
        type_words(&mut run, &["toi", "go"], Reach::Run);
        let held = [run.keep(0, "toi").unwrap(), run.keep(1, "go").unwrap()];
        show(&mut run, false);
        assert_eq!(run.shown(), strings(&["toi", "go"]));
        for held in held {
            assert!(run.release(held));
        }
        show(&mut run, false);
        assert_eq!(run.shown(), strings(&["tôi", "gõ"]));
    }

    #[test]
    fn a_kept_fix_released_is_a_fix_again() {
        let t = table();
        let mut run = Run::new(Typing::new(&t), 0.99).fixing(Some(FIX_MARGIN));
        type_words(&mut run, &["toi", "go", "phmi"], Reach::Run);
        assert_eq!(run.shown()[2], "phím");
        let held = run.keep(2, "phmi").unwrap();
        assert_eq!(run.last_fix(), None);
        show(&mut run, false);
        assert_eq!(run.shown()[2], "phmi");
        assert!(run.release(held));
        assert_eq!(run.last_fix(), Some(2));
        show(&mut run, false);
        assert_eq!(run.shown()[2], "phím");
    }

    #[test]
    fn a_release_after_the_word_went_changes_nothing() {
        let t = table();
        let mut run = Run::new(Typing::new(&t), 0.99);
        type_words(&mut run, &["toi", "go"], Reach::Run);
        let held = run.keep(1, "go").unwrap();
        show(&mut run, false);
        run.pop();
        type_words(&mut run, &["go"], Reach::Run);
        assert!(!run.release(held), "a new word stands there");
        assert_eq!(run.shown(), strings(&["tôi", "gõ"]));
    }

    #[test]
    fn the_confidence_of_each_syllable_is_given() {
        let t = table();
        let mut run = Run::new(Typing::new(&t), 0.99);
        type_words(&mut run, &["toi", "go"], Reach::Run);
        for i in 0..2 {
            let c = run.confidence(i, false, ToneStyle::New).unwrap();
            assert!(c > 0.0 && c <= 1.0, "syllable {i}: {c}");
        }
        assert_eq!(run.confidence(2, false, ToneStyle::New), None);
    }

    #[test]
    fn a_word_in_the_personal_dictionary_is_never_fixed() {
        let mut d = crate::Dictionary::new(std::sync::Arc::new(table()));
        d.learn(&[Some("phmí")]);
        let mut run = Run::new(d.typing(), 0.99).fixing(Some(FIX_MARGIN));
        type_words(&mut run, &["toi", "go", "phmi"], Reach::Run);
        assert_eq!(
            run.shown()[2],
            "phmí",
            "the learned word, not fixed to phím"
        );
    }

    /// Pushes a word with the words near its keys and applies the change, as an input method would.
    fn type_nearby(run: &mut Run, word: &str, nearby: &[(&str, f64)]) {
        let nearby: Vec<Nearby> = (nearby.iter())
            .map(|&(word, cost)| Nearby {
                word,
                cost,
                keep_bonus: 0.0,
                later_bonus: 0.0,
            })
            .collect();
        run.push_nearby(word, &nearby);
        if let Some(c) = run.change(false, Reach::Run, ToneStyle::New) {
            assert!(run.apply(&c));
        }
    }

    #[test]
    fn a_word_near_the_keys_typed_replaces_a_syllable_nothing_knows() {
        let t = table();
        let mut run = Run::new(Typing::new(&t), 0.99).fixing(Some(FIX_MARGIN));
        type_words(&mut run, &["tôi", "gõ"], Reach::Run);
        assert!(run.may_fix("Phsifm"));
        type_nearby(&mut run, "Phsifm", &[("phím", 1.0), ("nhanh", 2.5)]);
        assert_eq!(run.shown()[2], "Phím");
        assert_eq!(run.last_fix(), Some(2));
        assert!(run.undo_fix());
        let back = run.change(false, Reach::Run, ToneStyle::New).unwrap();
        assert_eq!(back.new, strings(&["Phsifm"]));
    }

    #[test]
    fn a_nearby_word_that_costs_too_much_is_not_taken() {
        let t = table();
        // On the fixture, phím after "tôi gõ" wins by 17.85 before its cost, 2 for each unit.
        for (cost, shown) in [(6.5, "phím"), (7.0, "phsifm")] {
            let mut run = Run::new(Typing::new(&t), 0.99).fixing(Some(FIX_MARGIN));
            type_words(&mut run, &["tôi", "gõ"], Reach::Run);
            type_nearby(&mut run, "phsifm", &[("phím", cost)]);
            assert_eq!(run.shown()[2], shown, "cost {cost}");
        }
    }

    #[test]
    fn a_syllable_given_nearby_words_is_fixed_to_none_but_those() {
        let t = table();
        let mut run = Run::new(Typing::new(&t), 0.99).fixing(Some(FIX_MARGIN));
        type_words(&mut run, &["tôi", "gõ"], Reach::Run);
        // One edit from phim, which a plain push fixes it to.
        type_nearby(&mut run, "phmi", &[]);
        type_nearby(
            &mut run,
            "phmi",
            &[("xyzzy", 1.0), ("phmí", 1.0), ("phmi", 1.0)],
        );
        assert_eq!(run.shown()[2..], strings(&["phmi", "phmi"]));
        assert_eq!(run.last_fix(), None);
    }

    #[test]
    fn nearby_words_that_come_to_one_spelling_do_not_compete() {
        let t = table();
        let mut run = Run::new(Typing::new(&t), 0.99).fixing(Some(FIX_MARGIN));
        type_words(&mut run, &["tôi", "gõ"], Reach::Run);
        type_nearby(
            &mut run,
            "phsifm",
            &[("phim", 1.0), ("phím", 1.0), ("PHÍM", 3.0)],
        );
        assert_eq!(run.shown()[2], "phím");
    }

    #[test]
    fn a_word_something_knows_takes_no_nearby_word() {
        let mut d = crate::Dictionary::new(std::sync::Arc::new(table()));
        d.learn(&[Some("phsím")]);
        let mut run = Run::new(d.typing(), 0.99).fixing(Some(FIX_MARGIN));
        type_words(&mut run, &["tôi", "gõ"], Reach::Run);
        for known in ["nhanh", "Gỗ", "go", "phsím"] {
            assert!(!run.may_fix(known), "{known}");
            type_nearby(&mut run, known, &[("phím", 1.0)]);
            assert_eq!(run.last_fix(), None, "{known}");
        }
        assert!(run.may_fix("phsifm"));
        let off = Run::new(d.typing(), 0.99);
        assert!(!off.may_fix("phsifm"), "fixing is off");
    }

    #[test]
    fn a_learned_word_the_table_lacks_is_known_only_by_learning() {
        let t = std::sync::Arc::new(table());
        let mut d = crate::Dictionary::new(std::sync::Arc::clone(&t));
        d.learn(&[Some("gemini"), Some("phsím"), Some("nhanh"), Some("zhòa")]);
        let run = Run::new(d.typing(), 0.99);
        // Either tone placement names the one learned word.
        assert!(run.learned_only("zhòa") && run.learned_only("zhoà"));
        for learned in ["gemini", "Gemini", "phsím", "PHSÍM"] {
            assert!(run.learned_only(learned), "{learned}");
        }
        // In the table, never learned, learned with other marks, or nothing at all.
        for other in ["nhanh", "gõ", "xyzzy", "phsim", ""] {
            assert!(!run.learned_only(other), "{other}");
        }
        assert!(!Run::new(Typing::new(&t), 0.99).learned_only("gemini"));
    }

    #[test]
    fn a_run_asks_the_counts_it_started_with_what_was_learned() {
        let mut d = crate::Dictionary::new(std::sync::Arc::new(table()));
        let before = Run::new(d.typing(), 0.99);
        d.learn(&[Some("gemini")]);
        assert!(!before.learned_only("gemini"));
        assert!(Run::new(d.typing(), 0.99).learned_only("gemini"));
        let after = Run::new(d.typing(), 0.99);
        d.clear();
        assert!(after.learned_only("gemini"));
        assert!(!Run::new(d.typing(), 0.99).learned_only("gemini"));
    }

    // On the fixture, người for ngwoif at the start of a run wins by 2 at its end and by 16.67
    // once "ta" follows.
    const SHORT_OF_THE_MARGIN: [(&str, f64); 2] = [("người", 1.0), ("tôi", 2.0)];

    #[test]
    fn a_syllable_short_of_the_margin_is_fixed_once_the_next_word_ends() {
        let t = table();
        for (again, shown) in [(true, "Người"), (false, "Ngwoif")] {
            let run = Run::new(Typing::new(&t), 0.99).fixing(Some(FIX_MARGIN));
            let mut run = run.fixing_again(again);
            type_nearby(&mut run, "Ngwoif", &SHORT_OF_THE_MARGIN);
            assert_eq!(run.shown(), strings(&["Ngwoif"]), "not at its end");
            run.push("ta");
            let change = run.change(false, Reach::Run, ToneStyle::New);
            assert_eq!(change.is_some(), again);
            if let Some(change) = change {
                assert_eq!((change.first, &change.new), (0, &strings(&["Người"])));
                assert!(run.apply(&change));
            }
            assert_eq!(run.shown(), strings(&[shown, "ta"]));
            assert_eq!(run.last_fix(), again.then_some(0));
        }
    }

    /// `người` near `ngwoif`, with a cost and the bonuses at its end and after the next word.
    fn near_nguoi(cost: f64, keep_bonus: f64, later_bonus: f64) -> [Nearby<'static>; 1] {
        [Nearby {
            word: "người",
            cost,
            keep_bonus,
            later_bonus,
        }]
    }

    /// The cost that leaves người `margin` above keeping ngwoif, typed alone or before "ta".
    fn cost_for(t: &Table, then: Option<&str>, margin: f64) -> f64 {
        let mut typing = Typing::new(t);
        typing.push("ngwoif");
        if let Some(then) = then {
            typing.push(then);
        }
        let free = typing.fix_nearby(0, false, &near_nguoi(0.0, 0.0, 0.0));
        (free.unwrap().margin - margin) / 2.0
    }

    #[test]
    fn the_later_bonus_counts_when_the_next_word_ends() {
        let t = table();
        // Short of the margin by 2 once "ta" follows, and far short at its end.
        let cost = cost_for(&t, Some("ta"), 2.0);
        for (keep, later, shown) in [
            (0.0, 0.0, "ngwoif"),
            (0.0, 4.0, "người"),
            (4.0, 0.0, "ngwoif"),
            (4.0, 4.0, "người"),
        ] {
            let run = Run::new(Typing::new(&t), 0.99).fixing(Some(FIX_MARGIN));
            let mut run = run.fixing_again(true);
            run.push_nearby("ngwoif", &near_nguoi(cost, keep, later));
            assert_eq!(run.change(false, Reach::Run, ToneStyle::New), None);
            assert_eq!(
                run.shown(),
                strings(&["ngwoif"]),
                "{keep} {later}: at its end"
            );
            run.push("ta");
            if let Some(change) = run.change(false, Reach::Run, ToneStyle::New) {
                assert!(run.apply(&change));
            }
            assert_eq!(run.shown(), strings(&[shown, "ta"]), "{keep} {later}");
        }
    }

    #[test]
    fn only_the_keep_bonus_counts_at_the_end_of_the_word() {
        let t = table();
        // Short of the margin by 3 at its end.
        let cost = cost_for(&t, None, 1.0);
        for (keep, later, shown) in [(4.0, 0.0, "người"), (0.0, 4.0, "ngwoif")] {
            let mut run = Run::new(Typing::new(&t), 0.99).fixing(Some(FIX_MARGIN));
            run.push_nearby("ngwoif", &near_nguoi(cost, keep, later));
            if let Some(change) = run.change(false, Reach::Run, ToneStyle::New) {
                assert!(run.apply(&change));
            }
            assert_eq!(run.shown(), strings(&[shown]), "{keep} {later}");
        }
    }

    #[test]
    fn the_setting_counts_when_the_next_word_ends() {
        let t = table();
        for (at_its_end, at_the_next) in [(false, true), (true, false)] {
            let run = Run::new(Typing::new(&t), 0.99).fixing(Some(FIX_MARGIN));
            let mut run = run.fixing_again(at_its_end);
            type_nearby(&mut run, "ngwoif", &SHORT_OF_THE_MARGIN);
            let mut run = run.fixing_again(at_the_next);
            run.push("ta");
            assert_eq!(run.last_fix(), at_the_next.then_some(0));
        }
    }

    #[test]
    fn a_fix_made_after_the_next_word_is_undone_like_any_other() {
        let t = table();
        let run = Run::new(Typing::new(&t), 0.99).fixing(Some(FIX_MARGIN));
        let mut run = run.fixing_again(true);
        type_nearby(&mut run, "ngwoif", &SHORT_OF_THE_MARGIN);
        type_words(&mut run, &["ta", "co"], Reach::Run);
        assert_eq!(run.shown(), strings(&["người", "ta", "có"]));
        assert!(run.undo_fix());
        let back = run.change(false, Reach::Run, ToneStyle::New).unwrap();
        assert_eq!((back.first, &back.new), (0, &strings(&["ngwoif"])));
        assert!(run.apply(&back));
        type_words(&mut run, &["go"], Reach::Run);
        assert_eq!(run.shown()[0], "ngwoif", "kept as typed for good");
    }

    #[test]
    fn only_the_word_right_after_decides_a_waiting_syllable() {
        let t = table();
        let fixing = |t| Run::new(Typing::new(t), 0.99).fixing(Some(FIX_MARGIN));
        // The syllable was taken back before the next word: what replaces it does not wait.
        let mut run = fixing(&t).fixing_again(true);
        type_nearby(&mut run, "ngwoif", &SHORT_OF_THE_MARGIN);
        run.pop();
        type_words(&mut run, &["xyzzy", "ta"], Reach::Run);
        assert_eq!(run.shown(), strings(&["xyzzy", "ta"]));
        // The word after did not decide it, so the one after that does not either.
        let mut run = fixing(&t).fixing_again(true);
        type_nearby(&mut run, "ngwoif", &SHORT_OF_THE_MARGIN);
        type_words(&mut run, &["xyzzy", "ta"], Reach::Run);
        assert_eq!(run.shown()[0], "ngwoif");
        // Taking the word after back and typing another does not ask again.
        let mut run = fixing(&t).fixing_again(true);
        type_nearby(&mut run, "ngwoif", &SHORT_OF_THE_MARGIN);
        run.push("xyzzy");
        run.pop();
        type_words(&mut run, &["ta"], Reach::Run);
        assert_eq!(run.shown(), strings(&["ngwoif", "ta"]));
    }

    #[test]
    fn a_waiting_syllable_is_decided_whichever_way_the_next_word_goes_in() {
        let t = table();
        for way in 0..3 {
            let run = Run::new(Typing::new(&t), 0.99).fixing(Some(FIX_MARGIN));
            let mut run = run.fixing_again(true);
            type_nearby(&mut run, "ngwoif", &SHORT_OF_THE_MARGIN);
            match way {
                0 => run.push_either("ta", "ta"),
                1 => run.push_as_typed("ta"),
                _ => run.push_nearby("ta", &[]),
            }
            assert_eq!(run.last_fix(), Some(0), "way {way}");
        }
    }

    /// Pushes a word with the words that differ from it only in marks and applies the change.
    fn type_marks(run: &mut Run, word: &str, raw: Option<&str>, nearby: &[(&str, f64)]) {
        let nearby: Vec<Nearby> = (nearby.iter())
            .map(|&(word, cost)| Nearby {
                word,
                cost,
                keep_bonus: 0.0,
                later_bonus: 0.0,
            })
            .collect();
        run.push_marks(word, raw, &nearby);
        if let Some(c) = run.change(false, Reach::Run, ToneStyle::New) {
            assert!(run.apply(&c));
        }
    }

    // On the fixture, gõ for gỗ between "tôi" and "phím" wins by 21.63 before its cost.
    #[test]
    fn a_known_word_is_fixed_in_its_marks_once_the_next_word_ends() {
        let t = table();
        for (again, shown) in [(true, "Gõ"), (false, "Gỗ")] {
            let run = Run::new(Typing::new(&t), 0.99).fixing(Some(FIX_MARGIN));
            let mut run = run.fixing_again(again);
            type_words(&mut run, &["tôi"], Reach::Run);
            type_marks(&mut run, "Gỗ", None, &[("gõ", 1.0)]);
            assert_eq!(run.shown()[1], "Gỗ", "not at its end");
            type_words(&mut run, &["phím"], Reach::Run);
            assert_eq!(run.shown(), strings(&["tôi", shown, "phím"]));
            assert_eq!(run.last_fix(), again.then_some(1));
        }
    }

    #[test]
    fn a_marks_fix_must_win_by_the_marks_margin() {
        let t = table();
        let fixing = |t| {
            let run = Run::new(Typing::new(t), 0.99).fixing(Some(FIX_MARGIN));
            run.fixing_again(true)
        };
        for (cost, shown) in [(5.0, "gõ"), (6.0, "gỗ")] {
            let mut run = fixing(&t);
            type_words(&mut run, &["tôi"], Reach::Run);
            type_marks(&mut run, "gỗ", None, &[("gõ", cost)]);
            type_words(&mut run, &["phím"], Reach::Run);
            assert_eq!(run.shown()[1], shown, "cost {cost}");
        }
        // bàn wins by 7.66 here: enough for a word nothing knows, not for one the table has.
        let mut run = fixing(&t);
        type_words(&mut run, &["cái"], Reach::Run);
        type_marks(&mut run, "bạn", None, &[("bàn", 1.0)]);
        type_words(&mut run, &["này"], Reach::Run);
        assert_eq!(run.shown(), strings(&["cái", "bạn", "này"]));
    }

    #[test]
    fn a_word_read_two_ways_is_fixed_in_its_marks_too() {
        let t = table();
        let run = Run::new(Typing::new(&t), 0.99).fixing(Some(FIX_MARGIN));
        let mut run = run.fixing_again(true);
        type_words(&mut run, &["tôi"], Reach::Run);
        type_marks(&mut run, "gỗ", Some("gox"), &[("gõ", 1.0)]);
        type_words(&mut run, &["phím", "rất", "nhanh", "và", "êm"], Reach::Run);
        assert_eq!(run.shown()[1], "gõ");
        assert!(run.undo_fix());
        let back = run.change(false, Reach::Run, ToneStyle::New).unwrap();
        assert_eq!((back.first, &back.new), (1, &strings(&["gỗ"])));
    }

    #[test]
    fn a_raw_reading_that_fits_is_not_fixed_in_its_marks() {
        let t = table();
        let run = Run::new(Typing::new(&t), 0.99).fixing(Some(FIX_MARGIN));
        let mut run = run.fixing_again(true);
        type_words(&mut run, &["tôi"], Reach::Run);
        type_marks(&mut run, "gỗ", Some("gõ"), &[("gõ", 1.0)]);
        type_words(&mut run, &["phím"], Reach::Run);
        assert_eq!(run.shown()[1], "gõ");
        assert!(!run.undo_fix(), "read so, not fixed");
    }

    #[test]
    fn no_marks_fix_without_fixing_on() {
        let t = table();
        let mut run = Run::new(Typing::new(&t), 0.99).fixing_again(true);
        type_words(&mut run, &["tôi"], Reach::Run);
        type_marks(&mut run, "gỗ", None, &[("gõ", 1.0)]);
        type_words(&mut run, &["phím"], Reach::Run);
        assert_eq!(run.shown(), strings(&["tôi", "gỗ", "phím"]));
    }

    /// Pushes a word read with a slip, with the words near its keys, and applies the change.
    fn type_slip(run: &mut Run, word: &str, nearby: &[(&str, f64)], margin: f64) -> Option<Fix> {
        let nearby: Vec<Nearby> = (nearby.iter())
            .map(|&(word, cost)| Nearby {
                word,
                cost,
                keep_bonus: 0.0,
                later_bonus: 0.0,
            })
            .collect();
        let fix = run.push_slip(word, None, &nearby, margin);
        if let Some(c) = run.change(false, Reach::LastWord, ToneStyle::New) {
            assert!(run.apply(&c));
        }
        fix
    }

    fn offering(t: &Table, margin: f64) -> Run<'_> {
        Run::new(Typing::new(t), 0.99)
            .fixing(Some(FIX_MARGIN))
            .offering(Some(margin))
    }

    // On the fixture, gỗ for gõ after "bàn" loses by 2.51; with "lim" after it, it wins by 6.23.
    // After "bạn thích", with "phím" after it, it loses by 16.67.
    #[test]
    fn the_word_after_a_slip_left_as_typed_offers_its_fix() {
        let t = table();
        let mut run = offering(&t, 6.0);
        type_words(&mut run, &["bàn"], Reach::LastWord);
        type_slip(&mut run, "gõ", &[("gỗ", 1.0)], FIX_MARGIN);
        assert_eq!(
            run.offer(ToneStyle::New),
            None,
            "only the word after offers"
        );
        type_words(&mut run, &["lim"], Reach::LastWord);
        let offer = run.offer(ToneStyle::New).unwrap();
        assert_eq!((offer.at, offer.word.as_str()), (1, "gỗ"));
        assert_eq!(
            run.shown(),
            strings(&["bàn", "gõ", "lim"]),
            "offered, not made"
        );
        assert_eq!(run.change(false, Reach::Run, ToneStyle::New), None);
        let mut run = offering(&t, 6.0);
        type_words(&mut run, &["bạn", "thích"], Reach::LastWord);
        type_slip(&mut run, "gõ", &[("gỗ", 1.0)], FIX_MARGIN);
        type_words(&mut run, &["phím"], Reach::LastWord);
        assert_eq!(run.offer(ToneStyle::New), None);
    }

    #[test]
    fn an_offer_must_win_by_its_margin() {
        let t = table();
        let mut run = offering(&t, 6.3);
        type_words(&mut run, &["bàn"], Reach::LastWord);
        type_slip(&mut run, "gõ", &[("gỗ", 1.0)], FIX_MARGIN);
        type_words(&mut run, &["lim"], Reach::LastWord);
        assert_eq!(run.offer(ToneStyle::New), None);
    }

    #[test]
    fn no_offer_without_offering_or_fixing_on_or_for_a_capital() {
        let t = table();
        let type_bàn_gõ_lim = |mut run: Run, gõ: &str| {
            type_words(&mut run, &["bàn"], Reach::LastWord);
            type_slip(&mut run, gõ, &[("gỗ", 1.0)], FIX_MARGIN);
            type_words(&mut run, &["lim"], Reach::LastWord);
            run.offer(ToneStyle::New)
        };
        let plain = Run::new(Typing::new(&t), 0.99).fixing(Some(FIX_MARGIN));
        assert_eq!(type_bàn_gõ_lim(plain, "gõ"), None);
        let off = Run::new(Typing::new(&t), 0.99).offering(Some(4.0));
        assert_eq!(type_bàn_gõ_lim(off, "gõ"), None);
        assert_eq!(
            type_bàn_gõ_lim(offering(&t, 4.0), "Gõ"),
            None,
            "may be a name"
        );
    }

    #[test]
    fn an_offer_lasts_until_the_next_syllable() {
        let t = table();
        let mut run = offering(&t, 4.0);
        type_words(&mut run, &["bàn"], Reach::LastWord);
        type_slip(&mut run, "gõ", &[("gỗ", 1.0)], FIX_MARGIN);
        type_words(&mut run, &["lim"], Reach::LastWord);
        assert!(run.offer(ToneStyle::New).is_some());
        let mut popped = run.clone();
        type_words(&mut run, &["đẹp"], Reach::LastWord);
        assert_eq!(run.offer(ToneStyle::New), None);
        popped.pop();
        assert_eq!(popped.offer(ToneStyle::New), None);
        assert_eq!(popped.take_offer(ToneStyle::New), None);
        assert_eq!(popped.shown(), strings(&["bàn", "gõ"]));
    }

    #[test]
    fn a_taken_offer_is_shown_already_and_no_fix_to_undo() {
        let t = table();
        let mut run = offering(&t, 4.0);
        type_words(&mut run, &["bàn"], Reach::LastWord);
        type_slip(&mut run, "gõ", &[("gỗ", 1.0)], FIX_MARGIN);
        type_words(&mut run, &["lim"], Reach::LastWord);
        assert_eq!(
            run.take_offer(ToneStyle::New).map(|o| o.word),
            Some("gỗ".to_string())
        );
        assert_eq!(run.shown(), strings(&["bàn", "gỗ", "lim"]));
        assert_eq!(run.change(true, Reach::Run, ToneStyle::New), None);
        assert_eq!(run.last_fix(), None);
        assert_eq!(run.take_offer(ToneStyle::New), None, "taken once");
        type_words(&mut run, &["đẹp"], Reach::LastWord);
        assert_eq!(run.shown()[1], "gỗ", "later words go on from it");
    }

    // On the fixture, bàn for bạn after "cái" wins by 12.26 at a cost of 1; gỗ for gõ after
    // "bạn thích" loses by 2.69.
    #[test]
    fn a_slip_into_a_known_word_is_fixed_by_the_words_before() {
        let t = table();
        let fixing = |t| Run::new(Typing::new(t), 0.99).fixing(Some(FIX_MARGIN));
        let mut run = fixing(&t);
        type_words(&mut run, &["cái"], Reach::LastWord);
        let fix = type_slip(&mut run, "bạn", &[("bàn", 1.0)], 12.0).unwrap();
        assert_eq!(fix.word, "bàn");
        assert_eq!(run.shown(), strings(&["cái", "bàn"]));
        assert_eq!(run.last_fix(), Some(1));
        let mut run = fixing(&t);
        type_words(&mut run, &["bạn", "thích"], Reach::LastWord);
        let fix = type_slip(&mut run, "gõ", &[("gỗ", 1.0)], 0.0).unwrap();
        assert!(fix.margin < 0.0, "a close call is still reported");
        assert_eq!(run.shown()[2], "gõ", "the words before favour it");
        assert_eq!(run.last_fix(), None);
    }

    #[test]
    fn a_slip_fix_must_win_by_the_margin_given() {
        let t = table();
        let mut run = Run::new(Typing::new(&t), 0.99).fixing(Some(FIX_MARGIN));
        type_words(&mut run, &["cái"], Reach::LastWord);
        let fix = type_slip(&mut run, "bạn", &[("bàn", 1.0)], 13.0).unwrap();
        assert_eq!(fix.word, "bàn");
        assert_eq!(run.shown(), strings(&["cái", "bạn"]));
    }

    #[test]
    fn a_slip_fix_keeps_the_case_and_leaves_capitals_alone() {
        let t = table();
        let mut run = Run::new(Typing::new(&t), 0.99).fixing(Some(FIX_MARGIN));
        type_words(&mut run, &["cái"], Reach::LastWord);
        assert_eq!(type_slip(&mut run, "Bạn", &[("bàn", 1.0)], 4.0), None);
        assert_eq!(run.shown(), strings(&["cái", "Bạn"]), "may be a name");
    }

    #[test]
    fn a_misspelled_word_with_a_capital_first_is_fixed_in_its_case() {
        let t = table();
        let misspelled = |word: &str| {
            let mut run = Run::new(Typing::new(&t), 0.99).fixing(Some(FIX_MARGIN));
            type_words(&mut run, &["cái"], Reach::LastWord);
            let nearby = [Nearby {
                word: "bàn",
                cost: 1.0,
                keep_bonus: 0.0,
                later_bonus: 0.0,
            }];
            run.push_misspelled(word, None, &nearby, 4.0);
            if let Some(c) = run.change(false, Reach::LastWord, ToneStyle::New) {
                assert!(run.apply(&c));
            }
            run.shown()[1].clone()
        };
        // Keys that spell no word mark no name: a keyboard capitalized the first.
        assert_eq!(misspelled("Bạn"), "Bàn");
        assert_eq!(misspelled("bạn"), "bàn");
        // Capitals throughout or inside the word are still left as typed.
        assert_eq!(misspelled("BẠN"), "BẠN");
        assert_eq!(misspelled("bẠn"), "bẠn");
    }

    #[test]
    fn no_slip_fix_without_fixing_on_or_near_words() {
        let t = table();
        let mut run = Run::new(Typing::new(&t), 0.99);
        type_words(&mut run, &["cái"], Reach::LastWord);
        assert_eq!(type_slip(&mut run, "bạn", &[("bàn", 1.0)], 4.0), None);
        assert_eq!(run.shown(), strings(&["cái", "bạn"]));
        let mut run = Run::new(Typing::new(&t), 0.99).fixing(Some(FIX_MARGIN));
        type_words(&mut run, &["cái"], Reach::LastWord);
        assert_eq!(type_slip(&mut run, "bạn", &[], 4.0), None);
        assert_eq!(run.shown(), strings(&["cái", "bạn"]));
    }

    #[test]
    fn a_slip_fix_is_undone_like_any_other() {
        let t = table();
        let mut run = Run::new(Typing::new(&t), 0.99).fixing(Some(FIX_MARGIN));
        type_words(&mut run, &["cái"], Reach::LastWord);
        type_slip(&mut run, "bạn", &[("bàn", 1.0)], 4.0);
        assert!(run.undo_fix());
        let back = run.change(false, Reach::LastWord, ToneStyle::New).unwrap();
        assert_eq!((back.first, &back.new), (1, &strings(&["bạn"])));
    }

    #[test]
    fn keeping_a_known_word_is_scored_as_that_word() {
        // gỗ fits "bàn … lim": kept as itself it beats gõ by 10.23, as an unknown word by 2.51.
        let t = table();
        let mut run = Run::new(Typing::new(&t), 0.99);
        type_words(&mut run, &["bàn", "gỗ", "lim"], Reach::Run);
        let near = [Nearby {
            word: "gõ",
            cost: 1.0,
            keep_bonus: 0.0,
            later_bonus: 0.0,
        }];
        let fix = run.typing.fix_marks(1, false, &near).unwrap();
        assert!(fix.margin < -5.0, "{}", fix.margin);
    }
}
