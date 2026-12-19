# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""How many keys the Quick typing page says its settings save."""

import itertools
import unittest

# isort: off
from fake_fcitx import DEFAULTS, METADATA  # noqa: F401  (puts settings-gui on the path)
from core import key_savings
from core.catalog import SETTINGS_MAP, SHORT_TELEX_GROUP, TYPING_KEYS, SettingsCategory

# isort: on


def total(**values):
    return key_savings.total(values.get)


class KeySavingsTest(unittest.TestCase):
    def test_the_settings_are_those_of_the_page(self):
        groups = SETTINGS_MAP[SettingsCategory.QUICK]
        self.assertEqual(key_savings.KEYS, (*groups[TYPING_KEYS], *groups[SHORT_TELEX_GROUP]))

    def test_totals(self):
        for on, percent in (
            ({}, 0),
            ({"W2U": "Disabled", "ShortTelexFinals": "False"}, 0),
            ({"W2U": "Non-Start"}, 1),
            ({"W2U": "Everywhere", "BracketTransform": "Non-Start"}, 2),
            ({"ShortTelexFinals": "True"}, 3),
            ({"ShortTelexToneEnds": "True"}, 10),
            ({"ShortTelexOnsets": "True"}, 3),
            ({"W2U": "Non-Start", "ShortTelexToneEnds": "True"}, 11),
            ({"W2U": "Non-Start", **dict.fromkeys(key_savings.SHORT_TELEX_KEYS, "True")}, 16),
        ):
            self.assertEqual(total(**on), percent, on)

    def test_turning_one_more_on_never_lowers_the_total(self):
        for states in itertools.product((False, True), repeat=len(key_savings.KEYS)):
            on = {key: "True" for key, state in zip(key_savings.KEYS, states) if state}
            for key in key_savings.KEYS:
                self.assertGreaterEqual(total(**{**on, key: "True"}), total(**on))


if __name__ == "__main__":
    unittest.main()
