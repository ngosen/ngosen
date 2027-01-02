/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
#pragma once

#include "ngosen-options.h"
#include "ngosen-pty.h"
#include "ngosen-clock.h"
#include "ngosen-terminal-programs.h"
#include "ngosen-terminal-read-watch.h"
#include "ngosen-typed-terminal.h"
#include "ngosen-vim.h"
#include "ngosen-recorder.h"
#include "ngosen-strings.h"

#include <algorithm>
#include <cstdint>
#include <functional>
#include <map>
#include <optional>
#include <set>
#include <string>
#include <unordered_set>
#include <utility>
#include <vector>

namespace ngosen {

    class TypingState;

    struct KeymapEntry {
        std::string key;
        std::string value;
    };

    // What a conversion had yet to send when its field lost focus. The text it replaced is gone.
    struct ConversionRest {
        std::string frontend;
        std::string program; ///< empty when the framework could not name the app
        std::string sent;    ///< the last part sent, which the field may not have taken
        std::string rest;
    };

    // What every input field's typing logic shares through the engine: settings and the tables the
    // Vietnamese engine reads.
    class EngineResources {
      public:
        virtual ~EngineResources() = default;

        virtual const Options& options() const = 0;
        // Empty unless the custom keymap is turned on.
        virtual std::vector<KeymapEntry> customKeymap() const = 0;
        // Handles passed to the Vietnamese engine.
        virtual uintptr_t dictionary() const = 0;
        virtual uintptr_t macroTable() const = 0;
        // The macros for typing with Vietnamese off: the same, unless some macros are for one typing only.
        virtual uintptr_t englishMacroTable() const {
            return macroTable();
        }
        // The same tables without texts of several lines, which a shell would run line by line.
        virtual uintptr_t oneLineMacroTable(bool english) const {
            return english ? englishMacroTable() : macroTable();
        }
        // English words a Backspace leaves as typed; 0 for none.
        virtual uintptr_t englishWords() const {
            return 0;
        }
        // Words a breaking key must not cut back to Vietnamese, like `axit`; 0 turns that off.
        virtual uintptr_t keepWords() const {
            return 0;
        }
        // Chat abbreviations expanded for everyone; 0 for none.
        virtual uintptr_t chatShorthand() const {
            return 0;
        }
        // Đoán dấu's table and personal dictionary, shared by every field; 0 while it is off.
        virtual uintptr_t diacritics() const {
            return 0;
        }
        // The same, for the words the user added, which no fix may change even while Đoán dấu is off.
        virtual uintptr_t ownWords() const {
            return diacritics();
        }
        // The same table and dictionary for fixing words typed in a shell, opened on first use even
        // while Đoán dấu is off, and then learning nothing; 0 when there is no table.
        virtual uintptr_t shellDiacritics() {
            return diacritics();
        }

        // Shared by every field, so a saved log follows the user across windows.
        virtual Recorder& recorder() = 0;

        // Whether a terminal of the user hides input, as at a password prompt; tests play one without a pty.
        virtual bool anyTerminalHidesInput() const {
            return anyPtyHidesInput();
        }

        virtual std::vector<TerminalRead> terminalReads() const {
            return userTerminals();
        }
        virtual bool terminalReadsKeysUnedited(bool firstKey) const {
            return anyReadsKeysUnedited(terminalReads(), std::time(nullptr), firstKey);
        }
        // Called before each key typed in a terminal goes on, with the terminals there are when it may be the first
        // one typed in its terminal.
        virtual void watchTerminalReads(const TypingState* field, const std::vector<TerminalRead>* startingWith) {
            if (startingWith)
                terminalReadWatch_.restart(field, *startingWith, monotonicUs());
            else
                terminalReadWatch_.collect(monotonicUs());
        }
        // Whether keys typed in a terminal can only be text. Goes by when each one was read before the field's
        // first key where a read may have gone unnoticed.
        virtual bool keysReachLineEditor(const TypingState* field, const std::vector<TerminalRead>& before) {
            const auto terminals = terminalReads();
            const auto read      = terminalReadWatch_.readLately(field, terminals, monotonicUs());
            return read ? onlyLineEditorsRead(*read) : ngosen::keysReachLineEditor(before, terminals, std::time(nullptr));
        }

