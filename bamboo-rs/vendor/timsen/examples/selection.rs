//! Picks for one selected run per input line, for `research.selection --check`:
//! `cargo run --release --example selection TABLE < runs`. Each word of a line comes out as
//! `shown|best|sure|choice,choice,choice|confidence`, the words separated by tabs.

use std::io::{BufRead, Write};

use timsen::{Table, ToneStyle};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args()
        .nth(1)
        .ok_or("usage: selection TABLE < runs")?;
    let table = Table::open(path)?;
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    for line in std::io::stdin().lock().lines() {
        let line = line?;
        let run: Vec<&str> = line.split(' ').collect();
        let words: Vec<String> = (table.restore_selection(&run, ToneStyle::New).iter())
            .map(|s| {
                let sure = u8::from(s.sure);
                format!(
                    "{}|{}|{sure}|{}|{}",
                    s.shown,
                    s.best,
                    s.choices.join(","),
                    s.confidence
                )
            })
            .collect();
        writeln!(out, "{}", words.join("\t"))?;
    }
    Ok(())
}
