# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
import json
import os
import tempfile
import unittest

# fake_fcitx puts the settings window on sys.path, so it has to come first.
# isort: off
import fake_fcitx
from chat_sample import ChatEngine
from core import backup, settings_snapshot
from core.ngosen_call import NO_REPLY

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
            "config": {"ModernStyle": "True"},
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
                "ModernStyle": False,
                "WaitSurroundingTimeoutMs": 5,
                "ToggleKey": {"0": "Control+space"},
            },
            "switches": [{"App": "kate", "Vietnamese": True}],
        }
        loaded = self.load(data)
        self.assertEqual(
            loaded["config"],
            {
                "ModernStyle": "False",
                "WaitSurroundingTimeoutMs": "5",
                "ToggleKey": {"0": "Control+space"},
            },
        )
        self.assertEqual(loaded["switches"], [{"App": "kate", "Vietnamese": "True"}])

    def test_null_still_clears_a_value(self):
        loaded = self.load({"macros": [{"Key": "vn", "Value": None}]})
        self.assertEqual(loaded["macros"], [{"Key": "vn", "Value": ""}])

    def test_a_macro_scope_is_kept(self):
        rows = [{"Key": "who", "Value": "WHO", "Scope": "English"}]
        self.assertEqual(self.load({"macros": rows})["macros"], rows)

    def test_lists_fcitx5_cannot_hold_are_refused(self):
        for data in (
            {"config": {"ToggleKey": ["Control+space"]}},
            {"macros": [{"Key": "vn", "Value": ["Việt Nam"]}]},
            {"macros": [{"Key": "vn", "Value": "Việt Nam", "Scope": "Vietnames"}]},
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
    def test_macros_with_symbols_from_an_older_backup_go_through_the_upgrade(self):
        older = [{"Key": ">=", "Value": "≥"}, {"Key": "hn", "Value": "Hà Nội"}]
        target = fake_fcitx.FakeDBusHandler()
        self.assertTrue(backup.apply(target, {"macros": older}))
        self.assertEqual(target.macros_saved_before_scopes, older)

    def test_macros_of_a_backup_with_scopes_come_back_as_saved(self):
        rows = [{"Key": ">=", "Value": "≥"}, {"Key": "hn", "Value": "Hà Nội"}]
        source = fake_fcitx.FakeDBusHandler(sub_configs={"ngosen-macro": rows})
        target = fake_fcitx.FakeDBusHandler()
        with tempfile.TemporaryDirectory() as tmp:
            path = os.path.join(tmp, "b.json")
            backup.export(source, path)
            self.assertTrue(backup.apply(target, backup.load(path)))
        self.assertEqual(target.sub_configs["ngosen-macro"], rows)
        self.assertFalse(hasattr(target, "macros_saved_before_scopes"))
        # A backup made before the mark, told by a scope on one of its macros.
        scoped = [*rows, {"Key": "who", "Value": "WHO", "Scope": "English"}]
        self.assertTrue(backup.apply(target, {"macros": scoped}))
        self.assertFalse(hasattr(target, "macros_saved_before_scopes"))

    def test_a_backup_made_through_a_ngosen_from_before_scopes_has_no_mark(self):
        rows = [{"Key": ">=", "Value": "≥"}]
        source = fake_fcitx.FakeDBusHandler(sub_configs={"ngosen-macro": rows})
        source.symbols_scoped = False
        target = fake_fcitx.FakeDBusHandler()
        with tempfile.TemporaryDirectory() as tmp:
            path = os.path.join(tmp, "b.json")
            backup.export(source, path)
            self.assertTrue(backup.apply(target, backup.load(path)))
        self.assertEqual(target.macros_saved_before_scopes, rows)

    def test_a_damaged_mark_is_refused(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = os.path.join(tmp, "b.json")
            with open(path, "w", encoding="utf-8") as f:
                f.write('{"macros": [], "macro_symbols_scoped": "yes"}')
            with self.assertRaises(ValueError):
                backup.load(path)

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

    def saved(self, source):
        with tempfile.TemporaryDirectory() as tmp:
            path = os.path.join(tmp, "b.json")
            backup.export(source, path)
            return backup.load(path)

    def test_abbreviations_turned_off_come_back(self):
        for here, there in ((["ko"], ["ae", "dc"]), (["ko"], []), ([], ["ko"])):
            with self.subTest(here=here, there=there):
                target = ChatEngine(kept=here)
                self.assertTrue(backup.apply(target, self.saved(ChatEngine(kept=there))))
                self.assertEqual(target.kept, set(there))

    def test_a_ngosen_without_the_list_writes_none_and_the_restore_leaves_it(self):
        data = self.saved(fake_fcitx.FakeDBusHandler())
        self.assertNotIn("kept_shorthand", data)
        target = ChatEngine(kept=["ko"])
        self.assertTrue(backup.apply(target, data))
        self.assertEqual(target.kept, {"ko"})

    def test_a_list_ngosen_did_not_give_writes_no_file(self):
        source = fake_fcitx.FakeDBusHandler()
        source.ngosen_answers = {"ChatShorthandList": NO_REPLY}
        with self.assertRaises(ValueError):
            self.saved(source)

    def test_an_abbreviation_that_could_not_be_changed_is_a_failure(self):
        data = self.saved(ChatEngine(kept=["ko"]))
        self.assertFalse(backup.apply(ChatEngine(refuses="disk full"), data))

    def test_a_ngosen_that_cannot_keep_one_loses_none(self):
        target = ChatEngine(kept=["ae"], missing=["KeepShorthandAsTyped"])
        for keys in (["ko"], []):
            self.assertFalse(backup.apply(target, {"kept_shorthand": keys}))
            self.assertEqual(target.kept, {"ae"}, keys)

    def test_restoring_again_after_a_failed_save_still_saves(self):
        target = ChatEngine(refuses="disk full", holds=True)
        self.assertFalse(backup.apply(target, {"kept_shorthand": ["ko"]}))
        self.assertFalse(backup.apply(target, {"kept_shorthand": ["ko"]}), "only in memory")
        target.refuses = ""
        self.assertTrue(backup.apply(target, {"kept_shorthand": ["ko"]}))

    def test_a_table_that_could_not_be_read_is_not_an_empty_list(self):
        self.assertNotIn("kept_shorthand", self.saved(ChatEngine(table={})))
        self.assertFalse(backup.apply(ChatEngine(table={}), {"kept_shorthand": ["ko"]}))

    def test_a_damaged_list_is_refused_before_anything_changes(self):
        for keys in ([""], ["ko", " "], ["k\to"], ["ko\n"], ["ko\u200b"], ["ko\0"], [5], "ko"):
            with self.subTest(keys), tempfile.TemporaryDirectory() as tmp:
                path = os.path.join(tmp, "b.json")
                with open(path, "w", encoding="utf-8") as f:
                    json.dump({"kept_shorthand": keys}, f)
                with self.assertRaises(ValueError):
                    backup.load(path)

    def test_undoing_a_restore_brings_back_the_ones_from_before(self):
        target = ChatEngine(kept=["ae"])
        before = settings_snapshot.take(target, with_kept=True)
        self.assertTrue(backup.apply(target, self.saved(ChatEngine(kept=["ko"]))))
        self.assertTrue(settings_snapshot.restore(target, before))
        self.assertEqual(target.kept, {"ae"})

    def test_undoing_another_change_leaves_them(self):
        target = ChatEngine(kept=["ae"])
        before = settings_snapshot.take(target)
        target.call_ngosen("KeepShorthandAsTyped", "ko")
        self.assertTrue(settings_snapshot.restore(target, before))
        self.assertEqual(target.kept, {"ae", "ko"})

    def test_what_each_app_has_comes_back(self):
        lists = {
            "teencode_apps": [{"App": "discord"}],
            "vim_apps": [{"App": "kitty"}],
            "latex_apps": [{"App": "obsidian"}],
            "input_method_apps": [{"App": "kate", "Value": "VNI"}],
            "charset_apps": [{"App": "misa", "Value": "TCVN3 (ABC)"}],
        }
        source = fake_fcitx.FakeDBusHandler(sub_configs=lists)
        target = fake_fcitx.FakeDBusHandler()
        with tempfile.TemporaryDirectory() as tmp:
            path = os.path.join(tmp, "b.json")
            backup.export(source, path)
            self.assertTrue(backup.apply(target, backup.load(path)))
        self.assertEqual({name: target.sub_configs[name] for name in lists}, lists)

    def test_a_list_with_a_row_naming_no_app_is_refused(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = os.path.join(tmp, "b.json")
            for row in ({}, {"App": ""}, {"App": "kitty\nfoot"}, {"App": None}):
                with self.subTest(row), self.assertRaises(ValueError):
                    with open(path, "w", encoding="utf-8") as f:
                        json.dump({"vim_apps": [{"App": "kitty"}, row]}, f)
                    backup.load(path)

    def test_a_backup_holding_dropped_settings_restores_the_rest(self):
        target = fake_fcitx.FakeDBusHandler()
        data = {
            "config": {"GuessSayings": "True", "EmojiSuggestions": "False", "FixTypos": "False"},
            "suggest_apps": [{"App": "kate"}],
            "emoji_apps": [{"App": "zalo"}],
            "emoji_words": [{"Keyword": "sếp", "Emoji": "👔"}],
            "teencode_apps": [{"App": "discord"}],
        }
        with tempfile.TemporaryDirectory() as tmp:
            path = os.path.join(tmp, "b.json")
            with open(path, "w", encoding="utf-8") as f:
                json.dump(data, f)
            self.assertTrue(backup.apply(target, backup.load(path)))
        self.assertEqual(target.values["FixTypos"], "False")
        self.assertFalse({"suggest_apps", "emoji_apps", "emoji_words"} & set(target.sub_configs))
        self.assertEqual(target.sub_configs["teencode_apps"], [{"App": "discord"}])

    def test_restoring_says_when_dropped_features_were_left_out(self):
        for held in (
            {"suggest_apps": [{"App": "kate"}]},
            {"emoji_words": [{"Keyword": "sếp", "Emoji": "👔"}]},
            {"config": {"GuessSayings": "True"}},
        ):
            with self.subTest(held):
                self.assertIn("left out", backup.restored_line("/x/b.json", held))

    def test_restoring_is_silent_about_dropped_features_never_used(self):
        held = {
            "config": {"GuessSayings": "False", "EmojiSuggestions": "True"},
            "suggest_apps": [],
            "emoji_words": [],
        }
        self.assertEqual(backup.restored_line("/x/b.json", held), "Restored from b.json.")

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
            data = {"config": {"ModernStyle": "False", mark: "False"}}
            self.assertTrue(backup.apply(target, data))
            self.assertEqual(target.values["ModernStyle"], "False")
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


if __name__ == "__main__":
    unittest.main()
