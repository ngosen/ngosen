/*
 * SPDX-FileCopyrightText: 2022-2022 CSSlayer <wengxt@gmail.com>
 * SPDX-FileCopyrightText: 2025 Võ Ngô Hoàng Thành <thanhpy2009@gmail.com>
 * SPDX-FileCopyrightText: 2026 Nguyễn Hoàng Kỳ  <nhktmdzhg@gmail.com>
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 *
 */

/**
 * @file ngosen-engine.h
 * @brief Main engine implementation for the Ngó Sen Vietnamese input method.
 */

#ifndef _FCITX5_NGOSEN_ENGINE_H_
#define _FCITX5_NGOSEN_ENGINE_H_

#include "ngosen-config.h"
#include "ngosen-engine-resources.h"
#include "ngosen-options.h"
#include "ngosen-program-name.h"
#ifdef NGOSEN_HAS_DBUS
#include "ngosen-unnamed-clients.h"
#endif
#include "ngosen-go-object.h"
#include <atomic>
#include <cstdint>
#include <filesystem>
#include <functional>
#include <mutex>
#include <memory>
#include <optional>
#include <unordered_set>
#include <fcitx-config/iniparser.h>
#include <fcitx/action.h>
#include <fcitx/addonfactory.h>
#include <fcitx/addonmanager.h>
#include <fcitx/candidatelist.h>
#include <fcitx/inputmethodengine.h>
#include <fcitx/instance.h>
#include <fcitx-utils/event.h>
#include <fcitx-utils/eventdispatcher.h>

namespace ngosen {
    class GnomeShellWatcher;
    class KWinClickWatcher;
    class TypingState;
}

namespace fcitx {

    class NgoSenDBusObject;

    // fcitx5 also switches input methods when a field changes, such as leaving a password field.
    bool switchPickedByUser(InputMethodSwitchedReason reason);

    // Hangs one typing state on each fcitx5 input context; the state itself does not depend on fcitx5.
    class TypingStateProperty final : public InputContextProperty {
      public:
        explicit TypingStateProperty(std::unique_ptr<ngosen::TypingState> state);
        ~TypingStateProperty() override;

        ngosen::TypingState& state() {
            return *state_;
        }

      private:
        std::unique_ptr<ngosen::TypingState> state_;
    };

    // Whether the mode menu reaches the screen: keys go to a menu nobody sees otherwise.
    bool modeMenuCanDraw(const std::string& currentUi, const std::string& frontend, const std::string& display, bool clientDrawsPanel);

    // Other UIs use the label too: fcitx5's compact switch popup shows it instead of the name.
    std::string panelLabel(const std::string& currentUi, bool vietnamese);

    /**
     * @brief Main engine class for the Ngó Sen input method.
     *
     * Handles input processing, configuration management, and UI actions.
     * Implements fcitx InputMethodEngine interface.
     */
    class NgoSenEngine final : public InputMethodEngineV2, public ngosen::EngineResources {
      public:
        /**
         * @brief Constructs the engine.
         * @param instance Pointer to fcitx instance.
         */
        NgoSenEngine(Instance* instance);

        /**
         * @brief Destroys the engine and releases resources.
         */
        ~NgoSenEngine();

        // Rule of five
        NgoSenEngine(const NgoSenEngine&)            = delete;
        NgoSenEngine& operator=(const NgoSenEngine&) = delete;
        NgoSenEngine(NgoSenEngine&&)                 = delete;
        NgoSenEngine& operator=(NgoSenEngine&&)      = delete;

        /**
         * @brief Activates the input method for an input context.
         * @param entry Input method entry.
         * @param event Activation event.
         */
        void activate(const InputMethodEntry& entry, InputContextEvent& event) override;

        /**
         * @brief Deactivates the input method.
         * @param entry Input method entry.
         * @param event Deactivation event.
         */
        void deactivate(const InputMethodEntry& entry, InputContextEvent& event) override;

        /**
         * @brief Processes key events.
         * @param entry Input method entry.
         * @param keyEvent The key event to process.
         */
        void keyEvent(const InputMethodEntry& entry, KeyEvent& keyEvent) override;
        // A click that may not have moved the caret; the menu closes unless a key comes first.
        void pointerClicked();

