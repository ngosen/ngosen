// SPDX-License-Identifier: GPL-3.0-or-later
#include "ngosen-app-quirks.h"
#include "ngosen-engine.h"
#include "ngosen-state.h"
#include "ngosen-fcitx-host.h"
#include "ngosen-gnome-shell.h"
#include "test-input-context.h"

#if __has_include(<fcitx-utils/dbus/variant.h>)
#include <fcitx-utils/dbus/variant.h>
#define NGOSEN_READS_GNOME_EXTENSION
#endif

namespace {
    using namespace fcitx::dbus;
    constexpr const char* Shell  = "org.gnome.Shell";
    constexpr const char* Portal = "org.freedesktop.impl.portal.desktop.gnome";
    constexpr const char* Path   = "/org/gnome/Shell/Introspect";

    void                  replyWithApp(Message& call, const std::string& app) {
        auto               reply = call.createReply();
        const ContainerEnd end;
        reply << Container(Container::Type::Array, Signature("{sa{sv}}"));
        reply << Container(Container::Type::DictEntry, Signature("sa{sv}")) << app << Container(Container::Type::Array, Signature("{sv}"));
        reply << Container(Container::Type::DictEntry, Signature("sv")) << std::string("sandboxed-app-id");
        reply << Container(Container::Type::Variant, Signature("s")) << std::string("other") << end << end;
        reply << Container(Container::Type::DictEntry, Signature("sv")) << std::string("active-on-seats");
        reply << Container(Container::Type::Variant, Signature("as")) << std::vector<std::string>{"seat0"} << end << end;
        reply << end << end << end;
        reply.send();
    }

    bool checkFirstEdit(TestInstance& test, fcitx::NgoSenEngine& engine, const std::string& focused, const std::string& keys, const std::string& expected) {
        TestInputContext context(&test.instance, "", "ibus");
        context.setCapabilityFlags(fcitx::CapabilityFlags{fcitx::CapabilityFlag::SurroundingText, fcitx::CapabilityFlag::Preedit});
        context.focusIn();
        ngosen::TypingState state(&engine, std::make_unique<ngosen::FcitxHost>(&context, &test.instance, nullptr, &focused));
        state.activate(ngosen::Mode::Sen, true);
        std::string text;
        for (char c : keys) {
            fcitx::KeyEvent       event(&context, fcitx::Key(static_cast<fcitx::KeySym>(c)), false);
            ngosen::FcitxKeyPress key(event);
            state.keyEvent(key);
            if (!key.accepted()) {
                text += c;
                context.surroundingText().setText(text, text.size(), text.size());
                state.surroundingUpdated();
            }
        }
        // Chrome's Ask Gemini panel stops reporting text at the first replacement.
        context.surroundingText().invalidate();
        state.surroundingUpdated();
        pumpEventLoop(test.instance, 100);
        if (!context.deletes().empty() || context.sent() != std::vector<std::string>{"[BackSpace]", "[BackSpace up]", expected}) {
            std::cerr << "Expected a backspace then " << expected << " after " << keys << '\n';
            return false;
        }
        return true;
    }

#ifdef NGOSEN_READS_GNOME_EXTENSION
    // Presses count as seen only once an extension has taken the request to watch them, touches included.
    bool checkClicksTold(TestInstance& test, Bus& shell, Bus& bus) {
        auto& loop = test.instance.eventLoop();
        enum class Extension {
            NoClicks,
            NoTouches,
            Both
        } running{};
        auto extensions = shell.addObject("/org/gnome/Shell", [](Message& call) {
            if (call.member() != "GetExtensionInfo")
                return false;
            auto reply = call.createReply();
            reply << std::vector<DictEntry<std::string, Variant>>{{"state", Variant(1.0)}};
            return reply.send();
        });
        auto extension  = shell.addObject("/io/github/ngosen/AppName", [&running](Message& call) {
            if (call.member() != "WatchClicks")
                return false;
            if (running == Extension::NoClicks)
                return call.createError("org.freedesktop.DBus.Error.UnknownMethod", "old extension").send();
            auto reply = call.createReply();
            if (running == Extension::Both)
                reply << true;
            return reply.send();
        });
        for (const auto version : {Extension::NoClicks, Extension::NoTouches, Extension::Both}) {
            running                         = version;
            const bool                takes = version == Extension::Both;
            ngosen::GnomeShellWatcher watcher(&bus, loop, false, [](const std::string&) {}, [](uint64_t) {}, [](bool) {});
            pumpEventLoop(test.instance, 100);
            const bool before = watcher.tellsClicks();
            watcher.watchClicks();
            pumpEventLoop(test.instance, 100);
            if (before || watcher.tellsClicks() != takes) {
                std::cerr << "Clicks counted as " << (watcher.tellsClicks() ? "" : "un") << "seen with " << (takes ? "a new" : "an old") << " extension\n";
                return false;
            }
        }
        return true;
    }
#endif
} // namespace

int main(int argc, char** argv) {
    // Only claim the two service names on the private bus started by CTest.
    if (argc != 2 || std::string(argv[1]) != "--private-bus")
        return 1;
    configureTestPaths("fcitx5-ngosen-gnome-portal");
    TestInstance test;
    auto&        loop = test.instance.eventLoop();
    Bus          shell(BusType::Session), portal(BusType::Session), bus(BusType::Session);
    for (auto* connection : {&shell, &portal, &bus})
        connection->attachEventLoop(&loop);
    if (!shell.requestName(Shell, fcitx::Flags<RequestNameFlag>{}) || !portal.requestName(Portal, fcitx::Flags<RequestNameFlag>{}))
        return 1;
    std::string               app    = "google-chrome.desktop";
    auto                      object = shell.addObject(Path, [&](Message& call) {
        replyWithApp(call, app);
        return true;
    });
    std::string               focused;
    ngosen::GnomeShellWatcher watcher(&bus, loop, true, [&](const std::string& name) { focused = name; }, [](uint64_t) {}, [](bool) {});
    auto                      update = [&] {
        for (int i = 0; i < 50 && focused != app; ++i) {
            auto call    = portal.createMethodCall(Shell, Path, "org.gnome.Shell.Introspect", "GetRunningApplications");
            auto pending = call.callAsync(1000000, [](Message&) { return true; });
            pumpEventLoop(test.instance, 10);
        }
        return watcher.portalAnswered() && focused == app;
    };
    TestInputContext  context(&test.instance, "", "ibus");
    ngosen::FcitxHost host(&context, &test.instance, nullptr, &focused);
    if (!update()) {
        std::cerr << "No Chrome name from the portal\n";
        return 1;
    }
    fcitx::NgoSenEngine engine(&test.instance);
    if (!checkFirstEdit(test, engine, focused, "aa", "â") || !checkFirstEdit(test, engine, focused, "go go dd", "đ") || !checkFirstEdit(test, engine, focused, "as", "á"))
        return 1;
    context.setCapabilityFlags(fcitx::CapabilityFlag::Url);
    if (ngosen::pageMayKeepOwnText(host.field())) {
        std::cerr << "Address bar treated as a page\n";
        return 1;
    }
    context.setCapabilityFlags(fcitx::CapabilityFlags{});
    app = "org.gnome.TextEditor.desktop";
    if (!update() || ngosen::pageMayKeepOwnText(host.field())) {
        std::cerr << "New app kept Chrome's first backspace\n";
        return 1;
    }
#ifdef NGOSEN_READS_GNOME_EXTENSION
    if (!checkClicksTold(test, shell, bus))
        return 1;
#endif
    return 0;
}
