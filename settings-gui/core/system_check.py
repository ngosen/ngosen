# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""Checks how fcitx5 is set up on this machine and builds the text of a bug report.

The rules follow install.sh and https://fcitx-im.org/wiki/Using_Fcitx_5_on_Wayland.
"""

import configparser
import os
import re
import shlex
import subprocess
from dataclasses import dataclass, field
from urllib.parse import urlencode

from i18n import _

from core import session_setup, steam_launcher, update_repo
from core.brand import AI_HELP_URL, ISSUE_URL, UPDATE_GUIDE_URL

IM_VARIABLES = ("GTK_IM_MODULE", "QT_IM_MODULE", "XMODIFIERS", "SDL_IM_MODULE")

OK, WARN, FAIL = "ok", "warn", "fail"
# Worth offering, but typing works without it, so the machine still counts as ready.
TIP = "tip"

FORWARD_KEYS = "forward-keys@ngosen.github.io"
INPUT_PANEL = "kimpanel@kde.org"
INPUT_PANEL_PAGE = "https://extensions.gnome.org/extension/261/"
# Searched even when XDG_DATA_DIRS leaves it out, as D-Bus does.
SYSTEM_DATA_DIR = "/usr/share"
# Not org.gnome.Shell.Extensions: that name starts the Extensions app, which exits without replying.
INPUT_PANEL_INSTALLER = "org.gnome.Shell"


@dataclass
class Facts:
    env: dict
    fcitx_running: bool = False
    ngosen_in_group: bool = False
    # The current fcitx5 group in order; fcitx5 opens every new window on the first one.
    input_methods: list = field(default_factory=list)
    # False when fcitx5 started before Ngó Sen was installed, so it cannot add it yet.
    ngosen_loaded: bool = True
    # IBus took this session's address file, so apps and GNOME Shell talk to it, not fcitx5.
    ibus_owns_session: bool = False
    kwin_input_method: str = ""
    apps: list = field(default_factory=list)
    distro: str = ""
    fcitx_version: str = ""
    ngosen_version: str = ""
    addon_replaced: bool = False
    gnome_shell_version: str = ""
    # As gnome-extensions reports it (ACTIVE, INACTIVE, ERROR...), empty when not installed.
    forward_keys_state: str = ""
    # The running GNOME Shell has the extension's code that names apps, not just its files.
    app_names_running: bool = False
    # The running extension can watch for clicks; one from before 1.14.5 runs until the next login.
    clicks_running: bool = False
    # KDE only: a touch screen or pen, which KWin's effects do not see. A device KWin does not tell of counts.
    has_touch: bool = False
    # Ngó Sen has heard GNOME's portal tell the focused app; None when Ngó Sen could not be asked.
    portal_answered: bool | None = None
    has_gnome_portal: bool = False
    input_panel_state: str = ""
    # Whether anything starts fcitx5 at the next login; running now says nothing about that.
    starts_at_login: bool = True
    # What environment.d will give the next login, which the running session has not read.
    saved_env: dict = field(default_factory=dict)
    # The running systemd user manager's variables on GNOME; None when not asked or it failed.
    manager_env: dict | None = None
    has_im_config: bool = False
    # ~/.xinputrc picks fcitx5, so im-config sets the variables at the next login.
    im_config_chosen: bool = False
    has_kwriteconfig: bool = False
    # False when fcitx5 runs but KWin did not start it, so Qt apps cannot type through it yet.
    started_by_kwin: bool = True
    # KWin's switch for the virtual keyboard it starts; None when KWin could not be asked.
    kwin_keyboard_on: bool | None = None
    # One of update_repo's states: whether new Ngó Sen versions reach this machine.
    update_repo: str = update_repo.NONE
    # This login, and for each step waiting for a login, the login that first saw it waiting.
    login: str = ""
    login_waits: dict = field(default_factory=dict)
    output_charset: str = "Unicode"
    # What the Steam launcher is like (steam_launcher.state).
    steam: str = steam_launcher.MISSING

    @property
    def session(self):
        return self.env.get("XDG_SESSION_TYPE", "").lower()

    @property
    def desktops(self):
        return [d.upper() for d in self.env.get("XDG_CURRENT_DESKTOP", "").split(":") if d]


@dataclass
class Finding:
    level: str
    title: str
    fix: str = ""
    # What the window can do about it (a fix action below), and the command to copy when that fails.
    action: str = ""
    command: str = ""
    # Already saved: only a new login is left, and every such step shares one notice.
    after_login: bool = False
    # A warning on the page that still leaves Ngó Sen unable to type, so the window opens on it.
    stops_typing: bool = False
    # The titles of the steps a login notice stands for.
    waiting: tuple = ()


START_FCITX, RESTART_FCITX, ADD_NGOSEN, ENABLE_FORWARD_KEYS, INSTALL_INPUT_PANEL = (
    "start-fcitx",
    "restart-fcitx",
    "add-ngosen",
    "enable-forward-keys",
    "install-input-panel",
)
ENABLE_AUTOSTART, SET_ENVIRONMENT, USE_IM_CONFIG, SET_KWIN_INPUT_METHOD = (
    "enable-autostart",
    "set-environment",
    "use-im-config",
    "set-kwin-input-method",
)
REMOVE_KEYBOARDS, ENABLE_KWIN_KEYBOARD = "remove-keyboards", "enable-kwin-keyboard"
APPLY_ENVIRONMENT = "apply-environment"
SET_UP_STEAM, RESET_STEAM = "set-up-steam", "reset-steam"

KWIN_KEYBOARD_CALL = [
    "gdbus",
    "call",
    "--session",
    "--dest",
    "org.kde.KWin",
    "--object-path",
    "/VirtualKeyboard",
    "--method",
]
KWIN_KEYBOARD_ON = [
    *KWIN_KEYBOARD_CALL,
    "org.freedesktop.DBus.Properties.Set",
    "org.kde.kwin.VirtualKeyboard",
    "enabled",
    "<true>",
]


def parse_debug_info(text):
    """(program, frontend) of every input context fcitx5 lists, in order, without repeats."""
    apps = []
    for program, frontend in re.findall(r"program:(\S*) frontend:(\S+)", text):
        if program and (program, frontend) not in apps:
            apps.append((program, frontend))
    return apps


def _is_kde_wayland(facts):
    return facts.session == "wayland" and "KDE" in facts.desktops


def _reads_environment_d(facts):
    return "GNOME" in facts.desktops or _is_kde_wayland(facts)


def _uses_im_config(facts):
    """install.sh leaves KDE out, so its uninstall would not take the choice back there."""
    return (
        facts.session == "x11"
        and facts.has_im_config
        and "GNOME" not in facts.desktops
        and "KDE" not in facts.desktops
    )


def _environment_fix(facts, assignment):
    """(fix text, action, command) for a missing variable, by what this desktop reads at login."""
    if _reads_environment_d(facts):
        env_text = session_setup.KDE_ENV if _is_kde_wayland(facts) else session_setup.GNOME_ENV
        wanted = dict(line.split("=", 1) for line in env_text.splitlines())
        # The user chose these values, so neither the button nor a copied command replaces them.
        chosen = [n for n, v in wanted.items() if facts.saved_env.get(n, v) != v]
        if chosen:
            fix = _("~/.config/environment.d sets {} to another value; change it to use fcitx5.")
            return fix.format(", ".join(chosen)), "", ""
        fix = _("Add {} to ~/.config/environment.d/{}, then log out and back in.").format(
            assignment, session_setup.ENV_FILE
        )
        return fix, SET_ENVIRONMENT, session_setup.set_environment_command(env_text)
    if _uses_im_config(facts):
        fix = _("Run {}, then log out and back in.").format(session_setup.IM_CONFIG_COMMAND)
        return fix, USE_IM_CONFIG, session_setup.IM_CONFIG_COMMAND
    return _("Set {} in the session environment.").format(assignment), "", ""


def _variable_finding(facts, variable, value, level, title, ok_title):
    if facts.env.get(variable) == value:
        return Finding(OK, ok_title)
    saved = _reads_environment_d(facts) and facts.saved_env.get(variable) == value
    if saved or (_uses_im_config(facts) and facts.im_config_chosen):
        return Finding(level, title, after_login=True)
    fix, action, command = _environment_fix(facts, f"{variable}={value}")
    return Finding(level, title, fix, action, command)


def _needs(facts, variable, level, title, ok_title):
    return [_variable_finding(facts, variable, "fcitx", level, title, ok_title)]


def _checks_login_start(facts):
    """KWin and Wayland compositors start fcitx5 from their own settings."""
    return "GNOME" in facts.desktops or facts.session == "x11"


def _login_start_findings(facts):
    if not _checks_login_start(facts):
        return []
    if facts.starts_at_login:
        return [Finding(OK, _("fcitx5 starts at login"))]
    title = _("fcitx5 will not start at the next login")
    if _uses_im_config(facts):
        fix = _("Run {}, then log out and back in.").format(session_setup.IM_CONFIG_COMMAND)
        return [Finding(WARN, title, fix, USE_IM_CONFIG, session_setup.IM_CONFIG_COMMAND)]
    fix = _("Copy {} to ~/.config/autostart/.").format(session_setup.AUTOSTART_SOURCE)
    return [Finding(WARN, title, fix, ENABLE_AUTOSTART, session_setup.ENABLE_AUTOSTART_COMMAND)]


def _with_one_login_notice(found, facts):
    waiting = tuple(f.title for f in found if f.after_login)
    if not waiting:
        return found
    if _left_by_a_login(facts, waiting) and not _manager_holds_saved(facts):
        notice = _left_notice(facts, waiting)
    else:
        notice = Finding(
            WARN,
            _("Log out and back in to finish the setup"),
            _(
                "The settings are saved, but apps read them at login. If this stays after "
                "that, something else overrides them: send the result to Ngó Sen."
            ),
            waiting=waiting,
        )
    return [f for f in found if not f.after_login] + [notice]


def _manager_holds_saved(facts):
    """GNOME's user manager already has what environment.d saves, so the next login gets it."""
    if "GNOME" not in facts.desktops or facts.manager_env is None:
        return False
    saved = dict(v.split("=", 1) for v in session_setup.fcitx_values(facts.saved_env))
    return bool(saved) and all(facts.manager_env.get(n) == v for n, v in saved.items())


