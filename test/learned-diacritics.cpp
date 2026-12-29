// SPDX-License-Identifier: GPL-3.0-or-later
//
// The Word guessing page saves and forgets what Đoán dấu learned. Forgetting must reach memory too,
// even with Đoán dấu off, or the save at exit writes it all back. The chat abbreviations the user
// keeps as typed are learned and forgotten with it.
#include "ngosen-engine.h"
#include "ngosen-strings.h"
#include "test-input-context.h"

#include <algorithm>
#include <filesystem>
#include <functional>
#include <fstream>
#include <iostream>
#include <memory>
#include <string>

namespace {

    int  failures = 0;

    void check(bool ok, const std::string& what) {
        if (!ok) {
            std::cerr << "FAIL: " << what << '\n';
            ++failures;
        }
    }

    fcitx::RawConfig config(bool guess, bool learn = true, const std::string& mode = "Preedit") {
        fcitx::RawConfig c;
        c.setValueByPath("Mode", mode);
        c.setValueByPath("VietnameseOn", "True");
        c.setValueByPath("InputMethod", "Telex");
        c.setValueByPath("GuessDiacritics", guess ? "True" : "False");
        // Fixing reads the same table, so the table is off only with both off; learning keeps it open too.
        c.setValueByPath("FixTypos", guess ? "True" : "False");
        c.setValueByPath("LearnDiacritics", learn ? "True" : "False");
        return c;
    }

    void type(fcitx::NgoSenEngine& engine, TestInputContext& context, const std::string& text) {
        const fcitx::InputMethodEntry entry("ngosen", "Ngó Sen", "vi", "ngosen");
        for (const char c : text) {
            const fcitx::Key key(c == ' ' ? FcitxKey_space : static_cast<fcitx::KeySym>(c));
            fcitx::KeyEvent  down(&context, key, false);
            engine.keyEvent(entry, down);
            if (!down.accepted())
                context.commitString(std::string(1, c));
            fcitx::KeyEvent up(&context, key, true);
            engine.keyEvent(entry, up);
        }
    }

    // Backspace right after `shown` was committed, in a field that reports it.
    void backspaceAfter(fcitx::NgoSenEngine& engine, TestInputContext& context, const std::string& shown) {
        context.surroundingText().setText(shown, fcitx::utf8::length(shown), fcitx::utf8::length(shown));
        context.updateSurroundingText();
        const fcitx::InputMethodEntry entry("ngosen", "Ngó Sen", "vi", "ngosen");
        const fcitx::Key              key(FcitxKey_BackSpace);
        fcitx::KeyEvent               down(&context, key, false);
        engine.keyEvent(entry, down);
        fcitx::KeyEvent up(&context, key, true);
        engine.keyEvent(entry, up);
    }

    // What "ko " commits after its expansion was taken back twice in a row.
    std::string koAfterTwoTakenBack(fcitx::NgoSenEngine& engine, TestInputContext& context) {
        for (int i = 0; i < 2; ++i) {
            type(engine, context, "ko ");
            backspaceAfter(engine, context, "không ");
            type(engine, context, " ");
        }
        type(engine, context, "ko ");
        return context.commits().back();
    }

    int lines(const std::filesystem::path& path) {
        std::ifstream file(path);
        std::string   line;
        int           count = 0;
        while (std::getline(file, line))
            ++count;
        return count;
    }

