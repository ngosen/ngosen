/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
// Text typed in English, offered for retyping when Vietnamese comes on.
#include "fake-app.h"
#include "fake-engine.h"
#include "fake-host.h"

#include "ngosen-globals.h"
#include "ngosen-keysym.h"
#include "ngosen-state.h"
#include "ngosen-xtest.h"

#include <functional>
#include <iostream>
#include <memory>
#include <string>

using ngosen::Field;
using ngosen::Mode;
using ngosen::test::AppQuirks;
using ngosen::test::FakeApp;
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

    Field makeField(const std::string& frontend, bool surroundingText) {
        Field field;
        field.frontend        = frontend;
        field.surroundingText = surroundingText;
        field.preedit         = true;
        return field;
    }

    void noteWhileOff(ngosen::TypingState& state, uint32_t sym, uint32_t states = 0) {
        FakeKey down(sym, false, states);
        state.noteKeyWhileOff(down);
        FakeKey up(sym, true, states);
        state.noteKeyWhileOff(up);
    }

    void noteWhileOff(ngosen::TypingState& state, const std::string& text) {
        for (const char c : text)
            noteWhileOff(state, static_cast<uint32_t>(c));
    }

    // Ngó Sen is switched on in a field that has text typed while it was off.
    std::string offerAfter(const std::function<void(ngosen::TypingState&)>& typeWhileOff, Field field = makeField("wayland", true), const char* before = nullptr) {
        realMode = Mode::Off;
        FakeLoop      loop;
        FakeResources resources;
        field.preedit             = true;
        auto                owned = std::make_unique<FakeHost>(loop, field);
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        if (before)
            host->setSurrounding(before, static_cast<unsigned int>(std::string(before).size()));
        typeWhileOff(state);
        state.activate(Mode::Sen, false);
        state.offerRetype();
        loop.pump(150);
        if (!host->showsCandidates())
            return host->status().empty() ? "(no offer)" : "(retyped)";
        return host->labels().empty() ? "(empty)" : host->labels()[0];
    }

    void testOffer() {
        auto offer = offerAfter([](auto& s) { noteWhileOff(s, "tieengs vieetj"); });
        check(offer == "(retyped)", "text where every word takes marks is retyped at once", offer);

        offer = offerAfter([](auto& s) { noteWhileOff(s, "abc tieengs vieetj"); });
        check(offer == "abc tieengs vieetj → abc tiếng việt", "a word without marks makes it an offer", offer);

        offer = offerAfter([](auto& s) { noteWhileOff(s, "Vieetj Nam"); });
        check(offer == "Vieetj Nam → Việt Nam", "capitals keep their case", offer);

        offer = offerAfter([](auto& s) { noteWhileOff(s, "hello world"); });
        check(offer == "(no offer)", "text that Telex leaves alone gets no offer", offer);

        offer = offerAfter([](auto& s) {
            noteWhileOff(s, "vieetjx");
            noteWhileOff(s, ngosen::key::BackSpace);
        });
        check(offer == "(retyped)", "backspace removes the last noted character", offer);

        offer = offerAfter([](auto& s) {
            noteWhileOff(s, "abcd ");
            noteWhileOff(s, 'a', ngosen::modifier::Ctrl);
            noteWhileOff(s, "vieetj");
        });
        check(offer == "(retyped)", "a shortcut starts the text over", offer);

        offer = offerAfter([](auto& s) {
            noteWhileOff(s, "abcd ");
            noteWhileOff(s, ngosen::key::Left);
            noteWhileOff(s, "vieetj");
        });
        check(offer == "(retyped)", "moving the cursor starts the text over", offer);

        offer = offerAfter([](auto& s) {
            noteWhileOff(s, "vieetj");
            s.forgetKeysWhileOff();
        });
        check(offer == "(no offer)", "focus leaving the field drops the text", offer);

        // Firefox resets the field after every key; the text before the cursor shows it is still there.
        offer = offerAfter(
            [](auto& s) {
                for (const char c : std::string("vieetj")) {
                    noteWhileOff(s, static_cast<uint32_t>(c));
                    s.fieldResetWhileOff();
                }
            },
            makeField("wayland", true), "vieetj");
        check(offer == "(retyped)", "a reset keeps the text when the field reports it", offer);

        offer = offerAfter(
            [](auto& s) {
                noteWhileOff(s, "vieetj");
                s.fieldResetWhileOff();
            },
            makeField("xim", false));
        check(offer == "(no offer)", "a reset drops the text when the field reports nothing", offer);

        offer = offerAfter([](auto& s) { noteWhileOff(s, "vieetj"); }, makeField("wayland", true), "vieetj abc");
        check(offer == "(no offer)", "no offer when the text before the cursor is something else", offer);

        // kitty declares surrounding text but always sends it empty.
        offer = offerAfter([](auto& s) { noteWhileOff(s, "vieetj"); }, makeField("wayland", true), "");
        check(offer == "(retyped)", "an empty surrounding text does not hide the typed text", offer);

        // A GTK4 terminal over D-Bus: no forwarded keys, no surrounding text, and no XTEST here.
        offer = offerAfter([](auto& s) { noteWhileOff(s, "vieetj"); }, makeField("dbus", false));
        check(offer == "(no offer)", "no offer where the text cannot be deleted", offer);

        Field password    = makeField("wayland", true);
        password.password = true;
        offer             = offerAfter([](auto& s) { noteWhileOff(s, "vieetj"); }, password);
        check(offer == "(no offer)", "nothing is noted in a password field", offer);
    }

    void typeInEnglish(ngosen::TypingState& state, const std::string& text) {
        for (const char c : text) {
            FakeKey down(static_cast<uint32_t>(c));
            state.keyEvent(down);
            FakeKey up(static_cast<uint32_t>(c), true);
            state.keyEvent(up);
        }
    }

    // Ngó Sen types the English itself, then its toggle key turns Vietnamese on.
    std::string offerAfterOwn(const std::function<void(ngosen::TypingState&)>& type, FakeResources& resources) {
        realMode = Mode::Off;
        FakeLoop            loop;
        auto                owned = std::make_unique<FakeHost>(loop, makeField("wayland", true));
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        state.activate(Mode::Off, true);
        type(state);
        realMode = Mode::Sen;
        state.offerRetype();
        loop.pump(150);
        if (!host->showsCandidates())
            return host->status().empty() ? "(no offer)" : "(retyped)";
        return host->labels().empty() ? "(empty)" : host->labels()[0];
    }

    void testOwnEnglish() {
        FakeResources resources;
        auto          offer = offerAfterOwn([](auto& s) { typeInEnglish(s, "abc tieengs vieetj"); }, resources);
        check(offer == "abc tieengs vieetj → abc tiếng việt", "keys Ngó Sen lets through in English are offered", offer);

        offer = offerAfterOwn(
            [](auto& s) {
                typeInEnglish(s, "abc tieengs vieetj");
                s.offerRetype();
            },
            resources);
        check(offer == "abc tieengs vieetj → abc tiếng việt", "an offer while still in English keeps the text", offer);

        offer = offerAfterOwn(
            [](auto& s) {
                typeInEnglish(s, "vieetj");
                realMode = Mode::Sen;
                typeInEnglish(s, "xin ");
                realMode = Mode::Off;
                typeInEnglish(s, "abc dduwowcj");
            },
            resources);
        check(offer == "abc dduwowcj → abc được", "Vietnamese typed in between drops the English before it", offer);

        FakeResources macros;
        macros.mutableOptions().enableMacroInOffMode = true;
        macros.setMacros({{"vn", "Việt Nam"}});
        offer = offerAfterOwn([](auto& s) { typeInEnglish(s, "vn abc dduwowcj"); }, macros);
        check(offer == "abc dduwowcj → abc được", "a macro in English drops the keys before it", offer);
    }

    void testFocusInDoesNotOffer() {
        realMode = Mode::Off;
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<FakeHost>(loop, makeField("wayland", true));
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        noteWhileOff(state, "vieetj");
        state.activate(Mode::Sen, true);
        state.offerRetype();
        check(!host->showsCandidates(), "focus coming in does not offer old text", "offered");
    }

    // Types text in the app while Ngó Sen types English, switches Vietnamese on, then presses keys.
    std::string retypeInApp(FakeResources& resources, const Field& field, Mode mode, const std::string& typed, const std::vector<uint32_t>& after, AppQuirks quirks = {}) {
        realMode = Mode::Off;
        realtextLen.store(0);
        FakeLoop loop;
        quirks.handsBackKeys      = quirks.handsBackKeys || field.frontend == "xim";
        auto                owned = std::make_unique<FakeApp>(loop, field, quirks);
        FakeApp*            app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        for (const char c : typed) {
            app->type(static_cast<uint32_t>(c));
            loop.pump(5);
        }
        state.activate(mode, false);
        state.offerRetype();
        // The next key comes well after the switch key, once a retype at once has gone through.
        loop.pump(150);
        for (const uint32_t sym : after) {
            app->type(sym);
            loop.pump(150);
        }
        loop.pump(300);
        return app->text();
    }

    std::string retypeInApp(const Field& field, Mode mode, const std::string& typed, const std::vector<uint32_t>& after, AppQuirks quirks = {}) {
        FakeResources resources;
        return retypeInApp(resources, field, mode, typed, after, quirks);
    }

    // Pinned so moving the replacement code keeps it.
    void testRetypeAfterSymbolMacro() {
        FakeResources resources;
        resources.mutableOptions().enableMacro          = true;
        resources.mutableOptions().enableMacroInOffMode = true;
        resources.setMacros({{">=", "≥"}});
        const std::string text = retypeInApp(resources, makeField("wayland", true), Mode::Sen, ">= chaof", {});
        check(text == "≥ chào", "a macro of symbols in English drops the keys before it", text);
    }

    void testRetypeWithNoWayToDelete() {
        FakeResources resources;
        resources.markSurroundingUntrusted("ibus", "qtapp");
        Field field            = makeField("ibus", true);
        field.sendsNoKeys      = true;
        field.program          = "qtapp";
        const std::string text = retypeInApp(resources, field, Mode::Sen, "tieengs vieetj", {}, {.dropsForwardedKeys = true});
        check(text == "tieengs vieetj", "retype where nothing can delete leaves the text", text);
    }

    // On a busy page Firefox can keep its cursor past the retype's commit, and Esc would delete from there.
    void testRetypeUndoWithCursorPast() {
        Field field       = makeField("ibus", true);
        field.sendsNoKeys = true;
        field.program     = "gnome-shell";
        const AppQuirks busy{
            .dropsForwardedKeys = true, .convertsDeleteOnReportedCopy = true, .keepsLastEditPerTurn = true, .turnMs = 3, .appliesDeletionAfterMs = 60, .textAfterCursor = " chào"};
        const std::string text = retypeInApp(field, Mode::Sen, "as", {ngosen::key::Escape}, busy);
        check(text == "á chào", "busy page: Esc leaves the retyped word while the cursor is past", text);

        Field keys                   = field;
        keys.sendsNoKeys             = false;
        keys.program                 = "firefox_firefox.desktop";
        keys.reportedProgram         = "gnome-shell";
        AppQuirks takesKeys          = busy;
        takesKeys.dropsForwardedKeys = false;
        const std::string undone     = retypeInApp(keys, Mode::Sen, "as", {ngosen::key::Escape}, takesKeys);
        check(undone == "as chào", "busy page: Esc takes the retype back with backspaces", undone);
    }

    void testRetypeInApp(const std::string& frontend, bool surroundingText, Mode mode) {
        const Field       field = makeField(frontend, surroundingText);
        const std::string what  = frontend + (mode == Mode::Sen ? " sen: " : " preedit: ");
        std::string       text  = retypeInApp(field, mode, "tieengs vieetj", {});
        check(text == "tiếng việt", what + "switching on retypes the text with marks", text);

        text = retypeInApp(field, mode, "tieengs vieetj", {ngosen::key::Escape});
        check(text == "tieengs vieetj", what + "Esc puts the typed text back", text);

        text = retypeInApp(field, mode, "tieengs vieetj", {ngosen::key::Tab});
        check(text == "tieengs vieetj", what + "Tab puts the typed text back", text);

        text = retypeInApp(field, mode, "tieengs ", {'a', ngosen::key::space});
        check(text == "tiếng a ", what + "typing on keeps the retyped text", text);

        text = retypeInApp(field, mode, "abc tieengs", {ngosen::key::Return});
        check(text == "abc tiếng", what + "Enter retypes the offered text", text);

        text = retypeInApp(field, mode, "abc tieengs", {ngosen::key::Return, ngosen::key::Escape});
        check(text == "abc tieengs", what + "Esc after Enter puts the typed text back", text);

        text = retypeInApp(field, mode, "abc tieengs", {ngosen::key::Return, ngosen::key::Tab});
        check(text == "abc tieengs", what + "Tab after Enter puts the typed text back", text);

        text = retypeInApp(field, mode, "abc tieengs", {ngosen::key::Tab, ngosen::key::Return});
        check(text == "abc tieengs", what + "Tab keeps the typed text", text);

        text = retypeInApp(field, mode, "abc tieengs", {ngosen::key::Escape, ngosen::key::Return});
        check(text.rfind("abc tieengs", 0) == 0, what + "after Esc, Enter does not retype", text);

        text = retypeInApp(field, mode, "abc tieengs ", {'a', ngosen::key::space});
        check(text == "abc tieengs a ", what + "another key leaves the offered text as typed", text);
    }

    // Words typed while off with no Telex key may still take marks; Đoán dấu can be wrong, so only offer them.
    void testRetypeGuessedMarks(Mode mode) {
        const Field       field   = makeField("wayland", true);
        const std::string what    = mode == Mode::Sen ? "sen: " : "preedit: ";
        const auto        typeOff = [&](bool guess, const std::vector<uint32_t>& after, bool fix = false, bool learn = false) {
            FakeResources resources;
            resources.mutableOptions().guessDiacritics = guess;
            resources.mutableOptions().fixTypos        = guess || fix;
            resources.mutableOptions().learnDiacritics = learn;
            return retypeInApp(resources, field, mode, "toi go phim", after);
        };
        std::string text = typeOff(true, {});
        check(text == "toi go phim", what + "Đoán dấu: words typed while off are only offered marks", text);
        text = typeOff(true, {ngosen::key::Return});
        check(text == "tôi gõ phím", what + "Đoán dấu: Enter takes the offered marks", text);
        text = typeOff(true, {ngosen::key::Tab});
        check(text == "toi go phim", what + "Đoán dấu: Tab keeps the words as typed", text);
        text = typeOff(true, {ngosen::key::Return, ngosen::key::Escape});
        check(text == "toi go phim", what + "Đoán dấu: Esc after Enter puts the typed words back", text);
        text = typeOff(false, {ngosen::key::Return});
        check(text.rfind("toi go phim", 0) == 0, what + "no switch opens the table: nothing offered", text);
        text = typeOff(false, {}, true);
        check(text == "toi go phim", what + "fixing alone: marks are only offered", text);
        text = typeOff(false, {ngosen::key::Return}, true);
        check(text == "tôi gõ phím", what + "fixing alone: Enter takes the offered marks", text);
        text = typeOff(false, {ngosen::key::Return}, false, true);
        check(text == "tôi gõ phím", what + "learning alone: Enter takes the offered marks", text);
        {
            FakeResources resources;
            Field         web = field;
            web.program       = "webterm";
            resources.noteWebTerminal(web.program);
            text = retypeInApp(resources, web, mode, "toi go phim", {ngosen::key::Return});
            check(text.rfind("toi go phim", 0) == 0, what + "fixing alone: no marks offered in a web terminal", text);
        }
        Field konsole   = makeField("wayland", true);
        konsole.program = "org.kde.konsole";
        for (const bool inTerminals : {false, true}) {
            FakeResources resources;
            resources.mutableOptions().guessDiacritics  = true;
            resources.mutableOptions().fixTypos         = true;
            resources.mutableOptions().guessInTerminals = inTerminals;

            text = retypeInApp(resources, konsole, mode, "toi go phim", {ngosen::key::Return});
            if (inTerminals)
                check(text == "tôi gõ phím", what + "Đoán dấu: Enter takes the offered marks in a terminal when asked to", text);
            else
                check(text.rfind("toi go phim", 0) == 0, what + "Đoán dấu: no marks offered in a terminal by default", text);
        }
    }

    // Types prefix and then typed in English, switches on, clicks after the prefix, then presses keys.
    // With appResets the app tells of the click only by a reset, as apps over IBus on GNOME do.
    std::string retypeAfterClick(const Field& field, const std::string& prefix, const std::string& typed, const std::vector<uint32_t>& after, bool appResets = false) {
        realMode = Mode::Off;
        realtextLen.store(0);
        FakeLoop      loop;
        FakeResources resources;
        AppQuirks     quirks;
        quirks.handsBackKeys      = field.frontend == "xim";
        quirks.hidesCursorMoves   = appResets;
        auto                owned = std::make_unique<FakeApp>(loop, field, quirks);
        FakeApp*            app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        for (const char c : prefix + typed) {
            app->type(static_cast<uint32_t>(c));
            loop.pump(5);
            if (prefix.size() == app->text().size())
                state.forgetKeysWhileOff();
        }
        state.activate(Mode::Sen, false);
        state.offerRetype();
        loop.pump(150);
        app->moveCursor(prefix.size());
        if (appResets)
            state.resetAfterAppCommit(false);
        // Fields that report no text learn of a click only from the X11 monitor.
        else if (!field.surroundingText)
            g_mouse_clicked.store(true);
        loop.pump(150);
        for (const uint32_t sym : after) {
            app->type(sym);
            loop.pump(150);
        }
        loop.pump(300);
        g_mouse_clicked.store(false);
        return app->text();
    }

    void testClickDropsRetype(const std::string& frontend, bool surroundingText, bool appResets = false) {
        const Field       field = makeField(frontend, surroundingText);
        const std::string what  = frontend + (appResets ? " with a reset: " : ": ");
        std::string       text  = retypeAfterClick(field, "0123456789 ", "abc tieengs", {ngosen::key::Return}, appResets);
        check(text == "0123456789 abc tieengs", what + "Enter after a click elsewhere leaves the text alone", text);

        text = retypeAfterClick(field, "0123456789 ", "tieengs vieetj", {ngosen::key::Escape}, appResets);
        check(text == "0123456789 tiếng việt", what + "Esc after a click elsewhere leaves the retyped text", text);
    }

    // A click seen on X11 and the switch key right after it, with no key typed in between.
    void testClickBeforeSwitchDropsKeys() {
        const auto offer = offerAfter(
            [](auto& s) {
                noteWhileOff(s, "vieetj");
                g_mouse_clicked.store(true);
            },
            makeField("xim", false));
        g_mouse_clicked.store(false);
        check(offer == "(no offer)", "a click before the switch key drops the text", offer);
    }

    // English typed before a password prompt must not come back as an offer once the prompt is over.
    void testHiddenPromptDropsKeys() {
        for (const bool prompt : {false, true}) {
            realMode = Mode::Off;
            FakeLoop      loop;
            FakeResources resources;
            Field         field       = makeField("wayland", true);
            field.program             = "kitty";
            auto                owned = std::make_unique<FakeHost>(loop, field);
            FakeHost*           host  = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            noteWhileOff(state, "abc tieengs");
            resources.terminalHidesInput = prompt;
            state.passesHiddenInput();
            resources.terminalHidesInput = false;
            state.passesHiddenInput();
            state.activate(Mode::Sen, false);
            state.offerRetype();
            loop.pump(150);
            const std::string offer = !host->showsCandidates() ? "(no offer)" : (host->labels().empty() ? "(empty)" : host->labels()[0]);
            if (prompt)
                check(offer == "(no offer)", "a hidden prompt drops the English typed before it", offer);
            else
                check(offer == "abc tieengs → abc tiếng", "without a prompt the English is offered", offer);
        }
    }

    // Keys typed in another input method never reach passesHiddenInput, so the switch must check the prompt itself.
    void testHiddenPromptInOtherInputMethod() {
        for (const std::string typed : {"abc tieengs", "toi go phim"}) {
            for (const bool hiddenWhileTyping : {true, false}) {
                realMode = Mode::Off;
                FakeLoop      loop;
                FakeResources resources;
                resources.mutableOptions().guessDiacritics = true;
                resources.mutableOptions().fixTypos        = true;
                Field field                                = makeField("wayland", true);
                field.program                              = "kitty";
                auto                owned                  = std::make_unique<FakeHost>(loop, field);
                FakeHost*           host                   = owned.get();
                ngosen::TypingState state(&resources, std::move(owned));
                resources.terminalHidesInput = hiddenWhileTyping;
                noteWhileOff(state, typed);
                resources.terminalHidesInput = !hiddenWhileTyping;
                state.activate(Mode::Sen, false);
                state.offerRetype();
                loop.pump(150);
                const std::string offer = !host->showsCandidates() ? "(no offer)" : (host->labels().empty() ? "(empty)" : host->labels()[0]);
                check(offer == "(no offer)",
                      hiddenWhileTyping ? "keys typed at a hidden prompt in another input method are not offered later: " + typed :
                                          "text typed before a prompt is not retyped into it: " + typed,
                      offer);
            }
        }
    }

    void pressInState(ngosen::TypingState& state, uint32_t sym, uint32_t states = 0) {
        FakeKey down(sym, false, states);
        state.keyEvent(down);
        FakeKey up(sym, true, states);
        state.keyEvent(up);
    }

    void testHintGoesAway(uint32_t sym, const std::string& what) {
        realMode = Mode::Off;
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<FakeHost>(loop, makeField("wayland", true));
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        host->setSurrounding("vieetj", 6);
        noteWhileOff(state, "vieetj");
        state.activate(Mode::Sen, false);
        state.offerRetype();
        loop.pump(150);
        check(!host->status().empty(), "the offer shows how to use it", "(no hint)");
        pressInState(state, sym);
        loop.pump(150);
        check(host->status().empty(), "the hint goes away after " + what, host->status());
    }

    // Enter is taken once, for the offer; the next one goes to the app, as does Tab after keeping.
    void testEnterTakesOffer() {
        const auto keyTaken = [](uint32_t first, uint32_t second, bool& firstTaken, bool& secondTaken) {
            realMode = Mode::Off;
            FakeLoop            loop;
            FakeResources       resources;
            auto                owned = std::make_unique<FakeHost>(loop, makeField("wayland", true));
            FakeHost*           host  = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            host->setSurrounding("abc tieengs", 11);
            noteWhileOff(state, "abc tieengs");
            state.activate(Mode::Sen, false);
            state.offerRetype();
            loop.pump(150);
            FakeKey down(first, false);
            state.keyEvent(down);
            FakeKey up(first, true);
            state.keyEvent(up);
            loop.pump(150);
            firstTaken = down.accepted();
            FakeKey again(second, false);
            state.keyEvent(again);
            secondTaken = again.accepted();
        };
        bool first  = false;
        bool second = false;
        keyTaken(ngosen::key::Return, ngosen::key::Return, first, second);
        check(first, "the offer takes Enter", "Enter went to the app");
        check(!second, "Enter after the retype goes to the app", "taken");
        keyTaken(ngosen::key::Tab, ngosen::key::Tab, first, second);
        check(first, "the offer takes Tab to keep the text", "Tab went to the app");
        check(!second, "Tab after keeping goes to the app", "taken");
    }

    // Clicking the offer retypes like Enter, so Enter afterwards reaches the app and Esc undoes it.
    void testPickedOffer() {
        realMode = Mode::Off;
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<FakeHost>(loop, makeField("wayland", true));
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        host->setSurrounding("abc tieengs", 11);
        noteWhileOff(state, "abc tieengs");
        state.activate(Mode::Sen, false);
        state.offerRetype();
        loop.pump(150);
        host->pickCandidate(0);
        loop.pump(150);
        check(!host->status().empty(), "a picked offer says how to undo it", "(no hint)");
        FakeKey down(ngosen::key::Return, false);
        state.keyEvent(down);
        FakeKey up(ngosen::key::Return, true);
        state.keyEvent(up);
        check(!down.accepted(), "Enter after a picked offer goes to the app", "taken");
    }

    // Qt reports the text after each backspace, so the deletion is seen half done.
    // GNOME acts on Tab and Esc in its search box before the input method sees them.
    void testNoRetypeInGnomeSearch() {
        Field search     = makeField("ibus", true);
        search.program   = "gnome-shell-overview";
        std::string text = retypeInApp(search, Mode::Sen, "tieengs vieetj", {});
        check(text == "tieengs vieetj", "gnome search: switching on leaves the typed text", text);

        Field firefox   = makeField("ibus", true);
        firefox.program = "firefox.desktop";
        text            = retypeInApp(firefox, Mode::Sen, "tieengs vieetj", {});
        check(text == "tiếng việt", "gnome app: switching on retypes the text", text);
    }

    void testRetypeInSteppingApp() {
        AppQuirks quirks;
        quirks.keyStepMs       = 2;
        const std::string text = retypeInApp(makeField("wayland", true), Mode::Sen, "tieengs vieetj", {}, quirks);
        check(text == "tiếng việt", "stepping app: the retype waits for every backspace", text);
    }

    void testRetypeRightAfterSwitchKey() {
        realMode = Mode::Off;
        realtextLen.store(0);
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<FakeApp>(loop, makeField("wayland", true), AppQuirks{});
        FakeApp*            app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        for (const char c : std::string("tieengs vieetj")) {
            app->type(static_cast<uint32_t>(c));
            loop.pump(5);
        }
        state.activate(Mode::Sen, false);
        state.offerRetype();
        check(app->text() == "tieengs vieetj", "nothing is retyped while the switch key is handled", app->text());
        loop.pump(20);
        check(app->text() == "tiếng việt", "the retype goes out right after the switch key", app->text());
    }

    // The Chromium address bar replaces by selecting with Shift+Left through XTEST, and those keys come back to us.
    void testRetypeOverSelection(const std::string& program, int caretWidth, bool bounceFocus) {
        constexpr uint32_t ShiftMask = 1U << 0;
        realMode                     = Mode::Off;
        FakeLoop      loop;
        FakeResources resources;
        Field         field       = makeField("dbus", false);
        field.program             = program;
        field.keyEventOrderFix    = true;
        field.caretWidth          = caretWidth;
        field.caretHeight         = 17;
        auto                owned = std::make_unique<FakeHost>(loop, field);
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        host->setSystemKeysWork(true);
        setXTestSenderForTest([](int) { return true; });

        noteWhileOff(state, "tieengs vieetj");
        state.activate(Mode::Sen, false);
        state.offerRetype();
        loop.pump(150);
        FakeKey shiftDown(ngosen::key::Shift_R);
        state.keyEvent(shiftDown);
        for (int i = 0; i < 14; ++i)
            pressInState(state, ngosen::key::Left, ShiftMask);
        FakeKey shiftUp(ngosen::key::Shift_R, true, ShiftMask);
        state.keyEvent(shiftUp);
        if (bounceFocus) {
            state.deactivate(true);
            state.activate(Mode::Sen, true);
        }
        loop.pump(150);
        const std::string commits = host->commits().empty() ? "(none)" : host->commits().back();
        check(commits == "tiếng việt", "selection: the retyped text goes over the selection", commits);
        if (bounceFocus) {
            setXTestSenderForTest(nullptr);
            return;
        }

        pressInState(state, ngosen::key::Escape);
        loop.pump(20);
        check(host->systemKeys().size() == 2, "selection: Esc selects the retyped text", std::to_string(host->systemKeys().size()) + " selections");
        setXTestSenderForTest(nullptr);
    }

} // namespace

