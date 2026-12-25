// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
// SPDX-FileCopyrightText: 2026 Phil Trinh
//
// SPDX-License-Identifier: LGPL-2.1-or-later AND MIT

//! Swipe decoding: which unmarked syllables a finger's path over the letter keys may mean.
//!
//! The geometry follows the swipe decoder of VietTelex (`SwipeDecoder.kt`, ptrinh/VietTelex at
//! 8bb1b50d, MIT licence, Copyright (c) Phil Trinh), rewritten here: a path is compared with each
//! syllable's key path by shape and by place, then the best few are compared again by how the
//! keys line up with the path, its corners and where the finger slowed. Its constants are
//! VietTelex's but two, tuned on real strokes ([`CONTEXT`], `prior`). No Android here: positions
//! come in pixels, times in ms.
//!
//! VietTelex's licence, for the parts adapted from it:
//!
//! MIT License
//!
//! Copyright (c) 2026 Phil Trinh
//!
//! Permission is hereby granted, free of charge, to any person obtaining a copy of this software
//! and associated documentation files (the "Software"), to deal in the Software without
//! restriction, including without limitation the rights to use, copy, modify, merge, publish,
//! distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the
//! Software is furnished to do so, subject to the following conditions:
//!
//! The above copyright notice and this permission notice shall be included in all copies or
//! substantial portions of the Software.
//!
//! THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING
//! BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
//! NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM,
//! DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
//! OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

use std::collections::{HashMap, HashSet};

/// The tuning constants; [`Params::default`] holds the values in use.
#[derive(Clone, Debug)]
pub struct Params {
    /// Points a path and a key path are resampled to for the first comparison.
    pub points: usize,
    pub sigma_shape: f32,
    pub sigma_place: f32,
    /// Weight of a form's table frequency (0..=1) in the first comparison.
    pub prior: f32,
    /// Distance from a key centre, in key widths, that costs nothing.
    pub tunnel: f32,
    /// Extra weight of the points near the two ends, and how far in from each end it reaches.
    pub end_weight: f32,
    pub end_span: f32,
    /// A form's first and last key must lie within this many key widths of the path's ends.
    pub filter_radius: f32,
    /// Weight of the squared log ratio of path length to key path length.
    pub length_weight: f32,
    /// How many forms the second comparison weighs again.
    pub pool: usize,
    pub rescore_points: usize,
    pub align_weight: f32,
    pub corner_weight: f32,
    pub corner_degrees: f32,
    pub rescore_tunnel: f32,
    /// A careless path (best place cost above this) widens the place sigma, up to `adapt_max`.
    pub adapt_threshold: f32,
    pub adapt_max: f32,
    /// Penalty for a middle key the finger passed quickly, past `speed_ref` times the mean pace.
    pub speed_weight: f32,
    pub speed_ref: f32,
    /// Each point where the finger slowed below `dwell_ratio` of its mean pace must be near a key.
    pub dwell_weight: f32,
    pub dwell_ratio: f32,
    /// Going on past the last key before lifting is forgiven up to this many key widths, when the
    /// tail is slow (pace at most `tail_slow`, none from `tail_fast`).
    pub overshoot: f32,
    pub tail_slow: f32,
    pub tail_fast: f32,
}

impl Default for Params {
    fn default() -> Params {
        Params {
            points: 24,
            sigma_shape: 0.2,
            sigma_place: 0.2,
            // Frequency comes from the word ranking instead; tuned on the maintainer's strokes.
            prior: 0.0,
            tunnel: 0.25,
            end_weight: 8.0,
            end_span: 0.15,
            filter_radius: 1.6,
            length_weight: 2.0,
            pool: 16,
            rescore_points: 48,
            align_weight: 1.0,
            corner_weight: 3.0,
            corner_degrees: 55.0,
            rescore_tunnel: 0.25,
            adapt_threshold: 0.13,
            adapt_max: 1.5,
            speed_weight: 0.3,
            speed_ref: 1.3,
            dwell_weight: 3.0,
            dwell_ratio: 0.35,
            overshoot: 1.0,
            tail_slow: 0.5,
            tail_fast: 0.8,
        }
    }
}

/// The centres of the letter keys `a` to `z` and the key width, in the path's pixels.
#[derive(Clone, Debug)]
pub struct Keys {
    x: [f32; 26],
    y: [f32; 26],
    width: f32,
}

// By bits: an unplaced letter is NaN, which a float comparison never finds equal to itself.
impl PartialEq for Keys {
    fn eq(&self, other: &Keys) -> bool {
        let bits = |v: &[f32; 26]| v.map(f32::to_bits);
        bits(&self.x) == bits(&other.x)
            && bits(&self.y) == bits(&other.y)
            && self.width.to_bits() == other.width.to_bits()
    }
}

impl Keys {
    /// No key placed yet; a form with a letter left unplaced is never offered.
    pub fn new(width: f32) -> Keys {
        Keys {
            x: [f32::NAN; 26],
            y: [f32::NAN; 26],
            width,
        }
    }

    pub fn place(&mut self, letter: char, x: f32, y: f32) {
        if let Some(k) = key_of(letter) {
            self.x[k] = x;
            self.y[k] = y;
        }
    }

    fn has(&self, k: usize) -> bool {
        self.x[k].is_finite() && self.y[k].is_finite()
    }
}