        /**
         * @brief Resets the input method state.
         * @param entry Input method entry.
         * @param event Reset event.
         */
        void reset(const InputMethodEntry& entry, InputContextEvent& event) override;

        /**
         * @brief Reloads configuration from disk.
         */
        void reloadConfig() override;
        // Shows the one-time "What's new" notification for a feature release.
        void announceRelease(const std::string& release);
        // Tells, once, that Đoán dấu learns from what the user types.
        void announceLearning();
        // Tells, once, what the first chat abbreviation became and how to take it back.
        void announceShorthand();

        /**
         * @brief Gets the current configuration.
         * @return Pointer to configuration object.
         */
        const Configuration* getConfig() const override {
            return &config_;
        }

        /**
         * @brief Gets a sub-configuration by path.
         * @param path Sub-config path.
         * @return Pointer to sub-configuration.
         */
        const Configuration* getSubConfig(const std::string& path) const override;

        /**
         * @brief Applies configuration changes.
         * @param config New configuration.
         */
        void setConfig(const RawConfig& config) override;

        /**
         * @brief Applies sub-configuration changes.
         * @param path Sub-config path.
         * @param config New sub-configuration.
         */
        void setSubConfig(const std::string& path, const RawConfig& config) override;

        /**
         * @brief Gets the current sub-mode label.
         * @param entry Input method entry.
         * @param inputContext Current input context.
         * @return Mode label string.
         */
        std::string subMode(const InputMethodEntry& entry, InputContext& inputContext) override;

        /**
         * @brief Sets the current sub-mode icon.
         * @param entry Input method entry.
         * @param inputContext Current input context.
         * @return Icon name string.
         */
        std::string subModeIconImpl(const InputMethodEntry& entry, InputContext& inputContext) override;

        /**
         * @brief Sets the current sub-mode label.
         * @param entry Input method entry.
         * @param inputContext Current input context.
         * @return Label string.
         */
        std::string subModeLabelImpl(const InputMethodEntry& entry, InputContext& inputContext) override;

        /**
         * @brief Gets the current configuration.
         * @return Reference to the configuration.
         */
        const auto& config() const {
            return config_;
        }

        // The settings the typing logic reads, kept in step with config().
        const ngosen::Options& options() const override {
            return options_;
        }

        // For tests that need a value no setting gives; setConfig leaves those alone.
        ngosen::Options& optionsForTest() {
            return options_;
        }

        std::vector<ngosen::KeymapEntry> customKeymap() const override;

        /**
         * @brief Gets the dictionary handle.
         * @return CGo handle for the dictionary.
         */
        uintptr_t dictionary() const override {
            return dictionary_.handle();
        }

        /**
         * @brief Gets the macro table handle.
         * @return CGo handle for the macro table.
         */
        uintptr_t macroTable() const override;
        uintptr_t englishMacroTable() const override;
        uintptr_t oneLineMacroTable(bool english) const override;

        uintptr_t englishWords() const override {
            return englishWords_.handle();
        }
        uintptr_t keepWords() const override {
            return keepWords_.handle();
        }
        uintptr_t chatShorthand() const override {
            return chatShorthand_.handle();
        }
        uintptr_t diacritics() const override {
            return options_.opensDiacritics() ? diacritics_.handle() : 0;
        }
        uintptr_t ownWords() const override {
            return diacritics_.handle();
        }
        uintptr_t         shellDiacritics() override;
        bool              seesClicksIn(const ngosen::Field& field) const override;

        ngosen::Recorder& recorder() override {
            return recorder_;
        }

        static std::filesystem::path typingLogDir();
        // Writes the recorder to a new file in typingLogDir(); an empty path if that failed.
        std::filesystem::path writeTypingLog();
        std::string           untrustedAppsLine() const;
        // Whether GNOME's portal has told which app is focused, for apps GNOME Shell relays.
        bool gnomePortalAnswered() const;
        // For a desktop shortcut, which reaches the engine while no field may be focused. Returns whether
        // Vietnamese is on, or nothing when fcitx5 would not switch the field to Ngó Sen.
        // A call soon after the last one is the shortcut repeating while held, and switches nothing.
        std::optional<bool> toggleFromShortcut();

