//! Known unmarked forms a few substituted letters away from a typed word, for an input method
//! that takes a word nothing knows as mistyped.

use crate::Table;

/// An unmarked form the table knows, as [`Table::near_plain`] finds it.
#[derive(Clone, Debug, PartialEq)]
pub struct NearPlain<'a> {
    pub plain: &'a str,
    /// The places where it differs from the letters asked about, ascending.
    pub changed: Vec<usize>,
    /// The sum of what the letters at those places cost.
    pub cost: f64,
}

/// A depth-first walk over the forms by prefix: each step narrows the range of forms that start
/// with the letters chosen so far, so a branch stops as soon as no form starts with it.
struct Walk<'a, 'q> {
    table: &'a Table,
    letters: &'q [char],
    alternatives: &'q [Vec<(char, f64)>],
    max_subs: usize,
    prefix: Vec<u8>,
    changed: Vec<usize>,
    out: Vec<NearPlain<'a>>,
}

impl<'a> Walk<'a, '_> {
    /// Forms `lo..hi` all start with `prefix`, which holds the letters before place `at`.
    fn walk(&mut self, at: usize, lo: usize, hi: usize, cost: f64) {
        if at == self.letters.len() {
            // Forms that start with a prefix sort it first when it is one of them.
            if self.table.plain_at(lo) == self.prefix.as_slice()
                && let Ok(plain) = std::str::from_utf8(self.table.plain_at(lo))
            {
                (self.out).push(NearPlain {
                    plain,
                    changed: self.changed.clone(),
                    cost,
                });
            }
            return;
        }
        let typed = self.letters[at];
        self.step(at, lo, hi, typed, cost, false);
        if self.changed.len() >= self.max_subs {
            return;
        }
        let alternatives = self.alternatives.get(at).map_or(&[][..], Vec::as_slice);
        for (k, &(letter, letter_cost)) in alternatives.iter().enumerate() {
            let repeated = alternatives[..k].iter().any(|&(c, _)| c == letter);
            if letter != typed && !repeated {
                self.step(at, lo, hi, letter, cost + letter_cost, true);
            }
        }
    }

    fn step(&mut self, at: usize, lo: usize, hi: usize, letter: char, cost: f64, sub: bool) {
        let len = self.prefix.len();
        let mut buf = [0; 4];
        (self.prefix).extend_from_slice(letter.encode_utf8(&mut buf).as_bytes());
        let table = self.table;
        let prefix = self.prefix.as_slice();
        let first = partition(lo, hi, |i| table.plain_at(i) < prefix);
        let end = partition(first, hi, |i| table.plain_at(i).starts_with(prefix));
        if first < end {
            if sub {
                self.changed.push(at);
            }
            self.walk(at + 1, first, end, cost);
            if sub {
                self.changed.pop();
            }
        }
        self.prefix.truncate(len);
    }
}

