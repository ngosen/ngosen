/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
// A tone key typed over a selected word changes that word's tone.
#include "fake-app.h"
#include "fake-engine.h"
#include "fake-host.h"

#include "ngosen-globals.h"
#include "ngosen-keysym.h"
#include "ngosen-state.h"

#include <algorithm>
#include <functional>
#include <iostream>
#include <memory>
#include <string>
#include <vector>

using ngosen::Field;
using ngosen::Mode;
using ngosen::test::AppQuirks;
using ngosen::test::FakeApp;
using ngosen::test::FakeLoop;
using ngosen::test::FakeResources;
using ngosen::test::WithCtrl;

namespace {

    int  failures = 0;

    void check(bool ok, const std::string& what, const std::string& actual) {
        if (!ok) {
            std::cerr << "FAIL: " << what << "\n  got: " << actual << '\n';
            ++failures;
        }
    }

    Field makeField(const std::string& frontend = "wayland", bool surroundingText = true) {
        Field field;
        field.frontend        = frontend;
        field.surroundingText = surroundingText;
        field.preedit         = true;
        return field;
    }

    struct Run {
        Field                                    field = makeField();
        AppQuirks                                quirks;
        Mode                                     mode = Mode::Sen;
        std::string                              typed; // Telex keys typed first
        std::string                              tail;  // text the app puts after them, not through the input method
        size_t                                   anchor        = 0;
        size_t                                   cursor        = 0;
        bool                                     repeatsReport = false; // reports the old state once more, as Firefox does
        uint32_t                                 tone          = 's';
        std::vector<uint32_t>                    after;          // keys once the tone has changed
        int                                      settleMs = 150; // wait after the tone key
        int                                      gapMs    = 150; // wait after each key in after
        std::function<void(FakeResources&)>      configure;
        std::function<void(FakeApp&, FakeLoop&)> beforeTone;
        std::function<void(FakeApp&, FakeLoop&)> beforeAfter;
    };

    struct Result {
        std::string hint; // the status line once the word has changed, empty when it did not
        std::string preedit;
        std::string text;
        int         shortcuts = 0; // Ctrl or Alt keys that reached the app
    };

    Result retone(const Run& run) {
        realMode = run.mode;
        realtextLen.store(0);
        g_mouse_clicked.store(false);
        FakeLoop      loop;
        FakeResources resources;
        if (run.configure)
            run.configure(resources);
        auto                owned = std::make_unique<FakeApp>(loop, run.field, run.quirks);
        FakeApp*            app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        state.activate(run.mode, false);
        for (const char c : run.typed) {
            app->type(c == '\n' ? ngosen::key::Return : static_cast<uint32_t>(c));
            loop.pump(5);
        }
        loop.pump(150);
        if (!run.tail.empty()) {
            app->returnWithText(run.tail, 20);
            loop.pump(150);
        }
        app->select(run.anchor, run.cursor);
        // The double click that selected the word, which the click watcher sees.
        if (run.quirks.announcesSelection)
            g_mouse_clicked.store(true);
        loop.pump(150);
        if (run.beforeTone)
            run.beforeTone(*app, loop);
        app->type(run.tone);
        if (run.repeatsReport)
            state.surroundingUpdated();
        loop.pump(run.settleMs);
        Result result;
        result.hint    = app->status();
        result.preedit = app->shownPreedit();
        if (run.beforeAfter)
            run.beforeAfter(*app, loop);
        for (const uint32_t sym : run.after) {
            app->type(sym);
            loop.pump(run.gapMs);
        }
        loop.pump(300);
        result.text      = app->text();
        result.shortcuts = app->shortcuts();
        g_mouse_clicked.store(false);
        return result;
    }

    // "abc nhanh xyz" with nhanh selected.
    Run nhanh(size_t anchor = 4, size_t cursor = 9) {
        Run run;
        run.typed  = "abc nhanh xyz";
        run.anchor = anchor;
        run.cursor = cursor;
        return run;
    }

    // GNOME acts on Tab and Esc in its search box before the input method sees them.
    void testNoRetoneInGnomeSearch() {
        Run run           = nhanh();
        run.field         = makeField("ibus", true);
        run.field.program = "gnome-shell-overview";
        Result r          = retone(run);
        check(r.hint.empty() && r.text == "abc s xyz", "gnome search: a tone key over a selection is left as typed", r.text);

        run               = nhanh();
        run.field         = makeField("ibus", true);
        run.field.program = "firefox.desktop";
        r                 = retone(run);
        check(r.text == "abc nhánh xyz", "gnome app: a tone key over a selection changes the word", r.text);
    }

