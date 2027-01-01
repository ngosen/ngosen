// SPDX-License-Identifier: GPL-3.0-or-later
//
// FcitxHost hands the typing logic plain copies of what fcitx5 knows about the field, and the app
// checks read only those copies. Each capability flag must land in its own Field member, and the
// preedit must reach the app or the panel as before. A key press must read and change the fcitx5
// key event the way the typing logic used to.
#include "ngosen-app-quirks.h"
#include "ngosen-clock.h"
#include "ngosen-fcitx-host.h"
#include "ngosen-gnome-shell.h"
#include "ngosen-program-name.h"
#include "test-input-context.h"

#include <fcitx/event.h>
#include <fcitx/inputpanel.h>
#include <fcitx/text.h>

#include <cstdlib>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <string>
#include <utility>
#include <vector>

namespace {

    int  failures = 0;

    void check(const std::string& step, bool ok) {
        if (!ok) {
            std::cerr << "FAIL: " << step << '\n';
            ++failures;
        }
    }

    std::string describe(const ngosen::Field& f) {
        return std::string(f.surroundingText ? "S" : "-") + (f.preedit ? "P" : "-") + (f.formattedPreedit ? "F" : "-") + (f.url ? "U" : "-") + (f.keyEventOrderFix ? "K" : "-") +
            (f.terminal ? "T" : "-");
    }

    ngosen::Field field(std::string frontend, std::string program) {
        ngosen::Field f;
        f.frontend = std::move(frontend);
        f.program  = std::move(program);
        return f;
    }

    void checkFlags(TestInstance& testInstance) {
        const std::vector<std::pair<fcitx::CapabilityFlag, std::string>> cases = {
            {fcitx::CapabilityFlag::SurroundingText, "S-----"},  {fcitx::CapabilityFlag::Preedit, "-P----"},
            {fcitx::CapabilityFlag::FormattedPreedit, "--F---"}, {fcitx::CapabilityFlag::Url, "---U--"},
            {fcitx::CapabilityFlag::KeyEventOrderFix, "----K-"}, {fcitx::CapabilityFlag::Terminal, "-----T"},
        };
        for (const auto& [flag, expected] : cases) {
            TestInputContext context(&testInstance.instance, "gedit", "dbus");
            context.setCapabilityFlags(fcitx::CapabilityFlags{flag});
            const auto f = ngosen::FcitxHost(&context, &testInstance.instance).field();
            check("flag " + expected + " maps alone, got " + describe(f), describe(f) == expected);
            check("frontend and program are copied", f.frontend == "dbus" && f.program == "gedit");
        }
        using fcitx::CapabilityFlag;
        using fcitx::CapabilityFlags;
        const std::vector<std::pair<CapabilityFlags, bool>> boxes = {
            {CapabilityFlags{CapabilityFlag::Uppercase, CapabilityFlag::Lowercase}, true},
            {CapabilityFlags{CapabilityFlag::Uppercase}, false},
            {CapabilityFlags{CapabilityFlag::Lowercase}, false},
            {CapabilityFlags(), false},
        };
        for (const auto& [caps, marked] : boxes) {
            TestInputContext box(&testInstance.instance, "python3.14", "dbus");
            box.setCapabilityFlags(caps);
            check("only both cases at once mark the settings window's macro boxes", ngosen::FcitxHost(&box, &testInstance.instance).field().macroTextBox == marked);
        }
        TestInputContext context(&testInstance.instance, "chromium", "dbus");
        context.setCursorRect(fcitx::Rect(168, 86, 169, 103));
        const auto caret = ngosen::FcitxHost(&context, &testInstance.instance).field();
        check("the caret size is copied", caret.caretWidth == 1 && caret.caretHeight == 17);
    }

