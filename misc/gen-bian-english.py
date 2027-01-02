#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: LGPL-2.1-or-later
"""Regenerates the English lists of BiAn in bamboo-rs/src/engine/bian from counts of real text.

    misc/gen-bian-english.py COUNTS [LAYOUT]

LAYOUT: the directory of a layout there other than the standard one, such as short-reach.
COUNTS: a directory with cap1.tsv, cap2.tsv and cap3.tsv, one per level, counted in Vietnamese text
of FineWeb-2. The tab-separated rows, with the count in the sixth column, are:
  E word case after - count shown  an English word or abbreviation, and what BiAn shows for its keys
  V keys use case after count word a Vietnamese word whose code at that level, or whose full code, is
                               also one of those; the two uses overlap
  M word count                 times its keys turn up in the middle of Vietnamese without a Space
It may have pairs.tsv as well, for words whose keys are those of two or more Vietnamese words with no
Space typed between them, as `costs` for `có tới`. Its rows are the level, the word, the uses in ten
million words of the English word and of the Vietnamese ones, each in lower case and with a first
capital, and how often the text has the Vietnamese in either case. Which code of a word people use is
unknown, so the Vietnamese uses count in full only where each word has its shortest one.

Case is l for lower, n or c for a first capital, u for capitals and U for capitals right after
another word in capitals; after is 1 right after an English word. One with a capital inside, i, counts as lower: many type iOS as `ios`.

A word of data/english-common.txt, data/keep-words.txt or the lists now there goes into the list of
the lowest level where BiAn would change it, when the text has it at least as often as the
Vietnamese. So does a short one in none of them that the text has often. vietnamese-first.tsv gets those the Vietnamese beats, with the level that starts at.
first-capital.tsv has the words that go the other way with a first capital (`fan`, but Phan), with the
levels where that spelling is English. after-english.tsv has those that stay as typed only right after
an English word, spelled as there. not-early.txt has those BiAn does not show
before the key that ends them.
rarely-english.tsv has the words whose keys are so seldom English that BiAn does not offer to change
to it, with the levels where that is so.
capitals.tsv has the words in capitals, with the levels where they stay as typed alone, and after
another word in capitals.
"""

import sys
from collections import Counter, defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BIAN = ROOT / "bamboo-rs/src/engine/bian"
LISTS = {1: "english.txt", 2: "english-shortcuts.txt", 3: "english-combined-keys.txt"}
# As SHARED_WORD_LETTERS in typing.rs, which keeps longer words of data/ without a list of its own.
SHARED_LETTERS = 4
MIN_ENGLISH = 3
# Fewer uses than this in 13.6 million words is chance.
MIN_VIETNAMESE = 10
MIN_CAPITALS = 5
MIN_AFTER_ENGLISH = 5
# A word in no list, as the abbreviations `ko` and `stt`, goes by its uses alone.
MIN_UNLISTED = 20
UNLISTED_LETTERS = 4
# As EARLY_WORD_LETTERS in typing.rs.
EARLY_LETTERS = 5
# Uses for each time the word would flash in the middle of Vietnamese.
MIN_PER_FLASH = 20
# Fewer in the counts, which hold 13 million Vietnamese words, go unnoticed.
MIN_FLASHES = 5
# A smaller share of the uses of its keys, and offering the word is in the way more than it helps.
MIN_OFFERED_SHARE = 0.01
# As in `new ver`, where the text has little to count: `vẻ` comes after `có`.
AFTER_ENGLISH_BY_HAND = {"ver", "Ver"}
# Forum text has `thô` as often, chat has `ok` twice as often.
KEPT_BY_HAND = {"ok"}
# Vietnamese shortened for chat or typed without its marks. Telex users write these often, but BiAn is
# short already, and here each is the code of another word: `ko` is kho and `cac` is các.
VIETNAMESE_BY_HAND = set(
    "ak bb bh bn hd ko ng nh nn nv ny sdt stt th ths tks tn"
    " boi cac dat dep dia goc goi het hoc ket loc mot muc nen nin sua tac tot vao xai".split()
)
# Vietnamese pairs take the keys of an English word only when this many times as frequent: which codes
# people use is a guess.
PAIR_MARGIN = 2
MIN_PAIRS = 5
# An English word with a first capital as rare as this goes the way of the one in lower case.
RARE_CAPITAL = 1
CASES = {"l": "lower", "i": "lower", "n": "first", "c": "first", "u": "alone", "U": "after"}