namespace {

    // The option is read when keys are noted and again on switching on.
    std::string offerWithOption(bool whileTyping, bool onSwitch) {
        realMode = Mode::Off;
        FakeLoop            loop;
        FakeResources       resources;
        auto                owned = std::make_unique<FakeHost>(loop, makeField("wayland", true));
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        resources.mutableOptions().retypeAfterSwitch = whileTyping;
        noteWhileOff(state, "tieengs vieetj");
        resources.mutableOptions().retypeAfterSwitch = onSwitch;
        state.activate(Mode::Sen, false);
        state.offerRetype();
        loop.pump(150);
        return host->status().empty() && !host->showsCandidates() ? "(no offer)" : "(offered)";
    }

    // A macro typed in English in a field that deletes only through its surrounding text. Returns the
    // commits, the deletions and whether the space reached the app.
    std::string expandInEnglish(bool reportsText) {
        realMode = Mode::Off;
        FakeLoop      loop;
        FakeResources resources;
        resources.mutableOptions().enableMacro          = true;
        resources.mutableOptions().enableMacroInOffMode = true;
        resources.setMacros({{"vn", "Việt Nam"}});
        auto                owned = std::make_unique<FakeHost>(loop, makeField("other", true));
        FakeHost*           host  = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        state.activate(Mode::Off, true);
        typeInEnglish(state, "vn");
        if (reportsText)
            host->setSurrounding("vn", 2);
        FakeKey space(' ');
        state.keyEvent(space);
        loop.pump(150);
        std::string out = "commits=";
        for (const auto& c : host->commits())
            out += "[" + c + "]";
        out += " deletes=" + std::to_string(host->deletes().size());
        out += space.accepted() ? " space=taken" : " space=passed";
        return out;
    }

