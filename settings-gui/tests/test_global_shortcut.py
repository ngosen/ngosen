#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""Tests for the guide to switching from a desktop shortcut."""

import os
import tempfile
import unittest

from core.settings_model import SettingsModel
from support import FakeDBusHandler
from test_form import vietnamese_catalog

from core import global_shortcut


def guide(desktop="", values=None, installed=True, **env):
    model = SettingsModel(FakeDBusHandler(values))
    model.load()
    env.setdefault("HOME", "/nonexistent")
    if desktop:
        env["XDG_CURRENT_DESKTOP"] = desktop
    return global_shortcut.guide(model, env, lambda name: installed and f"/usr/bin/{name}")


class GuideTest(unittest.TestCase):
    def test_no_guide_without_the_command(self):
        self.assertIsNone(guide("niri", installed=False))

    def test_a_held_key_does_not_repeat_in_niri_and_sway(self):
        self.assertEqual(guide("niri").command, 'Alt+Z repeat=false { spawn "ngosen-toggle"; }')
        self.assertEqual(guide("sway").command, "bindsym --no-repeat Mod1+z exec ngosen-toggle")

    def test_hyprland_gets_the_syntax_of_the_config_it_reads(self):
        lua = 'hl.bind("ALT + Z", hl.dsp.exec_cmd("ngosen-toggle"))'
        old = "bind = ALT, Z, exec, ngosen-toggle"
        for files, expected in (
            ((), lua),
            (("hyprland.lua",), lua),
            (("hyprland.conf",), old),
            (("hyprland.conf", "hyprland.lua"), lua),
        ):
            with self.subTest(files=files), tempfile.TemporaryDirectory() as config:
                os.mkdir(os.path.join(config, "hypr"))
                for name in files:
                    open(os.path.join(config, "hypr", name), "w").close()
                shown = guide("Hyprland", XDG_CONFIG_HOME=config)
                self.assertEqual(shown.command, expected)
                self.assertIn("hyprland.lua" if expected == lua else "hyprland.conf", shown.text)

    def test_hyprland_with_a_config_of_its_own(self):
        shown = guide("Hyprland", HYPRLAND_CONFIG="/etc/mine.conf")
        self.assertEqual(shown.command, "bind = ALT, Z, exec, ngosen-toggle")
        self.assertIn("mine.conf", shown.text)
        self.assertIn("hl.bind", guide("Hyprland", HYPRLAND_CONFIG="/etc/mine.lua").command)

    def test_each_app_says_which_apps_stay(self):
        self.assertIn(global_shortcut.EACH_APP, guide("KDE", {"ToggleScope": "Each app"}).text)
        self.assertNotIn(global_shortcut.EACH_APP, guide("KDE", {"ToggleScope": "All apps"}).text)

    def test_the_session_name_stands_in_for_the_desktop(self):
        for session, desktop in (("xfce", "XFCE"), ("ubuntu", "GNOME"), ("plasmax11", "KDE")):
            with self.subTest(session=session):
                self.assertEqual(guide(DESKTOP_SESSION=session), guide(desktop))

    def test_gnome_classic_is_gnome(self):
        self.assertEqual(guide("GNOME-Classic:GNOME"), guide("GNOME"))

    def test_other_desktops_get_the_command_and_where_to_add_it(self):
        for desktop, place in (
            ("KDE", "In System Settings"),
            ("GNOME", "Custom Shortcuts"),
            ("ubuntu:GNOME", "Custom Shortcuts"),
            ("X-Cinnamon", "Custom Shortcuts"),
            ("XFCE", "Application Shortcuts"),
            ("Budgie:GNOME", "of your desktop"),
            ("MATE", "of your desktop"),
            ("", "of your desktop"),
        ):
            with self.subTest(desktop=desktop):
                shown = guide(desktop)
                self.assertEqual(shown.command, "ngosen-toggle")
                self.assertIn(place, shown.text)

    def test_a_session_from_a_console_is_known_by_its_socket(self):
        self.assertIn("repeat=false", guide(NIRI_SOCKET="/run/niri").command)
        self.assertIn("bindsym", guide(SWAYSOCK="/run/sway").command)
        self.assertIn("hl.bind", guide(HYPRLAND_INSTANCE_SIGNATURE="x").command)
        # A socket left in the environment by another session does not win.
        self.assertEqual(guide("KDE", NIRI_SOCKET="/run/niri").command, "ngosen-toggle")

    def test_it_names_the_modifiers_to_avoid(self):
        self.assertIn("Avoid Ctrl+Shift+…, Ctrl+…:", guide("niri").text)
        self.assertIn(
            "Avoid Shift+…:",
            guide("niri", {"ToggleKey": {"0": "Control+space"}, "LockWordModifier": "Shift"}).text,
        )
        self.assertNotIn(
            "Avoid",
            guide(
                "niri", {"ToggleKey": {"0": "Control+space"}, "LockWordModifier": "Disabled"}
            ).text,
        )

    def test_alt_in_use_gives_a_line_with_super(self):
        for values in ({"LockWordModifier": "Alt"}, {"ToggleKey": {"0": "Alt+Alt_L"}}):
            with self.subTest(values=values):
                self.assertTrue(guide("niri", values).command.startswith("Super+Z "))
                self.assertIn(" Mod4+z ", guide("sway", values).command)
                self.assertIn('"SUPER + Z"', guide("Hyprland", values).command)

    def test_alt_and_super_in_use_leave_ctrl_alt(self):
        values = {"LockWordModifier": "Alt", "ToggleKey": {"0": "Super+Super_L"}}
        self.assertTrue(guide("niri", values).command.startswith("Ctrl+Alt+Z "))
        self.assertIn(" Ctrl+Mod1+z ", guide("sway", values).command)
        self.assertIn('"CTRL + ALT + Z"', guide("Hyprland", values).command)

    def test_every_line_is_in_vietnamese(self):
        catalog = vietnamese_catalog()
        for text in (
            global_shortcut.INTRO,
            global_shortcut.EACH_APP,
            global_shortcut.ANYWHERE,
            *global_shortcut.PLACES.values(),
        ):
            with self.subTest(text=text):
                self.assertTrue(catalog.get(text), text)


if __name__ == "__main__":
    unittest.main()