def _left_notice(facts, waiting):
    title = _("Logged back in, but the settings still do not apply")
    values = session_setup.fcitx_values(facts.saved_env)
    if "GNOME" in facts.desktops and values:
        # GNOME put IBus into the user manager at an earlier login, and a quick re-login keeps it.
        fix = _(
            "This session still holds the values from before the setup. Set them again, then "
            "log out and back in."
        )
        command = session_setup.apply_environment_command(values)
        return Finding(FAIL, title, fix, APPLY_ENVIRONMENT, command, waiting=waiting)
    fix = _("Something else overrides them after login: send the result to Ngó Sen.")
    return Finding(FAIL, title, fix, waiting=waiting)


def _left_by_a_login(facts, waiting):
    return bool(facts.login) and any(
        facts.login_waits.get(title, facts.login) != facts.login for title in waiting
    )


def _kwin_keyboard_off(facts):
    return facts.kwin_keyboard_on is False and "fcitx" in facts.kwin_input_method.lower()


def _kwin_keyboard_off_finding():
    # An on-screen keyboard switch turns this off, and KWin then stops fcitx5 until it is back on.
    return Finding(
        FAIL,
        _("KDE's virtual keyboard is switched off"),
        _(
            "KDE stops fcitx5 while it is off. A switch for the on-screen keyboard can turn it "
            "off; turn it back on."
        ),
        ENABLE_KWIN_KEYBOARD,
        shlex.join(KWIN_KEYBOARD_ON),
    )


