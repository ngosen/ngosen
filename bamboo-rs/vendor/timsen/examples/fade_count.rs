//! What fading would take from a saved personal dictionary, in numbers only: no word is printed.
//!
//! usage: cargo run --release --example fade_count FILE [--new TABLE] [CAP ...]
//! FILE is a file `Personal::save` wrote; it is read and never written. The weight is the count of
//! learned words still counted: the counts of the one-word lines added up, run boundaries left
//! out. For each CAP (12500, 25000 and 50000 when none is given) the counts are halved until the
//! weight is CAP at most, and what is left is printed. With `--new`, only the words TABLE lacks
//! are weighed and halved, with every line they are in; lines TABLE cannot take are left alone.
//! Without it no table is read, so those lines are counted and halved like the rest.

use timsen::{Personal, RAW_CONFIDENCE, Run, Table, Typing};

#[path = "shared/fade.rs"]
mod fade;

const CAPS: [u64; 3] = [12_500, 25_000, 50_000];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some((file, mut rest)) = args.split_first() else {
        return Err("usage: fade_count FILE [--new TABLE] [CAP ...]".into());
    };
    let mut table = None;
    if let [flag, path, after @ ..] = rest
        && flag == "--new"
    {
        table = Some(Table::open(path)?);
        rest = after;
    }
    let caps: Vec<u64> = if rest.is_empty() {
        CAPS.to_vec()
    } else {
        rest.iter().map(|c| c.parse()).collect::<Result<_, _>>()?
    };
    let text = std::fs::read_to_string(file)?;
    let personal = match &table {
        Some(table) => Some(Personal::load(table, text.as_bytes())?),
        None => None,
    };
    let known = personal
        .as_ref()
        .map(|p| Run::new(Typing::with_personal(p), RAW_CONFIDENCE));
    let is_new = |w: &str| known.as_ref().is_some_and(|run| run.learned_only(w));
    let only: fade::Only = known.is_some().then_some(&is_new as &dyn Fn(&str) -> bool);
    let now = fade::size(&text, only)?;
    println!(
        "now: weight {}, {} lines, {} words",
        now.weight, now.lines, now.words
    );
    for cap in caps {
        let (faded, halvings) = fade::fade(text.clone(), cap, only)?;
        let left = fade::size(&faded, only)?;
        println!(
            "cap {cap}: halved {halvings} times; weight {}, {} lines, {} words; forgets {} of {} \
             words ({:.1}%)",
            left.weight,
            left.lines,
            left.words,
            now.words - left.words,
            now.words,
            100.0 * (now.words - left.words) as f64 / now.words.max(1) as f64
        );
    }
    Ok(())
}
