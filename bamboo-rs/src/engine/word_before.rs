// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! Words right before keys that spell both an English word and a Vietnamese syllable, which tell the
//! rarer reading. Picked by hand, as counts of a text take in set phrases of both (`hết vía` and
//! `hết visa`).

/// Keys kept as English, with the words that ask for the syllable: nằm ì, con rết.
const BEFORE_SYLLABLE: [(&str, &str); 18] = [
    ("best", "be bung hạng hỏng nát sai say xếp"),
    ("box", "bực cho chả chẳng không"),
    ("chose", "chí"),
    ("days", "dơ"),
    ("gas", "cữ nương đồ"),
    ("honor", "giọng thở"),
    ("how", "hơ hớt lửa sấy xông"),
    ("if", "chây nằm ngồi sức vỗ ầm"),
    ("is", "anh bác bạn chị cô em luôn lắm nhau rồi sao ông ưng"),
    ("most", "bòn chắt giác học đi"),
    ("reset", "con rắn"),
    ("room", "chuyện luận phấn trị"),
    ("sense", "cây gỗ hơi nhạc rừng"),
    ("test", "bánh nứt"),
    ("tips", "mô"),
    ("turn", "cụt ngắn"),
    ("us", "béo bánh kêu miệng mèo mập trò đầy"),
    (
        "visa",
        "bóng bạt bảy chín cúng hoảng hú hồn khiếp khấn lễ ngày trộm đốt",
    ),
];

/// Keys that compose the syllable, with the words beyond ENGLISH_SURE that ask for English.
const BEFORE_ENGLISH: [(&str, &str); 9] = [
    ("choir", "a"),
    ("cost", "a giá mana phí"),
    ("horn", "a golden"),
    ("keen", "a"),
    (
        "now",
        "backup chat convert do download google i karaoke restart run scan sing so update",
    ),
    ("pas", "a c est je ne suis"),
    ("see", "i ll t"),
    ("seen", "bị chưa t ve đã"),
    ("tree", "a apple banyan bodhi cherry green joshua palm sky"),
];

fn lists(table: &[(&str, &str)], keys: &str, before: &str) -> bool {
    let words = table.iter().find(|(listed, _)| *listed == keys);
    words.is_some_and(|(_, words)| words.split(' ').any(|word| word == before))
}

pub(super) fn asks_for_syllable(keys: &str, before: &str) -> bool {
    lists(&BEFORE_SYLLABLE, keys, before)
}

pub(super) fn asks_for_english(keys: &str, before: &str) -> bool {
    lists(&BEFORE_ENGLISH, keys, before)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{ENGLISH_AFTER_ENGLISH, ENGLISH_OVER_SYLLABLES};

    #[test]
    fn each_table_lists_only_keys_that_read_the_other_way_by_default() {
        for (table, default) in [
            (&BEFORE_SYLLABLE[..], ENGLISH_OVER_SYLLABLES),
            (&BEFORE_ENGLISH[..], ENGLISH_AFTER_ENGLISH),
        ] {
            for (keys, _) in table {
                assert!(default.lines().any(|word| word == *keys), "{keys}");
            }
        }
    }
}