def steps(facts):
    """Every check that applies to this machine, passed or not, in the order to fix them."""
    if not facts.fcitx_running and _kwin_keyboard_off(facts):
        return [_kwin_keyboard_off_finding()] + _steam_findings(facts)
    if not facts.fcitx_running:
        return [
            Finding(
                FAIL,
                _("fcitx5 is not running"),
                _("Start Fcitx 5 from the application menu, or run fcitx5 -d."),
                START_FCITX,
                "fcitx5 -d",
            )
        ] + _steam_findings(facts)
    found = [Finding(OK, _("fcitx5 is running"))]
    if facts.addon_replaced:
        found.append(_replaced_addon_finding(facts))
    if facts.ngosen_in_group:
        found.append(Finding(OK, _("Ngó Sen is in the fcitx5 input method list")))
        found += _keyboard_first_findings(facts)
    elif not facts.ngosen_loaded and not facts.addon_replaced:
        finding = _restart_finding(facts, _("fcitx5 started before Ngó Sen was installed"))
        finding.stops_typing = True
        found.append(finding)
    else:
        found.append(
            Finding(
                FAIL,
                _("Ngó Sen is not in the fcitx5 input method list"),
                _("Open Fcitx 5 Configuration and add Ngó Sen under Input Method."),
                ADD_NGOSEN,
                "fcitx5-configtool",
            )
        )
    found += _login_start_findings(facts)
    found.append(
        _variable_finding(
            facts,
            "XMODIFIERS",
            "@im=fcitx",
            WARN,
            _("Older X11 apps have no input method"),
            _("Older X11 apps use fcitx5"),
        )
    )
    found += _desktop_findings(facts)
    found += _charset_findings(facts)
    found += _steam_findings(facts)
    if facts.ibus_owns_session:
        found.append(
            Finding(
                WARN,
                _("IBus is running next to fcitx5"),
                _("Two input methods compete for keys; stop IBus from starting at login."),
                # GNOME starts IBus only while the session has not been told to use fcitx5.
                after_login=any(f.after_login for f in found),
            )
        )
    return _with_one_login_notice(found, facts)


def _is_keyboard(input_method):
    return input_method.startswith("keyboard-")


def _keyboard_first_findings(facts):
    # A window that opens on a plain keyboard never reaches Ngó Sen, so its switch key does nothing.
    if not facts.input_methods or not _is_keyboard(facts.input_methods[0]):
        return []
    keyboards = ", ".join(im for im in facts.input_methods if _is_keyboard(im))
    return [
        Finding(
            WARN,
            _("New windows open on another keyboard, not on Ngó Sen"),
            _(
                "fcitx5 also has {}, so switching between English and Vietnamese does nothing "
                "there. Ngó Sen has its own English mode: remove the extra keyboard."
            ).format(keyboards),
            REMOVE_KEYBOARDS,
            "fcitx5-configtool",
        )
    ]


def without_keyboards(layout, items):
    """The group's layout and items once the plain keyboards next to Ngó Sen are gone."""
    if items and _is_keyboard(items[0][0]):
        # Ngó Sen types on the group's layout, so it keeps the one the user typed on.
        layout = items[0][0].removeprefix("keyboard-")
    return layout, [item for item in items if not _is_keyboard(item[0])]


def _replaced_addon_finding(facts):
    return _restart_finding(facts, _("fcitx5 still runs Ngó Sen from before the update"))


def _restart_finding(facts, title):
    # KWin starts fcitx5 as its virtual keyboard and ignores a restart asked over D-Bus.
    if _is_kde_wayland(facts):
        return Finding(WARN, title, _("Log out and back in to start the installed version."))
    return Finding(
        WARN,
        title,
        _("Restart fcitx5, or log out and back in, to start the installed version."),
        RESTART_FCITX,
        "fcitx5 -rd",
    )


def evaluate(facts):
    """The steps that need fixing."""
    return problems(steps(facts))


def problems(found):
    return [f for f in found if f.level in (WARN, FAIL)]


def _drops_forwarded_keys(version):
    """GNOME 50.0 to 50.3 drop the keys an input method sends on to the app (mutter#4853)."""
    match = re.match(r"50\.(\d+)$", version)
    return match is not None and int(match.group(1)) <= 3


def _version_tuple(version):
    return tuple(int(part) for part in re.findall(r"\d+", version))


def _needs_shell_for_app_names(facts):
    """fcitx5 before 5.1.22 cannot name apps GNOME Shell relays; the extension loads on GNOME 46 to 51."""
    shell = _version_tuple(facts.gnome_shell_version)
    fcitx = _version_tuple(facts.fcitx_version)
    return bool(shell) and bool(fcitx) and 46 <= shell[0] <= 51 and fcitx < (5, 1, 22)


def _watches_portal(facts):
    """Ngó Sen listens to GNOME's portal for app names only where fcitx5 cannot name them."""
    return facts.session == "wayland" and _needs_shell_for_app_names(facts)


def _app_name_findings(facts):
    if facts.app_names_running or facts.portal_answered is True:
        return [Finding(OK, _("Apps keep their own typing mode"))]
    title = _("Optional: each app can keep its own typing mode. Typing works without it.")
    # Opening this window changed the focused app, so a working portal has told it by now.
    if facts.has_gnome_portal and facts.portal_answered is False:
        title = _("GNOME's portal has not told Ngó Sen which app is in use")
    # GNOME reads an extension's files only at login, so turning it on now cannot work yet.
    if facts.forward_keys_state in ("", "OUT OF DATE", "ACTIVE"):
        fix = _("Log out and back in. If this stays, update Ngó Sen.")
        return [Finding(TIP, title, fix)]
    fix = _("Turn on the extension: gnome-extensions enable {}, then log out and back in.").format(
        FORWARD_KEYS
    )
    command = f"gnome-extensions enable {FORWARD_KEYS}"
    return [Finding(TIP, title, fix, ENABLE_FORWARD_KEYS, command)]


def _click_findings(facts):
    """Wayland apps do not tell an input method about clicks; the extension does on GNOME 46 to 51."""
    shell = _version_tuple(facts.gnome_shell_version)
    if facts.session != "wayland" or not shell or not 46 <= shell[0] <= 51:
        return []
    if facts.clicks_running:
        return [Finding(OK, _("GNOME tells Ngó Sen about mouse clicks"))]
    title = _("Optional: Gõ Sen can start a new word after a mouse click. Typing works without it.")
    # Turning it on cannot help an extension GNOME has not loaded yet or failed to start.
    if facts.forward_keys_state in ("", "OUT OF DATE", "ERROR", "ACTIVE"):
        return [Finding(TIP, title, _("Log out and back in. If this stays, update Ngó Sen."))]
    fix = _("Turn on the extension: gnome-extensions enable {}, then log out and back in.").format(
        FORWARD_KEYS
    )
    command = f"gnome-extensions enable {FORWARD_KEYS}"
    return [Finding(TIP, title, fix, ENABLE_FORWARD_KEYS, command)]


