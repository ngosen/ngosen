/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
// A word that starts with '/' reaches the app as typed, key by key; other words keep their tones.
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

    Field makeField(bool surroundingText = true) {
        Field field;
        field.frontend        = "wayland";
        field.surroundingText = surroundingText;
        field.preedit         = true;
        return field;
    }

    std::vector<uint32_t> keysOf(const std::string& typed) {
        return {typed.begin(), typed.end()};
    }

    constexpr uint32_t Click     = 0;
    constexpr uint32_t NewFocus  = 1;
    constexpr uint32_t AppReset  = 2;
    constexpr uint32_t NewWindow = 3;

    // The app's text after each key, typed 20 ms apart. Click, NewFocus, AppReset and NewWindow stand
    // for those events; the shells pass an app's reset on only when no word is in progress.
    std::vector<std::string> textAfterEachKey(Mode mode, const std::vector<uint32_t>& keys, bool surroundingText = true, const std::function<void(FakeResources&)>& configure = {},
                                              AppQuirks quirks = {}) {
        FakeResources resources;
        if (configure)
            configure(resources);
        realMode = mode;
        realtextLen.store(0);
        FakeLoop            loop;
        auto                owned = std::make_unique<FakeApp>(loop, makeField(surroundingText), quirks);
        FakeApp*            app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        std::vector<std::string> texts;
        for (const uint32_t key : keys) {
            if (key == Click) {
                g_mouse_clicked.store(true);
                continue;
            }
            if (key == NewFocus) {
                state.reset(true);
                continue;
            }
            if (key == AppReset) {
                if (state.isEmptyHistory())
                    state.reset(false);
                continue;
            }
            if (key == NewWindow) {
                app->focusNewEmptyField(mode, 500);
                loop.pump(600);
                continue;
            }
            app->type(key);
            loop.pump(20);
            texts.push_back(app->text());
        }
        return texts;
    }

    std::string finalText(Mode mode, const std::string& typed, bool surroundingText = true, const std::function<void(FakeResources&)>& configure = {}) {
        return textAfterEachKey(mode, keysOf(typed), surroundingText, configure).back();
    }

    const char* modeName(Mode mode) {
        return mode == Mode::Sen ? "sen" : "preedit";
    }

    // Counts the keys from the '/' on after which the app shows anything but the keys typed so far.
    // Preedit holds a word before the '/' until the space after it, as it should.
    void checkTypedAsIs(const std::string& what, const std::vector<std::string>& typed) {
        for (const Mode mode : {Mode::Sen, Mode::Preedit}) {
            int         steps = 0, wrong = 0;
            std::string shown;
            for (const auto& word : typed) {
                const auto texts = textAfterEachKey(mode, keysOf(word));
                for (size_t i = word.find('/'); i < texts.size(); ++i) {
                    ++steps;
                    if (texts[i] != word.substr(0, i + 1)) {
                        ++wrong;
                        shown += " " + texts[i];
                    }
                }
            }
            check(wrong == 0, what + " (" + modeName(mode) + "): each key reaches the app as typed", std::to_string(wrong) + "/" + std::to_string(steps) + " keys wrong:" + shown);
        }
    }

    void testCommands() {
        checkTypedAsIs("commands", {"/resume", "/clear",  "/compact", "/cost",    "/model",  "/help",  "/status", "/init",        "/memory", "/login",  "/doctor", "/review",
                                    "/exit",   "/agents", "/config",  "/context", "/export", "/hooks", "/mcp",    "/permissions", "/plan",   "/rewind", "/usage",  "/vim",
                                    "/theme",  "/remind", "/giphy",   "/invite",  "/topic",  "/away",  "/me",     "/nick",        "/shrug",  "/home/pi"});
    }

    void testPathsAfterSpace() {
        checkTypedAsIs("paths", {"cd /usr/share", "cd /etc/hosts", "cd /var/log", "cd /tmp", "cd /opt", "cd /dev/null", "cd /proc", "cd /boot", "cd /srv", "cd /sys"});
        checkTypedAsIs("other path characters", {"cd /usr/include/c++/14/bits", "ls /home/u/.config/foo@bar/test", "cd /tmp/a,b=c/test"});
        checkTypedAsIs("relative paths and quoted commands", {"cd ./test", "cd ../test", "ls ~/test", "`/cost`", "(/usage)"});
    }

    void testVietnameseKeepsTones() {
        const std::vector<std::pair<std::string, std::string>> cases = {
            {"@nguyeenx ", "@nguyễn "},
            {"@Hoangf Anh ", "@Hoàng Anh "},
            {"vaf/hoawcj ", "và/hoặc "},
            {"1/2 ngayf ", "1/2 ngày "},
            {"km/h ", "km/h "},
            {"26/10 ", "26/10 "},
            {"a/b ", "a/b "},
            {"xin chaof /resume ", "xin chào /resume "},
            {"/resume xin chaof ", "/resume xin chào "},
        };
        for (const Mode mode : {Mode::Sen, Mode::Preedit}) {
            for (const auto& [typed, want] : cases) {
                const std::string got = finalText(mode, typed);
                check(got == want, std::string(modeName(mode)) + ": " + typed + "-> " + want, got);
            }
        }
    }

    void testWordEnds() {
        using namespace ngosen::key;
        std::vector<uint32_t> keys = {'/', BackSpace};
        for (const char c : std::string("vieetj "))
            keys.push_back(static_cast<uint32_t>(c));
        std::string got = textAfterEachKey(Mode::Sen, keys).back();
        check(got == "việt ", "deleting the '/' types Vietnamese again", got);

        keys = {'/', 'r', 'e', 's', Tab};
        for (const char c : std::string("vieetj "))
            keys.push_back(static_cast<uint32_t>(c));
        got = textAfterEachKey(Mode::Sen, keys).back();
        check(got == "/resviệt ", "Tab, as when an app completes the command, types Vietnamese again", got);
    }

    std::vector<uint32_t> keysAround(const std::string& before, uint32_t event, const std::string& after) {
        std::vector<uint32_t> keys = keysOf(before);
        keys.push_back(event);
        for (const uint32_t k : keysOf(after))
            keys.push_back(k);
        return keys;
    }

    void testFieldWithoutReports() {
        std::string got = finalText(Mode::Sen, "xin chaof /cost", false);
        check(got == "xin chào /cost", "a field without surrounding text: '/' after a space starts a word", got);
        got = textAfterEachKey(Mode::Sen, keysAround("xin", NewFocus, "/cost"), false).back();
        check(got == "xin/cost", "a field without surrounding text: '/' first after focus starts a word", got);
        got = finalText(Mode::Sen, "xin/rest", false);
        check(got == "xin/rét", "a field without surrounding text: '/' inside a word is not a command", got);
    }

    void testClickEndsRawWord() {
        const std::string got = textAfterEachKey(Mode::Sen, keysAround("/us", Click, "vieetj"), false).back();
        check(got == "/usviệt", "a click ends the raw word", got);
    }

    void testDoubledKeysStayRaw() {
        std::string got = finalText(Mode::Sen, "/tmp/my--dir", true, [](FakeResources& r) { r.mutableOptions().doubleHyphenToEmDash = true; });
        check(got == "/tmp/my--dir", "-- stays as typed in a path", got);
        got = finalText(Mode::Sen, "a /x  b", true, [](FakeResources& r) { r.mutableOptions().doubleSpaceToPeriod = true; });
        check(got == "a /x. b", "two spaces after a raw word still give a period", got);
        got = finalText(Mode::Sen, "a /x b", true, [](FakeResources& r) { r.mutableOptions().doubleSpaceToPeriod = true; });
        check(got == "a /x b", "the space before the '/' and the one after the word are not a double space", got);
    }

    // Firefox through the fcitx4 frontend resets the context after each key that reaches it unchanged.
    void testAppResetAfterEachKey() {
        const std::vector<std::pair<Mode, std::string>> cases = {{Mode::Sen, "/cost "}, {Mode::Preedit, "/cost "}, {Mode::Sen, "cd /usr/share "}};
        for (const auto& [mode, typed] : cases) {
            std::vector<uint32_t> keys;
            for (const uint32_t k : keysOf(typed)) {
                keys.push_back(k);
                keys.push_back(AppReset);
            }
            const std::string got = textAfterEachKey(mode, keys).back();
            check(got == typed, std::string(modeName(mode)) + ": " + typed + "with a reset after each key", got);
        }
    }

    // Clearing a field by habit sends a BackSpace that deletes nothing, so the app reports nothing new.
    void testBackspaceInEmptyField() {
        for (const bool surroundingText : {true, false}) {
            const std::string field = surroundingText ? "" : " (no reports)";
            for (const Mode mode : {Mode::Sen, Mode::Preedit}) {
                std::vector<uint32_t> keys = {NewFocus, ngosen::key::BackSpace};
                for (const uint32_t k : keysOf("/cost "))
                    keys.push_back(k);
                std::string got = textAfterEachKey(mode, keys, surroundingText).back();
                check(got == "/cost ", std::string(modeName(mode)) + field + ": BackSpace in an empty field, then /cost", got);
                // A BackSpace after typing may join the '/' to a word, as in và/hoặc.
                keys = keysAround("vaf ", ngosen::key::BackSpace, "/hoawcj ");
                keys.insert(keys.begin(), NewFocus);
                got = textAfterEachKey(mode, keys, surroundingText).back();
                check(got == "và/hoặc ", std::string(modeName(mode)) + field + ": vaf, BackSpace, /hoawcj", got);
            }
        }
    }

    // Ctrl+A then BackSpace empties a field that may report nothing, as Chromium on X11 does.
    void testBackspaceAfterSelectAll() {
        for (const bool surroundingText : {true, false}) {
            const std::string field = surroundingText ? "" : " (no reports)";
            for (const Mode mode : {Mode::Sen, Mode::Preedit}) {
                std::vector<uint32_t> keys = keysOf("xin chaof ");
                keys.push_back('a' | ngosen::test::WithCtrl);
                keys.push_back(ngosen::key::BackSpace);
                for (const uint32_t k : keysOf("/cost "))
                    keys.push_back(k);
                std::string got = textAfterEachKey(mode, keys, surroundingText).back();
                check(got == "/cost ", std::string(modeName(mode)) + field + ": Ctrl+A, BackSpace, /cost", got);
            }
        }
        // A click after Ctrl+A may drop the selection, so the BackSpace can join the '/' to a word.
        std::vector<uint32_t> keys = keysOf("vaf ");
        keys.push_back('a' | ngosen::test::WithCtrl);
        keys.push_back(Click);
        keys.push_back(ngosen::key::BackSpace);
        for (const uint32_t k : keysOf("/hoawcj "))
            keys.push_back(k);
        const std::string got = textAfterEachKey(Mode::Sen, keys, false).back();
        check(got == "/hoặc ", "sen (no reports): Ctrl+A, click, BackSpace, /hoawcj", got);
    }

    // Closing a browser and opening it again reaches the typing logic as a focus out and a focus in,
    // with no reset that says the focus left.
    void testBackspaceInNewWindow() {
        for (const bool surroundingText : {true, false}) {
            const std::string field = surroundingText ? "" : " (no reports)";
            for (const Mode mode : {Mode::Sen, Mode::Preedit}) {
                std::vector<uint32_t> keys = keysOf("parts ");
                keys.push_back(NewWindow);
                keys.push_back(ngosen::key::BackSpace);
                for (const uint32_t k : keysOf("/cost "))
                    keys.push_back(k);
                const std::string got = textAfterEachKey(mode, keys, surroundingText).back();
                check(got == "/cost ", std::string(modeName(mode)) + field + ": parts, new window, BackSpace, /cost", got);
            }
        }
    }

    void testSpaceReportedAsNbsp() {
        for (const Mode mode : {Mode::Sen, Mode::Preedit}) {
            for (const auto& [typed, want] : std::vector<std::pair<std::string, std::string>>{{"cd /usr/share ", "cd /usr/share "}, {"vaf/hoawcj ", "và/hoặc "}}) {
                const std::string got = textAfterEachKey(mode, keysOf(typed), true, {}, AppQuirks{.reportsTrailingNbsp = true}).back();
                check(got == want, std::string(modeName(mode)) + ": " + typed + "in a field that reports the space as U+00A0", got);
            }
        }
    }

    void testOptionOff() {
        const std::string got = finalText(Mode::Sen, "/rest", true, [](FakeResources& r) { r.mutableOptions().rawWordAfterSlash = false; });
        check(got == "/rét", "with the option off, /rest gets a tone as before", got);
    }

} // namespace

