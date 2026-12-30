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
#include <string>
#include <vector>

namespace ngosen {

    // Tells at once which of the user's terminals are read, where the kernel moves their read time only every 8
    // seconds. Notices wait in the kernel until asked for, so none wakes the input method.
    class TerminalReadWatch {
      public:
        TerminalReadWatch() = default;
        ~TerminalReadWatch();
        TerminalReadWatch(const TerminalReadWatch&)            = delete;
        TerminalReadWatch& operator=(const TerminalReadWatch&) = delete;

        // Forgets the reads so far and watches these terminals from here on.
        void restart(const std::vector<TerminalRead>& terminals);
        // Takes the notices that came since the last call as reads at `nowUs`.
        void collect(uint64_t nowUs);
        // Those of `terminals` read lately since restart(), or nothing when some read could have gone unnoticed.
        std::optional<std::vector<TerminalRead>> readLately(const std::vector<TerminalRead>& terminals, uint64_t nowUs);

      private:
        struct Watched {
            std::string             path;
            std::optional<uint64_t> readAtUs;
        };
        bool                   watch(const std::string& path);

        int                    fd_       = -1;
        bool                   complete_ = false; ///< no notice was lost since restart()
        std::map<int, Watched> watched_;
    };

} // namespace ngosen
