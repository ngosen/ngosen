/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
#include "ngosen-gnome-shell.h"

#include "ngosen-clock.h"
#include "ngosen-log.h"

#include <cstdio>
#include <regex>
#include <tuple>

#ifdef NGOSEN_HAS_DBUS
#include <fcitx-utils/dbus/matchrule.h>
#include <fcitx-utils/dbus/message.h>
#if __has_include(<fcitx-utils/dbus/variant.h>)
#define NGOSEN_READS_GNOME_EXTENSION
#include <fcitx-utils/dbus/variant.h>
#endif

#include <algorithm>
#include <vector>
#ifdef NGOSEN_FCITX_SDBUS
#include <dlfcn.h>
#endif
#endif

namespace ngosen {

    bool gnomeShellDropsForwardedKeys(const std::string& version) {
        static const std::regex dropping("50\\.[0-3]");
        return std::regex_match(version, dropping);
    }

    bool fcitxNamesGnomeApps(const std::string& version) {
        int major = 0, minor = 0, patch = 0;
        if (std::sscanf(version.c_str(), "%d.%d.%d", &major, &minor, &patch) < 2)
            return false;
        return std::make_tuple(major, minor, patch) >= std::make_tuple(5, 1, 22);
    }

    const std::string& relayedAppName(const std::string& program, const std::string& frontend, const std::string* shellFocusedApp) {
        if (shellFocusedApp != nullptr && !shellFocusedApp->empty() && frontend == "ibus" && (program == "gnome-shell" || program.empty()))
            return *shellFocusedApp;
        return program;
    }

#ifdef NGOSEN_HAS_DBUS
    namespace {
        constexpr const char* ShellService        = "org.gnome.Shell";
        constexpr const char* ShellPath           = "/org/gnome/Shell";
        constexpr uint64_t    ReplyTimeoutUs      = 2000000;
        constexpr const char* AppNamePath         = "/io/github/ngosen/AppName";
        constexpr const char* AppNameInterface    = "io.github.ngosen.AppName";
        constexpr const char* PortalService       = "org.freedesktop.impl.portal.desktop.gnome";
        constexpr const char* IntrospectInterface = "org.gnome.Shell.Introspect";
        constexpr const char* PropertiesInterface = "org.freedesktop.DBus.Properties";

#ifdef NGOSEN_READS_GNOME_EXTENSION
        constexpr const char* ExtensionUuid   = "forward-keys@ngosen.github.io";
        constexpr double      ExtensionActive = 1; // ExtensionState.ACTIVE
#endif

        // fcitx5 before 5.1.22 has no Message::serial(); on sd-bus its native handle tells it.
        uint64_t messageSerial(const fcitx::dbus::Message& message, bool replySerial) {
#ifdef NGOSEN_FCITX_SDBUS
            using CookieGetter             = int (*)(void*, uint64_t*);
            static const auto  cookie      = reinterpret_cast<CookieGetter>(dlsym(RTLD_DEFAULT, "sd_bus_message_get_cookie"));
            static const auto  replyCookie = reinterpret_cast<CookieGetter>(dlsym(RTLD_DEFAULT, "sd_bus_message_get_reply_cookie"));
            const CookieGetter get         = replySerial ? replyCookie : cookie;
            uint64_t           serial      = 0;
            void*              handle      = message.nativeHandle();
            if (get != nullptr && handle != nullptr && get(handle, &serial) >= 0)
                return serial;
#else
            (void)message;
            (void)replySerial;
#endif
            return 0;
        }

        using fcitx::dbus::Container;
        using fcitx::dbus::ContainerEnd;
        using fcitx::dbus::Message;
        using fcitx::dbus::Signature;

        // fcitx5 5.0 exposes D-Bus containers but does not install variant.h.
        template <typename T>
        bool readProperty(Message& message, const char* name, T& value) {
            const char* signature = fcitx::dbus::DBusSignatureTraits<T>::signature::data();
            bool        found     = false;
            message >> Container(Container::Type::Array, Signature("{sv}"));
            while (message && !message.end()) {
                std::string key;
                message >> Container(Container::Type::DictEntry, Signature("sv")) >> key;
                if (key == name && message.peekType().second == signature) {
                    message >> Container(Container::Type::Variant, Signature(signature)) >> value >> ContainerEnd();
                    found = true;
                } else {
                    message.skip();
                }
                message >> ContainerEnd();
            }
            message >> ContainerEnd();
            return message && found;
        }

