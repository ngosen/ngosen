# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""The command line both windows accept."""

import argparse

PAGES = ["typing", "advanced", "per-app", "whats-new", "check", "macros"]
# Notifications of an older Ngó Sen still running name the pages it had.
OLD_PAGES = {"guessing": "typing", "appearance": "advanced"}


def parse_args(argv):
    parser = argparse.ArgumentParser(prog="fcitx5-ngosen-settings")
    # A notification opens the window on its page, a switched window on its button.
    parser.add_argument("--page", choices=[*PAGES, *OLD_PAGES])
    # The tray menu opens the Per app page on the app in use.
    parser.add_argument("--app", default="")
    # install.sh opens Check my machine after a first install, an open that counts as the first.
    parser.add_argument("--after-install", action="store_true")
    # Qt and GTK read their own options from argv, so the unknown ones stay.
    args, _unknown = parser.parse_known_args(argv)
    args.page = OLD_PAGES.get(args.page, args.page)
    return args