    void checkShellDropsKeys(TestInstance& testInstance) {
        for (const char* version : {"50.0", "50.1", "50.3"})
            check(std::string("GNOME ") + version + " drops forwarded keys", ngosen::gnomeShellDropsForwardedKeys(version));
        for (const char* version : {"50.4", "50.10", "49.5", "51.1", "50", "50.rc", ""})
            check(std::string("GNOME '") + version + "' keeps forwarded keys", !ngosen::gnomeShellDropsForwardedKeys(version));

        bool drops     = true;
        auto sendsKeys = [&](const char* program, const char* frontend, const bool* shellDropsKeys) {
            TestInputContext context(&testInstance.instance, program, frontend);
            return !ngosen::FcitxHost(&context, &testInstance.instance, shellDropsKeys).field().sendsNoKeys;
        };
        check("apps relayed by a dropping GNOME Shell are sent no keys", !sendsKeys("gnome-shell", "ibus", &drops));
        check("an app on its own IBus connection still gets keys", sendsKeys("chromium", "ibus", &drops));
        check("fcitx5's own GTK module still gets keys", sendsKeys("gnome-shell", "dbus", &drops));
        check("without a host flag apps get keys", sendsKeys("gnome-shell", "ibus", nullptr));
        TestInputContext named(&testInstance.instance, "org.mozilla.firefox.desktop", "ibus");
        check("an app fcitx5 names for a dropping GNOME Shell is sent no keys",
              ngosen::FcitxHost(&named, &testInstance.instance, &drops, nullptr, nullptr, true).field().sendsNoKeys);
        drops = false;
        check("a GNOME Shell that keeps keys gets them", sendsKeys("gnome-shell", "ibus", &drops));
    }

    void checkShellFocusedApp(TestInstance& testInstance) {
        std::string focused = "firefox_firefox.desktop";
        auto        field   = [&](const char* program, const char* frontend, const std::string* shellFocusedApp) {
            TestInputContext context(&testInstance.instance, program, frontend);
            return ngosen::FcitxHost(&context, &testInstance.instance, nullptr, shellFocusedApp).field();
        };
        const auto relayed = field("gnome-shell", "ibus", &focused);
        check("an app GNOME Shell relays takes the focused app's name", relayed.program == "firefox_firefox.desktop");
        check("the name GNOME Shell reported is kept", relayed.reportedProgram == "gnome-shell");
        check("the focused app still gets GNOME Shell's edit limits", ngosen::keepsLastEditPerTurn(relayed));
        check("an app with its own name keeps it", field("kitty", "ibus", &focused).program == "kitty");
        check("an app with its own name has no edit limits", !ngosen::keepsLastEditPerTurn(field("kitty", "ibus", &focused)));
        check("without the extension the name stays", field("gnome-shell", "ibus", nullptr).program == "gnome-shell");
        focused.clear();
        const auto unknown = field("gnome-shell", "ibus", &focused);
        check("with no focused app the name stays", unknown.program == "gnome-shell" && unknown.reportedProgram.empty());
        check("with no focused app the edit limits stay", ngosen::keepsLastEditPerTurn(unknown));
        focused = "firefox.desktop";
        check("older fcitx5 reports no name for what GNOME Shell relays", field("", "ibus", &focused).program == "firefox.desktop");
        check("fcitx5's own GTK module keeps its name", field("gnome-shell", "dbus", &focused).program == "gnome-shell");
    }

    void checkShellAppIds(TestInstance& testInstance) {
        auto limited = [&](const char* program, const char* frontend, bool fcitxNamesShellApps) {
            TestInputContext context(&testInstance.instance, program, frontend);
            return ngosen::keepsLastEditPerTurn(ngosen::FcitxHost(&context, &testInstance.instance, nullptr, nullptr, nullptr, fcitxNamesShellApps).field());
        };
        check("an app GNOME Shell relays by its desktop file gets the edit limits", limited("org.mozilla.firefox.desktop", "ibus", true));
        check("a window without a desktop file gets the edit limits", limited("window:183", "ibus", true));
        check("an IBus client with its own name has no edit limits", !limited("kitty", "ibus", true));
        check("fcitx5's own GTK module has no edit limits", !limited("org.mozilla.firefox.desktop", "dbus", true));
        check("before fcitx5 names GNOME's apps, a desktop-like name is the client's own", !limited("org.telegram.desktop", "ibus", false));
    }