def words(path: Path) -> set[str]:
    lines = path.read_text(encoding="utf-8").splitlines()
    return {line.strip().lower() for line in lines if line.strip() and not line.startswith("#")}


class Counts:
    """What the text has at one level, by case."""

    def __init__(self, path: Path) -> None:
        self.shown = {}
        self.english = defaultdict(Counter)
        uses = defaultdict(lambda: defaultdict(Counter))
        self.after_english = defaultdict(Counter)
        self.flashes = Counter()
        for line in path.read_text(encoding="utf-8").splitlines():
            row = line.split("\t")
            if row[0] == "E":
                self.shown[row[1]] = row[6]
                if row[2] in CASES:
                    self.english[CASES[row[2]]][row[1]] += int(row[5])
                    if row[3] == "1":
                        self.after_english[CASES[row[2]]][row[1]] += int(row[5])
            elif row[0] == "M":
                self.flashes[row[1]] = int(row[2])
            elif row[0] == "V" and row[3] in CASES:
                uses[CASES[row[3]]][row[1]][row[2]] += int(row[5])
                if row[4] == "1":
                    uses["after " + CASES[row[3]]][row[1]][row[2]] += int(row[5])
        self.vietnamese = {
            case: Counter({keys: max(of.values()) for keys, of in words.items()})
            for case, words in uses.items()
        }

    def of(self, word: str, *cases: str) -> tuple[int, int]:
        english = sum(self.english[case][word] for case in cases)
        return english, sum(self.vietnamese.get(case, Counter())[word] for case in cases)

    def changes(self, word: str) -> bool:
        return self.shown.get(word, word) != word


class Pairs:
    """Uses of a word and of the Vietnamese pairs with its keys, at each level."""

    def __init__(self, path: Path) -> None:
        self.uses = {}
        for line in path.read_text(encoding="utf-8").splitlines() if path.exists() else ():
            level, word, *uses = line.split("\t")
            self.uses[int(level), word] = [float(use) for use in uses]

    def win(self, level: int, word: str) -> tuple[bool, bool]:
        """Whether the pairs come before the word, in lower case and with a first capital."""
        if (level, word) not in self.uses:
            return False, False
        english, capital_english, pairs, capital_pairs, seen, capital_seen = self.uses[level, word]
        lower = seen >= MIN_PAIRS and pairs >= PAIR_MARGIN * english
        if capital_seen < MIN_PAIRS and capital_english < RARE_CAPITAL:
            return lower, lower
        capital = capital_seen >= MIN_PAIRS and capital_pairs >= PAIR_MARGIN * capital_english
        return lower, capital

    def both(self, level: int, word: str) -> tuple[float, float]:
        """Uses of the word and of the pairs, 0 where the pairs are too few to tell."""
        uses = self.uses.get((level, word))
        if not uses or uses[4] + uses[5] < MIN_PAIRS:
            return 0, 0
        return uses[0] + uses[1], uses[2] + uses[3]


