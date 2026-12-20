# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""What the Advanced page says about each per-app switch, shared by the Qt and GTK windows."""

import os

from i18n import _

from core import per_app, sub_tables
from core.catalog import HINTS
from core.per_app_page import apps_on_text

SWITCH_TABLES = {
    "ShowModeTeencode": per_app.TEENCODE,
    "ShowModeVim": per_app.VIM,
    "ShowModeLatex": per_app.LATEX,
}


def switch_hints(dbus, values, config_dir=None):
    """Per switch, what it does and the apps it is on in, or why the mode menu leaves it out."""
    config_dir = config_dir or os.environ.get("XDG_CONFIG_HOME") or os.path.expanduser("~/.config")
    try:
        found = per_app.read(dbus, config_dir)
    except sub_tables.ReadFailed:
        found = None
    hints = {}
    for key, table in SWITCH_TABLES.items():
        line = ""
        if found is not None:
            line = apps_on_text([s for app in found.apps for s in app.values.get(table, {})])
        if key == "ShowModeTeencode" and str(values.get("AutoNonVnRestore")).lower() == "false":
            line = _("Not in the mode menu while Auto Restore Invalid Words is off.")
        hints[key] = "\n".join(filter(None, [_(HINTS[key]), line]))
    return hints
