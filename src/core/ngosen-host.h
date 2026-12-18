/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
#pragma once

#include <cstdint>
#include <functional>
#include <memory>
#include <optional>
#include <string>
#include <utility>
#include <vector>

namespace ngosen {

    // Keys the typing logic sends to the app on its own, outside the user's key presses.
    enum class EditKey {
        BackSpace,
        Right,
        Shift,
        Return,
        ShiftReturn,
        Tab,
        ShiftTab,
    };

    // The text around the cursor as the app last reported it. Positions count characters.
    class Surrounding {
      public:
        Surrounding() = default;
        Surrounding(std::string text, unsigned int cursor, unsigned int anchor) : valid_(true), text_(std::move(text)), cursor_(cursor), anchor_(anchor) {}

        bool isValid() const {
            return valid_;
        }
        const std::string& text() const {
            return text_;
        }
        unsigned int cursor() const {
            return cursor_;
        }
        unsigned int anchor() const {
            return anchor_;
        }
        bool operator==(const Surrounding& other) const {
            return valid_ == other.valid_ && text_ == other.text_ && cursor_ == other.cursor_ && anchor_ == other.anchor_;
        }

      private:
        bool         valid_ = false;
        std::string  text_;
        unsigned int cursor_ = 0;
        unsigned int anchor_ = 0;
    };

    // What the app told the input method about the focused field.
    struct Field {
        std::string frontend; // how the app talks to the input method: wayland, xim, ibus, dbus, fcitx4
        std::string program;
        std::string reportedProgram;          // the name as reported, when program differs from it (a Flatpak app ID, gnome-shell for the app it relays)
        bool        surroundingText  = false; // the app reports the text around the cursor
        bool        preedit          = false; // the app can show uncommitted text
        bool        formattedPreedit = false;
        bool        url              = false; // the field is an address bar
        bool        keyEventOrderFix = false;
        bool        password         = false; // a password field: not logged, and nothing rewrites its text
        bool        sensitive        = false; // the app asks for what is typed not to be kept, as in a private window
        bool        noAutoCapital    = false; // the app asks for no capitals the user did not type
        bool        terminal         = false; // the field is a terminal, which erases a character for each DEL committed
        bool        sendsNoKeys      = false; // keys the input method sends never reach the app; it deletes only through text
        bool        preeditFallback  = false; // the host may type a word in the preedit when deleting in the field fails
        bool        appNameCurrent   = false; // program names the app focused now, not the one before
        bool        relayedByShell   = false; // GNOME Shell passes the app's edits on through mutter
        bool        shellPressesKeys = false; // GNOME Shell can press keys for us that reach the app like typed ones
        bool        drawsCandidates  = false; // the panel is known to show a candidate list next to the cursor here
        int         caretWidth       = 0;     // size of the cursor rectangle the app last reported, in pixels
        int         caretHeight      = 0;

        bool        hidesText() const {
            return password || sensitive;
        }
    };

    // Where the user is in the candidate list shown in the panel. Indexes count from the first
    // candidate of the whole list; cursor is -1 when nothing is highlighted.
    struct CandidatePage {
        int  total    = 0;
        int  page     = 0;
        int  pageSize = 0;
        int  cursor   = -1;
        bool hasNext  = false;
        bool hasPrev  = false;
    };

    // A timer from Host::startTimer. Destroying it cancels it; never destroy it from its own callback.
    class Timer {
      public:
        virtual ~Timer() = default;
        // Runs the callback once more at deadlineUs; the callback then returns true to keep the timer.
        virtual void rearm(uint64_t deadlineUs) = 0;
    };

    // What the typing logic needs from the input method framework for one text field, so that the
    // logic does not depend on fcitx5 and can be reused by another framework.
    enum class CandidateLayout {
        Column,
        Row
    };

    class Host {
      public:
        virtual ~Host() = default;

        virtual void commitText(const std::string& text) = 0;
        // time is the X server time XIM stamps on the key; other frontends ignore it.
        virtual void forwardKey(EditKey key, bool release, uint32_t time) = 0;
        // Any key as the user pressed it, with its modifier states and hardware keycode.
        virtual void forwardKeyPress(uint32_t sym, uint32_t states, uint32_t code, bool release, uint32_t time) = 0;
        // Deletes size characters starting offset characters from the cursor.
        virtual void deleteSurrounding(int offset, unsigned int size) = 0;
        // Presses keys at the X server: count > 0 presses BackSpace count times, count < 0 selects
        // -count characters with Shift+Left. False when that is unavailable.
        virtual bool pressSystemKeys(int count) = 0;

        // Read fresh on every call: the app may report a new state between two calls.
        virtual Surrounding surrounding() const = 0;
        virtual Field       field() const       = 0;
        virtual bool        hasFocus() const    = 0;
        // The text last selected in the focused X11 window, if nothing was clicked or typed since. Some
        // apps announce a selection this way only. Taking it forgets it.
        virtual std::optional<std::string> takeSelection() = 0;
        // The primary selection, which most apps set to what is selected, on X11 and Wayland alike. Firefox
        // and Qt keep it after the selection is gone. Empty when unknown.
        virtual std::string primarySelection() const = 0;

        // Shows text not committed yet: in the app when it can draw it, otherwise in the panel.
        virtual void showPreedit(const std::string& text, bool underline) = 0;
        virtual void clearPreedit()                                       = 0;
        // Shows text after the cursor in the field that the app never commits, not even when focus
        // leaves; empty takes it away. Reaches the app at once.
        virtual void showHint(const std::string& text) = 0;
        // Clears the preedit, the candidates and the status line of the panel.
        virtual void resetPanel() = 0;
        // Changes above reach the app and the panel only when refreshed.
        virtual void refreshPreedit() = 0;
        virtual void refreshPanel()   = 0;

        // Shows labels pageSize per page: a column with the first highlighted, or a row with none, as
        // its labels carry their own keys. Picking one, by key or by mouse, calls onPick with its index.
        virtual void showCandidates(const std::vector<std::string>& labels, int pageSize, std::function<void(size_t)> onPick, CandidateLayout layout) = 0;
        virtual void hideCandidates()                                                                                                                 = 0;
        // Empty when the panel shows no candidate list.
        virtual std::optional<CandidatePage> candidates() const            = 0;
        virtual void                         highlightCandidate(int index) = 0;
        virtual void                         nextCandidatePage()           = 0;
        virtual void                         prevCandidatePage()           = 0;
        virtual void                         pickCandidate(int index)      = 0;
        // A line under the candidates, such as the page number.
        virtual void setStatus(const std::string& text) = 0;
        // text in the user's language. Messages.sh collects the literals passed here.
        virtual std::string translate(const char* text) const = 0;

        // Calls onTime at deadlineUs on the CLOCK_MONOTONIC clock, give or take accuracyUs, from the
        // input method's event loop. onTime returns false unless it rearmed the timer.
        virtual std::unique_ptr<Timer> startTimer(uint64_t deadlineUs, uint64_t accuracyUs, std::function<bool(Timer&)> onTime) = 0;

        // The text a key symbol types, empty for keys that type none.
        virtual std::string keyText(uint32_t sym) const = 0;
    };

} // namespace ngosen
