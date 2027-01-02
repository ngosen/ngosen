/*
 * SPDX-FileCopyrightText: 2022-2022 CSSlayer <wengxt@gmail.com>
 * SPDX-FileCopyrightText: 2025 Võ Ngô Hoàng Thành <thanhpy2009@gmail.com>
 * SPDX-FileCopyrightText: 2026 Nguyễn Hoàng Kỳ  <nhktmdzhg@gmail.com>
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 *
 */
#include "ngosen-engine.h"
#include "fcitx-utils/keysym.h"
#include "ngosen-config.h"
#include "ngosen-state.h"
#include "ngosen-candidates.h"
#include "ngosen-monitor.h"
#include "ngosen-utils.h"
#include "ngosen-gnome-theme.h"
#include "ngosen-icon-resolver.h"
#include "ngosen-menu-icon.h"
#include "ngosen-plasma-theme.h"
#include "ngosen-clock.h"
#include "ngosen-fcitx-host.h"
#include "ngosen-gnome-shell.h"
#ifdef NGOSEN_HAS_DBUS
#include "ngosen-kwin-clicks.h"
#endif
#include "ngosen-gnome-apps.h"
#include "ngosen-app-quirks.h"
#include "ngosen-migration.h"
#include "ngosen-files.h"
#include "ngosen-ui-text.h"
#ifdef NGOSEN_HAS_DBUS
#include "ngosen-dbus-object.h"
#endif
#include <optional>
#include <utility>

#include <fcitx-config/iniparser.h>
#include <fcitx/globalconfig.h>
#include <fcitx/inputmethodgroup.h>
#include <fcitx/inputmethodmanager.h>
#include <fcitx/menu.h>
#include <fcitx/userinterfacemanager.h>
#include <fcitx-utils/event.h>
#include <fcitx-utils/utf8.h>
#include <fcitx-utils/eventdispatcher.h>
#include <fcitx-utils/misc.h>
#include <fcitx-utils/fs.h>
#include <fcitx-utils/unixfd.h>
#ifdef NGOSEN_HAS_DBUS
#include <dbus_public.h>
#endif
#ifdef NGOSEN_HAS_NOTIFICATIONS
#include <notifications_public.h>
#endif

#include <algorithm>
#include <atomic>
#include <cctype>
#include <cstdlib>
#include <ctime>
#include <filesystem>
#include <fstream>
#include <unordered_set>

#include <fcntl.h>
#include <sstream>
#include <sys/stat.h>
#include <unistd.h>

// Ngó Sen's own strings follow its language setting, not the language fcitx5 runs in.
#undef _
#define _(x) ::ngosen::uiText(x)

namespace fcitx {
    constexpr const char* CharsetActionId     = "ngosen-charset";
    constexpr const char* InputMethodActionId = "ngosen-input-method";
    const std::string     CustomKeymapFile    = "conf/ngosen-custom-keymap.conf";
    const std::string     MacroTableFile      = "conf/ngosen-macro-table.conf";
    const std::string     AppSwitchFile       = "conf/ngosen-app-switch.conf";
    const std::string     InputMethodAppsFile = "conf/ngosen-input-method-apps.conf";
    const std::string     CharsetAppsFile     = "conf/ngosen-charset-apps.conf";

    constexpr KeySym      SenMenuKey      = FcitxKey_1;
    constexpr KeySym      PreeditMenuKey  = FcitxKey_q;
    constexpr KeySym      OffMenuKey      = FcitxKey_e;
    constexpr KeySym      TeencodeMenuKey = FcitxKey_t;
    constexpr KeySym      VimMenuKey      = FcitxKey_v;
    constexpr KeySym      LatexMenuKey    = FcitxKey_l;
    constexpr KeySym      ProgramMenuKey  = FcitxKey_p;

    int                   modeToInt(NgoSenMode mode) {
        switch (mode) {
            case NgoSenMode::Off: return 0;
            case NgoSenMode::Sen: return 2;
            case NgoSenMode::Preedit: return 5;
            default: return 0;
        }
    }

    NgoSenMode intToMode(int mode) {
        switch (mode) {
            case 0: return NgoSenMode::Off;
            case 1: // former Smooth
            case 2:
            case 3: // former Super Smooth
            case 4: // former Surrounding Text
            case 6: // former Emoji Picker
            case 8: // former Minecraft
                return NgoSenMode::Sen;
            case 5: return NgoSenMode::Preedit;
            default: return NgoSenMode::Off;
        }
    }

    namespace {
        // deepin-editor stalls between edits, and fcitx5-qt applies a commit before the keys let
        // through ahead of it, so fast typing in Sen scrambles words there. Preedit sends no keys.
        bool typesInPreeditByDefault(const std::string& appName) {
            return stripDesktopSuffix(appName) == "deepin-editor";
        }

        bool otherModifierHeld(const Key& key) {
            return (key.states() & ~Key::keySymToStates(key.sym()) & KeyStates{KeyState::Ctrl_Alt_Shift, KeyState::Super}) != 0;
        }

        // Sen was called Uinput, and before that Smooth, Slow, Super Smooth and Minecraft; Surrounding Text
        // was merged into it, and emoji are offered there in place of the Emoji Picker. Their stored names would not parse, and fcitx would silently fall back to the
        // Preedit default.
        bool isFormerSenModeName(const std::string& name) {
            return name == "Uinput" || name == "Uinput (Smooth)" || name == "Uinput (Slow)" || name == "Uinput (Super Smooth)" || name == "Minecraft" ||
                name == "Surrounding Text" || name == "Emoji Picker";
        }

        void moveOption(RawConfig& config, const std::string& from, const std::string& to) {
            const auto* value = config.valueByPath(from);
            if (value != nullptr && config.valueByPath(to) == nullptr) {
                config.setValueByPath(to, *value);
            }
        }

        std::string userConfigDir() {
#if NGOSEN_USE_MODERN_FCITX_API
            return (StandardPaths::global().userDirectory(StandardPathsType::Config) / "fcitx5" / "conf").string();
#else
            return StandardPath::global().userDirectory(StandardPath::Type::Config) + "/fcitx5/conf";
#endif
        }

        std::filesystem::path userDataDir() {
#if NGOSEN_USE_MODERN_FCITX_API
            return StandardPaths::global().userDirectory(StandardPathsType::Data) / "ngosen";
#else
            return std::filesystem::path(StandardPath::global().userDirectory(StandardPath::Type::Data)) / "ngosen";
#endif
        }

        // Which chat abbreviations the user took back, and how often in a row.
        std::string keptShorthandFile() {
            return (userDataDir() / "kept-chat-shorthand").string();
        }

        void migrateLegacyMode(RawConfig& config) {
            if (const auto* mode = config.valueByPath("Mode"); mode != nullptr && isFormerSenModeName(*mode)) {
                config.setValueByPath("Mode", "Sen");
            }
            // The key that skipped macros now keeps the whole word; the old default, Disabled, gives way to Ctrl.
            if (const auto* skip = config.valueByPath("MacroSkipTriggerModifier"); skip != nullptr && *skip != "Disabled")
                moveOption(config, "MacroSkipTriggerModifier", "LockWordModifier");
        }

        bool isSwitchKey(const GlobalConfig& config, const Key& key) {
            for (const auto* keys : {&config.triggerKeys(), &config.altTriggerKeys(), &config.activateKeys(), &config.deactivateKeys(), &config.enumerateForwardKeys(),
                                     &config.enumerateBackwardKeys(), &config.enumerateGroupForwardKeys(), &config.enumerateGroupBackwardKeys()}) {
                if (key.checkKeyList(*keys))
                    return true;
            }
            return false;
        }
    } // namespace

    // Returns the KeySym that triggers the "Type hotkey char" action in the mode
    // menu.  If the hotkey itself conflicts with a reserved menu key, falls back
    // to FcitxKey_f.
    static bool isAppModeMenuReservedKey(KeySym sym) {
        switch (sym) {
            case SenMenuKey:
            case PreeditMenuKey:
            case OffMenuKey:
            case TeencodeMenuKey:
            case VimMenuKey:
            case LatexMenuKey:
            case ProgramMenuKey:
            case FcitxKey_Escape:
            case FcitxKey_Tab:
            case FcitxKey_ISO_Left_Tab:
            case FcitxKey_Return:
            case FcitxKey_space:
            case FcitxKey_Up:
            case FcitxKey_Down: return true;
            default: return false;
        }
    }

    static KeySym typeKeyForModeMenuHotkey(KeySym hotkeySym) {
        return isAppModeMenuReservedKey(hotkeySym) ? FcitxKey_f : hotkeySym;
    }

    bool NgoSenEngine::isDarkMode() {
        // Each probe spawns subprocesses, and subModeIconImpl calls this on
        // every tray update while IconTheme is Auto.  Cache the result briefly
        // so the cost is paid at most once per few seconds.
        static int64_t lastCheckMs = 0;
        static bool    cachedValue = false;
        const int64_t  now         = now_ms();
        if (now - lastCheckMs < 5000) {
            return cachedValue;
        }
        lastCheckMs = now;
        cachedValue = false;

        // KDE Plasma: the tray sits on the panel, painted by the Plasma Style,
        // not by the application colour scheme.  The two differ in the
        // default Fedora/Kubuntu look (#374).
        if (isKdePlasmaSession(getEnv("XDG_CURRENT_DESKTOP"))) {
            if (const auto dark = isPlasmaPanelDark(plasmaThemeSearchPathsFromEnv())) {
                cachedValue = *dark;
                return cachedValue;
            }
        }

        // GNOME Shell: same mismatch, the top bar follows the shell stylesheet
        // (Ubuntu's Yaru bar is near-black under the light scheme).
        if (isGnomeShellSession(getEnv("XDG_CURRENT_DESKTOP"))) {
            if (const auto dark = isGnomePanelDark(gnomeShellThemeInfoFromEnv())) {
                cachedValue = *dark;
                return cachedValue;
            }
        }

        // Cinnamon: Linux Mint pairs a dark panel theme with light apps.
        if (isCinnamonSession(getEnv("XDG_CURRENT_DESKTOP"), getEnv("DESKTOP_SESSION"))) {
            if (const auto dark = isCinnamonPanelDark(cinnamonThemeInfoFromEnv())) {
                cachedValue = *dark;
                return cachedValue;
            }
        }

        // deepin: the dock follows the global theme, not the app colour scheme.
        if (isDeepinSession(getEnv("XDG_CURRENT_DESKTOP"))) {
            if (const auto dark = isDeepinPanelDark(deepinGlobalThemeFromSession())) {
                cachedValue = *dark;
                return cachedValue;
            }
        }

        // Elsewhere the app colour scheme says nothing about the panel, and
        // Xfce, MATE, LXQt, Budgie and tiling-WM bars mostly ship dark ones.
        cachedValue = true;
        return cachedValue;
    }

    // The macros that `expands` accepts.
    template <typename Expands>
    static inline uintptr_t newMacroTable(const ngosenMacroTable& macroTable, Expands expands) {
        const auto&          macros = *macroTable.macros;
        std::vector<char*>   charArray;
        std::vector<uint8_t> keep;
        charArray.reserve((macros.size() * 2) + 1);
        keep.reserve(macros.size());
        for (const auto& macro : macros) {
            // External C API doesn't use const, but doesn't modify data
            charArray.push_back(const_cast<char*>(macro.key->data()));   //NOLINT
            charArray.push_back(const_cast<char*>(macro.value->data())); //NOLINT
            keep.push_back(expands(macro) ? 1 : 0);
        }
        charArray.push_back(nullptr);
        return NewMacroTableOf(charArray.data(), keep.data());
    }

    bool NgoSenEngine::scopeSavedSymbolMacros(RawConfig& table) const {
        const auto* scoped = table.valueByPath("SymbolMacrosScoped");
        if (scoped != nullptr && *scoped == "True")
            return false;
        table.setValueByPath("SymbolMacrosScoped", "True");
        const auto rows = table.get("Macro");
        if (!rows)
            return false;
        const std::string method  = config_.inputMethod.value();
        bool              changed = false;
        for (const auto& name : rows->subItems()) {
            const auto  row   = rows->get(name);
            const auto* key   = row->valueByPath("Key");
            const auto* scope = row->valueByPath("Scope");
            if (key == nullptr || (scope != nullptr && *scope != "Both") || std::none_of(key->begin(), key->end(), [](unsigned char c) { return std::ispunct(c) != 0; }))
                continue;
            // A key the input method holds as one word, as VIQR holds a^, expands in English typing like a key of letters.
            if (method == "Custom" || InputMethodTakesSymbols(method.c_str(), key->c_str()))
                continue;
            row->setValueByPath("Scope", "Vietnamese");
            changed = true;
        }
        return changed;
    }

    void NgoSenEngine::loadMacroTables() {
        const auto vietnamese = [](const ngosenMacro& macro) { return *macro.scope != MacroScope::English; };
        // A macro set for English expands there even for those who keep the others to Vietnamese.
        const bool both    = config_.enableMacroInOffMode.value();
        const auto english = [both](const ngosenMacro& macro) { return *macro.scope == MacroScope::English || (both && *macro.scope == MacroScope::Both); };
        const auto oneLine = [](const ngosenMacro& macro) { return macro.value->find_first_of("\r\n") == std::string::npos; };
        macroTableObject_.reset(newMacroTable(macroTables_, vietnamese));
        englishMacroTableObject_.reset(newMacroTable(macroTables_, english));
        oneLineMacroTableObject_.reset(newMacroTable(macroTables_, [&](const ngosenMacro& macro) { return vietnamese(macro) && oneLine(macro); }));
        oneLineEnglishMacroTableObject_.reset(newMacroTable(macroTables_, [&](const ngosenMacro& macro) { return english(macro) && oneLine(macro); }));
        const auto& macros = *macroTables_.macros;
        hasEnglishMacro_   = std::any_of(macros.begin(), macros.end(), [](const ngosenMacro& macro) { return *macro.scope == MacroScope::English; });
    }

    static inline std::vector<std::string> convertToStringList(char** list) {
        std::vector<std::string> result;
        if (list != nullptr) {
            for (size_t i = 0; list[i] != nullptr; ++i) { //NOLINT
                result.emplace_back(list[i]);             //NOLINT
                free(list[i]);                            //NOLINT
            }
            free(list); //NOLINT
        }
        return result;
    }

    uintptr_t NgoSenEngine::macroTable() const {
        if (config_.inputMethod.value().empty()) {
            return 0;
        }
        return macroTableObject_.handle();
    }

    uintptr_t NgoSenEngine::englishMacroTable() const {
        if (config_.inputMethod.value().empty()) {
            return 0;
        }
        return englishMacroTableObject_.handle();
    }

    uintptr_t NgoSenEngine::oneLineMacroTable(bool english) const {
        if (config_.inputMethod.value().empty()) {
            return 0;
        }
        return english ? oneLineEnglishMacroTableObject_.handle() : oneLineMacroTableObject_.handle();
    }

    TypingStateProperty::TypingStateProperty(std::unique_ptr<ngosen::TypingState> state) : state_(std::move(state)) {}

    TypingStateProperty::~TypingStateProperty() = default;

    namespace {
        // Without a name that tells windows apart, a rule is kept per context and never saved.
        // GNOME Shell relays every app under its own name until fcitx5 5.1.22.
        bool namesNoWindow(const std::string& program) {
            return program.empty() || program == "wayland" || program == "x11" || program == "gnome-shell";
        }

        std::string contextRuleName(InputContext* ic) {
            std::ostringstream oss;
            oss << "ctx_" << static_cast<const void*>(ic);
            return oss.str();
        }

        // GNOME Shell's "window:N" names last one session. D-Bus drops the connection on text that is not UTF-8.
        bool usableNextSession(const std::string& appName) {
            return !isStartsWith(appName, "ctx_") && !isStartsWith(appName, "window:") && utf8::validate(appName);
        }

