/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
#include "ngosen-files.h"

#include <atomic>
#include <cerrno>
#include <system_error>

#include <fcntl.h>
#include <sys/stat.h>
#include <unistd.h>

namespace ngosen {

    namespace {
        // Where open() would write; a link to a file not made yet still names its place.
        std::filesystem::path linkTarget(const std::filesystem::path& path, std::error_code& ec) {
            std::filesystem::path target = path;
            struct stat           entry{};
            for (int hops = 0; ::lstat(target.c_str(), &entry) == 0 && S_ISLNK(entry.st_mode); ++hops) {
                if (hops == 40) {
                    ec = std::make_error_code(std::errc::too_many_symbolic_link_levels);
                    return {};
                }
                const std::filesystem::path next = std::filesystem::read_symlink(target, ec);
                if (ec)
                    return {};
                target = next.is_absolute() ? next : target.parent_path() / next;
            }
            return target;
        }

        bool writeAll(int fd, const std::string& text) {
            size_t done = 0;
            while (done < text.size()) {
                const ssize_t written = ::write(fd, text.data() + done, text.size() - done);
                if (written < 0 && errno == EINTR)
                    continue;
                if (written <= 0)
                    return false;
                done += static_cast<size_t>(written);
            }
            // Without it a crash right after the rename can leave an empty file on some file systems.
            return ::fsync(fd) == 0;
        }
    } // namespace

    bool replaceFile(const std::filesystem::path& path, const std::string& text) {
        std::error_code             ec;
        const std::filesystem::path target = linkTarget(path, ec);
        if (ec)
            return false;
        struct stat old{};
        const bool  exists = ::stat(target.c_str(), &old) == 0;
        // A file the user made read-only stays as it is.
        if (exists && ::access(target.c_str(), W_OK) != 0)
            return false;
        std::filesystem::create_directories(target.parent_path(), ec);
        // A name of its own for each save, so two fcitx5 processes sharing the folder never write one file.
        static std::atomic<unsigned> saves{0};
        const std::string            temporary = target.string() + ".ngosen-" + std::to_string(::getpid()) + "-" + std::to_string(saves++);
        const int                    fd        = ::open(temporary.c_str(), O_WRONLY | O_CREAT | O_EXCL | O_CLOEXEC, 0666);
        if (fd < 0)
            return false;
        bool ok = (!exists || ::fchmod(fd, old.st_mode & 07777) == 0) && writeAll(fd, text);
        ok      = ::close(fd) == 0 && ok;
        ok      = ok && ::rename(temporary.c_str(), target.c_str()) == 0;
        if (!ok)
            ::unlink(temporary.c_str());
        return ok;
    }

} // namespace ngosen
