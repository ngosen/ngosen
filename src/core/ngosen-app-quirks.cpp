/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
#include "ngosen-app-quirks.h"

#include "ngosen-gnome-apps.h"
#include "ngosen-strings.h"
#include "ngosen-xtest.h"

namespace ngosen {

    namespace {
        bool isChromiumBrowser(const std::string& program) {
            for (const char* browser : {"chromium", "chrome", "google-chrome", "microsoft-edge", "msedge", "brave", "opera", "helium", "naver-whale", "yandex-browser"}) {
                if (isStartsWith(program, browser))
                    return true;
            }
            return false;
        }

        // The app's own program name. IBus names a client "<toolkit>-im:<program>" (gtk3-im:firefox), and a
        // snap's program repeats the snap name (firefox_firefox).
        std::string programName(const std::string& name, bool viaIbus) {
            std::string program = stripDesktopSuffix(name);
            if (viaIbus) {
                program                 = stripImClientPrefix(program);
                const size_t underscore = program.find('_');
                if (underscore != std::string::npos && program.compare(0, underscore, program, underscore + 1) == 0)
                    program.erase(underscore);
            }
            return program;
        }

        std::string appName(const Field& field) {
            return programName(field.program, field.frontend == "ibus");
        }

        // Debian names its Firefox ESR program firefox-esr. GNOME names relayed apps by desktop file, a
        // reverse-DNS ID for Fedora's Firefox and for Flatpaks.
        bool isFirefoxFamily(const std::string& program) {
            if (isStartsWith(program, "firefox"))
                return true;
            for (const char* name : {"zen", "librewolf", "waterfox", "floorp", "mullvadbrowser", "mullvad-browser", "icecat", "org.mozilla.firefox", "app.zen_browser.zen",
                                     "io.gitlab.librewolf-community", "net.waterfox.waterfox", "one.ablaze.floorp", "net.mullvad.MullvadBrowser"}) {
                if (program == name)
                    return true;
            }
            return false;
        }

        // WPS Writer, Spreadsheets and Presentation; WPS 12 shows them all in one wpsoffice window.
        bool isWps(const std::string& program) {
            return program == "wps" || program == "et" || program == "wpp" || program == "wpsoffice";
        }

        // GTK4 terminals reach fcitx5 without the terminal purpose: fcitx5-gtk4 up to 5.1.8 and fcitx5's IBus frontend drop it.
        bool isGtk4Terminal(const Field& field) {
            const bool gtk4Module = (field.frontend == "dbus" && !field.keyEventOrderFix) || (field.frontend == "ibus" && isStartsWith(field.program, "gtk4-im:"));
            if (!gtk4Module)
                return false;
            const std::string name = appName(field);
            return name == "ptyxis" || name == "kgx" || name == "com.mitchellh.ghostty";
        }

        // On X11 kitty talks to IBus itself, under the client name of its GLFW fork and with no input purpose.
        // GLFW proper has no IBus support, so no other app uses that name.
        bool isKittyOnX11(const Field& field) {
            return field.frontend == "ibus" && field.program == "GLFW_Application";
        }

        // Behind GNOME Shell the app is known by its app id, and fcitx5's IBus frontend drops the terminal purpose.
        bool isShellRelayedTerminal(const Field& field) {
            if (field.frontend != "ibus")
                return false;
            const std::string name = appName(field);
            return name == "org.gnome.Ptyxis" || name == "org.gnome.Console" || name == "org.gnome.Terminal";
        }

        // Electron editors whose integrated terminal runs xterm.js without setting the terminal flag.
        bool isElectronCodeEditorName(const std::string& program) {
            for (const char* editor : {"antigravity", "code", "codium", "vscodium", "cursor", "windsurf"}) {
                if (program == editor || isStartsWith(program, std::string(editor) + "-"))
                    return true;
            }
            // Orca's window is named "orca" and its program "orca-ide"; other orca-* programs (OrcaSlicer) are not editors.
            return program == "orca" || program == "orca-ide";
        }
    } // namespace

    bool isElectronCodeEditor(const Field& field) {
        return isElectronCodeEditorName(appName(field));
    }