        // The terminal typed in, found from the keys followTypedTerminal() is told of. Those come after
        // watchTerminalReads() and before the key goes on.
        TerminalUse typedTerminalUse() const {
            return typedTerminal_.use([this](int session) { return terminalForegroundGroup(session); });
        }
        bool knowsTypedTerminalUse() const {
            return typedTerminal_.knowsUse([this](int session) { return terminalForegroundGroup(session); });
        }
        bool typedInShell() const {
            return typedTerminal_.inShell([this](int session) { return terminalForegroundGroup(session); });
        }
        bool typedInVim() const {
            const Foreground* now = typedTerminal_.programs([this](int session) { return terminalForegroundGroup(session); });
            return now && std::any_of(now->programs.begin(), now->programs.end(), isVim);
        }
        TypedProgram typedProgram() {
            if (const Foreground* now = typedTerminal_.programs([this](int session) { return terminalForegroundGroup(session); })) {
                bool ended = false;
                for (size_t i = 0; i < now->programs.size(); ++i) {
                    if (englishPrograms_.count(now->programs[i]) == 0)
                        continue;
                    if (i >= now->processes.size() || terminalProgramRuns(now->processes[i], now->programs[i]))
                        return TypedProgram::English;
                    ended = true;
                }
                if (ended)
                    forgetTypedTerminalUse();
            }
            const bool none = typedTerminal_.noneRuns(englishPrograms_, [this](int session) { return terminalForegroundGroup(session); });
            return none || (typedTerminal_.typedIn() && knowsTypedTerminalUse()) ? TypedProgram::Other : TypedProgram::Unknown;
        }
        // A program may start another in its own group, as git does with an editor. Shells do not, and an AI agent only
        // after a key that is not text.
        void expectProgramStarted() {
            if (typedTerminalUse() == TerminalUse::Unsure)
                forgetTypedTerminalUse();
        }
        // The program typed in, by the name to keep it in English with, or nothing when that is not sure. Reads all
        // of /proc at once, so for a menu and not for a key.
        struct ProgramTyped {
            std::string name;
            bool        english = false;
        };
        std::optional<ProgramTyped> programTyped() {
            constexpr uint64_t LongestUs = 1000000;
            closeReadsAfterKey();
            forgetTypedTerminalUse();
            if (!lookAtTerminalPrograms(LongestUs))
                return std::nullopt;
            const Foreground* now = typedTerminal_.programs([this](int session) { return terminalForegroundGroup(session); });
            if (!now)
                return std::nullopt;
            for (const auto& name : now->programs)
                if (englishPrograms_.count(name) != 0)
                    return ProgramTyped{name, true};
            // git waits while the editor it opened takes the keys; the servers an AI agent runs read no terminal.
            // A pager may have its text there, so without any the one that leads the group is it.
            std::optional<size_t> typed;
            std::optional<size_t> leader;
            for (size_t i = 0; i < now->programs.size() && i < now->processes.size(); ++i) {
                if (now->processes[i] == now->group)
                    leader = i;
                if (terminalIsInput(now->processes[i]) && (!typed || now->processes[i] > now->processes[*typed]))
                    typed = i;
            }
            if (!typed)
                typed = leader;
            return typed ? std::make_optional(ProgramTyped{now->programs[*typed]}) : std::nullopt;
        }
        const std::set<std::string>& englishPrograms() const {
            return englishPrograms_;
        }
        bool hasEnglishPrograms() const {
            return !englishPrograms_.empty();
        }
        void setEnglishPrograms(std::set<std::string> names) {
            englishPrograms_ = std::move(names);
        }
        std::optional<std::string> typedTerminal() const {
            return typedTerminal_.typedIn();
        }
        bool lastKeyReadElsewhere(const std::string& terminal) const {
            return typedTerminal_.readElsewhere(terminal);
        }
        bool maybeStillIn(const std::string& terminal) const {
            return typedTerminal_.maybeStillIn(terminal);
        }
        bool lastKeyStayedInMultiplexer() const {
            return typedTerminal_.lastKeyStayedInMultiplexer();
        }
        void forgetTypedTerminal() {
            closeReadsAfterKey();
            typedTerminal_.forget();
        }
        void forgetTypedTerminalUse() {
            typedTerminal_.forgetUse();
            programSearch_.reset();
        }
        // Reads all of /proc, so a bit at a time between keys. True when done.
        bool lookAtTerminalPrograms(uint64_t atOnceUs = 2000) {
            const auto programs = terminalPrograms(monotonicUs() + atOnceUs);
            if (programs)
                typedTerminal_.setPrograms(*programs);
            return programs.has_value();
        }
        void followTypedTerminal(bool mayBeAnother) {
            closeReadsAfterKey();
            if (mayBeAnother)
                typedTerminal_.forget();
            takeTerminalReads();
            readsAfterKeyOpen_ = true;
        }
        // Reads from here on are not taken for the last key's.
        void closeReadsAfterKey() {
            if (std::exchange(readsAfterKeyOpen_, false))
                typedTerminal_.noteReads(takeTerminalReads());
        }
        virtual std::set<std::string> takeTerminalReads() {
            return terminalReadWatch_.takeReads(monotonicUs());
        }
        // None yet when there is more to look at after `untilUs`.
        virtual std::optional<std::map<std::string, Foreground>> terminalPrograms(uint64_t untilUs) {
            if (!programSearch_) {
                const auto terminals = userTerminals();
                // One opened since the last switch, as by starting tmux, is not watched yet.
                terminalReadWatch_.watchNew(terminals, monotonicUs());
                programSearch_.emplace(terminals);
            }
            if (!programSearch_->goOn(untilUs))
                return std::nullopt;
            auto found = programSearch_->found();
            programSearch_.reset();
            return found;
        }
        // Cheap enough for a key press. True when there are some.
        virtual bool watchNewTerminals() {
            return terminalReadWatch_.watchNew(userTerminals(), monotonicUs());
        }
        virtual int terminalForegroundGroup(int session) const {
            return foregroundGroup(session);
        }
        virtual bool terminalIsInput(int process) const {
            return hasTerminalInput(process);
        }
        virtual bool terminalProgramRuns(int process, const std::string& name) const {
            return runsInForeground(process, name);
        }

