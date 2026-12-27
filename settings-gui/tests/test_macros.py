# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
import unittest
from unittest import mock

# isort: off
from fake_fcitx import FakeDBusHandler
from core import macros

# isort: on


class MacroTableTest(unittest.TestCase):
    def test_reads_the_switches_and_the_table(self):
        fake = FakeDBusHandler(
            {"EnableMacro": "False", "TimeFormat": "%H:%M:%S"},
            {"ngosen-macro": [{"Key": "kg", "Value": "khô gà"}]},
        )
        table = macros.MacroTable(fake)
        table.load()
        self.assertFalse(table.options["EnableMacro"])
        self.assertEqual(table.options["TimeFormat"], "%H:%M:%S")
        self.assertEqual(table.entries, [{"Key": "kg", "Value": "khô gà"}])
        self.assertFalse(table.is_modified())

    def test_a_table_that_cannot_be_read_does_not_blame_an_old_engine(self):
        fake = FakeDBusHandler({}, {"ngosen-macro": []})
        fake.failing_tables = {"ngosen-macro"}
        fake.symbols_scoped = False
        table = macros.MacroTable(fake)
        table.load()
        self.assertTrue(table.read_failed)
        self.assertFalse(table.drops_scopes)

    def test_keys_that_differ_in_case_are_one_macro(self):
        # The engine matches macro keys in any case, so only one of them could ever fire.
        fake = FakeDBusHandler(
            {}, {"ngosen-macro": [{"Key": "vn", "Value": "Việt Nam"}, {"Key": "VN", "Value": "VN"}]}
        )
        table = macros.MacroTable(fake)
        table.load()
        self.assertEqual(table.entries, [{"Key": "vn", "Value": "VN"}])

    def test_the_last_of_two_cases_gives_its_text_and_scope_together(self):
        rows = [
            {"Key": "who", "Value": "a", "Scope": "English"},
            {"Key": "WHO", "Value": "b", "Scope": "Vietnamese"},
        ]
        table = macros.MacroTable(FakeDBusHandler({}, {"ngosen-macro": rows}))
        table.load()
        self.assertEqual(table.entries, [{"Key": "who", "Value": "b", "Scope": "Vietnamese"}])

    def test_a_scope_survives_loading_and_saving(self):
        rows = [
            {"Key": "who", "Value": "World Health Organization", "Scope": "English"},
            {"Key": "hn", "Value": "Hà Nội", "Scope": "Both"},
            {"Key": "kg", "Value": "khô gà", "Scope": "Sometimes"},
        ]
        fake = FakeDBusHandler({}, {"ngosen-macro": rows})
        table = macros.MacroTable(fake)
        table.load()
        table.entries.append({"Key": "vn", "Value": "Việt Nam"})
        self.assertTrue(table.save())
        self.assertEqual(
            fake.sub_configs["ngosen-macro"],
            [
                {"Key": "who", "Value": "World Health Organization", "Scope": "English"},
                {"Key": "hn", "Value": "Hà Nội"},
                {"Key": "kg", "Value": "khô gà"},
                {"Key": "vn", "Value": "Việt Nam"},
            ],
        )

    def test_a_switch_is_not_saved_while_the_settings_cannot_be_read(self):
        class Unreadable(FakeDBusHandler):
            def get_config(self):
                return {}

        table = macros.MacroTable(Unreadable())
        table.load()
        table.options["EnableMacro"] = not table.options["EnableMacro"]
        self.assertFalse(table.save())
        self.assertTrue(table.is_modified())

    def test_a_switch_saved_alone_leaves_the_table_as_another_window_set_it(self):
        fake = FakeDBusHandler({}, {"ngosen-macro": [{"Key": "who", "Value": "WHO"}]})
        table = macros.MacroTable(fake)
        table.load()
        elsewhere = [{"Key": "who", "Value": "WHO", "Scope": "English"}]
        fake.sub_configs["ngosen-macro"] = elsewhere
        table.options["EnableMacro"] = False
        self.assertTrue(table.save())
        self.assertEqual(fake.sub_configs["ngosen-macro"], elsewhere)

    def test_an_unknown_format_falls_back_to_the_default(self):
        table = macros.MacroTable(FakeDBusHandler({"TimeFormat": "%k:%M"}))
        table.load()
        self.assertEqual(table.options["TimeFormat"], "%H:%M")

    def test_save_writes_the_switches_and_the_table(self):
        fake = FakeDBusHandler()
        table = macros.MacroTable(fake)
        table.load()
        table.options["ChatShorthandInTerminals"] = True
        table.entries.append({"Key": "vn", "Value": "Việt Nam"})
        self.assertTrue(table.save())
        self.assertEqual(fake.values["ChatShorthandInTerminals"], "True")
        self.assertEqual(fake.sub_configs["ngosen-macro"], [{"Key": "vn", "Value": "Việt Nam"}])
        self.assertFalse(table.is_modified())

    def test_save_keeps_the_hidden_capitals_switch(self):
        fake = FakeDBusHandler({"CapitalizeMacro": "False"})
        table = macros.MacroTable(fake)
        table.load()
        table.options["ChatShorthandInTerminals"] = True
        self.assertTrue(table.save())
        self.assertEqual(fake.values["CapitalizeMacro"], "False")

    def test_save_keeps_a_switch_changed_elsewhere(self):
        fake = FakeDBusHandler({"EnableMacro": "True"})
        table = macros.MacroTable(fake)
        table.load()
        fake.values["EnableMacro"] = "False"
        table.entries.append({"Key": "vn", "Value": "Việt Nam"})
        self.assertTrue(table.save())
        self.assertEqual(fake.values["EnableMacro"], "False")

    def test_a_refused_table_stays_unsaved(self):
        fake = FakeDBusHandler()
        table = macros.MacroTable(fake)
        table.load()
        table.entries.append({"Key": "vn", "Value": "Việt Nam"})
        with mock.patch.object(fake, "set_sub_config_list", return_value=False):
            self.assertFalse(table.save())
        self.assertTrue(table.is_modified())

    def test_a_table_that_could_not_be_read_is_not_saved_over(self):
        old = [{"Key": "kg", "Value": "khô gà"}]
        fake = FakeDBusHandler({}, {"ngosen-macro": old}, failing_tables={"ngosen-macro"})
        table = macros.MacroTable(fake)
        table.load()
        table.entries.append({"Key": "vn", "Value": "Việt Nam"})
        self.assertFalse(table.save())
        self.assertEqual(fake.sub_configs["ngosen-macro"], old)
        fake.failing_tables.clear()
        table.load()
        table.entries.append({"Key": "vn", "Value": "Việt Nam"})
        self.assertTrue(table.save())
        self.assertEqual(
            fake.sub_configs["ngosen-macro"], [*old, {"Key": "vn", "Value": "Việt Nam"}]
        )

    def test_reset_goes_back_to_the_defaults(self):
        fake = FakeDBusHandler(
            {"ChatShorthandInTerminals": "True"},
            {"ngosen-macro": [{"Key": "kg", "Value": "khô gà"}]},
        )
        table = macros.MacroTable(fake)
        table.load()
        self.assertTrue(table.is_modified_from_default())
        table.reset()
        self.assertFalse(table.is_modified_from_default())

    def test_keys_hold_letters_digits_and_keyboard_symbols(self):
        for key in ("vn2", "", ">=", "+-", "!=", "->", "đt"):
            self.assertFalse(macros.is_invalid_key(key), key)
        for key in ("g.h", "c/o", "a>b", "vn.com", "@gm", "(c)", "#dc", ";tk", ";;", "#"):
            self.assertFalse(macros.is_invalid_key(key), key)
        for key in ("v n", "a:b", "≥", "a\tb", "#đc", "# dc", "đ.t", "g.h "):
            self.assertTrue(macros.is_invalid_key(key), key)


if __name__ == "__main__":
    unittest.main()
