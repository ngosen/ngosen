#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: LGPL-2.1-or-later
"""Regenerates the English lists of BiAn in bamboo-rs/src/engine/bian from counts of real text.

    misc/gen-bian-english.py COUNTS

COUNTS: a directory with cap1.tsv, cap2.tsv and cap3.tsv, one per level, counted in Vietnamese text
of FineWeb-2. The tab-separated rows, with the count in the sixth column, are:
  E word - - - count shown    an English word, and what BiAn shows for its keys
  V keys - - - count word     a Vietnamese word whose code at that level, or whose full code, is
                              also an English word

A word of data/english-common.txt, data/keep-words.txt or the lists now there goes into the list of
the lowest level where BiAn would change it, when the text has it at least as often as the
Vietnamese. vietnamese-first.tsv gets those the Vietnamese beats, with the level that starts at.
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


def words(path: Path) -> set[str]:
    lines = path.read_text(encoding="utf-8").splitlines()
    return {line.strip().lower() for line in lines if line.strip() and not line.startswith("#")}


def read_counts(path: Path) -> tuple[Counter, Counter, dict[str, str]]:
    english, shown = Counter(), {}
    vietnamese = defaultdict(Counter)
    for line in path.read_text(encoding="utf-8").splitlines():
        row = line.split("\t")
        if row[0] == "E":
            english[row[1]] += int(row[5])
            shown[row[1]] = row[6]
        elif row[0] == "V":
            # The columns between tell the shorter code from the full one, which overlap.
            vietnamese[row[1]][row[2]] += int(row[5])
    most = Counter({keys: max(uses.values()) for keys, uses in vietnamese.items()})
    return english, most, shown


def main() -> None:
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    shared = words(ROOT / "data/english-common.txt") | words(ROOT / "data/keep-words.txt")
    kept_already = {word for word in shared if len(word) >= SHARED_LETTERS}
    listed, first = {}, {}
    for level, name in LISTS.items():
        for word in words(BIAN / name):
            listed.setdefault(word, level)
    before = dict(listed)
    for level in LISTS:
        english, vietnamese, shown = read_counts(Path(sys.argv[1]) / f"cap{level}.tsv")
        for word in shared - kept_already:
            changes = shown.get(word, word) != word
            if changes and english[word] >= max(MIN_ENGLISH, vietnamese[word]):
                listed.setdefault(word, level)
        for word in kept_already | listed.keys():
            if vietnamese[word] >= MIN_VIETNAMESE and vietnamese[word] > english[word]:
                first.setdefault(word, level)
    # One that Vietnamese beats from its own level on would never be kept.
    listed = {word: level for word, level in listed.items() if first.get(word, 9) > level}
    first = {word: at for word, at in first.items() if word in kept_already or word in listed}
    for level, name in LISTS.items():
        text = "".join(f"{word}\n" for word in sorted(listed) if listed[word] == level)
        (BIAN / name).write_text(text, encoding="utf-8")
    text = "".join(f"{word}\t{level}\n" for word, level in sorted(first.items()))
    (BIAN / "vietnamese-first.tsv").write_text(text, encoding="utf-8")
    added, dropped = listed.keys() - before.keys(), before.keys() - listed.keys()
    print(
        f"{len(listed)} listed: {len(added)} added, {len(dropped)} dropped; {len(first)} Vietnamese first"
    )


if __name__ == "__main__":
    main()
