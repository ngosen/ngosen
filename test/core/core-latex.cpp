/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
// LaTeX commands typed for their symbol (#1445): \alpha then Space, or $\alpha$, in an app where the
// user turned it on. The command's keys reach the app as typed; a field that shows the command right
// before the cursor gets it replaced, and one that shows nothing only after a typed Space.
#include "fake-app.h"
#include "fake-engine.h"
#include "fake-host.h"

#include "ngosen-globals.h"
#include "ngosen-keysym.h"
#include "ngosen-state.h"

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

namespace {

    int  failures = 0;

    void check(bool ok, const std::string& what, const std::string& actual) {
        if (!ok) {
            std::cerr << "FAIL: " << what << "\n  got: " << actual << '\n';
            ++failures;
        }
    }

    // Stand-ins in a typed string for what is not a key.
    constexpr char Click        = '\x01'; // a click the field does not report
    constexpr char ClosesBrace  = '\x02'; // the editor adds a } after the cursor, as it does after {
    constexpr char ClosesDollar = '\x03'; // the editor adds a $ after the cursor
    constexpr char MovesCursor  = '\x04'; // the cursor moves to Setup::moveTo, reported but with no click
    constexpr char AddonCommits = '\x05'; // another fcitx5 addon commits @, which no key shows
    constexpr char Escape       = '\x1b';
    constexpr char Delete       = '\x7f';
    constexpr char SelectAll    = '\x06';
    constexpr char Paste        = '\x07';

    struct Setup {
        Mode                                      mode            = Mode::Sen;
        bool                                      latex           = true;
        bool                                      surroundingText = true;
        AppQuirks                                 quirks          = {};
        std::function<void(Field&)>               field           = {};
        std::function<void(FakeResources&)>       resources       = {};
        std::function<void(ngosen::TypingState&)> state           = {};
        size_t                                    moveTo          = 0;
        std::string                               before          = {}; // already in the field, as if pasted
    };

    std::string typed(const std::string& keys, const Setup& setup = {}) {
        FakeResources resources;
        if (setup.resources)
            setup.resources(resources);
        realMode = setup.mode;
        realtextLen.store(0);
        FakeLoop loop;
        Field    field;
        field.frontend        = "wayland";
        field.surroundingText = setup.surroundingText;
        field.preedit         = true;
        if (setup.field)
            setup.field(field);
        auto                owned = std::make_unique<FakeApp>(loop, field, setup.quirks);
        FakeApp*            app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        state.setLatexOn(setup.latex);
        if (setup.state)
            setup.state(state);
        if (!setup.before.empty()) {
            app->pageInserts(setup.before, "");
            loop.pump(20);
        }
        for (const char c : keys) {
            if (c == Click) {
                g_mouse_clicked.store(true);
                continue;
            }
            if (c == SelectAll || c == Paste) {
                app->type(static_cast<uint32_t>(c == Paste ? 'v' : 'a') | ngosen::test::WithCtrl);
                loop.pump(20);
                continue;
            }
            if (c == MovesCursor) {
                app->moveCursor(setup.moveTo);
                loop.pump(20);
                continue;
            }
            if (c == AddonCommits) {
                app->commitText("@");
                loop.pump(20);
                continue;
            }
            if (c == ClosesBrace || c == ClosesDollar) {
                app->pageInserts("", c == ClosesBrace ? "}" : "$");
                loop.pump(20);
                continue;
            }
            app->type(c == Escape     ? ngosen::key::Escape :
                          c == '\b'   ? ngosen::key::BackSpace :
                          c == '\r'   ? ngosen::key::Return :
                          c == Delete ? ngosen::key::Delete :
                                        static_cast<unsigned char>(c));
            loop.pump(20);
        }
        loop.pump(500);
        return app->text();
    }

    const char* modeName(Mode mode) {
        return mode == Mode::Sen ? "sen" : "preedit";
    }

    void expect(const std::string& what, const std::string& keys, const std::string& text, Setup setup = {}) {
        for (const Mode mode : {Mode::Sen, Mode::Preedit}) {
            setup.mode            = mode;
            const std::string got = typed(keys, setup);
            check(got == text, what + " (" + modeName(mode) + ")", got);
        }
    }