    void testRetone() {
        auto r = retone(nhanh());
        check(r.text == "abc nhánh xyz" && !r.hint.empty(), "a tone key over a selected word changes it at once", r.text);
        r = retone(nhanh(9, 4));
        check(r.text == "abc nhánh xyz", "the selection may run either way", r.text);

        Run firefox                      = nhanh();
        firefox.quirks.hidesSelectionEnd = true;
        r                                = retone(firefox);
        check(r.text == "abc nhánh xyz", "a field that hides the selection end", r.text);
        firefox.repeatsReport = true;
        r                     = retone(firefox);
        check(r.text == "abc nhánh xyz", "a repeated old report is not the answer", r.text);

        Run gnome   = nhanh();
        gnome.field = makeField("ibus");
        r           = retone(gnome);
        check(r.text == "abc nhánh xyz", "a field behind GNOME Shell's IBus bridge", r.text);
        gnome.after = {'a', 'c', 'h', 's'};
        r           = retone(gnome);
        check(r.text == "abc sách xyz", "behind the IBus bridge a letter after the key puts it back", r.text);

        // Only a deletion through the surrounding text can change the word here.
        Run surrounding                       = nhanh();
        surrounding.field                     = makeField("ibus");
        surrounding.field.sendsNoKeys         = true;
        surrounding.quirks.dropsForwardedKeys = true;
        r                                     = retone(surrounding);
        check(r.text == "abc nhánh xyz", "ibus sen: a deletion through the surrounding text keeps the text after the cursor", r.text);

        Run run   = nhanh();
        run.after = {ngosen::key::Escape};
        r         = retone(run);
        check(r.text == "abc s xyz", "Esc puts back the key", r.text);
        run.after = {ngosen::key::Escape, 'a'};
        r         = retone(run);
        check(r.text == "abc sa xyz", "after Esc, typing goes on from the key", r.text);
        run.after = {'a', 'c', 'h', 's'};
        r         = retone(run);
        check(r.text == "abc sách xyz", "a letter after the key puts it back and starts a word with it", r.text);
        run.after = {'f'};
        r         = retone(run);
        check(r.text == "abc nhành xyz", "another tone key changes the tone again", r.text);
        run.after = {'f', ngosen::key::Escape};
        r         = retone(run);
        check(r.text == "abc s xyz", "Esc after a second tone key puts back the first key", r.text);
        run.after = {ngosen::key::space};
        r         = retone(run);
        check(r.text == "abc nhánh  xyz", "a space keeps the new tone", r.text);

        // The letters arrive while the forwarded backspace for the retone is still on its way.
        Run fast              = nhanh();
        fast.field            = makeField("xim");
        fast.quirks.keyStepMs = 8;
        fast.settleMs         = 1;
        fast.gapMs            = 3;
        fast.after            = {'a', 'c', 'h', 's'};
        r                     = retone(fast);
        check(r.text == "abc sách xyz", "letters typed during the retone still put the key back", r.text);
        run.after = {ngosen::key::Tab};
        r         = retone(run);
        check(r.text == "abc s xyz", "Tab puts back the key", r.text);
        run.after = {'s'};
        r         = retone(run);
        check(r.text == "abc s xyz", "the tone key again puts it back", r.text);
        run.after = {'s', 'a'};
        r         = retone(run);
        check(r.text == "abc sa xyz", "after the tone key again, typing goes on", r.text);

        Run vni       = nhanh();
        vni.typed     = "abc hai xyz";
        vni.cursor    = 7;
        vni.tone      = '2';
        vni.configure = [](FakeResources& res) { res.mutableOptions().inputMethod = "VNI"; };
        r             = retone(vni);
        check(r.text == "abc hài xyz", "VNI: a digit over a word changes its tone", r.text);
        vni.after = {'2'};
        r         = retone(vni);
        check(r.text == "abc 2 xyz", "VNI: the digit again gives the digit", r.text);
    }

    void testWords() {
        const auto retoneOf = [](const std::string& typed, size_t from, size_t to, uint32_t tone, const std::function<void(FakeResources&)>& configure = {}) {
            Run run;
            run.typed     = typed;
            run.anchor    = from;
            run.cursor    = to;
            run.tone      = tone;
            run.configure = configure;
            return retone(run);
        };
        auto r = retoneOf("abc nhanhj xyz", 4, 9, 's');
        check(r.text == "abc nhánh xyz", "another tone replaces the old one", r.text);
        r = retoneOf("abc nhanhs xyz", 4, 9, 'z');
        check(r.text == "abc nhanh xyz", "the key that removes a tone", r.text);
        r = retoneOf("abc NHANH xyz", 4, 9, 's');
        check(r.text == "abc NHÁNH xyz", "capitals keep their case", r.text);
        r = retoneOf("abc dduwowngf xyz", 4, 9, 's');
        check(r.text == "abc đướng xyz", "a word with đ and horns", r.text);
        r = retoneOf("abc af xyz", 4, 5, 's');
        check(r.text == "abc á xyz", "a single letter that has a mark", r.text);
        r = retoneOf("abc nhanh xyz", 4, 9, '1', [](FakeResources& res) { res.mutableOptions().inputMethod = "VNI"; });
        check(r.text == "abc nhánh xyz", "VNI tone key", r.text);
        r = retoneOf("abc nhanh xyz", 4, 9, '\'', [](FakeResources& res) { res.mutableOptions().inputMethod = "VIQR"; });
        check(r.text == "abc nhánh xyz", "VIQR tone key", r.text);

        r = retoneOf("abc a xyz", 4, 5, 's');
        check(r.hint.empty() && r.text == "abc s xyz", "a bare letter is left as typed", r.text);
        r = retoneOf("abc tieengs xyz", 4, 9, 's');
        check(r.hint.empty() && r.text == "abc s xyz", "the tone the word already has", r.text);
        r = retoneOf("abc nhanh xyz", 4, 9, 'x');
        check(r.hint.empty() && r.text == "abc x xyz", "a word the engine restores as invalid", r.text);
        r = retoneOf("abc hello xyz", 4, 9, 's');
        check(r.hint.empty() && r.text == "abc s xyz", "an English word", r.text);
        r = retoneOf("abc nhanh xyz", 0, 9, 's');
        check(r.hint.empty() && r.text == "s xyz", "two words", r.text);
        r = retoneOf("abc nhanh xyz", 6, 9, 's');
        check(r.hint.empty() && r.text == "abc nhs xyz", "part of a word", r.text);
    }

    // "abc nhanh xyz " typed in Preedit with nhanh selected, in an app that erases the selection once the
    // preedit shows.
    Run nhanhInPreedit(size_t anchor = 4, size_t cursor = 9) {
        Run run                    = nhanh(anchor, cursor);
        run.mode                   = Mode::Preedit;
        run.typed                  = "abc nhanh xyz ";
        run.quirks.erasesOnPreedit = true;
        return run;
    }