        std::vector<IntrospectEntry> readIntrospectReply(Message& message) {
            std::vector<IntrospectEntry> entries;
            message >> Container(Container::Type::Array, Signature("{sa{sv}}"));
            while (message && !message.end()) {
                IntrospectEntry entry;
                message >> Container(Container::Type::DictEntry, Signature("sa{sv}")) >> entry.id;
                readProperty(message, "active-on-seats", entry.activeOnSeats);
                message >> ContainerEnd();
                entries.push_back(std::move(entry));
            }
            message >> ContainerEnd();
            if (!message)
                entries.clear();
            return entries;
        }
    } // namespace

    GnomeShellWatcher::GnomeShellWatcher(fcitx::dbus::Bus* bus, fcitx::EventLoop& loop, bool watchPortal, std::function<void(const std::string&)> onFocusedApp,
                                         std::function<void(uint64_t)> onPointerPressed, std::function<void(bool)> onClicksUntold) :
        bus_(bus), loop_(loop), watcher_(*bus), on_focused_app_(std::move(onFocusedApp)), on_pointer_pressed_(std::move(onPointerPressed)),
        on_clicks_untold_(std::move(onClicksUntold)), watch_portal_(watchPortal) {
#ifdef NGOSEN_READS_GNOME_EXTENSION
        // GNOME reports an extension's state as a double, which fcitx5 does not read by default.
        fcitx::dbus::VariantTypeRegistry::defaultRegistry().registerType<double>();
        fcitx::dbus::VariantTypeRegistry::defaultRegistry().registerType<std::vector<std::string>>();
#else
        if (!watch_portal_)
            return;
#endif
        owner_entry_ = watcher_.watchService(ShellService, [this](const std::string&, const std::string&, const std::string& owner) {
            version_.clear();
            extension_active_ = false;
            setPressesKeys(false);
            update();
            names_.setExtensionRunning(false);
            names_.setOverviewActive(false);
            setOwners(owner, portal_owner_);
            // A new GNOME Shell keeps the old answer until its extension's state is known, so the mode does not flicker.
            if (owner.empty()) {
                extension_call_.reset();
                setClicksUntold(false);
            } else {
#ifdef NGOSEN_READS_GNOME_EXTENSION
                refresh();
                askFocusedApp();
#endif
                askOverview();
            }
        });
        if (watch_portal_)
            portal_entry_ = watcher_.watchService(PortalService, [this](const std::string&, const std::string&, const std::string& owner) { setOwners(shell_owner_, owner); });
        overview_signal_ = bus_->addMatch(fcitx::dbus::MatchRule(ShellService, ShellPath, PropertiesInterface, "PropertiesChanged", {ShellService}), [this](Message& message) {
            if (message.signature() != "sa{sv}as")
                return false;
            std::string              interface;
            std::vector<std::string> invalidated;
            bool                     active = false;
            message >> interface;
            if (readProperty(message, "OverviewActive", active)) {
                names_.setOverviewActive(active);
                publish();
            }
            message >> invalidated;
            if (std::find(invalidated.begin(), invalidated.end(), "OverviewActive") != invalidated.end())
                askOverview();
            return true;
        });
#ifdef NGOSEN_READS_GNOME_EXTENSION
        state_signal_ =
            bus_->addMatch(fcitx::dbus::MatchRule(ShellService, ShellPath, "org.gnome.Shell.Extensions", "ExtensionStateChanged"), [this](fcitx::dbus::Message& message) {
                std::string uuid;
                message >> uuid;
                if (uuid == ExtensionUuid) {
                    refresh();
                    askFocusedApp();
                }
                return true;
            });
        app_signal_   = bus_->addMatch(fcitx::dbus::MatchRule(ShellService, AppNamePath, AppNameInterface, "FocusedApp"), [this](fcitx::dbus::Message& message) {
            std::string app;
            message >> app;
            names_.setExtensionApp(app);
            publish();
            return true;
        });
        click_signal_ = bus_->addMatch(fcitx::dbus::MatchRule(ShellService, AppNamePath, AppNameInterface, "PointerPressed"), [this](fcitx::dbus::Message& message) {
            int64_t upAtUs = 0;
            message >> upAtUs;
            on_pointer_pressed_(static_cast<uint64_t>(upAtUs));
            return true;
        });
#endif
    }

    // The answer comes as a FocusedApp signal, which only this process receives.
    void GnomeShellWatcher::askFocusedApp() {
        auto sync = bus_->createMethodCall(ShellService, AppNamePath, AppNameInterface, "Sync");
        app_call_ = sync.callAsync(ReplyTimeoutUs, [](fcitx::dbus::Message&) { return true; });
    }

