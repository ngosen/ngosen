//! Fading a saved personal dictionary, on the text `Personal::save` writes: a header line, then
//! one n-gram per line as its length, its count and its words, between tabs.

/// Which words fade. `None`: every line fades, and every learned word counts in the weight. A
/// test such as "the table lacks this word": only lines holding such a word fade, and only those
/// words count, so the rest of what was learned is kept whole.
pub type Only<'a> = Option<&'a dyn Fn(&str) -> bool>;

/// What a saved dictionary holds, by count alone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    /// N-gram lines.
    pub lines: usize,
    /// Lines that do not fade.
    pub untouched: usize,
    /// Lines of one word that count, run boundaries left out: the distinct words learned.
    pub words: usize,
    /// The counts of those lines added up: the learned words still counted.
    pub weight: u64,
}

fn fields(line: &str) -> Result<(&str, u64, &str), String> {
    let bad = || "not a line of a saved personal dictionary".to_string();
    let (n, rest) = line.split_once('\t').ok_or_else(bad)?;
    let (count, words) = rest.split_once('\t').ok_or_else(bad)?;
    Ok((n, count.parse().map_err(|_| bad())?, words))
}

fn counts(only: Only, word: &str) -> bool {
    match only {
        None => word != "<s>" && word != "</s>",
        Some(fades) => fades(word),
    }
}

/// Whether a line fades: every line, or one holding a word `only` names.
fn fades(only: Only, words: &str) -> bool {
    only.is_none_or(|fades| words.split('\t').any(fades))
}

pub fn size(text: &str, only: Only) -> Result<Size, String> {
    let mut size = Size {
        lines: 0,
        untouched: 0,
        words: 0,
        weight: 0,
    };
    for line in text.lines().skip(1) {
        let (n, count, words) = fields(line)?;
        size.lines += 1;
        size.untouched += usize::from(!fades(only, words));
        if n == "1" && counts(only, words) {
            size.words += 1;
            size.weight = size
                .weight
                .checked_add(count)
                .ok_or("the counts overflow")?;
        }
    }
    Ok(size)
}

/// The count of every line that fades halved, rounding down; a line that comes to nothing is
/// dropped. Other lines are kept as they are.
pub fn halve(text: &str, only: Only) -> Result<String, String> {
    let mut lines = text.lines();
    let mut out = String::with_capacity(text.len());
    out.push_str(lines.next().unwrap_or_default());
    out.push('\n');
    for line in lines {
        let (n, count, words) = fields(line)?;
        if !fades(only, words) {
            out.push_str(line);
            out.push('\n');
        } else if count >= 2 {
            out.push_str(&format!("{n}\t{}\t{words}\n", count / 2));
        }
    }
    Ok(out)
}

/// Halves `text` until it weighs `cap` at most. Gives the text and the times it was halved.
pub fn fade(mut text: String, cap: u64, only: Only) -> Result<(String, usize), String> {
    let mut halvings = 0;
    while size(&text, only)?.weight > cap {
        text = halve(&text, only)?;
        halvings += 1;
    }
    Ok((text, halvings))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "timsen-personal 1\n1\t5\ta\n1\t3\tb\n1\t1\tc\n1\t9\t</s>\n2\t4\ta\tb\n\
                        2\t1\tb\tc\n3\t2\t<s>\ta\tb\n";

    #[test]
    fn the_weight_counts_learned_words_and_not_run_ends() {
        let all = size(TEXT, None).unwrap();
        assert_eq!((all.lines, all.words, all.weight), (7, 3, 9));
        let start = size("timsen-personal 1\n1\t8\t<s>\n1\t4\ta\n", None).unwrap();
        assert_eq!((start.words, start.weight), (1, 4));
    }

    #[test]
    fn halving_rounds_down_and_drops_what_comes_to_nothing() {
        let halved = halve(TEXT, None).unwrap();
        assert_eq!(
            halved,
            "timsen-personal 1\n1\t2\ta\n1\t1\tb\n1\t4\t</s>\n2\t2\ta\tb\n3\t1\t<s>\ta\tb\n"
        );
    }

    #[test]
    fn fading_halves_until_the_cap_holds() {
        for (cap, halvings, weight) in [(9, 0, 9), (8, 1, 3), (3, 1, 3), (2, 2, 1), (0, 3, 0)] {
            let (text, n) = fade(TEXT.to_string(), cap, None).unwrap();
            assert_eq!(
                (n, size(&text, None).unwrap().weight),
                (halvings, weight),
                "{cap}"
            );
        }
    }

    #[test]
    fn only_lines_holding_a_named_word_fade() {
        let b = |w: &str| w == "b";
        let only: Only = Some(&b);
        let named = size(TEXT, only).unwrap();
        assert_eq!((named.weight, named.untouched), (3, 3));
        assert_eq!(size(TEXT, None).unwrap().untouched, 0);
        assert_eq!(
            halve(TEXT, only).unwrap(),
            "timsen-personal 1\n1\t5\ta\n1\t1\tb\n1\t1\tc\n1\t9\t</s>\n2\t2\ta\tb\n\
             3\t1\t<s>\ta\tb\n"
        );
        // A pair never counts more than either of its words, as learning writes them, so the
        // halving that takes a word away takes every line it is in.
        let learned =
            "timsen-personal 1\n1\t4\ta\n1\t3\tb\n1\t2\t</s>\n2\t3\ta\tb\n2\t2\tb\t</s>\n";
        let (text, n) = fade(learned.to_string(), 0, only).unwrap();
        assert_eq!(n, 2);
        assert_eq!(text, "timsen-personal 1\n1\t4\ta\n1\t2\t</s>\n");
    }

    #[test]
    fn a_line_that_is_no_n_gram_is_an_error() {
        assert!(size("timsen-personal 1\n1\tmany\ta\n", None).is_err());
        assert!(halve("timsen-personal 1\nnothing\n", None).is_err());
        let huge = format!("timsen-personal 1\n1\t{}\ta\n1\t1\tb\n", u64::MAX);
        assert!(size(&huge, None).is_err());
    }
}
