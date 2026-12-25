#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: LGPL-2.1-or-later
"""Regenerates data/english-common.txt and data/keep-words.txt.

    misc/gen-english-common.py MWORDS COUNTS.tsv SHARES.tsv

MWORDS: the directory in mwords.tar.Z (sha256
16058bd4d31271e351719073c6758906538ec74ac6b25f8fe65d08182469a3bb), Grady Ward's Moby Words, which he
put in the public domain in 1996:
https://web.archive.org/web/20060527013227/http://www.dcs.shef.ac.uk/research/ilash/Moby/mwords.tar.Z
COUNTS.tsv: what misc/count-english.py writes. SHARES.tsv is written for the --counts option of
misc/gen-english-over-syllables.py.

english-common.txt: the Moby words and names English text uses, regular forms of them that Moby
lacks (`websites`, `organisations`), other names often written and misc/english-words-written.txt.
The engine shows keys that start one of these as typed, so a rare word there could hide a Vietnamese
one being typed. A Vietnamese syllable without its marks (`sao`), or what a slip makes of its keys,
goes in only as an everyday word.
keep-words.txt: rarer words, names and abbreviations counted there, and
misc/keep-words-written.txt. Only the whole word matters there.
Run misc/gen-english-over-syllables.py --counts SHARES.tsv and misc/gen-english-words.py afterwards.
"""

import re
import sys
import unicodedata
from importlib import import_module
from pathlib import Path
from string import ascii_lowercase
from typing import NamedTuple

ROOT = Path(__file__).resolve().parent.parent
WORDS = ["74550com.mon", "113809of.fic", "4160offi.cia", "354984si.ngl"]
# The words the crossword players of the United States and Canada accept, with no foreign ones.
PLAIN_WORDS = "113809of.fic"
NAMES = ["21986na.mes", "3897male.nam", "4946fema.len", "10196pla.ces"]
# Uses in both texts together, some 760 million words. The keys of a short word are often a slip in a
# Vietnamese one (`cso` for có), which a word listed here would keep from being fixed.
SHORT = 5
MIN_COMMON = {True: 200, False: 20}
MIN_NAME = {True: 1000, False: 25}
MIN_NEW_NAME = {True: 2500, False: 400}
MIN_KEPT = {True: 60, False: 3}
MIN_KEPT_NAME = 200
MIN_NEW_KEPT = {True: 4000, False: 1000}
MIN_FORM = 80
MIN_PART = 2000
# For the letters of a Vietnamese syllable; a name also for its Telex keys.
MIN_SYLLABLE = 300
MIN_SYLLABLE_NAME = 4000
# For a word one slip away from the keys of a Vietnamese one.
MIN_NEAR = 200
MIN_NEAR_NAME = 2500
MIN_NEAR_KEPT = 5000
MIN_COUNTED = 0.05
# Both texts name people and places more often than most writing does.
NAME_WEIGHT = 2

BRITISH = re.compile("our|tre|is|ys|ll|ogue|ence|ae|oe|mme")
AMERICAN = dict(our="or", tre="ter", **{"is": "iz"}, ys="yz", ll="l", ogue="og", ence="ense")
AMERICAN.update(ae="e", oe="e", mme="m")
ENDINGS = """s: es: ies:y ed: ed:e ing: ing:e er: er:e ers: ers:e ly: ness: able: able:e ization:ize
    isation:ize ise:ize men:man""".split()
PREFIXES = """anti auto bio co counter cyber dis eco electro geo hyper inter macro mega micro mini mis multi neuro
    non out over post pre pro re self semi sub super trans ultra un under""".split()
# Foreign words, abbreviations and page markup.
NOT_ENGLISH = set(
    """altre ay bois cellpadding cellspacing cohors contre cordones cuarenta cuarta cuartel cuartilla cuartillo cuarto distans fra guitares laevis multiforme objets
    onlyinclude plainrowheaders postea prefrontals prog repens scaber sem sicles undocs""".split()
)


class Uses(NamedTuple):
    """Uses in lower case, with only the first letter a capital and all in capitals."""

    lower: int = 0
    title: int = 0
    upper: int = 0


def read_moby(directory):
    """The words of the Moby lists in lower case, then its names."""
    words, names = set(), set()
    for name in WORDS + NAMES:
        for line in (directory / name).read_text(encoding="latin-1").splitlines():
            word = line.strip()
            if len(word) < 2 or not (word.isascii() and word.isalpha()):
                continue
            if word.islower() and name in WORDS:
                words.add(word)
            elif word[1:].islower():
                names.add(word.lower())
    return words, names


def read_counts(path):
    """The words of each text, then {word: (uses in Wikipedia, uses in everyday text)}."""
    lines = Path(path).read_text().splitlines()
    totals = [int(n) for n in lines[0].split()[2::2]]
    rows = (line.split("\t") for line in lines[1:])
    return totals, {word: (Uses(*map(int, n[:3])), Uses(*map(int, n[3:]))) for word, *n in rows}


def is_regular_form(word, known, frequent):
    for ending in ENDINGS:
        added, replaced = ending.split(":")
        stem = word.removesuffix(added) + replaced
        if word.endswith(added) and len(stem) > 3 and stem in known:
            return True
    for match in BRITISH.finditer(word) if len(word) > 4 else ():
        if word[: match.start()] + AMERICAN[match[0]] + word[match.end() :] in known:
            return True
    for prefix in PREFIXES:
        if word.startswith(prefix) and len(word) > len(prefix) + 3 and word[len(prefix) :] in known:
            return True
    return any(word[:i] in frequent and word[i:] in frequent for i in range(3, len(word) - 2))