    void forgetsWhatWasLearnedWithGuessingOff(const std::filesystem::path& learned) {
        TestInstance testInstance;
        {
            fcitx::NgoSenEngine engine(&testInstance.instance);
            engine.setConfig(config(true));
            check(engine.diacriticsStatus() == std::pair<std::string, std::string>{"loaded", ""}, "the table loads");
            TestInputContext context(&testInstance.instance, "kate");
            context.setCapabilityFlags({fcitx::CapabilityFlag::Preedit, fcitx::CapabilityFlag::SurroundingText});
            context.focusIn();
            fcitx::InputContextEvent focus(&context, fcitx::EventType::InputContextFocusIn);
            engine.activate(fcitx::InputMethodEntry("ngosen", "Ngó Sen", "vi", "ngosen"), focus);
            type(engine, context, "ngos sen. ");
            check(engine.saveLearned().first == "saved", "what was typed is saved");
            check(lines(learned) > 1, "the file holds what was learned");
            check(engine.saveLearned().first == "unchanged", "nothing new to save");
            type(engine, context, "gox phims. ");
            engine.setConfig(config(false));
            engine.saveLearned();
            type(engine, context, "ddi hocj. ");
            check(engine.saveLearned().first == "saved", "learning alone saves what was typed");
            check(engine.forgetLearned().first, "forgetting with Đoán dấu off works");
            check(lines(learned) == 1, "the file is empty after forgetting");
        }
        check(lines(learned) == 1, "the save at exit writes nothing back");
    }

    // The settings window lists the corrections and deletes one; the file follows at once.
    void listsAndDropsCorrections(const std::filesystem::path& learned) {
        auto corrections = learned;
        corrections += ".corrections";
        std::ofstream(corrections) << "ngosen-corrections 1\nbaon\tbạn\ncvais\tcái\n";
        TestInstance        testInstance;
        fcitx::NgoSenEngine engine(&testInstance.instance);
        engine.setConfig(config(false, false));
        check(engine.learnedCorrections() == std::pair<bool, std::string>{false, ""}, "no list while Đoán dấu and learning are off");
        check(engine.dropCorrection("cvais").first == "closed", "nothing to drop while Đoán dấu and learning are off");
        engine.setConfig(config(false));
        check(engine.learnedCorrections() == std::pair<bool, std::string>{true, "baon\tbạn\ncvais\tcái"}, "learning alone reads the corrections back");
        engine.setConfig(config(true));
        check(engine.dropCorrection("cvais").first == "dropped", "a correction is dropped");
        check(engine.learnedCorrections().second == "baon\tbạn", "the dropped one is gone from the list");
        check(lines(corrections) == 2, "the dropped one is gone from the file");
    }

    // A saved choice is read as the engine starts, before any table is opened.
    void saveGuessingOff(const char* testName) {
        std::ofstream(std::filesystem::temp_directory_path() / testName / "config/fcitx5/conf/ngosen.conf") << "GuessDiacritics=False\nFixTypos=False\nLearnDiacritics=False\n";
    }

    void forgetsTheFilesWhenNeverOpened(const std::filesystem::path& learned) {
        const auto dir = learned.parent_path();
        for (const char* name : {"learned-diacritics", ".learned-diacritics.tmp", "learned-diacritics.broken", "learned-diacritics.broken.1"})
            std::ofstream(dir / name) << "timsen-personal 1\n";
        TestInstance        testInstance;
        fcitx::NgoSenEngine engine(&testInstance.instance);
        engine.setConfig(config(false, false));
        check(engine.diacriticsStatus().first == "off", "never opened");
        check(engine.saveLearned().first == "unchanged", "nothing to save without Đoán dấu");
        check(engine.forgetLearned().first, "forgetting without Đoán dấu works");
        for (const auto& entry : std::filesystem::directory_iterator(dir)) {
            // Left so that apps with the files open see the forget.
            const auto extension = entry.path().extension();
            if (extension == ".lock" || extension == ".forgets")
                continue;
            check(entry.path().filename().string().find("learned-diacritics") == std::string::npos, "removed " + entry.path().filename().string());
        }
    }