    void testPreeditRetone() {
        Run run   = nhanhInPreedit();
        run.after = {' '};
        Result r  = retone(run);
        check(r.preedit == "nhánh" && !r.hint.empty() && r.text == "abc nhánh  xyz ", "preedit: a tone key over a selected word puts it back retoned", r.preedit + " | " + r.text);

        // GNOME Shell may not report the selection before the key.
        run                         = nhanhInPreedit();
        run.quirks.hidesCursorMoves = true;
        r                           = retone(run);
        check(r.preedit == "nhánh", "preedit: a selection never reported is still retoned", r.preedit);

        run                        = nhanhInPreedit();
        run.quirks.erasesOnPreedit = false;
        run.after                  = {' '};
        r                          = retone(run);
        check(r.preedit == "s" && r.hint.empty() && r.text == "abc s  xyz ", "preedit: an app that keeps the selection until the commit gets the key", r.preedit + " | " + r.text);

        run       = nhanhInPreedit();
        run.after = {'s', ' '};
        r         = retone(run);
        check(r.text == "abc s  xyz ", "preedit: the tone key again puts back the key", r.text);

        run       = nhanhInPreedit();
        run.typed = "abc tieengf xyz ";
        run.after = {'s', ' '};
        r         = retone(run);
        check(r.preedit == "tiếng" && r.text == "abc s  xyz ", "preedit: the tone key again puts back the key over a toned word", r.preedit + " | " + r.text);

        run       = nhanhInPreedit();
        run.after = {'s' | WithCtrl, ' '};
        r         = retone(run);
        check(r.shortcuts == 1 && r.text == "abc nhánh  xyz ", "preedit: Ctrl with the tone key goes to the app", r.text + " | shortcuts " + std::to_string(r.shortcuts));

        run       = nhanhInPreedit();
        run.after = {'s', 'a', ' '};
        r         = retone(run);
        check(r.text == "abc sa  xyz ", "preedit: after the tone key again, typing goes on", r.text);

        run       = nhanhInPreedit();
        run.after = {'f', ' '};
        r         = retone(run);
        check(r.text == "abc nhành  xyz ", "preedit: another tone key changes the tone again", r.text);

        run       = nhanhInPreedit(2, 5);
        run.typed = "a cat b ";
        run.after = {' '};
        r         = retone(run);
        check(r.text == "a cát  b ", "preedit: an English word is retoned too", r.text);

        run                      = nhanhInPreedit();
        run.quirks.reportDelayMs = 100;
        run.settleMs             = 20;
        run.after                = {'a', ' '};
        r                        = retone(run);
        check(r.text == "abc sa  xyz ", "preedit: a key typed before the report keeps the preedit", r.text);

        run                      = nhanhInPreedit();
        run.quirks.reportDelayMs = 400;
        run.beforeTone           = [](FakeApp&, FakeLoop& loop) { loop.pump(400); };
        run.settleMs             = 600;
        r                        = retone(run);
        check(r.preedit == "s", "preedit: a report later than the wait keeps the key", r.preedit);

        run      = nhanhInPreedit();
        run.tone = 'a';
        r        = retone(run);
        check(r.preedit == "a", "preedit: a letter that is no tone replaces the word", r.preedit);

        r = retone(nhanhInPreedit(0, 9));
        check(r.preedit == "s", "preedit: two words", r.preedit);
        r = retone(nhanhInPreedit(6, 9));
        check(r.preedit == "s", "preedit: part of a word", r.preedit);
        r = retone(nhanhInPreedit(4, 10));
        check(r.preedit == "s", "preedit: a word with the space after it", r.preedit);

        run           = nhanhInPreedit();
        run.configure = [](FakeResources& res) { res.mutableOptions().retoneSelection = false; };
        r             = retone(run);
        check(r.preedit == "s", "preedit: the option off", r.preedit);

        // Sen types a word in the preedit where the field takes deletions only through its text and
        // shows a selection.
        run                       = nhanhInPreedit();
        run.mode                  = Mode::Sen;
        run.field                 = makeField("ibus", true);
        run.field.sendsNoKeys     = true;
        run.field.preeditFallback = true;
        r                         = retone(run);
        check(r.preedit != "nhánh", "preedit: Sen showing a word in the preedit", r.preedit);

        run                = nhanhInPreedit();
        run.field.password = true;
        r                  = retone(run);
        check(r.preedit != "nhánh", "preedit: a password field", r.preedit);
    }

    void testWhereNotOffered() {
        Run run   = nhanh();
        run.field = makeField("xim", false);
        auto r    = retone(run);
        check(r.hint.empty() && r.text == "abc s xyz", "a field that reports no text is left as typed", r.text);

        run                = nhanh();
        run.quirks.reports = false;
        r                  = retone(run);
        check(r.hint.empty(), "nothing changes until the field reports the key replaced the word", r.text);

        run           = nhanh();
        run.configure = [](FakeResources& r) { r.mutableOptions().retoneSelection = false; };
        r             = retone(run);
        check(r.hint.empty() && r.text == "abc s xyz", "the option off leaves the key as typed", r.text);

        run      = nhanh();
        run.mode = Mode::Preedit;
        r        = retone(run);
        check(r.hint.empty(), "Preedit mode is left as typed", r.text);

        run.mode           = Mode::Sen;
        run.field          = makeField();
        run.field.password = true;
        r                  = retone(run);
        check(r.hint.empty() && r.text == "abc s xyz", "a password field is left as typed", r.text);

        // Chromium marks every field of a private window this way.
        run.field           = makeField();
        run.field.sensitive = true;
        r                   = retone(run);
        check(r.text == "abc nhánh xyz" && !r.hint.empty(), "a private field still changes the tone", r.text);
    }

    // Chromium on X11 reports no text, but makes the selection the X11 primary selection (#360).
    Run announced() {
        Run run                       = nhanh();
        run.field                     = makeField("dbus", false);
        run.field.keyEventOrderFix    = true;
        run.field.program             = "chromium";
        run.quirks.announcesSelection = true;
        return run;
    }

