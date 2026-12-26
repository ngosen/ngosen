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

    // ~ sends the next key 2 ms after the one before it.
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
        got = typed(gnomeChrome, gnome(), Mode::Off, "mq ~a~b", text);
        check(got == text + " ab", "GNOME, Vietnamese off: keys typed at once follow the expansion", got);

        got = typed(gnomeChrome, gnome(), Mode::Off, "mq ~d~d~i~ ", text);
        check(got == text + " ddi ", "GNOME, Vietnamese off: keys typed at once stay as typed", got);
        got = typed(gnomeChrome, gnome(), Mode::Preedit, "mq ~d~d~i~ ", text);
        check(got == text + " đi ", "GNOME, Preedit: keys typed at once make a word", got);
        AppQuirks busy = gnome();
        busy.turnMs    = 35;
        got            = typed(gnomeChrome, busy, Mode::Sen, "mq ", text);
        check(got == text + " ", "GNOME while busy: no part replaces the one before it", got);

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
        got                       = typed(makeField("wayland", "code"), terminal, Mode::Sen, "laf mq ~a~b ", text);
        check(got.size() > text.size() && got.find(text + " ab ") != std::string::npos, "xterm.js: the whole expansion arrives", got);

        got = typed(makeField("dbus", "gedit"), {}, Mode::Sen, "mq ", text);
        check(got == text + " ", "D-Bus: the whole expansion arrives", got);
    }

    struct Converting {
        FakeLoop                             loop;
        FakeResources                        resources;
        FakeHost*                            host = nullptr;
        std::unique_ptr<ngosen::TypingState> state;

        Converting(const Field& field, const std::string& selected) {
            realMode                               = Mode::Sen;
            resources.mutableOptions().convertCase = 1;
            auto owned                             = std::make_unique<FakeHost>(loop, field);
            host                                   = owned.get();
            state                                  = std::make_unique<ngosen::TypingState>(&resources, std::move(owned));
            host->setSurrounding(selected, 0, static_cast<unsigned int>(ngosen::utf8::length(selected)));
            state->convertSelection();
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
            run.host->setHasFocus(false);
            run.state->deactivate(true);
            run.host->setHasFocus(true);
            run.state->activate(Mode::Sen, true);
            run.host->setSurrounding("ô khác", 6);
            run.state->surroundingUpdated();
            run.loop.pump(500);
            check(run.sent().size() <= WaylandTextBytes, "Convert: the rest does not go to another field of the same context", run.sent());
        }
        {
            Converting run(gnomeChrome, text);
            const auto again = run.state->convertSelection();
            run.loop.pump(1000);
            check(again == ngosen::ConvertResult::Busy && run.sent().size() >= text.size(), "Convert: a second one waits for the first", run.sent());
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
