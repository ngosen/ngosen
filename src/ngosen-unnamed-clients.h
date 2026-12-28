/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
#pragma once

#include "ngosen-program-name.h"

#include <fcitx/inputcontext.h>
#include <fcitx-utils/dbus/bus.h>

#include <memory>
#include <optional>
#include <string>
#include <unordered_map>

namespace ngosen {

    // The app ID for a client's executable path when the app reports no name of its own and is known to need
    // one; otherwise empty.
    std::string appIdOfExecutable(std::string path);

    // Names D-Bus clients that report no program name, by the process their requests come from.
    class UnnamedClients {
      public:
        void watch(fcitx::dbus::Bus* bus);
        // fcitx5 does not say which client owns a field, so this has to run while it handles the field's focus or
        // key request. True when the field got a name.
        bool               identify(const fcitx::InputContext* ic);
        void               forget(const fcitx::InputContext* ic);
        const ClientNames& names() const {
            return names_;
        }

      private:
        std::optional<std::string>                          executableOf(const std::string& client) const;

        fcitx::dbus::Bus*                                   bus_ = nullptr;
        std::unique_ptr<fcitx::dbus::Slot>                  filter_;
        std::string                                         requesting_client_;
        std::unordered_map<const fcitx::InputContext*, int> failed_lookups_;
        ClientNames                                         names_;
    };

} // namespace ngosen