    void testAnnouncedSelection() {
        Run  run = announced();
        auto r   = retone(run);
        check(r.text == "abc nhánh xyz" && !r.hint.empty(), "a field that only announces its selection", r.text);
        run.after = {ngosen::key::Escape};
        r         = retone(run);
        check(r.text == "abc s xyz", "announced selection: Esc puts back the key", r.text);
        run.after = {'a', 'c', 'h', 's'};
        r         = retone(run);
        check(r.text == "abc sách xyz", "announced selection: a letter after the key puts it back", r.text);
        run.after = {'f'};
        r         = retone(run);
        check(r.text == "abc nhành xyz", "announced selection: another tone key changes the tone again", r.text);

        run            = announced();
        run.beforeTone = [](FakeApp& app, FakeLoop& loop) {
            app.type(ngosen::key::Left);
            loop.pump(150);
        };
        r = retone(run);
        check(r.hint.empty(), "a key between the selection and the tone key", r.text);

        run            = announced();
        run.beforeTone = [](FakeApp& app, FakeLoop& loop) {
            app.moveCursor(9);
            g_mouse_clicked.store(true);
            loop.pump(150);
        };
        r = retone(run);
        check(r.hint.empty() && r.text == "abc nhanhs xyz", "a click after the selection", r.text);

        run                = announced();
        run.field.password = true;
        r                  = retone(run);
        check(r.hint.empty() && r.text == "abc s xyz", "an announced selection in a password field", r.text);

        run        = announced();
        run.anchor = 0;
        r          = retone(run);
        check(r.hint.empty() && r.text == "s xyz", "an announced selection of two words", r.text);

        run               = announced();
        run.field.program = "xterm";
        r                 = retone(run);
        check(r.hint.empty() && r.text == "abc s xyz", "a terminal's announced selection", r.text);
    }

    // WPS Office declares surrounding text through its fcitx4 module but never sends any, and a double
    // click selects the word with the space after it (#504).
    Run wps() {
        Run run                       = nhanh(4, 10);
        run.field                     = makeField("fcitx4", true);
        run.quirks.neverSendsText     = true;
        run.field.program             = "wps";
        run.field.formattedPreedit    = true;
        run.quirks.announcesSelection = true;
        return run;
    }

    void testAnnouncedSelectionWithSpace() {
        Run  run = wps();
        auto r   = retone(run);
        check(r.text == "abc nhánh xyz" && !r.hint.empty(), "WPS: the space typed over comes back", r.text);
        run.after = {ngosen::key::Escape};
        r         = retone(run);
        check(r.text == "abc sxyz", "WPS: Esc puts back what the key left", r.text);
        run.after = {'f'};
        r         = retone(run);
        check(r.text == "abc nhành xyz", "WPS: another tone key keeps the space", r.text);
        run.after = {'a', 'c', 'h', 's'};
        r         = retone(run);
        check(r.text == "abc sáchxyz", "WPS: a letter after the key types over as the app did", r.text);

        run        = wps();
        run.anchor = 0;
        r          = retone(run);
        check(r.hint.empty() && r.text == "sxyz", "WPS: two selected words are typed over", r.text);

        run               = wps();
        run.field.program = "wpp";
        r                 = retone(run);
        check(r.text == "abc nhánh xyz", "WPS Presentation", r.text);

        run        = wps();
        run.typed  = "abc trowif";
        run.anchor = 4;
        run.cursor = 8;
        run.tone   = 's';
        r          = retone(run);
        check(r.text == "abc trới", "WPS: the last word of a line, selected without a space", r.text);

        for (const int awayMs : {10, 300}) {
            run            = wps();
            run.beforeTone = [awayMs](FakeApp& app, FakeLoop& loop) {
                app.leaveFocus(awayMs);
                loop.pump(awayMs + 50);
            };
            r                    = retone(run);
            const bool  bounced  = awayMs < 100;
            const char* expected = bounced ? "abc nhánh xyz" : "abc sxyz";
            check(r.text == expected, bounced ? "WPS: focus bounces after the double click" : "WPS: focus leaves after the double click", r.text);
        }

        run        = announced();
        run.cursor = 10;
        r          = retone(run);
        check(r.text == "abc nhánh xyz", "Chromium: a space selected after the word comes back", r.text);
    }

    void testClickKeepsTone() {
        Run run         = nhanh();
        run.beforeAfter = [](FakeApp& app, FakeLoop& loop) {
            app.moveCursor(0);
            loop.pump(150);
        };
        run.after = {ngosen::key::Escape};
        auto r    = retone(run);
        check(r.text == "abc nhánh xyz", "Esc after a click elsewhere keeps the new tone", r.text);
    }