    void testMacroInEnglishNeedsDeletion() {
        auto got = expandInEnglish(true);
        check(got == "commits=[Việt Nam ] deletes=1 space=taken", "a macro in English replaces the abbreviation", got);
        // Committing the expansion without deleting would leave "vnViệt Nam".
        got = expandInEnglish(false);
        check(got == "commits= deletes=0 space=passed", "no expansion when the abbreviation cannot be deleted", got);
    }

    // A shell would run each line of the macro.
    void testRetypeKeepsLinesFromTerminals() {
        for (const std::string program : {"org.kde.kate", "org.kde.konsole"}) {
            FakeResources resources;
            resources.mutableOptions().enableMacro = true;
            resources.setMacros({{"stk", "one\ntwo"}});
            Field field                = makeField("wayland", true);
            field.program              = program;
            const std::string text     = retypeInApp(resources, field, Mode::Sen, "stk ddi ", {ngosen::key::Return});
            const std::string expected = program == "org.kde.konsole" ? "stk đi " : "one\ntwo đi ";
            check(text == expected, "retyping a macro of several lines in " + program, text);
        }
    }

    void testOptionOff() {
        auto offer = offerWithOption(true, false);
        check(offer == "(no offer)", "turning the option off drops what was typed", offer);
        offer = offerWithOption(false, true);
        check(offer == "(no offer)", "keys typed with the option off are not kept", offer);
        offer = offerWithOption(true, true);
        check(offer == "(offered)", "with the option on the text is retyped", offer);
    }

} // namespace