    bool forwardsBackspaces(const Field& field) {
        if (field.sendsNoKeys)
            return false;
        // On wayland_v2 (input-method-v2: Sway, Hyprland) fcitx5 sends forwarded keys through a virtual keyboard.
        if (field.frontend == "wayland" || field.frontend == "wayland_v2") {
            return true;
        }
        if (field.frontend == "xim") {
            // A forwarded key that reaches a client inside one of its own XIM requests comes back to us
            // and lands after the commit (WordCraft); XTEST keys queue in order like typed ones. LibreOffice's
            // X11 interface keeps only one of several forwarded keys, but takes the ones GNOME Shell presses.
            // Pressed backspaces share one time, and GLFW acts even on the one that marks their end.
            return commitsWithForwardedKeys(field) || field.newerKeysOnly || (!xtestAvailable() && !takesSentKeyEvents(field) && !field.shellPressesKeys);
        }
        if (field.frontend == "ibus") {
            // SDL takes only commits and preedit from the IM.
            return !isStartsWith(field.program, "SDL") && !takesSentKeyEvents(field);
        }
        if (field.frontend == "dbus") {
            // fcitx5-gtk and fcitx5-qt set one of these; SDL sets neither and handles only commits and preedit.
            return field.keyEventOrderFix || field.surroundingText;
        }
        if (field.frontend == "fcitx4") {
            // Snap apps bundle the fcitx4 GTK module, which sets one of these; SDL 2.0.12 and older speak
            // this protocol too and set at most Preedit.
            return field.formattedPreedit || field.surroundingText;
        }
        return false;
    }

    bool commitsWithForwardedKeys(const Field& field) {
        // XIM reports nothing that sets GPUI apart; these are its programs, Zed also as Nixpkgs wraps it and as built from source.
        const std::string name = appName(field);
        return field.frontend == "xim" && (name == "zed-editor" || name == ".zed-editor-wrapped" || name == "zed" || name == "teams");
    }

    bool takesSentKeyEvents(const Field& field) {
        // WPS over IBus ignores forwarded keys and surrounding deletions, and reports the same flags as
        // Qt clients that honour them.
        if (field.frontend == "ibus")
            return isWps(appName(field)) && xsendAvailable();
        // Wine and WordCraft apply forwarded keys after a later commit and report nothing that sets them
        // apart; xterm and XInput2 clients drop sent events, so the rest never get them.
        const std::string name = appName(field);
        return field.frontend == "xim" && (isStartsWith(name, "wine") || name == "wordcraft") && xsendAvailable();
    }

    bool commitCanPassSentKeys(const Field& field) {
        return mayReadKeysPerFrame(field) && takesSentKeyEvents(field);
    }

    bool mayReadKeysPerFrame(const Field& field) {
        return field.frontend == "xim" && isStartsWith(appName(field), "wine");
    }

    bool ignoresForwardedKeys(const Field& field) {
        if (field.frontend == "ibus") {
            // IBus for GTK4 feeds forwarded keys back into the IM instead of the widget.
            return isStartsWith(field.program, "gtk4-im:");
        }
        // fcitx5-gtk4 discards forwarded keys, and is the D-Bus client that leaves this flag unset.
        return field.frontend == "dbus" && !field.keyEventOrderFix && field.surroundingText;
    }

    bool appliesEarlyKeysFirst(const Field& field) {
        // Firefox over D-Bus does this; other D-Bus clients keep the order, so a commit costs them nothing.
        return field.frontend == "dbus" && field.surroundingText;
    }

    bool erasesWithCommittedDel(const Field& field) {
        // kitty and VTE over Wayland claim surrounding text but never send any.
        if (field.terminal) {
            // Alacritty pastes a commit longer than one character once the app turns on bracketed paste,
            // so the DEL would be pasted, not run.
            const std::string name = appName(field);
            return name != "Alacritty" && name != "alacritty";
        }
        // XIM has no input purpose, so xterm is known only by name.
        if (field.frontend == "xim")
            return appName(field) == "xterm";
        if (field.surroundingText)
            return false;
        // Behind GNOME Shell; their text boxes, such as Konsole's Find, report their text.
        const std::string name = appName(field);
        if (field.frontend == "ibus" && (name == "org.kde.konsole" || name == "kitty"))
            return true;
        return isGtk4Terminal(field) || isShellRelayedTerminal(field) || isKittyOnX11(field);
    }

    bool takesCommitAsKeyText(const Field& field) {
        // In the kitty keyboard protocol Ghostty reports a key whose text has a DEL by its code, and an Enter
        // with text sends only the text. fcitx5-gtk4 hands over what is committed during a key along with it.
        return field.frontend == "dbus" && appName(field) == "com.mitchellh.ghostty";
    }

    bool takesDoubleHyphenLiterally(const Field& field) {
        if (field.terminal || field.url || isGtk4Terminal(field) || isShellRelayedTerminal(field) || isKittyOnX11(field))
            return true;
        // XIM has no input purpose, so xterm is known only by name.
        return field.frontend == "xim" && appName(field) == "xterm";
    }

    bool writesMacros(const Field& field) {
        return field.macroTextBox || appName(field) == "io.github.ngosen.NgoSen.Settings";
    }

