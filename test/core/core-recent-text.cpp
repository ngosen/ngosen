/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
// Words erased back to in a field that reports no text, where only our memory tells what they were.
#include "fake-app.h"
#include "fake-engine.h"
#include "fake-host.h"

#include "ngosen-app-quirks.h"
#include "ngosen-globals.h"
#include "ngosen-keysym.h"
#include "ngosen-state.h"
#include "ngosen-strings.h"

#include <iostream>
#include <memory>
#include <random>
#include <string>
#include <utility>
#include <vector>

using ngosen::Field;

namespace ngosen::test {
    struct StateProbe {
        static std::string recentOpenWord(const TypingState& state) {
            return state.recentOpenWord_;
        }
        static std::string recentText(const TypingState& state) {
            return state.recentText_.empty() ? std::string() : state.recentText_ + state.oldPreBuffer_;
        }
    };
} // namespace ngosen::test

using ngosen::test::AppQuirks;
using ngosen::test::FakeApp;
using ngosen::test::FakeLoop;
using ngosen::test::FakeResources;
using ngosen::test::StateProbe;

namespace {

    int  failures = 0;

    void check(bool ok, const std::string& what, const std::string& actual) {
        if (!ok) {
            std::cerr << "FAIL: " << what << "\n  got: " << actual << '\n';
            ++failures;
        }
    }

    Field makeField(const std::string& frontend, bool surroundingText, const std::string& program = {}) {
        Field field;
        field.frontend        = frontend;
        field.program         = program;
        field.surroundingText = surroundingText;
        field.preedit         = true;
        return field;
    }

    // Whether the next typeInSilentField() may change the tone of a selected word.
    bool retoneSelection = true;
    // What the next typeInSilentField() has in the foreground of the terminal, and how often it was asked.
    bool lineEditorTakesKeys = false;
    int  lineEditorQuestions = 0;
    // Which look at the terminals the answer went by.
    std::time_t comparedRead = 0;
    // How many keys had been typed at the last look, the one being handled included.
    int keysAtLook = 0;

    // \x02 is a click we see, \x03 a pause, \x04 the app's reset, \x05 another addon committing XYZ.
    // \x06 is focus leaving and coming back to an empty field, \x0e the End key, \x0f Ctrl+[.
    std::string typeInSilentField(const Field& field, const std::string& typed, bool seesClicks = true, ngosen::Mode mode = ngosen::Mode::Sen, int keyMs = 50,
                                  bool erasesMarksWithLetter = false) {
        realMode = mode;
        realtextLen.store(0);
        FakeLoop      loop;
        FakeResources resources;
        resources.seesClicks                       = seesClicks;
        resources.lineEditorTakesKeys              = lineEditorTakesKeys;
        resources.mutableOptions().guessDiacritics = false;
        resources.mutableOptions().enableMacro     = true;
        resources.mutableOptions().retoneSelection = retoneSelection;
        resources.setMacros({{"tim", "❤️"}});
        auto                owned = std::make_unique<FakeApp>(loop, field,
                                                              AppQuirks{.erasesOnDel           = ngosen::erasesWithCommittedDel(field),
                                                                        .erasesMarksWithLetter = erasesMarksWithLetter,
                                                                        .reportsEmptyText      = field.surroundingText,
                                                                        .showsEnter            = true});
        FakeApp*            app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        for (const char key : typed) {
            resources.keysTyped += key == '\x02' ? 0 : 1;
            switch (key) {
                case '\x02':
                    g_mouse_clicked.store(true);
                    needEngineReset.store(true);
                    app->moveCursor(3);
                    break;
                case '\x03': loop.pump(5100); break;
                case '\x04': state.appReset(); break;
                case '\x05': app->commitText("XYZ"); break;
                case '\x06':
                    state.reset(true);
                    state.activate(mode, true);
                    break;
                case '\x0f': app->type(ngosen::key::bracketleft | ngosen::test::WithCtrl); break;
                case '\x0e': app->type(ngosen::key::End); break;
                case '\n': app->type(ngosen::key::Return); break;
                case '\x1b': app->type(ngosen::key::Escape); break;
                case '\b': app->type(ngosen::key::BackSpace); break;
                default: app->type(static_cast<uint32_t>(key)); break;
            }
            loop.pump(keyMs);
        }
        loop.pump(300);
        lineEditorQuestions = resources.lineEditorQuestions;
        comparedRead        = resources.comparedRead;
        keysAtLook          = resources.keysAtLook;
        g_mouse_clicked.store(false);
        needEngineReset.store(false);
        return app->text();
    }

