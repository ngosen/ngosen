/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
// A Wayland message holds 4096 bytes and libwayland closes the connection of a client sent a longer one,
// so a long text goes out in parts, in order and ahead of the keys typed after it.
#include "fake-app.h"
#include "fake-engine.h"
#include "fake-host.h"

#include "ngosen-globals.h"
#include "ngosen-keysym.h"
#include "ngosen-state.h"

#include <algorithm>
#include <iostream>
#include <memory>
#include <string>
#include <utility>

using ngosen::Field;
using ngosen::Mode;
using ngosen::test::AppQuirks;
using ngosen::test::FakeApp;
using ngosen::test::FakeHost;
using ngosen::test::FakeKey;
using ngosen::test::FakeLoop;
using ngosen::test::FakeResources;

namespace {

    constexpr size_t WaylandTextBytes = 4080;

    int              failures = 0;

    void             check(bool ok, const std::string& what, const std::string& got = {}) {
        if (ok)
            return;
        const std::string shown = got.size() > 160 ? got.substr(0, 60) + " ... " + got.substr(got.size() - 80) : got;
        std::cerr << "FAIL: " << what << ": " << got.size() << " bytes [" << shown << "]\n";
        ++failures;
    }

    std::string longText(size_t bytes) {
        std::string text;
        for (int line = 1; text.size() < bytes; ++line)
            text += "Dạ dòng " + std::to_string(line) + " shop xin gửi mình bảng giá ạ\n";
        return text + "hết";
    }

    Field makeField(const std::string& frontend, const std::string& program, bool relayedByShell = false) {
        Field field;
        field.frontend        = frontend;
        field.program         = program;
        field.surroundingText = true;
        field.preedit         = true;
        field.relayedByShell  = relayedByShell;
        field.appNameCurrent  = true;
        return field;
    }

    const Field gnomeChrome = makeField("ibus", "google-chrome", true);

    AppQuirks   gnome() {
        AppQuirks quirks;
        quirks.keepsLastEditPerTurn = true;
        quirks.turnMs               = 3;
        quirks.longestCommit        = WaylandTextBytes;
        quirks.showsEnter           = true;
        return quirks;
    }

    // ~ sends the next key 2 ms after the one before it, and ` waits 10 ms more.
    std::string typed(const Field& field, const AppQuirks& quirks, Mode mode, const std::string& keys, const std::string& expansion) {
        realMode = mode;
        realtextLen.store(0);
        FakeLoop      loop;
        FakeResources resources;
        resources.mutableOptions().enableMacro          = true;
        resources.mutableOptions().enableMacroInOffMode = true;
        resources.setMacros({{"mq", expansion}});
        auto                owned = std::make_unique<FakeApp>(loop, field, quirks);
        FakeApp*            app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        for (size_t i = 0; i < keys.size(); ++i) {
            if (keys[i] == '~')
                continue;
            if (keys[i] == '`') {
                loop.pump(10);
                continue;
            }
            app->type(keys[i] == '\n' ? ngosen::key::Return : static_cast<uint32_t>(keys[i]));
            loop.pump(i + 1 < keys.size() && keys[i + 1] == '~' ? 2 : 50);
        }
        loop.pump(500);
        return app->text();
    }

