// SPDX-License-Identifier: GPL-3.0-or-later
// Programs in a terminal that the user keeps in English, next to others that take Vietnamese.
#include "fake-app.h"
#include "fake-engine.h"

#include "ngosen-globals.h"
#include "ngosen-keysym.h"
#include "ngosen-state.h"

#include <iostream>
#include <memory>
#include <set>
#include <string>
#include <utility>
#include <vector>

namespace {
    using ngosen::test::AppQuirks;
    using ngosen::test::FakeApp;
    using ngosen::test::FakeLoop;
    using ngosen::test::FakeResources;

    int  failures = 0;

    void check(const std::string& got, const std::string& want, const std::string& what) {
        if (got != want) {
            std::cerr << "FAIL: " << what << ": got \"" << got << "\", want \"" << want << "\"\n";
            ++failures;
        }
    }

    struct Setup {
        std::string           method      = "Telex";
        ngosen::Mode          mode        = ngosen::Mode::Sen;
        std::set<std::string> english     = {"nvim"};
        std::set<std::string> alsoRead    = {};    ///< other terminals read with every key
        bool                  unread      = false; ///< no terminal is seen reading
        size_t                readsAlone  = 0;     ///< set: the others stop reading after this many keys
        bool                  doubleSpace = false; ///< two spaces make a period
        bool                  elsewhere   = true;  ///< nvim runs in terminal 2
        int                   looks       = 0;     ///< set: how often the programs were looked at
    };

    // Each of these goes to another terminal, or changes what runs in the first one:
    // {e} the shortcut to a tab with nvim, {o} to one with opencode, {s} to one with bash, {f} focus leaves and comes
    // back, {a} or comes to a window with opencode, {u} a click no one tells of leads to opencode, {p} a new pane with nvim opens and has the keys, {x} nvim becomes opencode, {m} vim starts, {n} nvim starts in the first terminal and {q} ends, {g} git runs there and {c} opens nvim for it, which {d}
    // closes, {t} a tmux command, read by tmux alone, to the pane with opencode, {w} two seconds go by, {i} Vietnamese goes off and {v} on again, {r} on with the words typed meanwhile, {E} is Escape, {k} the app resets the field, {j} is Down, read by tmux alone, {z} nvim goes to English from the menu and {y} back, {Z} opencode too, {b} the shortcut back to the first terminal.
    std::string typed(const std::string& keys, Setup& setup, int gapMs = 80) {
        FakeLoop      loop;
        FakeResources resources;
        resources.mutableOptions().inputMethod         = setup.method;
        resources.mutableOptions().doubleSpaceToPeriod = setup.doubleSpace;
        resources.seesClicks                           = true;
        resources.setEnglishPrograms(setup.english);
        const auto run = [&](int group, std::vector<std::string> programs, std::vector<int> processes) {
            resources.programs["1"] = {1, group, std::move(programs), std::move(processes)};
        };
        resources.programs = {{"2", {2, 2, {"nvim"}, {2}}}, {"3", {3, 3, {"opencode"}, {3}}}, {"4", {4, 4, {"bash"}, {4}}}, {"mux", {5, 5, {"tmux"}, {5}}}};
        if (!setup.elsewhere)
            resources.programs.erase("2");
        ngosen::Field terminal;
        terminal.frontend         = "dbus";
        terminal.program          = "gnome-terminal-server";
        terminal.preedit          = true;
        terminal.keyEventOrderFix = true;
        run(1, {"bash"}, {1});
        realMode                  = setup.mode;
        auto                owned = std::make_unique<FakeApp>(loop, terminal, AppQuirks{.showsEnter = true});
        FakeApp*            app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        std::string at = "1";
        for (size_t i = 0; i < keys.size(); ++i) {
            uint32_t sym = static_cast<unsigned char>(keys[i]);
            if (keys[i] == '{') {
                const char what = keys[i + 1];
                i += 2;
                const std::string tabs = "eos";
                if (const auto tab = tabs.find(what); tab != std::string::npos) {
                    app->type('t' | ngosen::test::WithCtrl);
                    if (!setup.unread)
                        resources.terminalsRead.insert(at);
                    at = std::to_string(tab + 2);
                    loop.pump(gapMs);
                    continue;
                }
                switch (what) {
                    case 'j':
                        app->type(ngosen::key::Down);
                        resources.terminalsRead = {"mux"};
                        loop.pump(gapMs);
                        continue;
                    case 't':
                        app->type('t' | ngosen::test::WithCtrl);
                        resources.terminalsRead = {"mux"};
                        loop.pump(gapMs);
                        app->type('o');
                        resources.terminalsRead = {"mux"};
                        loop.pump(gapMs);
                        at = "3";
                        continue;
                    case 'f':
                        state.reset(true);
                        state.activate(setup.mode, true);
                        continue;
                    case 'a':
                        state.reset(true);
                        state.activate(setup.mode, true);
                        at = "3";
                        continue;
                    case 'n': run(9, {"nvim", "nvim"}, {9, 10}); continue;
                    case 'p':
                        resources.programs["6"] = {6, 6, {"nvim"}, {6}};
                        resources.unwatched     = "6";
                        at                      = "6";
                        continue;
                    case 'k': state.appReset(); continue;
                    case 'z':
                        resources.setEnglishPrograms({"nvim"});
                        state.keepInEnglish("nvim");
                        continue;
                    case 'Z': resources.setEnglishPrograms({"nvim", "opencode"}); continue;
                    case 'b':
                        app->type('t' | ngosen::test::WithCtrl);
                        resources.terminalsRead.insert(at);
                        at = "1";
                        loop.pump(gapMs);
                        continue;
                    case 'y':
                        resources.setEnglishPrograms({});
                        state.takeVietnameseAgain("nvim");
                        continue;
                    case 'u': at = "3"; continue;
                    case 'x': run(9, {"opencode", "opencode"}, {9, 10}); continue;
                    case 'm': run(9, {"vim"}, {9}); continue;
                    case 'q': run(1, {"bash"}, {1}); continue;
                    case 'g': run(8, {"git"}, {8}); continue;
                    case 'c': run(8, {"git", "nvim"}, {8, 11}); continue;
                    case 'd': run(8, {"git"}, {8}); continue;
                    case 'w': loop.pump(2000); continue;
                    case 'i': realMode = ngosen::Mode::Off; continue;
                    case 'r':
                        state.activate(setup.mode, false);
                        state.offerRetype();
                        loop.pump(300);
                        continue;
                    case 'v': realMode = setup.mode; continue;
                    default: sym = ngosen::key::Escape;
                }
            } else if (keys[i] == '<')
                sym = ngosen::key::BackSpace;
            else if (keys[i] == '\n')
                sym = ngosen::key::Return;
            app->type(sym);
            if (!setup.unread)
                resources.terminalsRead.insert(at);
            if (setup.readsAlone == 0 || i < setup.readsAlone)
                resources.terminalsRead.insert(setup.alsoRead.begin(), setup.alsoRead.end());
            loop.pump(gapMs);
        }
        loop.pump(600);
        setup.looks = resources.looksAtPrograms;
        return app->text();
    }