fn key_of(letter: char) -> Option<usize> {
    letter
        .is_ascii_lowercase()
        .then(|| (letter as u8 - b'a') as usize)
}

/// The letters a swipe passes for `word`: lower case, marks and tone taken off, `đ` as `d`. None
/// for a word with anything else in it.
pub fn fold(word: &str) -> Option<String> {
    const GROUPS: [(&str, char); 7] = [
        ("àáảãạăằắẳẵặâầấẩẫậ", 'a'),
        ("èéẻẽẹêềếểễệ", 'e'),
        ("ìíỉĩị", 'i'),
        ("òóỏõọôồốổỗộơờớởỡợ", 'o'),
        ("ùúủũụưừứửữự", 'u'),
        ("ỳýỷỹỵ", 'y'),
        ("đ", 'd'),
    ];
    let mut out = String::with_capacity(word.len());
    for c in word.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_lowercase() {
            out.push(c);
        } else if let Some(&(_, base)) = GROUPS.iter().find(|(g, _)| g.contains(c)) {
            out.push(base);
        } else {
            return None;
        }
    }
    (!out.is_empty()).then_some(out)
}

/// The vocabulary: unmarked forms, each with the marked words that fold to it.
pub struct Lexicon {
    forms: Vec<String>,
    /// Key path of each form, repeated letters once (`xoong` passes o once).
    keys: Vec<Vec<u8>>,
    /// Each form's table frequency, 0..=1 on a log scale.
    prior: Vec<f32>,
    words: Vec<Vec<String>>,
}

impl Lexicon {
    /// From marked words and how often each occurs; a word that does not fold is left out.
    pub fn new<'a>(words: impl IntoIterator<Item = (&'a str, f64)>) -> Lexicon {
        let mut by_form: std::collections::BTreeMap<String, (f64, Vec<String>)> =
            std::collections::BTreeMap::new();
        for (word, count) in words {
            let Some(form) = fold(word) else { continue };
            let entry = by_form.entry(form).or_default();
            if !entry.1.iter().any(|w| w == word) {
                entry.0 += count.max(0.0);
                entry.1.push(word.to_string());
            }
        }
        let top = by_form.values().map(|e| e.0).fold(0.0, f64::max);
        let scale = (top + 1.0).ln().max(1.0);
        let mut lexicon = Lexicon {
            forms: Vec::with_capacity(by_form.len()),
            keys: Vec::with_capacity(by_form.len()),
            prior: Vec::with_capacity(by_form.len()),
            words: Vec::with_capacity(by_form.len()),
        };
        for (form, (count, words)) in by_form {
            let mut keys: Vec<u8> = form.bytes().map(|b| b - b'a').collect();
            keys.dedup();
            lexicon.keys.push(keys);
            lexicon.prior.push(((count + 1.0).ln() / scale) as f32);
            lexicon.forms.push(form);
            lexicon.words.push(words);
        }
        lexicon
    }

    pub fn len(&self) -> usize {
        self.forms.len()
    }

    pub fn is_empty(&self) -> bool {
        self.forms.is_empty()
    }

    pub fn form(&self, i: usize) -> &str {
        &self.forms[i]
    }

    /// The marked words of form `i`.
    pub fn words(&self, i: usize) -> &[String] {
        &self.words[i]
    }
}

/// Weight of the log of the word ranking (`Typing::rank_words`) against the geometry score.
pub const CONTEXT: f64 = 0.35;

/// Stands in for a ranking of 0, a word the table has never seen after these words.
const FLOOR: f64 = 1e-9;

/// The marked words of `found`, each with its form's geometry score, to be ranked.
pub fn words<'a>(lexicon: &'a Lexicon, found: &[Candidate]) -> Vec<(&'a str, f32)> {
    (found.iter())
        .flat_map(|c| {
            lexicon
                .words(c.form)
                .iter()
                .map(move |w| (w.as_str(), c.score))
        })
        .collect()
}

/// The indices of `words` best first, by geometry and by `ranks`, their word ranking.
pub fn order(words: &[(&str, f32)], ranks: &[f64]) -> Vec<(usize, f64)> {
    let mut out: Vec<(usize, f64)> = (words.iter().zip(ranks).enumerate())
        .map(|(i, (&(_, geo), &r))| (i, geo as f64 + CONTEXT * (r.max(0.0) + FLOOR).ln()))
        .collect();
    out.sort_by(|a, b| b.1.total_cmp(&a.1));
    out
}

/// How often a word outside the syllables must occur in the word table to be swiped: kept to
/// words people write among Vietnamese (google, zalo, ok), not the whole English list.
pub const EXTRA_MIN_COUNT: f64 = 1000.0;

/// The word ranking a word the user typed by hand gets at least, for each time it was learned
/// up to [TYPED_USES]: about what the table gives google or zalo after a word, so the shape of
/// the swipe decides between it and a syllable. The core ranks such a word 0 until it is learned
/// three times.
pub const TYPED_RANK: f64 = 1e-6;

/// Uses past which a typed word ranks no higher.
const TYPED_USES: u64 = 8;

/// The words the user typed by hand, from `Word::typed_words`, as a change count and the list
/// with how often each was learned; None when unchanged since the count given.
pub type Typed = Option<(u64, Vec<(String, u64)>)>;

/// A keyboard's swipe decoding: the syllables it knows, words the table knows well and words the
/// user typed, and from the first swipe the word table can weigh, the decoder over them.
pub struct Swiper {
    syllables: Vec<String>,
    extra: Vec<String>,
    typed: HashMap<String, u64>,
    typed_seen: Option<u64>,
    decoder: Option<Decoder>,
}