    void testMacros() {
        const std::string text = longText(9000);

        std::string       got = typed(gnomeChrome, gnome(), Mode::Sen, "mq ", text);
        check(got == text + " ", "GNOME: the whole expansion arrives", got);
        got = typed(gnomeChrome, gnome(), Mode::Sen, "mq ~d~d~i~ ", text);
        check(got == text + " đi ", "GNOME: keys typed at once follow the expansion", got);
        got = typed(gnomeChrome, gnome(), Mode::Sen, "mq\n", text);
        check(got == text + "\n", "GNOME: Enter waits for the whole expansion", got);
        got = typed(gnomeChrome, gnome(), Mode::Preedit, "mq\n", text);
        check(got == text + "\n", "GNOME, Preedit: Enter waits for the whole expansion", got);
        got = typed(gnomeChrome, gnome(), Mode::Preedit, "mq\n~a ", text);
        check(got == text + "\na ", "GNOME, Preedit: Enter that ends the macro goes out before the next key", got);
        got = typed(gnomeChrome, gnome(), Mode::Off, "mq ~a~b", text);
        check(got == text + " ab", "GNOME, Vietnamese off: keys typed at once follow the expansion", got);

        got = typed(gnomeChrome, gnome(), Mode::Off, "mq ~d~d~i~ ", text);
        check(got == text + " ddi ", "GNOME, Vietnamese off: keys typed at once stay as typed", got);
        got = typed(gnomeChrome, gnome(), Mode::Preedit, "mq ~d~d~i~ ", text);
        check(got == text + " ddi ", "GNOME, Preedit: keys typed at once stay as typed", got);
        got = typed(gnomeChrome, gnome(), Mode::Preedit, "mq ~a~\n~b", text);
        check(got == text + " a\nb", "GNOME, Preedit: Enter typed at once goes out between the letters", got);
        for (int wait = 1; wait <= 8; ++wait) {
            got = typed(gnomeChrome, gnome(), Mode::Sen, "mq\n~" + std::string(static_cast<size_t>(wait), '`') + "a", text);
            check(got == text + "\na", "GNOME: Enter that ends the macro goes out before a key " + std::to_string(wait) + "0 ms later", got);
        }
        AppQuirks busy = gnome();
        busy.turnMs    = 35;
        got            = typed(gnomeChrome, busy, Mode::Sen, "mq ", text);
        check(got == text + " ", "GNOME while busy: no part replaces the one before it", got);
        got = typed(gnomeChrome, busy, Mode::Off, "mq ~a~b~c~d", text);
        check(got == text + " abcd", "GNOME while busy, Vietnamese off: no letter replaces the one before it", got);
        const std::string lines = std::string(3999, 'x') + "\n" + std::string(3000, 'y');
        got                     = typed(gnomeChrome, busy, Mode::Sen, "mq ", lines);
        check(got == lines + " ", "GNOME while busy: a line break at the end of a part keeps it", got);

        AppQuirks kwin;
        kwin.longestCommit = WaylandTextBytes;
        got                = typed(makeField("wayland", "google-chrome"), kwin, Mode::Sen, "mq ", text);
        check(got == text + " ", "KWin: the whole expansion arrives", got);

        AppQuirks bounces      = gnome();
        bounces.bounceOnEditMs = 5;
        got                    = typed(gnomeChrome, bounces, Mode::Sen, "mq ", text);
        check(got == text + " ", "GNOME: an app that bounces focus on each edit gets the whole expansion", got);

        AppQuirks terminal        = kwin;
        terminal.keepsOnlyCommits = true;
        std::string oneLine       = text;
        std::replace(oneLine.begin(), oneLine.end(), '\n', ' ');
        got = typed(makeField("wayland", "code"), terminal, Mode::Sen, "laf mq ~a~b ", oneLine);
        check(got.size() > oneLine.size() && got.find(oneLine + " ab ") != std::string::npos, "xterm.js: the whole expansion arrives", got);
        got = typed(makeField("wayland", "code"), terminal, Mode::Sen, "laf mq ~a~b ", text);
        check(got == "là mq ab ", "xterm.js: a long text of several lines stays as typed", got);

        got = typed(makeField("dbus", "gedit"), {}, Mode::Sen, "mq ", text);
        check(got == text + " ", "D-Bus: the whole expansion arrives", got);
    }

    struct Converting {
        FakeLoop                             loop;
        FakeResources                        resources;
        FakeHost*                            host = nullptr;
        std::unique_ptr<ngosen::TypingState> state;