    // Backspace gives an expansion back without counting it; the Macros page keeps a key as typed.
    void keepsChatShorthandAsPicked(const std::filesystem::path& kept) {
        const fcitx::InputMethodEntry entry("ngosen", "Ngó Sen", "vi", "ngosen");
        fcitx::RawConfig              expanding = config(false);
        expanding.setValueByPath("ChatShorthand", "True");
        {
            TestInstance        testInstance;
            fcitx::NgoSenEngine engine(&testInstance.instance);
            engine.setConfig(expanding);
            TestInputContext context(&testInstance.instance, "kate");
            context.setCapabilityFlags({fcitx::CapabilityFlag::Preedit, fcitx::CapabilityFlag::SurroundingText});
            context.focusIn();
            fcitx::InputContextEvent focus(&context, fcitx::EventType::InputContextFocusIn);
            engine.activate(entry, focus);
            check(koAfterTwoTakenBack(engine, context) == "không ", "a key taken back twice still expands");
            check(!std::filesystem::exists(kept), "taking a key back writes nothing");

            check(engine.keepShorthandAsTyped("ko").first, "keeping a key as typed works");
            check(lines(kept) == 1, "the key is in its file");
            type(engine, context, "ko ");
            check(context.commits().back() == "ko ", "a key kept as typed stays so");
            check(!engine.keepShorthandAsTyped("xyz").first, "a key not in the list is refused");
            std::filesystem::remove(kept);
            engine.reloadConfig();
            type(engine, context, "ko ");
            check(context.commits().back() == "ko ", "a settings reload keeps a key that is not in the file");
            check(engine.keepShorthandAsTyped("dc").first, "keeping a second key works");
            check(lines(kept) == 2, "the next change writes every key again");
        }
        TestInstance        testInstance;
        fcitx::NgoSenEngine engine(&testInstance.instance);
        engine.setConfig(expanding);
        TestInputContext context(&testInstance.instance, "kate");
        context.setCapabilityFlags({fcitx::CapabilityFlag::Preedit, fcitx::CapabilityFlag::SurroundingText});
        context.focusIn();
        fcitx::InputContextEvent focus(&context, fcitx::EventType::InputContextFocusIn);
        engine.activate(entry, focus);
        type(engine, context, "ko ");
        check(context.commits().back() == "ko ", "the key stays as typed after a restart");
        check(engine.forgetLearned().first, "forgetting what Đoán dấu learned works");
        check(lines(kept) == 2, "forgetting leaves the keys the user kept");
        type(engine, context, "ko ");
        check(context.commits().back() == "ko ", "a kept key stays so after forgetting");

        const std::string keptLine = "ko\tkhông\tkept";
        check(engine.chatShorthandList().find("ae\tanh em\t\n") != std::string::npos, "the list marks no key that expands");
        check(engine.chatShorthandList().find(keptLine) != std::string::npos, "the list marks a key kept as typed");
        check(engine.expandShorthandAgain("ko").first, "expanding a kept key again works");
        check(engine.chatShorthandList().find(keptLine) == std::string::npos, "the list no longer marks it");
        check(lines(kept) == 1, "its line leaves the file");
        type(engine, context, "ko ");
        check(context.commits().back() == "không ", "the key expands again");

        // A settings window that read the marks before a notice went out writes the old ones back.
        const auto written = [&engine](const std::string& mark, const char* value) {
            fcitx::RawConfig c = config(false);
            c.setValueByPath(mark, value);
            engine.setConfig(c);
            fcitx::RawConfig now;
            engine.getConfig()->save(now);
            const std::string* kept = now.valueByPath(mark);
            return kept != nullptr ? *kept : std::string();
        };
        for (const std::string mark : {"ChatShorthandAnnounced", "LearningAnnounced"}) {
            check(written(mark, "True") == "True", mark + " can be set");
            check(written(mark, "False") == "True", mark + " is not taken back by a later write");
        }
    }

    // How many times the saved file has `word` learned alone.
    int timesLearned(const std::filesystem::path& path, const std::string& word) {
        std::ifstream     file(path);
        std::string       line;
        const std::string prefix = "1\t";
        while (std::getline(file, line)) {
            const auto tab = line.find('\t', prefix.size());
            if (isStartsWith(line, prefix) && tab != std::string::npos && line.substr(tab + 1) == word)
                return std::stoi(line.substr(prefix.size(), tab - prefix.size()));
        }
        return 0;
    }