    void at(const std::string& keys, const std::string& want, const std::string& what, Setup setup = {}, int gapMs = 80) {
        check(typed(keys, setup, gapMs), want, what + " (" + keys + ", " + std::to_string(gapMs) + " ms)");
    }

    void testFirstKeys() {
        for (const int gap : {15, 45, 80, 250}) {
            for (const char* keys : {"ww", "ddas", "ows ", "aa[w", "w", "[["}) {
                const std::string raw = keys;
                at("{e}" + raw, raw, "nvim in another tab", {}, gap);
                at("{e}jj{f}" + raw, "jj" + raw, "back in the window with nvim", {}, gap);
                at("a \n{n}" + raw, "a \n" + raw, "nvim just started", {}, gap);
            }
            at("{e}ddw{o}tieengs vieetj ", "ddwtiếng việt ", "opencode after nvim", {}, gap);
            at("{e}ddw{o}ddaay uwowcs dduwowngf ", "ddwđây ước đường ", "a first letter that changes", {}, gap);
            at("{f}ddaays ", "đấy ", "back in a window with a shell", {}, gap);
            at("{e}wdd{a}ddaays ", "wddđấy ", "from nvim to a window with opencode", {}, gap);
        }
        at("{o}dda<<ddi ", "đi ", "Backspace over the first keys");
        at("dda<is ", "đí ", "Backspace as the terminal is told from others", {.alsoRead = {"4"}, .readsAlone = 2});
        at("{o}d<vieets ", "viết ", "Backspace before the terminal is known", {}, 15);
    }

