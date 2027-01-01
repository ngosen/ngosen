/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
#pragma once

#include "ngosen-engine-resources.h"
#include "ngosen-key.h"
#include "ngosen-keysym.h"

#include <algorithm>
#include <cctype>
#include <cstdint>
#include <map>
#include <set>
#include <string>
#include <utility>
#include <vector>

namespace ngosen::test {

    // While on, every log line, whatever its level, is kept here instead of printed.
    void                      captureLog(bool on);
    std::vector<std::string>& capturedLog();

    // Settings as a fresh install has them but with Đoán dấu off, with the system dictionary and an empty
    // macro table.
    class FakeResources final : public EngineResources {
      public:
        FakeResources();
        ~FakeResources() override;

        const Options& options() const override {
            return options_;
        }
        Options& mutableOptions() {
            return options_;
        }
        std::vector<KeymapEntry> customKeymap() const override {
            return customKeymap_;
        }
        void setCustomKeymap(std::vector<KeymapEntry> keymap) {
            customKeymap_ = std::move(keymap);
        }
        uintptr_t dictionary() const override {
            return dictionary_;
        }
        uintptr_t macroTable() const override {
            return macroTable_;
        }
        uintptr_t englishMacroTable() const override {
            return englishMacroTable_ != 0 ? englishMacroTable_ : macroTable_;
        }
        uintptr_t englishWords() const override {
            return englishWords_;
        }
        uintptr_t keepWords() const override {
            return keepWords_;
        }
        uintptr_t chatShorthand() const override {
            return chatShorthand_;
        }
        uintptr_t diacritics() const override {
            if (!options_.opensDiacritics())
                return 0;
            return shipped_ != 0 ? shipped_ : diacritics_;
        }
        uintptr_t ownWords() const override {
            return shipped_ != 0 ? shipped_ : diacritics_;
        }
        uintptr_t shellDiacritics() override {
            return shipped_ != 0 ? shipped_ : diacritics_;
        }
        // Gives Đoán dấu a file to learn into, so a test can ask what it learned; call before building a
        // TypingState.
        void learnDiacriticsInto(const std::string& path);
        // Đoán dấu with the table users have, for lists longer than the test table fills.
        void useShippedDiacritics();
        // Counts the chat abbreviations taken back in a file of its own; call before building a TypingState.
        void keepShorthandIn(const std::string& path);
        // Saves what Đoán dấu learned since the last call; false when it learned nothing.
        bool learnedDiacritics();
        // Replaces the macro table; call before building a TypingState.
        uintptr_t oneLineMacroTable(bool english) const override {
            return english && englishMacroTable_ != 0 ? oneLineEnglishMacroTable_ : oneLineMacroTable_;
        }
        void setMacros(const std::vector<std::pair<std::string, std::string>>& macros);
        // Gives English typing a macro table of its own.
        void setEnglishMacros(const std::vector<std::pair<std::string, std::string>>& macros);
        bool anyTerminalHidesInput() const override {
            return terminalHidesInput;
        }
        bool terminalReadsKeysUnedited(bool firstKey) const override {
            looksAtAllTerminals = firstKey;
            return terminalKeysUnedited;
        }
        // The n-th look at the terminals finds one read at n.
        std::vector<TerminalRead> terminalReads() const override {
            keysAtLook = keysTyped;
            return {{"/dev/pts/0", 0, ++looksAtTerminals}};
        }
        void watchTerminalReads(const TypingState* /*field*/, const std::vector<TerminalRead>* startingWith) override {
            terminalWatch += startingWith != nullptr ? 'r' : 'c';
        }
        bool keysReachLineEditor(const TypingState* /*field*/, const std::vector<TerminalRead>& before) override {
            ++lineEditorQuestions;
            comparedRead = before.at(0).readAt;
            return lineEditorTakesKeys;
        }
        std::set<std::string> takeTerminalReads() override {
            terminalsRead.erase(unwatched);
            return std::exchange(terminalsRead, {});
        }
        std::optional<std::map<std::string, Foreground>> terminalPrograms(uint64_t /*untilUs*/) override {
            ++looksAtPrograms;
            unwatched.clear();
            return programs;
        }
        bool terminalIsInput(int process) const override {
            return pipedProcesses.count(process) == 0;
        }
        bool watchNewTerminals() override {
            return !std::exchange(unwatched, {}).empty();
        }
        int terminalForegroundGroup(int session) const override {
            for (const auto& [path, foreground] : programs)
                if (foreground.session == session)
                    return foreground.group;
            return 0;
        }
        bool terminalProgramRuns(int process, const std::string& name) const override {
            return std::any_of(programs.begin(), programs.end(), [&](const auto& terminal) {
                const auto& processes = terminal.second.processes;
                const auto  found     = std::find(processes.begin(), processes.end(), process);
                return found != processes.end() && terminal.second.programs.at(static_cast<size_t>(found - processes.begin())) == name;
            });
        }
        std::set<std::string>             terminalsRead;  ///< the test adds each terminal read
        std::set<int>                     pipedProcesses; ///< read no terminal
        std::string                       unwatched;      ///< opened since the last look, so its reads go unnoticed
        std::map<std::string, Foreground> programs;
        mutable int                       looksAtPrograms = 0;
        bool                              seesClicksIn(const Field& /*field*/) const override {
            return seesClicks;
        }
        bool                terminalHidesInput   = false;
        bool                terminalKeysUnedited = false;
        bool                seesClicks           = false;
        bool                lineEditorTakesKeys  = false;
        mutable int         lineEditorQuestions  = 0;
        mutable bool        looksAtAllTerminals  = false;
        mutable std::time_t looksAtTerminals     = 0;
        mutable std::time_t comparedRead         = 0;
        // Set by the test, to tell before which key the terminals were looked at.
        int         keysTyped  = 0;
        mutable int keysAtLook = 0;
        Recorder&   recorder() override {
            return recorder_;
        }
        int         webTerminalSaves = 0;
        std::string terminalWatch; ///< r for each restart of the watch, c for each time its notices are collected

