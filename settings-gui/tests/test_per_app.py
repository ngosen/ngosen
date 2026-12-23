# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""Reading and changing what each app has of its own, the way the engine reads it."""

import os
import shutil
import tempfile
import unittest

# fake_fcitx puts the settings window on sys.path, so it has to come first.
# isort: off
from fake_fcitx import FakeDBusHandler
from core import per_app, sub_tables
from core.per_app import LANGUAGE, LATEX, MODE, TEENCODE, VIM

# isort: on


def rule(app, mode):
    return {"App": app, "Mode": str(mode)}


def switch(app, vietnamese):
    return {"App": app, "Vietnamese": "True" if vietnamese else "False"}


class ReadTest(unittest.TestCase):
    def setUp(self):
        self.config = tempfile.mkdtemp(prefix="ngosen-per-app-")
        self.addCleanup(shutil.rmtree, self.config, ignore_errors=True)

    def read(self, **tables):
        return per_app.read(FakeDBusHandler(sub_configs=tables), self.config)

    def vim(self, *apps):
        os.makedirs(os.path.join(self.config, "fcitx5", "conf"), exist_ok=True)
        path = os.path.join(self.config, "fcitx5", "conf", "ngosen-vim-apps.conf")
        with open(path, "w") as f:
            f.write("# header\n" + "".join(f"{a}\n" for a in apps))

    def latex(self, *apps):
        os.makedirs(os.path.join(self.config, "fcitx5", "conf"), exist_ok=True)
        path = os.path.join(self.config, "fcitx5", "conf", "ngosen-latex-apps.conf")
        with open(path, "w") as f:
            f.write("# header\n" + "".join(f"{a}\n" for a in apps))

    def test_two_spellings_with_different_modes_keep_both(self):
        found = self.read(app_rules=[rule("foo", 0), rule("foo.desktop", 5)])
        self.assertEqual([a.name for a in found.apps], ["foo"])
        self.assertEqual(found.app("foo").shown(MODE), [("foo", "Off"), ("foo.desktop", "Preedit")])

    def test_the_same_mode_under_both_spellings_is_one_value(self):
        found = self.read(app_rules=[rule("foo", 2), rule("foo.desktop", 2)])
        self.assertEqual(found.app("foo").shown(MODE), [(None, "Sen")])

    def test_only_the_desktop_spelling_is_said_when_the_other_has_something(self):
        found = self.read(app_rules=[rule("foo", 2)], teencode_apps=[{"App": "foo.desktop"}])
        self.assertEqual(found.app("foo").shown(TEENCODE), [("foo.desktop", True)])
        self.assertEqual(found.app("foo").shown(MODE), [(None, "Sen")])

    def test_a_name_saved_with_the_ibus_prefix_is_the_same_app(self):
        both = self.read(
            teencode_apps=[{"App": "gtk3-im:org.mozilla.firefox"}, {"App": "org.mozilla.firefox"}]
        )
        self.assertEqual([a.name for a in both.apps], ["org.mozilla.firefox"])
        alone = self.read(app_rules=[rule("gtk3-im:org.mozilla.firefox", 5)])
        self.assertEqual([a.name for a in alone.apps], ["org.mozilla.firefox"])
        self.assertEqual(alone.app("org.mozilla.firefox").shown(MODE), [(None, "Preedit")])

    def test_an_app_known_only_by_its_desktop_name_goes_by_it(self):
        found = self.read(teencode_apps=[{"App": "foo.desktop"}])
        self.assertEqual([a.name for a in found.apps], ["foo.desktop"])
        self.assertEqual(found.app("foo.desktop").shown(TEENCODE), [(None, True)])

    def test_mode_numbers_read_as_the_engine_reads_them(self):
        found = self.read(app_rules=[rule("a", 7), rule("b", 8), rule("c", "x"), rule("d", 5)])
        modes = {a.name: a.shown(MODE)[0][1] for a in found.apps}
        self.assertEqual(modes, {"a": "Off", "b": "Sen", "c": "Off", "d": "Preedit"})

    def test_windows_without_a_name_are_left_out(self):
        found = self.read(app_rules=[rule("ctx_0x55aa", 5)], teencode_apps=[{"App": "ctx_0x1"}])
        self.assertEqual(found.apps, [])

    def test_the_first_language_of_an_app_counts(self):
        found = self.read(app_switches=[switch("foo", True), switch("foo", False)])
        self.assertEqual(found.app("foo").shown(LANGUAGE), [(None, True)])

    def test_vim_mode_comes_from_its_table_and_not_the_file(self):
        self.vim("kitty")
        found = self.read(
            teencode_apps=[{"App": "foo"}], vim_apps=[{"App": "kate"}, {"App": "foo.desktop"}]
        )
        self.assertEqual([a.name for a in found.apps], ["foo", "kate"])
        self.assertEqual(found.app("kate").shown(VIM), [(None, True)])
        self.assertEqual(found.app("foo").shown(VIM), [("foo.desktop", True)])

    def test_an_older_ngosen_has_vim_mode_and_latex_in_files(self):
        self.vim("kate")
        self.latex("obsidian", "ctx_0x1")
        found = per_app.read(FakeDBusHandler(absent_tables=(VIM, LATEX)), self.config)
        self.assertEqual(found.absent, {VIM, LATEX})
        self.assertEqual(found.app("kate").shown(VIM), [(None, True)])
        self.assertEqual([a.name for a in found.apps], ["kate", "obsidian"])
        self.assertEqual(found.app("obsidian").shown(LATEX), [(None, True)])
        self.assertEqual(found.app("obsidian").shown(VIM), [])

    def test_a_table_the_running_ngosen_lacks_is_absent_not_empty(self):
        dbus = FakeDBusHandler(absent_tables=(TEENCODE,))
        found = per_app.read(dbus, self.config)
        self.assertEqual(found.absent, {TEENCODE})

    def test_an_older_ngosen_without_languages_still_reads(self):
        dbus = FakeDBusHandler(absent_tables=(LANGUAGE,), sub_configs={MODE: [rule("kate", 5)]})
        found = per_app.read(dbus, self.config)
        self.assertEqual(found.absent, {LANGUAGE})
        self.assertEqual(found.app("kate").shown(MODE), [(None, "Preedit")])

    def test_a_failed_read_is_not_an_empty_list(self):
        dbus = FakeDBusHandler(failing_tables=(TEENCODE,))
        with self.assertRaises(sub_tables.ReadFailed):
            per_app.read(dbus, self.config)

    def test_taking_the_last_language_off_empties_the_list(self):
        found = self.read(app_switches=[switch("foo", True), switch("foo.desktop", False)])
        self.assertTrue(found.empties(LANGUAGE, found.app("foo")))
        found = self.read(app_switches=[switch("foo", True), switch("bar", False)])
        self.assertFalse(found.empties(LANGUAGE, found.app("foo")))
        found = self.read(app_switches=[switch("foo", True), switch("ctx_0x1", False)])
        self.assertTrue(found.empties(LANGUAGE, found.app("foo")))
        found = self.read(app_switches=[switch("foo", True), switch("", False)])
        self.assertFalse(found.empties(LANGUAGE, found.app("foo")))


