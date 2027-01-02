# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""The line a page shows when what it holds is not in use right now, and why."""

from i18n import _

from core import key_savings, per_app
from core.catalog import (
    EXAMPLES,
    HINTS,
    SETTINGS_MAP,
    VALUE_HINTS,
    VNI_EXAMPLES,
    VNI_HINTS,
    SettingsCategory,
    on_off_label,
)
from core.settings_model import SettingsModel


def read(dbus):
    """What fcitx5 holds now, or None when it cannot be read."""
    model = SettingsModel(dbus)
    return model if model.load() else None


def is_on(value):
    return str(value).lower() == "true"


def _off(model, key):
    value = model.value_of(key)
    return value is not None and not is_on(value)


def _an_app_has(model, table, *values):
    rows = model.dbus.get_sub_config_list(table, per_app.TABLES[table])
    return any(row.get("Value") in values for row in rows)


def _name(model, key):
    return model.label(key) or key


def running_line(model):
    """The Typing page opens with this: typing works, and in which way; model is None when
    fcitx5 did not answer."""
    if model is None:
        return _("Ngó Sen is not running.")
    names = model.dbus.input_method_names()
    if names is not None and "ngosen" not in names:
        not_in_list = _("Ngó Sen is not in the fcitx5 input method list")
        how = _("Open Fcitx 5 Configuration and add Ngó Sen under Input Method.")
        return f"{not_in_list}. {how}"
    method = model.value_of("InputMethod")
    if not method:
        return _("Ngó Sen is running.")
    return _("Ngó Sen is running, typing {method}.").format(method=_(method))


def _turn_on(model, keys):
    off = [_name(model, key) for key in keys if _off(model, key)]
    return _("Not in use now: turn on {}.").format(", ".join(off)) if off else ""


def dictionary_line(model):
    # The engine reads the words only while Auto Restore checks a word.
    return _turn_on(model, ("EnableDictionary", "AutoNonVnRestore"))


def macro_line(model):
    return _turn_on(model, ("EnableMacro",))


def keymap_line(model):
    method = model.value_of("InputMethod")
    other_method = method is not None and method != "Custom"
    other_method = other_method and not _an_app_has(model, per_app.METHOD, "Custom")
    switch_off = _off(model, "EnableCustomKeymap")
    if other_method and switch_off:
        return _("Not in use now: turn on {} and choose Custom in {}.").format(
            _name(model, "EnableCustomKeymap"), _name(model, "InputMethod")
        )
    if other_method:
        return _("Not in use now: choose Custom in {}.").format(_name(model, "InputMethod"))
    return _turn_on(model, ("EnableCustomKeymap",))


def custom_without_keys_line(model, dbus):
    if model.value_of("InputMethod") != "Custom":
        return ""
    if is_on(model.value_of("EnableCustomKeymap")) and dbus.get_sub_config_list(
        "custom_keymap", "CustomKeymap"
    ):
        return ""
    return custom_without_keys_text()


def custom_without_keys_text():
    return _("Custom has no keys yet: turn on Custom Keymap and add keys on the Keymap tab.")


def retone_line(model):
    charset = model.value_of("OutputCharset")
    if _off(model, "RetoneSelection") or charset is None or charset == "Unicode":
        return ""
    if _an_app_has(model, per_app.CHARSET, "Unicode"):
        return ""
    return _("Not in use now: Cứu dấu works only with Unicode.")


def _has_short_typing(model):
    return model.value_of("InputMethod") in ("Telex", "VNI")


def short_typing_line(model):
    if _has_short_typing(model) or _an_app_has(model, per_app.METHOD, "Telex", "VNI"):
        return _("Words typed in full still come out right.")
    return _("No effect now: choose Telex or VNI in {} on the Typing page.").format(
        _name(model, "InputMethod")
    )


def savings_line(model):
    # Measured for these two only.
    if not _has_short_typing(model):
        return ""
    return _("You now press about {} fewer keys than typing every word in full.").format(
        f"{key_savings.total(model.value_of)}%"
    )


def _types_vni(model):
    # A page that could not read the settings shows what the default input method types.
    return model is not None and model.value_of("InputMethod") == "VNI"


def types_bian(model):
    """Whether anything types BiAn: the input method for all apps, or the one of an app."""
    return model is not None and (
        model.value_of("InputMethod") == "BiAn" or _an_app_has(model, per_app.METHOD, "BiAn")
    )


def bian_line(model, category):
    """What the settings of another page do not do while BiAn types."""
    if model is None or model.value_of("InputMethod") != "BiAn":
        return ""
    lines = {
        SettingsCategory.TYPING: _("Not in use with BiAn yet: fixing typos and learning."),
        SettingsCategory.QUICK: _("Not in use with BiAn yet: macros, typing keys, short typing."),
        SettingsCategory.ADVANCED: _(
            "Not in use with BiAn yet: Đoán dấu, Cứu dấu and Auto Restore. BiAn has its own list of"
            " English words to keep."
        ),
    }
    return lines.get(category, "")


def bian_notes(model):
    """The end of the BiAn page: what else it needs, and what it does not do yet."""
    lock = ""
    if model is not None and model.value_of("LockWordModifier") == "Disabled":
        lock = _("To get back the keys you typed, turn on “{}” on the Advanced page.").format(
            on_off_label("LockWordModifier", "Disabled")
        )
    missing = _(
        "Not in use with BiAn yet: macros, short typing, Đoán dấu, Cứu dấu and fixing typos."
    )
    return "\n".join(line for line in (lock, missing) if line)


def _for_value(model, key):
    if key not in VALUE_HINTS:
        return None
    return VALUE_HINTS[key].get(str(model.value_of(key)), ("", ""))


def hint(model, key):
    for_value = _for_value(model, key)
    if for_value:
        return _(for_value[0]) if for_value[0] else ""
    if key == "ShowModeTeencode" and model is not None and _off(model, "AutoNonVnRestore"):
        # The engine leaves it out of the menu then.
        return _("Not in the menu while {} is off.").format(_name(model, "AutoNonVnRestore"))
    text = VNI_HINTS[key] if _types_vni(model) and key in VNI_HINTS else HINTS.get(key)
    return _(text) if text else ""


def hint_with_saving(model, key):
    text = hint(model, key)
    if not _has_short_typing(model):
        return text
    return text + " " + _("Saves about {} of the keys.").format(f"{key_savings.alone(key)}%")


def example(model, key):
    for_value = _for_value(model, key)
    if for_value:
        return for_value[1]
    return VNI_EXAMPLES[key] if _types_vni(model) and key in VNI_EXAMPLES else EXAMPLES.get(key, "")


def with_example(hint, shown):
    """A hint and its example as the one text a GTK row has room for."""
    return "\n".join(text for text in (hint, shown) if text)


# Settings a newer engine dropped: a running fcitx5 that still describes one keeps its old behaviour.
RETIRED = {SettingsCategory.PER_APP: ("CycleModeKey",)}


def older_fcitx_line(model, category):
    # Updating the package does not restart fcitx5, which then has no metadata for newer settings.
    if any(key in model.metadata for key in RETIRED.get(category, ())):
        return _(
            "The running Ngó Sen is older than this window and still uses its own mode menu keys. Restart fcitx5 to use the ones shown here."
        )
    keys = [key for keys in SETTINGS_MAP.get(category, {}).values() for key in keys]
    if all(key in model.metadata for key in keys):
        return ""
    return _(
        "The running Ngó Sen is older than this window, so settings are missing here. Restart fcitx5 to see them."
    )
