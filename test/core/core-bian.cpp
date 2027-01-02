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

#include <filesystem>
#include <fstream>
#include <iostream>
#include <memory>
#include <random>
#include <set>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include <unistd.h>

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
    std::string typed(const App& kind, const std::string& keys, int gapMs, FakeResources& resources, int tapMs = 400, bool leaves = false) {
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
                loop.pump(tapMs);
                continue;
            }
            app->type(c == '<' ? ngosen::key::BackSpace : c == '\n' ? ngosen::key::Return : static_cast<uint32_t>(c));
            loop.pump(gapMs);
        }
        loop.pump(600);
        // The last word is let go only once the focus comes back after more than a moment.
        if (leaves) {
            state.deactivate(true);
            loop.pump(1000);
            state.activate(ngosen::Mode::Sen, true);
        }
        // The Space still open is underlined where nothing deletes.
        return app->text() + (app->underlined() == " " ? " " : "");
    }

    std::string typed(const App& kind, const std::string& keys, int gapMs) {
        FakeResources resources;
        resources.mutableOptions().inputMethod = "BiAn";
        return typed(kind, keys, gapMs, resources);
    }

    std::string typedAt(int level, const App& kind, const std::string& keys, int gapMs) {
        FakeResources resources;
        resources.mutableOptions().inputMethod = "BiAn";
        resources.mutableOptions().bianLevel   = level;
        return typed(kind, keys, gapMs, resources);
    }

    struct Case {
        const char* keys;
        const char* want;
    };

    void testWords() {
        const Case cases[] = {{"vvtj nam ", "việt nam "},
                              {"vvtjnam ", "việt nam "},
                              {"kkg<<kg ", "không "},
                              {"vvtj, kkg. ", "việt, không. "},
                              {"vvtj^", "việt "},
                              {"vvtj^Kroong nam ", "việt Krông nam "},
                              {"vvtj^^", "vvtj"},
                              {"vvtj^^^", "việt "},
                              {"vvtj", "việt "},
                              {"vvtj<,", "việt,"},
                              {"vvtj (kkg)", "việt (không)"},
                              {"vvtj!vvtj?", "việt!việt?"},
                              {"vvtj ,", "việt,"},
                              {"vvtj  ", "việt  "},
                              {"kkg , nam . ", "không, nam. "},
                              {"kkg /usr ", "không /usr "},
                              {"git add .", "git add ."},
                              {"cd^ ..", "cd .."},
                              {"vvtj ^Kroong, ", "việt Krông, "},
                              {"vvt^", "vvt"},
                              {"test^ ", "test "},
                              {"nam ddk, ", "nam đk, "},
                              {"ddk <<t ", "đt "},
                              {"github ", "github "},
                              {"vvtj ^Kroong kkg ", "việt Krông không "}};
        for (const auto& kind : apps()) {
            for (const auto& c : cases) {
                // The words are in the field already, and nothing there can take them back.
                const std::string keys = c.keys;
                if (kind.name == "nothing deletes" && (keys.find("vvtj^^") != std::string_view::npos || keys == "test^ "))
                    continue;
                for (const int gap : {15, 60, 200})
                    check(typed(kind, c.keys, gap), c.want, kind.name + ", " + std::to_string(gap) + " ms: " + c.keys);
            }
        }
    }

    // Edits there go through the text it reports, which comes a moment later.
    void testChromiumAddressBarUnderGnome() {
        Field field          = makeField("ibus", true, "google-chrome.desktop");
        field.url            = true;
        field.relayedByShell = true;
        field.appNameCurrent = true;
        FakeResources resources;
        resources.mutableOptions().inputMethod = "BiAn";
        for (const auto& c :
             {Case{"vvtj nam ", "việt nam "}, Case{"nam kkg<^", "nam kk"}, Case{"nam vvtj^^", "nam vvtj"}, Case{"vvtj^^nam ", "vvtjnam "}, Case{"kkg<<kg ", "không "}})
            for (const int reportMs : {12, 25, 40})
                for (const int gap : {35, 60, 100})
                    check(typed({"address bar", field, {.reportDelayMs = reportMs}}, c.keys, gap, resources, gap), c.want,
                          "address bar, reports after " + std::to_string(reportMs) + " ms, " + std::to_string(gap) + " ms: " + c.keys);
    }

    // The word before changes in the field, so these say what a field that deletes shows.
    void testLevels() {
        const std::pair<int, Case> cases[] = {{1, {"k ", "k "}},
                                              {1, {"mif<hf", "mình "}},
                                              {1, {"cos mif<h ", "có minh "}},
                                              {1, {"mif<j", "mị "}},
                                              {1, {"mi <hf", "mình "}},
                                              {2, {"k nam ", "không nam "}},
                                              {2, {"k,", "không,"}},
                                              {2, {"C++ nam ", "C++ nam "}},
                                              {2, {"R&D ", "R&D "}},
                                              {2, {"y  ", "anh "}},
                                              {2, {"nam y  l ", "nam anh lên "}},
                                              {2, {"y  ,", "anh,"}},
                                              {2, {"y   ", "anh  "}},
                                              {2, {"k <<kg ", "không "}},
                                              {3, {"kkw", "khống "}},
                                              {3, {"kkd<<g ", "không "}},
                                              {4, {"on;", "thế nào "}},
                                              {4, {"dj;", "đơn giản "}},
                                              {4, {"nam dj;,", "nam đơn giản,"}},
                                              {4, {"kkg;", "không;"}},
                                              {4, {"dj;^", "đơn giản "}},
                                              {4, {"dj;^^", "dj;"}},
                                              {4, {"dj;<<", "dj"}}};
        for (const auto& kind : apps()) {
            if (kind.name == "nothing deletes")
                continue;
            for (const auto& [level, c] : cases)
                for (const int gap : {std::string_view(c.keys).find('<') == std::string_view::npos ? 15 : 80, 60, 200, 400})
                    check(typedAt(level, kind, c.keys, gap), c.want, kind.name + ", level " + std::to_string(level) + ", " + std::to_string(gap) + " ms: " + c.keys);
        }
        const App fixed{"nothing deletes", makeField("dbus", false), {}};
        check(typedAt(2, fixed, "k ,nam ", 60), "không,nam ", "nothing deletes: a word of one key");
        check(typedAt(4, fixed, "on;,", 60), "thế nào,", "nothing deletes: a phrase still open");
    }

    // The list has the codes of the standard layout, which has ô and oe, and ơ and oă, on each other's keys.
    std::string onDefaultKeys(std::string code) {
        const std::string_view from = "lkpg";
        const std::string_view to   = "klgp";
        if (code.size() > 2 && from.find(code[1]) != std::string_view::npos)
            code[1] = to[from.find(code[1])];
        return code;
    }

    // Words picked from every code there is, a tone key running into the next word, at uneven speed.
    void testLongText() {
        std::ifstream                                    file(NGOSEN_TEST_BIAN_WORDS);
        std::vector<std::pair<std::string, std::string>> words;
        std::set<std::string>                            english;
        for (const char* path : {NGOSEN_TEST_BIAN_ENGLISH, NGOSEN_TEST_ENGLISH_WORDS, NGOSEN_TEST_KEEP_WORDS}) {
            std::ifstream englishFile(path);
            for (std::string line; std::getline(englishFile, line);)
                english.insert(line);
        }
        for (std::string line; std::getline(file, line);) {
            const size_t      tab  = line.find('\t');
            const std::string code = onDefaultKeys(line.substr(0, tab));
            if (english.count(code.back() == '_' ? code.substr(0, code.size() - 1) : code) == 0)
                words.emplace_back(code, line.substr(line.rfind('\t') + 1));
        }
        check(words.size() > 7000 ? "read" : "missing", "read", "the list of codes");
        std::mt19937 random(7);
        int          taken  = 0;
        int          rounds = 0;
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
                const std::string core = typed(apps()[0], keys, 60);
                // Syllables picked at random, most of them rare, may look like a name to the core.
                taken += core == want ? 0 : 1;
                ++rounds;
                if (kind.name == "nothing deletes" && core != want)
                    continue;
                check(typed(kind, keys, 15 + static_cast<int>(random() % 100)), core, kind.name + ", long: " + keys);
            }
        }
        check(taken * 5 < rounds ? "few" : std::to_string(taken) + " of " + std::to_string(rounds), "few", "long runs the core does not read as the words typed");
    }

    // Any keys leave the same text in every field that deletes, however fast they come.
    void testRandomKeys() {
        const std::string letters = "vtjklgsfrxjaeiounmtdwyh,. ;;";
        std::mt19937      random(11);
        const auto        kinds = apps();
        for (int round = 0; round < 120; ++round) {
            std::string line;
            for (int i = 0; i < 14; ++i)
                line += round % 2 == 0 && random() % 6 == 0 ? '<' : letters[random() % letters.size()];
            const int         level = 1 + round % 4;
            const std::string want  = typedAt(level, kinds[0], line, 400);
            for (const auto& kind : kinds)
                if (kind.name != "nothing deletes")
                    for (const int gap : {line.find('<') == std::string::npos ? 15 : 80, 60, 400})
                        check(typedAt(level, kind, line, gap), want, kind.name + ", level " + std::to_string(level) + ", " + std::to_string(gap) + " ms, random: " + line);
        }
    }

    void testHeldBackspace() {
        for (const auto& kind : apps()) {
            if (kind.name == "nothing deletes")
                continue;
            for (const int gap : {25, 33, 40}) {
                const std::string what = kind.name + ", held Backspace, " + std::to_string(gap) + " ms";
                check(typedAt(2, kind, "kkg nam <<<", gap), "không n", what);
                check(typedAt(2, kind, "k <<kg ", gap), "khônkg ", what);
                check(typedAt(2, kind, "kkg nam <<<<<<<<<<", gap), "", what);
                check(typedAt(2, kind, "vvtj nam <<<<<<tj ", gap), "việt ", what);
                check(typedAt(2, kind, "vvtj dashboard nam <<<<<<<<<oard ", gap), "việt dashboard ", what);
            }
        }
    }

    // English split by its tone keys comes back wherever its first part can be deleted.
    void testEnglish() {
        for (const auto& kind : apps()) {
            if (kind.name == "nothing deletes")
                continue;
            for (const char* word : {"test", "docs", "abstract"})
                for (const int gap : {15, 100, 400})
                    check(typed(kind, std::string(word) + " ", gap), std::string(word) + " ", kind.name + ", " + std::to_string(gap) + " ms: " + word);
        }
    }

    // A quick switch looks like the same field taking focus back, but the words before stay behind.
    void testAnotherField() {
        const std::pair<const char*, const char*> cases[] = {{"vvtj nam <<<<<<", "tj "}, {"das", "hboard "}, {"new ", "nam "}};
        const char*                               wants[] = {"ABCtj ", "ABChboard ", "ABCnam "};
        for (size_t i = 0; i < std::size(cases); ++i) {
            FakeResources resources;
            resources.mutableOptions().inputMethod = "BiAn";
            FakeLoop            loop;
            auto                owned = std::make_unique<FakeApp>(loop, makeField("wayland", true), AppQuirks{});
            FakeApp*            app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            const auto type = [&](const std::string& keys) {
                for (const char c : keys) {
                    app->type(c == '<' ? ngosen::key::BackSpace : static_cast<uint32_t>(c));
                    loop.pump(c == '<' ? 33 : 60);
                }
            };
            type(cases[i].first);
            app->focusNewFieldWith("ABC", 40);
            loop.pump(60);
            type(cases[i].second);
            loop.pump(600);
            check(app->text(), wants[i], std::string("another field after ") + cases[i].first);
        }
    }

    // The Space after an English word is still open, and a tap of Ctrl gives the Vietnamese its keys type.
    void testKeptEnglish() {
        const Case cases[] = {{"ios ", "ios "},
                              {"dashboard nam ", "dashboard nam "},
                              {"ios ^", "nhó "},
                              {"ios ^^", "ios "},
                              {"ios,^", "nhó,"},
                              {"ok ^", "thô "},
                              {"ko nam ", "kho nam "},
                              {"ko^ nam ", "ko nam "},
                              {"^ko nam ", "ko nam "},
                              {"vvtj ios ^nam ", "việt nhó nam "},
                              {"mixed <<r ", "mixer "},
                              {"mixed", "mixed"},
                              {"mixed<r ", "mixer "},
                              {"vvtj mixed, nam ", "việt mixed, nam "},
                              {"mixed^", "mĩ nghê"},
                              {"vvtj kkg nam <<<<<<g ", "việt không "},
                              {"vvtj nam kkg <<<<<<<<<<s ", "viết "},
                              {"dashboard nam <<<<<<<<ard ", "dashboard "},
                              {"dashb<<<hboard ", "dashboard "},
                              {"vvtj test nam <<<<<<<xt ", "việt text "},
                              {"ios <<<", "i"},
                              {"ios <s nam ", "ioss nam "},
                              {"vvtjios <<n ", "việt ion "},
                              {"200k ", "200k "},
                              {"test ./usr ", "test ./usr "},
                              {"ios  ", "ios  "},
                              {"docs-ios ", "docs-ios "},
                              {"TV nam ", "TV nam "},
                              {"OK ^", "THÔ "},
                              {"new ver ", "new ver "},
                              {"co ver ", "co vẻ "},
                              {"ios ^,", "nhó ,"},
                              {"kkg uesugi^ ", "không uesugi "},
                              {"cosmiftest^ nam ", "có mì test nam "},
                              {"cosmifUesugi^ nam ", "có mì Uesugi nam "},
                              {"kkg cosvvtj^^", "không có vvtj"},
                              {"cosvvtj^^^", "có việt "},
                              {"cosmifuesugi^", "có mì uesugi"},
                              {"cosmifuesugi^^", "có mì tré trơi"},
                              {"cosmifuesugi^^^ nam ", "có mifuesugi nam "},
                              {"cosmifuesugi^^^^^ nam ", "có mì tré ugi nam "},
                              {"ues^ugi nam ", "uesugi nam "},
                              {"ues^ugi, nam ", "uesugi, nam "},
                              {"ues^ugi <<k ", "uesugk "},
                              {"ues^^ugi ", "tré trơi "},
                              {"kkg ues^<s nam ", "không ues nam "}};
        for (const auto& kind : apps()) {
            if (kind.name == "nothing deletes")
                continue;
            for (const auto& c : cases)
                for (const int gap : {std::string_view(c.keys).find('<') == std::string_view::npos ? 15 : 80, 60, 400})
                    check(typed(kind, c.keys, gap), c.want, kind.name + ", " + std::to_string(gap) + " ms: " + c.keys);
        }
        // A word already in the field stays there, with one Space after it.
        const App fixed = apps()[4];
        check(typed(fixed, "ios nam ", 60), "nhó nam ", "nothing deletes: ios");
        check(typed(fixed, "ok nam ", 60), "ok nam ", "nothing deletes: ok");
        check(typed(fixed, "ios;", 60), "nhó;", "nothing deletes: ios;");
        check(typed(fixed, "azusaotj nam ", 60), "chấu chọt nam ", "nothing deletes: a listed word inside Vietnamese");
        check(typed(fixed, "nam docs(ios) ", 60), "nam đóc (nhó) ", "nothing deletes: docs(ios)");
        check(typed(fixed, "test nam ", 60), "té t nam ", "nothing deletes: test");
        check(typedAt(2, fixed, "ip <<o ", 60), "io ", "nothing deletes: an English word goes on");
        check(typedAt(2, fixed, "ip <<<o ", 60), "thôi ", "nothing deletes: an English word erased");
    }

    // A word a tap gave back stays as typed in the next field, until a tap makes it Vietnamese again.
    void testRemembersGivenBack() {
        const auto folder = std::filesystem::temp_directory_path() / ("ngosen-core-bian-" + std::to_string(getpid()));
        for (const auto& kind : apps()) {
            if (kind.name == "nothing deletes")
                continue;
            std::filesystem::create_directories(folder);
            FakeResources resources;
            resources.mutableOptions().inputMethod = "BiAn";
            resources.learnDiacriticsInto((folder / "learned").string());
            const Case fields[] = {{"uesugi ", "tré trơi "}, {"uesugi^^ nam ", "tré trơi nam "}, {"uesugi ", "tré trơi "}, {"ues^ugi nam ", "uesugi nam "},
                                   {"uesugi ", "uesugi "},   {"uesugi ^^nam ", "uesugi nam "},   {"uesugi ", "uesugi "},   {"uesugi ^nam ", "tré trơi nam "},
                                   {"uesugi ", "tré trơi "}};
            for (const auto& c : fields)
                check(typed(kind, c.keys, 60, resources), c.want, kind.name + ", remembering: " + c.keys);
            std::filesystem::remove_all(folder);
        }
    }

    // The last word of a field counts too once the focus left it for a while.
    void testRemembersLastWord() {
        const auto folder = std::filesystem::temp_directory_path() / ("ngosen-core-bian-" + std::to_string(getpid()));
        for (const auto& kind : apps()) {
            if (kind.name == "nothing deletes")
                continue;
            std::filesystem::create_directories(folder);
            FakeResources resources;
            resources.mutableOptions().inputMethod = "BiAn";
            resources.learnDiacriticsInto((folder / "learned").string());
            typed(kind, "uesugi^ ", 60, resources, 400, true);
            check(typed(kind, "uesugi ", 60, resources), "uesugi ", kind.name + ", after leaving the field");
            std::filesystem::remove_all(folder);
        }
    }

    // Words typed are learned in an app, and in a terminal only those a tap gave back.
    void testLearnsWords() {
        const auto folder   = std::filesystem::temp_directory_path() / ("ngosen-core-bian-" + std::to_string(getpid()));
        const App  terminal = apps()[3];
        const auto learns   = [&folder](const App& kind, const std::string& keys) {
            std::filesystem::create_directories(folder);
            FakeResources resources;
            resources.mutableOptions().inputMethod = "BiAn";
            resources.learnDiacriticsInto((folder / "learned").string());
            typed(kind, keys, 60, resources);
            const bool learned = resources.learnedDiacritics();
            std::filesystem::remove_all(folder);
            return std::string(learned ? "learned" : "nothing");
        };
        check(learns(apps()[0], "vvtj nam kkg\n"), "learned", "words typed in an app");
        check(learns(terminal, "vvtj nam kkg\n"), "nothing", "words typed in a terminal");
        check(learns(terminal, "uesugi^ nam "), "learned", "a word given back in a terminal");
    }

    void testEnter() {
        for (const auto& kind : apps()) {
            App shows               = kind;
            shows.quirks.showsEnter = true;
            check(typed(shows, "j\nkkg\n", 60), "gì\nkhông\n", kind.name + ": Enter ends the word first");
            check(typed(shows, "vvtj\nnam\n", 60), "việt \nnam\n", kind.name + ": Enter after a tone key");
        }
    }

    void testHiddenInput() {
        FakeResources resources;
        resources.mutableOptions().inputMethod = "BiAn";
        resources.terminalHidesInput           = true;
        check(typed({"terminal", makeField("dbus", false, "konsole"), {}}, "kkgvvtj", 60, resources), "kkgvvtj", "a hidden prompt gets the keys");
    }

    // The box shows once typing pauses, leaves with the next key and never shows at a hidden prompt.
    void testHint() {
        const auto status = [](const std::string& keys, int waitMs, bool hidden, int level = 1, ngosen::BianHints when = ngosen::BianHints::Pause, bool shorter = true) {
            FakeResources resources;
            resources.mutableOptions().inputMethod     = "BiAn";
            resources.mutableOptions().bianLevel       = level;
            resources.mutableOptions().bianHints       = when;
            resources.mutableOptions().bianHintShorter = shorter;
            resources.terminalHidesInput               = hidden;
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
        check(status("v", 700, false), "After v, vowels", "hint after the onset");
        check(status("vvt", 700, false), "End the word", "hint after the final");
        check(status("vvtj", 700, false), "First consonants on other keys (the rest keep their letter)", "hint after a word");
        check(status("v", 300, false), "", "no hint while typing goes on");
        check(status("vvtj,", 700, false), "", "no hint after a comma");
        check(status("v", 700, true), "", "no hint at a hidden prompt");
        using ngosen::BianHints;
        const std::string way = "không: \x02k Space\x03";
        check(status("v", 60, false, 1, BianHints::Always), "After v, vowels", "hints at once");
        check(status("v", 700, false, 1, BianHints::Off), "", "no box when off");
        check(status("kkg ", 60, false, 2), way, "the shorter way right after the word");
        check(status("kkg na", 60, false, 2), way, "the shorter way stays while the next word is typed");
        check(status("kkg nam ", 60, false, 2), "", "the shorter way leaves once the next word ends");
        check(status("kkg ", 60, false, 1), "", "no shorter way at level 1");
        check(status("kkg ", 60, false, 2, BianHints::Pause, false), "", "no shorter way when turned off");
        check(status("kkg kkg kkg kkg ", 60, false, 2), "", "a word is reminded of three times");
    }

    void testHintStaysAfterAppReset() {
        const auto status = [](ngosen::Mode mode, const auto& then) {
            realMode = mode;
            FakeResources resources;
            resources.mutableOptions().inputMethod = "BiAn";
            resources.mutableOptions().bianHints   = ngosen::BianHints::Always;
            FakeLoop            loop;
            auto                owned = std::make_unique<FakeApp>(loop, makeField("dbus", true, "firefox"), AppQuirks());
            FakeApp*            app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            for (const char c : std::string("vvtj")) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(20);
            }
            then(state, loop);
            const std::string shown = app->status().substr(0, app->status().find('\n'));
            realMode                = ngosen::Mode::Sen;
            return shown;
        };
        const std::string hint     = "First consonants on other keys (the rest keep their letter)";
        const auto        appReset = [](ngosen::TypingState& state, FakeLoop&) { state.appReset(); };
        check(status(ngosen::Mode::Sen, appReset), hint, "the box outlives the reset after a commit");
        check(status(ngosen::Mode::Sen,
                     [&](ngosen::TypingState& state, FakeLoop& loop) {
                         loop.pump(200);
                         appReset(state, loop);
                     }),
              "", "a later reset takes the box");
        check(status(ngosen::Mode::Sen, [](ngosen::TypingState& state, FakeLoop&) { state.reset(); }), "", "the toggle key takes the box");
        check(status(ngosen::Mode::Sen, [](ngosen::TypingState& state, FakeLoop&) { state.deactivate(true); }), "", "the box leaves with focus");
    }

    // `^` is a tap of Ctrl, `<` is Backspace.
    void testTapShown() {
        const auto status = [](const std::string& keys, const Field& field, ngosen::BianHints hints = ngosen::BianHints::Off) {
            FakeResources resources;
            resources.mutableOptions().inputMethod     = "BiAn";
            resources.mutableOptions().bianLevel       = 2;
            resources.mutableOptions().bianHints       = hints;
            resources.mutableOptions().bianHintShorter = false;
            FakeLoop            loop;
            auto                owned = std::make_unique<FakeApp>(loop, field, AppQuirks());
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
                app->type(c == '<' ? ngosen::key::BackSpace : static_cast<uint32_t>(c));
                loop.pump(60);
            }
            return app->status();
        };
        const Field       app    = makeField("wayland", true);
        const std::string uesugi = "As typed: \x02uesugi\x03";
        check(status("^", app), "Telex: next word", "a tap before a word");
        check(status("vvtj^", app), "Telex: next word", "a tap after a Vietnamese word");
        check(status("vvtj^^", app), "As typed: \x02vvtj\x03", "one more gives it back");
        check(status("^vie", app), "Telex: this word", "in the word a tap put in Telex");
        check(status("^vieejt ", app), "", "the word in Telex ended");
        check(status("^vieejt,", app), "", "the word in Telex ended by a mark");
        check(status("uesugi^", app), uesugi, "a word given back");
        check(status("ues^ugi", app), uesugi, "letters typed after a word given back");
        check(status("uesugi^<i", app), uesugi, "Backspace into a word given back");
        check(status("uesugi^ <", app), uesugi, "Backspace over the Space after it");
        check(status("uesugi^ ", app), "", "the word given back ended");
        check(status("uesugi^,", app), "", "the word given back ended by a mark");
        check(status("uesugi^^", app), "", "a tap back to Vietnamese");
        check(status("uesugi^ n", app), "", "the word after one given back");
        check(status("^vie", app, ngosen::BianHints::Always), "Telex: this word", "the hints make way");
        check(status("vvtj", app), "", "no tap");
        Field secret     = app;
        secret.sensitive = true;
        check(status("^vie", secret), "", "a tap in a private field");
    }

    void testDoubleSpacePeriod() {
        const auto type = [](int level, const std::string& keys) {
            FakeResources resources;
            resources.mutableOptions().inputMethod         = "BiAn";
            resources.mutableOptions().bianLevel           = level;
            resources.mutableOptions().doubleSpaceToPeriod = true;
            return typed(apps()[0], keys, 60, resources);
        };
        check(type(2, "y  nam "), "anh nam ", "a second Space that types a word is no full stop");
        check(type(2, "vvtj nam  "), "việt nam. ", "other words still take the full stop");
        check(type(1, "nam  "), "nam. ", "level 1 has no second Space");
    }

    // The box belongs to BiAn: it leaves with the input method, English mode and the mode menu, and never
    // tells what a private field holds.
    void testBoxLeaves() {
        const auto status = [](const std::string& keys, bool sensitive, const auto& then) {
            FakeResources resources;
            resources.mutableOptions().inputMethod = "BiAn";
            resources.mutableOptions().bianLevel   = 2;
            FakeLoop loop;
            Field    field            = makeField("dbus", true);
            field.sensitive           = sensitive;
            auto                owned = std::make_unique<FakeApp>(loop, field, AppQuirks());
            FakeApp*            app   = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            for (const char c : keys) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(60);
            }
            then(resources, state, *app);
            loop.pump(700);
            return app->status();
        };
        check(status("kkg ", false,
                     [](FakeResources& resources, ngosen::TypingState& state, FakeApp& app) {
                         resources.mutableOptions().inputMethod = "Telex";
                         state.setEngine();
                         app.type('a');
                     }),
              "", "the box leaves with BiAn");
        check(status("kkg ", false,
                     [](FakeResources&, ngosen::TypingState&, FakeApp& app) {
                         realMode = ngosen::Mode::Off;
                         app.type('a');
                     }),
              "", "the box leaves with Vietnamese");
        realMode = ngosen::Mode::Sen;
        check(status("v", false, [](FakeResources&, ngosen::TypingState& state, FakeApp&) { state.hideBianBox(); }), "", "no box over the mode menu");
        check(status("kkg v", true, [](FakeResources&, ngosen::TypingState&, FakeApp&) {}), "", "no box in a private field");
    }

    void testPreedit() {
        realMode = ngosen::Mode::Preedit;
        check(typed(apps()[0], "vvtjnam kkg ", 60), "việt nam không ", "preedit");
        check(typed(apps()[0], "vvtjn<<nam ", 60), "việtnam ", "preedit Backspace");
        // Words already in the field stay there, and no key is lost.
        check(typedAt(4, apps()[0], "nam dj;", 60), "nam được;", "preedit, a phrase that would change the word before");
        check(typedAt(2, apps()[0], "y  nam ", 60), "em  nam ", "preedit, a second Space");
        check(typed(apps()[0], "ios nam ", 60), "nhó nam ", "preedit, an English word");
        check(typed(apps()[0], "ip nam ", 60), "ip nam ", "preedit, an English word still open");
        check(typed(apps()[0], "mixedx ", 60), "mĩ nghễ ", "preedit, a tone key after a listed word");
        check(typedAt(4, apps()[0], "on;", 60), "thế nào ", "preedit, a phrase still open");
        realMode = ngosen::Mode::Sen;
    }

    // The text remembered for apps that report none is for keys that spell their own letters.
    void testRecentTextStaysOut() {
        App silent{"silent editor", makeField("dbus", false, "code"), {}};
        silent.field.keyEventOrderFix = true;
        for (const std::string keys : {"git <j ", "git a<<j ", "vvtj nam <<<<<j "}) {
            std::string got[2];
            for (const bool seesClicks : {false, true}) {
                FakeResources resources;
                resources.mutableOptions().inputMethod = "BiAn";
                resources.seesClicks                   = seesClicks;
                got[seesClicks ? 1 : 0]                = typed(silent, keys, 60, resources);
            }
            check(got[1], got[0], "a word erased back to in a silent editor: " + keys);
        }
    }

    // Nautilus puts the '/' that opens its location bar there itself and reports it late (#1731).
    void testPathAfterUnseenSlash() {
        for (const auto mode : {ngosen::Mode::Sen, ngosen::Mode::Preedit}) {
            realMode = mode;
            FakeLoop      loop;
            FakeResources resources;
            resources.mutableOptions().inputMethod = "BiAn";
            Field bar                              = makeField("ibus", true, "org.gnome.Nautilus.desktop");
            bar.url                                = true;
            auto                owned              = std::make_unique<FakeApp>(loop, bar, AppQuirks{.hidesSelectionEnd = true});
            FakeApp*            app                = owned.get();
            ngosen::TypingState state(&resources, std::move(owned));
            app->attach(&state);
            app->pageTakesKeyUnreported('/', "/");
            for (const char c : std::string("bac ")) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(100);
            }
            loop.pump(600);
            check(app->text(), "/bac ", mode == ngosen::Mode::Sen ? "sen, a path after an unseen slash" : "preedit, a path after an unseen slash");
        }
        realMode = ngosen::Mode::Sen;
    }

    // What the terminal typed in runs, and what else is going on around it.
    struct Prompt {
        std::string           program = "bash";
        std::set<std::string> othersRead; ///< other terminals read with every key
        int                   level    = 3;
        bool                  unread   = false; ///< the terminal does not read what is typed
        std::string           frontend = "dbus";
        std::string           app      = "gnome-terminal-server";
        int                   looks    = 0; ///< set: how often the programs were looked at
        int                   waitMs   = 600;
        std::string           status; ///< set: what the box shows
    };

    // `^` is a quick tap of Ctrl, \x01 Ctrl+E, \x02 a click, \x03 Ctrl+C, \x04 a shortcut to a tab with an agent in it, and
    // \x06 focus leaving and coming back. Enter shows as a line break; \x05 starts an agent and \x07 ends it.
    // \x0c is a click we do not see on a pane with an agent, while another agent reads too, and \x0f a shortcut to a
    // tab with a shell. Keys between two \x0b come at once. \x08 leaves one key unread, and after \x0e none is read.
    std::string typedAtPrompt(const std::string& keys, Prompt& prompt, int gapMs = 80) {
        FakeLoop      loop;
        FakeResources resources;
        resources.mutableOptions().inputMethod = "BiAn";
        resources.mutableOptions().bianLevel   = prompt.level;
        resources.seesClicks                   = true;
        resources.programs        = {{"1", {1, 1, {prompt.program}}}, {"2", {2, 2, {"claude"}}}, {"3", {4, 4, {"claude"}}}, {"4", {5, 5, {"bash"}}}, {"mux", {3, 3, {"tmux"}}}};
        Field terminal            = makeField(prompt.frontend, prompt.frontend == "wayland", prompt.app);
        terminal.keyEventOrderFix = true;
        auto                owned = std::make_unique<FakeApp>(loop, terminal, AppQuirks{.reportsEmptyText = terminal.surroundingText, .showsEnter = true});
        FakeApp*            app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        std::string typedIn = "1";
        bool        atOnce  = false;
        bool        busy    = false;
        for (const char c : keys) {
            switch (c) {
                case '^': {
                    FakeKey down(ngosen::key::Control_L);
                    state.keyEvent(down);
                    loop.pump(20);
                    FakeKey up(ngosen::key::Control_L, true, ngosen::modifier::Ctrl);
                    state.keyEvent(up);
                    loop.pump(gapMs);
                    continue;
                }
                case '\x02': g_mouse_clicked.store(true); continue;
                case '\x04':
                    app->type('t' | ngosen::test::WithCtrl);
                    typedIn = "2";
                    break;
                case '\x0f':
                    app->type('t' | ngosen::test::WithCtrl);
                    typedIn = "4";
                    break;
                case '\x0c':
                    typedIn           = "2";
                    prompt.othersRead = {"3"};
                    continue;
                case '\x06':
                    state.reset(true);
                    state.activate(ngosen::Mode::Sen, true);
                    continue;
                case '\x0b': atOnce = !atOnce; continue;
                case '\x08': busy = true; continue;
                case '\x0e': prompt.unread = true; continue;
                case '\x05': resources.programs["1"] = {1, 9, {"claude"}}; continue;
                case '\x07': resources.programs["1"] = {1, 1, {prompt.program}}; continue;
                case '\x01': app->type('e' | ngosen::test::WithCtrl); break;
                case '\x03': app->type('c' | ngosen::test::WithCtrl); break;
                case '<': app->type(ngosen::key::BackSpace); break;
                case '\n': app->type(ngosen::key::Return); break;
                default: app->type(static_cast<uint32_t>(c)); break;
            }
            if (!prompt.unread && !std::exchange(busy, false))
                resources.terminalsRead.insert(typedIn);
            resources.terminalsRead.insert(prompt.othersRead.begin(), prompt.othersRead.end());
            if (!atOnce)
                loop.pump(gapMs);
        }
        loop.pump(prompt.waitMs);
        g_mouse_clicked.store(false);
        prompt.looks  = resources.looksAtPrograms;
        prompt.status = app->status();
        return app->text();
    }

    void testReadsOfNextField() {
        FakeLoop      loop;
        FakeResources resources;
        resources.mutableOptions().inputMethod = "BiAn";
        resources.programs                     = {{"1", {1, 1, {"bash"}}}, {"2", {2, 2, {"claude"}}}};
        auto                owned              = std::make_unique<FakeApp>(loop, makeField("dbus", false, "gnome-terminal-server"), AppQuirks{});
        FakeApp*            app                = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        app->type('n');
        state.deactivate(true);
        // As the next field does at its first key.
        resources.followTypedTerminal(true);
        resources.terminalsRead = {"1"};
        loop.pump(100);
        check(resources.typedTerminal().value_or("none"), "none", "a field left closes the reads of the next one");
    }

    void testShellPrompt() {
        const auto at = [](const std::string& keys, const std::string& want, const std::string& what, Prompt prompt = {}, int gapMs = 80) {
            check(typedAtPrompt(keys, prompt, gapMs), want, "shell prompt, " + what + ": " + keys);
        };
        for (const int gap : {45, 80, 250})
            at("ls -la\ncd /tmp\nssh df du\nmkdir rg tar\n", "ls -la\ncd /tmp\nssh df du\nmkdir rg tar\n", "commands", {}, gap);
        at("lss<\nls", "ls\nls", "Backspace");
        // The first key after focus shows as đ, ch, kh or ư before the terminal is known.
        for (const int gap : {15, 45, 80, 250})
            for (const char* line : {"df -h du\ndu", "apt list\nls", "kill ls\nls", "w ls\nls", "D du\nls", "docker ps\nls"})
                at(line, line, "first line, " + std::to_string(gap) + " ms", {}, gap);
        // The rest is typed while the first letter is being put back.
        at("a\x0b"
           "pd\x0b\nls",
           "apd\nls", "typed fast");
        at("a\x0bp\x04vvtj \x0bnam ", "apviệt nam ", "a shortcut while the first letter is put back");
        at("ls \x0c"
           "x vvtj nam ",
           "ls x việt nam ", "a click we do not see on an agent");
        at("ls \x0e"
           "12 vvtj nam ",
           "ls 12 việt nam ", "a pane that is not watched");
        at("ls \x06^vvtj nam ", "ls vvtj nam ", "Ctrl before any key in a field");
        at("ls\x0b \x06\x0b^vvtj nam ", "ls vvtj nam ", "Ctrl in a field entered right after a key");
        at("ls \x01^vvtj nam ", "ls vvtj nam ", "Ctrl right after a shortcut");
        at("ls ^vvtj \x0f"
           "cd ls ",
           "ls việt cd ls ", "Vietnamese stays in its tab");
        at("ls \x08-d\nls", "ls -d\nls", "a terminal that got busy");
        at("ls \x01"
           "df",
           "ls df", "after a shortcut");
        at("ls\n\x05vvtj nam\n\x07ls du", "ls\nviệt nam\nls du", "an agent started and ended");
        at("cd\x03"
           "cd ",
           "cdcd ", "after Ctrl+C");
        at("ls", "ls", "in a multiplexer", {.othersRead = {"mux"}});
        at("ls", "ls", "Konsole over Wayland", {.frontend = "wayland", .app = "konsole"});
        for (int level = 1; level <= 4; ++level)
            for (char a = 'a'; a <= 'z'; ++a) {
                std::string keys;
                for (const char b : {'a', 'f', 'j', 's', 'w'})
                    keys += std::string{a, b} + "\n";
                at(keys, keys, "two letters at level " + std::to_string(level), {.level = level});
            }

        at("vvtj nam ", "việt nam ", "the chat box of an agent", {.program = "claude"});
        at("vvtj nam ", "việt nam ", "another program", {.program = "vim"});
        at("vvtj nam ", "việt nam ", "a shell script", {.program = "bash script"});
        at("vvtj nam ", "việt nam ", "a terminal nothing reads", {.unread = true});
        at("vvtj nam ", "việt nam ", "others read with every key", {.othersRead = {"2"}});
        at("ls \x04vvtj nam ", "ls việt nam ", "moving to an agent in another tab");

        at("git commit ^vvtj nam\nls", "git commit việt nam\nls", "Ctrl gives Vietnamese until Enter");
        at("ls^\x03ls", "lsls", "Ctrl+C ends the Vietnamese");
        at("ls ^\x02ls", "ls ls", "a click ends the Vietnamese");
        at("ls ^\x06ls", "ls ls", "leaving ends the Vietnamese");
        at("ls\n^vvtj ", "ls\nviệt ", "Ctrl before the first key of a line");
        at("ls ^vvtj^^", "ls vvtj", "Ctrl twice after a Vietnamese word gives it back");

        for (const auto& [waitMs, want] : std::vector<std::pair<int, std::string>>{{600, "Vietnamese until Enter"}, {2500, ""}}) {
            Prompt tapped{.waitMs = waitMs};
            typedAtPrompt("ls ^", tapped);
            check(tapped.status, want, "the box " + std::to_string(waitMs) + " ms after Ctrl at a prompt");
        }

        Prompt prompt;
        typedAtPrompt("ls -la /tmp src docs", prompt);
        check(std::to_string(prompt.looks), "1", "programs looked at once a line");
    }
} // namespace

int main() {
    realMode = ngosen::Mode::Sen;
    testWords();
    testChromiumAddressBarUnderGnome();
    testLevels();
    testLongText();
    testRandomKeys();
    testHeldBackspace();
    testEnglish();
    testKeptEnglish();
    testRemembersGivenBack();
    testRemembersLastWord();
    testLearnsWords();
    testAnotherField();
    testEnter();
    testHiddenInput();
    testPreedit();
    testHint();
    testHintStaysAfterAppReset();
    testBoxLeaves();
    testTapShown();
    testDoubleSpacePeriod();
    testRecentTextStaysOut();
    testPathAfterUnseenSlash();
    testReadsOfNextField();
    testShellPrompt();
    if (failures == 0)
        std::cout << "All BiAn tests passed\n";
    return failures == 0 ? 0 : 1;
}
