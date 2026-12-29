/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
#pragma once

#include <fcitx-utils/dbus/bus.h>
#include <fcitx-utils/dbus/servicewatcher.h>

#include <cstdint>
#include <functional>
#include <memory>
#include <string>
#include <vector>

namespace ngosen {

    // Hears of mouse presses on KDE Wayland from the two KWin effects in kwin/effects.
    class KWinClickWatcher {
      public:
        KWinClickWatcher(fcitx::dbus::Bus* bus, std::function<void()> onPointerPressed);

        // Asks KWin now and then whether the effects still run; called for each typed key.
        void watchClicks();

        // Whether every press is told. Only a press that came through proves that this KWin runs the
        // effects as they need. They do not see touches or a pen, so a device for either rules it out.
        bool tellsClicks() const {
            return heard_press_ && effects_loaded_ && devices_known_ && !has_touch_or_pen_;
        }

      private:
        void                                              askEffects();
        void                                              askDevices();
        void                                              askDevice(const std::string& name);

        fcitx::dbus::Bus*                                 bus_;
        fcitx::dbus::ServiceWatcher                       watcher_;
        std::unique_ptr<fcitx::dbus::ServiceWatcherEntry> owner_entry_;
        std::unique_ptr<fcitx::dbus::Slot>                press_object_;
        std::unique_ptr<fcitx::dbus::Slot>                added_signal_;
        std::unique_ptr<fcitx::dbus::Slot>                removed_signal_;
        std::unique_ptr<fcitx::dbus::Slot>                effects_call_;
        std::unique_ptr<fcitx::dbus::Slot>                devices_call_;
        std::vector<std::unique_ptr<fcitx::dbus::Slot>>   device_calls_;
        std::function<void()>                             on_pointer_pressed_;
        size_t                                            devices_unanswered_ = 0;
        uint64_t                                          effects_asked_us_   = 0;
        bool                                              running_            = false;
        bool                                              heard_press_        = false;
        bool                                              effects_loaded_     = false;
        bool                                              devices_known_      = false;
        bool                                              has_touch_or_pen_   = false;
    };

} // namespace ngosen
