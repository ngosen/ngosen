/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
// BiAn typed into fake app fields.
#include "fake-app.h"
#include "fake-engine.h"
#include "fake-host.h"

#include "ngosen-globals.h"
#include "ngosen-keysym.h"
#include "ngosen-state.h"

#include <fstream>
#include <iostream>
#include <memory>
#include <random>
#include <string>
#include <utility>
#include <vector>

using ngosen::Field;
using ngosen::test::AppQuirks;
using ngosen::test::FakeApp;
using ngosen::test::FakeKey;
using ngosen::test::FakeLoop;
using ngosen::test::FakeResources;

namespace {
    int  failures = 0;

    void check(const std::string& got, const std::string& want, const std::string& what) {
        if (got == want)
            return;
        std::cerr << "FAIL: " << what << "\n  got:  [" << got << "]\n  want: [" << want << "]\n";
        ++failures;
    }

    struct App {
        std::string name;
        Field       field;
        AppQuirks   quirks;
    };

    Field makeField(const std::string& frontend, bool surroundingText, const std::string& program = {}) {
        Field field;
        field.frontend        = frontend;
        field.program         = program;
        field.surroundingText = surroundingText;
        field.preedit         = true;
        return field;
    }

    std::vector<App> apps() {
        Field noText            = makeField("dbus", false, "gnome-terminal-server");
        noText.keyEventOrderFix = true;
        return {{"reporting", makeField("wayland", true), {}},     {"late reports", makeField("wayland", true), {.reportDelayMs = 60}},
                {"slow", makeField("dbus", true), {.lagMs = 40}},  {"no text reported", noText, {}},
                {"nothing deletes", makeField("dbus", false), {}}, {"resets after commits", makeField("dbus", true), {.resetsAfterCommit = true}}};
    }

    // `<` is Backspace, `^` a tap of Ctrl and `\n` Enter.
    std::string typed(const App& kind, const std::string& keys, int gapMs, FakeResources& resources) {
        FakeLoop            loop;
        auto                owned = std::make_unique<FakeApp>(loop, kind.field, kind.quirks);
        FakeApp*            app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        for (const char c : keys) {
            if (c == '^') {
                FakeKey down(ngosen::key::Control_L);
                state.keyEvent(down);
                FakeKey up(ngosen::key::Control_L, true, ngosen::modifier::Ctrl);
                state.keyEvent(up);
                loop.pump(400);
                continue;
            }
            app->type(c == '<' ? ngosen::key::BackSpace : c == '\n' ? ngosen::key::Return : static_cast<uint32_t>(c));
            loop.pump(gapMs);
        }
        loop.pump(600);
        // The Space still open is underlined where nothing deletes.
        return app->text() + (app->underlined() == " " ? " " : "");
    }

    std::string typed(const App& kind, const std::string& keys, int gapMs) {
        FakeResources resources;
        resources.mutableOptions().inputMethod = "BiAn";
        return typed(kind, keys, gapMs, resources);
    }

    struct Case {
        const char* keys;
        const char* want;
    };

    void testWords() {
        const Case cases[] = {{"vvtj nam ", "việt nam "},
                              {"vvtjnam ", "việt nam "},
                              {"klg<<lg ", "không "},
                              {"vvtj, klg. ", "việt, không. "},
                              {"vvtj^", "vvtj"},
                              {"vvtj^^", "việt "},
                              {"vvtj", "việt "},
                              {"vvtj<,", "việt,"},
                              {"vvtj (klg)", "việt (không)"},
                              {"vvtj!vvtj?", "việt!việt?"},
                              {"vvtj ,", "việt,"},
                              {"vvtj  ", "việt  "},
                              {"klg , nam . ", "không, nam. "},
                              {"klg /usr ", "không /usr "},
                              {"git add .", "git add ."},
                              {"cd^ ..", "cd .."},
                              {"vvtj ^Kroong, ", "việt Krông, "},
                              {"vvt^", "vvt"},
                              {"test^ ", "test "},
                              {"github ", "github "},
                              {"vvtj ^Kroong klg ", "việt Krông không "}};
        for (const auto& kind : apps()) {
            for (const auto& c : cases) {
                // The words are in the field already, and nothing there can take them back.
                const std::string keys = c.keys;
                if (kind.name == "nothing deletes" && (keys == "vvtj^" || keys == "test^ "))
                    continue;
                for (const int gap : {15, 60, 200})
                    check(typed(kind, c.keys, gap), c.want, kind.name + ", " + std::to_string(gap) + " ms: " + c.keys);
            }
        }
    }