        // Whether the Per app page can list the app. Every Python app is python3 to some toolkits, so settings
        // under that name would reach other apps.
        bool canHaveOwnSettings(const std::string& appName) {
            const bool isSettingsWindow = appName == "fcitx5-ngosen-settings" || stripDesktopSuffix(appName) == "io.github.ngosen.NgoSen.Settings";
            if (appName.empty() || !usableNextSession(appName) || isSettingsWindow || appName == "main.py")
                return false;
            return !isStartsWith(appName, "python") || appName.find_first_not_of("0123456789.", 6) != std::string::npos;
        }

        // What the settings window is not shown, so a list it writes back must not drop it either.
        bool keptFromWindow(const std::string& appName) {
            return isStartsWith(appName, "ctx_") || !utf8::validate(appName);
        }
    } // namespace

    ngosen::TypingState* NgoSenEngine::stateFor(InputContext* ic) {
        return &ic->propertyFor(&factory_)->state();
    }

    NgoSenEngine::NgoSenEngine(Instance* instance) :
        instance_(instance), factory_([this](InputContext& ic) {
            return new TypingStateProperty(
                std::make_unique<ngosen::TypingState>(this,
                                                      std::make_unique<ngosen::FcitxHost>(
                                                          &ic, instance_, shellDropsKeys(), &shellFocusedApp_, &focusInUs_, ngosen::fcitxNamesGnomeApps(Instance::version()),
                                                          shellPressesKeys(), [this](int count) { return shellPressBackSpace(count); }, &clientNames())));
        }) { //NOLINT
        Init();
        {
            auto imNames = convertToStringList(GetInputMethodNames());
            imNames.insert(imNames.begin() + 2, "BiAn");
            imNames.push_back("Custom");
            imNames_ = std::move(imNames);
        }
        config_.inputMethod.annotation().setList(imNames_);
        clickDispatcher_.attach(&instance_->eventLoop());
        cursorJumpWatcher_ = instance_->watchEvent(EventType::InputContextSurroundingTextUpdated, EventWatcherPhase::Default, [this](Event& event) {
            auto*      ic        = static_cast<InputContextEvent&>(event).inputContext();
            const bool seenClick = g_mouse_clicked.load(std::memory_order_acquire);
            // Firefox and GTK4 on KWin report again after a click in the field, sometimes with the old caret.
            const bool quietMenu = isModeMenuOpen(ic) && ngosen::monotonicUs() - modeMenuQuietSince_ >= MODE_MENU_ECHO_USEC;
            stateFor(ic)->surroundingUpdated();
            // The caret moving with no edit is the only sign of a click the app gives on Wayland.
            if (!seenClick && g_mouse_clicked.load(std::memory_order_acquire) && isModeMenuOpen(ic))
                closeModeMenuPanel(ic, true);
            // KWin also sends a report just before each key, so a key that follows keeps the menu.
            else if (quietMenu && isModeMenuOpen(ic))
                pointerClicked();
        });
        commitWatcher_     = instance_->watchEvent(EventType::InputContextCommitString, EventWatcherPhase::Default, [this](Event& event) {
            auto& commit = static_cast<CommitStringEvent&>(event);
            stateFor(commit.inputContext())->noteCommit(commit.text());
        });
        // Text typed in another input method of the group, before fcitx5 switches to Ngó Sen; in
        // English Ngó Sen notes the keys itself.
        keyWhileOffWatcher_ = instance_->watchEvent(EventType::InputContextKeyEvent, EventWatcherPhase::PreInputMethod, [this](Event& event) {
            auto& keyEvent = static_cast<KeyEvent&>(event);
            auto* ic       = keyEvent.inputContext();
            // The switch key is usually Ctrl+Space; as a shortcut it would wipe the text it is about to offer.
            if (instance_->inputMethod(ic) == "ngosen" || isSwitchKey(instance_->globalConfig(), keyEvent.rawKey()))
                return;
            ngosen::FcitxKeyPress press(keyEvent);
            stateFor(ic)->noteKeyWhileOff(press);
        });
        leaveTextWatchers_.push_back(instance_->watchEvent(EventType::InputContextFocusOut, EventWatcherPhase::Default,
                                                           [this](Event& event) { stateFor(static_cast<InputContextEvent&>(event).inputContext())->forgetKeysWhileOff(); }));
        leaveTextWatchers_.push_back(instance_->watchEvent(EventType::InputContextReset, EventWatcherPhase::Default,
                                                           [this](Event& event) { stateFor(static_cast<InputContextEvent&>(event).inputContext())->fieldResetWhileOff(); }));
        // A ctx_ rule names a context address, which a later window may reuse.
        contextDestroyedWatcher_ = instance_->watchEvent(EventType::InputContextDestroyed, EventWatcherPhase::Default, [this](Event& event) {
            auto* ic = static_cast<InputContextEvent&>(event).inputContext();
            if (ic == activeContext_)
                activeContext_ = nullptr;
#ifdef NGOSEN_HAS_DBUS
            unnamedClients_.forget(ic);
#endif
            if (namesNoWindow(stripImClientPrefix(ic->program()))) {
                const std::string appName = contextRuleName(ic);
                clearAppRule(appName);
                clearAppSwitch(appName);
                std::lock_guard<std::mutex> lock(appRulesMutex_);
                teencodeApps_.erase(appName);
                vimApps_.erase(appName);
                latexApps_.erase(appName);
            }
        });

        auto& uiManager = instance_->userInterfaceManager();

        // The menu offers the two methods most people switch between; the rest stay in the settings window.
        initChoiceMenu(
            inputMethodAction_, inputMethodSubAction_, inputMethodMenu_, InputMethodActionId, _("Input Method"), "input-keyboard", {"Telex", "VNI", "BiAn"},
            [this](InputContext* ic, const std::string& name) {
                if (config_.inputMethod.value() == name)
                    return;
                config_.inputMethod.setValue(name);
                syncOptions();
                saveConfig();
                refreshEngine();
                updateInputMethodAction(ic);
                if (ic)
                    ic->updateUserInterface(UserInterfaceComponent::StatusArea);
            },
            uiManager);

        // Only Breeze has three of these icons; other themes get the copies Ngó Sen installs in hicolor.
        charsets_ = convertToStringList(GetCharsetNames());
        initChoiceMenu(
            charsetAction_, charsetSubAction_, charsetMenu_, CharsetActionId, _("Charset"), menuIconName("character-set", "ngosen-charset"), charsets_,
            [this](InputContext* ic, const std::string& charset) {
                if (config_.outputCharset.value() == charset)
                    return;
                config_.outputCharset.setValue(charset);
                syncOptions();
                saveConfig();
                refreshEngine();
                updateCharsetAction(ic);
                if (ic)
                    ic->updateUserInterface(UserInterfaceComponent::StatusArea);
            },
            uiManager);
        config_.outputCharset.annotation().setList(charsets_);
        config_.convertFrom.annotation().setList(charsets_);
        config_.convertTo.annotation().setList(charsets_);

        initToggleAction(macroAction_, config_.enableMacro, "ngosen-macro", "document-edit", _("Macro"), N_("Macro"), uiManager);

        // A way into Vietnamese for keyboards that cannot press the toggle key.
        vietnameseAction_ = std::make_unique<SimpleAction>();
        vietnameseAction_->setIcon(ngosenIconName);
        connections_.emplace_back(vietnameseAction_->connect<SimpleAction::Activated>([this](InputContext* ic) {
            if (ic != nullptr)
                toggleVietnamese(ic, false);
            else
                toggleWithoutField();
        }));
        uiManager.registerAction("ngosen-vietnamese", vietnameseAction_.get());

        appSettingsAction_ = std::make_unique<SimpleAction>();
        appSettingsAction_->setShortText(_("Settings for this app…"));
        appSettingsAction_->setIcon("configure");
        connections_.emplace_back(appSettingsAction_->connect<SimpleAction::Activated>([this](InputContext* ic) {
            std::vector<std::string> command{NGOSEN_SETTINGS_PATH, "--page", "per-app"};
            // One argument, so a name starting with "-" is not read as an option.
            if (ic != nullptr)
                command.push_back("--app=" + getProgramName(ic));
            startProcess(command);
        }));
        uiManager.registerAction("ngosen-app-settings", appSettingsAction_.get());

        settingsAction_ = std::make_unique<SimpleAction>();
        settingsAction_->setShortText(_("Settings"));
        settingsAction_->setIcon("configure");
        connections_.emplace_back(settingsAction_->connect<SimpleAction::Activated>([](InputContext*) { startProcess({NGOSEN_SETTINGS_PATH}); }));
        uiManager.registerAction("ngosen-settings", settingsAction_.get());

        saveLogAction_ = std::make_unique<SimpleAction>();
        saveLogAction_->setShortText(_("Save typing log"));
        saveLogAction_->setIcon("document-save");
        connections_.emplace_back(saveLogAction_->connect<SimpleAction::Activated>([this](InputContext* ic) { saveTypingLog(ic); }));
        uiManager.registerAction("ngosen-save-log", saveLogAction_.get());
#ifdef NGOSEN_HAS_DBUS
        if (auto* dbusAddon = dbus()) {
            dbusObject_ = std::make_unique<NgoSenDBusObject>(this);
            if (!dbusAddon->call<IDBusModule::bus>()->addObjectVTable(NgoSenDBusObject::Path, NgoSenDBusObject::Interface, *dbusObject_)) {
                NGOSEN_WARN(std::string("Could not register ") + NgoSenDBusObject::Path + " on D-Bus; ngosen-save-log will not work");
                dbusObject_.reset();
            }
            unnamedClients_.watch(dbusAddon->call<IDBusModule::bus>());
            // As fcitx5 5.1.22 does it, which needs Wayland to tell windows apart.
            const std::string sessionType = getEnv("XDG_SESSION_TYPE");
            const bool        watchPortal = sessionType == "wayland" && !ngosen::fcitxNamesGnomeApps(Instance::version());
            // fcitx5 started outside the session, for example by hand, lacks it.
            if (sessionType.empty())
                NGOSEN_INFO("XDG_SESSION_TYPE is not set; not watching GNOME's portal for the focused app");
            // An X11 session shows every click to the X11 watcher already. fcitx5 may lack either variable.
            shellTellsClicks_ = sessionType == "wayland" || !getEnv("WAYLAND_DISPLAY").empty();
            gnomeShell_       = std::make_unique<ngosen::GnomeShellWatcher>(
                dbusAddon->call<IDBusModule::bus>(), instance_->eventLoop(), watchPortal, [this](const std::string& app) { shellFocusedAppChanged(app); },
                [this](uint64_t upAtUs) { shellPointerPressed(upAtUs, "the GNOME Shell extension"); },
                [this](bool untold) { shellClicksUntoldChanged(untold && shellTellsClicks_); });
            // Taken as pressed now: one told late then ends the word being typed, while one dropped could leave a word to be changed in the wrong place.
            if (shellTellsClicks_)
                kwinClicks_ = std::make_unique<ngosen::KWinClickWatcher>(dbusAddon->call<IDBusModule::bus>(), [this] { shellPointerPressed(ngosen::monotonicUs(), "KWin"); });
        }
#endif

        const std::string configDir = userConfigDir();

        if (!std::filesystem::exists(configDir)) {
            std::filesystem::create_directories(configDir);
        }
        reloadConfig();
        realMode = globalMode();
        instance_->inputContextManager().registerProperty("NgoSenState", &factory_);
        appRulesPath_ = configDir + "/ngosen-app-rules.conf";
        loadAppRules();
        vimAppsPath_ = configDir + "/ngosen-vim-apps.conf";
        loadVimApps();
        englishProgramsPath_ = configDir + "/ngosen-english-programs.conf";
        loadEnglishPrograms();
        latexAppsPath_ = configDir + "/ngosen-latex-apps.conf";
        loadLatexApps();
        webTerminalAppsPath_ = configDir + "/ngosen-web-terminal-apps.conf";
        loadWebTerminalApps();
        teencodeAppsPath_ = configDir + "/ngosen-teencode-apps.conf";
        loadTeencodeApps();
        menuEntries_ = {vietnameseAction_.get(), inputMethodAction_.get(), charsetAction_.get(), macroAction_.get(),
                        saveLogAction_.get(),    appSettingsAction_.get(), settingsAction_.get()};
    }

    void NgoSenEngine::initToggleAction(std::unique_ptr<SimpleAction>& action, Option<bool>& option, const std::string& actionId, const std::string& iconName,
                                        const std::string& textLong, const char* textOnOff, UserInterfaceManager& uiManager) {
        action = std::make_unique<SimpleAction>();
        action->setShortText(textLong);
        action->setIcon(iconName);
        action->setCheckable(false);
        connections_.emplace_back(action->connect<SimpleAction::Activated>([this, &action, &option, textOnOff](InputContext* ic) {
            option.setValue(!option.value());
            syncOptions();
            saveConfig();
            refreshOption();
            updateAction(ic, action, option, _(textOnOff));
        }));
        uiManager.registerAction(actionId, action.get());
    }

    void NgoSenEngine::updateAction(InputContext* ic, std::unique_ptr<SimpleAction>& action, Option<bool>& option, const std::string& textOnOff) {
        action->setShortText((option.value() ? "✔ " : "✖ ") + textOnOff);
        if (ic != nullptr) {
            action->update(ic);
        }
    }

    const bool* NgoSenEngine::shellDropsKeys() const {
#ifdef NGOSEN_HAS_DBUS
        if (gnomeShell_)
            return gnomeShell_->dropsKeys();
#endif
        return nullptr;
    }

    const bool* NgoSenEngine::shellPressesKeys() const {
#ifdef NGOSEN_HAS_DBUS
        if (gnomeShell_)
            return gnomeShell_->pressesKeys();
#endif
        return nullptr;
    }

    bool NgoSenEngine::shellPressBackSpace(int count) {
#ifdef NGOSEN_HAS_DBUS
        if (gnomeShell_)
            return gnomeShell_->pressBackSpace(count);
#endif
        return false;
    }

    std::pair<std::string, std::string> NgoSenEngine::diacriticsStatus() const {
        if (!diacritics_)
            return {options_.opensDiacritics() ? "missing" : "off", ""};
        const ngosen::UniqueCPtr<char> problem(DiacriticsProblem(diacritics_.handle()));
        return {"loaded", problem ? problem.get() : ""};
    }

    std::pair<std::string, std::string> NgoSenEngine::saveLearned() {
        uint8_t                        written = 0;
        const ngosen::UniqueCPtr<char> error(DiacriticsSaveNow(diacritics_.handle(), &written));
        if (error) {
            NGOSEN_WARN(std::string("Could not save what Đoán dấu learned: ") + error.get());
            return {"failed", error.get()};
        }
        return {written != 0 ? "saved" : "unchanged", ""};
    }

    std::pair<bool, std::string> NgoSenEngine::forgetLearned() {
        // Kept while Đoán dấu is off, and saved at exit, so it must forget too.
        const std::string              learned = (userDataDir() / "learned-diacritics").string();
        const ngosen::UniqueCPtr<char> error(diacritics_ ? DiacriticsForget(diacritics_.handle()) : DiacriticsRemoveFiles(learned.c_str()));
        if (error) {
            NGOSEN_WARN(std::string("Could not forget what Đoán dấu learned: ") + error.get());
            return {false, error.get()};
        }
        // The chat abbreviations kept as typed are the user's picks, not learned, so they stay.
        NGOSEN_INFO("Đoán dấu forgot what it learned.");
        return {true, ""};
    }

    std::pair<bool, std::string> NgoSenEngine::learnedCorrections() const {
        if (!diacritics_)
            return {false, ""};
        const ngosen::UniqueCPtr<char> list(DiacriticsCorrections(diacritics_.handle()));
        return {true, list ? list.get() : ""};
    }

    std::pair<std::string, std::string> NgoSenEngine::dropCorrection(const std::string& typed) {
        if (!diacritics_)
            return {"closed", ""};
        const ngosen::UniqueCPtr<char> error(DiacriticsDropCorrection(diacritics_.handle(), typed.c_str()));
        if (error) {
            NGOSEN_WARN(std::string("Could not drop a learned correction: ") + error.get());
            return {"failed", error.get()};
        }
        return {"dropped", ""};
    }