    void GnomeShellWatcher::watchClicks() {
        // The extension watches for 30 s after each request.
        constexpr uint64_t RenewUs = 5000000;
        const uint64_t     now     = monotonicUs();
        if (!extension_active_ || (clicks_asked_us_ != 0 && now - clicks_asked_us_ < RenewUs))
            return;
        clicks_asked_us_ = now;
        NGOSEN_DEBUG("Ask the GNOME Shell extension to watch for clicks");
        // An extension from before touches were told answers with an error or nothing until the next login.
        click_call_ = bus_->createMethodCall(ShellService, AppNamePath, AppNameInterface, "WatchClicks").callAsync(ReplyTimeoutUs, [this](fcitx::dbus::Message& reply) {
            bool touchesToo = false;
            if (!reply.isError() && reply.signature() == "b")
                reply >> touchesToo;
            clicks_watched_ = touchesToo;
            return true;
        });
    }

    void GnomeShellWatcher::askOverview() {
        auto get = bus_->createMethodCall(ShellService, ShellPath, PropertiesInterface, "Get");
        get << std::string(ShellService) << std::string("OverviewActive");
        overview_call_ = get.callAsync(ReplyTimeoutUs, [this](fcitx::dbus::Message& reply) {
            bool active = false;
            if (!reply.isError() && (reply >> Container(Container::Type::Variant, Signature("b")) >> active >> ContainerEnd())) {
                names_.setOverviewActive(active);
                publish();
            }
            return true;
        });
    }

    void GnomeShellWatcher::publish() {
        if (names_.name() == published_)
            return;
        published_ = names_.name();
        NGOSEN_INFO("GNOME focused app: " + (published_.empty() ? std::string("unknown") : published_) + ", from " + names_.source());
        on_focused_app_(published_);
    }

    void GnomeShellWatcher::setOwners(const std::string& shell, const std::string& portal) {
        // A restarted GNOME Shell or portal tells the app only at the next app change.
        if (shell != shell_owner_ || portal != portal_owner_)
            names_.dropPortalApp();
        shell_owner_  = shell;
        portal_owner_ = portal;
        matcher_.setOwners(shell, portal);
        startMonitor();
        publish();
    }

    // The portal asks GNOME Shell for the running apps whenever the focused one changes. A monitor
    // connection may not send anything, so this one only listens.
    void GnomeShellWatcher::startMonitor() {
        monitor_call_.reset();
        monitor_filter_.reset();
        monitor_bus_.reset();
        if (!watch_portal_ || shell_owner_.empty() || portal_owner_.empty())
            return;
        try {
            monitor_bus_ = std::make_unique<fcitx::dbus::Bus>(bus_->address());
        } catch (const std::exception& e) {
            NGOSEN_WARN(std::string("Could not connect to the session bus to watch GNOME's portal: ") + e.what());
            return;
        }
        monitor_bus_->attachEventLoop(&loop_);
        monitor_filter_                       = monitor_bus_->addFilter([this](fcitx::dbus::Message& message) { return readMonitored(message); });
        const std::vector<std::string> rules  = {"type='method_call',sender='" + portal_owner_ + "',destination='" + shell_owner_ + "',interface='" + IntrospectInterface +
                                                     "',member='GetRunningApplications'",
                                                 "type='method_return',sender='" + shell_owner_ + "',destination='" + portal_owner_ + "'"};
        auto                           become = monitor_bus_->createMethodCall("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus.Monitoring", "BecomeMonitor");
        become << rules << static_cast<uint32_t>(0);
        monitor_call_ = become.callAsync(ReplyTimeoutUs, [](fcitx::dbus::Message& reply) {
            if (reply.isError())
                NGOSEN_WARN("Could not watch GNOME's portal for the focused app: " + reply.errorMessage());
            else
                NGOSEN_INFO("Watching GNOME's portal for the focused app");
            return true;
        });
    }