    void checkJoinedEdit(TestInstance& testInstance) {
        TestInputContext context(&testInstance.instance, "chromium", "ibus");
        ngosen::fakeClockUs      = 1000000;
        const uint64_t focusInUs = ngosen::monotonicUs();
        ngosen::fakeClockUs += 50000;
        check("right after a focus change the app name may be the old one",
              !ngosen::FcitxHost(&context, &testInstance.instance, nullptr, nullptr, &focusInUs).field().appNameCurrent);
        ngosen::fakeClockUs += 1;
        check("a while after a focus change the app name is current", ngosen::FcitxHost(&context, &testInstance.instance, nullptr, nullptr, &focusInUs).field().appNameCurrent);
        ngosen::fakeClockUs = 0;
        check("without a focus time the app name is never current", !ngosen::FcitxHost(&context, &testInstance.instance).field().appNameCurrent);

        auto relayed = [](const char* program) {
            ngosen::Field f   = field("ibus", program);
            f.reportedProgram = "gnome-shell";
            f.appNameCurrent  = true;
            return f;
        };
        for (const char* program : {"chromium_chromium.desktop", "google-chrome.desktop", "thunderbird_thunderbird.desktop", "code.desktop", "org.gnome.TextEditor.desktop"})
            check(std::string(program) + " takes a joined edit", ngosen::takesJoinedEdit(relayed(program)));
        for (const char* program : {"firefox_firefox.desktop", "firefox-esr.desktop", "org.mozilla.firefox.desktop", "zen.desktop", "app.zen_browser.zen.desktop",
                                    "io.gitlab.librewolf-community.desktop"}) {
            check(std::string(program) + " takes a joined edit", ngosen::takesJoinedEdit(relayed(program)));
            check(std::string(program) + " can keep its cursor past it", ngosen::leavesCursorPastJoinedEdit(relayed(program)));
        }
        check("Chromium leaves its cursor right", !ngosen::leavesCursorPastJoinedEdit(relayed("chromium_chromium.desktop")));
        for (const char* program : {"gnome-shell", "gnome-shell-overview", "ctx_0x1234"})
            check(std::string(program) + " keeps the edit split", !ngosen::takesJoinedEdit(relayed(program)));
        ngosen::Field stale  = relayed("chromium_chromium.desktop");
        stale.appNameCurrent = false;
        check("a name that may be the old app's keeps the edit split", !ngosen::takesJoinedEdit(stale));
    }

    void checkSurrounding(TestInstance& testInstance) {
        TestInputContext  context(&testInstance.instance);
        ngosen::FcitxHost host(&context, &testInstance.instance);
        check("no report yet reads as invalid", !host.surrounding().isValid());
        context.surroundingText().setText("chào bạn", 2, 5);
        const auto s = host.surrounding();
        check("text, cursor and anchor are copied", s.isValid() && s.text() == "chào bạn" && s.cursor() == 2 && s.anchor() == 5);
        context.surroundingText().setText("mới", 3, 3);
        check("the copy keeps the old state", s.text() == "chào bạn");
        check("a new call reads the new state", host.surrounding().text() == "mới");
        context.surroundingText().invalidate();
        check("an invalidated report reads as invalid", !host.surrounding().isValid());
    }

    void checkFocus(TestInstance& testInstance) {
        TestInputContext  context(&testInstance.instance);
        ngosen::FcitxHost host(&context, &testInstance.instance);
        context.focusIn();
        check("focus in is seen", host.hasFocus());
        context.focusOut();
        check("focus out is seen", !host.hasFocus());
    }

