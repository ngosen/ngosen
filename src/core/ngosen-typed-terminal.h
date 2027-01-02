/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
#pragma once

#include "ngosen-terminal-programs.h"

#include <functional>
#include <map>
#include <optional>
#include <set>
#include <string>

namespace ngosen {

    enum class TerminalUse {
        Unsure, ///< not known, or neither of the others
        Shell,  ///< the prompt of a shell
        Agent,  ///< the chat box of an AI agent
    };

    enum class TypedProgram {
        Unknown,
        English, ///< one the user keeps in English
        Other,
    };

    // Tells which terminal the user types in by which one is read right after each key. A terminal does not say which
    // window it belongs to, and others are read meanwhile, so one read after two keys in a row is taken for it until
    // a key goes unread there.
    class TypedTerminal {
      public:
        // The next key may go to another terminal.
        void forget();
        // The terminals read soon after a key; once for each key.
        void                       noteReads(const std::set<std::string>& paths);

        std::optional<std::string> typedIn() const;
        // The last key was read, but not there.
        bool readElsewhere(const std::string& path) const;
        // Keys still go there as far as can be told: a busy terminal may leave one unread.
        bool maybeStillIn(const std::string& path) const;
        // A multiplexer read the last key and passed it to no terminal inside, as it does with its own commands.
        bool lastKeyStayedInMultiplexer() const {
            return multiplexerRead_ && lastRead_.empty();
        }

        // The programs in the foreground may change with no other process group there, as in `x=$(vi)`, so the use is
        // not known until setPrograms().
        void forgetUse();
        void setPrograms(const std::map<std::string, Foreground>& terminals);
        // `groupOf` is foregroundGroup(): a command that has started or ended since changes it.
        using GroupOf = std::function<int(int session)>;
        bool        knowsUse(const GroupOf& groupOf) const;
        TerminalUse use(const GroupOf& groupOf) const;
        // What setPrograms() found in the group now in the foreground where the user types.
        const Foreground* programs(const GroupOf& groupOf) const;
        // As programs(): also when a look is due.
        bool inShell(const GroupOf& groupOf) const;
        // No terminal runs one of `names`, so it does not matter which one is typed in.
        bool noneRuns(const std::set<std::string>& names, const GroupOf& groupOf) const;

      private:
        struct Seen {
            struct Group {
                Foreground  programs;
                TerminalUse use = TerminalUse::Unsure;
            };
            int                  session = 0;
            std::map<int, Group> groups; ///< the session's own, back after each command, and the last one
        };
        const Seen::Group*          groupNow(const GroupOf& groupOf) const;

        std::optional<std::string>  kept_;
        bool                        keptUnread_ = false; ///< the last key went unread there
        std::set<std::string>       lastRead_;
        std::map<std::string, Seen> seen_;
        std::set<std::string>       multiplexers_; ///< read together with the terminal inside them
        bool                        multiplexerRead_ = false;
        bool                        upToDate_        = false;
    };

} // namespace ngosen
