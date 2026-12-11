# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
import json
import os
import tempfile
import unittest
from unittest import mock

# fake_fcitx puts the settings window on sys.path, so it has to come first.
# isort: off
import fake_fcitx  # noqa: F401
from chat_sample import ChatEngine
from core import backup

# isort: on


class LoadTest(unittest.TestCase):
    def load(self, data):
        with tempfile.TemporaryDirectory() as tmp:
            path = os.path.join(tmp, "b.json")
            with open(path, "w", encoding="utf-8") as f:
                json.dump(data, f)
            return backup.load(path)

    def test_a_backup_loads(self):
        data = {
            "config": {"DdFreeStyle": "True"},
            "macros": [{"Key": "kg", "Value": "khô"}],
            "dictionary": "hello\n",
        }
        self.assertEqual(self.load(data), data)

    def test_parts_of_the_wrong_type_are_refused_before_anything_is_written(self):
        for data in (
            {"dictionary": 5},
            {"config": [1]},
            {"macros": 5},
            {"rules": [1]},
            {"config": {}, "switches": "kate"},
            {"config": {}, "keymaps": None},
        ):
            with self.subTest(data):
                with self.assertRaises(ValueError):
                    self.load(data)

    def test_switches_and_numbers_written_by_hand_load_as_fcitx5_text(self):
        data = {
            "config": {
                "DdFreeStyle": False,
                "WaitSurroundingTimeoutMs": 5,
                "ToggleKey": {"0": "Control+space"},
            },
            "switches": [{"App": "kate", "Vietnamese": True}],
        }
        loaded = self.load(data)
        self.assertEqual(
            loaded["config"],
            {
                "DdFreeStyle": "False",
                "WaitSurroundingTimeoutMs": "5",
                "ToggleKey": {"0": "Control+space"},
            },
        )
        self.assertEqual(loaded["switches"], [{"App": "kate", "Vietnamese": "True"}])

    def test_null_still_clears_a_value(self):
        loaded = self.load({"macros": [{"Key": "vn", "Value": None}]})
        self.assertEqual(loaded["macros"], [{"Key": "vn", "Value": ""}])

    def test_lists_fcitx5_cannot_hold_are_refused(self):
        for data in (
            {"config": {"ToggleKey": ["Control+space"]}},
            {"macros": [{"Key": "vn", "Value": ["Việt Nam"]}]},
        ):
            with self.subTest(data):
                with self.assertRaises(ValueError):
                    self.load(data)

    def test_a_file_nested_too_deep_is_refused(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = os.path.join(tmp, "b.json")
            with open(path, "w", encoding="utf-8") as f:
                f.write("[" * 100000 + "]" * 100000)
            with self.assertRaises(ValueError):
                backup.load(path)

    def test_a_file_of_shared_emoji_words_is_not_restored(self):
        shared = {
            "meta": {"kind": "ngosen-emoji-words", "version": 1},
            "emoji_words": [{"Keyword": "sếp", "Emoji": "👔"}],
        }
        with self.assertRaises(ValueError):
            self.load(shared)


class RoundTripTest(unittest.TestCase):
    def test_the_toggle_key_switches_come_back_with_the_rules(self):
        rules = [{"App": "firefox", "Mode": "5"}]
        switches = [{"App": "kate", "Vietnamese": "False"}]
        source = fake_fcitx.FakeDBusHandler(
            sub_configs={"app_rules": rules, "app_switches": switches}
        )
        target = fake_fcitx.FakeDBusHandler()
        with tempfile.TemporaryDirectory() as tmp:
            path = os.path.join(tmp, "b.json")
            backup.export(source, path)
            self.assertTrue(backup.apply(target, backup.load(path)))
        self.assertEqual(target.sub_configs["app_rules"], rules)
        self.assertEqual(target.sub_configs["app_switches"], switches)

    def test_a_table_fcitx5_did_not_give_writes_no_file(self):
        # Restoring an empty list from it would clear the macros on the machine it goes to.
        source = fake_fcitx.FakeDBusHandler(
            sub_configs={"ngosen-macro": [{"Key": "vn", "Value": "Việt Nam"}]},
            failing_tables={"ngosen-macro"},
        )
        with tempfile.TemporaryDirectory() as tmp:
            path = os.path.join(tmp, "b.json")
            with self.assertRaises(ValueError):
                backup.export(source, path)
            self.assertFalse(os.path.exists(path))

    def test_teencode_apps_come_back(self):
        apps = [{"App": "discord"}]
        source = fake_fcitx.FakeDBusHandler(sub_configs={"teencode_apps": apps})
        target = fake_fcitx.FakeDBusHandler()
        with tempfile.TemporaryDirectory() as tmp:
            path = os.path.join(tmp, "b.json")
            backup.export(source, path)
            self.assertTrue(backup.apply(target, backup.load(path)))
        self.assertEqual(target.sub_configs["teencode_apps"], apps)

    def test_word_suggestion_apps_come_back(self):
        apps = [{"App": "kate"}]
        source = fake_fcitx.FakeDBusHandler(sub_configs={"suggest_apps": apps})
        target = fake_fcitx.FakeDBusHandler()
        with tempfile.TemporaryDirectory() as tmp:
            path = os.path.join(tmp, "b.json")
            backup.export(source, path)
            self.assertTrue(backup.apply(target, backup.load(path)))
        self.assertEqual(target.sub_configs["suggest_apps"], apps)

    def test_an_older_backup_keeps_the_built_in_emoji_words(self):
        target = fake_fcitx.FakeDBusHandler()
        self.assertTrue(backup.apply(target, {"config": {"DdFreeStyle": "False"}}))
        self.assertEqual(target.values["EmojiBuiltinWords"], "True")
        self.assertTrue(backup.apply(target, {"config": {"EmojiBuiltinWords": "False"}}))
        self.assertEqual(target.values["EmojiBuiltinWords"], "False")

    def test_an_older_backup_turns_guessing_off_as_upgrading_does(self):
        for guessing in ("True", "False"):
            target = fake_fcitx.FakeDBusHandler({"FixTypos": "True", "GuessDiacritics": "True"})
            self.assertTrue(backup.apply(target, {"config": {"GuessDiacritics": guessing}}))
            self.assertEqual(target.values["GuessDiacritics"], "False")
            self.assertEqual(target.values["FixTypos"], guessing)
        newer = {"GuessDiacritics": "True", "FixTypos": "False"}
        self.assertTrue(backup.apply(target, {"config": newer}))
        self.assertEqual(target.values, {**target.values, **newer})

    def test_a_backup_does_not_bring_back_a_notice_already_shown(self):
        for mark in ("LearningAnnounced", "ChatShorthandAnnounced"):
            target = fake_fcitx.FakeDBusHandler({mark: "True"})
            data = {"config": {"DdFreeStyle": "False", mark: "False"}}
            self.assertTrue(backup.apply(target, data))
            self.assertEqual(target.values["DdFreeStyle"], "False")
            self.assertEqual(target.values[mark], "True", mark)

    def test_an_older_backup_brings_its_rules_back_without_todays_switches(self):
        rules = [{"App": "kate", "Mode": "0"}]
        target = fake_fcitx.FakeDBusHandler(
            sub_configs={"app_switches": [{"App": "kate", "Vietnamese": "True"}]}
        )
        self.assertTrue(backup.apply(target, {"rules": rules}))
        self.assertEqual(target.sub_configs["app_rules"], rules)
        self.assertEqual(target.sub_configs["app_switches"], [])

    def test_a_backup_from_the_ibus_edition_keeps_todays_switches(self):
        rules = [{"App": "kate", "Mode": "5"}]
        switches = [{"App": "kate", "Vietnamese": "True"}]
        target = fake_fcitx.FakeDBusHandler(sub_configs={"app_switches": switches})
        data = {"rules": rules, "meta": {"version": 1, "edition": "ibus"}}
        self.assertTrue(backup.apply(target, data))
        self.assertEqual(target.sub_configs["app_rules"], rules)
        self.assertEqual(target.sub_configs["app_switches"], switches)

    def test_a_damaged_meta_counts_as_an_older_backup(self):
        rules = [{"App": "kate", "Mode": "0"}]
        for meta in ("ibus", ["ibus"], None, {"edition": 5}):
            with self.subTest(meta):
                target = fake_fcitx.FakeDBusHandler(
                    sub_configs={"app_switches": [{"App": "kate", "Vietnamese": "True"}]}
                )
                self.assertTrue(backup.apply(target, {"rules": rules, "meta": meta}))
                self.assertEqual(target.sub_configs["app_switches"], [])


class KeptShorthandTest(unittest.TestCase):
    def round_trip(self, source):
        with tempfile.TemporaryDirectory() as tmp:
            path = os.path.join(tmp, "b.json")
            backup.export(source, path)
            return backup.load(path)

    def test_kept_keys_come_back(self):
        data = self.round_trip(ChatEngine(kept=["ko"]))
        self.assertEqual(data["kept_shorthand"], ["ko"])
        target = ChatEngine(kept=["dc"])
        self.assertTrue(backup.apply(target, data))
        self.assertEqual(
            backup.restore_notes(target, data),
            "Abbreviations kept as typed restored; Undo leaves them.",
        )
        self.assertEqual(target.kept, {"ko"})

    def test_an_older_backup_leaves_them(self):
        target = ChatEngine(kept=["dc"])
        data = {"config": {"DdFreeStyle": "True"}}
        self.assertEqual(backup.restore_notes(target, data), "")
        self.assertEqual(target.kept, {"dc"})
        self.assertEqual(target.asked, [])

    def test_no_running_ngosen_leaves_them_out_of_the_file(self):
        self.assertNotIn("kept_shorthand", self.round_trip(fake_fcitx.FakeDBusHandler()))

    def test_a_restore_without_ngosen_says_why(self):
        line = backup.restore_notes(fake_fcitx.FakeDBusHandler(), {"kept_shorthand": ["ko"]})
        self.assertEqual(line, "Ngó Sen is not running. Type something with it, then try again.")

    def test_damaged_kept_keys_say_so_in_the_window_language(self):
        from i18n import _

        with tempfile.TemporaryDirectory() as tmp:
            path = os.path.join(tmp, "b.json")
            with open(path, "w", encoding="utf-8") as f:
                json.dump({"config": {}, "kept_shorthand": "ko"}, f)
            with mock.patch("core.backup._", side_effect=lambda text: "vi:" + _(text)):
                with self.assertRaisesRegex(ValueError, "^vi:"):
                    backup.load(path)

    def test_damaged_kept_keys_are_refused(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = os.path.join(tmp, "b.json")
            for kept in ("ko", [1], None):
                with self.subTest(kept):
                    with open(path, "w", encoding="utf-8") as f:
                        json.dump({"config": {}, "kept_shorthand": kept}, f)
                    with self.assertRaises(ValueError):
                        backup.load(path)


if __name__ == "__main__":
    unittest.main()
