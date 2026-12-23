# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""The mode menu key, as the window writes it."""

from core.hotkeys import pretty_format_hotkey_parts


def menu_key(menu_keys):
    """The first mode menu key (ModeMenuKey) as the window shows it, or "" when none is set."""
    keys = list(menu_keys.values()) if isinstance(menu_keys, dict) else list(menu_keys or [])
    return "+".join(pretty_format_hotkey_parts(keys[0])) if keys else ""
