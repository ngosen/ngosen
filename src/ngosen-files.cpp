/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
#include "ngosen-files.h"

#include <cstdio>
#include <system_error>

#include <unistd.h>

namespace ngosen {

    namespace {
        bool writeAll(const std::filesystem::path& path, const std::string& text) {
            std::FILE* file = std::fopen(path.c_str(), "wb");
            if (file == nullptr)
                return false;
            bool ok = std::fwrite(text.data(), 1, text.size(), file) == text.size() && std::fflush(file) == 0;
            // Without it a crash right after the rename can leave an empty file on some file systems.
            ok = ok && fsync(fileno(file)) == 0;
            return std::fclose(file) == 0 && ok;
        }
    } // namespace

    bool replaceFile(const std::filesystem::path& path, const std::string& text) {
        std::error_code ec;
        // Dotfile managers link the file elsewhere; renaming over the link would cut it off.
        std::filesystem::path target = path;
        if (std::filesystem::is_symlink(path, ec)) {
            target = std::filesystem::canonical(path, ec);
            if (ec)
                return false;
        }
        std::filesystem::create_directories(target.parent_path(), ec);
        const std::filesystem::path temporary = target.string() + ".ngosen-tmp";
        if (!writeAll(temporary, text)) {
            std::filesystem::remove(temporary, ec);
            return false;
        }
        std::filesystem::rename(temporary, target, ec);
        if (ec)
            std::filesystem::remove(temporary, ec);
        return !ec;
    }

} // namespace ngosen
