// SPDX-License-Identifier: GPL-3.0-or-later
//
// Đoán dấu loads the lists that sit beside the table it uses, never ones from another install, and
// the sayings only while they are turned on.
#include "ngosen-engine.h"
#include "test-input-context.h"

#include <fcitx-utils/utf8.h>

#include <filesystem>
#include <fstream>
#include <iostream>
#include <string>

namespace {

    int  failures = 0;

    void check(bool ok, const std::string& what) {
        if (!ok) {
            std::cerr << "FAIL: " << what << '\n';
            ++failures;
        }
    }

    void configure(fcitx::NgoSenEngine& engine, bool sayings) {
        fcitx::RawConfig c;
        c.setValueByPath("Mode", "Preedit");
        c.setValueByPath("VietnameseOn", "True");
        c.setValueByPath("InputMethod", "Telex");
        c.setValueByPath("GuessDiacritics", "True");
        c.setValueByPath("GuessSayings", sayings ? "True" : "False");
        engine.setConfig(c);
    }

    // What a field holds after typing `keys` into a new one.
    std::string typed(TestInstance& testInstance, fcitx::NgoSenEngine& engine, const std::string& keys) {
        TestInputContext context(&testInstance.instance, "kate");
        context.setCapabilityFlags({fcitx::CapabilityFlag::Preedit, fcitx::CapabilityFlag::SurroundingText});
        context.focusIn();
        const fcitx::InputMethodEntry entry("ngosen", "Ngó Sen", "vi", "ngosen");
        fcitx::InputContextEvent      focus(&context, fcitx::EventType::InputContextFocusIn);
        engine.activate(entry, focus);
        // The field holds what was committed, so a later word can change an earlier one.
        std::string text;
        for (const char ch : keys) {
            const size_t     deletes = context.deletes().size(), commits = context.commits().size();
            const fcitx::Key key(ch == ' ' ? FcitxKey_space : static_cast<fcitx::KeySym>(ch));
            fcitx::KeyEvent  down(&context, key, false);
            engine.keyEvent(entry, down);
            if (!down.accepted())
                context.commitString(std::string(1, ch));
            fcitx::KeyEvent up(&context, key, true);
            engine.keyEvent(entry, up);
            for (size_t i = deletes; i < context.deletes().size(); ++i) {
                const auto [offset, size] = context.deletes()[i];
                const size_t length       = fcitx::utf8::length(text);
                const size_t from         = length + offset;
                const auto   begin        = fcitx::utf8::ncharByteLength(text.begin(), from);
                const auto   bytes        = fcitx::utf8::ncharByteLength(text.begin() + begin, size);
                text.erase(begin, bytes);
            }
            for (size_t i = commits; i < context.commits().size(); ++i)
                text += context.commits()[i];
            context.surroundingText().setText(text, fcitx::utf8::length(text), fcitx::utf8::length(text));
            context.updateSurroundingText();
        }
        return text;
    }

    // Whether typing "toi Go Ban " gives the marks the list "gỗ bán" holds.
    bool namesApply() {
        TestInstance        testInstance;
        fcitx::NgoSenEngine engine(&testInstance.instance);
        configure(engine, false);
        return typed(testInstance, engine, "toi Go Ban ").find("Gỗ Bán") != std::string::npos;
    }

} // namespace

int main() {
    const char* testName = "fcitx5-ngosen-diacritics-names";
    const auto  root     = std::filesystem::temp_directory_path() / testName;
    const auto  names    = "timsen-extras 1\ncapitals 0 0\nsayings 4 0\nnames 1\ngỗ bán\n";

    // The user's own table, with a list only among the shipped files.
    configureTestPaths(testName);
    std::filesystem::create_directories(root / "data/ngosen");
    std::filesystem::copy_file(NGOSEN_TEST_DIACRITICS, root / "data/ngosen/diacritics.timsen");
    std::ofstream(root / "data/fcitx5/ngosen/diacritics.names") << names;
    check(!namesApply(), "a shipped list is not used with the user's table");

    std::ofstream(root / "data/ngosen/diacritics.names") << names;
    check(namesApply(), "the list beside the user's table is used");

    // The shipped table, with a list only in the user's directory.
    configureTestPaths(testName);
    std::filesystem::create_directories(root / "data/ngosen");
    std::filesystem::copy_file(NGOSEN_TEST_DIACRITICS, root / "data/fcitx5/ngosen/diacritics.timsen");
    std::ofstream(root / "data/ngosen/diacritics.names") << names;
    check(!namesApply(), "a user's list is not used with the shipped table");

    std::ofstream(root / "data/fcitx5/ngosen/diacritics.names") << names;
    check(namesApply(), "the list beside the shipped table is used");

    // The sayings, turned on and off while the engine runs.
    std::ofstream(root / "data/fcitx5/ngosen/diacritics.sayings") << "timsen-extras 1\ncapitals 0 0\nsayings 4 1\ntôi gỗ bán phím\nnames 0\n";
    TestInstance        testInstance;
    fcitx::NgoSenEngine engine(&testInstance.instance);
    const std::string   saying = "tôi gỗ bán phím";
    configure(engine, false);
    check(typed(testInstance, engine, "toi go ban phim ").find(saying) == std::string::npos, "the sayings are off by default");
    configure(engine, true);
    check(typed(testInstance, engine, "toi go ban phim ").find(saying) != std::string::npos, "turned on, a saying gets its marks");
    configure(engine, false);
    check(typed(testInstance, engine, "toi go ban phim ").find(saying) == std::string::npos, "turned off again, it does not");
    return failures == 0 ? 0 : 1;
}