/// The first of `lo..hi` where `before` turns false; it holds for a leading part of the range.
fn partition(mut lo: usize, mut hi: usize, before: impl Fn(usize) -> bool) -> usize {
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if before(mid) {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo
}

impl Table {
    /// The unmarked forms the table knows, as lowercase as it keeps them, that have as many letters
    /// as `letters` and differ from them in at most `max_subs` places, each place only to one of
    /// the letters `alternatives[i]` allows there, at the cost given with it. A place without an
    /// entry in `alternatives` stays as typed. The form `letters` spell, when known, is among them
    /// with no place changed. Cheapest first, then by form.
    pub fn near_plain(
        &self,
        letters: &[char],
        alternatives: &[Vec<(char, f64)>],
        max_subs: usize,
    ) -> Vec<NearPlain<'_>> {
        let mut walk = Walk {
            table: self,
            letters,
            alternatives,
            max_subs,
            prefix: Vec::new(),
            changed: Vec::new(),
            out: Vec::new(),
        };
        if !letters.is_empty() {
            walk.walk(0, 0, self.plain_len(), 0.0);
        }
        let mut out = walk.out;
        out.sort_by(|a, b| a.cost.total_cmp(&b.cost).then(a.plain.cmp(b.plain)));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> Table {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/tiny.timsen");
        Table::open(path).unwrap()
    }

    fn chars(s: &str) -> Vec<char> {
        s.chars().collect()
    }

    /// Every unmarked form of the table, by brute force.
    fn all_plain(t: &Table) -> Vec<String> {
        (0..t.plain_len())
            .map(|i| String::from_utf8(t.plain_at(i).to_vec()).unwrap())
            .collect()
    }

    /// What `near_plain` should find, checked form by form.
    fn brute(
        t: &Table,
        letters: &[char],
        alts: &[Vec<(char, f64)>],
        max_subs: usize,
    ) -> Vec<(String, Vec<usize>, f64)> {
        let mut out = Vec::new();
        for plain in all_plain(t) {
            let form = chars(&plain);
            if form.len() != letters.len() {
                continue;
            }
            let mut changed = Vec::new();
            let mut cost = 0.0;
            let mut ok = true;
            for (i, (&f, &l)) in form.iter().zip(letters).enumerate() {
                if f == l {
                    continue;
                }
                match alts.get(i).and_then(|a| a.iter().find(|&&(c, _)| c == f)) {
                    Some(&(_, c)) => {
                        changed.push(i);
                        cost += c;
                    }
                    None => ok = false,
                }
            }
            if ok && changed.len() <= max_subs {
                out.push((plain, changed, cost));
            }
        }
        out.sort_by(|a, b| a.2.total_cmp(&b.2).then(a.0.cmp(&b.0)));
        out
    }

    fn found(
        t: &Table,
        letters: &[char],
        alts: &[Vec<(char, f64)>],
        max_subs: usize,
    ) -> Vec<(String, Vec<usize>, f64)> {
        (t.near_plain(letters, alts, max_subs).into_iter())
            .map(|n| (n.plain.to_string(), n.changed, n.cost))
            .collect()
    }

    /// Every letter of the alphabet at every place, each at a cost by its place.
    fn any_letter(n: usize) -> Vec<Vec<(char, f64)>> {
        (0..n)
            .map(|i| ('a'..='z').map(|c| (c, 1.0 + i as f64)).collect())
            .collect()
    }

    #[test]
    fn finds_what_a_search_of_every_form_finds() {
        let t = table();
        let mut seen = 0;
        for word in ["phim", "tpi", "nhanh", "gox", "xyzzy", "khoer", "ban"] {
            let letters = chars(word);
            for max_subs in 0..=3 {
                let alts = any_letter(letters.len());
                let want = brute(&t, &letters, &alts, max_subs);
                assert_eq!(
                    found(&t, &letters, &alts, max_subs),
                    want,
                    "{word} {max_subs}"
                );
                seen += want.len();
            }
        }
        assert!(seen >= 20, "the words reach few forms: {seen}");
    }

    proptest::proptest! {
        #[test]
        fn any_letters_find_what_a_search_of_every_form_finds(
            word in "[a-zđ]{0,7}",
            alts in proptest::collection::vec(
                proptest::collection::vec((proptest::char::range('a', 'z'), 0.0..3.0f64), 0..4),
                0..8,
            ),
            max_subs in 0usize..4,
        ) {
            let t = table();
            let letters = chars(&word);
            proptest::prop_assert_eq!(
                found(&t, &letters, &alts, max_subs),
                brute(&t, &letters, &alts, max_subs)
            );
        }
    }

    #[test]
    fn a_form_two_or_three_places_off_needs_that_many_substitutions() {
        let t = table();
        // nhanh, with h→j at 1 and a→s at 2: two places off.
        let letters = chars("njsnh");
        let alts = vec![vec![], vec![('h', 1.0)], vec![('a', 0.5)], vec![], vec![]];
        assert!(found(&t, &letters, &alts, 1).is_empty());
        assert_eq!(
            found(&t, &letters, &alts, 2),
            [("nhanh".into(), vec![1, 2], 1.5)]
        );
        // And a third at 4.
        let letters = chars("njsnj");
        let mut alts = alts;
        alts[4] = vec![('h', 2.0)];
        assert!(found(&t, &letters, &alts, 2).is_empty());
        assert_eq!(
            found(&t, &letters, &alts, 3),
            [("nhanh".into(), vec![1, 2, 4], 3.5)]
        );
    }

    #[test]
    fn a_letter_not_allowed_at_a_place_is_never_taken() {
        let t = table();
        let letters = chars("njanh");
        assert!(found(&t, &letters, &[vec![], vec![('k', 1.0)]], 3).is_empty());
        assert!(
            found(&t, &letters, &[vec![('h', 1.0)]], 3).is_empty(),
            "allowed at 0, not 1"
        );
    }

    #[test]
    fn a_known_form_is_found_as_itself_and_nothing_is_found_for_no_letters() {
        let t = table();
        assert_eq!(
            found(&t, &chars("phim"), &[], 2),
            [("phim".into(), vec![], 0.0)]
        );
        assert!(found(&t, &[], &any_letter(0), 2).is_empty());
    }

    #[test]
    fn a_letter_listed_twice_gives_one_form_at_its_first_cost() {
        let t = table();
        let alts = vec![vec![], vec![('h', 1.0), ('h', 0.2)]];
        assert_eq!(
            found(&t, &chars("pjim"), &alts, 1),
            [("phim".into(), vec![1], 1.0)]
        );
    }
}
