# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
import os
import tempfile
import unittest
from unittest import mock

# support puts the settings window on sys.path, so it has to come first.
# isort: off
from support import FakeDBusHandler, app  # noqa: F401
from core import steam_launcher as steam
from core import system_check as sc
from test_system_check import facts

# isort: on

PACKAGE = """[Desktop Entry]
Name=Steam
Exec=/usr/bin/steam %U
Actions=Store;

[Desktop Action Store]
Name=Store
Exec=/usr/bin/steam steam://store
"""


class SteamLauncherTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.system = os.path.join(folder.name, "system")
        self.env = {
            "HOME": folder.name,
            "XDG_DATA_HOME": os.path.join(folder.name, "user"),
            "XDG_DATA_DIRS": self.system,
        }
        self.package = os.path.join(self.system, "applications", steam.LAUNCHER)
        self.user = steam.user_launcher(self.env)
        self.write(self.package, PACKAGE)

    def write(self, path, text):
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8") as f:
            f.write(text)

    def read(self, path):
        with open(path, encoding="utf-8") as f:
            return f.read()

    def test_every_way_to_start_steam_gets_the_setting(self):
        self.assertEqual(steam.state(self.env), steam.PLAIN)
        self.assertTrue(steam.set_up(self.env))
        self.assertEqual(steam.state(self.env), steam.OURS)
        text = self.read(self.user)
        self.assertIn("\nExec=env LC_CTYPE=zh_CN.UTF-8 /usr/bin/steam %U\n", text)
        self.assertIn("\nExec=env LC_CTYPE=zh_CN.UTF-8 /usr/bin/steam steam://store\n", text)
        self.assertEqual(text.splitlines()[0], "[Desktop Entry]")
        self.assertEqual(self.read(self.package), PACKAGE)
        self.assertEqual(os.listdir(os.path.dirname(self.user)), [steam.LAUNCHER])

    def test_taking_it_back_leaves_no_copy(self):
        steam.set_up(self.env)
        self.assertTrue(steam.take_back(self.env))
        self.assertFalse(os.path.exists(self.user))
        self.assertEqual(steam.state(self.env), steam.PLAIN)

    def test_a_launcher_of_the_user_is_never_touched(self):
        ready = PACKAGE.replace("Exec=", "Exec=env LC_CTYPE=ja_JP.UTF-8 ")
        for text, state in ((PACKAGE, steam.CUSTOM), (ready, steam.ALREADY)):
            self.write(self.user, text)
            self.assertEqual(steam.state(self.env), state)
            self.assertFalse(steam.set_up(self.env))
            self.assertFalse(steam.take_back(self.env))
            self.assertEqual(self.read(self.user), text)

    def test_debian_installer_link_is_replaced_and_put_back(self):
        # Debian's /usr/games/steam links its own launcher here on the first run.
        target = os.path.join(self.env["HOME"], "deb-installer", steam.LAUNCHER)
        self.write(target, PACKAGE.replace("Name=Store", "Name=Shop"))
        os.makedirs(os.path.dirname(self.user))
        os.symlink(target, self.user)
        self.assertEqual(steam.state(self.env), steam.PLAIN)
        self.assertTrue(steam.set_up(self.env))
        self.assertFalse(os.path.islink(self.user))
        self.assertIn("Name=Shop", self.read(self.user))
        self.assertNotIn("LC_CTYPE", self.read(target))
        self.assertTrue(steam.take_back(self.env))
        self.assertEqual(os.readlink(self.user), target)
        os.unlink(target)
        self.assertEqual(steam.state(self.env), steam.MISSING)

    def test_debian_waits_for_the_first_run(self):
        # The package's launcher only installs Steam, which then links the real one.
        self.write(self.package, "[Desktop Entry]\nName=Install Steam\nExec=/usr/games/steam %U\n")
        self.assertEqual(steam.state(self.env), steam.MISSING)
        self.assertFalse(steam.set_up(self.env))

    def test_a_link_of_the_user_is_never_touched(self):
        target = os.path.join(self.env["HOME"], "dotfiles", steam.LAUNCHER)
        self.write(target, PACKAGE)
        os.makedirs(os.path.dirname(self.user))
        os.symlink(target, self.user)
        self.assertEqual(steam.state(self.env), steam.CUSTOM)
        self.assertFalse(steam.set_up(self.env))

    def test_can_be_taken_back_after_steam_is_removed(self):
        steam.set_up(self.env)
        os.unlink(self.package)
        self.assertEqual(steam.state(self.env), steam.OURS)
        self.assertTrue(steam.take_back(self.env))
        self.assertFalse(os.path.lexists(self.user))

    def test_an_action_alone_does_not_make_steam_ready(self):
        text = PACKAGE.replace("Exec=/usr/bin/steam steam:", "Exec=env LC_CTYPE=zh_CN.UTF-8 steam:")
        self.write(self.user, text)
        self.assertEqual(steam.state(self.env), steam.CUSTOM)

    def test_an_edited_copy_belongs_to_the_user(self):
        steam.set_up(self.env)
        text = self.read(self.user).replace("%U", "-silent %U")
        self.write(self.user, text)
        self.assertEqual(steam.state(self.env), steam.ALREADY)
        self.assertFalse(steam.take_back(self.env))
        self.assertEqual(self.read(self.user), text)

    def test_nothing_without_steam(self):
        os.unlink(self.package)
        self.assertEqual(steam.state(self.env), steam.MISSING)
        self.assertFalse(steam.set_up(self.env))

    def test_a_folder_that_cannot_be_written(self):
        self.write(self.env["XDG_DATA_HOME"], "a file, not a folder")
        self.assertFalse(steam.set_up(self.env))

    def test_button_sets_steam_up_and_undo_takes_it_back(self):
        with mock.patch.dict(os.environ, self.env):
            fixes = sc.Fixes(FakeDBusHandler())
            done, undos, _settle = fixes.run([sc.SET_UP_STEAM])
            found = sc.steps(facts("wayland", "GNOME", steam=steam.state(self.env)))
            message, undo = fixes.finish(done, undos, found)
            self.assertIn("Quit Steam fully", message)
            self.assertEqual(steam.state(self.env), steam.OURS)
            self.assertTrue(undo())
            self.assertEqual(steam.state(self.env), steam.PLAIN)