    // A click right after a word, then a tone key: no selection, so the word is read from the field.
    void testToneAtCursor() {
        auto r = retone(nhanh(9, 9));
        check(r.text == "abc nhánh xyz", "a tone key right after a word changes its tone", r.text);
        Run run   = nhanh(9, 9);
        run.after = {'f'};
        r         = retone(run);
        check(r.text == "abc nhành xyz", "another tone key at the cursor changes it again", r.text);
        run      = nhanh(9, 9);
        run.tone = 'a';
        r        = retone(run);
        check(r.text == "abc nhanha xyz", "a letter that is no tone starts a word", r.text);
        r = retone(nhanh(4, 4));
        check(r.text == "abc snhanh xyz", "a tone key before a word starts a word", r.text);
        run       = nhanh(9, 9);
        run.field = makeField("xim", false);
        r         = retone(run);
        check(r.text == "abc nhanhs xyz", "a field that reports no text is left as typed", r.text);
        run                = nhanh(9, 9);
        run.quirks.reports = false;
        r                  = retone(run);
        check(r.text == "abc nhanhs xyz", "a field that declares its text but never sends it is left as typed", r.text);
        run       = nhanh(9, 9);
        run.field = makeField("ibus");
        r         = retone(run);
        check(r.text == "abc nhánh xyz", "behind GNOME Shell's IBus bridge", r.text);
        run       = nhanh(9, 9);
        run.after = {ngosen::key::Escape};
        r         = retone(run);
        check(!r.hint.empty() && r.text == "abc nhanhs xyz", "Esc puts back the word and the key", r.text);
        run.after = {'s'};
        r         = retone(run);
        check(r.text == "abc nhanhs xyz", "the tone key again puts them back", r.text);
        run.after = {'a'};
        r         = retone(run);
        check(r.text == "abc nhanhsa xyz", "a letter after the key goes on the word as typed", r.text);
        r = retone(nhanh(6, 6));
        check(r.text == "abc nhánh xyz", "a tone key after a click inside a word changes its tone", r.text);
        run       = nhanh(6, 6);
        run.after = {ngosen::key::Escape};
        r         = retone(run);
        check(r.text == "abc nhsanh xyz", "Esc after a click inside a word puts back the key", r.text);
        run.after = {'s'};
        r         = retone(run);
        check(r.text == "abc nhsanh xyz", "the tone key again after a click inside a word puts back the key", r.text);
        run       = nhanh(5, 5);
        run.typed = "abc cho xyz";
        run.tone  = 'j';
        run.after = {'n'};
        r         = retone(run);
        check(r.text == "abc chọn xyz", "a letter after a retone inside a word keeps the tone", r.text);
        run       = nhanh(6, 6);
        run.field = makeField("ibus");
        r         = retone(run);
        check(r.text == "abc nhánh xyz", "inside a word behind GNOME Shell's IBus bridge", r.text);
        run      = nhanh(6, 6);
        run.tone = 'a';
        r        = retone(run);
        check(r.text == "abc nhaanh xyz", "a letter that is no tone is typed inside the word", r.text);
        run       = nhanh(6, 6);
        run.typed = "abc hello xyz";
        r         = retone(run);
        check(r.text == "abc hesllo xyz", "inside an English word the key is typed", r.text);
        r = retone(nhanh(4, 4));
        check(r.text == "abc snhanh xyz", "a tone key at the start of a word is typed", r.text);
        run           = nhanh(9, 9);
        run.configure = [](FakeResources& resources) { resources.mutableOptions().retoneSelection = false; };
        r             = retone(run);
        check(r.text == "abc nhanhs xyz", "the option off leaves the key as typed", r.text);
        // Firefox reports a selection as a bare cursor at its end, which looks like a click there.
        run                          = nhanh();
        run.quirks.hidesSelectionEnd = true;
        r                            = retone(run);
        check(r.text == "abc nhánh xyz", "a selection reported as a bare cursor is typed over, not deleted past", r.text);
        // The app starts the typed key as a new word only after a space, since it never reports the click.
        run                         = nhanh(9, 9);
        run.typed                   = "abc nhanh xyz ";
        run.quirks.hidesCursorMoves = true;
        r                           = retone(run);
        check(r.text == "abc nhánh xyz ", "a click the app does not report shows in where the key lands", r.text);
        run.anchor = run.cursor = 6;
        r                       = retone(run);
        check(r.text == "abc nhsanh xyz ", "an unreported click inside a word leaves the key as typed", r.text);
    }

    // Backspacing over the space after a word, then a tone key, as fcitx5-unikey allows (#358).
    std::string backspaceThenTone(const std::string& typed, int backspaces, uint32_t tone, std::vector<uint32_t> after = {}) {
        realMode = Mode::Sen;
        realtextLen.store(0);
        g_mouse_clicked.store(false);
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<FakeApp>(loop, makeField(), AppQuirks{});
        FakeApp*            app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        state.activate(Mode::Sen, false);
        for (const char c : typed) {
            app->type(static_cast<uint32_t>(c));
            loop.pump(5);
        }
        loop.pump(150);
        for (int i = 0; i < backspaces; ++i) {
            app->type(ngosen::key::BackSpace);
            loop.pump(60);
        }
        app->type(tone);
        loop.pump(150);
        for (const uint32_t sym : after) {
            app->type(sym);
            loop.pump(150);
        }
        loop.pump(300);
        g_mouse_clicked.store(false);
        return app->text();
    }

    void testToneAfterBackspace() {
        auto text = backspaceThenTone("muoons suwar oke ", 5, 's');
        check(text == "muốn sứa", "a tone key after backspacing into a word changes its tone", text);
        text = backspaceThenTone("khacs oke ", 5, 'j', {ngosen::key::Escape});
        check(text == "khácj", "Esc puts back the key", text);
        text = backspaceThenTone("khacs ", 1, 'j');
        check(text == "khạc", "the word just typed goes on as typed", text);
        text = backspaceThenTone("hello ", 1, 's');
        check(text == "hellos", "an English word takes the key as typed", text);
        text = backspaceThenTone("khacs ", 2, 'j');
        check(text == "khạ", "backspacing over the end of a word changes what is left", text);
    }

    // Types a word left open in Firefox's snap, clicks at cursor and types tone. Firefox stops declaring its
    // text after a deletion through it, so the click is reported only as the field declares it again.
    std::string toneAfterClickInFirefox(const std::string& typed, size_t cursor, uint32_t tone) {
        realMode = Mode::Sen;
        realtextLen.store(0);
        g_mouse_clicked.store(false);
        FakeLoop      loop;
        FakeResources resources;
        Field         field = makeField("fcitx4", true);
        field.program       = "firefox";
        AppQuirks quirks;
        quirks.dropsSurroundingOnDelete = true;
        auto                owned       = std::make_unique<FakeApp>(loop, field, quirks);
        FakeApp*            app         = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        state.activate(Mode::Sen, false);
        for (const char c : typed) {
            app->type(static_cast<uint32_t>(c));
            loop.pump(150);
        }
        loop.pump(300);
        app->moveCursor(cursor);
        // The click also resets, which NgoSenEngine::reset ignores while a word is open.
        if (state.isEmptyHistory())
            state.appReset();
        loop.pump(600);
        app->type(tone);
        // Long enough for the wait on a lagging copy.
        loop.pump(1500);
        return app->text();
    }

    // Types a word in Firefox's snap, clicks into another, empty field of the page and types a tone key there.
    // Firefox reports the cursor after our deletion on its old text and never the commit, so that commit still
    // counts as unreported when the other field's report comes.
    // How Firefox's snap reports a replacement, which varies from one to the next: the word whole, or only the
    // deletion until the next key or click. That shows the cursor back on the old text, the text without the
    // deleted part, or the commit with the cursor still before it.
    void setEditReport(AppQuirks& quirks, const std::string& report) {
        quirks.reportsDeletionOnly = report != "whole";
        quirks.cutsDeletedText     = report == "cut";
        quirks.showsCommitAhead    = report == "commit ahead";
    }