// The fcitx5 shell hands keys at a hidden prompt straight to the terminal, so the Enter that ends
// a raw word there never reaches the typing logic; Vietnamese must still come back after it.
void testHiddenPromptEndsRawWord() {
    for (const auto mode : {Mode::Sen, Mode::Preedit}) {
        realMode = mode;
        realtextLen.store(0);
        FakeLoop      loop;
        FakeResources resources;
        Field         field       = makeField(false);
        field.terminal            = true;
        auto                owned = std::make_unique<FakeApp>(loop, field, AppQuirks{.erasesOnDel = true, .showsEnter = true});
        FakeApp*            app   = owned.get();
        ngosen::TypingState state(&resources, std::move(owned));
        app->attach(&state);
        const auto typeText = [&](const std::string& text) {
            for (const char c : text) {
                app->type(static_cast<uint32_t>(c));
                loop.pump(30);
            }
        };
        typeText("/x");
        resources.terminalHidesInput = true;
        typeText("ab");
        app->type(ngosen::key::Return);
        loop.pump(30);
        resources.terminalHidesInput = false;
        typeText("tieengs ");
        loop.pump(100);
        const std::string name = mode == Mode::Sen ? "Sen: " : "Preedit: ";
        check(app->text() == "/xab\ntiếng ", name + "/x, hidden ab Enter, tieengs", app->text());
    }
}