        Converting(const Field& field, const std::string& selected, Mode mode = Mode::Sen) {
            realMode                               = mode;
            resources.mutableOptions().convertCase = 1;
            auto owned                             = std::make_unique<FakeHost>(loop, field);
            host                                   = owned.get();
            state                                  = std::make_unique<ngosen::TypingState>(&resources, std::move(owned));
            host->setSurrounding(selected, 0, static_cast<unsigned int>(ngosen::utf8::length(selected)));
            host->setPrimary(selected);
            state->convertSelection();
        }

        void press(char c) {
            FakeKey down(static_cast<uint32_t>(c));
            state->keyEvent(down);
            FakeKey up(static_cast<uint32_t>(c), true);
            state->keyEvent(up);
        }

        // Leaves focus and comes back in the same context, where the field then shows this text.
        void refocus(Mode mode, const std::string& shows) {
            leave();
            host->setHasFocus(true);
            state->activate(mode, true);
            host->setSurrounding(shows, static_cast<unsigned int>(ngosen::utf8::length(shows)));
            state->surroundingUpdated();
        }

        void leave() {
            host->setHasFocus(false);
            state->deactivate(true);
        }

        void comeBack(const std::string& shows) {
            host->setHasFocus(true);
            state->activate(Mode::Sen, true);
            host->setSurrounding(shows, static_cast<unsigned int>(ngosen::utf8::length(shows)));
            state->surroundingUpdated();
        }

        // The field reports what it was sent so far.
        void showsSent() {
            const std::string shows = sent();
            host->setSurrounding(shows, static_cast<unsigned int>(ngosen::utf8::length(shows)));
            state->surroundingUpdated();
        }

        std::string sent() const {
            std::string out;
            for (const auto& part : host->commits())
                out += part;
            return out;
        }
    };

