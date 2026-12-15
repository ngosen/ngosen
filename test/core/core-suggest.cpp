/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
// The words offered for the word being typed, and the keys that pick one.
#include "fake-app.h"
#include "fake-engine.h"
#include "fake-host.h"

#include "ngosen-globals.h"
#include "ngosen-keysym.h"
#include "ngosen-state.h"

#include "bamboo-core.h"

#include <algorithm>
#include <cstdlib>
#include <filesystem>
#include <functional>
#include <iostream>
#include <memory>
#include <sstream>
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
    bool onInApp  = true; // the g switch of the mode menu

    void check(bool ok, const std::string& what, const std::string& actual) {
        if (!ok) {
            std::cerr << "FAIL: " << what << "\n  got: " << actual << '\n';
            ++failures;
        }
    }

    constexpr uint32_t Semi    = ';';
    constexpr uint32_t Tab     = ngosen::key::Tab;
    constexpr uint32_t Esc     = ngosen::key::Escape;
    constexpr uint32_t Back    = ngosen::key::BackSpace;
    constexpr uint32_t CtrlTab = ngosen::key::Tab | ngosen::test::WithCtrl;
    constexpr uint32_t Shown   = 1; // records the list
    constexpr uint32_t Click   = 2; // a click on the first word of the list
    constexpr uint32_t Home    = 3; // a click at the start of the field
    constexpr uint32_t Pause   = 4; // the user stops typing for a second
    constexpr uint32_t Reset   = 5; // the app resets the input context, as Firefox does after a commit
    constexpr uint32_t TurnOff = 6; // the app turns out to be one where suggestions are off
    constexpr uint32_t Forget  = 7; // the settings window forgets what Đoán dấu learned
    constexpr uint32_t Ctrl    = ngosen::key::Control_L;

    Field              makeField() {
        Field field;
        field.frontend        = "wayland";
        field.surroundingText = true;
        field.preedit         = true;
        field.drawsCandidates = true;
        return field;
    }

    std::vector<uint32_t> keys(const std::string& typed, std::vector<uint32_t> after = {}) {
        std::vector<uint32_t> all(typed.begin(), typed.end());
        all.insert(all.end(), after.begin(), after.end());
        return all;
    }

    struct Result {
        std::string              text;    // what the field holds
        std::string              preedit; // the last preedit shown, which an empty one does not clear
        std::vector<std::string> shown;
        bool                     inRow       = false; // the last list recorded
        int                      highlighted = -1;
    };

    Result type(const std::vector<uint32_t>& typed, Mode mode = Mode::Sen, Field field = makeField(), const std::function<void(FakeResources&)>& configure = {},
                const AppQuirks& quirks = {}) {
        FakeResources resources;
        resources.mutableOptions().guessDiacritics = true;
        resources.mutableOptions().fixTypos        = true;
        if (configure)
            configure(resources);
        realMode = mode;
        realtextLen.store(0);
        FakeLoop            loop;
        auto                owned = std::make_unique<FakeApp>(loop, field, quirks);
        FakeApp*            app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        state.setSuggestOn(onInApp);
        app->attach(&state);
        Result result;
        for (const uint32_t key : typed) {
            if (key == Shown) {
                std::string list;
                for (const auto& word : app->labels())
                    list += (list.empty() ? "" : " ") + word;
                result.shown.push_back(list.empty() ? "(none)" : list);
                result.inRow       = app->labelsInRow();
                result.highlighted = app->highlighted();
            } else if (key == Click) {
                app->pickCandidate(0);
                loop.pump(20);
            } else if (key == Home) {
                g_mouse_clicked.store(true);
                app->moveCursor(0);
                loop.pump(20);
            } else if (key == Pause) {
                loop.pump(1000);
            } else if (key == TurnOff) {
                state.setSuggestOn(false);
            } else if (key == Forget) {
                char* error = DiacriticsForget(resources.diacritics());
                check(error == nullptr, "forgetting works in the test", error != nullptr ? error : "");
                std::free(error);
            } else if (key == Reset) {
                if (state.isEmptyHistory())
                    state.appReset();
                loop.pump(20);
            } else {
                app->type(key);
                loop.pump(50);
            }
        }
        loop.pump(300);
        result.text    = app->text();
        result.preedit = mode == Mode::Preedit ? app->shownPreedit() : "";
        return result;
    }

    bool offers(const std::string& list, const std::string& word) {
        return (" " + list + " ").find(" " + word + " ") != std::string::npos;
    }

    void testList() {
        for (const Mode mode : {Mode::Sen, Mode::Preedit}) {
            const std::string name = mode == Mode::Sen ? " (in the field)" : " (in the preedit)";
            const auto        r    = type(keys("toi g", {Shown}), mode);
            check(offers(r.shown[0], "gõ"), "the list grows the word being typed" + name, r.shown[0]);
            const auto ended = type(keys("toi go. ", {Shown}), mode);
            check(ended.shown[0] == "(none)", "no list after a sentence ends" + name, ended.shown[0]);
        }
    }

    // The words of a list shown as "; gõ Tab gỗ 1. gia 2. gì", and the digits before them.
    struct Listed {
        std::vector<std::string> words;
        std::string              keys; // ; and Tab, as "; Tab"
        std::string              digits;
    };

    Listed listed(const std::string& list) {
        Listed             all;
        std::istringstream parts(list);
        for (std::string part; parts >> part;) {
            if (part == ";" || part == "Tab")
                all.keys += (all.keys.empty() ? "" : " ") + part;
            else if (part.back() == '.')
                all.digits += part.substr(0, part.size() - 1);
            else
                all.words.push_back(part);
        }
        return all;
    }

    void fullTable(FakeResources& resources) {
        resources.useShippedDiacritics();
    }

    void testFirstKeys() {
        for (const Mode mode : {Mode::Sen, Mode::Preedit}) {
            const std::string name = mode == Mode::Sen ? " (in the field)" : " (in the preedit)";
            const auto        all  = listed(type(keys("toi g", {Shown}), mode, makeField(), fullTable).shown[0]);
            const std::string word = all.words.empty() ? "" : all.words[0];
            auto              r    = type(keys("toi g", {Semi}), mode, makeField(), fullTable);
            check(r.text == "toi " + word + " ", "; takes the first word and a space" + name, r.text);
            r = type(keys("toi g", {Tab}), mode, makeField(), fullTable);
            check(all.words.size() > 1 && r.text == "toi " + all.words[1] + " ", "Tab takes the second word" + name, r.text);
            const std::string shown = type(keys("toi g", {Shown}), mode, makeField(), fullTable).shown[0];
            check(all.words.size() >= 2 && shown.rfind("; " + all.words[0] + " Tab " + all.words[1] + " ", 0) == 0, "; and Tab label the first two words" + name, shown);
            r = type(keys("toi g", {Semi, Back}), mode, makeField(), fullTable);
            check(r.text + r.preedit == "toi g", "Backspace right after a pick brings back what was typed" + name, r.text + r.preedit);
            r = type(keys("toi g", {Semi, Back, 'o', 'x', ' '}), mode, makeField(), fullTable);
            check(r.text == "toi gõ ", "the word brought back is typed on" + name, r.text);
            r = type(keys("toi g", {Semi, 'v', Back}), mode, makeField(), fullTable);
            check(r.text == "toi " + word + " ", "only the key right after a pick takes it back" + name, r.text);
            r = type(keys("toi g", {Click}), mode, makeField(), fullTable);
            check(r.text == "toi " + word + " ", "a click takes the word" + name, r.text);
        }
        auto r = type(keys("toi g", {Home, Click}));
        check(r.text == "toi g", "a click on the list after the cursor moved takes nothing", r.text);
        r = type(keys("toi g", {Semi, Reset, Back}));
        check(r.text == "toi g", "Backspace after an app reset still brings back what was typed", r.text);
        for (const uint32_t pick : {Semi, Tab}) {
            r = type(keys("toi g", {pick, Reset, Back}), Mode::Preedit, makeField(), fullTable);
            check(r.text + r.preedit == "toi g", "Backspace after an app reset still brings back what was typed (in the preedit)", r.text + r.preedit);
        }
        r = type(keys("toi go. ;"));
        check(r.text == "toi gõ. ;", "; with no list is typed", r.text);
    }

    void testRow() {
        for (const Mode mode : {Mode::Sen, Mode::Preedit}) {
            const std::string name = mode == Mode::Sen ? " (in the field)" : " (in the preedit)";
            const auto        r    = type(keys("toi ng", {Shown}), mode, makeField(), fullTable);
            check(listed(r.shown[0]).words.size() == 5, "the list holds five words" + name, r.shown[0]);
            check(r.inRow, "the list is a row" + name, "a column");
            check(r.highlighted == 0, "the word ; takes is highlighted" + name, std::to_string(r.highlighted));
            for (const int rows : {3, 6}) {
                const auto set = [rows](FakeResources& res) {
                    fullTable(res);
                    res.mutableOptions().wordSuggestions = rows;
                };
                const auto some = type(keys("toi ng", {Shown}), mode, makeField(), set);
                check(listed(some.shown[0]).words.size() == static_cast<size_t>(rows), "the list holds as many words as set" + name, some.shown[0]);
            }
        }
    }

    void testDigits() {
        for (const Mode mode : {Mode::Sen, Mode::Preedit}) {
            const std::string name = mode == Mode::Sen ? " (in the field)" : " (in the preedit)";
            const auto        list = type(keys("toi ng", {Shown}), mode, makeField(), fullTable).shown[0];
            const auto        all  = listed(list);
            check(all.digits == "123", "1 to 3 label the words after the first two" + name, list);
            for (size_t i = 2; i < all.words.size(); ++i) {
                const std::string digit = std::to_string(i - 1);
                auto              r     = type(keys("toi ng" + digit), mode, makeField(), fullTable);
                check(r.text == "toi " + all.words[i] + " ", digit + " takes its word" + name, r.text);
                r = type(keys("toi ng" + digit, {Back}), mode, makeField(), fullTable);
                check(r.text + r.preedit == "toi ng", "Backspace takes back a pick by " + digit + name, r.text + r.preedit);
            }
            auto r = type(keys("toi ng4 "), mode, makeField(), fullTable);
            check(r.text.find("ng4") != std::string::npos, "a digit past the list is typed" + name, r.text);
            const auto six = [](FakeResources& res) {
                fullTable(res);
                res.mutableOptions().wordSuggestions = 6;
            };
            const auto sixth = listed(type(keys("toi ng", {Shown}), mode, makeField(), six).shown[0]);
            r                = type(keys("toi ng4"), mode, makeField(), six);
            check(sixth.words.size() == 6 && r.text == "toi " + sixth.words[5] + " ", "4 takes the sixth word" + name, r.text);
        }
        const auto vni = [](FakeResources& res) {
            fullTable(res);
            res.mutableOptions().inputMethod = "VNI";
        };
        const auto list = type(keys("toi ng", {Shown}), Mode::Sen, makeField(), vni).shown[0];
        check(listed(list).words.size() >= 3 && listed(list).digits.empty(), "no digit labels where digits type marks", list);
        const auto r = type(keys("toi ng1"), Mode::Sen, makeField(), vni);
        check(r.text.find("ng1") != std::string::npos, "1 picks nothing where digits type marks", r.text);
    }

    // "x2" and "t5" are often meant as typed.
    void testDigitsAfterOneLetter() {
        for (const Mode mode : {Mode::Sen, Mode::Preedit}) {
            const std::string name = mode == Mode::Sen ? " (in the field)" : " (in the preedit)";
            const auto        list = type(keys("toi g", {Shown}), mode, makeField(), fullTable).shown[0];
            const auto        all  = listed(list);
            check(all.words.size() == 5 && all.digits.empty(), "after one letter no digit labels" + name, list);
            for (const char digit : {'1', '2', '3'}) {
                const auto r = type(keys(std::string("toi g") + digit + " "), mode, makeField(), fullTable);
                check(r.text.find(std::string("g") + digit) != std::string::npos, std::string(1, digit) + " is typed after one letter" + name, r.text);
            }
            const auto marked = type(keys("toi dd1 "), mode, makeField(), fullTable);
            check(marked.text.find("đ1") != std::string::npos, "a letter typed with two keys is one letter" + name, marked.text);
        }
    }

    // A digit that took a word by mistake: Backspace brings the letters back, and digits type for the rest
    // of the word while ; and Tab still pick.
    void testDigitAfterTakingBack() {
        for (const Mode mode : {Mode::Sen, Mode::Preedit}) {
            const std::string name = mode == Mode::Sen ? " (in the field)" : " (in the preedit)";
            const auto        all  = listed(type(keys("toi ng", {Shown}), mode, makeField(), fullTable).shown[0]);
            auto              r    = type(keys("toi ng1", {Back, '1', ' '}), mode, makeField(), fullTable);
            check(r.text.find("ng1") != std::string::npos, "a digit typed again after Backspace is typed" + name, r.text);
            const auto again = listed(type(keys("toi ng1", {Back, Shown}), mode, makeField(), fullTable).shown[0]);
            check(again.digits.empty() && again.keys == "; Tab", "the list shows again without digits" + name, again.keys + "|" + again.digits);
            r = type(keys("toi ng1", {Back, Semi}), mode, makeField(), fullTable);
            check(!all.words.empty() && r.text == "toi " + all.words[0] + " ", "; still picks after Backspace" + name, r.text);
            const auto next = listed(type(keys("toi ng1", {Back, ' ', 'n', 'g', Shown}), mode, makeField(), fullTable).shown[0]);
            check(next.digits == "123", "the next word has its digits" + name, next.digits);
        }
    }

    void testAfterPick() {
        for (const Mode mode : {Mode::Sen, Mode::Preedit}) {
            const std::string name  = mode == Mode::Sen ? " (in the field)" : " (in the preedit)";
            const auto        first = type(keys("toi g", {Shown}), mode).shown[0];
            const std::string word  = "toi " + listed(first).words.at(0);
            auto              r     = type(keys("toi g", {Semi, ' '}), mode);
            check(r.text == word + " ", "a space right after a pick adds nothing" + name, r.text);
            r = type(keys("toi g", {Semi, ' ', '.'}), mode);
            check(r.text == word + " .", "a mark after that space is typed after it" + name, r.text);
            for (const uint32_t mark : std::vector<uint32_t>{'.', ',', '!', ')', ']', 0xbb}) {
                const std::string text = mark == 0xbb ? "»" : std::string(1, static_cast<char>(mark));
                r                      = type(keys("toi g", {Semi, mark}), mode);
                check(r.text == word + text, text + " right after a pick takes the place of its space" + name, r.text);
            }
            r = type(keys("toi g", {Semi, Reset, '.'}), mode);
            check(r.text == word + ".", "a mark after an app reset still takes the space" + name, r.text);
            for (const uint32_t mark : std::vector<uint32_t>{':', '('}) {
                r = type(keys("toi g", {Semi, mark}), mode);
                check(r.text == word + " " + static_cast<char>(mark), static_cast<char>(mark) + std::string(" keeps the space before it") + name, r.text);
            }
        }
        const auto caps  = [](FakeResources& res) { res.mutableOptions().autoCapitalizeAfterPunctuation = true; };
        const auto first = type(keys("toi g", {Shown})).shown[0];
        const auto r     = type(keys("toi g", {Semi, '.', ' ', 'b', 'a'}), Mode::Sen, makeField(), caps);
        check(r.text.rfind("toi " + listed(first).words.at(0) + ". B", 0) == 0, "a period in place of the space still starts a sentence", r.text);
        const auto viqr = [](FakeResources& res) { res.mutableOptions().inputMethod = "VIQR"; };
        const auto dot  = type(keys("toi g", {Semi, '.', 'a', ' '}), Mode::Sen, makeField(), viqr);
        check(dot.text.find(". ") == std::string::npos && dot.text.find(" .") != std::string::npos, "a period that types a mark keeps the space", dot.text);
    }

    // Chromium and Electron apps on GNOME come through GNOME Shell's IBus, which reports a few ms after each edit.
    void testOverIbus() {
        AppQuirks late;
        late.reportDelayMs       = 14;
        late.reportsTextAtChange = true;
        for (const bool relayed : {false, true}) {
            Field ibus          = makeField();
            ibus.frontend       = "ibus";
            ibus.relayedByShell = relayed;
            ibus.program        = relayed ? "chromium_chromium" : "";
            for (const Mode mode : {Mode::Sen, Mode::Preedit}) {
                const std::string name = std::string(mode == Mode::Sen ? " (in the field" : " (in the preedit") + (relayed ? ", through GNOME Shell)" : ")");
                const auto        r    = type(keys("toi g", {Shown}), mode, ibus, fullTable, late);
                check(r.shown[0] != "(none)", "the list shows in an IBus field" + name, r.shown[0]);
                const std::string word   = listed(r.shown[0]).words.empty() ? "?" : listed(r.shown[0]).words[0];
                const auto        picked = type(keys("toi g", {Semi}), mode, ibus, fullTable, late);
                check(picked.text == "toi " + word + " ", "; takes the first word in an IBus field" + name, picked.text);
                const auto back = type(keys("toi g", {Semi, Back}), mode, ibus, fullTable, late);
                check(back.text + back.preedit == "toi g", "Backspace takes a pick back in an IBus field" + name, back.text + back.preedit);
            }
        }
    }

    void testEmojiPicker() {
        const auto tabList = [](FakeResources& res) {
            res.mutableOptions().emojiAtSentenceEnd = true;
            res.mutableOptions().emojiPickKeys      = ngosen::EmojiPickKeys::TabOpensList;
        };
        auto r = type(keys("con meof g", {Pause, Tab, Shown}), Mode::Sen, makeField(), tabList);
        check(r.shown[0].rfind("1. ", 0) == 0, "the emoji list Tab opened stays", r.shown[0]);
        // ; and Tab pick from both lists, so a pause must not swap one for the other.
        r = type(keys("con meof g", {Pause, Shown, Tab}), Mode::Sen, makeField(), [](FakeResources& res) { res.mutableOptions().emojiAtSentenceEnd = true; });
        check(r.shown[0].find("🐈") == std::string::npos && r.text.rfind("con mèo g", 0) == 0 && r.text.find("🐈") == std::string::npos,
              "a pause keeps the word list, and Tab picks a word", r.shown[0] + " / " + r.text);
    }

    void testKeysThatGoToTheApp() {
        auto r = type(keys("toi g", {CtrlTab, Shown}));
        check(r.text.find("gõ") == std::string::npos, "Ctrl+Tab goes to the app", r.text);
        r = type(keys("toi g", {Esc, Shown, 'o', Shown, ' ', 'g', Shown}));
        check(r.shown[0] == "(none)", "Esc closes the list", r.shown[0]);
        check(r.shown[1] == "(none)", "the list stays closed to the end of the word", r.shown[1]);
        check(offers(r.shown[2], "gõ"), "the next word has its list", r.shown[2]);
    }

    // A tap of the lock key ends the word as it stands, so nothing is left to pick for.
    void testLockedWord() {
        for (const Mode mode : {Mode::Sen, Mode::Preedit}) {
            const std::string name = mode == Mode::Sen ? " (in the field)" : " (in the preedit)";
            auto              r    = type(keys("toi g", {Ctrl, Shown, ' ', 'g', Shown}), mode);
            check(r.shown[0] == "(none)", "locking the word closes the list" + name, r.shown[0]);
            check(offers(r.shown[1], "gõ"), "the word after a locked one has its list" + name, r.shown[1]);
            r = type(keys("toi ng", {Ctrl, '1', ' '}), mode, makeField(), fullTable);
            check(r.text == "toi ng1 ", "a digit after locking the word is typed" + name, r.text);
            r = type(keys("toi g", {Ctrl, Semi, ' '}), mode);
            check(r.text == "toi g; ", "; after locking the word is typed" + name, r.text);
            AppQuirks tabs;
            tabs.showsTab = true;
            r             = type(keys("toi g", {Ctrl, Tab}), mode, makeField(), {}, tabs);
            check(r.text == "toi g⇥", "Tab after locking the word goes to the app" + name, r.text);
        }
    }

    // A list shown before a forget can no longer be picked from, so its keys are typed.
    void testKeyAfterForget() {
        // Forgetting clears files beside the learned one, so they live in a folder of the test's own.
        char                        pattern[] = "/tmp/ngosen-core-suggest-XXXXXX";
        const std::filesystem::path dir       = mkdtemp(pattern);
        const auto                  learnHere = [&dir](FakeResources& res) { res.learnDiacriticsInto((dir / "learned").string()); };
        AppQuirks                   tabs;
        tabs.showsTab = true;
        for (const Mode mode : {Mode::Sen, Mode::Preedit}) {
            const std::string name = mode == Mode::Sen ? " (in the field)" : " (in the preedit)";
            auto              r    = type(keys("toi g", {Shown, Forget, Semi, ' '}), mode, makeField(), learnHere);
            check(r.shown[0].find("Tab ") != std::string::npos, "the list offers ; and Tab" + name, r.shown[0]);
            check(r.text == "toi g; ", "; after a forget is typed" + name, r.text);
            r = type(keys("toi g", {Forget, Tab}), mode, makeField(), learnHere, tabs);
            check(r.text == "toi g⇥", "Tab after a forget goes to the app" + name, r.text);
        }
        std::filesystem::remove_all(dir);
    }

    void testWhereNoList() {
        onInApp  = false;
        auto off = type(keys("toi g", {Shown}));
        onInApp  = true;
        check(off.shown[0] == "(none)", "none in an app where it is not turned on", off.shown[0]);
        off = type(keys("toi g", {TurnOff, Shown}));
        check(off.shown[0] == "(none)", "turning suggestions off hides the list", off.shown[0]);
        auto learning = type(keys("toi g", {Shown}), Mode::Sen, makeField(), [](FakeResources& res) {
            res.mutableOptions().guessDiacritics = false;
            res.mutableOptions().fixTypos        = false;
        });
        check(learning.shown[0] != "(none)", "learning alone suggests", learning.shown[0]);
        off = type(keys("toi g", {Shown}), Mode::Sen, makeField(), [](FakeResources& res) {
            res.mutableOptions().guessDiacritics = false;
            res.mutableOptions().fixTypos        = false;
            res.mutableOptions().learnDiacritics = false;
        });
        check(off.shown[0] == "(none)", "needs Đoán dấu, fixing or learning", off.shown[0]);
        auto fixing = type(keys("toi g", {Shown}), Mode::Sen, makeField(), [](FakeResources& res) {
            res.mutableOptions().guessDiacritics = false;
            res.mutableOptions().fixTypos        = true;
        });
        check(fixing.shown[0] != "(none)", "fixing alone suggests", fixing.shown[0]);
        off = type(keys("toi g", {Shown}), Mode::Sen, makeField(), [](FakeResources& res) { res.mutableOptions().outputCharset = "TCVN3 (ABC)"; });
        check(off.shown[0] == "(none)", "none in a legacy charset", off.shown[0]);
        Field password    = makeField();
        password.password = true;
        off               = type(keys("toi g", {Shown}), Mode::Sen, password);
        check(off.shown[0] == "(none)", "none in a password field", off.shown[0]);
        Field terminal    = makeField();
        terminal.terminal = true;
        off               = type(keys("toi g", {Shown}), Mode::Sen, terminal, [](FakeResources& res) { res.mutableOptions().guessInTerminals = true; });
        check(off.shown[0] == "(none)", "none in a terminal", off.shown[0]);
        Field silent           = makeField();
        silent.surroundingText = false;
        off                    = type(keys("toi g", {Shown}), Mode::Sen, silent);
        check(off.shown[0] == "(none)", "none where the field does not report its text", off.shown[0]);
        silent.frontend = "ibus";
        off             = type(keys("toi g", {Shown}), Mode::Sen, silent);
        check(off.shown[0] == "(none)", "none in an IBus field that does not report its text", off.shown[0]);
        Field noPanel           = makeField();
        noPanel.drawsCandidates = false;
        off                     = type(keys("toi g", {Shown, Tab}), Mode::Sen, noPanel);
        check(off.shown[0] == "(none)", "none where no list shows", off.shown[0]);
        check(off.text.find("gõ") == std::string::npos, "Tab goes to the app where no list shows", off.text);
        off = type(keys("toi g;"), Mode::Sen, noPanel);
        check(off.text.find("g;") != std::string::npos, "; is typed where no list shows", off.text);
    }

    bool endsWith(const std::string& text, const std::string& end) {
        return text.size() >= end.size() && text.compare(text.size() - end.size(), end.size(), end) == 0;
    }

    // The test table saw only thích after bàn.
    void testNextWords() {
        for (const Mode mode : {Mode::Sen, Mode::Preedit}) {
            const std::string name = mode == Mode::Sen ? " (in the field)" : " (in the preedit)";
            auto              r    = type(keys("toi go ban ", {Shown}), mode);
            check(offers(r.shown[0], "thích"), "the list offers the next word after a space" + name, r.shown[0]);
            r = type(keys("toi go ban ", {Semi}), mode);
            check(endsWith(r.text, " thích "), "; takes the next word" + name, r.text);
            r = type(keys("toi go ban ", {Semi, Back}), mode);
            // The preedit recorded is the last one shown, which the take-back leaves empty.
            check(endsWith(r.text, " ") && r.text.find("thích") == std::string::npos, "Backspace takes back a next-word pick" + name, r.text);
            r = type(keys("toi g", {Semi, Shown}), mode);
            check(r.shown[0] != "(none)", "a pick lists the next word" + name, r.shown[0]);
            r = type(keys("toi go ban ", {Esc, Shown}), mode);
            check(r.shown[0] == "(none)", "Esc hides the next-word list" + name, r.shown[0]);
            r = type(keys("toi go ban 2"), mode);
            check(endsWith(r.text + r.preedit, " 2"), "a digit after a space is typed" + name, r.text + r.preedit);
        }
        auto r = type(keys("toi go ban ", {Home, Click}));
        check(r.text.find("thích") == std::string::npos, "a click on the next-word list after the cursor moved takes nothing", r.text);
        r = type(keys("toi go ban ", {Semi, ' ', ' '}), Mode::Sen, makeField(), [](FakeResources& res) { res.mutableOptions().doubleSpaceToPeriod = true; });
        check(r.text.find("thích.") == std::string::npos, "a double space after a next-word pick adds no period", r.text);
    }

} // namespace

int main() {
    testList();
    testFirstKeys();
    testNextWords();
    testRow();
    testDigits();
    testDigitsAfterOneLetter();
    testDigitAfterTakingBack();
    testAfterPick();
    testKeysThatGoToTheApp();
    testLockedWord();
    testKeyAfterForget();
    testEmojiPicker();
    testWhereNoList();
    testOverIbus();
    if (failures)
        std::cerr << failures << " failure(s)\n";
    return failures ? 1 : 0;
}
