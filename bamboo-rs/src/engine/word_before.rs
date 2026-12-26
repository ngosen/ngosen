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

/// English words whose syllable is a word people type with these very keys, so it comes first unless
/// the user prefers English. Not `taxi` or `virus`: nobody types tãi or víu so.
const SYLLABLES_IN_USE: [&str; 18] = [
    "best", "boom", "born", "box", "days", "er", "gas", "how", "if", "is", "most", "of", "or",
    "room", "test", "tips", "turn", "us",
];

/// Keys that compose the syllable, with the words beyond ENGLISH_SURE that ask for English.
const BEFORE_ENGLISH: [(&str, &str); 27] = [
    ("best", "bán giải mục phẩm sách thưởng top world án"),
    ("boom", "boom chơi cược game quả sách đặt"),
    ("born", "american hát new"),
    (
        "box",
        "a android auto black chat các cpu hd hộp mi mod monster mở orange smart text top toy trong tv \
         tivi vr",
    ),
    ("choir", "a"),
    ("cost", "a giá mana phí"),
    ("days", "bài fifa hát pha sunny"),
    ("er", "der det ist laser lỗi"),
    (
        "gas",
        "bán bình bơm bếp có cấp dùng dẫn dụng giá hàng hết hơi khí khóa kiệm liệu loại lò lượng mùi nạp \
         ngắt phí pv rò rỉ súng thay thiếu van xì đốt đổi ống",
    ),
    ("horn", "a golden"),
    ("how", "hỏi s so wiki"),
    ("if", "câu hàm lệnh so"),
    (
        "is",
        "bố chống com do giáo i l lexus quân star thí vietnam world",
    ),
    ("keen", "a"),
    ("most", "a i s"),
    (
        "now",
        "backup chat convert do download google i karaoke restart run scan sing so update",
    ),
    (
        "of",
        "game history institute internet journal king league legend list master mót shadow top world bét",
    ),
    ("or", "android com trick username"),
    ("pas", "a c est je ne suis"),
    (
        "room",
        "a cạn chat các game hết king mở nail nới suite trong triple vào",
    ),
    ("see", "i ll t"),
    ("seen", "bị chưa t ve đã"),
    (
        "test",
        "alpha automation bao biết buổi bài bản bộ chạy các cách cần hiện hành hãy ielts khi kit làm lại máy \
         mẫu mềm nên phải pháp que quả stress trình triple video việc được đang đã đề để đồ",
    ),
    (
        "tips",
        "bán chia chọn các dụng khảo loại những sẻ số thêm top vài một",
    ),
    ("tree", "a apple banyan bodhi cherry green joshua palm sky"),
    ("turn", "chọn hết game i lấy mỗi t vòng"),
    ("us", "binance bên com en size theo tại tờ vip"),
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

pub(super) fn syllable_in_use(keys: &str) -> bool {
    SYLLABLES_IN_USE.contains(&keys)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{ENGLISH_AFTER_ENGLISH, ENGLISH_OVER_SYLLABLES};

    fn listed(list: &str, keys: &str) -> bool {
        list.lines().any(|word| word == keys)
    }

    #[test]
    fn each_table_lists_only_keys_that_read_the_other_way_by_default() {
        for (keys, _) in BEFORE_SYLLABLE {
            assert!(listed(ENGLISH_OVER_SYLLABLES, keys), "{keys}");
        }
        for (keys, _) in BEFORE_ENGLISH {
            let by_default = listed(ENGLISH_AFTER_ENGLISH, keys) || syllable_in_use(keys);
            assert!(by_default, "{keys}");
        }
        for keys in SYLLABLES_IN_USE {
            assert!(listed(ENGLISH_OVER_SYLLABLES, keys), "{keys}");
        }
    }

    #[test]
    fn no_word_before_asks_for_both() {
        for (keys, words) in BEFORE_SYLLABLE {
            for word in words.split(' ') {
                assert!(!asks_for_english(keys, word), "{word} {keys}");
            }
        }
    }
}