        // Whether a click in this field reaches us even when its app tells nothing.
        virtual bool seesClicksIn(const Field& /*field*/) const {
            return false;
        }

        // Kept for the convert key pressed again in that app, which may open a new field for it.
        void keepConversionRest(ConversionRest rest) {
            conversionRests_.push_back(std::move(rest));
            conversionInterrupted();
        }
        // Prefers the one whose sent part the field shows, then the last one kept, as the notice was about it.
        // Without the sent part in sight, only a name tells that this is the app the text came from.
        const ConversionRest* conversionRest(const std::string& frontend, const std::string& program, const std::function<bool(const std::string&)>& shows) const {
            const auto mayBeApp = [&](const ConversionRest& r) { return r.frontend == frontend && (r.program == program || r.program.empty() || program.empty()); };
            auto       found    = std::find_if(conversionRests_.rbegin(), conversionRests_.rend(), [&](const ConversionRest& r) { return mayBeApp(r) && shows(r.sent); });
            if (found == conversionRests_.rend() && !program.empty())
                found = std::find_if(conversionRests_.rbegin(), conversionRests_.rend(), [&](const ConversionRest& r) { return r.frontend == frontend && r.program == program; });
            return found == conversionRests_.rend() ? nullptr : &*found;
        }
        void forgetConversionRest(const ConversionRest* rest) {
            conversionRests_.erase(conversionRests_.begin() + (rest - conversionRests_.data()));
        }