/// Whether `w` may be swiped as a word outside the syllables: plain a to z, two letters or more.
fn plain(w: &str) -> bool {
    w.len() >= 2 && w.bytes().all(|c| c.is_ascii_lowercase())
}

/// `w` with the tone where typing puts it, `hoà` for `hòa`: the list keeps one spelling of each
/// syllable, and a swiped word should look like a typed one.
fn as_typed(w: &str) -> String {
    let mut c: Vec<char> = w.chars().collect();
    let n = c.len();
    if n < 2 {
        return w.to_string();
    }
    let (from, first, marked) = match c[n - 1] {
        'a' => ("òóỏõọ", 'o', "àáảãạ"),
        'e' => ("òóỏõọ", 'o', "èéẻẽẹ"),
        'y' => ("ùúủũụ", 'u', "ỳýỷỹỵ"),
        _ => return w.to_string(),
    };
    if let Some(tone) = from.chars().position(|m| m == c[n - 2]) {
        c[n - 2] = first;
        c[n - 1] = marked.chars().nth(tone).expect("five tones");
    }
    c.into_iter().collect()
}

fn words_of(text: &str) -> Vec<String> {
    (text.lines())
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_lowercase)
        .collect()
}

/// The syllables of `text`, one a line, as a swipe writes them.
pub fn syllables_of(text: &str) -> Vec<String> {
    let mut all: Vec<String> = words_of(text).iter().map(|w| as_typed(w)).collect();
    all.sort();
    all.dedup();
    all
}

impl Swiper {
    /// From `text`, one syllable a line, and `extra`, words one a line that may be swiped too
    /// when plain a to z, two letters or more, and seen [EXTRA_MIN_COUNT] times in the table.
    /// Blank lines and lines starting with `#` are skipped.
    pub fn new(text: &str, extra: &str) -> Swiper {
        let syllables = syllables_of(text);
        let known: HashSet<&str> = syllables.iter().map(String::as_str).collect();
        let mut extra: Vec<String> = (words_of(extra).into_iter())
            .filter(|w| plain(w) && !known.contains(w.as_str()))
            .collect();
        extra.sort();
        extra.dedup();
        Swiper {
            syllables,
            extra,
            typed: HashMap::new(),
            typed_seen: None,
            decoder: None,
        }
    }

    /// The words `path` may mean over `keys`, best first, at most `max`. `counts` gives each
    /// word's table count, asked until the table answers; `rank` weighs words after the words
    /// before (`Word::rank_words`); `typed`, given the change count seen last, the words typed
    /// by hand when they changed.
    pub fn words(
        &mut self,
        keys: Keys,
        path: &[[f32; 3]],
        max: usize,
        counts: impl FnOnce(&[&str]) -> Vec<f64>,
        rank: impl FnOnce(&[&str]) -> Vec<f64>,
        typed: impl FnOnce(Option<u64>) -> Typed,
    ) -> Vec<String> {
        if let Some((seen, list)) = typed(self.typed_seen) {
            self.typed_seen = Some(seen);
            let now: HashMap<String, u64> = (list.into_iter())
                .map(|(w, n)| (w.to_lowercase(), n))
                .filter(|(w, _)| plain(w))
                .collect();
            // Counts alone change ranks; new or forgotten words change what the decoder holds.
            let same =
                now.len() == self.typed.len() && now.keys().all(|w| self.typed.contains_key(w));
            self.typed = now;
            if !same {
                self.decoder = None;
            }
        }
        if self.decoder.is_none() {
            let mut all: Vec<&str> = (self.syllables.iter().chain(&self.extra))
                .map(String::as_str)
                .collect();
            let listed: HashSet<&str> = all.iter().copied().collect();
            let mut typed: Vec<&str> = (self.typed.keys())
                .map(String::as_str)
                .filter(|w| !listed.contains(w))
                .collect();
            typed.sort_unstable();
            let n = self.syllables.len();
            let extra_end = all.len();
            all.extend(typed);
            let all_counts = counts(&all);
            let (refs, found): (Vec<&str>, Vec<f64>) = (all.iter().zip(&all_counts).enumerate())
                // A word the user typed passes however rare, listed among the extra words or not.
                .filter(|&(i, (w, c))| {
                    i < n || i >= extra_end || *c >= EXTRA_MIN_COUNT || self.typed.contains_key(*w)
                })
                .map(|(_, (w, c))| (*w, *c))
                .unzip();
            let lexicon = Lexicon::new(refs.iter().copied().zip(found.iter().copied()));
            let decoder = Decoder::new(lexicon, keys.clone(), Params::default());
            // Before the table opens every count is 0: decode now, build again next time.
            if !found.iter().any(|&c| c > 0.0) {
                return Self::best(&decoder, path, max, rank, &self.typed);
            }
            self.decoder = Some(decoder);
        }
        let decoder = self.decoder.as_mut().unwrap();
        decoder.set_keys(keys);
        Self::best(decoder, path, max, rank, &self.typed)
    }