int main() {
    testOffer();
    testOptionOff();
    testMacroInEnglishNeedsDeletion();
    testRetypeKeepsLinesFromTerminals();
    testRetypeAfterSymbolMacro();
    testFocusInDoesNotOffer();
    testOwnEnglish();
    testRetypeWithNoWayToDelete();
    testRetypeUndoWithCursorPast();
    testRetypeInApp("wayland", true, Mode::Sen);
    testRetypeInApp("xim", false, Mode::Sen);
    testRetypeInApp("wayland", true, Mode::Preedit);
    testRetypeGuessedMarks(Mode::Sen);
    testRetypeGuessedMarks(Mode::Preedit);
    // Deletes through the surrounding text where forwarded keys do not work.
    testRetypeInApp("other", true, Mode::Sen);
    testRetypeOverSelection("vivaldi-bin", 73, false);
    testRetypeOverSelection("google-chrome", 1, true);
    testClickDropsRetype("wayland", true);
    testClickDropsRetype("xim", false);
    // IBus reports the text too late to check it, so only the reset tells of the click.
    testClickDropsRetype("ibus", true, true);
    testClickBeforeSwitchDropsKeys();
    testHiddenPromptDropsKeys();
    testHiddenPromptInOtherInputMethod();
    testRetypeInSteppingApp();
    testNoRetypeInGnomeSearch();
    testRetypeRightAfterSwitchKey();
    testHintGoesAway(ngosen::key::Return, "Enter");
    testHintGoesAway(ngosen::key::Tab, "Tab");
    testEnterTakesOffer();
    testPickedOffer();
    testHintGoesAway(ngosen::key::Escape, "Esc");
    if (failures == 0)
        std::cout << "all retype checks passed\n";
    return failures == 0 ? 0 : 1;
}
