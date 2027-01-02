# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""The per-app page: what it lists, adding an app, and changing one with Undo."""

import os
import shutil
import tempfile
import unittest
from unittest import mock

from core.app_names import AppNames
from core.brand import APP_ID
from core.per_app import CHARSET, LATEX, METHOD, TEENCODE, VIM
from fake_fcitx import OlderFcitx
from qtpy.QtCore import QEvent, Qt
from qtpy.QtTest import QTest
from qtpy.QtWidgets import QApplication, QFrame, QLabel
from support import FakeDBusHandler, app  # noqa: F401
from ui import search
from ui.components import KeyCap
from ui.main_window import NgoSenSettingsWindow

from core import per_app_page

TABLES = {
    "app_rules": [
        {"App": "kate", "Mode": "0"},
        {"App": "kate.desktop", "Mode": "5"},
        {"App": "writer", "Mode": "5"},
    ],
    "app_switches": [{"App": "kitty", "Vietnamese": "False"}],
    "teencode_apps": [{"App": "zalo"}, {"App": "discord"}],
    "vim_apps": [{"App": "kate"}],
}


def settle():
    # Rows drawn before are deleted on the event loop, which tests do not run.
    app.sendPostedEvents(None, QEvent.DeferredDelete)


def tables():
    return {name: [dict(row) for row in rows] for name, rows in TABLES.items()}


class PerAppTestCase(unittest.TestCase):
    def setUp(self):
        self.config = tempfile.mkdtemp(prefix="ngosen-per-app-page-")
        self.addCleanup(shutil.rmtree, self.config, ignore_errors=True)
        patcher = mock.patch.dict(os.environ, {"XDG_CONFIG_HOME": self.config})
        patcher.start()
        self.addCleanup(patcher.stop)
        no_apps = mock.patch("core.app_names.data_dirs", return_value=[])
        no_apps.start()
        self.addCleanup(no_apps.stop)


