# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""Per-app and word tables: a failed read must never be written back as an empty table."""

import json
import os
import tempfile
import unittest

# fake_fcitx puts the settings window on sys.path, so it has to come first.
# isort: off
from fake_fcitx import FakeDBusHandler
from core import backup, settings_snapshot, sub_tables

# isort: on

SWITCH = {"App": "kate", "Vietnamese": "False"}


class NotLoaded(FakeDBusHandler):
    """The addon failed to load: fcitx5 gives the same error for every table."""

    def get_config(self):
        return {}


class ReadTest(unittest.TestCase):
    def test_rows(self):
        fake = FakeDBusHandler(sub_configs={"teencode_apps": [{"App": "discord"}]})
        self.assertEqual(sub_tables.read(fake, "teencode_apps", "Apps"), [{"App": "discord"}])

    def test_a_table_an_older_ngosen_lacks(self):
        fake = FakeDBusHandler(absent_tables={"suggest_apps"})
        self.assertIsNone(sub_tables.read(fake, "suggest_apps", "Apps"))

    def test_a_table_every_ngosen_has_cannot_be_absent(self):
        fake = FakeDBusHandler(absent_tables={"app_rules"})
        with self.assertRaises(sub_tables.ReadFailed):
            sub_tables.read(fake, "app_rules", "Rules")

    def test_an_addon_that_did_not_load_is_not_an_older_ngosen(self):
        fake = NotLoaded(absent_tables={"suggest_apps"})
        with self.assertRaises(sub_tables.ReadFailed):
            sub_tables.read(fake, "suggest_apps", "Apps")

    def test_any_other_error_fails(self):
        fake = FakeDBusHandler(failing_tables={"teencode_apps"})
        with self.assertRaises(sub_tables.ReadFailed):
            sub_tables.read(fake, "teencode_apps", "Apps")


class RemoveAppsTest(unittest.TestCase):
    def test_both_spellings_go_in_one_save_and_come_back(self):
        rows = [{"App": "foo"}, {"App": "foo.desktop"}, {"App": "kate"}]
        fake = FakeDBusHandler(sub_configs={"teencode_apps": rows})
        writes = []
        save = fake.set_sub_config_list
        fake.set_sub_config_list = lambda *args: writes.append(args) or save(*args)
        saved, undo = sub_tables.remove_apps(fake, "teencode_apps", ["foo", "foo.desktop"])
        self.assertTrue(saved)
        self.assertEqual(len(writes), 1)
        self.assertEqual(fake.sub_configs["teencode_apps"], [{"App": "kate"}])
        self.assertTrue(undo())
        self.assertEqual(fake.sub_configs["teencode_apps"], rows)

    def test_undo_puts_back_the_other_apps_when_one_was_turned_on_again(self):
        rows = [{"App": "foo"}, {"App": "bar"}, {"App": "kate"}]
        fake = FakeDBusHandler(sub_configs={"teencode_apps": rows})
        _saved, undo = sub_tables.remove_apps(fake, "teencode_apps", ["foo", "bar"])
        fake.sub_configs["teencode_apps"].append({"App": "foo"})
        self.assertTrue(undo())
        self.assertEqual(
            fake.sub_configs["teencode_apps"], [{"App": "kate"}, {"App": "bar"}, {"App": "foo"}]
        )

    def test_apps_the_keyboard_added_since_stay(self):
        fake = FakeDBusHandler(sub_configs={"teencode_apps": [{"App": "discord"}]})
        fake.sub_configs["teencode_apps"].append({"App": "zalo"})
        saved, _undo = sub_tables.remove_apps(fake, "teencode_apps", ["discord"])
        self.assertTrue(saved)
        self.assertEqual(fake.sub_configs["teencode_apps"], [{"App": "zalo"}])

    def test_undo_keeps_an_app_added_since(self):
        fake = FakeDBusHandler(sub_configs={"emoji_apps": [{"App": "firefox"}]})
        _saved, undo = sub_tables.remove_apps(fake, "emoji_apps", ["firefox"])
        fake.sub_configs["emoji_apps"].append({"App": "kate"})
        self.assertTrue(undo())
        self.assertEqual(fake.sub_configs["emoji_apps"], [{"App": "firefox"}, {"App": "kate"}])

    def test_a_failed_read_writes_nothing(self):
        fake = FakeDBusHandler(
            sub_configs={"teencode_apps": [{"App": "discord"}]}, failing_tables={"teencode_apps"}
        )
        saved, undo = sub_tables.remove_apps(fake, "teencode_apps", ["discord"])
        self.assertFalse(saved)
        self.assertIsNone(undo)
        self.assertEqual(fake.sub_configs["teencode_apps"], [{"App": "discord"}])

    def test_undo_after_a_failed_read_writes_nothing(self):
        fake = FakeDBusHandler(sub_configs={"teencode_apps": [{"App": "discord"}, {"App": "zalo"}]})
        _saved, undo = sub_tables.remove_apps(fake, "teencode_apps", ["discord"])
        fake.failing_tables.add("teencode_apps")
        self.assertFalse(undo())
        self.assertEqual(fake.sub_configs["teencode_apps"], [{"App": "zalo"}])

    def test_undo_fails_when_ngosen_no_longer_has_the_table(self):
        fake = FakeDBusHandler(sub_configs={"emoji_apps": [{"App": "firefox"}]})
        _saved, undo = sub_tables.remove_apps(fake, "emoji_apps", ["firefox"])
        fake.absent_tables.add("emoji_apps")
        self.assertFalse(undo())

    def test_nothing_to_take_off_has_no_undo(self):
        fake = FakeDBusHandler(sub_configs={"emoji_apps": [{"App": "kate"}]})
        saved, undo = sub_tables.remove_apps(fake, "emoji_apps", ["firefox"])
        self.assertTrue(saved)
        self.assertIsNone(undo)
        self.assertEqual(fake.sub_configs["emoji_apps"], [{"App": "kate"}])