namespace {

    // A URL field that already holds text, and what happens to it between the keys typed there.
    struct PathField {
        FakeResources                        resources;
        FakeLoop                             loop;
        FakeApp*                             app = nullptr;
        std::unique_ptr<ngosen::TypingState> state;

        explicit PathField(Mode mode, AppQuirks quirks = {.hidesSelectionEnd = true}) {
            realMode = mode;
            realtextLen.store(0);
            Field field    = makeField();
            field.frontend = "ibus";
            field.program  = "org.gnome.Nautilus.desktop";
            field.url      = true;
            auto owned     = std::make_unique<FakeApp>(loop, field, quirks);
            app            = owned.get();
            state          = std::make_unique<ngosen::TypingState>(&resources, std::move(owned));
            app->attach(state.get());
        }

        void type(const std::string& keys) {
            for (const uint32_t key : keysOf(keys)) {
                app->type(key);
                loop.pump(200);
            }
        }

        void suggest(const std::string& tail) {
            app->suggest(tail, true);
            loop.pump(20);
        }
    };

    // Nautilus opens its location bar on '/' and puts the '/' there itself, so only its release comes (#1731).
    void testSlashTheAppPutIn() {
        PathField sen(Mode::Sen);
        sen.app->pageTakesKeyUnreported('/', "/");
        sen.type("u");
        sen.suggest("sr/");
        sen.type("s");
        check(sen.app->text() == "/us", "sen: a path stays as typed after a '/' the app put in", sen.app->text());
        sen.suggest("r/");
        sen.type("r/loocal vieetj ");
        check(sen.app->text() == "/usr/loocal việt ", "sen: that path ends at a space", sen.app->text());

        PathField preedit(Mode::Preedit);
        preedit.app->pageInserts("/", "");
        preedit.type("us");
        check(preedit.app->text() == "/us", "preedit: a path stays as typed after a '/' the app put in", preedit.app->text());
        preedit.type("r vieetj ");
        check(preedit.app->text() == "/usr việt ", "preedit: that path ends at a space", preedit.app->text());

        for (const Mode mode : {Mode::Sen, Mode::Preedit}) {
            PathField folder(mode);
            folder.app->pageInserts("/home/an/", "");
            folder.type("taif ");
            check(folder.app->text() == "/home/an/tài ", std::string(modeName(mode)) + ": a name typed after a path already there keeps its tones", folder.app->text());
        }
    }

