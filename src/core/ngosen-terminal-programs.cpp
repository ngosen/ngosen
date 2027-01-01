/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
#include "ngosen-terminal-programs.h"

#include "ngosen-clock.h"
#include "ngosen-pty.h"

#include <dirent.h>
#include <fcntl.h>
#include <sys/stat.h>
#include <sys/sysmacros.h>
#include <unistd.h>

#include <algorithm>
#include <array>
#include <cctype>
#include <cerrno>
#include <cstdio>
#include <iterator>
#include <limits>
#include <set>
#include <sstream>

namespace ngosen {
    namespace {

        // The kernel moves a terminal's read time in steps of 8 seconds, and remembered text is kept for 5.
        constexpr std::time_t RecentReadSeconds = 14;

        // Not dash: the kernel edits its lines, so its terminal is not read before Enter.
        const std::set<std::string> Shells       = {"bash", "zsh", "fish", "ksh"};
        const std::set<std::string> Agents       = {"claude", "codex", "gemini", "opencode"};
        const std::set<std::string> Multiplexers = {"tmux", "screen"};

        bool                        contains(const std::set<std::string>& names, const std::string& name) {
            return names.count(name) != 0;
        }

        struct ProcessStat {
            int group           = 0;
            int session         = 0;
            int terminal        = 0;
            int foregroundGroup = 0;
        };

        template <typename Visit>
        void forEachNumberedEntry(const std::string& directory, Visit visit) {
            DIR* dir = opendir(directory.c_str());
            if (!dir)
                return;
            while (const dirent* entry = readdir(dir)) {
                if (std::isdigit(static_cast<unsigned char>(entry->d_name[0])))
                    visit(std::string(entry->d_name));
            }
            closedir(dir);
        }

        std::string readStart(const std::string& path) {
            const int fd = open(path.c_str(), O_RDONLY | O_CLOEXEC);
            if (fd < 0)
                return {};
            std::array<char, 1024> buffer{};
            const ssize_t          size = read(fd, buffer.data(), buffer.size());
            close(fd);
            return size > 0 ? std::string(buffer.data(), static_cast<size_t>(size)) : std::string();
        }

        std::string linkTarget(const std::string& path) {
            std::array<char, 4096> buffer{};
            const ssize_t          size = readlink(path.c_str(), buffer.data(), buffer.size());
            return size > 0 ? std::string(buffer.data(), static_cast<size_t>(size)) : std::string();
        }

        std::vector<std::string> argumentsOf(const std::string& process) {
            std::istringstream       text(readStart(process + "/cmdline"));
            std::vector<std::string> arguments;
            for (std::string argument; std::getline(text, argument, '\0');)
                arguments.push_back(argument);
            return arguments;
        }

        std::string baseName(const std::string& path) {
            return path.substr(path.rfind('/') + 1);
        }

        bool readProcessStat(const std::string& process, ProcessStat& stat) {
            const std::string text = readStart(process + "/stat");
            // The command may itself contain spaces and parentheses.
            const size_t close = text.rfind(')');
            if (close == std::string::npos)
                return false;
            return std::sscanf(text.c_str() + close + 1, " %*c %*d %d %d %d %d", &stat.group, &stat.session, &stat.terminal, &stat.foregroundGroup) == 4;
        }

        enum class Holds {
            No,
            Yes,
            Unknown
        };

        Holds holdsTerminal(const std::string& process, const std::string& terminal) {
            DIR* dir = opendir((process + "/fd").c_str());
            if (!dir)
                return errno == ENOENT || errno == ESRCH ? Holds::No : Holds::Unknown;
            closedir(dir);
            // Most programs have it as their input, and some hold hundreds of files.
            const std::string input = linkTarget(process + "/fd/0");
            if (input == terminal || input == "/dev/tty")
                return Holds::Yes;
            Holds holds = Holds::No;
            forEachNumberedEntry(process + "/fd", [&](const std::string& fd) {
                errno                    = 0;
                const std::string target = linkTarget(process + "/fd/" + fd);
                if (target == terminal || target == "/dev/tty")
                    holds = Holds::Yes;
                else if (target.empty() && errno != ENOENT && holds == Holds::No)
                    holds = Holds::Unknown;
            });
            return holds;
        }

