// SPDX-License-Identifier: GPL-3.0-or-later
#include "ngosen-terminal-programs.h"

#include <fcntl.h>
#include <pty.h>
#include <sys/prctl.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <termios.h>
#include <unistd.h>

#include <csignal>
#include <cstdlib>
#include <ctime>
#include <filesystem>
#include <iostream>
#include <string>
#include <vector>

namespace fs = std::filesystem;

namespace {
    constexpr std::time_t Now = 1'000'000;

    int                   failures = 0;
    fs::path              programDir;

    void                  check(bool ok, const std::string& what) {
        if (!ok) {
            std::cerr << "FAIL: " << what << '\n';
            ++failures;
        }
    }

    // One process in the foreground of a test terminal: a link to this test under another name.
    struct Program {
        std::string              executable;
        std::vector<std::string> arguments   = {};
        std::string              command     = {};
        bool                     hasTerminal = true;
        bool                     readable    = true;
    };

    // Runs under that name: tells it is ready, then waits to be killed.
    int holdTerminal() {
        if (const char* command = std::getenv("TEST_COMMAND"); command && *command)
            prctl(PR_SET_NAME, command);
        if (std::getenv("TEST_UNREADABLE"))
            prctl(PR_SET_DUMPABLE, 0);
        const int ready = std::atoi(std::getenv("TEST_READY_FD"));
        if (write(ready, "x", 1) != 1)
            return 1;
        close(ready);
        for (;;)
            pause();
    }

    void run(const Program& program, int ready) {
        setenv("TEST_READY_FD", std::to_string(ready).c_str(), 1);
        setenv("TEST_COMMAND", program.command.c_str(), 1);
        if (!program.readable)
            setenv("TEST_UNREADABLE", "1", 1);
        if (!program.hasTerminal) {
            const int null = open("/dev/null", O_RDWR);
            for (int fd = 0; fd < 3; ++fd)
                dup2(null, fd);
        }
        const std::string  path      = programDir / program.executable;
        std::vector<char*> arguments = {const_cast<char*>(path.c_str())};
        for (const auto& argument : program.arguments)
            arguments.push_back(const_cast<char*>(argument.c_str()));
        arguments.push_back(nullptr);
        execv(path.c_str(), arguments.data());
        _exit(127);
    }

    // A terminal whose foreground group is the given programs, the first one leading it.
    class Terminal {
      public:
        explicit Terminal(const std::vector<Program>& programs) {
            int ready[2];
            if (pipe(ready) != 0) {
                check(false, "pipe");
                return;
            }
            char name[64]{};
            leader_ = forkpty(&master_, name, nullptr, nullptr);
            if (leader_ == 0) {
                close(ready[0]);
                for (size_t i = 1; i < programs.size(); ++i) {
                    if (fork() == 0)
                        run(programs[i], ready[1]);
                }
                run(programs.front(), ready[1]);
            }
            close(ready[1]);
            size_t started = 0;
            for (char byte = 0; read(ready[0], &byte, 1) == 1;)
                ++started;
            close(ready[0]);
            check(leader_ > 0 && started == programs.size(), "test programs started");
            path_ = name;
            struct stat st{};
            stat(name, &st);
            device_ = st.st_rdev;
        }
        ~Terminal() {
            if (leader_ <= 0)
                return;
            kill(-leader_, SIGKILL);
            waitpid(leader_, nullptr, 0);
            close(master_);
        }
        Terminal(const Terminal&)            = delete;
        Terminal& operator=(const Terminal&) = delete;

        void      setMode(tcflag_t lflag, tcflag_t iflag) const {
            termios mode{};
            tcgetattr(master_, &mode);
            mode.c_lflag = lflag;
            mode.c_iflag = iflag;
            tcsetattr(master_, TCSANOW, &mode);
        }

        ngosen::TerminalRead readAt(std::time_t time) const {
            return {path_, device_, time};
        }

      private:
        pid_t       leader_ = -1;
        int         master_ = -1;
        dev_t       device_ = 0;
        std::string path_;
    };

    bool keysReachLineEditorIn(const std::vector<Program>& programs) {
        const Terminal terminal(programs);
        return ngosen::keysReachLineEditor({terminal.readAt(Now - 60)}, {terminal.readAt(Now)}, Now);
    }

