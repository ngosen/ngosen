#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: LGPL-2.1-or-later
"""Regenerates the English words BiAn offers from Vietnamese text on stdin.

    zcat forum-*.txt.gz | misc/gen-bian-english-offers.py

The text is one paragraph a line, as the forum and technology pages of FineWeb-2. A word of
data/english-common.txt or data/keep-words.txt counts once for each Vietnamese line it stands in, so
the order is how many of them use it: `game` and `file` come before `the`. Words with fewer than
MIN_LINES, those that are also Vietnamese ones and those in web addresses are left out.
"""

import re
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "bamboo-rs/src/engine/bian/english-offers.txt"
MIN_LINES = 20
# The box offers from the third key on, and one letter more is not worth a tap less.
MIN_LETTERS = 4
MIN_WORDS = 3
ADDRESS = re.compile(r"\S*(?:://|www\.|@)\S*|\w+(?:\.\w+)+\S*")
WORD = re.compile(r"\w+")
# Nobody wants these brought up unasked.
NEVER = {
    "fuck",
    "fucked",
    "fucking",
    "nude",
    "nudes",
    "porn",
    "porno",
    "sexy",
    "shit",
    "xnxx",
    "xxx",
}


def words(path: str) -> set[str]:
    lines = (ROOT / path).read_text(encoding="utf-8").splitlines()
    return {line.strip().lower() for line in lines if not line.startswith("#")}


def is_vietnamese(found: list[str]) -> bool:
    marked = sum(not word.isascii() for word in found)
    return len(found) >= MIN_WORDS and marked * 5 >= len(found)


def main() -> None:
    known = words("data/english-common.txt") | words("data/keep-words.txt")
    known -= words("data/dictionaries/vietnamese.cm.dict") | NEVER
    lines = Counter()
    for line in sys.stdin:
        found = WORD.findall(ADDRESS.sub(" ", line))
        if is_vietnamese(found):
            lines.update({word.lower() for word in found if len(word) >= MIN_LETTERS} & known)
    kept = [word for word, count in lines.items() if count >= MIN_LINES and word.isascii()]
    kept = sorted(filter(str.isalpha, kept), key=lambda word: (-lines[word], word))
    OUT.write_text("".join(f"{word}\n" for word in kept), encoding="utf-8")
    print(f"{len(kept)} words")


if __name__ == "__main__":
    main()