        // Whether a shell shows a prompt rather than running a script or a command.
        bool isInteractiveShell(const std::vector<std::string>& arguments) {
            // Terminals pass these to load their shell integration.
            const std::set<std::string> takeValue = {"--rcfile", "--init-file", "--init-command", "-C", "-o", "-O", "+o", "+O"};
            for (size_t i = 1; i < arguments.size(); ++i) {
                const std::string& argument = arguments[i];
                if (contains(takeValue, argument)) {
                    ++i;
                    continue;
                }
                const bool isOption  = argument.size() > 1 && (argument[0] == '-' || argument[0] == '+');
                const bool isCommand = argument.rfind("--command", 0) == 0 || (argument.rfind("--", 0) != 0 && argument.find('c') != std::string::npos);
                if (!isOption || isCommand)
                    return false;
            }
            return !arguments.empty();
        }

        // An interpreter is named after its script. Claude Code's executable is named after its version.
        std::string programName(const std::string& process) {
            std::string       executable = linkTarget(process + "/exe");
            const std::string deleted    = " (deleted)";
            if (executable.size() > deleted.size() && executable.compare(executable.size() - deleted.size(), deleted.size(), deleted) == 0)
                executable.resize(executable.size() - deleted.size());
            if (executable.find("/claude/versions/") != std::string::npos)
                return "claude";
            const std::string name      = baseName(executable);
            const auto        arguments = argumentsOf(process);
            if (contains(Shells, name))
                return isInteractiveShell(arguments) ? name : name + " script";
            if (name == "node" || name == "bun") {
                const auto script = std::find_if(arguments.begin() + !arguments.empty(), arguments.end(), [](const std::string& argument) { return argument[0] != '-'; });
                return script == arguments.end() ? name : baseName(*script);
            }
            return name;
        }

    } // namespace

    bool isShell(const std::string& name) {
        return contains(Shells, name);
    }

    bool isAgent(const std::string& name) {
        return contains(Agents, name);
    }

    bool isMultiplexer(const std::string& name) {
        return contains(Multiplexers, name);
    }

    std::vector<TerminalRead> userTerminals() {
        std::vector<TerminalRead> terminals;
        const uid_t               user = getuid();
        forEachNumberedEntry("/dev/pts", [&](const std::string& name) {
            const std::string path = "/dev/pts/" + name;
            struct stat       st{};
            if (stat(path.c_str(), &st) == 0 && st.st_uid == user && S_ISCHR(st.st_mode))
                terminals.push_back({path, st.st_rdev, st.st_atime});
        });
        return terminals;
    }

    ForegroundSearch::ForegroundSearch(const std::vector<TerminalRead>& terminals) {
        for (const auto& terminal : terminals) {
            const unsigned minorNumber = minor(terminal.device);
            // The layout /proc/<pid>/stat uses for tty_nr.
            pathOf_[static_cast<int>((minorNumber & 0xff) | (major(terminal.device) << 8) | ((minorNumber & ~0xffU) << 12))] = terminal.path;
        }
        forEachNumberedEntry("/proc", [&](const std::string& pid) { processes_.push_back(pid); });
    }

    bool ForegroundSearch::goOn(uint64_t untilUs) {
        while (next_ < processes_.size() && monotonicUs() < untilUs)
            lookAt(processes_[next_++]);
        return next_ == processes_.size();
    }