    void testClickIntoAnotherField() {
        for (const char* report : {"cursor back", "cut", "commit ahead"}) {
            realMode = Mode::Sen;
            realtextLen.store(0);
            g_mouse_clicked.store(false);
            FakeLoop      loop;
            FakeResources resources;
            Field         field = makeField("fcitx4", true);
            field.program       = "firefox";
            AppQuirks quirks;
            setEditReport(quirks, report);
            auto                owned = std::make_unique<FakeApp>(loop, field, quirks);
            FakeApp*            app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            state.activate(Mode::Sen, false);
            for (const char c : std::string("xin tieengf")) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(150);
            }
            loop.pump(300);
            app->focusNewFieldWith("", 5);
            if (state.isEmptyHistory())
                state.appReset();
            loop.pump(750);
            app->type('s');
            loop.pump(1500);
            const std::string shape = std::string(", edit reported ") + report;
            check(app->text() == "s", "a tone key in another field of the page types its letter there" + shape, app->text());
            check(app->sent().forwardedBackSpaces == 0, "a tone key in another field sends no backspace" + shape, std::to_string(app->sent().forwardedBackSpaces));
        }
    }

    // Picking a name from Lark's mention list in Brave replaces "@anh" with a mention, with no key. The next
    // letter starts a new word instead of toning "anh", which would delete the mention.
    void testPageReplacesWord() {
        realMode = Mode::Sen;
        realtextLen.store(0);
        g_mouse_clicked.store(false);
        FakeLoop      loop;
        FakeResources resources;
        Field         field = makeField("wayland", true);
        field.program       = "brave-origin";

        auto                owned = std::make_unique<FakeApp>(loop, field, AppQuirks{});
        FakeApp*            app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        state.activate(Mode::Sen, false);
        for (const char c : std::string("@anh")) {
            app->type(static_cast<uint32_t>(c));
            loop.pump(150);
        }
        loop.pump(1000);
        app->pageShowsCell("​\n@Anh Thư\n ");
        loop.pump(600);
        for (const char c : std::string("xuwr")) {
            app->type(static_cast<uint32_t>(c));
            loop.pump(150);
        }
        loop.pump(1000);
        check(app->text() == "​\n@Anh Thư\n xử", "a word the page replaced is not edited by the next key", app->text());
    }

    // Reports that lag show earlier steps of our own edits after the last one, with no key in between: the
    // same place, not a click.
    void testLateReportsKeepWord() {
        struct Late {
            const char* frontend;
            AppQuirks   quirks;
            const char* typed;
            // Between keys, the last one repeated.
            std::vector<int> gapsMs;
            const char*      text;
        };
        const std::vector<Late> cases = {
            {"wayland", {.reportDelayMs = 40, .staleReport = true}, "xin tieengs", {150}, "xin tiếng"},
            {"wayland", {.reportDelayMs = 40, .staleReport = true}, "xin ddaf", {150}, "xin đà"},
            {"fcitx4", {.reportDelayMs = 300, .commitLagMs = 50, .reportsTextAtChange = true}, "tieengs vieetj|s", {100}, "tiếng viết"},
            {"fcitx4",
             {.reportDelayMs = 150, .commitLagMs = 20, .reportsTextAtChange = true},
             "xin vieetj dd|d",
             {95, 12, 130, 88, 63, 142, 139, 20, 150, 11, 45, 95, 88},
             "xin việt dd"},
        };
        for (const Late& late : cases) {
            realMode = Mode::Sen;
            realtextLen.store(0);
            g_mouse_clicked.store(false);
            FakeLoop      loop;
            FakeResources resources;
            Field         field       = makeField(late.frontend, true);
            field.program             = "firefox";
            auto                owned = std::make_unique<FakeApp>(loop, field, late.quirks);
            FakeApp*            app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            state.activate(Mode::Sen, false);
            size_t key = 0;
            for (const char c : std::string(late.typed)) {
                // A pause long enough for every late report to come.
                if (c == '|') {
                    loop.pump(1500);
                    continue;
                }
                app->type(static_cast<uint32_t>(c));
                loop.pump(late.gapsMs[std::min(key++, late.gapsMs.size() - 1)]);
            }
            loop.pump(1500);
            check(app->text() == late.text, std::string("late reports of our own edits keep the word: ") + late.frontend + ", " + late.typed, app->text());
        }
    }

    // An email body behind GNOME Shell (Hylki, ngosen/ibus-ngosen#248) reports one key late, and its signature,
    // after the cursor, holds the letters of the word being typed.
    void testLateReportWithWordInTextAfter() {
        Field field          = makeField("ibus", true);
        field.program        = "hylki";
        field.relayedByShell = true;
        AppQuirks quirks;
        quirks.staleReport     = true;
        quirks.textAfterCursor = "\n--\nnam@example.com";
        std::vector<uint32_t> keys;
        for (const char c : std::string("email nafy"))
            keys.push_back(static_cast<uint32_t>(c));
        const std::string text = ngosen::test::typeInApp(field, quirks, keys, std::vector<int>(keys.size(), 120));
        check(text == "email này\n--\nnam@example.com", "a late copy of the word is not the word after the cursor", text);
    }

    // The same email body with the word only one letter long: the late copy shows none of it before the cursor.
    void testLateReportOfFirstLetterWithItInTextAfter() {
        Field field          = makeField("ibus", true);
        field.program        = "hylki";
        field.relayedByShell = true;
        AppQuirks quirks;
        quirks.staleReport     = true;
        quirks.textAfterCursor = "\n--\nWebsite: example.com/docs";
        std::vector<uint32_t> keys;
        for (const char c : std::string("em ddi"))
            keys.push_back(static_cast<uint32_t>(c));
        const std::string text = ngosen::test::typeInApp(field, quirks, keys, std::vector<int>(keys.size(), 120));
        check(text == "em đi\n--\nWebsite: example.com/docs", "a late copy without the first letter is not the word after the cursor", text);
    }

    void testClickKeepsText() {
        const std::string text = toneAfterClickInFirefox("xin tieengf nuwax", 9, 's');
        check(text == "xin tiếng nữa" || text == "xin tiềngs nữa", "a tone key after a click leaves the text before the cursor alone", text);
        // The text before the click ends with the open word's first letter, which a late copy would also show.
        const std::string shortWord = toneAfterClickInFirefox("a an", 1, 's');
        check(shortWord == "á an" || shortWord == "as an", "a click after a word equal to the open word's start leaves the text alone", shortWord);
    }

    // Retones "an" to "àn" before " àn" in Firefox's snap, clicks before the first "àn" and types s. The
    // click's report is caught mid-edit: old text with the cursor moved back, or the deletion without the commit.
    std::string toneAfterClickMidEdit(const std::string& frontend, const std::string& report) {
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        g_mouse_clicked.store(false);
        FakeLoop      loop;
        FakeResources resources;
        Field         field = makeField(frontend, true);
        field.program       = "firefox";
        AppQuirks quirks;
        quirks.textAfterCursor          = " àn";
        quirks.dropsSurroundingOnDelete = true;
        auto                owned       = std::make_unique<FakeApp>(loop, field, quirks);
        FakeApp*            app         = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        state.activate(ngosen::Mode::Sen, false);
        for (const char c : std::string("xin an")) {
            app->type(static_cast<uint32_t>(c));
            loop.pump(150);
        }
        app->type('f');
        loop.pump(700);
        app->replayClick(4, report, 4);
        loop.pump(1);
        app->type('s');
        loop.pump(1500);
        return app->text();
    }

    // The same retone in a field with an address, whose report of the click comes after the tone key.
    std::string toneAfterUnreportedClick(const std::string& frontend) {
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        g_mouse_clicked.store(false);
        FakeLoop      loop;
        FakeResources resources;
        Field         field = makeField(frontend, true);
        field.program       = "firefox";
        field.url           = true;
        AppQuirks quirks;
        quirks.textAfterCursor     = " àn";
        quirks.reportsTextAtChange = true;
        quirks.commitLagMs         = 120;
        auto                owned  = std::make_unique<FakeApp>(loop, field, quirks);
        FakeApp*            app    = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        state.activate(ngosen::Mode::Sen, false);
        for (const char c : std::string("xin an")) {
            app->type(static_cast<uint32_t>(c));
            loop.pump(150);
        }
        app->type('f');
        for (int waited = 0; waited < 610 && app->text() != "xin  àn"; ++waited)
            loop.pump(1);
        app->setReportDelay(850);
        for (int waited = 0; waited < 620 && app->text() != "xin àn àn"; ++waited)
            loop.pump(1);
        loop.pump(125);
        app->moveCursor(4);
        loop.pump(1);
        app->type('s');
        loop.pump(1500);
        return app->text();
    }

    // A field whose reports stop after focus: a click whose report repeats the one at focus is still a click.
    std::string toneAfterClickReportedAsAtFocus(const std::string& frontend) {
        realMode = Mode::Sen;
        realtextLen.store(0);
        g_mouse_clicked.store(false);
        FakeLoop      loop;
        FakeResources resources;
        Field         field = makeField(frontend, true);
        field.program       = "someapp";
        AppQuirks quirks;
        quirks.textAfterCursor     = "xin àn";
        quirks.reportsTextAtChange = true;
        auto                owned  = std::make_unique<FakeApp>(loop, field, quirks);
        FakeApp*            app    = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        app->moveCursor(3);
        loop.pump(1);
        state.activate(Mode::Sen, true);
        app->moveCursor(3);
        loop.pump(1);
        app->setReportDelay(50000);
        for (const char c : std::string(" anf")) {
            app->type(static_cast<uint32_t>(c));
            loop.pump(700);
        }
        app->replayClick(4, "xin àn", 3);
        loop.pump(1);
        app->type('s');
        loop.pump(1500);
        return app->text();
    }

    // A field that reports at focus and then not until later, with backspaces landing 80 ms late.
    std::string typeWhileReportsStop() {
        realMode = Mode::Sen;
        realtextLen.store(0);
        FakeLoop      loop;
        FakeResources resources;
        Field         field = makeField("wayland_v2", true);
        field.program       = "someapp";
        AppQuirks quirks;
        quirks.textAfterCursor     = " field";
        quirks.reportsTextAtChange = true;
        quirks.backspaceLagMs      = 80;
        auto                owned  = std::make_unique<FakeApp>(loop, field, quirks);
        FakeApp*            app    = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        app->moveCursor(0);
        loop.pump(1);
        state.activate(Mode::Sen, true);
        app->moveCursor(0);
        loop.pump(1);
        app->setReportDelay(50000);
        for (const char c : std::string("viets viets viet")) {
            app->type(static_cast<uint32_t>(c));
            loop.pump(700);
        }
        app->setReportDelay(0);
        app->type('s');
        loop.pump(1100);
        app->type(' ');
        loop.pump(700);
        return app->text();
    }

    void testClickMidEditKeepsText() {
        const std::string stopped = typeWhileReportsStop();
        check(stopped == "viết viết viết  field", "a field that stops reporting is not edited as one whose report never changes", stopped);
        for (const std::string frontend : {"fcitx4", "wayland_v2"}) {
            const std::string old = toneAfterClickMidEdit(frontend, "xin an àn");
            check(old == "xin sàn àn", "a click reported on the old text leaves the clicked word alone, " + frontend, old);
            const std::string cut = toneAfterClickMidEdit(frontend, "xin  àn");
            check(cut == "xin sàn àn", "a click reported without the commit leaves the clicked word alone, " + frontend, cut);
            const std::string late = toneAfterUnreportedClick(frontend);
            check(late == "xin sàn àn", "a click not reported yet in a field with an address leaves the clicked word alone, " + frontend, late);
            const std::string atFocus = toneAfterClickReportedAsAtFocus(frontend);
            check(atFocus == "xin sàn àn", "a click reported as the field was at focus leaves the clicked word alone, " + frontend, atFocus);
        }
    }

    // Types two lines in Firefox's snap, clicks at the end of the first and types a tone key. Firefox reports
    // only the line the cursor is on, so after the click its copy holds nothing of the word typed last.
    std::string toneAfterClickOnAnotherLine(const std::string& frontend, const std::string& secondLine, const std::string& report) {
        realMode = Mode::Sen;
        realtextLen.store(0);
        g_mouse_clicked.store(false);
        FakeLoop      loop;
        FakeResources resources;
        Field         field = makeField(frontend, true);
        field.program       = "firefox";
        AppQuirks quirks;
        setEditReport(quirks, report);
        quirks.reportsCursorLine  = true;
        quirks.showsEnter         = true;
        auto                owned = std::make_unique<FakeApp>(loop, field, quirks);
        FakeApp*            app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        state.activate(Mode::Sen, false);
        for (const char c : "xin tieengf\r" + secondLine) {
            app->type(c == '\r' ? ngosen::key::Return : static_cast<uint32_t>(c));
            loop.pump(150);
        }
        loop.pump(1500);
        app->moveCursor(9);
        if (state.isEmptyHistory())
            state.appReset();
        // Firefox tells of a click right before the next key.
        loop.pump(1);
        app->type('s');
        loop.pump(1500);
        return app->text();
    }

    // The cursor passing our commit after a report that showed it ahead is the end of our edit, not a click.
    void testCursorPassingCommitKeepsWord() {
        realMode = Mode::Sen;
        realtextLen.store(0);
        g_mouse_clicked.store(false);
        FakeLoop      loop;
        FakeResources resources;
        Field         field = makeField("fcitx4", true);
        field.program       = "firefox";
        AppQuirks quirks;
        setEditReport(quirks, "commit ahead");
        auto                owned = std::make_unique<FakeApp>(loop, field, quirks);
        FakeApp*            app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        state.activate(Mode::Sen, false);
        for (const char c : std::string("thif chaamj")) {
            app->type(static_cast<uint32_t>(c));
            loop.pump(125);
        }
        loop.pump(1500);
        check(app->text() == "thì chậm", "the cursor passing our commit keeps the word", app->text());
    }

    // fcitx5 reports our own commit too, after the key is handled or rewritten by a commit filter; neither is
    // a second commit.
    void testOwnCommitReportKeepsWord() {
        for (const bool held : {true, false}) {
            realMode = Mode::Sen;
            realtextLen.store(0);
            g_mouse_clicked.store(false);
            FakeLoop      loop;
            FakeResources resources;
            Field         field    = makeField(held ? "dbus" : "fcitx4", true);
            field.program          = "firefox";
            field.keyEventOrderFix = held;
            AppQuirks quirks;
            setEditReport(quirks, "commit ahead");
            auto                owned = std::make_unique<FakeApp>(loop, field, quirks);
            FakeApp*            app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            state.activate(Mode::Sen, false);
            if (!held)
                app->rewriteNextCommitEvent();
            for (const char c : std::string("tieengs vieetj")) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(140);
            }
            loop.pump(1500);
            check(app->text() == "tiếng việt", held ? "a commit reported after the key keeps the word" : "a commit reported rewritten keeps the later words", app->text());
        }
    }

    void testClickOnAnotherLine() {
        // fcitx4 is Firefox's own module; ibus is Firefox relayed by GNOME Shell.
        for (const char* frontend : {"fcitx4", "ibus"}) {
            for (const auto& [typed, shown] : std::vector<std::pair<std::string, std::string>>{{"nuwax", "nữa"}, {"ban", "ban"}}) {
                for (const char* report : {"whole", "cursor back", "cut", "commit ahead"}) {
                    const std::string text = toneAfterClickOnAnotherLine(frontend, typed, report);
                    check(text == "xin tiếng\n" + shown || text == "xin tiềngs\n" + shown,
                          std::string("a tone key after a click on another line leaves both words alone: ") + frontend + ", " + typed + ", edit reported " + report, text);
                }
            }
        }
    }

    // Cứu dấu works on one word; a tone or mark key over more than that types over it as in any field.
    void testSeveralWordsTypedOver() {
        struct Case {
            const char* typed;
            size_t      anchor, cursor;
            uint32_t    key;
            const char* inputMethod;
            const char* expected;
        };
        for (const Case& c : {Case{"toi go phim", 0, 11, 'w', "Telex", "w"}, Case{"toi go phim", 11, 0, 's', "Telex", "s"}, Case{"xin chao toi go", 4, 15, 'w', "Telex", "xin w"},
                              Case{"toi go phim", 0, 11, '7', "VNI", "7"}, Case{"toi go phim", 0, 11, '8', "VNI", "8"}, Case{"abc nhanh xyz", 4, 9, 'w', "Telex", "abc w xyz"}}) {
            Run run;
            run.typed      = c.typed;
            run.anchor     = c.anchor;
            run.cursor     = c.cursor;
            run.tone       = c.key;
            run.configure  = [&c](FakeResources& r) { r.mutableOptions().inputMethod = c.inputMethod; };
            const Result r = retone(run);
            check(r.text == c.expected && r.hint.empty(), std::string("a key typed over \"") + c.typed + "\" replaces the selection", r.text);
        }
    }

} // namespace

int main() {
    testRetone();
    testNoRetoneInGnomeSearch();
    testWords();
    testWhereNotOffered();
    testPreeditRetone();
    testAnnouncedSelection();
    testAnnouncedSelectionWithSpace();
    testClickKeepsTone();
    testToneAtCursor();
    testToneAfterBackspace();
    testClickKeepsText();
    testClickMidEditKeepsText();
    testClickIntoAnotherField();
    testClickOnAnotherLine();
    testPageReplacesWord();
    testCursorPassingCommitKeepsWord();
    testOwnCommitReportKeepsWord();
    testLateReportsKeepWord();
    testLateReportWithWordInTextAfter();
    testLateReportOfFirstLetterWithItInTextAfter();
    testSeveralWordsTypedOver();
    check(ngosen::test::timersDestroyedInCallback == 0, "no timer is destroyed from its own callback", std::to_string(ngosen::test::timersDestroyedInCallback));
    if (failures == 0)
        std::cout << "all retone checks passed\n";
    return failures == 0 ? 0 : 1;
}