    void testReplaced() {
        expect("a Greek letter after Space", "\\alpha ", "α ");
        expect("a capital Greek letter", "\\Gamma ", "Γ ");
        expect("a small Greek letter next to the capital", "\\gamma ", "γ ");
        expect("a command between dollars", "$\\alpha$", "α");
        expect("a command after words", "ab \\leq ", "ab ≤ ");
        expect("a script capital held in Letterlike Symbols", "\\mathcal{H} ", "ℋ ");
        expect("a script capital in the math block", "\\mathcal{A} ", "𝒜 ");
        expect("an accent on a letter without a precomposed form", "\\tilde{G} ", "G\u0303 ");
        expect("an accent with a precomposed form", "\\tilde{a} ", "ã ");
        expect("a command whose letters Telex would change", "\\vee ", "∨ ");
        expect("one command after another", "\\alpha \\beta ", "α β ");
        // The field stays empty, so it reports nothing after the key.
        expect("after Delete in an empty field", std::string(1, Delete) + "\\alpha ", "α ");
        expect("after Ctrl+A and Delete in an empty field", std::string(1, SelectAll) + Delete + "\\alpha ", "α ");
        expect("after Delete in a field that Delete has just emptied", std::string(1, MovesCursor) + Delete + Delete + "\\alpha ", "α ", {.before = "x"});
        AppQuirks nbsp;
        nbsp.reportsTrailingNbsp = true;
        expect("after a space reported as U+00A0", "x \\alpha ", "x α ", {.quirks = nbsp});
        // The editor's own } stays after the cursor in the fake app, where a real editor steps over it.
        expect("an editor that closes braces", std::string("\\mathcal{") + ClosesBrace + "H} ", "ℋ }");
        expect("with symbol macros and raw words after / turned off", "\\alpha ", "α ", {.resources = [](FakeResources& r) {
                   r.mutableOptions().enableMacro       = false;
                   r.mutableOptions().rawWordAfterSlash = false;
               }});
        expect("after a narrow no-break space", "\\vee ", "x\u202f∨ ", {.before = "x\u202f"});
        expect("after a sentence end with capitals on", "a. \\alpha ", "a. α ", {.resources = [](FakeResources& r) { r.mutableOptions().autoCapitalizeAfterPunctuation = true; }});
    }

