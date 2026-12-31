/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
#include "ngosen-typed-terminal.h"
#include "ngosen-terminal-programs.h"

#include <algorithm>
#include <iterator>
#include <utility>

namespace ngosen {

    void TypedTerminal::forget() {
        kept_.reset();
        keptUnread_ = false;
        lastRead_.clear();
    }

    void TypedTerminal::noteReads(const std::set<std::string>& paths) {
        std::set<std::string> read;
        std::set_difference(paths.begin(), paths.end(), multiplexers_.begin(), multiplexers_.end(), std::inserter(read, read.end()));
        if (kept_) {
            const bool unread = read.count(*kept_) == 0;
            if (unread && keptUnread_)
                kept_.reset();
            keptUnread_ = unread;
        }
        if (!kept_) {
            std::vector<std::string> both;
            std::set_intersection(read.begin(), read.end(), lastRead_.begin(), lastRead_.end(), std::back_inserter(both));
            if (both.size() == 1) {
                kept_       = both.front();
                keptUnread_ = false;
            }
        }
        lastRead_ = std::move(read);
    }

    std::optional<std::string> TypedTerminal::typedIn() const {
        if (kept_ && !keptUnread_)
            return kept_;
        return lastRead_.size() == 1 ? std::make_optional(*lastRead_.begin()) : std::nullopt;
    }

    bool TypedTerminal::readElsewhere(const std::string& path) const {
        return !lastRead_.empty() && lastRead_.count(path) == 0;
    }

    bool TypedTerminal::maybeStillIn(const std::string& path) const {
        return lastRead_.count(path) > 0 || (lastRead_.empty() && kept_ == path);
    }

    void TypedTerminal::forgetUse() {
        upToDate_ = false;
    }

    void TypedTerminal::setPrograms(const std::map<std::string, Foreground>& terminals) {
        const auto useOf = [](const std::vector<std::string>& names) {
            if (std::all_of(names.begin(), names.end(), isShell))
                return TerminalUse::Shell;
            return std::all_of(names.begin(), names.end(), isAgent) ? TerminalUse::Agent : TerminalUse::Unsure;
        };
        std::map<std::string, Seen> seen;
        multiplexers_.clear();
        for (const auto& [path, foreground] : terminals) {
            const auto& names = foreground.programs;
            if (std::all_of(names.begin(), names.end(), isMultiplexer)) {
                multiplexers_.insert(path);
                continue;
            }
            Seen& now   = seen[path];
            now.session = foreground.session;
            if (const auto before = seen_.find(path); before != seen_.end() && before->second.session == now.session)
                if (const auto own = before->second.useOf.find(now.session); own != before->second.useOf.end())
                    now.useOf.insert(*own);
            now.useOf[foreground.group] = useOf(names);
        }
        seen_     = std::move(seen);
        upToDate_ = true;
    }

    std::optional<TerminalUse> TypedTerminal::useNow(const GroupOf& groupOf) const {
        const auto path     = typedIn();
        const auto terminal = path ? seen_.find(*path) : seen_.end();
        if (terminal == seen_.end())
            return std::nullopt;
        const auto use = terminal->second.useOf.find(groupOf(terminal->second.session));
        return use == terminal->second.useOf.end() ? std::nullopt : std::make_optional(use->second);
    }

    bool TypedTerminal::knowsUse(const GroupOf& groupOf) const {
        return upToDate_ && (!typedIn() || useNow(groupOf));
    }

    TerminalUse TypedTerminal::use(const GroupOf& groupOf) const {
        return upToDate_ ? useNow(groupOf).value_or(TerminalUse::Unsure) : TerminalUse::Unsure;
    }

} // namespace ngosen