    bool reportsNoTypedText(const Field& field) {
        // GNOME names the app by its desktop file, which the snap and the Flatpak rename.
        const std::string program = appName(field);
        return program == "sublime_text" || program == "sublime-text_subl" || program == "com.sublimehq.SublimeText";
    }

    bool runsShellOnPty(const Field& field) {
        if (isGtk4Terminal(field) || isShellRelayedTerminal(field) || isKittyOnX11(field))
            return true;
        // Konsole and xfce4-terminal set no terminal flag, GNOME Terminal over D-Bus and XIM clients no input
        // purpose; the names are the terminals whose app id was read on a real desktop.
        const std::string name = appName(field);
        if (field.frontend == "xim" && name == "xterm")
            return true;
        for (const char* terminal : {"org.kde.konsole", "konsole", "kitty", "Alacritty", "alacritty", "com.mitchellh.ghostty", "gnome-terminal-server", "org.gnome.Terminal",
                                     "xfce4-terminal", "kgx", "ptyxis"}) {
            if (name == terminal)
                return true;
        }
        return false;
    }

    bool selectsOverAutocompletion(const Field& field) {
        if ((field.frontend != "dbus" && field.frontend != "fcitx4") || !forwardsBackspaces(field) || field.surroundingText || field.caretWidth <= 0)
            return false;
        const std::string program = appName(field);
        // Vivaldi draws its address bar as a web page field, so only the selected autocompletion sets it
        // apart from the caret of a page field. Google Docs and Slides report that caret 2 wide at any
        // text size, so comparing with the height would take small text for a selection.
        if (isStartsWith(program, "vivaldi"))
            return field.caretWidth > 2;
        // Chromium reports a thin caret for its own text fields. A web page field with a selection reports
        // the selection instead (Google Sheets autocompletion), and Shift+Left there loses text.
        if (field.caretWidth * 8 > field.caretHeight)
            return false;
        // Terminals match the checks above too, and print Shift+Left instead of selecting.
        return isChromiumBrowser(program);
    }

    bool focusChangeShowsBrowserField(const Field& field) {
        return field.frontend == "dbus" && !isStartsWith(appName(field), "vivaldi");
    }

    bool typesOverPrimarySelection(const Field& field) {
        // Terminals, Emacs and Vim also own the primary selection and report the same, but type elsewhere.
        const std::string program = appName(field);
        return isChromiumBrowser(program) || isStartsWith(program, "vivaldi") || isStartsWith(program, "coccoc") || isWps(program);
    }

    bool showsNoTypedText(const Field& field) {
        return field.frontend == "xim" || field.terminal || runsShellOnPty(field);
    }

    bool surroundingTextLags(const Field& field) {
        return field.frontend == "ibus";
    }

    bool mayHoldForwardedKeyDown(const Field& field) {
        return field.frontend == "wayland_v2";
    }

    bool takesReleaseAsPress(const Field& field) {
        return isKittyOnX11(field);
    }

    bool keyOvertakesCommit(const Field& field) {
        return field.frontend == "dbus" || field.frontend == "ibus";
    }

    bool commitCanCrossStateUpdate(const Field& field) {
        return field.frontend == "wayland_v2" && !field.terminal;
    }

    // Only GNOME Shell sends edits through mutter; nothing else the field reports tells it apart.
    bool keepsLastEditPerTurn(const Field& field) {
        return field.relayedByShell || (field.frontend == "ibus" && (appName(field) == "gnome-shell" || field.reportedProgram == "gnome-shell"));
    }

    // An app with no name of its own could be Firefox, as could a name left over from the window before.
    bool takesJoinedEdit(const Field& field) {
        return field.appNameCurrent && !namesNoApp(field) && !isGnomeSearch(field) && !isStartsWith(field.program, "ctx_");
    }

    bool leavesCursorPastJoinedEdit(const Field& field) {
        return isFirefoxFamily(appName(field));
    }

    // With its extension off, GNOME Shell relays every app under its own name.
    bool namesNoApp(const Field& field) {
        return field.frontend == "ibus" && appName(field) == "gnome-shell";
    }

    bool isGnomeSearch(const Field& field) {
        return appName(field) == gnomeOverviewApp;
    }

    bool dropsCommitsWithoutFocus(const Field& field) {
        return field.frontend == "wayland" || field.frontend == "wayland_v2";
    }

    bool limitsCommitSize(const Field& field) {
        return dropsCommitsWithoutFocus(field) || keepsLastEditPerTurn(field);
    }