    bool GnomeShellWatcher::readMonitored(fcitx::dbus::Message& message) {
        // Calls stop here, or the bus library would answer them and the bus drop the monitor.
        if (message.type() == fcitx::dbus::MessageType::MethodCall) {
            if (message.member() == "GetRunningApplications")
                matcher_.call(message.sender(), message.destination(), messageSerial(message, false));
            return true;
        }
        if (message.type() != fcitx::dbus::MessageType::Reply || message.sender() != shell_owner_)
            return false;
        if (matcher_.answers(message.sender(), message.destination(), messageSerial(message, true), message.signature())) {
            names_.setPortalApps(runningApps(readIntrospectReply(message)));
            publish();
        }
        return true;
    }

#ifdef NGOSEN_READS_GNOME_EXTENSION
    void GnomeShellWatcher::refresh() {
        auto version = bus_->createMethodCall(ShellService, ShellPath, PropertiesInterface, "Get");
        version << std::string(ShellService) << std::string("ShellVersion");
        version_call_ = version.callAsync(ReplyTimeoutUs, [this](fcitx::dbus::Message& reply) {
            fcitx::dbus::Variant value;
            if (!reply.isError())
                reply >> value;
            version_ = value.signature() == "s" ? value.dataAs<std::string>() : std::string();
            update();
            return true;
        });

        auto info = bus_->createMethodCall(ShellService, ShellPath, "org.gnome.Shell.Extensions", "GetExtensionInfo");
        info << std::string(ExtensionUuid);
        extension_call_ = info.callAsync(ReplyTimeoutUs, [this](fcitx::dbus::Message& reply) {
            std::vector<fcitx::dbus::DictEntry<std::string, fcitx::dbus::Variant>> fields;
            if (!reply.isError())
                reply >> fields;
            extension_active_ = false;
            // A reloaded extension has forgotten the watch.
            clicks_asked_us_ = 0;
            clicks_watched_  = false;
            for (const auto& field : fields) {
                if (field.key() == "state" && field.value().signature() == "d")
                    extension_active_ = field.value().dataAs<double>() == ExtensionActive;
            }
            update();
            names_.setExtensionRunning(extension_active_);
            publish();
            askKeyPresses();
            setClicksUntold(!extension_active_);
            return true;
        });
    }
#endif

    // An extension from before PressBackSpace keeps running until the next login.
    void GnomeShellWatcher::askKeyPresses() {
        if (!extension_active_) {
            setPressesKeys(false);
            return;
        }
        auto introspect  = bus_->createMethodCall(ShellService, AppNamePath, "org.freedesktop.DBus.Introspectable", "Introspect");
        introspect_call_ = introspect.callAsync(ReplyTimeoutUs, [this](fcitx::dbus::Message& reply) {
            std::string xml;
            if (!reply.isError())
                reply >> xml;
            setPressesKeys(xml.find("<method name=\"PressBackSpace\">") != std::string::npos);
            return true;
        });
    }

    void GnomeShellWatcher::setPressesKeys(bool presses) {
        if (presses == presses_keys_)
            return;
        presses_keys_ = presses;
        NGOSEN_INFO(presses ? "The GNOME Shell extension presses backspaces for X11 apps" : "The GNOME Shell extension does not press keys");
    }

    bool GnomeShellWatcher::pressBackSpace(int count) {
        // The extension refuses more, as no word needs them.
        constexpr int MaxBackSpaces = 256;
        if (!presses_keys_ || count <= 0 || count > MaxBackSpaces)
            return false;
        // The extension answers at once. Waiting for it means a failed press is known before the
        // replacement waits for keys that will never come back.
        constexpr uint64_t PressReplyTimeoutUs = 200000;
        auto               press               = bus_->createMethodCall(ShellService, AppNamePath, AppNameInterface, "PressBackSpace");
        press << static_cast<uint32_t>(count);
        auto reply = press.call(PressReplyTimeoutUs);
        if (reply.isError()) {
            NGOSEN_WARN("The GNOME Shell extension did not press backspaces: " + reply.errorMessage());
            setPressesKeys(false);
            return false;
        }
        return true;
    }

    void GnomeShellWatcher::setClicksUntold(bool untold) {
        if (untold == clicks_untold_)
            return;
        clicks_untold_ = untold;
        NGOSEN_INFO(untold ? "GNOME Shell runs without the Ngó Sen extension; no one tells clicks" : "Clicks are told, or GNOME Shell is not running");
        on_clicks_untold_(untold);
    }

    void GnomeShellWatcher::update() {
        const bool drops = gnomeShellDropsForwardedKeys(version_) && !extension_active_;
        if (drops == drops_keys_)
            return;
        drops_keys_ = drops;
        NGOSEN_INFO("GNOME Shell " + version_ + (drops ? " loses forwarded keys; deleting through the text in apps it relays" : " delivers forwarded keys"));
    }
#endif

} // namespace ngosen
