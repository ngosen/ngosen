# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""Runs the settings window against a fake fcitx5, with no display and no D-Bus."""

import atexit
import os
import unittest

from fake_fcitx import DEFAULTS, METADATA, FakeDBusHandler  # noqa: F401

from core import system_check

_fcitx_version = system_check._fcitx_version


def _fcitx_version_with_home():
    # Tests clear the environment to stand in for other desktops, and fcitx5 aborts without HOME.
    return _fcitx_version() if os.environ.get("HOME") else ""


system_check._fcitx_version = _fcitx_version_with_home

os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

from qtpy.QtCore import QEvent  # noqa: E402
from qtpy.QtWidgets import QApplication  # noqa: E402

app = QApplication.instance() or QApplication([])


def _delete_windows():
    # Like main.py: windows left to PyQt6's own cleanup at exit can crash it.
    for widget in app.topLevelWidgets():
        widget.deleteLater()
    app.sendPostedEvents(None, QEvent.DeferredDelete)


atexit.register(_delete_windows)

_run = unittest.TestCase.run


def _run_then_settle(self, result=None):
    try:
        return _run(self, result)
    finally:
        # A timer a window of this test started would fire in a later test, once Python has let the
        # window go, and crash PyQt6.
        app.processEvents()


unittest.TestCase.run = _run_then_settle


def shown(widget):
    """Whether a widget shows once its window does; isVisible() is False until then."""
    return widget.isVisibleTo(widget.window())


def opened(page):
    """A page with every folded group open, for tests of what the groups hold."""
    from ui.pages.dynamic_settings import GroupHeader

    for header in page.findChildren(GroupHeader):
        header.setChecked(True)
    return page
