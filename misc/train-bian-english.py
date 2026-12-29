#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: LGPL-2.1-or-later
"""Learns bamboo-rs/src/engine/bian/unlisted-english.weights, which tells an English word in no list
from Vietnamese typed with BiAn, from real text. Needs numpy, scipy and scikit-learn.

    misc/train-bian-english.py CODES TEXT [LAYOUT]

CODES: a directory with cap1.tsv, cap2.tsv and cap3.tsv, one per level, with a row for each code: its
word, its keys, and 1 where only a Space ends it or 0 where its last key does. The code people use
for a word comes first.
TEXT: Vietnamese text of FineWeb-2.
LAYOUT: the directory of a layout other than the standard one, such as short-reach.

Each run of words the scheme types without a Space counts as Vietnamese, and so do some with a slip
of the finger in the last word. A word without marks in no list, and each listed one, counts as
English. unlisted.rs adds up the weights.
"""

import random
import re
import sys
import unicodedata
from collections import Counter
from multiprocessing import get_context
from pathlib import Path

import numpy as np
from scipy.sparse import csr_matrix
from sklearn.linear_model import LogisticRegression

ROOT = Path(__file__).resolve().parent.parent
BIAN = ROOT / "bamboo-rs/src/engine/bian"
LEVELS = "123"
AZ = "abcdefghijklmnopqrstuvwxyz"
# These three as in unlisted.rs.
LETTERS = 28
CODES = 8192
MIN_LETTERS = 3
START, END = 26, 27
# Points for each unit of the regression, and the most one feature may weigh.
SCALE = 12
MOST = 60
WORD = re.compile(r"[^\W_]+")


def without_marks(word: str) -> str:
    letters = unicodedata.normalize("NFD", word.lower().replace("đ", "d"))
    return "".join(c for c in letters if not unicodedata.combining(c))


class Scheme:
    """What one level types."""

    def __init__(self, path: Path) -> None:
        rows = [line.split("\t") for line in path.read_text(encoding="utf-8").splitlines()]
        self.keys = {}
        for word, keys, space in rows:
            self.keys.setdefault(word, (keys, space == "1"))
        self.ends_itself = {keys for _, keys, space in rows if space == "0"}

    def split(self, word: str) -> list[str]:
        """The codes the letters of `word` would be."""
        codes, code = [], ""
        for letter in word:
            code += letter
            if code in self.ends_itself:
                codes.append(code)
                code = ""
        return [*codes, code] if code else codes


def runs(lines: list[str], scheme: Scheme) -> tuple[Counter, Counter]:
    """Vietnamese runs of codes, and words without marks, with how often each comes."""
    vietnamese, foreign = Counter(), Counter()
    for line in lines:
        found = list(WORD.finditer(line))
        marked = sum(not match[0].isascii() for match in found)
        if len(found) < 3 or marked * 5 < len(found):
            continue
        run = []
        for match, after in zip(found, [*found[1:], None], strict=True):
            word = match[0]
            lower, capitals = word.lower(), sum(c.isupper() for c in word)
            if lower in scheme.keys and (capitals == 0 or capitals == 1 and word[0].isupper()):
                keys, space = scheme.keys[lower]
                run.append(keys)
                if space or line[match.end() : after.start() if after else None] != " ":
                    vietnamese[" ".join(run)] += 1
                    run = []
                continue
            run = []
            shouted = capitals == len(word)
            if word.isascii() and word.isalpha() and len(word) >= MIN_LETTERS and not shouted:
                foreign[lower] += 1
    return vietnamese, foreign


def features(codes: list[str]) -> list[int]:
    letters = [START, START, *(AZ.index(c) for code in codes for c in code), END]
    trigrams = [
        (a * LETTERS + b) * LETTERS + c
        for a, b, c in zip(letters, letters[1:], letters[2:], strict=False)
    ]
    hashes = []
    for code in codes:
        value = 2166136261
        for byte in code.encode():
            value = (value ^ byte) * 16777619 & 0xFFFFFFFF
        hashes.append(LETTERS**3 + (value ^ value >> 15) % CODES)
    return trigrams + hashes


def slip(keys: str, rnd: random.Random) -> str:
    at, other = rnd.randrange(len(keys)), rnd.choice(AZ)
    start, end = keys[:at], keys[at:]
    return rnd.choice(
        [
            start + other + end[1:],
            start + other + end,
            start + end[1:],
            start + end[1::-1] + end[2:],
        ]
    )


def examples(job: tuple[Path, Path, str]) -> tuple[list[int], list[float], list[list[int]]]:
    codes, text, level = job
    scheme, rnd = Scheme(codes / f"cap{level}.tsv"), random.Random(int(level))
    unmarked = {without_marks(word) for word in scheme.keys}
    vietnamese, words = runs(text.read_text(encoding="utf-8").split("\n"), scheme)
    for name in ("english-common.txt", "keep-words.txt"):
        for word in (ROOT / "data" / name).read_text(encoding="utf-8").lower().split():
            if word.isascii() and word.isalpha() and len(word) >= MIN_LETTERS:
                words[word] += 1
    english = Counter()
    for word, count in words.items():
        if word not in unmarked:
            english[" ".join(scheme.split(word))] += count
    other = Counter()
    for run, count in vietnamese.items():
        if count == 1 and rnd.random() < 0.6:
            continue
        count = 2.5 if count == 1 else count
        keys = run.split()
        for first in range(len(keys) - 1):
            other[" ".join(keys[first:])] += count
        if len(keys) > 1 and rnd.random() < 0.3 and (slipped := slip(keys[-1], rnd)):
            other[" ".join([*keys[:-1], *scheme.split(slipped)])] += 0.1 * count
    labels, weights, rows = [], [], []
    for label, counts, power in ((1, english, 0.5), (0, other, 0.75)):
        total = sum(count**power for count in counts.values())
        for run, count in counts.items():
            labels.append(label)
            weights.append(1e6 * count**power / total)
            rows.append(features(run.split()))
    return labels, weights, rows


def main() -> None:
    if len(sys.argv) not in (3, 4):
        sys.exit(__doc__)
    codes, text = map(Path, sys.argv[1:3])
    with get_context("fork").Pool(len(LEVELS)) as pool:
        parts = pool.map(examples, [(codes, text, level) for level in LEVELS])
    labels, weights, rows = (sum((part[i] for part in parts), []) for i in range(3))
    starts = np.cumsum([0, *map(len, rows)])
    columns = np.fromiter((index for row in rows for index in row), np.int32, starts[-1])
    size = LETTERS**3 + CODES
    matrix = csr_matrix((np.ones(len(columns)), columns, starts), shape=(len(rows), size))
    model = LogisticRegression(C=0.3, max_iter=150).fit(matrix, labels, sample_weight=weights)
    points = np.round(np.append(model.coef_[0], model.intercept_) * SCALE)
    out = BIAN.joinpath(*sys.argv[3:], "unlisted-english.weights")
    out.write_bytes(np.clip(points, -MOST, MOST).astype(np.int8).tobytes())
    print(f"{int((points != 0).sum())} weights of {size + 1} count, from {len(rows)} examples")


if __name__ == "__main__":
    main()