def _kde_click_findings(facts):
    """Two KWin effects tell of clicks on Plasma 6, which is what has kwriteconfig6."""
    if facts.has_touch or not facts.has_kwriteconfig:
        return []
    if facts.clicks_running:
        return [Finding(OK, _("KDE tells Ngó Sen about mouse clicks"))]
    title = _("Optional: Gõ Sen can start a new word after a mouse click. Typing works without it.")
    fix = _(
        "Log out and back in. If this stays, turn on Ngó Sen mouse clicks in System Settings → "
        "Desktop Effects."
    )
    return [Finding(TIP, title, fix)]


def _forward_keys_findings(facts):
    names = _app_name_findings(facts) if _needs_shell_for_app_names(facts) else []
    if not _drops_forwarded_keys(facts.gnome_shell_version):
        return names + _click_findings(facts)
    if facts.forward_keys_state == "ACTIVE":
        title = _("The fix for GNOME {} is on").format(facts.gnome_shell_version)
        return [Finding(OK, title)] + names
    title = _("GNOME {} drops the keys Ngó Sen sends to apps").format(facts.gnome_shell_version)
    if not facts.forward_keys_state:
        fix = _("Log out and back in. If this stays, update Ngó Sen or update to GNOME 50.4.")
        return [Finding(WARN, title, fix)]
    fix = _(
        "Turn on the fix: gnome-extensions enable {}. If keys still drop, log out and back in."
    ).format(FORWARD_KEYS)
    command = f"gnome-extensions enable {FORWARD_KEYS}"
    return [Finding(WARN, title, fix, ENABLE_FORWARD_KEYS, command)]


def _input_panel_findings(facts):
    state = facts.input_panel_state
    if state == "ACTIVE":
        return [Finding(OK, _("Menu and hints show in GNOME's search box"))]
    title = _("Menus do not show in GNOME's search box")
    # Only this extension draws fcitx5's popups inside GNOME Shell.
    if not state:
        fix = _("Install Input Method Panel from {}, then log out and back in.").format(
            INPUT_PANEL_PAGE
        )
        return [Finding(WARN, title, fix, INSTALL_INPUT_PANEL, f"xdg-open {INPUT_PANEL_PAGE}")]
    if state in ("ERROR", "OUT OF DATE"):
        fix = _("The installed Input Method Panel does not run; update it from {}.").format(
            INPUT_PANEL_PAGE
        )
        return [Finding(WARN, title, fix)]
    fix = _(
        "Turn on Input Method Panel: gnome-extensions enable {}. If it still does not show, log out and back in."
    ).format(INPUT_PANEL)
    return [Finding(WARN, title, fix)]


# Users pick another charset by mistake and then report broken typing in terminals and browsers.
def _charset_findings(facts):
    if not facts.output_charset or facts.output_charset == "Unicode":
        return []
    title = _("Output charset is {charset}, not Unicode").format(charset=facts.output_charset)
    fix = _(
        "Most apps expect Unicode. With another charset, terminals and web pages can show stray "
        "tone marks or lose letters. Keep it only for an old document or app that needs it; "
        "otherwise choose Unicode under Advanced › Mode and charset."
    )
    return [Finding(TIP, title, fix)]


def _steam_findings(facts):
    if facts.steam == steam_launcher.MISSING:
        return []
    if facts.steam == steam_launcher.OURS:
        return [Finding(OK, _("Steam starts ready for Vietnamese"), action=RESET_STEAM)]
    # Nothing types while fcitx5 is stopped, so only what Ngó Sen changed is worth showing.
    if not facts.fcitx_running:
        return []
    if facts.steam == steam_launcher.ALREADY:
        return [Finding(OK, _("Steam starts ready for Vietnamese"))]
    title = _("The Steam window does not type Vietnamese yet")
    if facts.steam == steam_launcher.CUSTOM:
        # The user's own launcher stays as it is.
        fix = _(
            "You have your own Steam launcher. Quit Steam fully, then start it with this command: {}"
        )
        return [Finding(TIP, title, fix.format(f"{steam_launcher.LC_CTYPE} steam"))]
    fix = _(
        "Press Set up Steam, then quit Steam fully and open it again. Games started from Steam "
        "get this setting too."
    )
    return [Finding(TIP, title, fix, SET_UP_STEAM)]


def _desktop_findings(facts):
    if "GNOME" in facts.desktops:
        return (
            _needs(
                facts,
                "QT_IM_MODULE",
                FAIL,
                _("Qt apps have no input method"),
                _("Qt apps use fcitx5"),
            )
            + _needs(
                facts,
                "GTK_IM_MODULE",
                WARN,
                _("Chrome and older GTK apps may have no input method"),
                _("Chrome and older GTK apps use fcitx5"),
            )
            + _forward_keys_findings(facts)
            + _input_panel_findings(facts)
        )
    if facts.session == "x11":
        return _needs(
            facts,
            "GTK_IM_MODULE",
            FAIL,
            _("GTK apps have no input method"),
            _("GTK apps use fcitx5"),
        ) + _needs(
            facts, "QT_IM_MODULE", FAIL, _("Qt apps have no input method"), _("Qt apps use fcitx5")
        )
    if facts.session != "wayland":
        return []
    if "KDE" in facts.desktops:
        found = []
        title = _("KDE does not start fcitx5 as its virtual keyboard")
        if "fcitx" not in facts.kwin_input_method.lower():
            fix = _("System Settings → Keyboard → Virtual Keyboard: choose Fcitx 5.")
            # Plasma 5 only has kwriteconfig5, and install.sh sets this up on Plasma 6 only.
            if facts.has_kwriteconfig:
                action, command = SET_KWIN_INPUT_METHOD, session_setup.KWIN_COMMAND
                found.append(Finding(FAIL, title, fix, action, command))
            else:
                found.append(Finding(FAIL, title, fix))
        elif _kwin_keyboard_off(facts):
            found.append(_kwin_keyboard_off_finding())
        elif facts.started_by_kwin:
            found.append(Finding(OK, _("KDE starts fcitx5 as its virtual keyboard")))
        else:
            found.append(Finding(FAIL, title, after_login=True))
        if facts.env.get("GTK_IM_MODULE") or facts.env.get("QT_IM_MODULE"):
            found.append(
                Finding(
                    WARN,
                    _("GTK_IM_MODULE or QT_IM_MODULE is set on KDE Wayland"),
                    _("KDE Wayland does not need them, and the candidate window may flicker."),
                )
            )
        return found + _kde_click_findings(facts)
    return _needs(
        facts,
        "QT_IM_MODULE",
        WARN,
        _("Qt 5 apps have no input method"),
        _("Qt 5 apps use fcitx5"),
    )