        // For the settings window. Đoán dấu's table is "off" (never opened), "loaded" or "missing",
        // with why the file of what it learned did not load, if it did not.
        std::pair<std::string, std::string> diacriticsStatus() const;
        // Saves what Đoán dấu learned: "saved", "unchanged" or "failed", with why it failed.
        std::pair<std::string, std::string> saveLearned();
        // Forgets what Đoán dấu learned, in memory and on disk; on failure, why.
        std::pair<bool, std::string> forgetLearned();
        // The corrections learned from words typed over, one per line: the word typed, a tab, the
        // word it becomes. False when Đoán dấu is not open, so the file holds them all.
        std::pair<bool, std::string> learnedCorrections() const;
        // Stops correcting a word: "dropped", "closed" when Đoán dấu is not open, or "failed" with why.
        std::pair<std::string, std::string> dropCorrection(const std::string& typed);
        // The learned words the table lacks, one per line: the word, a tab, how often it was
        // learned. False when Đoán dấu is not open.
        std::pair<bool, std::string> learnedNewWords() const;
        // Forgets one learned word: "forgotten", "closed" when Đoán dấu is not open, or "failed" with why.
        std::pair<std::string, std::string> forgetLearnedWord(const std::string& word);
        // Takes in a saved dictionary of what was learned: "imported", "closed" or "failed" with why.
        std::pair<std::string, std::string> importLearned(const std::string& text);
        // Reads the user's own words again: "loaded", "closed" or "failed" with why.
        std::pair<std::string, std::string> reloadMyWords();
        // The chat abbreviations, one per line: the key, its text, and "kept" when the user keeps it as
        // typed, each after a tab. Empty when the list did not load.
        std::string chatShorthandList() const;
        // Keeps an abbreviation as typed, as the user picked on the Macros page; on failure, why.
        std::pair<bool, std::string> keepShorthandAsTyped(const std::string& key);
        // Expands an abbreviation again that the user kept as typed; on failure, why.
        std::pair<bool, std::string> expandShorthandAgain(const std::string& key);

        // The name an app's rule and switch are kept under; ctx_<address> for a window without one.
        std::string getProgramName(InputContext* ic) const;
        std::string programNameWith(InputContext* ic, const std::string& shellApp) const;
        // The apps the settings window can offer, as rules name them: those focused, latest first, then others
        // with a field open. Left out are fields whose name would not find the app again next session.
        std::vector<std::string> openApps() const;
        // Takes the app GNOME Shell has focused, empty when unknown, and applies that app's mode.
        void shellFocusedAppChanged(const std::string& app);
        // GNOME Shell's extension saw a mouse button go down, so the next key starts a new word. The
        // button was still up at upAtUs, on CLOCK_MONOTONIC.
        void shellPointerPressed(uint64_t upAtUs, const std::string& teller);
        // Whether GNOME Shell on Wayland runs without the extension, so no one tells Ngó Sen of a click.
        void shellClicksUntoldChanged(bool untold);
        // The mode appName types in: its toggle-key switch, else its menu rule, else the last switch.
        NgoSenMode modeFor(const std::string& appName) const;

      private:
        ngosen::TypingState*                        stateFor(InputContext* ic);

        Instance*                                   instance_;
        ngosenConfig                                config_;
        ngosen::Options                             options_;
        ngosenCustomKeymap                          customKeymap_;

        ngosenMacroTable                            macroTables_;
        ngosen::CGoObject                           macroTableObject_;
        ngosen::CGoObject                           englishMacroTableObject_;
        ngosen::CGoObject                           oneLineMacroTableObject_;
        ngosen::CGoObject                           oneLineEnglishMacroTableObject_;
        bool                                        hasEnglishMacro_ = false;
        ngosenAppRules                              appRulesTables_;
        ngosenAppSwitches                           appSwitchesTables_;
        ngosenAppChoices                            inputMethodApps_;
        ngosenAppChoices                            charsetApps_;

        FactoryFor<TypingStateProperty>             factory_;
        std::vector<std::string>                    imNames_;
        std::vector<std::string>                    charsets_;

        std::unique_ptr<SimpleAction>               inputMethodAction_;
        std::vector<std::unique_ptr<SimpleAction>>  inputMethodSubAction_;
        std::unique_ptr<Menu>                       inputMethodMenu_;

