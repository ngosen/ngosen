# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
import ast
import io
import pathlib
import re
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

import fake_fcitx  # noqa: F401  (puts settings-gui on the path)
import main
from test_core_toolkit_free import GUI_DIR, import_without_toolkits

from core import cli


class LauncherTest(unittest.TestCase):
    def test_the_launcher_loads_no_toolkit_before_picking_one(self):
        result = import_without_toolkits(["main"], [GUI_DIR])
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_qt_api_comes_before_anything_from_qt(self):
        tree = ast.parse((GUI_DIR / "main.py").read_text(encoding="utf-8"))
        run_qt = next(n for n in tree.body if getattr(n, "name", "") == "run_qt")
        first = run_qt.body[0]
        self.assertIsInstance(first, ast.Import)
        self.assertEqual(first.names[0].name, "qt_api")

    def test_probing_for_gtk_leaves_it_out_of_this_process(self):
        # Qt may still open here, and its GTK 3 theme plugin aborts next to a loaded GTK 4.
        probe = "import sys, ui_gtk; ui_gtk.available(); print('gi.repository.Gtk' in sys.modules)"
        result = subprocess.run(
            [sys.executable, "-c", probe], cwd=GUI_DIR, capture_output=True, text=True
        )
        self.assertEqual(result.stdout.strip(), "False", result.stderr)

    def test_qt_unless_the_developer_asks_for_gtk(self):
        self.assertEqual(main.toolkit({}, qt=yes), "qt")
        self.assertEqual(main.toolkit({"NGOSEN_SETTINGS_TOOLKIT": "qt"}, qt=yes), "qt")

    def test_the_saved_choice_opens_when_it_is_installed(self):
        env = saved_toolkit(self, "GTK")
        self.assertEqual(main.toolkit(env, qt=yes, gtk=yes), "gtk")
        self.assertEqual(main.toolkit(env, qt=yes, gtk=no), "qt")

    def test_the_developer_variable_beats_the_saved_choice(self):
        env = saved_toolkit(self, "GTK")
        env["NGOSEN_SETTINGS_TOOLKIT"] = "qt"
        self.assertEqual(main.toolkit(env, qt=yes, gtk=yes), "qt")

    def test_with_no_choice_gnome_cinnamon_and_xfce_open_gtk(self):
        for desktop in ("ubuntu:GNOME", "X-Cinnamon", "XFCE"):
            env = {"XDG_CURRENT_DESKTOP": desktop}
            self.assertEqual(main.toolkit(env, qt=yes, gtk=yes), "gtk", desktop)
        self.assertEqual(main.toolkit({"XDG_CURRENT_DESKTOP": "KDE"}, qt=yes, gtk=yes), "qt")

    def test_a_session_started_before_its_desktop_still_opens_gtk(self):
        for key, session in (
            ("DESKTOP_SESSION", "cinnamon"),
            ("DESKTOP_SESSION", "xfce"),
            ("XDG_SESSION_DESKTOP", "ubuntu-xorg"),
        ):
            self.assertEqual(main.toolkit({key: session}, qt=yes, gtk=yes), "gtk", session)
        self.assertEqual(main.toolkit({"DESKTOP_SESSION": "plasma"}, qt=yes, gtk=yes), "qt")
        env = {"XDG_CURRENT_DESKTOP": "KDE", "DESKTOP_SESSION": "cinnamon"}
        self.assertEqual(main.toolkit(env, qt=yes, gtk=yes), "qt")

    def test_a_picked_qt_stays_on_gnome(self):
        env = saved_toolkit(self, "Qt")
        env["XDG_CURRENT_DESKTOP"] = "GNOME"
        self.assertEqual(main.toolkit(env, qt=yes, gtk=yes), "qt")

    def test_a_machine_with_only_gtk_opens_gtk(self):
        self.assertEqual(main.toolkit({}, qt=no, gtk=yes), "gtk")

    def test_a_machine_with_neither_toolkit_opens_no_window(self):
        self.assertIsNone(main.toolkit({}, qt=no, gtk=no))

    def test_with_no_toolkit_it_says_where_the_settings_are_and_how_to_install_qt(self):
        with (
            mock.patch.object(sys, "argv", ["fcitx5-ngosen-settings"]),
            mock.patch.dict(main.os.environ, {"XDG_CONFIG_HOME": "/cfg"}),
            mock.patch.object(main, "setup_i18n"),
            mock.patch.object(main, "toolkit", return_value=None),
            mock.patch.object(main, "run_qt") as run_qt,
            mock.patch.object(main, "run_gtk") as run_gtk,
            mock.patch.object(main, "qt_install_command", return_value="sudo pacman -S qt"),
            mock.patch.object(main, "tell") as tell,
            self.assertRaises(SystemExit) as exit,
        ):
            main.main()
        self.assertEqual(exit.exception.code, 1)
        run_qt.assert_not_called()
        run_gtk.assert_not_called()
        message = tell.call_args.args[1]
        self.assertIn("/cfg/fcitx5/conf/ngosen.conf", message)
        self.assertIn("sudo pacman -S qt", message)

    def test_no_command_is_offered_when_apt_finds_nothing_to_install(self):
        with (
            mock.patch.object(main, "package_manager", return_value="apt-get"),
            mock.patch.object(main, "needed_packages", return_value=[]),
        ):
            self.assertEqual(main.qt_install_command(), "")

    def test_the_message_still_prints_without_dbus(self):
        with (
            mock.patch.dict(sys.modules, {"dbus": None}),
            mock.patch.object(sys, "stderr", io.StringIO()) as err,
        ):
            main.tell("title", "the message")
        self.assertIn("the message", err.getvalue())

    def test_qt_needs_a_binding_and_qtpy_unless_it_is_pyqt6(self):
        def found(*names):
            return lambda module: module in names

        self.assertTrue(main.has_qt(found("qtpy", "PySide6")))
        # deepin packages PyQt6 but no qtpy; qt_api stands in for it.
        self.assertTrue(main.has_qt(found("PyQt6")))
        self.assertFalse(main.has_qt(found("PySide6")))
        self.assertFalse(main.has_qt(found("qtpy")))