    void testWordErasedBackToInSilentField() {
        Field electron            = makeField("dbus", false, "code");
        electron.keyEventOrderFix = true;
        // It declares surrounding text but always reports an empty field.
        Field sublime                                                 = electron;
        sublime.program                                               = "sublime_text";
        sublime.surroundingText                                       = true;
        const std::vector<std::pair<std::string, std::string>> goesOn = {{"banf b\b\bs ", "bán "},
                                                                         {"cong  \b\bf ", "còng "},
                                                                         {"tan b\b\ba ", "tân "},
                                                                         {"dan t\b\bd ", "đan "},
                                                                         {"coongs b\b\bw ", "cứng "},
                                                                         {"vieet nam\b\b\b\bj ", "việt "},
                                                                         {"mootj hai ba\b\b\b\b\b\b\bs ", "mốt "},
                                                                         {"ban nhaf\b\b\b\bf cho\b\b\b\bs ", "bán "},
                                                                         {"toi ban b\b\bf roi", "toi bàn roi"},
                                                                         {"toi \x0e"
                                                                          "ban b\b\bf ",
                                                                          "toi bàn "},
                                                                         {"toi \nban b\b\bf ", "toi \nbàn "}};
        for (const auto& field : {electron, makeField("wayland", false), makeField("xim", false, "rusty-teams"), sublime})
            for (const auto& [keys, want] : goesOn)
                for (const int keyMs : {20, 60, 200}) {
                    const std::string text = typeInSilentField(field, keys, true, ngosen::Mode::Sen, keyMs);
                    check(text == want, "silent field (" + field.frontend + "): " + keys + ", a key each " + std::to_string(keyMs) + " ms", text);
                }
        retoneSelection = false;
        for (const auto& field : {electron, sublime})
            for (const auto& [keys, want] : goesOn) {
                const std::string text = typeInSilentField(field, keys);
                check(text == want, "silent field (" + field.program + "), retoning off: " + keys, text);
            }
        retoneSelection = true;
        // GNOME Shell names the snap and the Flatpak by their desktop files.
        for (const std::string program : {"sublime-text_subl.desktop", "com.sublimehq.SublimeText.desktop"}) {
            Field packaged           = makeField("ibus", false, program);
            packaged.reportedProgram = "gnome-shell";
            packaged.surroundingText = true;
            const std::string text   = typeInSilentField(packaged, "banf b\b\bs ");
            check(text == "bán ", "silent field (" + program + ")", text);
        }
        // Each of these may have moved the cursor or changed the text, so the key is typed as is.
        const std::vector<std::pair<std::string, std::string>> forgets = {{"xin ban b\x02\b\bf", "xf ban b"},
                                                                          {"ban b\x03\b\bf", "banf"},
                                                                          {"ban b\x1b\b\bf", "banf"},
                                                                          {"ban b\x04\b\bf", "banf"},
                                                                          {"ban b\b\b\x05s", "banXYZs"},
                                                                          {"ban. b\b\b\bf", "banf"},
                                                                          {"xin /ban \bf", "xin /banf"},
                                                                          {"tan/ban b\b\bf", "tan/banf"},
                                                                          {"/tmp/my-ban b\b\bf", "/tmp/my-banf"},
                                                                          {"/tmp/my-\x03"
                                                                           "ban b\b\bf",
                                                                           "/tmp/my-banf"},
                                                                          {"ban b\b\b\x03"
                                                                           "an x\b\bf",
                                                                           "bananf"},
                                                                          {"ban b\b\b\x04s", "bans"}};
        for (size_t i = 0; i < forgets.size(); ++i) {
            const std::string text = typeInSilentField(electron, forgets[i].first);
            check(text == forgets[i].second, "silent field, forgotten, case " + std::to_string(i), text);
        }
        check(typeInSilentField(electron, "ban b\b\bf", false) == "banf", "silent field: clicks go unseen, so the word stays", typeInSilentField(electron, "ban b\b\bf", false));
        std::string text = typeInSilentField(electron, "ban tim b\b\b\b\b\bf", true, ngosen::Mode::Sen, 50, true);
        check(text == "baf", "silent field: one Backspace erases a whole emoji", text);
        text = typeInSilentField(electron,
                                 "tuanf\b\x06"
                                 "ban b\b\bf");
        check(isEndsWith(text, "bàn"), "silent field: an unsure word is forgotten with its field", text);
        Field selecting       = electron;
        selecting.caretWidth  = 40;
        selecting.caretHeight = 19;
        text                  = typeInSilentField(selecting, "ban b\b\bf");
        check(text == "banf", "silent field: Backspace may erase a suggestion instead", text);
        Field url = electron;
        url.url   = true;
        text      = typeInSilentField(url, "ban b\b\bf");
        check(text == "banf", "silent field: an address bar", text);
        Field password    = electron;
        password.password = true;
        text              = typeInSilentField(password, "ban b\b\bf");
        check(text == "banf", "silent field: a password", text);
        Field terminal    = electron;
        terminal.program  = "ptyxis";
        terminal.terminal = true;
        text              = typeInSilentField(terminal, "echo xin ban b\b\bf");
        check(text == "echo xin banf", "silent field: a terminal, where letters may be commands", text);
        text = typeInSilentField(electron, "ban b\b\bf ", true, ngosen::Mode::Preedit);
        check(text == "banf ", "silent field: Preedit", text);
    }