      protected:
        void webTerminalAppsChanged() override {
            ++webTerminalSaves;
        }

      private:
        Options                  options_;
        std::vector<KeymapEntry> customKeymap_;
        uintptr_t                dictionary_               = 0;
        uintptr_t                macroTable_               = 0;
        uintptr_t                englishMacroTable_        = 0;
        uintptr_t                oneLineMacroTable_        = 0;
        uintptr_t                oneLineEnglishMacroTable_ = 0;
        uintptr_t                englishWords_             = 0;
        uintptr_t                keepWords_                = 0;
        uintptr_t                chatShorthand_            = 0;
        uintptr_t                ownShorthand_             = 0;
        uintptr_t                diacritics_               = 0;
        uintptr_t                shipped_                  = 0;
        Recorder                 recorder_;
    };

    class FakeKey final : public KeyPress {
      public:
        explicit FakeKey(uint32_t sym, bool release = false, uint32_t states = 0, uint32_t time = 0) : sym_(sym), states_(states), release_(release), time_(time) {}

        uint32_t sym() const override {
            return sym_;
        }
        uint32_t states() const override {
            return states_;
        }
        bool isRelease() const override {
            return release_;
        }
        bool     isModifier() const override;
        bool     isBareShift() const override;
        uint32_t code() const override {
            return time_ != 0 ? sym_ : 0;
        }
        uint32_t time() const override {
            return time_;
        }
        bool hasModifier() const override {
            return (states_ & ~(modifier::Repeat | modifier::Locks)) != 0;
        }
        bool isCursorMove() const override;
        // As fcitx::Key::toString names a letter or digit; it spells out punctuation, which tests do not reach.
        std::string name() const override {
            // isalnum is undefined for keysyms past 255 such as Escape, and crashes on armhf.
            return appSym_ < 0x80 && std::isalnum(static_cast<int>(appSym_)) != 0 ? std::string(1, static_cast<char>(appSym_)) : std::to_string(appSym_);
        }
        void replaceSym(uint32_t sym) override {
            appSym_ = sym;
        }
        void accept() override {
            accepted_ = true;
        }

        bool accepted() const override {
            return accepted_;
        }
        // The key the app gets when the typing logic lets it through.
        uint32_t appSym() const {
            return appSym_;
        }

      private:
        uint32_t sym_;
        uint32_t states_;
        bool     release_;
        uint32_t time_;
        uint32_t appSym_   = sym_;
        bool     accepted_ = false;
    };

} // namespace ngosen::test