    void testConvert() {
        const std::string text = longText(9000);
        {
            Converting run(gnomeChrome, text);
            run.loop.pump(1000);
            const auto& parts = run.host->commits();
            const bool  fit   = std::all_of(parts.begin(), parts.end(), [](const std::string& p) { return p.size() <= WaylandTextBytes && ngosen::utf8::validate(p); });
            check(fit && run.sent().size() >= text.size(), "Convert: a long selection goes out in parts", run.sent());
        }
        {
            Converting run(gnomeChrome, text);
            run.host->setHasFocus(false);
            run.state->deactivate(true);
            run.loop.pump(300);
            check(run.sent().size() <= WaylandTextBytes, "Convert: the rest does not follow the focus to another field", run.sent());
        }
        {
            Converting run(gnomeChrome, text);
            run.press('z');
            run.refocus(Mode::Sen, "ô khác");
            run.loop.pump(500);
            check(run.sent().size() <= WaylandTextBytes, "Convert: the rest does not go to another field of the same context", run.sent());
            run.press('d');
            run.press('d');
            run.loop.pump(500);
            check(run.sent().find('z') == std::string::npos, "Convert: nor do the keys held behind it", run.sent());
        }
        {
            const std::string lines = "\n" + std::string(3997, 'x') + "\ny" + std::string(3000, '\n') + "z";
            Converting        run(gnomeChrome, lines);
            run.refocus(Mode::Sen, "ALREADY");
            run.loop.pump(500);
            check(run.host->commits().size() == 1, "Convert: one matching letter does not make it the same field", run.sent());
        }
        {
            Converting run(gnomeChrome, text, Mode::Preedit);
            for (size_t part = 0; part < 4; ++part) {
                run.refocus(Mode::Preedit, run.host->commits().back());
                run.loop.pump(60);
            }
            check(run.sent().size() >= text.size(), "Convert, Preedit: a field that takes focus back gets the rest", run.sent());
        }
        {
            Converting run(gnomeChrome, text);
            const auto again = run.state->convertSelection();
            run.loop.pump(1000);
            check(again == ngosen::ConvertResult::Busy && run.sent().size() >= text.size(), "Convert: a second one waits for the first", run.sent());
        }
        // convertCase 1 changes the text, so ask the core what a finished conversion sends.
        const std::string whole = [&] {
            Converting run(makeField("dbus", "gedit"), text);
            return run.sent();
        }();
        for (const Field& field : {gnomeChrome, makeField("wayland", "google-chrome")}) {
            Converting run(field, text);
            run.showsSent();
            run.press('z');
            run.leave();
            run.loop.pump(1500);
            check(run.sent().size() < whole.size(), field.frontend + ", Convert: leaving the field stops it", run.sent());
            run.comeBack(run.sent());
            const auto again = run.state->convertSelection();
            run.loop.pump(1000);
            check(again == ngosen::ConvertResult::Converted && run.sent() == whole, field.frontend + ", Convert: the key pressed again sends the rest", run.sent());
            check(run.state->convertSelection() == ngosen::ConvertResult::NoSelection, field.frontend + ", Convert: the rest goes out once");
        }
        {
            Converting run(gnomeChrome, text);
            run.showsSent();
            run.refocus(Mode::Sen, "ô khác");
            run.loop.pump(500);
            run.comeBack(run.sent());
            run.state->convertSelection();
            run.loop.pump(1000);
            check(run.sent() == whole, "Convert: a quick switch to another field loses nothing", run.sent());
        }
        {
            Converting        run(gnomeChrome, text);
            const std::string part = run.sent();
            run.leave();
            run.loop.pump(1500);
            run.comeBack("");
            check(run.state->convertSelection() == ngosen::ConvertResult::ConfirmRest, "Convert: a field without the sent part is asked about first");
            run.state->convertSelection();
            run.loop.pump(1000);
            check(run.sent() == part + whole, "Convert: a part the field never showed is sent again", run.sent());
        }
        {
            // The last part lands before focus leaves, and its report comes too late.
            Converting run(gnomeChrome, text);
            run.leave();
            run.loop.pump(1500);
            run.comeBack(run.sent());
            run.state->convertSelection();
            run.loop.pump(1000);
            check(run.sent() == whole, "Convert: a part reported late is not sent again", run.sent());
        }
        {
            // Two tabs of a browser are one app.
            Converting        run(gnomeChrome, text);
            const std::string part = run.sent();
            run.leave();
            run.loop.pump(1500);
            run.comeBack("tab khác");
            run.state->convertSelection();
            run.leave();
            run.loop.pump(1500);
            run.comeBack("tab thứ ba");
            check(run.state->convertSelection() == ngosen::ConvertResult::ConfirmRest && run.sent() == part, "Convert: each field is asked about anew", run.sent());
        }
        {
            Field early          = gnomeChrome;
            early.appNameCurrent = false;
            Converting run(early, text);
            run.leave();
            run.loop.pump(1500);
            run.host->setField(gnomeChrome);
            run.comeBack(run.sent());
            run.state->convertSelection();
            run.loop.pump(1000);
            check(run.sent() == whole, "Convert: an app named only later gets the rest after the part it was sent", run.sent());
        }
        {
            const std::string spaced = std::string(3950, 'x') + "\u00a0" + std::string(10, 'y') + " " + std::string(3000, 'z');
            Converting        run(gnomeChrome, spaced);
            const std::string part = run.sent();
            run.leave();
            run.loop.pump(1500);
            run.comeBack(part);
            run.state->convertSelection();
            run.loop.pump(1000);
            check(run.sent().size() == spaced.size(), "Convert: a non-breaking space does not hide the part", run.sent());
        }
        {
            // GNOME Shell without its extension names no app.
            Converting run(makeField("ibus", "gnome-shell", true), text);
            run.leave();
            run.loop.pump(1500);
            run.comeBack("ô khác");
            check(run.state->convertSelection() == ngosen::ConvertResult::NoSelection, "Convert: an app without a name gets the rest only after the part it was sent");
            run.comeBack(run.sent());
            run.state->convertSelection();
            run.loop.pump(1000);
            check(run.sent() == whole, "Convert: and then it does", run.sent());
        }
        {
            // The framework names the next app before the first one lost its focus.
            Converting run(gnomeChrome, text);
            run.leave();
            run.host->setField(makeField("ibus", "slack", true));
            run.loop.pump(1500);
            run.comeBack("");
            check(run.state->convertSelection() == ngosen::ConvertResult::NoSelection, "Convert: the rest is not kept under the next app's name");
        }
        {
            Converting run(gnomeChrome, text);
            run.leave();
            run.loop.pump(1500);
            run.comeBack("");
            auto                owned = std::make_unique<FakeHost>(run.loop, makeField("ibus", "slack", true));
            FakeHost*           other = owned.get();
            ngosen::TypingState chat(&run.resources, std::move(owned));
            const auto          there = chat.convertSelection();
            check(there == ngosen::ConvertResult::NoSelection && other->commits().empty(), "Convert: the rest does not go to another app");
        }
        {
            Converting        run(gnomeChrome, text);
            const std::string part = run.sent();
            run.leave();
            run.loop.pump(1500);
            run.comeBack("");
            const std::string second = "b" + text;
            run.host->setSurrounding(second, 0, static_cast<unsigned int>(ngosen::utf8::length(second)));
            run.host->setPrimary(second);
            run.state->convertSelection();
            const std::string sent = run.sent();
            run.leave();
            run.loop.pump(1500);
            run.comeBack("");
            check(run.state->convertSelection() == ngosen::ConvertResult::ConfirmRest, "Convert: a field without the sent part is asked about first");
            run.state->convertSelection();
            run.loop.pump(1000);
            const std::string afterFirst = run.sent();
            run.state->convertSelection();
            run.state->convertSelection();
            run.loop.pump(1000);
            check(afterFirst == sent + "B" + whole && run.sent() == afterFirst + whole, "Convert: a second interruption keeps the first rest", run.sent());
        }
        {
            // The app reports the deletion first, and the text before the selection ends as the part does.
            Converting run(gnomeChrome, text);
            run.loop.pump(1000);
            const std::string part   = run.host->commits().front();
            const std::string before = part.substr(part.rfind('\n'));
            const auto        length = [](const std::string& s) { return static_cast<unsigned int>(ngosen::utf8::length(s)); };
            run.host->setSurrounding(before + text, length(before), length(before + text));
            const std::string first = run.sent();
            run.state->convertSelection();
            run.host->setSurrounding(before, static_cast<unsigned int>(ngosen::utf8::length(before)));
            run.state->surroundingUpdated();
            run.leave();
            run.loop.pump(1500);
            run.comeBack(before);
            run.state->convertSelection();
            run.state->convertSelection();
            run.loop.pump(1000);
            check(run.sent() == first + part + whole, "Convert: a report of the deletion alone does not show the part", run.sent());
        }
        {
            Converting run(gnomeChrome, std::string(3000, 'x') + " " + std::string(3000, 'y') + "\n");
            run.showsSent();
            run.loop.pump(60);
            run.showsSent();
            run.leave();
            run.loop.pump(1500);
            run.comeBack(run.sent());
            const auto again = run.state->convertSelection();
            check(run.host->commits().size() == 2 && again == ngosen::ConvertResult::NoSelection, "Convert: a part that ends in a line break is seen", run.sent());
        }
        {
            Converting run(makeField("dbus", "gedit"), text);
            check(run.host->commits().size() == 1, "D-Bus: a long selection stays one commit", run.sent());
        }
    }

} // namespace

int main() {
    testMacros();
    testConvert();
    if (failures == 0)
        std::cout << "core_long_commit: all passed\n";
    return failures == 0 ? 0 : 1;
}