    void testTerminal() {
        Field ptyxis    = makeField("dbus", false, "ptyxis");
        ptyxis.terminal = true;
        // It declares surrounding text but never reports any.
        Field konsole            = makeField("dbus", true, "konsole");
        konsole.keyEventOrderFix = true;
        const Field alacritty    = makeField("xim", false, "Alacritty");
        for (auto field : {ptyxis, konsole, alacritty}) {
            // The block cursor covers a whole character.
            field.caretWidth       = 10;
            field.caretHeight      = 20;
            const std::string name = "terminal (" + field.program + "): ";
            lineEditorTakesKeys    = true;
            std::string text       = typeInSilentField(field, "banf b\b\bs ");
            check(text == "bán ", name + "earlier word at a prompt", text);
            check(lineEditorQuestions == 1, name + "programs looked up once", std::to_string(lineEditorQuestions));
            text = typeInSilentField(field, "echo xin ban b\b\bf");
            check(text == "echo xin bàn", name + "earlier word later in the line", text);
            text = typeInSilentField(field, "xin chaof cacs banj b\b ");
            check(lineEditorQuestions == 0, name + "programs not looked up while typing on", std::to_string(lineEditorQuestions));
            text = typeInSilentField(field, "ban b\b\bf", false);
            check(text == "banf", name + "clicks go unseen", text);
            // vi mode reads letters as commands until something is typed in a new line.
            text = typeInSilentField(field,
                                     "\x1b"
                                     "ban b\b\bf");
            check(text == "banf", name + "after Escape", text);
            text = typeInSilentField(field,
                                     "\x0f"
                                     "ban b\b\bf");
            check(text == "banf", name + "after Ctrl+[", text);
            text = typeInSilentField(field, "\x1b\nban b\b\bf");
            check(isEndsWith(text, "bàn"), name + "a line after Escape", text);
            text = typeInSilentField(field, "\x1b/\nban b\b\bf");
            check(isEndsWith(text, "banf"), name + "a line recalled by a vi search", text);

            typeInSilentField(field,
                              "xin chaof\x06"
                              "ban b\b\bf");
            check(comparedRead == 2, name + "terminals looked at again after focus", std::to_string(comparedRead));

            typeInSilentField(field,
                              "\x02"
                              "xin ban b\b\bf");
            check(keysAtLook == 1, name + "terminals looked at before the first key after a click", std::to_string(keysAtLook));

            lineEditorTakesKeys = false;
            text                = typeInSilentField(field, "ban b\b\bf");
            check(text == "banf", name + "keys may be commands", text);
        }
        Field electron            = makeField("dbus", false, "code");
        electron.keyEventOrderFix = true;
        const std::string text    = typeInSilentField(electron,
                                                      "\x1b"
                                                      "ban b\b\bf");
        check(text == "bàn" && lineEditorQuestions == 0, "not a terminal: Escape and programs do not matter", text);
    }

    // GNOME Shell types into every app through one context, so what the last app reported is still known in a terminal.
    void testTerminalAfterAppThatReportsText() {
        const Field chrome = makeField("ibus", true, "google-chrome");
        Field       kitty  = makeField("ibus", false, "kitty");
        kitty.terminal     = true;
        for (const int keyMs : {50, 150}) {
            realMode = ngosen::Mode::Sen;
            realtextLen.store(0);
            FakeLoop      loop;
            FakeResources resources;
            resources.seesClicks          = true;
            resources.lineEditorTakesKeys = true;
            auto                owned     = std::make_unique<FakeApp>(loop, chrome, AppQuirks{});
            FakeApp*            app       = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            const auto type = [&](const std::string& keys) {
                for (const char key : keys) {
                    app->type(key == '\b' ? ngosen::key::BackSpace : static_cast<uint32_t>(key));
                    loop.pump(keyMs);
                }
                loop.pump(300);
            };
            type("vieetj ");
            app->switchToApp(kitty, AppQuirks{.erasesOnDel = true}, 100);
            loop.pump(200);
            type("banf b\b\bs ");
            check(isEndsWith(app->text(), "bán "), "terminal after an app that reports text, a key every " + std::to_string(keyMs) + " ms", app->text());
        }
    }