def with_ngosen(layout, items):
    """The group's layout and items once Ngó Sen is added, the way install.sh adds it."""
    if "ngosen" in (im for im, _im_layout in items):
        return layout, items
    if len(items) == 1 and items[0][0].startswith("keyboard-"):
        # Ngó Sen switches to English itself, so it takes the lone keyboard's place and layout.
        return items[0][0].removeprefix("keyboard-"), [("ngosen", "")]
    return layout, items + [("ngosen", "")]


def fix_label(action):
    return {
        START_FCITX: _("Start fcitx5"),
        RESTART_FCITX: _("Restart fcitx5"),
        ADD_NGOSEN: _("Add Ngó Sen"),
        ENABLE_FORWARD_KEYS: _("Turn on"),
        INSTALL_INPUT_PANEL: _("Install"),
        ENABLE_AUTOSTART: _("Start at login"),
        SET_ENVIRONMENT: _("Set for this account"),
        APPLY_ENVIRONMENT: _("Set again"),
        USE_IM_CONFIG: _("Choose fcitx5"),
        SET_KWIN_INPUT_METHOD: _("Choose Fcitx 5"),
        REMOVE_KEYBOARDS: _("Remove"),
        ENABLE_KWIN_KEYBOARD: _("Turn on"),
        SET_UP_STEAM: _("Set up Steam"),
        RESET_STEAM: _("Put back"),
    }[action]


def fixed_message(action):
    return {
        START_FCITX: _("Started fcitx5."),
        RESTART_FCITX: _("Restarted fcitx5."),
        ADD_NGOSEN: _("Added Ngó Sen to the input method list."),
        ENABLE_FORWARD_KEYS: _("Turned on the GNOME extension."),
        INSTALL_INPUT_PANEL: _("Installed Input Method Panel."),
        ENABLE_AUTOSTART: _("fcitx5 will start at login."),
        SET_ENVIRONMENT: _("Saved the settings. Log out and back in to use them."),
        APPLY_ENVIRONMENT: _("Set the saved settings again. Log out and back in to use them."),
        USE_IM_CONFIG: _("Chose fcitx5. Log out and back in to use it."),
        SET_KWIN_INPUT_METHOD: _("Chose Fcitx 5. Log out and back in to use it."),
        REMOVE_KEYBOARDS: _("Removed the extra keyboard. New windows open on Ngó Sen."),
        ENABLE_KWIN_KEYBOARD: _("Turned KDE's virtual keyboard back on."),
        SET_UP_STEAM: _("Set up Steam. Quit Steam fully, then open it from the app menu."),
        RESET_STEAM: _("Put the Steam launcher back. Quit Steam fully, then open it again."),
    }[action]


# fcitx5 takes a moment to come back on the bus after starting.
SETTLE_MS = {
    START_FCITX: 1500,
    RESTART_FCITX: 1500,
    ENABLE_KWIN_KEYBOARD: 1500,
    ENABLE_FORWARD_KEYS: 500,
    INSTALL_INPUT_PANEL: 500,
}
# A slow machine may need longer; check again this often before calling the fix failed.
RETRY_MS, RETRIES = 500, 8


def summary(found, failed=()):
    """Heading and text above the steps; failed fixes have no button left."""
    left = problems(found)
    if not left:
        return _("This machine is ready"), _("Try typing in any app.")
    title = _("Steps left to fix: {}").format(len(left))
    # One fix can clear several steps, such as a file holding several variables.
    fixable = len({f.action for f in left if f.action and f.action not in failed})
    if fixable > 1:
        text = _(
            "Use the button on a step, or fix them all at once. Ngó Sen only changes this "
            "account's settings."
        )
    elif fixable:
        text = _("Use the button on the step. Ngó Sen only changes this account's settings.")
    else:
        text = _("Each step says what to do.")
    return title, text


def version_line(facts):
    """Text under the summary, and the page to link when new versions do not reach this machine."""
    version = facts.ngosen_version or "?"
    if facts.update_repo == update_repo.ON:
        text = _(
            "Ngó Sen {}. This machine has the Ngó Sen repository on: new versions come with "
            "system updates."
        )
        return text.format(version), None
    if facts.update_repo == update_repo.OFF:
        text = _(
            "Ngó Sen {}. This machine does not have the Ngó Sen repository, so it gets no new "
            "versions; the problem you hit may already be fixed."
        )
        return text.format(version), UPDATE_GUIDE_URL
    return f"Ngó Sen {version}", None


def copied_text(command):
    """A long command would not fit in the message."""
    if len(command) > 60:
        return _("Copied the command.")
    return _("Copied: {}").format(command)


def failed_text(finding):
    if finding.action in (SET_UP_STEAM, RESET_STEAM):
        folder = os.path.dirname(steam_launcher.user_launcher(os.environ))
        return _("Could not change the Steam launcher in {}.").format(folder)
    if not finding.command:
        return finding.fix
    return _("Could not fix this.") + " " + finding.fix


