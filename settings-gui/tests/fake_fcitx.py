# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""A fake fcitx5 for tests that need no toolkit."""

import atexit
import copy
import json
import os
import shutil
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

# A reset or save in a test must never read or delete the dictionary of whoever runs the tests.
os.environ["XDG_DATA_HOME"] = tempfile.mkdtemp(prefix="ngosen-test-data-")
atexit.register(shutil.rmtree, os.environ["XDG_DATA_HOME"], ignore_errors=True)
# Nor leave a window state, such as when Check my machine last opened, in the real home.
os.environ["XDG_STATE_HOME"] = tempfile.mkdtemp(prefix="ngosen-test-state-")
atexit.register(shutil.rmtree, os.environ["XDG_STATE_HOME"], ignore_errors=True)

from core.catalog import HIDDEN_DEFAULTS  # noqa: E402

with open(os.path.join(HERE, "config-metadata.json"), encoding="utf-8") as f:
    METADATA = json.load(f)

DEFAULTS = {item[0]: item[3] for group in METADATA for item in group[1]}
# fcitx5 sends hidden settings with the values but leaves them out of the description.
DEFAULTS.update(HIDDEN_DEFAULTS)


def lock_groups():
    """Split the settings DEPENDS ties to a switch into groups whose switches can all lock, or all
    unlock, at once.

    One switch can unlock one setting when on and another when off. A locked group also turns off
    the other switches in ALSO_DEPENDS that would unlock one of its settings.
    """
    from core.catalog import ALSO_DEPENDS, DEPENDS

    groups = []
    for key, (controller, needed) in DEPENDS.items():
        if needed not in ("True", "False"):
            continue
        group = next((g for g in groups if g[0].get(controller, needed) == needed), None)
        if group is None:
            group = ({}, [])
            groups.append(group)
        group[0][controller] = needed
        group[1].append(key)
    flip = {"True": "False", "False": "True"}
    result = []
    for unlocked, keys in groups:
        locked = {c: flip[v] for c, v in unlocked.items()}
        for key in keys:
            for also, needed in ALSO_DEPENDS.get(key, ()):
                locked.setdefault(also, flip[needed])
        result.append((locked, unlocked, keys))
    return result


def unlocker(key):
    """The setting at the top of key's chain in DEPENDS: with every lock on, the one to change."""
    from core.catalog import DEPENDS

    while key in DEPENDS:
        key = DEPENDS[key][0]
    return key


class FakeDBusHandler:
    """Behaves like fcitx5's Controller1 for the ngosen addon: partial SetConfig, sub configs."""

    addon_name = "fcitx://config/addon/ngosen"

    def __init__(self, values=None, sub_configs=None, absent_tables=(), failing_tables=()):
        self.iface = object()
        self.values = copy.deepcopy(DEFAULTS)
        self.values.update(values or {})
        self.sub_configs = copy.deepcopy(sub_configs or {})
        # Tables a Ngó Sen older than the window lacks, and tables whose reads fail while writes
        # still go through.
        self.absent_tables = set(absent_tables)
        self.failing_tables = set(failing_tables)
        self.reloads = []
        # As install.sh leaves it: Ngó Sen in place of the only keyboard.
        self.group = ("Default", "us", [("ngosen", "")])
        self.restarts = 0
        self.available = {"keyboard-us", "ngosen"}

    def get_config(self):
        return {"values": copy.deepcopy(self.values), "metadata": copy.deepcopy(METADATA)}

    def set_config(self, values):
        self.values.update(copy.deepcopy(values))
        return True

    # Enough of TCVN3 for the tests; the real tables are tested in the Rust core.
    TCVN3 = str.maketrans({"Õ": "ế", "Ö": "ệ", "µ": "à", "é": "ộ"})

    def convert_text(self, text, from_charset, to_charset, letter_case, strip_diacritics):
        from core.ngosen_call import CallError

        self.conversions = getattr(self, "conversions", [])
        self.conversions.append((text, from_charset, to_charset, letter_case, strip_diacritics))
        if hasattr(self, "convert_error"):
            raise CallError(self.convert_error)
        if from_charset == "TCVN3 (ABC)" and to_charset == "Unicode":
            text = text.translate(self.TCVN3)
        return text.upper() if letter_case == 1 else text

    def call_ngosen(self, method, *args):
        """Answers from ngosen_answers; a str answer is the D-Bus error raised. Until a test says
        otherwise, Ngó Sen is not loaded."""
        from core.ngosen_call import NOT_LOADED, CallError

        self.ngosen_calls = getattr(self, "ngosen_calls", [])
        self.ngosen_calls.append(method)
        answer = getattr(self, "ngosen_answers", {}).get(method, NOT_LOADED[0])
        if isinstance(answer, str) or answer is None:
            raise CallError(answer)
        return answer

    def get_sub_config_list(self, path, root_key):
        if path in self.absent_tables or path in self.failing_tables:
            return []
        return copy.deepcopy(self.sub_configs.get(path, []))

    def read_sub_config_list(self, path, root_key):
        from core.ngosen_call import CallError
        from core.sub_tables import NO_SUCH_TABLE

        if path in self.failing_tables:
            raise CallError("org.freedesktop.DBus.Error.NoReply")
        if path in self.absent_tables:
            raise CallError(*NO_SUCH_TABLE)
        return self.get_sub_config_list(path, root_key)

    def set_sub_config_list(self, path, root_key, data_list):
        # fcitx5 accepts a table the addon does not have and drops it.
        if path not in self.absent_tables:
            self.sub_configs[path] = copy.deepcopy(data_list)
        return True

    def reload_addon_config(self):
        self.reloads.append("ngosen")
        return True

    def input_method_names(self):
        return [im for im, _im_layout in self.group[2]]

    def has_input_method(self, name):
        return name in self.available

    def input_method_group(self):
        return copy.deepcopy(self.group)

    def set_input_method_group(self, name, layout, items):
        self.group = (name, layout, copy.deepcopy(items))
        return True

    def restart(self):
        self.restarts += 1
        return True

    def debug_info(self):
        return "Group [wayland:] has 1 InputContext(s)\n  IC [1] program:kate frontend:wayland cap:72 focus:1\n"


class OlderFcitx(FakeDBusHandler):
    """An fcitx5 still running a Ngó Sen without the settings named by `missing`."""

    def __init__(self, missing=("ConvertKey", "ConvertFrom", "ConvertTo"), values=None):
        super().__init__(values)
        self.missing = missing

    def get_config(self):
        config = super().get_config()
        for group in config["metadata"]:
            group[1] = [item for item in group[1] if item[0] not in self.missing]
        return config