    void checkPreedit(TestInstance& testInstance) {
        TestInputContext context(&testInstance.instance);
        context.setCapabilityFlags(fcitx::CapabilityFlags{fcitx::CapabilityFlag::Preedit});
        ngosen::FcitxHost host(&context, &testInstance.instance);
        auto&             panel = context.inputPanel();
        host.showPreedit("tiếng", true);
        check("the app draws the preedit when it can", panel.clientPreedit().toString() == "tiếng" && panel.preedit().toString().empty());
        check("underlined preedit", panel.clientPreedit().size() == 1 && panel.clientPreedit().formatAt(0) == fcitx::TextFormatFlag::Underline);
        check("cursor at the end of the preedit", panel.clientPreedit().cursor() == static_cast<int>(std::string("tiếng").size()));
        const unsigned int updates = context.preeditUpdates();
        host.refreshPreedit();
        check("refreshing sends the preedit", context.preeditUpdates() == updates + 1);
        host.showPreedit("a", false);
        check("plain preedit", panel.clientPreedit().formatAt(0) == fcitx::TextFormatFlag::NoFlag);
        host.clearPreedit();
        check("clearing empties the app's preedit", panel.clientPreedit().toString().empty());

        TestInputContext  plain(&testInstance.instance);
        ngosen::FcitxHost plainHost(&plain, &testInstance.instance);
        plainHost.showPreedit("a", false);
        check("the panel draws the preedit otherwise", plain.inputPanel().preedit().toString() == "a" && plain.inputPanel().clientPreedit().toString().empty());
        plainHost.clearPreedit();
        check("clearing empties the panel's preedit", plain.inputPanel().preedit().toString().empty());
        plainHost.showPreedit("a", false);
        plainHost.resetPanel();
        check("resetting empties the panel", plain.inputPanel().preedit().toString().empty());
    }

