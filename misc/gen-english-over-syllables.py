#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: LGPL-2.1-or-later
"""Regenerates five lists in bamboo-rs/src/engine from data/english-common.txt.

english-over-syllables.txt: words whose Telex keys compose a Vietnamese syllable with marks, yet
are far more often meant as the English word (`is` and í). A word goes in when English text uses
it at least MIN_ENGLISH times per million words, Vietnamese text uses the syllable fewer than
MAX_SYLLABLE times per million, and the word is at least RATIO times as frequent in its language
as the syllable is in its own.

english-after-english.txt: the other such words (`this` and thí) that English uses at least
AFTER_ENGLISH_RATIO times as often; they stay English only after an English word.

english-sure.txt: the words that count as English before those: used at least MIN_ENGLISH times
per million and SURE_RATIO times as often as Vietnamese text has the same letters. Words
Vietnamese text borrows (`app`, `game`) stay out: in forum posts a Vietnamese word follows them
about as often as an English one.

english-words-doubled.txt: words with a doubled letter that Telex shows as a shorter plain word
(`russia` as rusia), used at least MIN_DOUBLED times per million and RATIO times as often as the
shorter word, so nobody doubles the key to get that one.

teencode-also-english.txt: words data/english-common.txt lacks (`wifi`, `nasa`) that teencode mode
would change, used at least MIN_TEENCODE times per million. English wins where teencode writes a
word with the same keys (`kos` for kó): tapping the key that keeps a word as shown gets that one.

English counts are read from misc/english-word-counts.tsv; the Vietnamese counts come from
data/diacritics.timsen.

Pass --counts FILE to rewrite misc/english-word-counts.tsv from a full count of English text: a
`# docs N words M` line, then `word<TAB>count` lines.
"""

import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
COUNTS = ROOT / "misc/english-word-counts.tsv"
MIN_ENGLISH = 10
MAX_SYLLABLE = 10
RATIO = 30
AFTER_ENGLISH_RATIO = 3
SURE_RATIO = 10
MIN_DOUBLED = 1
MIN_TEENCODE = 0.1
# The table's counts of every syllable on the spelling list, added up.
VIETNAMESE_WORDS = 470_051_253
# Chat abbreviations keep their đ.
LEFT_OUT = {"dd", "dds"}
# Only Enter leaves these with marks (`dổ` for door). Few syllables go on from their keys, while a
# word such as raw would flash between ră and rắn, so no other is added for Enter alone.
BEFORE_ENTER = set("cons deer donors door down dust er ex harm loans or sins sofa".split())

# A user who edited the dictionary keeps a copy of an older list, whose syllables these words still
# compose (`pẻ` for per).
OLDER_LISTS = set("ore per term zoo".split())
OLDER_LISTS_DOUBLED = {"perry"}


def printed(test, tag, words):
    """The rows the ignored test `test` prints for `words`, each after `tag`."""
    with tempfile.NamedTemporaryFile("w", suffix=".txt") as file:
        file.write("\n".join(words) + "\n")
        file.flush()
        result = subprocess.run(
            ["cargo", "test", "--release", "--lib", test, "--", "--ignored", "--nocapture"],
            cwd=ROOT / "bamboo-rs",
            env={**os.environ, "NGOSEN_WORDS": file.name},
            text=True,
            capture_output=True,
            check=True,
        )
    # Single-threaded libtest prints its own status in front of the first row.
    rows = (line.partition(tag + "\t") for line in result.stdout.split("\n"))
    return [row.split("\t") for _, found, row in rows if found]


def syllables(words):
    """{word: (syllable, its count, the count of the word as spelled)}."""
    rows = {}
    for row in printed("print_syllable_counts", "SYLLABLE", words):
        word, syllable, count, plain, at_enter, enter_count = row
        if word in BEFORE_ENTER and syllable.isascii():
            syllable, count = at_enter, enter_count
        rows[word] = (syllable, float(count), float(plain))
    return rows


def also_english(total, counts, common):
    """The words of `counts` outside `common` that stay as typed until teencode mode is on."""
    often = [
        word
        for word, count in counts.items()
        if word not in common and word.isalpha() and count / total * 1e6 >= MIN_TEENCODE
    ]
    return sorted(word for (word,) in printed("print_teencode_changes", "TEENCODE", often))


def read_counts(path):
    lines = Path(path).read_text().split("\n")
    total = int(lines[0].split()[-1])
    return total, {w: int(c) for w, c in (line.split("\t") for line in lines[1:] if line)}


def shortened(word, shown):
    """Whether Telex took the doubled key of `word` for an undone tone."""
    return shown.isascii() and len(shown) < len(word) and re.search(r"(.)\1", word) is not None


def main():
    words = (ROOT / "data/english-common.txt").read_text().split()
    engine = ROOT / "bamboo-rs/src/engine"
    # The engine is built with these lists, and would show their words whole.
    (engine / "english-words-doubled.txt").write_text("")
    (engine / "teencode-also-english.txt").write_text("")
    shown = syllables(words)
    composed = {word for word, row in shown.items() if not row[0].isascii()}
    if "--counts" in sys.argv:
        total, counts = read_counts(sys.argv[sys.argv.index("--counts") + 1])
        doubled = {word: row[0] for word, row in shown.items() if shortened(word, row[0])}
        also = set(also_english(total, counts, set(words)))
        used = [
            word
            for word in sorted(set(shown) | set(doubled.values()) | also)
            if word in composed
            or word in also
            or word in doubled
            or word in doubled.values()
            or counts.get(word, 0) / total * 1e6 >= MIN_ENGLISH
        ]
        rows = [f"{word}\t{counts[word]}" for word in used if word in counts]
        COUNTS.write_text(f"# words {total}\n" + "\n".join(rows) + "\n")
    total, counts = read_counts(COUNTS)

    def per_million(count, words):
        return count / words * 1e6

    over, after, sure, doubled = [], [], [], []
    for word in sorted(shown):
        plain, syllable_count, plain_count = shown[word]
        english = per_million(counts.get(word, 0), total)
        often = counts.get(word, 0) >= RATIO * counts.get(plain, 0)
        if shortened(word, plain) and english >= MIN_DOUBLED and often:
            doubled.append(word)
        if english < MIN_ENGLISH or word in LEFT_OUT:
            continue
        if english >= SURE_RATIO * per_million(plain_count, VIETNAMESE_WORDS):
            sure.append(word)
        if word not in composed:
            continue
        syllable = per_million(syllable_count, VIETNAMESE_WORDS)
        if syllable < MAX_SYLLABLE and english >= RATIO * syllable:
            over.append(word)
        elif english >= AFTER_ENGLISH_RATIO * syllable:
            after.append(word)
    over = sorted(OLDER_LISTS.union(over))
    doubled = sorted(OLDER_LISTS_DOUBLED.union(doubled))
    also = also_english(total, counts, set(words))
    (engine / "teencode-also-english.txt").write_text("\n".join(also) + "\n")
    (engine / "english-over-syllables.txt").write_text("\n".join(over) + "\n")
    (engine / "english-after-english.txt").write_text("\n".join(after) + "\n")
    (engine / "english-sure.txt").write_text("\n".join(sure) + "\n")
    (engine / "english-words-doubled.txt").write_text("\n".join(doubled) + "\n")
    print(
        f"{len(over)} over syllables, {len(after)} after English, {len(sure)} sure, "
        f"{len(doubled)} doubled, {len(also)} also English"
    )


if __name__ == "__main__":
    main()
