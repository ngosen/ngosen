// SPDX-License-Identifier: GPL-3.0-or-later
/**
 * @file files.cpp
 * @brief Unit test: saving a settings file never leaves it cut short when the write fails.
 */

#include "ngosen-files.h"

#include <csignal>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <sstream>
#include <string>

#include <sys/resource.h>
#include <sys/wait.h>
#include <unistd.h>

namespace {

    int  failures = 0;

    void check(const std::string& step, bool ok) {
        if (!ok) {
            std::cerr << "FAIL: " << step << '\n';
            ++failures;
        }
    }

    std::string read(const std::filesystem::path& path) {
        std::ifstream      in(path);
        std::ostringstream text;
        text << in.rdbuf();
        return text.str();
    }

    void write(const std::filesystem::path& path, const std::string& text) {
        std::ofstream(path) << text;
    }

    void testReplaces(const std::filesystem::path& dir) {
        const auto path = dir / "rules.conf";
        write(path, "old=2\n");
        check("a save returns true", ngosen::replaceFile(path, "firefox=5\n"));
        check("a save writes the new text", read(path) == "firefox=5\n");
        check("a save leaves no temporary file", !std::filesystem::exists(dir / "rules.conf.ngosen-tmp"));
    }

    // A full disk or a killed process stops the write partway; the file size limit does the same.
    void testFailedWriteKeepsOldFile(const std::filesystem::path& dir) {
        const auto        path = dir / "cut.conf";
        const std::string old  = "code=0\nfirefox=5\nkonsole=0\n";
        write(path, old);
        const pid_t child = fork();
        if (child == 0) {
            std::signal(SIGXFSZ, SIG_IGN);
            const rlimit limit{8, 8};
            setrlimit(RLIMIT_FSIZE, &limit);
            _exit(ngosen::replaceFile(path, std::string(4096, 'x')) ? 1 : 0);
        }
        int status = 0;
        waitpid(child, &status, 0);
        check("a failed save says so", WIFEXITED(status) && WEXITSTATUS(status) == 0);
        check("a failed save keeps the old file", read(path) == old);
        check("a failed save leaves no temporary file", !std::filesystem::exists(dir / "cut.conf.ngosen-tmp"));
    }

    void testSymlink(const std::filesystem::path& dir) {
        std::filesystem::create_directories(dir / "dotfiles");
        const auto real = dir / "dotfiles" / "rules.conf";
        const auto link = dir / "linked.conf";
        write(real, "old=2\n");
        std::filesystem::create_symlink(real, link);
        check("a save through a link returns true", ngosen::replaceFile(link, "firefox=5\n"));
        check("the link stays a link", std::filesystem::is_symlink(link));
        check("the linked file gets the text", read(real) == "firefox=5\n");
    }

} // namespace

int main() {
    char       pattern[] = "/tmp/ngosen-files-XXXXXX";
    const auto dir       = std::filesystem::path(mkdtemp(pattern));
    testReplaces(dir);
    testFailedWriteKeepsOldFile(dir);
    testSymlink(dir);
    std::filesystem::remove_all(dir);
    if (failures == 0)
        std::cout << "PASS\n";
    return failures == 0 ? 0 : 1;
}
