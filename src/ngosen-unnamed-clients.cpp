/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
#include "ngosen-unnamed-clients.h"

#include "ngosen-strings.h"

#include <fcitx-utils/dbus/message.h>

#include <cstdint>
#include <filesystem>
#include <system_error>

namespace ngosen {

    namespace {
        constexpr uint64_t ReplyTimeoutUs = 100000;
    }

    std::string appIdOfExecutable(std::string path) {
        // Linux adds this once an upgrade has replaced the file of a running program.
        const std::string deleted = " (deleted)";
        if (path.size() > deleted.size() && path.compare(path.size() - deleted.size(), deleted.size(), deleted) == 0)
            path.erase(path.size() - deleted.size());
        const std::string program = std::filesystem::path(path).filename().string();
        // The second name is Nixpkgs' wrapper. Over Wayland the same app goes by this ID.
        return program == "ghostty" || program == ".ghostty-wrapped" ? "com.mitchellh.ghostty" : "";
    }

    void UnnamedClients::watch(fcitx::dbus::Bus* bus) {
        bus_    = bus;
        filter_ = bus->addFilter([this](fcitx::dbus::Message& message) {
            const bool forField = message.type() == fcitx::dbus::MessageType::MethodCall && message.interface() == "org.fcitx.Fcitx.InputContext1" &&
                (message.member() == "FocusIn" || isStartsWith(message.member(), "ProcessKeyEvent"));
            requesting_client_ = forField ? message.sender() : "";
            return false;
        });
    }

    bool UnnamedClients::identify(const fcitx::InputContext* ic) {
        if (requesting_client_.empty() || !ic->program().empty() || ic->frontend() != std::string("dbus") || names_.count(ic) != 0)
            return false;
        return !(names_[ic] = appIdOfExecutable(executableOf(requesting_client_))).empty();
    }

    void UnnamedClients::forget(const fcitx::InputContext* ic) {
        names_.erase(ic);
    }

    std::string UnnamedClients::executableOf(const std::string& client) const {
        auto request = bus_->createMethodCall("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "GetConnectionUnixProcessID");
        request << client;
        auto reply = request.call(ReplyTimeoutUs);
        if (reply.isError())
            return {};
        uint32_t pid = 0;
        reply >> pid;
        std::error_code error;
        return std::filesystem::read_symlink("/proc/" + std::to_string(pid) + "/exe", error).string();
    }

} // namespace ngosen
