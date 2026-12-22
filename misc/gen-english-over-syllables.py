#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: LGPL-2.1-or-later
"""Regenerates bamboo-rs/src/engine/english-over-syllables.txt: words of data/english-common.txt
whose Telex keys compose a Vietnamese syllable with marks, yet are far more often meant as the
English word (`is` and í).

A word goes in when English text uses it at least MIN_ENGLISH times per million words, Vietnamese
text uses the syllable fewer than MAX_SYLLABLE times per million, and the word is at least RATIO
times as frequent in its language as the syllable is in its own. English counts are read from
misc/english-word-counts.tsv; the syllable counts come from data/diacritics.timsen.

Pass --counts FILE to rewrite misc/english-word-counts.tsv from a full count of English text: a
`# docs N words M` line, then `word<TAB>count` lines.
"""

import os
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
COUNTS = ROOT / "misc/english-word-counts.tsv"
MIN_ENGLISH = 10
MAX_SYLLABLE = 10
RATIO = 30
# The table's counts of every syllable on the spelling list, added up.
VIETNAMESE_WORDS = 470_051_253
# Chat abbreviations keep their đ.
LEFT_OUT = {"dd", "dds"}


def syllables(words):
    """{word: (syllable, count)} for the words whose keys compose a syllable with marks."""
    with tempfile.NamedTemporaryFile("w", suffix=".txt") as file:
        file.write("\n".join(words) + "\n")
        file.flush()
        result = subprocess.run(
            ["cargo", "test", "--release", "--lib", "print_syllable_counts"]
            + ["--", "--ignored", "--nocapture"],
            cwd=ROOT / "bamboo-rs",
            env={**os.environ, "NGOSEN_WORDS": file.name},
            text=True,
            capture_output=True,
            check=True,
        )
    rows = {}
    for line in result.stdout.split("\n"):
        # Single-threaded libtest prints its own status in front of the first row.
        _, tag, row = line.partition("SYLLABLE\t")
        if tag:
            word, syllable, count = row.split("\t")
            if not syllable.isascii():
                rows[word] = (syllable, float(count))
    return rows


def read_counts(path):
    lines = Path(path).read_text().split("\n")
    total = int(lines[0].split()[-1])
    return total, {w: int(c) for w, c in (line.split("\t") for line in lines[1:] if line)}


def main():
    words = (ROOT / "data/english-common.txt").read_text().split()
    composed = syllables(words)
    if "--counts" in sys.argv:
        total, counts = read_counts(sys.argv[sys.argv.index("--counts") + 1])
        rows = [f"{word}\t{counts[word]}" for word in sorted(composed) if word in counts]
        COUNTS.write_text(f"# words {total}\n" + "\n".join(rows) + "\n")
    total, counts = read_counts(COUNTS)
    kept = []
    for word, (_, syllable_count) in sorted(composed.items()):
        english = counts.get(word, 0) / total * 1e6
        syllable = syllable_count / VIETNAMESE_WORDS * 1e6
        if (
            word not in LEFT_OUT
            and english >= MIN_ENGLISH
            and syllable < MAX_SYLLABLE
            and english >= RATIO * syllable
        ):
            kept.append(word)
    (ROOT / "bamboo-rs/src/engine/english-over-syllables.txt").write_text("\n".join(kept) + "\n")
    print(f"{len(kept)} of {len(composed)} words that compose a syllable with marks")


if __name__ == "__main__":
    main()
