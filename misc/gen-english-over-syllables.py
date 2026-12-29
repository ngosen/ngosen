#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: LGPL-2.1-or-later
"""Regenerates six lists in bamboo-rs/src/engine, most of them from data/english-common.txt.

english-over-syllables.txt: words whose Telex keys compose a Vietnamese syllable with marks, yet
are far more often meant as the English word (`is` and í). A word goes in when English text uses
it at least MIN_ENGLISH times per million words, Vietnamese text uses the syllable fewer than
MAX_SYLLABLE times per million, and the word is at least RATIO times as frequent in its language
as the syllable is in its own.

names-over-syllables.txt: words of any language that Vietnamese text writes with a capital inside a
sentence at least MIN_NAME times per million and NAME_RATIO times as often as the syllable their
keys compose (`Mary` and Mảy).

english-after-english.txt: the other such words (`this` and thí) that English uses at least
AFTER_ENGLISH_RATIO times as often, and SYLLABLE_FIRST; they stay English only after an English word.

english-sure.txt: the words that count as English before those: used at least MIN_SURE times
per million and SURE_RATIO times as often as Vietnamese text has the same letters, or in
ADDED_SURE. Other words
Vietnamese text borrows (`app`, `game`) stay out: in forum posts a Vietnamese word follows them
about as often as an English one.

english-words-doubled.txt: words with a doubled letter that Telex shows as a shorter plain word
(`russia` as rusia), used at least MIN_DOUBLED times per million and DOUBLED_RATIO times as often as the
shorter word, so nobody doubles the key to get that one.

kept-words-undoubled.txt: words of data/keep-words.txt with a doubled letter that Telex shows as a
word of data/english-common.txt used at least MIN_UNDOUBLED times per million (`casse` as case), so
the key was doubled to get that one.

teencode-also-english.txt: words data/english-common.txt lacks (`wifi`, `nasa`) that teencode mode
would change, used at least MIN_TEENCODE times per million. English wins where teencode writes a
word with the same keys (`kos` for kó): tapping the key that keeps a word as shown gets that one.

English counts are read from misc/english-word-counts.tsv; the Vietnamese counts come from
data/diacritics.timsen, and how often each word has a capital from misc/capital-shares.tsv.

The engine asked here is built with the lists of misc/gen-english-words.py, and the other way round:
run both again until nothing changes.

Pass --counts FILE to rewrite misc/english-word-counts.tsv from the SHARES.tsv that
misc/gen-english-common.py writes: a `# words M` line, then `word<TAB>count` lines. Pass --capitals FILE to rewrite
misc/capital-shares.tsv from the extras file of a Tim Sen release.
"""

import math
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
COUNTS = ROOT / "misc/english-word-counts.tsv"
CAPITALS = ROOT / "misc/capital-shares.tsv"
MIN_ENGLISH = 10
MIN_SURE = 2
MAX_SYLLABLE = 10
RATIO = 30
AFTER_ENGLISH_RATIO = 3
SURE_RATIO = 10
MIN_NAME = 0.5
NAME_RATIO = 3
MIN_DOUBLED = 1
DOUBLED_RATIO = 10
MIN_UNDOUBLED = 2
MIN_TEENCODE = 0.1
# The table's counts of every syllable on the spelling list, added up.
VIETNAMESE_WORDS = 470_051_253
# Chat abbreviations keep their đ, and the others are French, Spanish or German.
LEFT_OUT = {"dd", "dds"} | set("der des dos es est les los sur".split())
# Typed in everyday Vietnamese text more often than the counts say.
ADDED_AFTER_ENGLISH = set(
    "chair chairs cons his ins keen kits lots mix moms noon tens this tops torn".split()
)
# An encyclopedia writes these far more than people do, over everyday syllables (`rớ` for rows, `rề`
# for reef).
ONLY_AFTER_ENGLISH = {"reef", "rows", "sins"}
# Vietnamese text has the English word at most twice as often as the syllable, so the syllable comes
# first. Left out: words whose keys are not how the syllable is typed (`refers` for rế), and `room`, which
# news and forum posts borrow (`hết room`).
SYLLABLE_FIRST = set("choir cost horn keen keeps meets nor now pas runs see seen sons tree".split())
# Everyday words that Vietnamese text borrows (`check hàng`), yet what follows them as English is still
# English: an encyclopedia uses them less than people do.
ADDED_SURE = set(
    """add ads adventure affiliate am apps baby ball banking bank bit birthday bonus boost brand build burn check chocolate
    christ christmas classic cream custom dark data digital document dollar electronic enterprise feet
    filter foundation frame full fun gap gas gear girls global grab graphics guide hit hosting install item jesus
    jobs join jump key kick lab legacy live lord lucky maker manual math media monitor movie network news page
    panel pet phone photos play plug pocket podcast posts premium project rain real resource retrieved roll
    romance sale search share sheet shift show site skin soft solid spring stock storage store sunday tech
    template thank touch transaction trend ultimate updated virtual wake wall watch weekly wood woods workshop
    blogging brokers checkout coupon coupons creamy crypto cryptocurrency cyber dr flooring heater homeowners lastly
    lawmakers lender lenders luckily medicare moms mr mrs notifications quilt referral seamless shoppers thankfully
    tray tweets vet warranty waterproof workout""".split()
)
# Only Enter leaves these with marks (`dổ` for door). Few syllables go on from their keys, while a
# word such as raw would flash between ră and rắn, so no other is added for Enter alone.
BEFORE_ENTER = set("cons deer donors door down dust er ex harm loans or sins sofa".split())