    void checkKeys(TestInstance& testInstance) {
        TestInputContext  context(&testInstance.instance);
        ngosen::FcitxHost host(&context, &testInstance.instance);
        auto              press = [&](fcitx::Key key, bool release, auto&& onPress) {
            fcitx::KeyEvent       event(&context, key, release);
            ngosen::FcitxKeyPress p(event);
            onPress(p, event);
        };
        using fcitx::KeyState;
        press(fcitx::Key(FcitxKey_a, KeyState::Ctrl), true, [](ngosen::KeyPress& p, fcitx::KeyEvent&) {
            check("symbol, modifiers and release are copied", p.sym() == FcitxKey_a && p.states() == static_cast<uint32_t>(KeyState::Ctrl) && p.isRelease());
            check("Ctrl+a has a modifier", p.hasModifier());
            check("Ctrl+a is named as fcitx5 normalizes it", p.name() == "Control+A");
            check("a letter is no modifier key", !p.isModifier() && !p.isBareShift());
            check("a letter does not move the cursor", !p.isCursorMove());
        });
        press(fcitx::Key(FcitxKey_a), false, [](ngosen::KeyPress& p, fcitx::KeyEvent& e) {
            check("a has no modifier", !p.hasModifier() && !p.isRelease());
            p.replaceSym(FcitxKey_A);
            check("replacing changes the key the app gets", e.key().sym() == FcitxKey_A && p.name() == "A");
            check("replacing keeps the key as pressed", p.sym() == FcitxKey_a && e.rawKey().sym() == FcitxKey_a);
            check("a key is left for the app by default", !e.filtered() && !e.accepted());
            p.passToApp();
            check("passing to the app changes nothing", !e.filtered() && !e.accepted());
            p.accept();
            check("accepting keeps the key from the app", e.filtered() && e.accepted());
        });
        press(fcitx::Key(FcitxKey_a, KeyState::Super), false, [](ngosen::KeyPress& p, fcitx::KeyEvent& e) {
            p.replaceSym(FcitxKey_A);
            check("replacing keeps the modifiers", e.key().states() == KeyState::Super && p.hasModifier());
        });
        press(fcitx::Key(FcitxKey_Shift_L), false, [](ngosen::KeyPress& p, fcitx::KeyEvent&) { check("left Shift alone is bare", p.isBareShift() && p.isModifier()); });
        press(fcitx::Key(FcitxKey_Shift_R, KeyState::Shift), true, [](ngosen::KeyPress& p, fcitx::KeyEvent&) { check("releasing right Shift is bare", p.isBareShift()); });
        press(fcitx::Key(FcitxKey_Shift_L, KeyState::Ctrl), false, [](ngosen::KeyPress& p, fcitx::KeyEvent&) { check("Shift with Ctrl held is not bare", !p.isBareShift()); });
        press(fcitx::Key(FcitxKey_Shift_L, KeyState::NumLock), false, [](ngosen::KeyPress& p, fcitx::KeyEvent&) { check("Shift with Num Lock on is bare", p.isBareShift()); });
        press(fcitx::Key(FcitxKey_Shift_R, KeyState::CapsLock), false, [](ngosen::KeyPress& p, fcitx::KeyEvent&) { check("Shift with Caps Lock on is bare", p.isBareShift()); });
        press(fcitx::Key(FcitxKey_Shift_L, KeyState::Mod5), false, [](ngosen::KeyPress& p, fcitx::KeyEvent&) { check("Shift with AltGr held is bare", p.isBareShift()); });
        press(fcitx::Key(FcitxKey_Shift_L, fcitx::KeyStates{KeyState::Ctrl, KeyState::NumLock}), false,
              [](ngosen::KeyPress& p, fcitx::KeyEvent&) { check("Shift with Ctrl held is not bare with Num Lock on either", !p.isBareShift()); });
        for (const auto& [state, name] : {std::pair{KeyState::Super2, "Super2"}, {KeyState::Hyper2, "Hyper2"}, {KeyState::Meta, "Meta"}})
            press(fcitx::Key(FcitxKey_Shift_L, state), false,
                  [&](ngosen::KeyPress& p, fcitx::KeyEvent&) { check(std::string("Shift with ") + name + " held is not bare", !p.isBareShift()); });
        press(fcitx::Key(FcitxKey_Control_L), false, [](ngosen::KeyPress& p, fcitx::KeyEvent&) { check("Ctrl is a modifier key", p.isModifier() && !p.isBareShift()); });
        press(fcitx::Key(FcitxKey_Left), false, [](ngosen::KeyPress& p, fcitx::KeyEvent&) { check("Left moves the cursor", p.isCursorMove()); });
        check("a letter types itself", host.keyText(FcitxKey_a) == "a");
        check("a Vietnamese keysym types its letter", host.keyText(0x1001ea1) == "ạ");
        check("Shift types nothing", host.keyText(FcitxKey_Shift_L).empty());
    }

