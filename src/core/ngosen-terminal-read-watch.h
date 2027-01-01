/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
#pragma once

#include "ngosen-terminal-programs.h"

#include <cstdint>
#include <map>
#include <optional>
#include <set>
#include <string>
#include <utility>
#include <vector>

namespace ngosen {

    // Tells at once which of the user's terminals are read, where the kernel moves their read time only every 8
    // seconds. Notices wait in the kernel until asked for, so none wakes the input method.
    class TerminalReadWatch {
      public:
        // `ownTerminal` is where a program such as fzf reads its keys, which tells nothing about the terminal they
        // came from.
        explicit TerminalReadWatch(std::string ownTerminal = "/dev/tty") : ownTerminal_(std::move(ownTerminal)) {}
        ~TerminalReadWatch();
        TerminalReadWatch(const TerminalReadWatch&)            = delete;
        TerminalReadWatch& operator=(const TerminalReadWatch&) = delete;

        // Forgets the reads so far and watches these terminals from here on, for this field alone.
        void restart(const void* field, const std::vector<TerminalRead>& terminals, uint64_t nowUs);
        // Takes the notices that came since the last call as reads at `nowUs`.
        void collect(uint64_t nowUs);
        // Those of `terminals` read lately since the field's restart(), or nothing when some read could have gone unnoticed.
        std::optional<std::vector<TerminalRead>> readLately(const void* field, const std::vector<TerminalRead>& terminals, uint64_t nowUs);
        // Watches those of `terminals` opened since the field's restart() too. True when there are some.
        bool watchNew(const std::vector<TerminalRead>& terminals, uint64_t nowUs);
        // The terminals read since the last call or restart(), empty when a notice was lost.
        std::set<std::string> takeReads(uint64_t nowUs);

      private:
        struct Watched {
            std::string             path;
            std::optional<uint64_t> readAtUs;
            uint64_t                unsureUntilUs = 0; ///< a read may have gone unnoticed, unless one is noticed since
        };
        void                   watch(const std::string& path, uint64_t unsureUntilUs);

        std::string            ownTerminal_;
        int                    fd_            = -1;
        uint64_t               lastCollectUs_ = 0;
        bool                   complete_      = false; ///< no notice was lost since restart()
        const void*            field_         = nullptr;
        std::map<int, Watched> watched_;
        std::set<std::string>  readSinceTaken_;
    };

} // namespace ngosen