    // GTK reports a completion it selects as plain text after the cursor, and a BackSpace removes only that.
    void testCompletionReportedUnselected() {
        for (const std::string tail : {"nh/", "nh cưới/"}) {
            PathField path(Mode::Sen);
            path.app->pageInserts("/home/an", "");
            path.app->pageTakesKeyUnreported('/', "/");
            path.type("a");
            path.suggest(tail);
            path.type("r");
            check(path.app->text() == "/home/an/ả", "completion '" + tail + "' goes along with the letter it follows", path.app->text());
        }

        PathField middle(Mode::Sen);
        middle.app->pageInserts("/home/", "sr/");
        middle.type("us");
        check(middle.app->text() == "/home/úsr/", "text already after the cursor is no completion", middle.app->text());

        PathField moved(Mode::Sen, {.hidesCursorMoves = true});
        moved.app->pageInserts("/home/x", "");
        moved.app->moveCursor(6);
        moved.type("as");
        check(moved.app->text() == "/home/áx", "text after a cursor moved without a report is no completion", moved.app->text());

        PathField replaced(Mode::Sen, {});
        replaced.app->pageInserts("/home/abc/x", "");
        replaced.app->select(9, 6);
        replaced.loop.pump(20);
        replaced.type("as");
        check(replaced.app->text() == "/home/á/x", "what is left after typing over a selection is no completion", replaced.app->text());
    }
}

int main() {
    testCommands();
    testPathsAfterSpace();
    testVietnameseKeepsTones();
    testWordEnds();
    testFieldWithoutReports();
    testClickEndsRawWord();
    testDoubledKeysStayRaw();
    testAppResetAfterEachKey();
    testBackspaceInEmptyField();
    testBackspaceInNewWindow();
    testBackspaceAfterSelectAll();
    testSpaceReportedAsNbsp();
    testOptionOff();
    testHiddenPromptEndsRawWord();
    testSlashTheAppPutIn();
    testCompletionReportedUnselected();
    if (failures != 0) {
        std::cerr << failures << " failure(s)\n";
        return 1;
    }
    std::cout << "all raw word tests passed\n";
    return 0;
}
