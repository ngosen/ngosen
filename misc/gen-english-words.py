#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: LGPL-2.1-or-later
"""Regenerates bamboo-rs/src/engine/english-words.txt, english-words-shorter-capitalized.txt,
english-retone-lookalikes.txt and english-mark-lookalikes.txt from data/english-common.txt.

    misc/gen-english-words.py MWORDS COUNTS.tsv

Both arguments are those of misc/gen-english-common.py, here to tell names from words.

A word goes in english-words.txt when Telex keys turn it into plain letters that differ from the
keys. People also double a key on purpose to undo a tone (`tesst` for "test"), so a word is left out when
it has a doubled letter and what Telex shows is an English word about as common.
"""

import os
import re
import subprocess
import sys
import tempfile
from importlib import import_module
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
# Typed on purpose: `sus` takes a tone, so `suss` is how people get it.
LEFT_OUT = {"suss"}
# Rare or French words whose keys are those of biến, liết, tiến and yết.
NOT_MARK_LOOKALIKES = {"biens", "liest", "tiens", "yest"}
# How often a name such as Barack has to appear for `Barrack` to become it.
MIN_SHORTER_NAME = 2500
# `les` is listed too, but whoever types `less` means that.
MORE_COMMON = 3
# An older spelling list, kept by users who edited the dictionary, still has the `ẻh` it composes.
OLDER_LISTS = {"ehr"}
# `pas` is in the dictionary, but nobody types `pass` to get it. `of` stays as typed, so nobody has to
# double its f.
ALWAYS_IN = {"off", "pass"}


def printed_by_test(test, tag, words, release=False):
    """The tab-separated rows an ignored test in bamboo-rs prints for `words`."""
    with tempfile.NamedTemporaryFile("w", suffix=".txt") as file:
        file.write("\n".join(words) + "\n")
        file.flush()
        result = subprocess.run(
            ["cargo", "test", *(["--release"] if release else []), "--lib", test]
            + ["--", "--ignored", "--nocapture"],
            cwd=ROOT / "bamboo-rs",
            env={**os.environ, "NGOSEN_WORDS": file.name},
            text=True,
            capture_output=True,
            check=True,
        )
    # Single-threaded libtest prints its own status in front of the first row.
    tag += "\t"
    return [line.partition(tag)[2].split("\t") for line in result.stdout.split("\n") if tag in line]


def shown_by_engine(words):
    return printed_by_test("print_shown_words", "SHOWN", words)


def retone_lookalikes(words):
    """English words a space would turn into a Vietnamese word with its tone changed, like `parts`
    into pát."""
    # Typing each word several times over is slow without optimizations.
    ending = [word for word in words if word[-1] in "sfrxj"]
    found = printed_by_test("print_retone_lookalikes", "LOOKALIKE", ending, release=True)
    path = ROOT / "bamboo-rs/src/engine/english-retone-lookalikes.txt"
    listed = sorted(OLDER_LISTS.union(word for word, _ in found))
    path.write_text("".join(f"{word}\n" for word in listed))
    for word, retoned in found:
        print(f"  {word}\t{retoned}")
    print(f"{len(found)} words typed like a retoned Vietnamese word")


def mark_lookalikes(words):
    """English words a space would give the ê, â, ơ or ư of their rime, like `hues` into huế."""
    found = printed_by_test("print_mark_lookalikes", "LOOKALIKE", words, release=True)
    path = ROOT / "bamboo-rs/src/engine/english-mark-lookalikes.txt"
    path.write_text("".join(f"{word}\n" for word, _ in found))
    for word, marked in found:
        print(f"  {word}\t{marked}")
    print(f"{len(found)} words typed like a Vietnamese word without its marks")


def main():
    moby, counted = sys.argv[1:]
    lists = import_module("gen-english-common")
    spelled, names = lists.read_moby(Path(moby))
    texts = lists.read_counts(counted)[1]
    uses = {word: lists.Uses(*map(sum, zip(*both))) for word, both in texts.items()}
    common = (ROOT / "data/english-common.txt").read_text().split()
    # A name typed in lower case is rare, so the names alone do not count as words here.
    words = [word for word in common if len(word) > 2 and (word in spelled or word not in names)]
    listed = set(words)

    def meant(word, shown):
        """Whether `word` is worth keeping though its doubled letter could undo a tone."""
        often = MORE_COMMON * uses.get(shown, lists.Uses()).lower
        return shown not in listed or uses.get(word, lists.Uses()).lower >= often

    def shorter_name(word, shown):
        often = max(MIN_SHORTER_NAME, uses.get(word, lists.Uses()).title)
        return uses.get(shown, lists.Uses()).title > often

    changed = [(w, s) for w, s in shown_by_engine(words) if w != s and s.isascii()]
    doubled = re.compile(r"(.)\1")
    kept = [
        word
        for word, shown in changed
        if word in ALWAYS_IN
        or word not in LEFT_OUT
        and len(word) > 3
        and (not doubled.search(word) or meant(word, shown))
    ]
    shown_of = dict(changed)
    shorter = [
        word
        for word in kept
        if word not in ALWAYS_IN and doubled.search(word) and shorter_name(word, shown_of[word])
    ]
    engine = ROOT / "bamboo-rs/src/engine"
    (engine / "english-words.txt").write_text("\n".join(kept) + "\n")
    (engine / "english-words-shorter-capitalized.txt").write_text("\n".join(shorter) + "\n")
    print(f"{len(kept)} words, {len(shorter)} shorter when capitalized")
    # data/english-common.txt leaves out rare words that look like slips, but these lists only keep a
    # Space from changing the word.
    known = {
        word for word in spelled if uses.get(word, lists.Uses()).lower >= lists.MIN_COMMON[False]
    }
    known.update((ROOT / "misc/keep-words-written.txt").read_text().split())
    retone_lookalikes(sorted(known.union(words)))
    mark_lookalikes(sorted(known.union(common) - NOT_MARK_LOOKALIKES))


if __name__ == "__main__":
    main()