    bool keepsFocusWhenEmptied(const Field& field) {
        // Gnumeric's cell editor drops a forwarded Backspace while it starts, and reports nothing that
        // sets it apart. Newer builds name themselves by their app ID.
        const std::string program = appName(field);
        return program == "gnumeric" || program == "org.gnumeric.gnumeric";
    }

    bool appliesBackspacesLate(const Field& field) {
        return appName(field) == "soffice";
    }

    bool deletesThroughSurroundingFirst(const Field& field) {
        // XIM has no surrounding text.
        return field.frontend == "ibus" || field.frontend == "wayland" || field.frontend == "wayland_v2" || field.frontend == "dbus" || field.frontend == "fcitx4";
    }

    bool takesDeletionOnStaleCopy(const Field& field) {
        // The name stands for a GTK client: Qt ones convert the count on their own cached copy.
        return (field.frontend == "dbus" || field.frontend == "fcitx4") && isFirefoxFamily(appName(field));
    }

    bool joinsLinesOfComposition(const Field& field) {
        return isFirefoxFamily(appName(field));
    }

    bool deletionOvertakesPassedKey(const Field& field) {
        return field.frontend == "dbus" && isFirefoxFamily(appName(field));
    }

    bool reportsCursorLineOnly(const Field& field) {
        return (field.frontend == "dbus" || field.frontend == "fcitx4" || field.frontend == "ibus") && isFirefoxFamily(appName(field));
    }

    bool reportsLateAfterForwardedKeys(const Field& field) {
        return field.frontend == "fcitx4" && isFirefoxFamily(appName(field));
    }

    bool appliesDeletionsEarly(const Field& field) {
        return field.frontend == "fcitx4" && isFirefoxFamily(appName(field));
    }

    bool reportsTrailKeys(const Field& field) {
        return field.frontend != "ibus" && hidesAddressBarFlag(field);
    }

    bool keepsOldCopyAfterEdit(const Field& field) {
        // Firefox over GTK 3 asks for a new copy only when a commit arrives, and nothing it reports shows this.
        return (field.frontend == "wayland" || field.frontend == "wayland_v2") && hidesAddressBarFlag(field);
    }

    bool reportsReplacementsWithLaterKey(const Field& field) {
        return field.frontend == "ibus";
    }

    bool reportsDeletionsWithNextKey(const Field& field) {
        return field.frontend == "dbus" && isFirefoxFamily(appName(field));
    }

    bool countsDeletionOnCopy(const Field& field) {
        return field.frontend == "ibus" || field.frontend == "wayland" || field.frontend == "wayland_v2";
    }

    bool buffersTypedLetters(const Field& field) {
        // Frontends that count a deletion on their own copy already wait for it to catch up.
        return appName(field) == "soffice" && !countsDeletionOnCopy(field);
    }

    bool reportsSelectionAlone(const Field& field) {
        // Its text engine does so to let input methods reconvert a selection; no flag shows it.
        const std::string program = appName(field);
        return program == "soffice" || isStartsWith(program, "libreoffice");
    }

    bool mayHideSpaceAtEnd(const Field& field) {
        // The name stands for Writer and Calc alike; Calc shows the space once it reports.
        return appName(field) == "soffice" && field.surroundingText;
    }

    bool reportsFieldOnlyOnKey(const Field& field) {
        // Nothing Calc reports sets it apart from a text field that keeps its text.
        return field.frontend == "wayland" && appName(field) == "libreoffice-calc";
    }

    bool pageMayKeepOwnText(const Field& field) {
        const std::string program = appName(field);
        return (field.frontend == "ibus" || field.frontend == "wayland") && !field.url &&
            (isChromiumBrowser(program) || isStartsWith(program, "vivaldi") || isStartsWith(program, "coccoc"));
    }

    bool isWebBrowser(const Field& field) {
        const std::string program = appName(field);
        return isChromiumBrowser(program) || isStartsWith(program, "vivaldi") || isStartsWith(program, "coccoc") || isFirefoxFamily(program) || program == "epiphany" ||
            program == "org.gnome.Epiphany";
    }

    bool mayShowWebTerminal(const Field& field) {
        const std::string program = appName(field);
        return isFirefoxFamily(program) || program == "epiphany" || program == "org.gnome.Epiphany" || isStartsWith(program, "vaultid") || isElectronCodeEditorName(program) ||
            (field.frontend == "ibus" && program == "gnome-shell");
    }

    // A rule saved for an IBus client may carry its "gtk3-im:" spelling.
    bool typesInPreeditWithoutClickReports(const std::string& appName) {
        return isFirefoxFamily(programName(appName, true));
    }

    // The forks share Firefox's address bar.
    bool hidesAddressBarFlag(const Field& field) {
        return isFirefoxFamily(appName(field));
    }

} // namespace ngosen