class SteamStepTest(unittest.TestCase):
    def step(self, state):
        found = sc.steps(facts("wayland", "GNOME", steam=state))
        steps = [f for f in found if "Steam" in f.title]
        self.assertEqual(sc.problems(steps), [])
        self.assertEqual(sc.Fixes(FakeDBusHandler()).fixable(steps), [])
        return steps

    def test_step_follows_the_launcher(self):
        cases = {
            steam.PLAIN: (sc.TIP, sc.SET_UP_STEAM),
            steam.OURS: (sc.OK, sc.RESET_STEAM),
            steam.ALREADY: (sc.OK, ""),
            steam.CUSTOM: (sc.TIP, ""),
        }
        for state, expected in cases.items():
            (step,) = self.step(state)
            self.assertEqual((step.level, step.action), expected)
        self.assertEqual(self.step(steam.MISSING), [])

    def test_can_be_taken_back_while_fcitx5_is_stopped(self):
        found = sc.steps(facts("wayland", "GNOME", fcitx_running=False, steam=steam.OURS))
        self.assertIn(sc.RESET_STEAM, [f.action for f in found])
        found = sc.steps(facts("wayland", "GNOME", fcitx_running=False, steam=steam.PLAIN))
        self.assertNotIn(sc.SET_UP_STEAM, [f.action for f in found])

    def test_own_launcher_gets_the_command_to_copy(self):
        (step,) = self.step(steam.CUSTOM)
        self.assertIn("LC_CTYPE=zh_CN.UTF-8 steam", step.fix)