    fn best(
        decoder: &Decoder,
        path: &[[f32; 3]],
        max: usize,
        rank: impl FnOnce(&[&str]) -> Vec<f64>,
        typed: &HashMap<String, u64>,
    ) -> Vec<String> {
        let found = decoder.decode(path);
        let words = words(decoder.lexicon(), &found);
        let names: Vec<&str> = words.iter().map(|w| w.0).collect();
        let mut ranks = rank(&names);
        for (r, w) in ranks.iter_mut().zip(&names) {
            if let Some(&n) = typed.get(*w) {
                *r = r.max(TYPED_RANK * n.min(TYPED_USES) as f64);
            }
        }
        (order(&words, &ranks).into_iter())
            .take(max)
            .map(|(i, _)| words[i].0.to_string())
            .collect()
    }
}

/// A form a path may mean, with its geometry score (higher is better; only scores of one decode
/// compare).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Candidate {
    pub form: usize,
    pub score: f32,
}

struct Template {
    /// `points` resampled points, x then y.
    points: Vec<(f32, f32)>,
    centre: (f32, f32),
    scale: f32,
    length: f32,
    /// Unit direction of the last stroke (second last key to last), or zero.
    end: (f32, f32),
}

/// Decodes paths over one keyboard layout.
pub struct Decoder {
    params: Params,
    keys: Keys,
    lexicon: Lexicon,
    templates: Vec<Option<Template>>,
    alpha: Vec<f32>,
    alpha_sum: f32,
    depth: Vec<f32>,
}

impl Decoder {
    pub fn new(lexicon: Lexicon, keys: Keys, params: Params) -> Decoder {
        let n = params.points.max(2);
        let span = n as f32 * params.end_span;
        let alpha: Vec<f32> = (0..n)
            .map(|i| {
                let edge = i.min(n - 1 - i) as f32 / span;
                1.0 + params.end_weight * (1.0 - edge).max(0.0)
            })
            .collect();
        let depth = (0..n)
            .map(|i| (1.0 - (n - 1 - i) as f32 / span).max(0.0))
            .collect();
        let mut decoder = Decoder {
            alpha_sum: alpha.iter().sum(),
            alpha,
            depth,
            templates: Vec::new(),
            params: Params {
                points: n,
                ..params
            },
            keys,
            lexicon,
        };
        decoder.build();
        decoder
    }

    pub fn lexicon(&self) -> &Lexicon {
        &self.lexicon
    }

    pub fn keys(&self) -> &Keys {
        &self.keys
    }

    /// Places the keys anew, for a layout that moved.
    pub fn set_keys(&mut self, keys: Keys) {
        if keys != self.keys {
            self.keys = keys;
            self.build();
        }
    }

    fn build(&mut self) {
        let n = self.params.points;
        let w = self.keys.width;
        self.templates = (self.lexicon.keys.iter())
            .map(|keys| {
                if !keys.iter().all(|&k| self.keys.has(k as usize)) {
                    return None;
                }
                let at: Vec<(f32, f32)> = (keys.iter())
                    .map(|&k| (self.keys.x[k as usize], self.keys.y[k as usize]))
                    .collect();
                let points = resample(&at, n);
                let (centre, scale) = shape_frame(&points, w);
                Some(Template {
                    centre,
                    scale,
                    length: path_length(&at) / w,
                    end: end_direction(&at),
                    points,
                })
            })
            .collect();
    }

    /// The forms `path` may mean, best first, at most [`Params::pool`]. Each point is x, y in
    /// pixels and the time in ms since the finger landed: an `f32` holds no ms of a device clock.
    pub fn decode(&self, path: &[[f32; 3]]) -> Vec<Candidate> {
        let p = &self.params;
        let w = self.keys.width;
        if path.is_empty() || w <= 0.0 {
            return Vec::new();
        }
        let xy: Vec<(f32, f32)> = path.iter().map(|q| (q[0], q[1])).collect();
        let ts: Vec<f32> = path.iter().map(|q| q[2]).collect();
        let n = p.points;
        let u = resample(&xy, n);
        let length = path_length(&xy) / w;
        let (centre, scale) = shape_frame(&u, w);
        let s: Vec<(f32, f32)> = (u.iter())
            .map(|&(x, y)| ((x - centre.0) * scale, (y - centre.1) * scale))
            .collect();
        let tunnel = p.tunnel * w;
        let inv_shape = 1.0 / (2.0 * p.sigma_shape * p.sigma_shape);
        let inv_place = 1.0 / (2.0 * p.sigma_place * p.sigma_place);
        let over = p.overshoot * w * tail_gate(&xy, &ts, p);
        let first_over = if over > 0.0 {
            self.depth.iter().position(|&d| d > 0.0).unwrap_or(n)
        } else {
            n
        };

        // (score, form, place cost)
        let mut found: Vec<(f32, usize, f32)> = Vec::new();
        for pass in 0..2 {
            let r = p.filter_radius * w * if pass == 0 { 1.0 } else { 2.0 };
            let r2 = r * r;
            found.clear();
            for (f, t) in self.templates.iter().enumerate() {
                let Some(t) = t else { continue };
                if dist2(u[0], t.points[0]) > r2 || dist2(u[n - 1], t.points[n - 1]) > r2 {
                    continue;
                }
                let mut shape = 0.0;
                let mut place = 0.0;
                for i in 0..n {
                    let (tx, ty) = t.points[i];
                    let ex = s[i].0 - (tx - t.centre.0) * t.scale;
                    let ey = s[i].1 - (ty - t.centre.1) * t.scale;
                    shape += (ex * ex + ey * ey).sqrt();
                    let (mut lx, mut ly) = (u[i].0 - tx, u[i].1 - ty);
                    if i >= first_over {
                        // Past the last key along the last stroke: forgiven up to `over`.
                        let along = lx * t.end.0 + ly * t.end.1;
                        if along > 0.0 {
                            let cut = along.min(over * self.depth[i]);
                            lx -= cut * t.end.0;
                            ly -= cut * t.end.1;
                        }
                    }
                    let d = (lx * lx + ly * ly).sqrt() - tunnel;
                    if d > 0.0 {
                        place += self.alpha[i] * d;
                    }
                }
                shape /= n as f32;
                place = place / self.alpha_sum / w;
                let score = -shape * shape * inv_shape - place * place * inv_place
                    + p.prior * self.lexicon.prior[f]
                    - p.length_weight * length_penalty(length, t.length);
                found.push((score, f, place));
            }
            if !found.is_empty() {
                break;
            }
        }
        found.sort_by(|a, b| b.0.total_cmp(&a.0));
        found.truncate(p.pool.max(1));
        if p.pool > 0 {
            self.rescore(&xy, &ts, &mut found, inv_place);
        }
        (found.into_iter())
            .map(|(score, form, _)| Candidate { form, score })
            .collect()
    }