class CoreTest(PerAppTestCase):
    def listing(self, values=None, fake=None, env=None, **configs):
        self.fake = fake or FakeDBusHandler(values=values, sub_configs=configs or tables())
        listing = per_app_page.PerAppList(self.fake, names=AppNames([self.config]), env=env or {})
        self.assertTrue(listing.load())
        return listing

    def row(self, listing, key):
        return next(r for r in listing.rows() if r.key == key)

    def opens(self, *apps):
        self.fake.ngosen_answers = {"OpenApps": list(apps)}

    def test_a_line_says_what_differs_from_other_apps(self):
        rows = {r.key: r.summary for r in self.listing({"ToggleScope": "Each app"}).rows()}
        self.assertEqual(
            rows,
            {
                "discord": "Teencode",
                "kate": "Start in English (kate), Preedit (kate.desktop) · Vim mode",
                "kitty": "Remembered: English",
                "writer": "Preedit",
                "zalo": "Teencode",
            },
        )

    def test_two_spellings_with_different_modes_become_one_when_one_is_picked(self):
        listing = self.listing()
        self.assertEqual(self.row(listing, "kate").mode, per_app_page.MIXED)
        listing.set_mode("kate", "Sen")
        self.assertEqual(
            self.fake.sub_configs["app_rules"],
            [{"App": "writer", "Mode": "5"}, {"App": "kate", "Mode": "2"}],
        )
        self.assertEqual(self.row(listing, "kate").mode, "Sen")
        self.assertNotIn(per_app_page.MIXED, dict(self.row(listing, "kate").modes))

    def test_a_mode_is_undone_to_both_spellings(self):
        listing = self.listing()
        _message, _error, undo = listing.set_mode("kate", "Sen")
        self.assertIs(undo(), True)
        self.assertEqual(self.fake.sub_configs["app_rules"], TABLES["app_rules"])

    def test_off_locks_the_switches_only_when_the_switch_key_cannot_turn_it_on(self):
        for scope, locked in (("All apps", True), ("Each app", False)):
            listing = self.listing({"ToggleScope": scope}, app_rules=[{"App": "vlc", "Mode": "0"}])
            row = self.row(listing, "vlc")
            self.assertEqual([bool(s.locked) for s in row.switches], [locked] * 3)
            self.assertEqual(bool(row.mode_hint), not locked)

    def test_a_switch_that_does_nothing_says_why(self):
        listing = self.listing({"AutoNonVnRestore": "False", "OutputCharset": "TCVN3 (ABC)"})
        row = self.row(listing, "zalo")
        locked = {s.table: bool(s.locked) for s in row.switches}
        self.assertEqual(locked, {TEENCODE: True, VIM: False, LATEX: True})

    def test_teencode_has_nothing_to_do_in_an_app_that_types_bian(self):
        def locked(values=None, **tables):
            row = self.row(self.listing(values, **tables), "zalo")
            return next(bool(s.locked) for s in row.switches if s.table == TEENCODE)

        self.assertFalse(locked())
        self.assertTrue(locked({"InputMethod": "BiAn"}))
        self.assertTrue(locked(input_method_apps=[{"App": "zalo", "Value": "BiAn"}]))
        telex = [{"App": "zalo", "Value": "Telex"}]
        self.assertFalse(locked({"InputMethod": "BiAn"}, input_method_apps=telex))

    def choice(self, listing, key, table):
        return next(c for c in self.row(listing, key).choices if c.table == table)

    def test_an_input_method_of_its_own_is_saved_and_undone(self):
        listing = self.listing({"InputMethod": "Telex"})
        self.assertEqual(self.choice(listing, "zalo", METHOD).value, per_app_page.LIKE_OTHERS)
        self.assertEqual(
            self.choice(listing, "zalo", METHOD).options[0][1], "Like other apps (Telex)"
        )
        _message, error, undo = listing.set_choice("zalo", METHOD, "VNI")
        self.assertFalse(error)
        self.assertEqual(
            self.fake.sub_configs["input_method_apps"], [{"App": "zalo", "Value": "VNI"}]
        )
        self.assertEqual(self.row(listing, "zalo").summary, "VNI · Teencode")
        self.assertIs(undo(), True)
        self.assertEqual(self.fake.sub_configs["input_method_apps"], [])
        listing.set_choice("zalo", METHOD, "VNI")
        listing.set_choice("zalo", METHOD, per_app_page.LIKE_OTHERS)
        self.assertEqual(self.fake.sub_configs["input_method_apps"], [])

    def test_a_retired_input_method_is_listed_only_where_an_app_has_it(self):
        listing = self.listing(
            input_method_apps=[{"App": "kate", "Value": "VIQR"}, {"App": "zalo", "Value": "VNI"}]
        )
        self.assertEqual(self.choice(listing, "kate", METHOD).value, "VIQR")
        self.assertNotIn("VIQR", dict(self.choice(listing, "zalo", METHOD).options))

    def test_a_value_the_engine_does_not_know_reads_as_like_other_apps(self):
        listing = self.listing(charset_apps=[{"App": "kate", "Value": "no such charset"}])
        self.assertEqual(self.choice(listing, "kate", CHARSET).value, per_app_page.LIKE_OTHERS)

    def test_two_spellings_with_different_charsets_say_which_is_which(self):
        listing = self.listing(
            charset_apps=[
                {"App": "kate", "Value": "Unicode"},
                {"App": "kate.desktop", "Value": "TCVN3 (ABC)"},
            ]
        )
        choice = self.choice(listing, "kate", CHARSET)
        self.assertEqual(choice.value, per_app_page.MIXED)
        self.assertIn("TCVN3 (ABC) (kate.desktop)", dict(choice.options)[per_app_page.MIXED])

    def test_latex_follows_the_charset_of_the_app(self):
        for shared, own, locked in (
            ("Unicode", "TCVN3 (ABC)", True),
            ("TCVN3 (ABC)", "Unicode", False),
        ):
            listing = self.listing(
                {"OutputCharset": shared}, charset_apps=[{"App": "kate", "Value": own}]
            )
            latex = next(s for s in self.row(listing, "kate").switches if s.table == LATEX)
            self.assertEqual(bool(latex.locked), locked)

    def test_no_vietnamese_locks_the_choices_and_leaves_them_out_of_the_line(self):
        listing = self.listing(
            {"ToggleScope": "All apps"},
            app_rules=[{"App": "vlc", "Mode": "0"}],
            input_method_apps=[{"App": "vlc", "Value": "VNI"}],
        )
        row = self.row(listing, "vlc")
        self.assertEqual([bool(c.locked) for c in row.choices], [True, True])
        self.assertEqual(row.summary, "No Vietnamese")

    def test_custom_without_keys_says_so(self):
        configs = {"input_method_apps": [{"App": "kate", "Value": "Custom"}]}
        self.assertTrue(self.choice(self.listing(**configs), "kate", METHOD).hint)
        configs["custom_keymap"] = [{"Key": "s", "Value": "DauSac"}]
        listing = self.listing({"EnableCustomKeymap": "True"}, **configs)
        self.assertEqual(self.choice(listing, "kate", METHOD).hint, "")

    def test_an_older_ngosen_shows_no_choice_it_cannot_save(self):
        fake = FakeDBusHandler(
            sub_configs=tables(), absent_tables=("input_method_apps", "charset_apps")
        )
        listing = self.listing(fake=fake)
        self.assertFalse(listing.older)
        self.assertEqual([c.shown for c in self.row(listing, "kate").choices], [False, False])

    def test_a_mode_picked_here_forgets_the_language_the_switch_key_left(self):
        listing = self.listing({"ToggleScope": "Each app"})
        _message, _error, undo = listing.set_mode("kitty", "Preedit")
        self.assertEqual(self.fake.sub_configs["app_switches"], [])
        self.assertIs(undo(), True)
        self.assertEqual(self.fake.sub_configs["app_switches"], TABLES["app_switches"])
        self.assertEqual(self.fake.sub_configs["app_rules"], TABLES["app_rules"])

    def test_a_language_no_longer_used_is_kept_when_a_mode_is_picked(self):
        listing = self.listing({"ToggleScope": "All apps"})
        listing.set_mode("kitty", "Preedit")
        self.assertEqual(self.fake.sub_configs["app_switches"], TABLES["app_switches"])

    def test_the_scope_is_read_again_before_a_language_is_forgotten(self):
        listing = self.listing({"ToggleScope": "Each app"})
        self.fake.values["ToggleScope"] = "All apps"
        listing.set_mode("kitty", "Preedit")
        self.assertEqual(self.fake.sub_configs["app_switches"], TABLES["app_switches"])

    def test_removing_an_app_takes_everything_and_undo_puts_it_all_back(self):
        listing = self.listing({"ToggleScope": "Each app"})
        message, error, undo = listing.remove("kate")
        self.assertEqual((message, error), ("kate is like other apps now.", False))
        self.assertEqual(self.fake.sub_configs["app_rules"], [{"App": "writer", "Mode": "5"}])
        self.assertEqual(self.fake.sub_configs[VIM], [])
        self.assertNotIn("kate", [r.key for r in listing.rows()])
        self.assertIs(undo(), True)
        self.assertEqual({t: self.fake.sub_configs[t] for t in TABLES}, TABLES)

    def test_undo_of_a_removal_says_what_the_keyboard_set_again(self):
        listing = self.listing()
        _message, _error, undo = listing.remove("kate")
        self.fake.sub_configs["app_rules"].append({"App": "kate", "Mode": "2"})
        self.assertEqual(undo(), "Not all put back in kate: it was set again from the keyboard.")
        self.assertEqual(self.fake.sub_configs["app_rules"][-1], {"App": "kate", "Mode": "2"})
        self.assertEqual(self.fake.sub_configs[VIM], TABLES[VIM])

    def test_a_removal_that_fails_halfway_changes_nothing(self):
        listing = self.listing()
        write = self.fake.set_sub_config_list
        self.fake.set_sub_config_list = lambda path, root, rows: (
            path != VIM and write(path, root, rows)
        )
        _message, error, undo = listing.remove("kate")
        self.assertTrue(error)
        self.assertIsNone(undo)
        self.assertEqual(self.fake.sub_configs, TABLES)

    def test_undo_leaves_the_language_when_the_keyboard_picked_a_mode_since(self):
        listing = self.listing({"ToggleScope": "Each app"})
        _message, _error, undo = listing.set_mode("kitty", "Sen")
        self.fake.sub_configs["app_rules"][-1]["Mode"] = "5"
        self.assertEqual(undo(), "Not all put back in kitty: it was set again from the keyboard.")
        self.assertEqual(self.fake.sub_configs["app_rules"][-1], {"App": "kitty", "Mode": "5"})
        self.assertEqual(self.fake.sub_configs["app_switches"], [])

    def test_a_retried_undo_still_leaves_a_mode_picked_since(self):
        listing = self.listing({"ToggleScope": "Each app"})
        _message, _error, undo = listing.set_mode("kitty", "Sen")
        write = self.fake.set_sub_config_list
        self.fake.set_sub_config_list = lambda path, root, rows: (
            path != "app_switches" and write(path, root, rows)
        )
        self.assertIs(undo(), False)
        self.fake.set_sub_config_list = write
        self.fake.sub_configs["app_rules"].append({"App": "kitty", "Mode": "2"})
        undo()
        self.assertEqual(self.fake.sub_configs["app_switches"], [])

    def test_undo_brings_the_language_back_after_a_failed_refresh(self):
        listing = self.listing({"ToggleScope": "Each app"})
        write = self.fake.set_sub_config_list

        def then_reads_fail(*args):
            if args[0] == "app_switches":
                self.fake.failing_tables = {TEENCODE}
            return write(*args)

        self.fake.set_sub_config_list = then_reads_fail
        _message, _error, undo = listing.set_mode("kitty", "Sen")
        self.fake.set_sub_config_list = write
        self.fake.failing_tables = set()
        self.assertIs(undo(), True)
        self.assertEqual(self.fake.sub_configs["app_switches"], TABLES["app_switches"])

    def test_only_what_takes_the_last_language_off_needs_asking(self):
        listing = self.listing({"ToggleScope": "Each app"})
        self.assertTrue(listing.empties_languages("kitty"))
        self.fake.values["ToggleScope"] = "All apps"
        self.assertFalse(listing.empties_languages("kitty"))
        self.assertTrue(listing.empties_languages("kitty", removing=True))
        self.fake.values["ToggleScope"] = "Each app"
        self.fake.sub_configs["app_switches"] = []
        self.assertFalse(listing.empties_languages("kitty", removing=True))

    def test_the_language_is_the_last_thing_a_removal_writes(self):
        listing = self.listing(
            app_switches=[{"App": "kate", "Vietnamese": "True"}],
            **{t: rows for t, rows in tables().items() if t != "app_switches"},
        )
        writes = []
        write = self.fake.set_sub_config_list
        self.fake.set_sub_config_list = lambda *args: writes.append(args[0]) or write(*args)
        listing.remove("kate")
        self.assertEqual(writes, ["app_rules", VIM, "app_switches"])

    def test_a_rollback_that_fails_too_can_be_tried_again(self):
        listing = self.listing()
        write = self.fake.set_sub_config_list
        writes = []

        def only_the_first(*args):
            writes.append(args)
            return len(writes) == 1 and write(*args)

        self.fake.set_sub_config_list = only_the_first
        _message, error, undo = listing.remove("kate")
        self.assertTrue(error)
        self.assertNotEqual(self.fake.sub_configs, TABLES)
        self.assertIs(undo(), False)
        self.fake.set_sub_config_list = write
        self.assertIs(undo(), True)
        self.assertEqual(self.fake.sub_configs, TABLES)

    def test_what_an_older_ngosen_cannot_save_cannot_be_removed(self):
        conf = os.path.join(self.config, "fcitx5", "conf")
        os.makedirs(conf)
        with open(os.path.join(conf, "ngosen-vim-apps.conf"), "w", encoding="utf-8") as f:
            f.write("kate\n")
        fake = FakeDBusHandler(sub_configs=tables(), absent_tables=(VIM, LATEX))
        listing = self.listing(fake=fake)
        self.assertFalse(self.row(listing, "kate").removable)
        self.assertTrue(self.row(listing, "zalo").removable)

    def test_two_languages_of_one_app_say_which_is_which(self):
        listing = self.listing(
            {"ToggleScope": "Each app"},
            app_switches=[
                {"App": "foo", "Vietnamese": "True"},
                {"App": "foo.desktop", "Vietnamese": "False"},
            ],
        )
        self.assertEqual(
            self.row(listing, "foo").language, "Vietnamese (foo), English (foo.desktop)"
        )

    def test_apps_of_the_same_name_are_told_apart(self):
        listing = self.listing()
        names = {"kate": "Kate", "org.kde.kate": "Kate"}
        listing.names = mock.Mock(**{"name.side_effect": lambda app: names.get(app, app)})
        self.opens("org.kde.kate", "kate", "vlc")
        self.assertEqual(
            [name for _key, name, _listed in listing.offer().apps],
            ["Kate (org.kde.kate)", "Kate (kate)", "vlc"],
        )
        self.assertEqual(self.row(listing, "kate").name, "Kate")

    def test_nothing_is_written_when_the_lists_cannot_be_read(self):
        listing = self.listing()
        self.fake.failing_tables = {TEENCODE}
        message, error, undo = listing.set_switch("zalo", VIM, True)
        self.assertEqual((message, error, undo), (per_app_page.read_failed_text(), True, None))
        self.assertEqual(self.fake.sub_configs, TABLES)

    def test_an_app_put_back_to_be_like_the_others_stays_in_sight(self):
        listing = self.listing()
        message, _error, _undo = listing.set_switch("zalo", TEENCODE, False)
        self.assertEqual(message, "Saved for zalo: Like other apps.")
        self.assertEqual(self.row(listing, "zalo").summary, "Like other apps")

    def test_adding_an_app_writes_nothing(self):
        listing = self.listing()
        listing.add("vesktop")
        self.assertEqual(self.row(listing, "vesktop").summary, "Like other apps")
        self.assertEqual(self.fake.sub_configs, TABLES)
        listing.set_switch("vesktop", VIM, True)
        self.assertEqual(self.fake.sub_configs[VIM], [{"App": "kate"}, {"App": "vesktop"}])

    def test_the_offer_lists_open_apps_once_and_never_this_window(self):
        listing = self.listing()
        self.opens(APP_ID, "python3.12", "main.py", "vesktop.desktop", "vesktop", "kate")
        offer = listing.offer()
        self.assertEqual(offer.apps, [("vesktop", "vesktop", False), ("kate", "kate", True)])
        self.assertFalse(offer.open_check)

    def test_an_empty_offer_on_gnome_leads_to_the_check_page(self):
        gnome = {"XDG_CURRENT_DESKTOP": "ubuntu:GNOME"}
        self.assertTrue(self.listing(env=gnome).offer().open_check)
        self.assertFalse(self.listing(env={"XDG_CURRENT_DESKTOP": "KDE"}).offer().open_check)
        listing = self.listing(env=gnome)
        self.opens("kate")
        self.assertFalse(listing.offer().open_check)

    def test_an_older_ngosen_shows_no_switch_it_cannot_save(self):
        listing = self.listing(
            fake=FakeDBusHandler(sub_configs=tables(), absent_tables=(VIM, LATEX))
        )
        self.assertTrue(listing.older)
        shown = {s.table: s.shown for s in self.row(listing, "zalo").switches}
        self.assertEqual(shown, {TEENCODE: True, VIM: False, LATEX: False})

    def test_remembered_languages_show_only_when_the_switch_is_per_app(self):
        for scope, shown in (("Each app", True), ("All apps", False)):
            keys = [r.key for r in self.listing({"ToggleScope": scope}).rows()]
            self.assertEqual("kitty" in keys, shown)

    def test_an_older_ngosen_without_the_switch_setting_remembers_per_app(self):
        listing = self.listing()
        listing.values = {"ModeMenuKey": {}}
        self.assertIn("kitty", [r.key for r in listing.rows()])

    def test_the_empty_text_names_the_mode_menu_key(self):
        self.assertNotIn("press", per_app_page.empty_text({}))
        self.assertIn("Ctrl+`", per_app_page.empty_text({"ModeMenuKey": {"0": "Control+grave"}}))


