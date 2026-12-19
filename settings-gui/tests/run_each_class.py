# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""Runs each test class of the given files in a process of its own.

A closed GTK window is never freed, so one process for every class runs out of memory.
"""

import subprocess
import sys
import unittest


def tests_in(suite):
    for item in suite:
        if isinstance(item, unittest.TestSuite):
            yield from tests_in(item)
        else:
            yield item


def main(files):
    names = [name.removesuffix(".py") for name in files]
    tests = tests_in(unittest.defaultTestLoader.loadTestsFromNames(names))
    # A file that does not load is here too, as a class that fails.
    classes = list(dict.fromkeys(_name(test) for test in tests))
    if not classes:
        sys.exit("No tests found")
    failed = []
    for name in classes:
        print(f"== {name}", flush=True)
        if subprocess.run([sys.executable, "-m", "unittest", "-v", name]).returncode:
            failed.append(name)
    print(f"{len(classes)} classes run, {len(failed)} failed", *failed)
    return bool(failed)


def _name(test):
    if type(test).__module__ == "unittest.loader":
        return test.id().rsplit(".", 1)[-1]
    return f"{type(test).__module__}.{type(test).__qualname__}"


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
