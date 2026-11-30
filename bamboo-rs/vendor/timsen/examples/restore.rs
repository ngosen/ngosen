//! Restores one run per input line:
//! `cargo run --release --example restore TABLE [--old] [--learn FILE] [--extras FILE] < runs`.
//! With `--learn`, each line of FILE is first learned as a run known to be right. With `--extras`,
//! restore also uses the extras file of `research.extras`, and a line may start with `S` (the run
//! starts a sentence) or `M` (it goes on one) and a tab, as `research.crosscheck` writes them.

use std::io::{BufRead, Write};

use timsen::{Personal, Table, ToneStyle, Typing};

const USAGE: &str = "usage: restore TABLE [--old] [--learn FILE] [--extras FILE] < runs";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let path = args.first().ok_or(USAGE)?;
    let style = if args.iter().any(|a| a == "--old") {
        ToneStyle::Old
    } else {
        ToneStyle::New
    };
    let value = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .map(|i| args.get(i + 1).ok_or(USAGE))
            .transpose()
    };
    let mut table = Table::open(path)?;
    if let Some(extras) = value("--extras")? {
        table.load_extras(std::io::BufReader::new(std::fs::File::open(extras)?))?;
    }
    let mut personal = Personal::new(&table);
    if let Some(learn) = value("--learn")? {
        for line in std::fs::read_to_string(learn)?.lines() {
            let run: Vec<Option<&str>> = line.split_whitespace().map(Some).collect();
            personal.learn(&run);
        }
    }
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    for line in std::io::stdin().lock().lines() {
        let line = line?;
        let (mid, run) = match line.split_once('\t') {
            Some(("M", run)) => (true, run),
            Some(("S", run)) => (false, run),
            _ => (false, line.as_str()),
        };
        let mut typing = Typing::with_personal(&personal);
        if mid {
            typing = typing.mid_sentence();
        }
        for word in run.split_whitespace() {
            typing.push(word);
        }
        writeln!(out, "{}", typing.finish(style).join(" "))?;
    }
    Ok(())
}