class QtPageTest(PerAppTestCase):
    def window(self, fake, show=False):
        window = NgoSenSettingsWindow(dbus_handler=fake)
        page = window.show_page("per-app")
        self.addCleanup(window.close)
        if show:
            window.show()
            QApplication.setActiveWindow(window)
        return window, page

    def box(self, page, key, table):
        return page.app_rows[key].switches[table][0]

    def pick_mode(self, page, key, mode):
        box = page.app_rows[key].mode.combo
        box.setCurrentIndex(box.findData(mode))
        box.activated.emit(box.currentIndex())

    def offers(self, page):
        settle()
        return {b.text(): b for b in page.offered.values()}

    def test_the_page_is_in_the_sidebar_after_advanced(self):
        window, _page = self.window(FakeDBusHandler(sub_configs=tables()))
        names = [
            window.sidebar.item(i).text()
            for i in range(window.sidebar.count())
            if not window.sidebar.item(i).isHidden()
        ]
        self.assertEqual(names[names.index("Advanced") + 1], "Per app")
        self.assertTrue(window.back_button.isHidden())

    def test_a_row_opens_to_its_settings_and_closes(self):
        _window, page = self.window(FakeDBusHandler(sub_configs=tables()))
        row = page.app_rows["zalo"]
        self.assertTrue(row.body.isHidden())
        row.header.arrow.click()
        self.assertFalse(row.body.isHidden())
        self.assertEqual(row.header.arrow.accessibleName(), "Close settings of zalo")
        row.header.arrow.click()
        self.assertTrue(row.body.isHidden())

    def test_a_switch_saves_at_once_and_undoes(self):
        fake = FakeDBusHandler(sub_configs=tables())
        window, page = self.window(fake, show=True)
        self.box(page, "zalo", VIM).click()
        self.assertEqual(fake.sub_configs[VIM], [{"App": "kate"}, {"App": "zalo"}])
        self.assertEqual(window.message_bar.label.text(), "Saved for zalo: Teencode · Vim mode.")
        window.undo()
        self.assertEqual(fake.sub_configs[VIM], TABLES[VIM])
        self.assertFalse(self.box(page, "zalo", VIM).isChecked())

    def test_an_undo_that_failed_can_be_tried_again(self):
        fake = FakeDBusHandler(sub_configs=tables())
        window, page = self.window(fake, show=True)
        self.box(page, "zalo", VIM).click()
        with mock.patch.object(fake, "set_sub_config_list", return_value=False):
            window.undo()
        self.assertTrue(window.message_bar.undo_button.isVisibleTo(window))
        window.undo()
        self.assertEqual(fake.sub_configs[VIM], TABLES[VIM])

    def test_picking_a_mode_saves_it(self):
        fake = FakeDBusHandler(sub_configs=tables())
        _window, page = self.window(fake)
        self.pick_mode(page, "zalo", "Off")
        self.assertIn({"App": "zalo", "Mode": "0"}, fake.sub_configs["app_rules"])
        self.assertFalse(self.box(page, "zalo", VIM).isEnabled())
        self.pick_mode(page, "zalo", per_app_page.LIKE_OTHERS)
        self.assertEqual(fake.sub_configs["app_rules"], TABLES["app_rules"])

    def test_picking_an_input_method_and_a_charset_saves_them(self):
        fake = FakeDBusHandler(sub_configs=tables())
        window, page = self.window(fake, show=True)
        for table, value in ((METHOD, "VNI"), (CHARSET, "TCVN3 (ABC)")):
            box = page.app_rows["zalo"].choices[table].combo
            box.setCurrentIndex(box.findData(value))
            box.activated.emit(box.currentIndex())
            self.assertEqual(fake.sub_configs[table], [{"App": "zalo", "Value": value}])
        self.assertEqual(
            page.app_rows["zalo"].header.summary.text(), "VNI · TCVN3 (ABC) · Teencode"
        )
        self.assertFalse(self.box(page, "zalo", LATEX).isEnabled())
        window.undo()
        self.assertEqual(fake.sub_configs[CHARSET], [])
        self.assertEqual(
            page.app_rows["zalo"].choices[CHARSET].combo.currentData(), per_app_page.LIKE_OTHERS
        )

    def test_an_older_ngosen_hides_the_choices_with_their_names(self):
        fake = FakeDBusHandler(sub_configs=tables(), absent_tables=(METHOD, CHARSET))
        _window, page = self.window(fake)
        row = page.app_rows["zalo"]
        for choice in row.choices.values():
            self.assertTrue(choice.isHidden())
            self.assertTrue(row.form.labelForField(choice).isHidden())

    def test_removing_an_app_moves_focus_to_the_next_and_undoes(self):
        fake = FakeDBusHandler(sub_configs=tables())
        window, page = self.window(fake, show=True)
        row = page.app_rows["discord"]
        row.set_open(True)
        row.remove.setFocus()
        row.remove.click()
        self.assertNotIn("discord", page.app_rows)
        self.assertIs(QApplication.focusWidget(), page.app_rows["kate"].header.arrow)
        window.undo()
        self.assertIn("discord", page.app_rows)

    def test_removing_the_last_app_moves_focus_to_add(self):
        fake = FakeDBusHandler(sub_configs={TEENCODE: [{"App": "zalo"}]})
        _window, page = self.window(fake, show=True)
        row = page.app_rows["zalo"]
        row.set_open(True)
        row.remove.setFocus()
        row.remove.click()
        self.assertIs(QApplication.focusWidget(), page.add)
        self.assertTrue(page.empty.isVisibleTo(page))

    def test_choosing_an_open_app_adds_it_open(self):
        fake = FakeDBusHandler(sub_configs=tables())
        fake.ngosen_answers = {"OpenApps": ["vesktop", "zalo"]}
        _window, page = self.window(fake, show=True)
        page.add.click()
        offers = self.offers(page)
        self.assertEqual(list(offers), ["vesktop", "zalo (already here)"])
        fake.ngosen_answers = {"OpenApps": ["gedit", "vesktop", "zalo"]}
        _window._refresh_statuses()
        offers = self.offers(page)
        self.assertEqual(list(offers), ["gedit", "vesktop", "zalo (already here)"])
        self.assertIs(QApplication.focusWidget(), offers["vesktop"])
        offers["vesktop"].click()
        self.assertTrue(page.offer.isHidden())
        row = page.app_rows["vesktop"]
        self.assertFalse(row.body.isHidden())
        self.assertIs(QApplication.focusWidget(), row.mode.combo)
        self.assertEqual(fake.sub_configs, TABLES)

    def test_the_tray_menu_opens_the_row_of_the_app_in_use(self):
        fake = FakeDBusHandler(sub_configs=tables())
        window, page = self.window(fake, show=True)
        window.start_on("per-app", app="vesktop.desktop")
        row = page.app_rows["vesktop"]
        self.assertFalse(row.body.isHidden())
        self.assertIs(QApplication.focusWidget(), row.mode.combo)
        for name in ("python3", APP_ID):
            window.start_on("per-app", app=name)
        self.assertEqual(sorted(page.app_rows), ["discord", "kate", "vesktop", "writer", "zalo"])
        self.assertEqual(fake.sub_configs, tables())

    def test_an_empty_offer_on_gnome_opens_the_check_page(self):
        fake = FakeDBusHandler(sub_configs=tables())
        window, page = self.window(fake)
        page.list.env = {"XDG_CURRENT_DESKTOP": "GNOME"}
        page.add.click()
        with mock.patch.object(window, "show_page") as show:
            self.offers(page)["Check my machine"].click()
        show.assert_called_once_with("check")

    def test_adding_waits_for_a_newer_ngosen(self):
        fake = FakeDBusHandler(sub_configs=tables(), absent_tables=(VIM, LATEX))
        window, page = self.window(fake)
        self.assertFalse(page.add.isEnabled())
        self.assertTrue(page.older.isVisibleTo(page))
        fake.absent_tables.clear()
        window._refresh_statuses()
        self.assertTrue(page.add.isEnabled())
        self.assertFalse(page.older.isVisibleTo(page))

    def test_forgetting_the_last_language_asks_first(self):
        fake = FakeDBusHandler(values={"ToggleScope": "Each app"}, sub_configs=tables())
        _window, page = self.window(fake)
        with mock.patch("ui.pages.per_app.confirm", return_value=False) as asked:
            page.app_rows["kitty"].forget.click()
        asked.assert_called_once()
        self.assertEqual(fake.sub_configs["app_switches"], TABLES["app_switches"])
        with mock.patch("ui.pages.per_app.confirm", return_value=True):
            page.app_rows["kitty"].forget.click()
        self.assertEqual(fake.sub_configs["app_switches"], [])

    def test_whatever_forgets_the_last_language_asks_first(self):
        fake = FakeDBusHandler(values={"ToggleScope": "Each app"}, sub_configs=tables())
        _window, page = self.window(fake)
        row = page.app_rows["kitty"]
        with mock.patch("ui.pages.per_app.confirm", return_value=False) as asked:
            self.pick_mode(page, "kitty", "Sen")
            row.remove.click()
        self.assertEqual(asked.call_count, 2)
        self.assertEqual(fake.sub_configs, TABLES)
        self.assertEqual(row.mode.combo.currentData(), per_app_page.LIKE_OTHERS)

    def test_a_failed_read_is_not_an_empty_list(self):
        fake = FakeDBusHandler(sub_configs=tables(), failing_tables={TEENCODE})
        _window, page = self.window(fake)
        self.assertEqual(page.empty.text(), per_app_page.read_failed_text())
        self.assertFalse(page.add.isEnabled())

    def test_the_page_follows_the_keyboard_and_keeps_focus(self):
        fake = FakeDBusHandler(sub_configs=tables())
        window, page = self.window(fake, show=True)
        row = page.app_rows["zalo"]
        row.set_open(True)
        self.box(page, "zalo", VIM).setFocus()
        fake.sub_configs[TEENCODE].insert(0, {"App": "anki"})
        fake.sub_configs[VIM].append({"App": "zalo"})
        window._refresh_statuses()
        self.assertIn("anki", page.app_rows)
        self.assertTrue(self.box(page, "zalo", VIM).isChecked())
        self.assertIs(QApplication.focusWidget(), self.box(page, "zalo", VIM))
        self.assertFalse(row.body.isHidden())

    def test_rows_stay_in_order_when_apps_come_and_go(self):
        fake = FakeDBusHandler(sub_configs=tables())
        window, page = self.window(fake)
        fake.sub_configs[TEENCODE] = [{"App": "zalo"}, {"App": "anki"}, {"App": "xed"}]
        window._refresh_statuses()
        rows = page.lines.rows
        keys = [rows.itemAt(i).widget().key for i in range(1, rows.count())]
        self.assertEqual(keys, ["anki", "kate", "writer", "xed", "zalo"])

    def test_tab_reaches_every_row_in_order_before_the_bottom_bar(self):
        fake = FakeDBusHandler(sub_configs=tables())
        window, page = self.window(fake, show=True)
        for row in page.app_rows.values():
            row.set_open(True)
        fake.ngosen_answers = {"OpenApps": ["vesktop"]}
        page.add.click()
        fake.sub_configs[TEENCODE].append({"App": "anki"})
        window._refresh_statuses()
        order = ["anki", "discord", "kate", "writer", "zalo"]
        rows = [c for key in order for c in page.app_rows[key].controls()]
        expected = [page.offered["vesktop"], *rows]
        # Tab skips what is hidden or greyed, so what it reaches is what the keyboard can use.
        expected = [c for c in expected if c.isVisible() and c.isEnabled()]
        self.assertIn(page.app_rows["kate"].mode.combo, expected)
        page.add.setFocus()
        reached = []
        for _step in range(200):
            QTest.keyClick(QApplication.focusWidget(), Qt.Key_Tab)
            if QApplication.focusWidget() is window.btn_reset:
                break
            reached.append(QApplication.focusWidget())
        self.assertEqual(reached[: len(expected)], expected)
        # The keys below the list come next, and nothing else.
        after = reached[len(expected) :]
        self.assertTrue(window.open_setting("ModeMenuKey"))
        self.assertIs(after[0], QApplication.focusWidget())
        self.assertTrue(window.open_setting("ShowModeLatex"))
        self.assertIs(after[-1], QApplication.focusWidget())
        # The key, its clear button, the link to the rest of its hint, the scope and the menu switches.
        self.assertEqual(len(after), 7)
        self.assertIn("Learn more", after[2].text())

    def test_the_keys_stay_before_the_bottom_bar_after_an_undo(self):
        window, page = self.window(FakeDBusHandler(), show=True)
        # Adding a page puts the order right too, so all of them come first.
        window._build_all_pages()
        window.reload_pages()
        # What the next event loop pass does: the new controls show and the old ones go.
        QApplication.sendPostedEvents()
        QApplication.sendPostedEvents(None, QEvent.DeferredDelete)
        page.add.setFocus()
        reached = []
        while not reached or reached[-1] not in (*window._bottom_buttons, page.add):
            QTest.keyClick(QApplication.focusWidget(), Qt.Key_Tab)
            reached.append(QApplication.focusWidget())
        self.assertIn(reached.pop(), window._bottom_buttons)
        # The mode menu key, its clear button, its hint link, the scope and the menu switches.
        self.assertEqual(len(reached), 7)

    def test_the_mode_menu_key_opened_from_elsewhere_records_with_the_keyboard(self):
        window, _page = self.window(FakeDBusHandler(), show=True)
        self.assertTrue(window.open_setting("ModeMenuKey"))
        capture = QApplication.focusWidget()
        QTest.keyClick(capture, Qt.Key_Space)
        self.assertTrue(capture.isChecked())

    def test_the_mode_menu_key_follows_a_change_made_elsewhere(self):
        fake = FakeDBusHandler({"ModeMenuKey": {"0": "grave"}})
        window, _page = self.window(fake)
        window.open_setting("ModeMenuKey")
        capture = window.focusWidget()
        fake.values["ModeMenuKey"] = {"0": "F12"}
        capture.setChecked(True)
        window._refresh_statuses()
        self.assertTrue(capture.isChecked(), "a recording must go on")
        QTest.keyClick(capture, Qt.Key_Escape)
        self.assertEqual([cap.text() for cap in capture.findChildren(KeyCap)][-1:], ["F12"])

    def test_an_older_ngosen_without_the_switch_scope_still_follows_the_key(self):
        fake = OlderFcitx(missing=("ToggleScope",), values={"ModeMenuKey": {"0": "grave"}})
        window, _page = self.window(fake)
        window.open_setting("ModeMenuKey")
        fake.values["ModeMenuKey"] = {"0": "F12"}
        window._refresh_statuses()
        self.assertEqual(window.focusWidget().current_key, "F12")

    def test_clearing_the_first_mode_menu_key_shows_the_next(self):
        window, _page = self.window(FakeDBusHandler({"ModeMenuKey": {"0": "grave", "1": "F12"}}))
        window.open_setting("ModeMenuKey")
        capture = window.focusWidget()
        capture.parentWidget().btn_clear.click()
        self.assertEqual(capture.current_key, "F12")

    def test_a_new_switch_scope_shows_in_the_list_at_once(self):
        window, page = self.window(FakeDBusHandler(sub_configs=tables()))
        self.assertNotIn("kitty", page.app_rows)
        self.assertTrue(window.open_setting("ToggleScope"))
        combo = window.focusWidget()
        combo.setCurrentIndex(combo.findData("Each app"))
        window.save_pending()
        self.assertIn("kitty", page.app_rows)

    def test_a_mode_picked_right_after_a_new_scope_uses_that_scope(self):
        fake = FakeDBusHandler(sub_configs=tables())
        fake.sub_configs["app_switches"] = [
            {"App": "kate", "Vietnamese": "False"},
            {"App": "kitty", "Vietnamese": "False"},
        ]
        window, page = self.window(fake)
        window.open_setting("ToggleScope")
        combo = window.focusWidget()
        combo.setCurrentIndex(combo.findData("Each app"))
        self.pick_mode(page, "kate", "Preedit")
        left = [row["App"] for row in fake.sub_configs["app_switches"]]
        self.assertEqual(left, ["kitty"])

    def menu_box(self, window, key):
        self.assertTrue(window.open_setting(key), key)
        return window.focusWidget()

    def test_a_mode_menu_switch_turns_nothing_on_in_an_app(self):
        fake = FakeDBusHandler(sub_configs=tables())
        window, _page = self.window(fake)
        for key in ("ShowModeTeencode", "ShowModeVim", "ShowModeLatex"):
            with self.subTest(key=key):
                box = self.menu_box(window, key)
                self.assertFalse(box.isChecked())
                box.click()
                window.save_pending()
                self.assertEqual(fake.values[key], "True")
        self.assertEqual(fake.sub_configs, tables())

    def test_the_teencode_switch_says_when_the_menu_leaves_it_out(self):
        fake = FakeDBusHandler(sub_configs=tables())
        window, page = self.window(fake)
        left_out = "Not in the menu while Auto Restore Invalid Words is off."

        def hints():
            return [label.text() for label in page.findChildren(QLabel)]

        self.assertNotIn(left_out, hints())
        fake.values["AutoNonVnRestore"] = "False"
        window._refresh_statuses()
        self.assertIn(left_out, hints())

    def test_an_older_ngosen_shows_no_empty_group_of_menu_switches(self):
        fake = FakeDBusHandler(sub_configs=tables())
        config = fake.get_config()
        config["metadata"][0][1] = [
            item for item in config["metadata"][0][1] if not item[0].startswith("ShowMode")
        ]
        fake.get_config = lambda: config
        _window, page = self.window(fake)
        texts = [label.text() for label in page.findChildren(QLabel)]
        self.assertNotIn("Also shown in the mode menu:", texts)
        self.assertIn("Keys:", texts)
        # A line would part the keys from nothing.
        self.assertFalse([f for f in page.findChildren(QFrame) if f.frameShape() == QFrame.HLine])

    def test_app_names_are_not_found_by_search(self):
        _window, page = self.window(FakeDBusHandler(sub_configs=tables()))
        self.assertEqual(search.find([page], "zalo"), [])
        # Only the mode menu switch, not each app's own.
        found = search.find([page], "Teencode")
        self.assertEqual([label for label, _target, _page, _key in found], ["Show teencode"])
        self.assertTrue(search.find([page], "Per app"))

    def test_defaults_follow_a_change_made_here(self):
        fake = FakeDBusHandler(sub_configs={TEENCODE: [{"App": "zalo"}]})
        window, page = self.window(fake)
        window._check_all_pages()
        self.assertTrue(window.btn_reset.isEnabled())
        self.box(page, "zalo", TEENCODE).click()
        self.assertFalse(window.btn_reset.isEnabled())

    def test_undo_here_leaves_another_change_waiting_to_save(self):
        window, page = self.window(FakeDBusHandler(sub_configs=tables()))
        self.box(page, "zalo", TEENCODE).click()
        window._save_timer.start()
        window.undo()
        self.assertTrue(window._save_timer.isActive())

    def test_an_app_name_is_not_read_as_markup(self):
        fake = FakeDBusHandler(sub_configs={TEENCODE: [{"App": "<b>x</b>"}]})
        _window, page = self.window(fake)
        name = page.app_rows["<b>x</b>"].header.name
        # As markup it would draw one bold "x", far narrower than the stored name.
        self.assertGreaterEqual(
            name.sizeHint().width(), name.fontMetrics().horizontalAdvance("<b>x</b>")
        )

    def test_the_empty_text_follows_the_mode_menu_key(self):
        fake = FakeDBusHandler(values={"ModeMenuKey": {"0": "grave"}}, sub_configs={})
        window, page = self.window(fake)
        fake.values["ModeMenuKey"] = {"0": "Control+grave"}
        window._refresh_statuses()
        self.assertIn("Ctrl+`", page.empty.text())


if __name__ == "__main__":
    unittest.main()
