#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Nguyen Hoang Ky <nhktmdzhg@gmail.com>
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""
Application entry point.
"""

import os
import signal
import sys

from core.brand import APP_ID
from core.cli import parse_args
from core.toolkit_install import (
    has_gtk,
    has_qt,
    needed_packages,
    package_manager,
    reopen_if_switched,
    shown_command,
)
from i18n import _, saved_setting, setup_i18n

from core import session_setup

# The desktops whose own apps are GTK and libadwaita, and their session names.
# Xfce is GTK too, and libadwaita suits it better than Qt does.
GTK_DESKTOPS = {"GNOME", "X-Cinnamon", "XFCE"}
GTK_SESSIONS = ("gnome", "ubuntu", "cinnamon", "xfce")


def desktop_wants_gtk(env):
    current = env.get("XDG_CURRENT_DESKTOP")
    if current:
        return bool(set(current.split(":")) & GTK_DESKTOPS)
    # im-config starts fcitx5 from Xsession.d, before the session manager sets XDG_CURRENT_DESKTOP.
    session = env.get("XDG_SESSION_DESKTOP") or env.get("DESKTOP_SESSION") or ""
    return session.lower().startswith(GTK_SESSIONS)


def toolkit(env=os.environ, qt=has_qt, gtk=has_gtk):
    """The window the user picked, or the other one when only that is installed."""
    wanted = env.get("NGOSEN_SETTINGS_TOOLKIT") or saved_setting("SettingsToolkit", "Auto", env)
    wanted = wanted.lower()
    if wanted == "auto":
        wanted = "gtk" if desktop_wants_gtk(env) else "qt"
    order = ("gtk", "qt") if wanted == "gtk" else ("qt", "gtk")
    installed = {"qt": qt, "gtk": gtk}
    for name in order:
        if installed[name]():
            return name
    return None


def qt_install_command():
    manager = package_manager()
    packages = needed_packages("qt", manager) if manager else []
    return shown_command(manager, packages) if packages else ""


def tell(title, message):
    # Opened from the tray, the window has no terminal to print to.
    print(message, file=sys.stderr)
    try:
        import dbus
        from toggle import notify

        notify(dbus.SessionBus(), message, title)
    except ImportError:
        pass
    except dbus.DBusException:
        pass


def no_window():
    config_home = os.environ.get("XDG_CONFIG_HOME") or os.path.expanduser("~/.config")
    settings = os.path.join(config_home, "fcitx5", "conf", "ngosen.conf")
    message = _("The settings window needs Qt or GTK, and neither is installed.")
    message += "\n" + _("Change the settings in {path}.").format(path=settings)
    command = qt_install_command()
    if command:
        message += "\n" + _("To get the window, install Qt: {command}").format(command=command)
    tell(_("Settings window cannot open"), message)
    return 1


def run_gtk():
    from ui_gtk.window import run

    signal.signal(signal.SIGINT, signal.SIG_DFL)
    return run(sys.argv)


def run_qt():
    # Picks Qt6 when both PyQt5 and PyQt6 are installed, so it comes before anything else from Qt.
    import qt_api  # noqa: F401
    from qtpy.QtCore import Qt
    from qtpy.QtWidgets import QApplication
    from ui import brand, color_scheme, scroll_bars
    from ui.main_window import NgoSenSettingsWindow

    args = parse_args(sys.argv[1:])
    app = QApplication(sys.argv)
    app.setDesktopFileName(APP_ID)
    app.setApplicationName(APP_ID)
    signal.signal(signal.SIGINT, signal.SIG_DFL)
    app.setWindowIcon(brand.logo_icon())
    color_scheme.install(app)
    brand.install_accent(app)
    scroll_bars.install(app)

    window = NgoSenSettingsWindow()
    # A window still alive at interpreter exit is deleted by PyQt6's own cleanup, which crashes on 6.11.
    window.setAttribute(Qt.WA_DeleteOnClose)
    window.start_on(args.page, args.after_install, args.app)
    window.show()

    try:
        return app.exec()
    except KeyboardInterrupt:
        app.quit()
        return 0


def main():
    """Main execution function."""
    setup_i18n()
    if parse_args(sys.argv[1:]).after_install:
        # Opened once from install.sh's autostart entry, which must not open it at every login.
        session_setup.remove_check_autostart()
    name = toolkit()
    if name is None:
        sys.exit(no_window())
    code = run_gtk() if name == "gtk" else run_qt()
    reopen_if_switched()
    sys.exit(code)


if __name__ == "__main__":
    main()
