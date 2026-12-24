// SPDX-FileCopyrightText: 2022 CSSlayer <wengxt@gmail.com>
// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! The user's abbreviations and the texts they stand for.

use std::collections::HashMap;

#[derive(Debug, Default)]
pub struct MacroTable {
    /// Keys are in lower case.
    texts: HashMap<String, String>,
}

impl MacroTable {
    /// Among keys that differ only in case, the last one written in lower case wins, else the first.
    pub fn new(entries: impl IntoIterator<Item = (String, String)>) -> Self {
        let mut texts = HashMap::new();
        for (key, text) in entries {
            let lower = key.to_lowercase();
            if lower == key {
                texts.insert(lower, text);
            } else {
                texts.entry(lower).or_insert(text);
            }
        }
        Self { texts }
    }

    pub fn is_empty(&self) -> bool {
        self.texts.is_empty()
    }

    /// Lower-case keys and their texts, in no particular order.
    pub fn entries(&self) -> impl Iterator<Item = (&str, &str)> {
        self.texts.iter().map(|(k, t)| (k.as_str(), t.as_str()))
    }

    /// The text of a key in any case. An empty key finds nothing, even when stored.
    pub fn get(&self, key: &str) -> Option<&str> {
        if key.is_empty() || self.is_empty() {
            return None;
        }
        self.texts.get(&key.to_lowercase()).map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(entries: &[(&str, &str)]) -> MacroTable {
        MacroTable::new(entries.iter().map(|&(k, t)| (k.into(), t.into())))
    }

    #[test]
    fn finds_keys_in_any_case() {
        let table = table(&[("Đc", "được"), ("vn", "Việt Nam")]);
        assert_eq!(table.get("đC"), Some("được"));
        assert_eq!(table.get("VN"), Some("Việt Nam"));
        assert_eq!(table.get("v"), None);
    }

    #[test]
    fn last_lower_case_key_wins() {
        let table = table(&[("VN", "1"), ("vn", "2"), ("vn", "3"), ("Vn", "4")]);
        assert_eq!(table.get("Vn"), Some("3"));
        assert_eq!(table.entries().collect::<Vec<_>>(), [("vn", "3")]);
    }

    #[test]
    fn first_key_wins_without_lower_case() {
        let table = table(&[("VN", "1"), ("Vn", "2"), ("VN", "3")]);
        assert_eq!(table.get("vn"), Some("1"));
    }

    #[test]
    fn empty_key_is_stored_but_not_found() {
        let table = table(&[("", "x")]);
        assert!(!table.is_empty());
        assert_eq!(table.entries().collect::<Vec<_>>(), [("", "x")]);
        assert_eq!(table.get(""), None);
    }

    #[test]
    fn default_is_empty() {
        assert!(MacroTable::default().is_empty());
        assert_eq!(MacroTable::default().get("a"), None);
    }
}