    void pressKey(fcitx::NgoSenEngine& engine, TestInputContext& context, fcitx::KeySym sym) {
        const fcitx::InputMethodEntry entry("ngosen", "Ngó Sen", "vi", "ngosen");
        fcitx::KeyEvent               down(&context, fcitx::Key(sym), false);
        engine.keyEvent(entry, down);
        fcitx::KeyEvent up(&context, fcitx::Key(sym), true);
        engine.keyEvent(entry, up);
    }

    // `toi gõ phím. ` is typed, `change` selects part of it and edits it, then a run ends by typing.
    void afterSelectedEdit(const std::filesystem::path& learned, const std::string& mode, const std::string& what, unsigned int anchor, unsigned int cursor,
                           const std::function<void(fcitx::NgoSenEngine&, TestInputContext&)>& change, const std::string& changed, const std::string& kept) {
        TestInstance        testInstance;
        fcitx::NgoSenEngine engine(&testInstance.instance);
        engine.setConfig(config(true, true, mode));
        TestInputContext context(&testInstance.instance, "kate");
        context.setCapabilityFlags({fcitx::CapabilityFlag::Preedit, fcitx::CapabilityFlag::SurroundingText});
        context.focusIn();
        fcitx::InputContextEvent focus(&context, fcitx::EventType::InputContextFocusIn);
        engine.activate(fcitx::InputMethodEntry("ngosen", "Ngó Sen", "vi", "ngosen"), focus);
        type(engine, context, "toi go phim. ");
        const auto& commits = context.commits();
        check(std::any_of(commits.begin(), commits.end(), [](const std::string& c) { return isStartsWith(c, "õ") || isStartsWith(c, "gõ"); }), what + ": Đoán dấu marks the word");
        context.surroundingText().setText("toi gõ phím. ", cursor, anchor);
        context.updateSurroundingText();
        change(engine, context);
        // End moves the cursor back to the end, where typing goes on.
        pressKey(engine, context, FcitxKey_End);
        context.surroundingText().setText("toi gõ phím. ", 13, 13);
        context.updateSurroundingText();
        type(engine, context, "toi ban. ");
        engine.saveLearned();
        check(timesLearned(learned, changed) == 0, what + ": " + changed + " is not learned");
        check(kept.empty() || timesLearned(learned, kept) == 1, what + ": " + kept + " is learned");
        check(engine.forgetLearned().first, what + ": forgetting works");
    }

    void dropsSelectedGuesses(const std::filesystem::path& learned) {
        const auto pressDelete = [](fcitx::NgoSenEngine& engine, TestInputContext& context) { pressKey(engine, context, FcitxKey_Delete); };
        const auto typeX       = [](fcitx::NgoSenEngine& engine, TestInputContext& context) { type(engine, context, "x"); };
        // The selection runs backwards over phím.
        afterSelectedEdit(learned, "Sen", "Delete over a selection", 11, 7, pressDelete, "phím", "gõ");
        // Only the õ is selected.
        afterSelectedEdit(learned, "Preedit", "a key over part of a word", 5, 6, typeX, "gõ", "phím");
        afterSelectedEdit(learned, "Sen", "a key over part of a word in Sen", 5, 6, typeX, "gõ", "phím");
        const auto pressKeypadDelete = [](fcitx::NgoSenEngine& engine, TestInputContext& context) { pressKey(engine, context, FcitxKey_KP_Delete); };
        afterSelectedEdit(learned, "Sen", "keypad Delete over a selection", 7, 11, pressKeypadDelete, "phím", "gõ");
        // No selection: Delete erases the space after gõ and joins it to phím.
        afterSelectedEdit(learned, "Sen", "Delete joining two words", 6, 6, pressDelete, "phím", "");
        afterSelectedEdit(learned, "Preedit", "Delete at the cursor in Preedit", 5, 5, pressDelete, "gõ", "phím");
    }

