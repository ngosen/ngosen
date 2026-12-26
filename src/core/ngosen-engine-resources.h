/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
#pragma once

#include "ngosen-options.h"
#include "ngosen-pty.h"
#include "ngosen-recorder.h"
#include "ngosen-strings.h"

#include <cstdint>
#include <map>
#include <string>
#include <unordered_set>
#include <utility>
#include <vector>

namespace ngosen {

    struct KeymapEntry {
        std::string key;
        std::string value;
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

        // The end of a converted text whose field lost focus while it was sent. The text it replaced is gone,
        // so it waits here for the convert key pressed again in that app, which may open a new field for it.
        void keepConversionRest(const std::string& frontend, const std::string& program, std::string rest) {
            apps_[{frontend, program}].conversionRests.push_back(std::move(rest));
            conversionInterrupted();
        }
        // The last one kept comes first, as the notice was about it.
        std::string takeConversionRest(const std::string& frontend, const std::string& program) {
            const auto app = apps_.find({frontend, program});
            if (app == apps_.end() || app->second.conversionRests.empty())
                return {};
            std::string rest = std::move(app->second.conversionRests.back());
            app->second.conversionRests.pop_back();
            return rest;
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
            bool                     surroundingUntrusted = false;
            bool                     copyFitted           = false;
            bool                     keepsOnlyCommits     = false;
            std::vector<std::string> conversionRests;
        };
        std::map<std::pair<std::string, std::string>, AppHistory> apps_;
    };

} // namespace ngosen