    /// The second comparison: a wider place sigma for a careless path, then how the keys line up
    /// with the path, its corners and its slow points.
    fn rescore(
        &self,
        xy: &[(f32, f32)],
        ts: &[f32],
        found: &mut [(f32, usize, f32)],
        inv_place: f32,
    ) {
        let p = &self.params;
        let w = self.keys.width;
        if p.adapt_threshold > 0.0 && p.adapt_max > 1.0 {
            let best = found.iter().map(|e| e.2).fold(f32::MAX, f32::min);
            let k = (best / p.adapt_threshold).min(p.adapt_max);
            if k > 1.0 {
                let gain = inv_place * (1.0 - 1.0 / (k * k));
                for e in found.iter_mut() {
                    e.0 += e.2 * e.2 * gain;
                }
            }
        }
        let m = p.rescore_points.max(2);
        let path = resample(xy, m);
        let corners = corners(&path, w, p);
        let pace = Pace::new(xy, ts, m, p);
        let tunnel = p.rescore_tunnel * w;
        let mut dp = vec![0.0f32; m];
        let mut next = vec![0.0f32; m];
        for e in found.iter_mut() {
            let keys: Vec<(f32, f32)> = (self.lexicon.keys[e.1].iter())
                .map(|&k| (self.keys.x[k as usize], self.keys.y[k as usize]))
                .collect();
            let km = keys.len();
            let mut cost = 0.0;
            // Keys matched to the path in order: least mean squared distance, by dynamic
            // programming; each middle key is charged the pace where the path comes nearest it.
            let mut speed = 0.0;
            for (j, &(kx, ky)) in keys.iter().enumerate() {
                let mut run = f32::MAX;
                let (mut nearest, mut at) = (f32::MAX, 0);
                for i in 0..m {
                    let q = dist2(path[i], (kx, ky));
                    if q < nearest {
                        nearest = q;
                        at = i;
                    }
                    let d = ((q.sqrt() - tunnel) / w).max(0.0);
                    let prev = if j > 0 {
                        run = run.min(dp[i]);
                        run
                    } else {
                        0.0
                    };
                    next[i] = d * d + prev;
                }
                if j > 0 && j + 1 < km {
                    speed += pace.penalty(at);
                }
                std::mem::swap(&mut dp, &mut next);
            }
            let align = dp.iter().copied().fold(f32::MAX, f32::min) / km as f32;
            cost += p.align_weight * align + speed;
            let near = |i: usize| nearest_key_cost(path[i], &keys, tunnel, w);
            cost += p.corner_weight * corners.iter().map(|&i| near(i)).sum::<f32>();
            cost += p.dwell_weight * pace.dwells.iter().map(|&i| near(i)).sum::<f32>();
            e.0 -= cost;
        }
        found.sort_by(|a, b| b.0.total_cmp(&a.0));
    }
}

/// The finger's pace along a path resampled to `m` points, relative to its mean.
struct Pace {
    penalties: Vec<f32>,
    dwells: Vec<usize>,
}

impl Pace {
    fn new(xy: &[(f32, f32)], ts: &[f32], m: usize, p: &Params) -> Pace {
        let none = Pace {
            penalties: Vec::new(),
            dwells: Vec::new(),
        };
        if xy.len() < 2 {
            return none;
        }
        let t = resample_time(xy, ts, m);
        let total = t[m - 1] - t[0];
        if total <= 1.0 {
            return none;
        }
        let unit = total / (m - 1) as f32;
        let speed: Vec<f32> = (0..m)
            .map(|i| {
                let (lo, hi) = (i.saturating_sub(1), (i + 1).min(m - 1));
                let dt = t[hi] - t[lo];
                let need = (hi - lo) as f32 * unit;
                if dt * 4.0 <= need { 4.0 } else { need / dt }
            })
            .collect();
        let penalties = if p.speed_weight > 0.0 {
            speed
                .iter()
                .map(|&v| p.speed_weight * (v - p.speed_ref).max(0.0))
                .collect()
        } else {
            Vec::new()
        };
        let mut dwells: Vec<usize> = Vec::new();
        if p.dwell_weight > 0.0 {
            let g = 2;
            for i in g..m.saturating_sub(g) {
                let v = speed[i];
                if v >= p.dwell_ratio || v > speed[i - 1] || v > speed[i + 1] {
                    continue;
                }
                match dwells.last_mut() {
                    Some(last) if i - *last <= g => {
                        if v < speed[*last] {
                            *last = i;
                        }
                    }
                    _ => dwells.push(i),
                }
            }
        }
        Pace { penalties, dwells }
    }

