/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
#pragma once

#include <ctime>
#include <map>
#include <string>
#include <vector>

#include <sys/types.h>

namespace ngosen {

    // When a program last read keys from one of the user's pseudo-terminals.
    struct TerminalRead {
        std::string path;
        dev_t       device = 0;
        std::time_t readAt = 0;
    };

    std::vector<TerminalRead> userTerminals();

    struct Foreground {
        int                      session = 0;
        int                      group   = 0;
        std::vector<std::string> programs;
    };

    // The programs in the foreground of each terminal that have it open, by terminal path. One that cannot be
    // identified is an empty name; a terminal without any such program is left out. Reads all of /proc, so not for
    // every key press.
    std::map<std::string, Foreground> foregroundPrograms(const std::vector<TerminalRead>& terminals);

    // The process group in the foreground of a session's terminal now, or 0. Cheap enough for every key press.
    int foregroundGroup(int session);

    // Names as foregroundPrograms() gives them. A shell running a script or a command is not one.
    bool isShell(const std::string& name);
    bool isAgent(const std::string& name);
    bool isMultiplexer(const std::string& name);

    // Whether the terminal being typed in may take single keys without a line editor: one read recently, or any at the
    // field's first key or after a pause, when its read time does not show yet. Cheap enough for every key press.
    bool anyReadsKeysUnedited(const std::vector<TerminalRead>& terminals, std::time_t now, bool firstKey);

    // Whether typed keys can only be reaching a shell prompt or the chat box of an AI agent, where letters are text and
    // Backspace erases one of them. No terminal tells which window it belongs to, so every one read recently has to
    // qualify, and one has to have been read since `before`, taken at the first key typed in the field.
    bool keysReachLineEditor(const std::vector<TerminalRead>& before, const std::vector<TerminalRead>& terminals, std::time_t now);

    // The same, going by the terminals known to be read since that key.
    bool onlyLineEditorsRead(const std::vector<TerminalRead>& terminals);

} // namespace ngosen
