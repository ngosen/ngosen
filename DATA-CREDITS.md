<!--
SPDX-FileCopyrightText: 2026 Ngó Sen contributors

SPDX-License-Identifier: GPL-3.0-or-later
-->

# Data credits

Ngó Sen puts its word lists and count tables together itself, partly from counts in the text
collections below. The files hold counts and words, no pages or running text. Each file's own licence
is in the `.license` file beside it.

## FineWeb-2

These files contain information from [FineWeb-2](https://huggingface.co/datasets/HuggingFaceFW/fineweb-2)
(Vietnamese part, `vie_Latn`), which Hugging Face makes available under the
[ODC Attribution License (ODC-By) v1.0](https://opendatacommons.org/licenses/by/1-0/). FineWeb-2 comes
from Common Crawl, whose [terms of use](https://commoncrawl.org/terms-of-use) apply to it too.

- `data/diacritics.timsen`, counted by [Tim Sen](https://github.com/ngosen/timsen), and what is picked
  by its counts: `english-after-english.txt`, `english-over-syllables.txt`, `english-sure.txt` and
  `names-over-syllables.txt` in `bamboo-rs/src/engine`
- `bamboo-rs/src/engine/bian`: the counts of Tim Sen ordered `next-keys.tsv` and picked
  `missing-tones.txt`, the English words, `vietnamese-first.tsv`,
  `rarely-english.tsv`, `first-capital.tsv`, `after-english.tsv` and `capitals.tsv`; `unlisted-english.weights` was learnt from its forum and
  technology pages; `shortcuts.tsv` and `phrases.tsv` were picked by hand from
  counts in its forum and dialogue pages
- `misc/capital-shares.tsv`, from Tim Sen too
- `data/diacritics.names`: the counts decided which names to keep and how to spell them
- `bamboo-rs/src/engine/english-suggestions.txt`, ordered by its forum pages
- `bamboo-rs/src/engine/bian/english-offers.txt`, picked and ordered by its forum and technology pages,
  and `everyday.txt` there, picked by them
- `data/dictionaries/vietnamese.cm.dict` and `vietnamese.cm.sources.tsv`, where "web" marks a count
  in FineWeb-2
- `data/chat-shorthand.tsv`, `data/chat-words.txt`, `data/kept-misspellings.txt`,
  `data/misspellings.tsv`, and `misc/keep-words-written.txt` with `data/keep-words.txt` made from it:
  the counts decided which words to list

## Wikipedia and its sister projects

- Vietnamese Wikipedia (`wikimedia/wikipedia` 20231101.vi, CC BY-SA 4.0): `data/diacritics.timsen`,
  `misc/capital-shares.tsv`, the names kept in `data/diacritics.names`, and what is picked by the
  counts, as above
- English Wikipedia, Wikiquote, Wikivoyage and Wikibooks (CC BY-SA 4.0): the English word lists and
  `misc/english-word-counts.tsv`
- Wikidata (CC0 1.0): the names in `data/diacritics.names`
