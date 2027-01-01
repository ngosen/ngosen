#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: LGPL-2.1-or-later
"""Regenerates the everyday words a tone key ends in BiAn from Vietnamese text on stdin.

    zcat forum-*.txt.gz | misc/gen-bian-everyday.py

The text is as for gen-bian-english-offers.py. Kept are the words BiAn types that have a tone and
make up at least PER_MILLION of a million words.
"""

import re
import sys
import unicodedata
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CODES = ROOT / "bamboo-rs/tests/corpus/bian-words.tsv"
OUT = ROOT / "bamboo-rs/src/engine/bian/everyday.txt"
# Rarer ones are mostly typed for another word: nobody means "bõ" by `box`.
PER_MILLION = 5
WORD = re.compile(r"[^\W\d_]+")
TONES = set("\u0300\u0301\u0303\u0309\u0323")


def has_tone(word: str) -> bool:
    return not TONES.isdisjoint(unicodedata.normalize("NFD", word))


def main() -> None:
    codes = CODES.read_text(encoding="utf-8").splitlines()
    typed = {line.split("\t")[1] for line in codes if "\t" in line}
    counts = Counter()
    for line in sys.stdin:
        counts.update(WORD.findall(unicodedata.normalize("NFC", line).lower()))
    least = counts.total() * PER_MILLION / 1_000_000
    kept = sorted(word for word in typed if has_tone(word) and counts[word] >= least)
    OUT.write_text("".join(f"{word}\n" for word in kept), encoding="utf-8")
    print(f"{len(kept)} words")


if __name__ == "__main__":
    main()
