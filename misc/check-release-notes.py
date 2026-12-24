#!/usr/bin/env python3
"""Fails when packaging/release-notes.md carries more than the current release.

The file becomes the GitHub release page, which users skim. It describes one version; older
versions are in CHANGELOG.md and on their own release pages.

    misc/check-release-notes.py [packaging/release-notes.md]
    misc/check-release-notes.py --self-test
"""

import re
import sys

MAX_CHARS = 8000
MAX_LINE = 600
RELEASED = re.compile(r"^Version \d+\.\d+\.\d+ phát hành", re.M)
TESTED = "## Đã test những gì"


def problems(text):
    found = []
    versions = len(RELEASED.findall(text))
    if versions != 1:
        found.append(
            f"{versions} 'Version X.Y.Z phát hành' paragraphs, expected 1: replace the old one"
        )
    if not RELEASED.match(text):
        found.append("the first line does not start with 'Version X.Y.Z phát hành'")
    if text.count(TESTED) != 1:
        found.append(f"expected one '{TESTED}' heading")
    if len(text) > MAX_CHARS:
        found.append(f"{len(text)} characters, limit {MAX_CHARS}: drop what older versions tested")
    for number, line in enumerate(text.splitlines(), 1):
        if len(line) > MAX_LINE:
            found.append(
                f"line {number} has {len(line)} characters, limit {MAX_LINE}: split it into a list"
            )
    return found


def self_test():
    first = "Version 1.2.0 phát hành ngày 01/01/2027. Sửa lỗi gõ.\n\n"
    tested = TESTED + "\n\nTest trên Ubuntu.\n"
    cases = [
        (first + tested, 0),
        (first + "Version 1.1.0 phát hành ngày 01/12/2026. Cũ.\n\n" + tested, 1),
        ("Giới thiệu.\n\n" + first + tested, 1),
        (first, 1),
        (first + tested + "chữ " * 2100 + "\n", 2),
        (first + tested + "chữ " * 200 + "\n", 1),
    ]
    failed = 0
    for text, expected in cases:
        got = len(problems(text))
        if got != expected:
            failed += 1
            print(f"self-test: expected {expected} problems, got {got}: {text[:60]!r}")
    return failed


def main():
    if sys.argv[1:] == ["--self-test"]:
        return 1 if self_test() else 0
    path = sys.argv[1] if len(sys.argv) > 1 else "packaging/release-notes.md"
    with open(path, encoding="utf-8") as notes:
        found = problems(notes.read())
    for problem in found:
        print(f"{path}: {problem}")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