def run_fix(action, dbus_handler):
    """Runs a step's fix. Returns (done, undo), where undo puts things back or is None."""
    if action == ADD_NGOSEN:
        group = dbus_handler.input_method_group()
        if group is None:
            return False, None
        name, layout, items = group
        if not dbus_handler.set_input_method_group(name, *with_ngosen(layout, items)):
            return False, None
        # fcitx5 quietly drops an input method it has not loaded, such as one installed after it.
        if "ngosen" not in (dbus_handler.input_method_names() or []):
            dbus_handler.set_input_method_group(name, layout, items)
            return False, None
        return True, lambda: dbus_handler.set_input_method_group(name, layout, items)
    if action == REMOVE_KEYBOARDS:
        return _remove_keyboards(dbus_handler)
    if action == RESTART_FCITX:
        return dbus_handler.restart(), None
    if action == START_FCITX:
        return _succeeds(["fcitx5", "-d"]), None
    if action == ENABLE_FORWARD_KEYS:
        if not _succeeds(["gnome-extensions", "enable", FORWARD_KEYS]):
            return False, None
        return True, lambda: _succeeds(["gnome-extensions", "disable", FORWARD_KEYS])
    if action == INSTALL_INPUT_PANEL:
        return _install_input_panel(), None
    if action == ENABLE_AUTOSTART:
        return session_setup.enable_autostart(os.environ)
    if action == SET_ENVIRONMENT:
        return session_setup.set_environment(os.environ)
    if action == APPLY_ENVIRONMENT:
        return session_setup.apply_environment(os.environ)
    if action == USE_IM_CONFIG:
        return session_setup.use_im_config(os.environ)
    if action == SET_KWIN_INPUT_METHOD:
        return session_setup.set_kwin_input_method(_kwin_input_method(os.environ))
    if action == ENABLE_KWIN_KEYBOARD:
        return _succeeds(KWIN_KEYBOARD_ON), None
    if action == SET_UP_STEAM:
        return steam_launcher.set_up(os.environ), lambda: steam_launcher.take_back(os.environ)
    if action == RESET_STEAM:
        return steam_launcher.take_back(os.environ), lambda: steam_launcher.set_up(os.environ)
    return False, None


def _remove_keyboards(dbus_handler):
    group = dbus_handler.input_method_group()
    # Without Ngó Sen the group would be left empty.
    if group is None or "ngosen" not in (im for im, _im_layout in group[2]):
        return False, None
    name, layout, items = group
    if not dbus_handler.set_input_method_group(name, *without_keyboards(layout, items)):
        return False, None
    return True, lambda: dbus_handler.set_input_method_group(name, layout, items)


def _install_input_panel():
    # GNOME asks the user first and answers "cancelled" when they say no; the call waits for them.
    cmd = [
        "gdbus",
        "call",
        "--session",
        "--timeout",
        "120",
        "--dest",
        INPUT_PANEL_INSTALLER,
        "--object-path",
        "/org/gnome/Shell",
        "--method",
        "org.gnome.Shell.Extensions.InstallRemoteExtension",
        INPUT_PANEL,
    ]
    try:
        out = subprocess.run(cmd, capture_output=True, text=True, timeout=125)
    except (OSError, subprocess.SubprocessError):
        return False
    return out.returncode == 0 and "successful" in out.stdout


def _succeeds(cmd):
    # Not pipes: fcitx5 -d leaves a child holding them, and reading them would wait for it.
    out = subprocess.DEVNULL
    try:
        return subprocess.run(cmd, stdout=out, stderr=out, timeout=10).returncode == 0
    except (OSError, subprocess.SubprocessError):
        return False


# Restarting last: a change made over D-Bus is saved when the old fcitx5 exits.
FIX_ORDER = (
    START_FCITX,
    ADD_NGOSEN,
    REMOVE_KEYBOARDS,
    ENABLE_AUTOSTART,
    SET_ENVIRONMENT,
    APPLY_ENVIRONMENT,
    USE_IM_CONFIG,
    SET_KWIN_INPUT_METHOD,
    ENABLE_KWIN_KEYBOARD,
    ENABLE_FORWARD_KEYS,
    INSTALL_INPUT_PANEL,
    SET_UP_STEAM,
    RESET_STEAM,
    RESTART_FCITX,
)


class Fixes:
    """What the check page's fix buttons are doing; the Qt and GTK pages only draw it."""

    def __init__(self, dbus_handler):
        self.dbus_handler = dbus_handler
        self.busy = set()
        self.failed = set()
        self._retries = 0

    def fixable(self, findings):
        actions = [f.action for f in problems(findings) if f.action]
        return [a for a in dict.fromkeys(actions) if a not in self.failed]

    def run(self, actions):
        """Runs the fixes; returns (done, undos, ms to wait before checking again)."""
        done, undos = [], {}
        for action in sorted(actions, key=FIX_ORDER.index):
            ok, undo = run_fix(action, self.dbus_handler)
            if not ok:
                self.failed.add(action)
                continue
            done.append(action)
            if undo:
                undos[action] = undo
        return done, undos, max((SETTLE_MS.get(a, 0) for a in done), default=0)

    def settle_again(self, done, findings):
        """ms to wait before checking again while a slow fix may still be taking effect, or 0."""
        left = {f.action for f in findings}
        slow = set(done) & set(SETTLE_MS)
        # A restarted fcitx5 shows as not running until it is back on the bus.
        if slow and left & (slow | {START_FCITX}) and self._retries < RETRIES:
            self._retries += 1
            return RETRY_MS
        self._retries = 0
        return 0

    def finish(self, done, undos, findings):
        """After checking again: the message to show and its undo, empty when nothing got fixed."""
        self.busy = set()
        left = {f.action for f in findings}
        # A fix that ran but left its step, such as a restart KWin ignored, did not work.
        self.failed |= left & set(done)
        self.failed &= left
        fixed = [a for a in done if a not in left]
        if not fixed:
            return "", None
        steps = [undos[a] for a in fixed if a in undos]
        return " ".join(fixed_message(a) for a in fixed), self._undo(steps) if steps else None

    @staticmethod
    def _undo(undos):
        def undo():
            return all([step() for step in reversed(undos)])

        return undo


MARKS = {OK: "OK", TIP: "i", WARN: "!", FAIL: "X"}


def _report_header(facts):
    desktop = ":".join(facts.desktops) or "?"
    lines = [
        f"Ngó Sen {facts.ngosen_version or '?'}, fcitx5 {facts.fcitx_version or '?'}",
        f"{facts.distro or '?'}, {desktop}, {facts.session or '?'}",
        " ".join(f"{v}={facts.env.get(v) or '(unset)'}" for v in IM_VARIABLES),
    ]
    if facts.input_methods:
        lines.append("Input methods: " + ", ".join(facts.input_methods))
    saved = [f"{v}={facts.saved_env[v]}" for v in IM_VARIABLES if v in facts.saved_env]
    if saved:
        lines.append("environment.d: " + " ".join(saved))
    if facts.kwin_input_method:
        lines.append(f"KWin InputMethod={facts.kwin_input_method}")
    if facts.kwin_keyboard_on is not None:
        lines.append(f"KWin virtual keyboard: {'on' if facts.kwin_keyboard_on else 'off'}")
    if facts.gnome_shell_version:
        state = facts.forward_keys_state or "not installed"
        panel = facts.input_panel_state or "not installed"
        line = (
            f"GNOME Shell {facts.gnome_shell_version}, forward-keys: {state}, input panel: {panel}"
        )
        if _watches_portal(facts):
            portal = {True: "answered", False: "silent", None: "unknown"}[facts.portal_answered]
            line += f", portal: {portal if facts.has_gnome_portal else 'not installed'}"
        lines.append(line)
    repo = {update_repo.ON: "ngosen repo on", update_repo.OFF: "no ngosen repo"}
    lines.append("Updates: " + repo.get(facts.update_repo, "unknown"))
    return lines


