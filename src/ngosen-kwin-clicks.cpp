/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
#include "ngosen-kwin-clicks.h"

#include "ngosen-clock.h"
#include "ngosen-log.h"

#include <fcitx-utils/dbus/matchrule.h>
#include <fcitx-utils/dbus/message.h>

#include <algorithm>
#include <utility>

namespace ngosen {

    namespace {
        using fcitx::dbus::Container;
        using fcitx::dbus::ContainerEnd;
        using fcitx::dbus::Message;
        using fcitx::dbus::Signature;

        constexpr const char* KWinService      = "org.kde.KWin";
        constexpr const char* DevicesPath      = "/org/kde/KWin/InputDevice";
        constexpr const char* DevicesInterface = "org.kde.KWin.InputDeviceManager";
        constexpr const char* ClicksName       = "io.github.ngosen.Clicks";
        constexpr uint64_t    ReplyTimeoutUs   = 2000000;

        Message               getProperty(fcitx::dbus::Bus* bus, const std::string& path, const std::string& interface, const std::string& name) {
            auto call = bus->createMethodCall(KWinService, path.c_str(), "org.freedesktop.DBus.Properties", "Get");
            call << interface << name;
            return call;
        }

        template <typename T>
        bool readVariant(Message& reply, const char* signature, T& value) {
            return !reply.isError() && (reply >> Container(Container::Type::Variant, Signature(signature)) >> value >> ContainerEnd());
        }

        bool contains(const std::vector<std::string>& names, const char* name) {
            return std::find(names.begin(), names.end(), name) != names.end();
        }
    } // namespace

    KWinClickWatcher::KWinClickWatcher(fcitx::dbus::Bus* bus, std::function<void()> onPointerPressed) :
        bus_(bus), watcher_(*bus), on_pointer_pressed_(std::move(onPointerPressed)) {
        press_object_ = bus_->addObject("/clicks", [this](Message& call) {
            if (call.interface() != ClicksName || call.member() != "Pressed")
                return false;
            if (kwin_owner_.empty() || call.sender() != kwin_owner_)
                return call.createError("org.freedesktop.DBus.Error.AccessDenied", "only KWin tells of presses").send();
            heard_press_ = true;
            on_pointer_pressed_();
            return call.createReply().send();
        });
        // Queued, since an fcitx5 being replaced may still hold the name.
        if (!bus_->requestName(ClicksName, fcitx::Flags<fcitx::dbus::RequestNameFlag>{fcitx::dbus::RequestNameFlag::Queue}))
            NGOSEN_DEBUG(std::string("Not yet the owner of ") + ClicksName);

        const auto devicesChanged = [this](Message&) {
            askDevices();
            return true;
        };
        added_signal_   = bus_->addMatch(fcitx::dbus::MatchRule(KWinService, DevicesPath, DevicesInterface, "deviceAdded"), devicesChanged);
        removed_signal_ = bus_->addMatch(fcitx::dbus::MatchRule(KWinService, DevicesPath, DevicesInterface, "deviceRemoved"), devicesChanged);
        owner_entry_    = watcher_.watchService(KWinService, [this](const std::string&, const std::string&, const std::string& owner) {
            kwin_owner_       = owner;
            heard_press_      = false;
            effects_loaded_   = false;
            effects_asked_us_ = 0;
            effects_call_.reset();
            askDevices();
        });
    }

    void KWinClickWatcher::watchClicks() {
        constexpr uint64_t RenewUs = 5000000;
        const uint64_t     now     = monotonicUs();
        if (kwin_owner_.empty() || (effects_asked_us_ != 0 && now - effects_asked_us_ < RenewUs))
            return;
        effects_asked_us_ = now;
        askEffects();
    }

    void KWinClickWatcher::askEffects() {
        effects_call_ = getProperty(bus_, "/Effects", "org.kde.kwin.Effects", "loadedEffects").callAsync(ReplyTimeoutUs, [this](Message& reply) {
            std::vector<std::string> loaded;
            effects_loaded_ = readVariant(reply, "as", loaded) && contains(loaded, "ngosen_click_watch") && contains(loaded, "ngosen_click_tell");
            return true;
        });
    }

    void KWinClickWatcher::askDevices() {
        devices_known_    = false;
        has_touch_or_pen_ = false;
        device_calls_.clear();
        devices_call_.reset();
        if (kwin_owner_.empty())
            return;
        devices_call_ = getProperty(bus_, DevicesPath, DevicesInterface, "devicesSysNames").callAsync(ReplyTimeoutUs, [this](Message& reply) {
            std::vector<std::string> names;
            if (!readVariant(reply, "as", names))
                return true;
            devices_unanswered_ = 2 * names.size();
            devices_known_      = names.empty();
            for (const auto& name : names)
                askDevice(name);
            return true;
        });
    }

    void KWinClickWatcher::askDevice(const std::string& name) {
        for (const char* kind : {"touch", "tabletTool"}) {
            auto get = getProperty(bus_, std::string(DevicesPath) + "/" + name, "org.kde.KWin.InputDevice", kind);
            device_calls_.push_back(get.callAsync(ReplyTimeoutUs, [this](Message& reply) {
                bool is = false;
                // A device that does not answer may be either.
                if (!readVariant(reply, "b", is) || is)
                    has_touch_or_pen_ = true;
                devices_known_ = --devices_unanswered_ == 0;
                return true;
            }));
        }
    }

} // namespace ngosen
