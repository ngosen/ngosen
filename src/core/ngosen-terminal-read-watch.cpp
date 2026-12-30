/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
#include "ngosen-terminal-read-watch.h"

#include <sys/inotify.h>
#include <unistd.h>

#include <algorithm>
#include <array>
#include <cstring>

namespace ngosen {
    namespace {
        // Longer than remembered text is kept, so the terminal typed in is always among those read lately.
        constexpr uint64_t ReadLatelyUs = 6000000;

        // A program such as fzf reads its keys here, which tells nothing about which terminal they came from.
        constexpr const char* OwnTerminal = "/dev/tty";
    } // namespace

    TerminalReadWatch::~TerminalReadWatch() {
        if (fd_ >= 0)
            close(fd_);
    }

    bool TerminalReadWatch::watch(const std::string& path) {
        const int id = inotify_add_watch(fd_, path.c_str(), IN_ACCESS);
        if (id < 0)
            return false;
        watched_[id] = {path, std::nullopt};
        return true;
    }

    void TerminalReadWatch::restart(const std::vector<TerminalRead>& terminals) {
        if (fd_ < 0)
            fd_ = inotify_init1(IN_NONBLOCK | IN_CLOEXEC);
        // A closed terminal's number may be in use again, so each one is watched anew.
        watched_.clear();
        complete_ = fd_ >= 0 && watch(OwnTerminal);
        for (const auto& terminal : terminals)
            complete_ = complete_ && watch(terminal.path);
        const bool watching = complete_;
        collect(0);
        complete_ = watching;
        for (auto& [id, terminal] : watched_)
            terminal.readAtUs.reset();
    }

    void TerminalReadWatch::collect(uint64_t nowUs) {
        if (fd_ < 0)
            return;
        alignas(inotify_event) std::array<char, 4096> buffer{};
        for (ssize_t size = 0; (size = read(fd_, buffer.data(), buffer.size())) > 0;) {
            for (size_t at = 0; at < static_cast<size_t>(size);) {
                inotify_event event{};
                std::memcpy(&event, buffer.data() + at, sizeof(event));
                at += sizeof(event) + event.len;
                if ((event.mask & IN_Q_OVERFLOW) != 0U)
                    complete_ = false;
                const auto found = watched_.find(event.wd);
                if (found == watched_.end())
                    continue;
                if ((event.mask & IN_IGNORED) != 0U)
                    watched_.erase(found);
                else if ((event.mask & IN_ACCESS) != 0U)
                    found->second.readAtUs = nowUs;
            }
        }
    }

    std::optional<std::vector<TerminalRead>> TerminalReadWatch::readLately(const std::vector<TerminalRead>& terminals, uint64_t nowUs) {
        collect(nowUs);
        if (!complete_)
            return std::nullopt;
        const auto lately = [&](const Watched& watched) { return watched.readAtUs && nowUs - *watched.readAtUs < ReadLatelyUs; };
        const auto find = [&](const std::string& path) { return std::find_if(watched_.begin(), watched_.end(), [&](const auto& watched) { return watched.second.path == path; }); };
        const auto own  = find(OwnTerminal);
        if (own == watched_.end() || lately(own->second))
            return std::nullopt;
        std::vector<TerminalRead> read;
        bool                      sawAll = true;
        for (const auto& terminal : terminals) {
            const auto found = find(terminal.path);
            if (found == watched_.end()) {
                // Opened since, so its earlier reads went unnoticed.
                watch(terminal.path);
                sawAll = false;
            } else if (lately(found->second))
                read.push_back(terminal);
        }
        return sawAll ? std::make_optional(read) : std::nullopt;
    }

} // namespace ngosen