    fn penalty(&self, i: usize) -> f32 {
        self.penalties.get(i).copied().unwrap_or(0.0)
    }
}

/// Sharp turns of a resampled path.
fn corners(path: &[(f32, f32)], w: f32, p: &Params) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    if p.corner_weight <= 0.0 {
        return out;
    }
    let limit = (p.corner_degrees.to_radians()).cos();
    let (g, min_len) = (2, 0.15 * w);
    let turn = |i: usize| {
        let a = (path[i].0 - path[i - g].0, path[i].1 - path[i - g].1);
        let b = (path[i + g].0 - path[i].0, path[i + g].1 - path[i].1);
        let (la, lb) = (
            (a.0 * a.0 + a.1 * a.1).sqrt(),
            (b.0 * b.0 + b.1 * b.1).sqrt(),
        );
        if la < min_len || lb < min_len {
            1.0
        } else {
            (a.0 * b.0 + a.1 * b.1) / (la * lb)
        }
    };
    for i in g..path.len().saturating_sub(g) {
        let c = turn(i);
        if c >= limit {
            continue;
        }
        match out.last_mut() {
            Some(last) if i - *last <= g => {
                if c < turn(*last) {
                    *last = i;
                }
            }
            _ => out.push(i),
        }
    }
    out
}

/// 0..=1: how slow the last stretch of the path is, as a gate for forgiving overshoot.
fn tail_gate(xy: &[(f32, f32)], ts: &[f32], p: &Params) -> f32 {
    if p.overshoot <= 0.0 || xy.len() < 2 {
        return 0.0;
    }
    let total = path_length(xy);
    let duration = ts[ts.len() - 1] - ts[0];
    if total <= 1e-4 || duration <= 1.0 {
        return 0.0;
    }
    let want = total * p.end_span;
    let (mut acc, mut tail) = (0.0, 0.0);
    for j in (0..xy.len() - 1).rev() {
        let seg = dist2(xy[j], xy[j + 1]).sqrt();
        let dt = ts[j + 1] - ts[j];
        if acc + seg >= want {
            tail += dt * if seg > 0.0 { (want - acc) / seg } else { 0.0 };
            break;
        }
        acc += seg;
        tail += dt;
    }
    if tail <= 0.0 {
        return 1.0;
    }
    let r = p.end_span * duration / tail;
    ((p.tail_fast - r) / (p.tail_fast - p.tail_slow)).clamp(0.0, 1.0)
}

fn nearest_key_cost(at: (f32, f32), keys: &[(f32, f32)], tunnel: f32, w: f32) -> f32 {
    let best = (keys.iter())
        .map(|&k| ((dist2(at, k).sqrt() - tunnel) / w).max(0.0))
        .fold(f32::MAX, f32::min);
    best * best
}

fn dist2(a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (a.0 - b.0, a.1 - b.1);
    dx * dx + dy * dy
}

fn path_length(xy: &[(f32, f32)]) -> f32 {
    xy.windows(2).map(|s| dist2(s[0], s[1]).sqrt()).sum()
}

/// About ln²((a + 1) / (b + 1)), saturating for large differences.
fn length_penalty(a: f32, b: f32) -> f32 {
    let r = 2.0 * (a - b) / (a + b + 2.0);
    r * r
}

fn end_direction(at: &[(f32, f32)]) -> (f32, f32) {
    let [.., a, b] = at else { return (0.0, 0.0) };
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let d = (dx * dx + dy * dy).sqrt();
    if d > 0.0 {
        (dx / d, dy / d)
    } else {
        (0.0, 0.0)
    }
}

