# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""GTK window tests run only when asked, on the X server xvfb-run starts, never on the desktop.

Run them with: xvfb-run -a env NGOSEN_WINDOW_TESTS=1 python3 -m unittest test_gtk_window
"""

import os

ENABLED = bool(os.environ.get("NGOSEN_WINDOW_TESTS"))
# The GTK CI job sets this, so a missing package fails the run instead of skipping the tests.
REQUIRED = os.environ.get("NGOSEN_WINDOW_TESTS") == "required"
if ENABLED:
    # xvfb-run passes WAYLAND_DISPLAY on, and GTK picks Wayland first.
    os.environ["GDK_BACKEND"] = "x11"
    os.environ.pop("WAYLAND_DISPLAY", None)


def can_run(gtk_available):
    ready = bool(gtk_available and ENABLED and os.environ.get("DISPLAY"))
    if REQUIRED and not ready:
        raise RuntimeError("the GTK tests need GTK 4, libadwaita 1.5 and a display")
    return ready


def toast_text(toast):
    """What a toast says: the window shows its text in a label of its own, which replaces the title."""
    title = toast.get_custom_title()
    return title.get_label() if title is not None else toast.get_title()
