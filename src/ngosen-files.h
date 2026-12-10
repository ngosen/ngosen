/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
#ifndef _FCITX5_NGOSEN_FILES_H_
#define _FCITX5_NGOSEN_FILES_H_

#include <filesystem>
#include <string>

namespace ngosen {

    // Replaces the file with `text` in one step: a write that fails, or a process killed halfway,
    // leaves the old file as it was. A symlink keeps pointing at the file it names.
    bool replaceFile(const std::filesystem::path& path, const std::string& text);

} // namespace ngosen

#endif