def regular_forms(counts, words):
    known = {word for word in words if len(word) > 2 and counts.get(word, Uses()).lower >= 20}
    frequent = {word for word in known if counts[word].lower >= MIN_PART}
    return {
        word
        for word, uses in counts.items()
        if word not in words
        and word not in NOT_ENGLISH
        and len(word) > 4
        and uses.lower >= MIN_FORM
        and uses.lower >= uses.title + uses.upper
        and is_regular_form(word, known, frequent)
    }


def vietnamese_letters():
    """The syllables of the spelling list without their marks."""
    text = (ROOT / "data/dictionaries/vietnamese.cm.dict").read_text().lower().replace("đ", "d")
    letters = unicodedata.normalize("NFD", text)
    return set("".join(c for c in letters if not unicodedata.combining(c)).split())


def beside(key):
    """The keys around `key`."""
    rows = ["qwertyuiop", "asdfghjkl", "zxcvbnm"]
    y = next(y for y, row in enumerate(rows) if key in row)
    x = rows[y].index(key)
    around = [(y, x - 1), (y, x + 1), (y - 1, x), (y - 1, x + 1), (y + 1, x - 1), (y + 1, x)]
    return [rows[y][x] for y, x in around if 0 <= y < 3 and 0 <= x < len(rows[y])]


def vietnamese_keys():
    """The Telex keys of each syllable of the spelling list, with the tone last and after each vowel."""
    telex = import_module("check-word-endings").telex
    typed = set()
    for word in (ROOT / "data/dictionaries/vietnamese.cm.dict").read_text().split():
        if not (found := telex(word)):
            continue
        letters, tone = "".join(found[0]).replace("uwow", "uow"), found[1]
        ends = [i + 1 for i, letter in enumerate(letters) if tone and letter in "aeiouyw"]
        typed |= {letters[:end] + tone + letters[end:] for end in [*ends, len(letters)]}
    return typed


def slips_in(typed):
    """What one slip makes of the keys in `typed`: a key missing, doubled, swapped with the next or
    hit together with or instead of one beside it."""
    slips = set()
    for keys in typed:
        for i, key in enumerate(keys):
            before, after = keys[:i], keys[i + 1 :]
            slips |= {
                before + after,
                before + key + key + after,
                before + after[:1] + key + after[1:],
            }
            for other in beside(key):
                slips |= {
                    before + other + after,
                    before + other + key + after,
                    before + key + other + after,
                }
    return slips


def write_counts(path, totals, counts, known):
    """Uses per 1000 million words in the text that has more: everyday words are rare in an
    encyclopedia, and its subjects are rare in everyday text."""
    rows = []
    for word, texts in sorted(counts.items()):
        share = max(
            (uses.lower * (word in known) + (uses.title + uses.upper) / NAME_WEIGHT) / total
            for uses, total in zip(texts, totals)
        )
        if share * 1e6 >= MIN_COUNTED:
            rows.append(f"{word}\t{round(share * 1e9)}\n")
    Path(path).write_text(f"# words {10**9}\n" + "".join(rows))


def write_list(name, words):
    (ROOT / "data" / name).write_text("".join(f"{word}\n" for word in sorted(words)))
    print(f"{name}: {len(words)} words")


def main():
    moby, counted, shares = sys.argv[1:]
    words, names = read_moby(Path(moby))
    totals, texts = read_counts(counted)
    counts = {word: Uses(*map(sum, zip(*both))) for word, both in texts.items()}
    written = set((ROOT / "misc/english-words-written.txt").read_text().split())
    kept = set()

    common = regular_forms(counts, words)
    for word, uses in counts.items():
        if word in NOT_ENGLISH:
            continue
        short = len(word) <= SHORT
        if (
            word in words
            and uses.lower >= MIN_COMMON[short]
            or word in names
            and uses.title >= MIN_NAME[short]
            or uses.title >= MIN_NEW_NAME[short]
            and uses.title > uses.upper
            and len(word) > 3
        ):
            common.add(word)
        if (
            word in words
            and sum(uses) >= MIN_KEPT[short]
            or word in names
            and sum(uses) >= MIN_KEPT_NAME
            or sum(uses) >= MIN_NEW_KEPT[short]
        ):
            kept.add(word)
    plain = set((Path(moby) / PLAIN_WORDS).read_text().split())
    letters, typed = vietnamese_letters(), vietnamese_keys()
    slips = slips_in(typed)
    # Two letters are mostly abbreviations; the words are written by hand.
    common = {word for word in common if len(word) > 2}
    for word in common | kept:
        uses = counts.get(word, Uses())
        if word in letters:
            everyday = word in plain and uses.lower >= MIN_SYLLABLE
            named = uses.title >= MIN_SYLLABLE_NAME
        elif word in typed:
            everyday = word in plain and uses.lower >= MIN_COMMON[False]
            named = uses.title >= MIN_SYLLABLE_NAME
        elif word in slips or len(word) < 3:
            everyday = word in words and uses.lower >= MIN_NEAR and len(word) > 2
            named = uses.title >= MIN_NEAR_NAME
        else:
            continue
        if not everyday and not (named and word in names):
            common.discard(word)
            if word in letters or word in typed or sum(uses) < MIN_NEAR_KEPT:
                kept.discard(word)
        elif everyday:
            common.add(word)
    whole = set((ROOT / "misc/keep-words-written.txt").read_text().split())
    common = common - whole | written
    kept |= whole | set(ascii_lowercase)
    write_list("english-common.txt", common)
    write_list("keep-words.txt", kept - common)
    write_counts(shares, totals, texts, words | common)


if __name__ == "__main__":
    main()