    void testHiddenInputIsNotKept() {
        realMode = ngosen::Mode::Sen;
        // Known as a terminal only by what it declares.
        Field terminal            = makeField("dbus", false, "some-terminal");
        terminal.terminal         = true;
        terminal.keyEventOrderFix = true;
        FakeLoop      loop;
        FakeResources resources;
        resources.seesClicks         = true;
        resources.terminalHidesInput = true;
        auto                owned    = std::make_unique<FakeApp>(loop, terminal, AppQuirks{});
        FakeApp*            app      = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        for (const char key : std::string("my pass phrase"))
            app->type(static_cast<uint32_t>(key));
        check(StateProbe::recentOpenWord(state).empty() && StateProbe::recentText(state).empty(), "input a terminal hides is not kept", "(hidden)");
    }

    // `read -s -n` shows nothing, and what a pager takes never reaches the prompt it returns to.
    void testUneditedKeysAreNotKept() {
        realMode                  = ngosen::Mode::Sen;
        Field terminal            = makeField("dbus", false, "gnome-terminal-server");
        terminal.keyEventOrderFix = true;
        FakeLoop      loop;
        FakeResources resources;
        resources.seesClicks           = true;
        resources.lineEditorTakesKeys  = true;
        resources.terminalKeysUnedited = true;
        auto                owned      = std::make_unique<FakeApp>(loop, terminal, AppQuirks{});
        FakeApp*            app        = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        for (const char key : std::string("ban q"))
            app->type(static_cast<uint32_t>(key));
        check(StateProbe::recentOpenWord(state).empty() && StateProbe::recentText(state).empty(), "keys read without a line editor are not kept", "(hidden)");
        resources.terminalKeysUnedited = false;
        for (const uint32_t key : {ngosen::key::BackSpace, ngosen::key::BackSpace, static_cast<uint32_t>('f')})
            app->type(key);
        check(resources.lineEditorQuestions == 0, "a word typed in a pager is not corrected at the prompt", app->text());

        // The app is still composing the letter a prompt for one key took.
        app->type(ngosen::key::Return);
        resources.terminalKeysUnedited = true;
        app->type('a');
        resources.terminalKeysUnedited = false;
        for (const char key : std::string("n b\b\bf"))
            app->type(key == '\b' ? uint32_t{ngosen::key::BackSpace} : static_cast<uint32_t>(key));
        check(resources.lineEditorQuestions == 0, "a letter read silently does not start a word to correct", app->text());
        loop.pump(300);
    }

    // GNOME's extension answers after the first key, by which time the terminal has been read.
    void testTerminalsAreLookedAtBeforeClicksAreSeen() {
        realMode                  = ngosen::Mode::Sen;
        Field terminal            = makeField("dbus", false, "ptyxis");
        terminal.keyEventOrderFix = true;
        FakeLoop      loop;
        FakeResources resources;
        resources.lineEditorTakesKeys = true;
        auto                owned     = std::make_unique<FakeApp>(loop, terminal, AppQuirks{});
        FakeApp*            app       = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        for (const char key : std::string("ban b\b\bs")) {
            ++resources.keysTyped;
            app->type(key == '\b' ? uint32_t{ngosen::key::BackSpace} : static_cast<uint32_t>(key));
            resources.seesClicks = true;
        }
        check(resources.keysAtLook == 1, "terminals are looked at before the first key", std::to_string(resources.keysAtLook));
        check(resources.terminalWatch.rfind("rc", 0) == 0 && resources.terminalWatch.find('r', 1) == std::string::npos, "one watch from the first key on", resources.terminalWatch);
        check(resources.lineEditorQuestions == 1, "the first word can be corrected", app->text());

        check(!resources.looksAtAllTerminals, "only terminals in use are looked at while typing", "all");
        app->type(static_cast<uint32_t>('t') | ngosen::test::WithCtrl);
        app->type('a');
        check(resources.looksAtAllTerminals, "all terminals are looked at after a shortcut", "recent ones");
        check(resources.terminalWatch.back() == 'r', "reads before a shortcut tell nothing about the pane it may have switched to", resources.terminalWatch);
        app->type('n');
        check(resources.terminalWatch.back() == 'c', "the watch goes on in that pane", resources.terminalWatch);
        g_mouse_clicked.store(true);
        app->type('b');
        check(resources.terminalWatch.back() == 'r', "nor do reads before a click", resources.terminalWatch);
        check(!resources.looksAtAllTerminals, "a terminal left alone does not matter after a click", "all");
    }