def report(facts, findings, app_test=None):
    """Plain text for the bug report; it lists app names, so the user reviews it before sending."""
    lines = _report_header(facts) + [""]
    lines += [f"[{MARKS[f.level]}] {f.title}" for f in findings] or ["[OK] no setup problem found"]
    if facts.apps:
        lines += ["", "Apps: " + ", ".join(f"{p} ({fe})" for p, fe in facts.apps)]
    if app_test:
        lines += ["", "App test: " + app_test.summary()]
    return "\n".join(lines)


def terminal_report(facts, found, include_apps=False):
    """The report with each step's fix, for a terminal or an AI assistant.

    It never holds typed text, and app names only when asked for.
    """
    lines = [f"# Ngó Sen check. Guide for AI assistants: {AI_HELP_URL}"] + _report_header(facts)
    lines.append("")
    for f in found:
        lines.append(f"[{MARKS[f.level]}] {f.title}")
        if f.fix and f.level != OK:
            lines.append(f"    {f.fix}")
    if include_apps:
        apps = ", ".join(f"{p} ({fe})" for p, fe in facts.apps) or "none"
        lines += ["", "Apps: " + apps]
    else:
        lines += ["", "Apps: not shown (add --include-apps to list them)"]
    return "\n".join(lines)


def issue_url(facts, text):
    query = {"template": "bug_report.yml", "diagnose": text}
    if facts.ngosen_version:
        query["version"] = facts.ngosen_version
    if facts.distro:
        query["distro"] = facts.distro
    return f"{ISSUE_URL}?{urlencode(query)}"


def collect(dbus_handler, ngosen_version="", env=None):
    env = dict(os.environ if env is None else env)
    facts = Facts(env={k: v for k, v in env.items() if k in IM_VARIABLES or k.startswith("XDG_")})
    facts.ngosen_version = ngosen_version
    facts.distro = _distro()
    facts.fcitx_version = _fcitx_version()
    facts.ibus_owns_session = ibus_owns_session(env)
    facts.kwin_input_method = _kwin_input_method(env)
    facts.saved_env = session_setup.saved_environment(env)
    facts.has_im_config = session_setup.has_im_config()
    facts.im_config_chosen = facts.has_im_config and session_setup.xinputrc_runs_fcitx5(env)
    facts.has_kwriteconfig = session_setup.has_kwriteconfig()
    if _checks_login_start(facts):
        facts.starts_at_login = session_setup.starts_at_login(env)
    if _is_kde_wayland(facts):
        facts.started_by_kwin = _fcitx5_started_by_kwin()
        facts.kwin_keyboard_on = _kwin_keyboard_on()
        facts.clicks_running = _kwin_watches_clicks()
        facts.has_touch = _kwin_has_touch()
    facts.addon_replaced = runs_replaced_addon()
    facts.update_repo = update_repo.state()
    names = dbus_handler.input_method_names()
    facts.fcitx_running = names is not None
    if "GNOME" in facts.desktops:
        facts.manager_env = session_setup.user_manager_environment()
        facts.gnome_shell_version = _gnome_shell_version()
        facts.forward_keys_state = _extension_state(FORWARD_KEYS)
        facts.app_names_running = _shell_names_apps()
        facts.clicks_running = _shell_watches_clicks()
        facts.has_gnome_portal = _has_gnome_portal(env)
        # Asking would start fcitx5's on-demand addon for nothing elsewhere, and fcitx5 itself when
        # it is not running.
        if facts.fcitx_running and facts.has_gnome_portal and _watches_portal(facts):
            facts.portal_answered = _portal_answered()
        facts.input_panel_state = _extension_state(INPUT_PANEL)
    facts.ngosen_in_group = "ngosen" in (names or [])
    facts.input_methods = names or []
    facts.ngosen_loaded = dbus_handler.has_input_method("ngosen") is not False
    facts.apps = parse_debug_info(dbus_handler.debug_info())
    facts.output_charset = ((dbus_handler.get_config() or {}).get("values") or {}).get(
        "OutputCharset", "Unicode"
    )
    facts.steam = steam_launcher.state(env)
    return facts


def _distro():
    try:
        with open("/etc/os-release", encoding="utf-8") as f:
            for line in f:
                if line.startswith("PRETTY_NAME="):
                    return line.split("=", 1)[1].strip().strip('"')
    except OSError:
        pass
    return ""


def _fcitx_version():
    try:
        out = subprocess.run(["fcitx5", "--version"], capture_output=True, text=True, timeout=3)
    except (OSError, subprocess.SubprocessError):
        return ""
    return out.stdout.strip()


def _output(cmd):
    # Untranslated labels, so "State:" can be found on any desktop language.
    env = {**os.environ, "LC_ALL": "C"}
    try:
        return subprocess.run(cmd, capture_output=True, text=True, timeout=3, env=env).stdout
    except (OSError, subprocess.SubprocessError):
        return ""


def _gnome_shell_version():
    return _output(["gnome-shell", "--version"]).strip().removeprefix("GNOME Shell ")


def _extension_state(uuid):
    match = re.search(r"^\s*State:\s*(.+?)\s*$", _output(["gnome-extensions", "info", uuid]), re.M)
    return match.group(1) if match else ""


def _shell_names_apps():
    call = ["gdbus", "call", "--session", "--dest", "org.gnome.Shell"]
    call += ["--object-path", "/io/github/ngosen/AppName"]
    call += ["--method", "io.github.ngosen.AppName.Sync"]
    return _output(call).strip() == "()"