    void testStartAndEnd() {
        at("vieetj \n{n}wdd{q}vieetj ", "việt \nwddviệt ", "nvim runs and ends");
        at("a \n{g}{w}{c}wdd{d}{q}vieetj ", "a \nwddviệt ", "git opens nvim late");
        at("a \n{g}{w}{c}wdd{d}vieetj ", "a \nwddviệt ", "nvim ends and git goes on");
        at("a \n{g}y {w}{c}wdd{d}{q}vieetj ", "a \ny wddviệt ", "git opens nvim after a key typed meanwhile");
        at("a \n{g}y {c}wdd{d}{q}vieetj ", "a \ny wddviệt ", "git opens nvim while the user types");
        at("ww\n{n}{w}x {q}ww ddas", "ww\nx ww ddas", "back at a shell kept in English", {.english = {"bash"}});
        at("a \n{n}wdd{x} vieetj ", "a \nwdd việt ", "nvim's process goes on as opencode");
        at("{e}jj{u}ddaays ", "jjđấy ", "a switch not told of");
        at("{e}/ww\n{o}uwowcs gif ", "/ww\nước gì ", "a search in nvim before opencode");
        at("{f}vim\n{m}dd{w}ivieetj {E}dd", "vim\nddiviệt dd", "insert mode in vim, which is not named, after a pause");
        at("{f}vim\ndddd", "vim\ndddd", "vim, which is not named, as the first command");
        at("ww\nvim\n{m}dddd", "ww\nvim\ndddd", "vim, which is not named, from a shell kept in English", {.english = {"bash"}});
        at("{e}ww\nvim\n{u}ddaays ", "ww\nvim\nđấy ", "the name of vim typed in nvim");
        at("{o}d{k}d ", "dd ", "a key typed before the app reset the field");
        at("a \n{g}foo {w}x ", "a \nfoo x ", "a space on each side of a key kept as typed", {.doubleSpace = true});
        at("a{f}  x", "a  x", "two spaces, the first before the terminal is known", {.doubleSpace = true});
        at("{f}/usr/test ", "/usr/test ", "a path as the first word");
        at("{i}tieengs vieetj{r}", "tiếng việt", "words typed while in English");
        at("{i}ls{e}{v}ww", "lsww", "to nvim while in English");
        at("{e}jj{i}x{o}{v}ddaays ", "jjxđấy ", "from nvim to opencode while in English");
    }

    void testVimAfterEnglish() {
        const Setup none{.english = {}};
        at("nvim\n{n}{z}dd{y}{E}obanf banf ", "nvim\nddobàn bàn ", "nvim takes Vietnamese again in normal mode", none);
        at("nvim\n{n}{z}ddibanf{y}banf ", "nvim\nddibanfbàn ", "nvim takes Vietnamese again in insert mode", none);
        at("nvim\n{n}{z}ddix{E}{y}obanf banf ", "nvim\nddixobàn bàn ", "Escape typed while in English", none);
        at("nvim\n{n}dd{z}dd:w\n{y}obanf banf ", "nvim\ndddd:w\nobàn bàn ", "a command line while in English", none);
        at("nvim\n{n}{z}dd{y}{E}obanf banf ", "nvim\nddobàn bàn ", "nvim takes Vietnamese again in Preedit", {.mode = ngosen::Mode::Preedit, .english = {}});
        at("nvim\n{n}dd{E}{y}obanf banf ", "nvim\nddobàn bàn ", "nvim started from a shell kept in English", {.english = {"bash", "nvim"}});
        at("nvim\n{n}dd{E}obanf banf ZZ{q}ibanf ", "nvim\nddobàn bàn ZZibanf ", "no menu", none);
        at("nvim\n{n}{Z}dd{o}wwiix{b}{w}j{y}dd ", "nvim\nddwwiixjdd ", "text in an English chat is not Vim's", none);
        at("nvim\n{n}{Z}dd{o}ww{b}{w}i{w}x{y} banf ", "nvim\nddwwix bàn ", "a key before the program is known", none);
        at("nvim\n{n}i{z}{y}banf ", "nvim\nibàn ", "off and on with no key between", none);
        at("nvim\n{n}{z}dd/{y}tieengs ", "nvim\ndd/tiếng ", "a search begun in English", none);
        at("nvim\n{n}{z}dd:q{y}\n{q}banf ", "nvim\ndd:q\nbàn ", "a quit begun in English", none);
        at("nvim\n{n}{z}ddc{y}wbanf ", "nvim\nddcwbàn ", "a command begun in English", none);
        at("nvim\n{n}{z}ddU{y}dd", "nvim\nddUdd", "a command not followed stays in normal mode", none);
        at("nvim\n{n}{z}dd{y}{E}ZZ{q}nvim\n{n}ibanf banf ", "nvim\nddZZnvim\nibàn bàn ", "the next nvim after that", none);
    }