class SnapshotTest(unittest.TestCase):
    def test_a_failed_table_read_gives_no_snapshot(self):
        fake = FakeDBusHandler(failing_tables={"custom_keymap"})
        self.assertIsNone(settings_snapshot.take(fake))

    def test_an_older_ngosen_still_gets_a_snapshot(self):
        fake = FakeDBusHandler(absent_tables={"suggest_apps"})
        snapshot = settings_snapshot.take(fake)
        self.assertIsNotNone(snapshot)
        self.assertNotIn("suggest_apps", snapshot)
        self.assertTrue(settings_snapshot.restore(fake, snapshot))

    def test_undo_leaves_unchanged_tables_alone(self):
        fake = FakeDBusHandler(sub_configs={"app_switches": [SWITCH]})
        snapshot = settings_snapshot.take(fake)
        fake.sub_configs["app_rules"] = [{"App": "kate", "Mode": "5"}]
        written = []
        save = fake.set_sub_config_list
        fake.set_sub_config_list = lambda path, *args: written.append(path) or save(path, *args)
        self.assertTrue(settings_snapshot.restore(fake, snapshot))
        self.assertEqual(written, ["app_rules"])
        self.assertEqual(fake.sub_configs["app_rules"], [])

    def test_undo_fails_for_a_table_ngosen_no_longer_has(self):
        fake = FakeDBusHandler(sub_configs={"emoji_apps": [{"App": "firefox"}]})
        snapshot = settings_snapshot.take(fake)
        fake.absent_tables.add("emoji_apps")
        self.assertFalse(settings_snapshot.restore(fake, snapshot))


class ExportTest(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.path = os.path.join(self.dir.name, "backup.json")

    def test_a_table_an_older_ngosen_lacks_is_left_out(self):
        fake = FakeDBusHandler(absent_tables={"suggest_apps"})
        backup.export(fake, self.path)
        with open(self.path, encoding="utf-8") as f:
            saved = json.load(f)
        self.assertNotIn("suggest_apps", saved)
        self.assertIn("teencode_apps", saved)


if __name__ == "__main__":
    unittest.main()