    // Words picked from every code there is, a tone key running into the next word, at uneven speed.
    void testLongText() {
        std::ifstream                                    file(NGOSEN_TEST_BIAN_WORDS);
        std::vector<std::pair<std::string, std::string>> words;
        for (std::string line; std::getline(file, line);) {
            const size_t tab = line.find('\t');
            words.emplace_back(line.substr(0, tab), line.substr(line.rfind('\t') + 1));
        }
        check(words.size() > 7000 ? "read" : "missing", "read", "the list of codes");
        std::mt19937 random(7);
        for (const auto& kind : apps()) {
            for (int round = 0; round < 25; ++round) {
                std::string keys;
                std::string want;
                for (int i = 0; i < 12; ++i) {
                    const auto& [code, word] = words[random() % words.size()];
                    keys += code.back() == '_' ? code.substr(0, code.size() - 1) + " " : code;
                    want += word + " ";
                }
                keys += ' ';
                if (keys[keys.size() - 2] == ' ')
                    want += ' ';
                check(typed(kind, keys, 15 + static_cast<int>(random() % 100)), want, kind.name + ", long: " + keys);
            }
        }
    }

    // English split by its tone keys comes back only where the field shows it is still there.
    void testEnglish() {
        for (const auto& kind : apps()) {
            const bool shows = kind.name == "reporting";
            if (!shows && kind.name != "no text reported")
                continue;
            for (const char* word : {"test", "docs", "abstract"}) {
                const std::string got = typed(kind, std::string(word) + " ", 100);
                if (shows)
                    check(got, std::string(word) + " ", kind.name + ": " + word);
                else if (got == std::string(word) + " ")
                    check(got, "(left as it was)", kind.name + ": " + word);
            }
        }
    }

    void testEnter() {
        for (const auto& kind : apps()) {
            App shows               = kind;
            shows.quirks.showsEnter = true;
            check(typed(shows, "j\nklg\n", 60), "gì\nkhông\n", kind.name + ": Enter ends the word first");
            check(typed(shows, "vvtj\nnam\n", 60), "việt \nnam\n", kind.name + ": Enter after a tone key");
        }
    }

    void testHiddenInput() {
        FakeResources resources;
        resources.mutableOptions().inputMethod = "BiAn";
        resources.terminalHidesInput           = true;
        check(typed({"terminal", makeField("dbus", false, "konsole"), {}}, "klgvvtj", 60, resources), "klgvvtj", "a hidden prompt gets the keys");
    }

    // The box shows once typing pauses, leaves with the next key and never shows at a hidden prompt.
    void testHint() {
        const auto status = [](const std::string& keys, int waitMs, bool hidden) {
            FakeResources resources;
            resources.mutableOptions().inputMethod = "BiAn";
            resources.terminalHidesInput           = hidden;
            FakeLoop            loop;
            auto                owned = std::make_unique<FakeApp>(loop, makeField("dbus", false, "konsole"), AppQuirks());
            FakeApp*            app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            for (const char c : keys) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(60);
            }
            loop.pump(waitMs);
            return app->status().substr(0, app->status().find('\n'));
        };
        check(status("v", 700, false), "Sau v, nguyên âm ghép được", "hint after the onset");
        check(status("vvt", 700, false), "Kết chữ", "hint after the final");
        check(status("vvtj", 700, false), "Phụ âm đầu đổi phím (phím khác giữ nguyên chữ)", "hint after a word");
        check(status("v", 300, false), "", "no hint while typing goes on");
        check(status("vvtj,", 700, false), "", "no hint after a comma");
        check(status("v", 700, true), "", "no hint at a hidden prompt");
    }

    void testPreedit() {
        realMode = ngosen::Mode::Preedit;
        check(typed(apps()[0], "vvtjnam klg ", 60), "việt nam không ", "preedit");
        check(typed(apps()[0], "vvtjn<<nam ", 60), "việtnam ", "preedit Backspace");
        realMode = ngosen::Mode::Sen;
    }
} // namespace

int main() {
    realMode = ngosen::Mode::Sen;
    testWords();
    testLongText();
    testEnglish();
    testEnter();
    testHiddenInput();
    testPreedit();
    testHint();
    if (failures == 0)
        std::cout << "All BiAn tests passed\n";
    return failures == 0 ? 0 : 1;
}
