// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: GPL-3.0-or-later
//
// Ghostty takes a commit made during a key event for that key's own text, and loses the DELs in it or the key.
// Its text goes out once the key is handled, and keys that beat it join it in order. Other terminals get it at once.
#include "ngosen-engine.h"
#include "test-input-context.h"

#include <fcitx-config/rawconfig.h>
#include <fcitx/event.h>

#include <fstream>
#include <iostream>
#include <string>
#include <vector>

namespace {
    int                     failures = 0;
    fcitx::InputMethodEntry entry("ngosen", "Ngó Sen", "vi", "ngosen");

    void                    check(const std::string& what, const std::string& expected, const std::string& actual) {
        if (expected != actual) {
            std::cerr << "FAIL: " << what << "\n  expected: " << expected << "\n  got: " << actual << '\n';
            ++failures;
        }
    }

    // What the app's shell gets: a DEL erases, and keys the app handles itself are in brackets.
    struct Terminal {
        Terminal(TestInstance& test, fcitx::NgoSenEngine& engine, const char* program) : test_(test), engine_(engine), context_(&test.instance, program, "dbus") {
            context_.setCapabilityFlags(fcitx::CapabilityFlag::Preedit);
            context_.focusIn();
            fcitx::InputContextEvent in(&context_, fcitx::EventType::InputContextFocusIn);
            engine_.activate(entry, in);
        }

        // True when the app got a commit while the key was being handled.
        bool press(const char* name) {
            const size_t    before = context_.commits().size();
            fcitx::KeyEvent event(&context_, fcitx::Key(name), false);
            engine_.keyEvent(entry, event);
            const bool committed = context_.commits().size() > before;
            takeCommits();
            if (!event.accepted())
                shown_ += std::string(name).size() == 1 ? name : "[" + std::string(name) + "]";
            return committed;
        }

        bool type(const std::vector<const char*>& keys, int gapMs) {
            bool committed = false;
            for (const char* key : keys) {
                committed = press(key) || committed;
                if (gapMs > 0)
                    settle(gapMs);
            }
            settle(100);
            return committed;
        }

        const std::string& shown() const {
            return shown_;
        }

      private:
        void settle(int ms) {
            pumpEventLoop(test_.instance, ms);
            takeCommits();
        }

        void takeCommits() {
            for (; taken_ < context_.commits().size(); ++taken_) {
                for (char c : context_.commits()[taken_]) {
                    if (c == '\x7f') {
                        while (!shown_.empty() && (static_cast<unsigned char>(shown_.back()) & 0xC0U) == 0x80U)
                            shown_.pop_back();
                        if (!shown_.empty())
                            shown_.pop_back();
                    } else if (c == '\r') {
                        shown_ += "<CR>";
                    } else {
                        shown_ += c;
                    }
                }
            }
        }

        TestInstance&        test_;
        fcitx::NgoSenEngine& engine_;
        TestInputContext     context_;
        size_t               taken_ = 0;
        std::string          shown_;
    };
} // namespace

int main() {
    const char* testName = "fcitx5-ngosen-commit-after-key";
    configureTestPaths(testName);
    const auto conf = std::filesystem::temp_directory_path() / testName / "config/fcitx5/conf";
    std::ofstream(conf / "ngosen-macro-table.conf") << "[Macro/0]\nKey=ko\nValue=không\n[Macro/1]\nKey=vnx\nValue=vnxy\n";

    TestInstance        test;
    fcitx::NgoSenEngine engine(&test.instance);
    fcitx::RawConfig    config;
    config.setValueByPath("Mode", "Sen");
    config.setValueByPath("InputMethod", "Telex");
    config.setValueByPath("VietnameseOn", "True");
    engine.setConfig(config);

    const char* ghostty = "com.mitchellh.ghostty";
    for (int gapMs : {0, 20}) {
        const std::string gap   = gapMs == 0 ? ", keys faster than the commit" : ", keys apart";
        const auto        typed = [&](const std::string& what, const std::vector<const char*>& keys, const std::string& expected) {
            Terminal   terminal(test, engine, ghostty);
            const bool committed = terminal.type(keys, gapMs);
            check(what + gap, expected, terminal.shown());
            check(what + gap + ": nothing committed inside a key", "false", committed ? "true" : "false");
        };
        typed("two marks on a word", {"t", "i", "e", "e", "s", "n", "g"}, "tiếng");
        typed("two words", {"v", "i", "e", "e", "j", "t", "space", "d", "d", "i"}, "việt đi");
        typed("a macro ended by Enter", {"k", "o", "Return"}, "không<CR>");
        typed("a macro that only adds letters", {"v", "n", "x", "Return"}, "vnxy<CR>");
        typed("Backspace after a mark", {"b", "a", "a", "BackSpace"}, "b");
    }
    Terminal deleting(test, engine, ghostty);
    deleting.type({"b", "a", "a"}, 0);
    deleting.press("Delete");
    check("Delete does not erase backwards", "bâ[Delete]", deleting.shown());
    Terminal slow(test, engine, ghostty);
    slow.type({"a", "a", "n", "Return"}, 80);
    check("keys well after a commit reach the app as keys", "ân[Return]", slow.shown());
    Terminal console(test, engine, "kgx");
    check("GNOME Console gets it inside the key", "true", console.type({"a", "a"}, 20) ? "true" : "false");
    check("GNOME Console shows it", "â", console.shown());

    config.setValueByPath("Mode", "Preedit");
    engine.setConfig(config);
    Terminal preedit(test, engine, ghostty);
    preedit.type({"v", "i", "e", "e", "j", "t"}, 0);
    check("Preedit commits inside the key, before the next word is underlined", "true", preedit.press("space") ? "true" : "false");
    config.setValueByPath("DoubleSpaceToPeriod", "True");
    engine.setConfig(config);
    Terminal period(test, engine, ghostty);
    period.type({"v", "i", "e", "e", "j", "t", "space"}, 0);
    check("Preedit erases after the key", "false", period.press("space") ? "true" : "false");

    if (failures == 0)
        std::cout << "PASS\n";
    return failures == 0 ? 0 : 1;
}