    void testMultiplexer() {
        for (const int gap : {45, 80})
            at("{e}wdd{t}vieetj nam ", "wddoviệt nam ", "a command of tmux is no part of the word", {.alsoRead = {"mux"}}, gap);
        at("{o}vieetj {t}{p}wdd dd", "việt owdd dd", "a pane opened after the look", {.alsoRead = {"mux"}, .elsewhere = false});
    }

    void testNeverKnown() {
        at("tieengs vieetj nam ddaau ", "tiếng việt nam đâu ", "no terminal seen reading", {.unread = true});
        at("ddi aw ", "đi ă ", "short words, no terminal seen reading and none with nvim", {.unread = true, .elsewhere = false});
        at("tieengs vieetj nam ddaau ", "tiếng việt nam đâu ", "others read with every key", {.alsoRead = {"3"}});
        at("{o}ddaays vieetj ", "đấy việt ", "opencode, a shell reads with every key", {.alsoRead = {"4"}});
    }

    void testOtherMethods() {
        at("{e}d9a1{o}d9a6y2 vie65t ", "d9a1đầy việt ", "VNI", {.method = "VNI"});
        const auto preedit = ngosen::Mode::Preedit;
        at("{e}wdd{o}nam vieetj ", "wddnam việt ", "Preedit", {.mode = preedit});
        at("{o}nam {w}vieetj {w}ddaau ", "nam việt đâu ", "Preedit, after a pause", {.mode = preedit});
        at("{o}nam \nvieetj \n", "nam \nviệt \n", "Preedit, after Enter", {.mode = preedit});
        at("{e}wdd{o}d<vieetj nam ", "wddviệt nam ", "Preedit, the first letter erased", {.mode = preedit});
        at("a vieetj \n{n}wdd\n", "a việt \nwdd\n", "Preedit, nvim started", {.mode = preedit});
    }

    // The first keys go to the app as typed, and the word must still end up the same.
    void testSameAsWithoutPrograms() {
        for (const char* keys : {"w ddi ", "wa ddi ", "uow ", "[ ", "ddi  ", "as ", "gif ", "ow. ", "test ", "Ddi ", "DDi "})
            for (const int gap : {15, 80}) {
                Setup none{.english = {}};
                at(std::string("{o}") + keys, typed(std::string("{o}") + keys, none, gap), "as with no program kept in English", {}, gap);
            }
    }

    void testNoProgramNamed() {
        Setup none{.english = {}};
        check(typed("{e}ddi {o}vieetj \n{n}vieetj ", none), "đi việt \nviệt ", "no program is kept in English");
        check(std::to_string(none.looks), "0", "no look at the programs then");
        Setup one;
        typed("{e}wwww{E}dd{E}ww{E}dd", one);
        check(std::to_string(one.looks), "2", "looks at the programs after the switch alone, not at each key");
        Setup copyMode{.alsoRead = {"mux"}};
        typed("{o}vieetj {t}{j}{j}{j}{j}{j}{j}{j}{j}{j}{j}", copyMode);
        check(std::to_string(copyMode.looks), "4", "no look at each key that tmux takes itself");
    }

    void testProgramTyped() {
        const auto name = [](const ngosen::Foreground& now, std::set<int> piped = {}, std::set<std::string> english = {}) {
            FakeResources resources;
            resources.programs       = {{"1", now}};
            resources.pipedProcesses = std::move(piped);
            resources.setEnglishPrograms(std::move(english));
            resources.followTypedTerminal(true);
            resources.terminalsRead = {"1"};
            const auto typed        = resources.programTyped();
            return !typed ? "none" : typed->name + (typed->english ? " in English" : "");
        };
        check(name({1, 8, {"nvim"}, {8}}), "nvim", "one program");
        check(name({1, 8, {"git", "nvim"}, {8, 11}}), "nvim", "the editor git opened");
        check(name({1, 8, {"claude", "node"}, {8, 11}}, {11}), "claude", "an agent and its server");
        check(name({1, 8, {"git", "nvim"}, {8, 11}}, {}, {"git"}), "git in English", "the one kept in English is the one to switch");
        check(name({1, 8, {"less"}, {8}}, {8}), "less", "a pager whose input is a file");
    }
} // namespace

int main() {
    testProgramTyped();
    testFirstKeys();
    testStartAndEnd();
    testVimAfterEnglish();
    testMultiplexer();
    testNeverKnown();
    testOtherMethods();
    testSameAsWithoutPrograms();
    testNoProgramNamed();
    if (failures == 0)
        std::cout << "All English program tests passed\n";
    return failures == 0 ? 0 : 1;
}