        std::unique_ptr<SimpleAction>               charsetAction_;
        std::vector<std::unique_ptr<SimpleAction>>  charsetSubAction_;
        std::unique_ptr<Menu>                       charsetMenu_;

        std::unique_ptr<SimpleAction>               macroAction_;
        std::unique_ptr<SimpleAction>               vietnameseAction_;
        std::unique_ptr<SimpleAction>               appSettingsAction_;
        std::unique_ptr<SimpleAction>               settingsAction_;
        std::unique_ptr<SimpleAction>               saveLogAction_;
        ngosen::Recorder                            recorder_;
        std::vector<SimpleAction*>                  menuEntries_; ///< the tray menu, top to bottom
        std::vector<ScopedConnection>               connections_;
        ngosen::CGoObject                           dictionary_;
        ngosen::CGoObject                           englishWords_;
        ngosen::CGoObject                           keepWords_;
        ngosen::CGoObject                           chatShorthand_;
        ngosen::CGoObject                           diacritics_;
        std::unique_ptr<EventSourceTime>            saveDiacriticsTimer_;
        std::unordered_map<std::string, NgoSenMode> appRules_;
        std::unordered_map<std::string, bool>       ctxSwitches_;
        std::string                                 appRulesPath_;
        std::string                                 vimAppsPath_;
        std::string                                 englishProgramsPath_;
        std::string                                 latexAppsPath_;
        std::string                                 webTerminalAppsPath_;
        std::string                                 teencodeAppsPath_;
        std::weak_ptr<CandidateList>                modeMenuList_;
        uint64_t                                    modeMenuQuietSince_ = 0;
        // A modifier-only toggle key fires on release, unless another key came in between.
        bool     toggleTapArmed_       = false;
        bool     toggleTapIsCtrlShift_ = false;
        uint64_t toggleTapTime_        = 0;
        bool     retypeOnRelease_      = false;
        // When the desktop shortcut last called, and what it was told.
        uint64_t                         shortcutCallTime_ = 0;
        std::optional<bool>              shortcutAnswer_;
        std::string                      currentConfigureApp_;
        std::optional<ProgramTyped>      menuProgram_; ///< The terminal program the open mode menu can switch
        std::unique_ptr<EventSourceTime> modePanelTimer_;
        std::unique_ptr<EventSourceTime> announceTimer_;
        std::unique_ptr<EventSourceTime> announceLearningTimer_;
        bool                             awaitsShorthandUse_ = false;
        std::unique_ptr<EventSourceTime> menuClickTimer_;
        // Instance::eventDispatcher() needs fcitx5 newer than Ubuntu 24.04 and Debian 12 ship.
        EventDispatcher clickDispatcher_;
        // Replaced by the next tip, so pressing the key repeatedly shows one.
        uint32_t                  convertNotificationId_   = 0;
        uint64_t                  convertKeyAtUs_          = 0;     ///< when it last went down, 0 once released
        int                       convertKeyCode_          = 0;     ///< the key that went down then
        bool                      convertKeyTaken_         = false; ///< whether the last press of the convert key was ours
        uint32_t                  pinnedOffNotificationId_ = 0;
        std::string               iconCacheName_;
        std::string               iconCachePath_;
        static constexpr uint64_t MODE_NOTICE_TIMEOUT_USEC = 800000; // 800ms in microseconds
        // The panel picks an item on button press, so a click on the menu itself is handled first.
        static constexpr uint64_t MODE_MENU_CLICK_DELAY_USEC = 100000;
        // A report this soon after the menu opens or a key answers the commit or the key, not a click.
        static constexpr uint64_t MODE_MENU_ECHO_USEC = 250000;
        // Clears a menu left where no click reaches the engine, such as Konsole on Wayland.
        static constexpr uint64_t MODE_MENU_TIMEOUT_USEC = 5000000;
#ifdef NGOSEN_HAS_DBUS
        FCITX_ADDON_DEPENDENCY_LOADER(dbus, instance_->addonManager());
        std::unique_ptr<NgoSenDBusObject>          dbusObject_;
        std::unique_ptr<ngosen::GnomeShellWatcher> gnomeShell_;
        std::unique_ptr<ngosen::KWinClickWatcher>  kwinClicks_;
        ngosen::UnnamedClients                     unnamedClients_;
        bool                                       shellTellsClicks_ = false;
#endif
        bool shellClicksUntold_ = false;
#ifdef NGOSEN_HAS_NOTIFICATIONS
        FCITX_ADDON_DEPENDENCY_LOADER(notifications, instance_->addonManager());
#endif
        mutable std::mutex              appRulesMutex_;
        std::unordered_set<std::string> vimApps_;      ///< Apps whose fields follow Vim's normal-mode keys
        std::unordered_set<std::string> teencodeApps_; ///< Apps where the user turned teencode on
        std::unordered_set<std::string> latexApps_;    ///< Apps where the user turned LaTeX symbols on
        std::vector<std::string>        recentApps_;   ///< Named apps focused since fcitx5 started, latest first

