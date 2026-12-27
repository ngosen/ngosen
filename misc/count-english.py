#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: LGPL-2.1-or-later
"""Counts the words of English text for misc/gen-english-common.py.

    misc/count-english.py OUT.tsv HELD-OUT.txt WIKIPEDIA.parquet... SISTER.xml...

WIKIPEDIA.parquet: parts 00000, 00008, 00016, 00024, 00032 and 00040 of 20231101.en in
https://huggingface.co/datasets/wikimedia/wikipedia at b04c8d1ceb2f5cd4588862100d08de323dccfbaa.
SISTER.xml: pages-articles of 2026-12-01 from https://dumps.wikimedia.org, unpacked, for the everyday
words an encyclopedia hardly uses (`please`, `sorry`): enwikiquote, enwikivoyage and enwikibooks.
All of it is CC BY-SA 4.0. Needs pyarrow.

HELD-OUT.txt gets articles the counts leave out, one a line, to measure the lists on.
OUT.tsv starts with `# wikipedia N everyday M`, the words read, then has one row for each word: its
uses in Wikipedia in lower case, with only the first letter a capital and all in capitals, then the
same for the sister projects. A capital that starts a sentence is not counted.
"""

import html
import mmap
import multiprocessing
import re
import sys
import zlib
from collections import Counter
from pathlib import Path

SENTENCE = re.compile(r"[.!?\n]+")
WORD = re.compile(r"[^\W_]+(?:['’][^\W\d_]+)*")
POSSESSIVE = re.compile(r"['’]s$")
NOT_TEXT = re.compile(
    r"<!--.*?-->|<(ref|math|pre|source|syntaxhighlight|nowiki|gallery|code)\b[^>]*?(/>|>.*?</\1>)"
    r"|<[^>]*>|^\{\|[^\n]*|^\|-[^\n]*|https?://\S+|\[\[(File|Image|Category|[a-z-]+):[^\]|]*"
    r"|\b[\w-]+\s*=\s*\"[^\"\n]*\"|\b(rowspan|colspan|width|align|valign|style|class|scope)\s*=\s*[\w%#-]+"
    r"|\|\s*(thumb|thumbnail|frame|frameless|border|left|right|center|none|upright|\d*x?\d+px)\s*(?=[|\]])",
    re.S | re.M,
)
# Listings of Wikivoyage keep their text in templates, so only names are dropped.
TEMPLATE_NAMES = re.compile(r"\{\{[^|{}]*|\|\s*\w+\s*=")
# These stand inside a sentence, where a capital still marks a name.
INLINE = re.compile(r"\[\[[^|\]]*\||'{2,}|&\w+;")
PAGE_TEXT = re.compile(r"<ns>0</ns>.*?<text[^>]*>(.*?)</text>", re.S)
JOBS_A_FILE = 20
MIN_USES = 3


def held_out(article):
    return zlib.crc32(article.encode()) % 100 == 7


def words_of(sentence):
    return [POSSESSIVE.sub("", word) for word in WORD.findall(sentence)]


def count_words(texts):
    lower, title, upper, total = Counter(), Counter(), Counter(), 0
    for text in texts:
        for sentence in SENTENCE.split(text):
            words = words_of(sentence)
            total += len(words)
            for i, word in enumerate(words):
                if not (word.isascii() and word.isalpha()):
                    continue
                if word.islower():
                    lower[word] += 1
                elif i and len(word) > 1 and word.isupper():
                    upper[word.lower()] += 1
                elif i and word[1:].islower():
                    title[word.lower()] += 1
    return [lower, title, upper], total


def count_articles(job):
    import pyarrow.parquet as pq

    path, groups = job
    file = pq.ParquetFile(path)
    texts, kept = [], []
    for group in groups:
        rows = file.read_row_group(group, columns=["id", "text"]).to_pydict()
        for article, text in zip(rows["id"], rows["text"]):
            if held_out(article):
                kept.append(" ".join(text[:4000].split()))
            else:
                texts.append(text)
    return *count_words(texts), kept


def plain_text(markup):
    text = html.unescape(html.unescape(markup))
    return INLINE.sub(" ", TEMPLATE_NAMES.sub(" . ", NOT_TEXT.sub(" ", text)))


def count_pages(job):
    path, start, end = job
    texts = []
    with open(path, "rb") as file, mmap.mmap(file.fileno(), 0, access=mmap.ACCESS_READ) as data:
        # A page belongs to the part it starts in, even when its tag runs into the next one.
        end += len(b"<page>") - 1
        at = data.find(b"<page>", start, end)
        while at != -1:
            close = data.find(b"</page>", at)
            if text := PAGE_TEXT.search(data[at:close].decode()):
                texts.append(plain_text(text[1]))
            at = data.find(b"<page>", close, end)
    return *count_words(texts), []


def jobs_for(path):
    if path.endswith(".parquet"):
        import pyarrow.parquet as pq

        groups = range(pq.ParquetFile(path).num_row_groups)
        return [(path, groups[i::JOBS_A_FILE]) for i in range(JOBS_A_FILE)]
    size = Path(path).stat().st_size
    ends = [size * i // JOBS_A_FILE for i in range(JOBS_A_FILE + 1)]
    return [(path, start, end) for start, end in zip(ends, ends[1:])]


def count(job):
    return (count_articles if len(job) == 2 else count_pages)(job)


def self_test():
    page = """{| class="wikitable"
|-
| style="color:red" rowspan=2 | lunch
|}
[[File:Coast.jpg|thumb|right|250px|A coast]]
We arrived in [[Whitby, North Yorkshire|Whitby]] by ''fast'' train."""
    (lower, title, _), _ = count_words([plain_text(page)])
    assert lower == Counter("lunch coast arrived in by fast train".split()), lower
    assert title == Counter(["whitby"]), title


def main():
    if sys.argv[1:] == ["--self-test"]:
        return self_test()
    out, kept_path, *files = sys.argv[1:]
    jobs = [job for path in files for job in jobs_for(path)]
    uses, totals, kept = [Counter() for _ in range(6)], [0, 0], []
    with multiprocessing.Pool() as pool:
        for job, (counts, total, texts) in zip(jobs, pool.imap(count, jobs)):
            everyday = len(job) == 3
            for whole, part in zip(uses[3:] if everyday else uses, counts):
                whole.update(part)
            totals[everyday] += total
            kept += texts
    with open(out, "w", encoding="utf-8") as file:
        print(f"# wikipedia {totals[0]} everyday {totals[1]}", file=file)
        for word in sorted(set().union(*uses)):
            row = [counts[word] for counts in uses]
            if sum(row) >= MIN_USES:
                print(word, *row, sep="\t", file=file)
    with open(kept_path, "w", encoding="utf-8") as file:
        file.writelines(f"{text}\n" for text in sorted(kept))
    print(f"{totals[0]} words of Wikipedia, {totals[1]} everyday, {len(kept)} articles held out")


if __name__ == "__main__":
    main()