def counting(dbus):
    """Records each write as (table, root key)."""
    dbus.writes = []
    write = dbus.set_sub_config_list
    dbus.set_sub_config_list = lambda path, root, rows: (
        dbus.writes.append((path, root)) or write(path, root, rows)
    )
    return dbus


class RemoveTest(unittest.TestCase):
    def setUp(self):
        self.config = tempfile.mkdtemp(prefix="ngosen-per-app-")
        self.addCleanup(shutil.rmtree, self.config, ignore_errors=True)

    def remove(self, dbus, table, name):
        return per_app.remove(dbus, table, per_app.read(dbus, self.config).app(name))

    def test_one_write_with_the_table_root(self):
        rules = [rule("foo", 5), rule("foo.desktop", 2), rule("bar", 0)]
        dbus = counting(FakeDBusHandler(sub_configs={MODE: rules}))
        self.remove(dbus, MODE, "foo")
        self.assertEqual(dbus.writes, [(MODE, "Rules")])
        self.assertEqual(dbus.sub_configs[MODE], [rule("bar", 0)])

    def test_undo_puts_back_a_spelling_when_the_other_was_there_unchanged(self):
        dbus = FakeDBusHandler(sub_configs={MODE: [rule("foo", 5)]})
        found = per_app.read(dbus, self.config)
        dbus.sub_configs[MODE].append(rule("foo.desktop", 2))
        saved, undo = per_app.remove(dbus, MODE, found.app("foo"))
        self.assertEqual(undo(), (True, []))
        self.assertEqual(dbus.sub_configs[MODE], [rule("foo", 5), rule("foo.desktop", 2)])

    def test_a_blank_row_is_written_back(self):
        dbus = FakeDBusHandler(sub_configs={LANGUAGE: [switch("foo", True), switch("", False)]})
        self.remove(dbus, LANGUAGE, "foo")
        self.assertEqual(dbus.sub_configs[LANGUAGE], [switch("", False)])

    def test_undo_keeps_a_spelling_that_was_not_there_before(self):
        dbus = FakeDBusHandler(sub_configs={MODE: [rule("foo.desktop", 5)]})
        saved, undo = self.remove(dbus, MODE, "foo.desktop")
        dbus.sub_configs[MODE] = [rule("foo", 0)]
        self.assertEqual(undo(), (True, ["foo"]))
        self.assertEqual(dbus.sub_configs[MODE], [rule("foo", 0)])

    def test_undo_keeps_a_value_set_again_under_the_other_spelling(self):
        dbus = FakeDBusHandler(sub_configs={MODE: [rule("foo", 0), rule("foo.desktop", 5)]})
        saved, undo = self.remove(dbus, MODE, "foo")
        dbus.sub_configs[MODE] = [rule("foo", 2)]
        self.assertEqual(undo(), (True, ["foo"]))
        self.assertEqual(dbus.sub_configs[MODE], [rule("foo", 2)])

    def test_removal_takes_off_only_the_spellings_shown_under_the_app(self):
        rules = [rule("foo.desktop", 5), rule("foo.desktop.desktop", 2)]
        dbus = FakeDBusHandler(sub_configs={MODE: rules})
        found = per_app.read(dbus, self.config)
        other = next(a for a in found.apps if "foo.desktop.desktop" in a.spellings)
        per_app.remove(dbus, MODE, other)
        self.assertEqual(dbus.sub_configs[MODE], [rule("foo.desktop", 5)])

    def test_one_removal_takes_both_spellings_off(self):
        dbus = FakeDBusHandler(sub_configs={TEENCODE: [{"App": "foo"}, {"App": "foo.desktop"}]})
        saved, undo = self.remove(dbus, TEENCODE, "foo")
        self.assertTrue(saved)
        self.assertEqual(dbus.sub_configs[TEENCODE], [])

    def test_a_window_without_a_name_is_not_written_back(self):
        rules = [rule("foo", 5), rule("ctx_0x55aa", 2), rule("bar", 0)]
        dbus = FakeDBusHandler(sub_configs={MODE: rules})
        self.remove(dbus, MODE, "foo")
        self.assertEqual(dbus.sub_configs[MODE], [rule("bar", 0)])

    def test_undo_keeps_other_apps_and_a_new_value(self):
        dbus = FakeDBusHandler(sub_configs={MODE: [rule("foo", 5), rule("bar", 0)]})
        saved, undo = self.remove(dbus, MODE, "foo")
        dbus.sub_configs[MODE] = [rule("bar", 2), rule("foo", 2)]
        self.assertEqual(undo(), (True, ["foo"]))
        self.assertEqual(dbus.sub_configs[MODE], [rule("bar", 2), rule("foo", 2)])

    def test_a_name_with_the_ibus_prefix_is_hidden_by_the_plain_one(self):
        rules = [rule("foo", 2), rule("gtk3-im:foo", 0)]
        dbus = FakeDBusHandler(sub_configs={MODE: rules})
        app = per_app.read(dbus, self.config).app("foo")
        self.assertEqual(app.shown(MODE), [(None, "Sen")])

    def test_the_first_of_two_ibus_prefixes_counts(self):
        rules = [rule("gtk4-im:foo", 5), rule("gtk3-im:foo", 0)]
        dbus = FakeDBusHandler(sub_configs={MODE: rules})
        app = per_app.read(dbus, self.config).app("foo")
        self.assertEqual([value for _name, value in app.shown(MODE)], ["Off"])
        self.assertEqual(app.spellings, ["gtk3-im:foo", "gtk4-im:foo"])

    def test_undo_keeps_a_value_the_keyboard_took_off(self):
        dbus = FakeDBusHandler(sub_configs={MODE: [rule("foo", 5)]})
        app = per_app.read(dbus, self.config).app("foo")
        saved, undo = per_app.replace(dbus, MODE, app, {"Mode": "2"})
        dbus.sub_configs[MODE] = []
        self.assertEqual(undo(), (True, ["foo"]))
        self.assertEqual(dbus.sub_configs[MODE], [])

    def test_undo_puts_two_rows_of_one_app_back_in_place(self):
        switches = [switch("foo", True), switch("bar", True), switch("foo", False)]
        dbus = FakeDBusHandler(sub_configs={LANGUAGE: switches})
        saved, undo = self.remove(dbus, LANGUAGE, "foo")
        self.assertEqual(dbus.sub_configs[LANGUAGE], [switch("bar", True)])
        self.assertEqual(undo(), (True, []))
        self.assertEqual(dbus.sub_configs[LANGUAGE], switches)

    def test_undo_keeps_a_new_language_of_the_same_app(self):
        dbus = FakeDBusHandler(sub_configs={LANGUAGE: [switch("foo", True), switch("bar", True)]})
        saved, undo = self.remove(dbus, LANGUAGE, "foo")
        dbus.sub_configs[LANGUAGE].append(switch("foo", False))
        self.assertEqual(undo(), (True, ["foo"]))
        self.assertEqual(dbus.sub_configs[LANGUAGE], [switch("bar", True), switch("foo", False)])

    def test_nothing_is_written_when_the_table_cannot_be_read(self):
        dbus = FakeDBusHandler(sub_configs={TEENCODE: [{"App": "foo"}]})
        app = per_app.read(dbus, self.config).app("foo")
        dbus.failing_tables = {TEENCODE}
        counting(dbus)
        self.assertEqual(per_app.remove(dbus, TEENCODE, app), (False, None))
        self.assertEqual(dbus.writes, [])
        self.assertEqual(dbus.sub_configs[TEENCODE], [{"App": "foo"}])

    def test_undo_fails_when_ngosen_no_longer_has_the_table(self):
        dbus = FakeDBusHandler(sub_configs={TEENCODE: [{"App": "foo"}]})
        saved, undo = self.remove(dbus, TEENCODE, "foo")
        dbus.absent_tables.add(TEENCODE)
        counting(dbus)
        self.assertEqual(undo(), (False, []))
        self.assertEqual(dbus.writes, [])

    def test_an_app_the_keyboard_already_took_off_has_nothing_to_undo(self):
        dbus = FakeDBusHandler(sub_configs={TEENCODE: [{"App": "foo"}, {"App": "bar"}]})
        app = per_app.read(dbus, self.config).app("foo")
        dbus.sub_configs[TEENCODE] = [{"App": "bar"}]
        counting(dbus)
        self.assertEqual(per_app.remove(dbus, TEENCODE, app), (True, None))
        self.assertEqual(dbus.writes, [])

    def test_undo_writes_nothing_when_the_table_cannot_be_read(self):
        dbus = FakeDBusHandler(sub_configs={TEENCODE: [{"App": "foo"}, {"App": "bar"}]})
        saved, undo = self.remove(dbus, TEENCODE, "foo")
        dbus.failing_tables = {TEENCODE}
        counting(dbus)
        self.assertEqual(undo(), (False, []))
        self.assertEqual(dbus.writes, [])
        self.assertEqual(dbus.sub_configs[TEENCODE], [{"App": "bar"}])


if __name__ == "__main__":
    unittest.main()