    void checkQuirks() {
        auto gtk             = field("dbus", "gedit");
        gtk.keyEventOrderFix = true;
        check("fcitx5-gtk forwards backspaces", ngosen::forwardsBackspaces(gtk));
        check("D-Bus SDL does not forward backspaces", !ngosen::forwardsBackspaces(field("dbus", "game")));
        auto snap             = field("fcitx4", "app");
        snap.formattedPreedit = true;
        check("fcitx4 GTK module forwards backspaces", ngosen::forwardsBackspaces(snap));
        check("IBus SDL does not forward backspaces", !ngosen::forwardsBackspaces(field("ibus", "SDL_App")));
        auto gtk4            = field("dbus", "nautilus");
        gtk4.surroundingText = true;
        check("fcitx5-gtk4 ignores forwarded keys", ngosen::ignoresForwardedKeys(gtk4));
        check("IBus GTK4 ignores forwarded keys", ngosen::ignoresForwardedKeys(field("ibus", "gtk4-im:nautilus")));
        auto chrome             = field("dbus", "chromium.desktop");
        chrome.keyEventOrderFix = true;
        check("a Chromium page field does not select over autocompletion", !ngosen::selectsOverAutocompletion(chrome));
        chrome.caretWidth  = 239;
        chrome.caretHeight = 15;
        check("a selection in a Chromium page field does not select over autocompletion", !ngosen::selectsOverAutocompletion(chrome));
        chrome.caretWidth  = 1;
        chrome.caretHeight = 17;
        check("the Chromium address bar selects over autocompletion", ngosen::selectsOverAutocompletion(chrome));
        for (const std::string browser : {"helium", "naver-whale-stable", "yandex-browser-stable"}) {
            auto addressBar             = field("dbus", browser);
            addressBar.keyEventOrderFix = true;
            addressBar.caretWidth       = 1;
            addressBar.caretHeight      = 17;
            check(browser + "'s address bar selects over autocompletion", ngosen::selectsOverAutocompletion(addressBar));
        }
        auto vivaldi             = field("dbus", "vivaldi-stable");
        vivaldi.keyEventOrderFix = true;
        vivaldi.caretHeight      = 18;
        check("a Vivaldi field without a selection does not select over autocompletion", !ngosen::selectsOverAutocompletion(vivaldi));
        vivaldi.caretWidth = 73;
        check("the Vivaldi address bar autocompletion is selected over", ngosen::selectsOverAutocompletion(vivaldi));
        vivaldi.caretWidth  = 2;
        vivaldi.caretHeight = 17;
        check("the thin caret of Google Docs in Vivaldi is not selected over", !ngosen::selectsOverAutocompletion(vivaldi));
        vivaldi.caretHeight = 9;
        check("the caret of small text in Vivaldi is not selected over", !ngosen::selectsOverAutocompletion(vivaldi));
        auto terminal             = field("dbus", "gnome-terminal-server");
        terminal.keyEventOrderFix = true;
        check("a terminal does not select over autocompletion", !ngosen::selectsOverAutocompletion(terminal));
        check("IBus surrounding text lags", ngosen::surroundingTextLags(field("ibus", "x")));
        check("LibreOffice applies backspaces late", ngosen::appliesBackspacesLate(field("wayland", "soffice.desktop")));
        check("Firefox hides the address bar flag", ngosen::hidesAddressBarFlag(field("wayland", "firefox")));
        check("Firefox ESR hides the address bar flag", ngosen::hidesAddressBarFlag(field("dbus", "firefox-esr")));
        check("Zen hides the address bar flag", ngosen::hidesAddressBarFlag(field("dbus", "zen")));
        check("LibreWolf hides the address bar flag", ngosen::hidesAddressBarFlag(field("wayland", "librewolf.desktop")));
        check("Waterfox hides the address bar flag", ngosen::hidesAddressBarFlag(field("dbus", "waterfox")));
        check("zenity is not a browser", !ngosen::hidesAddressBarFlag(field("dbus", "zenity")));
    }

    // Desktop files the lookup finds through XDG_DATA_DIRS: Flatpak exports, and a native app with a reverse-DNS name.
    void writeDesktopFiles(const std::filesystem::path& root) {
        const auto write = [](const std::filesystem::path& dir, const std::string& id, const std::string& text) {
            std::filesystem::create_directories(dir);
            std::ofstream(dir / (id + ".desktop")) << text;
        };
        const auto flatpak = root / "flatpak/exports/share/applications";
        write(flatpak, "org.mozilla.firefox", "[Desktop Entry]\r\nName=Firefox\r\nStartupWMClass = firefox \r\n\r\n[Desktop Action new-window]\r\nStartupWMClass=other\r\n");
        write(flatpak, "net.mullvad.MullvadBrowser", "[Desktop Entry]\nStartupWMClass=Mullvad Browser\n");
        write(flatpak, "net.waterfox.waterfox", "[Desktop Entry]\nName=Waterfox\n");
        write(flatpak, "net.lutris.Lutris", "[Desktop Entry]\nStartupWMClass=net.lutris.Lutris\n");
        write(root / "usr/share/applications", "org.gnome.Ptyxis", "[Desktop Entry]\nStartupWMClass=ptyxis\n");
        setenv("XDG_DATA_DIRS", ((root / "flatpak/exports/share").string() + ":" + (root / "usr/share").string()).c_str(), 1);
    }