        // The lists of appListAt as the settings window reads them, by path.
        mutable std::unordered_map<std::string, ngosenAppNames> appListTables_;

        // A Wayland click reaches the IM only as a surrounding text update.
        std::unique_ptr<HandlerTableEntry<EventHandler>> cursorJumpWatcher_;
        std::unique_ptr<HandlerTableEntry<EventHandler>> commitWatcher_;
        std::unique_ptr<HandlerTableEntry<EventHandler>> contextDestroyedWatcher_;

        // Text typed while another input method is on, for TypingState::offerRetype.
        std::unique_ptr<HandlerTableEntry<EventHandler>>              keyWhileOffWatcher_;
        std::vector<std::unique_ptr<HandlerTableEntry<EventHandler>>> leaveTextWatchers_;

        /**
         * @brief Refreshes the bamboo engine with current settings.
         */
        void refreshEngine();

        /**
         * @brief Refreshes engine options from configuration.
         */
        void refreshOption();

        /**
         * @brief Saves current configuration to disk.
         */
        void saveConfig() {
            safeSaveAsIni(config_, "conf/ngosen.conf");
        }

        /**
         * @brief Initialize toggle action
         * @param action The action to initialize
         * @param option The option to toggle
         * @param actionId The action ID
         * @param iconName The icon name
         * @param textLong The long text
         * @param textOnOff The text to display when on/off
         * @param uiManager The UI manager
         * 
        */
        void initToggleAction(std::unique_ptr<SimpleAction>& action, Option<bool>& option, const std::string& actionId, const std::string& iconName, const std::string& textLong,
                              const char* textOnOff, UserInterfaceManager& uiManager);

        /**
         * @brief Update toggle action
         * @param ic The input context
         * @param action The action to update
         * @param option The option to toggle
         * @param textOnOff The text to display when on/off
         */
        static void updateAction(InputContext* ic, std::unique_ptr<SimpleAction>& action, Option<bool>& option, const std::string& textOnOff);

        /**
         * @brief Builds a submenu with one action per choice.
         * @param pick Called with the chosen name.
         */
        void initChoiceMenu(std::unique_ptr<SimpleAction>& action, std::vector<std::unique_ptr<SimpleAction>>& choices, std::unique_ptr<Menu>& menu, const std::string& actionId,
                            const std::string& text, const std::string& iconName, const std::vector<std::string>& names,
                            const std::function<void(InputContext*, const std::string&)>& pick, UserInterfaceManager& uiManager);

        /**
         * @brief Marks the choice named actionId-current and names it in the parent entry.
         */
        static void checkChoice(SimpleAction& parent, const std::string& title, const std::vector<std::unique_ptr<SimpleAction>>& choices, const std::string& actionId,
                                const std::string& current, const std::string& own, InputContext* ic);

        /**
         * @brief Updates the charset action UI.
         * @param ic Current input context.
         */
        void updateCharsetAction(InputContext* ic);

        /**
         * @brief Updates the input method action UI.
         * @param ic Current input context.
         */
        void updateInputMethodAction(InputContext* ic);

        /**
         * @brief Puts the menu entries the user chose into the tray menu of ic.
         */
        void fillStatusArea(InputContext* ic);
        void showAppSettingsEntry(InputContext* ic, const std::string& appName);
        void updateVietnameseAction(InputContext* ic);

        /**
         * @brief Populates input method names from bamboo core.
         */
        void populateConfig();