/// Centre and 1 / the larger side of the bounding box, at least one key.
fn shape_frame(points: &[(f32, f32)], w: f32) -> ((f32, f32), f32) {
    let (mut x0, mut x1, mut y0, mut y1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
    let (mut sx, mut sy) = (0.0, 0.0);
    for &(x, y) in points {
        x0 = x0.min(x);
        x1 = x1.max(x);
        y0 = y0.min(y);
        y1 = y1.max(y);
        sx += x;
        sy += y;
    }
    let n = points.len() as f32;
    ((sx / n, sy / n), 1.0 / (x1 - x0).max(y1 - y0).max(w))
}

/// `n` points evenly spaced along the polyline `xy`.
fn resample(xy: &[(f32, f32)], n: usize) -> Vec<(f32, f32)> {
    walk(xy, n, |j, t| {
        let (a, b) = (xy[j], xy[(j + 1).min(xy.len() - 1)]);
        (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
    })
}

/// The times at the points [`resample`] gives, from the first point's time.
fn resample_time(xy: &[(f32, f32)], ts: &[f32], n: usize) -> Vec<f32> {
    walk(xy, n, |j, t| {
        let (a, b) = (ts[j] - ts[0], ts[(j + 1).min(ts.len() - 1)] - ts[0]);
        a + (b - a) * t
    })
}

/// Calls `at(segment, fraction)` for `n` points evenly spaced along `xy`.
fn walk<T>(xy: &[(f32, f32)], n: usize, at: impl Fn(usize, f32) -> T) -> Vec<T> {
    let total = path_length(xy);
    if xy.len() == 1 || total <= 1e-4 {
        return (0..n).map(|_| at(0, 0.0)).collect();
    }
    let step = total / (n - 1) as f32;
    let seg = |j: usize| dist2(xy[j], xy[j + 1]).sqrt();
    let mut out = Vec::with_capacity(n);
    out.push(at(0, 0.0));
    let (mut j, mut acc, mut len) = (0, 0.0, seg(0));
    for k in 1..n - 1 {
        let target = k as f32 * step;
        while j < xy.len() - 2 && acc + len < target {
            acc += len;
            j += 1;
            len = seg(j);
        }
        let t = if len > 0.0 {
            ((target - acc) / len).clamp(0.0, 1.0)
        } else {
            0.0
        };
        out.push(at(j, t));
    }
    out.push(at(xy.len() - 2, 1.0));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_with_a_letter_unplaced_equal_their_copy() {
        let mut keys = Keys::new(40.0);
        keys.place('a', 20.0, 27.0);
        assert_eq!(keys, keys.clone());
    }

    /// A QWERTY phone layout, keys 100 px wide and 150 px tall.
    fn qwerty() -> Keys {
        let mut keys = Keys::new(100.0);
        for (row, (letters, inset)) in
            [("qwertyuiop", 0.0), ("asdfghjkl", 50.0), ("zxcvbnm", 150.0)]
                .iter()
                .enumerate()
        {
            for (i, c) in letters.chars().enumerate() {
                keys.place(
                    c,
                    inset + 50.0 + 100.0 * i as f32,
                    75.0 + 150.0 * row as f32,
                );
            }
        }
        keys
    }

    /// The straight path through the centres of `letters`, 10 ms a pixel apart.
    fn path_of(keys: &Keys, letters: &str) -> Vec<[f32; 3]> {
        let at: Vec<(f32, f32)> = (letters.bytes())
            .map(|b| (keys.x[(b - b'a') as usize], keys.y[(b - b'a') as usize]))
            .collect();
        let mut out = Vec::new();
        let mut ms = 0.0;
        for s in at.windows(2) {
            for k in 0..10 {
                let t = k as f32 / 10.0;
                out.push([
                    s[0].0 + (s[1].0 - s[0].0) * t,
                    s[0].1 + (s[1].1 - s[0].1) * t,
                    ms,
                ]);
                ms += 10.0;
            }
        }
        let last = at[at.len() - 1];
        out.push([last.0, last.1, ms]);
        out
    }

    fn decoder(words: &[(&str, f64)]) -> Decoder {
        Decoder::new(
            Lexicon::new(words.iter().copied()),
            qwerty(),
            Params::default(),
        )
    }

    #[test]
    fn folds_marks_tone_and_d_away() {
        assert_eq!(fold("Được").as_deref(), Some("duoc"));
        assert_eq!(fold("tối").as_deref(), Some("toi"));
        assert_eq!(fold("ok").as_deref(), Some("ok"));
        assert_eq!(fold("a-b"), None);
        assert_eq!(fold(""), None);
    }

    #[test]
    fn a_form_keeps_every_marked_word_once() {
        let lexicon = Lexicon::new([("tôi", 9.0), ("tối", 3.0), ("tôi", 1.0), ("ta", 2.0)]);
        let i = (0..lexicon.len())
            .find(|&i| lexicon.form(i) == "toi")
            .unwrap();
        assert_eq!(lexicon.words(i), ["tôi", "tối"]);
    }

    #[test]
    fn a_clean_path_means_its_own_form() {
        let d = decoder(&[
            ("tôi", 1.0),
            ("tơ", 1.0),
            ("hôm", 1.0),
            ("nay", 1.0),
            ("này", 1.0),
        ]);
        for word in ["toi", "hom", "nay"] {
            let found = d.decode(&path_of(d.keys(), word));
            assert_eq!(d.lexicon().form(found[0].form), word);
        }
    }

    #[test]
    fn a_path_off_the_keys_offers_nothing_far_away() {
        let d = decoder(&[("tôi", 1.0)]);
        // From z to m: nowhere near t or i.
        let found = d.decode(&path_of(d.keys(), "zm"));
        assert!(found.is_empty());
    }

    #[test]
    fn a_form_with_an_unplaced_key_is_never_offered() {
        let mut keys = qwerty();
        keys.x[(b'q' - b'a') as usize] = f32::NAN;
        let d = Decoder::new(Lexicon::new([("qua", 1.0)]), keys, Params::default());
        assert!(d.decode(&path_of(&qwerty(), "qua")).is_empty());
    }

    #[test]
    fn the_swiper_ranks_the_marked_words_of_the_path() {
        let mut swiper = Swiper::new("# syllables\ntôi\ntối\n\nhôm\n", "");
        let keys = qwerty();
        let path = path_of(&keys, "toi");
        let rank = |w: &[&str]| {
            w.iter()
                .map(|&w| if w == "tối" { 0.9 } else { 0.1 })
                .collect()
        };
        let found = swiper.words(
            keys.clone(),
            &path,
            2,
            |w| vec![1.0; w.len()],
            rank,
            |_| None,
        );
        assert_eq!(found, ["tối", "tôi"]);
    }

    #[test]
    fn the_swiper_builds_again_until_the_table_answers() {
        let mut swiper = Swiper::new("tôi\n", "");
        let keys = qwerty();
        let path = path_of(&keys, "toi");
        let none = |w: &[&str]| vec![0.0; w.len()];
        assert_eq!(
            swiper.words(keys.clone(), &path, 1, none, none, |_| None),
            ["tôi"]
        );
        assert!(swiper.decoder.is_none());
        swiper.words(keys, &path, 1, |w| vec![2.0; w.len()], none, |_| None);
        assert!(swiper.decoder.is_some());
    }

    #[test]
    fn words_the_table_knows_well_may_be_swiped_beside_the_syllables() {
        let mut swiper = Swiper::new("gô\ngồ\n", "google\nGoogle\ngoogles\ngo0gle\ng\ngô\n");
        // Kept: plain a to z words the syllables lack, once each.
        assert_eq!(swiper.extra, ["google", "googles"]);
        let keys = qwerty();
        let path = path_of(&keys, "google");
        let counts = |w: &[&str]| {
            w.iter()
                .map(|w| if *w == "googles" { 10.0 } else { 5000.0 })
                .collect()
        };
        let rank = |w: &[&str]| vec![1e-4; w.len()];
        assert_eq!(
            swiper
                .words(keys, &path, 3, counts, rank, |_| None)
                .first()
                .map(String::as_str),
            Some("google")
        );
        // Seen too seldom in the table: left out.
        let lexicon = swiper.decoder.as_ref().unwrap().lexicon();
        assert!((0..lexicon.len()).all(|i| lexicon.form(i) != "googles"));
    }

    #[test]
    fn a_word_typed_by_hand_may_be_swiped_once_learned() {
        let mut swiper = Swiper::new("phương\nnam\n", "");
        let keys = qwerty();
        let path = path_of(&keys, "phuongnam");
        let counts = |w: &[&str]| vec![5.0; w.len()];
        // The core ranks a word learned twice 0, a syllable after nothing a little.
        let rank = |w: &[&str]| {
            w.iter()
                .map(|w| if *w == "phuongnam" { 0.0 } else { 1e-7 })
                .collect()
        };
        let none = |_: Option<u64>| None;
        let before = swiper.words(keys.clone(), &path, 3, counts, rank, none);
        assert!(!before.iter().any(|w| w == "phuongnam"));
        let typed =
            |seen: Option<u64>| (seen != Some(1)).then(|| (1, vec![("phuongnam".to_string(), 2)]));
        let after = swiper.words(keys.clone(), &path, 3, counts, rank, typed);
        assert_eq!(after.first().map(String::as_str), Some("phuongnam"));
        // Unchanged since: kept, not asked again.
        let again = swiper.words(keys.clone(), &path, 3, counts, rank, |seen| {
            assert_eq!(seen, Some(1));
            None
        });
        assert_eq!(again.first().map(String::as_str), Some("phuongnam"));
        // Forgotten: gone.
        let forgot = swiper.words(keys, &path, 3, counts, rank, |_| Some((2, Vec::new())));
        assert!(!forgot.iter().any(|w| w == "phuongnam"));
    }

    #[test]
    fn a_typed_word_in_the_extra_list_is_swiped_however_rare_in_the_table() {
        let mut swiper = Swiper::new("phương\nnam\n", "vscode\n");
        let keys = qwerty();
        let path = path_of(&keys, "vscode");
        let counts = |w: &[&str]| {
            w.iter()
                .map(|w| if *w == "vscode" { 0.0 } else { 5.0 })
                .collect()
        };
        let rank = |w: &[&str]| vec![1e-7; w.len()];
        let typed = |_: Option<u64>| Some((1, vec![("vscode".to_string(), 2)]));
        let found = swiper.words(keys, &path, 3, counts, rank, typed);
        assert_eq!(found.first().map(String::as_str), Some("vscode"));
    }

    #[test]
    fn a_typed_word_the_core_ranks_0_still_wins_a_tie_with_a_rare_syllable() {
        // "naam" draws the very path "nam" does: only the ranking tells them apart.
        let mut swiper = Swiper::new("nam\n", "");
        let keys = qwerty();
        let path = path_of(&keys, "nam");
        let counts = |w: &[&str]| vec![5.0; w.len()];
        let rank = |w: &[&str]| {
            w.iter()
                .map(|w| if *w == "naam" { 0.0 } else { 1e-7 })
                .collect()
        };
        let typed = |_: Option<u64>| Some((1, vec![("naam".to_string(), 2)]));
        let found = swiper.words(keys, &path, 2, counts, rank, typed);
        assert_eq!(found.first().map(String::as_str), Some("naam"));
    }

    #[test]
    fn a_single_point_still_decodes() {
        let d = decoder(&[("ơi", 1.0), ("ô", 1.0)]);
        let at = path_of(d.keys(), "o")[0];
        assert!(!d.decode(&[at]).is_empty());
    }

    #[test]
    fn a_swiped_syllable_carries_its_tone_where_typing_puts_it() {
        let swiper = Swiper::new("hòa\nhoà\nkhỏe\nthủy\nquý\nhoàn\nbò\ncủa\n", "");
        let mut want = ["hoà", "khoẻ", "thuỷ", "quý", "hoàn", "bò", "của"];
        want.sort();
        assert_eq!(swiper.syllables, want);
    }
}