    void testPrograms() {
        check(keysReachLineEditorIn({{"bash"}}), "shell prompt");
        check(keysReachLineEditorIn({{"bash", {"--posix", "--rcfile", "integration.bash", "-i"}}}), "shell started by a terminal");
        check(keysReachLineEditorIn({{"claude/versions/2.1.358"}}), "agent named after its version");
        check(keysReachLineEditorIn({{"codex", {}, " "}}), "agent that renames its process");
        check(keysReachLineEditorIn({{"node", {"--no-warnings", "/usr/bin/gemini"}}}), "agent run by an interpreter");
        check(keysReachLineEditorIn({{"claude/versions/2.1.358"}, {"node", {"server.js"}, "", false}}), "agent with helpers away from the terminal");

        check(!keysReachLineEditorIn({{"vim"}}), "editor");
        check(!keysReachLineEditorIn({{"less"}}), "unknown program");
        check(!keysReachLineEditorIn({{"node", {"repl.js"}}}), "unknown script");
        check(!keysReachLineEditorIn({{"node"}}), "interpreter without a script");
        check(!keysReachLineEditorIn({{"dash"}}), "shell without a line editor");
        check(!keysReachLineEditorIn({{"bash", {"./edit.sh"}}}), "shell script");
        check(!keysReachLineEditorIn({{"bash", {"-lc", "read -n 1"}}}), "shell running a command");
        check(!keysReachLineEditorIn({{"bash", {"./edit.sh"}}, {"vim"}}), "editor started by a script");
        check(!keysReachLineEditorIn({{"bash"}, {"vim"}}), "editor in a command substitution");
        check(!keysReachLineEditorIn({{"claude/versions/2.1.358"}, {"vim"}}), "editor started by an agent");
        check(!keysReachLineEditorIn({{"bash"}, {"bash", {}, "", true, false}}), "program that cannot be looked into");
        check(!keysReachLineEditorIn({{"tmux"}}), "multiplexer whose inner terminal is not seen");
    }

    void testSeveralTerminals() {
        const Terminal shell({{"bash"}});
        const Terminal editor({{"vim"}});
        const Terminal multiplexer({{"tmux", {}, "tmux: client"}});
        const auto     reach = [&](const std::vector<ngosen::TerminalRead>& before, const std::vector<ngosen::TerminalRead>& now) {
            return ngosen::keysReachLineEditor(before, now, Now);
        };
        const auto idle = Now - 60;

        check(!reach({}, {}), "no terminal");
        check(!reach({shell.readAt(idle)}, {shell.readAt(idle)}), "no terminal read recently");
        check(reach({shell.readAt(idle), editor.readAt(idle)}, {shell.readAt(Now), editor.readAt(idle)}), "editor left alone");
        check(!reach({shell.readAt(idle), editor.readAt(idle)}, {shell.readAt(Now), editor.readAt(Now)}), "editor read recently too");
        check(!reach({shell.readAt(idle), editor.readAt(Now - 13)}, {shell.readAt(Now), editor.readAt(Now - 13)}), "editor within a step of the read time");
        check(!reach({shell.readAt(Now - 3)}, {shell.readAt(Now - 3)}), "shell only read before this field");
        check(reach({multiplexer.readAt(idle), shell.readAt(idle)}, {multiplexer.readAt(Now), shell.readAt(Now)}), "shell in a multiplexer");
        check(!reach({multiplexer.readAt(idle), editor.readAt(idle)}, {multiplexer.readAt(Now), editor.readAt(Now)}), "editor in a multiplexer");
        check(!reach({}, {{"/dev/pts/none", 0, Now}}), "terminal without a program");
    }

    void testKeysReadUnedited() {
        const Terminal terminal({{"bash"}});
        const Terminal other({{"bash"}});
        other.setMode(0, 0);
        const auto unedited = [&](std::time_t readAt, std::time_t otherReadAt, bool firstKey) {
            return ngosen::anyReadsKeysUnedited({terminal.readAt(readAt), other.readAt(otherReadAt)}, Now, firstKey);
        };
        const auto idle = Now - 60;
        terminal.setMode(0, ICRNL);
        check(unedited(Now, idle, false), "a silent read of single keys");
        check(!unedited(idle, Now, false), "a pager left alone while typing elsewhere");
        check(unedited(idle, idle, false), "a silent read that waited long for its key");
        check(unedited(idle, Now, true), "a silent read just switched to");
        terminal.setMode(0, 0);
        check(!unedited(Now, idle, true), "a prompt");
    }

    void testListsOwnTerminals() {
        const Terminal shell({{"bash"}});
        const auto     path  = shell.readAt(0).path;
        bool           found = false;
        for (const auto& terminal : ngosen::userTerminals())
            found = found || (terminal.path == path && terminal.device == shell.readAt(0).device && terminal.readAt > 0);
        check(found, "a new terminal is listed");
    }
} // namespace

int main() {
    if (std::getenv("TEST_READY_FD"))
        return holdTerminal();

    const fs::path self = fs::read_symlink("/proc/self/exe");
    // Next to the test, since /tmp may forbid running programs.
    std::string directory = (self.parent_path() / "ngosen-programs-XXXXXX").string();
    if (!mkdtemp(directory.data())) {
        std::cerr << "mkdtemp failed\n";
        return 1;
    }
    programDir = directory;
    fs::create_directories(programDir / "claude/versions");
    for (const char* name : {"bash", "dash", "codex", "node", "vim", "less", "tmux", "claude/versions/2.1.358"})
        fs::create_hard_link(self, programDir / name);

    testPrograms();
    testSeveralTerminals();
    testKeysReadUnedited();
    testListsOwnTerminals();
    fs::remove_all(programDir);
    if (failures == 0)
        std::cout << "core_terminal_programs: all checks passed\n";
    return failures == 0 ? 0 : 1;
}