        // Copies config_ into options_; call after every change to config_.
        void syncOptions();
        // Builds the macro tables for each typing from the saved macros.
        void loadMacroTables();
        // Keeps saved macros with a symbol in the key to Vietnamese typing where they did not expand in
        // English, once per table. Returns whether a row changed.
        bool scopeSavedSymbolMacros(RawConfig& table) const;

        /**
         * @brief Loads application-specific mode rules.
         */
        void loadAppRules();

        void loadWordList(ngosen::CGoObject& list, const char* path, uintptr_t (*read)(uintptr_t fd));
        void openDiacritics(bool evenIfOff = false);
        bool selectionTableTried_ = false;
        // The table Đoán dấu opened; its lists sit beside it.
        std::string diacriticsTable_;
        std::string namesBesideTable() const;

        /**
         * @brief Saves application-specific mode rules.
         */
        void saveAppRules() const;

        // The rule's own name: appName itself, or appName without ".desktop".
        std::optional<std::string> appRuleName(const std::string& appName) const;
        bool                       vimModeFor(const std::string& appName) const;
        void                       loadVimApps();
        void                       loadEnglishPrograms();
        void                       saveEnglishPrograms() const;
        void                       toggleProgram(InputContext* ic);
        void                       saveVimApps() const;
        void                       loadWebTerminalApps();
        void                       webTerminalAppsChanged() override;
        void                       toggleVimMode(InputContext* ic);
        bool                       latexOnFor(const std::string& appName) const;
        void                       loadLatexApps();
        void                       saveLatexApps() const;
        void                       toggleLatex(InputContext* ic);
        bool                       teencodeOnFor(const std::string& appName) const;
        void                       loadTeencodeApps();
        void                       saveTeencodeApps() const;
        void                       toggleTeencode(InputContext* ic);
        // The apps a per-app switch is on in, by the path the settings window uses; null for any other path.
        std::unordered_set<std::string>* appListAt(const std::string& path);
        void                             applyAppSwitches(InputContext* ic, const std::string& appName);
        void                             applyAppSwitchesEverywhere();
        static std::string               ownChoice(const ngosenAppChoices& table, const std::string& appName, const std::vector<std::string>& known);
        // What the user picked for appName alone; empty when it follows the settings.
        std::string               ownInputMethod(const std::string& appName) const;
        std::string               ownCharset(const std::string& appName) const;
        void                      noteApp(const std::string& appName);
        std::optional<NgoSenMode> findAppRule(const std::string& appName) const;
        // The mode Vietnamese typing uses: the configured one, unless that is Off.
        NgoSenMode vietnameseMode() const;
        // The mode Vietnamese typing uses in appName when no rule picks one.
        NgoSenMode vietnameseModeFor(const std::string& appName) const;
        NgoSenMode vietnameseModeFor(const std::string& appName, bool clicksUntold) const;
        // Switches the active field to appName's mode, if it is not there already.
        void applyAppMode(InputContext* ic, const std::string& appName);
        // The mode of an app without a rule: Off until the toggle key turns Vietnamese on.
        NgoSenMode globalMode() const;
        // The mode an app gets when the user has picked none for it.
        NgoSenMode defaultModeFor(const std::string& appName) const;
        bool       isToggleKey(const Key& key) const;
        // Handles the toggle key; returns whether the key was it.
        bool handleToggleKey(KeyEvent& keyEvent);
        bool heldTooLong(uint64_t since) const;
        void toggleVietnamese(InputContext* ic, bool offerRetype = true);
        // Per-app switches are only read and written when the toggle key switches each app on its own.
        bool switchesEachApp() const;
        // A Vietnamese mode picked for an app turns Vietnamese on for all apps when they switch together.
        void                turnOnForPickedMode(NgoSenMode mode);
        void                toggleWithoutField();
        std::optional<bool> switchFromShortcut();
        // The toggle key in an app the menu keeps in English.
        void explainPinnedOff(InputContext* ic, const std::string& app);
        bool explainEnglishProgram(InputContext* ic);

        /**
         * @brief Set application-specific mode rules
         * @param appName The application name
         * @param mode The mode to set
         */
        void setAppRule(const std::string& appName, NgoSenMode mode);

        // The switch's own name: appName itself, or appName without ".desktop".
        std::optional<std::string> appSwitchName(const std::string& appName) const;
        std::optional<bool>        findAppSwitch(const std::string& appName) const;
        // Saved unless the app has no name of its own.
        void setAppSwitch(const std::string& appName, bool vietnamese);
        void clearAppSwitch(const std::string& appName);

