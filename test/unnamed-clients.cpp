// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: GPL-3.0-or-later
//
// Ghostty tells fcitx5 no program name. It is known by the process its focus and key requests come from;
// other unnamed apps stay unnamed, since a name decides how text is erased. Copies of this program stand
// in for the apps.
#include "ngosen-fcitx-host.h"
#include "ngosen-unnamed-clients.h"
#include "test-input-context.h"

#include <fcitx-utils/dbus/bus.h>

#include <filesystem>
#include <iostream>
#include <string>
#include <sys/wait.h>
#include <unistd.h>

namespace {
    using namespace fcitx::dbus;
    constexpr const char* Service   = "org.ngosen.Test";
    constexpr const char* Path      = "/field";
    constexpr const char* Interface = "org.fcitx.Fcitx.InputContext1";

    int                   failures = 0;

    void                  check(const std::string& what, const std::string& expected, const std::string& actual) {
        if (expected != actual) {
            std::cerr << "FAIL: " << what << "\n  expected: " << expected << "\n  got: " << actual << '\n';
            ++failures;
        }
    }

    int runClient(const char* member) {
        Bus  bus(BusType::Session);
        auto call = bus.createMethodCall(Service, Path, Interface, member);
        return call.call(5000000).isError() ? 1 : 0;
    }

    // Starts this program under another name and runs the loop until it is done.
    void requestFrom(TestInstance& test, const std::filesystem::path& program, const char* member) {
        const pid_t child = fork();
        if (child == 0) {
            execl(program.c_str(), program.c_str(), "--client", member, nullptr);
            _exit(127);
        }
        int status = -1;
        for (int i = 0; i < 500 && waitpid(child, &status, WNOHANG) == 0; ++i)
            pumpEventLoop(test.instance, 10);
        check(program.filename().string() + " " + member + " is answered", "0", std::to_string(status));
    }
} // namespace

int main(int argc, char** argv) {
    if (argc == 3 && std::string(argv[1]) == "--client")
        return runClient(argv[2]);

    check("Ghostty from a package", "com.mitchellh.ghostty", ngosen::appIdOfExecutable("/usr/bin/ghostty"));
    check("Ghostty from a snap", "com.mitchellh.ghostty", ngosen::appIdOfExecutable("/snap/ghostty/1016/bin/ghostty"));
    check("Ghostty upgraded while it runs", "com.mitchellh.ghostty", ngosen::appIdOfExecutable("/usr/bin/ghostty (deleted)"));
    check("another app", "", ngosen::appIdOfExecutable("/usr/bin/gedit"));
    check("an unreadable process", "", ngosen::appIdOfExecutable(""));

    const char* testName = "fcitx5-ngosen-unnamed-clients";
    configureTestPaths(testName);
    const auto   root = std::filesystem::temp_directory_path() / testName;
    const auto   self = std::filesystem::read_symlink("/proc/self/exe");
    TestInstance test;
    Bus          bus(BusType::Session);
    bus.attachEventLoop(&test.instance.eventLoop());
    if (!bus.requestName(Service, fcitx::Flags<RequestNameFlag>{}))
        return 1;
    ngosen::UnnamedClients clients;
    clients.watch(&bus);
    TestInputContext *asking = nullptr, *alsoAsking = nullptr;
    auto              object = bus.addObject(Path, [&](Message& call) {
        if (asking)
            clients.identify(asking);
        if (alsoAsking)
            clients.identify(alsoAsking);
        call.createReply().send();
        return true;
    });

    std::filesystem::copy_file(self, root / "ghostty");
    const auto nameAfter = [&](const char* program, const char* member, const std::string& reported, const char* frontend) {
        const auto copy = root / program;
        std::filesystem::copy_file(self, copy, std::filesystem::copy_options::overwrite_existing);
        TestInputContext context(&test.instance, reported, frontend);
        asking = &context;
        requestFrom(test, copy, member);
        const std::string name = ngosen::FcitxHost(&context, &test.instance, nullptr, nullptr, nullptr, false, nullptr, {}, &clients.names()).field().program;
        clients.forget(&context);
        check("a closed field is forgotten", "0", std::to_string(clients.names().size()));
        return name;
    };
    TestInputContext named(&test.instance, "kate", "dbus"), viaPortal(&test.instance, "", "dbus");
    asking     = &named;
    alsoAsking = &viaPortal;
    requestFrom(test, root / "ghostty", "FocusIn");
    check("a request names one field only", "0", std::to_string(clients.names().count(&viaPortal)));
    asking = alsoAsking = nullptr;
    TestInputContext retried(&test.instance, "", "dbus");
    requestFrom(test, root / "ghostty", "FocusIn");
    check("a client that is gone names nothing", "false", clients.identify(&retried) ? "true" : "false");
    asking = &retried;
    requestFrom(test, root / "ghostty", "FocusIn");
    check("a failed lookup is tried again", "1", std::to_string(clients.names().count(&retried)));
    clients.forget(&retried);
    check("Ghostty takes focus", "com.mitchellh.ghostty", nameAfter("ghostty", "FocusIn", "", "dbus"));
    check("Ghostty sends a key", "com.mitchellh.ghostty", nameAfter("ghostty", "ProcessKeyEvent", "", "dbus"));
    check("other requests name nothing", "", nameAfter("ghostty", "SetCursorRect", "", "dbus"));
    check("another unnamed app", "", nameAfter("gedit", "FocusIn", "", "dbus"));
    check("a reported name stays", "kate", nameAfter("ghostty", "FocusIn", "kate", "dbus"));
    check("other frontends are left alone", "", nameAfter("ghostty", "FocusIn", "", "ibus"));

    if (failures == 0)
        std::cout << "PASS\n";
    return failures == 0 ? 0 : 1;
}