    std::pair<bool, std::string> NgoSenEngine::learnedNewWords() const {
        if (!diacritics_)
            return {false, ""};
        const ngosen::UniqueCPtr<char> list(DiacriticsNewWords(diacritics_.handle()));
        return {true, list ? list.get() : ""};
    }

    std::pair<std::string, std::string> NgoSenEngine::forgetLearnedWord(const std::string& word) {
        if (!diacritics_)
            return {"closed", ""};
        const ngosen::UniqueCPtr<char> error(DiacriticsForgetWord(diacritics_.handle(), word.c_str()));
        if (error) {
            NGOSEN_WARN(std::string("Could not forget a learned word: ") + error.get());
            return {"failed", error.get()};
        }
        return {"forgotten", ""};
    }

    std::pair<std::string, std::string> NgoSenEngine::importLearned(const std::string& text) {
        if (!diacritics_)
            return {"closed", ""};
        const ngosen::UniqueCPtr<char> error(DiacriticsTakeIn(diacritics_.handle(), text.c_str()));
        if (error) {
            NGOSEN_WARN(std::string("Could not import what Đoán dấu learned: ") + error.get());
            return {"failed", error.get()};
        }
        return {"imported", ""};
    }

    std::pair<std::string, std::string> NgoSenEngine::reloadMyWords() {
        // The first word added while Đoán dấu is off creates the file that opens it.
        if (!options_.opensDiacritics())
            openDiacritics();
        if (!diacritics_)
            return {"closed", ""};
        const ngosen::UniqueCPtr<char> error(DiacriticsLoadMine(diacritics_.handle()));
        if (error) {
            NGOSEN_WARN(std::string("Could not read your own words: ") + error.get());
            return {"failed", error.get()};
        }
        return {"loaded", ""};
    }

    std::string NgoSenEngine::chatShorthandList() const {
        const ngosen::UniqueCPtr<char> list(ShorthandList(chatShorthand_.handle()));
        return list ? list.get() : "";
    }

    std::pair<bool, std::string> NgoSenEngine::keepShorthandAsTyped(const std::string& key) {
        const ngosen::UniqueCPtr<char> error(ShorthandKeepAsTyped(chatShorthand_.handle(), key.c_str()));
        if (error) {
            NGOSEN_WARN(std::string("Could not keep a chat abbreviation as typed: ") + error.get());
            return {false, error.get()};
        }
        return {true, ""};
    }

    std::pair<bool, std::string> NgoSenEngine::expandShorthandAgain(const std::string& key) {
        const ngosen::UniqueCPtr<char> error(ShorthandExpandAgain(chatShorthand_.handle(), key.c_str()));
        if (error) {
            NGOSEN_WARN(std::string("Could not expand a chat abbreviation again: ") + error.get());
            return {false, error.get()};
        }
        return {true, ""};
    }

    bool NgoSenEngine::gnomePortalAnswered() const {
#ifdef NGOSEN_HAS_DBUS
        if (gnomeShell_)
            return gnomeShell_->portalAnswered();
#endif
        return false;
    }

    NgoSenEngine::~NgoSenEngine() {
        DiacriticsSave(diacritics_.handle(), 1);
        stop_flag_monitor.store(true, std::memory_order_release);
        if (mouse_thread.joinable()) {
            mouse_thread.join();
        }
        NGOSEN_INFO("Engine destroyed.");
    }

    std::vector<ngosen::KeymapEntry> NgoSenEngine::customKeymap() const {
        std::vector<ngosen::KeymapEntry> entries;
        if (config_.enableCustomKeymap.value()) {
            for (const auto& keymap : *customKeymap_.customKeymap) {
                entries.push_back({*keymap.key, *keymap.value});
            }
        }
        return entries;
    }