    // At Enter a field that cannot take the edit keeps the word as typed, so its guess was never shown.
    void dropsGuessesKeptAsTypedAtEnter(const std::filesystem::path& learned) {
        TestInstance        testInstance;
        fcitx::NgoSenEngine engine(&testInstance.instance);
        engine.setConfig(config(true, true, "Sen"));
        // No surrounding text and no way to send backspaces in this test.
        TestInputContext context(&testInstance.instance, "kate");
        context.setCapabilityFlags({fcitx::CapabilityFlag::Preedit});
        context.focusIn();
        fcitx::InputContextEvent focus(&context, fcitx::EventType::InputContextFocusIn);
        engine.activate(fcitx::InputMethodEntry("ngosen", "Ngó Sen", "vi", "ngosen"), focus);
        type(engine, context, "toi go");
        pressKey(engine, context, FcitxKey_Return);
        type(engine, context, "toi ban. ");
        const auto& commits = context.commits();
        check(std::none_of(commits.begin(), commits.end(), [](const std::string& c) { return c.find("õ") != std::string::npos; }), "Enter keeps go as typed");
        engine.saveLearned();
        check(timesLearned(learned, "gõ") == 0, "a guess kept as typed at Enter is not learned");
        check(engine.forgetLearned().first, "forgetting after Enter works");
    }

    void keepsAddedWordsWithTheTableUnused(const std::filesystem::path& mine) {
        fcitx::RawConfig off = config(false, false);
        off.setValueByPath("FixMisspellings", "False");
        const auto typed = [&off](const std::string& keys) {
            TestInstance        testInstance;
            fcitx::NgoSenEngine engine(&testInstance.instance);
            engine.setConfig(off);
            TestInputContext context(&testInstance.instance, "kate");
            context.setCapabilityFlags({fcitx::CapabilityFlag::Preedit, fcitx::CapabilityFlag::SurroundingText});
            context.focusIn();
            fcitx::InputContextEvent focus(&context, fcitx::EventType::InputContextFocusIn);
            engine.activate(fcitx::InputMethodEntry("ngosen", "Ngó Sen", "vi", "ngosen"), focus);
            type(engine, context, keys);
            return context.commits().back();
        };
        check(typed("barre ") == "bare ", "a doubled tone key gives the common word");
        std::ofstream(mine) << "ngosen-my-words 1\nbarre\n";
        check(typed("barre ") == "barre ", "a word the user added keeps both keys");
    }

} // namespace

int main() {
    const char* testName = "fcitx5-ngosen-learned-diacritics";
    configureTestPaths(testName);
    // Ngó Sen's own data, not fcitx5's: $XDG_DATA_HOME/ngosen.
    const auto dir = std::filesystem::temp_directory_path() / testName / "data/ngosen";
    std::filesystem::create_directories(dir);
    std::filesystem::copy_file(NGOSEN_TEST_DIACRITICS, dir / "diacritics.timsen");
    dropsSelectedGuesses(dir / "learned-diacritics");
    dropsGuessesKeptAsTypedAtEnter(dir / "learned-diacritics");
    forgetsWhatWasLearnedWithGuessingOff(dir / "learned-diacritics");

    configureTestPaths(testName);
    std::filesystem::create_directories(dir);
    saveGuessingOff(testName);
    forgetsTheFilesWhenNeverOpened(dir / "learned-diacritics");

    configureTestPaths(testName);
    std::filesystem::create_directories(dir);
    std::filesystem::copy_file(NGOSEN_TEST_DIACRITICS, dir / "diacritics.timsen");
    saveGuessingOff(testName);
    listsAndDropsCorrections(dir / "learned-diacritics");

    configureTestPaths(testName);
    std::filesystem::create_directories(dir);
    keepsChatShorthandAsPicked(dir / "kept-chat-shorthand");

    configureTestPaths(testName);
    std::filesystem::create_directories(dir);
    std::filesystem::copy_file(NGOSEN_TEST_DIACRITICS, dir / "diacritics.timsen");
    {
        std::ofstream conf(std::filesystem::temp_directory_path() / testName / "config/fcitx5/conf/ngosen.conf");
        conf << "GuessDiacritics=False\nFixTypos=False\nLearnDiacritics=False\nFixMisspellings=False\n";
    }
    keepsAddedWordsWithTheTableUnused(dir / "my-words");
    return failures == 0 ? 0 : 1;
}
