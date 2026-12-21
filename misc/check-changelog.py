#!/usr/bin/env python3
"""Fails when an entry under "## [Chưa phát hành]" in CHANGELOG.md is too long to skim.

Users read the changelog to learn what changed for them, so an entry says that in a sentence or
two. Code spans and the trailing PR reference do not count toward the limit.

    misc/check-changelog.py [CHANGELOG.md]
    misc/check-changelog.py --self-test
"""

import re
import sys

LIMIT = 250
CODE = re.compile(r"(?<!`)(`+)(?!`).+?(?<!`)\1(?!`)")
# Only a parenthesis made of references alone, such as (#1546, ngosen/ibus-ngosen#276).
REFS = re.compile(r"\s*\((?:[\w./-]*#\d+(?:,\s*)?)+\)\s*$")


def unreleased(text):
    start = text.find("## [Chưa phát hành]")
    if start < 0:
        return ""
    end = text.find("\n## [", start + 1)
    return text[start : end if end >= 0 else len(text)]


def too_long(text):
    entries = []
    for line in unreleased(text).splitlines():
        if line.startswith("- "):
            entries.append(line[2:])
        elif line.startswith("#"):
            entries.append(None)
        elif line.strip() and entries and entries[-1] is not None:
            entries[-1] += " " + line.strip()
    for entry in filter(None, entries):
        size = len(CODE.sub("…", REFS.sub("", entry)))
        if size > LIMIT:
            yield size, "- " + entry


def self_test():
    short = "- **Gõ ngắn**: gõ `fairb` rồi Backspace nay ra `phải`. (#1517)"
    long_entry = "- " + "chữ " * 80 + "(#1)"
    code_heavy = "- Chạy `" + "x" * 400 + "` để đọc lại tệp. (#2, owner/repo#3)"
    released = "## [1.0.0]\n\n" + long_entry + "\n"
    wrapped = "- " + "chữ " * 40 + "\n  " + "chữ " * 40 + "(#4)"
    prose_in_refs = "- Sửa. (" + "chữ " * 70 + "xem #1397)"
    double_ticks = "- Chạy ``" + "x" * 400 + "`` đi. (#5)"
    paragraphs = "- " + "chữ " * 40 + "\n\n  " + "chữ " * 40 + "(#6)"
    lazy = "- " + "chữ " * 40 + "\n" + "chữ " * 40 + "(#7)"
    ticks_inside = "- Gõ ``a```b`` rồi " + "chữ " * 70 + "(#8)"
    cases = [
        ("## [Chưa phát hành]\n\n" + short + "\n", 0),
        ("## [Chưa phát hành]\n\n" + long_entry + "\n", 1),
        ("## [Chưa phát hành]\n\n" + code_heavy + "\n", 0),
        ("## [Chưa phát hành]\n\n" + short + "\n\n" + released, 0),
        ("## [Chưa phát hành]\n\n" + wrapped + "\n", 1),
        ("## [Chưa phát hành]\n\n" + prose_in_refs + "\n", 1),
        ("## [Chưa phát hành]\n\n" + double_ticks + "\n", 0),
        ("## [Chưa phát hành]\n\n" + paragraphs + "\n", 1),
        ("## [Chưa phát hành]\n\n" + lazy + "\n", 1),
        ("## [Chưa phát hành]\n\n" + ticks_inside + "\n", 1),
    ]
    for i, (text, want) in enumerate(cases):
        got = len(list(too_long(text)))
        if got != want:
            print(f"self-test case {i}: {got} long entries, expected {want}")
            return 1
    print("self-test passed")
    return 0


def main(args):
    if args[:1] == ["--self-test"]:
        return self_test()
    path = args[0] if args else "CHANGELOG.md"
    with open(path, encoding="utf-8") as f:
        found = list(too_long(f.read()))
    for size, line in found:
        print(f"{size} characters (limit {LIMIT}): {line[:120]}…")
    if found:
        print("Shorten these entries: say what changed for the user in a sentence or two.")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
