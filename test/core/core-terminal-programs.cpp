// SPDX-License-Identifier: GPL-3.0-or-later
#include "ngosen-clock.h"
#include "ngosen-terminal-programs.h"
#include "ngosen-terminal-read-watch.h"
#include "ngosen-typed-terminal.h"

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

        // Terminals seen to be read since the first key, whatever their read time says.
        const auto onlyLineEditors = [&](const std::vector<const Terminal*>& read) {
            std::vector<ngosen::TerminalRead> terminals;
            for (const auto* terminal : read)
                terminals.push_back(terminal->readAt(idle));
            return ngosen::onlyLineEditorsRead(terminals);
        };
        check(onlyLineEditors({&shell}), "read by a shell");
        check(onlyLineEditors({&multiplexer, &shell}), "read by a shell in a multiplexer");
        check(!onlyLineEditors({&shell, &editor}), "read by an editor too");
        check(!onlyLineEditors({}), "no terminal read");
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

    // A terminal whose keys the test reads itself.
    struct TypedTerminal {
        TypedTerminal() {
            char name[64]{};
            check(openpty(&master, &slave, name, nullptr, nullptr) == 0, "openpty");
            termios mode{};
            tcgetattr(slave, &mode);
            cfmakeraw(&mode);
            tcsetattr(slave, TCSANOW, &mode);
            terminal.path = name;
        }
        ~TypedTerminal() {
            close(slave);
            close(master);
        }
        TypedTerminal(const TypedTerminal&)            = delete;
        TypedTerminal& operator=(const TypedTerminal&) = delete;

        void           type() const {
            char key = 'a';
            check(write(master, &key, 1) == 1 && read(slave, &key, 1) == 1, "a key read");
        }
        int                  master = -1;
        int                  slave  = -1;
        ngosen::TerminalRead terminal;
    };

    void testReadsNoticed() {
        constexpr uint64_t Second = 1000000;
        // Other programs on this machine may read /dev/tty meanwhile.
        const TypedTerminal       own;
        ngosen::TerminalReadWatch watch(own.terminal.path);
        const TypedTerminal       shell;
        const TypedTerminal       editor;
        const auto                both  = std::vector<ngosen::TerminalRead>{shell.terminal, editor.terminal};
        const auto                paths = [&](const std::vector<ngosen::TerminalRead>& terminals, uint64_t nowUs) {
            const auto  read = watch.readLately(&both, terminals, nowUs);
            std::string text = read ? "" : "unsure";
            for (const auto& terminal : read.value_or(std::vector<ngosen::TerminalRead>()))
                text += terminal.path + " ";
            return text;
        };
        check(paths(both, Second) == "unsure", "nothing is known before the first key");
        editor.type();
        watch.restart(&both, both, Second);
        check(paths(both, Second).empty(), "a read before the first key does not count");
        shell.type();
        check(paths(both, Second) == shell.terminal.path + " ", "a read is noticed at once");
        check(watch.takeReads(Second) == std::set<std::string>{shell.terminal.path}, "a read is taken after another question");
        check(watch.takeReads(Second).empty(), "a read is taken once");
        editor.type();
        check(paths(both, Second * 2) == shell.terminal.path + " " + editor.terminal.path + " ", "both terminals read");
        watch.collect(Second * 5);
        shell.type();
        check(paths(both, Second * 9) == shell.terminal.path + " ", "a read long ago no longer counts");
        check(!watch.readLately(nullptr, both, Second * 9), "the reads tell nothing about a field typed in before");
        watch.restart(&both, both, Second * 9);
        check(paths(both, Second * 9).empty(), "another field starts over");

        auto withNew = both;
        {
            const TypedTerminal opened;
            withNew.push_back(opened.terminal);
            check(paths(withNew, Second * 9) == "unsure", "a terminal opened since may have been read");
            check(paths(withNew, Second * 10) == "unsure", "so it may a moment later");
            opened.type();
            check(paths(withNew, Second * 10) == opened.terminal.path + " ", "it is watched from then on");
        }
        {
            const TypedTerminal pane;
            auto                withPane = both;
            withPane.push_back(pane.terminal);
            check(watch.watchNew(withPane, Second * 10) && !watch.watchNew(withPane, Second * 10), "a terminal is new once");
            watch.takeReads(Second * 10);
            pane.type();
            check(watch.takeReads(Second * 10) == std::set<std::string>{pane.terminal.path}, "a terminal opened since is watched once found");
        }
        editor.type();
        shell.type();
        check(paths(both, Second * 60) == "unsure", "reads during a pause may be recent or old");
        shell.type();
        check(paths(both, Second * 61) == "unsure", "the editor may have been read just before");
        check(paths({shell.terminal}, Second * 61) == shell.terminal.path + " ", "the shell was read since");
        for (uint64_t second = 62; second < 75; ++second)
            watch.collect(Second * second);
        shell.type();
        check(paths(both, Second * 75) == shell.terminal.path + " ", "the editor was left alone for long enough");
        auto withClosed = both;
        withClosed.insert(withClosed.begin(), {"/dev/pts/closed", 0, 0});
        watch.restart(&both, withClosed, Second * 75);
        shell.type();
        check(paths(both, Second * 75) == shell.terminal.path + " ", "a terminal closed before it was watched is no matter");
        own.type();
        check(paths(both, Second * 75) == "unsure", "a read that does not tell its terminal");
        watch.restart(&both, both, Second * 75);

        const TypedTerminal reused;
        // Another program may have taken the number first.
        if (reused.terminal.path != withNew.back().path)
            return;
        check(paths(withNew, Second * 75) == "unsure", "a terminal in place of a closed one counts as new");
        reused.type();
        check(paths(withNew, Second * 75) == reused.terminal.path + " ", "it is watched in turn");
    }

    void testTypedTerminal() {
        using ngosen::TerminalUse;
        ngosen::TypedTerminal typed;
        // Each terminal has the session and the group of its number.
        std::map<std::string, ngosen::Foreground> now     = {{"shell", {1, 1, {"bash"}}}, {"agent", {2, 2, {"claude"}}},    {"other", {3, 3, {"codex"}}},
                                                             {"mux", {4, 4, {"tmux"}}},   {"vim", {5, 5, {"bash", "vim"}}}, {"locked", {6, 6, {""}}}};
        const auto                                groupOf = [&](int session) {
            for (const auto& [path, foreground] : now)
                if (foreground.session == session)
                    return foreground.group;
            return 0;
        };
        const auto read = [&](const std::set<std::string>& paths) {
            typed.noteReads(paths);
            return typed.use(groupOf);
        };
        {
            ngosen::TypedTerminal inside;
            inside.noteReads({"shell", "mux"});
            inside.setPrograms(now);
            check(inside.typedIn() == "shell", "a multiplexer found only after the key");
            ngosen::TypedTerminal copyMode;
            copyMode.noteReads({"mux"});
            copyMode.noteReads({"mux"});
            copyMode.noteReads({"shell", "mux"});
            copyMode.setPrograms(now);
            check(copyMode.typedIn() == "shell", "a multiplexer taken for the terminal typed in before it was found");
        }
        check(read({"shell"}) == TerminalUse::Unsure, "programs not looked at yet");
        typed.setPrograms(now);
        check(typed.use(groupOf) == TerminalUse::Shell, "one key read by one terminal");
        check(read({"agent"}) == TerminalUse::Agent, "the next key read by another one alone");
        check(read({"agent", "other"}) == TerminalUse::Agent, "read after two keys, among others");
        check(read({"other", "agent", "shell"}) == TerminalUse::Agent, "still the one read after each key");
        check(read({}) == TerminalUse::Unsure, "a key it did not read");
        check(read({"agent"}) == TerminalUse::Agent, "it reads again");
        check(read({"shell"}) == TerminalUse::Shell, "moved to a shell, first key");
        check(read({"shell", "other"}) == TerminalUse::Shell, "moved to a shell, second key");
        typed.forget();
        check(typed.use(groupOf) == TerminalUse::Unsure, "forgotten");
        check(read({"shell", "agent"}) == TerminalUse::Unsure, "two terminals at the first key");
        check(read({"shell", "agent"}) == TerminalUse::Unsure, "the same two at the second");
        check(read({"shell"}) == TerminalUse::Shell, "only one of them goes on");
        typed.forget();
        check(read({"shell", "mux"}) == TerminalUse::Shell && !typed.lastKeyStayedInMultiplexer(), "a multiplexer around it");
        check(read({"mux"}) == TerminalUse::Unsure && typed.lastKeyStayedInMultiplexer(), "a key the multiplexer kept");
        typed.forget();
        check(read({"vim"}) == TerminalUse::Unsure && read({"vim"}) == TerminalUse::Unsure, "an editor in a command substitution");
        typed.forget();
        check(read({"locked"}) == TerminalUse::Unsure, "a program that cannot be looked into");
        typed.forget();
        check(read({"shell"}) == TerminalUse::Shell && typed.knowsUse(groupOf), "back at the shell");
        typed.forgetUse();
        check(typed.use(groupOf) == TerminalUse::Unsure && !typed.knowsUse(groupOf), "a command may have started");

        typed.setPrograms(now);
        now["shell"] = {1, 10, {"claude"}};
        check(typed.use(groupOf) == TerminalUse::Unsure && !typed.knowsUse(groupOf), "a command started since");
        typed.setPrograms(now);
        check(typed.use(groupOf) == TerminalUse::Agent, "the command is looked at");
        now["shell"] = {1, 1, {"bash"}};
        check(typed.use(groupOf) == TerminalUse::Shell, "it ended, so its shell is back");
        now["shell"] = {7, 7, {"bash"}};
        check(!typed.knowsUse(groupOf), "another shell in a terminal of the same number");
    }

    void testForegroundGroup() {
        const Terminal shell({{"bash"}});
        const auto     read  = shell.readAt(Now);
        const auto     found = ngosen::foregroundPrograms({read});
        check(found.count(read.path) == 1, "the terminal is found");
        const auto& foreground = found.at(read.path);
        check(foreground.programs == std::vector<std::string>{"bash"} && foreground.group > 0, "its program and group");
        check(ngosen::foregroundGroup(foreground.session) == foreground.group, "the group is the one there now");
        check(ngosen::foregroundGroup(0) == 0, "no such session");
        ngosen::ForegroundSearch search({read});
        check(!search.goOn(0), "no time to look at any process");
        check(search.goOn(std::numeric_limits<uint64_t>::max()), "the search goes on to the end");
        check(search.found().count(read.path) == 1 && search.found().at(read.path).programs == foreground.programs, "and finds the same");
        check(foreground.processes.size() == 1 && ngosen::runsInForeground(foreground.processes.at(0), "bash"), "its process still runs there");
        check(!ngosen::runsInForeground(foreground.processes.at(0), "nvim"), "but not as another program");
        check(!ngosen::runsInForeground(0, "bash"), "no such process");
    }

    // As fzf does; which terminal the key came from is not told.
    void testReadThroughOwnTerminal() {
        int         master = -1;
        const pid_t reader = forkpty(&master, nullptr, nullptr, nullptr);
        if (reader == 0) {
            const int own = open("/dev/tty", O_RDWR);
            char      key = 0;
            _exit(write(own, "x", 1) == 1 && read(own, &key, 1) == 1 ? 0 : 1);
        }
        char ready = 0;
        check(read(master, &ready, 1) == 1, "the reader started");
        ngosen::TerminalReadWatch watch;
        watch.restart(nullptr, {}, 1);
        int status = 1;
        check(write(master, "\n", 1) == 1 && waitpid(reader, &status, 0) == reader && status == 0, "a key read through /dev/tty");
        check(!watch.readLately(nullptr, {}, 1).has_value(), "a read through /dev/tty leaves it unsure");
        close(master);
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
    testReadsNoticed();
    testTypedTerminal();
    testForegroundGroup();
    testReadThroughOwnTerminal();
    testListsOwnTerminals();
    fs::remove_all(programDir);
    if (failures == 0)
        std::cout << "core_terminal_programs: all checks passed\n";
    return failures == 0 ? 0 : 1;
}
