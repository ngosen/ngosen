// SPDX-License-Identifier: GPL-3.0-or-later
/**
 * @file files.cpp
 * @brief Unit test: saving a settings file never leaves it cut short when the write fails.
 */

#include "ngosen-files.h"

#include <csignal>
#include <cstdlib>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <sstream>
#include <string>

#include <sys/resource.h>
#include <sys/stat.h>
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

    bool noTemporaryFiles(const std::filesystem::path& dir) {
        for (const auto& entry : std::filesystem::recursive_directory_iterator(dir)) {
            if (entry.path().filename().string().find(".ngosen-") != std::string::npos)
                return false;
        }
        return true;
    }

    void testReplaces(const std::filesystem::path& dir) {
        const auto path = dir / "rules.conf";
        write(path, "old=2\n");
        chmod(path.c_str(), 0600);
        check("a save returns true", ngosen::replaceFile(path, "firefox=5\n"));
        check("a save writes the new text", read(path) == "firefox=5\n");
        struct stat saved{};
        check("a save keeps the file's permissions", stat(path.c_str(), &saved) == 0 && (saved.st_mode & 0777) == 0600);
        check("a new file is made", ngosen::replaceFile(dir / "new" / "apps.conf", "code\n") && read(dir / "new" / "apps.conf") == "code\n");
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
            if (setrlimit(RLIMIT_FSIZE, &limit) != 0)
                _exit(2);
            _exit(ngosen::replaceFile(path, std::string(4096, 'x')) ? 1 : 0);
        }
        int status = -1;
        check("the writer runs", child > 0 && waitpid(child, &status, 0) == child);
        check("a failed save says so", WIFEXITED(status) && WEXITSTATUS(status) == 0);
        check("a failed save keeps the old file", read(path) == old);
    }

    void testRenameFails(const std::filesystem::path& dir) {
        std::filesystem::create_directories(dir / "taken" / "inside");
        check("a save that cannot take the name says so", !ngosen::replaceFile(dir / "taken", "x\n"));
    }

    void testReadOnly(const std::filesystem::path& dir) {
        const auto path = dir / "locked.conf";
        write(path, "old=2\n");
        chmod(path.c_str(), 0444);
        // Root may write anything, so there is nothing to check.
        if (geteuid() != 0)
            check("a read-only file is not replaced", !ngosen::replaceFile(path, "firefox=5\n") && read(path) == "old=2\n");
    }

    void testSymlinks(const std::filesystem::path& dir) {
        std::filesystem::create_directories(dir / "dotfiles");
        const auto real = dir / "dotfiles" / "rules.conf";
        const auto link = dir / "linked.conf";
        write(real, "old=2\n");
        std::filesystem::create_symlink(real, link);
        check("a save through a link returns true", ngosen::replaceFile(link, "firefox=5\n"));
        check("the link stays a link", std::filesystem::is_symlink(link));
        check("the linked file gets the text", read(real) == "firefox=5\n");

        const auto dangling = dir / "dangling.conf";
        std::filesystem::create_symlink("dotfiles/later.conf", dangling);
        check("a save through a link to a file not made yet", ngosen::replaceFile(dangling, "code\n"));
        check("that link stays a link", std::filesystem::is_symlink(dangling));
        check("the file it names is made", read(dir / "dotfiles" / "later.conf") == "code\n");
    }

} // namespace

int main() {
    char       pattern[] = "/tmp/ngosen-files-XXXXXX";
    const auto dir       = std::filesystem::path(mkdtemp(pattern));
    testReplaces(dir);
    testFailedWriteKeepsOldFile(dir);
    testRenameFails(dir);
    testReadOnly(dir);
    testSymlinks(dir);
    check("no temporary file is left", noTemporaryFiles(dir));
    std::filesystem::remove_all(dir);
    if (failures == 0)
        std::cout << "PASS\n";
    return failures == 0 ? 0 : 1;
}