        // Apps whose fields mishandled a deletion through their surrounding text. Kept for this session
        // only, and shared by every field, as an app opens a new one for each window.
        bool surroundingUntrusted(const std::string& frontend, const std::string& program) const {
            const auto app = apps_.find({frontend, program});
            return app != apps_.end() && app->second.surroundingUntrusted;
        }
        void markSurroundingUntrusted(const std::string& frontend, const std::string& program) {
            apps_[{frontend, program}].surroundingUntrusted = true;
        }
        // As "frontend/program", for the typing log.
        std::vector<std::string> surroundingUntrustedApps() const {
            std::vector<std::string> names;
            for (const auto& [app, history] : apps_)
                if (history.surroundingUntrusted)
                    names.push_back(app.first + "/" + app.second);
            return names;
        }
        // Apps that sent a copy that fits, so a field they open again is worth the longer copy wait.
        bool copyFitted(const std::string& frontend, const std::string& program) const {
            const auto app = apps_.find({frontend, program});
            return app != apps_.end() && app->second.copyFitted;
        }
        void noteCopyFitted(const std::string& frontend, const std::string& program) {
            apps_[{frontend, program}].copyFitted = true;
        }
        // Apps whose field kept our commits but never a letter typed into it, as xterm.js does.
        bool keepsOnlyCommits(const std::string& frontend, const std::string& program) const {
            const auto app = apps_.find({frontend, program});
            return app != apps_.end() && app->second.keepsOnlyCommits;
        }
        void noteKeepsOnlyCommits(const std::string& frontend, const std::string& program) {
            apps_[{frontend, program}].keepsOnlyCommits = true;
        }
        // Apps not named in the quirks that turned out to hold an xterm.js terminal. Kept across sessions,
        // so their first words come out right after a restart too.
        // Kept without IBus's "gtk3-im:" prefix, so an app learned over one frontend is known over the others.
        bool showedWebTerminal(const std::string& program) const {
            return webTerminalApps_.count(stripImClientPrefix(program)) > 0;
        }
        void noteWebTerminal(const std::string& program) {
            const std::string app = stripImClientPrefix(program);
            if (!app.empty() && webTerminalApps_.insert(app).second)
                webTerminalAppsChanged();
        }
        // GNOME Shell's "window:N" names are never saved, so they stay until the session ends.
        void loadWebTerminalApps(const std::unordered_set<std::string>& saved) {
            for (auto it = webTerminalApps_.begin(); it != webTerminalApps_.end();)
                it = isStartsWith(*it, "window:") ? std::next(it) : webTerminalApps_.erase(it);
            for (const auto& app : saved) {
                const std::string program = stripImClientPrefix(app);
                if (!program.empty())
                    webTerminalApps_.insert(program);
            }
        }

      protected:
        virtual void                    webTerminalAppsChanged() {}
        virtual void                    conversionInterrupted() {} ///< tell the user how to get the rest
        std::unordered_set<std::string> webTerminalApps_;

      private:
        // What an app showed in this session. The same app can delete differently over IBus and over
        // Wayland, so the frontend is part of the key.
        struct AppHistory {
            bool surroundingUntrusted = false;
            bool copyFitted           = false;
            bool keepsOnlyCommits     = false;
        };
        std::map<std::pair<std::string, std::string>, AppHistory> apps_;
        std::vector<ConversionRest>                               conversionRests_;
        TerminalReadWatch                                         terminalReadWatch_;
        TypedTerminal                                             typedTerminal_;
        std::optional<ForegroundSearch>                           programSearch_; ///< under way
        std::set<std::string>                                     englishPrograms_;
        bool                                                      readsAfterKeyOpen_ = false;
    };

} // namespace ngosen