def _shell_watches_clicks():
    call = ["gdbus", "introspect", "--session", "--dest", "org.gnome.Shell"]
    call += ["--object-path", "/io/github/ngosen/AppName"]
    return "WatchClicks" in _output(call)


def _has_gnome_portal(env):
    """xdg-desktop-portal-gnome is installed, looked up where install.sh looks."""
    dirs = (env.get("XDG_DATA_DIRS") or "/usr/local/share").split(":") + [SYSTEM_DATA_DIR]
    name = "dbus-1/services/org.freedesktop.impl.portal.desktop.gnome.service"
    return any(os.path.exists(os.path.join(d, name)) for d in dirs if d)


def _portal_answered():
    """True or False as Ngó Sen says; None when it is not loaded or too old to tell."""
    call = ["gdbus", "call", "--session", "--dest", "org.fcitx.Fcitx5", "--object-path", "/ngosen"]
    call += ["--method", "io.github.ngosen.NgoSen1.GnomePortalAnswered"]
    return {"(true,)": True, "(false,)": False}.get(_output(call).strip())


def _is_program(comm, name):
    """Whether comm, a process name as the kernel cuts it, is the program called name.

    NixOS moves a program it wraps to .name-wrapped.
    """
    return comm == name or comm == f".{name}-wrapped"[:15]


def _pids_named(name, proc="/proc"):
    """Directories under proc of this user's processes called name."""
    try:
        pids = [p for p in os.listdir(proc) if p.isdigit()]
    except OSError:
        return []
    uid = os.getuid()
    found = []
    for pid in pids:
        path = os.path.join(proc, pid)
        try:
            if os.stat(path).st_uid != uid:
                continue
            # Any process can pick a name that is not UTF-8.
            with open(os.path.join(path, "comm"), encoding="utf-8", errors="replace") as f:
                if _is_program(f.read().strip(), name):
                    found.append(path)
        except OSError:
            continue
    return found


def _fcitx5_started_by_kwin(proc="/proc"):
    for path in _pids_named("fcitx5", proc):
        try:
            with open(os.path.join(path, "stat"), encoding="utf-8", errors="replace") as f:
                # A program name may hold spaces and brackets, so count from its closing one.
                parent = f.read().rpartition(")")[2].split()[1]
            with open(os.path.join(proc, parent, "comm"), encoding="utf-8", errors="replace") as f:
                if _is_program(f.read().strip(), "kwin_wayland"):
                    return True
        except (OSError, IndexError):
            continue
    return False


def _machine_id():
    for path in ("/var/lib/dbus/machine-id", "/etc/machine-id"):
        try:
            with open(path, encoding="utf-8") as f:
                return f.read().strip()
        except OSError:
            continue
    return ""


def _ibus_address_name(env):
    """Display part of the address file name, as IBus builds it."""
    if env.get("WAYLAND_DISPLAY"):
        return "unix-" + env["WAYLAND_DISPLAY"]
    host, _, rest = env.get("DISPLAY", ":0").partition(":")
    return f"{host or 'unix'}-{rest.split('.')[0] or '0'}"


def ibus_owns_session(env, proc="/proc", machine_id=None):
    """Whether this session's IBus address file names a running ibus-daemon.

    fcitx5 writes its own pid there; another program's IBus, such as the one xpra starts for its
    own display, writes a file for that display and does not count.
    """
    path = env.get("IBUS_ADDRESS_FILE")
    if not path:
        config_home = env.get("XDG_CONFIG_HOME") or os.path.join(env.get("HOME", ""), ".config")
        name = f"{machine_id or _machine_id()}-{_ibus_address_name(env)}"
        path = os.path.join(config_home, "ibus", "bus", name)
    try:
        with open(path, encoding="utf-8", errors="replace") as f:
            match = re.search(r"^IBUS_DAEMON_PID=(\d+)", f.read(), re.M)
        if match is None:
            return False
        with open(
            os.path.join(proc, match.group(1), "comm"), encoding="utf-8", errors="replace"
        ) as f:
            return _is_program(f.read().strip(), "ibus-daemon")
    except OSError:
        return False


def runs_replaced_addon(proc="/proc"):
    """Whether a running fcitx5 still uses a Ngó Sen library that an update has replaced.

    Updating the package does not restart fcitx5, so it keeps typing with the old code.
    """
    for path in _pids_named("fcitx5", proc):
        try:
            with open(os.path.join(path, "maps"), encoding="utf-8", errors="replace") as f:
                if any(line.rstrip().endswith("/libngosen.so (deleted)") for line in f):
                    return True
        except OSError:
            continue
    return False


def _kwin_keyboard_on():
    call = [*KWIN_KEYBOARD_CALL, "org.freedesktop.DBus.Properties.Get"]
    out = _output([*call, "org.kde.kwin.VirtualKeyboard", "enabled"]).strip()
    return {"(<true>,)": True, "(<false>,)": False}.get(out)


def _kwin_watches_clicks():
    call = ["gdbus", "call", "--session", "--dest", "org.kde.KWin", "--object-path", "/Effects"]
    call += ["--method", "org.freedesktop.DBus.Properties.Get"]
    loaded = _output([*call, "org.kde.kwin.Effects", "loadedEffects"])
    return "'ngosen_click_watch'" in loaded and "'ngosen_click_tell'" in loaded


def _kwin_has_touch():
    path = "/org/kde/KWin/InputDevice"
    get = ["gdbus", "call", "--session", "--dest", "org.kde.KWin", "--object-path"]
    all_of = ["--method", "org.freedesktop.DBus.Properties.GetAll"]
    names = _output([*get, path, *all_of, "org.kde.KWin.InputDeviceManager"])
    if "'devicesSysNames'" not in names:
        return True
    for name in re.findall(r"'(event\d+)'", names):
        device = _output([*get, f"{path}/{name}", *all_of, "org.kde.KWin.InputDevice"])
        if "'touch': <false>" not in device or "'tabletTool': <false>" not in device:
            return True
    return False


def _kwin_input_method(env):
    config_home = env.get("XDG_CONFIG_HOME") or os.path.join(env.get("HOME", ""), ".config")
    parser = configparser.ConfigParser(interpolation=None, strict=False)
    try:
        parser.read(os.path.join(config_home, "kwinrc"), encoding="utf-8")
    except configparser.Error:
        return ""
    return parser.get("Wayland", "InputMethod", fallback="")
