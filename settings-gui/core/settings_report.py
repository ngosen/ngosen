# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""The settings as ngosen-check --settings prints them: only what the settings window shows."""

import os

from i18n import _

from core import dictionary, macros, per_app, sub_tables
from core.catalog import HIDDEN_DEFAULTS, SETTINGS_MAP, shown_mode
from core.settings_snapshot import local_dict_path

# Settings that live on the editor pages rather than in the catalog.
EDITOR_KEYS = {
    "Macros": [
        "EnableMacro",
        "ChatShorthand",
        "ChatShorthandInTerminals",
        "TimeFormat",
        "DateFormat",
    ],
    "Custom Dictionary": ["EnableDictionary"],
    "Keymap": ["EnableCustomKeymap"],
}

# As the engine reads them; it turns every other number off.


def _entries(metadata):
    """Maps each key to (label, type, enum labels), from fcitx5's description of the config."""
    entries = {}
    for _name, options in metadata or []:
        for option in options:
            key, kind, label = option[0], option[1], option[2]
            extra = option[4] if len(option) > 4 and isinstance(option[4], dict) else {}
            enum = extra.get("Enum", {})
            shown = extra.get("EnumI18n", enum)
            entries[key] = (_(label), kind, {enum[i]: _(shown.get(i, enum[i])) for i in enum})
    return entries


def _show(value, kind, enum_labels):
    if kind == "Boolean":
        return "on" if str(value).lower() == "true" else "off"
    if isinstance(value, dict):
        value = [value[k] for k in sorted(value, key=lambda k: int(k) if k.isdigit() else 0)]
    if isinstance(value, list):
        return ", ".join(str(v) for v in value) or "(none)"
    if value in ("", None):
        return "(none)"
    return enum_labels.get(value, str(value))


def _groups():
    # One section per name, even when two pages use the same one.
    merged = {}
    for groups in (*SETTINGS_MAP.values(), EDITOR_KEYS):
        for name, keys in groups.items():
            merged.setdefault(name, []).extend(keys)
    return merged.items()


def _as_window_shows(key, value):
    if key == "Mode":
        return shown_mode(value)
    if key in macros.FORMATS and value not in macros.FORMATS[key]:
        return macros.DEFAULTS[key]
    return value


def global_lines(config):
    values = config.get("values", {})
    entries = _entries(config.get("metadata"))
    lines = []
    printed = set()
    for group, keys in _groups():
        shown = [k for k in keys if k in values and k in entries]
        if not shown:
            continue
        printed.update(shown)
        lines.append(f"[{_(group)}]")
        for key in shown:
            label, kind, enum_labels = entries[key]
            value = _as_window_shows(key, values[key])
            lines.append(f"{label} ({key}): {_show(value, kind, enum_labels)}")
    # Only a value someone set by hand: the window no longer shows these.
    hidden = [
        k
        for k, v in HIDDEN_DEFAULTS.items()
        if k not in printed and k in values and str(values[k]) != v
    ]
    if hidden:
        lines.append("[Not in the window]")
        lines += [f"{key}: {_show(values[key], 'Boolean', {})}" for key in hidden]
    return lines


def app_lines(handler, config_dir):
    rows, failed = {}, set()
    # One table that cannot be read leaves the others in the report.
    for table, root in per_app.TABLES.items():
        try:
            rows[table] = sub_tables.read(handler, table, root)
        except sub_tables.ReadFailed:
            rows[table] = []
            failed.add(table)
    found = per_app.build(rows, config_dir)

    def names(table, show):
        if table in failed:
            return "(cannot be read)"
        if table in found.absent and table not in per_app.APP_FILES:
            return "(not in this version)"
        # Each name as fcitx5 keeps it: the engine does not treat foo and foo.desktop alike.
        values = {s: v for app in found.apps for s, v in app.values.get(table, {}).items()}
        return ", ".join(show(name, values[name]) for name in sorted(values)) or "(none)"

    lists = [
        ("Mode", per_app.MODE, lambda a, v: f"{a}: {v.upper() if v == 'Off' else v}"),
        (
            "Language by the switch key",
            per_app.LANGUAGE,
            lambda a, v: f"{a}: {'Vietnamese' if v else 'English'}",
        ),
        ("Input method", per_app.METHOD, lambda a, v: f"{a}: {v}"),
        ("Charset", per_app.CHARSET, lambda a, v: f"{a}: {v}"),
        ("Teencode on", per_app.TEENCODE, lambda a, _v: a),
        ("Vim mode on", per_app.VIM, lambda a, _v: a),
        ("LaTeX symbols on", per_app.LATEX, lambda a, _v: a),
    ]
    return ["[Per app]"] + [f"{name}: {names(table, show)}" for name, table, show in lists]


def count_lines(handler):
    """Counts only: macros and words can hold things the user keeps private."""
    # Counted the way the window loads them, so dropped and merged entries are left out.
    macro_entries = macros.merge_keys(
        m for m in handler.get_sub_config_list("ngosen-macro", "Macro") if m.get("Key")
    )
    own = os.path.exists(local_dict_path())
    path = local_dict_path() if own else dictionary.bundled_path()
    try:
        count = len(dictionary.read_words(path))
        dict_line = f"Custom dictionary: {'own' if own else 'bundled'} list, {count} words"
    except (OSError, UnicodeDecodeError):
        dict_line = "Custom dictionary: cannot be read"
    return [
        "[Counts]",
        f"Macros: {len(macro_entries)}",
        dict_line,
    ]


def settings_report(handler, config_dir=None):
    config = handler.get_config()
    if not config:
        return "Settings: fcitx5 did not answer, so they cannot be shown."
    config_dir = config_dir or os.environ.get("XDG_CONFIG_HOME") or os.path.expanduser("~/.config")
    lines = ["# Settings, as in the settings window"]
    lines += (
        global_lines(config) + [""] + app_lines(handler, config_dir) + [""] + count_lines(handler)
    )
    return "\n".join(lines)
