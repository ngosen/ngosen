// SPDX-License-Identifier: GPL-3.0-or-later
#include "ngosen-kwin-clicks.h"
#include "test-input-context.h"

#include <iostream>
#include <map>

namespace {
    using namespace fcitx::dbus;

    // Answers what the watcher asks KWin, and calls it as the effect does.
    class FakeKWin {
      public:
        std::vector<std::string>           effects{"ngosen_click_watch", "ngosen_click_tell"};
        std::map<std::string, std::string> devices{{"event1", ""}, {"event2", ""}}; // the kind each one is, if it matters

        FakeKWin(TestInstance& test, std::string watcher) : test_(test), watcher_(std::move(watcher)), bus_(BusType::Session) {
            bus_.attachEventLoop(&test.instance.eventLoop());
            objects_.push_back(bus_.addObject("/Effects", [this](Message& call) { return reply(call, "as", effects); }));
            objects_.push_back(bus_.addObject("/org/kde/KWin/InputDevice", [this](Message& call) {
                std::vector<std::string> names;
                for (const auto& [name, kind] : devices)
                    names.push_back(name);
                return reply(call, "as", names);
            }));
            for (const std::string name : {"event1", "event2", "event3"})
                objects_.push_back(bus_.addObject("/org/kde/KWin/InputDevice/" + name, [this, name](Message& call) {
                    std::string interface, property;
                    call >> interface >> property;
                    return devices[name] != "silent" && reply(call, "b", devices[name] == property);
                }));
        }

        bool start() {
            const bool owned = bus_.requestName("org.kde.KWin", fcitx::Flags<RequestNameFlag>{});
            settle();
            return owned;
        }

        void stop() {
            bus_.releaseName("org.kde.KWin");
            settle();
        }

        void press() {
            pressFrom(bus_);
        }

        void pressFrom(Bus& caller) {
            auto call = caller.createMethodCall("io.github.ngosen.Clicks", "/clicks", "io.github.ngosen.Clicks", "Pressed");
            pending_  = call.callAsync(1000000, [](Message&) { return true; });
            settle();
        }

        void plug(const std::string& name, const std::string& kind) {
            devices[name] = kind;
            tellDevice("deviceAdded", name);
        }

        void unplug(const std::string& name) {
            devices.erase(name);
            tellDevice("deviceRemoved", name);
        }

        // Each ping goes behind the messages already sent both ways, so a few let every question and answer through.
        void settle() {
            for (int i = 0; i < 10; ++i) {
                bool answered = false;
                auto ping     = bus_.createMethodCall(watcher_.c_str(), "/clicks", "org.freedesktop.DBus.Peer", "Ping");
                auto call     = ping.callAsync(5000000, [&answered](Message&) { return answered = true; });
                for (int waited = 0; !answered && waited < 1000; ++waited)
                    pumpEventLoop(test_.instance, 5);
            }
        }

      private:
        template <typename T>
        static bool reply(Message& call, const char* signature, const T& value) {
            auto message = call.createReply();
            message << Container(Container::Type::Variant, Signature(signature)) << value << ContainerEnd();
            return message.send();
        }

        void tellDevice(const char* signal, const std::string& name) {
            auto message = bus_.createSignal("/org/kde/KWin/InputDevice", "org.kde.KWin.InputDeviceManager", signal);
            message << name;
            message.send();
            settle();
        }

        TestInstance&                      test_;
        std::string                        watcher_;
        Bus                                bus_;
        std::vector<std::unique_ptr<Slot>> objects_;
        std::unique_ptr<Slot>              pending_;
    };

    bool check(const char* what, bool actual, bool expected) {
        if (actual != expected)
            std::cerr << what << ": clicks counted as " << (actual ? "" : "un") << "seen\n";
        return actual == expected;
    }
} // namespace

int main() {
    configureTestPaths("fcitx5-ngosen-kwin-clicks");
    TestInstance test;
    Bus          bus(BusType::Session);
    bus.attachEventLoop(&test.instance.eventLoop());
    FakeKWin   kwin(test, bus.uniqueName());
    bool       ok      = true;
    const auto watched = [&](const char* what, bool expected, const auto& setUp) {
        int                      presses = 0;
        ngosen::KWinClickWatcher watcher(&bus, [&presses] { ++presses; });
        if (!kwin.start()) {
            std::cerr << "Could not own KWin's name\n";
            ok = false;
            return;
        }
        watcher.watchClicks();
        kwin.settle();
        setUp(watcher, presses);
        ok = check(what, watcher.tellsClicks(), expected) && ok;
        kwin.stop();
        ok = check("after KWin quit", watcher.tellsClicks(), false) && ok;
    };

    watched("before the first press", false, [](auto&, int&) {});
    watched("after a press", true, [&](auto&, int& presses) {
        kwin.press();
        if (presses != 1) {
            std::cerr << "Told of " << presses << " presses instead of 1\n";
            ok = false;
        }
    });
    watched("after a press told by another program", false, [&](auto&, int& presses) {
        kwin.pressFrom(bus);
        if (presses != 0) {
            std::cerr << "Told of a press by another program\n";
            ok = false;
        }
    });
    watched("in a restarted KWin", false, [&](auto& watcher, int&) {
        kwin.press();
        kwin.stop();
        kwin.start();
        watcher.watchClicks();
        kwin.settle();
    });

    kwin.effects = {"ngosen_click_tell"};
    watched("with one effect off", false, [&](auto&, int&) { kwin.press(); });
    kwin.effects = {"ngosen_click_watch", "ngosen_click_tell"};

    for (const char* kind : {"touch", "tabletTool", "silent"}) {
        kwin.devices["event2"] = kind;
        watched(kind, false, [&](auto&, int&) { kwin.press(); });
    }
    kwin.devices["event2"] = "";
    watched("with a touch screen plugged in later", false, [&](auto&, int&) {
        kwin.press();
        kwin.plug("event3", "touch");
    });
    watched("with that touch screen gone again", true, [&](auto&, int&) {
        kwin.press();
        kwin.unplug("event3");
    });
    return ok ? 0 : 1;
}