        /**
         * @brief Shows the application mode selection menu.
         * @param ic Current input context.
         */
        void showAppModeMenu(InputContext* ic);

        struct ModeMenuItem {
            NgoSenMode  mode;
            std::string label;
            KeySym      key;
            // Set for a switch, which leaves the typing mode as it is.
            void (NgoSenEngine::*toggle)(InputContext*) = nullptr;
        };
        std::vector<ModeMenuItem> modeMenuItems() const;
        void                      pickMenuItem(InputContext* ic, const ModeMenuItem& item);
        // Adds the item that types the menu hotkey's own character, when it is a plain key.
        void appendTypeHotkeyItem(CommonCandidateList& candidateList);

        // Writes the typing log and shows its path.
        void saveTypingLog(InputContext* ic);
        // Null when nothing tells whether GNOME Shell loses forwarded keys.
        const bool* shellDropsKeys() const;
        const bool* shellPressesKeys() const;
        bool        shellPressBackSpace(int count);
        // Names a field whose client reports no program; runs while fcitx5 handles that client's request.
        bool                       identifyClient(InputContext* ic);
        const ngosen::ClientNames& clientNames() const;
        std::string                shellFocusedApp_;
        uint64_t                   focusInUs_      = 0;
        uint64_t                   lastKeyPressUs_ = 0;
        // Set by the X11 click thread.
        std::atomic<uint64_t> lastX11ClickUs_{0};
        // Compared only, never dereferenced: fcitx5 may drop a context without a deactivate.
        InputContext* activeContext_ = nullptr;
        void          showMode(InputContext* ic, NgoSenMode mode, bool isFocusIn);
        void          clearPanelLater(InputContext* ic, uint64_t delayUs);

        bool          handleModeMenuKey(KeyEvent& keyEvent);
        bool          handleModeMenuPick(KeyEvent& keyEvent);
        void          moveModeMenuCursor(InputContext* ic, CommonCandidateList* menuList, int delta);
        void          closeModeMenuLater(InputContext* ic);
        // Hides the menu; resetState also commits and clears what the field was typing.
        void closeModeMenuPanel(InputContext* ic, bool resetState);
        // Applies a mode picked from the menu and remembers it for the app.
        void pickMenuMode(InputContext* ic, NgoSenMode mode);
        void keepAppMode(const std::string& appName, NgoSenMode mode);
        void openModeMenu(InputContext* ic);
        // Focus changes and timers can clear the panel, so the menu is open only while ic's panel still shows it.
        bool isModeMenuOpen(InputContext* ic) const;
        // False when the key should reach the app, as in a password field.
        bool convertSelection(InputContext* ic);
        void conversionInterrupted() override;
        void showConvertTip(const std::string& tip, int32_t timeoutMs);

        /**
         * @brief Shows a brief notice of the mode just picked.
         * @param mode The mode that was picked.
         * @param ic Current input context.
         */
        void showModeNotice(NgoSenMode mode, InputContext* ic);

        /**
         * @brief Sets the current input mode.
         * @param mode The mode to set.
         * @param ic Current input context.
         */
        void setMode(NgoSenMode mode, InputContext* ic);

        /**
         * @brief Detects if the system is in dark mode.
         * @return true if dark mode, false if light mode or detection failed.
         */
        static bool isDarkMode();

        /**
         * @brief Removes any per-app rule for appName so the app follows the
         *        global Mode again.
         * @param appName Name of application.
         */
        void clearAppRule(const std::string& appName);
    };

    /**
     * @brief Factory class for creating NgoSenEngine instances.
     */
    class NgoSenFactory : public AddonFactory {
      public:
        /**
         * @brief Creates a new NgoSenEngine instance.
         * @param manager Pointer to addon manager.
         * @return New engine instance.
         */
        AddonInstance* create(AddonManager* manager) override {
            registerDomain("fcitx5-ngosen", FCITX_INSTALL_LOCALEDIR);
            return new NgoSenEngine(manager->instance()); // NOLINT
        }
    };

} // namespace fcitx

#endif // _FCITX5_NGOSEN_ENGINE_H_