    void NgoSenEngine::reloadConfig() {
        RawConfig raw;
        readAsIni(raw, "conf/ngosen.conf");
        migrateLegacyMode(raw);
        const bool        saved    = std::filesystem::exists(userConfigDir() + "/ngosen.conf");
        const bool        upgraded = ngosen::upgradeSettings(raw, saved);
        const std::string release  = ngosen::releaseToAnnounce(raw, saved, NGOSEN_VERSION);
        config_.load(raw);
        if (upgraded || !release.empty())
            saveConfig();
        if (!release.empty())
            announceRelease(release);
        readAsIni(customKeymap_, CustomKeymapFile);
        // The file is changed as read: rows fcitx5 does not load stay in it.
        RawConfig macros;
        readAsIni(macros, MacroTableFile);
        if (scopeSavedSymbolMacros(macros) && !safeSaveAsIni(macros, MacroTableFile))
            NGOSEN_WARN("could not save the macro table");
        macroTables_.load(macros);
        loadMacroTables();
        readAsIni(appSwitchesTables_, AppSwitchFile);
        readAsIni(inputMethodApps_, InputMethodAppsFile);
        readAsIni(charsetApps_, CharsetAppsFile);
        if (config_.enableDictionary.value()) {
#if NGOSEN_USE_MODERN_FCITX_API
            auto fd = StandardPaths::global().open(StandardPathsType::PkgData, "ngosen/vietnamese.cm.dict");
#else
            auto fd = StandardPath::global().open(StandardPath::Type::PkgData, "ngosen/vietnamese.cm.dict", O_RDONLY);
#endif
            if (fd.isValid()) {
                dictionary_.reset(NewDictionary(fd.release()));
            }
        } else {
#if NGOSEN_USE_MODERN_FCITX_API
            auto paths = StandardPaths::global().locateAll(StandardPathsType::PkgData, "ngosen/vietnamese.cm.dict");
#else
            auto paths = StandardPath::global().locateAll(StandardPath::Type::PkgData, "ngosen/vietnamese.cm.dict");
#endif
            for (const auto& p : paths) {
#if NGOSEN_USE_MODERN_FCITX_API
                if (!isInHomeDirectory(p.string())) {
                    auto fd = fcitx::UnixFD(::open(p.c_str(), O_RDONLY));
                    if (fd.isValid()) {
                        dictionary_.reset(NewDictionary(fd.release()));
#else
                if (!isInHomeDirectory(p)) {
                    int fd = ::open(p.c_str(), O_RDONLY);
                    if (fd != -1) {
                        dictionary_.reset(NewDictionary(fd));
#endif
                        break;
                    }
                }
            }
        }
        loadWordList(englishWords_, "ngosen/english-common.txt", NewWordList);
        loadWordList(keepWords_, "ngosen/keep-words.txt", NewWordList);
        const bool hadShorthand = static_cast<bool>(chatShorthand_);
        loadWordList(chatShorthand_, "ngosen/chat-shorthand.tsv", NewShorthand);
        // Read once: a count the file could not take is still held here.
        if (chatShorthand_ && !hadShorthand)
            ShorthandKeepIn(chatShorthand_.handle(), keptShorthandFile().c_str());
        loadAppRules();
        loadVimApps();
        loadEnglishPrograms();
        loadLatexApps();
        loadWebTerminalApps();
        loadTeencodeApps();
        populateConfig();
    }

    // The list changes only with the package, so a settings reload keeps it.
    void NgoSenEngine::loadWordList(ngosen::CGoObject& list, const char* path, uintptr_t (*read)(uintptr_t fd)) {
        if (list)
            return;
#if NGOSEN_USE_MODERN_FCITX_API
        auto fd = StandardPaths::global().open(StandardPathsType::PkgData, path);
#else
        auto fd = StandardPath::global().open(StandardPath::Type::PkgData, path, O_RDONLY);
#endif
        if (fd.isValid())
            list.reset(read(fd.release()));
        else
            NGOSEN_WARN(std::string("Word list not found: ") + path);
    }

    // Opened once and kept when turned off: the table is read whole, and a field may still hold it.
    void NgoSenEngine::openDiacritics(bool evenIfOff) {
        const auto      dir = userDataDir();
        std::error_code error;
        // With Đoán dấu off, other rules must still leave the words the user added.
        const bool guardsMyWords = std::filesystem::exists(dir / "my-words", error);
        if (diacritics_ || (!options_.opensDiacritics() && !guardsMyWords && !evenIfOff))
            return;
        std::filesystem::create_directories(dir, error);
        // The dictionary learns from what the user typed; keep it from other users.
        std::filesystem::permissions(dir, std::filesystem::perms::owner_all, error);
        std::string table = (dir / "diacritics.timsen").string();
        // A directory the user cannot read must not stop the settings from loading.
        if (!std::filesystem::exists(table, error)) {
#if NGOSEN_USE_MODERN_FCITX_API
            table = StandardPaths::global().locate(StandardPathsType::PkgData, "ngosen/diacritics.timsen").string();
#else
            table = StandardPath::global().locate(StandardPath::Type::PkgData, "ngosen/diacritics.timsen");
#endif
        }
        diacriticsTable_          = table;
        const std::string extras  = namesBesideTable();
        const std::string learned = (dir / "learned-diacritics").string();
        diacritics_.reset(DiacriticsOpen(table.c_str(), extras.c_str(), learned.c_str()));
        if (!diacritics_) {
            NGOSEN_WARN("Đoán dấu has no table: put one at " + (dir / "diacritics.timsen").string());
            return;
        }
        if (const ngosen::UniqueCPtr<char> problem(DiacriticsProblem(diacritics_.handle())); problem)
            NGOSEN_WARN("Đoán dấu could not read what it learned, so it learns nothing new: " + std::string(problem.get()));
        if (const ngosen::UniqueCPtr<char> error(DiacriticsLoadMine(diacritics_.handle())); error)
            NGOSEN_WARN("Đoán dấu could not read your own words: " + std::string(error.get()));
        // Saving after every word would wear out the disk for little.
        constexpr uint64_t saveEveryUs = 5ULL * 60 * 1000 * 1000;
        saveDiacriticsTimer_ = instance_->eventLoop().addTimeEvent(CLOCK_MONOTONIC, ::fcitx::now(CLOCK_MONOTONIC) + saveEveryUs, 0, [this](EventSourceTime* source, uint64_t) {
            DiacriticsSave(diacritics_.handle(), 0);
            source->setNextInterval(saveEveryUs);
            source->setOneShot();
            return true;
        });
    }

    void NgoSenEngine::announceRelease(const std::string& release) {
#ifdef NGOSEN_HAS_NOTIFICATIONS
        NGOSEN_INFO("Announcing release " + release);
        // fcitx5 starts with the session; a notification sent before the desktop is up is lost.
        constexpr uint64_t delayUs = 5000000;
        announceTimer_             = instance_->eventLoop().addTimeEvent(CLOCK_MONOTONIC, ::fcitx::now(CLOCK_MONOTONIC) + delayUs, 0, [this, release](EventSourceTime*, uint64_t) {
            auto* addon = notifications();
            if (addon == nullptr) {
                NGOSEN_WARN("No notifications addon; release " + release + " is not announced");
                return false;
            }
            // It is shown only once, and Plasma keeps no history of an expired one, so it waits for the user.
            // The text names the release, so it changes with each feature release.
            constexpr int32_t neverExpire = 0;
            addon->call<INotifications::sendNotification>(
                "fcitx", 0, ngosenIconName, _("What's new in Ngó Sen?"), _("Version 1.23: save messages of several lines as macros, and type is for í. See What's new for more."),
                std::vector<std::string>{"open", _("Show")}, neverExpire, [](const std::string&) { startProcess({NGOSEN_SETTINGS_PATH, "--page", "whats-new"}); }, [](uint32_t) {});
            return false;
        });
#endif
    }

    void NgoSenEngine::announceLearning() {
#ifdef NGOSEN_HAS_NOTIFICATIONS
        const bool learning = diacritics_ && options_.learnsWords();
        if (!learning || *config_.learningAnnounced || (announceLearningTimer_ && announceLearningTimer_->isEnabled()))
            return;
        // Waits like announceRelease, for the desktop to come up.
        constexpr uint64_t delayUs = 5000000;
        announceLearningTimer_     = instance_->eventLoop().addTimeEvent(CLOCK_MONOTONIC, ::fcitx::now(CLOCK_MONOTONIC) + delayUs, 0, [this](EventSourceTime*, uint64_t) {
            // Learning may have been turned off while this waited.
            if (*config_.learningAnnounced || !options_.learnsWords())
                return false;
            auto* addon = notifications();
            if (addon == nullptr) {
                NGOSEN_WARN("No notifications addon; that Đoán dấu learns is not announced");
                return false;
            }
            constexpr int32_t neverExpire = 0;
            std::string       title, body;
            if (options_.guessDiacritics) {
                title = _("Đoán dấu adds marks as you type");
                body  = _("Words typed without marks get them. In most apps, Backspace right after the space "
                          "gives back what you typed. To guess better, it keeps the words you type with marks on this computer. See what "
                          "it learned, forget it or turn it off on the Typing page.");
            } else if (options_.fixTypos) {
                title = _("Ngó Sen fixes slipped keys as you type");
                body  = _("Words with a slipped key are fixed and keep the marks you typed. In most apps, Backspace right after the space "
                          "gives back what you typed. To fix better, it keeps the words you type with marks on this computer. See what "
                          "it learned, forget it or turn it off on the Typing page.");
            } else {
                title = _("Ngó Sen learns the words you type");
                body  = _("It keeps the words you type with marks on this computer and changes none of them, so that adding marks and "
                          "fixing typos guess better once you turn them on. See what it learned, forget it or turn it off on the "
                          "Typing page.");
            }
            addon->call<INotifications::sendNotification>(
                "fcitx", 0, "fcitx-ngosen", title, body, std::vector<std::string>{"open", _("Show")}, neverExpire,
                [](const std::string&) { startProcess({NGOSEN_SETTINGS_PATH, "--page", "typing"}); }, [](uint32_t) {});
            // Marked only once sent, so a session without notifications tries again next time.
            config_.learningAnnounced.setValue(true);
            saveConfig();
            return false;
        });
#endif
    }

    void NgoSenEngine::announceShorthand() {
#ifdef NGOSEN_HAS_NOTIFICATIONS
        if (!chatShorthand_ || !options_.chatShorthand || *config_.chatShorthandAnnounced)
            return;
        if (!awaitsShorthandUse_) {
            ShorthandAwaitUse(chatShorthand_.handle());
            awaitsShorthandUse_ = true;
        }
        const ngosen::UniqueCPtr<char> first(ShorthandTakeFirstUse(chatShorthand_.handle()));
        if (!first)
            return;
        awaitsShorthandUse_ = false;
        auto* addon         = notifications();
        if (addon == nullptr) {
            NGOSEN_WARN("No notifications addon; the first chat abbreviation is not announced");
            return;
        }
        std::string title = first.get();
        if (const auto tab = title.find('\t'); tab != std::string::npos)
            title.replace(tab, 1, " → ");
        constexpr int32_t neverExpire = 0;
        addon->call<INotifications::sendNotification>(
            "fcitx", 0, "fcitx-ngosen", title,
            _("Ngó Sen expanded a chat abbreviation. Press Backspace right after the space to get back what you typed. See the list or turn "
              "this off on the Quick typing page."),
            std::vector<std::string>{"open", _("Show")}, neverExpire, [](const std::string&) { startProcess({NGOSEN_SETTINGS_PATH, "--page", "macros"}); }, [](uint32_t) {});
        // Marked only once sent, so a session without notifications tries again next time.
        config_.chatShorthandAnnounced.setValue(true);
        saveConfig();
#endif
    }

    const Configuration* NgoSenEngine::getSubConfig(const std::string& path) const {
        if (path == "custom_keymap")
            return &customKeymap_;
        if (path == "ngosen-macro") {
            return &macroTables_;
        }
        if (path == "app_rules") {
            return &appRulesTables_;
        }
        if (path == "app_switches")
            return &appSwitchesTables_;
        if (path == "input_method_apps")
            return &inputMethodApps_;
        if (path == "charset_apps")
            return &charsetApps_;
        if (const auto* listed = const_cast<NgoSenEngine*>(this)->appListAt(path)) {
            std::vector<ngosenAppName> apps;
            {
                std::lock_guard<std::mutex> lock(appRulesMutex_);
                for (const auto& app : *listed) {
                    if (!keptFromWindow(app))
                        apps.emplace_back().app.setValue(app);
                }
            }
            std::sort(apps.begin(), apps.end(), [](const auto& a, const auto& b) { return *a.app < *b.app; });
            auto& table = appListTables_[path];
            table.apps.setValue(std::move(apps));
            return &table;
        }
        return nullptr;
    }

    void NgoSenEngine::setConfig(const RawConfig& config) {
        RawConfig migrated = config;
        migrateLegacyMode(migrated);
        ngosen::splitCapitals(migrated);
        // A settings window that read the marks before a notice went out writes the old ones back.
        const bool toldLearning = *config_.learningAnnounced, toldShorthand = *config_.chatShorthandAnnounced;
        // A restored backup carries the version it was made at; the upgrades must not run again.
        const int version = *config_.settingsVersion;
        config_.load(migrated, true);
        config_.settingsVersion.setValue(version);
        if (toldLearning)
            config_.learningAnnounced.setValue(true);
        if (toldShorthand)
            config_.chatShorthandAnnounced.setValue(true);
        saveConfig();
        populateConfig();
    }

    void NgoSenEngine::syncOptions() {
        auto& o                          = options_;
        o.inputMethod                    = config_.inputMethod.value();
        o.outputCharset                  = config_.outputCharset.value();
        o.convertFrom                    = config_.convertFrom.value();
        o.convertTo                      = config_.convertTo.value();
        o.convertCase                    = static_cast<int>(config_.convertCase.value());
        o.convertStripDiacritics         = config_.convertStripDiacritics.value();
        o.modernStyle                    = config_.modernStyle.value();
        o.freeMarking                    = config_.freeMarking.value();
        o.w2u                            = static_cast<int>(config_.w2u.value());
        o.bracketTransform               = static_cast<int>(config_.bracketTransform.value());
        o.timeFormat                     = config_.timeFormat.value();
        o.dateFormat                     = config_.dateFormat.value();
        o.autoNonVnRestore               = config_.autoNonVnRestore.value();
        o.preferEnglish                  = config_.preferEnglish.value();
        o.dropExtraKeys                  = config_.dropExtraKeys.value();
        o.enableMacro                    = config_.enableMacro.value();
        o.enableMacroInOffMode           = config_.enableMacroInOffMode.value() || hasEnglishMacro_;
        o.capitalizeMacro                = config_.capitalizeMacro.value();
        o.chatShorthand                  = config_.chatShorthand.value();
        o.chatShorthandInTerminals       = config_.chatShorthandInTerminals.value();
        o.autoCapitalizeAfterPunctuation = config_.autoCapitalizeAfterPunctuation.value();
        o.capitalizeStartOfText          = config_.capitalizeStartOfText.value();
        o.doubleSpaceToPeriod            = config_.doubleSpaceToPeriod.value();
        o.doubleHyphenToEmDash           = config_.doubleHyphenToEmDash.value();
        o.shortFinals                    = config_.shortFinals.value();
        o.shortOnsets                    = config_.shortOnsets.value();
        o.bianLevel                      = config_.bianLevel.value();
        o.bianHints                      = static_cast<ngosen::BianHints>(config_.bianHints.value());
        o.bianHintShorter                = config_.bianHintShorter.value();
        o.bianMendTone                   = config_.bianMendTone.value();
        o.bianWriteY                     = config_.bianWriteY.value();
        o.retypeAfterSwitch              = config_.retypeAfterSwitch.value();
        o.retoneSelection                = config_.retoneSelection.value();
        o.rawWordAfterSlash              = config_.rawWordAfterSlash.value();
        o.guessDiacritics                = config_.guessDiacritics.value();
        o.fixMisspellings                = config_.fixMisspellings.value();
        o.fixTypos                       = config_.fixTypos.value();
        o.guessInTerminals               = config_.guessInTerminals.value();
        o.learnDiacritics                = config_.learnDiacritics.value();
        switch (config_.lockWordModifier.value()) {
            case LockWordModifier::Shift: o.lockWordKey = ngosen::LockWordKey::Shift; break;
            case LockWordModifier::Ctrl: o.lockWordKey = ngosen::LockWordKey::Ctrl; break;
            case LockWordModifier::Alt: o.lockWordKey = ngosen::LockWordKey::Alt; break;
            case LockWordModifier::Disabled:
            default: o.lockWordKey = ngosen::LockWordKey::None; break;
        }
    }

    std::string NgoSenEngine::namesBesideTable() const {
        if (diacriticsTable_.empty())
            return "";
        // Only lists beside the table: a list made for another table can give marks it never had.
        return std::filesystem::path(diacriticsTable_).replace_filename("diacritics.names").string();
    }

    bool NgoSenEngine::seesClicksIn(const ngosen::Field& field) const {
        // GNOME Shell resets the field when its window is clicked or touched, before it passes on the next key.
        if (field.relayedByShell)
            return true;
#ifdef NGOSEN_HAS_DBUS
        // The extension reads the buttons at least every 50 ms, shorter than people hold a click.
        if (shellTellsClicks_ && gnomeShell_ && gnomeShell_->tellsClicks())
            return true;
        if (kwinClicks_ && kwinClicks_->tellsClicks())
            return true;
#endif
        return x11_clicks_watched.load(std::memory_order_acquire) && field.x11Window && (field.frontend == "xim" || field.frontend == "dbus");
    }

    uintptr_t NgoSenEngine::shellDiacritics() {
        // Tried once, so a missing table is not read again at every selection.
        if (!diacritics_ && !selectionTableTried_) {
            selectionTableTried_ = true;
            openDiacritics(true);
            // Opened for a selection while Đoán dấu is off: it learns nothing until it is on.
            if (diacritics_)
                DiacriticsSetLearning(diacritics_.handle(), options_.learnsWords() ? 1 : 0);
        }
        return diacritics_.handle();
    }

    void NgoSenEngine::populateConfig() {
        ngosen::setUiVietnamese(*config_.uiLanguage == UiLanguage::Vietnamese);
        loadMacroTables();
        syncOptions();
        openDiacritics();
        // Kept open while Đoán dấu is off, so it learns nothing then either.
        if (diacritics_) {
            DiacriticsSetLearning(diacritics_.handle(), options_.learnsWords() ? 1 : 0);
            DiacriticsSetKeptAfter(diacritics_.handle(), timesToKeep(options_.keepAfter));
        }
        announceLearning();
        announceShorthand();
        refreshEngine();
        refreshOption();
        updateInputMethodAction(activeContext_);
        updateCharsetAction(activeContext_);
        updateAction(nullptr, macroAction_, config_.enableMacro, _("Macro"));
        appSettingsAction_->setShortText(_("Settings for this app…"));
        settingsAction_->setShortText(_("Settings"));
        saveLogAction_->setShortText(_("Save typing log"));
        if (!factory_.registered())
            return;
        // The tray keeps showing the last field's menu while the settings window has focus.
        instance_->inputContextManager().foreach ([this](InputContext* ic) {
            const auto shown = ic->statusArea().actions(StatusGroup::InputMethod);
            if (std::find(shown.begin(), shown.end(), settingsAction_.get()) != shown.end())
                fillStatusArea(ic);
            return true;
        });
    }

    void NgoSenEngine::setSubConfig(const std::string& path, const RawConfig& config) {
        if (path == "custom_keymap") {
            customKeymap_.load(config, true);
            safeSaveAsIni(customKeymap_, CustomKeymapFile);
            refreshEngine();
        } else if (path == "ngosen-macro") {
            // A table restored from a backup made before scopes comes marked as not scoped yet.
            const auto* scoped = config.valueByPath("SymbolMacrosScoped");
            RawConfig   table  = config;
            if (scoped != nullptr && *scoped == "False")
                scopeSavedSymbolMacros(table);
            macroTables_.load(table, true);
            safeSaveAsIni(macroTables_, MacroTableFile);
            loadMacroTables();
            syncOptions();
            refreshEngine();
        } else if (path == "app_rules") {
            appRulesTables_.load(config, true);
            {
                std::lock_guard<std::mutex> lock(appRulesMutex_);
                for (auto it = appRules_.begin(); it != appRules_.end();) {
                    if (!isStartsWith(it->first, "ctx_")) {
                        it = appRules_.erase(it);
                    } else {
                        ++it;
                    }
                }
                for (const auto& rule : *appRulesTables_.rules) {
                    appRules_[*rule.app] = intToMode(*rule.mode);
                }
            }
            saveAppRules();
            refreshEngine();
        } else if (path == "app_switches") {
            appSwitchesTables_.load(config, true);
            // An empty list is Defaults, which forgets open windows without a name too.
            if (appSwitchesTables_.switches->empty())
                ctxSwitches_.clear();
            safeSaveAsIni(appSwitchesTables_, AppSwitchFile);
            refreshEngine();
        } else if (path == "input_method_apps" || path == "charset_apps") {
            const bool method = path == "input_method_apps";
            auto&      table  = method ? inputMethodApps_ : charsetApps_;
            table.load(config, true);
            safeSaveAsIni(table, method ? InputMethodAppsFile : CharsetAppsFile);
            applyAppSwitchesEverywhere();
        } else if (auto* listed = appListAt(path)) {
            ngosenAppNames table;
            table.load(config, true);
            {
                std::lock_guard<std::mutex> lock(appRulesMutex_);
                for (auto it = listed->begin(); it != listed->end();)
                    it = keptFromWindow(*it) ? std::next(it) : listed->erase(it);
                for (const auto& entry : *table.apps) {
                    // The file holds one name per line.
                    if (!entry.app->empty() && !keptFromWindow(*entry.app) && entry.app->find('\n') == std::string::npos)
                        listed->insert(*entry.app);
                }
            }
            if (listed == &vimApps_)
                saveVimApps();
            else if (listed == &latexApps_)
                saveLatexApps();
            else
                saveTeencodeApps();
            applyAppSwitchesEverywhere();
        }
    }

    // Unlike refreshEngine(), this keeps the word being typed.
    void NgoSenEngine::applyAppSwitchesEverywhere() {
        if (!factory_.registered())
            return;
        instance_->inputContextManager().foreach ([this](InputContext* ic) {
            applyAppSwitches(ic, getProgramName(ic));
            return true;
        });
    }

    void NgoSenEngine::applyAppSwitches(InputContext* ic, const std::string& appName) {
        auto* state = stateFor(ic);
        state->setVimKeys(vimModeFor(appName));
        state->setLatexOn(latexOnFor(appName));
        state->setTeencodeOn(teencodeOnFor(appName));
        state->setAppKeptOff(findAppRule(appName) == NgoSenMode::Off);
        state->setOwnTyping({ownInputMethod(appName), ownCharset(appName)});
        if (ic != activeContext_)
            return;
        updateInputMethodAction(ic);
        updateCharsetAction(ic);
        showAppSettingsEntry(ic, appName);
        ic->updateUserInterface(UserInterfaceComponent::StatusArea);
    }

    std::string NgoSenEngine::subMode(const InputMethodEntry& /*entry*/, InputContext& inputContext) {
        if (realMode == NgoSenMode::Off)
            return _("OFF");
        const std::string own = ownInputMethod(getProgramName(&inputContext));
        return own.empty() ? *config_.inputMethod : own;
    }

    void NgoSenEngine::activate(const InputMethodEntry& /*entry*/, InputContextEvent& event) {
        auto* ic = event.inputContext();
        if (dropStaleSurroundingText(ic))
            NGOSEN_INFO("Dropped stale surrounding text");
        static std::atomic<bool> mouseThreadStarted{false};
        if (!mouseThreadStarted.exchange(true))
            startMouseReset([this] {
                lastX11ClickUs_.store(ngosen::monotonicUs(), std::memory_order_release);
                clickDispatcher_.schedule([this] { pointerClicked(); });
            });

        if (ic->capabilityFlags().test(CapabilityFlag::Preedit))
            instance_->inputContextManager().setPreeditEnabledByDefault(true);

        identifyClient(ic);
        std::string appName = getProgramName(ic);
        NGOSEN_INFO("App name: " + appName);
        noteApp(appName);
        focusInUs_ = ngosen::monotonicUs();

        // Next to other input methods fcitx5 owns the switch, so picking Ngó Sen there means Vietnamese.
        // The group is checked first: a lone input method can be activated with a plain InputContextEvent.
        if (event.type() == EventType::InputContextSwitchInputMethod && instance_->inputMethodManager().currentGroup().inputMethodList().size() > 1 &&
            switchPickedByUser(static_cast<InputContextSwitchInputMethodEvent&>(event).reason())) {
            // An Off picked from the menu stays, as it did before apps had switches.
            if (switchesEachApp() && findAppRule(appName) != NgoSenMode::Off)
                setAppSwitch(appName, true);
            if (!*config_.vietnameseOn) {
                config_.vietnameseOn.setValue(true);
                saveConfig();
            }
        }

        const NgoSenMode targetMode = modeFor(appName);
        NGOSEN_INFO("Target mode: " + ngosen::ModeI18NAnnotation::toString(targetMode));

        activeContext_ = ic;
        applyAppSwitches(ic, appName);
        showMode(ic, targetMode, event.type() == EventType::InputContextFocusIn);
        stateFor(ic)->offerRetype();
    }

    void NgoSenEngine::showMode(InputContext* ic, NgoSenMode mode, bool isFocusIn) {
        stateFor(ic)->activate(mode, isFocusIn);
        ic->updateUserInterface(UserInterfaceComponent::StatusArea);
        ic->inputPanel().reset();
        ic->updateUserInterface(UserInterfaceComponent::InputPanel);
        if (realMode == NgoSenMode::Preedit)
            ic->updatePreedit();
        fillStatusArea(ic);
    }

    void NgoSenEngine::keyEvent(const InputMethodEntry& /*entry*/, KeyEvent& keyEvent) {
        auto* ic = keyEvent.inputContext();
        if (!keyEvent.isRelease())
            lastKeyPressUs_ = ngosen::monotonicUs();
        // The focus request that made fcitx5 load Ngó Sen came too early to be seen.
        if (identifyClient(ic)) {
            const std::string appName = getProgramName(ic);
            noteApp(appName);
            applyAppSwitches(ic, appName);
            applyAppMode(ic, appName);
        }
        dropStaleSurroundingText(ic);
        // Only a pressed key reaches the menu; a release may end a key held across a click.
        if (isModeMenuOpen(ic) && !keyEvent.isRelease()) {
            modeMenuQuietSince_ = ngosen::monotonicUs();
            menuClickTimer_.reset();
        }

        if (isModeMenuOpen(ic) && g_mouse_clicked.load(std::memory_order_acquire)) {
            closeModeMenuPanel(ic, true);
        }

        if (handleToggleKey(keyEvent))
            return;

#ifdef NGOSEN_HAS_DBUS
        // A typed letter leaves a word that a click, which a Wayland app tells no one, would strand.
        if (shellTellsClicks_ && !keyEvent.isRelease() && keyEvent.key().isSimple()) {
            gnomeShell_->watchClicks();
            kwinClicks_->watchClicks();
        }
#endif

        // A terminal password prompt gets the keys as typed, and they stay out of the typing log.
        if (stateFor(ic)->passesHiddenInput()) {
            if (isModeMenuOpen(ic))
                closeModeMenuPanel(ic, false);
            return;
        }

        if (isModeMenuOpen(ic) && handleModeMenuKey(keyEvent))
            return;

        if (keyEvent.isRelease() && keyEvent.rawKey().code() == convertKeyCode_)
            convertKeyAtUs_ = 0;
        if (!keyEvent.isRelease() && !config_.convertKey->empty() && keyEvent.key().checkKeyList(*config_.convertKey)) {
            // Holding the key down must not answer the question its press asked. GNOME Shell does not mark
            // repeats, so there a press soon after another without a release is one.
            constexpr uint64_t longestRepeatDelayUs = 3000000; // GNOME's settings go up to 2 seconds
            const uint64_t     now                  = ngosen::monotonicUs();
            const bool         held                 = keyEvent.rawKey().states().test(KeyState::Repeat) || now - convertKeyAtUs_ < longestRepeatDelayUs;
            convertKeyAtUs_                         = now;
            convertKeyCode_                         = keyEvent.rawKey().code();
            if (!held)
                convertKeyTaken_ = convertSelection(ic);
            if (convertKeyTaken_) {
                keyEvent.filterAndAccept();
                return;
            }
        }

        // In English the menu key types its character; ` is common in code and Markdown.
        // So does it in a terminal program kept in English, unless it is a shortcut, which types nothing.
        const auto menuKeyTypes = [&] { return !keyEvent.key().hasModifier() && stateFor(ic)->typesInEnglishProgram(); };
        if (realMode != NgoSenMode::Off && !keyEvent.isRelease() && !config_.modeMenuKey->empty() && keyEvent.key().checkKeyList(*config_.modeMenuKey) && !menuKeyTypes() &&
            modeMenuCanDraw(instance_->currentUI(), ic->frontend(), ic->display(), ic->capabilityFlags().test(CapabilityFlag::ClientSideInputPanel))) {
            openModeMenu(ic);
            keyEvent.filterAndAccept();
            return;
        }
        auto*                 state = stateFor(keyEvent.inputContext());
        ngosen::FcitxKeyPress press(keyEvent);
        state->keyEvent(press);
        if (awaitsShorthandUse_)
            announceShorthand();
    }

    bool modeMenuCanDraw(const std::string& currentUi, const std::string& frontend, const std::string& display, bool clientDrawsPanel) {
        // fcitx5's own panel has no surface to draw on for a field GNOME Shell relays on Wayland.
        return clientDrawsPanel || currentUi != "classicui" || frontend != "ibus" || !isStartsWith(display, "wayland:");
    }

    bool NgoSenEngine::handleModeMenuKey(KeyEvent& keyEvent) {
        if (keyEvent.isRelease())
            return true;
        auto*  ic       = keyEvent.inputContext();
        auto   menuList = std::dynamic_pointer_cast<CommonCandidateList>(ic->inputPanel().candidateList());
        KeySym keySym   = keyEvent.key().sym();
        // Shift or Ctrl pressed on its own starts a combination, so the menu waits for the next key.
        if (keyEvent.key().isModifier()) {
            keyEvent.filterAndAccept();
            return true;
        }
        // A key with Ctrl, Alt or Super is a shortcut: it closes the menu and never picks an item.
        if (keyEvent.key().states().testAny(KeyStates{KeyState::Ctrl, KeyState::Alt, KeyState::Super})) {
            // Passed on, the menu hotkey would open the menu again.
            const bool isMenuKey = keyEvent.key().checkKeyList(*config_.modeMenuKey);
            closeModeMenuPanel(ic, !isMenuKey);
            if (!isMenuKey)
                return false;
            keyEvent.filterAndAccept();
            return true;
        }

        switch (keySym) {
            case FcitxKey_Tab:
            case FcitxKey_Down: moveModeMenuCursor(ic, menuList.get(), 1); break;
            case FcitxKey_ISO_Left_Tab:
            case FcitxKey_Up: moveModeMenuCursor(ic, menuList.get(), -1); break;
            case FcitxKey_space:
            case FcitxKey_Return: {
                if (menuList && !menuList->empty()) {
                    int selectedIndex = menuList->globalCursorIndex();
                    if (selectedIndex < 0 || selectedIndex >= menuList->totalSize()) {
                        selectedIndex = 0;
                    }
                    menuList->candidateFromAll(selectedIndex).select(ic);
                }
                break;
            }
            case FcitxKey_Escape: closeModeMenuPanel(ic, false); break;
            default: return handleModeMenuPick(keyEvent);
        }
        keyEvent.filterAndAccept();
        return true;
    }

    bool NgoSenEngine::handleModeMenuPick(KeyEvent& keyEvent) {
        auto*      ic     = keyEvent.inputContext();
        KeySym     keySym = keyEvent.key().sym();

        const auto items = modeMenuItems();
        if (auto it = std::find_if(items.begin(), items.end(), [&](const auto& item) { return item.key == keySym; }); it != items.end()) {
            pickMenuItem(ic, *it);
        } else if (const auto& kl = *config_.modeMenuKey;
                   kl.size() == 1 && !kl[0].hasModifier() && !Key::keySymToUTF8(kl[0].sym()).empty() && keySym == typeKeyForModeMenuHotkey(kl[0].sym())) {
            closeModeMenuPanel(ic, true);
            ic->commitString(Key::keySymToUTF8(kl[0].sym()));
        } else if (keyEvent.key().checkKeyList(kl)) {
            // Passed on, a Shift hotkey would open the menu again.
            closeModeMenuPanel(ic, false);
        } else {
            // Any other key means the user went on typing.
            closeModeMenuPanel(ic, true);
            return false;
        }
        keyEvent.filterAndAccept();
        return true;
    }

    void NgoSenEngine::moveModeMenuCursor(InputContext* ic, CommonCandidateList* menuList, int delta) {
        if (!menuList || menuList->empty()) {
            return;
        }

        int totalSize = menuList->totalSize();
        if (totalSize <= 1) {
            return;
        }

        int cursorIndex = menuList->globalCursorIndex();
        if (cursorIndex < 0 || cursorIndex >= totalSize) {
            cursorIndex = 0;
        }

        int nextIndex = cursorIndex + delta;
        if (nextIndex < 0) {
            nextIndex = totalSize - 1;
        } else if (nextIndex >= totalSize) {
            nextIndex = 0;
        }

        menuList->setGlobalCursorIndex(nextIndex);
        ic->updateUserInterface(UserInterfaceComponent::InputPanel);
        closeModeMenuLater(ic);
    }

    bool NgoSenEngine::isModeMenuOpen(InputContext* ic) const {
        const auto list = modeMenuList_.lock();
        return list && ic->inputPanel().candidateList() == list;
    }

    void NgoSenEngine::closeModeMenuPanel(InputContext* ic, bool resetState) {
        ic->inputPanel().reset();
        ic->updateUserInterface(UserInterfaceComponent::InputPanel);
        if (resetState) {
            auto* state = stateFor(ic);
            state->commitBuffer();
            state->reset();
        }
    }

    void NgoSenEngine::pickMenuItem(InputContext* ic, const ModeMenuItem& item) {
        if (item.toggle != nullptr)
            (this->*item.toggle)(ic);
        else
            pickMenuMode(ic, item.mode);
    }

    void NgoSenEngine::pickMenuMode(InputContext* ic, NgoSenMode mode) {
        NGOSEN_INFO("Selected mode: " + ngosen::ModeI18NAnnotation::toString(mode));
        turnOnForPickedMode(mode);
        keepAppMode(currentConfigureApp_, mode);
        if (!isStartsWith(currentConfigureApp_, "ctx_")) {
            saveAppRules();
        }
        // A mode picked for the app wins over where the toggle key last left it.
        if (switchesEachApp())
            clearAppSwitch(currentConfigureApp_);

        closeModeMenuPanel(ic, true);
        setMode(mode, ic);
        showModeNotice(mode, ic);
    }

    bool NgoSenEngine::switchesEachApp() const {
        return *config_.toggleScope == ToggleScope::EachApp;
    }

    void NgoSenEngine::turnOnForPickedMode(NgoSenMode mode) {
        if (switchesEachApp() || mode == NgoSenMode::Off || *config_.vietnameseOn)
            return;
        config_.vietnameseOn.setValue(true);
        saveConfig();
    }

    bool NgoSenEngine::convertSelection(InputContext* ic) {
        std::string tip;
        int32_t     timeoutMs = 4000;
        switch (stateFor(ic)->convertSelection()) {
            case ngosen::ConvertResult::Converted: return true;
            case ngosen::ConvertResult::Refused: return false;
            case ngosen::ConvertResult::Unchanged: tip = _("The selected text is the same in both charsets. Check the charsets on the Convert page."); break;
            case ngosen::ConvertResult::NoSelection:
                // A selection too long for the app or fcitx5 looks the same as none.
                tip = _("Select the text to convert, then press the key again. Convert text longer than about 1,000 letters one part at a time.");
                break;
            case ngosen::ConvertResult::ConfirmRest: tip = _("The converted text is not before the cursor. Press the key again to add the rest of it here."); break;
            case ngosen::ConvertResult::ConfirmLong:
                tip = _("Not converted: more text may be selected than the app reports, and the rest would be lost. Select less than about 1,000 letters. If you did, press the "
                        "key again.");
                timeoutMs = 10000;
                break;
            case ngosen::ConvertResult::ConfirmUnreported:
                tip       = _("The app does not say whether this text is still selected. If it is, press the key again to convert it.");
                timeoutMs = 10000;
                break;
            case ngosen::ConvertResult::Busy: tip = _("Finish the word being typed, then press the key again."); break;
        }
        showConvertTip(tip, timeoutMs);
        return true;
    }

    void NgoSenEngine::conversionInterrupted() {
        showConvertTip(_("The rest of the text was not converted, as the cursor left the field. Click where the converted text ends, then press the key again to add it."), 10000);
    }

    void NgoSenEngine::showConvertTip(const std::string& tip, int32_t timeoutMs) {
        NGOSEN_INFO("Convert key: " + tip);
#ifdef NGOSEN_HAS_NOTIFICATIONS
        if (auto* addon = notifications()) {
            convertNotificationId_ = addon->call<INotifications::sendNotification>("fcitx", convertNotificationId_, ngosenIconName, _("Convert"), tip, std::vector<std::string>{},
                                                                                   timeoutMs, nullptr, nullptr);
        }
#else
        (void)timeoutMs;
#endif
    }

    void NgoSenEngine::openModeMenu(InputContext* ic) {
        NGOSEN_INFO("Mode menu key pressed");
        auto* state = stateFor(ic);
        menuProgram_.reset();
        if (state != nullptr) {
            menuProgram_ = state->programTyped();
            // A name that would not come back the same from its file.
            if (menuProgram_ && (menuProgram_->name.empty() || menuProgram_->name[0] == '#' || menuProgram_->name.find('\n') != std::string::npos))
                menuProgram_.reset();
            state->commitBuffer();
            state->reset();
            state->hideBianBox();
        }
        currentConfigureApp_ = getProgramName(ic);
        g_mouse_clicked.store(false, std::memory_order_release);
        setMode(modeFor(currentConfigureApp_), ic);
        showAppModeMenu(ic);
    }

    void NgoSenEngine::reset(const InputMethodEntry& /*entry*/, InputContextEvent& event) {
        NGOSEN_INFO("Reset engine");
        // The typing state may skip the reset below, which would leave the menu on screen.
        if (isModeMenuOpen(event.inputContext()))
            closeModeMenuPanel(event.inputContext(), false);
        auto* state = stateFor(event.inputContext());
        // Even a reset that keeps the open word may follow a cursor move.
        state->forgetTypedBreak(event.type() == EventType::InputContextFocusOut);
        if (!state->isEmptyHistory() && event.type() != EventType::InputContextFocusOut) {
            return;
        }

        if (event.type() == EventType::InputContextFocusOut)
            state->reset(true);
        else if (event.type() == EventType::InputContextReset)
            state->appReset();
    }

    void NgoSenEngine::deactivate(const InputMethodEntry& /*entry*/, InputContextEvent& event) {
        if (activeContext_ == event.inputContext())
            activeContext_ = nullptr;
        stateFor(event.inputContext())->deactivate(event.type() == EventType::InputContextFocusOut);
    }

    void NgoSenEngine::refreshEngine() {
        if (!factory_.registered())
            return;
        instance_->inputContextManager().foreach ([this](InputContext* ic) {
            auto* state = stateFor(ic);
            state->setEngine();
            applyAppSwitches(ic, getProgramName(ic));
            if (ic->hasFocus()) {
                // Re-resolve the focused window's rule; setEngine() must not
                // reset it to the global mode.
                setMode(modeFor(getProgramName(ic)), ic);
                state->reset();
            }
            return true;
        });
    }

    void NgoSenEngine::refreshOption() {
        if (!factory_.registered())
            return;
        instance_->inputContextManager().foreach ([this](InputContext* ic) {
            auto* state = stateFor(ic);
            state->setOption();
            if (ic->hasFocus())
                state->reset();
            return true;
        });
    }

    void NgoSenEngine::initChoiceMenu(std::unique_ptr<SimpleAction>& action, std::vector<std::unique_ptr<SimpleAction>>& choices, std::unique_ptr<Menu>& menu,
                                      const std::string& actionId, const std::string& text, const std::string& iconName, const std::vector<std::string>& names,
                                      const std::function<void(InputContext*, const std::string&)>& pick, UserInterfaceManager& uiManager) {
        action = std::make_unique<SimpleAction>();
        action->setShortText(text);
        action->setIcon(iconName);
        uiManager.registerAction(actionId, action.get());
        menu = std::make_unique<Menu>();
        action->setMenu(menu.get());
        for (const auto& name : names) {
            choices.emplace_back(std::make_unique<SimpleAction>());
            auto* choice = choices.back().get();
            choice->setShortText(name);
            uiManager.registerAction(stringutils::concat(actionId, "-", name), choice);
            connections_.emplace_back(choice->connect<SimpleAction::Activated>([pick, name](InputContext* ic) { pick(ic, name); }));
            menu->addAction(choice);
        }
    }

    // Kimpanel shows neither check marks nor submenu arrows, so the current choice is spelled out,
    // without a colon: kimpanel splits an entry's fields on it.
    void NgoSenEngine::checkChoice(SimpleAction& parent, const std::string& title, const std::vector<std::unique_ptr<SimpleAction>>& choices, const std::string& actionId,
                                   const std::string& current, const std::string& own, InputContext* ic) {
        parent.setShortText(stringutils::concat(title, " (", current, own.empty() || own == current ? "" : ", " + stringutils::replaceAll(_("{} in this app"), "{}", own), ")"));
        if (ic != nullptr)
            parent.update(ic);
        const auto prefix = stringutils::concat(actionId, "-");
        for (const auto& action : choices) {
            // An action whose id was taken elsewhere is left unregistered, with no name.
            if (!isStartsWith(action->name(), prefix))
                continue;
            const auto name = action->name().substr(prefix.size());
            action->setShortText(name == current ? stringutils::concat("✔ ", name) : name);
            if (ic != nullptr)
                action->update(ic);
        }
    }

    void NgoSenEngine::updateCharsetAction(InputContext* ic) {
        checkChoice(*charsetAction_, _("Charset"), charsetSubAction_, CharsetActionId, *config_.outputCharset, ic != nullptr ? ownCharset(getProgramName(ic)) : "", ic);
    }

    void NgoSenEngine::updateInputMethodAction(InputContext* ic) {
        checkChoice(*inputMethodAction_, _("Input Method"), inputMethodSubAction_, InputMethodActionId, *config_.inputMethod,
                    ic != nullptr ? ownInputMethod(getProgramName(ic)) : "", ic);
    }

    void NgoSenEngine::updateVietnameseAction(InputContext* ic) {
        if (!vietnameseAction_)
            return;
        vietnameseAction_->setShortText((realMode != NgoSenMode::Off ? "✔ " : "✖ ") + std::string(_("Vietnamese")));
        if (ic != nullptr)
            vietnameseAction_->update(ic);
    }

    void NgoSenEngine::fillStatusArea(InputContext* ic) {
        updateVietnameseAction(nullptr);
        auto& statusArea = ic->statusArea();
        statusArea.clearGroup(StatusGroup::InputMethod);
        const bool appListed = canHaveOwnSettings(getProgramName(ic));
        for (auto* action : menuEntries_)
            if (appListed || action != appSettingsAction_.get())
                statusArea.addAction(StatusGroup::InputMethod, action);
        ic->updateUserInterface(UserInterfaceComponent::StatusArea);
    }

    // The app may be named only after its field got the menu.
    void NgoSenEngine::showAppSettingsEntry(InputContext* ic, const std::string& appName) {
        const auto shown = ic->statusArea().actions(StatusGroup::InputMethod);
        const auto has   = [&shown](Action* action) { return std::find(shown.begin(), shown.end(), action) != shown.end(); };
        if (has(settingsAction_.get()) && has(appSettingsAction_.get()) != canHaveOwnSettings(appName))
            fillStatusArea(ic);
    }

    void NgoSenEngine::loadAppRules() {
        {
            std::lock_guard<std::mutex>                 lock(appRulesMutex_);
            std::unordered_map<std::string, NgoSenMode> ctxRules;
            for (const auto& [app, mode] : appRules_) {
                if (isStartsWith(app, "ctx_")) {
                    ctxRules[app] = mode;
                }
            }
            appRules_ = std::move(ctxRules);
        }
        auto loadFromFile = [this](const std::string& path) {
            if (path.empty()) {
                NGOSEN_WARN("App rules path is empty, skipping load");
                return;
            }
            std::ifstream file(path);
            if (!file.is_open())
                return;

            std::unordered_map<std::string, NgoSenMode> tempRules;
            std::string                                 line;
            while (std::getline(file, line)) {
                if (line.empty() || line[0] == '#')
                    continue;
                auto delimiterPos = line.find('=');
                if (delimiterPos != std::string::npos) {
                    std::string app  = line.substr(0, delimiterPos);
                    std::string mode = line.substr(delimiterPos + 1);
                    // Older versions saved this for every app on GNOME; see getProgramName.
                    if (app == "gnome-shell")
                        continue;
                    try {
                        tempRules[app] = intToMode(std::stoi(mode));
                    } catch (const std::exception&) { NGOSEN_WARN("Invalid mode value for app: " + app); }
                }
            }
            file.close();

            std::lock_guard<std::mutex> lock(appRulesMutex_);
            for (const auto& [app, mode] : tempRules) {
                appRules_[app] = mode;
            }
        };
        loadFromFile(appRulesPath_);

        std::lock_guard<std::mutex> lock(appRulesMutex_);
        std::vector<ngosenAppRule>  rules;
        for (const auto& pair : appRules_) {
            if (pair.first.find("ctx_") == 0)
                continue;
            ngosenAppRule rule;
            rule.app.setValue(pair.first);
            rule.mode.setValue(modeToInt(pair.second));
            rules.push_back(std::move(rule));
        }
        appRulesTables_.rules.setValue(std::move(rules));
    }

    void NgoSenEngine::saveAppRules() const {
        std::ostringstream file;
        file << "# Ngó Sen Per-App Configuration\n";
        file << "# 0 = Off, 2 = Sen (1, 3, 4, 6 and 8 are read as Sen too), 5 = Preedit\n";
        {
            std::lock_guard<std::mutex> lock(appRulesMutex_);
            for (const auto& pair : appRules_) {
                if (!isStartsWith(pair.first, "ctx_"))
                    file << pair.first << "=" << modeToInt(pair.second) << "\n";
            }
        }
        if (!ngosen::replaceFile(appRulesPath_, file.str()))
            NGOSEN_WARN("Could not save " + appRulesPath_);
    }

    NgoSenMode NgoSenEngine::modeFor(const std::string& appName) const {
        const auto rule = findAppRule(appName);
        if (!switchesEachApp()) {
            // OFF from the menu keeps the app in English; Sen and Preedit only pick how Vietnamese is typed.
            if (rule == NgoSenMode::Off || !*config_.vietnameseOn)
                return NgoSenMode::Off;
            return rule ? *rule : vietnameseModeFor(appName);
        }
        // Until the toggle key is pressed in the app, its rule says whether it types Vietnamese.
        const bool on = findAppSwitch(appName).value_or(rule ? *rule != NgoSenMode::Off : *config_.vietnameseOn);
        if (!on)
            return NgoSenMode::Off;
        if (rule && *rule != NgoSenMode::Off)
            return *rule;
        return vietnameseModeFor(appName);
    }

    bool switchPickedByUser(InputMethodSwitchedReason reason) {
        using Reason = InputMethodSwitchedReason;
        return reason == Reason::Trigger || reason == Reason::AltTrigger || reason == Reason::Enumerate || reason == Reason::Activate || reason == Reason::Other;
    }

    NgoSenMode NgoSenEngine::defaultModeFor(const std::string& appName) const {
        return *config_.vietnameseOn ? vietnameseModeFor(appName) : NgoSenMode::Off;
    }

    NgoSenMode NgoSenEngine::vietnameseModeFor(const std::string& appName) const {
        return vietnameseModeFor(appName, shellClicksUntold_);
    }

    NgoSenMode NgoSenEngine::vietnameseModeFor(const std::string& appName, bool clicksUntold) const {
        const NgoSenMode mode    = vietnameseMode();
        const bool       preedit = typesInPreeditByDefault(appName) || (clicksUntold && ngosen::typesInPreeditWithoutClickReports(appName));
        return mode == NgoSenMode::Sen && preedit ? NgoSenMode::Preedit : mode;
    }

    namespace {
        // An entry may still carry IBus's "gtk3-im:" spelling of the app. Each name is tried as written
        // first, so a "foo.desktop" entry still overrides "foo"; between two prefixed ones the choice is fixed.
        template <typename Saved, typename NameOf>
        std::optional<std::string> savedSpelling(const Saved& saved, const std::string& appName, NameOf nameOf) {
            const std::string bareName = stripDesktopSuffix(appName);
            for (const std::string* name : {&appName, &bareName}) {
                if (name == &bareName && bareName == appName)
                    break;
                std::optional<std::string> prefixed;
                for (const auto& item : saved) {
                    const std::string& savedName = nameOf(item);
                    if (savedName == *name)
                        return savedName;
                    if (stripImClientPrefix(savedName) == *name && (!prefixed || savedName < *prefixed))
                        prefixed = savedName;
                }
                if (prefixed)
                    return prefixed;
            }
            return std::nullopt;
        }

        bool spellsApp(const std::string& savedName, const std::string& appName) {
            return savedName == appName || stripImClientPrefix(savedName) == appName;
        }
    } // namespace

    std::optional<std::string> NgoSenEngine::appRuleName(const std::string& appName) const {
        std::lock_guard<std::mutex> lock(appRulesMutex_);
        return savedSpelling(appRules_, appName, [](const auto& rule) -> const std::string& { return rule.first; });
    }

    std::optional<NgoSenMode> NgoSenEngine::findAppRule(const std::string& appName) const {
        const auto name = appRuleName(appName);
        if (!name)
            return std::nullopt;
        std::lock_guard<std::mutex> lock(appRulesMutex_);
        const auto                  it = appRules_.find(*name);
        return it == appRules_.end() ? std::nullopt : std::optional<NgoSenMode>(it->second);
    }

    namespace {
        const std::string& itself(const std::string& name) {
            return name;
        }

        bool listsApp(const std::unordered_set<std::string>& apps, const std::string& appName) {
            return savedSpelling(apps, appName, itself).has_value();
        }

        // Windows without a name are never saved, so they keep their entry while they are open.
        void readAppList(const std::string& path, std::unordered_set<std::string>& apps) {
            std::ifstream file(path);
            std::string   line;
            for (auto it = apps.begin(); it != apps.end();)
                it = isStartsWith(*it, "ctx_") ? std::next(it) : apps.erase(it);
            while (std::getline(file, line)) {
                if (!line.empty() && line[0] != '#')
                    apps.insert(line);
            }
        }

        // Fields without an app name of their own are left out; they are new in every session.
        void writeAppList(const std::string& path, const char* header, const std::unordered_set<std::string>& apps) {
            std::ostringstream file;
            file << header << "\n";
            for (const auto& app : apps) {
                if (!isStartsWith(app, "ctx_"))
                    file << app << "\n";
            }
            if (!ngosen::replaceFile(path, file.str()))
                NGOSEN_WARN("Could not save " + path);
        }

        // Returns true when the app is in the list afterwards.
        bool flipApp(std::unordered_set<std::string>& apps, const std::string& appName) {
            const std::string bareName = stripDesktopSuffix(appName);
            size_t            erased   = 0;
            for (auto it = apps.begin(); it != apps.end();) {
                const bool spelled = spellsApp(*it, appName) || spellsApp(*it, bareName);
                erased += spelled ? 1 : 0;
                it = spelled ? apps.erase(it) : std::next(it);
            }
            if (erased == 0)
                apps.insert(appName);
            return erased == 0;
        }
    } // namespace

    bool NgoSenEngine::vimModeFor(const std::string& appName) const {
        std::lock_guard<std::mutex> lock(appRulesMutex_);
        return listsApp(vimApps_, appName);
    }

    void NgoSenEngine::loadVimApps() {
        std::lock_guard<std::mutex> lock(appRulesMutex_);
        readAppList(vimAppsPath_, vimApps_);
    }

    // Programs in a terminal, one per line, by the name of their executable.
    void NgoSenEngine::loadEnglishPrograms() {
        std::ifstream         file(englishProgramsPath_);
        std::set<std::string> names;
        for (std::string line; std::getline(file, line);)
            if (!line.empty() && line[0] != '#')
                names.insert(line);
        setEnglishPrograms(std::move(names));
    }

    void NgoSenEngine::saveEnglishPrograms() const {
        std::string file = "# Terminal programs that get the keys as typed, one per line\n";
        for (const auto& name : englishPrograms())
            file += name + "\n";
        if (!ngosen::replaceFile(englishProgramsPath_, file))
            NGOSEN_WARN("Could not save " + englishProgramsPath_);
    }

    void NgoSenEngine::toggleProgram(InputContext* ic) {
        auto names = englishPrograms();
        if (menuProgram_->english) {
            names.erase(menuProgram_->name);
            stateFor(ic)->takeVietnameseAgain(menuProgram_->name);
        } else {
            names.insert(menuProgram_->name);
            stateFor(ic)->keepInEnglish(menuProgram_->name);
        }
        setEnglishPrograms(std::move(names));
        saveEnglishPrograms();
        closeModeMenuPanel(ic, true);
    }

    // A file of its own, so the app rules file stays readable by versions without Vim mode.
    void NgoSenEngine::saveVimApps() const {
        std::lock_guard<std::mutex> lock(appRulesMutex_);
        writeAppList(vimAppsPath_, "# Apps where Ngó Sen follows Vim's normal-mode keys, one per line", vimApps_);
    }

    bool NgoSenEngine::latexOnFor(const std::string& appName) const {
        std::lock_guard<std::mutex> lock(appRulesMutex_);
        return listsApp(latexApps_, appName);
    }

    void NgoSenEngine::loadLatexApps() {
        std::lock_guard<std::mutex> lock(appRulesMutex_);
        readAppList(latexAppsPath_, latexApps_);
    }

    void NgoSenEngine::saveLatexApps() const {
        std::lock_guard<std::mutex> lock(appRulesMutex_);
        writeAppList(latexAppsPath_, "# Apps where Ngó Sen turns LaTeX commands into symbols, one per line", latexApps_);
    }

    // Off by default: \alpha must stay as typed where people write LaTeX itself.
    void NgoSenEngine::toggleLatex(InputContext* ic) {
        bool on = false;
        {
            std::lock_guard<std::mutex> lock(appRulesMutex_);
            on = flipApp(latexApps_, currentConfigureApp_);
        }
        saveLatexApps();
        stateFor(ic)->setLatexOn(on);
        closeModeMenuPanel(ic, true);
    }

    void NgoSenEngine::loadWebTerminalApps() {
        std::unordered_set<std::string> saved;
        readAppList(webTerminalAppsPath_, saved);
        ngosen::EngineResources::loadWebTerminalApps(saved);
    }

    // Deleting the file makes Ngó Sen learn these apps again. GNOME Shell's "window:N" names last one session.
    void NgoSenEngine::webTerminalAppsChanged() {
        std::unordered_set<std::string> apps;
        for (const auto& app : webTerminalApps_) {
            if (!isStartsWith(app, "window:"))
                apps.insert(app);
        }
        writeAppList(webTerminalAppsPath_, "# Apps where Ngó Sen found an xterm.js terminal, one per line", apps);
    }

    void NgoSenEngine::toggleVimMode(InputContext* ic) {
        bool on = false;
        {
            std::lock_guard<std::mutex> lock(appRulesMutex_);
            on = flipApp(vimApps_, currentConfigureApp_);
        }
        saveVimApps();
        stateFor(ic)->setVimKeys(on);
        closeModeMenuPanel(ic, true);
    }

    NgoSenMode NgoSenEngine::vietnameseMode() const {
        return config_.mode.value() == NgoSenMode::Off ? NgoSenMode::Sen : config_.mode.value();
    }

    NgoSenMode NgoSenEngine::globalMode() const {
        return *config_.vietnameseOn ? vietnameseMode() : NgoSenMode::Off;
    }

    bool NgoSenEngine::isToggleKey(const Key& key) const {
        return !config_.toggleKey->empty() && key.checkKeyList(*config_.toggleKey);
    }

    // A long hold, such as Ctrl+Shift+click, is not a tap. fcitx5's default limit for modifier-only
    // keys is too short for people who tap Ctrl+Shift slowly (#951); a longer one set there still counts.
    bool NgoSenEngine::heldTooLong([[maybe_unused]] uint64_t since) const {
#if NGOSEN_USE_MODERN_FCITX_API
        constexpr uint64_t holdLimitUs = 1000000;
        return now(CLOCK_MONOTONIC) - since > holdLimitUs && !instance_->globalConfig().checkModifierOnlyKeyTimeout(since);
#else
        return false;
#endif
    }

    bool NgoSenEngine::handleToggleKey(KeyEvent& keyEvent) {
        const Key& key = keyEvent.key();
        if (keyEvent.isRelease()) {
            if (!key.isModifier())
                return false;
            const bool otherHeld = otherModifierHeld(key);
            // Shift switches as it comes up, so tapping it again with Ctrl still held switches back.
            const bool isShift = key.sym() == FcitxKey_Shift_L || key.sym() == FcitxKey_Shift_R;
            if (otherHeld && !(toggleTapArmed_ && toggleTapIsCtrlShift_ && isShift))
                return false;
            if (std::exchange(toggleTapArmed_, false) && !heldTooLong(toggleTapTime_)) {
                // Wait for the last modifier, or the retype's XTEST backspaces reach the app as Ctrl+BackSpace.
                retypeOnRelease_ = realMode == NgoSenMode::Off && otherHeld;
                toggleVietnamese(keyEvent.inputContext(), !otherHeld);
                return true;
            }
            if (retypeOnRelease_ && !otherHeld) {
                retypeOnRelease_ = false;
                stateFor(keyEvent.inputContext())->offerRetype();
            }
            return false;
        }
        if (!isToggleKey(key)) {
            toggleTapArmed_  = false;
            retypeOnRelease_ = false;
            return false;
        }
        // A modifier-only key such as Ctrl+Shift would otherwise fire inside Ctrl+Shift+T.
        if (key.isModifier()) {
            // A held key repeats; the hold counts from the first press.
            if (!toggleTapArmed_)
                toggleTapTime_ = now(CLOCK_MONOTONIC);
            toggleTapArmed_       = true;
            const KeyStates held  = (key.states() | Key::keySymToStates(key.sym())) & KeyStates{KeyState::Ctrl_Alt_Shift, KeyState::Super};
            toggleTapIsCtrlShift_ = held == KeyStates{KeyState::Ctrl, KeyState::Shift};
            return false;
        }
        // Ctrl+Space: offer the retype once Ctrl is up too.
        retypeOnRelease_ = realMode == NgoSenMode::Off && otherModifierHeld(key);
        toggleVietnamese(keyEvent.inputContext(), !retypeOnRelease_);
        keyEvent.filterAndAccept();
        return true;
    }

    void NgoSenEngine::toggleVietnamese(InputContext* ic, bool offerRetype) {
        const std::string app         = getProgramName(ic);
        const bool        pinnedOff   = !switchesEachApp() && findAppRule(app) == NgoSenMode::Off;
        const bool        menuWasOpen = isModeMenuOpen(ic);
        if (!pinnedOff && explainEnglishProgram(ic))
            return;
        if (menuWasOpen) {
            closeModeMenuPanel(ic, true);
        } else if (auto* state = stateFor(ic)) {
            // Finish the word being typed in the mode it was typed in.
            state->commitBuffer();
            state->reset();
        }
        if (pinnedOff) {
            if (!menuWasOpen)
                explainPinnedOff(ic, app);
            return;
        }
        const bool turnOn = switchesEachApp() ? realMode == NgoSenMode::Off : !*config_.vietnameseOn;
        if (switchesEachApp())
            setAppSwitch(app, turnOn);
        // Apps never switched in follow the last switch.
        config_.vietnameseOn.setValue(turnOn);
        saveConfig();
        const NgoSenMode mode = modeFor(app);
        NGOSEN_INFO(std::string("Toggle key: ") + (turnOn ? "Vietnamese" : "English") + " in " + app);
        // Keys typed raw after a switch to English look in the typing log like a field Ngó Sen gave up on.
        // An app with no name is known by its context's address, which has no place in a shared log.
        recorder_.add("toggle", std::string(turnOn ? "Vietnamese" : "English") + " in " + (isStartsWith(app, "ctx_") ? "an app with no name" : app));
        setMode(mode, ic);
#if NGOSEN_USE_MODERN_FCITX_API
        instance_->showCustomInputMethodInformation(ic, turnOn ? "vi" : "en");
#else
        // Shows "Ngó Sen (OFF)" or the input method; older fcitx5 has no custom text here.
        instance_->showInputMethodInformation(ic);
#endif
        if (turnOn && offerRetype)
            stateFor(ic)->offerRetype();
    }

    // As explainPinnedOff(), for a terminal program: the menu that opens can give it Vietnamese again.
    bool NgoSenEngine::explainEnglishProgram(InputContext* ic) {
        if (isModeMenuOpen(ic)) {
            if (!menuProgram_ || !menuProgram_->english)
                return false;
            closeModeMenuPanel(ic, true);
            return true;
        }
        if (!stateFor(ic)->typesInEnglishProgram() ||
            !modeMenuCanDraw(instance_->currentUI(), ic->frontend(), ic->display(), ic->capabilityFlags().test(CapabilityFlag::ClientSideInputPanel)))
            return false;
        const auto program = stateFor(ic)->programTyped();
        if (!program || !program->english)
            return false;
        openModeMenu(ic);
        return true;
    }

    // Switching every app from here would leave this one in English anyway; the menu can change its OFF.
    void NgoSenEngine::explainPinnedOff(InputContext* ic, const std::string& app) {
        NGOSEN_INFO("Toggle key in " + app + ", which the menu keeps in English");
        if (modeMenuCanDraw(instance_->currentUI(), ic->frontend(), ic->display(), ic->capabilityFlags().test(CapabilityFlag::ClientSideInputPanel))) {
            openModeMenu(ic);
            return;
        }
#ifdef NGOSEN_HAS_NOTIFICATIONS
        // The panel the menu would use cannot draw here either.
        if (auto* addon = notifications()) {
            constexpr int32_t timeoutMs = 6000;
            pinnedOffNotificationId_    = addon->call<INotifications::sendNotification>(
                "fcitx", pinnedOffNotificationId_, ngosenIconName, _("This app is set to English"),
                _("To use the toggle key here, go to Settings → Per app → Switch Applies To and choose Each app."), std::vector<std::string>{}, timeoutMs, nullptr, nullptr);
        }
#endif
    }

    std::optional<bool> NgoSenEngine::toggleFromShortcut() {
        // Modifiers still held come up after this, and their release must not count as a tap of the toggle key.
        toggleTapArmed_  = false;
        retypeOnRelease_ = false;
        // Longer than desktops wait before a held key starts repeating.
        constexpr uint64_t repeatWindowUs = 700000;
        const uint64_t     now            = ::ngosen::monotonicUs();
        const bool         repeats        = shortcutCallTime_ != 0 && now - shortcutCallTime_ < repeatWindowUs;
        shortcutCallTime_                 = now;
        if (!repeats)
            shortcutAnswer_ = switchFromShortcut();
        return shortcutAnswer_;
    }

    std::optional<bool> NgoSenEngine::switchFromShortcut() {
        InputContext* focused = nullptr;
        instance_->inputContextManager().foreachFocused([&focused](InputContext* ic) {
            focused = ic;
            return false;
        });
        if (focused == nullptr) {
            toggleWithoutField();
            return *config_.vietnameseOn;
        }
        const std::string inputMethod = instance_->inputMethod(focused);
        if (!inputMethod.empty() && inputMethod != "ngosen") {
            // Typed before this field left Ngó Sen; activating it would offer to retype that.
            stateFor(focused)->forgetKeysWhileOff();
            // As picking Ngó Sen in the tray, which turns Vietnamese on; fcitx5 refuses it outside the group.
            instance_->setCurrentInputMethod(focused, "ngosen", true);
            if (instance_->inputMethod(focused) != "ngosen")
                return std::nullopt;
            return realMode != NgoSenMode::Off;
        }
        // No retype: XTEST backspaces sent while the shortcut is held reach the app as Alt+BackSpace.
        toggleVietnamese(focused, false);
        return realMode != NgoSenMode::Off;
    }

    void NgoSenEngine::toggleWithoutField() {
        config_.vietnameseOn.setValue(!*config_.vietnameseOn);
        recorder_.add("toggle", std::string(*config_.vietnameseOn ? "Vietnamese" : "English") + " with no field focused");
        saveConfig();
        setMode(globalMode(), nullptr);
        // The tray redraws only for a field, which setMode lacks here; once the most recent one is
        // closed, any open field (the panel's own on Plasma) still makes it redraw.
        auto&         fields = instance_->inputContextManager();
        InputContext* recent = fields.mostRecentInputContext();
        if (recent == nullptr)
            fields.foreach ([&recent](InputContext* ic) {
                recent = ic;
                return false;
            });
        if (recent != nullptr)
            recent->updateUserInterface(UserInterfaceComponent::StatusArea);
    }

    void NgoSenEngine::setAppRule(const std::string& appName, NgoSenMode mode) {
        auto rules = *appRulesTables_.rules;

        bool found = false;
        for (auto& rule : rules) {
            if (*rule.app == appName) {
                rule.mode.setValue(modeToInt(mode));
                found = true;
                break;
            }
        }

        if (!found) {
            ngosenAppRule newRule;
            newRule.app.setValue(appName);
            newRule.mode.setValue(modeToInt(mode));
            rules.push_back(std::move(newRule));
        }

        {
            std::lock_guard<std::mutex> lock(appRulesMutex_);
            appRules_[appName] = mode;
        }
        appRulesTables_.rules.setValue(std::move(rules));
    }

    std::optional<std::string> NgoSenEngine::appSwitchName(const std::string& appName) const {
        if (isStartsWith(appName, "ctx_"))
            return ctxSwitches_.count(appName) > 0 ? std::optional<std::string>(appName) : std::nullopt;
        return savedSpelling(*appSwitchesTables_.switches, appName, [](const auto& entry) -> const std::string& { return *entry.app; });
    }

    std::optional<bool> NgoSenEngine::findAppSwitch(const std::string& appName) const {
        const auto name = appSwitchName(appName);
        if (!name)
            return std::nullopt;
        if (isStartsWith(*name, "ctx_"))
            return ctxSwitches_.at(*name);
        for (const auto& entry : *appSwitchesTables_.switches) {
            if (*entry.app == *name)
                return *entry.vietnamese;
        }
        return std::nullopt;
    }

    // Empty also for a value this version does not know, as a hand-edited file or a newer backup may hold.
    std::string NgoSenEngine::ownChoice(const ngosenAppChoices& table, const std::string& appName, const std::vector<std::string>& known) {
        const auto name = savedSpelling(*table.apps, appName, [](const auto& entry) -> const std::string& { return *entry.app; });
        if (!name)
            return {};
        for (const auto& entry : *table.apps) {
            if (*entry.app == *name)
                return std::find(known.begin(), known.end(), *entry.value) != known.end() ? *entry.value : std::string();
        }
        return {};
    }

    std::string NgoSenEngine::ownInputMethod(const std::string& appName) const {
        return ownChoice(inputMethodApps_, appName, imNames_);
    }

    std::string NgoSenEngine::ownCharset(const std::string& appName) const {
        return ownChoice(charsetApps_, appName, charsets_);
    }

    void NgoSenEngine::setAppSwitch(const std::string& appName, bool vietnamese) {
        if (isStartsWith(appName, "ctx_")) {
            ctxSwitches_[appName] = vietnamese;
            return;
        }
        auto switches = *appSwitchesTables_.switches;
        auto it       = std::find_if(switches.begin(), switches.end(), [&appName](const auto& entry) { return *entry.app == appName; });
        if (it == switches.end()) {
            ngosenAppSwitch entry;
            entry.app.setValue(appName);
            entry.vietnamese.setValue(vietnamese);
            switches.push_back(std::move(entry));
        } else if (*it->vietnamese == vietnamese) {
            return;
        } else {
            it->vietnamese.setValue(vietnamese);
        }
        appSwitchesTables_.switches.setValue(std::move(switches));
        safeSaveAsIni(appSwitchesTables_, AppSwitchFile);
    }

    void NgoSenEngine::clearAppSwitch(const std::string& appName) {
        if (isStartsWith(appName, "ctx_")) {
            ctxSwitches_.erase(appName);
            return;
        }
        if (!appSwitchName(appName))
            return;
        // Both spellings, or the one left over would still apply to appName.
        const std::string bareName = stripDesktopSuffix(appName);
        auto              switches = *appSwitchesTables_.switches;
        switches.erase(std::remove_if(switches.begin(), switches.end(), [&](const auto& entry) { return spellsApp(*entry.app, appName) || spellsApp(*entry.app, bareName); }),
                       switches.end());
        appSwitchesTables_.switches.setValue(std::move(switches));
        safeSaveAsIni(appSwitchesTables_, AppSwitchFile);
    }

    bool NgoSenEngine::teencodeOnFor(const std::string& appName) const {
        std::lock_guard<std::mutex> lock(appRulesMutex_);
        return listsApp(teencodeApps_, appName);
    }

    void NgoSenEngine::loadTeencodeApps() {
        std::lock_guard<std::mutex> lock(appRulesMutex_);
        readAppList(teencodeAppsPath_, teencodeApps_);
    }

    void NgoSenEngine::saveTeencodeApps() const {
        std::lock_guard<std::mutex> lock(appRulesMutex_);
        writeAppList(teencodeAppsPath_, "# Apps where Ngó Sen keeps teencode, one per line", teencodeApps_);
    }

    std::unordered_set<std::string>* NgoSenEngine::appListAt(const std::string& path) {
        if (path == "teencode_apps")
            return &teencodeApps_;
        if (path == "vim_apps")
            return &vimApps_;
        return path == "latex_apps" ? &latexApps_ : nullptr;
    }

    void NgoSenEngine::toggleTeencode(InputContext* ic) {
        bool on = false;
        {
            std::lock_guard<std::mutex> lock(appRulesMutex_);
            on = flipApp(teencodeApps_, currentConfigureApp_);
        }
        saveTeencodeApps();
        closeModeMenuPanel(ic, true);
        stateFor(ic)->setTeencodeOn(on);
    }

    std::vector<NgoSenEngine::ModeMenuItem> NgoSenEngine::modeMenuItems() const {
        std::vector<ModeMenuItem> items = {
            {NgoSenMode::Sen, _("Sen"), SenMenuKey},
            {NgoSenMode::Preedit, _("Preedit"), PreeditMenuKey},
            {NgoSenMode::Off, _("OFF"), OffMenuKey},
        };
        // A switch that is on is listed even when hidden, since the menu is how to turn it off.
        const bool teencode = teencodeOnFor(currentConfigureApp_);
        // Teencode only changes which words restore to their keys.
        if (*config_.autoNonVnRestore && (*config_.showModeTeencode || teencode))
            items.push_back({NgoSenMode::Sen, teencode ? _("Teencode: on") : _("Teencode: off"), TeencodeMenuKey, &NgoSenEngine::toggleTeencode});
        const bool vim = vimModeFor(currentConfigureApp_);
        if (*config_.showModeVim || vim)
            items.push_back({NgoSenMode::Sen, vim ? _("Vim mode: on") : _("Vim mode: off"), VimMenuKey, &NgoSenEngine::toggleVimMode});
        const bool latex = latexOnFor(currentConfigureApp_);
        if (*config_.showModeLatex || latex)
            items.push_back({NgoSenMode::Sen, latex ? _("LaTeX symbols: on") : _("LaTeX symbols: off"), LatexMenuKey, &NgoSenEngine::toggleLatex});
        if (menuProgram_) {
            const std::string label = menuProgram_->english ? _("Type Vietnamese in {} again") : _("Turn off Vietnamese in {}");
            items.push_back({NgoSenMode::Sen, stringutils::replaceAll(label, "{}", menuProgram_->name), ProgramMenuKey, &NgoSenEngine::toggleProgram});
        }
        return items;
    }

    void NgoSenEngine::showAppModeMenu(InputContext* ic) {
        auto candidateList = std::make_unique<CommonCandidateList>();

        candidateList->setLayoutHint(CandidateLayoutHint::Vertical);
        candidateList->setPageSize(10);

        int activeSelectionIdx = -1;
        for (const auto& item : modeMenuItems()) {
            const bool current = item.toggle == nullptr && item.mode == realMode;
            if (current)
                activeSelectionIdx = candidateList->totalSize();
            candidateList->append(std::make_unique<AppModeCandidateWord>(Text((current ? ">> [" : "   [") + Key::keySymToUTF8(item.key) + "] " + item.label),
                                                                         [this, item](InputContext* ic) { pickMenuItem(ic, item); }));
        }
        appendTypeHotkeyItem(*candidateList);

        if (activeSelectionIdx != -1) {
            candidateList->setGlobalCursorIndex(activeSelectionIdx);
        } else if (candidateList->totalSize() > 0) {
            candidateList->setGlobalCursorIndex(0);
        }

        ic->inputPanel().reset();
        ic->inputPanel().setCandidateList(std::move(candidateList));
        modeMenuList_        = ic->inputPanel().candidateList();
        modeMenuQuietSince_  = ngosen::monotonicUs();
        std::string appLabel = currentConfigureApp_;
        if (isStartsWith(currentConfigureApp_, "ctx_")) {
            // GNOME Shell relays every app through one field, so a rule without a name holds for all of them.
            appLabel = std::string(ic->frontend()) == "ibus" ? _("apps with no name (the Ngó Sen extension can tell them apart)") : _("this window");
        }
        ic->inputPanel().setAuxDown(Text(_("App: ") + appLabel));
        ic->updateUserInterface(UserInterfaceComponent::InputPanel);
        // An earlier click would close the menu that just opened.
        menuClickTimer_.reset();
        closeModeMenuLater(ic);
    }

    // Shares the notice's timer, so a notice shown just before cannot clear the menu.
    void NgoSenEngine::closeModeMenuLater(InputContext* ic) {
        modePanelTimer_ = instance_->eventLoop().addTimeEvent(CLOCK_MONOTONIC, ::fcitx::now(CLOCK_MONOTONIC) + MODE_MENU_TIMEOUT_USEC, 0,
                                                              [this, icRef = ic->watch()](EventSourceTime*, uint64_t) {
                                                                  if (auto* ic = icRef.get(); ic && isModeMenuOpen(ic))
                                                                      closeModeMenuPanel(ic, false);
                                                                  return false;
                                                              });
    }

    void NgoSenEngine::pointerClicked() {
        menuClickTimer_ = instance_->eventLoop().addTimeEvent(CLOCK_MONOTONIC, ::fcitx::now(CLOCK_MONOTONIC) + MODE_MENU_CLICK_DELAY_USEC, 0, [this](EventSourceTime*, uint64_t) {
            instance_->inputContextManager().foreachFocused([this](InputContext* ic) {
                if (isModeMenuOpen(ic))
                    closeModeMenuPanel(ic, true);
                return true;
            });
            return false;
        });
    }

    void NgoSenEngine::appendTypeHotkeyItem(CommonCandidateList& candidateList) {
        const auto& kl = *config_.modeMenuKey;
        if (kl.size() != 1 || kl[0].hasModifier())
            return;
        std::string charStr = Key::keySymToUTF8(kl[0].sym());
        if (charStr.empty())
            return;
        KeySym      typeKeySym   = typeKeyForModeMenuHotkey(kl[0].sym());
        std::string typeKeyLabel = Key::keySymToUTF8(typeKeySym);
        std::string label        = "[" + typeKeyLabel + "] " + _("Type") + " " + charStr;
        candidateList.append(std::make_unique<AppModeCandidateWord>(Text(label), [this, charStr](InputContext* ic) {
            closeModeMenuPanel(ic, true);
            ic->commitString(charStr);
        }));
    }

    void NgoSenEngine::showModeNotice(NgoSenMode mode, InputContext* ic) {
        auto candidateList = std::make_unique<CommonCandidateList>();
        candidateList->setLayoutHint(CandidateLayoutHint::Vertical);
        candidateList->setPageSize(1);

        auto cleanup = [](InputContext* ic) {
            ic->inputPanel().reset();
            ic->updateUserInterface(UserInterfaceComponent::InputPanel);
        };

        // Map mode to label
        std::string modeLabel;
        switch (mode) {
            case NgoSenMode::Sen: modeLabel = _("Sen"); break;
            case NgoSenMode::Preedit: modeLabel = _("Preedit"); break;
            case NgoSenMode::Off: modeLabel = _("OFF"); break;
            default: modeLabel = _("Unknown Mode"); break;
        }

        auto setCurrentMode = [cleanup](NgoSenMode) { return [cleanup](InputContext* ic) { cleanup(ic); }; };

        candidateList->append(std::make_unique<AppModeCandidateWord>(Text("✓ " + modeLabel), setCurrentMode(mode)));

        candidateList->setGlobalCursorIndex(0);

        ic->inputPanel().reset();
        ic->inputPanel().setCandidateList(std::move(candidateList));
        ic->updateUserInterface(UserInterfaceComponent::InputPanel);

        clearPanelLater(ic, MODE_NOTICE_TIMEOUT_USEC);
    }

    void NgoSenEngine::clearPanelLater(InputContext* ic, uint64_t delayUs) {
        modePanelTimer_.reset();
        modePanelTimer_ = instance_->eventLoop().addTimeEvent(CLOCK_MONOTONIC, ::fcitx::now(CLOCK_MONOTONIC) + delayUs, 0, [this, icRef = ic->watch()](EventSourceTime*, uint64_t) {
            if (auto* ic = icRef.get(); ic && ic->hasFocus()) {
                ic->inputPanel().reset();
                ic->updateUserInterface(UserInterfaceComponent::InputPanel);
            }
            return false;
        });
    }

    std::filesystem::path NgoSenEngine::typingLogDir() {
        const std::string stateHome = getEnv("XDG_STATE_HOME");
        const auto        dir       = stateHome.empty() ? std::filesystem::path(getEnv("HOME")) / ".local" / "state" : std::filesystem::path(stateHome);
        return dir / "ngosen";
    }

    // A mark made before the part of the log that is kept still explains keys that go out raw. A comment
    // line, since every reader of the log starts a new field at each field line.
    std::string NgoSenEngine::untrustedAppsLine() const {
        std::string names;
        for (const auto& name : surroundingUntrustedApps())
            names += " " + name;
        return names.empty() ? std::string() : "# surrounding text untrusted until fcitx5 restarts:" + names + "\n";
    }

    std::filesystem::path NgoSenEngine::writeTypingLog() {
        const auto      dir = typingLogDir();
        std::error_code error;
        std::filesystem::create_directories(dir, error);
        // The log holds what the user typed, possibly passwords; keep it from other users.
        std::filesystem::permissions(dir, std::filesystem::perms::owner_all, error);

        char       stamp[32];
        const auto now = std::time(nullptr);
        std::tm    local{};
        localtime_r(&now, &local);
        std::strftime(stamp, sizeof(stamp), "%Y%m%d-%H%M%S", &local);
        const auto        path = dir / (std::string("typing-") + stamp + ".log");
        const std::string text = std::string("# Ngó Sen ") + NGOSEN_VERSION + " typing log. It holds what you typed just before saving; read it before sharing.\n" +
            "# desktop=" + getEnv("XDG_CURRENT_DESKTOP") + " session=" + getEnv("XDG_SESSION_TYPE") + "\n" + untrustedAppsLine() + recorder_.dump();

        UnixFD fd = UnixFD::own(open(path.c_str(), O_WRONLY | O_CREAT | O_TRUNC | O_CLOEXEC, 0600));
        if (!fd.isValid())
            return {};
        // A log saved earlier in the same second keeps its old mode otherwise.
        const bool written = fchmod(fd.fd(), 0600) == 0 && fs::safeWrite(fd.fd(), text.data(), text.size()) == static_cast<ssize_t>(text.size());
        return written && close(fd.release()) == 0 ? path : std::filesystem::path();
    }

    void NgoSenEngine::saveTypingLog(InputContext* ic) {
        const auto        path    = writeTypingLog();
        const std::string message = !path.empty() ? _("Typing log saved: ") + path.string() : _("Could not save the typing log to ") + typingLogDir().string();
        NGOSEN_INFO(message);
        if (ic == nullptr)
            return;
        ic->inputPanel().reset();
        ic->inputPanel().setAuxUp(Text(message));
        ic->updateUserInterface(UserInterfaceComponent::InputPanel);
        clearPanelLater(ic, 5000000);
    }

    void NgoSenEngine::setMode(NgoSenMode mode, InputContext* ic) {
        realMode = mode;
        updateVietnameseAction(ic);
        if (ic != nullptr) {
            if (auto* state = stateFor(ic)) {
                state->clearAllBuffers();
                state->setAppKeptOff(findAppRule(getProgramName(ic)) == NgoSenMode::Off);
            }
            ic->updateUserInterface(UserInterfaceComponent::StatusArea);
        }
    }

    std::string NgoSenEngine::subModeIconImpl(const InputMethodEntry& /*entry*/, InputContext& inputContext) {
        static const bool kTrayWantsIconName = trayWantsIconName(getEnv("XDG_CURRENT_DESKTOP"), getEnv("DESKTOP_SESSION"), getEnv("SWAYSOCK"));
        const auto        kind               = *config_.trayIconKind;
        const bool        vietnamese         = realMode != NgoSenMode::Off;
        if (kind == TrayIconKind::Image) {
            // A language without a readable image keeps the colour icon.
            auto custom = customTrayIcon(vietnamese ? *config_.trayImageVietnamese : *config_.trayImageEnglish, kTrayWantsIconName);
            if (!custom.empty())
                return custom;
        }
        std::string       baseIconName = kind == TrayIconKind::LanguageCode ? trayTextIconName(vietnamese) : (vietnamese ? "fcitx-ngosen" : "fcitx-ngosen-off");
        const std::string ownCharset   = this->ownCharset(getProgramName(&inputContext));
        if (vietnamese && charsetMarksTray(ownCharset.empty() ? *config_.outputCharset : ownCharset))
            baseIconName = trayMarkedIconName(baseIconName);

        // Only the colour icon has a tile; V / E is the plain form of the same icon.
        auto style = TrayIconStyle::Tile;
        if (kind == TrayIconKind::Letter || kind == TrayIconKind::LanguageCode) {
            const auto& iconTheme = config_.iconTheme.value();
            const bool  darkPanel = iconTheme == IconTheme::Dark || (iconTheme == IconTheme::Auto && isDarkMode());
            style                 = darkPanel ? TrayIconStyle::PlainWhite : TrayIconStyle::PlainBlack;
        }
        static const bool gnomeShell = isGnomeShellSession(getEnv("XDG_CURRENT_DESKTOP"));
        const std::string iconName   = trayIconName(baseIconName, style, *config_.trayIconSize == TrayIconSize::Large, gnomeShell);

        if (kTrayWantsIconName) {
            return iconName;
        }

        // Cache keyed on the resolved icon name — mode/theme changes
        // re-resolve automatically, no manual invalidation needed.
        if (iconCacheName_ == iconName && !iconCachePath_.empty()) {
            return iconCachePath_;
        }
        iconCacheName_ = iconName;

        // ── Default: resolve to absolute path (KDE, GNOME, etc.) ───────────
        // Return absolute path to bypass XDG icon theme lookup, which fails on
        // many non-Breeze icon themes despite the icon being installed in
        // hicolor and breeze fallback directories.
        NgoSenIconSearchPaths paths;
        // hicolor status/apps dirs; SVG preferred, PNG only as raster fallback.
        paths.systemDirs  = {"/usr/share/icons/hicolor/scalable/apps", "/usr/share/icons/hicolor/scalable/status", "/usr/share/icons/hicolor/22x22/status",
                             "/usr/share/icons/hicolor/24x24/status"};
        paths.fallbackDir = NGOSEN_ICON_DIR; // compile-time install dir

        iconCachePath_ = resolveNgoSenIconPath(trayIconNames(iconName, baseIconName, getEnv("XDG_CURRENT_DESKTOP")), paths);
        return iconCachePath_;
    }

    std::string panelLabel(const std::string& currentUi, bool vietnamese) {
        if (currentUi != "kimpanel")
            return {};
        // GNOME's kimpanel shows any non-empty label in place of the icon, unless it is set to prefer
        // text: then it sends no icon, and an empty label leaves an empty button in the top bar.
        RawConfig kimpanel;
        readAsIni(kimpanel, "conf/kimpanel.conf");
        const auto* preferText = kimpanel.valueByPath("PreferTextIcon");
        if (preferText == nullptr || *preferText != "True")
            return {};
        return vietnamese ? "vi" : "en";
    }

    std::string NgoSenEngine::subModeLabelImpl(const InputMethodEntry& /*entry*/, InputContext& /*inputContext*/) {
        return panelLabel(instance_->currentUI(), realMode != NgoSenMode::Off);
    }

    bool NgoSenEngine::identifyClient([[maybe_unused]] InputContext* ic) {
#ifdef NGOSEN_HAS_DBUS
        return unnamedClients_.identify(ic);
#else
        return false;
#endif
    }

    const ngosen::ClientNames& NgoSenEngine::clientNames() const {
#ifdef NGOSEN_HAS_DBUS
        return unnamedClients_.names();
#else
        static const ngosen::ClientNames none;
        return none;
#endif
    }

    std::string NgoSenEngine::getProgramName(InputContext* ic) const {
        return programNameWith(ic, shellFocusedApp_);
    }

    std::string NgoSenEngine::programNameWith(InputContext* ic, const std::string& shellApp) const {
        if (ic == nullptr) {
            return "unknown-app";
        }
        // The same app reaches fcitx5 by D-Bus without IBus's prefix; one name keeps its rules together.
        const std::string programName = stripImClientPrefix(ngosen::relayedAppName(ngosen::clientProgram(ic, clientNames()), ic->frontend(), &shellApp));
        return namesNoWindow(programName) ? contextRuleName(ic) : programName;
    }

    void NgoSenEngine::noteApp(const std::string& appName) {
        if (!usableNextSession(appName))
            return;
        const auto known = std::find(recentApps_.begin(), recentApps_.end(), appName);
        if (known == recentApps_.end())
            recentApps_.insert(recentApps_.begin(), appName);
        else
            std::rotate(recentApps_.begin(), known, std::next(known));
    }

    std::vector<std::string> NgoSenEngine::openApps() const {
        auto apps = recentApps_;
        instance_->inputContextManager().foreach ([this, &apps](InputContext* ic) {
            const auto name = getProgramName(ic);
            if (usableNextSession(name) && std::find(apps.begin(), apps.end(), name) == apps.end())
                apps.push_back(name);
            return true;
        });
        return apps;
    }

    void NgoSenEngine::shellPointerPressed(uint64_t upAtUs, const std::string& teller) {
        switch (ngosen::shellPressAction(upAtUs, lastKeyPressUs_, lastX11ClickUs_.load(std::memory_order_acquire))) {
            case ngosen::ShellPress::LeftToApp: NGOSEN_INFO("Pointer pressed, told by " + teller + " after a later key; left to the app's report"); return;
            case ngosen::ShellPress::Duplicate: NGOSEN_DEBUG("Pointer pressed, told by " + teller + " after the X server did"); return;
            case ngosen::ShellPress::Handle: break;
        }
        NGOSEN_INFO("Pointer pressed, told by " + teller);
        needEngineReset.store(true, std::memory_order_release);
        g_mouse_clicked.store(true, std::memory_order_release);
        pointerClicked();
    }

    void NgoSenEngine::shellFocusedAppChanged(const std::string& app) {
        const std::string previousApp = std::exchange(shellFocusedApp_, app);
        if (!factory_.registered())
            return;
        // The app's focus can reach us after the field's, which then got the previous app's mode.
        instance_->inputContextManager().foreachFocused([this, &previousApp](InputContext* ic) {
            const std::string appName = getProgramName(ic);
            NGOSEN_INFO("App name: " + appName);
            noteApp(appName);
            if (programNameWith(ic, previousApp) != appName)
                stateFor(ic)->leaveApp();
            // The menu's label and items were built for the app it opened in.
            if (isModeMenuOpen(ic) && appName != currentConfigureApp_)
                closeModeMenuPanel(ic, false);
            if (ic == activeContext_) {
                applyAppSwitches(ic, appName);
                // Keys typed in English in the app left behind are no abbreviation here.
                if (realMode == NgoSenMode::Off && programNameWith(ic, previousApp) != appName)
                    stateFor(ic)->reset();
            }
            applyAppMode(ic, appName);
            return true;
        });
    }

    void NgoSenEngine::shellClicksUntoldChanged(bool untold) {
        shellClicksUntold_ = untold;
        if (!factory_.registered())
            return;
        instance_->inputContextManager().foreachFocused([this](InputContext* ic) {
            applyAppMode(ic, getProgramName(ic));
            return true;
        });
    }

    void NgoSenEngine::applyAppMode(InputContext* ic, const std::string& appName) {
        const NgoSenMode mode = modeFor(appName);
        if (ic != activeContext_ || mode == realMode)
            return;
        // The word was typed in the mode being left.
        auto* state = stateFor(ic);
        state->commitBuffer();
        state->reset();
        state->forgetKeysWhileOff();
        showMode(ic, mode, false);
    }

    // The Vietnamese mode an app gets anyway is not kept as a rule, so the app follows the global setting again.
    // OFF stays pinned: dropped, it would follow the switch key back to Vietnamese.
    void NgoSenEngine::keepAppMode(const std::string& appName, NgoSenMode mode) {
        // A mode that is the app's usual one only while the GNOME extension is on, or only while it is off, is the user's choice.
        if (*config_.vietnameseOn && mode == vietnameseModeFor(appName, false) && mode == vietnameseModeFor(appName, true)) {
            // Both spellings, or a rule saved under the bare name would still apply to appName.
            clearAppRule(appName);
            const std::string bareName = stripDesktopSuffix(appName);
            if (bareName != appName)
                clearAppRule(bareName);
            return;
        }
        setAppRule(appName, mode);
    }

    void NgoSenEngine::clearAppRule(const std::string& appName) {
        {
            std::lock_guard<std::mutex> lock(appRulesMutex_);
            for (auto it = appRules_.begin(); it != appRules_.end();)
                it = spellsApp(it->first, appName) ? appRules_.erase(it) : std::next(it);
        }
        auto rules = *appRulesTables_.rules;
        rules.erase(std::remove_if(rules.begin(), rules.end(), [&appName](const auto& rule) { return spellsApp(*rule.app, appName); }), rules.end());
        appRulesTables_.rules.setValue(std::move(rules));
        if (!isStartsWith(appName, "ctx_")) {
            saveAppRules();
        }
    }
} // namespace fcitx