    void checkFlatpakNames(TestInstance& testInstance) {
        TestInputContext  firefox(&testInstance.instance, "org.mozilla.firefox", "dbus");
        ngosen::FcitxHost host(&firefox, &testInstance.instance);
        const auto        f = host.field();
        check("Flatpak Firefox hides the address bar flag", ngosen::hidesAddressBarFlag(f));
        check("the reported name is kept beside it", f.program == "firefox" && f.reportedProgram == "org.mozilla.firefox");
        check("a StartupWMClass with spaces drops them", ngosen::normalizeProgramName("net.mullvad.MullvadBrowser") == "mullvadbrowser");
        check("without StartupWMClass the last part names it", ngosen::normalizeProgramName("net.waterfox.waterfox") == "waterfox");
        check("a StartupWMClass that is the app ID is skipped", ngosen::normalizeProgramName("net.lutris.Lutris") == "lutris");
        check("the GNOME desktop ID of a Flatpak app is mapped", ngosen::normalizeProgramName("org.mozilla.firefox.desktop") == "firefox");
        check("a native app with a reverse-DNS name is left as reported", ngosen::normalizeProgramName("org.gnome.Ptyxis") == "org.gnome.Ptyxis");
        check("a name with no desktop file is left as reported", ngosen::normalizeProgramName("com.example.Operator") == "com.example.Operator");
        TestInputContext gedit(&testInstance.instance, "gedit", "dbus");
        check("a native name is not marked as mapped", ngosen::FcitxHost(&gedit, &testInstance.instance).field().reportedProgram.empty());
    }

    // The typing logic asks for exact timers with an accuracy of 0; sd-event reads 0 as 250 ms.
    void checkTimer(TestInstance& testInstance) {
        TestInputContext   context(&testInstance.instance);
        ngosen::FcitxHost  host(&context, &testInstance.instance);
        constexpr uint64_t StepUs = 30000;
        int                fired  = 0;
        auto               timer  = host.startTimer(ngosen::monotonicUs() + StepUs, 0, [&fired](ngosen::Timer& t) {
            if (++fired == 5)
                return false;
            t.rearm(ngosen::monotonicUs() + StepUs);
            return true;
        });
        // One long run, since every wake-up fires what is due; on a 250 ms grid only four fit, and
        // the slack covers a slow CI runner.
        pumpEventLoop(testInstance.instance, 800);
        check("five 30 ms timers in a row fire within 800 ms", fired == 5);
    }

} // namespace

int main() {
    configureTestPaths("fcitx5-ngosen-host-field-mapping");
    // Before fcitx5 reads the data directories.
    writeDesktopFiles(std::filesystem::temp_directory_path() / "fcitx5-ngosen-host-field-mapping" / "system");
    TestInstance testInstance;
    checkFlags(testInstance);
    checkShellDropsKeys(testInstance);
    checkShellFocusedApp(testInstance);
    checkShellAppIds(testInstance);
    checkJoinedEdit(testInstance);
    checkSurrounding(testInstance);
    checkFocus(testInstance);
    checkPreedit(testInstance);
    checkKeys(testInstance);
    checkQuirks();
    checkFlatpakNames(testInstance);
    checkTimer(testInstance);
    return failures == 0 ? 0 : 1;
}
