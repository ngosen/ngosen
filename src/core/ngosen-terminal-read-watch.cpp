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
#include <iterator>
#include <utility>

namespace ngosen {
    namespace {
        // Longer than remembered text is kept, so the terminal typed in is always among those read lately.
        constexpr uint64_t ReadLatelyUs = 6000000;

        // As long as the kernel's own read time can tell of a read.
        constexpr uint64_t UnsureUs = 14000000;
    } // namespace

    TerminalReadWatch::~TerminalReadWatch() {
        if (fd_ >= 0)
            close(fd_);
    }

    void TerminalReadWatch::watch(const std::string& path, uint64_t unsureUntilUs) {
        const int id = inotify_add_watch(fd_, path.c_str(), IN_ACCESS);
        if (id >= 0)
            watched_[id] = {path, std::nullopt, unsureUntilUs};
    }

    void TerminalReadWatch::restart(const void* field, const std::vector<TerminalRead>& terminals, uint64_t nowUs) {
        // A closed terminal's number may be in use again, so each one is watched anew.
        if (fd_ >= 0)
            close(fd_);
        fd_            = inotify_init1(IN_NONBLOCK | IN_CLOEXEC);
        lastCollectUs_ = nowUs;
        watched_.clear();
        readSinceTaken_.clear();
        field_    = field;
        complete_ = fd_ >= 0;
        if (!complete_)
            return;
        // One closed meanwhile cannot be watched, and does not matter unless readLately() is asked about it.
        watch(ownTerminal_, 0);
        for (const auto& terminal : terminals)
            watch(terminal.path, 0);
    }

    void TerminalReadWatch::collect(uint64_t nowUs) {
        if (fd_ < 0)
            return;
        // After a pause a notice may be of a read just now or long ago.
        const bool                                    afterPause = nowUs - std::exchange(lastCollectUs_, nowUs) >= ReadLatelyUs;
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
                Watched& terminal = found->second;
                if ((event.mask & IN_IGNORED) != 0U)
                    watched_.erase(found);
                else if ((event.mask & IN_ACCESS) != 0U) {
                    readSinceTaken_.insert(terminal.path);
                    terminal = {terminal.path, afterPause ? std::nullopt : std::make_optional(nowUs), afterPause ? nowUs + UnsureUs : 0};
                }
            }
        }
    }

    std::set<std::string> TerminalReadWatch::takeReads(uint64_t nowUs) {
        collect(nowUs);
        auto read = std::exchange(readSinceTaken_, {});
        return complete_ ? read : std::set<std::string>();
    }

    bool TerminalReadWatch::watchNew(const std::vector<TerminalRead>& terminals, uint64_t nowUs) {
        collect(nowUs);
        bool anyNew = false;
        for (const auto& terminal : terminals) {
            // The same number again when it is watched already, but another for a new terminal at a closed one's path.
            const int id = inotify_add_watch(fd_, terminal.path.c_str(), IN_ACCESS);
            if (id < 0 || watched_.count(id) != 0)
                continue;
            for (auto old = watched_.begin(); old != watched_.end();)
                old = old->second.path == terminal.path ? watched_.erase(old) : std::next(old);
            watched_[id] = {terminal.path, std::nullopt, nowUs + UnsureUs}; // its earlier reads went unnoticed
            anyNew       = true;
        }
        return anyNew;
    }

    std::optional<std::vector<TerminalRead>> TerminalReadWatch::readLately(const void* field, const std::vector<TerminalRead>& terminals, uint64_t nowUs) {
        collect(nowUs);
        if (field != field_)
            return std::nullopt;
        const auto find = [&](const std::string& path) { return std::find_if(watched_.begin(), watched_.end(), [&](const auto& watched) { return watched.second.path == path; }); };
        const auto lately = [&](const Watched& watched) { return watched.readAtUs && nowUs - *watched.readAtUs < ReadLatelyUs; };
        const auto own    = find(ownTerminal_);
        bool       sure   = complete_ && own != watched_.end() && nowUs >= own->second.unsureUntilUs && !lately(own->second);
        std::vector<TerminalRead> read;
        for (const auto& terminal : terminals) {
            const auto found = find(terminal.path);
            if (found == watched_.end()) {
                // Opened since, so its earlier reads went unnoticed.
                sure = false;
                if (fd_ >= 0)
                    watch(terminal.path, nowUs + UnsureUs);
                continue;
            }
            sure = sure && nowUs >= found->second.unsureUntilUs;
            if (lately(found->second))
                read.push_back(terminal);
        }
        return sure ? std::make_optional(read) : std::nullopt;
    }

} // namespace ngosen
