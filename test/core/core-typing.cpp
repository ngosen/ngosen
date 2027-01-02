/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
// The typing logic run against a fake app field, with no fcitx5 at all.
#include "fake-app.h"
#include "fake-engine.h"
#include "fake-host.h"

#include "ngosen-app-quirks.h"
#include "ngosen-clock.h"
#include "ngosen-globals.h"
#include "ngosen-keysym.h"
#include "ngosen-recorder.h"
#include "ngosen-state.h"
#include "ngosen-strings.h"
#include "ngosen-utf8.h"
#include "ngosen-xtest.h"

#include <array>
#include <algorithm>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <memory>
#include <optional>
#include <string>
#include <string_view>
#include <tuple>
#include <utility>
#include <vector>

#include <unistd.h>

using ngosen::Field;
namespace ngosen::test {
    // Reaches the mark directly: an unanswered mark followed by a check that sees a dropped deletion is
    // too rare an order to type into a fake app.
    struct StateProbe {
        static bool keepsReport(const TypingState& state) {
            return state.lastPlainReport_.has_value();
        }
        static void mark(TypingState& state, const std::string& why, bool dropped, bool unanswered) {
            state.markSurroundingUntrusted(why, dropped, unanswered);
        }
        static std::string scope(const TypingState& state) {
            const char* scope = state.untrustedScope();
            return scope != nullptr ? scope : "";
        }
    };
} // namespace ngosen::test

using ngosen::test::FakeHost;
using ngosen::test::FakeKey;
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

    std::string join(const std::vector<std::string>& parts) {
        std::string out;
        for (const auto& part : parts)
            out += "['" + part + "']";
        return out.empty() ? "(none)" : out;
    }

    Field makeField(const std::string& frontend, bool surroundingText, const std::string& program = {}) {
        Field field;
        field.frontend        = frontend;
        field.program         = program;
        field.surroundingText = surroundingText;
        field.preedit         = true;
        return field;
    }

    bool press(ngosen::TypingState& state, uint32_t sym) {
        FakeKey down(sym);
        state.keyEvent(down);
        FakeKey up(sym, true);
        state.keyEvent(up);
        return down.accepted();
    }

    // Types "tie" as plain keys, with the app reporting each letter when it reports surrounding text.
    void typeTie(ngosen::TypingState& state, FakeHost& host, FakeLoop& loop, bool appReports) {
        host.setSurrounding("", 0);
        const std::string word = "tie";
        for (size_t i = 0; i < word.size(); ++i) {
            press(state, static_cast<uint32_t>(word[i]));
            host.setSurrounding(word.substr(0, i + 1), static_cast<unsigned int>(i + 1));
            if (appReports)
                state.surroundingUpdated();
            loop.pump(10);
        }
    }

    void testPreeditTelex() {
        realMode = ngosen::Mode::Preedit;
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<FakeHost>(loop, makeField("wayland", true));
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));

        for (char c : std::string("vieetj"))
            press(state, static_cast<uint32_t>(c));
        check(host->preedit() == "việt", "preedit: Telex vieetj shows việt", host->preedit());
        check(host->commits().empty(), "preedit: nothing committed while typing", join(host->commits()));

        press(state, ngosen::key::space);
        check(join(host->commits()) == "['việt ']", "preedit: space commits the word with the space", join(host->commits()));
    }

    // Types `before` and Enter in Preedit, holding Enter down for holdMs, then nextKey if set, or loses focus;
    // counts the keys forwarded before the release, right after it, right after nextKey and after the timers ran.
    struct EnterResult {
        bool        enterAccepted = false, releaseAccepted = false;
        size_t      atHold = 0, atEnter = 0, atNextKey = 0, atEnd = 0;
        std::string commits, forwarded;
    };

    EnterResult typeEnterInPreedit(const Field& field, const char* before, uint32_t nextKey = 0, uint32_t enterSym = ngosen::key::Return, bool focusOut = false,
                                   bool reports = false, int holdMs = 0) {
        realMode = ngosen::Mode::Preedit;
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<FakeHost>(loop, field);
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        if (reports) {
            host->setSurrounding("", 0);
            state.surroundingUpdated();
        }
        for (const char* c = before; *c != 0; ++c)
            press(state, static_cast<uint32_t>(*c));
        EnterResult r;
        FakeKey     down(enterSym);
        state.keyEvent(down);
        loop.pump(holdMs);
        r.atHold = host->forwarded().size();
        FakeKey up(enterSym, true);
        state.keyEvent(up);
        r.enterAccepted   = down.accepted();
        r.releaseAccepted = up.accepted();
        r.atEnter         = host->forwarded().size();
        if (nextKey != 0)
            press(state, nextKey);
        if (focusOut)
            state.reset(true);
        r.atNextKey = host->forwarded().size();
        loop.pump(100);
        r.atEnd   = host->forwarded().size();
        r.commits = join(host->commits());
        for (const auto& key : host->forwarded())
            r.forwarded += std::string(key.key == ngosen::EditKey::Return ? "Return" : "other") + (key.release ? " up;" : " down;");
        return r;
    }

    void testPreeditEnterAfterCommit() {
        const EnterResult held = typeEnterInPreedit(makeField("wayland", true), "tieen");
        check(held.commits == "['tiên']", "preedit Enter: commits the word", held.commits);
        check(held.enterAccepted && held.atEnter == 0, "preedit Enter: holds the Enter that commits the word", std::to_string(held.atEnter));
        check(held.forwarded == "Return down;Return up;", "preedit Enter: sends the held Enter after a moment", held.forwarded);
        check(held.releaseAccepted, "preedit Enter: keeps the release of the held Enter from the app", held.forwarded);

        const EnterResult slow = typeEnterInPreedit(makeField("wayland", true), "tieen", 0, ngosen::key::Return, false, false, 120);
        check(slow.atHold == 0 && slow.atEnter == 2 && slow.releaseAccepted, "preedit Enter: waits for a held-down Enter to be released",
              std::to_string(slow.atHold) + " " + slow.forwarded);
        const EnterResult noRelease = typeEnterInPreedit(makeField("wayland", true), "tieen", 0, ngosen::key::Return, false, false, 600);
        check(noRelease.atHold == 2 && noRelease.atEnd == 2, "preedit Enter: sends the held Enter by the time key repeat starts", noRelease.forwarded);

        const EnterResult keypad = typeEnterInPreedit(makeField("wayland", true), "tieen", 0, ngosen::key::KP_Enter);
        check(keypad.enterAccepted && keypad.forwarded == "Return down;Return up;", "preedit Enter: holds keypad Enter too", keypad.forwarded);

        const EnterResult away = typeEnterInPreedit(makeField("wayland", true), "tieen", 0, ngosen::key::Return, true);
        check(away.atEnd == 0, "preedit Enter: drops the held Enter on focus out", away.forwarded);

        const EnterResult fast = typeEnterInPreedit(makeField("wayland", true), "tieen", 'a');
        check(fast.atNextKey == 2 && fast.atEnd == 2, "preedit Enter: a key typed at once sends the held Enter first, once", fast.forwarded);

        const EnterResult empty = typeEnterInPreedit(makeField("wayland", true), "");
        check(!empty.enterAccepted && empty.atEnd == 0, "preedit Enter: with nothing to commit Enter goes on to the app", empty.forwarded);

        Field             gtk4           = makeField("dbus", true);
        const EnterResult dropsForwarded = typeEnterInPreedit(gtk4, "tieen", 0, ngosen::key::Return, false, true);
        check(!dropsForwarded.enterAccepted && dropsForwarded.atEnd == 0, "preedit Enter: goes on at once where forwarded keys are dropped", dropsForwarded.forwarded);
    }

    // GTK apps reset the input context when Enter inserts a new line; resetAfter says after which key.
    std::string typeWithAutoCapitalize(const std::vector<uint32_t>& keys, size_t resetAfter = SIZE_MAX, bool focusOut = false, bool appCommits = false,
                                       const std::string& program = {}, bool noAutoCapital = false, bool sentences = true, bool lines = true) {
        realMode = ngosen::Mode::Preedit;
        FakeLoop      loop;
        FakeResources resources;
        resources.mutableOptions().autoCapitalizeAfterPunctuation = sentences;
        resources.mutableOptions().capitalizeStartOfText          = lines;
        Field field                                               = makeField("wayland", true, program);
        field.noAutoCapital                                       = noAutoCapital;
        auto                owned                                 = std::make_unique<FakeHost>(loop, field);
        FakeHost*           host                                  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        for (size_t i = 0; i < keys.size(); ++i) {
            press(state, keys[i]);
            if (i == resetAfter && appCommits)
                state.resetAfterAppCommit(focusOut);
            else if (i == resetAfter)
                state.reset(focusOut);
        }
        std::string text;
        for (const auto& commit : host->commits())
            text += commit;
        return text + host->preedit();
    }

    void testAutoCapitalize() {
        using namespace ngosen::key;
        const std::string afterPeriod = typeWithAutoCapitalize({'b', 'a', 'n', period, space, 't', 'o', 'o', 'i'});
        check(afterPeriod == "ban. Tôi", "auto-capitalize: a letter after '. ' is upper case", afterPeriod);
        const std::vector<uint32_t> enterKeys{'b', 'a', 'n', Return, 't', 'o', 'o', 'i'};
        const std::string           afterEnter = typeWithAutoCapitalize(enterKeys, 3);
        check(afterEnter == "banTôi", "auto-capitalize: a letter after Enter is upper case though the app resets", afterEnter);
        const std::string afterFocusOut = typeWithAutoCapitalize(enterKeys, 3, true);
        check(afterFocusOut == "bantôi", "auto-capitalize: leaving the field forgets the sentence start", afterFocusOut);
        const std::string appResets = typeWithAutoCapitalize(enterKeys, 3, false, true);
        check(appResets == "banTôi", "auto-capitalize: an app that commits by itself keeps the sentence start on reset", appResets);
        const std::string appLeaves = typeWithAutoCapitalize(enterKeys, 3, true, true);
        check(appLeaves == "bantôi", "auto-capitalize: an app that commits by itself forgets it on focus out", appLeaves);
        const std::string shell = typeWithAutoCapitalize({'l', 's', Return, 'c', 'd', period, space, 'g', 'i', 't'}, SIZE_MAX, false, false, "org.kde.konsole");
        check(shell == "lscd. git", "auto-capitalize: commands in a terminal stay as typed", shell);
        const std::string refused = typeWithAutoCapitalize({'b', 'a', 'n', period, space, 't', 'o', 'o', 'i'}, SIZE_MAX, false, false, {}, true);
        check(refused == "ban. tôi", "auto-capitalize: off after '. ' in a field that asks for no capitals", refused);
    }

    void testCapitalSwitchesAreSeparate() {
        using namespace ngosen::key;
        const auto  sentencesOnly = [](const std::vector<uint32_t>& keys) { return typeWithAutoCapitalize(keys, SIZE_MAX, false, false, {}, false, true, false); };
        const auto  linesOnly     = [](const std::vector<uint32_t>& keys) { return typeWithAutoCapitalize(keys, SIZE_MAX, false, false, {}, false, false, true); };
        std::string text          = sentencesOnly({'b', 'a', 'n', Return, 't', 'o', 'o', 'i'});
        check(text == "bantôi", "sentence capitals only: a new line stays lower case", text);
        text = sentencesOnly({'b', 'a', 'n', period, space, 't', 'o', 'o', 'i'});
        check(text == "ban. Tôi", "sentence capitals only: a letter after '. ' is upper case", text);
        text = sentencesOnly({'b', 'a', 'n', period, Return, 't', 'o', 'o', 'i'});
        check(text == "ban.Tôi", "sentence capitals only: a sentence that ends the line starts the next one upper case", text);
        text = sentencesOnly({'b', 'a', 'n', period, space, Return, 't', 'o', 'o', 'i'});
        check(text == "ban. Tôi", "sentence capitals only: so does one with a space after it", text);
        text = linesOnly({'b', 'a', 'n', Return, 't', 'o', 'o', 'i'});
        check(text == "banTôi", "line capitals only: a letter after Enter is upper case", text);
        text = linesOnly({'b', 'a', 'n', period, space, 't', 'o', 'o', 'i'});
        check(text == "ban. tôi", "line capitals only: a letter after '. ' stays lower case", text);
    }

    // Types "viee" in Preedit, ends it the way named, then types "a"; returns what was committed and the preedit left.
    std::pair<std::string, std::string> endPreeditWord(bool appCommits, bool focusOut) {
        realMode = ngosen::Mode::Preedit;
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<FakeHost>(loop, makeField("ibus", true));
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        for (char c : std::string("viee"))
            press(state, static_cast<uint32_t>(c));
        if (appCommits)
            state.resetAfterAppCommit(focusOut);
        else
            state.reset(focusOut);
        const std::string commits = join(host->commits());
        press(state, 'a');
        return {commits, host->preedit()};
    }

    void testResetAfterAppCommit() {
        const auto ours = endPreeditWord(false, true);
        check(ours.first == "['viê']", "preedit focus out: commits the word", ours.first);
        const auto left = endPreeditWord(true, true);
        check(left.first == "(none)", "preedit focus out, app commits: nothing committed a second time", left.first);
        check(left.second == "a", "preedit focus out, app commits: the dropped word does not come back", left.second);
        const auto reset = endPreeditWord(true, false);
        check(reset.first == "(none)" && reset.second == "a", "preedit reset, app commits: the word is dropped", reset.first + " " + reset.second);
    }

    // Types in a field that already holds text before the cursor; capitalizeStartOfText is on unless off is set.
    std::string typeAtStart(Field field, const std::string& before, const std::string& keys, bool off = false, ngosen::Mode mode = ngosen::Mode::Preedit) {
        realMode = mode;
        FakeLoop      loop;
        FakeResources resources;
        resources.mutableOptions().capitalizeStartOfText = !off;
        auto                owned                        = std::make_unique<FakeHost>(loop, field);
        FakeHost*           host                         = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        host->setSurrounding(before, static_cast<unsigned int>(ngosen::utf8::length(before)));
        for (const char c : keys)
            press(state, static_cast<uint32_t>(c));
        std::string text;
        for (const auto& commit : host->commits())
            text += commit;
        return text + host->preedit();
    }

    // Presses sym in a field holding before, after which the app reports report, or nothing when it is null.
    std::string typeAfterKey(const Field& field, const std::string& before, uint32_t sym, uint32_t states, const char* report) {
        realMode = ngosen::Mode::Preedit;
        FakeLoop      loop;
        FakeResources resources;
        resources.mutableOptions().capitalizeStartOfText = true;
        auto                owned                        = std::make_unique<FakeHost>(loop, field);
        FakeHost*           host                         = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        host->setSurrounding(before, static_cast<unsigned int>(ngosen::utf8::length(before)));
        FakeKey down(sym, false, states);
        state.keyEvent(down);
        FakeKey up(sym, true, states);
        state.keyEvent(up);
        if (report != nullptr) {
            host->setSurrounding(report, static_cast<unsigned int>(ngosen::utf8::length(report)));
            state.surroundingUpdated();
        }
        for (const char c : std::string("xin"))
            press(state, static_cast<uint32_t>(c));
        std::string text;
        for (const auto& commit : host->commits())
            text += commit;
        return text + host->preedit();
    }

    std::string typeGuessing(const Field& field, const std::string& typed, bool on = true, bool inTerminals = false) {
        FakeResources resources;
        resources.mutableOptions().guessDiacritics  = on;
        resources.mutableOptions().fixTypos         = on;
        resources.mutableOptions().guessInTerminals = inTerminals;
        const std::vector<uint32_t> keys(typed.begin(), typed.end());
        return ngosen::test::typeInApp(resources, field, {}, keys, std::vector<int>(keys.size(), 50));
    }

    struct GuessRun {
        size_t                                           pageAt = 0; // after this many keys the page alone sets the field to pageShows
        std::string                                      pageShows;
        std::string                                      suggests; // or adds this after the cursor, as autofill does
        bool                                             suggestsSelected = true;
        ngosen::test::AppQuirks                          quirks;
        bool                                             doubleSpace = false;
        int                                              fixStrength = 0;
        bool                                             guess       = true;
        std::optional<bool>                              fix;                          // fixing typos; follows guess when unset
        bool                                             learn                = true;  // learning the words typed
        bool                                             wide                 = false; // fixing words two or three keys off
        bool                                             freeMarking          = true;  // a mark key may come anywhere in the word
        bool                                             ddFree               = true;  // dd gives đ outside Vietnamese words
        bool                                             macrosOn             = true;  // the user's own macros
        bool                                             inTerminals          = false;
        bool                                             shorthand            = false;
        bool                                             shorthandInTerminals = false;
        bool                                             hidesInput           = false; // a terminal asks for a password
        bool                                             holdsTerminal        = false; // the app was found to hold an xterm.js terminal
        bool                                             capitals             = false; // capitals at the start of a sentence or line
        bool                                             macrosWhileOff       = false;
        std::vector<std::pair<std::string, std::string>> macros;
        std::string                                      keptIn; // the file that counts the chat abbreviations taken back
        int                                              keyMs = 50;
        std::string                                      charset;                // the output charset, if not the default
        bool*                                            learned      = nullptr; // set to whether Đoán dấu learned anything
        ngosen::LockWordKey                              lockKey      = ngosen::LockWordKey::Ctrl;
        bool                                             shippedTable = false; // the table users get, which knows chat words
        bool                                             shortFinals  = false; // g, h, k end a word for ng, nh, ch
    };

    std::string learnedFile();

    // Types into a FakeApp; \b in `typed` is a Backspace, \n an Enter, \t a Tab, \x7f a Delete, \x17 a
    // Ctrl+Backspace, ^ a Ctrl tap, + a Shift tap, and ~ after a key sends the next one right after it.
    std::string typeGuessingInApp(const Field& field, ngosen::Mode mode, const std::string& typed, const GuessRun& run = {}) {
        realMode = mode;
        realtextLen.store(0);
        FakeLoop      loop;
        FakeResources resources;
        resources.mutableOptions().guessDiacritics                = run.guess;
        resources.mutableOptions().fixTypos                       = run.fix.value_or(run.guess);
        resources.mutableOptions().wideFixing                     = run.wide;
        resources.mutableOptions().learnDiacritics                = run.learn;
        resources.mutableOptions().freeMarking                    = run.freeMarking;
        resources.mutableOptions().ddFreeStyle                    = run.ddFree;
        resources.mutableOptions().enableMacro                    = run.macrosOn;
        resources.mutableOptions().doubleSpaceToPeriod            = run.doubleSpace;
        resources.mutableOptions().guessFixStrength               = run.fixStrength;
        resources.mutableOptions().guessInTerminals               = run.inTerminals;
        resources.mutableOptions().chatShorthand                  = run.shorthand;
        resources.mutableOptions().chatShorthandInTerminals       = run.shorthandInTerminals;
        resources.terminalHidesInput                              = run.hidesInput;
        resources.mutableOptions().enableMacroInOffMode           = run.macrosWhileOff;
        resources.mutableOptions().lockWordKey                    = run.lockKey;
        resources.mutableOptions().shortFinals                    = run.shortFinals;
        resources.mutableOptions().autoCapitalizeAfterPunctuation = run.capitals;
        resources.mutableOptions().capitalizeStartOfText          = run.capitals;
        if (!run.charset.empty())
            resources.mutableOptions().outputCharset = run.charset;
        if (!run.macros.empty())
            resources.setMacros(run.macros);
        if (!run.keptIn.empty())
            resources.keepShorthandIn(run.keptIn);
        if (run.shippedTable)
            resources.useShippedDiacritics();
        if (run.holdsTerminal)
            resources.noteWebTerminal(field.program);
        const std::string learned = run.learned != nullptr ? learnedFile() : std::string();
        if (run.learned != nullptr)
            resources.learnDiacriticsInto(learned);
        auto                   owned = std::make_unique<ngosen::test::FakeApp>(loop, field, run.quirks);
        ngosen::test::FakeApp* app   = owned.get();
        ngosen::TypingState    state(&resources, std::move(owned));
        app->attach(&state);
        for (size_t i = 0; i < typed.size(); ++i) {
            if (typed[i] == '~')
                continue;
            if (i == run.pageAt && !run.pageShows.empty()) {
                app->pageShowsCell(run.pageShows);
                loop.pump(50);
            }
            if (i == run.pageAt && !run.suggests.empty()) {
                app->suggest(run.suggests, run.suggestsSelected);
                loop.pump(50);
            }
            if (typed[i] == '\x17')
                app->type(ngosen::key::BackSpace | ngosen::test::WithCtrl);
            else if (typed[i] == '\x7f')
                app->type(ngosen::key::Delete);
            else if (typed[i] == '\n')
                app->type(ngosen::key::Return);
            else if (typed[i] == '\t')
                app->type(ngosen::key::Tab);
            else if (typed[i] == '^' || typed[i] == '+')
                app->type(typed[i] == '^' ? ngosen::key::Control_L : ngosen::key::Shift_L);
            else
                app->type(typed[i] == '\b' ? ngosen::key::BackSpace : static_cast<uint32_t>(typed[i]));
            loop.pump(i + 1 < typed.size() && typed[i + 1] == '~' ? 2 : run.keyMs);
        }
        loop.pump(300);
        if (run.learned != nullptr) {
            // Đoán dấu learns a run when it ends.
            state.reset(true);
            *run.learned = resources.learnedDiacritics();
            std::filesystem::remove(learned);
        }
        return app->text();
    }

    // Through IBus the report of a key comes late. Once it shows the words typed, a fix can be taken back and a
    // key moved across the Space; until then the words stay as they would without a report.
    void testFixesThroughIbus() {
        for (const auto mode : {ngosen::Mode::Sen, ngosen::Mode::Preedit}) {
            for (const int late : {0, 15, 40}) {
                const std::string name = " through IBus, " + std::to_string(late) + " ms late" + (mode == ngosen::Mode::Preedit ? " (preedit)" : "");
                const auto        type = [&](const std::string& typed) {
                    return typeGuessingInApp(makeField("ibus", true), mode, typed, {.quirks = {.reportDelayMs = late, .reportsTextAtChange = true}, .keyMs = 60});
                };
                std::string text = type("toi go phmi \b ");
                check(text == "toi gõ phmi ", "Backspace gives back the word fixed" + name, text);
                text = type("toi go \b ");
                check(text == "toi go ", "Backspace gives back the word that got marks" + name, text);
                text = type("la go \b\bi ");
                check(text == "la gi ", "the word given back can be changed" + name, text);
                text = type("truowc sddi ");
                check(text == "trước đi ", "Space slip: the tone key goes back" + name, text);
                text = type("hoom nguoif wddi ");
                check(text == "hôm người đi ", "Space slip: the hook goes back in a sentence" + name, text);
                text = type("nguoif wddi \b");
                check(text == "người wddi ", "Space slip: Backspace puts both words back" + name, text);
                text = type("nguoif wddi \b\b");
                check(text == "người wddi", "Space slip: the Backspace after that deletes" + name, text);
            }
            const std::string name = mode == ngosen::Mode::Preedit ? " (preedit)" : "";
            std::string       text;
            Field             shell = makeField("ibus", true, "gedit");
            shell.relayedByShell    = true;
            shell.appNameCurrent    = true;
            for (const int keyMs : {30, 60, 120}) {
                for (const int late : {0, 20, 60}) {
                    const ngosen::test::AppQuirks quirks{
                        .reportDelayMs = late, .convertsDeleteOnReportedCopy = true, .reportsTextAtChange = true, .keepsLastEditPerTurn = true, .turnMs = 2};
                    const std::string pace = " through GNOME Shell, a key every " + std::to_string(keyMs) + " ms, reports " + std::to_string(late) + " ms late" + name;
                    text                   = typeGuessingInApp(shell, mode, "truowc sddi ", {.quirks = quirks, .keyMs = keyMs});
                    check(text == "trước đi " || (late > 0 && text == "truowc sddi "), "Space slip: fixed or left as typed" + pace, text);
                    text = typeGuessingInApp(shell, mode, "toi go phmi \b", {.quirks = quirks, .keyMs = keyMs});
                    check(text == (mode == ngosen::Mode::Preedit ? "toi gõ " : "toi gõ phmi") || (late > 0 && text == "toi gõ phím"),
                          "a fix is taken back or only the Space goes" + pace, text);
                    text = typeGuessingInApp(shell, mode, "nguoif wddi \b", {.quirks = quirks, .keyMs = keyMs});
                    check(text == "người wddi " || (late > 0 && (text == "người đi" || text == "người wddi" || text == "nguoif wddi")),
                          "Space slip: taken back or only the Space goes" + pace, text);
                }
            }
            text = typeGuessingInApp(makeField("ibus", true), mode, "toi go phmi \b", {.pageAt = 12, .pageShows = "toi an com "});
            check(text == "toi an com", "a fix is not taken back from text the app changed" + name, text);
        }
    }

    // LibreOffice behind GNOME Shell: it counts the preedit as text, reports nothing once that is committed, and leaves a
    // space at the end out of its text, so a deletion takes what is before that space.
    std::string typeInOffice(ngosen::Mode mode, const std::string& typed, int keyMs) {
        FakeLoop      loop;
        FakeResources resources;
        resources.mutableOptions().guessDiacritics = true;
        resources.mutableOptions().fixTypos        = true;
        Field office                               = makeField("ibus", true, "soffice");
        office.relayedByShell                      = true;
        office.appNameCurrent                      = true;
        auto                owned                  = std::make_unique<FakeHost>(loop, office);
        FakeHost*           host                   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        realMode = mode;
        std::string text;
        std::string shown;
        size_t      deletes = 0;
        size_t      commits = 0;
        const auto  report  = [&](std::string all) {
            if (isEndsWith(all, " "))
                all.pop_back();
            host->setSurrounding(all, static_cast<unsigned int>(ngosen::utf8::length(all)));
            state.surroundingUpdated();
        };
        const auto apply = [&] {
            const bool deleted = deletes < host->deletes().size();
            for (; deletes < host->deletes().size(); ++deletes) {
                text += std::exchange(shown, "");
                const bool spaceKept = isEndsWith(text, " ");
                text.resize(text.size() - (spaceKept ? 1 : 0));
                for (unsigned int i = 0; i < host->deletes()[deletes].second; ++i)
                    ngosen::utf8::eraseLastCodepoint(text);
                text += spaceKept ? " " : "";
                if (mode == ngosen::Mode::Sen)
                    report(text);
            }
            for (; commits < host->commits().size(); ++commits) {
                text += host->commits()[commits];
                shown.clear();
                if (mode == ngosen::Mode::Sen)
                    report(text);
            }
            if (deleted)
                report(text);
            if (shown != host->preedit()) {
                shown = host->preedit();
                if (!shown.empty())
                    report(text + shown);
            }
        };
        for (const char c : typed) {
            const bool taken = press(state, c == '\b' ? ngosen::key::BackSpace : static_cast<uint32_t>(c));
            apply();
            if (!taken && c == '\b')
                ngosen::utf8::eraseLastCodepoint(text);
            else if (!taken && c != '\b')
                text += c;
            if (!taken && mode == ngosen::Mode::Sen)
                report(text);
            for (int ms = 0; ms < keyMs; ++ms) {
                loop.pump(1);
                apply();
            }
        }
        loop.pump(200);
        apply();
        return text + shown;
    }

    void testFixesInOffice() {
        struct Case {
            const char* typed;
            const char* expected;
        };
        for (const auto mode : {ngosen::Mode::Sen, ngosen::Mode::Preedit})
            for (const int keyMs : {20, 60, 90}) {
                for (const auto& c :
                     {Case{"nguoif wddi ", "người đi "}, Case{"hoom nguoif wddi ", "hôm người đi "}, Case{"toi go phmi ", "toi gõ phím "}, Case{"toi go phmi \b", "toi gõ phmi"},
                      Case{"toi go phmi \b\ban ", "toi gõ phman "}, Case{"nguoif wddi \b", "người wddi "}, Case{"nguoif wddi \b\b", "người wddi"}, Case{"xin chaof \b", "xin chào"},
                      Case{"xin chaof \b\b", "xin chà"}, Case{"xin chaof \bs ", "xin cháo "}, Case{"xin chaof \b ban ", "xin chào ban "}, Case{"chaof \b", "chào"}}) {
                    const std::string text = typeInOffice(mode, c.typed, keyMs);
                    // Sen moved the tone key before the Space, which went to the app by itself and comes off alone.
                    const bool spaceAlone = mode == ngosen::Mode::Sen && isStartsWith(c.typed, "nguoif wddi \b");
                    check(spaceAlone ? isStartsWith("người đi", text) : text == c.expected,
                          std::string(mode == ngosen::Mode::Sen ? "Sen" : "preedit") + " in LibreOffice: \"" + std::string(c.typed) + "\", a key every " + std::to_string(keyMs) +
                              " ms",
                          text);
                }
            }
    }

    // Firefox reports an edit so late that a Space or Backspace typed meanwhile waits in the queue.
    void testFixesByQueuedKeys() {
        for (const int keyMs : {60, 90}) {
            for (const int late : {40, 80}) {
                const std::string             pace = ", a key every " + std::to_string(keyMs) + " ms, reports " + std::to_string(late) + " ms late";
                const ngosen::test::AppQuirks quirks{
                    .reportDelayMs = late, .convertsDeleteOnReportedCopy = true, .reportsTextAtChange = true, .keepsLastEditPerTurn = true, .turnMs = 2};
                Field firefox          = makeField("ibus", true, "firefox");
                firefox.relayedByShell = true;
                firefox.appNameCurrent = true;
                const auto  type       = [&](const std::string& typed) { return typeGuessingInApp(firefox, ngosen::Mode::Sen, typed, {.quirks = quirks, .keyMs = keyMs}); };
                std::string text       = type("truowc sddi ");
                check(text == "trước đi ", "queued Space: the tone key goes back" + pace, text);
                text = type("hoom nguoif wddi dau ");
                check(isStartsWith(text, "hôm người đi "), "queued Space: the hook goes back with more words after it" + pace, text);
                text = type("toi go phmi ");
                check(text == "toi gõ phím ", "queued Space: the word is fixed" + pace, text);
                text = type("toi go phmi \b");
                check(text == "toi gõ phmi", "queued Backspace: gives back the word fixed" + pace, text);
                text = type("nguoif wddi \b");
                check(text == "người wddi ", "queued Backspace: puts both words back" + pace, text);
                text = type("tieengs vieetj \b");
                check(text == "tiếng việt", "queued Backspace: deletes after a word left alone" + pace, text);
                text = type("toi go phmi \b\ban ");
                check(text == "toi gõ phman ", "queued Backspace: the letters after it stay after it" + pace, text);
                text = type("nguoif wddi \b\b");
                check(text == "người wddi", "queued Backspace: the next one deletes" + pace, text);
                text = type("toi go phmi \b\b\b\b");
                check(text == "toi gõ p", "queued Backspaces: each takes one letter" + pace, text);
                text = type("toi go phmi\n\b");
                check(text.find("phmi") == std::string::npos, "queued Backspace: a fix stays once Enter came after it" + pace, text);
            }
        }
    }

    // LibreOffice counts the preedit as text, so its report ends in the word before the word is committed.
    void testFixWithPreeditInReport() {
        realMode = ngosen::Mode::Preedit;
        FakeLoop      loop;
        FakeResources resources;
        resources.mutableOptions().guessDiacritics = true;
        resources.mutableOptions().fixTypos        = true;
        auto                owned                  = std::make_unique<FakeHost>(loop, makeField("ibus", true, "soffice"));
        FakeHost*           host                   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        for (const char c : std::string("toi go phmi ")) {
            press(state, static_cast<uint32_t>(c));
            std::string report;
            for (const std::string& commit : host->commits())
                report += commit;
            report += host->preedit();
            host->setSurrounding(report, static_cast<unsigned int>(ngosen::utf8::length(report)));
        }
        check(join(host->commits()) == "['toi ']['gõ ']['phím ']", "the last word is fixed where the report holds the preedit", join(host->commits()));
    }

    void testGuessAfterFieldShowsText();
    void testGuessProbeLearnsNothing();
    void testGuessKeepsEnglishWords();
    void testGuessKeepsPlainWordsAmongMarkedOnes();
    void testFixingDefaultsToTheStrongest();

    // Terminals report no text, yet fix words too, so Backspace must take a fix back there as well.
    void testTerminalTakesFixBack() {
        Field flagged    = makeField("wayland_v2", true, "kitty");
        flagged.terminal = true;
        const ngosen::test::AppQuirks                                              erases{.erasesOnDel = true, .reportsEmptyText = true};
        const std::vector<std::tuple<std::string, Field, ngosen::test::AppQuirks>> terminals = {
            {"kitty, Wayland", flagged, erases},
            {"kitty, X11", makeField("ibus", false, "GLFW_Application"), {.takesReleaseAsPress = true, .erasesOnDel = true}},
            {"Konsole", makeField("ibus", true, "konsole"), {.reportsEmptyText = true}}};
        for (const auto& [name, field, quirks] : terminals) {
            const GuessRun run{.quirks = quirks, .inTerminals = true};
            std::string    text = typeGuessingInApp(field, ngosen::Mode::Sen, "toi go phmi ", run);
            check(text == "toi gõ phím ", "terminal: a syllable typed wrong is fixed (" + name + ")", text);
            text = typeGuessingInApp(field, ngosen::Mode::Sen, "toi go phmi \b ", run);
            check(text == "toi gõ phmi ", "terminal: Backspace right after a fix brings back what was typed (" + name + ")", text);
            text = typeGuessingInApp(field, ngosen::Mode::Sen, "toi go phmi a\b\b ", run);
            check(text == "toi gõ phím ", "terminal: Backspace after another key only deletes (" + name + ")", text);
        }
        const GuessRun users{.quirks = erases, .fixStrength = 2, .guess = false, .fix = true, .wide = true, .inTerminals = true, .shippedTable = true};
        std::string    text = typeGuessingInApp(flagged, ngosen::Mode::Sen, "odc ", users);
        check(text == "doc ", "terminal: odc is fixed", text);
        text = typeGuessingInApp(flagged, ngosen::Mode::Sen, "odc \b ls ", users);
        check(text == "odc ls ", "terminal: odc taken back stays as typed", text);
        GuessRun slow = users;
        slow.keyMs    = 4000;
        text          = typeGuessingInApp(flagged, ngosen::Mode::Sen, "odc \b ", slow);
        check(text == "odc ", "terminal: a fix noticed after some seconds can be taken back", text);
        slow.keyMs = 6000;
        text       = typeGuessingInApp(flagged, ngosen::Mode::Sen, "odc \b ", slow);
        check(text == "doc ", "terminal: much later, Backspace only deletes, as a click may have moved the cursor", text);
        Field onGnome           = makeField("ibus", false, "Alacritty.desktop");
        onGnome.reportedProgram = "gnome-shell";
        GuessRun held           = users;
        held.quirks             = {.keyHoldMs = 30, .dropsForwardedHeldKey = true};
        text                    = typeGuessingInApp(onGnome, ngosen::Mode::Sen, "odc ", held);
        check(text == "doc ", "terminal on GNOME: odc is fixed", text);
        text = typeGuessingInApp(onGnome, ngosen::Mode::Sen, "odc \b ", held);
        check(text == "doc ", "terminal on GNOME: Backspace only deletes, as backspaces forwarded while it is held are lost", text);
        onGnome.reportedProgram.clear();
        onGnome.unnamedClient = true;
        text                  = typeGuessingInApp(onGnome, ngosen::Mode::Sen, "odc \b ", held);
        check(text == "doc ", "terminal on GNOME with an older fcitx5: Backspace only deletes", text);
        held.quirks.erasesOnDel = true;
        for (const char* app : {"org.gnome.Ptyxis", "org.kde.konsole.desktop", "kitty.desktop"}) {
            Field console          = makeField("ibus", false, app);
            console.relayedByShell = true;
            text                   = typeGuessingInApp(console, ngosen::Mode::Sen, "odc \b ", held);
            check(text == "odc ", std::string("terminal on GNOME that erases with DEL: Backspace takes the fix back, ") + app, text);
        }
        Field game         = makeField("xim", false, "java");
        game.newerKeysOnly = true;
        const GuessRun plays{.quirks = {.dropsOldKeyPresses = true, .erasesBeforeIme = true}, .inTerminals = true};
        text = typeGuessingInApp(game, ngosen::Mode::Sen, "toi go phmi \b ", plays);
        check(text == "toi gõ phím ", "minecraft: Backspace only deletes, as the game has already acted on it", text);
        bool     learned = false;
        GuessRun learns{.quirks = erases, .inTerminals = true, .learned = &learned};
        learns.quirks.showsEnter = true;
        text                     = typeGuessingInApp(flagged, ngosen::Mode::Sen, "phmi \nphmi \nphmi \nphmi ", learns);
        check(text == "phím \nphím \nphím \nphím ", "terminal: a fix left alone is made every time", text);
        text = typeGuessingInApp(flagged, ngosen::Mode::Sen, "phmi \b \nphmi \b \nphmi \b \nphmi ", learns);
        check(text == "phmi \nphmi \nphmi \nphmi ", "terminal: a word taken back again and again is no longer fixed", text);
    }

    // A key read as the tone key beside it is a typo fix, made with or without the Đoán dấu store.
    void testToneKeySlipFollowsFixing() {
        const Field editor = makeField("wayland", true);
        const Field xterm  = makeField("xim", false, "xterm");
        std::string text   = typeGuessingInApp(editor, ngosen::Mode::Sen, "huowang ", {.guess = false, .fix = true, .shippedTable = true});
        check(text == "hướng ", "Tone key slip: read while fixing typos", text);
        text = typeGuessingInApp(editor, ngosen::Mode::Sen, "huowang ", {.guess = false, .fix = false, .learn = false, .shippedTable = true});
        check(text == "huơ ang ", "Tone key slip: not read with Đoán dấu all off", text);
        text = typeGuessingInApp(xterm, ngosen::Mode::Sen, "huowang ", {.quirks = {.erasesOnDel = true}, .guess = false, .fix = true, .shippedTable = true});
        check(text == "huơ ang ", "Tone key slip: not read in a terminal Đoán dấu leaves alone", text);
        text = typeGuessingInApp(xterm, ngosen::Mode::Sen, "huowang ", {.quirks = {.erasesOnDel = true}, .guess = false, .fix = true, .inTerminals = true, .shippedTable = true});
        check(text == "hướng ", "Tone key slip: read in a terminal when asked to", text);
    }

    void testMisspellingBecomesTheWordMeant() {
        const Field    reports = makeField("wayland", true);
        const Field    silent  = makeField("wayland", false);
        const Field    xterm   = makeField("xim", false, "xterm");
        const GuessRun plain{.guess = false, .learn = false};
        for (const auto mode : {ngosen::Mode::Sen, ngosen::Mode::Preedit}) {
            const std::string name = mode == ngosen::Mode::Preedit ? " (preedit)" : "";
            for (const auto& [keys, want] : std::vector<std::pair<std::string, std::string>>{{"ddi choor ", "đi chỗ "},
                                                                                             {"cuax.", "của."},
                                                                                             {"choor\n", "chỗ\n"},
                                                                                             {"ddi choor \b.", "đi chổ."},
                                                                                             {"ddi choor \b ", "đi chổ "},
                                                                                             {"ddi. anh \b\b\b\bChoor ", "đi. Chỗ "},
                                                                                             {"anh ba \b\b\bNguyeern ", "anh Nguyeern "},
                                                                                             {"banhs nawngr ", "bánh nẳng "},
                                                                                             {"nix ", "nix "},
                                                                                             {"Owr ddaay. Owx ddaay ", "Ở đây. Ở đây "},
                                                                                             {"anh  Nguyeern ", "anh  Nguyeern "},
                                                                                             {"ddi \nChoor ", "đi \nChỗ "}}) {
                GuessRun run          = plain;
                run.quirks.showsEnter = true;
                const auto text       = typeGuessingInApp(reports, mode, keys, run);
                check(text == want, "Misspelling: " + keys + name, text);
            }
        }
        for (const auto mode : {ngosen::Mode::Sen, ngosen::Mode::Preedit}) {
            for (const auto& [shown, want] : std::vector<std::pair<std::string, std::string>>{{"anh ", "anh Nguyeern "}, {"đi. ", "đi. Nguyễn "}}) {
                GuessRun run    = plain;
                run.pageShows   = shown;
                const auto text = typeGuessingInApp(reports, mode, "Nguyeern ", run);
                check(text == want, "Misspelling: a capital after text the page shows: " + shown, text);
            }
        }
        std::string text = typeGuessingInApp(silent, ngosen::Mode::Sen, "choor ", plain);
        check(text == "chỗ ", "Misspelling: fixed where the field reports nothing", text);
        text = typeGuessingInApp(silent, ngosen::Mode::Sen, "anh  Nguyeern ", {.guess = false, .learn = false, .macrosOn = false});
        check(text == "anh  Nguyeern ", "Misspelling: a second space keeps the sentence going", text);
        for (const auto& [keys, want] : std::vector<std::pair<std::string, std::string>>{{"anh^ Nguyeern ", "anh Nguyeern "},
                                                                                         {"hello^ Nguyeern ", "hello Nguyeern "},
                                                                                         {"anh /foo Nguyeern ", "anh /foo Nguyeern "},
                                                                                         {"anh xy\b\bNguyeern ", "anh Nguyeern "}}) {
            text = typeGuessingInApp(silent, ngosen::Mode::Sen, keys, plain);
            check(text == want, "Misspelling: a name where the field reports nothing: " + keys, text);
        }
        GuessRun konsole                = plain;
        konsole.quirks.reportsEmptyText = true;
        text                            = typeGuessingInApp(reports, ngosen::Mode::Preedit, "anh xy\b\bNguyeern ", konsole);
        check(text == "anh Nguyeern ", "Misspelling: an empty report begins no sentence", text);
        for (const auto mode : {ngosen::Mode::Sen, ngosen::Mode::Preedit}) {
            text = typeGuessingInApp(reports, mode, "anh  Choor ", {.doubleSpace = true, .guess = false, .learn = false});
            check(text == "anh. Chỗ ", "Misspelling: the period two spaces make begins a sentence", text);
        }
        GuessRun terminal           = plain;
        terminal.quirks.erasesOnDel = true;
        text                        = typeGuessingInApp(xterm, ngosen::Mode::Sen, "choor ls.", terminal);
        check(text == "chỗ ls.", "Misspelling: Space fixes it in a terminal", text);
        Field password    = reports;
        password.password = true;
        text              = typeGuessingInApp(password, ngosen::Mode::Sen, "choor ", plain);
        check(text == "choor ", "Misspelling: a password stays as typed", text);
        GuessRun offMode       = plain;
        offMode.macrosWhileOff = true;
        text                   = typeGuessingInApp(reports, ngosen::Mode::Off, "choor ", offMode);
        check(text == "choor ", "Misspelling: English mode fixes nothing", text);
    }

    // The word that replaces a selection begins the sentence, whichever way the selection was made.
    void testMisspellingOverSelection() {
        for (const auto& [anchor, cursor] : std::vector<std::pair<size_t, size_t>>{{0, 5}, {5, 0}}) {
            realMode = ngosen::Mode::Sen;
            realtextLen.store(0);
            FakeLoop            loop;
            FakeResources       resources;
            auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("wayland", true), ngosen::test::AppQuirks{});
            auto*               app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            app->pageShowsCell("hello");
            app->select(anchor, cursor);
            loop.pump(50);
            for (const char key : std::string("Choor ")) {
                app->type(static_cast<uint32_t>(key));
                loop.pump(50);
            }
            loop.pump(1000);
            check(app->text() == "Chỗ ", "Misspelling: typed over a selection from " + std::to_string(anchor), app->text());
        }
    }

    void testSpaceFixGivenBackInWriter() {
        const Field field = makeField("dbus", true, "soffice");
        for (const auto& [keys, want] :
             std::vector<std::pair<std::string, std::string>>{{"ddi choor \b.", "đi chổ."}, {"dduowjcd \b ", "được "}, {"ban \bf ", "bàn "}, {"ddi choor \b\b\bas ", "đi cá "}}) {
            const std::string text = typeGuessingInApp(field, ngosen::Mode::Sen, keys, {.quirks = {.hidesSpaceAtEnd = true}, .guess = false, .learn = false, .keyMs = 300});
            check(text == want, "Writer: Backspace after Space: " + keys, text);
        }
    }

    // Space and Backspace leave the word as if neither was typed, however fast they come.
    void testReopenedWordGoesOnFromItsKeys() {
        Field silent                                  = makeField("dbus", false);
        silent.keyEventOrderFix                       = true;
        const std::vector<std::pair<Field, int>> apps = {{makeField("wayland", true), 0}, {makeField("wayland", true), 40}, {silent, 0}};
        for (const auto& [field, lagMs] : apps) {
            for (const auto mode : {ngosen::Mode::Sen, ngosen::Mode::Preedit}) {
                // Preedit takes a word back only from a field that shows it.
                if (mode == ngosen::Mode::Preedit && !field.surroundingText)
                    continue;
                for (const auto& [keys, want] : std::vector<std::pair<std::string, std::string>>{{"ddaay \bs ", "đấy "},
                                                                                                 {"nguoif \bw ", "người "},
                                                                                                 {"mungj \bwf ", "mừng "},
                                                                                                 {"down \bs ", "downs "},
                                                                                                 {"coongj \bws ", "cứng "},
                                                                                                 {"coongj \bw\b\b\ban ", "can "},
                                                                                                 {"ddee \bs ", "đế "}}) {
                    for (const int keyMs : {3, 20, 200}) {
                        // A field that still shows the text from before the Space gives no word back.
                        if (lagMs > keyMs)
                            continue;
                        // Backspaces this fast overtake the replacement in a field that reports nothing.
                        if (keyMs == 3 && !field.surroundingText && keys.find("\b\b") != std::string::npos)
                            continue;
                        const std::string text = typeGuessingInApp(field, mode, keys, {.quirks = {.lagMs = lagMs}, .guess = false, .learn = false, .keyMs = keyMs});
                        check(text == want,
                              "reopened word: " + keys + (mode == ngosen::Mode::Sen ? ", Sen" : ", Preedit") + (field.surroundingText ? ", reports" : "") + ", lag " +
                                  std::to_string(lagMs) + ", a key each " + std::to_string(keyMs) + " ms",
                              text);
                    }
                }
            }
        }
    }

    void testHornTakenBackIsNotFixed() {
        for (const auto mode : {ngosen::Mode::Sen, ngosen::Mode::Preedit}) {
            std::string text = typeGuessingInApp(makeField("wayland", true), mode, "cuwng coongww ", {.guess = false, .fix = true, .shippedTable = true});
            check(text == "cưng coongw ", "the second w keeps the letters, whatever was typed before", text);
            text = typeGuessingInApp(makeField("wayland", true), mode, "vui log1\b cho ", {.shippedTable = true, .shortFinals = true});
            check(text == "vui lòng cho ", "a word that kept its keys for a digit is still guessed", text);
        }
    }

    // Backspaces past more than one Space go back to a word whose keys are no longer known.
    void testWordErasedBackToGoesOn() {
        const auto type = [](const Field& field, ngosen::Mode mode, const std::string& keys, const ngosen::test::AppQuirks& quirks = {}, int keyMs = 50) {
            return typeGuessingInApp(field, mode, keys, {.quirks = quirks, .guess = false, .learn = false, .keyMs = keyMs});
        };
        const Field app   = makeField("wayland", true);
        const Field gnome = makeField("ibus", true);
        for (const auto mode : {ngosen::Mode::Sen, ngosen::Mode::Preedit}) {
            const std::string where = mode == ngosen::Mode::Sen ? ", Sen" : ", Preedit";
            for (const auto& [keys, want] : std::vector<std::pair<std::string, std::string>>{{"cung  \b\bw ", "cưng "},
                                                                                             {"dan  \b\bd ", "đan "},
                                                                                             {"cung  \b\bws ", "cứng "},
                                                                                             {"cung, \b\bw ", "cưng "},
                                                                                             {"tan ban\b\b\b\baf ", "tần "},
                                                                                             {"khacs oke\b\b\b\bj ", "khạc "},
                                                                                             {"cung  \b\bs ", "cúng "},
                                                                                             {"cung  \b\ban ", "cungan "},
                                                                                             {"hello  \b\bs ", "hellos "}}) {
                const std::string text = type(app, mode, keys);
                check(text == want, "word erased back to: " + keys + where, text);
            }
            // Keys faster than the reports must not delete by what the field showed before.
            for (const Field& field : {app, gnome}) {
                for (const int lagMs : {40, 60, 100}) {
                    const std::string text = type(field, mode, "toi cung an\b\b\b\bw ", {.lagMs = lagMs}, 20);
                    check(text == "toi cunw ", field.frontend + ": word erased back to, lag " + std::to_string(lagMs) + where, text);
                }
            }
            for (const std::string keys : {"cung  \b\bw ", "cung ban\b\b\b\bw "}) {
                const std::string text = type(gnome, mode, keys);
                check(text == "cưng ", "behind the IBus bridge, word erased back to: " + keys + where, text);
            }
            Field password    = app;
            password.password = true;
            std::string text  = type(password, mode, "cung  \b\bw ");
            check(text == "cungw ", "a password is left alone" + where, text);
        }
        const std::string text = type(makeField("wayland", false), ngosen::Mode::Sen, "cung  \b\bw ");
        check(text == "cungw ", "a field that reports nothing keeps the key", text);
    }

    // VS Code on GNOME Wayland reports typed letters again after the cursor, where the line holds none.
    void testNoTextKeptFromPassword() {
        realMode = ngosen::Mode::Sen;
        for (const bool password : {false, true}) {
            FakeLoop      loop;
            FakeResources resources;
            Field         field       = makeField("wayland", true);
            field.password            = password;
            auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, field, ngosen::test::AppQuirks{});
            auto*               app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            for (const char c : std::string("abc")) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(20);
            }
            check(ngosen::test::StateProbe::keepsReport(state) != password, password ? "a password's text is not kept" : "the text of another field is", "");
        }
    }

    void testWordErasedBackToBesideRepeatedLetters() {
        bool repeats    = true;
        bool skipsSteps = false;
        // \x01 clicks one to the right, \a selects everything, \v is Left, \f End, \n Right, at \t the editor adds an n after the cursor and at \r
        // Undo puts one back before the last letter.
        const auto type = [&repeats, &skipsSteps](const std::string& before, const std::string& after, const std::string& keys, int keyMs, const std::string& typedFirst = "",
                                                  size_t clickAt = 0) {
            realMode = ngosen::Mode::Sen;
            realtextLen.store(0);
            FakeLoop            loop;
            FakeResources       resources;
            auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("ibus", true, "com.microsoft.VSCode.desktop"),
                                                                                ngosen::test::AppQuirks{.repeatsTypedText = repeats, .skipsSomeRepeatSteps = skipsSteps});
            auto*               app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            app->pageInserts(before, after);
            loop.pump(100);
            if (!typedFirst.empty()) {
                for (const char c : typedFirst) {
                    app->type(static_cast<uint32_t>(c));
                    loop.pump(50);
                }
                app->moveCursor(clickAt);
                g_mouse_clicked.store(true);
                loop.pump(50);
            }
            for (const char c : keys) {
                if (c == '\a')
                    app->select(0, ngosen::utf8::length(app->text()));
                else if (c == '\v')
                    app->moveCursor(app->surrounding().cursor() - 1);
                else if (c == '\r')
                    app->pageInserts("", "n", 1);
                else if (c == '\x01') {
                    g_mouse_clicked.store(true);
                    app->moveCursor(app->surrounding().cursor() + 1);
                } else if (c == '\n')
                    app->type(ngosen::key::Right);
                else if (c == '\t')
                    app->pageInserts("", "n");
                else if (c == '\f')
                    app->moveCursor(ngosen::utf8::length(app->text()));
                else
                    app->type(c == '\b' ? uint32_t{ngosen::key::BackSpace} : static_cast<uint32_t>(c));
                loop.pump(keyMs);
            }
            loop.pump(300);
            g_mouse_clicked.store(false);
            return app->text();
        };
        for (const auto& [keyMs, skips] : std::vector<std::pair<int, bool>>{{20, false}, {60, false}, {200, false}, {60, true}}) {
            skipsSteps              = skips;
            const std::string where = ", a key each " + std::to_string(keyMs) + " ms" + (skips ? ", some steps left out" : "");
            for (const auto& [keys, want] : std::vector<std::pair<std::string, std::string>>{
                     {"banf b\b\bs ", "bán "}, {"tan b\b\ba ", "tân "}, {"dan t\b\bd ", "đan "}, {"cong  \b\bf ", "còng "}, {"vieet nam\b\b\b\bj ", "việt "}}) {
                std::string text = type("", "", keys, keyMs);
                check(text == want, "beside repeated letters: " + keys + where, text);
                text = type("toi ", "\nabc", keys, keyMs);
                check(text == "toi " + want + "\nabc", "beside repeated letters, a line below: " + keys + where, text);
            }
            std::string text = type("toi ", "abc", "ban b\b\bf", keyMs);
            check(text == "toi banfabc", "beside repeated letters, letters really after the cursor" + where, text);
            text = type("", "", "banf b\b\bs tan b\b\ba dan t\b\bd cong  \b\bf vieet nam\b\b\b\bj ", keyMs);
            check(text == "bán tân đan còng việt ", "beside repeated letters, one word after another" + where, text);
            text = type("", "", "vui \a\bban b\b\bf", keyMs);
            check(text == "bàn", "beside repeated letters, in a field cleared before" + where, text);
            // Moved into a word, once before just the letter typed; then back at the end.
            for (const auto& [keys, want] : std::vector<std::pair<std::string, std::string>>{{"xanh\v\v\v\vban b\b\bf", "banfxanh"},
                                                                                             {"xanh\vban h\b\bf", "xanbanfh"},
                                                                                             {"vui h\vban h\b\bf", "vui banfh"},
                                                                                             {"xanh\v\v\f ban b\b\bf", "xanh bàn"},
                                                                                             {"xanh\vo\f tan b\b\ba", "xanoh tân"}}) {
                text = type("", "", keys, keyMs);
                check(text == want, "beside repeated letters, moved by arrow keys to get " + want + where, text);
            }
            // Clicked at its end, the word is left alone: the deletion for the tone would be dropped.
            text = type("", "", "f", keyMs, "ban", 3);
            check(text == "banf", "beside repeated letters, after a click at the end of a word" + where, text);
            // The letters after the new place are the line's own.
            for (const auto& [first, after, at] : std::vector<std::tuple<std::string, std::string, size_t>>{{"vui ", " hanh", 5}, {"vui hanh", "", 4}}) {
                text = type("", after, "ban b\b\bf", keyMs, first, at);
                check(text == (after.empty() ? "vui banfhanh" : "vui  banfhanh"),
                      "beside repeated letters, after a click before " + (after.empty() ? "typed" : std::string("older")) + " letters" + where, text);
            }
        }
        repeats = skipsSteps = false;
        std::string text     = type("", "", "ban\t b\b\bf", 60);
        check(text == "banfn", "a letter an editor added after the cursor by itself", text);
        text = type("", "", "bann\r b\b\bf", 60);
        check(text == "banfnn", "a letter Undo put back after the cursor", text);
        // Delete, Right, Undo and Right again, as if the cursor came back by itself.
        text = type("ban ", "n", "\n\r\n\b\bf", 60);
        check(text == "banfn", "a letter Undo put back before the cursor went right", text);
        text = type("ban ", "n", "\n\r\x01\b\bf", 60);
        check(text == "banfn", "a letter Undo put back before a click went right", text);

        repeats = true;
        text    = type("", "", "b\vban n\t\b\bf", 60);
        check(text == "banfnb", "a letter an editor added inside a line that repeats", text);
    }

    // Backspaces after initial, then what happens in between, then keys.
    std::string goOnAfterErasing(ngosen::Mode mode, const std::string& initial, const std::string& keys, const ngosen::test::AppQuirks& quirks = {},
                                 const std::function<void(ngosen::test::FakeApp&, ngosen::TypingState&, FakeLoop&)>& between = {}, bool retone = true, int backspaces = 2,
                                 const char* charset = "Unicode") {
        realMode = mode;
        realtextLen.store(0);
        FakeLoop      loop;
        FakeResources resources;
        resources.mutableOptions().retoneSelection = retone;
        resources.mutableOptions().outputCharset   = charset;
        auto                owned                  = std::make_unique<ngosen::test::FakeApp>(loop, makeField("wayland", true), quirks);
        auto*               app                    = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        state.activate(mode, false);
        app->pageInserts(initial, "");
        loop.pump(150);
        const auto type = [&](uint32_t sym) {
            app->type(sym);
            loop.pump(55);
        };
        // Fast enough for the next key to come before a late report.
        for (int i = 0; i < backspaces; ++i) {
            app->type(ngosen::key::BackSpace);
            loop.pump(quirks.reportDelayMs > 0 ? 30 : 55);
        }
        if (between)
            between(*app, state, loop);
        if (quirks.reportDelayMs == 0)
            loop.pump(80);
        for (const char c : keys)
            type(static_cast<unsigned char>(c));
        loop.pump(300);
        g_mouse_clicked.store(false);
        return app->text();
    }

    void testOnlyTheWordErasedBackToGoesOn() {
        for (const auto mode : {ngosen::Mode::Sen, ngosen::Mode::Preedit}) {
            const std::string where = mode == ngosen::Mode::Sen ? ", Sen" : ", Preedit";
            std::string       text  = goOnAfterErasing(mode, "toi cung  ", "w ");
            check(text == "toi cưng ", "control: the word goes on" + where, text);
            text = goOnAfterErasing(mode, "hola  ", "w ", {}, [](ngosen::test::FakeApp& app, ngosen::TypingState&, FakeLoop&) { app.focusNewFieldWith("cung", 15); });
            check(text == "cungw ", "a word in another field is left alone" + where, text);
            text = goOnAfterErasing(mode, "nhanh cung  ", "w ", {.hidesCursorMoves = true}, [](ngosen::test::FakeApp& app, ngosen::TypingState&, FakeLoop&) {
                app.moveCursor(5);
                g_mouse_clicked.store(true);
            });
            check(text == "nhanhw  cung", "a click the app does not report" + where, text);
            text = goOnAfterErasing(mode, "toi cung  ", "w ", {.hidesSelectionEnd = true, .erasesOnPreedit = true},
                                    [](ngosen::test::FakeApp& app, ngosen::TypingState&, FakeLoop&) { app.suggest("!canada", true); });
            check(text == "toi cungw ", "text the app suggests after the cursor" + where, text);
            text = goOnAfterErasing(mode, "toi cu\u0300ng  ", "w ");
            check(text == "toi cu\u0300ngw ", "a word with combining marks" + where, text);
            for (const int afterMs : {0, 300}) {
                text = goOnAfterErasing(mode, "nhanh cung  ", "w ", {.erasesOnPreedit = true, .reportsTextAtChange = true},
                                        [afterMs](ngosen::test::FakeApp& app, ngosen::TypingState& state, FakeLoop& loop) {
                                            loop.pump(afterMs);
                                            if (afterMs > 0) {
                                                app.setReportDelay(200);
                                                app.moveCursor(5);
                                            }
                                            state.appReset();
                                        });
                check(text == (afterMs > 0 ? "nhanhw  cung" : "nhanh cưng "), "an app reset " + std::to_string(afterMs) + " ms after a Backspace" + where, text);
            }
            for (const std::string erased : {"\u2764\ufe0f", "\U0001f44d\U0001f3fd", "e\u1ab0"}) {
                text = goOnAfterErasing(mode, "toi cung " + erased, "w ", {.reportDelayMs = 45, .erasesMarksWithLetter = true, .reportsTextAtChange = true}, {}, true, 3);
                check(text == "toi cunw ", "one Backspace erases " + erased + where, text);
            }
            int showedPreedit = 0;
            text              = goOnAfterErasing(mode, "toi cung  ", "", {.ignoresSurroundingDel = true}, [&](ngosen::test::FakeApp& app, ngosen::TypingState&, FakeLoop& loop) {
                app.type(ngosen::test::WithCtrl | 'c');
                loop.pump(100);
                showedPreedit = app.sent().preedits;
            });
            check(text == "toi cung" && showedPreedit == 0, "a shortcut is not a letter of the word" + where, text + ", preedits " + std::to_string(showedPreedit));
            for (const auto& [word, key, left] :
                 std::vector<std::array<std::string, 3>>{{"bà", "a", "bàa"}, {"bá", "w", "báw"}, {"chó", "o", "chóo"}, {"cũng", "w", "cũngw"}, {"chòi", "w", "chời"}}) {
                text = goOnAfterErasing(mode, word + "  ", key + " ");
                check(text == left + " ", word + " then " + key + " keeps its marks" + where, text);
            }
            text = goOnAfterErasing(mode, "toi cung  ", "w ", {.textAfterCursor = "abc"});
            check(text == "toi cungw abc", "letters right after the cursor" + where, text);
            text = goOnAfterErasing(mode, "toi cung  ", "w ", {}, {}, true, 2, "VIQR");
            check(text == "toi cungw ", "a charset the field does not hold as Unicode" + where, text);
            text = goOnAfterErasing(mode, "café  ", "n ");
            check(text == "cafén ", "a letter after a word with marks keeps them" + where, text);
            text = goOnAfterErasing(mode, "toi cung  ", "s ", {}, {}, false);
            check(text == "toi cúng ", "a tone key with retoning off" + where, text);
            for (const auto& [initial, key, left] : std::vector<std::array<std::string, 3>>{{"/ban", "s", "/bans"},
                                                                                            {"/tmp/edit", "or", "/tmp/editor"},
                                                                                            {"/tmp/chòi", "w", "/tmp/chời"},
                                                                                            {"cd /usr/ban", "s", "cd /usr/bans"},
                                                                                            {"va/ban", "s", "va/bán"}}) {
                text = goOnAfterErasing(mode, initial + "  ", key + " ", {}, {}, false);
                check(text == left + " ", initial + " then " + key + " with retoning off" + where, text);
            }
        }
    }

    void testReopenedWordAfterFocusBounce() {
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("wayland", true), ngosen::test::AppQuirks{});
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        const auto type = [&](const std::string& keys) {
            for (const char key : keys) {
                app->type(key == '\b' ? uint32_t{ngosen::key::BackSpace} : static_cast<uint32_t>(key));
                loop.pump(50);
            }
        };
        type("ddaay ");
        app->leaveFocus(10);
        state.reset(true);
        loop.pump(50);
        type("\bs");
        loop.pump(1000);
        check(app->text() == "đấy", "reopened word: focus bounced after Space", app->text());
    }

    // The tone key changes the word at once, before the report that shows the key.
    void testWordReopenedInWriter() {
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("dbus", true, "soffice"), ngosen::test::AppQuirks{.hidesSpaceAtEnd = true});
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        for (const uint32_t key : {uint32_t{'b'}, uint32_t{'a'}, uint32_t{'n'}, uint32_t{' '}, uint32_t{ngosen::key::BackSpace}}) {
            app->type(key);
            loop.pump(50);
        }
        app->setReportDelay(10000);
        app->type('f');
        loop.pump(50);
        check(app->text() == "bàn", "Writer: a tone after Backspace over the space", app->text());
    }

    // Types keys at 50 ms, the last one with the reports held up for delayMs, and runs then before a Backspace.
    std::string backspaceAfterLateReport(const Field& field, const std::string& keys, int delayMs, const std::function<void(ngosen::test::FakeApp&, FakeLoop&)>& then) {
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, field, ngosen::test::AppQuirks{.reportsTextAtChange = true});
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        for (size_t i = 0; i < keys.size(); ++i) {
            if (i + 1 == keys.size())
                app->setReportDelay(delayMs);
            app->type(static_cast<uint32_t>(keys[i]));
            loop.pump(50);
        }
        app->type(' ');
        then(*app, loop);
        app->type(ngosen::key::BackSpace);
        loop.pump(2000);
        return app->text();
    }

    // The field waits for the page's report before the fix, so the fix goes out long after Space.
    void testMisspellingGivenBackAfterSlowPage() {
        const std::string text = backspaceAfterLateReport(makeField("fcitx4", true, "firefox"), "ddi choor", 400, [](auto& app, auto& loop) {
            loop.pump(355);
            check(app.text() == "đi chỗ ", "Misspelling: fixed once a slow page reports", app.text());
        });
        check(text == "đi chổ", "Misspelling: given back after a slow page", text);
    }

    void testClickAfterSlowPageGivesNothingBack() {
        const auto elsewhere = [](const std::string& how, const std::function<void(ngosen::test::FakeApp&)>& move, const std::string& want, int fixReportMs) {
            const std::string text = backspaceAfterLateReport(makeField("fcitx4", true, "firefox"), "ddi choor", 400, [&](auto& app, auto& loop) {
                loop.pump(340);
                app.setReportDelay(fixReportMs);
                loop.pump(20);
                check(app.text() == "đi chỗ ", "Misspelling: fixed before the cursor moves", app.text());
                app.setReportDelay(0);
                move(app);
                loop.pump(20);
            });
            check(text == want, "Misspelling: Backspace behind the same misspelling, " + how, text);
        };
        elsewhere("after a click", [](auto& app) { app.pageShowsCell("đây chổ"); }, "đây ch", 400);
        elsewhere("after a click behind an identical line", [](auto& app) { app.pageShowsCell("đi chổ"); }, "đi ch", 5);
        elsewhere("in another field with the same text", [](auto& app) { app.focusNewFieldWith("đi chổ", 10); }, "đi ch", 400);
    }

    // Focus that leaves during the wait drops the fix, so there is nothing to give back.
    void testNothingGivenBackForDroppedFix() {
        const std::string text = backspaceAfterLateReport(makeField("fcitx4", true, "firefox"), "ddi choor", 745, [](auto& app, auto& loop) {
            loop.pump(680);
            app.leaveFocus(90);
            loop.pump(93);
        });
        check(text == "đi ch", "Misspelling: Backspace after focus left during the wait", text);
    }

    // Calc has the name of Writer but reports the space, sometimes late.
    void testLateReportIsNoHiddenSpace() {
        const Field field = makeField("dbus", true, "soffice");
        for (const auto& [before, waited] : std::vector<std::pair<std::string, int>>{{"", 705}, {"", 1100}, {"anh ", 1100}}) {
            const std::string text = backspaceAfterLateReport(field, before + "dduowjcd", 2000, [&](auto& /*app*/, auto& loop) { loop.pump(waited); });
            check(text == before + "được", "Calc: Backspace on a late report: " + before, text);
        }
    }

    // The report of a letter typed before the fix can come after it, and lacks the space as well.
    void testOldReportAfterFixIsNoHiddenSpace() {
        struct Run {
            std::string before;
            int         delayMs;
            int         gapMs;    // between the last two letters
            int         waitedMs; // from Space to Backspace
        };
        for (const Run& run : {Run{"", 1000, 100, 860}, Run{"", 1250, 100, 1110}, Run{"anh ", 1500, 500, 1010}}) {
            realMode = ngosen::Mode::Sen;
            realtextLen.store(0);
            FakeLoop            loop;
            FakeResources       resources;
            auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("dbus", true, "soffice"), ngosen::test::AppQuirks{.reportsTextAtChange = true});
            auto*               app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            for (const char key : run.before + "dduowj") {
                app->type(static_cast<uint32_t>(key));
                loop.pump(50);
            }
            app->setReportDelay(run.delayMs);
            app->type('c');
            loop.pump(run.gapMs);
            app->type('d');
            loop.pump(50);
            app->type(' ');
            loop.pump(run.waitedMs);
            const std::string reported = app->surrounding().text();
            check(app->text() == run.before + "được " && reported == run.before + "được", "Calc: an old report after the fix", app->text() + "/" + reported);
            app->type(ngosen::key::BackSpace);
            loop.pump(3000);
            check(app->text() == run.before + "được", "Calc: Backspace on an old report: " + run.before, app->text());
        }
    }

    // Calc can report the deletion before the commit that follows it.
    void testReportOfDeletionAloneIsNoHiddenSpace() {
        for (const int waited : {100, 300}) {
            const std::string text = backspaceAfterLateReport(makeField("dbus", true, "soffice"), "dduowjcd", 0, [&](auto& app, auto& loop) {
                app.freeze("được", 4);
                loop.pump(waited);
            });
            check(text == "được", "Calc: Backspace on a report of the deletion alone after " + std::to_string(waited) + " ms", text);
        }
    }

    // A click can put the cursor after the same word in another sentence, which Writer reports alone.
    void testSameWordElsewhereIsNotReopenedInWriter() {
        for (const auto& [keys, shown, want] : std::vector<std::tuple<std::string, std::string, std::string>>{{"ban", "other ban", "banf"}, {"choor", "other chỗ", "chỗf"}}) {
            backspaceAfterLateReport(makeField("dbus", true, "soffice"), keys, 0, [&, shown = shown, want = want](auto& app, auto& loop) {
                loop.pump(300);
                app.freeze(shown, static_cast<unsigned>(ngosen::utf8::length(shown)));
                app.type(ngosen::key::BackSpace);
                loop.pump(50);
                app.type('f');
                loop.pump(50);
                check(app.text() == want, "Writer: a tone after the same word elsewhere: " + shown, app.text());
            });
        }
    }

    // Another cell can hold the same text as the one just typed in.
    void testCellWithSameTextHidesNoSpace() {
        const Field field = makeField("dbus", true, "soffice");
        std::string text  = backspaceAfterLateReport(field, "ddi choor", 0, [](auto& app, auto& loop) {
            app.freeze("đi chổ", 6);
            loop.pump(300);
            app.unfreeze();
            app.pageShowsCell("đi chỗ");
            loop.pump(50);
        });
        check(text == "đi ch", "Calc: Backspace in another cell with the same text", text);

        // One word in a cell: no space at its end was ever reported.
        text = backspaceAfterLateReport(field, "choor", 0, [](auto& app, auto& loop) {
            app.freeze("chổ", 3);
            loop.pump(100);
            app.unfreeze();
            app.focusNewFieldWith("chỗ", 10);
            loop.pump(300);
        });
        check(text == "ch", "Calc: Backspace in a newly focused cell with the same text", text);
    }

    void testMisspellingLeavesOwnWordsWithoutGuessing() {
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        const std::filesystem::path dir = learnedFile() + ".own-words";
        std::filesystem::create_directories(dir);
        std::ofstream(dir / "my-words") << "ngosen-my-words 1\nnguyển\n";
        FakeLoop      loop;
        FakeResources resources;
        auto&         options   = resources.mutableOptions();
        options.guessDiacritics = options.fixTypos = options.learnDiacritics = false;
        resources.learnDiacriticsInto((dir / "learned").string());
        const ngosen::UniqueCPtr<char> error(DiacriticsLoadMine(resources.ownWords()));
        auto                           owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("wayland", true), ngosen::test::AppQuirks{});
        auto*                          app   = owned.get();
        ngosen::TypingState            state(&resources, std::move(owned));
        app->attach(&state);
        for (const char key : std::string("nguyeern choor ")) {
            app->type(static_cast<uint32_t>(key));
            loop.pump(50);
        }
        loop.pump(1000);
        std::filesystem::remove_all(dir);
        // The spelling list lacks the word, so its keys come back, as they would without the fix.
        check(!error && app->text() == "nguyeern chỗ ", "Misspelling: the user's own words stay with guessing off", app->text());
    }

    // The shipped table reads frong after đã as trông, whose marks only Đoán dấu may add.
    void testTypoFixAddsNoMarks() {
        for (const auto& [keys, want] :
             std::vector<std::pair<std::string, std::string>>{{"ddax frong ", "đã frong "}, {"da frong ", "da trong "}, {"frong ", "trong "}, {"nhinf hco.", "nhìn cho."}}) {
            const auto text =
                typeGuessingInApp(makeField("wayland", true), ngosen::Mode::Sen, keys, {.fixStrength = 2, .guess = false, .fix = true, .wide = true, .shippedTable = true});
            check(text == want, "Typo fix: no marks the keys did not type: " + keys, text);
        }
    }

    // Wide fixing leaves a word that only lacks its tone, so a tone key typed after the Space still marks it.
    void testWideFixingLeavesToneless() {
        const Field editor = makeField("wayland", true);
        std::string text   = typeGuessingInApp(editor, ngosen::Mode::Sen, "hieeu rooif ", {.guess = false, .fix = true, .wide = true, .shippedTable = true});
        check(text == "hiểu rồi ", "Wide fixing: a tone typed after the Space still marks the word", text);
        text = typeGuessingInApp(editor, ngosen::Mode::Sen, "hieeu rooi ", {.guess = false, .fix = true, .wide = true, .shippedTable = true});
        check(text == "hieeu rooi ", "Wide fixing: a word that only lacks its tone stays", text);
    }

    // Backspace right after a key moved at once puts it back, and the word it starts stays as typed.
    void testPutBackWordStaysUnderWideFixing() {
        const Field editor = makeField("wayland", true);
        std::string text   = typeGuessingInApp(editor, ngosen::Mode::Sen, "truowc s\bddi ", {.guess = false, .fix = true, .wide = true, .shippedTable = true});
        check(text == "truowc sddi ", "Wide fixing: a word begun by a key put back stays as typed", text);
    }

    // Words of chat that no word list knows stay as typed, even with wide fixing at its strongest.
    void testChatWordsStay() {
        const Field editor = makeField("wayland", true);
        std::string text   = typeGuessingInApp(editor, ngosen::Mode::Sen, "roi ddm onl miaj ", {.fixStrength = 2, .guess = false, .fix = true, .wide = true, .shippedTable = true});
        check(text == "roi đm onl mịa ", "Chat words: wide fixing leaves them as typed", text);
        text = typeGuessingInApp(editor, ngosen::Mode::Sen, "roi nta ", {.fixStrength = 2, .guess = false, .fix = true, .wide = true, .shippedTable = true});
        check(text == "roi nta ", "Chat words: an abbreviation left unexpanded stays", text);
    }

    void testDiacriticGuess() {
        const Field reports = makeField("wayland", true);
        std::string text    = typeGuessing(reports, "toi go phim ");
        check(text == "toi gõ phím ", "Đoán dấu: words typed without marks get them", text);
        text = typeGuessing(reports, "ta ban phim.");
        check(text == "ta bàn phím.", "Đoán dấu: an earlier word changes where the field shows it", text);
        text = typeGuessing(makeField("wayland", false), "ta ban phim.");
        check(text == "ta bạn phím.", "Đoán dấu: only the last word changes where the field shows nothing", text);
        text = typeGuessing(makeField("xim", false), "toi go phim ");
        check(text == "toi go phim ", "Đoán dấu: off by default in an XIM app, which reports no text", text);
        Field terminal    = reports;
        terminal.terminal = true;
        text              = typeGuessing(terminal, "toi go phim ");
        check(text == "toi go phim ", "Đoán dấu: off by default in a terminal", text);
        const Field konsole = makeField("wayland", true, "org.kde.konsole");
        text                = typeGuessing(konsole, "toi go phim ");
        check(text == "toi go phim ", "Đoán dấu: off by default in a terminal that sets no terminal flag", text);
        text = typeGuessing(makeField("dbus", false, "xfce4-terminal"), "toi go phim ");
        check(text == "toi go phim ", "Đoán dấu: off by default in xfce4-terminal, whose flags match a GTK editor", text);
        text = typeGuessing(konsole, "toi go phim ", true, true);
        check(text == "toi gõ phím ", "Đoán dấu: in a terminal when asked to", text);
        text = typeGuessing(makeField("wayland", true, "code"), "toi go phim ");
        check(text == "toi gõ phím ", "Đoán dấu: on in an editor that may hold a terminal", text);
        text = typeGuessing(makeField("ibus", true), "toi go phim ");
        check(text == "toi gõ phím ", "Đoán dấu: on in a field whose text comes late", text);
        text = typeGuessing(reports, "toi go phim ", false);
        check(text == "toi go phim ", "Đoán dấu: off by default", text);
        Field password    = reports;
        password.password = true;
        text              = typeGuessing(password, "toi go phim ");
        check(text == "toi go phim ", "Đoán dấu: never in a password field", text);

        realMode = ngosen::Mode::Preedit;
        FakeLoop      loop;
        FakeResources resources;
        resources.mutableOptions().guessDiacritics = true;
        resources.mutableOptions().fixTypos        = true;
        auto                owned                  = std::make_unique<FakeHost>(loop, makeField("wayland", false));
        FakeHost*           host                   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        for (char c : std::string("toi go phim "))
            press(state, static_cast<uint32_t>(c));
        check(join(host->commits()) == "['toi ']['gõ ']['phím ']", "Đoán dấu: the preedit commits each word with its marks", join(host->commits()));
        const auto preedit = ngosen::Mode::Preedit;
        text               = typeGuessingInApp(reports, preedit, "ta ban phim.");
        check(text == "ta bàn phím.", "Đoán dấu: the preedit changes an earlier word where the field shows it", text);
        text = typeGuessingInApp(makeField("wayland", false), preedit, "ta ban phim.");
        check(text == "ta bạn phím.", "Đoán dấu: the preedit changes only the last word where the field shows nothing", text);
        text = typeGuessingInApp(reports, ngosen::Mode::Sen, "ta ban phim.", {.pageAt = 7, .pageShows = "ta bam "});
        check(text == "ta bam phim.", "Đoán dấu: an earlier word the page changed stays as the page left it", text);
        text = typeGuessingInApp(reports, preedit, "ta ban phim.", {.pageAt = 7, .pageShows = "ta bam "});
        check(text == "ta bam phim.", "Đoán dấu: the preedit leaves an earlier word the page changed", text);
        for (const auto mode : {ngosen::Mode::Sen, preedit}) {
            const std::string name = mode == preedit ? " (preedit)" : "";
            text                   = typeGuessingInApp(reports, mode, "ta ban phimsc \b");
            check(text == "ta bàn phím", "Đoán dấu: Backspace after a change to an earlier word takes only the space" + name, text);
            text = typeGuessingInApp(reports, mode, "ta ban phim\n", {.quirks = {.showsEnter = true}});
            check(text == "ta bàn phím\n", "Đoán dấu: Enter right after the last word sends it after the guess" + name, text);
        }
        Field gtk3Dbus            = makeField("dbus", true);
        gtk3Dbus.keyEventOrderFix = true;
        text                      = typeGuessingInApp(gtk3Dbus, ngosen::Mode::Sen, "ta ban phim\n", {.quirks = {.commitLagMs = 5, .showsEnter = true}});
        check(text == "ta bàn phím\n", "Đoán dấu: Enter after the guess waits for a commit the app applies late", text);
        text = typeGuessingInApp(reports, ngosen::Mode::Sen, "khoong xy xo\b\b\b\bban ");
        check(text == "không xban ", "Đoán dấu: letters typed after Backspace into a word stay as typed", text);
        text = typeGuessingInApp(reports, ngosen::Mode::Sen, "khoong xy xo\b\b\b\bgoz phim ");
        check(text == "không xgoz phim ", "Đoán dấu: a later word leaves letters joined to an earlier word as typed", text);
        text = typeGuessingInApp(reports, ngosen::Mode::Sen, "xas xo\b\b\bban ", {.charset = "Unicode tổ hợp"});
        check(text == "xa\u0301ban ", "Đoán dấu: letters joined to a decomposed mark stay as typed", text);
        text = typeGuessingInApp(reports, ngosen::Mode::Sen, "toi ", {.pageAt = 3, .pageShows = "XYZ"});
        check(text == "XYZ ", "Đoán dấu: a word the page replaced stays as the page left it", text);
        text = typeGuessingInApp(makeField("ibus", true, "konsole"), ngosen::Mode::Sen, "toi go phim ", {.quirks = {.reportsEmptyText = true}});
        check(text == "toi go phim ", "Đoán dấu: off by default in Konsole over IBus", text);
        for (const auto mode : {ngosen::Mode::Sen, preedit}) {
            text = typeGuessingInApp(makeField("ibus", true), mode, "toi go phim ", {.quirks = {.reportsTextOnceFilled = true}});
            check(text == "toi gõ phím ", std::string("Đoán dấu: the first word in an empty field that reports text once filled") + (mode == preedit ? " (preedit)" : ""), text);
        }
        text = typeGuessingInApp(reports, ngosen::Mode::Sen, "ta ban phim.", {.quirks = {.reportsEmptyText = true}});
        check(text == "ta bạn phím.", "Đoán dấu: a field that reports no text changes only the last word", text);
        Field address = reports;
        address.url   = true;
        text          = typeGuessingInApp(address, preedit, "ban phim.ab ", {.quirks = {.reportDelayMs = 60, .lagMs = 40}, .keyMs = 5});
        check(text == "ban phím.ab ", "Đoán dấu: a lagging field keeps earlier words, and keys typed after stay in order", text);
        text = typeGuessingInApp(reports, ngosen::Mode::Sen, "ta ban  ta phim.", {.doubleSpace = true});
        check(text == "ta bạn. ta phím.", "Đoán dấu: words after a double space still get their marks", text);
        text = typeGuessingInApp(reports, ngosen::Mode::Sen, "toi ", {.pageAt = 3, .suggests = "XYZ"});
        check(text == "toi ", "Đoán dấu: a word with a selected suggestion after it stays as typed", text);
        text = typeGuessingInApp(address, preedit, "ta ban phim.~abc ", {.quirks = {.keyStepMs = 30}});
        check(text == "ta bàn phím.abc ", "Đoán dấu: a key typed while the preedit changes an earlier word is typed once", text);
        for (const auto mode : {ngosen::Mode::Sen, preedit}) {
            const std::string name = mode == preedit ? " (preedit)" : "";
            text                   = typeGuessingInApp(reports, mode, "toi go phmi ");
            check(text == "toi gõ phím ", "Đoán dấu: a syllable typed wrong is fixed" + name, text);
            text = typeGuessingInApp(reports, mode, "toi go phmi \b ");
            check(text == "toi gõ phmi ", "Đoán dấu: Backspace right after a fix brings back what was typed" + name, text);
            text = typeGuessingInApp(makeField("wayland", false), mode, "toi go phmi \b ");
            check(text == "toi gõ phím ", "Đoán dấu: Backspace after a fix in a field that shows nothing only deletes" + name, text);
            text = typeGuessingInApp(reports, mode, "toi go phmi2 \b ");
            check(text == "toi gõ phmi2 ", "Đoán dấu: Backspace after a fixed word with a digit brings back what was typed" + name, text);
            text = typeGuessingInApp(reports, mode, "a >= b, >= x>=y (>= ", {.macros = {{">=", "≥"}}});
            check(text == "a ≥ b, ≥ x>=y (≥ ", "macro: a key of symbols is replaced once Space ends it" + name, text);
            if (mode == preedit) {
                text = typeGuessingInApp(reports, mode, "toi go abc\t\b ", {.macros = {{"abc", "phim12"}}});
                check(text == "toi gõ phím1 ", "Đoán dấu: Backspace after a macro ending in digits deletes a digit", text);
                text = typeGuessingInApp(reports, mode, "toi go abc\t\b ", {.macros = {{"abc", "phim12."}}});
                check(text == "toi gõ phím12 ", "Đoán dấu: Backspace after a macro ending in punctuation keeps its marks", text);
            }
            text = typeGuessingInApp(reports, mode, "mguoifw ");
            check(text == "người ", "Đoán dấu: a word one slip from the keys of another is fixed" + name, text);
            text = typeGuessingInApp(reports, mode, "anh go mac hoai ", {.guess = false, .fix = true, .shippedTable = true});
            check(text == "anh go mac hoai ", "Fixing typos alone adds no marks" + name, text);
            text = typeGuessingInApp(reports, mode, "toi go phmi ", {.guess = false, .fix = true});
            check(text == "toi go phim ", "Fixing typos alone fixes a slip without adding marks" + name, text);
            text = typeGuessingInApp(reports, mode, "mguoifw ", {.guess = false, .fix = true});
            check(text == "người ", "Fixing typos alone keeps the marks the keys typed" + name, text);
            text = typeGuessingInApp(reports, mode, "toi go phmi \b ", {.guess = false, .fix = true});
            check(text == "toi go phmi ", "Fixing typos alone: Backspace right after a fix brings back what was typed" + name, text);
            bool learnedAlone = false;
            text              = typeGuessingInApp(reports, mode, "tooi gox phmi ddi. ", {.guess = false, .fix = false, .learned = &learnedAlone});
            check(text == "tôi gõ phmi đi. ", "Learning alone changes no word" + name, text);
            check(learnedAlone, "Learning alone learns the words typed with marks" + name, "nothing");
            typeGuessingInApp(reports, mode, "tooi gox ddi. ", {.guess = false, .fix = false, .learn = false, .learned = &learnedAlone});
            check(!learnedAlone, "With guessing and learning off nothing is learned" + name, "learned");
            // The shipped table takes mary for the name; Telex alone gives mảy.
            text = typeGuessingInApp(reports, mode, "mary ", {.guess = false, .fix = false, .learned = &learnedAlone, .shippedTable = true});
            check(text == "mảy ", "Learning alone keeps a word as Telex made it" + name, text);
            text = typeGuessingInApp(reports, mode, "cvaif \b\b\b\b\b\bcais cvaif \b\b\b\b\b\bcais cvaif ", {.guess = false, .fix = false, .learned = &learnedAlone});
            check(text == "cái cái cvaif ", "Learning alone corrects no word typed over" + name, text);
            text = typeGuessingInApp(reports, mode, "hoom nay laf rhyws ", {.wide = true, .shippedTable = true});
            check(text == "hôm nay là thứ ", "Đoán dấu: wide fixing fixes a word with two keys slipped" + name, text);
            text = typeGuessingInApp(reports, mode, "hoom nay laf rhyws ", {.shippedTable = true});
            check(text == "hôm nay là rhyws ", "Đoán dấu: without wide fixing that word stays as typed" + name, text);
            text = typeGuessingInApp(reports, mode, "mguoifw \b ");
            check(text == "mguoifw ", "Đoán dấu: Backspace right after such a fix brings back what was typed" + name, text);
            text = typeGuessingInApp(reports, mode, "truowc sddi ");
            check(text == "trước đi ", "Space slip: a tone key typed after the Space goes back once the next word ends" + name, text);
            text = typeGuessingInApp(reports, mode, "nguoif wddi ");
            check(text == "người đi ", "Space slip: a hook typed after the Space goes back once the next word ends" + name, text);
            text = typeGuessingInApp(reports, mode, "nguoif wddi \b");
            check(text == "người wddi ", "Space slip: Backspace right after puts both words back as typed" + name, text);
            text = typeGuessingInApp(reports, mode, "nguoif wddi \b\b");
            check(text == "người wddi", "Space slip: the Backspace after that one deletes" + name, text);
            text = typeGuessingInApp(reports, mode, "truowc sddi \x7f\b");
            check(text == "trước đi", "Space slip: Backspace after another key keeps the move" + name, text);
            text = typeGuessingInApp(makeField("ibus", true), mode, "hoom truowc sddi ", {.fixStrength = 2, .wide = true, .shippedTable = true});
            check(text == "hôm trước đi ", "Space slip: a field that reports its text late keeps the single-word fix" + name, text);
            text = typeGuessingInApp(makeField("wayland", false), mode, "truowc sddi ");
            check(text == "truowc sddi ", "Space slip: a field that shows nothing keeps the words as typed" + name, text);
            text = typeGuessingInApp(reports, mode, "hoom nguoif w\bddi.", {.fixStrength = 2, .wide = true, .freeMarking = false, .shippedTable = true});
            check(text == "hôm nguoif wddi.", "Space slip: Backspace puts back the words as the field shows them" + name, text);
            bool learnedAround = false;
            typeGuessingInApp(reports, mode, "hoom truowc sddi.", {.learned = &learnedAround});
            check(learnedAround, "Space slip: a key that ends the sentence still learns the words around" + name, "nothing learned");
            text = typeGuessingInApp(makeField("dbus", true), mode, "hoom truowc sddi\n", {.quirks = {.showsEnter = true}, .fixStrength = 2, .wide = true, .shippedTable = true});
            check(text == "hôm trước đi\n", "Space slip: Enter leaves the last word to its own fix" + name, text);
            if (mode == ngosen::Mode::Preedit) {
                text = typeGuessingInApp(reports, mode, "hoom truowc sddi\t", {.fixStrength = 2, .wide = true, .shippedTable = true});
                check(isStartsWith(text, "hôm trước đi"), "Space slip: Tab leaves the last word to its own fix" + name, text);
            }
            text = typeGuessingInApp(reports, mode, "dduowc j", {.shorthand = true, .shippedTable = true});
            check(text == "được ", "Space slip: a tone key no chat abbreviation starts with goes back at once" + name, text);
            text = typeGuessingInApp(reports, mode, "truowc s", {.shorthand = true, .shippedTable = true});
            check(text == (mode == ngosen::Mode::Preedit ? "truowc " : "truowc s"), "Space slip: a key a chat abbreviation starts with waits" + name, text);
            for (const auto& [field, typed, want] : {std::tuple{reports, "truowc sao ", "trước sao "}, std::tuple{reports, "hieeu rooif ", "hiểu rồi "},
                                                     std::tuple{makeField("dbus", true), "hieeu rooif ", "hiểu rồi "}}) {
                text = typeGuessingInApp(field, mode, typed, {.shorthand = true, .shippedTable = true});
                check(text == want, std::string("Space slip: a key that starts a word is shared with the word left wrong: ") + typed + field.frontend + name, text);
            }
            text = typeGuessingInApp(reports, mode, "truowc s");
            check(text == "trước ", "Space slip: a tone key after the Space goes back at once" + name, text);
            text = typeGuessingInApp(reports, mode, "truowc s\bddi ");
            check(text == "truowc sddi ", "Space slip: Backspace after moving at once puts the key back" + name, text);
            text = typeGuessingInApp(reports, mode, "vieej c");
            check(text == "việc ", "Space slip: a final consonant after the Space goes back at once" + name, text);
            text = typeGuessingInApp(reports, mode, "truowc sddi ");
            check(text == "trước đi ", "Space slip: moving at once ends as the next word does" + name, text);
            text = typeGuessingInApp(reports, mode, "truowc sao ", {.pageShows = "prefix"});
            check(text == "prefixtruowc sao ", "Space slip: a key stays after the end of a longer word" + name, text);
            text = typeGuessingInApp(makeField("wayland", true), mode, "truowc s~\b", {.quirks = {.lagMs = 15}});
            check(text == (mode == ngosen::Mode::Preedit ? "trước" : "truowc s"), "Space slip: Backspace before a slow field shows the move puts the key back" + name, text);
            text = typeGuessingInApp(makeField("wayland", true, "chromium"), mode, "truowc s",
                                     {.quirks = {.keepsOwnText = true, .backspacesShowInReport = true, .textAfterCursor = "\u200b"}});
            check(text == (mode == ngosen::Mode::Preedit ? "truowc " : "truowc s"), "Space slip: a cell that keeps its own text keeps the key" + name, text);
            text = typeGuessingInApp(makeField("wayland", true, "chromium"), mode, "truowc s", {.quirks = {.keepsOwnText = true}});
            check(text == (mode == ngosen::Mode::Preedit ? "truowc " : "truowc s"), "Space slip: a page that may keep its own text keeps the key" + name, text);
            text = typeGuessingInApp(makeField("wayland", true), mode, "truowc s~\b", {.quirks = {.lagMs = 15, .convertsDeleteOnReportedCopy = true}});
            check(text == (mode == ngosen::Mode::Preedit ? "trước" : "truowc s"), "Space slip: Backspace before a field that counts on its copy shows the move" + name, text);
            text = typeGuessingInApp(reports, mode, "truowc s\b", {.pageAt = 8, .pageShows = "prefixtruowc "});
            check(text == "prefixtruowc", "Space slip: Backspace after the page changed the text deletes" + name, text);
            text = typeGuessingInApp(makeField("wayland", true), mode, "truowc s\b", {.quirks = {.resetsAfterCommit = true}, .keyMs = 300});
            check(text == (mode == ngosen::Mode::Preedit ? "truowc " : "truowc s"), "Space slip: Backspace puts the key back after the app resets" + name, text);
            text = typeGuessingInApp(makeField("dbus", true, "firefox"), mode, "truowc s~\n", {.quirks = {.lagMs = 15, .showsEnter = true}});
            check(text == "truowc s\n", "Space slip: no move at once where Enter can reach the app first" + name, text);
            text = typeGuessingInApp(makeField("dbus", true, "firefox"), mode, "xin truowc ~sddi ", {.quirks = {.lagMs = 15}});
            check(text == "xin trước đi ", "Space slip: a field slow to show the Space still gets the move once the next word ends" + name, text);
            if (mode == ngosen::Mode::Preedit) {
                text = typeGuessingInApp(reports, mode, "ooc s", {.quirks = {.refocusWhenEmptiedMs = 13}});
                check(text == "ooc ", "Space slip: no move at once that would empty a field that drops focus" + name, text);
            }
            if (mode == ngosen::Mode::Sen) {
                text = typeGuessingInApp(reports, mode, "ta ban phim. xin truowc s ", {.quirks = {.ignoresSurroundingDel = true}});
                check(text == "ta bàn phím. xin truowc s ", "Space slip: no move at once in a field that dropped deletions" + name, text);
            }
            Field address = reports;
            address.url   = true;
            text          = typeGuessingInApp(address, mode, "truowc s");
            check(text == (mode == ngosen::Mode::Preedit ? "truowc " : "truowc s"), "Space slip: no move at once in an address bar" + name, text);
            text = typeGuessingInApp(makeField("wayland", false), mode, "truowc s\bddi ");
            check(text == "truowc đi ", "Space slip: a field that shows nothing keeps the key where it was typed" + name, text);
            text = typeGuessingInApp(reports, mode, "biet sao ");
            check(text == "biet sao ", "Space slip: words typed without marks stay" + name, text);
            // cno is fixed from the middle strength up, ggo only at the strongest.
            for (const auto& [strength, fixed] : {std::pair{0, "ta cno. toi gõ ggo "}, {1, "ta có. toi gõ ggo "}, {2, "ta có. toi gõ gõ "}}) {
                text = typeGuessingInApp(reports, mode, "ta cno. toi go ggo ", {.fixStrength = strength});
                check(text == fixed, "Đoán dấu: fixing strength " + std::to_string(strength) + " fixes what wins by its margin" + name, text);
            }
            // ggo, typed with no mark key, was left plain when its Space came.
            text = typeGuessingInApp(reports, mode, "go ggo phim ");
            check(text == "go ggo phím ", "Đoán dấu: a later word gives no marks to a word left plain" + name, text);
            text = typeGuessingInApp(reports, mode, "go ggo phim \b ");
            check(text == "go ggo phim ", "Đoán dấu: Backspace after a later fix kept back brings back the last word" + name, text);
            // Reopening a word leaves the words of the macro typed after it their own end.
            const auto macroAfter = [&](const std::string& keys) { return typeGuessingInApp(reports, mode, keys, {.macros = {{"gon", "toi go"}}}); };
            text                  = macroAfter("ta go \bn ");
            check(text == macroAfter("ta gon "), "Đoán dấu: a macro typed onto a reopened word is guessed as one typed whole" + name, text);
            // goz, typed with a mark key, falls short of the margin after go; phim after it settles it.
            text = typeGuessingInApp(reports, mode, "go goz phim ");
            check(text == "go gõ phím ", "Đoán dấu: a word short of the margin is fixed once the next word ends" + name, text);
            // With the preedit the field is still empty when its first word ends.
            text = typeGuessingInApp(reports, mode, "goz phim ");
            check(text == "gõ phím ", "Đoán dấu: the first word of a field is fixed once the next word ends" + name, text);
            text = typeGuessingInApp(makeField("wayland", false), mode, "go goz phim ");
            check(text == "go goz phím ", "Đoán dấu: a field that shows nothing keeps the word before the last as typed" + name, text);
            text = typeGuessingInApp(reports, mode, "go goz phim \b");
            check(text == "go goz phím ", "Đoán dấu: Backspace right after a fix to the word before brings back what was typed" + name, text);
            text = typeGuessingInApp(reports, mode, "go goz phim \b\b");
            check(text == "go goz phím", "Đoán dấu: the Backspace after that one takes only the space" + name, text);
            text = typeGuessingInApp(reports, mode, "go goz phim \b", {.pageAt = 12, .pageShows = "ga ga phim "});
            check(text == "ga ga phim", "Đoán dấu: Backspace in a field the page changed after such a fix only deletes" + name, text);
            text = typeGuessingInApp(reports, mode, "go goz phim \x7f\b");
            check(text == "go gõ phím", "Đoán dấu: Backspace after another key keeps such a fix" + name, text);
            text = typeGuessingInApp(reports, mode, "go goz phim \x17");
            check(text.rfind("go gõ", 0) == 0, "Đoán dấu: Ctrl+Backspace keeps such a fix" + name, text);
            text = typeGuessingInApp(reports, mode, "go goz phim \bnay ");
            check(text == "go goz phím này ", "Đoán dấu: a word typed after that Backspace leaves the word as typed" + name, text);
            // goox types gỗ: a mark key typed wrong stays as typed even where gõ fits better.
            text = typeGuessingInApp(reports, mode, "toi goox phims ", {.fixStrength = 2});
            check(text == "toi gỗ phím ", "Đoán dấu: a mark key typed wrong stays as typed" + name, text);
            text = typeGuessingInApp(reports, mode, "ban \bf ");
            check(text == "bàn ", "Đoán dấu: Backspace reopens a guessed word, so a tone key changes it" + name, text);
            text = typeGuessingInApp(reports, mode, "toi go \b ");
            check(text == "toi go ", "Đoán dấu: Backspace right after a guessed mark brings back what was typed" + name, text);
            bool learned = false;
            typeGuessingInApp(reports, mode, "ngos \b.", {.learned = &learned});
            check(learned, "Đoán dấu: learns a word typed, taken back by Backspace and typed on" + name, "nothing");
            typeGuessingInApp(reports, mode, "nsen \b.", {.macros = {{"nsen", "ngó"}}, .learned = &learned});
            check(!learned, "Đoán dấu: never learns a macro's word taken back by Backspace" + name, "learned");
            typeGuessingInApp(reports, mode, "khum. khum.", {.learned = &learned});
            check(learned, "Đoán dấu: learns a plain word typed and left alone twice" + name, "nothing");
            typeGuessingInApp(reports, mode, "khum.", {.learned = &learned});
            check(!learned, "Đoán dấu: a plain word typed once is not learned" + name, "learned");
            typeGuessingInApp(reports, mode, "khum.\b.\b.", {.learned = &learned});
            check(!learned, "Đoán dấu: a plain word ended again after Backspace is left alone once" + name, "learned");
            typeGuessingInApp(reports, mode, "khum\nkhum\nkhum\n", {.quirks = {.showsEnter = true}, .learned = &learned});
            check(learned, "Đoán dấu: Enter leaves a plain word alone" + name, "nothing");
            typeGuessingInApp(reports, mode, "khum \nkhum \nkhum \n", {.quirks = {.showsEnter = true}, .learned = &learned});
            check(learned, "Đoán dấu: Enter after a space leaves a plain word alone" + name, "nothing");
            typeGuessingInApp(reports, mode, "khum \tkhum \tkhum \t", {.learned = &learned});
            check(learned, "Đoán dấu: Tab after a space leaves a plain word alone" + name, "nothing");
            typeGuessingInApp(makeField("wayland", false), mode, "khum.\b\b\b\b\bkhum.\b\b\b\b\bkhum.", {.learned = &learned});
            check(!learned, "Đoán dấu: a plain word erased where the field shows nothing was not left alone" + name, "learned");
            typeGuessingInApp(reports, mode, "khum.\x17khum.\x17khum.", {.learned = &learned});
            check(!learned, "Đoán dấu: a plain word erased with Ctrl+Backspace was not left alone" + name, "learned");
            typeGuessingInApp(reports, mode, "khum.\b\b\b\b\bkhum.\b\b\b\b\bkhum.", {.learned = &learned});
            check(!learned, "Đoán dấu: a plain word erased letter by letter was not left alone" + name, "learned");
            typeGuessingInApp(makeField("wayland", true, "org.kde.konsole"), mode, "khum. khum. khum.", {.inTerminals = true, .learned = &learned});
            check(!learned, "Đoán dấu: never learns a plain word on a command line" + name, "learned");
            // A code editor's terminal is a terminal; its text fields are not. Whole words leave nothing to tell them apart.
            for (const bool terminal : mode == ngosen::Mode::Sen ? std::vector<bool>{false, true} : std::vector<bool>{false}) {
                typeGuessingInApp(makeField("wayland", true, "code"), mode, "tooi gox phmi ddi. ",
                                  {.quirks = {.keepsOnlyCommits = terminal}, .guess = false, .fix = false, .learned = &learned});
                check(learned != terminal, std::string("Đoán dấu: a code editor's ") + (terminal ? "terminal learns nothing" : "text field learns") + name,
                      learned ? "learned" : "nothing");
            }
            typeGuessingInApp(makeField("wayland", true, "org.kde.konsole"), mode, "tooi gox phmi ddi. ", {.guess = false, .fix = false, .learned = &learned});
            check(!learned, "Đoán dấu: a terminal learns nothing" + name, "learned");
            if (mode == ngosen::Mode::Sen) {
                // The undo finds a whole macro where it looks for one word, and leaves Backspace as it was.
                text = typeGuessingInApp(reports, mode, "tgp \bf", {.macros = {{"tgp", "toi go phmi"}}});
                check(!isEndsWith(text, "phímf"), "Đoán dấu: Backspace after a macro still reopens its last word", text);
            }
        }
        testGuessAfterFieldShowsText();
    }

    // A show-password button changes the field without moving focus.
    void testGuessAfterFieldShowsText() {
        realMode        = ngosen::Mode::Preedit;
        Field hidden    = makeField("wayland", true);
        hidden.password = true;
        Field shown     = hidden;
        shown.password  = false;
        {
            FakeLoop      loop;
            FakeResources resources;
            resources.mutableOptions().guessDiacritics = true;
            resources.mutableOptions().fixTypos        = true;
            auto                owned                  = std::make_unique<FakeHost>(loop, hidden);
            FakeHost*           host                   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            for (const char c : std::string("abc"))
                press(state, static_cast<uint32_t>(c));
            const std::string begun = host->preedit() + join(host->commits());
            host->setField(shown);
            press(state, static_cast<uint32_t>('d'));
            check(host->preedit() == "abcd", "Đoán dấu: a word begun in a hidden field goes on once the field shows its text", begun + " -> " + host->preedit());
        }
        {
            FakeLoop      loop;
            FakeResources resources;
            resources.mutableOptions().guessDiacritics = true;
            resources.mutableOptions().fixTypos        = true;
            const std::string learned                  = learnedFile();
            resources.learnDiacriticsInto(learned);
            auto                owned = std::make_unique<FakeHost>(loop, hidden);
            FakeHost*           host  = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            for (const char c : std::string("goox "))
                press(state, static_cast<uint32_t>(c));
            const std::string committed = join(host->commits());
            host->setField(shown);
            host->setSurrounding("gỗ ", 3, 3);
            state.surroundingUpdated();
            const bool taken = press(state, ngosen::key::BackSpace);
            check(!taken && host->preedit().empty(), "Đoán dấu: a word typed in a hidden field stays out of reach of Backspace once the field shows its text",
                  committed + " taken=" + std::to_string(taken) + " preedit=" + host->preedit());
            press(state, ngosen::key::space);
            // Đoán dấu learns a run when it ends.
            state.reset(true);
            check(!resources.learnedDiacritics(), "Đoán dấu: learns nothing from a word typed in a hidden field", "learned");
            std::filesystem::remove(learned);
        }
        {
            FakeLoop      loop;
            FakeResources resources;
            resources.mutableOptions().guessDiacritics = true;
            resources.mutableOptions().fixTypos        = true;
            const std::string learned                  = learnedFile();
            resources.learnDiacriticsInto(learned);
            ngosen::TypingState state(&resources, std::make_unique<FakeHost>(loop, shown));
            for (const char c : std::string("goox "))
                press(state, static_cast<uint32_t>(c));
            state.reset(true);
            check(resources.learnedDiacritics(), "Đoán dấu: learns a word typed in a field that shows its text", "nothing");
            std::filesystem::remove(learned);
        }
    }

    std::string learnedFile() {
        const auto path = std::filesystem::temp_directory_path() / ("ngosen-learned-" + std::to_string(::getpid()));
        // Each run starts with nothing learned, side files included.
        for (const char* suffix : {"", ".recent", ".corrections", ".kept"})
            std::filesystem::remove(path.string() + suffix);
        return path.string();
    }

    // Keys that read as a common misspelling, like the doubled s of password, must not pull an
    // English word shown as typed to that spelling.
    void testGuessKeepsEnglishWords() {
        FakeResources resources;
        resources.mutableOptions().guessDiacritics = true;
        resources.mutableOptions().fixTypos        = true;
        resources.useShippedDiacritics();
        const Field field = makeField("wayland", true);
        for (const auto& [typed, want] : std::vector<std::pair<std::string, std::string>>{{"password ", "password "},
                                                                                          {"message ", "message "},
                                                                                          {"hay install lai ", "hay install lại "},
                                                                                          {"password1 ", "password1 "},
                                                                                          {"keep ", "keep "},
                                                                                          {"hay POST lai ", "hay POST lại "},
                                                                                          {"toi di hoc ", "toi đi học "},
                                                                                          {"owr SER ", "ở SẺ "},
                                                                                          {"test ", "test "},
                                                                                          {"best ", "bét "},
                                                                                          {"cais rest nayf ", "cái rét này "},
                                                                                          {"cais essen nayf ", "cái essen này "},
                                                                                          {"ist ", "ít "},
                                                                                          {"laf canxz ", "là can "},
                                                                                          {"phim sex ", "phim sẽ "}}) {
            const std::vector<uint32_t> keys(typed.begin(), typed.end());
            const std::string           text = ngosen::test::typeInApp(resources, field, {}, keys, std::vector<int>(keys.size(), 20));
            check(text == want, std::string("Đoán dấu: ") + typed + "gives " + want, text);
        }
    }

    // Fixing has no level to choose: the defaults fix as boldly as it can, wide slips included.
    void testFixingDefaultsToTheStrongest() {
        FakeResources resources;
        resources.mutableOptions().fixTypos         = true;
        resources.mutableOptions().wideFixing       = ngosen::defaultOptions.wideFixing;
        resources.mutableOptions().guessFixStrength = ngosen::defaultOptions.guessFixStrength;
        resources.useShippedDiacritics();
        const Field field = makeField("wayland", true);
        for (const auto& [typed, want] : std::vector<std::pair<std::string, std::string>>{{"tooi chweir ", "tôi chửi "}, {"ngay rhyws ", "ngay thứ "}}) {
            const std::vector<uint32_t> keys(typed.begin(), typed.end());
            const std::string           text = ngosen::test::typeInApp(resources, field, {}, keys, std::vector<int>(keys.size(), 20));
            check(text == want, "default fixing: " + typed + "gives " + want, text);
        }
    }

    // Someone who types marks left a word plain on purpose: thay stays thay after tôi.
    void testGuessKeepsPlainWordsAmongMarkedOnes() {
        for (const bool strong : {false, true}) {
            FakeResources resources;
            resources.mutableOptions().guessDiacritics  = true;
            resources.mutableOptions().fixTypos         = true;
            resources.mutableOptions().guessFixStrength = strong ? 2 : 0;
            resources.useShippedDiacritics();
            const Field field = makeField("wayland", true);
            for (const auto& [typed, want] : std::vector<std::pair<std::string, std::string>>{
                     {"tooi thay pin ", "tôi thay pin "}, {"Tooi muoons thay pin ", "Tôi muốn thay pin "}, {"tooi khong biet ", "tôi không biết "}}) {
                const std::vector<uint32_t> keys(typed.begin(), typed.end());
                const std::string           text = ngosen::test::typeInApp(resources, field, {}, keys, std::vector<int>(keys.size(), 20));
                check(text == want, std::string("Đoán dấu") + (strong ? " strong" : "") + ": " + typed + "gives " + want, text);
            }
        }
        // Marks a shorthand or macro wrote were not typed, so the words after it are still guessed.
        FakeResources resources;
        resources.mutableOptions().guessDiacritics = true;
        resources.mutableOptions().fixTypos        = true;
        resources.mutableOptions().chatShorthand   = true;
        resources.setMacros({{"abc", "tôi"}});
        resources.useShippedDiacritics();
        for (const std::string typed : {"hnay di hoc ", "abc di hoc "}) {
            const std::vector<uint32_t> keys(typed.begin(), typed.end());
            const std::string           text = ngosen::test::typeInApp(resources, makeField("wayland", true), {}, keys, std::vector<int>(keys.size(), 20));
            check(text.find(" đi học") != std::string::npos, "Đoán dấu: " + typed + "guesses the words after the expansion", text);
        }
    }

    // A page shortcut letter is tried with the next key to see whether it starts the word; that try is
    // not typing.
    void testGuessProbeLearnsNothing() {
        Field chromium            = makeField("dbus", false, "chromium.desktop");
        chromium.keyEventOrderFix = true;
        FakeResources resources;
        resources.setMacros({{"s", "gõ phím."}});
        resources.mutableOptions().guessDiacritics = true;
        resources.mutableOptions().fixTypos        = true;
        const std::string learned                  = learnedFile();
        resources.learnDiacriticsInto(learned);
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop            loop;
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, chromium, ngosen::test::AppQuirks{});
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        app->focusNewFieldWith("", 5);
        loop.pump(50);
        app->pageTakesKey(static_cast<uint32_t>('s'), "", "");
        loop.pump(100);
        app->type(' ');
        loop.pump(300);
        check(app->text() == " ", "Đoán dấu: a shortcut letter that names a macro still types only the space", app->text());
        check(!resources.learnedDiacritics(), "Đoán dấu: learns nothing from trying the shortcut letter", "learned");
        std::filesystem::remove(learned);
    }

    // A Ctrl tap after a space puts the words Đoán dấu changed in the sentence back as typed.
    void testRevertKey() {
        const Field field = makeField("wayland", true);
        std::string text  = typeGuessingInApp(field, ngosen::Mode::Sen, "toi ban phim ^");
        check(text == "toi ban phim ", "revert key: the guessed words go back as typed", text);
        for (const char* frontend : {"dbus", "wayland_v2", "xim"}) {
            text = typeGuessingInApp(makeField(frontend, true), ngosen::Mode::Sen, "toi ban phim ^");
            check(text == "toi ban phim ", std::string("revert key: the words go back in ") + frontend, text);
        }
        text = typeGuessingInApp(makeField("ibus", true), ngosen::Mode::Sen, "toi ban phim ^");
        check(text == "toi bạn phím ", "revert key: nothing where the field shows its text late", text);
        text = typeGuessingInApp(field, ngosen::Mode::Sen, "toi ban phim ^^^");
        check(text == "toi ban phim ", "revert key: each tap swaps the guess and the words as typed", text);
        text = typeGuessingInApp(field, ngosen::Mode::Sen, "toi ban phim ^ra ");
        check(text == "toi ban phim ra ", "revert key: the words stay as typed after the next word", text);
        text = typeGuessingInApp(field, ngosen::Mode::Preedit, "toi ban phim ^");
        check(text == "toi ban phim ", "revert key: in Preedit too", text);
        text = typeGuessingInApp(field, ngosen::Mode::Sen, "toi go phmi ^");
        check(text == "toi gõ phmi ", "revert key: a sentence typed without marks keeps its guessed marks", text);
        text = typeGuessingInApp(field, ngosen::Mode::Sen, "toi go phim ^");
        check(text == "toi go phim ", "revert key: with no fixed letters a sentence without marks loses its guessed marks", text);
        // của was typed with its marks, so only the guessed words go back.
        text = typeGuessingInApp(field, ngosen::Mode::Sen, "toi ban phim cuar toi ^");
        check(text == "toi ban phim của toi ", "revert key: every changed word in the sentence goes back", text);
        text = typeGuessingInApp(field, ngosen::Mode::Sen, "toi ban phim +", {.lockKey = ngosen::LockWordKey::Shift});
        check(text == "toi bàn phím ", "revert key: a tap of another lock key puts nothing back", text);
        GuessRun held;
        held.quirks.keyHoldMs = 400;
        text                  = typeGuessingInApp(field, ngosen::Mode::Sen, "toi ban phim ^", held);
        check(text == "toi bàn phím ", "revert key: a held Ctrl puts nothing back", text);
        text = typeGuessingInApp(field, ngosen::Mode::Sen, "toi ban phim ^", {.pageAt = 13, .pageShows = "xyz "});
        check(text == "xyz ", "revert key: nothing when the field shows other text", text);
    }

    void testCapitalizeStartOfText() {
        const Field field = makeField("wayland", true);
        std::string text  = typeAtStart(field, "", "xin");
        check(text == "Xin", "start of text: the first letter in an empty field is upper case", text);
        text = typeAtStart(field, "abc\n", "xin");
        check(text == "Xin", "start of text: the first letter of a line is upper case", text);
        text = typeAtStart(field, "abc ", "xin");
        check(text == "xin", "start of text: a word after other text stays lower case", text);
        text = typeAtStart(field, "", "ddi");
        check(text == "Đi", "start of text: dd at the start gives Đ", text);
        text = typeAtStart(field, "", "awn");
        check(text == "Ăn", "start of text: aw at the start gives Ă", text);
        text = typeAtStart(field, "", "xin", true);
        check(text == "xin", "start of text: nothing changes with the option off", text);
        FakeResources resources;
        resources.mutableOptions().capitalizeStartOfText = true;
        const std::vector<uint32_t> keys{'x', 'i', 'n', ' ', 'c', 'h', 'a', 'o', 'f'};
        text = ngosen::test::typeInApp(resources, field, {}, keys, std::vector<int>(keys.size(), 20));
        check(text == "Xin chào", "start of text: only the first word is upper case in Sen mode", text);

        Field url = field;
        url.url   = true;
        text      = typeAtStart(url, "", "xin");
        check(text == "xin", "start of text: an address bar stays lower case", text);
        text = typeAtStart(makeField("wayland", false), "", "xin");
        check(text == "xin", "start of text: a field that does not report its text stays lower case", text);
        const Field ibus = makeField("ibus", true);
        text             = typeAtStart(ibus, "", "xin");
        check(text == "Xin", "start of text: an empty field over IBus (GNOME) is upper case", text);
        text = typeAfterKey(ibus, "abc", ngosen::key::Return, 0, "abc\n");
        check(text == "Xin", "start of text: a new line over IBus is upper case once GNOME reports it", text);
        text = typeAfterKey(ibus, "", 'v', ngosen::modifier::Ctrl, nullptr);
        check(text == "xin", "start of text: a paste GNOME has not reported yet stays lower case", text);

        const Field wayland = makeField("wayland", true);
        text                = typeAfterKey(wayland, "", 'v', ngosen::modifier::Ctrl, nullptr);
        check(text == "xin", "start of text: a paste the app has not reported yet stays lower case", text);
        text = typeAfterKey(wayland, "", 'v', ngosen::modifier::Ctrl, "");
        check(text == "xin", "start of text: a report still showing the field before the paste is not trusted", text);
        text = typeAfterKey(wayland, "", 'v', ngosen::modifier::Ctrl, "abc\n");
        check(text == "Xin", "start of text: once the app reports the paste, a new line is upper case", text);
        Field abbreviation         = makeField("wayland", true);
        abbreviation.noAutoCapital = true;
        const std::string atStart  = typeAtStart(abbreviation, "", "kg");
        check(atStart == "kg", "auto-capitalize: off at the start of a field that asks for no capitals", atStart);
    }

    void testSenForwards(const std::string& frontend, bool surroundingText) {
        realMode = ngosen::Mode::Sen;
        FakeLoop            loop;
        FakeResources       resources;
        Field               field = makeField(frontend, surroundingText);

        auto                owned = std::make_unique<FakeHost>(loop, field);
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));

        // A field that has not reported its word yet keeps the backspace path.
        typeTie(state, *host, loop, false);
        const std::string what = "sen " + frontend + ": ";
        check(join(host->commits()) == "(none)", what + "plain letters go to the app as keys", join(host->commits()));

        check(press(state, static_cast<uint32_t>('e')), what + "e -> ê takes the key", "not accepted");
        // XIM forwards on the next event loop turn, after its sync reply.
        loop.pump(3);
        const auto& forwarded = host->forwarded();
        // wayland_v2 gets a release first, for an app that still has the key down.
        const size_t first = frontend == "wayland_v2" ? 1 : 0;
        check(forwarded.size() == first + 2 && forwarded[0].key == ngosen::EditKey::BackSpace && forwarded[0].release == (first == 1) && !forwarded[first].release &&
                  forwarded[first + 1].release,
              what + "forwards one backspace press and release", std::to_string(forwarded.size()) + " forwarded keys");
        check(host->deletes().empty(), what + "no surrounding text deletion", std::to_string(host->deletes().size()));

        if (surroundingText) {
            check(host->commits().empty(), what + "no commit before the app reports the deletion", join(host->commits()));
            host->setSurrounding("ti", 2);
            state.surroundingUpdated();
        }
        loop.pump(150);
        check(join(host->commits()) == "['ê']", what + "commits ê", join(host->commits()));
    }

    // Once the field has reported the word, KWin, Sway and D-Bus fields delete through the surrounding text.
    void testSenDeletesReportedWord(const std::string& frontend) {
        realMode = ngosen::Mode::Sen;
        FakeLoop      loop;
        FakeResources resources;
        Field         field = makeField(frontend, true);
        // fcitx5-gtk3 and fcitx5-qt; without the flag a D-Bus field is GTK4, which only takes deletions.
        field.keyEventOrderFix    = frontend == "dbus";
        auto                owned = std::make_unique<FakeHost>(loop, field);
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));

        typeTie(state, *host, loop, true);
        const std::string what = "sen " + frontend + ", reported word: ";
        check(press(state, static_cast<uint32_t>('e')), what + "e -> ê takes the key", "not accepted");
        loop.pump(3);
        check(host->forwarded().empty() && host->deletes().size() == 1 && join(host->commits()) == "['ê']", what + "one surrounding deletion, then ê, no backspace",
              std::to_string(host->forwarded().size()) + " forwarded, " + std::to_string(host->deletes().size()) + " deletes, " + join(host->commits()));
    }

    // Types `word` at the end of a Messenger composer holding `before`, then e.
    void typeInMessengerComposer(ngosen::TypingState& state, FakeHost& host, FakeLoop& loop, const std::string& before, const std::string& word) {
        std::string shown = before;
        host.setSurrounding(shown.empty() ? "\n" : shown + "\n\n", static_cast<unsigned int>(ngosen::utf8::length(shown)));
        for (const char c : word) {
            press(state, static_cast<uint32_t>(c));
            shown += c;
            host.setSurrounding(shown + "\n\n", static_cast<unsigned int>(ngosen::utf8::length(shown)));
            state.surroundingUpdated();
            loop.pump(10);
        }
        press(state, static_cast<uint32_t>('e'));
    }

    // On wlroots: Chromium on KDE starts each focus with backspaces.
    void testMessengerCommitsAfterSurroundingDelete() {
        realMode = ngosen::Mode::Sen;
        for (const std::string before : {"", "chào "}) {
            FakeLoop            loop;
            FakeResources       resources;
            auto                owned = std::make_unique<FakeHost>(loop, makeField("wayland_v2", true, "chromium"));
            FakeHost*           host  = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            typeInMessengerComposer(state, *host, loop, before, "tie");
            loop.pump(3);
            const std::string what = before.empty() ? "messenger: the first word is committed at once" : "messenger: a later word is committed at once";
            check(host->deletes().size() == 1 && join(host->commits()) == "['ê']", what, std::to_string(host->deletes().size()) + " deletes, " + join(host->commits()));
        }
        // Under GNOME, in an app that takes joined edits, only later words are joined.
        for (const std::string before : {"", "chào "}) {
            FakeLoop      loop;
            FakeResources resources;
            Field         field       = makeField("ibus", true, "chromium_chromium.desktop");
            field.sendsNoKeys         = true;
            field.reportedProgram     = "gnome-shell";
            field.appNameCurrent      = true;
            auto                owned = std::make_unique<FakeHost>(loop, field);
            FakeHost*           host  = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            typeInMessengerComposer(state, *host, loop, before, "tie");
            loop.pump(3);
            const bool        first = before.empty();
            const std::string what  = first ? "messenger on GNOME: the first word's commit waits" : "messenger on GNOME: a later word is joined";
            check(host->deletes().size() == 1 && host->commits().size() == (first ? 0U : 1U), what, std::to_string(host->deletes().size()) + " deletes, " + join(host->commits()));
            loop.pump(60);
            check(join(host->commits()) == "['ê']", what + ", then the commit", join(host->commits()));
        }
    }

    // An emptied contenteditable reports one line break, as Messenger's emptied composer does.
    void testEmptiedFieldCommitsAtOnce() {
        realMode = ngosen::Mode::Sen;
        for (const bool messenger : {false, true}) {
            FakeLoop            loop;
            FakeResources       resources;
            auto                owned = std::make_unique<FakeHost>(loop, makeField("wayland_v2", true, "chromium"));
            FakeHost*           host  = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            host->setSurrounding("\n", 0);
            press(state, 'd');
            host->setSurrounding(messenger ? "d\n\n" : "d", 1);
            state.surroundingUpdated();
            loop.pump(10);
            press(state, 'd');
            host->setSurrounding("\n", 0);
            state.surroundingUpdated();
            loop.pump(10);
            const std::string what = messenger ? "emptied Messenger composer: the commit follows the report" : "emptied plain field: the commit follows the report";
            check(join(host->commits()) == "['đ']", what, join(host->commits()));
            loop.pump(60);
            check(join(host->commits()) == "['đ']", what + ", one commit in the end", join(host->commits()));
        }
    }

    // Firefox may report a surrounding edit only after the next key, so its fields keep backspaces.
    void testFirefoxDeletesThroughSurrounding() {
        for (const char* frontend : {"wayland", "wayland_v2", "dbus"}) {
            realMode = ngosen::Mode::Sen;
            FakeLoop      loop;
            FakeResources resources;
            Field         field       = makeField(frontend, true, "firefox");
            field.keyEventOrderFix    = std::string(frontend) == "dbus";
            auto                owned = std::make_unique<FakeHost>(loop, field);
            FakeHost*           host  = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            typeTie(state, *host, loop, true);
            press(state, static_cast<uint32_t>('e'));
            loop.pump(3);
            check(host->deletes().size() == 1 && host->forwarded().empty(), std::string("firefox ") + frontend + ": surrounding deletion, no backspaces",
                  std::to_string(host->deletes().size()) + " deletes, " + std::to_string(host->forwarded().size()) + " forwarded");
        }
    }

    // Sway (wlroots) reports the text and then a done event; a commit sent before the done carries a
    // stale serial and is dropped.
    void testCommitAfterTheReport() {
        Field                   field = makeField("wayland_v2", true);
        ngosen::test::AppQuirks quirks;
        quirks.dropsCommitsInReport = true;
        const std::vector<uint32_t> keys{'d', 'd', 'w', 'o', 'w', 'n', 'g', 'f'};
        FakeResources               resources;
        const auto                  run = ngosen::test::typeInAppTraced(resources, field, quirks, keys, std::vector<int>(keys.size(), 100));
        check(run.text == "đường", "sway: commits go out after the app's report", run.text);
        // The first replacement empties the field, so it alone goes through backspaces.
        check(run.sent.surroundingDeletes > 0 && run.sent.forwardedBackSpaces == 1, "sway: the later replacements delete through the surrounding text",
              std::to_string(run.sent.surroundingDeletes) + " deletes, " + std::to_string(run.sent.forwardedBackSpaces) + " backspaces");
    }

    // Zed leaves focus for a moment when a deletion empties its field; a commit sent then is lost (#93).
    void testCommitAfterFieldRefocus() {
        Field                   field = makeField("wayland", true);
        ngosen::test::AppQuirks quirks;
        quirks.refocusWhenEmptiedMs = 13;
        const std::vector<uint32_t> keys{'d', 'd', 'o', 'w', 'n'};
        const std::string           text = ngosen::test::typeInApp(field, quirks, keys, std::vector<int>(keys.size(), 100));
        check(text == "đơn", "emptied field: commit after focus comes back", text);
    }

    // Some apps erase a combining tone mark on its own, others with the letter before it, and a
    // terminal does whichever its shell does, so the word must not be decomposed while it is edited.
    void testDecomposedToneInAnyApp() {
        Field field    = makeField("wayland_v2", false, "Alacritty");
        field.terminal = true;
        for (const bool withLetter : {false, true}) {
            const std::string       how = withLetter ? "erasing a mark with its letter" : "erasing one code point";
            ngosen::test::AppQuirks quirks;
            quirks.erasesMarksWithLetter = withLetter;
            quirks.showsEnter            = true;
            FakeResources resources;
            resources.mutableOptions().outputCharset = "Unicode tổ hợp";
            const std::string     typed              = "nhieefu tieengs vieetj";
            std::vector<uint32_t> keys(typed.begin(), typed.end());
            keys.push_back(ngosen::key::Return);
            const std::string text = ngosen::test::typeInApp(resources, field, quirks, keys, std::vector<int>(keys.size(), 50));
            check(text == "nhi\u00ea\u0300u ti\u00ea\u0301ng vi\u00ea\u0323t\n", "Unicode tổ hợp, " + how, text);
        }
        // A Space typed while the tone is still going out ends the word when it replays. Firefox may show a
        // web terminal, so its fields type the word precomposed too.
        ngosen::test::AppQuirks quirks;
        quirks.reportsEmptyText = true;
        quirks.commitLagMs      = 5;
        FakeResources resources;
        resources.mutableOptions().outputCharset = "Unicode tổ hợp";
        const std::vector<uint32_t> keys{'v', 'i', 'e', 'e', 't', 'j', ' '};
        const std::string           text = ngosen::test::typeInApp(resources, makeField("ibus", true, "firefox"), quirks, keys, {100, 100, 100, 100, 100, 2, 100});
        check(text == "vi\u00ea\u0323t ", "Unicode tổ hợp, Space typed during the replacement", text);

        // An editor deletes through its text, so a word that Tab ends is already decomposed.
        ngosen::test::AppQuirks editor;
        editor.showsTab = true;
        FakeResources writer;
        writer.mutableOptions().outputCharset = "Unicode tổ hợp";
        const std::vector<uint32_t> tabbed{'v', 'i', 'e', 'e', 't', 'j', ngosen::key::Tab};
        const std::string           cell = ngosen::test::typeInApp(writer, makeField("wayland", true), editor, tabbed, std::vector<int>(tabbed.size(), 50));
        check(cell == "vi\u00ea\u0323t\u21e5", "Unicode tổ hợp, editor word ended by Tab", cell);
    }

    // Gnumeric drops a forwarded Backspace while its cell editor starts, so a one-letter cell turned "oô".
    void testEmptiedCellDeletesThroughSurrounding() {
        ngosen::test::AppQuirks quirks;
        quirks.dropsForwardedKeys = true;
        const std::vector<std::pair<std::string, std::string>> cells{{"oo", "ô"}, {"ee", "ê"}, {"dd", "đ"}, {"as", "á"}};
        for (const std::string program : {"gnumeric", "org.gnumeric.gnumeric"}) {
            const Field field = makeField("wayland", true, program);
            for (const auto& [typed, expected] : cells) {
                const std::vector<uint32_t> keys(typed.begin(), typed.end());
                const std::string           text = ngosen::test::typeInApp(field, quirks, keys, std::vector<int>(keys.size(), 100));
                check(text == expected, "gnumeric: a one-letter cell deletes through the surrounding text", program + ": " + typed + " -> " + text);
            }
        }
    }

    // Firefox over D-Bus applies a key it sent before our commit reached it ahead of that commit.
    void testKeyTypedBeforeCommitArrived() {
        ngosen::test::AppQuirks quirks;
        quirks.commitLagMs               = 5;
        const std::vector<uint32_t> keys = {'t', 'i', 'e', 'e', 'n', 'g', 's', ' ', 'v', 'i'};
        std::vector<int>            gaps(keys.size(), 30);
        gaps[6]               = 2;
        Field gtk3            = makeField("dbus", true);
        gtk3.keyEventOrderFix = true;
        FakeResources     resources;
        const auto        run  = ngosen::test::typeInAppTraced(resources, gtk3, quirks, keys, gaps);
        const std::string text = run.text;
        check(text == "tiếng vi", "dbus: a key typed before the commit arrived lands after it", text);
        check(run.sent.surroundingDeletes > 0 && run.sent.forwardedBackSpaces == 0, "dbus: those replacements delete through the surrounding text",
              std::to_string(run.sent.surroundingDeletes) + " deletes, " + std::to_string(run.sent.forwardedBackSpaces) + " backspaces");
        const std::vector<uint32_t> back = {'t', 'i', 'e', 'e', 'n', 'g', 's', ngosen::key::BackSpace};
        const std::string           cut  = ngosen::test::typeInApp(gtk3, quirks, back, std::vector<int>{30, 30, 30, 30, 30, 30, 2, 30});
        check(cut.find('\b') == std::string::npos, "dbus: a backspace typed before the commit arrived is not committed", cut);
    }

    // A field behind GNOME Shell's IBus bridge that reports no text waits on a timer after each
    // replacement, and a key let through after the commit can reach the app ahead of it (#569).
    void testGnomeKeyDuringTimedWaitJoinsCommit() {
        ngosen::test::AppQuirks quirks;
        quirks.reportsEmptyText = true;
        quirks.commitLagMs      = 5;
        std::vector<uint32_t> keys;
        std::vector<int>      gaps;
        // The last letter of each word comes 2 ms after the key that adds the mark.
        for (const std::string word : {"looxi ", "ddi ", "looxi ", "ddi ", "looxi "}) {
            for (size_t i = 0; i < word.size(); ++i) {
                keys.push_back(static_cast<uint32_t>(word[i]));
                gaps.push_back(i + 3 == word.size() ? 2 : 100);
            }
        }
        const std::string text = ngosen::test::typeInApp(makeField("ibus", true), quirks, keys, gaps);
        check(text == "lỗi đi lỗi đi lỗi ", "GNOME ibus: a key typed during a timed wait lands after the replacement", text);
    }

    // Types `text` with `fastKey` arriving 2 ms after the previous key, inside the wait for the commit.
    std::string typeWithHeldKey(FakeResources& resources, const std::string& text, size_t fastKey) {
        ngosen::test::AppQuirks quirks;
        quirks.reportsEmptyText = true;
        quirks.commitLagMs      = 5;
        std::vector<uint32_t> keys;
        std::vector<int>      gaps;
        for (size_t i = 0; i < text.size(); ++i) {
            keys.push_back(text[i] == '\b' ? 0xff08U : static_cast<uint32_t>(text[i]));
            gaps.push_back(i + 1 == fastKey ? 2 : 100);
        }
        return ngosen::test::typeInApp(resources, makeField("ibus", true), quirks, keys, gaps);
    }

    void testFirstPageEditHoldsKeys() {
        FakeResources resources;
        resources.mutableOptions().doubleSpaceToPeriod = true;
        ngosen::test::AppQuirks quirks;
        quirks.reportDelayMs = 45;
        quirks.commitLagMs   = 5;
        const Field field    = makeField("ibus", true, "google-chrome.desktop");
        const auto  space    = ngosen::test::typeInApp(resources, field, quirks, {'c', 'h', 'a', 'o', 'f', ' ', ' '}, {150, 150, 150, 150, 12, 150, 150});
        check(space == "chào. ", "first page edit: a held space counts for double space", space);
        const auto cut = ngosen::test::typeInApp(resources, field, quirks, {'a', 'a', ngosen::key::BackSpace, 'a'}, {150, 12, 150, 150});
        check(cut == "a", "first page edit: Backspace follows the replacement", cut);
    }

    void testPageEditInterruptedByAnotherContext() {
        realMode = ngosen::Mode::Sen;
        FakeLoop            loop;
        FakeResources       resources;
        const auto          field = makeField("ibus", true, "google-chrome.desktop");
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, field, ngosen::test::AppQuirks{.reportDelayMs = 45});
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        app->type('a');
        loop.pump(150);
        app->type('a');
        loop.pump(12);
        app->leaveFocus(150);
        ngosen::TypingState other(&resources, std::make_unique<FakeHost>(loop, field));
        other.activate(ngosen::Mode::Sen, true);
        loop.pump(120);
        other.deactivate(true);
        loop.pump(100);
        const auto before = app->text();
        for (char c : std::string("ban")) {
            app->type(c);
            loop.pump(100);
        }
        check(app->text() == before + "ban", "a cancelled page edit no longer holds keys on return", app->text());
    }

    void testHeldSpaceCountsForDoubleSpace() {
        FakeResources resources;
        resources.mutableOptions().doubleSpaceToPeriod = true;
        const std::string text                         = typeWithHeldKey(resources, "chaof  ", 5);
        check(text == "chào. ", "ibus: a space held during a timed wait still counts for double space", text);
    }

    // \b in typed is Backspace and ^ a tap of Ctrl.
    std::string typedWithTeencode(bool on, const Field& field = makeField("wayland", true), const std::string& typed = "zuwowngf ") {
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, field, ngosen::test::AppQuirks{});
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        state.activate(ngosen::Mode::Sen, false);
        state.setTeencodeOn(on);
        for (const char c : typed) {
            if (c == '^') {
                FakeKey down(ngosen::key::Control_L, false, 0);
                state.keyEvent(down);
                FakeKey up(ngosen::key::Control_L, true, ngosen::modifier::Ctrl);
                state.keyEvent(up);
            } else {
                app->type(c == '\b' ? ngosen::key::BackSpace : static_cast<uint32_t>(c));
            }
            loop.pump(30);
        }
        loop.pump(300);
        return app->text();
    }

    // In Sen the app deletes the letter itself, so the engine has to keep the tone it shows (#898).
    void testBackspaceInStretchedWordSen() {
        const std::vector<std::tuple<bool, std::string, std::string>> cases = {
            {false, "chaiiif\b ", "chàii "}, {false, "chaiiif\bi ", "chàiii "}, {false, "aaaf\b ", "àa "},
            {true, "faif\b ", "fà "},        {true, "fair\b ", "fai "},         {true, "nhuwgx\b ", "nhữ "},
        };
        for (const auto& [teencode, typed, want] : cases) {
            std::string printable = typed;
            std::replace(printable.begin(), printable.end(), '\b', '<');
            for (const auto& [frontend, surroundingText] : {std::pair<const char*, bool>{"wayland", true}, {"ibus", false}}) {
                const std::string text = typedWithTeencode(teencode, makeField(frontend, surroundingText), typed);
                check(text == want, std::string("backspace in a stretched word, Sen (") + frontend + "): " + printable, text);
            }
        }
    }

    void testTeencodePerApp() {
        std::string text = typedWithTeencode(true);
        check(text == "zường ", "teencode on for the app keeps zường", text);
        text = typedWithTeencode(false);
        check(text == "zuwowngf ", "teencode off restores the keys", text);
        text = typedWithTeencode(true, makeField("wayland", true), "goyf ");
        check(text == "gòy ", "teencode puts the tone of oy on the o", text);
        // English wins the keys teencode shares with it; the lock key still gets the teencode word.
        for (const auto& [frontend, surroundingText] : {std::pair<const char*, bool>{"wayland", true}, {"ibus", false}}) {
            text = typedWithTeencode(true, makeField(frontend, surroundingText), "wifi kos was ");
            check(text == "wifi kos was ", std::string("teencode leaves English names (") + frontend + ")", text);
            text = typedWithTeencode(true, makeField(frontend, surroundingText), "kos^ ");
            check(text == "kó ", std::string("teencode: Ctrl keeps the word as shown (") + frontend + ")", text);
            // The spelling rules reject these words, and teencode writes them anyway.
            for (const auto& [typed, word] : {std::pair<const char*, const char*>{"jos^ ", "jó "},
                                              {"fas^ ", "fá "},
                                              {"wes^ ", "wé "},
                                              {"ahs^ ", "áh "},
                                              {"ook^ ", "ôk "},
                                              {"tgif^ ", "tgì "},
                                              {"was^ ", "wá "},
                                              {"fair^ ", "fải "}}) {
                text = typedWithTeencode(true, makeField(frontend, surroundingText), typed);
                check(text == word, std::string("teencode: Ctrl gets the teencode word (") + frontend + ")", text);
            }
            text = typedWithTeencode(false, makeField(frontend, surroundingText), "jos^ ");
            check(text == "jos ", std::string("teencode off: Ctrl leaves the keys (") + frontend + ")", text);
        }
        text = typedWithTeencode(true, makeField("wayland", true), "wifi^^ ");
        check(text == "wifi ", "teencode: a second Ctrl tap gives the keys back", text);
    }

    // Types in an app whose own input method and charset change between and inside words.
    struct OwnTypingRun {
        explicit OwnTypingRun(ngosen::Mode mode) : mode(mode) {
            realMode = mode;
            realtextLen.store(0);
            auto owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("ibus", true), ngosen::test::AppQuirks{});
            app        = owned.get();
            state      = std::make_unique<ngosen::TypingState>(&resources, std::move(owned));
            app->attach(state.get());
            state->activate(mode, false);
        }
        void type(const std::string& keys) {
            for (const char c : keys) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(100);
            }
            loop.pump(300);
        }
        void enterApp(const ngosen::TypingState::OwnTyping& own) {
            state->deactivate(true);
            state->setOwnTyping(own);
            state->activate(mode, true);
        }
        ngosen::Mode                         mode;
        FakeLoop                             loop;
        FakeResources                        resources;
        ngosen::test::FakeApp*               app = nullptr;
        std::unique_ptr<ngosen::TypingState> state;
    };

    void testOwnInputMethodAndCharset() {
        for (const auto mode : {ngosen::Mode::Sen, ngosen::Mode::Preedit}) {
            const std::string in = mode == ngosen::Mode::Sen ? " (Sen)" : " (Preedit)";
            {
                OwnTypingRun run(mode);
                run.type("tieengs ");
                run.enterApp({"VNI", ""});
                run.type("vie65t ");
                run.enterApp({});
                run.type("nams ");
                check(run.app->text() == "tiếng việt nám ", "each app types with its own input method" + in, run.app->text());
            }
            {
                OwnTypingRun run(mode);
                run.type("tie");
                run.state->setOwnTyping({"VNI", ""});
                run.type("engs vie65t ");
                check(run.app->text() == "tiếng việt ", "a word ends in the input method it started with" + in, run.app->text());
            }
            {
                OwnTypingRun run(mode);
                run.type("as ");
                run.state->setOwnTyping({"", "TCVN3 (ABC)"});
                run.type("as ");
                run.state->setOwnTyping({"", "Unicode"});
                run.type("as ");
                check(run.app->text() == "á ¸ á ", "an app's own charset" + in, run.app->text());
            }
        }
        // One GNOME context serves every app, and a quick switch looks like focus bouncing.
        OwnTypingRun run(ngosen::Mode::Sen);
        run.type("tie");
        run.enterApp({"VNI", ""});
        run.type("a1 ");
        check(run.app->text() == "tieá ", "a word left open does not go on in another app's input method", run.app->text());
    }

    // A word that follows the spelling rules but is in no dictionary still goes back to its keys (#112).
    void testAutoRestoreChecksTheDictionary() {
        realMode = ngosen::Mode::Preedit;
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<FakeHost>(loop, makeField("wayland", true));
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        for (char c : std::string("boawjm "))
            press(state, static_cast<uint32_t>(c == ' ' ? ngosen::key::space : c));
        check(join(host->commits()) == "['boawjm ']", "auto restore checks the dictionary: boawjm", join(host->commits()));
    }

    std::string typedHyphens(const Field& field, const std::string& keys = "a--b ", const std::vector<std::pair<std::string, std::string>>& macros = {},
                             ngosen::Mode mode = ngosen::Mode::Preedit) {
        realMode = mode;
        realtextLen.store(0);
        FakeLoop      loop;
        FakeResources resources;
        resources.mutableOptions().doubleHyphenToEmDash = true;
        resources.mutableOptions().enableMacro          = !macros.empty();
        resources.setMacros(macros);
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, field, ngosen::test::AppQuirks{});
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        state.activate(mode, false);
        for (const char c : keys) {
            app->type(static_cast<uint32_t>(c));
            loop.pump(30);
        }
        loop.pump(300);
        return app->text();
    }

    std::string typedShort(ngosen::Mode mode, const std::string& keys, const std::function<void(FakeResources&)>& set, int gapMs = 30,
                           const Field& field = makeField("wayland", true), const ngosen::test::AppQuirks& quirks = {}, bool keypad = false) {
        realMode = mode;
        realtextLen.store(0);
        FakeLoop      loop;
        FakeResources resources;
        set(resources);
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, field, quirks);
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        state.activate(mode, false);
        for (const char c : keys) {
            if (keypad && c >= '0' && c <= '9')
                app->type(ngosen::key::KP_0 + static_cast<uint32_t>(c - '0'));
            else
                app->type(c == '\b' ? ngosen::key::BackSpace : static_cast<uint32_t>(c));
            if (gapMs > 0)
                loop.pump(gapMs);
        }
        loop.pump(300);
        return app->text();
    }

    std::string typedShortFinals(ngosen::Mode mode, const std::string& keys, bool on = true) {
        return typedShort(mode, keys, [on](FakeResources& r) { r.mutableOptions().shortFinals = on; });
    }

    void testBracketTypedTwice() {
        const auto everywhere = [](FakeResources& r) { r.mutableOptions().bracketTransform = 2; };
        for (const auto mode : {ngosen::Mode::Sen, ngosen::Mode::Preedit}) {
            const std::string name = mode == ngosen::Mode::Sen ? "Sen" : "Preedit";
            for (const int gap : {30, 0}) {
                for (const auto& [keys, want] : std::vector<std::pair<std::string, std::string>>{
                         {"[[toois]] ", "[tối] "},
                         {"t[[", "t["},
                         {"hoaf[[ ", "hoà[ "},
                         {"[[\b[ ", "ơ "},
                         {"t[[\b ", "t "},
                         {"tr]]\b]ng ", "trưng "},
                         {"ng][i ", "ngươi "},
                     }) {
                    const auto text = typedShort(mode, keys, everywhere, gap);
                    check(text == want, name + ": a bracket typed twice, " + std::to_string(gap) + " ms: " + keys, text);
                }
            }
        }
    }

    void testShortFinals() {
        for (const auto mode : {ngosen::Mode::Sen, ngosen::Mode::Preedit}) {
            const std::string name = mode == ngosen::Mode::Sen ? "Sen" : "Preedit";
            for (const auto& [keys, want] : std::vector<std::pair<std::string, std::string>>{
                     {"khoog saks ak ", "không sách ak "},
                     {"khoog\b ", "khôn "},
                     {"khoog \b\bg ", "không "},
                     {"khoongs anh ", "khống anh "},
                 }) {
                const auto text = typedShortFinals(mode, keys);
                check(text == want, name + ": short finals: " + keys, text);
            }
            const auto text = typedShortFinals(mode, "ah bag ", false);
            check(text == "ah bag ", name + ": short finals off", text);
            const auto joined = typedShort(mode, "bosnhaf ", [](FakeResources&) {});
            check(joined == "bón hà ", name + ": a letter after the tone key goes on with the word", joined);
        }
    }

    void testShortOnsets() {
        const auto onsets = [](FakeResources& r) { r.mutableOptions().shortOnsets = true; };
        const auto all    = [](FakeResources& r) {
            r.mutableOptions().shortOnsets = true;
            r.mutableOptions().shortFinals = true;
        };
        for (const auto mode : {ngosen::Mode::Sen, ngosen::Mode::Preedit}) {
            const std::string name = mode == ngosen::Mode::Sen ? "Sen" : "Preedit";
            for (const int gap : {30, 0}) {
                for (const auto& [keys, want] : std::vector<std::pair<std::string, std::string>>{
                         {"zi zuowcj fair jowf jif qas ", "đi được phải giờ gì quá "},
                         {"qua ddi phair ", "qua đi phải "},
                         {"zalo facebook Jasper js ", "zalo facebook Jasper js "},
                         {"fal\bir ", "phải "},
                         {"zi\buowcj ", "được "},
                         {"zi \b\buowcj ", "được "},
                     }) {
                    const auto text = typedShort(mode, keys, onsets, gap);
                    check(text == want, name + ": short onsets, " + std::to_string(gap) + " ms: " + keys, text);
                }
                const auto text = typedShort(mode, "fair zag qas zugs. ", all, gap);
                check(text == "phải đang quá đúng. ", name + ": every short typing option, " + std::to_string(gap) + " ms", text);
            }
            const auto text = typedShort(mode, "zi fair ", [](FakeResources&) {});
            check(text == "zi fair ", name + ": short onsets off", text);
        }
        const auto whileOff = [](FakeResources& r) {
            r.mutableOptions().shortOnsets          = true;
            r.mutableOptions().shortFinals          = true;
            r.mutableOptions().enableMacro          = true;
            r.mutableOptions().enableMacroInOffMode = true;
            r.setMacros({{"pha", "X"}, {"anh", "Y"}, {"fa", "Z"}});
        };
        const auto text = typedShort(ngosen::Mode::Off, "x ah fa ", whileOff);
        check(text == "x ah Z ", "Off: macros match the keys typed, not a short onset or final", text);
    }

    void testShortTypingInVni() {
        const auto all = [](FakeResources& r) {
            r.mutableOptions().inputMethod = "VNI";
            r.mutableOptions().shortOnsets = true;
            r.mutableOptions().shortFinals = true;
        };
        for (const auto mode : {ngosen::Mode::Sen, ngosen::Mode::Preedit}) {
            const std::string name = mode == ngosen::Mode::Sen ? "Sen" : "Preedit";
            for (const bool keypad : {false, true}) {
                // Preedit leaves the digits of the keypad to the app.
                if (keypad && mode == ngosen::Mode::Preedit)
                    continue;
                for (const auto& [keys, want] : std::vector<std::pair<std::string, std::string>>{
                         {"kho6g co1 nha2 ", "không có nhà "},
                         {"fai3 zi zuo7c5,", "phải đi được,"},
                         {"bah1 mi2\bi3 ", "bánh mỉ "},
                         {"fat2 b52a 5kg ", "fat2 b52a 5kg "},
                         {"fai39\b fai39\b\bi ", "phải phải "},
                     }) {
                    const auto text = typedShort(mode, keys, all, 30, makeField("wayland", true), {}, keypad);
                    check(text == want, name + ": short typing in VNI, keypad " + std::to_string(keypad) + ": " + keys, text);
                }
            }
        }
    }

    std::string typedSymbolKeys(const Field& field, const std::string& keys, const ngosen::test::AppQuirks& quirks = {}, size_t clickAfter = std::string::npos, size_t clickTo = 0,
                                const std::vector<int>& gapsMs = {}, ngosen::Mode mode = ngosen::Mode::Sen) {
        realMode = mode;
        realtextLen.store(0);
        FakeLoop      loop;
        FakeResources resources;
        resources.mutableOptions().enableMacro = true;
        resources.setMacros({{">=", "≥"}});
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, field, quirks);
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        state.activate(mode, false);
        for (size_t i = 0; i < keys.size(); ++i) {
            if (i == clickAfter) {
                g_mouse_clicked.store(true);
                app->moveCursor(clickTo);
                loop.pump(100);
            }
            if (keys[i] == '\b')
                app->type(ngosen::key::BackSpace);
            else if (keys[i] == '\x17')
                app->type(ngosen::key::BackSpace | ngosen::test::WithCtrl);
            else
                app->type(static_cast<uint32_t>(keys[i]));
            loop.pump(i < gapsMs.size() ? gapsMs[i] : 30);
        }
        loop.pump(500);
        return app->text();
    }

    using MacroList = std::vector<std::pair<std::string, std::string>>;

    std::string typedMacroKeys(const Field& field, const std::string& keys, const MacroList& macros, ngosen::Mode mode = ngosen::Mode::Sen, size_t clickAfter = std::string::npos,
                               size_t clickTo = 0, const ngosen::test::AppQuirks& quirks = {}, bool guessing = false, const std::string& inputMethod = "",
                               std::string* preedit = nullptr) {
        realMode = mode;
        realtextLen.store(0);
        FakeLoop      loop;
        FakeResources resources;
        resources.mutableOptions().enableMacro     = true;
        resources.mutableOptions().guessDiacritics = guessing;
        resources.mutableOptions().wideFixing      = guessing;
        if (!inputMethod.empty())
            resources.mutableOptions().inputMethod = inputMethod;
        resources.setMacros(macros);
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, field, quirks);
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        state.activate(mode, false);
        for (size_t i = 0; i < keys.size(); ++i) {
            if (i == clickAfter) {
                g_mouse_clicked.store(true);
                app->moveCursor(clickTo);
                loop.pump(100);
            }
            // \n stands for Ctrl+Enter.
            const uint32_t sym = keys[i] == '\b' ? ngosen::key::BackSpace :
                keys[i] == '\r'                  ? ngosen::key::Return :
                keys[i] == '\n'                  ? ngosen::key::Return | ngosen::test::WithCtrl :
                                                   static_cast<uint32_t>(keys[i]);
            app->type(sym);
            loop.pump(30);
        }
        loop.pump(500);
        if (preedit)
            *preedit = app->shownPreedit();
        return app->text();
    }

    // Types keys into a field whose report the test sets, | marking the cursor; 5 ms after each key comes
    // the report given with it, none if empty. Returns the last commit, or the number of deletions.
    std::string symbolKeysWithReports(const std::string& start, const std::vector<std::pair<uint32_t, std::string>>& keys) {
        FakeLoop      loop;
        FakeResources resources;
        resources.mutableOptions().enableMacro = true;
        resources.setMacros({{">=", "≥"}, {":)", "🙂"}});
        realMode                  = ngosen::Mode::Sen;
        auto                owned = std::make_unique<FakeHost>(loop, makeField("wayland", true));
        auto*               host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        state.activate(ngosen::Mode::Sen, false);
        const auto report = [&](const std::string& text) {
            const size_t at = text.find('|');
            host->setSurrounding(text.substr(0, at) + text.substr(at + 1), static_cast<unsigned int>(ngosen::utf8::length(text.substr(0, at))));
            state.surroundingUpdated();
        };
        report(start);
        for (const auto& [sym, reported] : keys) {
            press(state, sym);
            loop.pump(5);
            if (!reported.empty())
                report(reported);
            loop.pump(25);
        }
        loop.pump(500);
        return host->commits().empty() ? std::to_string(host->deletes().size()) + " deletes" : host->commits().back();
    }

    // `before` typed in one field, then `keys` in another that holds `text`, entered long after or by a quick click.
    std::string symbolKeysInNextField(const Field& field, const std::string& before, const std::string& text, const std::string& keys) {
        FakeLoop      loop;
        FakeResources resources;
        resources.mutableOptions().enableMacro = true;
        resources.setMacros({{"#dc", "địa chỉ"}, {">=", "≥"}});
        realMode                  = ngosen::Mode::Sen;
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, field, ngosen::test::AppQuirks{});
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        state.activate(ngosen::Mode::Sen, true);
        const auto type = [&](const std::string& typed) {
            for (const char c : typed) {
                app->type(c == '\b' ? ngosen::key::BackSpace : static_cast<uint32_t>(c));
                loop.pump(30);
            }
        };
        type(before);
        app->focusNewFieldWith(text, 1000);
        loop.pump(1100);
        type(keys);
        loop.pump(300);
        return app->text();
    }

    void testSymbolMacroAtFieldStart() {
        const Field reports = makeField("wayland", true);
        const Field silent  = makeField("ibus", false);
        for (const Field& field : {reports, silent}) {
            const std::string name = field.surroundingText ? "" : ", in a field that reports no text";
            std::string       text = symbolKeysInNextField(field, "abc", "", "#dc ");
            check(text == "địa chỉ ", "symbol macro: first in a field, after a letter typed in another" + name, text);
            // The click leaves the letter typed before it as the last key.
            text = typedMacroKeys(field, "xin#dc ", {{"#dc", "địa chỉ"}}, ngosen::Mode::Sen, 3, 0);
            check(text == "địa chỉ xin", "symbol macro: after a click" + name, text);
        }
        std::string text = symbolKeysInNextField(reports, "abc", "", ">= ");
        check(text == "≥ ", "symbol macro: symbols only, first in a field", text);
        text = symbolKeysInNextField(reports, "abc", "xin", "#dc ");
        check(text == "xin#dc ", "symbol macro: in a field entered behind a word", text);
        // Erasing a whole word leads back to the Space, focus or click before it.
        for (const std::string keys : {"chafo\b\b\b\b#dc ", "xin chafo\b\b\b\b#dc "}) {
            text = symbolKeysInNextField(silent, "abc", "", keys);
            check(isEndsWith(text, "địa chỉ ") && text.find('#') == std::string::npos, "symbol macro: after an erased word in a field that reports no text", text);
        }
        for (const std::string keys : {"chafo\b\b\b#dc ", "xin \b#dc ", "a b \b\b\b#dc "}) {
            text = symbolKeysInNextField(silent, "abc", "x", keys);
            check(isEndsWith(text, "#dc "), "symbol macro: behind what is left of a word in a field that reports no text", text);
        }
        text = symbolKeysInNextField(silent, "abc", "xin", ">= ");
        check(text == "xin>= ", "symbol macro: symbols only, in a field that reports no text, may follow a word there", text);
    }

    void testSymbolMacro() {
        const Field wayland = makeField("wayland", true);
        std::string text    = typedSymbolKeys(wayland, "1234 >= ", {}, 7, 2);
        check(text == "12 34 >=", "symbol macro: a click away from the symbols leaves the text alone", text);
        text = typedSymbolKeys(wayland, ">=x >= ", {}, 6, 2);
        check(text == ">= x >=", "symbol macro: a click after other symbols ends the run", text);
        text = typedSymbolKeys(wayland, "a >= \b\b>= ");
        check(text == "a ≥ ", "symbol macro: typed again after Backspace deleted it", text);
        text = typedSymbolKeys(wayland, "a >= \x17\x17>= ");
        check(text == "a ≥ ", "symbol macro: typed again after Ctrl+Backspace deleted it", text);
        text = typedSymbolKeys(wayland, "x\b>= ");
        check(text == "≥ ", "symbol macro: typed at a field start after Backspace", text);
        for (const auto mode : {ngosen::Mode::Sen, ngosen::Mode::Preedit}) {
            text = typedMacroKeys(wayland, "a #dc ;tk ;; #dcx x#dc # ", {{"#dc", "địa chỉ"}, {";tk", "số"}, {";;", "hết"}, {"#", "số nhà"}}, mode);
            check(text == "a địa chỉ số hết #dcx x#dc số nhà ", "symbol macro: a key that begins with # or ;", text);
        }
        ngosen::test::AppQuirks nbsp;
        nbsp.reportsTrailingNbsp = true;
        nbsp.resetsAfterCommit   = true;
        text                     = typedSymbolKeys(makeField("dbus", true, "firefox"), "a x\b>= ", nbsp);
        check(text == "a ≥ ", "symbol macro: typed after Backspace where a space is reported as U+00A0", text);
        // A run after Backspace is replaced only if the report followed each of its keys.
        const uint32_t bs = ngosen::key::BackSpace;
        text              = symbolKeysWithReports("a ≥ |", {{bs, "a ≥|"}, {bs, "a |"}, {'>', "a >|"}, {'=', "a >=|"}, {' ', ""}});
        check(text == "≥ ", "symbol macro: a report that follows each key after Backspace", text);
        text = symbolKeysWithReports("a >=|", {{bs, ""}, {'>', ""}, {'=', ""}, {' ', ""}});
        check(text == "0 deletes", "symbol macro: a report from before Backspace shows no word start", text);
        text = symbolKeysWithReports(">=|", {{bs, ""}, {'>', ""}, {'=', ""}, {' ', ""}});
        check(text == "0 deletes", "symbol macro: a report from before Backspace at a field start shows no word start", text);
        text = symbolKeysWithReports("a >=x|", {{bs, ""}, {'>', ""}, {'=', "a >=|"}, {' ', ""}});
        check(text == "0 deletes", "symbol macro: a report that shows only the Backspace", text);
        text = symbolKeysWithReports("a > xx|", {{bs, "a > x|"}, {'>', "a > x>|"}, {'=', "a >=| x>"}, {' ', ""}});
        check(text == "0 deletes", "symbol macro: a click no one reported in the middle of the run", text);
        text = symbolKeysWithReports("( x|]", {{bs, "( |]"}, {':', "( :|]"}, {')', "( :)|]"}, {' ', ""}});
        check(text == "🙂 ", "symbol macro: a closing bracket typed before another symbol after Backspace", text);
        text = symbolKeysWithReports("( x|)", {{bs, "( |)"}, {':', "( :|)"}, {')', "( :)|"}, {' ', ""}});
        check(text == "0 deletes", "symbol macro: a closing bracket the editor stepped over after Backspace", text);
        text = symbolKeysWithReports("(x|]", {{' ', "(x |]"}, {':', "(x :|]"}, {')', "(x :)|]"}, {' ', ""}});
        check(text == "🙂 ", "symbol macro: a closing bracket typed before another symbol after Space", text);
        text = symbolKeysWithReports("(x|)", {{' ', "(x |)"}, {':', "(x :|)"}, {')', "(x :)|"}, {' ', ""}});
        check(text == "0 deletes", "symbol macro: a closing bracket the editor stepped over after Space", text);
        text = symbolKeysWithReports("(x|)", {{' ', "|"}, {':', "(x :|)"}, {')', "(x :)|"}, {' ', ""}});
        check(text == "0 deletes", "symbol macro: an empty first report, then the editor steps over a bracket", text);
        // Chromium reports a window of the text around the cursor, so its far end moves as keys are typed.
        text = symbolKeysWithReports("x|abcdef", {{' ', "x |abcdef"}, {'>', "x >|abcde"}, {'=', "x >=|abcd"}, {' ', ""}});
        check(text == "≥ ", "symbol macro: a report clipped at its far end", text);
        text = symbolKeysWithReports("x|rest", {{' ', "|"}, {'>', "x >|rest"}, {'=', "x >=|rest"}, {' ', ""}});
        check(text == "≥ ", "symbol macro: an empty report at its first key", text);
        text = symbolKeysWithReports("(x|)", {{' ', "(x |)"}, {':', "|"}, {')', "(x :)|"}, {' ', ""}});
        check(text == "0 deletes", "symbol macro: a report behind the keys when the editor steps over a bracket", text);
        text = symbolKeysWithReports("x|=rest", {{' ', "x |=rest"}, {'>', "x >|=rest"}, {'=', "x >=|=rest"}, {' ', ""}});
        check(text == "≥ ", "symbol macro: typed before the same symbol, which no editor steps over", text);
        text = symbolKeysWithReports("a x| first", {{bs, "a | first"}, {'>', "a >| first"}, {'=', "a >=| second"}, {' ', ""}});
        check(text == "0 deletes", "symbol macro: a line report from a line clicked to after Backspace", text);
        text = symbolKeysWithReports("( x|)", {{bs, "( |)"}, {':', "( :|"}, {')', "( :)|"}, {' ', ""}});
        check(text == "0 deletes", "symbol macro: a bracket gone from the report after Backspace", text);
        const std::string longLine(300, 'b');
        text = symbolKeysWithReports("a x|" + longLine, {{bs, "a |" + longLine.substr(1)}, {'>', "a >|" + longLine.substr(2)}, {'=', "a >=|" + longLine.substr(3)}, {' ', ""}});
        check(text == "≥ ", "symbol macro: a report clipped at its far end after Backspace", text);
        text = symbolKeysWithReports("a x| // shared header first",
                                     {{bs, "a | // shared header first"}, {'>', "a >| // shared header first"}, {'=', "a >=| // shared header second"}, {' ', ""}});
        check(text == "0 deletes", "symbol macro: a line report from a line with the same start after Backspace", text);
        text = symbolKeysWithReports("a|", {{' ', "a |"}, {':', ""}, {')', "a :)|"}, {' ', ""}});
        check(text == "🙂 ", "symbol macro: a closing mark typed before a late report shows the key before it", text);
        text = symbolKeysWithReports("x|>", {{' ', "x |>"}, {'>', "x >|"}, {'=', "x >=|"}, {' ', ""}});
        check(text == "0 deletes", "symbol macro: an angle bracket the editor stepped over", text);
        for (const std::string mark : {"\u200b", "\ufeff"}) {
            text = symbolKeysWithReports(mark + "|", {{'>', mark + ">|"}, {'=', mark + ">=|"}, {' ', ""}});
            check(text == "≥ ", "symbol macro: after a character the editor hides at the line start", text);
        }
        text = typedSymbolKeys(wayland, "/>= ");
        check(text == "/>= ", "symbol macro: a path after a slash keeps its symbols", text);
        ngosen::test::AppQuirks firefox;
        firefox.resetsAfterCommit = true;
        text                      = typedSymbolKeys(makeField("dbus", true, "firefox"), "a >= ", firefox);
        check(text == "a ≥ ", "symbol macro: a field that resets after each key still gets it", text);
        text = typedSymbolKeys(makeField("dbus", true, "firefox"), "a >= ", firefox, std::string::npos, 0, {}, ngosen::Mode::Preedit);
        check(text == "a ≥ ", "symbol macro: a field that resets after each commit still gets it in Preedit", text);
        text = typedSymbolKeys(makeField("dbus", true, "firefox"), "ab >= ", firefox, 2, 1);
        check(text == "a ≥ b", "symbol macro: a field that resets after each key still gets it before other text", text);
        const Field noReport = makeField("ibus", false);
        text                 = typedSymbolKeys(noReport, ">= ");
        check(text == ">= ", "symbol macro: a field that reports no text keeps the symbols", text);
        {
            FakeResources resources;
            resources.mutableOptions().outputCharset = "Unicode tổ hợp";
            resources.mutableOptions().enableMacro   = true;
            resources.setMacros({{"vn", "Việt"}, {">=", "Việt"}});
            const std::vector<uint32_t> keys{'v', 'n', ' ', '>', '=', ' '};
            const std::string           text = ngosen::test::typeInApp(resources, makeField("dbus", true, "firefox"), {}, keys, std::vector<int>(keys.size(), 50));
            const std::string           word = text.substr(0, text.find(' '));
            check(word != "Việt" && text == word + " " + word + " ", "symbol macro: its text comes in the output charset as a word macro's", text);
        }
        {
            FakeLoop      loop;
            FakeResources resources;
            resources.mutableOptions().enableMacro = true;
            resources.setMacros({{">=", "≥"}});
            auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("dbus", true, "firefox"), ngosen::test::AppQuirks{});
            auto*               app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            realMode = ngosen::Mode::Sen;
            app->focusNewFieldWith("x\u00a0", 30);
            loop.pump(100);
            for (const char c : std::string(">= ")) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(30);
            }
            loop.pump(300);
            check(app->text() == "x\u00a0≥ ", "symbol macro: a no-break space before it is a word start", app->text());
        }
        {
            FakeResources resources;
            resources.mutableOptions().enableMacro                    = true;
            resources.mutableOptions().autoCapitalizeAfterPunctuation = true;
            resources.setMacros({{"?", "hỏi"}});
            const std::vector<uint32_t> keys{'a', ' ', '?', ' ', 'b', ' '};
            const std::string           text = ngosen::test::typeInApp(resources, makeField("wayland", true), {}, keys, std::vector<int>(keys.size(), 50));
            check(text == "a hỏi b ", "symbol macro: a question mark it replaced starts no sentence", text);
        }
        Field password    = makeField("wayland", true);
        password.password = true;
        text              = typedSymbolKeys(password, ">= ");
        check(text == ">= ", "symbol macro: a password field keeps the symbols", text);
        text = typedSymbolKeys(makeField("ibus", true, "SDL_App"), ">= ");
        check(text == ">= ", "symbol macro: a field that cannot delete keeps the symbols", text);
    }

    void testMixedMacro() {
        const Field     wayland = makeField("wayland", true);
        const MacroList macros{{"g.h", "GitHub"}, {"l.a", "L.A"}, {"a", "anh"}, {"c/o", "care of"}, {"dd.x", "X"}};
        const auto      typed = [&](const std::string& keys) { return typedMacroKeys(wayland, keys, macros); };
        std::string     text  = typed("g.h ");
        check(text == "GitHub ", "mixed macro: letters and a dot", text);
        text = typed("x g.h ");
        check(text == "x GitHub ", "mixed macro: after a word", text);
        text = typed("G.H ");
        check(text == "GITHUB ", "mixed macro: a key in capitals gives capitals", text);
        text = typed("l.a ");
        check(text == "L.A ", "mixed macro: comes before a macro on its last letters", text);
        text = typed("(g.h ");
        check(text == "(GitHub ", "mixed macro: after an opening bracket", text);
        text = typed("c/o ");
        check(text == "care of ", "mixed macro: a slash inside the key", text);
        text = typed("x\bg.h ");
        check(text == "GitHub ", "mixed macro: at a field start after Backspace", text);
        text = typedMacroKeys(wayland, "g.h ", macros, ngosen::Mode::Preedit);
        check(text == "GitHub ", "mixed macro: in Preedit", text);
        std::string left;
        text = typedMacroKeys(wayland, "g.h ", macros, ngosen::Mode::Preedit, std::string::npos, 0, {}, false, "", &left);
        check(left.empty(), "mixed macro: no preedit left in Preedit", left);
        text = typedMacroKeys(wayland, "'g.h ", macros, ngosen::Mode::Preedit, std::string::npos, 0, {}, false, "VIQR");
        check(text == "'g.h ", "mixed macro: after a symbol VIQR keeps in the preedit", text);
        text = typedMacroKeys(wayland, "x\bg.h ", macros, ngosen::Mode::Preedit);
        check(text == "GitHub ", "mixed macro: in Preedit after Backspace", text);
        text = typedMacroKeys(wayland, "x\b(c) ", {{"(c)", "©"}}, ngosen::Mode::Preedit);
        check(text == "© ", "mixed macro: ending in a bracket in Preedit after Backspace", text);
        text = typedMacroKeys(wayland, "a> ", {{"a>", "arrow"}}, ngosen::Mode::Preedit);
        check(text == "arrow ", "mixed macro: ending in a closing mark at a field start in Preedit", text);
        for (const auto mode : {ngosen::Mode::Sen, ngosen::Mode::Preedit}) {
            text = typedMacroKeys(wayland, "x (c) ", {{"(c)", "©"}}, mode);
            check(text == "x © ", "mixed macro: ending in a closing bracket", text);
        }
        ngosen::test::AppQuirks firefox;
        firefox.resetsAfterCommit = true;
        for (const auto mode : {ngosen::Mode::Sen, ngosen::Mode::Preedit}) {
            text = typedMacroKeys(makeField("dbus", true, "firefox"), "a g.h ", macros, mode, std::string::npos, 0, firefox);
            check(text == "anh GitHub ", "mixed macro: a field that resets after each commit", text);
        }
        text = typedMacroKeys(wayland, "g.h ", macros, ngosen::Mode::Sen, std::string::npos, 0, {}, true);
        check(text == "GitHub ", "mixed macro: with diacritic guessing and wide fixing on", text);
        text = typed("xg.h ");
        check(text == "xg.h ", "mixed macro: not at a word start", text);
        text = typedMacroKeys(wayland, "a.g.h ", {{"g.h", "GitHub"}});
        check(text == "a.g.h ", "mixed macro: letters before the key", text);
        text = typed("g.hx ");
        check(text == "g.hx ", "mixed macro: a longer run is not the key", text);
        text = typed("dd.x ");
        check(text == "đ.x ", "mixed macro: text Telex changed is not the key", text);
        text = typedMacroKeys(wayland, "g.hx  ", macros, ngosen::Mode::Sen, 5, 3);
        check(text == "g.h x ", "mixed macro: a click back after it leaves it alone", text);
        Field password    = makeField("wayland", true);
        password.password = true;
        text              = typedMacroKeys(password, "g.h ", macros);
        check(text == "g.h ", "mixed macro: a password field keeps the key", text);
        Field terminal    = makeField("wayland", true);
        terminal.terminal = true;
        text              = typedMacroKeys(terminal, "g.h ", macros);
        check(text == "g.h ", "mixed macro: a terminal keeps the key", text);
        const Field noReport = makeField("ibus", false);
        text                 = typedMacroKeys(noReport, "g.h ", macros);
        check(text == "g.h ", "mixed macro: a field that reports no text keeps the key at its start", text);
        text = typedMacroKeys(noReport, "x g.h ", macros);
        check(text == "x GitHub ", "mixed macro: a field that reports no text, after a typed space", text);
        text = typedMacroKeys(noReport, "x c/o ", macros);
        check(text == "x care of ", "mixed macro: a field that reports no text, with a slash", text);
        text = typedMacroKeys(noReport, "x >= ", {{">=", "≥"}});
        check(text == "x ≥ ", "symbol macro: a field that reports no text, after a typed space", text);
        text = typedMacroKeys(noReport, "x g.h ", macros, ngosen::Mode::Preedit);
        check(text == "x GitHub ", "mixed macro: a field that reports no text, in Preedit", text);
        ngosen::test::AppQuirks showsEnter;
        showsEnter.showsEnter = true;
        text                  = typedMacroKeys(noReport, "x\rg.h ", macros, ngosen::Mode::Sen, std::string::npos, 0, showsEnter);
        check(text == "x\nGitHub ", "mixed macro: a field that reports no text, after Enter", text);
        text = typedMacroKeys(noReport, "x g.h ", macros, ngosen::Mode::Sen, 2, 1);
        check(text == "xg.h  ", "mixed macro: a field that reports no text, after a click", text);
        text = typedMacroKeys(noReport, "x x\bg.h ", macros);
        check(text == "x g.h ", "mixed macro: a field that reports no text, after Backspace", text);
        {
            FakeLoop      loop;
            FakeResources resources;
            resources.mutableOptions().enableMacro = true;
            resources.setMacros(macros);
            auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, noReport, ngosen::test::AppQuirks{});
            auto*               app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            realMode = ngosen::Mode::Sen;
            state.activate(ngosen::Mode::Sen, false);
            for (const char c : std::string("x ")) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(30);
            }
            app->focusNewFieldWith("ab", 30);
            loop.pump(100);
            for (const char c : std::string("g.h ")) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(30);
            }
            loop.pump(300);
            check(app->text() == "abg.h ", "mixed macro: a field that reports no text, after a focus move", app->text());
        }
        {
            // The wait ends while no field has focus, so the replacement and its Space are dropped.
            FakeLoop      loop;
            FakeResources resources;
            resources.mutableOptions().enableMacro = true;
            resources.setMacros({{"vn", "VN"}, {"g.h", "GitHub"}});
            auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, noReport, ngosen::test::AppQuirks{});
            auto*               app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            realMode = ngosen::Mode::Sen;
            state.activate(ngosen::Mode::Sen, false);
            for (const char c : std::string("vn ")) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(5);
            }
            app->focusNewFieldWith("ABCD", 80);
            loop.pump(150);
            for (const char c : std::string("g.h ")) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(100);
            }
            check(app->text() == "ABCDg.h ", "mixed macro: after a replacement dropped with the focus", app->text());
        }
        {
            // Slow enough that no key waits for the change Telex makes.
            const std::string           typed = "x dd.dd.x ";
            const std::vector<uint32_t> keys(typed.begin(), typed.end());
            FakeResources               resources;
            resources.mutableOptions().enableMacro = true;
            resources.setMacros({{"dd.dd.x", "Y"}});
            text = ngosen::test::typeInApp(resources, noReport, {}, keys, std::vector<int>(keys.size(), 150));
            check(text == "x đ.đ.x ", "mixed macro: a field that reports no text, with letters Telex changed", text);
        }
        text = typedMacroKeys(noReport, "x g.h ", {{"g", "gờ"}, {"g.h", "GitHub"}});
        check(text.find("GitHub") == std::string::npos && isStartsWith(text, "x "), "mixed macro: a field that reports no text, with a word macro before the symbol", text);
        text = typedMacroKeys(noReport, "x\ng.h ", macros);
        check(text == "xg.h ", "mixed macro: a field that reports no text, after Ctrl+Enter", text);
        // Sublime Text; GTK 3 takes keys from the input method, GTK 4 does not.
        ngosen::test::AppQuirks staysEmpty;
        staysEmpty.reportsEmptyText = true;
        const auto typedUnseen      = [&](const std::string& program, bool takesKeys, int gapMs = 100) {
            Field field                       = makeField("dbus", true, program);
            field.keyEventOrderFix            = takesKeys;
            const std::string           typed = "x g.h ";
            const std::vector<uint32_t> keys(typed.begin(), typed.end());
            FakeResources               resources;
            resources.mutableOptions().enableMacro = true;
            resources.setMacros(macros);
            return ngosen::test::typeInApp(resources, field, staysEmpty, keys, std::vector<int>(keys.size(), gapMs));
        };
        text = typedUnseen("sublime_text", true);
        check(text == "x GitHub ", "mixed macro: a field that only reports itself empty", text);
        text = typedUnseen("sublime_text", true, 40);
        check(text == "x GitHub ", "mixed macro: a field that only reports itself empty, typed fast", text);
        text = typedUnseen("editor", true);
        check(text == "x g.h ", "mixed macro: a field that is empty so far, whose report may be late", text);
        {
            ngosen::test::AppQuirks late;
            late.lagMs             = 220;
            late.backspacesSkipLag = true;
            Field slow             = makeField("ibus", true, "firefox");
            slow.keyEventOrderFix  = true;
            FakeResources resources;
            resources.mutableOptions().enableMacro = true;
            resources.setMacros({{">=", "≥"}});
            text = ngosen::test::typeInApp(resources, slow, late, {0xff53, 'x', ' ', '>', '=', ' '}, {500, 50, 50, 50, 50, 50});
            check(text == "x >= ", "mixed macro: a late report after an arrow key and a pause", text);
        }
        text = typedUnseen("sublime_text", false);
        check(text == "x g.h ", "mixed macro: a field that only reports itself empty and takes no keys", text);
        text = typedUnseen("konsole", true);
        check(text == "x g.h ", "mixed macro: a terminal that only reports itself empty", text);
        text = typedUnseen("code", true);
        check(text == "x g.h ", "mixed macro: a code editor's field that may be its terminal", text);
        {
            // A key that waited for a report counted in the run before it was held.
            FakeLoop      loop;
            FakeResources resources;
            resources.mutableOptions().enableMacro = true;
            resources.setMacros({{"g.aa", "GA"}});
            Field field               = makeField("ibus", true, "firefox");
            field.keyEventOrderFix    = true;
            auto                owned = std::make_unique<FakeHost>(loop, field);
            auto*               host  = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            realMode         = ngosen::Mode::Sen;
            const auto press = [&](char key) {
                ngosen::test::FakeKey down(static_cast<uint32_t>(key));
                state.keyEvent(down);
                ngosen::test::FakeKey up(static_cast<uint32_t>(key), true);
                state.keyEvent(up);
            };
            const auto report = [&](const std::string& shown) {
                host->setSurrounding(shown, static_cast<unsigned int>(shown.size()));
                state.surroundingUpdated();
            };
            const std::string typed = "x g.a";
            for (size_t i = 0; i < typed.size(); ++i) {
                press(typed[i]);
                report(typed.substr(0, i + 1));
                loop.pump(20);
            }
            report("x g.");
            press('a');
            host->forgetSurrounding();
            state.surroundingUpdated();
            loop.pump(400);
            report("x g.aa");
            press(' ');
            loop.pump(400);
            const auto& commits = host->commits();
            check(std::find(commits.begin(), commits.end(), "GA ") != commits.end(), "mixed macro: a letter held until a report is counted once",
                  commits.empty() ? "" : commits.back());
        }
        const MacroList inARow{{"vn", "VN"}, {"g.h", "GitHub"}, {">=", "≥"}};
        // The first letter comes before the macro before it is in the field.
        text = typedMacroKeys(noReport, "vn g.h ", inARow);
        check(text == "VN GitHub ", "mixed macro: typed fast after a word macro", text);
        {
            // Excel in Chrome on X11.
            ngosen::test::AppQuirks bounces;
            bounces.awayAfterDeletionMs       = 1;
            bounces.leavesAfterDeletionMs     = 5;
            bounces.backBetweenLeavesMs       = 6;
            bounces.leavesPerDeletedChar      = true;
            const std::string           typed = "vn g.h >= ";
            const std::vector<uint32_t> keys(typed.begin(), typed.end());
            FakeResources               resources;
            resources.mutableOptions().enableMacro = true;
            resources.setMacros(inARow);
            text = ngosen::test::typeInApp(resources, noReport, bounces, keys, std::vector<int>(keys.size(), 200));
            check(text == "VN GitHub ≥ ", "mixed macro: macros in a row in a field that bounces focus on edits", text);
            bounces.resetsBeforeLeaving = true;
            text                        = ngosen::test::typeInApp(resources, noReport, bounces, keys, std::vector<int>(keys.size(), 200));
            check(text == "VN GitHub ≥ ", "mixed macro: macros in a row, with a reset before focus leaves", text);
            bounces.resetsBeforeLeaving = false;
            bounces.showsEnter          = true;
            const std::vector<uint32_t> afterEnter{'v', 'n', ngosen::key::Return, 'g', '.', 'h', ' '};
            text = ngosen::test::typeInApp(resources, noReport, bounces, afterEnter, std::vector<int>(afterEnter.size(), 200));
            check(text.find("GitHub") == std::string::npos, "mixed macro: after an Enter the focus move may have dropped", text);
        }
        text = typedMacroKeys(makeField("xim", false, "xfce4-terminal"), "x >= ", {{">=", "≥"}});
        check(text == "x >= ", "symbol macro: a terminal that reports no text and sets no flag", text);
        {
            FakeLoop      loop;
            FakeResources resources;
            resources.mutableOptions().enableMacro = true;
            resources.setMacros(macros);
            auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, noReport, ngosen::test::AppQuirks{});
            auto*               app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            realMode = ngosen::Mode::Sen;
            state.activate(ngosen::Mode::Sen, false);
            for (const char c : std::string("x g.h")) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(30);
            }
            app->focusNewFieldWith("ABCD", 30);
            loop.pump(100);
            app->type(' ');
            loop.pump(300);
            check(app->text() == "ABCD ", "mixed macro: a field that reports no text, focus moved inside the key", app->text());
        }
        {
            const std::vector<uint32_t> keys{'x', ' ', '>', '=', ' ', 'x', 'g', '.', 'h', ' '};
            std::vector<int>            gaps(keys.size(), 30);
            gaps[4] = 1;
            FakeResources resources;
            resources.mutableOptions().enableMacro = true;
            resources.setMacros({{">=", "≥"}, {"g.h", "GitHub"}});
            text = ngosen::test::typeInApp(resources, noReport, {}, keys, gaps);
            check(text == "x ≥ xg.h ", "mixed macro: a field that reports no text, a key replayed after a replacement", text);
        }
        {
            const std::vector<uint32_t> keys{'x', ' ', '>', '=', ' ', ngosen::key::BackSpace, '>', '=', ' '};
            std::vector<int>            gaps(keys.size(), 30);
            gaps[4] = 1;
            FakeResources resources;
            resources.mutableOptions().enableMacro = true;
            resources.setMacros({{">=", "≥"}});
            text = ngosen::test::typeInApp(resources, noReport, {}, keys, gaps);
            check(text == "x ≥>= ", "symbol macro: a field that reports no text, Backspace replayed after a replacement", text);
        }
        text = typedMacroKeys(noReport, "x g.h ", {{"g", "g!"}, {"g.h", "GitHub"}});
        check(text.find("GitHub") == std::string::npos, "mixed macro: a field that reports no text, a word macro that adds a symbol", text);
        {
            FakeLoop      loop;
            FakeResources resources;
            resources.mutableOptions().enableMacro = true;
            resources.setMacros({{">=", "≥"}});
            auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, noReport, ngosen::test::AppQuirks{});
            auto*               app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            realMode = ngosen::Mode::Sen;
            state.activate(ngosen::Mode::Sen, false);
            for (const char c : std::string("x >=")) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(30);
            }
            state.deactivate(false);
            app->moveCursor(1);
            state.activate(ngosen::Mode::Sen, false);
            loop.pump(30);
            app->type(' ');
            loop.pump(300);
            check(app->text() == "x  >=", "symbol macro: a field that reports no text, another input method moved the cursor", app->text());
        }
        {
            FakeLoop      loop;
            FakeResources resources;
            resources.mutableOptions().enableMacro = true;
            resources.setMacros({{">=", "≥"}});
            auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, noReport, ngosen::test::AppQuirks{});
            auto*               app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            realMode = ngosen::Mode::Sen;
            state.activate(ngosen::Mode::Sen, false);
            for (const char c : std::string("xyz >=")) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(30);
            }
            app->moveCursor(1);
            state.appReset();
            loop.pump(30);
            app->type(' ');
            loop.pump(300);
            check(app->text() == "x yz >=", "symbol macro: a field that reports no text, the app moved the cursor and reset", app->text());
        }
        for (const bool keepsWord : {true, false}) {
            FakeLoop      loop;
            FakeResources resources;
            resources.mutableOptions().enableMacro = true;
            resources.setMacros(macros);
            auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, noReport, ngosen::test::AppQuirks{});
            auto*               app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            realMode = ngosen::Mode::Sen;
            state.activate(ngosen::Mode::Sen, false);
            for (const char c : std::string("xyz g.h")) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(30);
            }
            app->moveCursor(3);
            // The frontend drops the trust on a reset that keeps the open word; the mode menu resets the state.
            if (keepsWord)
                state.forgetTypedBreak();
            else
                state.reset(false);
            loop.pump(30);
            app->type(' ');
            loop.pump(300);
            check(app->text() == "xyz  g.h", std::string("mixed macro: a field that reports no text, a reset ") + (keepsWord ? "that keeps the word" : "of the state"),
                  app->text());
        }
        text = typedMacroKeys(wayland, "x\n>= ", {{">=", "≥"}}, ngosen::Mode::Sen, std::string::npos, 0, showsEnter);
        check(text == "x\n≥ ", "symbol macro: after Ctrl+Enter in a field that reports it", text);
        {
            FakeLoop      loop;
            FakeResources resources;
            resources.mutableOptions().enableMacro = true;
            resources.setMacros(macros);
            auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, noReport, ngosen::test::AppQuirks{});
            auto*               app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            realMode = ngosen::Mode::Sen;
            state.activate(ngosen::Mode::Sen, false);
            for (const char c : std::string("x g.h")) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(30);
            }
            // Another fcitx5 addon, as the clipboard, commits on its own.
            app->commitText("CLIP");
            loop.pump(30);
            app->type(' ');
            loop.pump(300);
            check(app->text() == "x g.hCLIP ", "mixed macro: a field that reports no text, after another addon's commit", app->text());
        }
        text = typedMacroKeys(noReport, "x )= ", {{")=", "X"}});
        check(text == "x )= ", "symbol macro: a field that reports no text, starting with a closing mark", text);
    }

    void testDoubleHyphen() {
        std::string text = typedHyphens(makeField("wayland", true));
        check(text == "a—b ", "double hyphen: two hyphens give an em dash", text);
        for (const auto mode : {ngosen::Mode::Preedit, ngosen::Mode::Sen}) {
            text = typedHyphens(makeField("wayland", true), "+- a +-- b ", {{"+-", "±"}}, mode);
            check(text == "± a +— b ", "double hyphen: a dash ends a macro key of symbols", text);
            Field terminal    = makeField("wayland", true);
            terminal.terminal = true;
            text              = typedHyphens(terminal, "a +- b ", {{"+-", "±"}}, mode);
            check(text == "a +- b ", "macro: a terminal keeps a key of symbols as typed", text);
        }
        Field terminal    = makeField("wayland", true);
        terminal.terminal = true;
        text              = typedHyphens(terminal);
        check(text == "a--b ", "double hyphen: a terminal keeps --, as in git push --force", text);
        Field url = makeField("wayland", true);
        url.url   = true;
        text      = typedHyphens(url);
        check(text == "a--b ", "double hyphen: an address bar keeps --", text);
        text = typedHyphens(makeField("xim", false, "xterm"));
        check(text == "a--b ", "double hyphen: xterm keeps --", text);
        text = typedHyphens(makeField("ibus", true, "gtk4-im:ptyxis"));
        check(text == "a--b ", "double hyphen: Ptyxis under GTK4 keeps --", text);
        Field fcitxGtk4 = makeField("dbus", true, "ptyxis");
        text            = typedHyphens(fcitxGtk4);
        check(text == "a--b ", "double hyphen: Ptyxis under fcitx5's GTK4 module keeps --", text);
        text = typedHyphens(makeField("ibus", true, "gtk4-im:gedit"));
        check(text == "a—b ", "double hyphen: another GTK4 app still gets the em dash", text);
        text = typedHyphens(makeField("xim", false, "emacs"));
        check(text == "a—b ", "double hyphen: another XIM app still gets the em dash", text);
    }

    void testHeldSpaceReopensWord() {
        FakeResources     resources;
        const std::string text = typeWithHeldKey(resources, "vieetj \bs", 6);
        check(text == "viết", "ibus: backspace after a held space reopens the word", text);
    }

    // `keys` typed in a GNOME field that reports no text, `gaps[i]` ms after the key before.
    std::string typeInSilentIbusField(const std::vector<uint32_t>& keys, const std::vector<int>& gaps) {
        ngosen::test::AppQuirks quirks;
        quirks.reportsEmptyText = true;
        quirks.commitLagMs      = 5;
        quirks.showsEnter       = true;
        return ngosen::test::typeInApp(makeField("ibus", true), quirks, keys, gaps);
    }

    void testEnterDuringTimedWaitFollowsCommit() {
        const std::string text = typeInSilentIbusField({'l', 'o', 'o', 'x', 0xff0d, 'b'}, {100, 100, 100, 2, 100, 100});
        check(text == "lỗ\nb", "ibus: an Enter typed during a timed wait goes after the commit", text);
        const std::string moved = typeInSilentIbusField({'l', 'o', 'o', 'x', ngosen::key::Left, 'b'}, {100, 100, 100, 2, 100, 100});
        check(moved == "lbỗ", "ibus: Left typed during a timed wait moves the cursor after the commit", moved);
    }

    // Under GNOME Shell the app takes an Enter forwarded after an edit later than a commit sent just behind it.
    void testLetterAfterForwardedEnterStaysBelow() {
        const std::vector<uint32_t>   keys{'n', 'h', 'a', 'f', ngosen::key::Return, 'a'};
        const ngosen::test::AppQuirks quirks{.reportDelayMs = 60, .showsEnter = true, .keyLagMs = 4};
        const std::string             text = ngosen::test::typeInApp(makeField("ibus", true, "firefox"), quirks, keys, std::vector<int>(keys.size(), 5));
        check(text == "nhà\na", "ibus: a letter typed after an Enter the edit held stays on the next line", text);
    }

    void testBackspaceDuringTimedWaitFollowsCommit() {
        const std::string once = typeInSilentIbusField({'l', 'o', 'o', 'x', 0xff08, 'a'}, {100, 100, 100, 2, 100, 100});
        check(once == "la", "ibus: a backspace typed during a timed wait deletes the new letter", once);
        const std::string twice = typeInSilentIbusField({'l', 'o', 'o', 'x', 0xff08, 0xff08, 'a'}, {100, 100, 100, 2, 30, 100, 100});
        check(twice == "a", "ibus: two quick backspaces after a timed wait delete the word", twice);
    }

    void testMacroKeepsSpace() {
        FakeResources resources;
        resources.setMacros({{"e", "em"}, {"ko", "không"}});
        const std::vector<uint32_t> keys{'e', ' ', 'k', 'o', ' ', 'a'};
        const std::string           text = ngosen::test::typeInApp(resources, makeField("wayland", true), {}, keys, std::vector<int>(keys.size(), 100));
        check(text == "em không a", "macro keeps its space", text);
    }

    // An Enter after a macro reaches the app once, after the expansion, in fields that take edits in several steps.
    void testMacroEnterReachesAppOnce() {
        const auto typed = [](Field field, ngosen::test::AppQuirks quirks, int lastGapMs) {
            realMode = ngosen::Mode::Sen;
            FakeLoop      loop;
            FakeResources resources;
            resources.setMacros({{"ko", "không"}});
            field.appNameCurrent      = true;
            quirks.showsEnter         = true;
            auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, field, quirks);
            auto*               app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            state.activate(ngosen::Mode::Sen, true);
            app->type('k');
            loop.pump(160);
            app->type('o');
            loop.pump(lastGapMs);
            app->type(ngosen::key::Return);
            loop.pump(1000);
            return app->text();
        };
        std::string             text;
        ngosen::test::AppQuirks sdl;
        sdl.takesXTest         = true;
        sdl.dropsForwardedKeys = true;
        setXTestSenderForTest([](int) { return true; });
        text = typed(makeField("dbus", false, "Medieval2"), sdl, 180);
        setXTestSenderForTest({});
        check(text == "ko\n", "macro Enter: an app that drops sent keys keeps the word and gets its Enter", text);
        Field ptyxis    = makeField("dbus", false, "org.gnome.Ptyxis");
        ptyxis.terminal = true;
        ngosen::test::AppQuirks del;
        del.erasesOnDel = true;
        setXTestSenderForTest([](int) { return true; });
        text = typed(ptyxis, del, 180);
        setXTestSenderForTest({});
        check(text == "không\n", "macro Enter: a terminal that erases with DEL still expands on X11", text);

        // Calc moves to the next cell on Enter and reports it empty while the expansion waits.
        realMode = ngosen::Mode::Sen;
        FakeLoop      loop;
        FakeResources resources;
        resources.setMacros({{"ko", "không"}});
        Field calc                = makeField("wayland", true, "libreoffice-calc");
        calc.appNameCurrent       = true;
        auto                owned = std::make_unique<FakeHost>(loop, calc);
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        state.activate(ngosen::Mode::Sen, true);
        const auto press = [&](uint32_t sym) {
            FakeKey key(sym);
            state.keyEvent(key);
            return key.accepted();
        };
        press('k');
        loop.pump(22);
        host->setSurrounding("k", 1);
        state.surroundingUpdated();
        loop.pump(10);
        press('o');
        loop.pump(22);
        host->setSurrounding("ko", 2);
        state.surroundingUpdated();
        loop.pump(10);
        const bool taken = press(ngosen::key::Return);
        host->setSurrounding("", 0);
        state.surroundingUpdated();
        loop.pump(1000);
        size_t enters = taken ? 0 : 1;
        for (const auto& key : host->forwarded())
            enters += key.key == ngosen::EditKey::Return && !key.release;
        check(enters == 1, "macro Enter: an empty report from the next cell sends one Enter", std::to_string(enters) + " Enters");
    }

    // Enter on a word the app completed takes the selected suggestion, so the word is not changed (#1404).
    void testEnterKeepsSelectedSuggestion() {
        for (const bool url : {true, false}) {
            for (const bool suggested : {true, false}) {
                realMode = ngosen::Mode::Sen;
                realtextLen.store(0);
                FakeLoop      loop;
                FakeResources resources;
                resources.setMacros({{"g", "giờ"}});
                Field field = makeField("wayland", true);
                field.url   = url;
                ngosen::test::AppQuirks quirks;
                quirks.showsEnter         = true;
                auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, field, quirks);
                auto*               app   = owned.get();
                ngosen::TypingState state(&resources, std::move(owned));
                app->attach(&state);
                app->type('g');
                loop.pump(30);
                if (suggested)
                    app->suggest("ithub.com", true);
                loop.pump(30);
                app->type(ngosen::key::Return);
                loop.pump(300);
                // The fake app takes Enter as a plain field does: it replaces the selection.
                const std::string want = suggested ? "g\n" : "giờ\n";
                check(app->text() == want,
                      std::string("Enter on a suggestion: ") + (url ? "address bar, " : "plain field, ") + (suggested ? "selected suggestion" : "no suggestion"), app->text());
            }
        }
    }

    // A macro typed right before Enter expands, and the Enter reaches the app after the expansion.
    void testMacroBeforeEnter() {
        struct Case {
            const char* name;
            Field       field;
            int         lagMs;
        };
        const Case cases[] = {
            {"sen, field reports text", makeField("wayland", true), 0},
            {"sen, field reports nothing", makeField("wayland", false), 0},
            {"sen, slow field", makeField("wayland", true), 5},
        };
        for (const auto& c : cases) {
            FakeResources resources;
            resources.setMacros({{"dc", "được"}});
            ngosen::test::AppQuirks quirks;
            quirks.showsEnter = true;
            quirks.lagMs      = c.lagMs;
            const std::vector<uint32_t> keys{'d', 'c', ngosen::key::Return, 'a'};
            const std::string           text = ngosen::test::typeInApp(resources, c.field, quirks, keys, std::vector<int>(keys.size(), 100));
            check(text == "được\na", std::string("macro before Enter: ") + c.name, text);
        }
        FakeResources resources;
        resources.setMacros({{"dc", "được"}});
        ngosen::test::AppQuirks quirks;
        quirks.showsEnter = true;
        const std::vector<uint32_t> word{'t', 'i', 'e', 'e', 'n', 'g', 's', ngosen::key::Return};
        const std::string           text = ngosen::test::typeInApp(resources, makeField("wayland", true), quirks, word, std::vector<int>(word.size(), 100));
        check(text == "tiếng\n", "macro before Enter: a plain word stays", text);

        Field shell       = makeField("ibus", true);
        shell.sendsNoKeys = true;
        FakeResources shellResources;
        shellResources.setMacros({{"dc", "được"}});
        ngosen::test::AppQuirks lossy;
        lossy.showsEnter         = true;
        lossy.dropsForwardedKeys = true;
        const std::vector<uint32_t> keys{'d', 'c', ngosen::key::Return, 'a'};
        const std::string           kept = ngosen::test::typeInApp(shellResources, shell, lossy, keys, std::vector<int>(keys.size(), 100));
        check(kept == "được\na", "macro before Enter: a field that loses sent keys still gets its Enter", kept);

        FakeResources stuckResources;
        stuckResources.setMacros({{"dc", "được"}});
        ngosen::test::AppQuirks shows;
        shows.showsEnter               = true;
        const std::string cannotDelete = ngosen::test::typeInApp(stuckResources, makeField("dbus", false), shows, keys, std::vector<int>(keys.size(), 100));
        check(cannotDelete == "dc\na", "macro before Enter: a field nothing can delete in keeps the word and its Enter", cannotDelete);

        realMode = ngosen::Mode::Preedit;
        FakeLoop      loop;
        FakeResources preeditResources;
        preeditResources.setMacros({{"dc", "được"}});
        auto                owned = std::make_unique<FakeHost>(loop, makeField("wayland", true));
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&preeditResources, std::move(owned));
        press(state, 'd');
        press(state, 'c');
        press(state, ngosen::key::Return);
        loop.pump(100);
        std::string forwarded;
        for (const auto& key : host->forwarded())
            forwarded += std::string(key.key == ngosen::EditKey::Return ? "Return" : "other") + (key.release ? " up;" : " down;");
        check(join(host->commits()) == "['được']", "macro before Enter: preedit commits the expansion", join(host->commits()));
        check(forwarded == "Return down;Return up;", "macro before Enter: preedit sends the Enter after it", forwarded);
    }

    // A shell that sends Enter to the app itself commits the word first, and it must come out as Enter
    // would leave it: retoned, with its macro expanded or as English typed.
    void testCommitBufferForEnter() {
        const std::vector<std::pair<std::string, std::string>> cases = {
            {"mootxj", "một"},
            {"dc", "được"},
            {"tieengs", "tiếng"},
            {"parts", "parts"},
        };
        for (const auto& [typed, want] : cases) {
            realMode = ngosen::Mode::Preedit;
            FakeLoop      loop;
            FakeResources resources;
            resources.setMacros({{"dc", "được"}});
            // A field the core would otherwise hold Enter back for and forward it after the commit.
            auto                owned = std::make_unique<FakeHost>(loop, makeField("wayland", true));
            FakeHost*           host  = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            for (char c : typed)
                press(state, static_cast<uint32_t>(c));
            state.commitBufferForEnter();
            const bool taken = press(state, ngosen::key::Return);
            loop.pump(100);
            check(join(host->commits()) == "['" + want + "']", "commit for Enter: " + typed, join(host->commits()));
            check(!taken && host->forwarded().empty(), "commit for Enter leaves the Enter to the shell: " + typed,
                  std::to_string(taken) + " " + std::to_string(host->forwarded().size()));
        }
    }

    // An Enter typed while a replacement waits for the app's report reaches the app as a key, not as
    // a carriage return inside the commit, which Google Docs ignores.
    void testEnterDuringReplacement() {
        ngosen::test::AppQuirks quirks;
        quirks.showsEnter    = true;
        quirks.reportDelayMs = 10;
        const std::vector<uint32_t> keys{'n', 'h', 'e', 's', ngosen::key::Return, 'a'};
        std::vector<int>            gaps(keys.size(), 100);
        gaps[3]                = 2;
        const std::string text = ngosen::test::typeInApp(makeField("wayland", true, "libreoffice-calc"), quirks, keys, gaps);
        check(text == "nhé\na", "Enter during replacement", text);

        std::vector<int> keysAfterGaps(keys.size(), 1);
        keysAfterGaps[2]         = 100;
        const std::string queued = ngosen::test::typeInApp(makeField("wayland", true, "libreoffice-calc"), quirks, keys, keysAfterGaps);
        check(queued == "nhé\na", "Enter during replacement: keys after it wait for it", queued);

        FakeResources resources;
        resources.setMacros({{"dc", "được"}});
        const std::vector<uint32_t> macro{'n', 'h', 'e', 's', ' ', 'd', 'c', ngosen::key::Return, 'a'};
        std::vector<int>            macroGaps(macro.size(), 100);
        for (size_t i = 3; i < 7; ++i)
            macroGaps[i] = 1;
        const std::string expanded = ngosen::test::typeInApp(resources, makeField("wayland", true, "libreoffice-calc"), quirks, macro, macroGaps);
        check(expanded == "nhé được\na", "Enter during replacement: macro before it", expanded);

        // Google Docs ignores a line break inside a commit, so Shift+Enter goes out as a key too.
        const std::vector<uint32_t> shifted{'n', 'h', 'e', 's', ngosen::key::Return | ngosen::test::WithShift, 'a'};
        const std::string           lineBreak = ngosen::test::typeInApp(makeField("wayland", true, "libreoffice-calc"), quirks, shifted, gaps);
        check(lineBreak == "nhé\u2028a", "Enter during replacement: Shift+Enter", lineBreak);

        // A dbus client gets the commit after the reply to the key, so a passed Enter would land first.
        Field dbus                = makeField("dbus", false);
        dbus.keyEventOrderFix     = true;
        const std::string ordered = ngosen::test::typeInApp(dbus, quirks, keys, gaps);
        check(ordered == "nhé\na", "Enter during replacement: dbus", ordered);
        const std::string shiftedOnDbus = ngosen::test::typeInApp(dbus, quirks, shifted, gaps);
        check(shiftedOnDbus == "nhé\u2028a", "Enter during replacement: dbus Shift+Enter", shiftedOnDbus);

        std::vector<uint32_t> shiftedMacro = macro;
        shiftedMacro[7] |= ngosen::test::WithShift;
        const std::string macroLineBreak = ngosen::test::typeInApp(resources, makeField("wayland", true, "libreoffice-calc"), quirks, shiftedMacro, macroGaps);
        check(macroLineBreak == "nhé được\u2028a", "Enter during replacement: Shift+Enter after a macro", macroLineBreak);

        // fcitx5-gtk4 discards forwarded keys, so its Enter can only pass through, after the commit.
        Field gtk4                    = makeField("dbus", true);
        auto  gtk4Quirks              = quirks;
        gtk4Quirks.dropsForwardedKeys = true;
        for (const std::vector<int>& g : {gaps, keysAfterGaps}) {
            const std::string gtk4Text = ngosen::test::typeInApp(gtk4, gtk4Quirks, keys, g);
            check(gtk4Text == "nhé\na", "Enter during replacement: GTK4 over dbus", gtk4Text);
            const std::string gtk4Shifted = ngosen::test::typeInApp(gtk4, gtk4Quirks, shifted, g);
            check(gtk4Shifted == "nhé\u2028a", "Enter during replacement: GTK4 over dbus, Shift+Enter", gtk4Shifted);
        }

        // Tab moves to the next field, which a tab character inside the commit does not.
        quirks.showsTab = true;
        for (const uint32_t tab : {uint32_t{ngosen::key::Tab}, ngosen::key::ISO_Left_Tab | ngosen::test::WithShift}) {
            const std::vector<uint32_t> tabbed{'n', 'h', 'e', 's', tab, 'a'};
            const std::string           want  = tab == ngosen::key::Tab ? "nhé⇥a" : "nhé⇤a";
            const std::string           moved = ngosen::test::typeInApp(makeField("wayland", true, "libreoffice-calc"), quirks, tabbed, gaps);
            check(moved == want, std::string("Tab during replacement: ") + (tab == ngosen::key::Tab ? "Tab" : "Shift+Tab"), moved);
        }

        // A typed Tab leaves an abbreviation as it is, so a replayed one does too.
        std::vector<uint32_t> macroTab  = macro;
        macroTab[7]                     = ngosen::key::Tab;
        const std::string tabAfterMacro = ngosen::test::typeInApp(resources, makeField("wayland", true, "libreoffice-calc"), quirks, macroTab, macroGaps);
        check(tabAfterMacro == "nhé dc⇥a", "Tab during replacement: no macro", tabAfterMacro);
    }

    // With Capitalize Macro on, an abbreviation typed with a capital first letter capitalizes the
    // text, unless the text has capitals of its own.
    void testMacroCapitalized() {
        const std::vector<std::pair<std::string, std::string>> cases{
            {"Ko", "Không "}, {"kO", "không "}, {"Ip", "iPhone "}, {"Io", "iOS "}, {"Bt", "ßa "},
        };
        for (const auto& [typed, want] : cases) {
            FakeResources resources;
            resources.setMacros({{"ko", "không"}, {"ip", "iPhone"}, {"io", "iOS"}, {"bt", "ßa"}});
            std::vector<uint32_t> keys(typed.begin(), typed.end());
            keys.push_back(' ');
            const std::string text = ngosen::test::typeInApp(resources, makeField("wayland", true), {}, keys, std::vector<int>(keys.size(), 100));
            check(text == want, "capitalized macro: " + typed, text);
        }
    }

    // An abbreviation matches in any case it was written or typed in.
    void testMacroKeyCase() {
        const std::vector<std::pair<std::string, std::string>> cases{
            {"ko", "không "}, {"KO", "KHÔNG "}, {"vn", "Việt Nam "}, {"Vn", "Việt Nam "}, {"VN", "VIỆT NAM "},
        };
        for (const auto& [typed, want] : cases) {
            FakeResources resources;
            resources.setMacros({{"ko", "không"}, {"VN", "Việt Nam"}});
            std::vector<uint32_t> keys(typed.begin(), typed.end());
            keys.push_back(' ');
            const std::string text = ngosen::test::typeInApp(resources, makeField("wayland", true), {}, keys, std::vector<int>(keys.size(), 100));
            check(text == want, "macro key case: " + typed, text);
        }
        // Of several capitalized spellings, both cores take the first one saved.
        const std::vector<std::pair<std::string, std::string>> spellings{{"KO", "kansas"}, {"Ko", "korea"}, {"kO", "kosovo"}};
        for (size_t first = 0; first < spellings.size(); ++first) {
            std::vector<std::pair<std::string, std::string>> macros;
            for (size_t i = 0; i < spellings.size(); ++i)
                macros.push_back(spellings[(first + i) % spellings.size()]);
            FakeResources resources;
            resources.setMacros(macros);
            const std::vector<uint32_t> keys{'k', 'o', ' '};
            const std::string           text  = ngosen::test::typeInApp(resources, makeField("wayland", true), {}, keys, std::vector<int>(keys.size(), 100));
            const std::string&          value = spellings[first].second;
            check(text == value + " ", "first macro spelling wins: " + spellings[first].first, text);
        }
    }

    // The examples the README and the settings hints give, typed on the table users get.
    void testDocumentedExamples() {
        const Field reports = makeField("wayland", true);
        for (const auto& [typed, wanted] : std::vector<std::pair<std::string, std::string>>{
                 {"toi di hoc ", "toi đi học "},
                 {"tooi khong biet ", "tôi không biết "},
                 {"bafn phmi ", "bàn phím "},
                 {"tooi thay pin ", "tôi thay pin "},
                 {"moji mguoifw ", "mọi người "},
                 {"van con ", "van còn "},
                 {"van con \b", "van con"},
             }) {
            const std::string text = typeGuessingInApp(reports, ngosen::Mode::Sen, typed, {.shippedTable = true});
            check(text == wanted, "documented example: " + typed, text);
        }
        for (const ngosen::Mode mode : {ngosen::Mode::Sen, ngosen::Mode::Preedit}) {
            bool              learned = false;
            const std::string text =
                typeGuessingInApp(reports, mode, "chweir\b\b\b\b\b\bchuwir chweir\b\b\b\b\b\bchuwir chweir ", {.guess = false, .fix = true, .learned = &learned});
            check(text == "chửi chửi chửi ", "documented example: a slip erased before Space and retyped twice", text);
        }
    }

    // Chat abbreviations expand in text written for people, and nowhere a command, an address or a
    // password is typed.
    void testChatShorthand() {
        const Field reports                                      = makeField("wayland", true);
        Field       terminal                                     = reports;
        terminal.terminal                                        = true;
        Field password                                           = reports;
        password.password                                        = true;
        Field address                                            = reports;
        address.url                                              = true;
        const Field                                      konsole = makeField("wayland", true, "org.kde.konsole");
        const std::vector<std::pair<std::string, Field>> keptAsTyped{
            {"a terminal", terminal},
            {"a terminal that sets no terminal flag", konsole},
            {"a password field", password},
            {"an address bar", address},
        };
        for (const auto mode : {ngosen::Mode::Sen, ngosen::Mode::Preedit}) {
            const std::string name = mode == ngosen::Mode::Preedit ? " (preedit)" : "";
            std::string       text = typeGuessingInApp(reports, mode, "ko dc. Hnay ", {.shorthand = true});
            check(text == "không được. Hôm nay ", "chat shorthand: expands at a word end" + name, text);
            text = typeGuessingInApp(reports, mode, "ko dc ", {.shippedTable = true});
            check(text == "ko dc ", "chat shorthand: off unless asked for" + name, text);
            text = typeGuessingInApp(makeField("wayland", true, "firefox"), mode, "ko ", {.shorthand = true});
            check(text == "không ", "chat shorthand: on in a browser, though a page may show a terminal" + name, text);
            text = typeGuessingInApp(makeField("wayland", true, "code"), mode, "ko ", {.shorthand = true});
            check(text == "không ", "chat shorthand: on in an editor that holds a terminal" + name, text);
            // A field that reports late has shown nothing yet, which is not what a terminal's field shows.
            for (const auto& [delayMs, gapMs] : {std::pair{300, 50}, std::pair{700, 150}}) {
                text = typeGuessingInApp(makeField("wayland", true, "code"), mode, "as ko dc ", {.quirks = {.reportDelayMs = delayMs}, .shorthand = true, .keyMs = gapMs});
                check(text == "á không được ", "chat shorthand: on in an editor field that reports " + std::to_string(delayMs) + " ms late" + name, text);
            }
            text = typeGuessingInApp(makeField("wayland", true, "hyper"), mode, "ko ", {.shorthand = true, .holdsTerminal = true, .shippedTable = true});
            check(text == "ko ", "chat shorthand: off in an app found to be a terminal" + name, text);
            text = typeGuessingInApp(reports, mode, "ko ", {.shorthand = true, .macros = {{"ko", "kansas"}}});
            check(text == "kansas ", "chat shorthand: the user's own macro wins" + name, text);
            // An abbreviation is a chat word: inside an address or a name it stays as typed.
            for (const std::string typed : {"ae@x ", "ko_x ", "ko/x ", "ko#x ", "ko=x ", "ko-x "}) {
                text = typeGuessingInApp(reports, mode, typed, {.shorthand = true, .shippedTable = true});
                check(text == typed, "chat shorthand: stays inside " + typed + name, text);
            }
            for (const std::string typed : {"ko, ", "ko! ", "ko? ", "ko) ", "ko\" ", "ko* ", "ko(co) ", "ko| "}) {
                text = typeGuessingInApp(reports, mode, typed, {.shorthand = true, .shippedTable = true});
                check(text == "không" + typed.substr(2), "chat shorthand: expands before " + typed + name, text);
            }
            text = typeGuessingInApp(reports, mode, "ae@x ", {.shorthand = true, .macros = {{"ae", "abc"}}});
            check(text == "abc@x ", "chat shorthand: the user's own macro still expands at any mark" + name, text);
            for (const auto& [where, field] : keptAsTyped) {
                text = typeGuessingInApp(field, mode, "ko ", {.shorthand = true, .shippedTable = true});
                check(text == "ko ", "chat shorthand: off in " + where + name, text);
            }
            // Asked to, only in Sen and in a terminal whose password prompts can be seen.
            const bool sen = mode == ngosen::Mode::Sen;
            text           = typeGuessingInApp(konsole, mode, "ko ", {.shorthand = true, .shorthandInTerminals = true, .shippedTable = true});
            check(text == (sen ? "không " : "ko "), "chat shorthand: in a terminal when asked to, in Sen only" + name, text);
            text = typeGuessingInApp(konsole, mode, "ls foo.ko ", {.shorthand = true, .shorthandInTerminals = true, .shippedTable = true});
            check(text == "ls foo.ko ", "chat shorthand: a file name in a terminal keeps its end" + name, text);
            text = typeGuessingInApp(konsole, mode, "ls foo.ko \b ", {.shorthand = true, .shorthandInTerminals = true, .shippedTable = true});
            check(text == "ls foo.ko ", "chat shorthand: a file name reopened in a terminal keeps its end" + name, text);
            text = typeGuessingInApp(konsole, mode, "ls .\bko ", {.shorthand = true, .shorthandInTerminals = true, .shippedTable = true});
            check(text == (sen ? "ls không " : "ls ko "), "chat shorthand: expands once the dot before it is erased" + name, text);
            text = typeGuessingInApp(konsole, mode, "ko \b.", {.shorthand = true, .shorthandInTerminals = true, .shippedTable = true});
            check(text == "ko.", "chat shorthand: Backspace gives the key back in a terminal" + name, text);
            // A command line takes punctuation, Enter and commands of the same name as they are.
            for (const std::string typed : {"ko.", "ko/", "ko|", "ko\n", "dc ", "vk "}) {
                text = typeGuessingInApp(konsole, mode, typed, {.quirks = {.showsEnter = true}, .shorthand = true, .shorthandInTerminals = true, .shippedTable = true});
                check(text == typed, "chat shorthand: a terminal keeps " + typed + name, text);
            }
            text = typeGuessingInApp(konsole, mode, "ko ", {.shorthand = true, .shorthandInTerminals = true, .hidesInput = true, .shippedTable = true});
            check(text == "ko ", "chat shorthand: still off at a terminal's password prompt" + name, text);
            text = typeGuessingInApp(terminal, mode, "ko ", {.quirks = {.erasesOnDel = true}, .shorthand = true, .shorthandInTerminals = true, .shippedTable = true});
            check(text == "ko ", "chat shorthand: still off in a terminal whose password prompts cannot be seen" + name, text);
            text =
                typeGuessingInApp(makeField("wayland", true, "hyper"), mode, "ko ", {.shorthand = true, .shorthandInTerminals = true, .holdsTerminal = true, .shippedTable = true});
            check(text == "ko ", "chat shorthand: still off in an app found to be a web terminal" + name, text);
            text = typeGuessingInApp(konsole, mode, "ko ", {.shorthandInTerminals = true, .shippedTable = true});
            check(text == "ko ", "chat shorthand: terminals follow the main switch" + name, text);
            // Two keys swapped are fixed there too, with Đoán dấu off, and Backspace gives them back.
            for (const bool guess : {false, true}) {
                const std::string with = guess ? ", Đoán dấu on" : ", Đoán dấu off";
                text                   = typeGuessingInApp(konsole, mode, "xin hcaof ", {.guess = guess, .shorthand = true, .shorthandInTerminals = true, .shippedTable = true});
                check(text == (sen ? "xin chào " : "xin hcaof "), "slip fix: in a terminal when asked to, in Sen only" + with + name, text);
            }
            text = typeGuessingInApp(konsole, mode, "xin hcaof \b.", {.guess = false, .shorthand = true, .shorthandInTerminals = true, .shippedTable = true});
            check(text == "xin hcaof.", "slip fix: Backspace gives the keys back in a terminal" + name, text);
            text = typeGuessingInApp(konsole, mode, "xin hcaof \b.",
                                     {.guess = false, .shorthand = true, .shorthandInTerminals = true, .charset = "Unicode tổ hợp", .shippedTable = true});
            check(text == "xin hcaof.", "slip fix: none where Backspace cannot give the keys back" + name, text);
            text = typeGuessingInApp(konsole, mode, "xin hcaof ", {.guess = false, .shorthand = true, .shippedTable = true});
            check(text == "xin hcaof ", "slip fix: not in a terminal unless asked to" + name, text);
            text = typeGuessingInApp(reports, mode, "xin hcaof ", {.guess = false, .shorthand = true, .shorthandInTerminals = true, .shippedTable = true});
            check(text == "xin hcaof ", "slip fix: only on a command line" + name, text);
            // A word typed over with marks twice is learned there, and a command typed over is not.
            bool learnedThere = false;
            text              = typeGuessingInApp(konsole, mode, "cvaif \b\b\b\b\b\bcais cvaif \b\b\b\b\b\bcais cvaif ",
                                                  {.shorthand = true, .shorthandInTerminals = true, .learned = &learnedThere});
            check(text == (sen ? "cái cái cái " : "cái cái cvaif "), "terminal learning: a word typed over with marks" + name, text);
            text = typeGuessingInApp(konsole, mode, "mian \b\b\b\b\bmain mian \b\b\b\b\bmain mian ", {.shorthand = true, .shorthandInTerminals = true, .learned = &learnedThere});
            check(text == "main main mian ", "terminal learning: not a command typed over" + name, text);
            for (const auto& [where, field] : {std::pair{"a password field", password}, std::pair{"an address bar", address}}) {
                text = typeGuessingInApp(field, mode, "ko ", {.shorthand = true, .shorthandInTerminals = true, .shippedTable = true});
                check(text == "ko ", "chat shorthand: still off in " + std::string(where) + " with terminals on" + name, text);
            }
            bool learned = true;
            typeGuessingInApp(reports, mode, "hnay.", {.shorthand = true, .learned = &learned});
            check(!learned, "chat shorthand: Đoán dấu never learns an expansion" + name, "learned");
            // The preedit holds the key given back until the next key commits it.
            text = typeGuessingInApp(reports, mode, "ko \b.", {.shorthand = true});
            check(text == "ko.", "chat shorthand: Backspace right after gives the key back" + name, text);
            text = typeGuessingInApp(reports, mode, "ko \b ko ", {.shorthand = true});
            check(text == "ko không ", "chat shorthand: the key given back stays, the next one expands" + name, text);
            text = typeGuessingInApp(reports, mode, "Hnay,\b.", {.shorthand = true});
            check(text == "Hôm nay.", "chat shorthand: Backspace after a comma takes the comma" + name, text);
            // A preedit field that shows no text cannot have a word deleted from it.
            text = typeGuessingInApp(makeField("wayland", false), mode, "ko ", {.shorthand = true, .shippedTable = true});
            check(text == (mode == ngosen::Mode::Sen ? "không " : "ko "), "chat shorthand: off where Backspace could not give the key back" + name, text);
            text = typeGuessingInApp(makeField("wayland", false), mode, "ko \b.", {.shorthand = true, .shippedTable = true});
            check(text == "ko.", "chat shorthand: Backspace where the field shows nothing" + name, text);
            // Firefox sets no address bar flag; what follows the cursor there reads as an address.
            text = typeGuessingInApp(makeField("wayland", true, "firefox"), mode, "ko ",
                                     {.pageAt = 2, .suggests = ".com", .suggestsSelected = false, .shorthand = true, .shippedTable = true});
            check(text == "ko .com", "chat shorthand: off in an address bar that sets no flag" + name, text);
            text = typeGuessingInApp(reports, mode, "ko \x17", {.shorthand = true});
            check(text == "không", "chat shorthand: Ctrl+Backspace keeps the expansion" + name, text);
            text = typeGuessingInApp(reports, mode, "ko \x7f\b", {.shorthand = true});
            check(text == "không", "chat shorthand: Backspace after another key takes only the space" + name, text);
            text = typeGuessingInApp(reports, mode, "ko \b", {.pageAt = 3, .pageShows = "XYZ ", .shorthand = true});
            check(text == "XYZ", "chat shorthand: Backspace leaves text the page changed" + name, text);
            // Long after the expansion, a field that shows the key again is not a slow app.
            text = typeGuessingInApp(reports, mode, "abc ko \b", {.pageAt = 7, .pageShows = "abc ko", .shorthand = true, .keyMs = 300});
            check(text == "abc k", "chat shorthand: Backspace leaves a key the page put back" + name, text);
            text = typeGuessingInApp(reports, mode, "ko \b \b.", {.shorthand = true});
            check(text == "ko.", "chat shorthand: the key given back stays when its word is reopened" + name, text);
            text = typeGuessingInApp(reports, mode, "ko \b.", {.shorthand = true, .macros = {{"ko", "kansas"}}});
            check(text == "kansas.", "chat shorthand: the user's own macro is not given back" + name, text);
            typeGuessingInApp(reports, mode, "ko \b.", {.shorthand = true, .learned = &learned});
            check(!learned, "chat shorthand: Đoán dấu never learns a key given back" + name, "learned");
        }
        for (const auto mode : {ngosen::Mode::Sen, ngosen::Mode::Preedit}) {
            const std::string name = mode == ngosen::Mode::Preedit ? " (preedit)" : "";
            const std::string kept = learnedFile();
            const std::string text = typeGuessingInApp(reports, mode, "ko \b ko \b ko \b ko dc ", {.shorthand = true, .keptIn = kept});
            check(text == "ko ko ko không được ", "chat shorthand: a key taken back again and again still expands" + name, text);
            check(!std::filesystem::exists(kept), "chat shorthand: taking a key back writes nothing" + name, kept);
            std::filesystem::remove(kept);
        }
        for (const auto mode : {ngosen::Mode::Sen, ngosen::Mode::Preedit}) {
            const std::string name = mode == ngosen::Mode::Preedit ? " (preedit)" : "";
            const std::string kept = learnedFile();
            std::ofstream(kept) << "đky\t2\n";
            for (const bool ddFree : {true, false}) {
                const std::string free     = ddFree ? "" : " without dd free style";
                const auto        typeKept = [&](const std::string& keys) { return typeGuessingInApp(reports, mode, keys, {.ddFree = ddFree, .shorthand = true, .keptIn = kept}); };
                std::string       text     = typeKept("ddky ");
                check(text == "đky ", "chat shorthand: an abbreviation kept as typed keeps its đ" + free + name, text);
                text = typeKept("ddky \b.");
                check(text == "đky.", "chat shorthand: a kept abbreviation opened again keeps its đ" + free + name, text);
            }
            for (const std::string& keys : {std::string("ddky "), std::string("ddky,")}) {
                const std::string text = typeGuessingInApp(reports, mode, keys, {.ddFree = false, .shorthand = true, .macros = {{"ddky", "custom"}}, .keptIn = kept});
                check(text == "đky" + keys.substr(4), "chat shorthand: a kept abbreviation keeps its keys beside a macro of its keys" + name, text);
            }
            const std::string takenBack = typeGuessingInApp(reports, mode, "ddky \b.", {.ddFree = false, .shorthand = true});
            check(takenBack == "đky.", "chat shorthand: an abbreviation taken back keeps its đ at the next word end" + name, takenBack);
            // Keeping it only stops the expansion: a longer token reads as the one that still expands.
            for (const std::string keys : {"ddky42 ", "a0ddky "}) {
                const std::string asKept = typeGuessingInApp(reports, mode, keys, {.macrosOn = false, .shorthand = true, .keptIn = kept});
                std::string       want   = typeGuessingInApp(reports, mode, keys, {.macrosOn = false, .shorthand = true});
                if (const auto at = want.find("đăng ký"); at != std::string::npos)
                    want.replace(at, std::string("đăng ký").size(), "đky");
                check(asKept == want, "chat shorthand: keeping an abbreviation only stops it expanding in " + keys + name, asKept + " / " + want);
            }
            std::filesystem::remove(kept);
        }
        // The first word shows how the field behaves, and may itself still expand.
        const std::string inTerminal =
            typeGuessingInApp(makeField("wayland", true, "code"), ngosen::Mode::Sen, "laf ko dc ", {.quirks = {.keepsOnlyCommits = true}, .shorthand = true});
        check(inTerminal == "là ko dc ", "chat shorthand: off in an editor's terminal, which shows no typed letter", inTerminal);
        const std::string askedTo = typeGuessingInApp(makeField("wayland", true, "code"), ngosen::Mode::Sen, "laf ko dc ",
                                                      {.quirks = {.keepsOnlyCommits = true}, .shorthand = true, .shorthandInTerminals = true, .shippedTable = true});
        check(askedTo == "là ko dc ", "chat shorthand: still off in an editor's terminal when asked to", askedTo);
        const std::string text = typeGuessingInApp(reports, ngosen::Mode::Off, "e ko ", {.shorthand = true, .macrosWhileOff = true, .macros = {{"e", "em"}}});
        check(text == "em ko ", "chat shorthand: off while Vietnamese is off, where the user's macros still expand", text);
    }

    // Such an app's field counts as a terminal until a typed letter shows in it, so the first word stays as typed.
    void testAutoCapitalizeByField() {
        const std::string editorTerminal =
            typeGuessingInApp(makeField("wayland", true, "code"), ngosen::Mode::Sen, "ls\ncd ", {.quirks = {.keepsOnlyCommits = true}, .capitals = true});
        check(editorTerminal == "lscd ", "auto-capitalize: commands in an editor's terminal stay as typed", editorTerminal);
        const std::string chatBox = typeGuessingInApp(makeField("wayland", true, "hyper"), ngosen::Mode::Sen, "xin. chao ", {.holdsTerminal = true, .capitals = true});
        check(chatBox == "xin. Chao ", "auto-capitalize: a text field of an app that once showed a terminal still gets capitals", chatBox);
    }

    // TikTok's comment box in Chrome under GNOME applies our backspaces late and loses a commit that
    // arrives before the redraw they cause (#175).
    void testCommitAfterEditorRedraw() {
        Field                   field = makeField("ibus", true);
        ngosen::test::AppQuirks quirks;
        quirks.keyStepMs         = 6;
        quirks.redrawAfterEditMs = 7;
        const std::vector<uint32_t> keys{'t', 'i', 'e', 'e', 'n', 'g', 's'};
        const std::string           text = ngosen::test::typeInApp(field, quirks, keys, std::vector<int>(keys.size(), 100));
        check(text == "tiếng", "redrawing editor: commit after the redraw", text);

        // A box that redraws after each of our backspaces only, with over a second of plain words in between.
        quirks.keyStepMs                   = 10;
        quirks.redrawsOnlyOnDeletion       = true;
        const std::string           spaced = "tieengs xin xin xin chaof";
        const std::vector<uint32_t> spacedKeys(spaced.begin(), spaced.end());
        int                         slowest = 0;
        const std::string           after   = ngosen::test::typeInApp(field, quirks, spacedKeys, std::vector<int>(spacedKeys.size(), 100), &slowest);
        // The first word may be lost: nothing has shown yet that the box redraws.
        const std::string tail = " xin xin xin chào";
        check(after.size() >= tail.size() && after.compare(after.size() - tail.size(), tail.size(), tail) == 0, "redrawing editor: commit after the redraw following a pause",
              after);
        // Three backspaces take 30 ms and their last redraw 7 ms more; the wait gives up at 100 ms.
        check(slowest < 60, "redrawing editor: commit once the redraws are done", std::to_string(slowest) + " ms");
    }

    // voz.vn's editor in Chrome on GNOME leaves focus for up to 20 ms at a time after each of our
    // backspaces, and a commit sent before it is back goes nowhere.
    void testCommitWaitsForEditorRefocus() {
        ngosen::test::AppQuirks quirks;
        quirks.awayAfterDeletionMs        = 20;
        quirks.leavesAfterDeletionMs      = 30;
        const std::string           typed = "nguowif ";
        const std::vector<uint32_t> keys(typed.begin(), typed.end());
        const std::string           text = ngosen::test::typeInApp(makeField("ibus", true, "chromium"), quirks, keys, std::vector<int>(keys.size(), 80));
        check(text == "người ", "refocusing editor: no commit is lost", text);
    }

    // It can also come back for a few ms between departures, and a commit that reaches it then lands after
    // it has left again.
    void testCommitWaitsForEditorToStay() {
        ngosen::test::AppQuirks quirks;
        quirks.awayAfterDeletionMs    = 20;
        quirks.timesAwayAfterDeletion = 4;
        quirks.backBetweenLeavesMs    = 5;
        quirks.commitLagMs            = 3;
        const std::vector<std::pair<std::string, std::string>> cases{{"nguowif ", "người "}, {"tieengs ", "tiếng "}, {"truowngf ", "trường "}};
        for (const auto& [typed, want] : cases) {
            const std::vector<uint32_t> keys(typed.begin(), typed.end());
            const std::string           text = ngosen::test::typeInApp(makeField("ibus", true, "chromium"), quirks, keys, std::vector<int>(keys.size(), 80));
            check(text == want, "editor that comes back between departures keeps the edit: " + typed, text);
        }
    }

    // A report that shows the backspaces applied ends the fixed wait, but a chat composer's settle still
    // goes through the timer that holds the commit over a focus loss.
    void testEarlyReportInComposerKeepsCommitOverFocusLoss() {
        Field field          = makeField("ibus", true, "org.telegram.desktop");
        field.appNameCurrent = true;
        ngosen::test::AppQuirks quirks;
        quirks.textAfterCursor       = "\n\n";
        quirks.awayAfterDeletionMs   = 8;
        quirks.leavesAfterDeletionMs = 36;
        const std::string     typed  = "ok tie";
        std::vector<uint32_t> keys(typed.begin(), typed.end());
        keys.insert(keys.end(), {ngosen::key::BackSpace, 'e', 'e'});
        const std::string text = ngosen::test::typeInApp(field, quirks, keys, std::vector<int>(keys.size(), 150));
        check(text == "ok tiê\n\n", "composer left during its settle after an early report: the commit lands", text);
    }

    // Text after the cursor that starts with the deleted letter and stays as it was is no deletion still
    // under way, as VS Code's reports and a word typed before another show.
    void testDeletedLetterAlsoAfterCursor() {
        Field field          = makeField("ibus", true, "org.gnome.TextEditor");
        field.appNameCurrent = true;
        ngosen::test::AppQuirks quirks;
        quirks.textAfterCursor      = "eat";
        quirks.reportDelayMs        = 60;
        quirks.reportsTextAtChange  = true;
        const std::string     typed = "tie";
        std::vector<uint32_t> keys(typed.begin(), typed.end());
        keys.insert(keys.end(), {ngosen::key::BackSpace, 'e', 'e'});
        // The word is typed again before the app reports the Backspace, so it goes on through backspaces.
        std::vector<int> gapsMs(keys.size(), 150);
        gapsMs[3] = 20;
        gapsMs[4] = 20;
        ngosen::test::captureLog(true);
        const std::string text  = ngosen::test::typeInApp(field, quirks, keys, gapsMs);
        const auto        lines = ngosen::test::capturedLog();
        ngosen::test::captureLog(false);
        check(text == "tiêeat", "deleted letter also after the cursor: the word types right", text);
        check(std::count_if(lines.begin(), lines.end(), [](const std::string& l) { return l.find("ended=event") != std::string::npos; }) == 1,
              "deleted letter also after the cursor: the report ends the wait", join(lines));

        // VS Code then shows the commit once more after the cursor and steps back over it, which is no click.
        quirks.reportDelayMs        = 0;
        quirks.reportsTextAtChange  = false;
        quirks.echoesCommitBehindMs = 31;
        const std::vector<uint32_t> echoKeys{'d', 'a', ngosen::key::BackSpace, 'a', 'a', 'u', 's'};
        const std::string           echoed = ngosen::test::typeInApp(field, quirks, echoKeys, {150, 150, 150, 150, 45, 150, 150});
        check(echoed == "dấueat", "commit shown again behind the cursor: the word types right", echoed);
    }

    // The editor echoes a letter in its copy while the document keeps a single copy.
    void testEchoInsideReportedWord() {
        struct Report {
            std::string text;
            size_t      cursor;
        };
        const auto type = [](const std::string& keys, const Report& first, const Report& echo, const std::string& rest, int delay = 5, const std::string& tail = {}) {
            realMode = ngosen::Mode::Sen;
            realtextLen.store(0);
            FakeLoop                loop;
            FakeResources           resources;
            ngosen::test::AppQuirks quirks;
            quirks.textAfterCursor    = tail;
            auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("ibus", true), quirks);
            auto*               app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            for (size_t i = 0; i < keys.size(); ++i) {
                app->type(keys[i]);
                loop.pump(i + 1 == keys.size() ? 20 : 80);
            }
            const size_t actual = ngosen::utf8::length(app->text()) - ngosen::utf8::length(tail);
            app->replayClick(actual, first.text, first.cursor);
            if (first.text != echo.text) {
                loop.pump(20);
                app->replayClick(actual, echo.text, echo.cursor);
                loop.pump(delay);
                if (first.cursor != echo.cursor)
                    app->replayClick(actual, echo.text, first.cursor);
            }
            loop.pump(35);
            for (const char key : rest) {
                app->type(key);
                loop.pump(300);
            }
            return app->text();
        };
        const Report first{"xem bôb mex", 7};
        const Report echo{"xem bôôb mex", 5};
        const auto   tone = type("xem boo", first, echo, "j", 45);
        check(tone == "xem bộ", "echo before the reported cursor: keep the tone key", tone);
        const auto vowel = type("go go dda", {"go go đađd og", 11}, {"go go đaađd og", 10}, "au");
        check(vowel == "go go đâu", "echo before the reported cursor: keep the next vowel", vowel);
        const Report prefix{"go go đađd og đa", 9};
        const auto   tail = type("go go dda", prefix, {"go go đaađd og đa", 9}, "au");
        check(tail == "go go đâu", "echo at the same cursor: a later copy of the word is not a click", tail);
        const Report single{"xem bôôb mex bô", 7};
        const auto   merged = type("xem boo", single, single, "j", 5, " bô");
        check(merged == "xem bộ bô", "one report with an echo: an older word is not a click", merged);
        const auto changed = type("go go dda", prefix, {"go go đaxđd og đa", 9}, "au");
        check(changed == "go go đaau", "unrelated edit before a later copy: keep the keys raw", changed);
        const auto other = type("xem boo", first, {"xem bbôb mex", 5}, "j");
        check(other == "xem bôj", "unrelated edit before the cursor: forget the word", other);
        const auto late = type("xem boo", first, echo, "j", 300);
        check(late == "xem bôj", "late cursor move after an echo: forget the word", late);
    }

    void testOldLetterAfterCursor() {
        ngosen::test::AppQuirks stale;
        stale.frozenText   = "go go đâu  âuađd og";
        stale.frozenCursor = 12;
        const auto pending = ngosen::test::typeInApp(makeField("ibus", true), stale, {'d', 'd', 'a', 'a', 'u'}, {80, 80, 80, 80, 80});
        check(pending == "đâu", "an old letter after the cursor does not end the pending word", pending);
    }

    // The same editor through GNOME Shell's IBus bridge applies our backspaces one by one, slower than
    // the bridge's own wait, and loses a commit that comes before the last one. Its reports can come
    // later still.
    void testBouncingEditorOverIBusSlowDeletion() {
        const Field             field = makeField("ibus", true, "gnome-shell");
        ngosen::test::AppQuirks quirks;
        quirks.keyStepMs                 = 35;
        quirks.losesCommitAmidBackspaces = true;
        quirks.awayAfterDeletionMs       = 10;
        quirks.leavesAfterDeletionMs     = 5;
        const std::vector<std::pair<std::string, std::string>> cases{{"tieengs ", "tiếng "}, {"ddoongf ", "đồng "}, {"truowngf ", "trường "}};
        for (const int reportDelayMs : {0, 150}) {
            quirks.reportDelayMs = reportDelayMs;
            for (const auto& [typed, want] : cases) {
                const std::vector<uint32_t> keys(typed.begin(), typed.end());
                const std::string           text = ngosen::test::typeInApp(field, quirks, keys, std::vector<int>(keys.size(), 150));
                check(text == want, "editor over IBus deleting slowly keeps the edit: " + typed + "reports " + std::to_string(reportDelayMs) + " ms late", text);
            }
        }
    }

    // The voz.vn composer in Brave on Plasma Wayland bounces focus and reports an empty field after each
    // Backspace and edit, and loses a commit sent before two Backspaces are applied. A one-Backspace edit
    // survives an early commit, so only edits that delete two characters went wrong.
    void testBouncingComposerTwoCharEdits() {
        const Field             field = makeField("wayland", true, "brave-origin");
        ngosen::test::AppQuirks quirks;
        quirks.keyStepMs                 = 28;
        quirks.bouncesEmptyAfterEdit     = true;
        quirks.losesCommitAmidBackspaces = true;
        const std::vector<std::pair<std::string, std::string>> cases{
            {"em did ", "em đi "}, {"em kiaf ", "em kìa "}, {"em oo ", "em ô "}, {"em chowj ", "em chợ "}, {"em cas ", "em cá "},
        };
        for (const auto& [typed, want] : cases) {
            const std::vector<uint32_t> keys(typed.begin(), typed.end());
            const std::string           text = ngosen::test::typeInApp(field, quirks, keys, std::vector<int>(keys.size(), 150));
            check(text == want, "bouncing composer keeps the edit: " + typed, text);
        }
    }

    // A letter pressed while the field refocuses after an edit goes to the page, and only its release
    // reaches us. The word must come out as if it had been typed through the input method.
    // voz.vn's editor shows a word typed over a selection only after an empty line, which can come more
    // than 30 ms after the key; that line is not a click, so the key still starts the word.
    void testTypeOverSelectionInSteps() {
        ngosen::test::AppQuirks quirks;
        quirks.textAfterCursor         = "\n\n";
        quirks.redrawsSelectionInSteps = true;
        FakeResources resources;
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop            loop;
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("wayland", true, "brave-origin"), quirks);
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        for (const char c : std::string("xin ")) {
            app->type(static_cast<uint32_t>(c));
            loop.pump(150);
        }
        app->select(0, 4);
        loop.pump(300);
        for (const char c : std::string("nguoiwf ")) {
            app->type(static_cast<uint32_t>(c));
            loop.pump(150);
        }
        loop.pump(300);
        check(app->text() == "người \n\n", "type over a selection redrawn in steps", app->text());
    }

    // voz.vn's editor reports itself wholly empty while it refocuses, which looks like an edit that empties
    // it; the commit has to wait for a report that still holds the line breaks after the cursor.
    void testFirstWordEmptiesBouncingField() {
        ngosen::test::AppQuirks composer;
        composer.keyStepMs                 = 28;
        composer.bouncesEmptyAfterEdit     = true;
        composer.losesCommitAmidBackspaces = true;
        composer.textAfterCursor           = "\n\n";
        for (const int gapMs : {60, 100, 150}) {
            FakeResources resources;
            realMode = ngosen::Mode::Sen;
            realtextLen.store(0);
            FakeLoop            loop;
            auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("wayland", true, "brave-origin"), composer);
            auto*               app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            for (const char c : std::string("dodofng ")) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(gapMs);
            }
            loop.pump(300);
            check(app->text() == "đồng \n\n", "first word emptying a bouncing field (" + std::to_string(gapMs) + " ms)", app->text());
        }
    }

    // voz.vn's editor in Brave can take a key we let through and never show it; the next edit has to start from
    // the word the field shows, or its Backspaces take a letter too many.
    void testKeyNeverShown() {
        ngosen::test::AppQuirks composer;
        composer.keyStepMs                 = 28;
        composer.bouncesEmptyAfterEdit     = true;
        composer.losesCommitAmidBackspaces = true;
        composer.textAfterCursor           = "\n\n";
        const auto run                     = [&](const std::string& keys, int dropped, int gapMs, int reportDelayMs = 0, int stalled = 0) {
            FakeResources resources;
            realMode = ngosen::Mode::Sen;
            realtextLen.store(0);
            FakeLoop                loop;
            ngosen::test::AppQuirks quirks = composer;
            quirks.dropsTypedTextNumber    = dropped;
            quirks.reportDelayMs           = reportDelayMs;
            quirks.stallsTypedTextNumber   = stalled;
            auto                owned      = std::make_unique<ngosen::test::FakeApp>(loop, makeField("wayland", true, "brave-origin"), quirks);
            auto*               app        = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            for (const char c : keys) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(gapMs);
            }
            loop.pump(300);
            return app->text();
        };
        const auto expect = [&](const std::string& name, const std::string& got, const std::string& want) { check(got == want, "key never shown: " + name, got); };
        expect("u of dau", run("di ddaua ", 6, 120), "di đâu \n\n");
        expect("o of hoc", run("hojc ", 2, 120), "học \n\n");
        // A report that only comes late must not pass for a lost key.
        expect("late report", run("di ddaua ", 0, 120, 60), "di đâu \n\n");
        // A field that shows the key but holds up one report must not pass for one that lost it.
        composer                     = {};
        composer.reportsTextAtChange = true;
        expect("stalled report, plain field", run("hojc ", 0, 120, 0, 2), "học ");
        expect("stalled slow report, plain field", run("hojc ", 0, 120, 60, 2), "học ");

        // A copy that falls behind while two letters go in must not pass for a lost one either.
        {
            FakeResources resources;
            realMode = ngosen::Mode::Sen;
            realtextLen.store(0);
            FakeLoop                loop;
            ngosen::test::AppQuirks quirks{.reportsTextAtChange = true};
            quirks.stallsTypedTextNumber = 5;
            auto                owned    = std::make_unique<ngosen::test::FakeApp>(loop, makeField("wayland", true, "brave-origin"), quirks);
            auto*               app      = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            const auto type = [&](char c, int gapMs) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(gapMs);
            };
            for (const char c : std::string("di "))
                type(c, 120);
            app->setReportDelay(50);
            type('h', 20);
            type('o', 140);
            type('j', 120);
            type('c', 120);
            type(' ', 300);
            expect("copy behind", app->text(), "di học ");
        }
    }

    // On Hyprland a Backspace whose release was lost when the field refocused stays down for the app.
    void testForwardedBackspaceAfterLostRelease() {
        FakeResources resources;
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop            loop;
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("wayland_v2", false, "chromium"), ngosen::test::AppQuirks{});
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        app->leaveBackspaceDown();
        for (const char c : std::string("dd")) {
            app->type(static_cast<uint32_t>(c));
            loop.pump(150);
        }
        check(app->text() == "đ", "Backspace left down: the forwarded Backspace still deletes", app->text());
    }

    // The voz.vn composer keeps two line breaks after the cursor, as Messenger's does, but it refocuses
    // after each edit and has redrawn by the time it reports the deletion.
    void testRefocusingComposerCommitsAtOnce() {
        ngosen::test::AppQuirks quirks;
        quirks.keyStepMs             = 28;
        quirks.bouncesEmptyAfterEdit = true;
        quirks.textAfterCursor       = "\n\n";
        FakeResources resources;
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop            loop;
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("wayland_v2", true, "chromium"), quirks);
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        for (const char c : std::string("em tie")) {
            app->type(static_cast<uint32_t>(c));
            loop.pump(150);
        }
        app->type(static_cast<uint32_t>('e'));
        loop.pump(45);
        check(app->text() == "em tiê\n\n", "refocusing composer: the commit follows the reported deletion", app->text());
    }

    // On Sway, VS Code reports no text and redraws a frame after a Backspace.
    void testCommitClearOfUpdateAfterBackspace() {
        ngosen::test::AppQuirks quirks;
        quirks.neverSendsText         = true;
        quirks.updateAfterBackspaceMs = 17;
        FakeResources resources;
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop            loop;
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("wayland_v2", true, "code-oss"), quirks);
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        for (const char c : std::string("dd")) {
            app->type(static_cast<uint32_t>(c));
            loop.pump(150);
        }
        check(app->text() == "đ", "update after a Backspace: the commit does not cross it", app->text());
    }

    // On Sway, Chromium reports a finished deletion and sends one more update right behind the report.
    void testCommitAfterReportBurst() {
        ngosen::test::AppQuirks quirks;
        quirks.keyStepMs              = 4;
        quirks.updateAfterBackspaceMs = 5;
        for (const bool leavesFocus : {false, true}) {
            FakeResources resources;
            realMode = ngosen::Mode::Sen;
            realtextLen.store(0);
            FakeLoop            loop;
            auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("wayland_v2", true, "chromium"), quirks);
            auto*               app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            app->type('d');
            loop.pump(150);
            app->type('d');
            loop.pump(5);
            if (leavesFocus)
                app->leaveFocus(4);
            loop.pump(150);
            const std::string what = leavesFocus ? "focus away behind the report: the commit waits for it" : "update behind the report: the commit does not cross it";
            check(app->text() == "đ", what, app->text());
        }
    }

    void testStrayKeyDuringBounce() {
        const Field             field = makeField("wayland", true, "brave-origin");
        ngosen::test::AppQuirks bouncing;
        bouncing.keyStepMs                 = 28;
        bouncing.bouncesEmptyAfterEdit     = true;
        bouncing.losesCommitAmidBackspaces = true;
        struct Run {
            std::string text;
            int         backspaces = 0;
        };
        // Types before; the page takes stray after the nth of our edits that its last key starts, and
        // the release comes once the edit has settled, before after is typed.
        // settleMs is the pause after the last key of before, gapMs the one before it.
        const auto runIn = [&](const Field& in, const ngosen::test::AppQuirks& quirks, const std::string& before, char stray, int nth, const std::string& after, bool releaseLast,
                               int settleMs = 150, int gapMs = 150, int strayDelayMs = 2, bool bouncesAgain = false) {
            FakeResources resources;
            realMode = ngosen::Mode::Sen;
            realtextLen.store(0);
            FakeLoop            loop;
            auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, in, quirks);
            auto*               app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            for (size_t i = 0; i < before.size(); ++i) {
                app->type(static_cast<uint32_t>(before[i]));
                const bool last = i + 1 == before.size();
                if (last)
                    app->typeAfterEdit(std::string(1, stray), nth, strayDelayMs);
                loop.pump(last ? settleMs : i + 2 == before.size() ? gapMs : 150);
            }
            if (bouncesAgain) {
                app->leaveFocus(3);
                loop.pump(40);
            }
            if (!releaseLast) {
                app->releaseKey(static_cast<uint32_t>(stray));
                loop.pump(150);
            }
            for (const char c : after) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(150);
            }
            if (releaseLast)
                app->releaseKey(static_cast<uint32_t>(stray));
            loop.pump(300);
            return Run{app->text(), app->sent().forwardedBackSpaces};
        };
        const auto run    = [&](const std::string& before, char stray, int nth, const std::string& after) { return runIn(field, bouncing, before, stray, nth, after, false); };
        const auto expect = [&](const std::string& name, const Run& got, const std::string& want) { check(got.text == want, "stray key: " + name, got.text); };
        expect("y after the tone key", run("ngaf", 'y', 1, " "), "ngày ");
        // The deletion empties the field, which voz.vn then marks with a U+200B before the stray letter lands.
        ngosen::test::AppQuirks marking = bouncing;
        marking.marksEmptiedLine        = true;
        marking.textAfterCursor         = "\n\n";
        for (const int delayMs : {0, 2, 20, 40})
            expect("after a U+200B (" + std::to_string(delayMs) + " ms)", runIn(field, marking, "dd", 'o', 1, "fng ", false, 150, 150, delayMs), "\u200bđòng \n\n");
        expect("u after the circumflex", run("naa", 'u', 1, "s "), "nấu ");
        expect("tone key before the commit", run("nguoiw", 'f', 3, " "), "người ");
        expect("tone key after the commit", run("nguoiw", 'f', 4, " "), "người ");
        const Run plain = run("dd", 'i', 2, " ");
        expect("letter that changes nothing", plain, "đi ");
        check(plain.backspaces == 1, "stray key: a letter that changes nothing sends no edit", std::to_string(plain.backspaces));
        // The next key comes while the edit still waits and before the stray key's release.
        expect("next key before the release", runIn(field, bouncing, "nguow", 'i', 2, "f ", true, 60), "người ");
        expect("focus bounces again before the next key", runIn(field, bouncing, "tiee", 'n', 1, "gs ", true, 150, 150, 2, true), "tiếng ");
        // The letter shows before our commit goes out, and the next key comes before its release.
        ngosen::test::AppQuirks atChange = bouncing;
        atChange.reportsTextAtChange     = true;
        atChange.reportDelayMs           = 5;
        expect("letter shown before the commit", runIn(field, atChange, "nguow", 'i', 2, "f ", true, 80, 150, 0), "người ");
        // voz.vn keeps two line breaks after the cursor, the shape of Messenger's composer.
        ngosen::test::AppQuirks composer = bouncing;
        composer.textAfterCursor         = "\n\n";
        expect("two line breaks after the cursor", runIn(field, composer, "nguow", 'i', 2, "f ", true, 85, 150, 4), "người \n\n");
        // The next key reached us before any report showed the letter, so their order is unknown.
        expect("letter shown after the next key", runIn(field, atChange, "nguow", 'i', 2, "f ", true, 60, 150, 0), "ngiuowf ");
        // A late report from the middle of our deletion holds one letter more than what stays.
        ngosen::test::AppQuirks slow = bouncing;
        slow.reportsTextAtChange     = true;
        slow.reportDelayMs           = 80;
        expect("deletion half shown", runIn(field, slow, "nguoiw", 'z', 99, " ", true), "ngươi ");
        // The field's copy when the edit starts still lacks the last letter typed.
        ngosen::test::AppQuirks lagging = bouncing;
        lagging.reportsTextAtChange     = true;
        lagging.reportDelayMs           = 20;
        expect("copy behind when the edit starts", runIn(field, lagging, "nguoiw", 'f', 3, " ", false, 150, 10), "người ");
        // With a key in between, which of the two came first is unknown.
        expect("release after the next key", runIn(field, bouncing, "ngaf", 'y', 1, "n", true), "ngàyn");
        // The commit was lost, so the field does not hold the word we sent and nothing is retyped.
        ngosen::test::AppQuirks dropping = bouncing;
        dropping.dropsCommitNumber       = 1;
        expect("stray key after a lost commit", runIn(field, dropping, "nguoiw", 'f', 3, " ", false), "ngf ");
        // The page takes the letter while focus is away, so the first report after the bounce is the first to show it.
        for (const bool late : {false, true}) {
            FakeResources resources;
            realMode = ngosen::Mode::Sen;
            realtextLen.store(0);
            FakeLoop            loop;
            auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("ibus", true, "google-chrome"), ngosen::test::AppQuirks{});
            auto*               app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            const auto typeText = [&](const std::string& typed) {
                for (const char c : typed) {
                    app->type(static_cast<uint32_t>(c));
                    loop.pump(150);
                }
            };
            typeText("tiee");
            app->leaveFocus(3);
            app->pageTakesKeyUnreported('n', "n");
            loop.pump(late ? 1200 : 60);
            typeText("gs ");
            // Too late to join the letter to the word, so the word is over.
            check(app->text() == (late ? "tiêngs " : "tiếng "), std::string("stray key: taken while focus is away") + (late ? ", then a long pause" : ""), app->text());
        }
        // A release that is not a stray key still opens the next cell with its letter.
        {
            FakeResources resources;
            realMode = ngosen::Mode::Sen;
            realtextLen.store(0);
            FakeLoop            loop;
            auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, field, bouncing);
            auto*               app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            for (const char c : std::string("ngaf")) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(150);
            }
            app->focusNewFieldWith("", 5);
            loop.pump(50);
            app->pageTakesKey('a', "a", "");
            loop.pump(100);
            app->type('s');
            loop.pump(300);
            check(app->text() == "á", "stray key: a cell opened by its key keeps the letter", app->text());
        }
        // A word the engine has already let go of, as a macro, is not retyped and its commit still goes out.
        {
            FakeResources resources;
            resources.setMacros({{"q", "hello"}});
            realMode = ngosen::Mode::Sen;
            realtextLen.store(0);
            FakeLoop            loop;
            auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, field, atChange);
            auto*               app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            app->type('q');
            loop.pump(150);
            app->type(' ');
            app->typeAfterEdit("a", 1, 0);
            loop.pump(300);
            check(app->text().find("hello") != std::string::npos, "stray key: a macro keeps its expansion", app->text());
        }
        // After a reset the letter is no longer ours to retype, and a repaired one does not hide the next
        // cell's letter.
        for (const bool resetFirst : {true, false}) {
            FakeResources resources;
            realMode = ngosen::Mode::Sen;
            realtextLen.store(0);
            FakeLoop            loop;
            auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, field, bouncing);
            auto*               app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            app->type('d');
            loop.pump(150);
            app->type('d');
            app->typeAfterEdit("i", 2);
            loop.pump(150);
            if (resetFirst) {
                state.reset();
                app->releaseKey('i');
                loop.pump(300);
                check(app->text() == "đi", "stray key: a reset drops the letter seen", app->text());
                continue;
            }
            app->releaseKey('i');
            loop.pump(150);
            app->focusNewFieldWith("", 5);
            loop.pump(50);
            app->pageTakesKey('a', "a", "");
            loop.pump(100);
            app->type('s');
            loop.pump(300);
            check(app->text() == "á", "stray key: a repaired letter does not take the next cell's release", app->text());
        }
        ngosen::test::AppQuirks steady = bouncing;
        steady.bouncesEmptyAfterEdit   = false;
        steady.bounceOnEditMs          = 0;
        steady.reportsTextAtChange     = true;
        steady.reportDelayMs           = 5;
        expect("field that does not refocus", runIn(field, steady, "ngaf", 'y', 1, " ", false, 150, 150, 0), "ngyà ");
    }

    // Brave on GNOME 51 bounces focus as soon as it gets our Backspace and applies it only after the
    // commit we send once the wait gives up, so its first report after the bounce lacks the word.
    void testLateBackspaceAfterBounce() {
        const Field             field = makeField("ibus", true, "brave-browser.desktop");
        ngosen::test::AppQuirks quirks;
        quirks.lagMs                      = 50;
        quirks.backspaceLagMs             = 60;
        quirks.bounceOnEditMs             = 30;
        const std::string           typed = "oonr thuwowngf taamf ";
        const std::vector<uint32_t> keys(typed.begin(), typed.end());
        const std::string           text = ngosen::test::typeInApp(field, quirks, keys, std::vector<int>(keys.size(), 150));
        check(text == "ổn thường tầm ", "late Backspace after a bounce keeps the word", text);
    }

    // Switching fields quickly is not a redraw, so a field that never redraws commits as fast as before.
    void testQuickSwitchesNoRedrawWait() {
        for (const auto& [frontend, surrounding] : std::vector<std::pair<std::string, bool>>{{"xim", false}, {"wayland", true}}) {
            realMode = ngosen::Mode::Sen;
            realtextLen.store(0);
            FakeLoop            loop;
            FakeResources       resources;
            auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField(frontend, surrounding), ngosen::test::AppQuirks{});
            auto*               app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            for (int i = 0; i < 2; ++i) {
                loop.pump(30);
                state.deactivate(true);
                loop.pump(3);
                state.activate(ngosen::Mode::Sen, true);
            }
            for (const char c : std::string("tie")) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(100);
            }
            const uint64_t start = ngosen::monotonicUs();
            app->type('e');
            while (app->text() != "tiê" && ngosen::monotonicUs() - start < 300000)
                loop.pump(1);
            const auto ms = static_cast<int>((ngosen::monotonicUs() - start) / 1000);
            check(app->text() == "tiê" && ms < 90, "quick field switches: no wait for a redraw (" + frontend + ")", app->text() + ", " + std::to_string(ms) + " ms");
        }
    }

    // WPS leaves focus twice right after a deleted selection or a copy, but never after our edits, so one
    // redraw wait without a bounce must not make every later edit wait as long.
    void testRedrawWaitEndsInFieldThatStays() {
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("fcitx4", true, "wps"), ngosen::test::AppQuirks{.reportsEmptyText = true});
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        for (const char c : std::string("xinn")) {
            app->type(static_cast<uint32_t>(c));
            loop.pump(100);
        }
        app->type(ngosen::key::BackSpace);
        loop.pump(5);
        for (int i = 0; i < 2; ++i) {
            app->leaveFocus(1);
            loop.pump(3);
        }
        loop.pump(300);
        const std::vector<std::pair<char, std::string>> steps{{' ', "xin "},          {'t', "xin t"},          {'i', "xin ti"},        {'e', "xin tie"},
                                                              {'e', "xin tiê"},       {'n', "xin tiên"},       {'g', "xin tiêng"},     {'s', "xin tiếng"},
                                                              {' ', "xin tiếng "},    {'v', "xin tiếng v"},    {'i', "xin tiếng vi"},  {'e', "xin tiếng vie"},
                                                              {'e', "xin tiếng viê"}, {'t', "xin tiếng viêt"}, {'j', "xin tiếng việt"}};
        std::vector<int>                                editMs;
        for (const auto& [key, want] : steps) {
            const std::string before = app->text();
            const uint64_t    start  = ngosen::monotonicUs();
            app->type(static_cast<uint32_t>(key));
            while (app->text() != want && ngosen::monotonicUs() - start < 300000)
                loop.pump(1);
            if (want != before + key)
                editMs.push_back(static_cast<int>((ngosen::monotonicUs() - start) / 1000));
            loop.pump(100);
        }
        const int   later = editMs.size() > 1 ? *std::max_element(editMs.begin() + 1, editMs.end()) : -1;
        std::string timings;
        for (const int ms : editMs)
            timings += std::to_string(ms) + " ms ";
        check(app->text() == "xin tiếng việt" && editMs.size() == 4 && later < 60, "field that stays after a bounce: later edits need no redraw wait",
              app->text() + ", " + timings);
    }

    // Univer's input box takes one key, hands it to the sheet and empties itself, so its reports show
    // neither the word nor a cursor move.
    void testFieldEmptiedAfterEachKey() {
        const Field                 chrome = makeField("ibus", true, "google-chrome.desktop");
        const std::string           typed  = "tieengs vieetj ddaay laf ";
        const std::vector<uint32_t> keys(typed.begin(), typed.end());
        ngosen::test::AppQuirks     quirks;
        quirks.keepsOwnText       = true;
        quirks.emptiesAfterEditMs = 40;
        FakeResources resources;
        const auto    sheet = ngosen::test::typeInAppTraced(resources, chrome, quirks, keys, std::vector<int>(keys.size(), 150));
        check(sheet.text == "tiếng việt đây là ", "field emptied after each key: tones still land", sheet.text);
    }

    // Handsontable opens a cell editor on the first key, which reaches the page while no field is focused:
    // the editor reports empty, then holds that letter, and the word goes on from it.
    void testCellOpenedByFirstKey() {
        const Field   chrome = makeField("ibus", true, "google-chrome.desktop");
        FakeResources resources;
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop            loop;
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, chrome, ngosen::test::AppQuirks{});
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        const auto typeText = [&](const std::string& typed) {
            for (const char c : typed) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(100);
            }
            loop.pump(200);
            return app->text();
        };
        const auto openCell = [&](const std::string& before, const std::string& after) {
            app->focusNewFieldWith("", 5);
            loop.pump(50);
            app->pageTakesKey(static_cast<uint32_t>(before.back()), before, after);
            loop.pump(100);
        };
        openCell("d", "");
        const std::string dd = typeText("daay ");
        check(dd == "đây ", "cell opened by its first key: dd gives đ", dd);
        // The next cell comes within a focus bounce, as Enter in a sheet does.
        openCell("a", "");
        const std::string aw = typeText("wn ");
        check(aw == "ăn ", "next cell opened by its first key: aw gives ă", aw);
        // A field that already held a letter when it got focus did not get it from a key just now.
        app->focusNewFieldWith("a", 300);
        loop.pump(450);
        const std::string held = typeText("s ");
        check(held == "as ", "field holding one letter at focus: no word taken from it", held);
        // A release from the last cell says nothing about a field the user moves to before the next key.
        for (const int ms : {5, 300}) {
            openCell("a", "");
            app->focusNewFieldWith("a", ms);
            loop.pump(450);
            const std::string moved = typeText("s ");
            check(moved == "as ", "field reached after a cell's first key: no word taken from it", moved);
        }
        // AG Grid reports the letter only with the next key's change, so the word is fixed one key later.
        for (const auto& [first, rest, want] : {std::make_tuple('d', "daay ", "đây "), std::make_tuple('a', "wn ", "ăn "), std::make_tuple('a', "s ", "á ")}) {
            app->focusNewFieldWith("", 5);
            loop.pump(50);
            app->pageTakesKeyUnreported(static_cast<uint32_t>(first), std::string(1, first));
            loop.pump(100);
            const std::string late = typeText(rest);
            check(late == want, "cell whose first letter is reported late: word starts from it", late);
        }
    }

    // On GNOME the first key typed right after Alt+Tab can reach the window before the input method gets
    // focus-in, in the middle of text the field already holds.
    void testFirstKeyBeforeFocusMidText() {
        const Field   chrome = makeField("ibus", true, "google-chrome.desktop");
        FakeResources resources;
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop            loop;
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, chrome, ngosen::test::AppQuirks{});
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        const auto typeText = [&](const std::string& typed) {
            for (const char c : typed) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(100);
            }
            loop.pump(200);
            return app->text();
        };
        const auto switchIn = [&](const std::string& before, char key, const std::string& after) {
            app->focusNewFieldWith(before, 5);
            loop.pump(50);
            app->pageTakesKey(static_cast<uint32_t>(key), std::string(1, key), after);
            loop.pump(100);
        };
        switchIn("xin ", 'n', "chào ");
        const std::string mid = typeText("guwx ");
        check(mid == "xin ngữ chào ", "first key before focus-in, mid text: word starts from it", mid);
        switchIn("xin chào ", 'd', "");
        const std::string end = typeText("dax ");
        check(end == "xin chào đã ", "first key before focus-in, end of text: word starts from it", end);
        // The letter goes on a word the field already held: a tone on that letter alone would split the word.
        switchIn("xin c", 'a', "");
        const std::string inWord = typeText("s ");
        check(inWord == "xin cas ", "first key before focus-in, inside a word: nothing taken", inWord);
        // Ctrl+F and the like move focus while held: that release typed nothing into the new field.
        app->focusNewFieldWith("xin a", 5);
        loop.pump(50);
        FakeKey shortcutUp('a', true, ngosen::modifier::Ctrl);
        state.keyEvent(shortcutUp);
        loop.pump(100);
        const std::string shortcut = typeText("s ");
        check(shortcut == "xin as ", "release of a shortcut after focus-in: nothing taken", shortcut);
    }

    // Firefox can get both the press and the release of the first key after Alt+Tab before focus-in, so
    // the only sign of it is one letter more at the cursor than the field held when it lost focus.
    void testFirstKeyTypedWhileAway() {
        FakeResources resources;
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop            loop;
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("fcitx4", true, "firefox"), ngosen::test::AppQuirks{});
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        const auto typeText = [&](const std::string& typed) {
            for (const char c : typed) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(100);
            }
            loop.pump(200);
            return app->text();
        };
        const auto away = [&](const std::string& text, size_t cursor, const std::string& typed, const std::string& backIn = "firefox") {
            app->setProgram("firefox");
            app->focusNewFieldWith(text, 5);
            loop.pump(50);
            app->moveCursor(cursor);
            loop.pump(50);
            app->returnWithText(typed, 300);
            app->setProgram(backIn);
            loop.pump(400);
        };
        away("xin chào ", 4, "n");
        const std::string mid = typeText("guwx ");
        check(mid == "xin ngữ chào ", "first key typed while away, mid text: word starts from it", mid);
        away("xin chào ", 9, "d");
        const std::string end = typeText("dax ");
        check(end == "xin chào đã ", "first key typed while away, end of text: word starts from it", end);
        away("xin c", 5, "a");
        const std::string inWord = typeText("s ");
        check(inWord == "xin cas ", "letter typed while away inside a word: nothing taken", inWord);
        away("xin chào ", 4, "nn");
        const std::string two = typeText("guwx ");
        check(two == "xin nnguwx chào ", "two letters typed while away: nothing taken", two);
        // On GNOME with IBus every window shares one context: a field another app left says nothing here.
        away("xin chào ", 4, "n", "org.gnome.TextEditor");
        const std::string other = typeText("guwx ");
        check(other == "xin nguwx chào ", "focus back in another app: nothing taken", other);
        away("xin chào ", 4, "n");
        const std::string nbsp = typeText("guwx ");
        check(nbsp == "xin ngữ chào ", "letter typed while away after U+00A0: word starts from it", nbsp);
        away("xin \u201c", 5, "a");
        const std::string quote = typeText("s ");
        check(quote == "xin \u201c\u00e1 ", "letter typed while away after an opening quote: word starts from it", quote);
        // A bounce before any key must not save the missed letter as text the field held.
        away("xin chào ", 4, "n");
        app->leaveFocus(30);
        loop.pump(100);
        const std::string bounce = typeText("guwx ");
        check(bounce == "xin ngữ chào ", "focus bounce after focus back: word starts from the letter", bounce);
        // Any field holding one letter would match an empty one, so another field's letter is left alone.
        away("", 0, "a");
        const std::string empty = typeText("s ");
        check(empty == "as ", "field left empty, back to one letter: nothing taken", empty);
        // GNOME's shared context makes the switch back look like a focus bounce.
        away("xin chào ", 4, "", "org.gnome.TextEditor");
        app->gnomeReturnWithKey('n', 40);
        app->setProgram("firefox");
        loop.pump(400);
        const std::string gnome = typeText("guwx ");
        check(gnome == "xin ngữ chào ", "key seen in the window left, letter landed here: word starts from it", gnome);
    }

    // Keys 150 ms apart, but the two after each Backspace come before the app reports it, so the word's
    // next replacement goes through backspaces.
    void typeWithQuickRetype(ngosen::test::FakeApp* app, FakeLoop& loop, const std::string& typed) {
        for (size_t i = 0; i < typed.size(); ++i) {
            app->type(typed[i] == '\b' ? ngosen::key::BackSpace : static_cast<uint32_t>(typed[i]));
            const bool quick = typed[i] == '\b' || (i > 0 && typed[i - 1] == '\b');
            loop.pump(quick ? 20 : 150);
        }
    }

    // Firefox's snap on a busy page applies forwarded backspaces soon but reports the result long after.
    void testFcitx4FirefoxCommitsBeforeLateReport() {
        FakeResources resources;
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop                loop;
        ngosen::test::AppQuirks quirks;
        quirks.reportDelayMs      = 80;
        quirks.backspaceLagMs     = 10;
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("fcitx4", true, "firefox"), quirks);
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        state.activate(ngosen::Mode::Sen, false);
        typeWithQuickRetype(app, loop, "tieeng\bg");
        app->type('s');
        loop.pump(20);
        check(app->text() == "tiếng", "snap Firefox, busy page: the commit goes before the late report", app->text());
        loop.pump(300);
        check(app->text() == "tiếng", "snap Firefox, busy page: the word is right in the end", app->text());
    }

    // A page too busy to apply the backspaces within the short wait has them land after the commit once;
    // the rest of that field waits as long as other apps do.
    void testFcitx4FirefoxBackspacesOvertakeOnce() {
        FakeResources resources;
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop                loop;
        ngosen::test::AppQuirks quirks;
        quirks.reportDelayMs      = 80;
        quirks.keyStepMs          = 10;
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("fcitx4", true, "firefox"), quirks);
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        state.activate(ngosen::Mode::Sen, false);
        const auto typeWords = [&](const std::string& typed) {
            typeWithQuickRetype(app, loop, typed);
            loop.pump(400);
        };
        typeWords("tieeng\bgs daau\bus nhieeu\buf ");
        check(isEndsWith(app->text(), " dấu nhiều "), "snap Firefox, backspaces overtook a commit: the next words wait for them", app->text());
        app->focusNewFieldWith("", 500);
        loop.pump(600);
        typeWords("daau\bus ");
        check(app->text() == "dâấ ", "snap Firefox, another field: the short wait is back", app->text());
    }

    // A backspace landing after a one-letter commit erases all of it, which looks like the word before
    // the replacement until a later key shows in a report.
    void testFcitx4FirefoxBackspaceErasesWholeCommit() {
        FakeResources resources;
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop                loop;
        ngosen::test::AppQuirks quirks;
        quirks.reportDelayMs      = 80;
        quirks.backspaceLagMs     = 20;
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("fcitx4", true, "firefox"), quirks);
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        state.activate(ngosen::Mode::Sen, false);
        typeWithQuickRetype(app, loop, "ga\bas ga\bas ga\bas ");
        loop.pump(400);
        check(isEndsWith(app->text(), " gá gá "), "snap Firefox, a backspace erased a whole commit: the next words wait for it", app->text());
    }

    // English mode opens no check after a macro, so nothing would notice its expansion being overtaken.
    // Types in English mode with macros on; \b is Backspace, and `between` runs before `after`.
    std::string typedWhileOff(FakeResources& resources, const Field& field, const ngosen::test::AppQuirks& quirks, const std::string& keys,
                              const std::function<void(ngosen::test::FakeApp&, ngosen::TypingState&)>& between = {}, const std::string& after = "") {
        resources.mutableOptions().enableMacroInOffMode = true;
        realMode                                        = ngosen::Mode::Off;
        realtextLen.store(0);
        FakeLoop            loop;
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, field, quirks);
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        state.activate(ngosen::Mode::Off, false);
        const auto type = [&](const std::string& text) {
            for (const unsigned char c : text) {
                app->type(c == '\b' ? ngosen::key::BackSpace : static_cast<uint32_t>(c));
                loop.pump(60);
            }
        };
        type(keys);
        if (between) {
            between(*app, state);
            loop.pump(60);
        }
        type(after);
        loop.pump(300);
        realMode = ngosen::Mode::Sen;
        return app->text();
    }

    void testMacroInOffLeavesCommandsAndAppsSetToOff() {
        FakeResources resources;
        resources.setMacros({{"ko", "không"}});
        std::string text = typedWhileOff(resources, makeField("wayland", true, "org.kde.konsole"), {}, "ko ");
        check(text == "ko ", "English mode: a terminal gets an abbreviation as typed", text);
        text = typedWhileOff(resources, makeField("wayland", true, "org.kde.kwrite"), {}, "ko ");
        check(text == "không ", "English mode: an editor expands an abbreviation", text);
        const auto keptOff = [](ngosen::test::FakeApp&, ngosen::TypingState& state) { state.setAppKeptOff(true); };
        text               = typedWhileOff(resources, makeField("wayland", true, "org.kde.kwrite"), {}, "", keptOff, "ko ");
        check(text == "ko ", "English mode: an app set to Off in the mode menu gets an abbreviation as typed", text);
        Field password    = makeField("wayland", true, "org.kde.kwrite");
        password.password = true;
        text              = typedWhileOff(resources, password, {}, "ko ");
        check(text == "ko ", "English mode: a password field gets an abbreviation as typed", text);
        const std::string           typed = "ko ko ";
        const std::vector<uint32_t> keys(typed.begin(), typed.end());
        text = ngosen::test::typeInApp(resources, password, {}, keys, std::vector<int>(keys.size(), 30));
        check(text == "ko ko ", "Vietnamese typing: a password field gets an abbreviation as typed", text);
        text = ngosen::test::typeInApp(resources, makeField("wayland", true, "org.kde.kwrite"), {}, keys, std::vector<int>(keys.size(), 30));
        check(text == "không không ", "Vietnamese typing: a field after a password field expands an abbreviation", text);

        for (const bool terminal : {true, false}) {
            text = typedWhileOff(resources, makeField("wayland", true, "code"), {.keepsOnlyCommits = terminal}, "ko ");
            check(text == "ko ", std::string("English mode: a code editor's ") + (terminal ? "terminal" : "text") + " gets an abbreviation as typed", text);
        }
    }

    void testMacroInOffFollowsTheField() {
        FakeResources resources;
        resources.setMacros({{"abcd", "X"}});
        const auto  replaced = [](ngosen::test::FakeApp& app, ngosen::TypingState&) { app.pageShowsCell("1234"); };
        std::string text     = typedWhileOff(resources, makeField("wayland", true), {}, "abc ", replaced, "\bd ");
        check(text == "123d ", "English mode: Backspace reopens no word the page replaced", text);
        text = typedWhileOff(resources, makeField("dbus", true), {.reports = false}, "abc ", [](ngosen::test::FakeApp&, ngosen::TypingState& state) { state.appReset(); }, "\bd ");
        check(text == "abcd ", "English mode: Backspace reopens no word after the app resets", text);

        text = typedWhileOff(
            resources, makeField("wayland", true), {}, "prefix ab ", [](ngosen::test::FakeApp& app, ngosen::TypingState&) { app.pageShowsCell("prefix ab"); }, "\bcd ");
        check(text == "prefix acd ", "English mode: Backspace reopens no word whose Space the field dropped", text);

        const auto suggests = [](ngosen::test::FakeApp& app, ngosen::TypingState&) { app.suggest("word", true); };
        text                = typedWhileOff(resources, makeField("wayland", true), {}, "abc", suggests, "\bd ");
        check(text == "X ", "English mode: Backspace over a suggestion keeps the word typed", text);

        FakeResources repeated;
        repeated.setMacros({{"grass", "X"}, {"roses", "Y"}});
        for (const auto& [keys, want] : std::vector<std::pair<std::string, std::string>>{{"grassx\b ", "X "}, {"grasssx\b ", "grasss "}, {"rosesx\b ", "Y "}}) {
            text = typedWhileOff(repeated, makeField("wayland", true), {}, keys);
            check(text == want, "English mode: " + keys + " reads the keys left as they were typed", text);
        }

        FakeResources custom;
        custom.mutableOptions().inputMethod = "Custom";
        custom.setCustomKeymap({{"a", "A_Â"}, {"w", "A_Ă"}, {"é", "DauSac"}, {"[", "DauSac"}});
        custom.setMacros({{"abc", "X"}, {"aã", "X"}});
        text = typedWhileOff(custom, makeField("wayland", true), {.locksOn = true}, "abc[x\bd ");
        check(text == "abc[d ", "English mode: Backspace with Caps Lock on commits nothing held back", text);
        text = typedWhileOff(custom, makeField("wayland", true), {}, "prefix a\xe9\b ");
        check(text == "prefix a ", "English mode: Backspace takes a whole letter such as é", text);
    }

    void testMacroInOffTakesTheKeysTyped() {
        FakeResources resources;
        resources.setMacros({{"không", "X"}, {"ấ", "V"}, {"khong", "W"}, {"việt", "Y"}});
        for (const bool reports : {true, false})
            for (const auto& [keys, want] : std::vector<std::pair<std::string, std::string>>{
                     {"x khoong ", "x X "},
                     {"x aas ", "x V "},
                     {"khong ", "W "},
                     {"khoongg\b ", "X "},
                     {"aa\b ", "a "},
                     {"vieetj\bj ", "Y "},
                     {"tienf hoaf test huf windows tets aaa xooong ", "tienf hoaf test huf windows tets aaa xooong "},
                     {"khoong\b ", "khoon "},
                     {"khoo \bng ", "X "},
                     {"xkho \bng ", "xkhong "},
                     {"a \b\bkhong ", "W "},
                     {"khong \bng ", "Wng "},
                 }) {
                const auto text = typedWhileOff(resources, makeField("wayland", reports), {}, keys);
                check(text == want, "English mode: " + keys + " with macros, the field reports " + std::to_string(reports), text);
            }
        const std::string fixed = typeGuessingInApp(makeField("wayland", true), ngosen::Mode::Off, "huowang tienf ",
                                                    {.guess = true, .fix = true, .wide = true, .macrosWhileOff = true, .macros = {{"vn", "X"}}, .shippedTable = true});
        check(fixed == "huowang tienf ", "English mode: typos stay as typed while macros are on", fixed);
        realMode = ngosen::Mode::Sen;
    }

    void testMacroInOffMatchesKeysThatWouldCompose() {
        FakeResources resources;
        resources.setMacros({{"usa", "A"}, {"asap", "B"}, {"os", "C"}, {"pos", "D"}, {"who", "E"}});
        for (const auto& [keys, want] : std::vector<std::pair<std::string, std::string>>{
                 {"usa ", "A "},
                 {"asap ", "B "},
                 {"os ", "C "},
                 {"pos ", "D "},
                 {"who ", "E "},
             }) {
            const auto text = typedWhileOff(resources, makeField("wayland", true), {}, keys);
            check(text == want, "English mode: the abbreviation " + keys + "is matched by its keys", text);
        }
        realMode = ngosen::Mode::Sen;
    }

    void testMacroInOffTakesBracketsAsTyped() {
        for (const int transform : {1, 2}) {
            FakeResources resources;
            resources.setMacros({{"usa", "A"}, {"who", "E"}});
            resources.mutableOptions().bracketTransform = transform;
            const Field       editor                    = makeField("wayland", true, "org.kde.kwrite");
            const std::string what                      = "English mode, brackets as letters " + std::to_string(transform) + ": ";
            for (const auto& [keys, want] : std::vector<std::pair<std::string, std::string>>{{"who[", "E["}, {"who[[", "E[["}, {"usa[[", "A[["}, {"who]] ", "E]] "}}) {
                const std::string text = typedWhileOff(resources, editor, {}, keys);
                check(text == want, what + keys, text);
            }
        }
    }

    void testEachTypingHasItsOwnMacros() {
        FakeResources resources;
        resources.setMacros({{"hn", "Hà Nội"}, {"kg", "kính gửi"}});
        resources.setEnglishMacros({{"ok", "okay"}, {"kg", "kính gửi"}});
        std::string text = typedWhileOff(resources, makeField("wayland", true), {}, "ok hn kg ");
        check(text == "okay hn kính gửi ", "English mode: only the macros for English expand", text);
        const auto reload = [](ngosen::test::FakeApp&, ngosen::TypingState& state) { state.setEngine(); };
        text              = typedWhileOff(resources, makeField("wayland", true), {}, "", reload, "ok hn ");
        check(text == "okay hn ", "English mode: an engine made again expands the macros for English", text);
        const std::string           typed = "ok hn kg ";
        const std::vector<uint32_t> keys(typed.begin(), typed.end());
        text = ngosen::test::typeInApp(resources, makeField("wayland", true), {}, keys, std::vector<int>(keys.size(), 20));
        check(text == "ok Hà Nội kính gửi ", "Vietnamese typing: only the macros for Vietnamese expand", text);
    }

    // Google Docs in Chrome on Wayland reports a lone _ whatever is typed.
    void testSymbolMacroBehindPlaceholder() {
        const Field             docs   = makeField("ibus", true, "google-chrome.desktop");
        const MacroList         macros = {{"#dc", "địa chỉ"}, {">=", "≥"}};
        ngosen::test::AppQuirks quirks;
        quirks.frozenText   = "_";
        quirks.frozenCursor = 1;
        const auto  typed   = [&](const std::string& keys) { return typedMacroKeys(docs, keys, macros, ngosen::Mode::Sen, std::string::npos, 0, quirks); };
        std::string text    = typed("a #dc b >= ");
        check(text == "a địa chỉ b ≥ ", "symbol macro: a field that reports only _", text);
        text = typed("a x#dc x>= ");
        check(text == "a x#dc x>= ", "symbol macro: behind a letter in a field that reports only _", text);
    }

    void testSymbolMacroInOff() {
        const Field   editor = makeField("wayland", true, "org.kde.kwrite");
        FakeResources resources;
        resources.setMacros({{">=", "≥"}, {"g.h", "giờ học"}, {"x.aa", "xa"}});
        std::string text = typedWhileOff(resources, editor, {}, "a >= b");
        check(text == "a ≥ b", "English mode: a macro of symbols expands", text);
        text = typedWhileOff(resources, editor, {}, "g.h x.aa ");
        check(text == "giờ học xa ", "English mode: a macro with a symbol in it expands", text);
        text = typedWhileOff(resources, makeField("wayland", true, "org.kde.konsole"), {}, ">= g.h ");
        check(text == ">= g.h ", "English mode: a terminal keeps a macro of symbols as typed", text);
        const auto keptOff = [](ngosen::test::FakeApp&, ngosen::TypingState& state) { state.setAppKeptOff(true); };
        text               = typedWhileOff(resources, editor, {}, "", keptOff, ">= ");
        check(text == ">= ", "English mode: an app set to Off keeps a macro of symbols as typed", text);
        Field password    = editor;
        password.password = true;
        text              = typedWhileOff(resources, password, {}, ">= ");
        check(text == ">= ", "English mode: a password field keeps a macro of symbols as typed", text);
        const Field blind = makeField("ibus", false, "org.kde.kwrite");
        text              = typedWhileOff(resources, blind, {}, "x >= g.h ");
        check(text == "x ≥ giờ học ", "English mode: a field that reports no text expands a macro of symbols", text);
        const auto click = [](ngosen::test::FakeApp& app, ngosen::TypingState&) {
            g_mouse_clicked.store(true);
            app.moveCursor(0);
        };
        text = typedWhileOff(resources, blind, {}, "x >=", click, " ");
        check(text == " x >=", "English mode: a click away from the symbols leaves the text alone", text);

        resources.setEnglishMacros({{"ok", "okay"}});
        text = typedWhileOff(resources, editor, {}, ">= ok ");
        check(text == ">= okay ", "English mode: a macro of symbols for Vietnamese stays as typed", text);
        resources.setMacros({{"hn", "Hà Nội"}});
        resources.setEnglishMacros({{">=", "≥"}});
        text = typedWhileOff(resources, editor, {}, ">= ");
        check(text == "≥ ", "English mode: a macro of symbols for English expands", text);
        const std::string           typed = ">= ";
        const std::vector<uint32_t> keys(typed.begin(), typed.end());
        text = ngosen::test::typeInApp(resources, editor, {}, keys, std::vector<int>(keys.size(), 30));
        check(text == ">= ", "Vietnamese typing: a macro of symbols for English stays as typed", text);
    }

    // Firefox resets the context after every key, before or after it reports that key. ^ is a click.
    void testMacroInOffThroughFirefoxResets() {
        const auto typed = [](const std::string& keys, int reportDelayMs, bool password = false) {
            FakeResources resources;
            resources.mutableOptions().enableMacroInOffMode = true;
            resources.setMacros({{"không", "X"}, {"ng", "V"}});
            realMode = ngosen::Mode::Off;
            realtextLen.store(0);
            FakeLoop                loop;
            ngosen::test::AppQuirks quirks;
            quirks.reportDelayMs       = reportDelayMs;
            quirks.reportsTextAtChange = true;
            Field field                = makeField("fcitx4", true, "firefox");
            field.password             = password;
            auto                owned  = std::make_unique<ngosen::test::FakeApp>(loop, field, quirks);
            auto*               app    = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            state.activate(ngosen::Mode::Off, false);
            for (const unsigned char c : keys) {
                if (c == '^') {
                    g_mouse_clicked.store(true);
                    continue;
                }
                app->type(c == '\b' ? ngosen::key::BackSpace : static_cast<uint32_t>(c));
                loop.pump(10);
                if (state.isEmptyHistory())
                    state.appReset();
                loop.pump(100);
            }
            loop.pump(400);
            realMode = ngosen::Mode::Sen;
            return app->text();
        };
        for (const int reportDelayMs : {0, 20})
            for (const auto& [keys, want] : std::vector<std::pair<std::string, std::string>>{{"x khoong ", "x X "},
                                                                                             {"hello khoong tienf ", "hello X tienf "},
                                                                                             {"khoongg\b ", "X "},
                                                                                             {"khoo \bng ", "khoong "},
                                                                                             {"khong ", "khong "},
                                                                                             {"khoong^ ", "khoong "},
                                                                                             {"^khoong ", "X "}}) {
                const auto text = typed(keys, reportDelayMs);
                check(text == want, "English mode in Firefox: " + keys + " through its resets, reported " + std::to_string(reportDelayMs) + " ms late", text);
            }
        const auto text = typed("khoong ", 0, true);
        check(text == "khoong ", "English mode in Firefox: a password keeps its keys", text);
    }

    void testFcitx4FirefoxMacroInOffWaitsFull() {
        FakeResources resources;
        resources.mutableOptions().enableMacroInOffMode = true;
        resources.setMacros({{"vn", "việt nam"}});
        realMode = ngosen::Mode::Off;
        realtextLen.store(0);
        FakeLoop                loop;
        ngosen::test::AppQuirks quirks;
        quirks.reportDelayMs      = 80;
        quirks.backspaceLagMs     = 20;
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("fcitx4", true, "firefox"), quirks);
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        state.activate(ngosen::Mode::Off, false);
        typeWithQuickRetype(app, loop, "vx\bn vx\bn vx\bn ");
        loop.pump(400);
        check(app->text() == "việt nam việt nam việt nam ", "snap Firefox, English mode: a macro waits for its backspaces", app->text());
        realMode = ngosen::Mode::Sen;
    }

    // A key we see while focus is away was not missed, though a late report may not show it yet.
    void testKeyInFocusGapNotTakenAsAway() {
        FakeResources resources;
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop                loop;
        ngosen::test::AppQuirks quirks;
        quirks.reportDelayMs       = 100;
        quirks.reportsTextAtChange = true;
        auto                owned  = std::make_unique<ngosen::test::FakeApp>(loop, makeField("fcitx4", true, "firefox"), quirks);
        auto*               app    = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        app->focusNewFieldWith("xin chào ", 300);
        loop.pump(400);
        app->moveCursor(4);
        loop.pump(100);
        app->type('a');
        loop.pump(80);
        app->leaveFocus(50);
        state.reset(true);
        loop.pump(20);
        app->type(' ');
        loop.pump(30);
        app->type('s');
        loop.pump(100);
        app->type(' ');
        loop.pump(200);
        check(app->text() == "xin a s chào ", "key seen during a focus bounce: the letter before it is not taken", app->text());
    }

    // Chromium on X11 reports no surrounding text, so the letter a cell opened with can't be seen: it is
    // taken only when the next key changes it.
    void testCellOpenedByFirstKeyNoSurrounding() {
        Field chromium            = makeField("dbus", false, "chromium.desktop");
        chromium.keyEventOrderFix = true;
        FakeResources resources;
        resources.setMacros({{"s", "search"}});
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop            loop;
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, chromium, ngosen::test::AppQuirks{});
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        const auto typeText = [&](const std::string& typed) {
            for (const char c : typed) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(100);
            }
            loop.pump(200);
            return app->text();
        };
        const auto openWith = [&](const std::string& held, char key, const std::string& shown) {
            app->focusNewFieldWith(held, 5);
            loop.pump(50);
            app->pageTakesKey(static_cast<uint32_t>(key), shown, "");
            loop.pump(100);
        };
        for (const auto& [first, rest, want] :
             {std::make_tuple('d', "daay ", "đây "), std::make_tuple('D', "daay ", "Đây "), std::make_tuple('a', "wn ", "ăn "), std::make_tuple('a', "s ", "á ")}) {
            openWith("", first, std::string(1, first));
            const std::string cell = typeText(rest);
            check(cell == want, "cell opened by its first key, no surrounding text: word starts from it", cell);
        }
        openWith("xin ", 'd', "d");
        const std::string mid = typeText("dax ");
        check(mid == "xin đã ", "first key before focus-in, no surrounding text: word starts from it", mid);
        // A letter the next key leaves alone needs no fixing, and may not be in the field at all.
        openWith("", 'n', "n");
        const std::string kept = typeText("haanj ");
        check(kept == "nhận ", "letter the next key leaves alone: typed as before", kept);
        // A page shortcut such as GitHub's s focuses a search box without typing into it.
        openWith("", 's', "");
        const std::string search = typeText("tieengs ");
        check(search == "tiếng ", "shortcut that focuses a field, no surrounding text: nothing deleted", search);
        // Space after the shortcut letter would expand a macro named after it.
        openWith("", 's', "");
        const std::string space = typeText(" ");
        check(space == " ", "shortcut letter that names a macro: no expansion", space);
    }

    // Firefox on KDE can hide both the press and the release of the key that opens the next cell: the cell
    // just shows the letter after Enter, and the word goes on from it.
    void testCellLetterWithNoKey() {
        const Field   firefox = makeField("wayland", true, "firefox");
        FakeResources resources;
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop            loop;
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, firefox, ngosen::test::AppQuirks{});
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        const auto typeText = [&](const std::string& typed) {
            for (const char c : typed) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(100);
            }
            loop.pump(200);
            return app->text();
        };
        typeText("nhaanj");
        for (const uint32_t enter : {ngosen::key::Return, ngosen::key::KP_Enter}) {
            app->type(enter);
            loop.pump(150);
            app->pageShowsCell("d");
            loop.pump(150);
            const std::string cell = typeText("daay");
            check(cell == "đây", "cell showing a letter with no key after Enter: dd gives đ", cell);
        }
        // Firefox on KDE gives the new cell's editor focus first, empty, and then shows the letter.
        for (const uint32_t enter : {ngosen::key::Return, ngosen::key::KP_Enter}) {
            app->type(enter);
            app->focusNewFieldWith("", 5);
            loop.pump(150);
            app->pageShowsCell("d");
            loop.pump(150);
            const std::string cell = typeText("daay");
            check(cell == "đây", "new cell editor focused after Enter, then showing a letter: dd gives đ", cell);
        }
        // Up and Down through a field's history, or Tab completing, can bring back a one-letter entry.
        for (const uint32_t recall : {ngosen::key::Up, ngosen::key::Down, ngosen::key::Tab}) {
            app->pageShowsCell("");
            loop.pump(150);
            app->type(recall);
            loop.pump(150);
            app->pageShowsCell("a");
            loop.pump(150);
            const std::string recalled = typeText("s ");
            check(recalled == "as ", "one-letter entry recalled by Up, Down or Tab: no word taken from it", recalled);
        }
        // Enter in a one-line field that already held one letter shows no new text.
        app->focusNewFieldWith("a", 300);
        loop.pump(450);
        app->type(ngosen::key::Return);
        loop.pump(150);
        const std::string held = typeText("s ");
        check(held == "as ", "letter already there before Enter: no word taken from it", held);
        // Enter into another field of a form brings focus with it.
        app->type(ngosen::key::Return);
        app->focusNewFieldWith("a", 5);
        loop.pump(150);
        const std::string form = typeText("s ");
        check(form == "as ", "field reached by Enter holding one letter: no word taken from it", form);
        // A letter that shows up later than the first key after the move is not from the move.
        app->type(ngosen::key::Return);
        loop.pump(150);
        app->pageShowsCell("");
        loop.pump(150);
        typeText("x");
        app->pageShowsCell("a");
        loop.pump(150);
        const std::string late = typeText("s");
        check(late == "as", "letter appearing after a later key: no word taken from it", late);
    }

    void testPageClearedWithoutFocusChange() {
        for (bool blankLine : {false, true}) {
            realMode = ngosen::Mode::Sen;
            realtextLen.store(0);
            FakeResources           resources;
            FakeLoop                loop;
            ngosen::test::AppQuirks quirks;
            quirks.reportsNothingAfterDelete = true;
            auto                owned        = std::make_unique<ngosen::test::FakeApp>(loop, makeField("ibus", true, "google-chrome.desktop"), quirks);
            auto*               app          = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            const auto press = [&](uint32_t key) {
                app->type(key);
                loop.pump(150);
            };
            press('a');
            press('a');
            if (blankLine)
                app->freeze("\n", 0);
            app->type(ngosen::key::BackSpace);
            loop.pump(15);
            if (blankLine) {
                app->unfreeze();
                state.surroundingUpdated();
                app->setIgnoresSurroundingDel(true);
            }
            press('d');
            press('d');
            if (blankLine)
                check(app->text() == "đ", "cleared page: Backspace for the first edit without a focus change", app->text());
            else
                check(app->text() == "đ" && app->sent().surroundingDeletes == 1, "plain page: keep surrounding deletions after Backspace", app->text());
        }
    }

    // Lark Sheets in a browser keeps its own text and takes only key presses: a deletion through the
    // surrounding text changes the copy the browser reports but not what the user sees.
    void testPageKeepsOwnText() {
        const Field                 brave = makeField("ibus", true, "brave-browser.desktop");
        const std::string           typed = "tieengs vieetj ";
        const std::vector<uint32_t> keys(typed.begin(), typed.end());
        ngosen::test::AppQuirks     quirks;
        quirks.keepsOwnText = true;
        FakeResources resources;
        const auto    sheet = ngosen::test::typeInAppTraced(resources, brave, quirks, keys, std::vector<int>(keys.size(), 100));
        check(sheet.text == "tiếng việt ", "page with its own text: delete with backspaces", sheet.text);
        {
            // Its copy never shows the deletion, so waiting for the copy would only hold the word back.
            realMode = ngosen::Mode::Sen;
            realtextLen.store(0);
            FakeLoop            loop;
            auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, brave, quirks);
            auto*               app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            for (const char c : std::string("tieengs")) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(100);
            }
            loop.pump(50);
            check(app->text() == "tiếng", "page with its own text: no wait for its copy", app->text());
        }

        // A page that shows our backspaces in its report keeps the faster deletion through the text.
        const auto plain = ngosen::test::typeInAppTraced(resources, brave, ngosen::test::AppQuirks{}, keys, std::vector<int>(keys.size(), 100));
        check(plain.text == "tiếng việt " && plain.sent.surroundingDeletes > 0, "plain page: back to the surrounding text",
              plain.text + ", " + std::to_string(plain.sent.surroundingDeletes) + " surrounding deletions");

        // Lark Base shows our backspaces in its report, yet still takes no deletion through the text.
        ngosen::test::AppQuirks base = quirks;
        base.backspacesShowInReport  = true;
        base.textAfterCursor         = "\u200b";
        const auto baseCell          = ngosen::test::typeInAppTraced(resources, brave, base, keys, std::vector<int>(keys.size(), 100));
        check(baseCell.text == "tiếng việt ", "page with its own text that shows backspaces: keep backspaces", baseCell.text);
        // Such a page still reports its edits, so the backspaces wait for the last commit to land.
        ngosen::test::AppQuirks lagging;
        lagging.textAfterCursor              = "\u200b";
        lagging.lagMs                        = 30;
        lagging.reportDelayMs                = 8;
        lagging.backspacesSkipLag            = true;
        lagging.convertsDeleteOnReportedCopy = true;
        lagging.reportsTextAtChange          = true;
        const std::string           chu      = "chuwx ";
        const std::vector<uint32_t> chuKeys(chu.begin(), chu.end());
        const auto                  lagged = ngosen::test::typeInAppTraced(resources, makeField("ibus", true, "chromium"), lagging, chuKeys, std::vector<int>(chuKeys.size(), 60));
        check(lagged.text == "chữ \u200b", "page with U+200B that lags: wait for the commit before backspaces", lagged.text);

        // KDE relays Chromium through text-input, with the app name KWin gives fcitx5.
        const Field kdeChromium = makeField("wayland", true, "chromium");
        const auto  kdeSheet    = ngosen::test::typeInAppTraced(resources, kdeChromium, quirks, keys, std::vector<int>(keys.size(), 100));
        check(kdeSheet.text == "tiếng việt ", "page with its own text on KDE: delete with backspaces", kdeSheet.text);
        const auto kdePlain = ngosen::test::typeInAppTraced(resources, kdeChromium, ngosen::test::AppQuirks{}, keys, std::vector<int>(keys.size(), 100));
        check(kdePlain.text == "tiếng việt " && kdePlain.sent.surroundingDeletes > 0, "plain page on KDE: back to the surrounding text",
              kdePlain.text + ", " + std::to_string(kdePlain.sent.surroundingDeletes) + " surrounding deletions");

        {
            // The Enter was released while the replacement waited, so it goes out with no wait for a release.
            realMode = ngosen::Mode::Sen;
            realtextLen.store(0);
            ngosen::test::AppQuirks enterQuirks = quirks;
            enterQuirks.showsEnter              = true;
            FakeLoop            loop;
            auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, brave, enterQuirks);
            auto*               app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            for (const char c : std::string("laf")) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(c == 'f' ? 50 : 100);
            }
            app->type(ngosen::key::Return);
            loop.pump(120);
            check(app->text() == "là\n", "page with its own text: Enter released in the wait goes out", app->text());
        }

        // A click into the sheet from a plain field of the same page looks like a focus bounce, so what the
        // plain field showed must not carry over.
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop            loop;
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, brave, ngosen::test::AppQuirks{});
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        const auto typeText = [&] {
            for (const uint32_t key : keys) {
                app->type(key);
                loop.pump(100);
            }
        };
        typeText();
        loop.pump(1000);
        app->switchToOwnTextField(5);
        loop.pump(1000);
        typeText();
        loop.pump(500);
        check(app->text() == "tiếng việt ", "click from a plain field into the sheet: delete with backspaces", app->text());
    }

    // Lark Sheets bounces focus when an arrow key moves to the next cell. That is not a redraw, so commits
    // need not wait for one; it still sends deletions as backspaces, which the sheet needs over IBus.
    void testCellMovesNoRedrawWait() {
        Field chromiumX11            = makeField("dbus", false);
        chromiumX11.keyEventOrderFix = true;
        for (const Field& field : {chromiumX11, makeField("ibus", true)}) {
            realMode = ngosen::Mode::Sen;
            realtextLen.store(0);
            FakeLoop            loop;
            FakeResources       resources;
            auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, field, ngosen::test::AppQuirks{});
            auto*               app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            const auto typeWord = [&](const std::string& word) {
                for (const char c : word) {
                    app->type(static_cast<uint32_t>(c));
                    loop.pump(30);
                }
            };
            for (int cell = 0; cell < 3; ++cell) {
                typeWord("lam");
                app->type(ngosen::key::Down);
                loop.pump(5);
                app->leaveFocus(1);
                loop.pump(300);
            }
            typeWord("laf");
            loop.pump(300);
            const std::string label = "cell moves (" + field.frontend + "): ";
            check(app->slowestCommitMs() < 60, label + "no wait for a redraw", std::to_string(app->slowestCommitMs()) + " ms");
            check(app->sent().surroundingDeletes == 0, label + "deletes with backspaces", std::to_string(app->sent().surroundingDeletes) + " surrounding deletions");
        }
    }

    // Long after the letter, an empty field is a click into another one: the next d starts a new word.
    void testLateEmptyFieldStillClick() {
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<FakeHost>(loop, makeField("ibus", true, "google-chrome"));
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        host->setSurrounding("là", 2);
        state.surroundingUpdated();
        press(state, ngosen::key::Down);
        loop.pump(60);
        press(state, static_cast<uint32_t>('d'));
        host->setSurrounding("d", 1);
        state.surroundingUpdated();
        loop.pump(200);
        host->setSurrounding("", 0);
        state.surroundingUpdated();
        loop.pump(50);
        press(state, static_cast<uint32_t>('d'));
        loop.pump(200);
        check(host->commits().empty(), "empty field long after the first letter: still a click", join(host->commits()));
        // Clicks from one-letter cells to empty ones, again and again, are not a field emptying itself.
        for (int cell = 0; cell < 3; ++cell) {
            host->setSurrounding("d", 1);
            state.surroundingUpdated();
            loop.pump(200);
            host->setSurrounding("", 0);
            state.surroundingUpdated();
            loop.pump(50);
            press(state, static_cast<uint32_t>('d'));
            loop.pump(200);
        }
        check(host->commits().empty(), "repeated clicks from one-letter cells: still clicks", join(host->commits()));
    }

    // A quick switch, right after a first letter, to a field holding only a line break is still a click.
    void testQuickSwitchToBlankField() {
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<FakeHost>(loop, makeField("wayland", true, "brave-origin"));
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        host->setSurrounding("là ", 3);
        state.surroundingUpdated();
        loop.pump(300);
        press(state, static_cast<uint32_t>('d'));
        loop.pump(40);
        state.deactivate(true);
        loop.pump(3);
        state.activate(ngosen::Mode::Sen, true);
        host->setSurrounding("\n", 0);
        state.surroundingUpdated();
        loop.pump(50);
        press(state, static_cast<uint32_t>('d'));
        loop.pump(200);
        check(host->commits().empty(), "quick switch to a blank field after a first letter: still a click", join(host->commits()));
    }

    // A cell with text reported soon after the first letter, before that letter shows, is still a click.
    void testCellWithTextBeforeFirstLetterShows() {
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<FakeHost>(loop, makeField("ibus", true, "google-chrome"));
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        host->setSurrounding("là", 2);
        state.surroundingUpdated();
        press(state, ngosen::key::Down);
        loop.pump(60);
        press(state, static_cast<uint32_t>('d'));
        loop.pump(80);
        host->setSurrounding("other", 0);
        state.surroundingUpdated();
        loop.pump(50);
        press(state, static_cast<uint32_t>('d'));
        loop.pump(200);
        check(host->commits().empty(), "cell with text before the first letter shows: still a click", join(host->commits()));
    }

    // After a cell move a sheet can report the new cell empty only after the first letter typed there,
    // before that letter shows: not a click, the letter still starts the word.
    void testLateEmptyCellAfterFirstLetter() {
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<FakeHost>(loop, makeField("ibus", true, "google-chrome"));
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        host->setSurrounding("là", 2);
        state.surroundingUpdated();
        press(state, ngosen::key::Down);
        loop.pump(60);
        press(state, static_cast<uint32_t>('d'));
        loop.pump(40);
        host->setSurrounding("", 0);
        state.surroundingUpdated();
        loop.pump(20);
        host->setSurrounding("d", 1);
        state.surroundingUpdated();
        loop.pump(50);
        press(state, static_cast<uint32_t>('d'));
        loop.pump(200);
        check(join(host->commits()) == "['đ']", "late empty cell after its first letter: dd makes đ", join(host->commits()));
    }

    // Backspacing from after a word into it and typing on continues that word; kitty reports no
    // surrounding text, so the word comes from what we committed.
    void testBackspaceIntoLastWord(const std::string& frontend, bool surroundingText, ngosen::test::AppQuirks quirks = {}) {
        const Field                                                      field = makeField(frontend, surroundingText);
        const std::string                                                what  = "backspace into last word (" + frontend + (surroundingText ? ", surrounding): " : "): ");
        const uint32_t                                                   bs    = ngosen::key::BackSpace;
        const std::vector<std::pair<std::vector<uint32_t>, std::string>> cases{
            {{'d', 'u', 'y', 'e', 'e', 't', ' ', bs, bs, bs, bs, bs, 'y', 'e', 'e', 'j', 't', ' '}, "duyệt "},
            {{'t', 'o', 'a', 'n', ' ', bs, bs, 'n', 'f', ' '}, "toàn "},
            {{'b', 'a', 'n', ' ', bs, 'f', ' '}, "bàn "},
        };
        for (const auto& [keys, want] : cases) {
            const std::string text = ngosen::test::typeInApp(field, quirks, keys, std::vector<int>(keys.size(), 100));
            check(text == want, what + want, text);
        }
    }

    // What we committed may differ from what the engine can take back: a macro's text ending in a
    // symbol, or a word in a legacy charset.
    void testBackspaceIntoCommittedText() {
        const Field    field = makeField("wayland", true);
        const uint32_t bs    = ngosen::key::BackSpace;
        const auto     type  = [&](FakeResources& resources, const std::string& keys) {
            std::vector<uint32_t> syms;
            for (const char c : keys)
                syms.push_back(c == '<' ? bs : static_cast<uint32_t>(c));
            return ngosen::test::typeInApp(resources, field, {}, syms, std::vector<int>(syms.size(), 100));
        };
        FakeResources macros;
        macros.setMacros({{"q", "“quá”"}, {"vv", "vân vân…"}});
        const std::string quote = type(macros, "q <s ");
        check(quote == "“quá”s ", "backspace into a macro ending in a quote", quote);
        const std::string ellipsis = type(macros, "vv <s ");
        check(ellipsis == "vân vân…s ", "backspace into a macro ending in an ellipsis", ellipsis);

        // VNI Windows writes "đươ" as "ñöô"; the word is not reopened, so j starts a new one.
        FakeResources vni;
        vni.mutableOptions().outputCharset = "VNI Windows";
        const std::string legacy           = type(vni, "dduowc <<j ");
        check(legacy == "ñöôj ", "backspace into a VNI Windows word", legacy);
        // A word of plain letters is the same in any charset, so it is still reopened.
        const std::string plain = type(vni, "ban <f ");
        check(plain == "baøn ", "backspace into a plain word in VNI Windows", plain);

        // VIQR writes tone marks as ASCII symbols, so "ba`n" is not reopened either.
        FakeResources viqr;
        viqr.mutableOptions().outputCharset = "VIQR";
        const std::string marked            = type(viqr, "banf <s ");
        check(marked == "ba`ns ", "backspace into a VIQR word", marked);
    }

    // Firefox contenteditable keeps a trailing space as U+00A0 in the text it reports.
    void testBackspaceIntoWordBeforeNbsp() {
        realMode = ngosen::Mode::Sen;
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<FakeHost>(loop, makeField("dbus", true));
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));

        for (const char c : std::string("ban"))
            press(state, static_cast<uint32_t>(c));
        press(state, static_cast<uint32_t>(' '));
        host->setSurrounding("ban\u00a0", 4);
        state.surroundingUpdated();
        press(state, ngosen::key::BackSpace);
        host->setSurrounding("ban", 3);
        state.surroundingUpdated();
        check(press(state, static_cast<uint32_t>('f')), "backspace into word before nbsp: f marks the word", "f went to the app");
    }

    // Chrome on GNOME bounces focus when a rich text editor swaps the space for U+00A0.
    // The reset that comes with focus out may run before or after deactivate().
    void testBackspaceIntoWordAfterFocusBounce() {
        for (const bool resetFirst : {true, false}) {
            for (const bool bounce : {true, false}) {
                realMode = ngosen::Mode::Sen;
                FakeLoop            loop;
                FakeResources       resources;
                auto                owned = std::make_unique<FakeHost>(loop, makeField("ibus", true));
                FakeHost*           host  = owned.get();
                ngosen::TypingState state(&resources, std::move(owned));

                for (const char c : std::string("ban "))
                    press(state, static_cast<uint32_t>(c));
                host->setSurrounding("ban ", 4);
                state.surroundingUpdated();
                if (resetFirst)
                    state.reset(true);
                state.deactivate(true);
                if (!resetFirst)
                    state.resetAfterAppCommit(true);
                if (!bounce)
                    loop.pump(150);
                state.activate(ngosen::Mode::Sen, true);
                press(state, ngosen::key::BackSpace);
                host->setSurrounding("ban", 3);
                state.surroundingUpdated();
                const std::string what = std::string("backspace into word after focus ") + (bounce ? "bounce" : "move") + (resetFirst ? ", reset first" : ", reset last");
                check(press(state, static_cast<uint32_t>('f')) == bounce, what, bounce ? "f went to the app" : "f marked an old word");
            }
        }
    }

    // xterm.js keeps only the last key typed in its hidden textarea, so the field never shows the word.
    void testBackspaceIntoWordFieldDropped() {
        realMode = ngosen::Mode::Sen;
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<FakeHost>(loop, makeField("dbus", true));
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));

        for (const char c : std::string("ban ")) {
            press(state, static_cast<uint32_t>(c));
            host->setSurrounding(std::string(1, c), 1);
            state.surroundingUpdated();
        }
        press(state, ngosen::key::BackSpace);
        host->setSurrounding("", 0);
        state.surroundingUpdated();
        check(press(state, static_cast<uint32_t>('f')), "backspace into word the field dropped: f marks the word", "f went to the app");
    }

    // After a click elsewhere the text before the cursor is not our word, so it is not reopened.
    void testBackspaceAfterMovingAway() {
        realMode = ngosen::Mode::Sen;
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<FakeHost>(loop, makeField("wayland", true));
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));

        const std::string   typed = "ban ";
        for (size_t i = 0; i < typed.size(); ++i) {
            press(state, static_cast<uint32_t>(typed[i]));
            host->setSurrounding(typed.substr(0, i + 1), static_cast<unsigned int>(i + 1));
            state.surroundingUpdated();
        }
        host->setSurrounding("xyz", 3);
        state.surroundingUpdated();
        press(state, ngosen::key::BackSpace);
        host->setSurrounding("xy", 2);
        state.surroundingUpdated();
        check(!press(state, static_cast<uint32_t>('f')), "backspace after moving away: f goes to the app as a key", "f was taken");
    }

    // gnome-text-editor sends a key that types no text back once more, marked as repeated; counting the
    // backspace twice left the word one letter short of the app's text.
    void testResentBackspace() {
        ngosen::test::AppQuirks quirks;
        quirks.resendsKeysWithoutText                                       = true;
        const uint32_t                                                   bs = ngosen::key::BackSpace;
        const std::vector<std::pair<std::vector<uint32_t>, std::string>> cases{
            {{'t', 'o', 'a', 'n', bs, 'n', 'f', ' '}, "toàn "},
            {{'b', 'a', 'n', ' ', bs, 'f', ' '}, "bàn "},
        };
        for (const auto& [keys, want] : cases) {
            const std::string text = ngosen::test::typeInApp(makeField("dbus", true, "gnome-text-editor"), quirks, keys, std::vector<int>(keys.size(), 100));
            check(text == want, "resent backspace: " + want, text);
        }
    }

    // Ctrl+Backspace deletes text we cannot follow without surrounding text.
    void testBackspaceAfterCtrlBackspace() {
        realMode = ngosen::Mode::Sen;
        FakeLoop            loop;
        FakeResources       resources;
        ngosen::TypingState state(&resources, std::make_unique<FakeHost>(loop, makeField("wayland", false)));

        for (const char c : std::string("ban "))
            press(state, static_cast<uint32_t>(c));
        FakeKey wordDelete(ngosen::key::BackSpace, false, ngosen::modifier::Ctrl);
        state.keyEvent(wordDelete);
        press(state, ngosen::key::BackSpace);
        check(!press(state, static_cast<uint32_t>('f')), "backspace after ctrl+backspace: f goes to the app as a key", "f was taken");
    }

    // A key typed while the app has not yet applied the backspaces waits and goes out with the
    // replacement in one commit.
    void testKeyDuringReplacement() {
        realMode = ngosen::Mode::Sen;
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<FakeHost>(loop, makeField("wayland", true));
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));

        typeTie(state, *host, loop, false);
        press(state, static_cast<uint32_t>('e'));
        check(press(state, static_cast<uint32_t>('n')), "key during replacement: n is held back", "not accepted");
        host->setSurrounding("ti", 2);
        state.surroundingUpdated();
        loop.pump(150);
        check(join(host->commits()) == "['ên']", "key during replacement: one commit with the held key", join(host->commits()));
    }

    // GTK4 drops forwarded keys, so the deletion goes through the surrounding text.
    void testGtk4DeletesSurrounding() {
        realMode = ngosen::Mode::Sen;
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<FakeHost>(loop, makeField("dbus", true));
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));

        typeTie(state, *host, loop, true);
        press(state, static_cast<uint32_t>('e'));
        loop.pump(150);
        check(host->forwarded().empty(), "gtk4: no forwarded keys", std::to_string(host->forwarded().size()));
        check(host->deletes().size() == 1 && host->deletes()[0] == std::pair<int, unsigned int>(-1, 1), "gtk4: deletes one character before the cursor",
              std::to_string(host->deletes().size()) + " deletions");
        check(join(host->commits()) == "['ê']", "gtk4: commits ê", join(host->commits()));
    }

    // WPS over D-Bus sets the same flags as GTK4 but never reports its text, and ignores deletions through it.
    void testSilentFieldGetsBackspaces() {
        ngosen::test::AppQuirks quirks;
        quirks.reports               = false;
        quirks.ignoresSurroundingDel = true;
        const std::vector<std::pair<std::string, std::string>> cases{{"thucws ", "thức "}, {"cos thuwcs ", "có thức "}};
        for (const auto& [typed, want] : cases) {
            const std::vector<uint32_t> keys(typed.begin(), typed.end());
            const std::string           text = ngosen::test::typeInApp(makeField("dbus", true, "wps"), quirks, keys, std::vector<int>(keys.size(), 60));
            check(text == want, "silent field gets backspaces: " + want, text);
        }
    }

    // A GTK4 field that comes back with its text unchanged does not report it again; a field that
    // comes back with no text known is silent again.
    void testRefocusKeepsReport(bool textKept) {
        realMode = ngosen::Mode::Sen;
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<FakeHost>(loop, makeField("dbus", true));
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));

        host->setSurrounding("", 0);
        state.surroundingUpdated();
        state.deactivate(true);
        loop.pump(200);
        if (!textKept)
            host->forgetSurrounding();
        state.activate(ngosen::Mode::Sen, true);
        typeTie(state, *host, loop, false);
        press(state, static_cast<uint32_t>('e'));
        loop.pump(150);
        const std::string label = textKept ? "refocus with text kept: deletes through surrounding" : "refocus with no text: forwards backspaces";
        check(textKept == !host->deletes().empty() && textKept == host->forwarded().empty(), label,
              std::to_string(host->deletes().size()) + " deletions, " + std::to_string(host->forwarded().size()) + " forwarded");
    }

    // SDL takes only commits and preedit; forwarded backspaces never reach it.
    void testSdlGetsNoForwardedBackspace() {
        realMode = ngosen::Mode::Sen;
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<FakeHost>(loop, makeField("ibus", false, "SDL_App"));
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));

        for (char c : std::string("tiee"))
            press(state, static_cast<uint32_t>(c));
        loop.pump(100);
        check(host->forwarded().empty(), "sdl: no forwarded keys", std::to_string(host->forwarded().size()));
        check(host->deletes().empty(), "sdl: no surrounding text deletion", std::to_string(host->deletes().size()));
    }

    bool has(const std::string& text, const std::string& part) {
        return text.find(part) != std::string::npos;
    }

    // GNOME Shell drops keys an IBus engine sends, so Sen deletes through the surrounding text, with a DEL in a
    // terminal, or types the word in the preedit where neither works.
    void testSenWithoutSentKeys() {
        const auto typed = [](bool surroundingText, bool terminal, ngosen::test::AppQuirks quirks, const std::string& text) {
            Field field               = makeField("ibus", surroundingText);
            field.terminal            = terminal;
            field.sendsNoKeys         = true;
            quirks.dropsForwardedKeys = true;
            const std::vector<uint32_t> keys(text.begin(), text.end());
            return ngosen::test::typeInApp(field, quirks, keys, std::vector<int>(keys.size(), 100));
        };
        std::string text = typed(true, false, {}, "vieetj nam ");
        check(text == "việt nam ", "ibus sen: deletes through the surrounding text", text);
        text = typed(false, true, {.erasesOnDel = true}, "vieetj nam");
        check(text == "việt nam", "ibus sen: a terminal erases with DEL", text);
        text = typed(false, false, {}, "vieetj nam ");
        check(text == "việt nam ", "ibus sen: falls back to the preedit where nothing deletes", text);
        text = typed(false, false, {}, "vieetj nam");
        check(text == "việt ", "ibus sen: the fallback word stays in the preedit until it ends", text);
        // Qt reports no surrounding text while the field is empty.
        text = typed(true, false, {.reportsTextOnceFilled = true}, "vieetj nams");
        check(text == "việt nám", "ibus sen: types in the field once it reports text", text);
        FakeResources spaces;
        spaces.mutableOptions().doubleSpaceToPeriod = true;
        Field bare                                  = makeField("ibus", false);
        bare.sendsNoKeys                            = true;
        const std::vector<uint32_t> keys{'n', 'a', 'm', ' ', ' ', 'a', 'b', ' '};
        text = ngosen::test::typeInApp(spaces, bare, {.dropsForwardedKeys = true}, keys, std::vector<int>(keys.size(), 100));
        check(text == "nam  ab ", "ibus sen: two spaces stay where nothing deletes", text);

        // A Facebook composer reports only its trailing newlines; it takes no selection keys here.
        Field field       = makeField("ibus", true);
        field.sendsNoKeys = true;
        {
            FakeLoop            loop;
            FakeResources       resources;
            auto                owned = std::make_unique<FakeHost>(loop, field);
            FakeHost*           host  = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            host->setSurrounding("\n\n", 2);
            for (char c : std::string("tiee"))
                press(state, static_cast<uint32_t>(c));
            loop.pump(300);
            check(host->deletes().size() == 1 && host->systemKeys().empty(), "ibus sen: a Facebook composer deletes through the surrounding text",
                  std::to_string(host->deletes().size()) + " " + std::to_string(host->systemKeys().size()));
        }
        {
            // A click ends the word, so the next one is typed the way the field now allows.
            FakeLoop            loop;
            FakeResources       resources;
            auto                owned = std::make_unique<FakeHost>(loop, field);
            FakeHost*           host  = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            host->setSurrounding("", 0);
            press(state, static_cast<uint32_t>('v'));
            press(state, static_cast<uint32_t>('i'));
            Field cleared           = field;
            cleared.surroundingText = false;
            host->setField(cleared);
            g_mouse_clicked.store(true);
            press(state, static_cast<uint32_t>('e'));
            press(state, static_cast<uint32_t>('e'));
            check(host->preedit() == "ê", "ibus sen: after a click the next word picks its mode again", host->preedit());
            g_mouse_clicked.store(false);
        }
    }

    // Types "tiee" in Sen mode and returns what was committed, with DEL shown as <DEL>.
    std::string commitsForTiee(const std::string& program, bool& eTaken, const std::string& frontend = "dbus", bool surroundingText = false, bool terminal = false) {
        realMode = ngosen::Mode::Sen;
        FakeLoop      loop;
        FakeResources resources;
        Field         field       = makeField(frontend, surroundingText, program);
        field.terminal            = terminal;
        auto                owned = std::make_unique<FakeHost>(loop, field);
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));

        for (char c : std::string("tie"))
            press(state, static_cast<uint32_t>(c));
        eTaken = press(state, static_cast<uint32_t>('e'));
        loop.pump(100);
        std::string out = join(host->commits());
        for (size_t at = out.find('\x7f'); at != std::string::npos; at = out.find('\x7f', at))
            out.replace(at, 1, "<DEL>");
        return out;
    }

    void testTerminalErasesWithCommittedDel() {
        bool              taken = false;
        const std::string vte   = commitsForTiee("ptyxis", taken);
        check(taken, "ptyxis: e -> ê takes the key", "not accepted");
        check(vte == "['<DEL>ê']", "ptyxis: one commit erases e and types ê", vte);

        const std::string console = commitsForTiee("kgx", taken);
        check(console == "['<DEL>ê']", "kgx: one commit erases e and types ê", console);

        const std::string ghostty = commitsForTiee("com.mitchellh.ghostty", taken);
        check(ghostty == "['<DEL>ê']", "ghostty: one commit erases e and types ê", ghostty);

        const std::string viaIbus = commitsForTiee("gtk4-im:ptyxis", taken, "ibus");
        check(viaIbus == "['<DEL>ê']", "ibus ptyxis: one commit erases e and types ê", viaIbus);

        for (const char* app : {"org.gnome.Ptyxis.desktop", "org.gnome.Console.desktop", "org.gnome.Terminal.desktop", "org.kde.konsole.desktop", "kitty.desktop"}) {
            const std::string relayed = commitsForTiee(app, taken, "ibus");
            check(relayed == "['<DEL>ê']", std::string("terminal relayed by GNOME Shell, ") + app + ": one commit erases e and types ê", relayed);
        }
        check(!ngosen::erasesWithCommittedDel(makeField("ibus", true, "org.kde.konsole.desktop")), "Konsole's Find box never gets DEL", "true");
        for (const char* app : {"org.kde.konsole.desktop", "kitty.desktop"})
            check(!ngosen::takesDoubleHyphenLiterally(makeField("ibus", false, app)), std::string(app) + " relayed by GNOME Shell still takes symbols and LaTeX", "false");
        const std::string relayedAlacritty = commitsForTiee("Alacritty.desktop", taken, "ibus");
        check(!has(relayedAlacritty, "<DEL>"), "Alacritty relayed by GNOME Shell pastes commits: never gets DEL", relayedAlacritty);
        const std::string relayedEditor = commitsForTiee("org.gnome.TextEditor.desktop", taken, "ibus");
        check(!has(relayedEditor, "<DEL>"), "app relayed by GNOME Shell that is not a terminal: never gets DEL", relayedEditor);

        const std::string sdl = commitsForTiee("Medieval2", taken);
        check(!has(sdl, "<DEL>"), "dbus sdl: never gets DEL", sdl);

        // kitty over Wayland claims surrounding text it never sends.
        const std::string kitty = commitsForTiee("kitty", taken, "wayland_v2", true, true);
        check(kitty == "['<DEL>ê']", "wayland_v2 terminal claiming surrounding text: one commit erases e and types ê", kitty);
        const std::string konsole = commitsForTiee("org.kde.konsole", taken, "wayland_v2", true, false);
        check(!has(konsole, "<DEL>"), "wayland_v2 field not marked as a terminal: never gets DEL", konsole);
        const std::string alacritty = commitsForTiee("Alacritty", taken, "wayland_v2", true, true);
        check(!has(alacritty, "<DEL>"), "alacritty pastes commits: never gets DEL", alacritty);
    }

    // Firefox can report the text from before an edit with the cursor already moved by the commit.
    void testCursorAheadOfTextIsNotADroppedDeletion() {
        realMode              = ngosen::Mode::Sen;
        Field field           = makeField("ibus", true, "firefox_firefox.desktop");
        field.reportedProgram = "gnome-shell";
        field.relayedByShell  = true;
        field.appNameCurrent  = true;

        struct Case {
            std::string  name, after, typed;
            char         mark;
            std::string  reported;
            unsigned int cursor;
            bool         untrusted, correct;
        };
        const std::vector<Case> cases{
            {"the cursor ahead of unchanged text is no dropped deletion", "á chào", "a", 's', "aá chào", 2, false, false},
            {"the commit after a letter that stayed is a dropped deletion", "á chào", "a", 's', "aáá chào", 2, true, false},
            {"the cursor past a commit before the same letter leaves the edit right", "ư chào", "ngu", 'w', "ngưư chào", 4, false, true},
        };
        for (const auto& c : cases) {
            ngosen::test::captureLog(true);
            FakeLoop            loop;
            FakeResources       resources;
            auto                owned = std::make_unique<FakeHost>(loop, field);
            FakeHost*           host  = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            host->setSurrounding(c.after, 0);
            state.surroundingUpdated();
            for (size_t i = 0; i < c.typed.size(); ++i) {
                press(state, static_cast<uint32_t>(c.typed[i]));
                host->setSurrounding(c.typed.substr(0, i + 1) + c.after, static_cast<unsigned int>(i + 1));
                state.surroundingUpdated();
            }
            press(state, static_cast<uint32_t>(c.mark));
            host->setSurrounding(c.reported, c.cursor);
            state.surroundingUpdated();
            const bool untrusted = has(resources.recorder().dump(), "\tuntrusted\t");
            check(untrusted == c.untrusted, c.name, untrusted ? "untrusted" : "trusted");
            const std::string lines = join(ngosen::test::capturedLog());
            ngosen::test::captureLog(false);
            check(has(lines, "Surrounding check: correct") == c.correct, c.name + ": the verdict", lines);
        }
    }

    // Firefox can show the deletion, then the commit with the cursor still before it, then the cursor after it.
    void testCursorFollowingTheCommitKeepsTheWord() {
        realMode              = ngosen::Mode::Sen;
        Field field           = makeField("ibus", true, "firefox_firefox.desktop");
        field.reportedProgram = "gnome-shell";
        field.relayedByShell  = true;
        field.appNameCurrent  = true;
        // Where a click then puts the cursor; none at 0.
        for (const auto& [click, reportMs] : std::vector<std::pair<unsigned int, int>>{{0, 40}, {1, 40}, {5, 40}, {0, 25}, {1, 25}, {5, 25}}) {
            FakeLoop            loop;
            FakeResources       resources;
            auto                owned = std::make_unique<FakeHost>(loop, field);
            FakeHost*           host  = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            const auto          report = [&](const std::string& text, unsigned int cursor) {
                host->setSurrounding(text, cursor);
                state.surroundingUpdated();
            };
            report("xin ", 4);
            press(state, static_cast<uint32_t>('d'));
            report("xin d", 5);
            press(state, static_cast<uint32_t>('a'));
            report("xin da", 6);
            press(state, static_cast<uint32_t>('a'));
            loop.pump(reportMs);
            report("xin d", 5);
            report("xin dâ", 5);
            report("xin dâ", 6);
            loop.pump(100);
            if (click != 0) {
                report("xin dâ", click);
            } else {
                press(state, static_cast<uint32_t>('u'));
                report("xin dâu", 7);
            }
            press(state, static_cast<uint32_t>('s'));
            loop.pump(700);
            const std::string log     = resources.recorder().dump();
            const bool        retoned = has(log, "\tcommit\t\"ấ");
            check(retoned == (click == 0),
                  click == 0 ? "the cursor following the commit is no click" : "a click to " + std::to_string(click) + " right after an edit leaves the word", log);
        }
    }

    // Only Firefox keeps its cursor past an edit; elsewhere a report like that means the user moved it.
    void testCursorPastOnlyErasesInFirefox() {
        realMode = ngosen::Mode::Sen;
        for (const bool firefox : {true, false}) {
            Field field           = makeField("ibus", true, firefox ? "firefox_firefox.desktop" : "code.desktop");
            field.reportedProgram = "gnome-shell";
            field.relayedByShell  = true;
            field.appNameCurrent  = true;
            FakeLoop            loop;
            FakeResources       resources;
            auto                owned = std::make_unique<FakeHost>(loop, field);
            FakeHost*           host  = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            host->setSurrounding(" x", 0);
            state.surroundingUpdated();
            press(state, static_cast<uint32_t>('a'));
            host->setSurrounding("a x", 1);
            state.surroundingUpdated();
            press(state, static_cast<uint32_t>('s'));
            host->setSurrounding("á x", 2);
            state.surroundingUpdated();
            press(state, static_cast<uint32_t>('f'));
            const bool raw = has(resources.recorder().dump(), "\traw\t");
            check(raw != firefox, firefox ? "Firefox's cursor past an edit: the next one erases with backspaces" : "a cursor moved in another app: the word stays as typed",
                  resources.recorder().dump());
        }
    }

    // The log a user saves after a wrong word must show the keys, what was sent and what the app said.
    void testRecorderKeepsTheReplacement() {
        realMode = ngosen::Mode::Sen;
        // Flatpak Firefox: the log shows the app ID it reported too.
        Field firefox            = makeField("fcitx4", true, "firefox");
        firefox.reportedProgram  = "org.mozilla.firefox";
        firefox.keyEventOrderFix = true;

        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<FakeHost>(loop, firefox);
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));

        typeTie(state, *host, loop, true);
        press(state, static_cast<uint32_t>('e'));
        host->setSurrounding("ti", 2);
        state.surroundingUpdated();
        loop.pump(150);

        const std::string log = resources.recorder().dump();
        check(has(log, "\tfield\tfrontend=fcitx4 program=firefox (org.mozilla.firefox) surrounding=1 preedit=1 mode=Sen\n"), "recorder: notes the field and mode", log);
        check(has(log, "\tkey\tdown 0x0065 e\n"), "recorder: notes the key", log);
        check(has(log, "\tdelete\toffset=-1 size=1\n"), "recorder: notes the deletion", log);
        check(has(log, "\tapp\t\"ti|\" cursor=2 anchor=2 length=2\n"), "recorder: notes the app's report", log);
        check(has(log, "\tcommit\t\"ê\"\n"), "recorder: notes the commit", log);
    }

    // Every field shares one recorder, so coming back to a field must note it again.
    void testRecorderNotesFieldSwitch() {
        realMode = ngosen::Mode::Sen;
        FakeLoop            loop;
        FakeResources       resources;
        ngosen::TypingState terminal(&resources, std::make_unique<FakeHost>(loop, makeField("wayland", false, "kitty")));
        ngosen::TypingState chat(&resources, std::make_unique<FakeHost>(loop, makeField("ibus", false, "zalo")));

        press(terminal, static_cast<uint32_t>('a'));
        press(chat, static_cast<uint32_t>('b'));
        press(terminal, static_cast<uint32_t>('c'));
        const std::string log  = resources.recorder().dump();
        const auto        last = log.rfind("\tfield\t");
        check(last != std::string::npos && has(log.substr(last), "program=kitty") && has(log.substr(last), "0x0063 c"), "recorder: notes the field again on coming back", log);
    }

    // Enter's key text and multi-line app reports would otherwise split one event over several lines.
    void testRecorderKeepsOneEventPerLine() {
        ngosen::Recorder recorder;
        recorder.add("key", "down 0xff0d \r");
        recorder.add("app", "\"a\nb\tc\\|\" cursor=6");
        const std::string log = recorder.dump();
        check(std::count(log.begin(), log.end(), '\n') == 2, "recorder: one line per event", log);
        check(has(log, "\tkey\tdown 0xff0d \\r\n") && has(log, "\tapp\t\"a\\nb\\tc\\\\|\" cursor=6\n"), "recorder: escapes control characters", log);
    }

    void testRecorderHidesPasswords() {
        for (const bool sensitive : {false, true}) {
            realMode = ngosen::Mode::Sen;
            FakeLoop      loop;
            FakeResources resources;
            Field         field       = makeField("wayland", true, "firefox");
            field.password            = !sensitive;
            field.sensitive           = sensitive;
            auto                owned = std::make_unique<FakeHost>(loop, field);
            FakeHost*           host  = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));

            typeTie(state, *host, loop, true);
            press(state, static_cast<uint32_t>('e'));
            host->setSurrounding("ti", 2);
            state.surroundingUpdated();
            loop.pump(150);

            const std::string log  = resources.recorder().dump();
            const std::string kind = sensitive ? "private" : "password";
            check(has(log, sensitive ? " sensitive=1 " : " password=1 ") && has(log, "\tkey\thidden\n"), "recorder: marks the " + kind + " field", log);
            check(!has(log, "0x0065") && !has(log, "\"ti") && !has(log, "\"ê\"") && !has(log, " e\n"), "recorder: keeps no " + kind + " text", log);
        }
    }

    void testRecorderMarksTerminal() {
        realMode = ngosen::Mode::Sen;
        FakeLoop      loop;
        FakeResources resources;
        Field         field       = makeField("wayland_v2", true, "kitty");
        field.terminal            = true;
        auto                owned = std::make_unique<FakeHost>(loop, field);
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));

        typeTie(state, *host, loop, true);
        const std::string log = resources.recorder().dump();
        check(has(log, " terminal=1 "), "recorder: marks a terminal field", log);
    }

    // An address bar deletes with BackSpace, so a log without the flag cannot tell why.
    void testRecorderMarksAddressBar() {
        realMode = ngosen::Mode::Sen;
        FakeLoop      loop;
        FakeResources resources;
        Field         field       = makeField("wayland_v2", true, "firefox");
        field.url                 = true;
        auto                owned = std::make_unique<FakeHost>(loop, field);
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));

        typeTie(state, *host, loop, true);
        press(state, static_cast<uint32_t>('e'));
        loop.pump(300);
        const std::string log = resources.recorder().dump();
        check(has(log, " url=1 "), "recorder: marks an address bar", log);
        check(has(log, "\tpath\tbackspaces: ") && has(log, "\twait\t"), "recorder: notes the wait after the backspaces", log);
    }

    // Types `keys`, a word and a macro, keeping every log line; returns them.
    std::string logWhileTyping(ngosen::Mode mode, bool password, const std::string& keys) {
        realMode = mode;
        FakeLoop      loop;
        FakeResources resources;
        resources.setMacros({{"ko", "không"}});
        Field field               = makeField("wayland", true, "firefox");
        field.password            = password;
        auto                owned = std::make_unique<FakeHost>(loop, field);
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        host->setSurrounding("", 0);
        ngosen::test::captureLog(true);
        for (char c : keys) {
            press(state, static_cast<uint32_t>(c));
            loop.pump(20);
        }
        state.reset(true);
        loop.pump(150);
        std::string log;
        for (const auto& line : ngosen::test::capturedLog())
            log += line + "\n";
        ngosen::test::captureLog(false);
        return log;
    }

    void testLogHidesPasswords() {
        for (const auto mode : {ngosen::Mode::Preedit, ngosen::Mode::Sen}) {
            const std::string name  = mode == ngosen::Mode::Sen ? "Sen" : "Preedit";
            const std::string plain = logWhileTyping(mode, false, "vieetj ko ");
            // The fake field reports no text, so only Preedit gets as far as the macro.
            check(has(plain, "ệ") && (mode == ngosen::Mode::Sen || has(plain, "không")), "log: " + name + " shows typed text outside a password field", plain);
            const std::string hidden = logWhileTyping(mode, true, "vieetj ko ");
            check(!has(hidden, "ê") && !has(hidden, "ệ") && !has(hidden, "vi") && !has(hidden, "không"), "log: " + name + " keeps no password text", hidden);
        }
    }

    // Focus that leaves a field and comes straight back keeps the word; a real switch starts a new
    // one. Chromium on Wayland reports the text while it leaves, as it does when a page redraws its
    // editor after every key (TikTok comments, #175).
    // The new field repeats its empty text before showing its first letter.
    void testFirstWordAfterTab() {
        realMode = ngosen::Mode::Sen;
        FakeLoop                loop;
        FakeResources           resources;
        ngosen::test::AppQuirks quirks;
        quirks.reportDelayMs       = 50;
        quirks.reportsTextAtChange = true;
        auto                owned  = std::make_unique<ngosen::test::FakeApp>(loop, makeField("ibus", true), quirks);
        auto*               app    = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        state.surroundingUpdated();
        state.deactivate(true);
        loop.pump(3);
        state.activate(ngosen::Mode::Sen, true);
        loop.pump(150);
        app->type('a');
        loop.pump(35);
        state.surroundingUpdated();
        loop.pump(90);
        app->type('w');
        loop.pump(400);
        check(app->text() == "ă", "an empty report after Tab keeps the new field's first letter", app->text());
    }

    void testLateBackspaceAfterTab() {
        enum class Next {
            None,
            Letter,
            Report,
            Erase
        };
        for (const auto next : {Next::None, Next::Letter, Next::Report, Next::Erase}) {
            for (const bool missing : {false, true}) {
                realMode = ngosen::Mode::Sen;
                FakeLoop                loop;
                FakeResources           resources;
                ngosen::test::AppQuirks quirks;
                quirks.reportsTextAtChange = true;
                quirks.backspaceLagMs      = 80;
                auto                owned  = std::make_unique<ngosen::test::FakeApp>(loop, makeField("ibus", true), quirks);
                auto*               app    = owned.get();
                ngosen::TypingState state(&resources, std::move(owned));
                app->attach(&state);
                app->type('x');
                loop.pump(100);
                app->type(ngosen::key::BackSpace);
                loop.pump(90);
                app->type(ngosen::key::Tab);
                state.deactivate(true);
                loop.pump(3);
                state.activate(ngosen::Mode::Sen, true);
                loop.pump(160);
                if (missing)
                    app->reportNoText(true);
                else
                    app->setReportDelay(180);
                app->type('a');
                loop.pump(60);
                app->type('a');
                if (next == Next::Erase) {
                    loop.pump(20);
                    app->type(ngosen::key::BackSpace);
                    loop.pump(80);
                    app->type('a');
                } else if (next == Next::Letter || next == Next::Report) {
                    if (next == Next::Report) {
                        loop.pump(10);
                        state.surroundingUpdated();
                    }
                    loop.pump(next == Next::Report ? 30 : 40);
                    app->type('m');
                }
                loop.pump(400);
                const char* expected = next == Next::Erase ? "a" : (next == Next::None ? "â" : "âm");
                check(app->text() == expected, missing ? "late backspace with no copy after Tab" : "late backspace with an empty copy after Tab", app->text());
            }
        }
    }

    void testTabLeavesRedrawingField() {
        realMode = ngosen::Mode::Sen;
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("ibus", true), ngosen::test::AppQuirks{});
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        for (char c : std::string("go")) {
            app->type(c);
            loop.pump(20);
            app->leaveFocus(3);
            loop.pump(140);
        }
        app->type(ngosen::key::Tab);
        app->focusNewFieldWith("", 3);
        loop.pump(160);
        app->type('a');
        loop.pump(90);
        app->type('a');
        loop.pump(65);
        check(app->text() == "â", "the next field does not wait for the previous editor to redraw", app->text());
        app->focusNewFieldWith("a", 3);
        loop.pump(150);
        check(app->text() == "a", "the replacement lands before the next field opens", app->text());
    }

    void testLaterWordInSilentField() {
        for (int lag : {0, 80}) {
            realMode = ngosen::Mode::Sen;
            FakeLoop                loop;
            FakeResources           resources;
            ngosen::test::AppQuirks quirks;
            quirks.backspaceLagMs     = lag;
            auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("ibus", true), quirks);
            auto*               app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            app->type('x');
            loop.pump(100);
            app->type(ngosen::key::Tab);
            app->focusNewFieldWith("", 3);
            loop.pump(160);
            app->reportNoText(true);
            for (char c : std::string("oo d")) {
                app->type(c);
                loop.pump(150);
            }
            app->type('d');
            loop.pump(lag ? 150 : 65);
            check(app->text() == "ô đ", "a later word follows its own Backspace even without a copy", app->text());
            app->focusNewFieldWith("other", 3);
            loop.pump(25);
            app->type(ngosen::key::BackSpace);
            loop.pump(300);
            check(app->text() == "othe", "a new field takes its own Backspace without the previous commit", app->text());
        }
    }

    void testEmptyFieldReplacedDuringCommit() {
        for (bool change : {false, true}) {
            realMode = ngosen::Mode::Sen;
            FakeLoop            loop;
            FakeResources       resources;
            auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("ibus", true, "google-chrome.desktop"), ngosen::test::AppQuirks{});
            auto*               app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            app->type('a');
            loop.pump(100);
            app->type('a');
            loop.pump(12);
            if (change)
                app->focusNewFieldWith("other", 3);
            else
                app->leaveFocus(3);
            loop.pump(200);
            check(app->text() == (change ? "other" : "â"), "a commit for an emptied input stays with that input", app->text());
        }
    }

    void testFocusBounce() {
        for (const bool reports : {false, true}) {
            for (const bool bounce : {true, false}) {
                realMode = ngosen::Mode::Sen;
                FakeLoop            loop;
                FakeResources       resources;
                auto                owned = std::make_unique<FakeHost>(loop, makeField(reports ? "wayland" : "xim", reports));
                FakeHost*           host  = owned.get();
                ngosen::TypingState state(&resources, std::move(owned));

                const std::string   typed = "tie";
                for (size_t i = 0; i < typed.size(); ++i) {
                    press(state, static_cast<uint32_t>(typed[i]));
                    if (reports)
                        host->setSurrounding(typed.substr(0, i + 1), static_cast<unsigned int>(i + 1));
                }
                state.deactivate(true);
                if (!bounce)
                    loop.pump(150);
                state.activate(ngosen::Mode::Sen, true);
                const std::string field = reports ? " (field reports its text)" : "";
                const bool        taken = press(state, static_cast<uint32_t>('e'));
                if (bounce)
                    check(taken, "focus bounce: keeps the word" + field, "e went to the app as a plain key");
                else
                    check(!taken, "focus switch: starts a new word" + field, "e was taken to change the old word");
            }
        }

        // A quick switch to another field on the same context looks like a bounce until that field
        // reports text without the word before the cursor.
        for (const bool otherField : {true, false}) {
            realMode = ngosen::Mode::Sen;
            FakeLoop            loop;
            FakeResources       resources;
            auto                owned = std::make_unique<FakeHost>(loop, makeField("wayland", true));
            FakeHost*           host  = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            typeTie(state, *host, loop, true);
            loop.pump(40);
            state.deactivate(true);
            loop.pump(3);
            state.activate(ngosen::Mode::Sen, true);
            host->setSurrounding(otherField ? "xin chao" : "tie", otherField ? 8 : 3);
            state.surroundingUpdated();
            const bool taken = press(state, static_cast<uint32_t>('e'));
            if (otherField)
                check(!taken, "quick switch to another field: starts a new word", "e was taken to change the old word");
            else
                check(taken, "focus bounce with the word still there: keeps it", "e went to the app as a plain key");
        }

        // Firefox bounces focus while a page loads and its reports trail the keys, so the first word can
        // look lost when it is only not reported yet.
        struct BounceReports {
            const char*              label;
            const char*              program;
            std::string              reportedBefore;
            std::vector<std::string> reports;
            bool                     keepsWord;
        };
        const std::vector<BounceReports> cases = {
            {"firefox, report one letter short", "firefox", "", {"ti"}, true},
            {"firefox, report still empty", "firefox", "", {""}, true},
            {"firefox, report catching up", "firefox", "t", {"ti"}, true},
            {"firefox, empty report then another field's text", "firefox", "", {"", "xin chao"}, false},
            {"firefox, another field's text", "firefox", "", {"xin chao"}, false},
            {"firefox, whole word reported, then an empty field", "firefox", "tie", {""}, false},
            {"other app, report still empty", "gedit", "", {""}, false},
            // A Draft.js box that redraws after each key repeats its last report before the next letter shows.
            {"chrome, last report repeated", "google-chrome", "ti", {"ti"}, true},
            {"chrome, last report repeated twice", "google-chrome", "ti", {"ti", "ti"}, true},
            {"chrome, last report repeated, then another field's text", "google-chrome", "ti", {"ti", "xin chao"}, false},
            {"chrome, another field one letter short", "google-chrome", "ti", {"xin ti"}, false},
            {"chrome, word reported, then an empty field", "google-chrome", "ti", {""}, false},
        };
        for (const auto& c : cases) {
            realMode = ngosen::Mode::Sen;
            FakeLoop            loop;
            FakeResources       resources;
            auto                owned = std::make_unique<FakeHost>(loop, makeField("wayland_v2", true, c.program));
            FakeHost*           host  = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            host->setSurrounding("", 0);
            state.surroundingUpdated();
            press(state, static_cast<uint32_t>('t'));
            press(state, static_cast<uint32_t>('i'));
            press(state, static_cast<uint32_t>('e'));
            loop.pump(40);
            if (!c.reportedBefore.empty()) {
                host->setSurrounding(c.reportedBefore, static_cast<unsigned int>(c.reportedBefore.size()));
                state.surroundingUpdated();
                loop.pump(40);
            }
            state.deactivate(true);
            loop.pump(3);
            state.activate(ngosen::Mode::Sen, true);
            for (const auto& report : c.reports) {
                host->setSurrounding(report, static_cast<unsigned int>(report.size()));
                state.surroundingUpdated();
            }
            const bool taken = press(state, static_cast<uint32_t>('e'));
            check(taken == c.keepsWord, std::string("focus bounce, ") + c.label + (c.keepsWord ? ": keeps the word" : ": starts a new word"),
                  taken ? "e changed the old word" : "e went to the app as a plain key");
        }
    }

    // Reports that come in turn after a bounce, each before the key next to it, when the word is "tie".
    void testDoubtfulWordSettles() {
        struct Step {
            const char* report;
            int         afterKeyMs; // from the key before
            const char* keys;
        };
        struct Case {
            const char*       name;
            std::vector<Step> steps;
            bool              keepsWord;
        };
        const std::vector<Case> cases{
            {"short, then the whole word right after a key", {{"ti", 40, "n"}, {"tien", 5, ""}}, true},
            {"short, short again right after a key, then the whole word", {{"ti", 40, "n"}, {"ti", 5, ""}, {"tien", 60, ""}}, true},
        };
        for (const auto& c : cases) {
            realMode = ngosen::Mode::Sen;
            FakeLoop            loop;
            FakeResources       resources;
            auto                owned = std::make_unique<FakeHost>(loop, makeField("ibus", true, "google-chrome"));
            FakeHost*           host  = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            host->setSurrounding("", 0);
            for (const char* shown : {"t", "ti"}) {
                press(state, static_cast<uint32_t>(shown[std::string(shown).size() - 1]));
                host->setSurrounding(shown, static_cast<unsigned int>(std::string(shown).size()));
                state.surroundingUpdated();
                loop.pump(40);
            }
            press(state, static_cast<uint32_t>('e'));
            state.deactivate(true);
            loop.pump(3);
            state.activate(ngosen::Mode::Sen, true);
            for (const auto& step : c.steps) {
                loop.pump(step.afterKeyMs);
                host->setSurrounding(step.report, static_cast<unsigned int>(std::string(step.report).size()));
                state.surroundingUpdated();
                for (const char* k = step.keys; *k != 0; ++k)
                    press(state, static_cast<uint32_t>(*k));
            }
            check(press(state, static_cast<uint32_t>('s')) == c.keepsWord, std::string("doubtful word: ") + c.name, c.keepsWord ? "s went to the app" : "s changed the old word");
        }
        // The page shows a letter it took, then takes it back.
        FakeResources resources;
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop            loop;
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("ibus", true, "google-chrome"), ngosen::test::AppQuirks{});
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        for (const char c : std::string("tiee")) {
            app->type(static_cast<uint32_t>(c));
            loop.pump(150);
        }
        app->leaveFocus(3);
        app->freeze("tiên", 4);
        loop.pump(40);
        app->unfreeze();
        state.surroundingUpdated();
        loop.pump(40);
        for (const char c : std::string("ngs ")) {
            app->type(static_cast<uint32_t>(c));
            loop.pump(150);
        }
        check(app->text() == "tiếng ", "doubtful word: a letter shown once and gone", app->text());
    }

    // Focus moves to another field during an edit that a Backspace waits behind; the Backspace does not end the word.
    void testDoubtOutlastsQueuedBackspace() {
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        g_mouse_clicked.store(false);
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<FakeHost>(loop, makeField("ibus", true, "google-chrome"));
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        const auto          report = [&](const std::string& text) {
            host->setSurrounding(text, static_cast<unsigned int>(text.size()));
            state.surroundingUpdated();
        };
        report("");
        std::string typed;
        for (const char c : std::string("tieng")) {
            press(state, static_cast<uint32_t>(c));
            report(typed += c);
            loop.pump(120);
        }
        press(state, static_cast<uint32_t>('s'));
        loop.pump(5);
        state.deactivate(true);
        loop.pump(3);
        state.activate(ngosen::Mode::Sen, true);
        press(state, ngosen::key::BackSpace);
        loop.pump(300);
        report("tie");
        loop.pump(40);
        report("aaa");
        check(!press(state, static_cast<uint32_t>('f')), "another field after a queued Backspace: starts a new word", "f changed the old word");
    }

    struct ShortReport {
        std::string before;             // typed first
        std::string shown;              // what the page reports after the last of those letters and a bounce
        int         reportMs  = 45;     // from that letter to that report
        bool        catchesUp = false;  // the page then reports all of it
        int         pauseMs   = 165;    // before the next key
        std::string after;              // typed then
        int         gapMs      = 150;   // before the last of those keys
        int         quickMs    = 50;    // before the others
        bool        staysShort = false; // the page reports nothing newer until all is typed
        int         delayMs    = 0;     // how late the reports of the keys after that come
        std::string head;               // stands in the field from the start
    };

    std::string typeOverShortReport(const ShortReport& in) {
        FakeResources resources;
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop            loop;
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("ibus", true, "google-chrome"), ngosen::test::AppQuirks{});
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        if (!in.head.empty()) {
            app->focusNewFieldWith(in.head, 5);
            loop.pump(200);
        }
        for (size_t i = 0; i < in.before.size(); ++i) {
            const bool last = i + 1 == in.before.size();
            if (last)
                app->freeze(in.shown, static_cast<unsigned>(ngosen::utf8::length(in.shown)));
            app->type(static_cast<uint32_t>(in.before[i]));
            loop.pump(last ? in.reportMs - 5 : 50);
        }
        app->leaveFocus(3);
        loop.pump(5);
        state.surroundingUpdated();
        if (in.catchesUp) {
            app->unfreeze();
            state.surroundingUpdated();
        }
        if (in.delayMs > 0) {
            app->unfreeze();
            app->setReportDelay(in.delayMs);
        }
        loop.pump(in.pauseMs);
        for (size_t i = 0; i < in.after.size(); ++i) {
            app->type(static_cast<uint32_t>(in.after[i]));
            if (!in.staysShort)
                app->unfreeze();
            loop.pump(i + 2 < in.after.size() ? in.quickMs : in.gapMs);
        }
        loop.pump(400);
        return app->text();
    }

    void testShortReportAfterBounce() {
        const auto expect = [](const std::string& name, const ShortReport& in, const std::string& want) {
            const std::string got = typeOverShortReport(in);
            check(got == want, "short report after a bounce: " + name, got);
        };
        expect("right after the key, which tells nothing, then a pause", {.before = "tie", .shown = "ti", .reportMs = 15, .after = "e"}, "tiê");
        expect("well after the key, then a pause", {.before = "tie", .shown = "ti", .after = "e"}, "tiê");
        expect("caught up with a word that ends as it starts", {.before = "ngang", .shown = "ngan", .catchesUp = true, .after = "a"}, "ngâng");
        expect("a word after a curly quote", {.before = "tie", .shown = "“ti", .after = "e", .head = "“"}, "“tiê");
        expect("then a Space and another word queued behind an edit", {.before = "tie", .shown = "ti", .pauseMs = 0, .after = "e aa", .gapMs = 200, .quickMs = 5, .delayMs = 300},
               "tiee â");
        expect("then a Space and another word", {.before = "tien", .shown = "tie", .pauseMs = 0, .after = " aa", .gapMs = 200, .delayMs = 300}, "tien â");
        for (const int gapMs : {151, 155, 165})
            expect("a replacement still waiting (" + std::to_string(gapMs) + " ms)",
                   {.before = "nguong", .shown = "nguo", .pauseMs = 20, .after = "wf", .gapMs = gapMs, .staysShort = true}, "ngường");
    }

    // A page that redraws after each key can report each letter only after the next one is typed.
    void testReportsBehindAfterBounce() {
        struct Step {
            char        key; // typed before the report, 0 for none
            const char* report;
        };
        const std::vector<std::pair<std::string, std::vector<Step>>> cases{
            {"whole word repeated, next letter late", {{0, "tie"}, {'n', nullptr}, {'g', "tien"}, {0, "tieng"}}},
            {"each letter one key late", {{'n', "tie"}, {'g', "tien"}, {0, "tieng"}}},
            {"each letter one key late, never caught up", {{'n', "tie"}, {'g', "tien"}}},
        };
        for (const auto& [name, steps] : cases) {
            realMode = ngosen::Mode::Sen;
            FakeLoop            loop;
            FakeResources       resources;
            auto                owned = std::make_unique<FakeHost>(loop, makeField("ibus", true, "google-chrome"));
            FakeHost*           host  = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            typeTie(state, *host, loop, true);
            loop.pump(40);
            state.deactivate(true);
            loop.pump(3);
            state.activate(ngosen::Mode::Sen, true);
            for (const auto& step : steps) {
                if (step.key != 0)
                    press(state, static_cast<uint32_t>(step.key));
                loop.pump(40);
                if (step.report != nullptr) {
                    host->setSurrounding(step.report, static_cast<unsigned int>(std::string(step.report).size()));
                    state.surroundingUpdated();
                }
            }
            check(press(state, static_cast<uint32_t>('s')), "focus bounce, " + name + ": keeps the word", "s went to the app as a plain key");
        }
    }

    // Luckysheet keeps one editor for every cell: a click on another cell bounces focus and the editor
    // still shows the last cell until the next key replaces it.
    void testClickCellOpenedByKey() {
        const auto clickAndType = [](int reportDelayMs, int gapMs) {
            realMode = ngosen::Mode::Sen;
            realtextLen.store(0);
            FakeResources resources;
            FakeLoop      loop;
            auto  owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("ibus", true, "google-chrome.desktop"), ngosen::test::AppQuirks{.reportDelayMs = reportDelayMs});
            auto* app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            const auto typeText = [&](const std::string& typed) {
                for (const char c : typed) {
                    app->type(static_cast<uint32_t>(c));
                    loop.pump(gapMs);
                }
                loop.pump(500);
            };
            typeText("tieengs");
            loop.pump(500);
            app->clickCellOpenedByKey(50);
            loop.pump(400);
            typeText("vieetj");
            return app->text();
        };
        const std::string cell = clickAndType(0, 120);
        check(cell == "việt", "click on another cell: the word starts in the new cell", cell);
        // The second key can come before the report of the first.
        const std::string fast = clickAndType(80, 50);
        check(fast == "việt", "click on another cell, typing fast: the word starts in the new cell", fast);

        // Univer's input box empties itself after each key, so a bounce there leaves it holding one letter.
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeResources       resources;
        FakeLoop            loop;
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("ibus", true, "google-chrome.desktop"),
                                                                            ngosen::test::AppQuirks{.keepsOwnText = true, .emptiesAfterEditMs = 40});
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        app->type('t');
        loop.pump(150);
        app->type('i');
        loop.pump(20);
        app->leaveFocus(5);
        loop.pump(130);
        for (const char c : std::string("eengs")) {
            app->type(static_cast<uint32_t>(c));
            loop.pump(150);
        }
        check(app->text() == "tiếng", "focus bounce in a box that empties itself: the word goes on", app->text());
    }

    void testHomeDictionaryPath() {
        check(isInHomeDirectory("/home/an/.local/share/fcitx5/ngosen/vietnamese.cm.dict"), "dictionary path: the custom one is skipped when it is off",
              "a dictionary under /home was not recognised");
        check(!isInHomeDirectory("/usr/share/fcitx5/ngosen/vietnamese.cm.dict"), "dictionary path: the built-in one is kept", "the built-in dictionary was taken for a custom one");
    }

    void testWithoutToneMark() {
        check(withoutToneMark("tiếng") == "tiêng", "tone mark: tiếng loses only the sắc", withoutToneMark("tiếng"));
        check(withoutToneMark("Đường") == "Đương", "tone mark: Đường keeps đ and the horns", withoutToneMark("Đường"));
        check(withoutToneMark("VIỆT") == "VIÊT", "tone mark: upper case", withoutToneMark("VIỆT"));
        check(withoutToneMark("chào") == "chao", "tone mark: huyền", withoutToneMark("chào"));
        check(withoutToneMark("ăn") == "ăn", "tone mark: a word without one is unchanged", withoutToneMark("ăn"));
        // Every row keeps its base when the tone is taken off, so a table rewrite cannot drift.
        const char* rows[] = {
            "aáàảãạ", "ăắằẳẵặ", "âấầẩẫậ", "eéèẻẽẹ", "êếềểễệ", "iíìỉĩị", "oóòỏõọ", "ôốồổỗộ", "ơớờởỡợ", "uúùủũụ", "ưứừửữự", "yýỳỷỹỵ",
            "AÁÀẢÃẠ", "ĂẮẰẲẴẶ", "ÂẤẦẨẪẬ", "EÉÈẺẼẸ", "ÊẾỀỂỄỆ", "IÍÌỈĨỊ", "OÓÒỎÕỌ", "ÔỐỒỔỖỘ", "ƠỚỜỞỠỢ", "UÚÙỦŨỤ", "ƯỨỪỬỮỰ", "YÝỲỶỸỴ",
        };
        for (const char* row : rows) {
            const std::string_view view      = row;
            const size_t           baseBytes = ngosen::utf8::charBytes(view);
            const std::string      base(view.substr(0, baseBytes));
            for (size_t i = baseBytes; i < view.size();) {
                const size_t      bytes = ngosen::utf8::charBytes(view.substr(i));
                const std::string toned(view.substr(i, bytes));
                check(withoutToneMark(toned) == base, "tone mark: table row keeps its base", withoutToneMark(toned));
                i += bytes;
            }
        }
        check(withoutToneMark("tiếng Việt 123!") == "tiêng Viêt 123!", "tone mark: mixed sentence", withoutToneMark("tiếng Việt 123!"));
    }

    // Backspace with BackspaceRemovesTone takes the mark off the word being typed (#34).
    void testBackspaceRemovesTone(bool enabled) {
        realMode = ngosen::Mode::Sen;
        FakeLoop      loop;
        FakeResources resources;
        resources.mutableOptions().backspaceRemovesTone = enabled;
        // GTK4 deletes through the surrounding text, so each step lands at once.
        auto                owned = std::make_unique<FakeHost>(loop, makeField("dbus", true));
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));

        host->setSurrounding("", 0);
        state.surroundingUpdated();
        const std::string shown[] = {"a", "â", "ấ"};
        for (int i = 0; i < 3; ++i) {
            press(state, static_cast<uint32_t>("aas"[i]));
            loop.pump(150);
            host->setSurrounding(shown[i], 1);
            state.surroundingUpdated();
            loop.pump(50);
        }

        const std::string what  = enabled ? "backspace removes tone: " : "backspace removes tone off: ";
        const bool        taken = press(state, ngosen::key::BackSpace);
        loop.pump(150);
        if (enabled) {
            check(taken, what + "backspace on ấ is taken", "went to the app");
            check(!host->commits().empty() && host->commits().back() == "â", what + "leaves â", join(host->commits()));
            host->setSurrounding("â", 1);
            state.surroundingUpdated();
            loop.pump(50);
            check(!press(state, ngosen::key::BackSpace), what + "backspace on â deletes as usual", "was taken");
        } else {
            check(!taken, what + "backspace goes to the app", "was taken");
        }
    }

    void testPreeditBackspaceRemovesTone() {
        realMode = ngosen::Mode::Preedit;
        FakeLoop      loop;
        FakeResources resources;
        resources.mutableOptions().backspaceRemovesTone = true;
        auto                owned                       = std::make_unique<FakeHost>(loop, makeField("wayland", true));
        FakeHost*           host                        = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));

        for (char c : std::string("vieetj"))
            press(state, static_cast<uint32_t>(c));
        press(state, ngosen::key::BackSpace);
        check(host->preedit() == "viêt", "preedit: backspace on việt shows viêt", host->preedit());
        press(state, static_cast<uint32_t>('s'));
        check(host->preedit() == "viết", "preedit: a new tone mark goes on the rebuilt word", host->preedit());
    }

    struct PreeditReopen {
        bool                                      bsAccepted = false;
        std::vector<std::pair<int, unsigned int>> deletes;
        std::string                               preedit;
    };

    // Types `keys` in Preedit, sets the text the app then reports and presses Backspace once.
    PreeditReopen backspaceAfterPreeditCommit(ngosen::TypingState& state, FakeHost& host, const std::string& keys, const std::string& reported, unsigned int anchor = ~0U) {
        for (const char c : keys) {
            if (c == '^') {
                FakeKey down('a', false, ngosen::modifier::Ctrl);
                state.keyEvent(down);
                FakeKey up('a', true, ngosen::modifier::Ctrl);
                state.keyEvent(up);
                continue;
            }
            press(state, c == '\n' ? ngosen::key::Return : static_cast<uint32_t>(c));
        }
        const auto cursor = static_cast<unsigned int>(ngosen::utf8::length(reported));
        host.setSurrounding(reported, cursor, anchor == ~0U ? cursor : anchor);
        state.surroundingUpdated();
        PreeditReopen r;
        r.bsAccepted = press(state, ngosen::key::BackSpace);
        r.deletes    = host.deletes();
        r.preedit    = host.preedit();
        return r;
    }

    void testPreeditBackspaceReopensWord() {
        realMode = ngosen::Mode::Preedit;
        {
            FakeLoop            loop;
            FakeResources       resources;
            auto                owned = std::make_unique<FakeHost>(loop, makeField("wayland", true));
            FakeHost*           host  = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            const PreeditReopen r = backspaceAfterPreeditCommit(state, *host, "vieetj ", "việt ");
            check(r.bsAccepted && r.deletes.size() == 1 && r.deletes[0] == std::make_pair(-5, 5U), "preedit reopen: backspace takes the word and the space back from the app",
                  std::to_string(r.deletes.size()));
            check(r.preedit == "việt", "preedit reopen: the word shows as preedit again", r.preedit);
            press(state, static_cast<uint32_t>('s'));
            check(host->preedit() == "viết", "preedit reopen: s puts a new tone on the word", host->preedit());
            press(state, ngosen::key::space);
            check(join(host->commits()) == "['việt ']['viết ']", "preedit reopen: space commits the fixed word", join(host->commits()));
        }
        {
            FakeLoop            loop;
            FakeResources       resources;
            auto                owned = std::make_unique<FakeHost>(loop, makeField("wayland", true));
            FakeHost*           host  = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            const PreeditReopen r = backspaceAfterPreeditCommit(state, *host, "tooi2 ", "tôi2 ");
            check(r.preedit == "tôi2", "preedit reopen: a word ending in a digit shows again", r.preedit);
            press(state, ngosen::key::BackSpace);
            check(host->preedit() == "tôi", "preedit reopen: deleting the digit keeps the marks", host->preedit());
        }
        {
            // Held Backspace: the reopened word is deleted letter by letter, then the app deletes on its own.
            FakeLoop            loop;
            FakeResources       resources;
            auto                owned = std::make_unique<FakeHost>(loop, makeField("wayland", true));
            FakeHost*           host  = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            backspaceAfterPreeditCommit(state, *host, "ban ", "ban ");
            for (int i = 0; i < 3; ++i)
                press(state, ngosen::key::BackSpace);
            check(host->preedit().empty(), "preedit reopen: held backspace empties the preedit", host->preedit());
            check(!press(state, ngosen::key::BackSpace), "preedit reopen: the next backspace goes on to the app", "taken");
            check(host->deletes().size() == 1 && join(host->commits()) == "['ban ']", "preedit reopen: held backspace deletes the word once",
                  std::to_string(host->deletes().size()) + " " + join(host->commits()));
        }
        {
            // GNOME's IBus relays surrounding text late, but a reset on every click forgets the word.
            FakeLoop            loop;
            FakeResources       resources;
            auto                owned = std::make_unique<FakeHost>(loop, makeField("ibus", true));
            FakeHost*           host  = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            const PreeditReopen r = backspaceAfterPreeditCommit(state, *host, "vieetj ", "việt ");
            check(r.bsAccepted && r.preedit == "việt", "preedit reopen: the IBus frontend too", r.preedit);
        }
        for (const bool stale : {true, false}) {
            // Some fields report the text as it was before a commit, and nothing newer until the next key.
            FakeLoop            loop;
            FakeResources       resources;
            auto                owned = std::make_unique<FakeHost>(loop, makeField("ibus", true));
            FakeHost*           host  = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            for (const char c : std::string("xin "))
                press(state, static_cast<uint32_t>(c));
            host->setSurrounding("xin ", 4, 4);
            state.surroundingUpdated();
            for (const char c : std::string("ban "))
                press(state, static_cast<uint32_t>(c));
            if (!stale) {
                // A report that changed since the commit and lacks the word means the cursor moved.
                host->setSurrounding("xin x", 5, 5);
                state.surroundingUpdated();
            }
            const bool taken = press(state, ngosen::key::BackSpace);
            if (stale)
                check(taken && host->deletes().size() == 1 && host->deletes()[0] == std::make_pair(-4, 4U) && host->preedit() == "ban",
                      "preedit reopen: a report still from before the commit", host->preedit() + " " + std::to_string(host->deletes().size()));
            else
                check(!taken && host->deletes().empty() && host->preedit().empty(), "preedit reopen: not after a newer report without the word", host->preedit());
        }
        for (const std::string before : {"", "go "}) {
            // LibreOffice reports the preedit as text, then nothing after the commit, so GNOME Shell would
            // apply the deletion to a copy without the space.
            FakeLoop            loop;
            FakeResources       resources;
            auto                owned = std::make_unique<FakeHost>(loop, makeField("ibus", true));
            FakeHost*           host  = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            for (const char c : before)
                press(state, static_cast<uint32_t>(c));
            press(state, 'g');
            press(state, 'o');
            const std::string shown = before + "go";
            host->setSurrounding(shown, static_cast<unsigned int>(shown.size()), static_cast<unsigned int>(shown.size()));
            state.surroundingUpdated();
            press(state, ' ');
            const bool taken = press(state, ngosen::key::BackSpace);
            check(!taken && host->deletes().empty() && host->preedit().empty(), "preedit reopen: not on a stale report that holds the preedit, after \"" + before + "\"",
                  host->preedit() + " " + std::to_string(host->deletes().size()));
        }
        struct StaleCase {
            std::string keys;
            std::string shown;
            std::string word;
        };
        for (const auto& c : {StaleCase{"go", "go", "go"}, StaleCase{"xin go", "xin go", "go"}, StaleCase{"xin dduowngf", "xin đường", "đường"}}) {
            // LibreOffice leaves the space out of its text, so the key takes the space and only then the word goes back.
            FakeLoop            loop;
            FakeResources       resources;
            auto                owned = std::make_unique<FakeHost>(loop, makeField("ibus", true, "gnome-shell"));
            FakeHost*           host  = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            for (const char k : c.keys)
                press(state, static_cast<uint32_t>(k));
            const auto chars = static_cast<unsigned int>(ngosen::utf8::length(c.shown));
            host->setSurrounding(c.shown, chars, chars);
            state.surroundingUpdated();
            press(state, ' ');
            const bool taken  = press(state, ngosen::key::BackSpace);
            const int  length = static_cast<int>(ngosen::utf8::length(c.word));
            loop.pump(60);
            check(!taken && host->deletes().size() == 1 && host->deletes()[0] == std::make_pair(-length, static_cast<unsigned int>(length)) && host->preedit() == c.word,
                  "preedit reopen: through GNOME Shell on a copy that holds the preedit \"" + c.shown + "\"", host->preedit());
        }
        {
            // A silent field whose text before the word ends like the word never showed the preedit.
            FakeLoop            loop;
            FakeResources       resources;
            auto                owned = std::make_unique<FakeHost>(loop, makeField("ibus", true, "gnome-shell"));
            FakeHost*           host  = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            host->setSurrounding("ha", 2, 2);
            state.surroundingUpdated();
            for (const char k : std::string("ha "))
                press(state, static_cast<uint32_t>(k));
            const bool taken = press(state, ngosen::key::BackSpace);
            check(!taken && host->deletes().empty(), "preedit reopen: not on a silent copy that only ends like the word", host->preedit());
        }
        struct ShellCase {
            std::string reported;
            std::string keys;
            bool        reopens;
        };
        for (const auto& c : {ShellCase{"xin ", "ban ", true}, ShellCase{"a ", "go ", false}, ShellCase{"abcd xin ", "chaof ", false}, ShellCase{"go xin\u00a0", "chao ", true},
                              ShellCase{"go\u00a0", "go ", true}}) {
            // GNOME Shell converts the deletion to bytes on the copy it was last sent.
            FakeLoop            loop;
            FakeResources       resources;
            auto                owned = std::make_unique<FakeHost>(loop, makeField("ibus", true, "gnome-shell"));
            FakeHost*           host  = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            const auto          chars = static_cast<unsigned int>(ngosen::utf8::length(c.reported));
            host->setSurrounding(c.reported, chars, chars);
            state.surroundingUpdated();
            for (const char k : c.keys)
                press(state, static_cast<uint32_t>(k));
            const bool taken = press(state, ngosen::key::BackSpace);
            check(taken == c.reopens && host->deletes().size() == (c.reopens ? 1U : 0U),
                  "preedit reopen: through GNOME Shell on a report of \"" + c.reported + "\" after \"" + c.keys + "\"", host->preedit());
        }
        for (const bool reportsFirst : {false, true}) {
            // Firefox stays silent after a commit until asked, so the copy would predate the word at Backspace.
            FakeLoop            loop;
            FakeResources       resources;
            auto                owned = std::make_unique<FakeHost>(loop, makeField("ibus", true, "gnome-shell"));
            FakeHost*           host  = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            host->setSurrounding("a ", 2, 2);
            state.surroundingUpdated();
            for (const char k : std::string("go "))
                press(state, static_cast<uint32_t>(k));
            if (reportsFirst) {
                host->setSurrounding("a go ", 5, 5);
                state.surroundingUpdated();
            }
            loop.pump(100);
            const bool asked = join(host->commits()) == "['go ']['']";
            check(asked != reportsFirst, std::string("preedit reopen: asks for a report after the word ") + (reportsFirst ? "only while the field is silent" : "it may reopen"),
                  join(host->commits()));
            host->setSurrounding("a go ", 5, 5);
            state.surroundingUpdated();
            const bool taken = press(state, ngosen::key::BackSpace);
            check(taken && host->preedit() == "go", "preedit reopen: Backspace reopens the word once the field reported it", host->preedit());
        }
        {
            // A word begun before the request would lose its preedit to the empty commit.
            FakeLoop            loop;
            FakeResources       resources;
            auto                owned = std::make_unique<FakeHost>(loop, makeField("ibus", true, "gnome-shell"));
            FakeHost*           host  = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            host->setSurrounding("a ", 2, 2);
            state.surroundingUpdated();
            for (const char k : std::string("go x"))
                press(state, static_cast<uint32_t>(k));
            loop.pump(100);
            check(join(host->commits()) == "['go ']", "preedit reopen: no report asked once the next word started", join(host->commits()));
        }
        {
            // Without a report to delete on, no word reopens, so asking would only send the app noise.
            FakeLoop            loop;
            FakeResources       resources;
            auto                owned = std::make_unique<FakeHost>(loop, makeField("ibus", false, "gnome-shell"));
            FakeHost*           host  = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            for (const char k : std::string("go "))
                press(state, static_cast<uint32_t>(k));
            loop.pump(100);
            check(join(host->commits()) == "['go ']", "preedit reopen: no report asked of a field that reports no text", join(host->commits()));
        }
        const auto notReopened = [](const Field& field, const std::string& keys, const std::string& reported, const std::string& what, const std::string& charset,
                                    unsigned int anchor = ~0U) {
            FakeLoop      loop;
            FakeResources resources;
            if (!charset.empty())
                resources.mutableOptions().outputCharset = charset;
            auto                owned = std::make_unique<FakeHost>(loop, field);
            FakeHost*           host  = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            const PreeditReopen r = backspaceAfterPreeditCommit(state, *host, keys, reported, anchor);
            check(!r.bsAccepted && r.deletes.empty() && r.preedit.empty(), "preedit reopen: " + what, r.preedit);
        };
        notReopened(makeField("wayland", true), "ban ", "xyz", "not after a click elsewhere", {});
        notReopened(makeField("wayland", false), "ban ", "", "not where the app reports no text", {});
        notReopened(makeField("wayland", true), "dduowc ", "ñöôc ", "not for a word in a legacy charset", "VNI Windows");
        notReopened(makeField("wayland", true), "tieen\n", "tiên", "not after Enter", {});
        // Ctrl+A commits the word and selects all; Backspace must delete the selection.
        notReopened(makeField("wayland", true), "vieetj^", "việt", "not after Ctrl+A commits the word", {});
        notReopened(makeField("wayland", true), "ban ", "ban ", "not over a selection", {}, 0);
    }

    // An address bar fills in a suggestion after the cursor. Typing its next letter leaves the text
    // as it was and moves the cursor one step, which is not a click. Edge reports the suggestion
    // selected; Firefox reports no selection.
    void testTypingIntoSuggestion() {
        for (const bool selected : {true, false}) {
            realMode = ngosen::Mode::Sen;
            FakeLoop      loop;
            FakeResources resources;
            // Chromium flags its address bar as a URL field; Firefox does not.
            Field field               = makeField("wayland", true, selected ? "microsoft-edge" : "firefox");
            field.url                 = selected;
            auto                owned = std::make_unique<FakeHost>(loop, field);
            FakeHost*           host  = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));

            const std::string   suggestion = "ngosen.github.io";
            const std::string   what       = selected ? "selected suggestion: " : "unselected suggestion: ";
            host->setSurrounding("", 0);
            state.surroundingUpdated();
            for (unsigned int typed = 1; typed <= 3; ++typed) {
                press(state, static_cast<uint32_t>(suggestion[typed - 1]));
                // Later than the caret settling time, as both browsers report it.
                loop.pump(45);
                host->setSurrounding(suggestion, typed, selected ? static_cast<unsigned int>(suggestion.size()) : typed);
                state.surroundingUpdated();
            }
            check(press(state, static_cast<uint32_t>('s')), what + "s is taken as a tone key", "s went to the app as a plain key");
            loop.pump(200);
            const std::string last = host->commits().empty() ? std::string() : host->commits().back();
            check(last == "ó", what + "ngo then s makes ngó", last);
        }
    }

    // Without a selection, a click one letter to the right looks like a step into a suggestion,
    // except that it comes long after the key.
    void testClickAfterTypingIsNotSuggestion() {
        realMode = ngosen::Mode::Sen;
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<FakeHost>(loop, makeField("wayland", true, "firefox"));
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));

        host->setSurrounding("on", 0);
        state.surroundingUpdated();
        press(state, static_cast<uint32_t>('c'));
        loop.pump(45);
        host->setSurrounding("con", 1);
        state.surroundingUpdated();
        press(state, static_cast<uint32_t>('o'));
        loop.pump(45);
        host->setSurrounding("coon", 2);
        state.surroundingUpdated();
        loop.pump(300);
        host->setSurrounding("coon", 3);
        state.surroundingUpdated();
        check(!press(state, static_cast<uint32_t>('s')), "click one letter on: s starts a new word", "s was taken as a tone key for co");
    }

    // Browsers repeat the same report several times per key; repeats would push the keys out of the log.
    void testRecorderSkipsRepeatedReports() {
        realMode = ngosen::Mode::Sen;
        FakeLoop      loop;
        FakeResources resources;
        // An address bar keeps the backspace path, whose wait acts on the repeats.
        Field addressBar          = makeField("wayland", true, "firefox");
        addressBar.url            = true;
        auto                owned = std::make_unique<FakeHost>(loop, addressBar);
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));

        typeTie(state, *host, loop, true);
        state.surroundingUpdated();
        state.surroundingUpdated();
        const auto count = [&](const std::string& s) {
            const std::string log = resources.recorder().dump();
            size_t            n   = 0;
            for (size_t at = log.find(s); at != std::string::npos; at = log.find(s, at + 1))
                ++n;
            return n;
        };
        const std::string tie = "\tapp\t\"tie|\" cursor=3 anchor=3 length=3\n";
        check(count(tie) == 1, "recorder: drops a report that repeats the one just before", resources.recorder().dump());

        const size_t before = count(tie);
        press(state, static_cast<uint32_t>('e'));
        state.surroundingUpdated();
        state.surroundingUpdated();
        check(count(tie) == before + 2, "recorder: keeps a repeat that a wait acts on", resources.recorder().dump());
        host->setSurrounding("ti", 2);
        state.surroundingUpdated();
        loop.pump(150);
    }

    void testRecorderLimits() {
        ngosen::Recorder recorder(3);
        for (int i = 0; i < 5; ++i)
            recorder.add("key", std::to_string(i));
        const std::string log = recorder.dump();
        check(!has(log, "\t1\n") && has(log, "\t2\n") && has(log, "\t4\n"), "recorder: keeps only the last events", log);

        ngosen::Recorder fields(3);
        fields.add("field", "frontend=xim");
        for (int i = 0; i < 5; ++i)
            fields.add("key", std::to_string(i));
        const std::string kept = fields.dump();
        check(has(kept, "\tfield\tfrontend=xim\n") && has(kept, "\t4\n"), "recorder: keeps the field of the kept keys", kept);

        const std::string text = std::string(100, 'a') + "ê" + std::string(30, 'b');
        const std::string seen = ngosen::describeSurrounding(ngosen::Surrounding(text, 101, 101));
        const std::string want = "\"…" + std::string(39, 'a') + "ê|" + std::string(10, 'b') + "…\" cursor=101 anchor=101 length=131";
        check(seen == want, "recorder: cuts the surrounding text around the cursor", seen);
    }

    void testQuirks() {
        check(ngosen::forwardsBackspaces(makeField("wayland_v2", false)), "quirks: wayland_v2 forwards backspaces", "false");
        check(ngosen::forwardsBackspaces(makeField("xim", false)), "quirks: xim forwards backspaces", "false");
        check(!ngosen::forwardsBackspaces(makeField("ibus", false, "SDL_App")), "quirks: SDL gets no forwarded backspaces", "true");
        check(ngosen::ignoresForwardedKeys(makeField("dbus", true)), "quirks: dbus with surrounding text and no key order fix is GTK4", "false");
        Field gtk3            = makeField("dbus", true);
        gtk3.keyEventOrderFix = true;
        check(!ngosen::ignoresForwardedKeys(gtk3), "quirks: key order fix means GTK3", "true");
    }

    // Tapping a modifier other than the lock key mid-word, as when reaching for a shortcut and letting
    // go, keeps the word open so a later tone key still applies to it.
    void testModifierTapKeepsWord() {
        for (const auto& [frontend, surroundingText] : {std::pair<const char*, bool>{"wayland", true}, {"ibus", false}}) {
            for (const uint32_t modifier : {ngosen::key::Shift_L, ngosen::key::Control_L}) {
                FakeResources resources;
                if (modifier == ngosen::key::Control_L)
                    resources.mutableOptions().lockWordKey = ngosen::LockWordKey::None;
                const std::vector<uint32_t> keys{'v', 'i', 'e', 'e', 't', modifier, 'j'};
                const std::string           text = ngosen::test::typeInApp(resources, makeField(frontend, surroundingText), {}, keys, std::vector<int>(keys.size(), 100));
                check(text == "việt", std::string("modifier tap: ") + frontend + (modifier == ngosen::key::Shift_L ? " Shift" : " Ctrl") + " keeps vieet open", text);
            }
        }
        for (const auto& [key, name] : {std::pair{ngosen::key::Caps_Lock, "Caps Lock"}, {ngosen::key::Num_Lock, "Num Lock"}, {ngosen::key::AltGr, "AltGr"}}) {
            const std::string text = ngosen::test::telexOutput({'v', 'i', 'e', 'e', 't', key, 'j'});
            check(text == "việt", std::string("modifier tap: Preedit ") + name + " keeps vieet open", text);
        }
    }

    // ^ is a Ctrl tap, + a Shift tap and < a backspace.
    std::vector<uint32_t> editKeysOf(const std::string& typed) {
        std::vector<uint32_t> keys;
        for (char c : typed)
            keys.push_back(c == '^' ? ngosen::key::Control_L : c == '+' ? ngosen::key::Shift_L : c == '<' ? ngosen::key::BackSpace : static_cast<uint32_t>(c));
        return keys;
    }

    void expectTyped(FakeResources& resources, const Field& field, const std::string& typed, const std::string& want, const std::string& what, ngosen::test::AppQuirks quirks = {},
                     int gapMs = 30) {
        const auto        keys = editKeysOf(typed);
        const std::string text = ngosen::test::typeInApp(resources, field, quirks, keys, std::vector<int>(keys.size(), gapMs));
        check(text == want, what, text);
    }

    // Tapping the lock key keeps the word as shown, like Ctrl in UniKey: no more tone marks, no
    // restore of an invalid word, no macro (#218).
    void testLockWord() {
        for (const auto& [frontend, surroundingText] : {std::pair<const char*, bool>{"wayland", true}, {"ibus", false}}) {
            const Field   field = makeField(frontend, surroundingText);
            const auto    where = std::string(" (") + frontend + ")";
            FakeResources resources;
            resources.setMacros({{"ko", "không"}});
            expectTyped(resources, field, "bunx ko ", "bunx không ", "lock: bunx is restored and ko expands without the key" + where);
            // bũn is kept, s after the tap is a letter, ko stays, and the word after a locked one is restored again.
            expectTyped(resources, field, "bunx^ a^sk ko^ bunx ", "bũn ask ko bunx ", "lock: Ctrl keeps the word as shown" + where);
        }
        FakeResources shift;
        shift.mutableOptions().lockWordKey = ngosen::LockWordKey::Shift;
        expectTyped(shift, makeField("wayland", true), "bunx+ ", "bũn ", "lock: Shift when chosen");
        FakeResources off;
        off.mutableOptions().lockWordKey = ngosen::LockWordKey::None;
        expectTyped(off, makeField("wayland", true), "bunx^ ", "bunx ", "lock: Ctrl does nothing when disabled");
        FakeResources toned;
        expectTyped(toned, makeField("wayland", true), "nhanh^s ", "nhanhs ", "lock: a tone key after the lock key starts a word");
        // A tap right after a tone key lands while that replacement is still in flight.
        ngosen::test::AppQuirks slow;
        slow.lagMs = 40;
        FakeResources lagging;
        // s finishes the replacement on arrival and must not join the word locked before it.
        expectTyped(lagging, makeField("wayland", true), "banj^s ", "bạns ", "lock: Ctrl during a replacement", slow, 10);
        FakeResources quick;
        expectTyped(quick, makeField("wayland", true), "bunx^s ", "bunxs ", "lock toggle: a key right after the tap keeps the keys", {}, 10);
        // A tap between words does not close the last one to Backspace.
        FakeResources plain;
        expectTyped(plain, makeField("wayland", true), "ban ^<f ", "bàn ", "lock: Ctrl after a word");
    }

    void testExtraKeysKept() {
        const Field   field = makeField("wayland", true);
        FakeResources resources;
        expectTyped(resources, field, "visd ", "ví ", "an extra key is dropped by default");
        resources.mutableOptions().dropExtraKeys = false;
        expectTyped(resources, field, "visd ", "víd ", "an extra key stays when turned off");
        expectTyped(resources, field, "coongty ", "côngty ", "two words typed together stay when turned off");
        expectTyped(resources, field, "gooki ", "gôki ", "no key is read as the one beside it while typo fixing is off");
        expectTyped(resources, field, "clear google ", "clear google ", "English words stay whole");
        expectTyped(resources, field, "choor ", "chỗ ", "hỏi and ngã are still fixed");
    }

    // Each further tap swaps a locked word between the keys typed and the marks they make.
    void testLockWordToggles() {
        const Field   field = makeField("wayland", true);
        FakeResources resources;
        expectTyped(resources, field, "bunx^^ ", "bunx ", "lock toggle: a second tap brings the keys back");
        expectTyped(resources, field, "bunx^^^ ", "bũn ", "lock toggle: a third tap brings the marks back");
        expectTyped(resources, field, "tieengs^^ ", "tieengs ", "lock toggle: a word shown with marks swaps to its keys");
        expectTyped(resources, field, "is ", "í ", "the syllable comes first by default");
        FakeResources english;
        english.mutableOptions().preferEnglish = true;
        expectTyped(english, field, "is ", "is ", "the English word comes first when preferred");
        expectTyped(english, field, "is^ now^ ", "í nơ ", "lock: a word kept as English gives its syllable");
        for (FakeResources* each : {&resources, &english})
            expectTyped(*each, field, "is^^ virus^ ", "is víu ", "lock toggle: the syllable goes back to the English word");
    }

    // Over GNOME's IBus bridge a slow app can apply our backspace after the commit sent behind it, which then
    // erases the new letter (#362).
    void testSlowBackspaceOverIbus() {
        ngosen::test::AppQuirks slow;
        slow.backspaceLagMs = 70;
        FakeResources resources;
        expectTyped(resources, makeField("ibus", true), "daasu ", "dấu ", "a backspace applied 70 ms late over IBus", slow, 120);
    }

    // The Space after an English word can arrive while the word is still being put back as typed.
    void testEnglishWordBeforeQueuedSpace() {
        for (const auto& [frontend, surroundingText] : {std::pair<const char*, bool>{"wayland", true}, {"wayland", false}, {"ibus", true}, {"ibus", false}}) {
            for (const int lagMs : {0, 70}) {
                for (const int gapMs : {10, 30}) {
                    ngosen::test::AppQuirks slow;
                    slow.lagMs       = lagMs;
                    const auto where = std::string(" (") + frontend + (surroundingText ? ", " : " without text, ") + std::to_string(lagMs) + " ms late, a key each " +
                        std::to_string(gapMs) + " ms)";
                    FakeResources resources;
                    expectTyped(resources, makeField(frontend, surroundingText), "manage this ", "manage this ", "this after an English word" + where, slow, gapMs);
                    FakeResources vietnamese;
                    expectTyped(vietnamese, makeField(frontend, surroundingText), "nhaan this ", "nhân thí ", "thí after a Vietnamese word" + where, slow, gapMs);
                }
            }
        }
        // An Enter, a comma or erasing the word parts it from the next one.
        ngosen::test::AppQuirks lagging;
        lagging.lagMs   = 150;
        const auto type = [&lagging](const Field& field, const std::string& typed, int gapMs, int lastGapMs) {
            FakeResources resources;
            resources.mutableOptions().enableMacro = false;
            auto keys                              = editKeysOf(typed);
            std::replace(keys.begin(), keys.end(), static_cast<uint32_t>('\n'), ngosen::key::Return);
            std::vector<int> gaps(keys.size(), gapMs);
            gaps[keys.size() - std::string("this ").size() - 1] = lastGapMs;
            return ngosen::test::typeInApp(resources, field, lagging, keys, gaps);
        };
        const std::string enter = type(makeField("ibus", true), "manage \nthis ", 40, 40);
        check(isEndsWith(enter, "thí "), "this on the line after an English word", enter);
        const std::string comma = type(makeField("ibus", true), "manage ,this ", 40, 40);
        check(comma == "manage ,thí ", "this after an English word and a comma", comma);
        const std::string erased = type(makeField("wayland", true), "manage <<<<<<<this ", 60, 210);
        check(erased == "thí ", "this once the English word is erased", erased);
    }

    // Letting go of Ctrl before Shift in a Shift+Ctrl chord is not a tap.
    void testLockWordNotOnChord() {
        realMode = ngosen::Mode::Sen;
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("wayland", true), ngosen::test::AppQuirks{});
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        for (char c : std::string("vieet"))
            app->type(static_cast<uint32_t>(c));
        loop.pump(30);
        const auto modifierKey = [&](uint32_t sym, bool release, uint32_t states) {
            FakeKey key(sym, release, states);
            state.keyEvent(key);
        };
        modifierKey(ngosen::key::Shift_L, false, 0);
        modifierKey(ngosen::key::Control_L, false, ngosen::modifier::Shift);
        modifierKey(ngosen::key::Control_L, true, ngosen::modifier::Shift | ngosen::modifier::Ctrl);
        modifierKey(ngosen::key::Shift_L, true, ngosen::modifier::Shift);
        app->type('j');
        loop.pump(300);
        check(app->text() == "việt", "lock: Shift+Ctrl chord keeps the word open", app->text());
    }

    // The engine already commits the preedit on Ctrl or Alt; a bare Shift never reaches it.
    void testLockWordPreedit() {
        for (const auto [lockKey, modifier] : {std::pair{ngosen::LockWordKey::Ctrl, ngosen::key::Control_L}, {ngosen::LockWordKey::Shift, ngosen::key::Shift_L}}) {
            realMode = ngosen::Mode::Preedit;
            FakeLoop      loop;
            FakeResources resources;
            resources.mutableOptions().lockWordKey = lockKey;
            auto                owned              = std::make_unique<FakeHost>(loop, makeField("wayland", true));
            FakeHost*           host               = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));

            for (char c : std::string("bunx"))
                press(state, static_cast<uint32_t>(c));
            press(state, modifier);
            // The first tap commits the word, so a second one has nothing left to swap.
            press(state, modifier);
            press(state, ngosen::key::space);
            const std::string name = modifier == ngosen::key::Shift_L ? "Shift" : "Ctrl";
            check(join(host->commits()) == "['bũn'][' ']", "lock preedit: " + name + " commits bũn as shown", join(host->commits()));
        }
    }

    // Play Together under Proton erases once per frame, however many BackSpace presses the frame brought.
    void testGameErasingOncePerFrame() {
        setXTestSenderForTest([](int) { return true; });
        const std::string           typed = "cas nguoiwf naaus ddoongf truwowngf ";
        const std::vector<uint32_t> keys(typed.begin(), typed.end());
        for (const int frameMs : {8, 12, 16, 33, 60}) {
            ngosen::test::AppQuirks game;
            game.takesXTest        = true;
            game.framesMs          = frameMs;
            const std::string text = ngosen::test::typeInApp(makeField("xim", false, "wine64-preloader"), game, keys, std::vector<int>(keys.size(), 700));
            check(text == "cá người nấu đồng trường ", "game: every deletion lands with frames of " + std::to_string(frameMs) + " ms", text);
        }
        // The user's own Backspace, pressed while the deletions go out one by one, comes after the new letters.
        ngosen::test::AppQuirks game;
        game.takesXTest = true;
        game.framesMs   = 33;
        for (const int pauseMs : {35, 40, 70, 75}) {
            const std::vector<uint32_t> edit{'d', 'd', 'o', 'o', 'n', 'g', 'f', ngosen::key::BackSpace};
            std::vector<int>            gaps(edit.size(), 700);
            gaps[6]                = pauseMs;
            const std::string text = ngosen::test::typeInApp(makeField("xim", false, "wine64-preloader"), game, edit, gaps);
            check(text == "đồn", "game: a Backspace " + std::to_string(pauseMs) + " ms into the deletions erases the last letter", text);
        }
        // A key typed while the last wait runs stays behind the new letters too.
        for (const auto& [key, expected] : std::vector<std::pair<uint32_t, std::string>>{
                 {ngosen::key::BackSpace, "đồn"}, {ngosen::key::space, "đồng "}, {ngosen::key::Return, "đồng\n"}, {ngosen::key::Tab, "đồng⇥"}}) {
            ngosen::test::AppQuirks slow;
            slow.takesXTest  = true;
            slow.showsEnter  = true;
            slow.showsTab    = true;
            slow.lagMs       = key == ngosen::key::BackSpace ? 5 : 0;
            slow.commitLagMs = key == ngosen::key::space ? 5 : 0;
            for (int pauseMs = 20; pauseMs <= 90; pauseMs += 10) {
                const std::vector<uint32_t> edit{'d', 'd', 'o', 'o', 'n', 'g', 'f', key};
                std::vector<int>            gaps(edit.size(), 700);
                gaps[6]                = pauseMs;
                const std::string text = ngosen::test::typeInApp(makeField("xim", false, "wine64-preloader"), slow, edit, gaps);
                check(text == expected, "wine: a key " + std::to_string(pauseMs) + " ms into a replacement waits for it, expecting '" + expected + "'", text);
            }
        }
        setXTestSenderForTest({});
    }

    // What the user types while a word is being replaced in Wine acts on the word as replaced.
    void testKeysDuringWineReplacement() {
        setXTestSenderForTest([](int) { return true; });
        const Field             field = makeField("xim", false, "wine64-preloader");
        ngosen::test::AppQuirks slowKeys;
        slowKeys.takesXTest     = true;
        slowKeys.lagMs          = 20;
        slowKeys.backspaceLagMs = 30;
        const auto  edit        = [](uint32_t first, uint32_t second) { return std::vector<uint32_t>{'d', 'd', 'o', 'o', 'n', 'g', 'f', first, second}; };
        std::string text        = ngosen::test::typeInApp(field, slowKeys, edit(ngosen::key::BackSpace, ngosen::key::space), {700, 700, 700, 700, 700, 700, 80, 60, 700});
        check(text == "đồn ", "wine: a Space after a held Backspace does not reach the app first", text);

        ngosen::test::AppQuirks lagging;
        lagging.takesXTest = true;
        lagging.lagMs      = 10;
        FakeResources resources;
        resources.mutableOptions().doubleSpaceToPeriod = true;
        text = ngosen::test::typeInApp(resources, field, lagging, edit(ngosen::key::space, ngosen::key::space), {700, 700, 700, 700, 700, 700, 95, 200, 700});
        check(text == "đồng. ", "wine: a held Space still counts for two spaces", text);

        // Each first press comes back within 1 ms here, right before a frame.
        ngosen::test::AppQuirks game;
        game.takesXTest = true;
        game.framesMs   = 16;
        std::vector<uint32_t> keys;
        std::vector<int>      gaps;
        std::string           expected;
        for (int word = 0; word < 8; ++word) {
            for (const char c : std::string("cas "))
                keys.push_back(static_cast<uint32_t>(c));
            gaps.insert(gaps.end(), {100, 107, 193, 80});
            expected += "cá ";
        }
        for (const char c : std::string("nguoiwf"))
            keys.push_back(static_cast<uint32_t>(c));
        gaps.insert(gaps.end(), 7, 700);
        text = ngosen::test::typeInApp(field, game, keys, gaps);
        check(text == expected + "người", "game: quick returns by chance do not end the pacing", text);

        // Frames of 12 ms are nearly the gap between two presses; 7 and 5 ms are screens of 144 and 200 Hz.
        for (const int frame : {12, 8, 7, 5}) {
            game.framesMs = frame;
            keys.clear();
            gaps.clear();
            expected.clear();
            for (int word = 0; word < 12; ++word) {
                for (const char c : std::string("naus "))
                    keys.push_back(static_cast<uint32_t>(c));
                gaps.insert(gaps.end(), 5, 120);
                expected += "náu ";
            }
            gaps.front() = 119;
            text         = ngosen::test::typeInApp(field, game, keys, gaps);
            check(text == expected, "game: frames of " + std::to_string(frame) + " ms keep the pacing", text);
        }
        setXTestSenderForTest({});
    }

    // Presses go to the window with the focus, so none may go out once the field has lost it.
    void testPacedKeysStopAtFocusLoss() {
        setXTestSenderForTest([](int) { return true; });
        for (const std::string left : {"", "focus", "input method", "word", "window by a click"}) {
            FakeResources resources;
            FakeLoop      loop;
            auto          owned = std::make_unique<FakeHost>(loop, makeField("xim", false, "wine64-preloader"));
            FakeHost*     host  = owned.get();
            host->setSystemKeysWork(true);
            ngosen::TypingState state(&resources, std::move(owned));
            for (char c : std::string("naus"))
                press(state, static_cast<uint32_t>(c));
            const size_t before = host->systemKeys().size();
            press(state, ngosen::key::BackSpace);
            host->setHasFocus(left != "focus" && left != "window by a click");
            if (left == "input method")
                state.deactivate(false);
            // A click elsewhere in the same field.
            if (left == "word" || left == "window by a click")
                g_mouse_clicked.store(true);
            if (left == "word")
                press(state, 'a');
            const size_t forwarded = host->forwarded().size();
            if (left == "window by a click")
                press(state, ngosen::key::BackSpace);
            loop.pump(200);
            const size_t sent = host->systemKeys().size() - before;
            check(before == 1 && sent == (left.empty() ? 1 : 0), "paced keys: " + (left.empty() ? "the next one follows" : "none after leaving the " + left), std::to_string(sent));
            if (left == "word") {
                const auto& commits = host->commits();
                check(!is_deleting_.load() && !commits.empty() && commits.back() == "a", "paced keys: a click drops the replacement and keeps the next key",
                      commits.empty() ? "" : commits.back());
                press(state, 's');
                check(host->systemKeys().size() == before + sent + 1, "paced keys: a tone key goes on with the word typed at the click", std::to_string(host->systemKeys().size()));
            }
            if (left == "window by a click") {
                check(host->forwarded().size() == forwarded, "paced keys: a key kept for the old window is not sent to it", std::to_string(host->forwarded().size() - forwarded));
            }
            g_mouse_clicked.store(false);
        }
        setXTestSenderForTest({});
    }

    // A swap needs the word where it was left, in the charset the app shows.
    void testLockWordToggleEdges() {
        FakeResources           resources;
        ngosen::test::AppQuirks xtest;
        xtest.takesXTest = true;
        setXTestSenderForTest([](int) { return true; });
        expectTyped(resources, makeField("xim", false), "bunx^^ ", "bunx ", "lock toggle: XTEST backspaces keep the word", xtest, 200);
        setXTestSenderForTest({});
        // Chrome reads a BackSpace forwarded before it saw Ctrl go up as Ctrl+BackSpace.
        ngosen::test::AppQuirks ctrlWord;
        ctrlWord.ctrlBackSpaceDeletesWord = true;
        expectTyped(resources, makeField("ibus", false), "ok bunx^ ", "ok bũn ", "lock toggle: the swap waits for the app to see Ctrl go up", ctrlWord);
        // The second tap lands before the first swap has started; Space comes after the swap would have run.
        const auto       quickKeys = editKeysOf("ok bunx^^ ");
        std::vector<int> quickGaps(quickKeys.size(), 10);
        quickGaps[quickGaps.size() - 2] = 100;
        const std::string quickTaps     = ngosen::test::typeInApp(resources, makeField("wayland", true), {}, quickKeys, quickGaps);
        check(quickTaps == "ok bunx ", "lock toggle: two quick taps cancel out", quickTaps);

        const auto tap = [](ngosen::TypingState& state) {
            FakeKey down(ngosen::key::Control_L, false, 0);
            state.keyEvent(down);
            FakeKey up(ngosen::key::Control_L, true, ngosen::modifier::Ctrl);
            state.keyEvent(up);
        };
        // Firefox through the fcitx4 frontend resets the context after each commit, the swap's own too.
        // GTK 3 on Plasma reports a click late, so only the time since our edit tells the reset apart.
        const struct {
            const char* typed;
            bool        tapsBefore;
            bool        click;
            bool        hidesClick;
            int         waitMs;
            const char* want;
            const char* step;
            bool        hidesText = false;
        } resets[] = {{"abc bunx", false, false, false, 40, "abc bunx", "lock toggle: an app reset after the swap keeps the word"},
                      // Firefox over fcitx5-gtk resets while it hides its text after the swap's deletion.
                      {"abc bunx", false, false, false, 40, "abc bunx", "lock toggle: a reset while the field hides its text keeps the word", true},
                      {"abc tieengs", false, false, false, 40, "abc tieengs", "lock toggle: an app reset after the lock keeps the word"},
                      {"abc bunx", true, false, false, 40, "abc bũn", "lock toggle: an app reset after the swap back keeps the word"},
                      {"abc bunx", false, true, false, 40, "abc bũn", "lock toggle: a reset after a click leaves the word alone"},
                      {"abc bunx", false, true, true, 300, "abc bũn", "lock toggle: a reset after a click the app reports late leaves the word alone"}};
        for (const auto& r : resets) {
            realMode = ngosen::Mode::Sen;
            ngosen::test::AppQuirks quirks;
            quirks.hidesCursorMoves         = r.hidesClick;
            quirks.dropsSurroundingOnDelete = r.hidesText;
            FakeLoop            loop;
            FakeResources       plain;
            auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("dbus", true), quirks);
            auto*               app   = owned.get();
            ngosen::TypingState state(&plain, std::move(owned));
            app->attach(&state);
            for (char c : std::string(r.typed)) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(30);
            }
            if (r.tapsBefore) {
                tap(state);
                loop.pump(300);
            }
            tap(state);
            loop.pump(r.waitMs);
            if (r.click)
                app->moveCursor(3);
            state.appReset();
            loop.pump(100);
            tap(state);
            loop.pump(300);
            check(app->text() == r.want, r.step, app->text());
        }
        for (const bool click : {true, false}) {
            realMode = ngosen::Mode::Sen;
            FakeLoop            loop;
            FakeResources       plain;
            auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("wayland", true), ngosen::test::AppQuirks{});
            auto*               app   = owned.get();
            ngosen::TypingState state(&plain, std::move(owned));
            app->attach(&state);
            for (char c : std::string("abc bunx")) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(30);
            }
            tap(state);
            loop.pump(300);
            if (click) {
                app->moveCursor(3);
            } else {
                realMode = ngosen::Mode::Off;
                state.clearAllBuffers();
            }
            loop.pump(300);
            tap(state);
            loop.pump(300);
            realMode = ngosen::Mode::Sen;
            check(app->text() == "abc bũn", click ? "lock toggle: a click leaves the word alone" : "lock toggle: a mode change leaves the word alone", app->text());
        }
        {
            // Konsole reports a valid empty text, which says nothing about where the word is.
            FakeResources           konsole;
            ngosen::test::AppQuirks empty;
            empty.reportsEmptyText = true;
            expectTyped(konsole, makeField("wayland", true), "bunx^ ", "bũn ", "lock toggle: an empty report does not drop the word", empty);
        }
        {
            // Ctrl going down while a swap waits on the Shift lock key: the backspaces would go out with Ctrl held.
            realMode = ngosen::Mode::Sen;
            FakeLoop      loop;
            FakeResources shiftLock;
            shiftLock.mutableOptions().lockWordKey = ngosen::LockWordKey::Shift;
            auto                owned              = std::make_unique<ngosen::test::FakeApp>(loop, makeField("wayland", true), ngosen::test::AppQuirks{});
            auto*               app                = owned.get();
            ngosen::TypingState state(&shiftLock, std::move(owned));
            app->attach(&state);
            for (char c : std::string("ok bunx")) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(30);
            }
            FakeKey shiftDown(ngosen::key::Shift_L, false, 0);
            state.keyEvent(shiftDown);
            FakeKey shiftUp(ngosen::key::Shift_L, true, ngosen::modifier::Shift);
            state.keyEvent(shiftUp);
            FakeKey ctrlDown(ngosen::key::Control_L, false, 0);
            state.keyEvent(ctrlDown);
            loop.pump(300);
            check(app->text() == "ok bunx", "lock toggle: another modifier going down drops the swap", app->text());
        }
        {
            // A click before the delayed swap runs.
            realMode = ngosen::Mode::Sen;
            FakeLoop            loop;
            FakeResources       plain;
            auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("wayland", true), ngosen::test::AppQuirks{});
            auto*               app   = owned.get();
            ngosen::TypingState state(&plain, std::move(owned));
            app->attach(&state);
            for (char c : std::string("abc bunx")) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(30);
            }
            tap(state);
            app->moveCursor(3);
            loop.pump(300);
            check(app->text() == "abc bunx", "lock toggle: a click right after the tap leaves the word alone", app->text());
        }

        realMode = ngosen::Mode::Preedit;
        FakeLoop      loop;
        FakeResources viqr;
        viqr.mutableOptions().outputCharset = "VIQR";
        auto                owned           = std::make_unique<FakeHost>(loop, makeField("wayland", true));
        FakeHost*           host            = owned.get();
        ngosen::TypingState state(&viqr, std::move(owned));
        for (char c : std::string("bunx"))
            press(state, static_cast<uint32_t>(c));
        tap(state);
        press(state, ngosen::key::space);
        check(join(host->commits()) == "['bu~n'][' ']", "lock toggle: VIQR commits the marks in VIQR", join(host->commits()));
    }

    // The lock key is held back from the engine in a preedit field, so a shortcut must still commit the word.
    void testLockKeyShortcutInPreedit() {
        realMode = ngosen::Mode::Preedit;
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<FakeHost>(loop, makeField("wayland", true));
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        for (char c : std::string("tieengs"))
            press(state, static_cast<uint32_t>(c));
        FakeKey ctrlDown(ngosen::key::Control_L, false, 0);
        state.keyEvent(ctrlDown);
        FakeKey shortcut('a', false, ngosen::modifier::Ctrl);
        state.keyEvent(shortcut);
        const bool forwarded = !shortcut.accepted();
        FakeKey    shortcutUp('a', true, ngosen::modifier::Ctrl);
        state.keyEvent(shortcutUp);
        FakeKey ctrlUp(ngosen::key::Control_L, true, ngosen::modifier::Ctrl);
        state.keyEvent(ctrlUp);
        check(join(host->commits()) == "['tiếng']" && host->preedit().empty() && forwarded, "lock preedit: Ctrl+a commits the word before the shortcut",
              join(host->commits()) + " preedit " + host->preedit());
    }

    // ^ in typed keys is a Ctrl tap, \n Enter, \t Tab and \x1b Escape.
    void checkWordEndsInBothModes(const std::string& label, const std::vector<std::pair<std::string, std::string>>& cases) {
        for (const auto& [typed, want] : cases) {
            std::vector<uint32_t> keys;
            for (char c : typed)
                keys.push_back(c == '^'        ? ngosen::key::Control_L :
                                   c == '\n'   ? ngosen::key::Return :
                                   c == '\t'   ? ngosen::key::Tab :
                                   c == '\x1b' ? ngosen::key::Escape :
                                                 static_cast<uint32_t>(c));
            std::string printable = typed;
            std::replace_if(printable.begin(), printable.end(), [](char c) { return c == '\n' || c == '\t' || c == '\x1b'; }, '~');
            FakeResources preeditResources;
            std::string   preedit = ngosen::test::telexOutput(preeditResources, keys);
            preedit.erase(std::remove_if(preedit.begin(), preedit.end(), [](char c) { return c == '\n' || c == '\r' || c == '\t'; }), preedit.end());
            check(preedit == want, label + ", Preedit: " + printable, preedit);
            for (const auto& [frontend, surroundingText] : {std::pair<const char*, bool>{"wayland", true}, {"ibus", false}}) {
                FakeResources     resources;
                const std::string sen = ngosen::test::typeInApp(resources, makeField(frontend, surroundingText), {}, keys, std::vector<int>(keys.size(), 30));
                check(sen == want, label + ", Sen (" + frontend + "): " + printable, sen);
            }
        }
    }

    // A tone changed after the final consonant (#615) takes effect when a space, a punctuation mark or
    // Enter ends the word, in Sen and Preedit alike; every other way out keeps the keys as shown.
    void testRetoneAtWordEndInBothModes() {
        checkWordEndsInBothModes("retone at word end",
                                 {
                                     {"dduoxwcj ", "được "},
                                     {"dduoxwcj,", "được,"},
                                     {"mootxj\n", "một"},
                                     {"parts ", "parts "},
                                     {"dduoxwcj^ ", "dduoxwcj "},
                                     {"dduoxwcj\t", "dduoxwcj"},
                                     {"dduoxwcj\x1b", "dduoxwcj"},
                                 });
    }

    // A rime only ever written with ê, â, ơ or ư gets them when a space, a punctuation mark or Enter
    // ends the word, unless the keys are an English word; other ways out keep the word as shown.
    void testAutoMarkAtWordEndInBothModes() {
        checkWordEndsInBothModes("auto mark at word end",
                                 {
                                     {"tienf ", "tiền "},
                                     {"viecj,", "việc,"},
                                     {"Nguyenx\n", "Nguyễn"},
                                     {"ruouj ", "rượu "},
                                     {"tiesng ", "tiếng "},
                                     {"hues ", "hues "},
                                     {"use ", "use "},
                                     {"tienf^ ", "tièn "},
                                     {"tienf\t", "tièn"},
                                     {"tienf\x1b", "tièn"},
                                 });
    }

    // A digit restores the word before it as soon as it is typed (#613), and Backspace keeps the app
    // and the engine on the same text. \b is Backspace, \t Tab and \x1b Escape.
    void testRestoreBeforeDigitWhileTyping() {
        const std::vector<std::pair<std::string, std::string>> cases = {
            {"Sose2", "Sose2"},
            {"Sose2026\t", "Sose2026"},
            {"Sose2026\x1b", "Sose2026"},
            {"Sose2\b2 ", "Sose2 "},
            {"Sose2026 \b\b ", "Sose202 "},
            {"Sose2a\b ", "Sose2 "},
            {"tooi2 ", "tôi2 "},
            {"thuwcx2tooi2\b\b\b\b\b\bj ", "thuwcj "},
        };
        for (const auto& [typed, want] : cases) {
            std::vector<uint32_t> keys;
            for (char c : typed)
                keys.push_back(c == '\b' ? ngosen::key::BackSpace : c == '\t' ? ngosen::key::Tab : c == '\x1b' ? ngosen::key::Escape : static_cast<uint32_t>(c));
            std::string printable = typed;
            std::replace_if(printable.begin(), printable.end(), [](char c) { return c == '\b' || c == '\t' || c == '\x1b'; }, '~');
            for (const auto& [frontend, surroundingText] : {std::pair<const char*, bool>{"wayland", true}, {"ibus", false}}) {
                FakeResources     resources;
                const std::string sen = ngosen::test::typeInApp(resources, makeField(frontend, surroundingText), {}, keys, std::vector<int>(keys.size(), 30));
                check(sen == want, std::string("restore before digit, Sen (") + frontend + "): " + printable, sen);
            }
        }
    }

    // GLFW (Minecraft) under XIM keeps the time of the last Backspace press and drops older ones.
    void testForwardedKeysNewerThanTyped() {
        ngosen::test::AppQuirks glfw;
        glfw.dropsOldKeyPresses          = true;
        const std::vector<uint32_t> keys = {ngosen::key::BackSpace, 't', 'i', 'e', 'e', 'n', 'g', 's'};
        const std::string           text = ngosen::test::typeInApp(makeField("xim", false, "glfw"), glfw, keys, std::vector<int>(keys.size(), 20));
        check(text == "tiếng", "glfw: forwarded backspaces are newer than a typed one", text);

        // GNOME Shell's keys share one time too.
        Field game            = makeField("xim", false, "java");
        game.shellPressesKeys = true;
        game.newerKeysOnly    = true;
        const std::string sen = ngosen::test::typeInApp(game, glfw, keys, std::vector<int>(keys.size(), 20));
        check(sen == "tiếng", "minecraft: backspaces are forwarded where GNOME Shell could press them", sen);
    }

    // A field that deletes only through its surrounding text, behind GNOME Shell's IBus bridge.
    Field surroundingOnlyField() {
        Field field       = makeField("ibus", true);
        field.sendsNoKeys = true;
        return field;
    }

    std::vector<uint32_t> keysOf(const std::string& typed) {
        return std::vector<uint32_t>(typed.begin(), typed.end());
    }

    // Firefox over fcitx5-gtk resets the context after each commit, the Space that ends a word included.
    void testGuessThroughFirefoxResets() {
        struct Case {
            const char* typed;
            const char* fixed; // the text before Backspace, when the case presses it
            const char* want;
            const char* step;
        };
        const Case cases[] = {{"toi di hoc ", nullptr, "toi đi học ", "Đoán dấu: Firefox's reset after Space keeps the words before"},
                              {"nam retne ", "nam trên ", "nam retne", "Đoán dấu: Firefox's reset after Space keeps the fix for Backspace to take back"}};
        for (const char* frontend : {"dbus", "fcitx4"}) {
            for (const auto& c : cases) {
                realMode = ngosen::Mode::Sen;
                FakeLoop      loop;
                FakeResources resources;
                resources.mutableOptions().guessDiacritics = true;
                resources.mutableOptions().fixTypos        = true;
                resources.useShippedDiacritics();
                auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField(frontend, true, "firefox"), ngosen::test::AppQuirks{});
                auto*               app   = owned.get();
                ngosen::TypingState state(&resources, std::move(owned));
                app->attach(&state);
                const auto type = [&](uint32_t key) {
                    app->type(key);
                    loop.pump(30);
                    // The engine passes a reset on only when no word is open.
                    if (state.isEmptyHistory())
                        state.appReset();
                    loop.pump(120);
                };
                for (const uint32_t key : keysOf(c.typed))
                    type(key);
                const std::string step = std::string(frontend) + ": " + c.step;
                if (c.fixed != nullptr) {
                    check(app->text() == c.fixed, step + " (fixed first)", app->text());
                    type(ngosen::key::BackSpace);
                }
                loop.pump(300);
                check(app->text() == c.want, step, app->text());
            }
        }
    }

    // The fake app's quirks must break the text the way the real apps do, or a test on them proves
    // nothing about the path that avoids them.
    void testSurroundingQuirksBreakText() {
        const auto typed = [](ngosen::test::AppQuirks quirks, const std::string& text) {
            quirks.dropsForwardedKeys = true;
            const auto keys           = keysOf(text);
            return ngosen::test::typeInApp(surroundingOnlyField(), quirks, keys, std::vector<int>(keys.size(), 100));
        };
        std::string text = typed({.ignoresSurroundingDel = true}, "tiee");
        check(text == "tieê", "quirk: a dropped deletion leaves the old letter", text);
        text = typed({.deletesOneCharOnly = true}, "vinx");
        check(text == "viĩn", "quirk: a short deletion leaves the first old letter", text);
        text = typed({.reportsEmptyText = true}, "tiee");
        check(text == "tieê", "quirk: a field that reports no text drops the deletion", text);
        text = typed({.convertsDeleteOnReportedCopy = true, .reportsNothingAfterDelete = true}, "vieetj nam tieesng");
        // The copy stays "tie" while the app holds tiê, then tiế: the deletion asks for as many copy
        // characters as the real ones have bytes.
        check(text == "việt nam tiếng", "quirk: bytes counted on an old copy delete whole letters", text);
        {
            // The deletion, "à" and "y" in one turn show "ngy", as Chromium behind GNOME Shell did.
            realMode = ngosen::Mode::Sen;
            realtextLen.store(0);
            FakeLoop            loop;
            FakeResources       resources;
            auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, surroundingOnlyField(), ngosen::test::AppQuirks{.keepsLastEditPerTurn = true});
            auto*               app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            for (char c : std::string("nga"))
                app->type(static_cast<uint32_t>(c));
            loop.pump(20);
            app->deleteSurrounding(-1, 1);
            app->commitText("à");
            app->commitText("y");
            loop.pump(20);
            check(app->text() == "ngy", "quirk: one turn keeps only its last commit", app->text());
        }

        // The cursor moves with no report, so the deletion falls before the start of the text.
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop                loop;
        FakeResources           resources;
        ngosen::test::AppQuirks silent;
        silent.reports            = false;
        silent.dropsForwardedKeys = true;
        silent.hidesCursorMoves   = true;
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, surroundingOnlyField(), silent);
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        for (char c : std::string("vie")) {
            app->type(static_cast<uint32_t>(c));
            loop.pump(30);
        }
        app->moveCursor(0);
        app->type('e');
        loop.pump(300);
        check(app->text() == "êvie", "quirk: a deletion out of range is dropped", app->text());
    }

    // LibreOffice reports only a selected completion, so the word before it has to be shown again first.
    // GTK reports no anchor, so there the completion looks like text after the cursor.
    // LibreOffice's GTK 3 window, which keeps forwarded keys in order.
    Field libreOfficeGtkField() {
        Field field            = makeField("dbus", true, "soffice");
        field.keyEventOrderFix = true;
        return field;
    }

    void testCompletionReportedAsSelectionOnly() {
        for (const bool gtk : {false, true})
            for (const std::string completion : {"Total", "To do"}) {
                const Field             calc = gtk ? libreOfficeGtkField() : makeField("wayland", true, "libreoffice-calc");
                ngosen::test::AppQuirks quirks;
                quirks.completesTo          = {completion};
                quirks.reportsOnlySelection = true;
                quirks.reportsTextAtChange  = true;
                quirks.hidesSelectionEnd    = gtk;
                const auto        keys      = keysOf("Too laam ");
                const std::string text      = ngosen::test::typeInApp(calc, quirks, keys, std::vector<int>(keys.size(), 100));
                check(text == "Tô lâm ", std::string(gtk ? "GTK" : "Qt") + ": edit the word under the completion \"" + completion + "\"", text);
            }
    }

    // LibreOffice runs a Backspace late; the edit waits for the completion to go.
    void testCompletionTakenAwayLate() {
        for (const bool gtk : {false, true}) {
            const Field             calc = gtk ? libreOfficeGtkField() : makeField("wayland", true, "libreoffice-calc");
            ngosen::test::AppQuirks quirks;
            quirks.completesTo          = {"To do"};
            quirks.reportsOnlySelection = true;
            quirks.reportsTextAtChange  = true;
            quirks.hidesSelectionEnd    = gtk;
            quirks.backspaceLagMs       = 250;
            const auto        keys      = keysOf("Too laam ");
            std::vector<int>  gaps(keys.size(), 30);
            const std::string text = ngosen::test::typeInApp(calc, quirks, keys, gaps);
            check(text == "Tô lâm ", std::string(gtk ? "GTK" : "Qt") + ": a completion taken away late", text);
        }
    }

    // A late report of the shorter completion is no click on another cell.
    void testCompletionReportedLate() {
        ngosen::test::AppQuirks quirks;
        quirks.completesTo          = {"Total"};
        quirks.reportsOnlySelection = true;
        quirks.reportsTextAtChange  = true;
        quirks.hidesSelectionEnd    = true;
        quirks.reportDelayMs        = 100;
        const auto keys             = keysOf("Too laam ");
        for (const int toneGap : {120, 40}) {
            std::vector<int> gaps(keys.size(), 120);
            gaps[1]                = toneGap;
            const std::string text = ngosen::test::typeInApp(libreOfficeGtkField(), quirks, keys, gaps);
            check(text == "Tô lâm ", "GTK: a completion reported late, tone key " + std::to_string(toneGap) + " ms on", text);
        }
        // AutoInput picks another word as the letters go.
        quirks.completesTo     = {"Total", "Table"};
        const auto        more = keysOf("Taan laam ");
        const std::string text = ngosen::test::typeInApp(libreOfficeGtkField(), quirks, more, std::vector<int>(more.size(), 120));
        check(text == "Tân lâm ", "GTK: a completion that changes word", text);
    }

    // A completion that stays leaves the word as typed, and later words still get their marks.
    void testCompletionThatStays() {
        ngosen::test::AppQuirks quirks;
        quirks.completesTo          = {"To do"};
        quirks.reportsOnlySelection = true;
        quirks.reportsTextAtChange  = true;
        quirks.dropsForwardedKeys   = true;
        const auto        keys      = keysOf("Too vieetj nam ");
        const std::string text      = ngosen::test::typeInApp(makeField("wayland", true, "libreoffice-calc"), quirks, keys, std::vector<int>(keys.size(), 100));
        check(text == "Too việt nam ", "a completion that stays", text);
    }

    // A field that stops reporting while the completion goes still gets the key.
    void testCompletionFieldStopsReporting() {
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop                loop;
        FakeResources           resources;
        ngosen::test::AppQuirks quirks;
        quirks.completesTo          = {"Total"};
        quirks.reportsOnlySelection = true;
        quirks.reportsTextAtChange  = true;
        quirks.dropsForwardedKeys   = true;
        auto                owned   = std::make_unique<ngosen::test::FakeApp>(loop, makeField("wayland", true, "libreoffice-calc"), quirks);
        auto*               app     = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        for (char c : std::string("Too")) {
            app->type(static_cast<uint32_t>(c));
            loop.pump(100);
        }
        app->reportNoText();
        loop.pump(1000);
        check(isStartsWith(app->text(), "Too"), "a field that stops reporting while the completion goes", app->text());
    }

    // A Space ends the word even when the edit it starts gives up.
    void testCompletionThatStaysAtSpace() {
        FakeResources resources;
        resources.setMacros({{"ko", "không"}});
        ngosen::test::AppQuirks quirks;
        quirks.completesTo          = {"koala"};
        quirks.reportsOnlySelection = true;
        quirks.reportsTextAtChange  = true;
        quirks.hidesSelectionEnd    = true;
        quirks.dropsForwardedKeys   = true;
        const auto        keys      = keysOf("ko as ");
        const std::string text      = ngosen::test::typeInApp(resources, libreOfficeGtkField(), quirks, keys, std::vector<int>(keys.size(), 120));
        check(text == "ko á ", "a completion that stays at a Space", text);
    }

    // Over GTK an old report of text after the cursor is no completion.
    void testOldReportIsNoCompletion() {
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop                loop;
        FakeResources           resources;
        ngosen::test::AppQuirks quirks;
        quirks.hidesSelectionEnd  = true;
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, libreOfficeGtkField(), quirks);
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        for (char c : std::string("Existing text")) {
            app->type(static_cast<uint32_t>(c));
            loop.pump(50);
        }
        app->moveCursor(0);
        loop.pump(200);
        app->freeze("Existing text", 0);
        for (char c : std::string("tans")) {
            app->type(static_cast<uint32_t>(c));
            loop.pump(100);
        }
        loop.pump(3000);
        check(app->text() == "tánExisting text", "an old GTK report of the text after the cursor", app->text());
    }

    // The same word earlier in a Writer paragraph stays as it is.
    void testSelectionAfterSameWord() {
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop                loop;
        FakeResources           resources;
        ngosen::test::AppQuirks quirks;
        quirks.reportsOnlySelection = true;
        quirks.reportsTextAtChange  = true;
        auto                owned   = std::make_unique<ngosen::test::FakeApp>(loop, makeField("wayland", true, "libreoffice-writer"), quirks);
        auto*               app     = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        for (char c : std::string("ToX To")) {
            app->type(static_cast<uint32_t>(c));
            loop.pump(50);
        }
        app->select(2, 6);
        loop.pump(50);
        app->type('o');
        loop.pump(1000);
        check(isStartsWith(app->text(), "To") && !isStartsWith(app->text(), "Tô"), "a selection after the same word", app->text());
    }

    // A selection made with the mouse comes with no letter, so it is no completion and nothing outside it changes.
    void testMouseSelectionIsNoCompletion() {
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop                loop;
        FakeResources           resources;
        ngosen::test::AppQuirks quirks;
        quirks.reportsOnlySelection = true;
        quirks.reportsTextAtChange  = true;
        auto                owned   = std::make_unique<ngosen::test::FakeApp>(loop, makeField("wayland", true, "libreoffice-writer"), quirks);
        auto*               app     = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        for (char c : std::string("Title To")) {
            app->type(static_cast<uint32_t>(c));
            loop.pump(50);
        }
        app->select(5, 2);
        loop.pump(50);
        app->type('o');
        loop.pump(1000);
        check(isStartsWith(app->text(), "Ti") && isEndsWith(app->text(), " To"), "a mouse selection is no completion", app->text());
    }

    void testSuggestion() {
        for (const bool selected : {true, false}) {
            realMode = ngosen::Mode::Sen;
            realtextLen.store(0);
            FakeLoop            loop;
            FakeResources       resources;
            auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("wayland", true), ngosen::test::AppQuirks{});
            auto*               app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            for (char c : std::string("vie")) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(30);
            }
            app->suggest("tnam", selected);
            loop.pump(30);
            app->type('k');
            loop.pump(300);
            const std::string want = selected ? "viek" : "viektnam";
            check(app->text() == want, std::string("suggest: ") + (selected ? "a selected" : "an unselected") + " suggestion", app->text());
        }
    }

    // The path check must tell a field that fell back to backspaces from one that deleted through its
    // surrounding text, even when both end with the right text.
    void testPathCheck() {
        FakeResources resources;
        auto          keys = keysOf("vieetj nam ");
        auto          run  = ngosen::test::typeInAppTraced(resources, surroundingOnlyField(), {.dropsForwardedKeys = true}, keys, std::vector<int>(keys.size(), 100));
        auto          off  = ngosen::test::pathMismatches(run.sent, {.surroundingDeletes = 2, .forwardedBackSpaces = 0, .systemKeyPresses = 0, .preedits = 0});
        check(run.text == "việt nam " && off.empty(), "path: two deletions through the surrounding text, nothing else", run.text + " " + join(off));

        keys = keysOf("daasu ");
        run  = ngosen::test::typeInAppTraced(resources, makeField("ibus", true), {.ignoresSurroundingDel = true}, keys, std::vector<int>(keys.size(), 100));
        off  = ngosen::test::pathMismatches(run.sent, {.forwardedBackSpaces = 0});
        check(run.text == "dấu " && !off.empty(), "path: right text through backspaces is not the surrounding path", run.text + " " + join(off));

        setXTestSenderForTest([](int) { return true; });
        keys = keysOf("daasu ");
        run  = ngosen::test::typeInAppTraced(resources, makeField("xim", false), {.takesXTest = true}, keys, std::vector<int>(keys.size(), 100));
        setXTestSenderForTest({});
        off = ngosen::test::pathMismatches(run.sent, {.systemKeyPresses = 0});
        check(run.text == "dấu " && !off.empty(), "path: backspaces pressed through XTEST are counted", run.text + " " + join(off));

        ngosen::test::FakeLoop loop;
        ngosen::test::FakeApp  app(loop, makeField("wayland", true), {});
        app.showPreedit("vi", true);
        off = ngosen::test::pathMismatches(app.sent(), {.preedits = 0});
        check(!off.empty(), "path: a shown preedit is counted", join(off));
    }

    // Types keys with every log line kept; returns the lines that contain `start`.
    std::vector<std::string> logLinesWhileTyping(FakeResources& resources, const Field& field, ngosen::test::AppQuirks quirks, const std::vector<uint32_t>& keys,
                                                 const std::string& start, ngosen::test::Typed* run, int gapMs) {
        ngosen::test::captureLog(true);
        const auto               typedRun = ngosen::test::typeInAppTraced(resources, field, quirks, keys, std::vector<int>(keys.size(), gapMs));
        std::vector<std::string> lines;
        for (const auto& line : ngosen::test::capturedLog()) {
            if (has(line, start))
                lines.push_back(line);
        }
        ngosen::test::captureLog(false);
        if (run != nullptr)
            *run = typedRun;
        return lines;
    }

    std::vector<std::string> logLinesWhileTyping(const Field& field, ngosen::test::AppQuirks quirks, const std::string& typed, const std::string& start,
                                                 ngosen::test::Typed* run = nullptr, int gapMs = 100) {
        FakeResources resources;
        return logLinesWhileTyping(resources, field, quirks, keysOf(typed), start, run, gapMs);
    }

    size_t countHaving(const std::vector<std::string>& lines, const std::string& part) {
        return static_cast<size_t>(std::count_if(lines.begin(), lines.end(), [&](const std::string& line) { return has(line, part); }));
    }

    // Froala, which voz.vn uses, leaves focus twice in Chrome on GNOME for each character an edit deletes. It
    // looks the same as other pages of the browser, so an underline chosen for it would stay on them
    // (ngosen/ibus-ngosen#300); Sen types straight into it and waits for its focus instead.
    void testEditorLeavingPerDeletionTypesInField() {
        ngosen::test::AppQuirks quirks;
        quirks.awayAfterDeletionMs        = 10;
        quirks.leavesAfterDeletionMs      = 5;
        quirks.backBetweenLeavesMs        = 5;
        quirks.leavesPerDeletedChar       = true;
        const std::string           typed = "tieengs dduwowngf nguwowif ";
        const std::vector<uint32_t> keys(typed.begin(), typed.end());
        for (const int times : {2, 1}) {
            for (const int gapMs : {200, 120}) {
                quirks.timesAwayAfterDeletion = times;
                ngosen::test::captureLog(true);
                const std::string text  = ngosen::test::typeInApp(makeField("ibus", true, "chromium"), quirks, keys, std::vector<int>(keys.size(), gapMs));
                const auto        lines = ngosen::test::capturedLog();
                ngosen::test::captureLog(false);
                const std::string label = "editor leaving " + std::to_string(times) + " times per deleted character, " + std::to_string(gapMs) + " ms per key";
                check(text == "tiếng đường người ", label + ": the words type right", text);
                check(countHaving(lines, "Replacement interrupted by focus out") > 0, label + ": focus leaves during edits", join(lines));
                check(countHaving(lines, "Type the word in the preedit") == 0, label + ": keeps typing in the field", join(lines));
            }
        }
    }

    // A key typed while a refocusing editor is away must not send the replacement's text into the gap, where
    // it is lost: "tieengs vieetj" became "tiviệt".
    void testKeyWhileEditorIsAwayKeepsTheWord() {
        ngosen::test::AppQuirks quirks;
        quirks.awayAfterDeletionMs        = 15;
        quirks.leavesAfterDeletionMs      = 10;
        quirks.backBetweenLeavesMs        = 5;
        quirks.leavesPerDeletedChar       = true;
        quirks.timesAwayAfterDeletion     = 2;
        const std::string           typed = "tieengs vieetj ";
        const std::vector<uint32_t> keys(typed.begin(), typed.end());
        const std::string           text = ngosen::test::typeInApp(makeField("ibus", true, "chromium"), quirks, keys, std::vector<int>(keys.size(), 120));
        check(text == "tiếng việt ", "key while the editor is away: the word before it stays", text);
    }

    // A lost commit must show in the log, and a slow one must not look lost.
    void testBackspaceCommitCheck() {
        realMode            = ngosen::Mode::Sen;
        const auto field    = makeField("wayland", true, "brave-origin");
        const auto runCheck = [&](const std::string& name, ngosen::test::AppQuirks quirks, const std::string& typed, const std::string& expected, size_t missing, size_t unclear,
                                  int gapMs) {
            ngosen::test::Typed run;
            const auto          lines = logLinesWhileTyping(field, quirks, typed, "Backspace check", &run, gapMs);
            check(run.sent.forwardedBackSpaces > 0, "backspace check: " + name + " deletes with backspaces", std::to_string(run.sent.forwardedBackSpaces));
            check(run.text == expected, "backspace check: " + name + " text", run.text);
            check(!lines.empty(), "backspace check: " + name + " is checked", run.text);
            check(countHaving(lines, "missing commit") == missing && countHaving(lines, "unclear") == unclear, "backspace check: " + name + " verdicts", join(lines));
            return lines;
        };
        const auto plain = runCheck("plain", {}, "em did ", "em đi ", 0, 0, 100);
        check(countHaving(plain, ": correct") >= 1, "backspace check: plain shows the commit", join(plain));
        runCheck("dropped commit", {.dropsCommitNumber = 1}, "em did ", "em  ", 1, 0, 1100);
        runCheck("dropped commit at the start", {.dropsCommitNumber = 1}, "did ", " ", 0, 1, 1100);
        runCheck("late commit", {.commitLagMs = 120}, "em did ", "em đi ", 0, 0, 300);
        const auto late = runCheck("commit later than the first wait", {.commitLagMs = 300}, "em did ", "em đi ", 0, 0, 600);
        check(countHaving(late, ": correct") == 1, "backspace check: a late commit is logged as shown", join(late));
        runCheck("keys during the wait", {}, "em did ", "em đi ", 0, 0, 20);
        // The space overtakes the late commit, as in Firefox; the commit still shows after the next edit starts.
        runCheck("next replacement before the commit shows", {.commitLagMs = 200}, "em did oo ", "em  đi ô", 0, 0, 50);
    }

    // Leaves the field while the replacement for the second "e" waits for the app's copy of the text,
    // then types "n" after coming back.
    void checkLeavingDuringReportWait(int leaveAfterMs, int awayMs, const std::string& expected, int expectedDeletes, const std::string& name, int gapMs = 40,
                                      bool otherFieldReplacing = false, int lagMs = 150) {
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop      loop;
        FakeResources resources;
        auto          owned = std::make_unique<ngosen::test::FakeApp>(loop, surroundingOnlyField(),
                                                                      ngosen::test::AppQuirks{.lagMs = lagMs, .dropsForwardedKeys = true, .convertsDeleteOnReportedCopy = true});
        auto*         app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        for (char c : std::string("viee")) {
            loop.pump(gapMs);
            app->type(static_cast<uint32_t>(c));
        }
        const bool waiting = app->sent().surroundingDeletes == 0;
        loop.pump(leaveAfterMs);
        app->leaveFocus(awayMs);
        if (otherFieldReplacing)
            is_deleting_.store(false);
        loop.pump(awayMs + 10);
        app->type(static_cast<uint32_t>('n'));
        loop.pump(400);
        check(waiting && app->text() == expected && app->sent().surroundingDeletes == expectedDeletes, name,
              app->text() + " deletes " + std::to_string(app->sent().surroundingDeletes));
    }

    // After a deletion through the surrounding text, the next reports tell what the app did with it.
    void testSurroundingCheck() {
        ngosen::test::Typed run;
        auto                lines = logLinesWhileTyping(surroundingOnlyField(), {.dropsForwardedKeys = true, .ignoresSurroundingDel = true}, "tiee", "Surrounding check", &run);
        check(countHaving(lines, "app dropped the deletion") == 1 && run.sent.forwardedBackSpaces == 0 && run.sent.systemKeyPresses == 0, "check: a dropped deletion is logged",
              run.text + " " + join(lines));

        lines = logLinesWhileTyping(surroundingOnlyField(), {.staleReport = true, .lagMs = 40, .dropsForwardedKeys = true}, "vieetj nam ", "Surrounding check");
        check(countHaving(lines, ": correct") == 2 && countHaving(lines, "untrusted") == 0, "check: a lagging app is judged correct", join(lines));

        // The app lags behind the keys: the next replacement comes before it answers the first, and the
        // Space before it answers the second.
        lines =
            logLinesWhileTyping(surroundingOnlyField(), {.lagMs = 60, .dropsForwardedKeys = true, .convertsDeleteOnReportedCopy = true}, "vieetj ", "Surrounding check", &run, 20);
        check(run.text == "việt " && countHaving(lines, "not answered before the next replacement") == 1 && countHaving(lines, ": correct") == 1,
              "check: a lagging app answers only the last replacement", run.text + " " + join(lines));

        // Keys faster than the app: its copy does not hold the letter yet when the first deletion goes out.
        for (const auto [lagMs, gapMs] : std::vector<std::pair<int, int>>{{60, 15}, {60, 19}, {150, 40}, {150, 50}, {150, 60}}) {
            lines = logLinesWhileTyping(surroundingOnlyField(), {.lagMs = lagMs, .dropsForwardedKeys = true, .convertsDeleteOnReportedCopy = true}, "vieetj ", "Surrounding check",
                                        &run, gapMs);
            check(run.text == "việt ", "check: keys " + std::to_string(gapMs) + " ms apart in an app " + std::to_string(lagMs) + " ms behind", run.text + " " + join(lines));
        }

        checkLeavingDuringReportWait(0, 300, "vien", 0, "wait: the replacement does not edit a field the user left");
        checkLeavingDuringReportWait(0, 5, "viên", 1, "wait: a focus bounce keeps the replacement");
        checkLeavingDuringReportWait(120, 95, "vien", 0, "wait: keys still work after focus returns to a dropped replacement", 40, false, 250);
        checkLeavingDuringReportWait(0, 5, "vien", 0, "wait: another field replacing meanwhile ends the wait", 40, true);
        // The deadline falls inside the bounce. The copy is still short, so the timer deletes anyway, as without one.
        checkLeavingDuringReportWait(198, 5, "vieên", 1, "wait: a focus bounce across the deadline keeps the replacement", 5, false, 250);

        lines = logLinesWhileTyping(surroundingOnlyField(), {.reports = false, .dropsForwardedKeys = true}, "vieetj nam tieesng ", "Surrounding check");
        // Silence alone is no reason to give up on a field that has no other way to delete.
        check(countHaving(lines, "not answered") >= 3 && countHaving(lines, "untrusted") == 0, "check: an app that never reports goes unanswered", join(lines));

        // A field outside the surrounding rule keeps its keys, and logs what the surrounding path would have done.
        lines = logLinesWhileTyping(makeField("xim", true), {}, "vieetj nam ", "Surrounding path would", &run);
        check(lines.size() == 2 && countHaving(lines, "fails: none") == 2 && run.sent.surroundingDeletes == 0, "check: one observation line per replacement on an XIM field",
              run.text + " " + join(lines));

        // A message written as `cond ? "a" : "b"` must reach the log as text, not as the condition's value.
        lines = logLinesWhileTyping(makeField("fcitx4", true), {.reportsEmptyText = true}, "vieetj ", "Surr wait skip");
        check(countHaving(lines, "Surr wait skip: empty snapshot") == 2, "log: a ternary message keeps its text", join(lines));
    }

    // An address bar that sets no Url flag still shows itself by filling in text after the cursor.
    void testAutofillMark() {
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop      loop;
        FakeResources resources;
        Field         field       = surroundingOnlyField();
        field.preeditFallback     = true;
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, field, ngosen::test::AppQuirks{.dropsForwardedKeys = true});
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        const auto typeText = [&](const std::string& text) {
            for (char c : text) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(100);
            }
        };
        ngosen::test::captureLog(true);
        typeText("too vie");
        app->suggest("tnam.com", false);
        loop.pump(30);
        typeText("etj too ");
        loop.pump(300);
        const auto lines = ngosen::test::capturedLog();
        ngosen::test::captureLog(false);
        check(app->text() == "tô vieetj tô tnam.com" && countHaving(lines, "Text appeared after the cursor without a key") == 1 &&
                  countHaving(lines, "Type the word in the preedit: marked untrusted") == 1,
              "fallback: text filled in after the cursor sends the next words to the preedit", app->text() + " " + join(lines));
    }

    // '<' stands for a Backspace press.
    std::string typedWithBackspaces(const Field& field, ngosen::test::AppQuirks quirks, const std::string& typed, const std::vector<int>& gapsMs, std::vector<std::string>& lines,
                                    ngosen::test::Path* sent = nullptr) {
        FakeResources resources;
        auto          keys = keysOf(typed);
        std::replace(keys.begin(), keys.end(), static_cast<uint32_t>('<'), static_cast<uint32_t>(ngosen::key::BackSpace));
        ngosen::test::captureLog(true);
        const auto run = ngosen::test::typeInAppTraced(resources, field, quirks, keys, gapsMs);
        lines          = ngosen::test::capturedLog();
        ngosen::test::captureLog(false);
        if (sent != nullptr)
            *sent = run.sent;
        return run.text;
    }

    std::string typedWithBackspaces(const Field& field, ngosen::test::AppQuirks quirks, const std::string& typed, int gapMs, std::vector<std::string>& lines,
                                    ngosen::test::Path* sent = nullptr) {
        return typedWithBackspaces(field, quirks, typed, std::vector<int>(typed.size(), gapMs), lines, sent);
    }

    // An app over IBus may report a replacement only with a later key, so its check stays open that long.
    void testReportWithNextKey() {
        const Field              gnome = makeField("ibus", true);
        std::vector<std::string> lines;
        ngosen::test::Path       sent;
        for (const int gapMs : {290, 400, 670}) {
            const auto text = typedWithBackspaces(gnome, {.repeatsOldTextAfterDelete = true}, "vieetj nam tieesng tooi ", gapMs, lines, &sent);
            check(text == "việt nam tiếng tôi " && countHaving(lines, ": correct") > 0 && countHaving(lines, "1 keys later") > 0 && countHaving(lines, "untrusted") == 0 &&
                      sent.surroundingDeletes > 0,
                  "next key: its report answers the check, " + std::to_string(gapMs) + " ms apart", text + " " + join(lines));
        }
        for (const int gapMs : {290, 400}) {
            const auto text = typedWithBackspaces(gnome, {.repeatsOldTextAfterDelete = true, .keysBeforeNewReport = 2}, "vieetj nam tieesng tooi ", gapMs, lines, &sent);
            check(text == "việt nam tiếng tôi " && countHaving(lines, "2 keys later") > 0 && countHaving(lines, "untrusted") == 0,
                  "next key: the report may come with the second key, " + std::to_string(gapMs) + " ms apart", text + " " + join(lines));
        }

        // Other frontends keep the short check, and the mark where the field has another way to delete.
        auto text = typedWithBackspaces(makeField("wayland", true, "someapp"), {.repeatsOldTextAfterDelete = true}, "vieetj nam tieesng tooi ", 400, lines);
        check(text == "việt nam tiếng tôi " && countHaving(lines, "after 200 ms") > 0 && countHaving(lines, "went unanswered") == 1, "next key: wayland keeps the short check",
              text + " " + join(lines));
        text = typedWithBackspaces(makeField("dbus", true, "someapp"), {.repeatsOldTextAfterDelete = true}, "vieetj nam tieesng tooi ", 400, lines);
        check(text == "việt nam tiếng tôi " && countHaving(lines, "after 200 ms") > 0 && countHaving(lines, ": correct") == 0, "next key: dbus keeps the short check",
              text + " " + join(lines));
    }

    // An app silent from its first deletion is caught by the copy check, so no mark is needed.
    void testSilentFromFirstDeletion() {
        const Field              gnome = makeField("ibus", true);
        std::vector<std::string> lines;
        ngosen::test::Path       sent;
        auto                     text = typedWithBackspaces(gnome, {.silentFromFirstDeletion = true}, "vieetj nam ", 400, lines);
        check(text == "việt nam " && countHaving(lines, "went unanswered") == 0, "silent: words after the first delete with backspaces", text + " " + join(lines));

        text = typedWithBackspaces(gnome, {.ignoresSurroundingDel = true, .silentFromFirstDeletion = true}, "vieetj nam ", 400, lines, &sent);
        check(sent.surroundingDeletes == 1, "silent: a dropped deletion costs one word", text + " " + join(lines));

        Field preeditHost           = surroundingOnlyField();
        preeditHost.preeditFallback = true;
        text                        = typedWithBackspaces(preeditHost, {.silentFromFirstDeletion = true}, "too too too too ", 400, lines);
        check(countHaving(lines, "went unanswered") == 1, "silent: a host with a preedit still gives up on the field", text + " " + join(lines));
    }

    void testBothPathsInOneWord() {
        std::vector<std::string> lines;
        ngosen::test::Path       sent;
        for (const auto& quirks : {ngosen::test::AppQuirks{.reportDelayMs = 300, .reportsTextAtChange = true},
                                   ngosen::test::AppQuirks{.reportDelayMs = 300, .repeatsOldTextAfterDelete = true, .reportsTextAtChange = true}}) {
            const auto text = typedWithBackspaces(makeField("ibus", true), quirks, "tieesng<<nf", 120, lines, &sent);
            check(text == "tiền" && sent.surroundingDeletes > 0 && sent.forwardedBackSpaces > 0, "both paths: one word mixes them and stays right", text + " " + join(lines));
        }
    }

    // A replacement through backspaces while a check is open changes what stands before that check's commit.
    void testBackspacePathDuringLongCheck() {
        std::vector<std::string> lines;
        for (const int gapMs : {100, 240, 400}) {
            const auto text = typedWithBackspaces(makeField("ibus", true), {.repeatsOldTextAfterDelete = true}, "tieesng tieesng ", gapMs, lines);
            check(text == "tiếng tiếng " && countHaving(lines, "Surrounding text untrusted") == 0,
                  "long check: backspaces in the next replacement, keys " + std::to_string(gapMs) + " ms", text + " " + join(lines));
        }
    }

    bool lastReplacementDeletedThroughCopy(const std::vector<std::string>& lines) {
        bool deleted = false;
        for (const auto& line : lines) {
            if (line.find("Perform replacement") != std::string::npos)
                deleted = false;
            else if (line.find("Delete using surrounding") != std::string::npos)
                deleted = true;
        }
        return deleted;
    }

    // A page that loads at once takes focus within 100 ms of Enter in the address bar (#1790).
    void testPageFocusedRightAfterAddressBar() {
        const auto refocusPaths = [](bool fromAddressBar, int kindLateMs, const ngosen::test::AppQuirks& quirks) {
            Field page          = makeField("ibus", true, "google-chrome");
            page.relayedByShell = true;
            page.appNameCurrent = true;
            Field start         = page;
            start.url           = fromAddressBar;
            FakeLoop            loop;
            FakeResources       resources;
            auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, start, quirks);
            auto*               app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            state.activate(ngosen::Mode::Sen, true);
            const auto type = [&](const std::string& keys) {
                for (const char c : keys) {
                    app->type(static_cast<uint32_t>(c));
                    loop.pump(100);
                }
            };
            type("claude");
            app->type(ngosen::key::Return);
            loop.pump(50);
            app->switchToApp(kindLateMs > 0 ? start : page, quirks, 5);
            loop.pump(5 + kindLateMs);
            app->setAddressBar(false);
            loop.pump(500);
            type("nhays chuwx ");
            const std::string log   = resources.recorder().dump();
            size_t            count = 0;
            for (size_t at = log.find("field refocuses"); at != std::string::npos; at = log.find("field refocuses", at + 1))
                ++count;
            return app->text() + "refocuses=" + std::to_string(count);
        };
        auto got = refocusPaths(true, 0, {});
        check(got == "nháy chữ refocuses=0", "page focused right after the address bar: not taken for a field that refocuses", got);
        got = refocusPaths(true, 3, {});
        check(got == "nháy chữ refocuses=0", "page focused right after the address bar, its kind told late: not taken for a field that refocuses", got);
        got = refocusPaths(true, 3, {.bounceOnEditMs = 5});
        check(got == "nháy chữ refocuses=2", "page focused right after the address bar: its own refocuses still count", got);
        // Cells of a spreadsheet look the same and need the backspaces.
        got = refocusPaths(false, 0, {});
        check(got == "nháy chữ refocuses=3", "box focused right after another box of the page: still goes through backspaces", got);
    }

    // A report still on its way can show the word a Backspace left while the app holds other text.
    void testLateReportAfterBackspace() {
        const Field              gnome = makeField("ibus", true);
        std::vector<std::string> lines;
        const std::string        typed = "muoons tieesng<<nf ";
        std::vector<int>         gapsMs(typed.size(), 500);
        // From the s of the word, so the report of its commit lands just before the key after the Backspaces.
        gapsMs[11] = 20;
        std::fill(gapsMs.begin() + 12, gapsMs.begin() + 17, 18);
        auto text = typedWithBackspaces(gnome, {.reportDelayMs = 80, .reportsTextAtChange = true}, typed, gapsMs, lines);
        check(text == "muốn tiền " && !lastReplacementDeletedThroughCopy(lines), "late report: the word goes on through backspaces after the user's Backspace",
              text + " " + join(lines));

        text = typedWithBackspaces(gnome, {}, "too<oo too ", 400, lines);
        check(text == "tô tô " && lastReplacementDeletedThroughCopy(lines), "late report: the next word uses the surrounding text again", text + " " + join(lines));

        // After the Backspace the word is "to" again; a report of it is newer only past the one showing the Backspace.
        const ngosen::test::AppQuirks late{.reportDelayMs = 80, .reportsTextAtChange = true};
        text = typedWithBackspaces(gnome, late, "too<oo ", 150, lines);
        check(text == "tô " && lastReplacementDeletedThroughCopy(lines), "late report: once the Backspace shows, the word uses the surrounding text", text + " " + join(lines));
        // Typed before the app reports the "n" and the Backspace, so its copy still shows the earlier "to".
        gapsMs.assign(6, 150);
        gapsMs[2] = 20;
        gapsMs[3] = 20;
        text      = typedWithBackspaces(gnome, late, "ton<o ", gapsMs, lines);
        check(text == "tô " && !lastReplacementDeletedThroughCopy(lines), "late report: typed again before the Backspace shows, the word goes on through backspaces",
              text + " " + join(lines));

        // The space comes during the s's replacement, so it ends the word only when replayed.
        const std::string quick = "too<oos too ";
        gapsMs.assign(quick.size(), 400);
        gapsMs[6] = 5;
        text      = typedWithBackspaces(gnome, {.lagMs = 40}, quick, gapsMs, lines);
        check(text == "tố tô " && lastReplacementDeletedThroughCopy(lines), "late report: the next word uses the surrounding text after a replayed space",
              text + " " + join(lines));

        ngosen::test::Path sent;
        gapsMs.assign(6, 400);
        gapsMs[2] = 20;
        gapsMs[3] = 20;
        text      = typedWithBackspaces(makeField("wayland", true, "someapp"), late, "ton<o ", gapsMs, lines, &sent);
        check(text == "tô " && sent.forwardedBackSpaces > 0, "late report: other frontends go on through backspaces too", text + " " + join(lines));

        // The first word's backspaces time out unseen, so no later report counts towards the order; "tiem" is
        // new to its word, so a copy showing it is newer than the Backspace anyway.
        gapsMs.assign(14, 150);
        gapsMs[2] = 20;
        gapsMs[3] = 20;
        text      = typedWithBackspaces(makeField("fcitx4", true, "firefox"), late, "ga<as tien<ms ", gapsMs, lines);
        check(text == "gá tiếm " && lastReplacementDeletedThroughCopy(lines), "late report: a state new to the word uses the surrounding text", text + " " + join(lines));

        // Earlier words' edits through the surrounding text leave nothing that stops the reports counting.
        Field chromium           = makeField("ibus", true, "chromium_chromium.desktop");
        chromium.reportedProgram = "gnome-shell";
        chromium.appNameCurrent  = true;
        text                     = typedWithBackspaces(chromium, {.reportDelayMs = 50, .reportsTextAtChange = true}, "tieengs vieetj co<os ", 150, lines);
        check(text == "tiếng việt có " && lastReplacementDeletedThroughCopy(lines), "late report: after edits through the surrounding text, the word uses it too",
              text + " " + join(lines));

        // The report of the user's Backspace shows "qu" right after ours goes out, before the app applies ours.
        for (const auto& [delayMs, gapMs] : {std::pair{50, 20}, {60, 25}, {70, 30}}) {
            text = typedWithBackspaces(chromium, {.reportDelayMs = delayMs, .backspaceLagMs = 15, .reportsTextAtChange = true}, "qua<as ", gapMs, lines);
            check(text == "quá ", "late report: the Backspace's own report does not end the wait for ours", text + " " + join(lines));
        }
    }

    // A long check must still see a deletion the app dropped.
    void testDroppedDeletionInLongCheck() {
        const Field              gnome = makeField("ibus", true);
        std::vector<std::string> lines;
        auto                     text = typedWithBackspaces(gnome, {.reportDelayMs = 300, .ignoresSurroundingDel = true}, "too too ", 400, lines);
        check(text == "tô tô " && countHaving(lines, "Fix the dropped deletion") == 1 && countHaving(lines, "Surrounding text untrusted") == 1,
              "long check: a late report of a dropped deletion is fixed", text + " " + join(lines));

        text = typedWithBackspaces(gnome, {.repeatsOldTextAfterDelete = true, .deletesOneTooMany = true}, "coo too too ", 400, lines);
        check(countHaving(lines, "text before it wrong") >= 1 && countHaving(lines, "Surrounding text untrusted") == 1,
              "long check: a wrong deletion reported late marks the field", text + " " + join(lines));

        text = typedWithBackspaces(gnome, {.ignoresSurroundingDel = true, .repeatsOldTextAfterDelete = true}, "too too ", 400, lines);
        check(text == "toô tô " && countHaving(lines, "Leave the dropped deletion") == 1 && countHaving(lines, "Surrounding text untrusted") == 1,
              "long check: a dropped deletion seen after a key costs one word", text + " " + join(lines));
    }

    // An app that deletes one character of two must not keep the other in the word.
    void testShortDeletion() {
        std::vector<std::string> lines;
        const auto               text = typedWithBackspaces(makeField("ibus", true), {.deletesOneCharOnly = true}, "vinxh nam ", 400, lines);
        check(text == "vĩnh nam " && countHaving(lines, "Surrounding check: app deleted too little") == 1 && countHaving(lines, "Fix the dropped deletion") == 1,
              "short deletion: the letter left is fixed with backspaces", text + " " + join(lines));
    }

    // A check open while GNOME Shell names the app late says nothing about either app.
    void testCheckAcrossLateAppName() {
        const std::string editor = "org.gnome.TextEditor.desktop", files = "org.gnome.Nautilus.desktop";
        for (const bool renamed : {false, true}) {
            realMode = ngosen::Mode::Sen;
            realtextLen.store(0);
            FakeLoop      loop;
            FakeResources resources;
            auto          owned =
                std::make_unique<ngosen::test::FakeApp>(loop, makeField("ibus", true, editor), ngosen::test::AppQuirks{.reportDelayMs = 300, .ignoresSurroundingDel = true});
            auto*               app = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            ngosen::test::captureLog(true);
            // The second word goes through the surrounding text, whose deletion the app drops.
            for (const char c : std::string("too to")) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(100);
            }
            app->type('o');
            loop.pump(10);
            if (renamed)
                app->setProgram(files);
            loop.pump(600);
            const auto lines = ngosen::test::capturedLog();
            ngosen::test::captureLog(false);
            const bool marked = resources.surroundingUntrusted("ibus", editor) || resources.surroundingUntrusted("ibus", files);
            check(marked == !renamed && countHaving(lines, "Surrounding text untrusted") == (renamed ? 0 : 1),
                  renamed ? "late app name: a dropped deletion marks no app" : "late app name: the same dropped deletion marks the app it stays in", join(lines));
        }
    }

    // An app relayed under GNOME Shell's name can drop every deletion, and each click opens a new
    // field, which must not lose its first word again (#816).
    void testDroppedDeletionKeptAcrossFocus() {
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("ibus", true, "gnome-shell"), ngosen::test::AppQuirks{.ignoresSurroundingDel = true});
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        ngosen::test::captureLog(true);
        const auto typeWord = [&] {
            for (const char c : std::string("ddi ")) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(150);
            }
            loop.pump(600);
        };
        typeWord();
        app->focusNewEmptyField(ngosen::Mode::Sen, 100);
        loop.pump(300);
        typeWord();
        const auto lines = ngosen::test::capturedLog();
        ngosen::test::captureLog(false);
        check(app->text() == "đi " && countHaving(lines, "Surrounding text untrusted") == 1, "shared GNOME Shell name: a dropped deletion is remembered after a click",
              app->text() + " " + join(lines));
    }

    // GNOME Shell drops an app's deletions only while the machine is busy, so a mark under the app's own
    // name would slow every later edit in it until logout.
    void testRelayedAppMarkEndsWithField() {
        const std::string editor = "org.gnome.TextEditor.desktop";
        realMode                 = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop      loop;
        FakeResources resources;
        Field         field       = makeField("ibus", true, editor);
        field.relayedByShell      = true;
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, field, ngosen::test::AppQuirks{.ignoresSurroundingDel = true});
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        ngosen::test::captureLog(true);
        const auto typeWord = [&] {
            for (const char c : std::string("ddi ")) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(150);
            }
            loop.pump(600);
        };
        typeWord();
        app->setIgnoresSurroundingDel(false);
        app->focusNewEmptyField(ngosen::Mode::Sen, 100);
        loop.pump(300);
        typeWord();
        const auto lines = ngosen::test::capturedLog();
        ngosen::test::captureLog(false);
        check(app->text() == "đi " && !resources.surroundingUntrusted("ibus", editor) && countHaving(lines, "Surrounding text untrusted") == 1 &&
                  countHaving(lines, "marked untrusted") == 0,
              "app relayed by GNOME Shell under its own name: a mark ends with the field", app->text() + " " + join(lines));
    }

    // xterm.js keeps only commits in the field it reports and sends a commit WebKitGTK ends without a
    // started composition again with the text before it (#816).
    std::string typeInXterm(const Field& field, ngosen::test::AppQuirks quirks, const std::string& typed, int* preedits = nullptr) {
        FakeResources resources;
        const auto    keys = keysOf(typed);
        const auto    out  = ngosen::test::typeInAppTraced(resources, field, quirks, keys, std::vector<int>(keys.size(), 60));
        if (preedits != nullptr)
            *preedits = out.sent.preedits;
        return out.text;
    }

    void testXtermKeepsOnlyCommits() {
        // The first word with more typed letters than deletions shows how the field behaves, and itself
        // still comes out wrong.
        const std::string warmUp   = "laf ";
        const std::string sentence = "ddaay laf tieengs vieetj ";
        const std::string expected = "đây là tiếng việt ";
        Field             dbus     = makeField("dbus", true, "vaultid_desktop");
        dbus.keyEventOrderFix      = true;
        std::string text           = typeInXterm(dbus, {.keepsOnlyCommits = true}, warmUp + sentence);
        check(isEndsWith(text, expected), "xterm.js in WebKitGTK over D-Bus: Sen types the sentence", text);

        Field gnome           = makeField("ibus", true, "window:13");
        gnome.reportedProgram = "gnome-shell";
        text                  = typeInXterm(gnome, {.keepsLastEditPerTurn = true, .turnMs = 3, .keepsOnlyCommits = true}, warmUp + sentence);
        check(isEndsWith(text, expected), "xterm.js in WebKitGTK behind GNOME Shell: Sen types the sentence", text);

        int preedits = -1;
        text         = typeInXterm(dbus, {}, sentence, &preedits);
        check(text == expected && preedits == 0, "a field that shows typed letters gets no preedit", text + " preedits=" + std::to_string(preedits));

        FakeResources guessing;
        guessing.mutableOptions().guessDiacritics = true;
        const auto keys                           = keysOf(warmUp + "toi go phim ");

        text = ngosen::test::typeInAppTraced(guessing, dbus, {.keepsOnlyCommits = true}, keys, std::vector<int>(keys.size(), 60)).text;
        check(isEndsWith(text, "toi go phim "), "Đoán dấu: words typed in xterm.js stay as typed, since it never shows them", text);
    }

    // Coming back to a terminal from another window: its hidden textarea still holds what we committed before.
    void checkTerminalRefocus(FakeResources& resources, const Field& field, const std::string& app) {
        realMode = ngosen::Mode::Sen;
        FakeLoop               loop;
        auto                   owned = std::make_unique<ngosen::test::FakeApp>(loop, field, ngosen::test::AppQuirks{.keepsOnlyCommits = true});
        ngosen::test::FakeApp* fake  = owned.get();
        ngosen::TypingState    state(&resources, std::move(owned));
        fake->attach(&state);
        for (const uint32_t key : keysOf("ddaay laf ")) {
            fake->type(key);
            loop.pump(60);
        }
        loop.pump(300);
        fake->leaveFocus(2000);
        loop.pump(2100);
        for (const uint32_t key : keysOf("tieengs vieetj ")) {
            fake->type(key);
            loop.pump(60);
        }
        loop.pump(300);
        check(fake->text() == "đây là tiếng việt ", app + " terminal: after a focus change the retained commits do not hide xterm.js", fake->text());
    }

    // One shared Wayland context switching from an xterm.js terminal to a chat box and back, as in an Electron editor.
    void checkTerminalChatSwitch(FakeResources& editorResources, const Field& editorField, const std::string& app) {
        realMode = ngosen::Mode::Sen;
        FakeLoop            loop;
        auto                owned = std::make_unique<FakeHost>(loop, editorField);
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&editorResources, std::move(owned));
        host->setSurrounding("", 0);
        state.surroundingUpdated();
        press(state, 'd');
        loop.pump(65);
        press(state, 'd');
        loop.pump(60);
        host->setSurrounding("đ ", 2);
        state.surroundingUpdated();
        // Clicking inside the same terminal keeps composition commits even when the next keys arrive under 50 ms.
        g_mouse_clicked.store(true);
        press(state, 'a');
        loop.pump(20);
        press(state, 's');
        loop.pump(20);
        press(state, 's');
        loop.pump(60);
        host->setSurrounding("đ as ", 5);
        state.surroundingUpdated();
        check(host->deletes().empty() && host->commits().back() == "as", app + " terminal: a click inside the terminal keeps composition commits", join(host->commits()));

        // Switching to a chat box deletes through surrounding text without composition flicker.
        state.reset(false);
        host->setSurrounding("tôi ", 4);
        state.surroundingUpdated();
        press(state, 'c');
        host->setSurrounding("tôi c", 5);
        state.surroundingUpdated();
        press(state, 'o');
        host->setSurrounding("tôi co", 6);
        state.surroundingUpdated();
        press(state, 's');
        host->setSurrounding("tôi có", 6);
        state.surroundingUpdated();
        loop.pump(100);
        check(host->deletes().size() == 1 && host->preedit().empty() && host->commits().back() == "ó", app + " chat box: commits directly after switching from the terminal",
              join(host->commits()));

        // Switching back to the terminal whose hidden textarea still holds earlier commits detects xterm.js again,
        // even when the first typed letter also appears in that retained commit text.
        state.reset(false);
        host->setSurrounding("đ as ", 5);
        state.surroundingUpdated();
        const size_t deletesBefore = host->deletes().size();
        press(state, 'a');
        loop.pump(65);
        press(state, 'f');
        loop.pump(60);
        press(state, ' ');
        host->setSurrounding("đ as à ", 7);
        state.surroundingUpdated();
        press(state, 'd');
        loop.pump(65);
        press(state, 'd');
        loop.pump(60);
        check(host->deletes().size() == deletesBefore && host->commits().back() == "đ", app + " terminal: switching back from chat detects xterm.js despite earlier commits",
              join(host->commits()));
    }

    // Delete types nothing, so an ordinary field showing nothing for it is no terminal.
    void testDeleteIsNoXtermLetter() {
        Field dbus            = makeField("dbus", true, "vaultid_desktop");
        dbus.keyEventOrderFix = true;
        for (const bool locksOn : {false, true}) {
            std::vector<uint32_t> keys = keysOf("ddaay ");
            keys.insert(keys.begin(), ngosen::key::Delete);
            FakeResources plain;
            const auto    out = ngosen::test::typeInAppTraced(plain, dbus, {.locksOn = locksOn}, keys, std::vector<int>(keys.size(), 60));
            check(out.text == "đây " && out.sent.preedits == 0, std::string("Delete in an empty field is no sign of xterm.js") + (locksOn ? ", locks on" : ""),
                  out.text + " preedits=" + std::to_string(out.sent.preedits));
        }
    }

    // A terminal reports nothing for the first letter, which a text box shows before the next key.
    void testXtermFirstWords() {
        const std::string sentence = "ddaay laf tieengs vieetj ";
        const std::string expected = "đây là tiếng việt ";
        Field             dbus     = makeField("dbus", true, "vaultid_desktop");
        dbus.keyEventOrderFix      = true;
        std::string text           = typeInXterm(dbus, {.keepsOnlyCommits = true}, sentence);
        check(text == expected, "xterm.js over D-Bus: the first words come out right", text);
        text = typeInXterm(dbus, {.locksOn = true, .keepsOnlyCommits = true}, sentence);
        check(text == expected, "xterm.js over D-Bus, locks on: the first words come out right", text);

        Field gnome           = makeField("ibus", true, "vaultid_desktop.desktop");
        gnome.reportedProgram = "gnome-shell";
        text                  = typeInXterm(gnome, {.keepsLastEditPerTurn = true, .turnMs = 3, .keepsOnlyCommits = true}, sentence);
        check(text == expected, "xterm.js behind GNOME Shell: the first words come out right", text);

        // GNOME Shell often names no app for VaultID's field.
        text = typeInXterm(makeField("ibus", true, "gnome-shell"), {.keepsLastEditPerTurn = true, .turnMs = 3, .keepsOnlyCommits = true, .resendsOnEmptyCommit = true}, sentence);
        check(text == expected, "unnamed xterm.js behind GNOME Shell: the first words come out right", text);

        ngosen::test::Typed editorRun;
        const auto          editorLines = logLinesWhileTyping(makeField("wayland", true, "antigravity-ide"), {.keepsOnlyCommits = true},
                                                              "ddaay laf tieengs vieetj xin chaof nhieefu nhieeuf ", "", &editorRun, 25);
        check(editorRun.text == "đây là tiếng việt xin chào nhiều nhiều " && countHaving(editorLines, "Copy of the text still short") == 0 &&
                  countHaving(editorLines, "Surr wait timeout") == 0,
              "xterm.js in an Electron editor: fast words and nhieefu right without copy or surr waits", editorRun.text + " " + join(editorLines));
        for (const std::string orca : {"orca", "orca-ide"}) {
            const std::string orcaText = typeInXterm(makeField("wayland", true, orca), {.keepsOnlyCommits = true}, sentence);
            check(orcaText == expected, "xterm.js in Orca (" + orca + "): the first words come out right", orcaText);
        }
        check(!ngosen::isElectronCodeEditor(makeField("wayland", true, "orca-slicer")), "OrcaSlicer is not taken for an Electron editor", "");

        // Reverting a tone commits the first letter again, which must not look like the field showing typed letters.
        for (const char* program : {"firefox", "antigravity-ide"}) {
            FakeResources revertResources;
            const auto    revertKeys = keysOf("ass dd ");
            const auto    revertOut  = ngosen::test::typeInAppTraced(revertResources, makeField("wayland", true, program), {.keepsOnlyCommits = true}, revertKeys,
                                                                     std::vector<int>(revertKeys.size(), 100));
            check(revertOut.text == "as đ ", std::string("xterm.js in ") + program + ": reverting a tone on the first letter keeps composition commits", revertOut.text);
        }

        // A click inside the terminal moves no focus, so fast words after it still need composition commits.
        {
            realMode = ngosen::Mode::Sen;
            realtextLen.store(0);
            FakeResources clickResources;
            FakeLoop      loop;
            auto          owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("wayland", true, "antigravity-ide"), ngosen::test::AppQuirks{.keepsOnlyCommits = true});
            ngosen::test::FakeApp* app = owned.get();
            ngosen::TypingState    state(&clickResources, std::move(owned));
            app->attach(&state);
            for (const uint32_t key : keysOf("ddaay laf ")) {
                app->type(key);
                loop.pump(100);
            }
            g_mouse_clicked.store(true);
            for (const uint32_t key : keysOf("ass dd ")) {
                app->type(key);
                loop.pump(20);
            }
            loop.pump(300);
            check(app->text() == "đây là as đ ", "Electron terminal: fast words after a click inside the terminal come out right", app->text());
        }

        // Typing in the Electron terminal must not make normal fields in the same app flicker through a composition.
        FakeResources sharedEditor;
        const Field   editorField = makeField("wayland", true, "antigravity-ide");
        const auto    termKeys    = keysOf(sentence);
        (void)ngosen::test::typeInAppTraced(sharedEditor, editorField, {.keepsOnlyCommits = true}, termKeys, std::vector<int>(termKeys.size(), 60));
        const auto chatOut = ngosen::test::typeInAppTraced(sharedEditor, editorField, {}, termKeys, std::vector<int>(termKeys.size(), 60));
        check(chatOut.text == expected && chatOut.sent.preedits == 0, "normal field in an Electron editor commits directly after its terminal was used",
              chatOut.text + " preedits=" + std::to_string(chatOut.sent.preedits));

        {
            FakeResources editorResources;
            checkTerminalChatSwitch(editorResources, editorField, "Electron");
        }

        FakeResources refocused;
        checkTerminalRefocus(refocused, editorField, "Electron");

        // Konsole reports no letters either, yet takes forwarded backspaces as usual.
        FakeResources               resources;
        const std::vector<uint32_t> keys = keysOf("ddaay laf ");
        const auto out = ngosen::test::typeInAppTraced(resources, makeField("ibus", true, "konsole"), {.reportsEmptyText = true}, keys, std::vector<int>(keys.size(), 100));
        check(out.text == "đây là " && out.sent.preedits == 0, "a terminal app that reports no letters keeps committing directly",
              out.text + " preedits=" + std::to_string(out.sent.preedits));
        check(!resources.showedWebTerminal("konsole") && resources.webTerminalSaves == 0, "a terminal app that reports no letters is not learned as xterm.js", "");
    }

    // An app missing from the quirks is learned once its terminal shows itself, and the next session checks its fields from the first word.
    // The same app comes over IBus as "gtk3-im:<program>" and over D-Bus as "<program>".
    void testWebTerminalNames() {
        FakeResources overIbus;
        overIbus.noteWebTerminal("gtk3-im:some-new-ide");
        check(overIbus.showedWebTerminal("some-new-ide"), "an app learned over IBus is known over D-Bus", "");
        FakeResources saved;
        saved.loadWebTerminalApps({"gtk3-im:saved-ide", "gtk3-im:"});
        check(saved.showedWebTerminal("saved-ide") && saved.showedWebTerminal("gtk4-im:saved-ide"), "an app saved under its IBus name is known by its program", "");
        check(!saved.showedWebTerminal(""), "a saved IBus name without a program marks no field", "");
    }

    // Lexical, the editor of Messenger, keeps only the first line of a commit of several lines behind text.
    struct PacedKeys {
        std::string                                                       keys;
        int                                                               gapMs = 30;
        std::function<void(ngosen::test::FakeApp&, ngosen::TypingState&)> then  = {};
    };

    std::string typedAtPace(const Field& field, ngosen::Mode mode, const ngosen::test::AppQuirks& quirks, const std::vector<PacedKeys>& parts) {
        realMode = mode;
        realtextLen.store(0);
        FakeLoop      loop;
        FakeResources resources;
        resources.mutableOptions().enableMacro          = true;
        resources.mutableOptions().enableMacroInOffMode = true;
        resources.setMacros({{"mtn", "one\ntwo"}, {"mtb", "one\ntwo\nthree"}, {"hn", "Hanoi"}});
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, field, quirks);
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        state.activate(mode, false);
        for (const PacedKeys& part : parts) {
            for (const char c : part.keys) {
                app->type(c == '\b' ? ngosen::key::BackSpace : c == '\r' ? ngosen::key::Return : static_cast<uint32_t>(c));
                loop.pump(part.gapMs);
            }
            if (part.then) {
                part.then(*app, state);
                loop.pump(20);
            }
        }
        loop.pump(700);
        return app->text();
    }

    // The keys typed while the lines of a macro are sent again.
    void testKeysDuringLineRepair() {
        const Field             chrome  = makeField("ibus", true, "google-chrome.desktop");
        const Field             firefox = makeField("fcitx4", true, "firefox");
        ngosen::test::AppQuirks lexical;
        lexical.lagMs                 = 10;
        lexical.keepsFirstLineOnly    = true;
        lexical.keepsLastEditPerTurn  = true;
        lexical.showsEnter            = true;
        ngosen::test::AppQuirks quiet = lexical;
        quiet.textAfterCursor         = "\u200b";
        quiet.silentCursorMoves       = true;
        const std::string whole       = "ab one\n\ntwo";
        const auto        expect = [](const std::string& name, const std::string& text, const std::string& expected) { check(text == expected, "line repair: " + name, text); };
        for (const int gap : {0, 5, 15, 25, 40, 60})
            expect("Enter " + std::to_string(gap) + " ms after Space", typedAtPace(chrome, ngosen::Mode::Sen, lexical, {{"ab mtn"}, {" ", gap}, {"\r"}}), whole + " \n");
        expect("letters and Enter", typedAtPace(chrome, ngosen::Mode::Sen, lexical, {{"ab mtn"}, {" ", 5}, {"chaof\rab ", 5}}), whole + " chào\nab ");
        expect("English letters", typedAtPace(chrome, ngosen::Mode::Off, lexical, {{"ab mtn "}, {"chafo ", 5}}), whole + " chafo ");
        expect("a macro with Vietnamese off", typedAtPace(chrome, ngosen::Mode::Off, lexical, {{"ab mtn "}, {"hn hnx\b ", 5}}), whole + " Hanoi Hanoi ");
        expect("a macro reopened with Vietnamese off", typedAtPace(chrome, ngosen::Mode::Off, lexical, {{"ab mtn "}, {"hnx \b\b ", 2}}), whole + " Hanoi ");
        expect("a macro half typed with Vietnamese off", typedAtPace(chrome, ngosen::Mode::Off, lexical, {{"ab mtn"}, {" ", 20}, {"h", 200}, {"n "}}), whole + " Hanoi ");
        ngosen::test::AppQuirks line = quiet;
        line.reportsCursorLine       = true;
        expect("a field that reports the line of the cursor", typedAtPace(firefox, ngosen::Mode::Preedit, line, {{"ab mtn "}}), whole + " ");
        const auto toSen = [](ngosen::test::FakeApp&, ngosen::TypingState&) { realMode = ngosen::Mode::Sen; };
        expect("Gõ Sen after an Enter in the preedit", typedAtPace(firefox, ngosen::Mode::Preedit, quiet, {{"ab mtn"}, {" ", 5}, {"\r", 400, toSen}, {"ddawtj ", 5}}),
               whole + " \nđặt ");
        expect("Backspace into a word in the preedit", typedAtPace(firefox, ngosen::Mode::Preedit, quiet, {{"ab mtn"}, {" ", 20}, {"ab\b", 5}, {"c ", 200}}), whole + " ac ");
        expect("Enter ends it in Firefox", typedAtPace(firefox, ngosen::Mode::Preedit, quiet, {{"ab mtn\r"}}), whole + "\n");
        ngosen::test::AppQuirks box;
        box.joinsLinesOfPreedit = true;
        box.showsEnter          = true;
        expect("Enter ends it in Firefox's plain box", typedAtPace(firefox, ngosen::Mode::Preedit, box, {{"ab mtn\r"}}), "ab one\ntwo\n");
        const auto click = [](ngosen::test::FakeApp& app, ngosen::TypingState&) {
            g_mouse_clicked.store(true);
            app.moveCursor(0);
        };
        for (const int gap : {50, 55, 60, 65, 70, 75, 80}) {
            const std::string text = typedAtPace(chrome, ngosen::Mode::Sen, lexical, {{"ab mtn"}, {" ", gap, click}});
            check(text.rfind("two", 0) != 0, "line repair: a click elsewhere after " + std::to_string(gap) + " ms", text);
        }
        const auto alike = [](ngosen::test::FakeApp& app, ngosen::TypingState&) { app.focusNewFieldWith("ab one else", 5); };
        for (const int gap : {45, 55}) {
            const std::string text = typedAtPace(chrome, ngosen::Mode::Sen, lexical, {{"ab mtn"}, {" ", gap}, {"\r", 1, alike}});
            check(text.find('\n') == std::string::npos, "line repair: an Enter held for the field that lost focus, " + std::to_string(gap) + " ms", text);
        }
        // The release of a key makes Firefox report the cursor before every forwarded Right has moved it.
        const auto halfWay = [](ngosen::test::FakeApp& app, ngosen::TypingState&) { app.reportCursorOnItsWay(4); };
        for (const int gap : {24, 28, 32, 36, 40, 60, 80, 100}) {
            expect("the cursor half way after " + std::to_string(gap) + " ms", typedAtPace(firefox, ngosen::Mode::Preedit, quiet, {{"ab mtn"}, {" ", gap, halfWay}}), whole + " ");
            expect("the cursor half way, Enter held, after " + std::to_string(gap) + " ms",
                   typedAtPace(firefox, ngosen::Mode::Preedit, quiet, {{"ab mtn"}, {" ", 2}, {"\r", gap, halfWay}}), whole + " \n");
        }
        const auto clickInLine = [](ngosen::test::FakeApp& app, ngosen::TypingState&) {
            g_mouse_clicked.store(true);
            app.moveCursor(4);
        };
        for (const int gap : {50, 70, 90, 110}) {
            const std::string text = typedAtPace(firefox, ngosen::Mode::Preedit, quiet, {{"ab mtn"}, {" ", gap, clickInLine}});
            check(isStartsWith(text, "ab one"), "line repair: a click inside the first line after " + std::to_string(gap) + " ms", text);
        }
        // An Enter held for the old place could send the message from the new one.
        for (const int gap : {30, 50, 70, 90, 110}) {
            const std::string text = typedAtPace(firefox, ngosen::Mode::Preedit, quiet, {{"ab mtn"}, {"\r", gap, click}});
            check(text.rfind('\n', 0) != 0, "line repair: Enter, then a click after " + std::to_string(gap) + " ms", text);
        }
        const auto clickAndLeave = [](ngosen::test::FakeApp& app, ngosen::TypingState& state) {
            g_mouse_clicked.store(true);
            app.moveCursor(0);
            state.deactivate(false);
        };
        for (const int gap : {50, 55, 60, 65, 70}) {
            const std::string text = typedAtPace(chrome, ngosen::Mode::Sen, lexical, {{"ab mtn"}, {" ", gap, clickAndLeave}});
            check(text.rfind("two", 0) != 0, "line repair: a click, then another input method after " + std::to_string(gap) + " ms", text);
        }
        for (const int gap : {15, 35, 55, 75, 95})
            expect("a macro typed across two repairs with Vietnamese off, " + std::to_string(gap) + " ms",
                   typedAtPace(chrome, ngosen::Mode::Off, lexical, {{"ab mtb"}, {" ", 5}, {"h", gap}, {"n ", 0}}), "ab one\n\ntwo\nthree Hanoi ");
        const auto left = [](ngosen::test::FakeApp&, ngosen::TypingState& state) { state.resetAfterAppCommit(true); };
        for (const int gap : {45, 55}) {
            const std::string text = typedAtPace(firefox, ngosen::Mode::Preedit, quiet, {{"ab mtn"}, {" ", gap}, {"x", 1, left}});
            check(text.find("two") == std::string::npos && text.find('x') == std::string::npos, "line repair: Preedit in a field left, " + std::to_string(gap) + " ms", text);
        }
        const auto same = [](ngosen::test::FakeApp& app, ngosen::TypingState&) { app.focusNewFieldWith("ab one", 5); };
        for (const int gap : {45, 55}) {
            const std::string text = typedAtPace(chrome, ngosen::Mode::Sen, lexical, {{"ab mtn"}, {" ", gap}, {"x", 1, same}});
            check(text == "ab one", "line repair: a field with the same text, " + std::to_string(gap) + " ms", text);
        }
        const auto withdraw = [](ngosen::test::FakeApp& app, ngosen::TypingState&) { app.withdrawText(); };
        for (const int gap : {50, 55, 60, 65, 70, 75})
            expect("text withdrawn after " + std::to_string(gap) + " ms", typedAtPace(chrome, ngosen::Mode::Sen, lexical, {{"ab mtn"}, {" ", gap, withdraw}}), whole + " ");
        const auto move = [](ngosen::test::FakeApp& app, ngosen::TypingState&) { app.focusNewFieldWith("", 5); };
        for (const int gap : {35, 45, 55, 65}) {
            const std::string text = typedAtPace(chrome, ngosen::Mode::Sen, lexical, {{"ab mtn"}, {" ", gap}, {"x", 1, move}, {"chaof ", 60}});
            check(text.find("chão") == std::string::npos, "line repair: keys held for the field that lost focus after " + std::to_string(gap) + " ms", text);
        }
    }

    void testMacroLinesBehindText() {
        const Field     chrome = makeField("ibus", true, "google-chrome.desktop");
        const MacroList macros = {{"mtn", "Mẫu một\n\nMẫu ba"}, {"dc", "Số 1\nphố Huế\nHà Nội"}, {"ds", "1\n2\n3\n4\n5"}};
        const auto      typed  = [&](const std::string& keys, const ngosen::test::AppQuirks& quirks) {
            return typedMacroKeys(chrome, keys, macros, ngosen::Mode::Sen, std::string::npos, 0, quirks);
        };
        const auto expect = [](const std::string& name, const std::string& text, const std::string& expected) { check(text == expected, "macro of several lines: " + name, text); };
        const std::string       paragraph = "\n\n"; // one line break in Lexical
        ngosen::test::AppQuirks lexical;
        lexical.lagMs                = 10;
        lexical.keepsFirstLineOnly   = true;
        lexical.keepsLastEditPerTurn = true;
        lexical.showsEnter           = true;
        expect("behind text in Lexical", typed("ab mtn ", lexical), "ab Mẫu một" + paragraph + "\nMẫu ba ");
        expect("two in a row in Lexical, typing on", typed("ab dc mtn cd ", lexical), "ab Số 1" + paragraph + "phố Huế\nHà Nội Mẫu một" + paragraph + "\nMẫu ba cd ");
        expect("Enter after it in Lexical", typed("ab mtn\r", lexical), "ab Mẫu một" + paragraph + "\nMẫu ba\n");
        expect("first in a field in Lexical", typed("mtn cd ", lexical), "Mẫu một\n\nMẫu ba cd ");
        ngosen::test::AppQuirks inside = lexical;
        inside.textAfterCursor         = " z";
        expect("in front of text in Lexical", typed("ab mtn ", inside), "ab Mẫu một" + paragraph + "\nMẫu ba  z");
        ngosen::test::AppQuirks firefox = lexical;
        firefox.textAfterCursor         = "\u200b";
        firefox.silentCursorMoves       = true;
        expect("behind text in Lexical on Firefox", typed("ab mtn ", firefox), "ab Mẫu một" + paragraph + "\nMẫu ba ");
        ngosen::test::AppQuirks plain = lexical;
        plain.keepsFirstLineOnly      = false;
        expect("behind text elsewhere", typed("ab mtn cd ", plain), "ab Mẫu một\n\nMẫu ba cd ");
        ngosen::test::AppQuirks tiptap = plain;
        tiptap.makesParagraphsOfLines  = true;
        expect("typing on in Tiptap", typed("ab mtn cd ", tiptap), "ab Mẫu một\n\n\n\nMẫu ba cd ");
        expect("first in a field in Tiptap", typed("mtn cd ", tiptap), "Mẫu một\n\n\n\nMẫu ba cd ");
        expect("a last line shorter than the line breaks in Tiptap", typed("ab ds cd ", tiptap), "ab 1\n\n2\n\n3\n\n4\n\n5 cd ");
        ngosen::test::AppQuirks firefoxBox;
        firefoxBox.joinsLinesOfPreedit = true;
        const auto fromPreedit         = [&](const std::string& keys, const ngosen::test::AppQuirks& quirks) {
            return typedMacroKeys(makeField("fcitx4", true, "firefox"), keys, macros, ngosen::Mode::Preedit, std::string::npos, 0, quirks);
        };
        expect("from the preedit in Firefox", fromPreedit("ab mtn cd ", firefoxBox), "ab Mẫu một\n\nMẫu ba cd ");
        for (const std::string next : {"cd ", "chuyeenf "})
            expect("from the preedit in Lexical on Firefox", fromPreedit("ab mtn " + next, firefox), "ab Mẫu một" + paragraph + "\nMẫu ba " + (next == "cd " ? next : "chuyền "));
        tiptap.textAfterCursor = " z";
        expect("in front of text in Tiptap", typed("ab mtn cd ", tiptap), "ab Mẫu một\n\n\n\nMẫu ba cd  z");
    }

    // A shell runs a text of several lines as commands, so there the abbreviation stays as typed.
    void testMacroOfSeveralLines() {
        const auto typed = [](const Field& field, const ngosen::test::AppQuirks& quirks = {}, ngosen::Mode mode = ngosen::Mode::Sen) {
            return typedShort(
                mode, "stk hn ",
                [](FakeResources& r) {
                    r.mutableOptions().enableMacro          = true;
                    r.mutableOptions().enableMacroInOffMode = true;
                    r.setMacros({{"stk", "one\ntwo"}, {"hn", "Hanoi"}});
                },
                60, field, quirks);
        };
        const std::string expanded = "one\ntwo Hanoi ";
        const std::string kept     = "stk Hanoi ";
        for (const auto mode : {ngosen::Mode::Sen, ngosen::Mode::Preedit, ngosen::Mode::Off}) {
            const std::string text = typed(makeField("wayland", true), {}, mode);
            check(text == expanded, "a macro of several lines expands in a text field", text);
        }
        std::string text = typed(makeField("wayland", true, "code"));
        check(text == expanded, "a macro of several lines expands in a code editor's text", text);
        text = typed(makeField("wayland", true, "code"), {.keepsOnlyCommits = true});
        check(text == kept, "a macro of several lines stays as typed in a code editor's terminal", text);
        text = typed(makeField("wayland", true, "org.kde.konsole"));
        check(text == kept, "a macro of several lines stays as typed in Konsole", text);
        text = typed(makeField("wayland", true, "org.kde.konsole"), {}, ngosen::Mode::Preedit);
        check(text == kept, "a macro of several lines stays as typed in Konsole with a preedit", text);
        Field terminal    = makeField("wayland", true);
        terminal.terminal = true;
        text              = typed(terminal);
        check(text.rfind("stk ", 0) == 0 && text.find("one") == std::string::npos, "a macro of several lines stays as typed in a field that says it is a terminal", text);
        for (const char* frontend : {"wayland", "dbus", "ibus"}) {
            text = typed(makeField(frontend, true, "io.github.ngosen.NgoSen.Settings"));
            check(text == kept, "a macro of several lines stays as typed where macros are written", text);
        }
        Field qtModule = makeField("dbus", true, "python3.14");
        text           = typed(qtModule);
        check(text == expanded, "a macro of several lines expands in another Python app", text);
        qtModule.macroTextBox = true;
        text                  = typed(qtModule);
        check(text == kept, "a macro of several lines stays as typed in a box marked for macros", text);
        text = typed(makeField("wayland", true, "firefox"));
        check(text == expanded, "a macro of several lines expands in a page's text box", text);
        text = typed(makeField("wayland", true, "firefox"), {.keepsOnlyCommits = true});
        check(text == kept, "a macro of several lines stays as typed as the first word in a page's terminal", text);
    }

    void testXtermLearnedApp() {
        const std::string sentence = "ddaay laf tieengs vieetj ";
        const std::string expected = "đây là tiếng việt ";
        const Field       field    = makeField("wayland", true, "some-new-ide");
        const auto        keys     = keysOf(sentence);

        FakeResources     learning;
        (void)ngosen::test::typeInAppTraced(learning, field, {.keepsOnlyCommits = true}, keys, std::vector<int>(keys.size(), 60));
        check(learning.showedWebTerminal("some-new-ide") && learning.webTerminalSaves == 1, "an unnamed app with an xterm.js terminal is learned and saved once",
              std::to_string(learning.webTerminalSaves));

        FakeResources browsing;
        (void)ngosen::test::typeInAppTraced(browsing, makeField("wayland", true, "brave-browser"), {.keepsOnlyCommits = true}, keys, std::vector<int>(keys.size(), 60));
        check(!browsing.showedWebTerminal("brave-browser") && browsing.webTerminalSaves == 0, "a browser is not learned from one page's xterm.js terminal", "");

        FakeResources restarted;
        restarted.noteWebTerminal("some-new-ide");
        const auto termOut = ngosen::test::typeInAppTraced(restarted, field, {.keepsOnlyCommits = true}, keys, std::vector<int>(keys.size(), 60));
        check(termOut.text == expected, "xterm.js in a learned app: the first words come out right after a restart", termOut.text);

        FakeResources reloading;
        reloading.noteWebTerminal("window:13");
        reloading.noteWebTerminal("old-app");
        reloading.loadWebTerminalApps({"saved-app"});
        check(reloading.showedWebTerminal("window:13") && reloading.showedWebTerminal("saved-app") && !reloading.showedWebTerminal("old-app"),
              "loading saved apps keeps this session's window:N names", "");

        // GNOME Shell repeats its last report, which takes a few words to show the field keeps only commits.
        FakeResources unnamed;
        Field         noName   = makeField("ibus", true, "");
        noName.reportedProgram = "gnome-shell";
        const auto longKeys    = keysOf("laf " + sentence);
        (void)ngosen::test::typeInAppTraced(unnamed, noName, {.keepsLastEditPerTurn = true, .turnMs = 3, .keepsOnlyCommits = true}, longKeys,
                                            std::vector<int>(longKeys.size(), 60));
        check(unnamed.keepsOnlyCommits("ibus", ""), "a field without a program name keeps the app-wide mark", "");

        // Like an editor's, a learned app's mark stays on the terminal field.
        FakeResources sharedContext;
        sharedContext.noteWebTerminal("some-new-ide");
        checkTerminalChatSwitch(sharedContext, field, "learned app");

        FakeResources refocusedLearned;
        refocusedLearned.noteWebTerminal("some-new-ide");
        checkTerminalRefocus(refocusedLearned, field, "learned app");
    }

    enum class XtermWordEnd {
        AppReset,
        Menu,
        MenuWithKeyHeld,
        MenuBeforeComposition,
        AppResetWithEnterHeld
    };

    // Types "dd" in a fake xterm.js field, ends the word as named while its commit waits, and returns what the
    // field got from then on.
    std::string endXtermWord(XtermWordEnd end) {
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop      loop;
        FakeResources resources;
        const bool    enter = end == XtermWordEnd::AppResetWithEnterHeld;
        auto  owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("ibus", true, "firefox"), ngosen::test::AppQuirks{.showsEnter = enter, .keepsOnlyCommits = true});
        auto* app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        for (const char c : std::string("ddaay laf ")) {
            app->type(static_cast<uint32_t>(c));
            loop.pump(60);
        }
        loop.pump(600);
        const std::string before = app->text();
        const int         sent   = app->sent().preedits;
        app->type('d');
        loop.pump(60);
        app->type('d');
        const auto waitFor = [&](const auto& ready) {
            for (int ms = 0; ms < 400 && !ready(); ++ms)
                loop.pump(1);
            return ready();
        };
        bool ready = end == XtermWordEnd::MenuBeforeComposition ? waitFor([&] { return app->sent().preedits > sent && !app->composesPreedit(); }) :
                                                                  waitFor([&] { return app->composesPreedit(); });
        if (enter) {
            app->type('i');
            app->type(ngosen::key::Return);
            ready = waitFor([&] { return app->composesPreedit() && app->shownPreedit() == "i"; });
        }
        if (end == XtermWordEnd::AppReset || enter) {
            app->resetCommittingPreedit();
        } else {
            state.commitBuffer();
            state.resetAfterAppCommit(false);
        }
        loop.pump(600);
        const std::string text = app->text();
        if (!ready)
            return "(not ready) " + text;
        return isStartsWith(text, before) ? text.substr(before.size()) : "(lost text) " + text;
    }

    // IBus commits a preedit shown with the commit focus mode itself on reset, so the commit the core holds back
    // for a composition must not follow it. The IBus edition also ends a word itself before resets of its own, as
    // when the mode menu opens, and then no app has committed it.
    void testXtermResetCommitsPreedit() {
        std::string got = endXtermWord(XtermWordEnd::AppReset);
        check(got == "đ", "xterm.js: a reset that commits the preedit leaves one đ", got);
        got = endXtermWord(XtermWordEnd::Menu);
        check(got == "đ", "xterm.js: ending the word before a reset keeps its đ", got);
        got = endXtermWord(XtermWordEnd::MenuBeforeComposition);
        check(got == "đ", "xterm.js: ending the word before the composition starts keeps the commit for its turn", got);
        got = endXtermWord(XtermWordEnd::AppResetWithEnterHeld);
        check(got == "đi\n", "xterm.js: a reset with Enter held sends the committed preedit once", got);
    }

    // A click back into the terminal finds the composition start xterm.js kept from before.
    void testXtermRememberedAfterFocus() {
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop      loop;
        FakeResources resources;
        Field         field       = makeField("dbus", true, "vaultid_desktop");
        field.keyEventOrderFix    = true;
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, field, ngosen::test::AppQuirks{.keepsOnlyCommits = true});
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        const auto typeText = [&](const std::string& typed) {
            for (const char c : typed) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(60);
            }
            loop.pump(600);
        };
        // The first words can come out wrong: until a word shows more typed letters than deletions, the
        // field reports what any field would.
        typeText("ddaay laf tieengs vieetj ");
        const std::string beforeClick = app->text();
        app->leaveFocus(100);
        loop.pump(300);
        typeText("ddaay ");
        check(app->text() == beforeClick + "đây ", "xterm.js: the first word after a click comes out right", app->text());

        // Another field of that app that shows typed letters soon types as any field does.
        auto                textBox = std::make_unique<ngosen::test::FakeApp>(loop, field, ngosen::test::AppQuirks{});
        auto*               box     = textBox.get();
        ngosen::TypingState boxState(&resources, std::move(textBox));
        box->attach(&boxState);
        for (const char c : std::string("ddaay laf tieengs vieetj ")) {
            box->type(static_cast<uint32_t>(c));
            loop.pump(60);
        }
        loop.pump(600);
        const int preedits = box->sent().preedits;
        check(box->text() == "đây là tiếng việt " && preedits <= 2, "xterm.js: a text box of the same app stops using preedits",
              box->text() + " preedits=" + std::to_string(preedits));

        // The Backspace lands while the commit waits for its turn.
        const std::string beforeErase = app->text();
        app->type('d');
        loop.pump(60);
        app->type('d');
        loop.pump(18);
        app->type(ngosen::key::BackSpace);
        loop.pump(600);
        check(app->text() == beforeErase, "xterm.js: a Backspace right after a commit erases it", app->text());
    }

    // A busy page shows a letter and the Backspace that takes it back in one late report. Its first commit
    // still goes through a composition: no report has shown a letter by then.
    // GTK4 over D-Bus drops forwarded backspaces, which a field taken for xterm.js is deleted with.
    void testFirstLettersSkipDroppedKeys() {
        realMode = ngosen::Mode::Sen;
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<FakeHost>(loop, makeField("dbus", true, "epiphany"));
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        host->setSurrounding("", 0);
        state.surroundingUpdated();
        for (char c : std::string("laf")) {
            press(state, static_cast<uint32_t>(c));
            loop.pump(60);
        }
        loop.pump(300);
        check(host->forwarded().empty() && !host->deletes().empty(), "a GTK4 field that reports late is still deleted through its text",
              std::to_string(host->forwarded().size()) + " forwarded, " + std::to_string(host->deletes().size()) + " deletes");
    }

    void testTypedBackspaceIsNotHiddenLetter() {
        FakeResources               resources;
        Field                       field = makeField("wayland", true, "firefox");
        const std::vector<uint32_t> keys{'l', 'a', ngosen::key::BackSpace, 'a', 'f', ' ', 't', 'i', 'e', 'e', 'n', 'g', 's', ' '};
        const auto                  out = ngosen::test::typeInAppTraced(resources, field, {.reportDelayMs = 200, .lagMs = 100}, keys, std::vector<int>(keys.size(), 60));
        check(out.text == "là tiếng " && out.sent.preedits <= 1, "a typed Backspace does not make a field look like xterm.js",
              out.text + " preedits=" + std::to_string(out.sent.preedits));

        // Reports of a sensitive field are never read for letters, so nothing could undo a mark there.
        FakeResources sensitiveResources;
        field.sensitive   = true;
        const auto hidden = ngosen::test::typeInAppTraced(sensitiveResources, field, {.reportDelayMs = 200, .lagMs = 100}, keys, std::vector<int>(keys.size(), 60));
        check(hidden.text == "là tiếng " && hidden.sent.preedits == 0, "a late sensitive field is not taken for xterm.js",
              hidden.text + " preedits=" + std::to_string(hidden.sent.preedits));
    }

    // The user's own edits while a long check is open say nothing about the app.
    void testEditsDuringLongCheck() {
        const Field              gnome = makeField("ibus", true);
        std::vector<std::string> lines;
        for (const int gapMs : {90, 150, 300}) {
            const auto text = typedWithBackspaces(gnome, {.repeatsOldTextAfterDelete = true}, "coo too<<", gapMs, lines);
            check(countHaving(lines, "Surrounding text untrusted") == 0 && countHaving(lines, "text before it wrong") == 0,
                  "long check: Backspace is not a wrong report, " + std::to_string(gapMs) + " ms apart", text + " " + join(lines));
        }
        const auto text = typedWithBackspaces(gnome, {.repeatsOldTextAfterDelete = true}, "coos<o ", 400, lines);
        check(countHaving(lines, "Surrounding text untrusted") == 0 && countHaving(lines, "Fix the dropped deletion") == 0,
              "long check: a word typed crooked is not a dropped deletion", text + " " + join(lines));
    }

    // Backspaces reach an app out of focus but a commit does not, so a fix then would lose the word.
    void testLongCheckLeavesFocus() {
        for (const int delayMs : {300, 500, 800}) {
            realMode = ngosen::Mode::Sen;
            realtextLen.store(0);
            FakeLoop      loop;
            FakeResources resources;
            auto  owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("ibus", true), ngosen::test::AppQuirks{.reportDelayMs = delayMs, .ignoresSurroundingDel = true});
            auto* app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            const std::string typed = "xin too";
            for (size_t i = 0; i < typed.size(); ++i) {
                app->type(static_cast<uint32_t>(typed[i]));
                loop.pump(i + 1 == typed.size() ? 100 : 600);
            }
            ngosen::test::captureLog(true);
            app->leaveFocus(2000);
            loop.pump(1000);
            const auto lines = ngosen::test::capturedLog();
            ngosen::test::captureLog(false);
            check(app->text() == "xin toô" && countHaving(lines, "Fix the dropped deletion") == 0,
                  "long check: no fix while out of focus, report after " + std::to_string(delayMs) + " ms", app->text() + " " + join(lines));
        }
    }

    // An app that answers nothing in time gets no mark over IBus: each word still picks its own way.
    void testUnansweredChecksLeaveNoMark() {
        std::vector<std::string> lines;
        const auto               text = typedWithBackspaces(makeField("ibus", true), {.repeatsOldTextAfterDelete = true}, "vieetj nam tieesng tooi ", 1600, lines);
        check(text == "việt nam tiếng tôi " && countHaving(lines, "not answered") > 0 && countHaving(lines, "untrusted") == 0, "no mark: unanswered checks over IBus",
              text + " " + join(lines));
    }

    // An app whose copy still holds the replaced characters until the next key, as Firefox on GNOME
    // does: a deletion counted on that copy takes too many.
    void testSlowReport() {
        ngosen::test::Typed run;
        const Field         gnome = makeField("ibus", true);
        for (const auto& quirks : {ngosen::test::AppQuirks{.reportsNothingAfterDelete = true}, ngosen::test::AppQuirks{.repeatsOldTextAfterDelete = true}}) {
            const auto lines = logLinesWhileTyping(gnome, quirks, "vieetj nam tieesng ", "", &run, 150);
            check(run.text == "việt nam tiếng " && countHaving(lines, "Surrounding text untrusted") == 0 && countHaving(lines, "copy older than the last commit") > 0 &&
                      run.sent.forwardedBackSpaces > 0,
                  "slow report: a copy from before the last replacement is not deleted on", run.text + " " + join(lines));
        }
    }

    // Qt over GNOME Shell's IBus bridge stops reporting after a deletion, so the next replacement in
    // the word sees the copy from before the last one.
    void testStaleCopyBeforeReplacement() {
        ngosen::test::Typed run;
        Field               field = surroundingOnlyField();
        field.preeditFallback     = true;
        const ngosen::test::AppQuirks qt{.dropsForwardedKeys = true, .reportsTextOnceFilled = true, .convertsDeleteOnReportedCopy = true, .reportsNothingAfterDelete = true};
        const auto                    lines = logLinesWhileTyping(field, qt, "nam tieesng ", "", &run, 150);
        check(run.text == "nam tiếng " && countHaving(lines, "Keep the word as typed") == 0 && countHaving(lines, "copy shows the earlier word") > 0,
              "stale copy: a replacement after a replacement deletes on the older copy", run.text + " " + join(lines));
    }

    // The replacement lines without their timing.
    std::vector<std::string> replaceLines(FakeResources& resources, const Field& field, ngosen::test::AppQuirks quirks, const std::string& typed, ngosen::test::Typed& run) {
        auto lines = logLinesWhileTyping(resources, field, quirks, editKeysOf(typed), "Replace: ", &run, 150);
        for (auto& line : lines)
            line = line.substr(0, line.find(" after "));
        return lines;
    }

    std::string escaped(const std::string& text) {
        std::string out;
        for (char c : text)
            out += c == '\n' ? std::string("\\n") : std::string(1, c);
        return out;
    }

    // How replacements end when they cannot go as planned, pinned so moving the code keeps them.
    void testReplacementFailures() {
        ngosen::test::Typed run;
        {
            FakeResources resources;
            Field         qt   = surroundingOnlyField();
            qt.preeditFallback = true;
            const auto lines =
                replaceLines(resources, qt, {.dropsForwardedKeys = true, .reportsTextOnceFilled = true, .convertsDeleteOnReportedCopy = true, .reportsNothingAfterDelete = true},
                             "nam tieesng<<nf ", run);
            check(run.text == "nam tiền " && countHaving(lines, "method=surrounding") == 3, "Qt over GNOME Shell: a word typed again after backspaces",
                  run.text + " " + join(lines));
        }
        {
            // SDL over IBus with no XTEST. The text is wrong: each key is committed by name and also reaches the app.
            FakeResources resources;
            const auto    lines = replaceLines(resources, makeField("ibus", false, "SDL_app"), {}, "vieetj ", run);
            check(run.text == "vieeettjjệt " && countHaving(lines, "ended=backspaces not sent") == 1, "backspaces that cannot be sent", escaped(run.text) + " " + join(lines));
            const std::string log = resources.recorder().dump();
            check(has(log, "\twait\tbackspaces not sent\n"), "recorder: a send that failed notes no wait time", log);
        }
        {
            // The fake app takes no selection keys, so the selection never shows.
            FakeResources resources;
            setXTestSenderForTest([](int) { return true; });
            const auto lines = replaceLines(resources, makeField("xim", true), {.takesXTest = true, .textAfterCursor = "\n\n"}, "vieetj ", run);
            setXTestSenderForTest({});
            check(run.text == "vie\ntj \n" && countHaving(lines, "method=overtype wait=none ended=overtype gave up") == 1, "an overtype that times out",
                  escaped(run.text) + " " + join(lines));
        }
        {
            // A field that takes no keys and whose surrounding text is untrusted, with a macro.
            FakeResources resources;
            resources.setMacros({{"ko", "không"}});
            resources.markSurroundingUntrusted("ibus", "qtapp");
            Field field      = surroundingOnlyField();
            field.program    = "qtapp";
            const auto lines = replaceLines(resources, field, {.dropsForwardedKeys = true}, "vieetj ko ", run);
            check(run.text == "vieetj ko " && lines.empty(), "no way to delete: words and a macro", escaped(run.text) + " " + join(lines));
        }
    }

    // Firefox on GNOME turns the deletion's bytes back into characters on a copy it updates only when
    // a commit arrives after the edit, so a count made for that old copy takes letters from the real text.
    void testFirefoxReportsOnlyAfterCommit() {
        Field field   = surroundingOnlyField();
        field.program = "gnome-shell";
        for (const int commits : {1, 2}) {
            ngosen::test::AppQuirks firefox{.repeatsOldTextAfterDelete = true, .emptyCommitsBeforeReport = commits};
            FakeResources           resources;
            const auto              keys = keysOf("bef owr tieesng ");
            const std::vector<int>  gaps(keys.size(), 150);
            ngosen::test::captureLog(true);
            const auto run   = ngosen::test::typeInAppTraced(resources, field, firefox, keys, gaps);
            const auto lines = ngosen::test::capturedLog();
            ngosen::test::captureLog(false);
            check(run.text == "bè ở tiếng ", "Firefox on GNOME: a replacement right after a replacement keeps the letters before it", run.text + " " + join(lines));
            check(countHaving(lines, "copy shows the earlier word") == 0, "Firefox on GNOME: asking for a report leaves no old copy to count on", join(lines));
        }
        FakeResources resources;
        const auto    keys = keysOf("bef owr tieesng ");
        ngosen::test::captureLog(true);
        const auto run   = ngosen::test::typeInAppTraced(resources, field, ngosen::test::AppQuirks{}, keys, std::vector<int>(keys.size(), 150));
        const auto lines = ngosen::test::capturedLog();
        ngosen::test::captureLog(false);
        check(run.text == "bè ở tiếng " && countHaving(lines, "Ask the app for a report") == 0, "an app that reports in time gets no empty commit", run.text + " " + join(lines));
    }

    // The request left over from one edit must not land in the next edit's turn and replace its commit.
    void testReportRequestKeepsNextEdit() {
        Field field   = surroundingOnlyField();
        field.program = "gnome-shell";
        ngosen::test::AppQuirks shell{
            .reportDelayMs = 30, .dropsForwardedKeys = true, .convertsDeleteOnReportedCopy = true, .reportsTextAtChange = true, .keepsLastEditPerTurn = true, .turnMs = 3};
        const auto keys = keysOf("nguwx ");
        for (const int gap : {38, 39, 40, 41}) {
            std::vector<int> gaps(keys.size(), 100);
            gaps[3] = gap; // w and x
            FakeResources resources;
            const auto    run = ngosen::test::typeInAppTraced(resources, field, shell, keys, gaps);
            check(run.text == "ngữ ", "a report request stays out of the next edit's turn, gap " + std::to_string(gap), run.text);
        }
    }

    // A macro taken on Enter skips the hold, so keys typed during the split replay from the split's timer.
    void testSplitTimerSurvivesReplay() {
        Field field   = surroundingOnlyField();
        field.program = "gnome-shell";
        ngosen::test::AppQuirks shell{.dropsForwardedKeys = true, .keepsLastEditPerTurn = true};
        std::vector<uint32_t>   keys = keysOf("ko");
        keys.push_back(ngosen::key::Return);
        for (const uint32_t key : keysOf("aa"))
            keys.push_back(key);
        FakeResources resources;
        resources.setMacros({{"ko", "không"}});
        const int destroyedBefore = ngosen::test::timersDestroyedInCallback;
        ngosen::test::captureLog(true);
        ngosen::test::typeInAppTraced(resources, field, shell, keys, std::vector<int>(keys.size(), 3));
        const auto lines = ngosen::test::capturedLog();
        ngosen::test::captureLog(false);
        check(countHaving(lines, "Starting replay buffered keys") > 0, "split: keys typed during it replay from its timer", join(lines));
        check(ngosen::test::timersDestroyedInCallback == destroyedBefore, "split: its timer is not destroyed from its own callback",
              std::to_string(ngosen::test::timersDestroyedInCallback - destroyedBefore));
    }

    // Types "tie" with what the app shows after it, then the key that replaces its e.
    struct TailRun {
        FakeLoop                             loop;
        FakeResources                        resources;
        FakeHost*                            host = nullptr;
        std::unique_ptr<ngosen::TypingState> state;

        TailRun(const std::string& shown, unsigned int anchor, const std::string& program = "gnome-shell") {
            realMode      = ngosen::Mode::Sen;
            Field field   = surroundingOnlyField();
            field.program = program;
            if (program != "gnome-shell") {
                field.reportedProgram = "gnome-shell";
                field.appNameCurrent  = true;
            }
            auto owned              = std::make_unique<FakeHost>(loop, field);
            host                    = owned.get();
            state                   = std::make_unique<ngosen::TypingState>(&resources, std::move(owned));
            const std::string typed = "tie";
            for (size_t i = 0; i < typed.size(); ++i) {
                press(*state, static_cast<uint32_t>(typed[i]));
                host->setSurrounding(typed.substr(0, i + 1), static_cast<unsigned int>(i + 1));
                state->surroundingUpdated();
                loop.pump(100);
            }
            host->setSurrounding(shown, 3, anchor);
            state->surroundingUpdated();
            press(*state, 'e');
        }
    };

    // A saved log is often all a slow report has; it must say which path each edit took and how long it waited.
    void testRecorderNotesHowEditsWent() {
        TailRun           shell("tie", 3);
        const std::string held = shell.resources.recorder().dump();
        check(has(held, "\tpath\tsurrounding: "), "recorder: notes the path of every edit", held);
        check(has(held, "\thold\t30 ms\n"), "recorder: notes how long a split edit holds the commit", held);
        shell.loop.pump(100);
        check(has(shell.resources.recorder().dump(), "\tedit\tmethod=surrounding "), "recorder: notes how the edit ended", shell.resources.recorder().dump());
        TailRun           chrome("tie", 3, "google-chrome.desktop");
        const std::string joined = chrome.resources.recorder().dump();
        check(has(joined, "\tjoin\t\n") && !has(joined, "\thold\t"), "recorder: notes a joined edit", joined);
    }

    // A link already in the field reads like an address but is not one being filled in.
    void testFirefoxLinkAfterCursorIsNoAutofill() {
        realMode                = ngosen::Mode::Sen;
        const std::string link  = "[typing.log](https://github.com/user-attachments/files/1/typing.log)";
        const Field       field = makeField("wayland", true, "firefox");
        for (const auto& [typed, want] : std::vector<std::pair<std::string, std::string>>{{"Gox", "Gõ"}, {"tieesng", "tiếng"}}) {
            const std::string text = ngosen::test::typeInApp(field, {.textAfterCursor = link}, keysOf(typed), std::vector<int>(typed.size(), 100));
            check(text == want + link, "Firefox: a link after the cursor keeps the letter before the edit", text);
        }

        // A click ends the word left open elsewhere; the next word starts at the click.
        FakeResources       resources;
        FakeLoop            loop;
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, field, ngosen::test::AppQuirks{.textAfterCursor = link});
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        app->type('a');
        loop.pump(100);
        app->moveCursor(0);
        g_mouse_clicked.store(true);
        loop.pump(100);
        for (const char c : std::string("Gox")) {
            app->type(static_cast<uint32_t>(c));
            loop.pump(100);
        }
        check(app->text() == "Gõa" + link, "Firefox: a word typed after a click keeps its letters before a link", app->text());
    }

    // Firefox's address bar drops its autocompletion only for a commit in the deletion's own turn.
    void testAutofillTailCommitsWithDeletion() {
        TailRun url("tieng.lan:8765/", 3);
        check(url.host->commits() == std::vector<std::string>{"ê"}, "autofill tail: the commit goes with the deletion", join(url.host->commits()));
        TailRun plainWord("tiechao", 3);
        check(plainWord.host->commits().empty(), "autofill tail: a plain word after the cursor keeps the split", join(plainWord.host->commits()));
        TailRun words("tie chào", 3);
        check(words.host->commits().empty(), "autofill tail: text with a space after the cursor keeps the split", join(words.host->commits()));
    }

    // Chromium's address bar ignores deletions while its autocompletion is selected; a commit removes that.
    void testSelectedTailGoesFirst() {
        using Deletes = std::vector<std::pair<int, unsigned int>>;
        TailRun run("tieng.lan:8765/", 15);
        check(run.host->commits() == std::vector<std::string>{" "}, "selected tail: a space goes over it first", join(run.host->commits()));
        check(run.host->deletes().empty(), "selected tail: no deletion while it stands", std::to_string(run.host->deletes().size()));
        run.host->setSurrounding("tie ", 4);
        run.state->surroundingUpdated();
        run.loop.pump(200);
        check(run.host->deletes() == Deletes{{-2, 2}}, "selected tail: then the space and the letters", std::to_string(run.host->deletes().size()));
        check(run.host->commits().size() > 1 && run.host->commits()[1] == "ê", "selected tail: then the commit", join(run.host->commits()));

        TailRun silent("tieng.lan:8765/", 15);
        silent.loop.pump(200);
        check(silent.host->deletes() == Deletes{{-2, 2}}, "selected tail: no report changes nothing", std::to_string(silent.host->deletes().size()));

        TailRun moved("tieng.lan:8765/", 15);
        moved.host->setHasFocus(false);
        moved.state->deactivate(true);
        moved.loop.pump(105);
        moved.host->setHasFocus(true);
        moved.state->activate(ngosen::Mode::Sen, true);
        moved.loop.pump(200);
        check(moved.host->deletes().empty(), "selected tail: another field gets none of the rest", std::to_string(moved.host->deletes().size()));

        // In an app that takes joined edits, the step after the space still sends the commit apart.
        TailRun named("tieng.lan:8765/", 15, "chromium_chromium.desktop");
        named.host->setSurrounding("tie ", 4);
        named.state->surroundingUpdated();
        named.loop.pump(35);
        check(named.host->deletes() == Deletes{{-2, 2}} && named.host->commits().size() == 1, "selected tail in Chromium: the commit waits after the deletion",
              std::to_string(named.host->deletes().size()) + " deletes, " + join(named.host->commits()));
        named.loop.pump(200);
        check(named.host->commits().size() > 1 && named.host->commits()[1] == "ê", "selected tail in Chromium: then the commit", join(named.host->commits()));

        TailRun inside("tieng.lan:8765/ x", 15);
        check(inside.host->deletes() == Deletes{{-1, 1}}, "selected tail: a selection ending before the text's end is the user's", std::to_string(inside.host->deletes().size()));
    }

    // The deletion is already out, so an app that bounces focus past the split must still get the commit.
    void testSplitOutlastsFocusBounce() {
        realMode      = ngosen::Mode::Sen;
        Field field   = surroundingOnlyField();
        field.program = "gnome-shell";
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<FakeHost>(loop, field);
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        const std::string   typed = "tie";
        for (size_t i = 0; i < typed.size(); ++i) {
            press(state, static_cast<uint32_t>(typed[i]));
            host->setSurrounding(typed.substr(0, i + 1), static_cast<unsigned int>(i + 1));
            state.surroundingUpdated();
            loop.pump(100);
        }
        press(state, 'e');
        host->setHasFocus(false);
        state.deactivate(true);
        loop.pump(50);
        host->setHasFocus(true);
        state.activate(ngosen::Mode::Sen, true);
        loop.pump(100);
        check(!host->commits().empty() && host->commits().front() == "ê", "split: the commit waits out a focus bounce", join(host->commits()));
    }

    // An empty commit asking for a report is not input, so a bounce after it says nothing about redraws.
    void testReportRequestIsNotInput() {
        realMode                  = ngosen::Mode::Sen;
        Field               field = makeField("ibus", true, "gnome-shell");
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<FakeHost>(loop, field);
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        host->setCommitWatcher([&state](const std::string& text) { state.noteCommit(text); });
        const std::string typed = "tie";
        for (size_t i = 0; i < typed.size(); ++i) {
            press(state, static_cast<uint32_t>(typed[i]));
            host->setSurrounding(typed.substr(0, i + 1), static_cast<unsigned int>(i + 1));
            state.surroundingUpdated();
            loop.pump(100);
        }
        press(state, 'e');
        loop.pump(170);
        ngosen::test::captureLog(true);
        state.deactivate(true);
        state.activate(ngosen::Mode::Sen, true);
        loop.pump(200);
        host->setSurrounding("tiê", 3);
        state.surroundingUpdated();
        press(state, 's');
        loop.pump(100);
        const auto lines = ngosen::test::capturedLog();
        ngosen::test::captureLog(false);
        check(countHaving(lines, "field refocuses after edits") == 0, "a report request does not make a bounce look like a redraw", join(lines));
    }

    // A field going to backspaces anyway has nothing to gain from the copy.
    void testNoCopyWaitForBackspaceField() {
        realMode    = ngosen::Mode::Sen;
        Field field = makeField("wayland", true);
        field.url   = true;
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<FakeHost>(loop, field);
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        const std::string   typed = "tie";
        for (size_t i = 0; i < typed.size(); ++i) {
            press(state, static_cast<uint32_t>(typed[i]));
            host->setSurrounding(typed.substr(0, i + 1), static_cast<unsigned int>(i + 1));
            state.surroundingUpdated();
            loop.pump(100);
        }
        // A copy one letter behind, as a lagging app reports.
        host->setSurrounding("ti", 2);
        state.surroundingUpdated();
        press(state, 'e');
        check(!host->forwarded().empty(), "an address bar does not wait for a copy it will not use", "no backspaces at once");
    }

    // Chromium's address bar under GNOME takes deletions through its text except while it shows a suggestion.
    void testChromiumAddressBarUnderGnome() {
        enum class Shown {
            Plain,
            AfterBounce,
            Suggestion,
            NotUnderGnome,
            Unnamed
        };
        const auto howReplaced = [](Shown shown) {
            realMode             = ngosen::Mode::Sen;
            Field field          = makeField("ibus", true, shown == Shown::Unnamed ? "gnome-shell" : "google-chrome.desktop");
            field.appNameCurrent = shown != Shown::Unnamed;
            field.url            = true;
            field.relayedByShell = shown != Shown::NotUnderGnome;
            FakeLoop            loop;
            FakeResources       resources;
            auto                owned = std::make_unique<FakeHost>(loop, field);
            FakeHost*           host  = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            const std::string   typed = "tie";
            for (size_t i = 0; i < typed.size(); ++i) {
                press(state, static_cast<uint32_t>(typed[i]));
                host->setSurrounding(typed.substr(0, i + 1), static_cast<unsigned int>(i + 1));
                state.surroundingUpdated();
                if (shown == Shown::AfterBounce && i == 0) {
                    state.deactivate(true);
                    state.activate(ngosen::Mode::Sen, true);
                }
                loop.pump(100);
            }
            if (shown == Shown::Suggestion) {
                host->setSurrounding("tie.lan", 3, 7);
                state.surroundingUpdated();
            }
            press(state, 'e');
            if (!host->forwarded().empty())
                return std::string("backspaces");
            const bool atOnce = host->deletes().size() == 1 && host->commits() == std::vector<std::string>{"ê"};
            return std::string(atOnce ? "one edit at once" : "a deletion, the letter later");
        };
        const auto expect = [&](Shown shown, const std::string& want, const std::string& what) {
            const std::string how = howReplaced(shown);
            check(how == want, what, how);
        };
        expect(Shown::Plain, "one edit at once", "Chromium address bar under GNOME: the letter comes with the deletion");
        expect(Shown::AfterBounce, "one edit at once", "Chromium address bar under GNOME: a bounce on the way in changes nothing");
        expect(Shown::Suggestion, "backspaces", "Chromium address bar under GNOME: backspaces while a suggestion shows");
        expect(Shown::NotUnderGnome, "backspaces", "Chromium address bar elsewhere: backspaces");
        expect(Shown::Unnamed, "backspaces", "address bar of an app GNOME Shell does not name: backspaces");
    }

    // The copy can disappear when a letter goes out with the previous edit or just after it.
    enum class CopyAfterReplay {
        Recover,
        Passed,
        PassedWord,
        Missing,
        SilentMove,
        Backspace,
        Stale,
        OtherWord,
        OtherMissing,
        OtherBackspace,
        Move,
        Select,
        Leave,
        OtherField,
        Earlier
    };

    void typeUntilCopyWait(ngosen::test::FakeApp& app, FakeLoop& loop, CopyAfterReplay action) {
        const bool passed = action == CopyAfterReplay::Passed || action == CopyAfterReplay::PassedWord;
        for (char c : std::string(action == CopyAfterReplay::Earlier ? "ddaau d go go d" : "go go d")) {
            app.type(c);
            loop.pump(92);
        }
        app.freeze(app.text(), ngosen::utf8::length(app.text()));
        for (const auto& [key, gap] : std::vector<std::pair<char, int>>{{'d', 99}, {'a', 51}, {'a', 124}, {'u', 48}, {' ', passed ? 245 : 116}}) {
            app.type(key);
            loop.pump(gap);
        }
        if (action == CopyAfterReplay::PassedWord) {
            for (char c : std::string("go ")) {
                app.type(c);
                loop.pump(68);
            }
        }
        app.type('d');
        loop.pump(62);
        app.type('d');
        loop.pump(27);
    }

    // A field that marks its emptied line with U+200B is still the same field when focus returns.
    void testEmptiedLineMarkKeepsCommit() {
        realMode = ngosen::Mode::Sen;
        FakeLoop      loop;
        FakeResources resources;
        auto          owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("ibus", true, "google-chrome.desktop"), ngosen::test::AppQuirks{.marksEmptiedLine = true});
        auto*         app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        app->type('a');
        loop.pump(100);
        app->type('a');
        loop.pump(12);
        app->leaveFocus(3);
        loop.pump(200);
        std::string shown = app->text();
        for (const std::string mark = "\u200b"; shown.find(mark) != std::string::npos;)
            shown.erase(shown.find(mark), mark.size());
        check(shown == "â", "a field that marks its emptied line keeps the word across a bounce", app->text());
    }

    // Keys typed while the copy is briefly missing stay with the field.
    void testKeyWhileCopyMissing() {
        realMode = ngosen::Mode::Sen;
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("ibus", true), ngosen::test::AppQuirks{});
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        typeUntilCopyWait(*app, loop, CopyAfterReplay::Missing);
        app->type('n');
        app->reportNoText(true);
        app->type('m');
        loop.pump(5);
        app->reportNoText(false);
        app->unfreeze();
        state.surroundingUpdated();
        loop.pump(400);
        check(app->text() == "go go đâu đnm", "keys typed while the copy is briefly missing are kept", app->text());
    }

    // A stale copy before the right one does not end the wait.
    void testStaleCopyBeforeRightOne() {
        realMode = ngosen::Mode::Sen;
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("ibus", true), ngosen::test::AppQuirks{});
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        typeUntilCopyWait(*app, loop, CopyAfterReplay::Missing);
        app->reportNoText(false);
        app->freeze("go go d", 7);
        state.surroundingUpdated();
        loop.pump(10);
        app->unfreeze();
        state.surroundingUpdated();
        loop.pump(400);
        check(app->text() == "go go đâu đ", "a stale copy before the right one does not end the wait", app->text());
    }

    // A stale copy of the same field while keys arrive is not another field.
    void testKeyAfterStaleCopy() {
        realMode = ngosen::Mode::Sen;
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("ibus", true), ngosen::test::AppQuirks{});
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        typeUntilCopyWait(*app, loop, CopyAfterReplay::Missing);
        app->type('n');
        app->reportNoText(false);
        app->freeze("go go d", 7);
        state.surroundingUpdated();
        app->type('m');
        loop.pump(5);
        app->unfreeze();
        state.surroundingUpdated();
        loop.pump(400);
        check(app->text() == "go go đâu đnm", "a stale copy of the same field keeps the keys typed meanwhile", app->text());
    }

    // A Backspace while the copy is missing erases the key typed just before it.
    void testBackspaceErasesKeyWhileCopyMissing() {
        realMode = ngosen::Mode::Sen;
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("ibus", true), ngosen::test::AppQuirks{});
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        typeUntilCopyWait(*app, loop, CopyAfterReplay::Missing);
        app->reportNoText(true);
        app->type('n');
        app->type(ngosen::key::BackSpace);
        loop.pump(400);
        check(app->text().find('n') == std::string::npos, "a Backspace while the copy is missing erases the key before it", app->text());
    }

    // A stale report after a focus bounce does not drop the commit for the emptied field.
    void testStaleReportAfterBounceKeepsCommit() {
        realMode = ngosen::Mode::Sen;
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("ibus", true, "google-chrome.desktop"), ngosen::test::AppQuirks{});
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        app->type('a');
        loop.pump(100);
        app->type('a');
        loop.pump(12);
        app->freeze("a", 1);
        app->leaveFocus(3);
        loop.pump(5);
        app->unfreeze();
        state.surroundingUpdated();
        loop.pump(200);
        check(app->text() == "â", "a stale report after a bounce keeps the commit", app->text());
    }

    ngosen::TypingState* missingCopyState(FakeLoop& loop, FakeResources& resources, ngosen::test::FakeApp*& app, std::unique_ptr<ngosen::TypingState>& state) {
        realMode   = ngosen::Mode::Sen;
        auto owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("ibus", true), ngosen::test::AppQuirks{});
        app        = owned.get();
        state      = std::make_unique<ngosen::TypingState>(&resources, std::move(owned));
        app->attach(state.get());
        typeUntilCopyWait(*app, loop, CopyAfterReplay::Missing);
        return state.get();
    }

    // Keys held while the copy is missing stay out of a field the user clicked.
    void testHeldKeysSkipClickedField() {
        FakeLoop                             loop;
        FakeResources                        resources;
        ngosen::test::FakeApp*               app = nullptr;
        std::unique_ptr<ngosen::TypingState> state;
        missingCopyState(loop, resources, app, state);
        app->reportNoText(true);
        app->type('n');
        g_mouse_clicked.store(true);
        loop.pump(400);
        g_mouse_clicked.store(false);
        check(app->text().find('n') == std::string::npos, "keys held while the copy is missing skip a clicked field", app->text());
    }

    // A key typed after a silent switch reaches the new field even when it reports late.
    void testKeyReachesFieldReportingLate() {
        FakeLoop                             loop;
        FakeResources                        resources;
        ngosen::test::FakeApp*               app = nullptr;
        std::unique_ptr<ngosen::TypingState> state;
        missingCopyState(loop, resources, app, state);
        app->reportNoText(true);
        app->type('m');
        loop.pump(30);
        app->reportNoText(false);
        app->unfreeze();
        app->pageShowsCell("other");
        loop.pump(400);
        check(app->text() == "otherm", "a key after a silent switch reaches a field that reports late", app->text());
    }

    // A Backspace held after a field action does not take that action back.
    void testBackspaceKeepsHeldFieldAction() {
        FakeLoop                             loop;
        FakeResources                        resources;
        ngosen::test::FakeApp*               app = nullptr;
        std::unique_ptr<ngosen::TypingState> state;
        missingCopyState(loop, resources, app, state);
        app->reportNoText(true);
        app->type('n');
        app->type(ngosen::key::Left);
        app->type(ngosen::key::BackSpace);
        loop.pump(5);
        app->reportNoText(false);
        app->unfreeze();
        state->surroundingUpdated();
        loop.pump(400);
        check(app->text() == "go go đâu n", "a Backspace after a held field action keeps that action", app->text());
    }

    // A field showing a selection is not the emptied field lagging.
    void testSelectionIsNotStaleCopy() {
        realMode = ngosen::Mode::Sen;
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("ibus", true, "google-chrome.desktop"), ngosen::test::AppQuirks{});
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        app->type('a');
        loop.pump(100);
        app->type('a');
        loop.pump(12);
        app->focusNewFieldWith("a", 3);
        loop.pump(4);
        app->select(0, 1);
        loop.pump(200);
        check(app->text() == "a", "a selected letter in another field is not the emptied field", app->text());
    }

    // A Backspace after a held letter takes the letter back, so Backspace Removes Tone keeps the vowel.
    void testBackspaceTakesBackHeldToneKey() {
        FakeLoop                             loop;
        FakeResources                        resources;
        ngosen::test::FakeApp*               app = nullptr;
        std::unique_ptr<ngosen::TypingState> state;
        resources.mutableOptions().backspaceRemovesTone = true;
        missingCopyState(loop, resources, app, state);
        app->reportNoText(true);
        for (char c : std::string("aas"))
            app->type(c);
        app->type(ngosen::key::BackSpace);
        loop.pump(5);
        app->reportNoText(false);
        app->unfreeze();
        state->surroundingUpdated();
        loop.pump(400);
        check(app->text() == "go go đâu đâ", "a Backspace takes back a held tone key", app->text());
    }

    void testMissingReportAfterReplay() {
        using Action = CopyAfterReplay;
        for (const auto action : {Action::Recover, Action::Passed, Action::PassedWord, Action::Missing, Action::SilentMove, Action::Backspace, Action::Stale, Action::OtherWord,
                                  Action::OtherMissing, Action::OtherBackspace, Action::Move, Action::Select, Action::Leave, Action::OtherField, Action::Earlier}) {
            realMode = ngosen::Mode::Sen;
            FakeLoop      loop;
            FakeResources resources;
            Field         field  = makeField("ibus", true);
            field.relayedByShell = action == Action::Recover;

            const bool silentMove                           = action == Action::SilentMove || action == Action::Backspace;
            resources.mutableOptions().backspaceRemovesTone = action == Action::Backspace;

            auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, field, ngosen::test::AppQuirks{.hidesCursorMoves = silentMove});
            auto*               app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            typeUntilCopyWait(*app, loop, action);
            const auto sent  = app->sent();
            const bool other = action == Action::OtherMissing || action == Action::OtherWord || action == Action::OtherBackspace;
            if (other)
                app->type('n');
            app->reportNoText(action == Action::Missing || silentMove || action == Action::OtherMissing);
            if (action != Action::Stale)
                app->unfreeze();
            if (action == Action::Recover || action == Action::Passed || action == Action::PassedWord) {
                if (action == Action::Passed)
                    loop.pump(12);
                state.surroundingUpdated();
                loop.pump(66);
                for (char c : std::string("aau")) {
                    app->type(c);
                    loop.pump(88);
                }
                loop.pump(400);
                const auto expected = action == Action::PassedWord ? "go go đâu go đâu" : "go go đâu đâu";
                check(app->text() == expected, "the copy comes back with all letters after the last commit", app->text());
                continue;
            }
            if (silentMove || action == Action::Move)
                app->moveCursor(3);
            else if (action == Action::Select)
                app->select(3, 10);
            else if (action == Action::Leave || action == Action::OtherField) {
                app->type('n');
                if (action == Action::Leave)
                    app->leaveFocus(3);
                else {
                    app->focusNewFieldWith("z", 3);
                    loop.pump(30);
                    app->type('m');
                }
            } else if (action == Action::Earlier)
                app->moveCursor(5);
            else if (other) {
                app->pageShowsCell("other");
                loop.pump(35);
                app->type(action == Action::OtherBackspace ? ngosen::key::BackSpace : 'm');
            } else if (action == Action::Stale)
                state.surroundingUpdated();
            if (action == Action::Backspace)
                app->type(ngosen::key::BackSpace);
            loop.pump(400);
            check(app->sent().forwardedBackSpaces == sent.forwardedBackSpaces && app->sent().surroundingDeletes == sent.surroundingDeletes,
                  "an unconfirmed target gets no deletion", app->text());
            if (action == Action::Leave)
                check(app->text() == "go go đâu ddn", "a return to the same field keeps both keys without deleting", app->text());
            else if (action == Action::OtherField)
                check(app->text() == "zm", "another field receives only its own key", app->text());
            else if (other)
                check(app->text() == (action == Action::OtherBackspace ? "othe" : "otherm"), "another cell on the same context receives only its own key", app->text());
            else if (action == Action::Earlier)
                check(app->text() == "đâu d go go đâu d", "an earlier identical tail gets neither an edit nor a replay", app->text());
            else
                check(app->text() == "go go đâu d", "an unconfirmed target receives no held keys", app->text());
        }
    }

    // Focus moved inside the context to a field with no surrounding text while waiting for the copy.
    void testCopyWaitEndsOnInvalidReport() {
        realMode = ngosen::Mode::Sen;
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<FakeHost>(loop, makeField("wayland", true));
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        const std::string   typed = "tie";
        for (size_t i = 0; i < typed.size(); ++i) {
            press(state, static_cast<uint32_t>(typed[i]));
            host->setSurrounding(typed.substr(0, i + 1), static_cast<unsigned int>(i + 1));
            state.surroundingUpdated();
            loop.pump(100);
        }
        ngosen::test::captureLog(true);
        // A copy one letter behind, as a lagging app reports.
        host->setSurrounding("ti", 2);
        state.surroundingUpdated();
        press(state, 'e');
        host->forgetSurrounding();
        state.surroundingUpdated();
        loop.pump(400);
        check(host->commits() == std::vector<std::string>{"e"}, "a field that stops reporting gets no replacement",
              join(host->commits()) + " | " + join(ngosen::test::capturedLog()));
        ngosen::test::captureLog(false);
    }

    // Firefox reports most edits unasked and misses a few; its copy for the deletion is then as old as
    // mutter's, so counting on it takes one letter too many. Qt, which rarely reports, needs that count.
    void testAnsweringAppGetsPlainCount() {
        Field field   = surroundingOnlyField();
        field.program = "gnome-shell";
        ngosen::test::AppQuirks firefox{.repeatsOldTextAfterDelete = true, .emptyCommitsBeforeReport = 1, .ignoresRequestsOnEdits = {9}};
        FakeResources           resources;
        const auto              keys = keysOf("bef owr bef owr vieetj tieesng ");
        const auto              run  = ngosen::test::typeInAppTraced(resources, field, firefox, keys, std::vector<int>(keys.size(), 150));
        check(run.text == "bè ở bè ở việt tiếng ", "an app that mostly answers keeps its letters when it misses one report", run.text);

        // On a fresh page the misses can come before there are many answers to weigh them against.
        firefox.ignoresRequestsOnEdits = {2, 3};
        firefox.reportsOnFocus         = true;
        FakeResources early;
        const auto    earlyRun = ngosen::test::typeInAppTraced(early, field, firefox, keys, std::vector<int>(keys.size(), 150));
        check(earlyRun.text == "bè ở bè ở việt tiếng ", "an app that answered once keeps its letters when it misses the next reports", earlyRun.text);

        // CodeMirror in Firefox hardly answers, but it reported its empty field, which Qt does not do.
        ngosen::test::AppQuirks silent{.repeatsOldTextAfterDelete = true, .emptyCommitsBeforeReport = 9, .reportsOnFocus = true};
        FakeResources           silentResources;
        const auto              silentKeys = keysOf("bef owr tieesng ");
        const auto              silentRun  = ngosen::test::typeInAppTraced(silentResources, field, silent, silentKeys, std::vector<int>(silentKeys.size(), 150));
        check(silentRun.text == "bè ở tiếng ", "an app that reported its empty field keeps its letters without answering", silentRun.text);

        // Qt answers now and then too, but it applies the bytes to its real text.
        ngosen::test::AppQuirks qt{
            .dropsForwardedKeys = true, .reportsTextOnceFilled = true, .convertsDeleteOnReportedCopy = true, .reportsNothingAfterDelete = true, .reportsOnEdit = 1};
        FakeResources qtResources;
        Field         qtField   = surroundingOnlyField();
        qtField.preeditFallback = true;
        const auto qtKeys       = keysOf("bef bef tieesng ");
        const auto qtRun        = ngosen::test::typeInAppTraced(qtResources, qtField, qt, qtKeys, std::vector<int>(qtKeys.size(), 500));
        check(qtRun.text == "bè bè tiếng ", "an app that rarely answers keeps the count for its real text", qtRun.text);
    }

    // Backspaces reach Firefox on Plasma after the commit often enough to eat the new letter when typing fast.
    void testFirefoxOnPlasmaDeletesThroughSurrounding() {
        const Field             field = makeField("wayland", true, "firefox");
        ngosen::test::AppQuirks firefox{.repeatsOldTextAfterDelete = true, .emptyCommitsBeforeReport = 1};
        FakeResources           resources;
        const auto              keys = keysOf("tieengs vieetj nguwx ");
        const auto              run  = ngosen::test::typeInAppTraced(resources, field, firefox, keys, std::vector<int>(keys.size(), 8));
        check(run.text == "tiếng việt ngữ ", "firefox on plasma: the words come out right when typing fast", run.text);
        check(run.sent.surroundingDeletes > 0 && run.sent.forwardedBackSpaces == 0, "firefox on plasma: no backspaces",
              std::to_string(run.sent.surroundingDeletes) + " " + std::to_string(run.sent.forwardedBackSpaces));

        // CodeMirror and Ace in Firefox answer only on the next key, so waiting for them only adds delay.
        ngosen::test::AppQuirks silent{.repeatsOldTextAfterDelete = true, .keysBeforeNewReport = 3, .emptyCommitsBeforeReport = 9};
        FakeResources           silentResources;
        ngosen::test::captureLog(true);
        const auto silentRun   = ngosen::test::typeInAppTraced(silentResources, field, silent, keys, std::vector<int>(keys.size(), 150));
        const auto silentLines = ngosen::test::capturedLog();
        ngosen::test::captureLog(false);
        check(silentRun.text == "tiếng việt ngữ ", "firefox on plasma: a field that does not answer still types right", silentRun.text);
        check(countHaving(silentLines, "Copy of the text still short") <= 1, "firefox on plasma: a field that does not answer stops holding keys", join(silentLines));
    }

    // A busy shell can keep a turn open for longer than the hold, and an empty commit would replace the edit's.
    void testLongTurnKeepsTheEdit() {
        Field field   = surroundingOnlyField();
        field.program = "gnome-shell";
        FakeResources           resources;
        ngosen::test::AppQuirks shell{.dropsForwardedKeys = true, .convertsDeleteOnReportedCopy = true, .keepsLastEditPerTurn = true, .turnMs = 45};
        const auto              keys = keysOf("vieetj nam ");
        const auto              run  = ngosen::test::typeInAppTraced(resources, field, shell, keys, std::vector<int>(keys.size(), 200));
        check(run.text == "việt nam ", "a long turn: asking for a report keeps the edit", run.text);

        // A key replayed while that turn is open would replace the edit's commit too.
        FakeResources fastResources;
        shell.turnMs    = 25;
        const auto fast = ngosen::test::typeInAppTraced(fastResources, field, shell, keys, std::vector<int>(keys.size(), 40));
        check(fast.text == "việt nam ", "a long turn: a replayed key waits for the edit to come out", fast.text);
    }

    // GNOME Shell sends a deletion and its commit in separate turns, so a typed Backspace can land between them.
    void testBackspaceBetweenSplitEdits() {
        Field field           = makeField("ibus", true, "firefox_firefox.desktop");
        field.reportedProgram = "gnome-shell";
        field.appNameCurrent  = true;
        FakeResources           resources;
        ngosen::test::AppQuirks firefox{.reportDelayMs = 70, .backspacesSkipLag = true, .reportsTextAtChange = true, .keepsLastEditPerTurn = true, .turnMs = 3};
        auto                    keys = keysOf("nam tieesng<<ng ");
        std::replace(keys.begin(), keys.end(), static_cast<uint32_t>('<'), static_cast<uint32_t>(ngosen::key::BackSpace));
        const auto run = ngosen::test::typeInAppTraced(resources, field, firefox, keys, std::vector<int>(keys.size(), 60));
        check(run.text == "nam tiếng ", "split edit on GNOME: a Backspace typed between the deletion and the commit follows the commit", run.text);

        // Two held Backspaces: a key typed when the first goes out must not pass the keys after the second.
        FakeResources slowResources;
        firefox.reportDelayMs = 90;
        const auto slow       = ngosen::test::typeInAppTraced(slowResources, field, firefox, keys, std::vector<int>(keys.size(), 60));
        check(slow.text == "nam tiếng ", "split edit on GNOME: a key typed while a replayed Backspace is held waits behind the keys before it", slow.text);

        // GNOME Shell drops a key forwarded while the user holds that key down.
        FakeResources heldResources;
        firefox.reportDelayMs         = 120;
        firefox.keyHoldMs             = 30;
        firefox.dropsForwardedHeldKey = true;
        const auto held               = ngosen::test::typeInAppTraced(heldResources, field, firefox, keys, std::vector<int>(keys.size(), 100));
        check(held.text == "nam tiếng ", "split edit on GNOME: a held Backspace waits for the next Backspace to come up", held.text);
    }

    // After two waits that ran out, the short wait is still long enough for GNOME Shell to pass the backspaces on first.
    void testShortWaitOverGnome() {
        Field field           = makeField("ibus", true, "firefox_firefox.desktop");
        field.reportedProgram = "gnome-shell";
        field.appNameCurrent  = true;
        FakeResources           resources;
        ngosen::test::AppQuirks firefox{
            .reportDelayMs = 70, .staleReport = true, .backspaceLagMs = 60, .backspacesSkipLag = true, .reportsTextAtChange = true, .keepsLastEditPerTurn = true, .turnMs = 3};
        auto keys = keysOf("nam tieesng<<ng nam tieesng<<ng nam tieesng<<ng ");
        std::replace(keys.begin(), keys.end(), static_cast<uint32_t>('<'), static_cast<uint32_t>(ngosen::key::BackSpace));
        const auto run = ngosen::test::typeInAppTraced(resources, field, firefox, keys, std::vector<int>(keys.size(), 70));
        check(run.text == "nam tiếng nam tiếng nam tiếng ", "GNOME: a late backspace is not overtaken once the waits get short", run.text);
    }

    // The cursor moving over our own edit is not a click, so the word goes on.
    void testCursorMovesBeforeEditText() {
        realMode = ngosen::Mode::Sen;
        FakeResources           resources;
        ngosen::test::AppQuirks slate{.movesCursorBeforeText = true, .textAfterCursor = "chào"};
        const auto              keys = keysOf("nguwx ");
        const auto              run  = ngosen::test::typeInAppTraced(resources, makeField("wayland", true, "firefox"), slate, keys, std::vector<int>(keys.size(), 150));
        check(run.text == "ngữ chào", "cursor shown over the edit first: the word keeps its tone", run.text);

        // A deletion longer than one letter steps the cursor back further than a caret settling.
        FakeResources longResources;
        const auto    longKeys = keysOf("nguoiwf ");
        const auto    longRun  = ngosen::test::typeInAppTraced(longResources, makeField("wayland", true, "firefox"), slate, longKeys, std::vector<int>(longKeys.size(), 150));
        check(longRun.text == "người chào", "cursor shown over a longer edit first: the word keeps its tone", longRun.text);

        // CKEditor shows the deletion before the cursor comes back from past the commit.
        FakeResources           ckResources;
        ngosen::test::AppQuirks ckeditor     = slate;
        ckeditor.showsDeletionWithCursorPast = true;
        const auto ckRun = ngosen::test::typeInAppTraced(ckResources, makeField("wayland", true, "firefox"), ckeditor, keys, std::vector<int>(keys.size(), 150));
        check(ckRun.text == "ngữ chào", "deletion shown with the cursor past the commit: the word keeps its tone", ckRun.text);
    }

    // On a busy page Firefox can move its cursor over a commit before it takes the deletion ahead of it,
    // and a deletion from there would take what follows the word.
    void testCursorPastOnBusyPage() {
        Field field   = surroundingOnlyField();
        field.program = "gnome-shell";
        ngosen::test::AppQuirks busy{
            .dropsForwardedKeys = true, .convertsDeleteOnReportedCopy = true, .keepsLastEditPerTurn = true, .turnMs = 3, .appliesDeletionAfterMs = 60, .textAfterCursor = "chào"};
        const auto    keys = keysOf("nguwx nguwx ");
        FakeResources resources;
        ngosen::test::captureLog(true);
        const auto run   = ngosen::test::typeInAppTraced(resources, field, busy, keys, std::vector<int>(keys.size(), 150));
        const auto lines = ngosen::test::capturedLog();
        ngosen::test::captureLog(false);
        // The key after the edit that left the cursor past goes in as typed, and the next word waits longer.
        check(run.text == "ngưx ngữ chào", "busy page: no deletion from a cursor past the commit", run.text);
        check(countHaving(lines, "past the last commit; wait longer") == 1, "busy page: the cursor past the commit is seen", join(lines));
        check(countHaving(lines, "the app's cursor is past its last commit") == 1, "busy page: one key goes in as typed", join(lines));

        // A key typed during the edit's wait comes back in the replay, which must not delete either.
        std::vector<int> gaps(keys.size(), 150);
        gaps[3] = 15;
        FakeResources replayResources;
        const auto    replayRun = ngosen::test::typeInAppTraced(replayResources, field, busy, keys, gaps);
        check(replayRun.text == "ngưx ngữ chào", "busy page: no deletion from a cursor past the commit in a replay", replayRun.text);

        // Backspace taking the tone mark off deletes too, so it goes to the app instead.
        FakeResources toneResources;
        toneResources.mutableOptions().backspaceRemovesTone = true;
        const std::vector<uint32_t> toneKeys                = {'l', 'a', 's', ngosen::key::BackSpace, ' '};
        const auto                  toneRun                 = ngosen::test::typeInAppTraced(toneResources, field, busy, toneKeys, std::vector<int>(toneKeys.size(), 150));
        check(toneRun.text == "l chào", "busy page: Backspace on a cursor past the commit goes to the app", toneRun.text);

        // Text replayed after the edit is a commit that moves the cursor back, so the next word edits again.
        const auto       rollKeys = keysOf("as as");
        std::vector<int> rollGaps(rollKeys.size(), 150);
        rollGaps[1] = rollGaps[2] = 15;
        FakeResources rollResources;
        const auto    rollRun = ngosen::test::typeInAppTraced(rollResources, field, busy, rollKeys, rollGaps);
        check(rollRun.text == "á áchào", "busy page: replayed text after a cursor past the commit", rollRun.text);
        ngosen::test::AppQuirks locked = busy;
        locked.locksOn                 = true;
        FakeResources lockedResources;
        const auto    lockedRun = ngosen::test::typeInAppTraced(lockedResources, field, locked, rollKeys, rollGaps);
        check(lockedRun.text == "á áchào", "busy page, locks on: replayed text after a cursor past the commit", lockedRun.text);

        // An Enter forwarded from the replay ends the word as typed, without the macro's deletion.
        Field forwarding                  = makeField("ibus", true);
        forwarding.program                = "gnome-shell";
        ngosen::test::AppQuirks enterBusy = busy;
        enterBusy.dropsForwardedKeys      = false;
        enterBusy.showsEnter              = true;
        enterBusy.textAfterCursor         = "á chào";
        FakeResources enterResources;
        enterResources.setMacros({{"á", "hello"}});
        const std::vector<uint32_t> enterKeys = {'a', 's', ngosen::key::Return};
        const auto                  enterRun  = ngosen::test::typeInAppTraced(enterResources, forwarding, enterBusy, enterKeys, {150, 15, 150});
        check(enterRun.text == "á\ná chào", "busy page: a replayed Enter after a cursor past the commit", enterRun.text);
        // Firefox has backspaces erase the word instead, before the Enter.
        Field enterFirefox           = forwarding;
        enterFirefox.program         = "firefox_firefox.desktop";
        enterFirefox.reportedProgram = "gnome-shell";
        FakeResources macroResources;
        macroResources.setMacros({{"á", "hello"}});
        const auto macroRun = ngosen::test::typeInAppTraced(macroResources, enterFirefox, enterBusy, enterKeys, {150, 15, 150});
        check(macroRun.text == "hello\ná chào", "busy page: Firefox takes the macro before a replayed Enter", macroRun.text);

        // A key outside the word can start an edit of its own, so it goes to the app too.
        FakeResources spaceResources;
        spaceResources.mutableOptions().doubleSpaceToPeriod = true;
        spaceResources.setMacros({{"e", "xem"}});
        const std::vector<uint32_t> spaceKeys = {'e', ' ', ' '};
        const auto                  spaceRun  = ngosen::test::typeInAppTraced(spaceResources, field, busy, spaceKeys, std::vector<int>(spaceKeys.size(), 150));
        check(spaceRun.text == "xem  chào", "busy page: a doubled space after a cursor past the commit", spaceRun.text);
    }

    // How late the app shows typed letters says how long to keep the commit behind the deletion.
    void testSplitWaitFollowsEchoes() {
        Field field   = surroundingOnlyField();
        field.program = "gnome-shell";
        ngosen::test::AppQuirks busy{
            .dropsForwardedKeys = true, .convertsDeleteOnReportedCopy = true, .keepsLastEditPerTurn = true, .turnMs = 3, .appliesDeletionAfterMs = 50, .textAfterCursor = "chào"};
        busy.reportDelayMs = 30;
        const auto    keys = keysOf("nguwx nguwx ");
        FakeResources busyResources;
        const auto    busyRun = ngosen::test::typeInAppTraced(busyResources, field, busy, keys, std::vector<int>(keys.size(), 150));
        check(busyRun.text == "ngữ ngữ chào", "busy page: the commit waits until the deletion is in", busyRun.text);

        // Letters typed faster than the page shows them must not take the report of the one before.
        ngosen::test::AppQuirks rolled = busy;
        rolled.appliesDeletionAfterMs  = 25;
        const auto    rollKeys         = keysOf("nguwx ");
        FakeResources rollResources;
        const auto    rollRun = ngosen::test::typeInAppTraced(rollResources, field, rolled, rollKeys, {20, 20, 150, 150, 150, 150});
        check(rollRun.text == "ngữ chào", "busy page, letters rolled over: the commit still waits for the deletion", rollRun.text);

        ngosen::test::AppQuirks idle = busy;
        idle.reportDelayMs           = 0;
        idle.appliesDeletionAfterMs  = 0;
        FakeResources idleResources;
        ngosen::test::captureLog(true);
        const auto idleRun   = ngosen::test::typeInAppTraced(idleResources, field, idle, keys, std::vector<int>(keys.size(), 150));
        const auto idleLines = ngosen::test::capturedLog();
        ngosen::test::captureLog(false);
        check(idleRun.text == "ngữ ngữ chào", "idle page: the words come out right", idleRun.text);
        // An edit's own report is no echo: it would stretch the next wait.
        check(countHaving(idleLines, "ended=committed after 8 ms") == 4, "idle page: every commit follows its deletion at the shortest wait", join(idleLines));

        busy.locksOn = true;
        idle.locksOn = true;
        FakeResources busyLocked;
        const auto    busyLockedRun = ngosen::test::typeInAppTraced(busyLocked, field, busy, keys, std::vector<int>(keys.size(), 150));
        check(busyLockedRun.text == "ngữ ngữ chào", "busy page, locks on: the commit waits until the deletion is in", busyLockedRun.text);
        FakeResources idleLocked;
        ngosen::test::captureLog(true);
        (void)ngosen::test::typeInAppTraced(idleLocked, field, idle, keys, std::vector<int>(keys.size(), 150));
        const auto lockedLines = ngosen::test::capturedLog();
        ngosen::test::captureLog(false);
        check(countHaving(lockedLines, "ended=committed after 8 ms") == 4, "idle page, locks on: every commit follows its deletion at the shortest wait", join(lockedLines));
    }

    // A busy Firefox page reports the cursor over a commit before its text, so a key let out on that report
    // lands before the commit shows and leaves the cursor past it.
    void testKeyWaitsForCommitText() {
        Field field   = surroundingOnlyField();
        field.program = "gnome-shell";
        ngosen::test::AppQuirks busy{
            .dropsForwardedKeys = true, .convertsDeleteOnReportedCopy = true, .keepsLastEditPerTurn = true, .turnMs = 3, .showsCommitAfterMs = 40, .textAfterCursor = " nữa"};
        const auto    keys = keysOf("vieetj");
        FakeResources resources;
        const auto    run = ngosen::test::typeInAppTraced(resources, field, busy, keys, {140, 140, 140, 15, 140, 140});
        check(run.text == "việt nữa", "busy page: a key typed right after a commit waits for its text", run.text);

        // A key typed while a replayed letter is still to show waits for it too.
        FakeResources replayResources;
        const auto    replay = ngosen::test::typeInAppTraced(replayResources, field, busy, keysOf("tooi "), {140, 140, 22, 48, 140});
        check(replay.text == "tôi  nữa", "busy page: a key after a replayed letter lands after it", replay.text);

        // A field that shows the old text until a typed key gives no sign of a half-done edit, so its keys
        // are let out as before.
        ngosen::test::AppQuirks oldText{.dropsForwardedKeys = true, .convertsDeleteOnReportedCopy = true, .repeatsOldTextAfterDelete = true};
        oldText.emptyCommitsBeforeReport = 9;
        oldText.keepsLastEditPerTurn     = true;
        oldText.turnMs                   = 3;
        oldText.textAfterCursor          = " nữa";
        FakeResources oldResources;
        const auto    old = ngosen::test::typeInAppTraced(oldResources, field, oldText, keys, {140, 140, 140, 64, 16, 140});
        check(old.text == "việt nữa", "old text until a key: the replayed keys keep their order", old.text);
    }

    // Firefox's cursor stays past the real one after a deletion and a commit in one turn, so the next
    // deletion would take what follows the word.
    void testEditBeforeOtherText() {
        Field field   = surroundingOnlyField();
        field.program = "gnome-shell";
        FakeResources           resources;
        ngosen::test::AppQuirks firefox{
            .dropsForwardedKeys = true, .convertsDeleteOnReportedCopy = true, .keepsLastEditPerTurn = true, .turnMs = 3, .cursorStaysPastEdit = true, .textAfterCursor = "chào"};
        const auto keys = keysOf("nguwx ");
        const auto run  = ngosen::test::typeInAppTraced(resources, field, firefox, keys, std::vector<int>(keys.size(), 150));
        check(run.text == "ngữ chào", "text after the cursor: the deletion and the commit go apart", run.text);

        // Firefox named by GNOME Shell gets them apart while it takes no backspaces.
        Field named           = surroundingOnlyField();
        named.program         = "firefox_firefox.desktop";
        named.reportedProgram = "gnome-shell";
        named.appNameCurrent  = true;
        FakeResources namedResources;
        ngosen::test::captureLog(true);
        const auto namedRun   = ngosen::test::typeInAppTraced(namedResources, named, firefox, keys, std::vector<int>(keys.size(), 150));
        const auto namedLines = ngosen::test::capturedLog();
        ngosen::test::captureLog(false);
        check(namedRun.text == "ngữ chào", "text after the cursor in named Firefox: the word types right", namedRun.text);
        check(countHaving(namedLines, "Join the deletion and the commit") == 0, "text after the cursor in named Firefox: the edits go apart", join(namedLines));

        // With backspaces to erase past its cursor, Firefox takes them in one turn too.
        Field forwarding                = named;
        forwarding.sendsNoKeys          = false;
        ngosen::test::AppQuirks reports = firefox;
        reports.dropsForwardedKeys      = false;
        reports.reportsCursorPastEdit   = true;
        for (const bool locks : {false, true}) {
            reports.locksOn     = locks;
            const auto    twice = keysOf("nguwxs tieengs ");
            FakeResources joinedResources;
            ngosen::test::captureLog(true);
            const auto joinedRun   = ngosen::test::typeInAppTraced(joinedResources, forwarding, reports, twice, std::vector<int>(twice.size(), 150));
            const auto joinedLines = ngosen::test::capturedLog();
            ngosen::test::captureLog(false);
            const std::string name = std::string("text after the cursor in Firefox that takes backspaces") + (locks ? ", locks on" : "");
            check(joinedRun.text == "ngứ tiếng chào", name + ": the words type right", joinedRun.text);
            check(countHaving(joinedLines, "Join the deletion and the commit") >= 2, name + ": the edits go out joined", join(joinedLines));
            check(countHaving(joinedLines, "Path changed to backspaces") >= 1, name + ": an edit past the cursor uses backspaces", join(joinedLines));
            check(countHaving(joinedLines, "method=forwarded backspaces wait=copy") == 0, name + ": no wait for a copy that stays wrong", join(joinedLines));
        }

        FakeResources markResources;
        markResources.mutableOptions().backspaceRemovesTone = true;
        reports.locksOn                                     = false;
        const std::vector<uint32_t> markKeys                = {'l', 'a', 's', ngosen::key::BackSpace, ' '};
        const auto                  markRun                 = ngosen::test::typeInAppTraced(markResources, forwarding, reports, markKeys, std::vector<int>(markKeys.size(), 150));
        check(markRun.text == "la chào", "text after the cursor in Firefox that takes backspaces: Backspace removes the tone mark", markRun.text);

        ngosen::test::AppQuirks sameWord = reports;
        sameWord.textAfterCursor         = " ngư dân";
        const auto    sameKeys           = keysOf("nguwx");
        FakeResources sameResources;
        const auto    sameRun = ngosen::test::typeInAppTraced(sameResources, forwarding, sameWord, sameKeys, std::vector<int>(sameKeys.size(), 150));
        check(sameRun.text == "ngữ ngư dân", "the same word after the cursor in Firefox: the tone still lands", sameRun.text);

        // A letter typed after the cursor went past can still be on its way when the tone comes.
        ngosen::test::AppQuirks late = reports;
        late.showsCommitAfterMs      = 40;
        late.textAfterCursor         = "a chào";
        const auto    lateKeys       = keysOf("nguwas");
        FakeResources lateResources;
        const auto    lateRun = ngosen::test::typeInAppTraced(lateResources, forwarding, late, lateKeys, std::vector<int>(lateKeys.size(), 40));
        check(lateRun.text == "ngứaa chào", "a slow page in Firefox: the tone waits for the letter before it", lateRun.text);

        ngosen::test::AppQuirks sameLetter = late;
        sameLetter.textAfterCursor         = "ư chào";
        const auto    sameLetterKeys       = keysOf("nguwx");
        FakeResources sameLetterResources;
        const auto    sameLetterRun = ngosen::test::typeInAppTraced(sameLetterResources, forwarding, sameLetter, sameLetterKeys, {150, 150, 150, 40, 500});
        check(sameLetterRun.text == "ngữư chào", "the same letter after the cursor in Firefox: the tone waits for the commit", sameLetterRun.text);

        // A cursor as far past as the whole commit is no sign when the commit is longer than the deletion.
        ngosen::test::AppQuirks longer = reports;
        longer.textAfterCursor         = "oán chào";
        const auto    longerKeys       = keysOf("ofsaf");
        FakeResources longerResources;
        const auto    longerRun = ngosen::test::typeInAppTraced(longerResources, forwarding, longer, longerKeys, std::vector<int>(longerKeys.size(), 150));
        check(longerRun.text == "oàoán chào", "a longer commit in Firefox: the text after the cursor stays", longerRun.text);

        // A Backspace pressed while an edit is held apart would be lost, so a cursor left past must not lengthen that.
        const std::vector<uint32_t> heldKeys = {'h', 'o', 'f', 's', 'a', ngosen::key::BackSpace};
        FakeResources               heldResources;
        heldResources.mutableOptions().backspaceRemovesTone = true;
        const auto heldRun                                  = ngosen::test::typeInAppTraced(heldResources, forwarding, reports, heldKeys, {150, 60, 60, 60, 60, 500});
        check(heldRun.text == "hoachào", "a cursor left past in Firefox: the next Backspace still removes the tone", heldRun.text);

        // Other apps take the two in one turn, so the word shows no gap.
        ngosen::test::AppQuirks chromium = firefox;
        chromium.cursorStaysPastEdit     = false;
        Field other                      = named;
        other.program                    = "chromium_chromium.desktop";
        FakeResources otherResources;
        ngosen::test::captureLog(true);
        const auto otherRun   = ngosen::test::typeInAppTraced(otherResources, other, chromium, keys, std::vector<int>(keys.size(), 150));
        const auto otherLines = ngosen::test::capturedLog();
        ngosen::test::captureLog(false);
        check(otherRun.text == "ngữ chào", "text after the cursor in Chromium: the word types right", otherRun.text);
        check(countHaving(otherLines, "Join the deletion and the commit") == 2, "text after the cursor in Chromium: both edits go out joined", join(otherLines));

        // Right after a focus change the name may still be the last app's.
        other.appNameCurrent = false;
        FakeResources staleResources;
        ngosen::test::captureLog(true);
        ngosen::test::typeInAppTraced(staleResources, other, chromium, keys, std::vector<int>(keys.size(), 150));
        const auto staleLines = ngosen::test::capturedLog();
        ngosen::test::captureLog(false);
        check(countHaving(staleLines, "Join the deletion and the commit") == 0, "a name that may be stale: the edits go apart", join(staleLines));

        // GTK asks for a new copy only when a commit arrives, so a wait for the copy has to send one.
        ngosen::test::AppQuirks quiet{.dropsForwardedKeys           = true,
                                      .convertsDeleteOnReportedCopy = true,
                                      .repeatsOldTextAfterDelete    = true,
                                      .keysBeforeNewReport          = 99,
                                      .emptyCommitsBeforeReport     = 1,
                                      .reportsOnlyWhenAsked         = true,
                                      .keepsLastEditPerTurn         = true,
                                      .turnMs                       = 3};
        FakeResources           quietResources;
        const auto              fast  = keysOf("tieengs vieetj laf ");
        const auto              quick = ngosen::test::typeInAppTraced(quietResources, field, quiet, fast, std::vector<int>(fast.size(), 40));
        check(quick.text == "tiếng việt là ", "quiet copy on GNOME: the words come out right when typing fast", quick.text);
    }

    // Ace keeps a line break after its line, and the cursor can stay past it after a commit.
    void testLineBreakPastTheWord() {
        Field shell        = surroundingOnlyField();
        shell.program      = "gnome-shell";
        const auto    keys = keysOf("nguwx cuar");
        FakeResources resources;
        const auto run = ngosen::test::typeInAppTraced(resources, shell, {.dropsForwardedKeys = true, .keepsLineBreakAfterCommit = true}, keys, std::vector<int>(keys.size(), 150));
        check(run.text.rfind("ngữ của", 0) == 0, "a line break past the word stays out of the word", run.text);

        // Where backspaces reach the app, they act at its real cursor, so the copy's says nothing.
        FakeResources plasmaResources;
        const auto    plasma =
            ngosen::test::typeInAppTraced(plasmaResources, makeField("wayland", true, "firefox"), {.keepsLineBreakAfterCommit = true}, keys, std::vector<int>(keys.size(), 150));
        check(plasma.sent.forwardedBackSpaces > 0, "a line break past the word leaves the surrounding path", std::to_string(plasma.sent.forwardedBackSpaces));
    }

    // wlroots drops an edit sent before the done event that follows a report, and the wait for the copy
    // ends on a report.
    void testCopyWaitEndsAfterTheReport() {
        FakeResources resources;
        const auto    keys = keysOf("tieengs vieetj nam ");
        const auto run = ngosen::test::typeInAppTraced(resources, makeField("wayland_v2", true, "firefox"),
                                                       {.reportDelayMs = 30, .dropsCommitsInReport = true, .convertsDeleteOnReportedCopy = true, .reportsTextAtChange = true}, keys,
                                                       std::vector<int>(keys.size(), 20));
        check(run.text == "tiếng việt nam ", "sway: an edit waiting for the copy goes out after the report", run.text);
        check(has(resources.recorder().dump(), "\tcopy\tfits after "), "recorder: notes how the wait for the copy ended", resources.recorder().dump());
    }

    // On Sway and Hyprland forwarded backspaces go through a virtual keyboard, apart from the commit. When Firefox
    // reports too late for the copy wait, a commit sent before it shows the deletion can land first.
    void testSlowBackspaceOnWlroots() {
        ngosen::test::AppQuirks firefox{.reportDelayMs = 250, .backspaceLagMs = 60, .convertsDeleteOnReportedCopy = true, .reportsTextAtChange = true};
        FakeResources           resources;
        const std::string       slow = "tieengs ";
        const auto              keys = keysOf(slow + "nguwx cuar ");
        std::vector<int>        gaps(keys.size(), 60);
        std::fill_n(gaps.begin(), slow.size(), 400);
        gaps.back()    = 1000;
        const auto run = ngosen::test::typeInAppTraced(resources, makeField("wayland_v2", true, "firefox"), firefox, keys, gaps);
        check(run.text == "tiếng ngữ của ", "wlroots: a late backspace is not overtaken by the commit", run.text);
    }

    // fcitx5-gtk queues forwarded keys behind GDK events but hands commits to the app at once, and Firefox
    // stops declaring its text for a moment after a deletion through it.
    void testFieldDroppingSurroundingAfterDelete() {
        FakeResources resources;
        Field         field    = makeField("dbus", true, "firefox");
        field.keyEventOrderFix = true;
        const auto keys        = keysOf("tienf nguyenx luanj ");
        const auto run = ngosen::test::typeInAppTraced(resources, field, {.backspaceLagMs = 60, .dropsSurroundingOnDelete = true}, keys, std::vector<int>(keys.size(), 120));
        check(run.text == "tiền nguyễn luận ", "dbus: a backspace for a field that stopped declaring its text lands before the commit", run.text);
        // The key after the deletion arrives while the field declares no text, which is not a field that lost the word.
        const auto ngKeys = keysOf("cuxg nhuwg ");
        const auto ng     = ngosen::test::typeInAppTraced(resources, field, {.dropsSurroundingOnDelete = true}, ngKeys, std::vector<int>(ngKeys.size(), 120));
        check(ng.text == "cũng nhưng ", "dbus: a key while the field declares no text stays in the word", ng.text);
        // The Firefox Flatpak on GNOME Wayland takes the deletion in that state but drops the commit (#951).
        const auto duocKeys = keysOf("dduowjc ");
        const auto duoc =
            ngosen::test::typeInAppTraced(resources, field, {.dropsSurroundingOnDelete = true, .dropsUndeclaredCommits = true}, duocKeys, std::vector<int>(duocKeys.size(), 100));
        check(duoc.text == "được ", "dbus: a tone mark while the field declares no text is not lost", duoc.text);
        // Keys typed while the commit waits for the field to declare its text keep their order, a Backspace too.
        std::vector<std::string> heldLines;
        std::vector<int>         heldGaps(8, 120);
        heldGaps[5] = 20;
        heldGaps[6] = 10;
        heldGaps[7] = 400;
        const std::string held =
            typedWithBackspaces(field, {.backspaceLagMs = 60, .dropsSurroundingOnDelete = true, .dropsUndeclaredCommits = true}, "dduowjc<", heldGaps, heldLines);
        check(held == "đượ", "dbus: a Backspace typed while the commit waits comes after it", held);
        // Over IBus the check of our edit stays open for a second, long enough for a click into another cell.
        for (const char* frontend : {"dbus", "ibus"}) {
            realMode                   = ngosen::Mode::Sen;
            Field cellField            = makeField(frontend, true, "firefox");
            cellField.keyEventOrderFix = true;
            FakeLoop            loop;
            FakeResources       cells;
            auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, cellField, ngosen::test::AppQuirks{.dropsSurroundingOnDelete = true});
            auto*               app   = owned.get();
            ngosen::TypingState state(&cells, std::move(owned));
            app->attach(&state);
            for (const uint32_t key : keysOf("chaof")) {
                app->type(key);
                loop.pump(120);
            }
            app->pageShowsCell("");
            loop.pump(400);
            for (const uint32_t key : keysOf("t ")) {
                app->type(key);
                loop.pump(120);
            }
            check(app->text() == "t ", std::string(frontend) + ": a key in another cell well after our edit starts a new word", app->text());
        }
    }

    // Firefox resets the context right after our commit; Backspace still undoes what Space did to the word.
    void testFirefoxResetAfterSpaceFix() {
        struct Case {
            int         resetMs;
            bool        click;
            std::string want;
            const char* step;
        };
        const Case cases[] = {{10, false, "nhưg", "fcitx4: a reset right after Space keeps the word for Backspace"},
                              {100, false, "nhưg", "fcitx4: a reset from a Firefox that just opened keeps the word for Backspace"},
                              {10, true, "nhưng ", "fcitx4: a click before the reset leaves the word alone"}};
        for (const auto& c : cases) {
            realMode = ngosen::Mode::Sen;
            FakeLoop            loop;
            FakeResources       plain;
            auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("fcitx4", true, "firefox"), ngosen::test::AppQuirks{});
            auto*               app   = owned.get();
            ngosen::TypingState state(&plain, std::move(owned));
            app->attach(&state);
            for (const uint32_t key : keysOf("nhuwg ")) {
                app->type(key);
                loop.pump(key == ' ' ? c.resetMs : 150);
            }
            if (c.click)
                app->moveCursor(0);
            state.appReset();
            loop.pump(150);
            app->type(ngosen::key::BackSpace);
            loop.pump(300);
            check(app->text() == c.want, c.step, app->text());
        }
    }

    // LibreOffice's X11 interface over XIM keeps one of the backspaces forwarded in a row (#1165); keys
    // GNOME Shell presses reach it like typed ones.
    void testShellPressedBackspacesForXim() {
        ngosen::test::AppQuirks office;
        office.takesXTest           = true;
        office.keepsOneForwardedKey = true;
        Field field                 = makeField("xim", false, "soffice");
        field.shellPressesKeys      = true;
        const auto        keys      = keysOf("chungs ddeens ");
        const std::string text      = ngosen::test::typeInApp(field, office, keys, std::vector<int>(keys.size(), 150));
        check(text == "chúng đến ", "xim under GNOME: backspaces go out as keys GNOME Shell presses", text);
    }

    // A busy LibreOffice document can take a deletion ahead of keys still queued, which reads as a dropped
    // deletion; the next document is not busy.
    void testLibreOfficeDropMarksOneDocument() {
        const Field   field = makeField("dbus", true, "soffice");
        FakeResources resources;
        const auto    words = keysOf("tieengs vieetj ");
        ngosen::test::typeInAppTraced(resources, field, {.ignoresSurroundingDel = true}, words, std::vector<int>(words.size(), 150));
        const auto next = ngosen::test::typeInAppTraced(resources, field, {}, words, std::vector<int>(words.size(), 150));
        check(next.text == "tiếng việt ", "libreoffice: a dropped deletion in one document keeps Vietnamese in the next", next.text);
    }

    // Firefox ESR over fcitx5-gtk on X11 reports a deletion only with the next key, so its checks go
    // unanswered at a steady pace (#1467). That says nothing about its next field; a dropped deletion does.
    void testFirefoxDbusUnansweredMarksOneField() {
        Field firefox            = makeField("dbus", true, "firefox-esr");
        firefox.keyEventOrderFix = true;
        const auto words         = keysOf("vieetj nam tieesng tooi ");
        const auto gaps          = std::vector<int>(words.size(), 220);
        {
            FakeResources resources;
            ngosen::test::typeInAppTraced(resources, firefox, {.repeatsOldTextAfterDelete = true}, words, gaps);
            const std::string log = resources.recorder().dump();
            check(has(log, "went unanswered") && has(log, "until another field takes focus"), "firefox dbus: unanswered checks mark only the field", log);
            const auto next = ngosen::test::typeInAppTraced(resources, firefox, {.repeatsOldTextAfterDelete = true}, words, gaps);
            check(next.text == "việt nam tiếng tôi " && next.sent.surroundingDeletes > 0, "firefox dbus: the next field deletes through its text again",
                  next.text + " " + std::to_string(next.sent.surroundingDeletes));
        }
        {
            FakeResources resources;
            ngosen::test::typeInAppTraced(resources, firefox, {.ignoresSurroundingDel = true}, words, gaps);
            const std::string log = resources.recorder().dump();
            check(has(log, "the app dropped a deletion") && has(log, "in this app until fcitx5 restarts"), "firefox dbus: a dropped deletion still marks the app", log);
        }
    }

    // Firefox ESR on a Debian 13 desktop reaches fcitx5 over D-Bus with no app name and without the key
    // order flag, so surrounding text is its only way to delete. It stops declaring its text for a moment
    // after each deletion and reports the deletion only with the next key (#1467): late answers there
    // must not mark it, or later words lose their tones until fcitx5 restarts.
    void testOnlySurroundingFieldIgnoresLateAnswers() {
        const Field   field = makeField("dbus", true, "");
        const auto    keys  = keysOf("Tieeps tucj cho tooi ");
        FakeResources resources;
        const auto    run =
            ngosen::test::typeInAppTraced(resources, field, {.repeatsOldTextAfterDelete = true, .dropsSurroundingOnDelete = true}, keys, std::vector<int>(keys.size(), 250));
        const std::string log = resources.recorder().dump();
        check(run.text == "Tiếp tục cho tôi " && !has(log, "\tuntrusted\t"), "nameless D-Bus field: late answers keep the tones", run.text + "\n" + log);
        // A tone key right after a deletion finds the field still declaring no text, and the deletion goes
        // through it all the same.
        // On X11 Ngó Sen can still press backspaces through XTEST then, so it keeps replacing.
        setXTestSenderForTest([](int) { return true; });
        const auto    toneKeys = keysOf("vieejt vieejt vieejt tooi ");
        FakeResources toneResources;
        const auto    tone = ngosen::test::typeInAppTraced(toneResources, field, {.repeatsOldTextAfterDelete = true, .dropsSurroundingOnDelete = true}, toneKeys,
                                                           std::vector<int>(toneKeys.size(), 250));
        setXTestSenderForTest({});
        const std::string toneLog = toneResources.recorder().dump();
        check(tone.text == "việt việt việt tôi " && !has(toneLog, "\tuntrusted\t"), "nameless D-Bus field: a tone right after another keeps the tones", tone.text + "\n" + toneLog);
    }

    // The field mark of Firefox over D-Bus stays with that field: a dropped deletion still marks the app,
    // and a quick switch to another app does not carry it along.
    void testFirefoxDbusFieldMarkScope() {
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        Field firefox            = makeField("dbus", true, "firefox-esr");
        firefox.keyEventOrderFix = true;
        {
            FakeLoop            loop;
            FakeResources       resources;
            auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, firefox, ngosen::test::AppQuirks{});
            auto*               app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            ngosen::test::StateProbe::mark(state, "3 deletions in a row went unanswered", false, true);
            const bool fieldFirst = ngosen::test::StateProbe::scope(state) == "field";
            ngosen::test::StateProbe::mark(state, "the app dropped a deletion", true, false);
            check(fieldFirst && ngosen::test::StateProbe::scope(state) == "app", "firefox dbus: a dropped deletion after an unanswered mark marks the app",
                  ngosen::test::StateProbe::scope(state));
        }
        {
            FakeLoop            loop;
            FakeResources       resources;
            auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, firefox, ngosen::test::AppQuirks{});
            auto*               app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            ngosen::test::StateProbe::mark(state, "3 deletions in a row went unanswered", false, true);
            Field editor            = makeField("dbus", true, "gedit");
            editor.keyEventOrderFix = true;
            app->switchToApp(editor, {}, 30);
            loop.pump(100);
            check(ngosen::test::StateProbe::scope(state).empty(), "firefox dbus: its field mark does not follow a quick switch to another app",
                  ngosen::test::StateProbe::scope(state));
        }
    }

    // A user's typing log comes without the fcitx5 log, so it says itself why keys went out raw (#1227).
    void testTypingLogNamesWhyKeysGoRaw() {
        const ngosen::test::AppQuirks dropsAll{.dropsForwardedKeys = true, .ignoresSurroundingDel = true};
        {
            FakeResources resources;
            const auto    words = keysOf("too too ");
            ngosen::test::typeInAppTraced(resources, surroundingOnlyField(), dropsAll, words, std::vector<int>(words.size(), 100));
            const std::string log = resources.recorder().dump();
            check(has(log, "\tuntrusted\tthe app dropped a deletion; from now type keys as they are in this app until fcitx5 restarts"),
                  "typing log: a mark on the app says why and how long it lasts", log);
        }
        {
            FakeResources resources;
            const auto    words = keysOf("tieengs vieetj ");
            ngosen::test::typeInAppTraced(resources, makeField("dbus", true, "soffice"), {.ignoresSurroundingDel = true}, words, std::vector<int>(words.size(), 150));
            const std::string log = resources.recorder().dump();
            check(has(log, "\tuntrusted\t") && has(log, "until another field takes focus"), "typing log: a LibreOffice mark lasts for its field", log);
        }
        {
            FakeResources resources;
            Field         preeditHost   = surroundingOnlyField();
            preeditHost.preeditFallback = true;
            const auto words            = keysOf("too toos too ");
            ngosen::test::typeInAppTraced(resources, preeditHost, dropsAll, words, std::vector<int>(words.size(), 100));
            const std::string log = resources.recorder().dump();
            check(has(log, "\traw\tkeep the word as typed: "), "typing log: a word kept as typed says why", log);
        }
    }

    // LibreOffice holds letters typed while more keys wait in a buffer its copy and deletions skip.
    // A one-character commit joins that buffer, a longer one goes in at once.
    void testLibreOfficeBufferedLetters() {
        const Field                   field = makeField("dbus", true, "soffice");
        const ngosen::test::AppQuirks busy  = {.lagMs = 250, .deletionsSkipLag = true, .holdsLetters = true, .reportsOnFocus = true};
        FakeResources                 resources;
        const auto                    keys = keysOf("tieengs vieetj cos daaus thif chaamj quas ");
        const auto                    run  = ngosen::test::typeInAppTraced(resources, field, busy, keys, std::vector<int>(keys.size(), 50));
        check(run.text == "tiếng việt có dấu thì chậm quá ", "libreoffice busy: a deletion waits for the letters the copy lacks", run.text);

        FakeResources backResources;
        auto          backKeys = keysOf("tie<eengs vieetj co<os da<aaus thi<if ");
        std::replace(backKeys.begin(), backKeys.end(), static_cast<uint32_t>('<'), static_cast<uint32_t>(ngosen::key::BackSpace));
        const auto back = ngosen::test::typeInAppTraced(backResources, field, busy, backKeys, std::vector<int>(backKeys.size(), 32));
        check(back.text == "tiếng việt có dấu thì ", "libreoffice busy: a deletion waits for a typed Backspace the copy lacks", back.text);

        FakeResources startResources;
        const auto    startKeys = keysOf("asnh ");
        const auto    start     = ngosen::test::typeInAppTraced(startResources, field, busy, startKeys, std::vector<int>(startKeys.size(), 50));
        check(start.text == "ánh ", "libreoffice busy: a one-letter edit keeps its place before the letters typed after it", start.text);

        FakeResources crossResources;
        auto          crossKeys = keysOf("x cos<<< ");
        std::replace(crossKeys.begin(), crossKeys.end(), static_cast<uint32_t>('<'), static_cast<uint32_t>(ngosen::key::BackSpace));
        const auto cross = ngosen::test::typeInAppTraced(crossResources, field, busy, crossKeys, std::vector<int>(crossKeys.size(), 30));
        check(cross.text == "x ", "libreoffice busy: a Backspace past the word waits with the edit", cross.text);

        FakeResources    retypedResources;
        auto             retypedKeys = keysOf("co<as ");
        std::vector<int> retypedGaps(retypedKeys.size(), 50);
        retypedGaps[3] = 600;
        std::replace(retypedKeys.begin(), retypedKeys.end(), static_cast<uint32_t>('<'), static_cast<uint32_t>(ngosen::key::BackSpace));
        const auto retyped = ngosen::test::typeInAppTraced(retypedResources, field, busy, retypedKeys, retypedGaps);
        check(retyped.text == "cá ", "libreoffice busy: a copy with a letter typed after Backspace needs no wait", retyped.text);

        FakeResources           droppedResources;
        ngosen::test::AppQuirks dropping = busy;
        dropping.ignoresSurroundingDel   = true;
        const auto dropKeys              = keysOf("asnh tieengs ");
        const auto dropped               = ngosen::test::typeInAppTraced(droppedResources, field, dropping, dropKeys, std::vector<int>(dropKeys.size(), 50));
        check(dropped.text == "aánh tieengs ", "libreoffice busy: a dropped deletion under an edit sent with the replay is seen", dropped.text);

        FakeResources slowResources;
        const auto    slow = ngosen::test::typeInAppTraced(slowResources, field, busy, keys, std::vector<int>(keys.size(), 400));
        check(slow.text == "tiếng việt có dấu thì chậm quá ", "libreoffice busy, typed slowly: the words come out right", slow.text);
    }

    // On voz.vn's Froala editor in Firefox, a deletion through the text can overtake a letter let through
    // just before it, so a copy missing that letter cannot be deleted on.
    void testFirefoxDeletionOvertakesLetter() {
        FakeResources    resources;
        const auto       keys = keysOf("a bieenr ");
        std::vector<int> gaps(keys.size(), 150);
        gaps[1]                = 1000;
        gaps[6]                = 3;
        Field field            = makeField("dbus", true, "firefox");
        field.keyEventOrderFix = true;
        const auto run         = ngosen::test::typeInAppTraced(resources, field, {.lagMs = 30, .deletionsSkipLag = true}, keys, gaps);
        check(run.text == "a biển ", "dbus Firefox: a deletion does not run ahead of the letter let through before it", run.text);
    }

    // Firefox's snap carries the fcitx4 GTK module, which queues forwarded keys behind GDK events like
    // fcitx5-gtk; right after Firefox opens, its reports come later than the next key.
    void testSnapFirefoxReportingLate() {
        FakeResources    resources;
        const auto       keys = keysOf("a sose2026 tooi2 ");
        std::vector<int> gaps(keys.size(), 80);
        gaps[1]        = 1000;
        const auto run = ngosen::test::typeInAppTraced(resources, makeField("fcitx4", true, "firefox"), {.reportDelayMs = 300, .backspaceLagMs = 60}, keys, gaps);
        check(run.text == "a sose2026 tôi2 ", "fcitx4: a copy behind the last deletion does not send the next one to backspaces", run.text);
        check(run.sent.forwardedBackSpaces == 0, "fcitx4: no backspace after a deletion through the text", std::to_string(run.sent.forwardedBackSpaces));

        // Right after it opens, Firefox can apply a deletion ahead of the commit sent before it.
        FakeResources    slowResources;
        std::vector<int> slowGaps(keys.size(), 180);
        slowGaps[1]        = 1000;
        const auto slowRun = ngosen::test::typeInAppTraced(slowResources, makeField("fcitx4", true, "firefox"), {.lagMs = 250, .deletionsSkipLag = true}, keys, slowGaps);
        check(slowRun.text == "a sose2026 tôi2 ", "fcitx4: a deletion waits for the text Firefox has not shown yet", slowRun.text);

        FakeResources lateResources;
        const auto    lateRun = ngosen::test::typeInAppTraced(lateResources, makeField("fcitx4", true, "firefox"),
                                                              {.reportDelayMs = 300, .backspaceLagMs = 60, .reportsTextAtChange = true}, keys, slowGaps);
        check(lateRun.text == "a sose2026 tôi2 ", "fcitx4: waits for late reports do not send replacements to backspaces", lateRun.text);

        // A window that went wrong while Firefox was busy says nothing about the next one.
        FakeResources windowResources;
        const auto    words = keysOf("tieengs vieetj ");
        ngosen::test::typeInAppTraced(windowResources, makeField("fcitx4", true, "firefox"), {.ignoresSurroundingDel = true}, words, std::vector<int>(words.size(), 150));
        const auto next = ngosen::test::typeInAppTraced(windowResources, makeField("fcitx4", true, "firefox"), {}, words, std::vector<int>(words.size(), 150));
        check(next.text == "tiếng việt " && next.sent.forwardedBackSpaces == 0, "fcitx4: a wrong check in one Firefox window does not send the next window to backspaces",
              next.text + ", " + std::to_string(next.sent.forwardedBackSpaces) + " backspaces");

        // Once deletions go to backspaces, waiting for the copy only holds each word back.
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeResources slowCopyResources;
        FakeLoop      loop;
        auto          owned = std::make_unique<ngosen::test::FakeApp>(
            loop, makeField("fcitx4", true, "firefox"),
            ngosen::test::AppQuirks{.repeatsOldTextAfterDelete = true, .keysBeforeNewReport = 99, .emptyCommitsBeforeReport = 1, .reportsOnlyWhenAsked = true});
        auto*               app = owned.get();
        ngosen::TypingState state(&slowCopyResources, std::move(owned));
        app->attach(&state);
        for (const uint32_t key : keysOf("a tieengs vieetj nam tieengs vieetj")) {
            app->type(key);
            loop.pump(120);
        }
        app->type(' ');
        loop.pump(100);
        check(app->text() == "a tiếng việt nam tiếng việt ", "fcitx4: a copy that lags behind holds no word past the next key", app->text());

        // A field that stops reporting after its first deletion still applies deletions ahead of commits.
        FakeResources    silentResources;
        const auto       silentKeys = keysOf("a tieengs vieetj ");
        std::vector<int> silentGaps(silentKeys.size(), 180);
        silentGaps[1]        = 1000;
        const auto silentRun = ngosen::test::typeInAppTraced(silentResources, makeField("fcitx4", true, "firefox"),
                                                             {.lagMs = 250, .deletionsSkipLag = true, .silentFromFirstDeletion = true}, silentKeys, silentGaps);
        check(silentRun.text == "a tiếng việt ", "fcitx4: waits that run out do not let a deletion overtake the commit before it", silentRun.text);
    }

    // Firefox on Hyprland answers after the next key when typing fast, and a report held up past the check
    // counts as a miss. A field that then catches up must get back to the surrounding text.
    std::vector<std::string> replacementsAfterLateWords(bool recovery, int laterDelayMs = 120, int laterGapMs = 60, int laterRounds = 1) {
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop      loop;
        FakeResources resources;
        resources.mutableOptions().copyWaitRecovery = recovery;
        auto owned                                  = std::make_unique<ngosen::test::FakeApp>(
            loop, makeField("wayland_v2", true, "firefox"),
            ngosen::test::AppQuirks{.reportDelayMs = 30, .backspaceLagMs = 60, .convertsDeleteOnReportedCopy = true, .reportsTextAtChange = true});
        auto*               app = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        auto typeAt = [&](const std::string& typed, int gapMs) {
            for (const uint32_t key : keysOf(typed)) {
                app->type(key);
                loop.pump(gapMs);
            }
            loop.pump(400);
        };
        typeAt("tieengs ", 150);
        app->setReportDelay(250);
        typeAt("vieetj tieesng ", 150);
        app->setReportDelay(laterDelayMs);
        ngosen::test::captureLog(true);
        for (int i = 0; i < laterRounds; ++i) {
            ngosen::test::capturedLog().push_back("Test: round " + std::to_string(i + 1));
            typeAt("nguwx cuar ddeepj nguwowif tieengs vieetj ", laterGapMs);
        }
        auto lines = ngosen::test::capturedLog();
        ngosen::test::captureLog(false);
        lines.push_back("text=" + app->text());
        return lines;
    }

    std::vector<std::string> replaceMethods(const std::vector<std::string>& lines) {
        std::vector<std::string> methods;
        for (const auto& line : lines) {
            const auto at = line.find("Replace: method=");
            if (at != std::string::npos)
                methods.push_back(line.substr(at + 16, line.find(" wait=") - at - 16));
        }
        return methods;
    }

    void testLateCopiesRecoverOnWlroots() {
        const auto lines   = replacementsAfterLateWords(true);
        const auto methods = replaceMethods(lines);
        check(lines.back() == "text=tiếng việt tiếng ngữ của đệp người tiếng việt ", "wlroots late copies: the words come out right", lines.back());
        const auto backspaces = std::count(methods.begin(), methods.end(), "forwarded backspaces");
        check(backspaces <= 4, "wlroots late copies: backspaces only until the field is tried again", std::to_string(backspaces) + " of " + std::to_string(methods.size()));
        check(countHaving(lines, "Wait for the copy again") >= 1, "wlroots late copies: the copy wait comes back", join(lines));
        const bool tailSurrounding = methods.size() >= 6 && std::all_of(methods.end() - 6, methods.end(), [](const std::string& m) { return m == "surrounding"; });
        check(tailSurrounding, "wlroots late copies: the last words go through the surrounding text", join(lines));

        // With copyWaitRecovery off, the field stays on backspaces.
        const auto oldLines   = replacementsAfterLateWords(false);
        const auto oldMethods = replaceMethods(oldLines);
        check(oldLines.back() == lines.back(), "wlroots late copies, recovery off: the words come out right", oldLines.back());
        check(countHaving(oldLines, "Wait for the copy again") == 0 && oldMethods.back() == "forwarded backspaces", "wlroots late copies, recovery off: no wait again",
              join(oldLines));

        // A field that stays behind is not held up again and again.
        const auto behind = replacementsAfterLateWords(true, 600, 150, 3);
        check(behind.back() == "text=tiếng việt tiếng ngữ của đệp người tiếng việt ngữ của đệp người tiếng việt ngữ của đệp người tiếng việt ",
              "wlroots copies stay late: the words come out right", behind.back());
        const auto lastRound = std::find(behind.begin(), behind.end(), "Test: round 3");
        const auto waitAgain = [](const std::string& line) { return line.find("Wait for the copy again") != std::string::npos; };
        check(lastRound != behind.end() && std::none_of(lastRound, behind.end(), waitAgain), "wlroots copies stay late: the copy wait stops coming back", join(behind));
    }

    // A copy that comes a moment late is no reason to leave the surrounding path.
    void testLateCopyKeepsSurroundingPath() {
        {
            const Field             field = makeField("wayland", true, "firefox");
            ngosen::test::AppQuirks firefox{.repeatsOldTextAfterDelete = true, .keysBeforeNewReport = 99, .emptyCommitsBeforeReport = 1, .reportsOnlyWhenAsked = true};
            FakeResources           resources;
            const auto              keys = keysOf("tieengs vieetj nguwx ");
            const auto              run  = ngosen::test::typeInAppTraced(resources, field, firefox, keys, std::vector<int>(keys.size(), 40));
            check(run.text == "tiếng việt ngữ ", "quiet copy: the words come out right", run.text);
            check(run.sent.forwardedBackSpaces == 0, "quiet copy: the wait asks for a report instead of leaving the path", std::to_string(run.sent.forwardedBackSpaces));
        }
        {
            // A key replayed right after a commit finds a copy that cannot show that commit yet.
            const Field   field = makeField("wayland", true, "firefox");
            FakeResources resources;
            const auto    keys = keysOf("tieengs vieetj nguwx ");
            const auto    run  = ngosen::test::typeInAppTraced(resources, field, {.reportDelayMs = 60, .convertsDeleteOnReportedCopy = true, .reportsTextAtChange = true}, keys,
                                                               std::vector<int>(keys.size(), 20));
            check(run.text == "tiếng việt ngữ ", "replayed keys: the words come out right", run.text);
            check(run.sent.forwardedBackSpaces == 0, "replayed keys: the wait covers them too", std::to_string(run.sent.forwardedBackSpaces));
        }
        for (const char* frontend : {"wayland", "wayland_v2"}) {
            const Field   field = makeField(frontend, true, "chromium");
            FakeResources resources;
            const auto    keys = keysOf("tieengs vieetj nguwx ");
            const auto    run  = ngosen::test::typeInAppTraced(resources, field, {.reportDelayMs = 30, .convertsDeleteOnReportedCopy = true, .reportsTextAtChange = true}, keys,
                                                               std::vector<int>(keys.size(), 10));
            check(run.text == "tiếng việt ngữ ", std::string(frontend) + " late copy: the words come out right", run.text);
            check(run.sent.forwardedBackSpaces <= 1, std::string(frontend) + " late copy: backspaces only before the field has shown text",
                  std::to_string(run.sent.forwardedBackSpaces));
        }
    }

    // Rolled keys over GNOME Shell's IBus bridge: the next key comes before the app has shown the
    // commit, and a backspace sent then reaches the app ahead of that commit.
    std::vector<int> rolledGaps(const std::string& typed, const std::vector<size_t>& rolled, int gapMs) {
        std::vector<int> gaps(typed.size(), gapMs);
        for (const size_t i : rolled)
            gaps[i] = 0;
        return gaps;
    }

    void testRolledKeysWaitForIbusCopy() {
        const Field                   antigravity = makeField("ibus", true, "antigravity-ide");
        const ngosen::test::AppQuirks lagging{.reportDelayMs = 8, .lagMs = 15, .backspacesSkipLag = true, .convertsDeleteOnReportedCopy = true, .reportsTextAtChange = true};
        {
            FakeResources     resources;
            const std::string typed = "nguoiwf ";
            const auto        run   = ngosen::test::typeInAppTraced(resources, antigravity, lagging, keysOf(typed), rolledGaps(typed, {5}, 60));
            check(run.text == "người ", "rolled keys: the first word of a session waits for the copy", run.text);
            check(run.sent.forwardedBackSpaces == 0, "rolled keys: the first word sends no backspaces", std::to_string(run.sent.forwardedBackSpaces));
        }
        {
            FakeResources     resources;
            const std::string typed = "nguoiwf dduowcj tieengs vieetj chuwx nhes ";
            ngosen::test::captureLog(true);
            const auto run   = ngosen::test::typeInAppTraced(resources, antigravity, lagging, keysOf(typed), rolledGaps(typed, {5, 22, 29, 35, 40}, 60));
            const auto lines = ngosen::test::capturedLog();
            ngosen::test::captureLog(false);
            check(run.text == "người được tiếng việt chữ nhé ", "rolled keys: a sentence keeps its letters", run.text + " " + join(lines));
            check(run.sent.forwardedBackSpaces == 0, "rolled keys: a sentence sends no backspaces", std::to_string(run.sent.forwardedBackSpaces));
        }
        {
            // f is held while the wait for w's copy is open.
            FakeResources     resources;
            const std::string typed = "nguoiwf ";
            const auto        run   = ngosen::test::typeInAppTraced(resources, antigravity, lagging, keysOf(typed), rolledGaps(typed, {5, 6}, 60));
            check(run.text == "người ", "rolled keys: a key held during the wait comes after it", run.text);
            check(run.sent.forwardedBackSpaces == 0, "rolled keys: a held key sends no backspaces", std::to_string(run.sent.forwardedBackSpaces));
        }
        {
            // Keys with no text pressed during the wait reach the field after the word, not as text or not at all.
            const auto during = [&](uint32_t sym, const std::string& after) {
                FakeResources resources;
                auto          keys = keysOf("nguoiwf");
                keys.push_back(sym);
                const auto tail = keysOf(after);
                keys.insert(keys.end(), tail.begin(), tail.end());
                return ngosen::test::typeInAppTraced(resources, antigravity, lagging, keys, rolledGaps("nguoiwf" + std::string(1 + after.size(), ' '), {5, 6}, 60));
            };
            auto run = during(ngosen::key::Left, "x");
            check(run.text == "ngườxi", "rolled keys: Left during the wait moves the cursor after the word", run.text);
            run = during(ngosen::key::Home, "x");
            check(run.text == "xngười", "rolled keys: Home during the wait moves the cursor after the word", run.text);
            run = during(ngosen::key::Escape, "");
            check(run.text == "người", "rolled keys: Escape during the wait types nothing", run.text);
            ngosen::test::captureLog(true);
            run              = during('a' | ngosen::test::WithCtrl, "");
            const auto lines = ngosen::test::capturedLog();
            ngosen::test::captureLog(false);
            check(run.text == "người" && run.shortcuts == 1, "rolled keys: Ctrl+A during the wait reaches the app as a shortcut",
                  run.text + " shortcuts=" + std::to_string(run.shortcuts) + " " + join(lines));
        }
        {
            // Firefox on GNOME answers an empty commit; a copy wait there must still give the right words.
            FakeResources     resources;
            const std::string typed = "nguoiwf tieengs vieetj ";
            const auto        run   = ngosen::test::typeInAppTraced(resources, makeField("ibus", true, "firefox"),
                                                                    {.lagMs = 15, .backspacesSkipLag = true, .repeatsOldTextAfterDelete = true, .emptyCommitsBeforeReport = 1},
                                                                    keysOf(typed), rolledGaps(typed, {5, 14, 21}, 60));
            check(run.text == "người tiếng việt ", "rolled keys: Firefox keeps its letters", run.text);
        }
    }

    void typeRolledInto(ngosen::test::FakeApp* app, FakeLoop& loop, const std::string& typed, const std::vector<size_t>& rolled) {
        const auto keys = keysOf(typed);
        const auto gaps = rolledGaps(typed, rolled, 60);
        for (size_t i = 0; i < keys.size(); ++i) {
            app->type(keys[i]);
            loop.pump(gaps[i]);
        }
        loop.pump(300);
    }

    // The copy ends with the word when the caret report is one step back, so nothing waits for it.
    void testCaretLeftOneBackNeedsNoCopyWait() {
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        ngosen::test::Typed run;
        const auto          lines = logLinesWhileTyping(makeField("wayland", true, "editor"), {.leavesCaretOneBack = true}, "a ddi tieengs vieetj ", "", &run);
        check(run.text == "a đi tiếng việt ", "a caret report left one step back keeps the words", run.text);
        check(countHaving(lines, "still short") == 0, "no copy wait for a caret report left one step back", join(lines));
    }

    // The app drops a deletion through its text sent before the caret step back it reports after a letter.
    void testCaretStepBackDueTakesBackspaces() {
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        const std::string typed = "a tieengs ";
        std::vector<int>  gaps(typed.size(), 100);
        // The second e comes before the step back of the first.
        gaps[4] = 20;
        FakeResources resources;
        ngosen::test::captureLog(true);
        const auto run = ngosen::test::typeInAppTraced(resources, makeField("wayland", true, "editor"), {.leavesCaretOneBack = true, .caretBackAfterMs = 40}, keysOf(typed), gaps);
        const auto lines = ngosen::test::capturedLog();
        ngosen::test::captureLog(false);
        check(run.text == "a tiếng ", "a key before the caret step back of the last letter keeps the word", run.text);
        check(countHaving(lines, "app dropped the deletion") == 0, "that key's deletion is not one the app drops", join(lines));
    }

    // A caret one step back that our own deletion or a shortcut put there is not the app's habit.
    void testOtherStepsBackTeachNothing() {
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeResources    slateResources;
        const auto       word = keysOf("nguwx ");
        std::vector<int> gaps(word.size(), 150);
        gaps[3] = 60;
        ngosen::test::captureLog(true);
        const auto slate =
            ngosen::test::typeInAppTraced(slateResources, makeField("wayland", true, "firefox"), {.movesCursorBeforeText = true, .textAfterCursor = "chào"}, word, gaps);
        auto lines = ngosen::test::capturedLog();
        ngosen::test::captureLog(false);
        check(slate.text == "ngữ chào", "cursor shown over the edit first, then a quick tone: the word keeps its tone", slate.text);
        check(countHaving(lines, "caret step back due") == 0, "the cursor report of our own deletion is not the app stepping back", join(lines));

        FakeResources resources;
        auto          keys = keysOf("a");
        keys.push_back(ngosen::test::WithCtrl | 'b');
        keys.push_back(ngosen::key::Right);
        const auto after = keysOf(" tieengs ");
        keys.insert(keys.end(), after.begin(), after.end());
        std::vector<int> keyGaps(keys.size(), 30);
        keyGaps[0] = 10;
        keyGaps[2] = 1500;
        ngosen::test::captureLog(true);
        const auto run = ngosen::test::typeInAppTraced(resources, makeField("wayland", true, "editor"), {}, keys, keyGaps);
        lines          = ngosen::test::capturedLog();
        ngosen::test::captureLog(false);
        check(run.text == "a tiếng ", "a shortcut that moves the caret one step back: the next word is typed", run.text);
        check(countHaving(lines, "caret step back due") == 0, "a shortcut that moves the caret is not the app stepping back", join(lines));
    }

    // The step back can come while an edit waits for a late copy, with no backspace sent yet.
    void testStepBackDuringCopyWaitIsTheApps() {
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        Field field             = makeField("ibus", true, "antigravity-ide");
        field.relayedByShell    = true;
        const std::string typed = "tieengs vieetj chuwx ";
        FakeResources     resources;
        const auto        run = ngosen::test::typeInAppTraced(resources, field, {.reportDelayMs = 40, .leavesCaretOneBack = true, .caretBackAfterMs = 70}, keysOf(typed),
                                                              std::vector<int>(typed.size(), 100));
        check(run.text == "tiếng việt chữ ", "a caret step back during a copy wait is the app's", run.text);
    }

    // Once our backspaces have shown, a step back before their commit is the app's.
    void testStepBackAfterBackspacesShowedIsTheApps() {
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        Field field             = makeField("ibus", true, "google-chrome.desktop");
        field.relayedByShell    = true;
        const std::string typed = "a tieengs ";
        FakeResources     resources;
        const auto        run =
            ngosen::test::typeInAppTraced(resources, field, {.lagMs = 15, .leavesCaretOneBack = true, .caretBackAfterMs = 70}, keysOf(typed), std::vector<int>(typed.size(), 31));
        check(run.text == "a tiếng ", "a caret step back after our backspaces showed is the app's", run.text);
    }

    // Backspaces that land late leave time for the app's own step back.
    void testStepBackBeforeLateBackspacesIsTheApps(const ngosen::test::AppQuirks& quirks, int gapMs, const std::string& typed = "nhays chuwx vieetj ",
                                                   const std::string& want = "nháy chữ việt ", const char* program = "google-chrome.desktop") {
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        Field field          = makeField("ibus", true, program);
        field.relayedByShell = true;
        field.appNameCurrent = true;
        FakeResources resources;
        const auto    run = ngosen::test::typeInAppTraced(resources, field, quirks, keysOf(typed), std::vector<int>(typed.size(), gapMs));
        check(run.text == want, "a caret step back before late backspaces land is the app's", run.text);
    }

    // The same step back once the letter is gone comes from the app, and it drops a deletion through the text then.
    void testStepBackAfterShownBackspaceTeaches() {
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        Field field          = makeField("ibus", true, "google-chrome.desktop");
        field.relayedByShell = true;
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<FakeHost>(loop, field);
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        const auto          report = [&](const std::string& text, unsigned int cursor) {
            loop.pump(8);
            host->setSurrounding(text + "\n\n", cursor);
            state.surroundingUpdated();
        };
        const auto type = [&](char letter, const std::string& text, unsigned int cursor) {
            press(state, static_cast<uint32_t>(letter));
            report(text, cursor);
            loop.pump(80);
        };
        type('t', "t", 1);
        type('i', "ti", 2);
        loop.pump(40);
        type('e', "tie", 3);
        press(state, 'e');
        const size_t probes = host->forwarded().size();
        report("ti", 2);
        // The commit still waits its shortest time, as GNOME has not named the app for long.
        host->setSurrounding("ti\n\n", 1);
        state.surroundingUpdated();
        loop.pump(20);
        report("tiê", 3);
        loop.pump(60);
        type('n', "tiên", 4);
        type('g', "tiêng", 5);
        press(state, 's');
        check(host->forwarded().size() > probes && host->deletes().empty(), "a step back after the letter is gone is the app's", std::to_string(host->deletes().size()));
    }

    // Facebook's post box in Chrome on GNOME shows each of our backspaces as the caret moving back, then as the
    // letter gone.
    void testStepBackFromOurBackspaceTeachesNothing(int pauseMs) {
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        Field field          = makeField("ibus", true, "google-chrome.desktop");
        field.relayedByShell = true;
        field.appNameCurrent = true;
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<FakeHost>(loop, field);
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        const auto          report = [&](const std::string& text, unsigned int cursor) {
            loop.pump(8);
            host->setSurrounding(text + "\n\n", cursor);
            state.surroundingUpdated();
        };
        const auto type = [&](char letter, const std::string& text, unsigned int cursor) {
            press(state, static_cast<uint32_t>(letter));
            report(text, cursor);
            loop.pump(30);
        };
        type('t', "t", 1);
        type('i', "ti", 2);
        loop.pump(pauseMs);
        type('e', "tie", 3);
        press(state, 'e');
        const size_t probes = host->forwarded().size();
        report("tie", 2);
        report("ti", 2);
        loop.pump(20);
        report("tiê", 3);
        loop.pump(20);
        // Without a pause before the edit, one after it clears the doubt that quick typing leaves.
        if (pauseMs == 0)
            loop.pump(100);
        type('n', "tiên", 4);
        type('g', "tiêng", 5);
        press(state, 's');
        check(probes > 0, "a web box takes backspaces for its first edit", std::to_string(probes));
        check(host->forwarded().size() == probes && host->deletes().size() == 1, "the caret moving back over our backspace is not the app stepping back",
              std::to_string(host->forwarded().size() - probes) + " more backspaces");
    }

    // A field whose copy never catches up stops waiting after two waits in a row run out, until focus moves on.
    void testCopyWaitsRunOutPerField() {
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop      loop;
        FakeResources resources;
        auto          owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("ibus", true, "antigravity-ide"),
                                                                      ngosen::test::AppQuirks{.reportDelayMs = 8, .staleReport = true, .lagMs = 15, .backspacesSkipLag = true});
        auto*         app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        ngosen::test::captureLog(true);
        typeRolledInto(app, loop, "nguoiwf tieengs vieetj ", {5, 14, 21});
        const auto inOneField = countHaving(ngosen::test::capturedLog(), "still short");
        app->leaveFocus(500);
        loop.pump(600);
        typeRolledInto(app, loop, "nguoiwf ", {5});
        const auto lines = ngosen::test::capturedLog();
        ngosen::test::captureLog(false);
        check(inOneField == 2, "a copy that never fits is waited for twice in a field", std::to_string(inOneField) + " " + join(lines));
        check(countHaving(lines, "still short") > inOneField, "a new focus waits for the copy again", std::to_string(countHaving(lines, "still short")));
    }

    // Keys held for a replacement that focus leaves are lost; the log says how many.
    void testFocusLossLogsDroppedKeys() {
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop      loop;
        FakeResources resources;
        auto          owned = std::make_unique<ngosen::test::FakeApp>(
            loop, makeField("ibus", true, "antigravity-ide"),
            ngosen::test::AppQuirks{.reportDelayMs = 8, .lagMs = 15, .backspacesSkipLag = true, .convertsDeleteOnReportedCopy = true, .reportsTextAtChange = true});
        auto*               app = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        ngosen::test::captureLog(true);
        const std::string typed = "nguoiwfa";
        const auto        keys  = keysOf(typed);
        const auto        gaps  = rolledGaps(typed, {5, 6}, 60);
        for (size_t i = 0; i < keys.size(); ++i) {
            app->type(keys[i]);
            loop.pump(i + 1 < keys.size() ? gaps[i] : 0);
        }
        app->leaveFocus(500);
        loop.pump(600);
        const auto lines = ngosen::test::capturedLog();
        ngosen::test::captureLog(false);
        check(countHaving(lines, "dropping the replacement and 1 held keys") == 1, "focus loss: the log counts the lost key", join(lines));
    }

    // SDL takes no deletion from us, so a copy that lags would only hold its keys back.
    void testNoCopyWaitWithoutBackspaces() {
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop      loop;
        FakeResources resources;
        auto          owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("ibus", true, "SDL_App"),
                                                                      ngosen::test::AppQuirks{.reportDelayMs = 8, .staleReport = true, .lagMs = 15, .backspacesSkipLag = true});
        auto*         app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        ngosen::test::captureLog(true);
        typeRolledInto(app, loop, "nguoiwf tieengs ", {5, 14});
        const auto lines = ngosen::test::capturedLog();
        ngosen::test::captureLog(false);
        check(countHaving(lines, "still short") == 0, "no copy wait in an IBus field that takes no backspaces", join(lines));
    }

    // Backspaces sent after a copy wait ran out can reach a starved app after the commit behind them and
    // change the text before the next replacement. That is our doing, not the app's (#362).
    void testLateBackspacesLeaveNoMark() {
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop      loop;
        FakeResources resources;
        auto          owned = std::make_unique<ngosen::test::FakeApp>(
            loop, makeField("ibus", true, "antigravity-ide"),
            ngosen::test::AppQuirks{
                .reportDelayMs = 8, .lagMs = 15, .backspaceLagMs = 200, .backspacesSkipLag = true, .convertsDeleteOnReportedCopy = true, .reportsTextAtChange = true});
        auto*               app = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        const auto typed = [&](const std::string& text) {
            for (const uint32_t key : keysOf(text)) {
                app->type(key);
                loop.pump(35);
            }
        };
        ngosen::test::captureLog(true);
        typed("nguoiwf ");
        loop.pump(300);
        app->setReportDelay(300);
        typed("tieengs vieetj cos ");
        app->setReportDelay(8);
        typed("daaus khoong bij maats ");
        loop.pump(1500);
        const auto lines = ngosen::test::capturedLog();
        ngosen::test::captureLog(false);
        check(countHaving(lines, "Surrounding text untrusted") == 0, "late backspaces: no mark on the app", app->text() + " " + join(lines));
    }

    // A starved app applies commits late while forwarded backspaces overtake them, so copy waits run
    // out in a row; once it catches up, the words after that stretch wait for the copy again (#362).
    void testStarvedStretchKeepsCopyWait() {
        for (const int lagMs : {120, 300}) {
            for (const int reportMs : {150, 500}) {
                realMode = ngosen::Mode::Sen;
                realtextLen.store(0);
                FakeLoop      loop;
                FakeResources resources;
                auto          owned = std::make_unique<ngosen::test::FakeApp>(
                    loop, makeField("ibus", true, "antigravity-ide"),
                    ngosen::test::AppQuirks{.reportDelayMs = 8, .lagMs = 15, .backspacesSkipLag = true, .convertsDeleteOnReportedCopy = true, .reportsTextAtChange = true});
                auto*               app = owned.get();
                ngosen::TypingState state(&resources, std::move(owned));
                app->attach(&state);
                typeRolledInto(app, loop, "nguoiwf ", {5});
                app->setReportDelay(reportMs);
                app->setLag(lagMs);
                typeRolledInto(app, loop, "tieengs vieetj cos daaus ", {});
                app->setReportDelay(8);
                app->setLag(15);
                loop.pump(1000);
                const int before = app->sent().forwardedBackSpaces;
                typeRolledInto(app, loop, "nguoiwf nguoiwf ", {5, 13});
                const std::string name = "starved stretch, lag " + std::to_string(lagMs) + " ms, reports " + std::to_string(reportMs) + " ms late: ";
                check(isEndsWith(app->text(), "người người "), name + "the words after it keep their letters", app->text());
                check(app->sent().forwardedBackSpaces == before, name + "the words after it send no backspaces", std::to_string(app->sent().forwardedBackSpaces - before));
            }
        }
    }

    // A busy app can take several times the usual wait to send its copy (#362); backspaces sent instead
    // overtake the commit, so a field whose copy has fitted before gets the longer wait.
    void testSlowCopyGetsLongerWait() {
        for (const bool fittedBefore : {true, false}) {
            realMode = ngosen::Mode::Sen;
            realtextLen.store(0);
            FakeLoop      loop;
            FakeResources resources;
            auto          owned = std::make_unique<ngosen::test::FakeApp>(
                loop, makeField("ibus", true, "antigravity-ide"),
                ngosen::test::AppQuirks{.reportDelayMs = 8, .lagMs = 15, .backspacesSkipLag = true, .convertsDeleteOnReportedCopy = true, .reportsTextAtChange = true});
            auto*               app = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            if (fittedBefore)
                typeRolledInto(app, loop, "nguoiwf ", {5});
            else
                typeRolledInto(app, loop, "nguoi ", {});
            app->setReportDelay(400);
            const int before = app->sent().forwardedBackSpaces;
            typeRolledInto(app, loop, "tieengs vieetj ", {});
            loop.pump(1000);
            const int         backspaces = app->sent().forwardedBackSpaces - before;
            const std::string name       = fittedBefore ? "slow copy after one that fitted: " : "slow copy in a new field: ";
            if (fittedBefore) {
                check(isEndsWith(app->text(), "người tiếng việt "), name + "the words keep their letters", app->text());
                check(backspaces == 0, name + "the words wait for the copy instead of sending backspaces", std::to_string(backspaces));
            } else {
                check(backspaces > 0, name + "the short wait still runs out", std::to_string(backspaces));
            }
        }
    }

    // Focus moves with every window switch, and the first waits after it would run out on a busy app.
    void testSlowCopyAfterRefocus() {
        for (const int reportMs : {400, 1500}) {
            realMode = ngosen::Mode::Sen;
            realtextLen.store(0);
            FakeLoop      loop;
            FakeResources resources;
            auto          owned = std::make_unique<ngosen::test::FakeApp>(
                loop, makeField("ibus", true, "antigravity-ide"),
                ngosen::test::AppQuirks{.reportDelayMs = 8, .lagMs = 15, .backspacesSkipLag = true, .convertsDeleteOnReportedCopy = true, .reportsTextAtChange = true});
            auto*               app = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            typeRolledInto(app, loop, "nguoiwf ", {5});
            app->focusNewFieldWith(app->text(), 1000);
            loop.pump(1500);
            app->setReportDelay(reportMs);
            ngosen::test::captureLog(true);
            const int before = app->sent().forwardedBackSpaces;
            typeRolledInto(app, loop, "tieengs vieetj cos ", {});
            loop.pump(2000);
            const auto lines = ngosen::test::capturedLog();
            ngosen::test::captureLog(false);
            const int backspaces = app->sent().forwardedBackSpaces - before;
            if (reportMs == 400) {
                check(isEndsWith(app->text(), "người tiếng việt có "), "slow copy after refocus: the words keep their letters", app->text());
                check(backspaces == 0, "slow copy after refocus: the words wait for the copy", std::to_string(backspaces));
            } else {
                check(countHaving(lines, "short waits in this field") == 1, "copy later than the long wait: only the first wait is long", join(lines));
            }
        }
    }

    // One report held up past the wait is no reason to stop waiting in that field.
    void testOneLateCopyKeepsWaiting() {
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop      loop;
        FakeResources resources;
        auto          owned = std::make_unique<ngosen::test::FakeApp>(
            loop, makeField("ibus", true, "antigravity-ide"),
            ngosen::test::AppQuirks{.reportDelayMs = 8, .lagMs = 15, .backspacesSkipLag = true, .convertsDeleteOnReportedCopy = true, .reportsTextAtChange = true});
        auto*               app = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        ngosen::test::captureLog(true);
        typeRolledInto(app, loop, "nguoiwf ", {5});
        typeRolledInto(app, loop, "tie", {});
        app->setReportDelay(900);
        typeRolledInto(app, loop, "es", {0});
        app->setReportDelay(8);
        typeRolledInto(app, loop, "ng ", {});
        const int before = app->sent().forwardedBackSpaces;
        typeRolledInto(app, loop, "nguoiwf nguoiwf ", {5, 13});
        const auto lines = ngosen::test::capturedLog();
        ngosen::test::captureLog(false);
        check(countHaving(lines, "still short") == 1, "one late copy: the held-up report runs one wait out", join(lines));
        check(isEndsWith(app->text(), "người người "), "one late copy: the words after it keep their letters", app->text());
        check(app->sent().forwardedBackSpaces == before, "one late copy: the words after it send no backspaces", std::to_string(app->sent().forwardedBackSpaces - before));
    }

    struct KeysInWait {
        const char*           name;
        std::string           word;     // typed 30 ms apart; its last key starts the copy wait
        std::vector<uint32_t> editKeys; // the first `afterMs` after the word, the rest `gapMs` apart
        bool                  doubleSpaceToPeriod = false;
        int                   gapMs               = 30;
        int                   maxLagMs            = 45;
        std::vector<uint32_t> keysAfterWait       = {}; // typed once the wait is over, 200 ms apart
    };

    struct TypedInWait {
        std::string        text;
        ngosen::test::Path sent;
    };

    // Types into a GNOME IBus app field whose backspaces overtake commits, with the app's reports late
    // around the edit keys.
    TypedInWait typedWithKeysInWait(const KeysInWait& c, int reportDelayMs, int afterMs, int lagMs, std::vector<std::string>& lines) {
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop      loop;
        FakeResources resources;
        resources.setMacros({{"ko", "không"}});
        resources.mutableOptions().doubleSpaceToPeriod = c.doubleSpaceToPeriod;
        auto owned                                     = std::make_unique<ngosen::test::FakeApp>(
            loop, makeField("ibus", true, "antigravity-ide"),
            ngosen::test::AppQuirks{
                .reportDelayMs = 8, .lagMs = lagMs, .backspacesSkipLag = true, .convertsDeleteOnReportedCopy = true, .reportsTextAtChange = true, .showsEnter = true});
        auto*               app = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        ngosen::test::captureLog(true);
        typeRolledInto(app, loop, "nguoiwf ", {5});
        const auto before = app->sent();
        app->setReportDelay(reportDelayMs);
        for (size_t i = 0; i < c.word.size(); ++i) {
            app->type(static_cast<uint32_t>(c.word[i]));
            loop.pump(i + 1 < c.word.size() ? 30 : afterMs);
        }
        for (const uint32_t key : c.editKeys) {
            app->type(key);
            loop.pump(c.gapMs);
        }
        loop.pump(600);
        for (const uint32_t key : c.keysAfterWait) {
            app->type(key);
            loop.pump(200);
        }
        app->setReportDelay(8);
        typeRolledInto(app, loop, "ng ", {});
        lines = ngosen::test::capturedLog();
        ngosen::test::captureLog(false);
        ngosen::test::Path sent = app->sent();
        sent.surroundingDeletes -= before.surroundingDeletes;
        sent.forwardedBackSpaces -= before.forwardedBackSpaces;
        sent.surroundingChars -= before.surroundingChars;
        return {app->text(), sent};
    }

    // Keys typed during a copy wait land as they would without it, with no more deletions sent.
    void testBackspaceDuringCopyWait() {
        constexpr uint32_t       bs = ngosen::key::BackSpace;
        std::vector<std::string> lines;
        const auto               unedited = typedWithKeysInWait({"none", "tiees", {}}, 150, 40, 15, lines);
        check(unedited.text == "người tiếng ", "backspace in a copy wait: the late report alone keeps the word", unedited.text + " " + join(lines));
        const std::vector<KeysInWait> cases = {
            {"backspace", "tiees", {bs}},
            {"two backspaces", "tiees", {bs, bs}},
            {"backspace then letter", "tiees", {bs, 'n'}},
            {"enter", "tiees", {ngosen::key::Return}},
            {"letter then backspace", "tiees", {'n', bs}},
            {"tone then backspace", "tiees", {'f', bs}},
            // After an edit that ended the word, a Backspace goes as without the wait, which a slow app overtakes.
            {"enter expands a macro, then backspace", "ko", {ngosen::key::Return, bs}, false, 30, 15},
            {"space and backspace, then a toned word", "tiees", {' ', bs, ' ', 'v', 'i', 'e', 'e', 't', 'j'}},
            // The wait starts on a typed key here, not on one the replay sends.
            {"backspace after the word's only edit", "tiengs", {bs}},
            {"two backspaces after the word's only edit", "tiengs", {bs, bs}},
            {"space and backspace, then a tone", "tiees", {' ', bs, 'f'}},
            {"backspace held down", "tiees", {bs, bs, bs, bs}},
            {"space takes a macro, then backspace and space", "ko ", {bs, ' '}, true, 30, 15},
            // The second space comes after the wait, so it is typed rather than replayed.
            {"space takes a macro, then backspace and a later space", "ko ", {bs, ' '}, true, 100, 15},
            // The Backspace empties the word only when it replays, and the tone after it goes onto the word before.
            {"backspace empties a word, then a cursor move and a tone",
             "ca",
             {ngosen::key::Left, ngosen::key::Right, 'd', 'd', bs, ngosen::key::Left, ngosen::key::Right},
             false,
             30,
             45,
             {'s', ' '}},
            {"backspace empties a word after a cursor move, then a tone", "ca", {ngosen::key::Left, ngosen::key::Right, 'd', 'd', bs}, false, 30, 45, {'s', ' '}},
            // The Backspace takes the stray key off a kept word, which brings its marks back.
            {"backspace after a stray tone key", "thuwcx", {bs, 'j', ' '}},
        };
        const auto retoned = typedWithKeysInWait(cases[cases.size() - 2], 8, 40, 15, lines);
        check(retoned.text == "người cá ng ", "backspace in a copy wait: without the wait the tone goes onto the word before", retoned.text);
        const auto unstrayed = typedWithKeysInWait(cases.back(), 8, 40, 15, lines);
        check(unstrayed.text == "người thực ng ", "backspace in a copy wait: without the wait the Backspace brings the kept word back", unstrayed.text);
        for (const auto& c : cases) {
            const auto expected = typedWithKeysInWait(c, 8, 40, 15, lines);
            // A held Backspace goes out as a forwarded key, where without the wait the app got it directly.
            const int typedBackspaces = static_cast<int>(std::count(c.editKeys.begin(), c.editKeys.end(), bs));
            // A busy app shows edits later than a forwarded BackSpace waits for them.
            for (const int lagMs : {15, 45}) {
                if (lagMs > c.maxLagMs)
                    continue;
                for (const int afterMs : {10, 40, 100}) {
                    const auto got   = typedWithKeysInWait(c, 150, afterMs, lagMs, lines);
                    const auto label = std::string("backspace in a copy wait: ") + c.name + (lagMs > 15 ? ", lag " + std::to_string(lagMs) : std::string()) + " at " +
                        std::to_string(afterMs) + " ms";
                    check(got.text == expected.text, label + " lands as without the wait", got.text + " vs " + expected.text + " " + join(lines));
                    check(got.sent.surroundingChars + got.sent.forwardedBackSpaces <= expected.sent.surroundingChars + expected.sent.forwardedBackSpaces + typedBackspaces,
                          label + " sends no extra deletion",
                          std::to_string(got.sent.surroundingChars) + "/" + std::to_string(got.sent.forwardedBackSpaces) + " vs " + std::to_string(expected.sent.surroundingChars) +
                              "/" + std::to_string(expected.sent.forwardedBackSpaces));
                }
            }
        }
    }

    // A copy one key behind can hold the same number of bytes as the word, yet the deletion lands at
    // that copy's cursor, in front of the key the copy lacks.
    void testCopyBehindByAKey() {
        Field field   = surroundingOnlyField();
        field.program = "gnome-shell";
        ngosen::test::AppQuirks firefox{.reportDelayMs = 40, .convertsDeleteOnReportedCopy = true, .reportsTextAtChange = true, .deletesAtReportedCursor = true};
        FakeResources           resources;
        const auto              keys = keysOf("vieetj nam ");
        std::vector<int>        gaps(keys.size(), 150);
        gaps[4]        = 5; // t and j
        const auto run = ngosen::test::typeInAppTraced(resources, field, firefox, keys, gaps);
        check(run.text == "việt nam ", "copy behind by a key: the replacement waits for the copy to catch up", run.text);
    }

    // The copy can still end at the word before the keys just replayed, and a deletion counted on it
    // leaves part of the word in place.
    void testCopyBehindReplayedKey() {
        Field field   = surroundingOnlyField();
        field.program = "gnome-shell";
        ngosen::test::AppQuirks firefox{
            .reportDelayMs = 3, .dropsForwardedKeys = true, .convertsDeleteOnReportedCopy = true, .reportsTextAtChange = true, .keepsLastEditPerTurn = true, .turnMs = 3};
        const auto keys = keysOf("bef owr vieetj nam ");
        for (const int delay : {60, 80, 100, 120}) {
            firefox.oldTextAfterDeleteMs = delay;
            for (int gap = 5; gap <= 80; gap += 5) {
                // Slow words first, so the app counts as one that reports its edits.
                std::vector<int> gaps(keys.size(), 400);
                gaps[11] = 5;   // the second e and t: t waits behind the edit and is replayed
                gaps[12] = gap; // t and j
                FakeResources resources;
                const auto    run = ngosen::test::typeInAppTraced(resources, field, firefox, keys, gaps);
                check(run.text == "bè ở việt nam ", "copy behind a replayed key, delay " + std::to_string(delay) + ", gap " + std::to_string(gap), run.text);
            }
        }
    }

    // A report request sent right after a replayed key would replace that key's commit while the turn
    // is open, and the word loses the letter.
    void testReportRequestKeepsReplayedKey() {
        Field field   = surroundingOnlyField();
        field.program = "gnome-shell";
        ngosen::test::AppQuirks shell{
            .reportDelayMs = 5, .dropsForwardedKeys = true, .convertsDeleteOnReportedCopy = true, .reportsTextAtChange = true, .keepsLastEditPerTurn = true, .turnMs = 15};
        const auto keys = keysOf("vieetj nam ");
        for (int gap = 10; gap <= 100; gap += 5) {
            std::vector<int> gaps(keys.size(), 120);
            gaps[3] = 5;   // the second e and t: t waits behind the edit and is replayed
            gaps[4] = gap; // t and j
            FakeResources resources;
            const auto    run = ngosen::test::typeInAppTraced(resources, field, shell, keys, gaps);
            check(run.text == "việt nam ", "a report request keeps a replayed key, gap " + std::to_string(gap), run.text);
        }
    }

    // Two tone keys can reach us within one GNOME Shell turn, before the app has shown the first
    // replacement; sent at once, the app would keep only the second.
    void testReplacementsInOneTurn() {
        Field field   = surroundingOnlyField();
        field.program = "gnome-shell";
        ngosen::test::AppQuirks shell{.dropsForwardedKeys = true, .convertsDeleteOnReportedCopy = true, .keepsLastEditPerTurn = true};
        const auto              keys = keysOf("nguowfi ddoofng ");
        std::vector<int>        gaps(keys.size(), 100);
        gaps[4]  = 0; // w and f
        gaps[11] = 0; // the second o and f
        FakeResources resources;
        auto          run = ngosen::test::typeInAppTraced(resources, field, shell, keys, gaps);
        check(run.text == "người đồng ", "one turn: a replacement waits until the app shows the one before", run.text);
        // With no report in time the hold's own timer replays the held f, whose replacement holds the
        // keys after it again. The copy is stale by then, so only the timer's handling is checked here.
        shell.reportDelayMs = 30;
        FakeResources fresh;
        const int     destroyedBefore = ngosen::test::timersDestroyedInCallback;
        ngosen::test::captureLog(true);
        ngosen::test::typeInAppTraced(fresh, field, shell, keys, gaps);
        const auto lines = ngosen::test::capturedLog();
        ngosen::test::captureLog(false);
        check(countHaving(lines, "Perform replacement: ơ -> ờ") == 1, "one turn: the hold's timer replays a held tone key", join(lines));
        check(ngosen::test::timersDestroyedInCallback == destroyedBefore, "one turn: the hold's timer is not destroyed from its own callback",
              std::to_string(ngosen::test::timersDestroyedInCallback - destroyedBefore));
    }

    // An empty field reports an empty copy when it gets focus; that is all it can show before the first word.
    void testEmptyFieldFirstWord() {
        Field field           = surroundingOnlyField();
        field.preeditFallback = true;
        for (const auto& quirks : {ngosen::test::AppQuirks{.dropsForwardedKeys = true}, ngosen::test::AppQuirks{.dropsForwardedKeys = true, .reportsEmptyText = true}}) {
            realMode = ngosen::Mode::Sen;
            realtextLen.store(0);
            FakeLoop            loop;
            FakeResources       resources;
            auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, field, quirks);
            auto*               app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            ngosen::test::captureLog(true);
            state.surroundingUpdated();
            for (char c : std::string("vieetj vieetj ")) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(100);
            }
            loop.pump(300);
            const auto lines = ngosen::test::capturedLog();
            ngosen::test::captureLog(false);
            if (!quirks.reportsEmptyText) {
                check(app->text() == "việt việt " && app->sent().preedits == 0 && countHaving(lines, "Type the word in the preedit") == 0,
                      "empty field: the first word is typed in the field", app->text() + " " + join(lines));
            } else {
                check(isEndsWith(app->text(), " việt ") && countHaving(lines, "Type the word in the preedit: no text since focus") == 1,
                      "empty field: a field that only ever reports empty types its next word in the preedit", app->text() + " " + join(lines));
            }
        }
    }

    // IBus names a client "<toolkit>-im:<program>", and a snap's program repeats the snap name.
    void testIbusClientNames() {
        auto ibus = [](const std::string& program, bool surroundingText = false) { return makeField("ibus", surroundingText, program); };
        auto said = [](bool ok) { return std::string(ok ? "true" : "false"); };
        bool ok   = ngosen::hidesAddressBarFlag(ibus("gtk3-im:firefox_firefox"));
        check(ok, "IBus snap Firefox hides the address bar flag", said(ok));
        ok = ngosen::hidesAddressBarFlag(ibus("gtk3-im:firefox"));
        check(ok, "IBus Firefox hides the address bar flag", said(ok));
        ok = ngosen::typesOverPrimarySelection(ibus("gtk3-im:google-chrome"));
        check(ok, "IBus Chrome types over the primary selection", said(ok));
        ok = ngosen::appliesBackspacesLate(ibus("gtk3-im:soffice"));
        check(ok, "IBus LibreOffice applies backspaces late", said(ok));
        ok = ngosen::appliesBackspacesLate(ibus("gtk3-im:soffice_soffice"));
        check(ok, "IBus snap LibreOffice applies backspaces late", said(ok));
        ok = ngosen::ignoresForwardedKeys(ibus("gtk4-im:python3"));
        check(ok, "IBus GTK4 still ignores forwarded keys", said(ok));
        ok = ngosen::ignoresForwardedKeys(ibus("gtk3-im:firefox"));
        check(!ok, "IBus GTK3 takes forwarded keys", said(ok));
        ok = ngosen::erasesWithCommittedDel(ibus("gtk4-im:ptyxis"));
        check(ok, "IBus Ptyxis erases with a committed DEL", said(ok));
        ok = ngosen::hidesAddressBarFlag(ibus("gtk3-im:gnome-terminal-server"));
        check(!ok, "IBus terminal is not Firefox", said(ok));
        ok = ngosen::hidesAddressBarFlag(ibus("librewolf_librewolf.desktop"));
        check(ok, "a snap's desktop ID is read as its program", said(ok));
        ok = ngosen::hidesAddressBarFlag(ibus("gnome-shell"));
        check(!ok, "GNOME Shell is not Firefox", said(ok));
        ok = ngosen::appliesBackspacesLate(ibus("gtk3-im:soffice_bin"));
        check(!ok, "an underscore that does not repeat the name stays", said(ok));
        ok = ngosen::appliesBackspacesLate(makeField("dbus", true, "soffice_soffice"));
        check(!ok, "snap names are only shortened for IBus clients", said(ok));
    }

    // Terminals as each desktop names them; anything else must keep Vietnamese typing at a password prompt elsewhere.
    void testTerminalNames() {
        const std::vector<std::tuple<std::string, std::string, bool>> cases{
            {"wayland", "org.kde.konsole", true},
            {"wayland_v2", "org.kde.konsole", true},
            {"wayland", "kitty", true},
            {"wayland_v2", "Alacritty", true},
            {"wayland_v2", "com.mitchellh.ghostty", true},
            {"dbus", "gnome-terminal-server", true},
            {"dbus", "org.gnome.Terminal", true},
            {"dbus", "xfce4-terminal", true},
            {"dbus", "kgx", true},
            {"dbus", "ptyxis", true},
            {"ibus", "gtk4-im:ptyxis", true},
            {"ibus", "org.gnome.Ptyxis.desktop", true},
            {"ibus", "org.gnome.Terminal", true},
            {"ibus", "GLFW_Application", true},
            {"xim", "xterm", true},
            {"xim", "Alacritty", true},
            {"xim", "GLFW_Application", false},
            {"dbus", "org.gnome.Ptyxis", false},
            {"wayland", "xterm", false},
            {"ibus", "gnome-shell", false},
            {"wayland", "microsoft-edge", false},
            {"dbus", "firefox", false},
            {"wayland", "org.kde.kate", false},
            {"wayland", "", false},
        };
        for (const auto& [frontend, program, expected] : cases) {
            const bool ok = ngosen::runsShellOnPty(makeField(frontend, false, program));
            check(ok == expected, frontend + " " + program + (expected ? " runs a shell on a pty" : " is not a terminal"), ok ? "true" : "false");
        }
    }

    void testKittyOnX11() {
        const Field kitty = makeField("ibus", false, "GLFW_Application");
        check(ngosen::takesDoubleHyphenLiterally(kitty), "kitty on X11 keeps -- as typed", "false");
        const ngosen::test::AppQuirks quirks{.takesReleaseAsPress = true, .erasesOnDel = true, .showsEnter = true};
        for (const auto mode : {ngosen::Mode::Sen, ngosen::Mode::Preedit}) {
            const std::string name = mode == ngosen::Mode::Sen ? "Sen: " : "Preedit: ";
            const std::string text = typeGuessingInApp(kitty, mode, "tieengs vieetj\n", {.quirks = quirks, .guess = false});
            check(text == "tiếng việt\n", name + "kitty on X11 gets each letter and Enter once", text);
        }
    }

    // A terminal at a password prompt gets every key as typed; typing goes on as before once it shows input again.
    void testHiddenInput() {
        Field kitty    = makeField("wayland", false, "kitty");
        kitty.terminal = true;
        const ngosen::test::AppQuirks terminalQuirks{.erasesOnDel = true};
        for (const auto mode : {ngosen::Mode::Sen, ngosen::Mode::Preedit}) {
            realMode = mode;
            realtextLen.store(0);
            FakeLoop            loop;
            FakeResources       resources;
            auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, kitty, terminalQuirks);
            auto*               app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            const auto typeText = [&](const std::string& text) {
                for (char c : text) {
                    app->type(static_cast<uint32_t>(c));
                    loop.pump(30);
                }
            };
            const std::string name = mode == ngosen::Mode::Sen ? "Sen: " : "Preedit: ";
            ngosen::test::captureLog(true);
            typeText("tieeng");
            resources.terminalHidesInput = true;
            typeText("s");
            loop.pump(100);
            // A word already in the field stays; one in the preedit goes out as the keys typed.
            const std::string hidden = mode == ngosen::Mode::Sen ? "tiêngs" : "tieengs";
            check(app->text() == hidden, name + "keys at a hidden prompt reach the terminal as typed", app->text());
            resources.terminalHidesInput = false;
            typeText(" vieetj ");
            loop.pump(100);
            const auto lines = ngosen::test::capturedLog();
            ngosen::test::captureLog(false);
            check(app->text() == hidden + " việt ", name + "Vietnamese typing comes back after the prompt", app->text());
            check(countHaving(lines, "Terminal hides input") == 1 && countHaving(lines, "Terminal shows input again") == 1, name + "each change is logged once", join(lines));
        }

        // A Backspace after the prompt must not reopen the word typed before it.
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop      loop;
        FakeResources resources;
        Field         gnomeTerminal    = makeField("dbus", false, "gnome-terminal-server");
        gnomeTerminal.keyEventOrderFix = true;
        auto                owned      = std::make_unique<ngosen::test::FakeApp>(loop, gnomeTerminal, ngosen::test::AppQuirks{});
        auto*               app        = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        const auto typeKey = [&](uint32_t sym) {
            app->type(sym);
            loop.pump(30);
        };
        for (char c : std::string("tooi "))
            typeKey(static_cast<uint32_t>(c));
        resources.terminalHidesInput = true;
        typeKey('a');
        typeKey(ngosen::key::BackSpace);
        resources.terminalHidesInput = false;
        typeKey(ngosen::key::BackSpace);
        typeKey('s');
        loop.pump(100);
        check(app->text() == "tôis", "Backspace after a hidden prompt leaves the earlier word closed", app->text());
    }

    // GNOME Shell relays apps under their desktop file name.
    void testGnomeBrowserIds() {
        for (const char* id : {"firefox", "firefox-esr", "firefox_firefox", "org.mozilla.firefox", "zen", "app.zen_browser.zen", "librewolf", "io.gitlab.librewolf-community",
                               "waterfox", "net.waterfox.waterfox", "floorp", "one.ablaze.floorp", "mullvad-browser", "net.mullvad.MullvadBrowser", "icecat"}) {
            const bool ok = ngosen::hidesAddressBarFlag(makeField("ibus", true, std::string(id) + ".desktop"));
            check(ok, std::string("GNOME's ") + id + " is a Firefox", ok ? "true" : "false");
        }
        for (const char* id : {"org.gnome.TextEditor", "org.mozilla.Thunderbird", "zenity", "org.gnome.Epiphany"}) {
            const bool ok = ngosen::hidesAddressBarFlag(makeField("ibus", true, std::string(id) + ".desktop"));
            check(!ok, std::string("GNOME's ") + id + " is not a Firefox", ok ? "true" : "false");
        }
    }

    // VS Code reports the cursor at the start of the line and then back at the end of the word,
    // with the text unchanged; the word being typed must survive that.
    void testCursorBounceBack() {
        Field ibusEdition           = surroundingOnlyField();
        ibusEdition.preeditFallback = true;
        for (const auto& [field, quirks] :
             {std::pair{makeField("ibus", true), ngosen::test::AppQuirks{}}, std::pair{ibusEdition, ngosen::test::AppQuirks{.dropsForwardedKeys = true}}}) {
            realMode = ngosen::Mode::Sen;
            realtextLen.store(0);
            FakeLoop            loop;
            FakeResources       resources;
            auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, field, quirks);
            auto*               app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            const auto typeText = [&](const std::string& text) {
                for (char c : text) {
                    app->type(static_cast<uint32_t>(c));
                    loop.pump(100);
                }
            };
            typeText("xin v");
            loop.pump(300);
            app->moveCursor(0);
            loop.pump(30);
            app->moveCursor(5);
            loop.pump(30);
            typeText("ieetj ");
            loop.pump(300);
            check(app->text() == "xin việt ", "bounce: the cursor coming back to the word end keeps the word",
                  std::string(field.preeditFallback ? "IBus edition " : "fcitx5 ") + app->text());

            // A move that ends elsewhere is a click: the word before it is gone.
            ngosen::test::captureLog(true);
            typeText("v");
            loop.pump(300);
            app->moveCursor(0);
            loop.pump(30);
            app->moveCursor(3);
            loop.pump(30);
            typeText("ieetj");
            loop.pump(300);
            const auto lines = ngosen::test::capturedLog();
            ngosen::test::captureLog(false);
            check(app->text() == "xinieetj việt v" && countHaving(lines, "Cursor came back to the word") == 0, "bounce: a move that ends elsewhere still forgets the word",
                  std::string(field.preeditFallback ? "IBus edition " : "fcitx5 ") + app->text() + " " + join(lines));
        }
    }

    // VS Code's editor shows the cursor at the line start for a moment after a line's first letter.
    void testFirstLetterCursorBounce() {
        for (const int lateMs : {20, 36, 46}) {
            for (const bool comesBack : {true, false}) {
                realMode = ngosen::Mode::Sen;
                realtextLen.store(0);
                FakeLoop            loop;
                FakeResources       resources;
                auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("ibus", true), ngosen::test::AppQuirks{});
                auto*               app   = owned.get();
                ngosen::TypingState state(&resources, std::move(owned));
                app->attach(&state);
                app->type('t');
                loop.pump(lateMs);
                app->copyTextAfterStartCursor();
                if (comesBack) {
                    loop.pump(2);
                    app->moveCursor(1);
                }
                loop.pump(250);
                for (const char c : std::string(comesBack ? "ieengs vieetj " : "ieetj")) {
                    app->type(static_cast<uint32_t>(c));
                    loop.pump(250);
                }
                if (comesBack)
                    check(app->text() == "tiếng việt t", "first letter: the cursor coming back keeps the word", std::to_string(lateMs) + " ms: " + app->text());
                else if (lateMs > 30)
                    check(app->text() == "ieetjtt", "first letter: a cursor staying at the line start forgets the word", std::to_string(lateMs) + " ms: " + app->text());
            }
        }
    }

    // The ways out when a deletion through the surrounding text goes wrong.
    void testSurroundingFallback() {
        ngosen::test::Typed run;
        const Field         gnome = makeField("ibus", true);
        auto                lines = logLinesWhileTyping(gnome, {}, "vieetj nam ", "Path changed", &run);
        auto                off   = ngosen::test::pathMismatches(run.sent, {.surroundingDeletes = 2, .forwardedBackSpaces = 0});
        check(run.text == "việt nam " && off.empty() && lines.size() == 1, "fallback: a GNOME field deletes through its surrounding text",
              run.text + " " + join(off) + join(lines));

        // Both ways: the dropped deletion is fixed with backspaces, which then take over.
        lines = logLinesWhileTyping(gnome, {.ignoresSurroundingDel = true}, "too too ", "", &run);
        off   = ngosen::test::pathMismatches(run.sent, {.surroundingDeletes = 1});
        check(run.text == "tô tô " && off.empty() && countHaving(lines, "Surrounding text untrusted") == 1 && countHaving(lines, "Fix the dropped deletion") == 1,
              "fallback: a dropped deletion is fixed and backspaces take over", run.text + " " + join(off) + join(lines));

        // Keys typed during a wait are replayed; one that replaces through the surrounding text must not
        // lose the words replayed after it.
        for (const auto& quirks : {ngosen::test::AppQuirks{.staleReport = true, .convertsDeleteOnReportedCopy = true},
                                   ngosen::test::AppQuirks{.staleReport = true, .lagMs = 40, .convertsDeleteOnReportedCopy = true}}) {
            lines = logLinesWhileTyping(gnome, quirks, "nguyeenx vieetj tieesng ", "", &run, 20);
            check(run.text == "nguyễn việt tiếng ", "fallback: words replayed after a surrounding replacement stay whole", run.text + " " + join(lines));
        }

        // No other way and no preedit: keys go to the app as they are.
        const ngosen::test::AppQuirks dropsAll{.dropsForwardedKeys = true, .ignoresSurroundingDel = true};
        lines = logLinesWhileTyping(surroundingOnlyField(), dropsAll, "too too ", "", &run);
        off   = ngosen::test::pathMismatches(run.sent, {.surroundingDeletes = 1, .preedits = 0});
        check(run.text == "toô too " && off.empty() && countHaving(lines, "type keys as they are") == 1, "fallback: a field with no way out types raw keys",
              run.text + " " + join(off));

        // The mark holds for the app's next field too.
        {
            FakeResources resources;
            const auto    first = keysOf("too ");
            ngosen::test::typeInAppTraced(resources, surroundingOnlyField(), dropsAll, first, std::vector<int>(first.size(), 100));
            const auto next = keysOf("vieetj ");
            run             = ngosen::test::typeInAppTraced(resources, surroundingOnlyField(), dropsAll, next, std::vector<int>(next.size(), 100));
            off             = ngosen::test::pathMismatches(run.sent, {.surroundingDeletes = 0});
            check(run.text == "vieetj " && off.empty(), "fallback: the mark holds for the next field of the app", run.text + " " + join(off));
        }

        // Without a name from GNOME Shell every app looks the same, so the mark stays with the field.
        {
            FakeResources resources;
            Field         unnamed = surroundingOnlyField();
            unnamed.program       = "gnome-shell";
            const auto first      = keysOf("too too ");
            run                   = ngosen::test::typeInAppTraced(resources, unnamed, dropsAll, first, std::vector<int>(first.size(), 100));
            check(run.text == "toô too ", "fallback: an unnamed app is marked within its field", run.text);
            const auto next = keysOf("vieetj ");
            run             = ngosen::test::typeInAppTraced(resources, unnamed, {.dropsForwardedKeys = true}, next, std::vector<int>(next.size(), 100));
            off             = ngosen::test::pathMismatches(run.sent, {.surroundingDeletes = 2});
            check(run.text == "việt " && off.empty(), "fallback: the mark on an unnamed app stays out of the next app", run.text + " " + join(off));
        }

        Field preeditHost           = surroundingOnlyField();
        preeditHost.preeditFallback = true;
        lines                       = logLinesWhileTyping(preeditHost, dropsAll, "too too too ", "", &run);
        off                         = ngosen::test::pathMismatches(run.sent, {.surroundingDeletes = 1});
        check(run.text == "tô toô tô " && off.empty() && run.sent.preedits > 0 && countHaving(lines, "Type the word in the preedit: marked untrusted") == 1,
              "fallback: a host with a preedit types the next word there", run.text + " " + join(off) + join(lines));

        // A mark that comes mid-word leaves the rest of that word raw.
        lines = logLinesWhileTyping(preeditHost, dropsAll, "too toos too ", "", &run);
        off   = ngosen::test::pathMismatches(run.sent, {.surroundingDeletes = 1});
        check(run.text == "tô toôs tô " && off.empty() && countHaving(lines, "Keep the word as typed") == 1, "fallback: the rest of a word goes raw after a mark",
              run.text + " " + join(off) + join(lines));

        // Decided at the first key of each word.
        lines = logLinesWhileTyping(preeditHost, {.dropsForwardedKeys = true}, "vieetj vieetj ", "", &run);
        off   = ngosen::test::pathMismatches(run.sent, {.surroundingDeletes = 2});
        check(run.text == "việt việt " && off.empty() && countHaving(lines, "Type the word in the preedit: no text since focus") == 1,
              "fallback: the first word goes to the preedit until the field reports text", run.text + " " + join(off) + join(lines));

        Field urlField = preeditHost;
        urlField.url   = true;
        run = ngosen::test::typeInAppTraced(*std::make_unique<FakeResources>(), urlField, {.dropsForwardedKeys = true}, keysOf("vieetj vieetj "), std::vector<int>(14, 100));
        off = ngosen::test::pathMismatches(run.sent, {.surroundingDeletes = 0});
        check(run.text == "việt việt " && off.empty(), "fallback: an address bar types every word in the preedit", run.text + " " + join(off));
    }
} // namespace

namespace {
    // Backspace after a wrong tone gives the word back, which takes backspaces of ours while the user's is down.
    void testHeldBackspaceThroughGnomeShell() {
        ngosen::test::FakeResources resources;
        Field                       field = makeField("ibus", false, "Alacritty.desktop");
        field.relayedByShell              = true;
        for (const int holdMs : {12, 100}) {
            for (const auto& [typed, want] :
                 std::vector<std::pair<std::string, std::string>>{{"dduowcj <f<", "được"}, {"dduowcj <f< nam ", "được nam "}, {"nguowif <s<", "người"}, {"dduowcj <f<<", "đượ"}}) {
                std::vector<uint32_t> keys;
                for (const char c : typed)
                    keys.push_back(c == '<' ? uint32_t{ngosen::key::BackSpace} : static_cast<uint32_t>(c));
                const ngosen::test::AppQuirks shell{.keyHoldMs = holdMs, .dropsForwardedHeldKey = true};
                const std::string             text = ngosen::test::typeInApp(resources, field, shell, keys, std::vector<int>(keys.size(), 100));
                check(text == want, "GNOME Shell: " + typed + " with keys held " + std::to_string(holdMs) + " ms", text);
            }
        }
    }

    // What comes while the edit waits for the user to let go of Backspace.
    void testHeldBackspaceInterrupted() {
        const auto erase = [](int holdMs, uint64_t afterUs, const std::function<bool(ngosen::test::FakeApp&, ngosen::TypingState&)>& act, bool reports = false) {
            realMode = ngosen::Mode::Sen;
            realtextLen.store(0);
            FakeLoop      loop;
            FakeResources resources;
            // A Lark Base cell reports its text, yet takes backspaces.
            Field field                  = makeField("ibus", reports, reports ? "google-chrome.desktop" : "Alacritty.desktop");
            field.relayedByShell         = true;
            auto                   owned = std::make_unique<ngosen::test::FakeApp>(loop, field, ngosen::test::AppQuirks{.keyHoldMs = holdMs, .dropsForwardedHeldKey = true});
            ngosen::test::FakeApp* app   = owned.get();
            ngosen::TypingState    state(&resources, std::move(owned));
            app->attach(&state);
            if (reports)
                app->pageInserts("", "\u200b");
            for (const char c : std::string("12345 dduowcj \bf")) {
                app->type(c == '\b' ? uint32_t{ngosen::key::BackSpace} : static_cast<uint32_t>(c));
                loop.pump(100);
            }
            std::unique_ptr<ngosen::Timer> action;
            if (act)
                action = loop.add(ngosen::monotonicUs() + afterUs, [&](ngosen::Timer& timer) {
                    if (!act(*app, state))
                        return false;
                    timer.rearm(ngosen::monotonicUs() + 30000);
                    return true;
                });
            app->type(ngosen::key::BackSpace);
            loop.pump(2400);
            g_mouse_clicked.store(false);
            needEngineReset.store(false);
            std::string text = app->text();
            if (reports)
                text.erase(text.find("\u200b"), std::string("\u200b").size());
            return text;
        };
        std::string text = erase(1500, 0, nullptr);
        check(text == "12345 được", "GNOME Shell: a slow press of Backspace without a repeat still takes the tone back", text);
        text = erase(2300, 0, nullptr);
        check(text == "12345 duơcf", "GNOME Shell: a Backspace held on leaves the word to its repeats", text);
        text = erase(100, 20000, [](ngosen::test::FakeApp& app, ngosen::TypingState&) {
            app.focusNewFieldWith("untouched", 10);
            return false;
        });
        check(text == "untouched", "GNOME Shell: a field focused before the release is left alone", text);
        text = erase(100, 20000, [](ngosen::test::FakeApp& app, ngosen::TypingState& state) {
            needEngineReset.store(true);
            g_mouse_clicked.store(true);
            app.moveCursor(5);
            state.appReset();
            return false;
        });
        check(text == "12345 duơcf", "GNOME Shell: a click before the release drops the edit", text);
        int repeats = 0;
        text        = erase(380, 250000, [&](ngosen::test::FakeApp& app, ngosen::TypingState& state) {
            ngosen::test::FakeKey down(ngosen::key::BackSpace, false, 0, static_cast<uint32_t>(ngosen::monotonicUs() / 1000));
            state.keyEvent(down);
            if (!down.accepted())
                app.deleteSurrounding(-1, 1);
            return ++repeats < 2;
        });
        check(text == "12345 duơ", "GNOME Shell: repeats before the release erase the word as shown", text);
        text = erase(100, 20000, [](ngosen::test::FakeApp& app, ngosen::TypingState& state) {
            needEngineReset.store(true);
            g_mouse_clicked.store(true);
            app.moveCursor(5);
            state.appReset();
            app.type('x');
            return false;
        });
        check(text == "12345x duơcf", "GNOME Shell: a click and a key before the release drop the edit", text);
        text = erase(100, 20000, [](ngosen::test::FakeApp& /*app*/, ngosen::TypingState& state) {
            const auto            time = static_cast<uint32_t>(ngosen::monotonicUs() / 1000);
            ngosen::test::FakeKey ctrl(ngosen::key::Control_L, false, 0, time);
            state.keyEvent(ctrl);
            ngosen::test::FakeKey up(ngosen::key::BackSpace, true, ngosen::modifier::Ctrl, time);
            state.keyEvent(up);
            return false;
        });
        check(text == "12345 duơcf", "GNOME Shell: nothing is erased once Ctrl is down too", text);
        text = erase(100, 20000, [](ngosen::test::FakeApp& /*app*/, ngosen::TypingState& state) {
            const auto            time = static_cast<uint32_t>(ngosen::monotonicUs() / 1000);
            ngosen::test::FakeKey letter('M', false, ngosen::modifier::Shift, time);
            state.keyEvent(letter);
            ngosen::test::FakeKey up(ngosen::key::BackSpace, true, ngosen::modifier::Shift, time);
            state.keyEvent(up);
            return false;
        });
        check(text == "12345 duơcfM", "GNOME Shell: a capital typed before Backspace is up is kept", text);
        text = erase(100, 20000, [](ngosen::test::FakeApp& /*app*/, ngosen::TypingState& state) {
            state.leaveApp();
            return false;
        });
        check(text == "12345 duơcf", "GNOME Shell: another app taking over the field drops the edit", text);
        bool passedOn = false;
        text          = erase(100, 20000, [&passedOn](ngosen::test::FakeApp& /*app*/, ngosen::TypingState& state) {
            ngosen::test::FakeKey copy('c', false, ngosen::modifier::Ctrl, static_cast<uint32_t>(ngosen::monotonicUs() / 1000));
            state.keyEvent(copy);
            passedOn = !copy.accepted();
            return false;
        });
        check(text == "12345 duơcf" && passedOn, "GNOME Shell: a shortcut before Backspace is up goes straight to the app", text);
        const auto moveOnly = [](ngosen::test::FakeApp& app, ngosen::TypingState&) {
            app.moveCursor(5);
            return false;
        };
        text = erase(100, 20000, moveOnly, true);
        check(text == "12345 duơcf", "GNOME Shell: a move only the app reports drops the edit", text);
        text = erase(2300, 20000, [](ngosen::test::FakeApp& app, ngosen::TypingState&) {
            app.type('m');
            return false;
        });
        check(text == "12345 duơcfm", "GNOME Shell: a letter typed while Backspace is held on is kept", text);
        text = erase(2300, 20000, [](ngosen::test::FakeApp& app, ngosen::TypingState& state) {
            ngosen::test::FakeKey letter('m', false, 0, static_cast<uint32_t>(ngosen::monotonicUs() / 1000));
            state.keyEvent(letter);
            g_mouse_clicked.store(true);
            app.moveCursor(5);
            return false;
        });
        check(text == "12345 duơcf", "GNOME Shell: a letter typed before a click does not follow it", text);
    }

    // Both fields share the flag that says a replacement is on its way.
    void testHeldBackspaceLeftForAnotherContext() {
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop      loop;
        FakeResources resources;
        Field         field  = makeField("ibus", false, "Alacritty.desktop");
        field.relayedByShell = true;
        const auto makeApp   = [&](int holdMs) {
            return std::make_unique<ngosen::test::FakeApp>(loop, field, ngosen::test::AppQuirks{.keyHoldMs = holdMs, .dropsForwardedHeldKey = true});
        };
        auto                   leftOwned  = makeApp(2300);
        auto                   otherOwned = makeApp(12);
        ngosen::test::FakeApp* left       = leftOwned.get();
        ngosen::test::FakeApp* app        = otherOwned.get();
        ngosen::TypingState    leftState(&resources, std::move(leftOwned));
        ngosen::TypingState    state(&resources, std::move(otherOwned));
        left->attach(&leftState);
        app->attach(&state);
        for (const char c : std::string("dduowcj \bf")) {
            left->type(c == '\b' ? uint32_t{ngosen::key::BackSpace} : static_cast<uint32_t>(c));
            loop.pump(100);
        }
        const uint64_t pressedAt = ngosen::monotonicUs();
        const auto     leave     = loop.add(pressedAt + 20000, [&](ngosen::Timer&) {
            leftState.deactivate(true);
            state.activate(ngosen::Mode::Sen, true);
            for (const char c : std::string("tie")) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(50);
            }
            // The left edit's own wait ends while this one is on its way.
            loop.pump(static_cast<int>((pressedAt + 2090000 - ngosen::monotonicUs()) / 1000));
            app->type('e');
            return false;
        });
        left->type(ngosen::key::BackSpace);
        loop.pump(500);
        check(app->text() == "tiê", "GNOME Shell: an edit left behind does not stop one in the next field", app->text());
        check(left->text() == "duơcf", "GNOME Shell: the word left behind stays as shown", left->text());
    }

    // Typing over the word teaches a correction, which the third round's Space makes and Backspace takes back.
    void testToneAfterCorrectionTakenBack() {
        Field sublime            = makeField("dbus", true, "sublime_text");
        sublime.preedit          = false;
        sublime.keyEventOrderFix = true;
        for (const auto& [keys, want] :
             std::vector<std::pair<std::string, std::string>>{{"dduowcj \bf \bj \n", "được \n"}, {"nguowif \bs \bf \n", "người \n"}, {"vieetj \br \bj \n", "việt \n"}}) {
            bool        learned = false;
            std::string typed, all;
            for (int round = 0; round < 6; ++round) {
                typed += keys;
                all += want;
            }
            const GuessRun    run{.quirks = {.reportsEmptyText = true, .showsEnter = true}, .guess = false, .fix = true, .learned = &learned};
            const std::string text = typeGuessingInApp(sublime, ngosen::Mode::Sen, typed, run);
            check(text == all, "a tone key after a correction taken back: " + want, text);
        }
    }

    // The app deletes one character of keys shown as typed, while the engine may compose what is left.
    void testBackspaceIntoKeysShownAsTyped() {
        ngosen::test::FakeResources resources;
        const Field                 field = makeField("wayland", true);
        const auto                  type  = [&](const std::string& typed) {
            std::vector<uint32_t> keys;
            for (const char c : typed)
                keys.push_back(c == '<' ? uint32_t{ngosen::key::BackSpace} : static_cast<uint32_t>(c));
            return ngosen::test::typeInApp(resources, field, {}, keys, std::vector<int>(keys.size(), 20));
        };
        std::string text = type("dduoxwcj<<");
        check(text == "đưỡ", "sen: backspace into dduoxwc shows what the engine composes", text);
        text = type("thuwcx<j ");
        check(text == "thực ", "sen: a stray tone key deleted, the next one gives the word", text);
        text = type("perl<<a ");
        check(text == "pea ", "sen: backspaces into an English word keep its keys", text);
        for (const bool restores : {true, false}) {
            resources.mutableOptions().autoNonVnRestore = restores;
            for (const auto& [keys, want] : std::vector<std::pair<std::string, std::string>>{{"dduowcj <f<", "được"},
                                                                                             {"dduowcj <f< ", "được "},
                                                                                             {"dduowcj <f<<", "đượ"},
                                                                                             {"dduowcj <f<f<", "được"},
                                                                                             {"dduowcj <f <j ", "được "},
                                                                                             {"nguowif <s <f ", "người "},
                                                                                             {"mootj <f <j ", "một "},
                                                                                             {"vieecj <f <j ", "việc "},
                                                                                             {"cacs <f <s ", "các "},
                                                                                             {"bieets <r <s ", "biết "},
                                                                                             {"vieecj <fj", "việc"},
                                                                                             {"vieecj <f <<", "việc"}}) {
                text = type(keys);
                check(text == want, "sen: " + keys + " gives the reopened word its tone back" + (restores ? "" : ", keys not given back"), text);
            }
        }
        resources.mutableOptions().autoNonVnRestore = FakeResources{}.mutableOptions().autoNonVnRestore;
        resources.mutableOptions().inputMethod      = "VNI";
        for (const auto& [keys, want] : std::vector<std::pair<std::string, std::string>>{
                 {"d9uoc75 <2 <5 ", "được "}, {"nguoi72 <1 <2 ", "người "}, {"Viet65 <2 <5 ", "Việt "}, {"d9uoc75 <2<", "được"}, {"d9uoc75 <2 <<", "được"}}) {
            text = type(keys);
            check(text == want, "sen: VNI " + keys + " gives the reopened word its tone back", text);
        }
        for (const auto& [keys, want] : std::vector<std::pair<std::string, std::string>>{{"Viet65 <2026 ", "Việt2026 "}, {"Viet65 <20< <5 ", "Việt25 "}}) {
            resources.mutableOptions().autoNonVnRestore = false;
            text                                        = type(keys);
            check(text == want, "sen: VNI " + keys + " keeps the digits", text);
        }
        resources.mutableOptions().autoNonVnRestore = FakeResources{}.mutableOptions().autoNonVnRestore;
        resources.mutableOptions().inputMethod      = "Telex";
        text                                        = type("drawng<g ");
        check(text == "drăng ", "sen: a backspace into a name whose keys start an English word keeps the name", text);
    }

    // A key that breaks a Vietnamese word adds itself after the word instead of showing the keys.
    void testBreakingKeyKeepsWord() {
        ngosen::test::FakeResources resources;
        const Field                 field = makeField("wayland", true);
        const auto                  sen   = [&](const std::string& typed) {
            std::vector<uint32_t> keys;
            for (const char c : typed)
                keys.push_back(c == '<' ? uint32_t{ngosen::key::BackSpace} : static_cast<uint32_t>(c));
            return ngosen::test::typeInApp(resources, field, {}, keys, std::vector<int>(keys.size(), 20));
        };
        const auto preedit = [&](const std::string& typed) { return ngosen::test::telexOutput(resources, std::vector<uint32_t>(typed.begin(), typed.end())); };
        for (const auto& [keys, want] : std::vector<std::pair<std::string, std::string>>{
                 {"dduowjcd ", "được "}, {"yeeuvn ", "yêuvn "}, {"dduowjcd< ", "được "}, {"axit ", "axit "}, {"photoshop ", "photoshop "}}) {
            const std::string text = sen(keys);
            check(text == want, "sen: " + keys + " gives " + want, text);
        }
        for (const auto& [keys, want] : std::vector<std::pair<std::string, std::string>>{{"dduowjcd ", "đượcd "}, {"axit ", "axit "}}) {
            const std::string text = preedit(keys);
            check(text == want, "preedit: " + keys + " gives " + want, text);
        }
    }

    void testWordEndFixesKeptWord() {
        const auto sen = [](FakeResources& resources, const Field& field, const std::string& typed) {
            std::vector<uint32_t> keys;
            for (const char c : typed)
                keys.push_back(c == '<' ? uint32_t{ngosen::key::BackSpace} : c == '\n' ? uint32_t{ngosen::key::Return} : static_cast<uint32_t>(c));
            return ngosen::test::typeInApp(resources, field, {}, keys, std::vector<int>(keys.size(), 20));
        };
        FakeResources resources;
        const Field   field = makeField("wayland", true);
        for (const auto& [keys, want] : std::vector<std::pair<std::string, std::string>>{{"dduowjcd ", "được "},
                                                                                         {"dduowjcd <", "đượcd"},
                                                                                         {"dduowjcd <<s ", "đước "},
                                                                                         {"coongty ", "công ty "},
                                                                                         {"coongty <", "côngty"},
                                                                                         {"khoongg ", "không "},
                                                                                         {"khoonggg ", "khônggg "},
                                                                                         {"nguwowfii ", "người "},
                                                                                         {"thaaysy ", "thấy "},
                                                                                         {"khoongg <", "khôngg"},
                                                                                         {"dduowjcd  ", "được  "},
                                                                                         {"dduowjcd. ", "được. "},
                                                                                         {"dduowjcd, ", "được, "},
                                                                                         {"dduowjcd?", "được?"},
                                                                                         {"coongty,", "công ty,"},
                                                                                         {"dduowjcd,<", "được"},

                                                                                         {"dduowjcd2 ", "đượcd2 "},
                                                                                         {"dduowjcd x<", "được "}}) {
            const std::string text = sen(resources, field, keys);
            check(text == want, "sen: " + keys + " gives " + want, text);
        }
        Field password           = field;
        password.password        = true;
        const std::string hidden = sen(resources, password, "dduowjcd ");
        check(hidden != "được ", "sen: a password field keeps the keys typed", hidden);
        FakeResources legacy;
        legacy.mutableOptions().outputCharset = "VNI Windows";
        const std::string vniWin              = sen(legacy, field, "dduowjcd ");
        const std::string vniCase             = sen(legacy, field, "casse. ");
        check(vniCase == "case. ", "sen: a doubled tone key ends a sentence in a legacy charset", vniCase);
        check(vniWin.size() > 2 && vniWin.compare(vniWin.size() - 2, 2, "d ") == 0, "sen: a legacy charset keeps the keys typed", vniWin);
        check(ngosen::test::telexOutput(resources, std::vector<uint32_t>({'d', 'd', 'u', 'o', 'w', 'j', 'c', 'd', ' '})) == "đượcd ",
              "preedit: without surrounding text the keys stay", "");
        // Only Space needs the surrounding text, for Backspace to give the word back.
        const std::string comma = ngosen::test::telexOutput(resources, std::vector<uint32_t>({'d', 'd', 'u', 'o', 'w', 'j', 'c', 'd', ','}));
        check(comma == "được,", "preedit: punctuation drops the keys without surrounding text", comma);
        const Field       konsole = makeField("wayland", true, "org.kde.konsole");
        const std::string file    = sen(resources, konsole, "cat dduowjcd.txt");
        check(file == "cat đượcd.txt", "sen: a dot in a command line goes on a file name", file);
        Field addressBar       = field;
        addressBar.url         = true;
        const std::string host = sen(resources, addressBar, "dduowjcd.vn");
        check(host == "đượcd.vn", "sen: a dot in an address bar goes on a host name", host);
        for (const auto& [where, keys, want] : std::vector<std::tuple<const Field*, std::string, std::string>>{{&addressBar, "barre.com", "barre.com"},
                                                                                                               {&addressBar, "barre:80", "barre:80"},
                                                                                                               {&addressBar, "barre ", "bare "},
                                                                                                               {&konsole, "cat barre.txt", "cat barre.txt"},
                                                                                                               {&field, "casse. ", "case. "}}) {
            const std::string text = sen(resources, *where, keys);
            check(text == want, "sen: a doubled tone key, " + keys + " gives " + want, text);
        }
        const std::string vscode =
            ngosen::test::typeInApp(resources, makeField("wayland", true, "code"), {.keepsOnlyCommits = true},
                                    std::vector<uint32_t>({'l', 'a', 'f', ' ', 'd', 'd', 'u', 'o', 'w', 'j', 'c', 'd', '.', 't', 'x', 't'}), std::vector<int>(16, 50));
        // The first word shows that the field is a terminal.
        check(vscode == "là đượcd.txt", "sen: a dot in an editor's terminal goes on a file name", vscode);
        // The fix goes out before the Enter, except where the app could take the Enter first or lose it.
        const auto withEnter = [&resources](const Field& f, const std::string& typed) {
            std::vector<uint32_t> keys;
            for (const char c : typed)
                keys.push_back(c == '\n' ? uint32_t{ngosen::key::Return} : static_cast<uint32_t>(c));
            return ngosen::test::typeInApp(resources, f, {.showsEnter = true}, keys, std::vector<int>(keys.size(), 20));
        };
        std::string enter = withEnter(field, "dduowjcd\n");
        check(enter == "được\n", "sen: Enter drops the keys", enter);
        enter = withEnter(field, "coongty\n");
        check(enter == "công ty\n", "sen: Enter splits a word", enter);
        Field firefox            = makeField("dbus", false, "firefox");
        firefox.keyEventOrderFix = true;
        enter                    = withEnter(firefox, "dduowjcd\n");
        check(enter == "đượcd\n", "sen: Enter keeps the keys where it can overtake the commit", enter);
        enter = withEnter(konsole, "cat dduowjcd\n");
        check(enter == "cat đượcd\n", "sen: Enter keeps the last argument of a command", enter);
        // The next letter is committed at once, so it must not reach the app before an Enter the app takes late.
        const std::vector<uint32_t> busy{'d', 'd', 'u', 'o', 'w', 'j', 'c', 'd', ngosen::key::Return, 'a'};
        std::vector<int>            busyGaps(busy.size(), 60);
        busyGaps[busy.size() - 2] = 5;
        enter =
            ngosen::test::typeInApp(resources, makeField("wayland", true, "libreoffice-writer"), {.showsEnter = true, .keyLagMs = 3, .busyAfterDeletionMs = 20}, busy, busyGaps);
        check(enter == "được\na", "sen: Enter reaches an app busy with the edit before the next letter", enter);
        // Typed faster than the field reports, so the Enter goes out after an edit still waiting.
        for (const int reportMs : {30, 60, 120}) {
            enter = ngosen::test::typeInApp(resources, makeField("wayland", true, "libreoffice-writer"),
                                            {.reportDelayMs = reportMs, .showsEnter = true, .keyLagMs = 3, .busyAfterDeletionMs = 20}, busy, std::vector<int>(busy.size(), 3));
            check(enter.find("\na") != std::string::npos, "sen: an Enter sent after a slow edit reaches the app before the next letter", enter);
        }
        // Writer on Wayland shows an edit through its text only at the next key, so the next edit waits and the
        // Enter is typed during it.
        enter = ngosen::test::typeInApp(resources, makeField("wayland", true, "libreoffice-writer"), {.showsEnter = true, .keyLagMs = 3, .quietAfterDeletionMs = 300}, busy,
                                        std::vector<int>(busy.size(), 40));
        check(enter == "được\na", "sen: an Enter typed during a slow edit fixes the word", enter);
        std::vector<uint32_t> shifted = busy;
        shifted[busy.size() - 2]      = ngosen::key::Return | ngosen::test::WithShift;
        enter = ngosen::test::typeInApp(resources, makeField("wayland", true, "libreoffice-writer"), {.showsEnter = true, .keyLagMs = 3, .quietAfterDeletionMs = 300}, shifted,
                                        std::vector<int>(busy.size(), 40));
        check(enter == "đượcd\u2028a", "sen: a queued Shift+Enter keeps the word as a typed one does", enter);
        // The Enter goes out after the edit; a letter typed just then must not overtake it.
        for (const auto& [reportMs, afterMs] : std::vector<std::pair<int, int>>{{0, 20}, {0, 40}, {0, 80}, {30, 112}}) {
            std::vector<int> gaps(busy.size(), 40);
            gaps[busy.size() - 2] = afterMs;
            enter                 = ngosen::test::typeInApp(resources, makeField("wayland", true, "libreoffice-writer"),
                                                            {.reportDelayMs = reportMs, .showsEnter = true, .keyLagMs = 3, .quietAfterDeletionMs = 300}, busy, gaps);
            check(enter == "được\na", "sen: a letter typed just after an owed Enter stays behind it", enter);
        }
        {
            realMode = ngosen::Mode::Sen;
            FakeLoop                loop;
            ngosen::test::AppQuirks quirks{.showsEnter = true, .keyLagMs = 3, .busyAfterDeletionMs = 20};
            auto                    owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("wayland", true, "libreoffice-writer"), quirks);
            auto*                   app   = owned.get();
            ngosen::TypingState     state(&resources, std::move(owned));
            app->attach(&state);
            state.activate(ngosen::Mode::Sen, true);
            for (const uint32_t k : busy) {
                app->type(k);
                loop.pump(k == ngosen::key::Return ? 5 : k == 'a' ? 0 : 60);
            }
            loop.pump(25);
            check(app->text() == "được\na", "sen: a letter typed after the Enter goes out once the field shows the Enter", app->text());
        }
        for (const bool leave : {true, false}) {
            FakeLoop                loop;
            ngosen::test::AppQuirks quirks{.showsEnter = true, .keyLagMs = 3, .busyAfterDeletionMs = 20};
            auto                    owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("wayland", true, "libreoffice-writer"), quirks);
            auto*                   app   = owned.get();
            ngosen::TypingState     state(&resources, std::move(owned));
            app->attach(&state);
            state.activate(ngosen::Mode::Sen, true);
            for (const uint32_t k : busy) {
                app->type(k);
                loop.pump(k == ngosen::key::Return ? 5 : k == 'a' ? 0 : 60);
            }
            if (leave)
                app->leaveFocus(5);
            else
                state.clearAllBuffers();
            loop.pump(300);
            check(app->text() == "được\na",
                  leave ? "sen: a letter waiting behind the Enter goes out when focus bounces" : "sen: a letter waiting behind the Enter goes out on a reset", app->text());
        }
        for (const bool other : {true, false}) {
            FakeLoop                loop;
            ngosen::test::AppQuirks quirks{.showsEnter = true, .keyLagMs = 3, .busyAfterDeletionMs = 20};
            auto                    owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("wayland", true, "libreoffice-writer"), quirks);
            auto*                   app   = owned.get();
            ngosen::TypingState     state(&resources, std::move(owned));
            app->attach(&state);
            state.activate(ngosen::Mode::Sen, true);
            std::vector<uint32_t> keys = busy;
            if (!other)
                keys.back() = 'n';
            for (const uint32_t k : keys) {
                app->type(k);
                loop.pump(k == ngosen::key::Return ? 5 : k == keys.back() ? 0 : 60);
            }
            if (other) {
                app->focusNewFieldWith("OTHER:", 30);
                loop.pump(300);
                check(app->text() == "OTHER:", "sen: a letter waiting behind the Enter stays out of another field", app->text());
                continue;
            }
            realMode = ngosen::Mode::Preedit;
            state.clearAllBuffers();
            loop.pump(100);
            for (const uint32_t k : {uint32_t{'a'}, uint32_t{' '}}) {
                app->type(k);
                loop.pump(60);
            }
            realMode = ngosen::Mode::Sen;
            // Preedit cannot queue behind it, so the letter may go before the line break, but only once.
            const std::string text = app->text();
            check(text == "được\nna " || text == "đượcn\na ", "sen: a letter waiting behind the Enter goes out once on a switch to Preedit", text);
        }
        // A field that took focus away during an edit could do it again before the Enter goes out.
        const std::vector<uint32_t> bouncing{'n', 'g', 'u', 'o', 'i', 'w', 'f', ' ', 'd', 'd', 'u', 'o', 'w', 'j', 'c', 'd', ngosen::key::Return};
        enter = ngosen::test::typeInApp(resources, makeField("wayland", false, "chromium"), {.awayAfterDeletionMs = 8, .showsEnter = true}, bouncing,
                                        std::vector<int>(bouncing.size(), 60));
        check(enter == "người đượcd\n", "sen: Enter keeps the keys in a field that bounced focus", enter);
        const std::string preeditEnter = ngosen::test::telexOutput(resources, std::vector<uint32_t>({'d', 'd', 'u', 'o', 'w', 'j', 'c', 'd', ngosen::key::Return}));
        check(preeditEnter == "được", "preedit: Enter drops the keys without surrounding text", preeditEnter);
    }

    // A slow app gets the Space fix after keys typed later, which wait for it.
    void testSpaceFixInSlowApp() {
        const auto typed = [](const std::string& keys, const std::vector<int>& gaps) {
            std::vector<uint32_t> syms;
            for (const char c : keys)
                syms.push_back(c == '<' ? uint32_t{ngosen::key::BackSpace} : static_cast<uint32_t>(c));
            FakeResources           resources;
            ngosen::test::AppQuirks quirks;
            quirks.lagMs = 30;
            return ngosen::test::typeInApp(resources, makeField("wayland", true), quirks, syms, gaps);
        };
        const std::string early = typed("coongty <", std::vector<int>(9, 20));
        check(early == "côngty", "slow app: backspace right after the fix brings the word back", early);
        std::vector<int> gaps(9, 200);
        gaps.insert(gaps.end(), {2, 2, 2, 300, 0});
        const std::string later = typed("dduowjcd ddo <", gaps);
        check(later == "được đo", "slow app: backspace after a later word leaves the fixed one", later);

        // A click during the fix leaves the word: Backspace adds no edit of its own. The fake app puts the
        // late edits at the new cursor, hence the mixed text.
        realMode = ngosen::Mode::Sen;
        realtextLen.store(0);
        FakeLoop                loop;
        FakeResources           resources;
        ngosen::test::AppQuirks quirks;
        quirks.lagMs              = 60;
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("wayland", true), quirks);
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        for (char c : std::string("coongty ")) {
            app->type(static_cast<uint32_t>(c));
            loop.pump(20);
        }
        app->moveCursor(1);
        loop.pump(0);
        app->type(ngosen::key::BackSpace);
        loop.pump(300);
        check(app->text() == " tyôngt", "slow app: backspace after a click leaves the fixed word", app->text());
    }

    void testPreeditSpaceFixUndone() {
        realMode = ngosen::Mode::Preedit;
        for (const auto& [keys, committed, preedit] : std::vector<std::tuple<std::string, std::string, std::string>>{
                 {"dduowjcd ", "được ", "đượcd"}, {"coongty ", "công ty ", "côngty"}, {"leenn ", "lên ", "lênn"}, {"awnn ", "ăn ", "ănn"}}) {
            FakeLoop            loop;
            FakeResources       resources;
            auto                owned = std::make_unique<FakeHost>(loop, makeField("wayland", true));
            FakeHost*           host  = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            host->setSurrounding("", 0, 0);
            state.surroundingUpdated();
            const PreeditReopen r      = backspaceAfterPreeditCommit(state, *host, keys, committed);
            const auto          length = static_cast<int>(ngosen::utf8::length(committed));
            check(join(host->commits()) == "['" + committed + "']", "preedit: " + keys + " commits " + committed, join(host->commits()));
            check(r.bsAccepted && r.deletes.size() == 1 && r.deletes[0] == std::make_pair(-length, static_cast<unsigned int>(length)),
                  "preedit: backspace takes " + committed + " back", std::to_string(r.deletes.size()));
            check(r.preedit == preedit, "preedit: backspace brings back " + preedit, r.preedit);
        }
    }

    void testEnglishWordKeepsDoubledLetter() {
        const auto typed = [](const std::string& word, uint32_t end) {
            std::vector<uint32_t> keys(word.begin(), word.end());
            keys.push_back(end);
            return keys;
        };
        ngosen::test::FakeResources resources;
        const Field                 field = makeField("wayland", true);
        for (const uint32_t end : {uint32_t{ngosen::key::space}, uint32_t{ngosen::key::Return}}) {
            const auto        keys = typed("issue", end);
            const std::string sen  = ngosen::test::typeInApp(resources, field, {}, keys, std::vector<int>(keys.size(), 20));
            check(sen.rfind("issue", 0) == 0, "sen: issue keeps both letters before key " + std::to_string(end), sen);
            const std::string preedit = ngosen::test::telexOutput(resources, keys);
            check(preedit.rfind("issue", 0) == 0, "preedit: issue keeps both letters before key " + std::to_string(end), preedit);
        }
        ngosen::test::FakeResources noMacros;
        noMacros.mutableOptions().enableMacro = false;
        const auto        enterKeys           = typed("issue", ngosen::key::Return);
        const std::string senNoMacros         = ngosen::test::typeInApp(noMacros, field, {}, enterKeys, std::vector<int>(enterKeys.size(), 20));
        check(senNoMacros.rfind("issue", 0) == 0, "sen: issue keeps both letters before Enter with macros off", senNoMacros);
        const std::string tab = ngosen::test::telexOutput(resources, typed("issue", ngosen::key::Tab));
        check(tab.rfind("issue", 0) == 0, "preedit: issue keeps both letters before Tab", tab);
        const auto        keys = typed("tesst", ngosen::key::space);
        const std::string sen  = ngosen::test::typeInApp(resources, field, {}, keys, std::vector<int>(keys.size(), 20));
        check(sen == "test ", "sen: a doubled key still undoes the tone", sen);
    }

    enum class Reload {
        None,
        Guarded
    };

    struct ReloadRun {
        std::string text;
        bool        heldBeforeReload = false;
        bool        heldAfterEnd     = true;
        bool        heldAfterReset   = true;
    };

    // Types before, reloads the settings as a shell does between keys, then types after.
    ReloadRun typeAcrossReload(ngosen::Mode mode, const std::string& before, Reload reload, const std::string& after) {
        realMode = mode;
        realtextLen.store(0);
        FakeResources resources;
        resources.mutableOptions().enableMacroInOffMode = true;
        resources.setMacros({{"vn", "việt nam"}});
        FakeLoop               loop;
        auto                   owned = std::make_unique<ngosen::test::FakeApp>(loop, makeField("ibus", true), ngosen::test::AppQuirks{});
        ngosen::test::FakeApp* app   = owned.get();
        ngosen::TypingState    state(&resources, std::move(owned));
        app->attach(&state);
        const auto typeText = [&](const std::string& text) {
            for (const char c : text) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(100);
            }
        };
        ReloadRun run;
        typeText(before);
        run.heldBeforeReload = state.holdsWord();
        if (reload == Reload::Guarded && !state.holdsWord())
            state.setEngine();
        typeText(after);
        loop.pump(300);
        run.text         = app->text();
        run.heldAfterEnd = state.holdsWord();
        state.reset();
        run.heldAfterReset = state.holdsWord();
        return run;
    }

    struct StillReportRun {
        std::string text;
        std::string log;
    };

    const std::string issue1410Keys = "ddang vieest tieengs vieejt thif tuwj duwng nos ko vieest dduowjc nuwax ";

    // Types keys gapMs apart into herdr-app on Hyprland, the app behaving as quirks say and reporting
    // reportsAtFocus times before the first key; with unfreezeAt, its report follows the text again from that key on.
    StillReportRun typeIssue1410(const ngosen::test::AppQuirks& quirks, size_t unfreezeAt = std::string::npos, const std::string& keys = issue1410Keys, int gapMs = 60,
                                 int reportsAtFocus = 0) {
        realMode = ngosen::Mode::Sen;
        FakeLoop      loop;
        FakeResources resources;
        resources.mutableOptions().chatShorthand = true;
        Field field                              = makeField("wayland_v2", true, "herdr-app");
        field.preedit                            = true;
        auto                owned                = std::make_unique<ngosen::test::FakeApp>(loop, field, quirks);
        auto*               app                  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        state.activate(ngosen::Mode::Sen, false);
        for (int i = 0; i < reportsAtFocus; ++i) {
            app->moveCursor(0);
            loop.pump(1);
        }
        loop.pump(100);
        for (size_t i = 0; i < keys.size(); ++i) {
            if (i == unfreezeAt)
                app->unfreeze();
            app->type(static_cast<uint32_t>(keys[i]));
            loop.pump(gapMs);
        }
        loop.pump(1500);
        return {app->text(), resources.recorder().dump()};
    }

    size_t countLines(const std::string& log, const std::string& kind, const std::string& part) {
        size_t count = 0;
        for (size_t at = 0; at < log.size();) {
            const size_t      end  = std::min(log.find('\n', at), log.size());
            const std::string line = log.substr(at, end - at);
            if (line.find("\t" + kind + "\t") != std::string::npos && line.find(part) != std::string::npos)
                ++count;
            at = end + 1;
        }
        return count;
    }

    // Types in herdr-app, then in another field, then in herdr-app again; returns the typing log.
    std::string typeBackInFrozenField() {
        realMode = ngosen::Mode::Sen;
        FakeLoop      loop;
        FakeResources resources;
        resources.mutableOptions().chatShorthand = true;
        Field field                              = makeField("wayland_v2", true, "herdr-app");
        field.preedit                            = true;
        ngosen::test::AppQuirks quirks;
        quirks.frozenText         = "https://localhost:5000/admin/dois-tra/chi-tiet/123";
        quirks.frozenCursor       = 23;
        auto                owned = std::make_unique<ngosen::test::FakeApp>(loop, field, quirks);
        auto*               app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        state.activate(ngosen::Mode::Sen, false);
        loop.pump(100);
        const auto type = [&](const std::string& keys) {
            for (const char key : keys) {
                app->type(static_cast<uint32_t>(key));
                loop.pump(60);
            }
            loop.pump(1500);
        };
        type("ddang vieest tieengs vieejt ");
        app->unfreeze();
        app->focusNewFieldWith("B ", 300);
        loop.pump(400);
        type("thif tuwj ");
        app->freeze(quirks.frozenText, quirks.frozenCursor);
        app->focusNewFieldWith("", 300);
        loop.pump(400);
        type("duwng nos ko vieest dduowjc nuwax ");
        return resources.recorder().dump();
    }

    // herdr-app on Hyprland reports the same old text after every key (#1410). A letter of it after the
    // cursor is no sign of a click back before the word being typed, and waiting for it only delays.
    void testFrozenReport() {
        ngosen::test::AppQuirks frozen;
        frozen.frozenText   = "https://localhost:5000/admin/dois-tra/chi-tiet/123";
        frozen.frozenCursor = 23;
        const auto run      = typeIssue1410(frozen);
        check(run.text == "đang viết tiếng việt thì tự dưng nó không viết được nữa ", "a field that reports one old text: words typed while a fix waits", run.text);
        const size_t edits = countLines(run.log, "edit", "");
        const size_t waits = countLines(run.log, "edit", "wait=copy");
        const size_t quick = countLines(run.log, "edit", "wait=none ended=timer after 40 ms");
        check(countLines(run.log, "still", "same text") == 1 && edits > 4 && waits == 2 && quick == edits - 2,
              "a field that reports one old text: only the first two fixes wait for it",
              std::to_string(waits) + " waits, " + std::to_string(quick) + " quick of " + std::to_string(edits) + "\n" + run.log);
        // Two reports after our commits tell that apart from a late one, so the second word may still go raw.
        const auto early = typeIssue1410(frozen, std::string::npos, "ddi dduowjc dduowjc ", 100);
        check(early.text == "đi được được ", "a field that reports one old text: the first words", early.text);
        const std::string returned = typeBackInFrozenField();
        check(countLines(returned, "still", "same text") == 2, "a field that reports one old text: found again after another field", returned);
        const auto back = typeIssue1410(frozen, 40);
        check(countLines(back.log, "still", "changed") == 1, "a field that reports one old text: waits again once its report changes", back.log);

        // Apps that report late or leave out a change still report the text in the end.
        std::vector<std::pair<std::string, ngosen::test::AppQuirks>> late(6);
        late[0].first                            = "old text until the next key";
        late[0].second.repeatsOldTextAfterDelete = true;
        late[1].first                            = "one change late";
        late[1].second.staleReport               = true;
        late[2].first                            = "nothing after a deletion";
        late[2].second.reportsNothingAfterDelete = true;
        late[3].first                            = "80 ms late";
        late[3].second.reportDelayMs             = 80;
        late[4].first                            = "busy after a deletion";
        late[4].second.busyAfterDeletionMs       = 150;
        late[5].first                            = "an empty field";
        late[5].second.reportsEmptyText          = true;
        for (const auto& [what, quirks] : late) {
            const auto other = typeIssue1410(quirks);
            check(countLines(other.log, "edit", "") > 4 && countLines(other.log, "still", "") == 0, "a field that reports " + what + " is not taken for one that never changes",
                  other.log);
        }
        ngosen::test::AppQuirks repeated;
        repeated.textAfterCursor = " end";
        repeated.reportDelayMs   = 80;
        const auto atFocus       = typeIssue1410(repeated, std::string::npos, issue1410Keys, 60, 3);
        check(countLines(atFocus.log, "edit", "") > 4 && countLines(atFocus.log, "still", "") == 0,
              "a field that reports three times at focus, then late, is not taken for one that never changes", atFocus.log);

        // Fields that repeat the text from before a deletion until a later key or a request.
        std::vector<std::string> lines;
        auto                     text = typedWithBackspaces(makeField("dbus", true, "someapp"), {.repeatsOldTextAfterDelete = true}, "vieetj nam tieesng tooi ", 400, lines);
        check(countHaving(lines, "Report never changes") == 0, "a field that repeats old text until the next key is not taken for one that never changes",
              text + " " + join(lines));
        text = typedWithBackspaces(makeField("fcitx4", true, "firefox"),
                                   {.repeatsOldTextAfterDelete = true, .keysBeforeNewReport = 99, .emptyCommitsBeforeReport = 1, .reportsOnlyWhenAsked = true},
                                   "a tieengs vieetj nam tieengs vieetj ", 120, lines);
        check(countHaving(lines, "Report never changes") == 0, "a field that reports only when asked is not taken for one that never changes", text + " " + join(lines));
    }

    void testHoldsWordAcrossReload() {
        const auto sen = typeAcrossReload(ngosen::Mode::Sen, "vie", Reload::Guarded, "etj ");
        check(sen.heldBeforeReload, "holdsWord: sen word in progress", sen.text);
        check(!sen.heldAfterEnd, "holdsWord: sen word ended by Space", sen.text);
        check(sen.text == "việt ", "holdsWord: guarded reload keeps the sen word", sen.text);

        const auto english = typeAcrossReload(ngosen::Mode::Off, "vn", Reload::Guarded, " ");
        check(english.heldBeforeReload, "holdsWord: English macro abbreviation in progress", english.text);
        check(!english.heldAfterEnd, "holdsWord: English word ended by Space", english.text);
        check(english.text == "việt nam ", "holdsWord: guarded reload keeps the macro", english.text);

        const auto open = typeAcrossReload(ngosen::Mode::Sen, "", Reload::None, "vie");
        check(open.heldAfterEnd && !open.heldAfterReset, "holdsWord: reset() ends the word", open.text);
    }
}

int main() {
    testHeldBackspaceThroughGnomeShell();
    testHeldBackspaceInterrupted();
    testHeldBackspaceLeftForAnotherContext();
    testToneAfterCorrectionTakenBack();
    testBackspaceIntoKeysShownAsTyped();
    testBreakingKeyKeepsWord();
    testWordEndFixesKeptWord();
    testPreeditSpaceFixUndone();
    testTerminalTakesFixBack();
    testSpaceFixInSlowApp();
    testEnglishWordKeepsDoubledLetter();
    testHoldsWordAcrossReload();
    testQuirks();
    testPreeditTelex();
    testPreeditEnterAfterCommit();
    testAutoCapitalize();
    testCapitalSwitchesAreSeparate();
    testAutoCapitalizeByField();
    testResetAfterAppCommit();
    testLogHidesPasswords();
    testCapitalizeStartOfText();
    testDiacriticGuess();
    testChatWordsStay();
    testWideFixingLeavesToneless();
    testPutBackWordStaysUnderWideFixing();
    testToneKeySlipFollowsFixing();
    testFixesThroughIbus();
    testFixWithPreeditInReport();
    testFixesByQueuedKeys();
    testFixesInOffice();
    testMisspellingBecomesTheWordMeant();
    testMisspellingOverSelection();
    testMisspellingLeavesOwnWordsWithoutGuessing();
    testSpaceFixGivenBackInWriter();
    testReopenedWordGoesOnFromItsKeys();
    testHornTakenBackIsNotFixed();
    testWordErasedBackToGoesOn();
    testOnlyTheWordErasedBackToGoesOn();
    testNoTextKeptFromPassword();
    testWordErasedBackToBesideRepeatedLetters();
    testReopenedWordAfterFocusBounce();
    testWordReopenedInWriter();
    testMisspellingGivenBackAfterSlowPage();
    testClickAfterSlowPageGivesNothingBack();
    testNothingGivenBackForDroppedFix();
    testLateReportIsNoHiddenSpace();
    testOldReportAfterFixIsNoHiddenSpace();
    testReportOfDeletionAloneIsNoHiddenSpace();
    testSameWordElsewhereIsNotReopenedInWriter();
    testCellWithSameTextHidesNoSpace();
    testTypoFixAddsNoMarks();
    testGuessProbeLearnsNothing();
    testGuessKeepsEnglishWords();
    testGuessThroughFirefoxResets();
    testFixingDefaultsToTheStrongest();
    testGuessKeepsPlainWordsAmongMarkedOnes();
    testRevertKey();
    testSenForwards("wayland", true);
    testSenForwards("wayland_v2", true);
    testSenForwards("xim", false);
    for (const char* frontend : {"wayland", "wayland_v2", "dbus"})
        testSenDeletesReportedWord(frontend);
    testFirefoxDeletesThroughSurrounding();
    testMessengerCommitsAfterSurroundingDelete();
    testEmptiedFieldCommitsAtOnce();
    testForwardedKeysNewerThanTyped();
    testShellPressedBackspacesForXim();
    testKeyDuringReplacement();
    testCommitAfterTheReport();
    testCommitAfterFieldRefocus();
    testEmptiedCellDeletesThroughSurrounding();
    testDecomposedToneInAnyApp();
    testKeyTypedBeforeCommitArrived();
    testGnomeKeyDuringTimedWaitJoinsCommit();
    testEnterDuringTimedWaitFollowsCommit();
    testLetterAfterForwardedEnterStaysBelow();
    testBackspaceDuringTimedWaitFollowsCommit();
    testHeldSpaceCountsForDoubleSpace();
    testFirstPageEditHoldsKeys();
    testPageEditInterruptedByAnotherContext();
    testDoubleHyphen();
    testSymbolMacro();
    testSymbolMacroAtFieldStart();
    testMixedMacro();
    testFrozenReport();
    testHeldSpaceReopensWord();
    testCommitAfterEditorRedraw();
    testCommitWaitsForEditorRefocus();
    testCommitWaitsForEditorToStay();
    testEditorLeavingPerDeletionTypesInField();
    testKeyWhileEditorIsAwayKeepsTheWord();
    testDeletedLetterAlsoAfterCursor();
    testEchoInsideReportedWord();
    testOldLetterAfterCursor();
    testEarlyReportInComposerKeepsCommitOverFocusLoss();
    testBouncingEditorOverIBusSlowDeletion();
    testLateBackspaceAfterBounce();
    testBackspaceCommitCheck();
    testBouncingComposerTwoCharEdits();
    testForwardedBackspaceAfterLostRelease();
    testRefocusingComposerCommitsAtOnce();
    testCommitClearOfUpdateAfterBackspace();
    testCommitAfterReportBurst();
    testStrayKeyDuringBounce();
    testKeyNeverShown();
    testFirstWordEmptiesBouncingField();
    testTypeOverSelectionInSteps();
    testQuickSwitchesNoRedrawWait();
    testRedrawWaitEndsInFieldThatStays();
    testCellMovesNoRedrawWait();
    testLateEmptyCellAfterFirstLetter();
    testLateEmptyFieldStillClick();
    testCellWithTextBeforeFirstLetterShows();
    testQuickSwitchToBlankField();
    testCellOpenedByFirstKey();
    testFirstKeyBeforeFocusMidText();
    testFirstKeyTypedWhileAway();
    testKeyInFocusGapNotTakenAsAway();
    testFcitx4FirefoxCommitsBeforeLateReport();
    testFcitx4FirefoxBackspacesOvertakeOnce();
    testFcitx4FirefoxBackspaceErasesWholeCommit();
    testMacroInOffTakesTheKeysTyped();
    testMacroInOffMatchesKeysThatWouldCompose();
    testMacroInOffTakesBracketsAsTyped();
    testEachTypingHasItsOwnMacros();
    testSymbolMacroBehindPlaceholder();
    testSymbolMacroInOff();
    testMacroInOffLeavesCommandsAndAppsSetToOff();
    testMacroInOffFollowsTheField();
    testFcitx4FirefoxMacroInOffWaitsFull();
    testMacroInOffThroughFirefoxResets();
    testCellOpenedByFirstKeyNoSurrounding();
    testCellLetterWithNoKey();
    testPageClearedWithoutFocusChange();
    testPageKeepsOwnText();
    testFieldEmptiedAfterEachKey();
    testMacroKeepsSpace();
    testMacroBeforeEnter();
    testEnterKeepsSelectedSuggestion();
    testMacroEnterReachesAppOnce();
    testEnterDuringReplacement();
    testLockWord();
    testExtraKeysKept();
    testLockWordToggles();
    testLockKeyShortcutInPreedit();
    testLockWordToggleEdges();
    testLockWordPreedit();
    testRetoneAtWordEndInBothModes();
    testAutoMarkAtWordEndInBothModes();
    testCommitBufferForEnter();
    testRestoreBeforeDigitWhileTyping();
    testEnglishWordBeforeQueuedSpace();
    testSlowBackspaceOverIbus();
    testSlowBackspaceOnWlroots();
    testFieldDroppingSurroundingAfterDelete();
    testSnapFirefoxReportingLate();
    testFirefoxDeletionOvertakesLetter();
    testLibreOfficeDropMarksOneDocument();
    testFirefoxDbusUnansweredMarksOneField();
    testFirefoxDbusFieldMarkScope();
    testOnlySurroundingFieldIgnoresLateAnswers();
    testTypingLogNamesWhyKeysGoRaw();
    testLibreOfficeBufferedLetters();
    testFirefoxResetAfterSpaceFix();
    testLateCopiesRecoverOnWlroots();
    testLockWordNotOnChord();
    testMacroCapitalized();
    testMacroKeyCase();
    testChatShorthand();
    testDocumentedExamples();
    testBackspaceIntoLastWord("wayland", true);
    testBackspaceIntoLastWord("wayland", false);
    {
        // On an X11 session XIM clients get our backspaces as XTEST presses.
        setXTestSenderForTest([](int) { return true; });
        ngosen::test::AppQuirks xtest;
        xtest.takesXTest = true;
        testBackspaceIntoLastWord("xim", false, xtest);
        setXTestSenderForTest({});
    }
    testBackspaceIntoCommittedText();
    testBackspaceIntoWordBeforeNbsp();
    testBackspaceIntoWordAfterFocusBounce();
    testBackspaceIntoWordFieldDropped();
    testBackspaceAfterMovingAway();
    testBackspaceAfterCtrlBackspace();
    testResentBackspace();
    testGtk4DeletesSurrounding();
    testSilentFieldGetsBackspaces();
    testRefocusKeepsReport(true);
    testRefocusKeepsReport(false);
    testSdlGetsNoForwardedBackspace();
    testTerminalErasesWithCommittedDel();
    testSenWithoutSentKeys();
    testGameErasingOncePerFrame();
    testPacedKeysStopAtFocusLoss();
    testKeysDuringWineReplacement();
    testCursorAheadOfTextIsNotADroppedDeletion();
    testCursorFollowingTheCommitKeepsTheWord();
    testCursorPastOnlyErasesInFirefox();
    testRecorderKeepsTheReplacement();
    testRecorderNotesFieldSwitch();
    testRecorderHidesPasswords();
    testRecorderMarksTerminal();
    testRecorderMarksAddressBar();
    testRecorderKeepsOneEventPerLine();
    testRecorderLimits();
    testRecorderSkipsRepeatedReports();
    testFirstWordAfterTab();
    testLateBackspaceAfterTab();
    testTabLeavesRedrawingField();
    testLaterWordInSilentField();
    testEmptyFieldReplacedDuringCommit();
    testEmptiedLineMarkKeepsCommit();
    testKeyWhileCopyMissing();
    testStaleCopyBeforeRightOne();
    testKeyAfterStaleCopy();
    testBackspaceErasesKeyWhileCopyMissing();
    testStaleReportAfterBounceKeepsCommit();
    testHeldKeysSkipClickedField();
    testKeyReachesFieldReportingLate();
    testBackspaceKeepsHeldFieldAction();
    testSelectionIsNotStaleCopy();
    testBackspaceTakesBackHeldToneKey();
    testFocusBounce();
    testReportsBehindAfterBounce();
    testShortReportAfterBounce();
    testDoubtfulWordSettles();
    testDoubtOutlastsQueuedBackspace();
    testClickCellOpenedByKey();
    testTypingIntoSuggestion();
    testClickAfterTypingIsNotSuggestion();
    testHomeDictionaryPath();
    testWithoutToneMark();
    testBackspaceRemovesTone(true);
    testBackspaceRemovesTone(false);
    testPreeditBackspaceRemovesTone();
    testPreeditBackspaceReopensWord();
    testModifierTapKeepsWord();
    testSurroundingQuirksBreakText();
    testSuggestion();
    testCompletionReportedAsSelectionOnly();
    testCompletionTakenAwayLate();
    testMouseSelectionIsNoCompletion();
    testCompletionThatStays();
    testCompletionThatStaysAtSpace();
    testCompletionFieldStopsReporting();
    testOldReportIsNoCompletion();
    testSelectionAfterSameWord();
    testCompletionReportedLate();
    testPathCheck();
    testSurroundingCheck();
    testSurroundingFallback();
    testEmptyFieldFirstWord();
    testSlowReport();
    testStaleCopyBeforeReplacement();
    testReplacementFailures();
    testReplacementsInOneTurn();
    testFirefoxReportsOnlyAfterCommit();
    testReportRequestKeepsNextEdit();
    testAnsweringAppGetsPlainCount();
    testSplitTimerSurvivesReplay();
    testSplitOutlastsFocusBounce();
    testCursorPastOnBusyPage();
    testSplitWaitFollowsEchoes();
    testAutofillTailCommitsWithDeletion();
    testFirefoxLinkAfterCursorIsNoAutofill();
    testRecorderNotesHowEditsWent();
    testSelectedTailGoesFirst();
    testReportRequestIsNotInput();
    testNoCopyWaitForBackspaceField();
    testChromiumAddressBarUnderGnome();
    testStepBackDuringCopyWaitIsTheApps();
    testStepBackAfterBackspacesShowedIsTheApps();
    testStepBackBeforeLateBackspacesIsTheApps({.reportDelayMs = 25, .backspaceLagMs = 70, .leavesCaretOneBack = true, .caretBackAfterMs = 37}, 20);
    testStepBackBeforeLateBackspacesIsTheApps({.reportDelayMs = 70, .lagMs = 60, .backspaceLagMs = 20, .leavesCaretOneBack = true, .caretBackAfterMs = 15}, 40);
    // The letter and the step back can come in one report.
    testStepBackBeforeLateBackspacesIsTheApps({.reportDelayMs = 70, .backspaceLagMs = 45, .leavesCaretOneBack = true, .caretBackAfterMs = 37}, 160, "tiee ddaay", "tiee đây");
    // So can the end of one edit, the next letter and its step back.
    testStepBackBeforeLateBackspacesIsTheApps({.reportDelayMs = 120, .lagMs = 60, .backspaceLagMs = 45, .leavesCaretOneBack = true, .caretBackAfterMs = 15}, 85,
                                              "nhays chuwx vieetj ", "nháy chữ việt ", "antigravity-ide");
    testStepBackAfterShownBackspaceTeaches();
    testStepBackFromOurBackspaceTeachesNothing(40);
    testStepBackFromOurBackspaceTeachesNothing(0);
    testMissingReportAfterReplay();
    testCopyWaitEndsOnInvalidReport();
    testCopyBehindByAKey();
    testCopyBehindReplayedKey();
    testReportRequestKeepsReplayedKey();
    testLateCopyKeepsSurroundingPath();
    testRolledKeysWaitForIbusCopy();
    testCaretLeftOneBackNeedsNoCopyWait();
    testCaretStepBackDueTakesBackspaces();
    testOtherStepsBackTeachNothing();
    testCopyWaitsRunOutPerField();
    testFocusLossLogsDroppedKeys();
    testStarvedStretchKeepsCopyWait();
    testLateBackspacesLeaveNoMark();
    testOneLateCopyKeepsWaiting();
    testSlowCopyGetsLongerWait();
    testSlowCopyAfterRefocus();
    testBackspaceDuringCopyWait();
    testNoCopyWaitWithoutBackspaces();
    testFirefoxOnPlasmaDeletesThroughSurrounding();
    testLineBreakPastTheWord();
    testLongTurnKeepsTheEdit();
    testBackspaceBetweenSplitEdits();
    testShortWaitOverGnome();
    testCopyWaitEndsAfterTheReport();
    testKeyWaitsForCommitText();
    testEditBeforeOtherText();
    testCursorMovesBeforeEditText();
    testCursorBounceBack();
    testFirstLetterCursorBounce();
    testIbusClientNames();
    testGnomeBrowserIds();
    testTerminalNames();
    testKittyOnX11();
    testHiddenInput();
    testAutofillMark();
    testReportWithNextKey();
    testSilentFromFirstDeletion();
    testBothPathsInOneWord();
    testBackspacePathDuringLongCheck();
    testLateReportAfterBackspace();
    testPageFocusedRightAfterAddressBar();
    testDroppedDeletionInLongCheck();
    testDroppedDeletionKeptAcrossFocus();
    testRelayedAppMarkEndsWithField();
    testXtermKeepsOnlyCommits();
    testMacroLinesBehindText();
    testKeysDuringLineRepair();
    testMacroOfSeveralLines();
    testXtermLearnedApp();
    testWebTerminalNames();
    testDeleteIsNoXtermLetter();
    testXtermFirstWords();
    testXtermRememberedAfterFocus();
    testXtermResetCommitsPreedit();
    testTypedBackspaceIsNotHiddenLetter();
    testFirstLettersSkipDroppedKeys();
    testShortDeletion();
    testCheckAcrossLateAppName();
    testEditsDuringLongCheck();
    testLongCheckLeavesFocus();
    testUnansweredChecksLeaveNoMark();
    testTeencodePerApp();
    testOwnInputMethodAndCharset();
    testBracketTypedTwice();
    testShortFinals();
    testShortOnsets();
    testShortTypingInVni();
    testAutoRestoreChecksTheDictionary();
    testBackspaceInStretchedWordSen();
    check(ngosen::test::timersDestroyedInCallback == 0, "no timer is destroyed from its own callback", std::to_string(ngosen::test::timersDestroyedInCallback));
    if (failures == 0)
        std::cout << "all core typing checks passed\n";
    return failures == 0 ? 0 : 1;
}