    void testTypedAsIs() {
        // Step 0 of #1445: today's Telex turns these into \vê, \if, \dơn and \súp.
        for (const std::string command : {"\\vee", "\\iff", "\\downarrow", "\\supset", "\\times"})
            expect("keys after \\ reach a field that does not report text as typed: " + command, command + " ", command + " ", {.surroundingText = false});
        expect("switched off", "\\alpha ", "\\alpha ", {.latex = false});
        expect("an unknown command", "\\foo ", "\\foo ");
        expect("braces around two letters", "\\mathcal{AB} ", "\\mathcal{AB} ");
        expect("a command inside a word", "ab\\alpha ", "ab\\alpha ");
        expect("a formula with more than the command", "$x = \\alpha$", "$x = \\alpha$");
        expect("two dollars", "$$\\alpha$$", "$$\\alpha$$");
        expect("a closing dollar with no opening one", "\\alpha$", "\\alpha$");
        expect("Space inside dollars", "$\\alpha \\beta$", "$\\alpha \\beta$");
        // The fake app keeps typing its own $; nothing typed may be deleted.
        expect("an editor that closes dollars", std::string("$") + ClosesDollar + "\\alpha$", "$\\alpha$$");
        // A paste the field has not reported yet.
        expect("after Ctrl+V in a field that still reports nothing", std::string(1, Paste) + "\\tieengs ", "\\tiếng ");
        AppQuirks stale;
        stale.staleReport = true;
        expect("a report one key behind at the closing dollar", "$\\alpha$", "$\\alpha$", {.quirks = stale});
        AppQuirks writer;
        writer.capitalizesOnSpace = true;
        // In Preedit the word and its Space reach the field together, so no report comes between them.
        const std::string writerGot = typed("ab \\alpha ", {.quirks = writer});
        check(writerGot == "Ab α ", "a report that shows an autocorrection but not the Space yet (sen)", writerGot);
        expect("a reported cursor move right after Space", std::string("abcd ") + MovesCursor + "\\tieengs ", "ab\\tiếng cd ", {.moveTo = 2});
        expect("a reported cursor move back before the Space", std::string("abcd ") + MovesCursor + "\\tieengs ", "abcd\\tiếng  ", {.moveTo = 4});
        // A single-line field keeps Enter out, so the word goes on; its report shows that.
        const std::string afterEnter = typed("ab\r\\tieengs ", {.mode = Mode::Preedit});
        check(afterEnter == "ab\\tiếng ", "Enter that the field keeps out (preedit)", afterEnter);
        expect("a report that shows an autocorrection but not the Space yet, inside a word", "ab\\alpha ", "Ab\\alpha ", {.quirks = writer});
        // The text before the cursor no longer ends with the command, though a word starts at the right place.
        expect("the cursor moved away from the command", std::string("a bcdefg \\alpha") + MovesCursor + " ", "a bcdefg  \\alpha", {.moveTo = 8});
        expect("a click inside the command", std::string("\\alp") + Click + "ha ", "\\alpha ");
        expect("Backspace inside the command", "\\alphx\ba ", "\\alpha ");
        expect("a password field", "\\alpha ", "\\alpha ", {.field = [](Field& f) { f.password = true; }});
        expect("a terminal", "\\alpha ", "\\alpha ", {.field = [](Field& f) { f.terminal = true; }});
        expect("a legacy charset", "\\alpha ", "\\alpha ", {.resources = [](FakeResources& r) { r.mutableOptions().outputCharset = "TCVN3 (ABC)"; }});
    }

    // VS Code and Obsidian report no text, so only the keys typed since a Space show what the field holds.
    void testUnreportedField() {
        const Setup unreported = {.surroundingText = false};
        expect("after a typed Space in a field that does not report text", "x \\alpha ", "x α ", unreported);
        expect("one command after another in a field that does not report text", "x \\alpha \\beta ", "x α β ", unreported);
        expect("at the start of a field that does not report text", "\\alpha ", "\\alpha ", unreported);
        expect("after Delete in a field that does not report text", std::string("x") + Delete + "\\alpha ", "x\\alpha ", unreported);
        expect("after a click in a field that does not report text", std::string("x ") + Click + "\\alpha ", "x \\alpha ", unreported);
        // The editor may have closed the $ itself, and nothing shows it.
        expect("dollars in a field that does not report text", "x $\\alpha$", "x $\\alpha$", unreported);
        expect("another addon's commit inside the command in a field that does not report text", std::string("x \\alp") + AddonCommits + "ha ", "x \\alp@ha ", unreported);
        expect("Backspace inside the command in a field that does not report text", "x \\alphx\ba ", "x \\alpha ", unreported);
        expect("a terminal that does not report text", "x \\alpha ", "x \\alpha ", {.surroundingText = false, .field = [](Field& f) { f.terminal = true; }});
    }

    void testVimNormalMode() {
        // In normal mode the keys are Vim's commands; none of them may be replaced.
        for (const Mode mode : {Mode::Sen, Mode::Preedit}) {
            for (const std::string keys : {"\\alpha ", " \\alpha "}) {
                const std::string got = typed(std::string(1, Escape) + keys, {.mode = mode, .state = [](ngosen::TypingState& s) { s.setVimKeys(true); }});
                check(got.find("α") == std::string::npos, std::string("Vim normal mode, ") + keys + "(" + modeName(mode) + ")", got);
            }
        }
    }

} // namespace

int main() {
    testReplaced();
    testTypedAsIs();
    testUnreportedField();
    testVimNormalMode();
    if (failures != 0) {
        std::cerr << failures << " failure(s)\n";
        return 1;
    }
    std::cout << "core_latex: all passed\n";
    return 0;
}