    void testPasswordIsNotKept() {
        realMode                  = ngosen::Mode::Sen;
        Field password            = makeField("dbus", false, "code");
        password.keyEventOrderFix = true;
        password.password         = true;
        FakeLoop      loop;
        FakeResources resources;
        resources.seesClicks      = true;
        auto                owned = std::make_unique<FakeApp>(loop, password, AppQuirks{});
        FakeApp*            app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        for (const char key : std::string("example"))
            app->type(static_cast<uint32_t>(key));
        check(StateProbe::recentOpenWord(state).empty() && StateProbe::recentText(state).empty(), "a password is not kept", "(hidden)");
    }

    // What is remembered must end what the field shows, whatever rewrites words behind the user's back.
    void testRecentTextIsWhatTheFieldShows() {
        realMode                   = ngosen::Mode::Sen;
        Field electron             = makeField("dbus", false, "code");
        electron.keyEventOrderFix  = true;
        Field konsole              = makeField("dbus", true, "konsole");
        konsole.keyEventOrderFix   = true;
        const std::string keys     = "aaeoouiiynnnhhgctmbdlvkwwssffrrxjjz    \b\b\b\b\b\b,.-1[A\n";
        size_t            compared = 0;
        for (unsigned int seed = 0; seed < 32; ++seed) {
            std::mt19937       random(seed);
            const unsigned int bits = random();
            realtextLen.store(0);
            FakeLoop      loop;
            FakeResources resources;
            resources.seesClicks                   = true;
            resources.lineEditorTakesKeys          = true;
            const Field& field                     = seed < 24 ? electron : konsole;
            auto&        options                   = resources.mutableOptions();
            options.guessDiacritics                = (bits & 1) != 0;
            options.fixTypos                       = (bits & 2) != 0;
            options.doubleSpaceToPeriod            = (bits & 4) != 0;
            options.autoCapitalizeAfterPunctuation = (bits & 8) != 0;
            options.shortFinals                    = (bits & 16) != 0;
            options.enableMacro                    = (bits & 32) != 0;
            options.backspaceRemovesTone           = seed % 5 == 0;
            resources.setMacros({{"an", "anh em"}, {"ho", "hai\nba"}, {"tim", "❤️"}});
            auto owned =
                std::make_unique<FakeApp>(loop, field, AppQuirks{.erasesMarksWithLetter = (bits & 64) != 0, .reportsEmptyText = field.surroundingText, .showsEnter = true});
            FakeApp*            app = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            std::string typed;
            for (int i = 0; i < 400; ++i) {
                const char key = keys[random() % keys.size()];
                typed += key;
                app->type(key == '\b' ? uint32_t{ngosen::key::BackSpace} : key == '\n' ? uint32_t{ngosen::key::Return} : static_cast<uint32_t>(key));
                loop.pump(random() % 4 == 0 ? 5 : 60);
                if (random() % 4 != 0)
                    continue;
                loop.pump(300);
                const std::string known = StateProbe::recentText(state);
                compared += known.empty() ? 0 : 1;
                if (!isEndsWith(app->text(), known)) {
                    check(false, "recent text, seed " + std::to_string(seed) + ": " + typed.substr(typed.size() > 30 ? typed.size() - 30 : 0),
                          "[" + known + "] in [" + app->text() + "]");
                    break;
                }
            }
        }
        check(compared > 500, "recent text is remembered often enough to compare", std::to_string(compared));
    }
} // namespace

int main() {
    testWordErasedBackToInSilentField();
    testTerminal();
    testTerminalAfterAppThatReportsText();
    testHiddenInputIsNotKept();
    testUneditedKeysAreNotKept();
    testTerminalsAreLookedAtBeforeClicksAreSeen();
    testPasswordIsNotKept();
    testRecentTextIsWhatTheFieldShows();
    if (failures == 0)
        std::cout << "all recent text checks passed\n";
    return failures == 0 ? 0 : 1;
}