class AfterInstallTest(unittest.TestCase):
    def test_the_option_is_off_unless_given(self):
        self.assertFalse(main.parse_args([]).after_install)
        self.assertTrue(main.parse_args(["--after-install"]).after_install)

    def test_every_page_a_notice_opens_is_accepted(self):
        engine = (GUI_DIR.parent / "src" / "ngosen-engine.cpp").read_text(encoding="utf-8")
        pages = set(re.findall(r'"--page", "([a-z-]+)"', engine))
        self.assertLessEqual({"whats-new", "typing", "macros"}, pages)
        for page in sorted(pages):
            with self.subTest(page=page), mock.patch.object(sys, "stderr", io.StringIO()):
                try:
                    self.assertIn(main.parse_args(["--page", page]).page, cli.PAGES)
                except SystemExit:
                    self.fail("the window refuses this page")

    def test_the_tray_menu_names_the_app_in_use(self):
        args = main.parse_args(["--page", "per-app", "--app=-odd name"])
        self.assertEqual((args.page, args.app), ("per-app", "-odd name"))
        self.assertEqual(main.parse_args([]).app, "")

    def test_an_old_page_name_opens_the_page_that_took_its_place(self):
        # An older Ngó Sen still running sends these from its notifications.
        self.assertEqual(main.parse_args(["--page", "guessing"]).page, "typing")
        self.assertEqual(main.parse_args(["--page", "appearance"]).page, "advanced")

    def test_opening_after_install_removes_the_one_time_entry(self):
        for argv, removed in ((["--after-install"], 1), ([], 0)):
            with (
                mock.patch.object(sys, "argv", ["fcitx5-ngosen-settings", *argv]),
                mock.patch.object(main, "setup_i18n"),
                mock.patch.object(main, "toolkit", return_value="qt"),
                mock.patch.object(main, "run_qt", return_value=0),
                mock.patch.object(main, "reopen_if_switched"),
                mock.patch.object(main.session_setup, "remove_check_autostart") as remove,
                self.assertRaises(SystemExit),
            ):
                main.main()
            self.assertEqual(remove.call_count, removed, argv)


def yes():
    return True


def no():
    return False


def saved_toolkit(test, value):
    home = tempfile.TemporaryDirectory()
    test.addCleanup(home.cleanup)
    conf = pathlib.Path(home.name, "fcitx5", "conf")
    conf.mkdir(parents=True)
    (conf / "ngosen.conf").write_text(f"UiLanguage=English\nSettingsToolkit={value}\n")
    return {"XDG_CONFIG_HOME": home.name}


if __name__ == "__main__":
    unittest.main()
