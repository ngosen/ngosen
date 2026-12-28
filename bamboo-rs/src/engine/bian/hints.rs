// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! What the box next to the cursor says while someone learning BiAn hesitates.

use super::{Spelling, shown, with_case_of, word};

const NEXT_KEYS: &str = include_str!("hints.tsv");
const PER_LINE: usize = 6;

/// STX and ETX around a key ask the window to draw it bold.
fn bold(text: &str) -> String {
    format!("\u{2}{text}\u{3}")
}

fn lines(items: &[String]) -> impl Iterator<Item = String> {
    items.chunks(PER_LINE).map(|line| line.join("    "))
}

/// The keys that can follow `keys`, then the words Space and the tone keys end it as.
pub(crate) fn hint(keys: &str, spelling: Spelling) -> String {
    let lower = keys.to_lowercase();
    let typed = |code: &str| {
        let tone = code.chars().last().filter(|c| *c != '_');
        word(&code[..code.len() - 1], tone, spelling).unwrap_or_default()
    };
    let next: Vec<String> = NEXT_KEYS
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .find(|(prefix, _)| *prefix == lower)
        .into_iter()
        .flat_map(|(_, items)| items.split(' '))
        .filter_map(|item| {
            let mut parts = item.split(':');
            let (key, sound, code) = (parts.next()?, parts.next()?, parts.next()?);
            Some(format!("{} {sound} ({})", bold(key), typed(code)))
        })
        .collect();
    let ends: Vec<String> = [None, Some('s'), Some('f'), Some('r'), Some('x'), Some('j')]
        .into_iter()
        .filter(|_| !lower.is_empty())
        .filter_map(|tone| {
            let word = with_case_of(&word(&lower, tone, spelling)?, keys);
            let key = tone.map_or("cách".to_owned(), String::from);
            Some(format!("{} {word}", bold(&key)))
        })
        .collect();

    let sofar = with_case_of(&shown(&lower), keys);
    let mut text = Vec::new();
    if !next.is_empty() {
        text.push(match lower.len() {
            0 => "Phụ âm đầu đổi phím (phím khác giữ nguyên chữ)".to_owned(),
            1 => format!("Sau {sofar}, nguyên âm ghép được"),
            _ => format!("Sau {sofar}, âm cuối ghép được"),
        });
        text.extend(lines(&next));
    }
    if !ends.is_empty() {
        let head = if next.is_empty() {
            "Kết chữ"
        } else {
            "Hoặc kết chữ ngay"
        };
        text.push(head.to_owned());
        text.extend(lines(&ends));
    }
    if text.is_empty() {
        text.push(format!(
            "{sofar} không ra chữ nào: Backspace để sửa, hoặc gõ tiếp để giữ nguyên phím"
        ));
    }
    text.join("\n")
}