    void ForegroundSearch::lookAt(const std::string& pid) {
        const std::string process = "/proc/" + pid;
        ProcessStat       stat;
        if (!readProcessStat(process, stat) || stat.group != stat.foregroundGroup)
            return;
        const auto terminal = pathOf_.find(stat.terminal);
        if (terminal == pathOf_.end())
            return;
        const Holds holds = holdsTerminal(process, terminal->second);
        if (holds == Holds::No)
            return;
        Foreground& foreground = found_[terminal->second];
        foreground.session     = stat.session;
        foreground.group       = stat.group;
        foreground.programs.push_back(holds == Holds::Yes ? programName(process) : std::string());
        foreground.processes.push_back(std::atoi(pid.c_str()));
    }

    std::map<std::string, Foreground> foregroundPrograms(const std::vector<TerminalRead>& terminals) {
        ForegroundSearch search(terminals);
        search.goOn(std::numeric_limits<uint64_t>::max());
        return search.found();
    }

    int foregroundGroup(int session) {
        ProcessStat stat;
        return readProcessStat("/proc/" + std::to_string(session), stat) ? stat.foregroundGroup : 0;
    }

    bool runsInForeground(int process, const std::string& name) {
        const std::string path = "/proc/" + std::to_string(process);
        ProcessStat       stat;
        return readProcessStat(path, stat) && stat.group == stat.foregroundGroup && programName(path) == name;
    }

    bool hasTerminalInput(int process) {
        const std::string input = linkTarget("/proc/" + std::to_string(process) + "/fd/0");
        return input == "/dev/tty" || input.rfind("/dev/pts/", 0) == 0;
    }

    bool anyReadsKeysUnedited(const std::vector<TerminalRead>& terminals, std::time_t now, bool firstKey) {
        const auto isRecent  = [&](const TerminalRead& terminal) { return now - terminal.readAt < RecentReadSeconds; };
        const bool lookAtAll = firstKey || std::none_of(terminals.begin(), terminals.end(), isRecent);
        return std::any_of(terminals.begin(), terminals.end(), [&](const TerminalRead& terminal) {
            if (!lookAtAll && !isRecent(terminal))
                return false;
            const auto mode = terminalMode(terminal.path);
            return mode && readsKeysUnedited(*mode);
        });
    }

    namespace {
        template <typename IsReadHere>
        bool lineEditorsRead(const std::vector<TerminalRead>& recent, IsReadHere isReadHere) {
            if (recent.empty())
                return false;

            const auto programs         = foregroundPrograms(recent);
            bool       readByLineEditor = false;
            for (const auto& terminal : recent) {
                const auto found = programs.find(terminal.path);
                if (found == programs.end())
                    return false;
                const auto& names = found->second.programs;
                // The programs inside a multiplexer have terminals of their own.
                if (std::all_of(names.begin(), names.end(), isMultiplexer))
                    continue;
                if (!std::all_of(names.begin(), names.end(), [](const std::string& name) { return isShell(name) || isAgent(name); }))
                    return false;
                readByLineEditor = readByLineEditor || isReadHere(terminal);
            }
            return readByLineEditor;
        }
    } // namespace

    bool keysReachLineEditor(const std::vector<TerminalRead>& before, const std::vector<TerminalRead>& terminals, std::time_t now) {
        std::vector<TerminalRead> recent;
        std::copy_if(terminals.begin(), terminals.end(), std::back_inserter(recent), [&](const TerminalRead& terminal) { return now - terminal.readAt < RecentReadSeconds; });
        return lineEditorsRead(recent, [&](const TerminalRead& terminal) {
            const auto earlier = std::find_if(before.begin(), before.end(), [&](const TerminalRead& other) { return other.path == terminal.path; });
            return earlier == before.end() || earlier->readAt < terminal.readAt;
        });
    }

    bool onlyLineEditorsRead(const std::vector<TerminalRead>& terminals) {
        return lineEditorsRead(terminals, [](const TerminalRead& /*terminal*/) { return true; });
    }

} // namespace ngosen