def main() -> None:
    if len(sys.argv) not in (2, 3):
        sys.exit(__doc__)
    lists = BIAN.joinpath(*sys.argv[2:])
    shared = words(ROOT / "data/english-common.txt") | words(ROOT / "data/keep-words.txt")
    kept_already = {word for word in shared if len(word) >= SHARED_LETTERS}
    listed, first = {}, {}
    for level, name in LISTS.items():
        for word in words(lists / name):
            if word not in VIETNAMESE_BY_HAND:
                listed.setdefault(word, level)
    pairs = Pairs(Path(sys.argv[1]) / "pairs.tsv")
    after_english = defaultdict(str)
    first_capital, differs = defaultdict(str), defaultdict(bool)
    not_early, rarely_english = set(), defaultdict(str)
    capitals = defaultdict(lambda: {"alone": "", "after": ""})
    for level in LISTS:
        counts = Counts(Path(sys.argv[1]) / f"cap{level}.tsv")
        known = (
            shared - VIETNAMESE_BY_HAND
            | listed.keys()
            | {word for word in AFTER_ENGLISH_BY_HAND if word.islower()}
        )
        for word in counts.shown.keys() - known - VIETNAMESE_BY_HAND:
            if (
                len(word) <= UNLISTED_LETTERS
                and counts.of(word, "lower", "first")[0] >= MIN_UNLISTED
            ):
                known.add(word)
        for word in sorted(known):
            by_default = word in kept_already or listed.get(word, 9) <= level
            both = counts.of(word, "lower", "first")
            if sum(both) >= MIN_VIETNAMESE and both[0] < MIN_OFFERED_SHARE * sum(both):
                if word not in AFTER_ENGLISH_BY_HAND:
                    rarely_english[word] += str(level)
            elif pairs.both(level, word)[0] < MIN_OFFERED_SHARE * sum(pairs.both(level, word)):
                rarely_english[word] += str(level)
            keeps = []
            for case in ("lower", "first"):
                of = counts.of(word, case)
                english, vietnamese = of if sum(of) >= MIN_VIETNAMESE else both
                if by_default:
                    keeps.append(vietnamese < MIN_VIETNAMESE or vietnamese <= english)
                else:
                    keeps.append(counts.changes(word) and english >= max(MIN_ENGLISH, vietnamese))
            if word in KEPT_BY_HAND and counts.changes(word):
                keeps = [True, True]
            lower, capital = (
                kept and not beaten for kept, beaten in zip(keeps, pairs.win(level, word))
            )
            english, vietnamese = pairs.both(level, word)
            if len(word) >= EARLY_LETTERS and english < MIN_PER_FLASH * vietnamese:
                not_early.add(word)
            if lower != by_default:
                (listed if lower else first).setdefault(word, level)
            differs[word] |= capital != lower
            if capital:
                first_capital[word] += str(level)
            for case, kept, spelled in (
                ("lower", lower, word),
                ("first", capital, word.capitalize()),
            ):
                if kept or not (by_default or counts.changes(word)):
                    continue
                english = counts.after_english[case][word]
                vietnamese = counts.vietnamese.get("after " + case, Counter())[word]
                # Twice as often, since what the counts call English is a little wider than BiAn does.
                sure = english >= max(MIN_AFTER_ENGLISH, 2 * vietnamese)
                if sure or spelled in AFTER_ENGLISH_BY_HAND:
                    after_english[spelled] += str(level)
        for word, flashes in counts.flashes.items():
            uses = sum(of[word] for of in counts.english.values())
            if len(word) < EARLY_LETTERS or word not in known or flashes < MIN_FLASHES:
                continue
            if uses < MIN_PER_FLASH * flashes:
                not_early.add(word)
        for word in counts.shown:
            kept = word in kept_already or listed.get(word, 9) <= level
            if not kept and not counts.changes(word):
                continue
            for case in ("alone", "after"):
                english, vietnamese = counts.of(word, case)
                if english + vietnamese < MIN_CAPITALS:
                    stays = kept and (case == "alone" or word in kept_already)
                else:
                    # A line in capitals is more likely Vietnamese typed with Caps Lock.
                    sure = 2 * vietnamese if case == "after" else vietnamese
                    stays = english > sure or kept and not vietnamese
                    capitals[word]["counted"] = "yes"
                if stays:
                    capitals[word][case] += str(level)
    first |= dict.fromkeys(VIETNAMESE_BY_HAND, 1)
    for level, name in LISTS.items():
        text = "".join(f"{word}\n" for word in sorted(listed) if listed[word] == level)
        (lists / name).write_text(text, encoding="utf-8")
    text = "".join(f"{word}\t{level}\n" for word, level in sorted(first.items()))
    (lists / "vietnamese-first.tsv").write_text(text, encoding="utf-8")
    text = "".join(f"{word}\t{first_capital[word]}\n" for word in sorted(differs) if differs[word])
    (lists / "first-capital.tsv").write_text(text, encoding="utf-8")
    text = "".join(f"{word}\t{levels}\n" for word, levels in sorted(after_english.items()))
    (lists / "after-english.tsv").write_text(text, encoding="utf-8")
    text = "".join(f"{word}\t{levels}\n" for word, levels in sorted(rarely_english.items()))
    (lists / "rarely-english.tsv").write_text(text, encoding="utf-8")
    text = "".join(f"{word}\n" for word in sorted(not_early))
    (lists / "not-early.txt").write_text(text, encoding="utf-8")
    capitals = {word: of for word, of in capitals.items() if "counted" in of}
    text = "".join(
        f"{word.upper()}\t{of['alone']}\t{of['after']}\n" for word, of in sorted(capitals.items())
    )
    (lists / "capitals.tsv").write_text(text, encoding="utf-8")
    print(f"{len(listed)} listed, {len(first)} Vietnamese first, {len(capitals)} in capitals")


if __name__ == "__main__":
    main()