# Rơ begins names of Gia Rai families (Rơ Châm).
NOT_NAMES = {"row"}
# Vietnamese text borrows these and hardly has their syllables on their own: hổn is nearly always the
# hổn hển that the words before tell apart.
BORROWED = set("donors honor lisa pest reset sofa tips virus visa".split())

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


def read_capitals(path):
    """The share of a word nobody listed, then {word: share}."""
    lines = Path(path).read_text().split("\n")
    default = float(lines[0].split()[-1])
    return default, {w: float(s) for w, s in (line.split("\t") for line in lines[1:] if line)}


def write_capitals(extras):
    """Keeps the capitals section of `extras`, which holds logarithms, for words composing marks."""
    lines = iter(Path(extras).read_text().split("\n"))
    size, default = next(line.split()[1:] for line in lines if line.startswith("capitals "))
    shares = dict(next(lines).split("\t") for _ in range(int(size)))
    letters = [word for word in shares if word.isascii() and word.isalpha() and len(word) > 2]
    composed = {word: row[0] for word, row in syllables(letters).items() if not row[0].isascii()}
    kept = sorted((composed.keys() | composed.values()) & shares.keys())
    rows = [f"{word}\t{math.exp(float(shares[word])):.4f}" for word in kept]
    CAPITALS.write_text("\n".join([f"# unlisted {math.exp(float(default)):.4f}", *rows]) + "\n")


def names_over_syllables():
    unlisted, shares = read_capitals(CAPITALS)
    names = []
    for word, (syllable, count, plain_count) in syllables(filter(str.isascii, shares)).items():
        name = plain_count * shares[word] / VIETNAMESE_WORDS * 1e6
        other = count * shares.get(syllable, unlisted) / VIETNAMESE_WORDS * 1e6
        # A mark on part of a longer word (`Bóna` from Bosna) makes no syllable.
        if not count or word in NOT_NAMES:
            continue
        if name >= MIN_NAME and name >= NAME_RATIO * other:
            names.append(word)
    return names


def shortened(word, shown):
    """Whether Telex took the doubled key of `word` for an undone tone."""
    return shown.isascii() and len(shown) < len(word) and re.search(r"(.)\1", word) is not None


def undoubled(total, counts, common):
    """The kept words nobody means when a doubled key shows a common word instead."""
    kept = [w for w in (ROOT / "data/keep-words.txt").read_text().split() if re.search(r"(.)\1", w)]
    return sorted(
        word
        for word, plain in printed("print_shortened_kept_words", "SHORTENED", kept)
        # `aaa` is typed for itself.
        if shortened(word, plain)
        and len(plain) > 2
        and word.isascii()
        and plain in common
        and counts.get(plain, 0) / total * 1e6 >= MIN_UNDOUBLED
    )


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
            or counts.get(word, 0) / total * 1e6 >= MIN_SURE
        ]
        rows = [f"{word}\t{counts[word]}" for word in used if word in counts]
        COUNTS.write_text(f"# words {total}\n" + "\n".join(rows) + "\n")
    total, counts = read_counts(COUNTS)
    if "--capitals" in sys.argv:
        write_capitals(sys.argv[sys.argv.index("--capitals") + 1])

    def per_million(count, words):
        return count / words * 1e6

    over, after, sure, doubled = [], [], [], []
    for word in sorted(shown):
        plain, syllable_count, plain_count = shown[word]
        english = per_million(counts.get(word, 0), total)
        often = counts.get(word, 0) >= DOUBLED_RATIO * counts.get(plain, 0)
        if shortened(word, plain) and english >= MIN_DOUBLED and often:
            doubled.append(word)
        if word in LEFT_OUT:
            continue
        if english >= max(MIN_SURE, SURE_RATIO * per_million(plain_count, VIETNAMESE_WORDS)):
            sure.append(word)
        if (
            word not in composed
            or english < MIN_ENGLISH
            and word not in BORROWED | ADDED_AFTER_ENGLISH | SYLLABLE_FIRST
        ):
            continue
        syllable = per_million(syllable_count, VIETNAMESE_WORDS)
        if word in ONLY_AFTER_ENGLISH | SYLLABLE_FIRST:
            after.append(word)
        elif word in BORROWED or syllable < MAX_SYLLABLE and english >= RATIO * syllable:
            over.append(word)
        elif word in ADDED_AFTER_ENGLISH or english >= AFTER_ENGLISH_RATIO * syllable:
            after.append(word)
    over = sorted(OLDER_LISTS.union(over))
    sure = sorted(ADDED_SURE.union(sure))
    names = sorted(set(names_over_syllables()) - set(over))
    doubled = sorted(OLDER_LISTS_DOUBLED.union(doubled))
    also = also_english(total, counts, set(words))
    rare = undoubled(total, counts, set(words))
    (engine / "kept-words-undoubled.txt").write_text("\n".join(rare) + "\n")
    (engine / "teencode-also-english.txt").write_text("\n".join(also) + "\n")
    (engine / "english-over-syllables.txt").write_text("\n".join(over) + "\n")
    (engine / "names-over-syllables.txt").write_text("\n".join(names) + "\n")
    (engine / "english-after-english.txt").write_text("\n".join(after) + "\n")
    (engine / "english-sure.txt").write_text("\n".join(sure) + "\n")
    (engine / "english-words-doubled.txt").write_text("\n".join(doubled) + "\n")
    print(
        f"{len(over)} over syllables, {len(names)} names, {len(after)} after English, {len(sure)} sure, "
        f"{len(doubled)} doubled, {len(also)} also English, "
        f"{len(rare)} undoubled"
    )


if __name__ == "__main__":
    main()
