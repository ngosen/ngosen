/*
 * SPDX-FileCopyrightText: 2022-2022 CSSlayer <wengxt@gmail.com>
 * SPDX-FileCopyrightText: 2025 Võ Ngô Hoàng Thành <thanhpy2009@gmail.com>
 * SPDX-FileCopyrightText: 2026 Nguyễn Hoàng Kỳ  <nhktmdzhg@gmail.com>
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 *
 */

/**
 * @file ngosen-config.h
 * @brief Configuration definitions for the Ngó Sen input method.
 */

#ifndef _FCITX5_NGOSEN_CONFIG_H_
#define _FCITX5_NGOSEN_CONFIG_H_

#include <algorithm>
#include <cstdint>
#include <fcitx-config/configuration.h>
#include <fcitx-config/enum.h>
#include <fcitx-utils/i18n.h>
#include <fcitx-utils/stringutils.h>

#include "ngosen-mode.h"
#include "ngosen-options.h"

namespace ngosen {

    // Config reads and writes find these helpers by argument-dependent lookup, so they sit next to Mode.
    FCITX_CONFIG_ENUM_NAME_WITH_I18N(Mode, N_("OFF"), N_("Sen"), N_("Preedit"));

} // namespace ngosen

namespace fcitx {

    using NgoSenMode = ngosen::Mode;

    /**
     * @brief Converts NgoSenMode to int and vice versa.
     */
    int        modeToInt(NgoSenMode mode);
    NgoSenMode intToMode(int mode);

    /**
     * @brief W2U mode for w to ư conversion.
     */
    enum class W2UMode : std::uint8_t {
        Disabled   = 0,
        NonStart   = 1,
        Everywhere = 2,
    };

    FCITX_CONFIG_ENUM_NAME_WITH_I18N(W2UMode, N_("Disabled"), N_("Non-Start"), N_("Everywhere"));

    /**
     * @brief Bracket transform mode for [ -> ơ, ] -> ư conversion.
     */
    enum class BracketTransformMode : std::uint8_t {
        Disabled   = 0,
        NonStart   = 1,
        Everywhere = 2,
    };

    FCITX_CONFIG_ENUM_NAME_WITH_I18N(BracketTransformMode, N_("Disabled"), N_("Non-Start"), N_("Everywhere"));

    /**
     * @brief When the box that helps someone learning BiAn shows the keys that can follow.
     */
    enum class BiAnHintMode : std::uint8_t {
        Pause  = 0,
        Always = 1,
        Off    = 2,
    };

    FCITX_CONFIG_ENUM_NAME_WITH_I18N(BiAnHintMode, N_("Pause"), N_("Always"), N_("Off"));

    /**
     * @brief Modifier whose tap keeps the word being typed as it is.
     */
    enum class LockWordModifier : std::uint8_t {
        Disabled = 0,
        Shift    = 1,
        Ctrl     = 2,
        Alt      = 3,
    };

    FCITX_CONFIG_ENUM_NAME_WITH_I18N(LockWordModifier, N_("Disabled"), N_("Shift"), N_("Ctrl"), N_("Alt"));

    /**
     * @brief Which apps the toggle key switches.
     */
    enum class ToggleScope : std::uint8_t {
        AllApps = 0,
        EachApp = 1,
    };

    FCITX_CONFIG_ENUM_NAME_WITH_I18N(ToggleScope, N_("All apps"), N_("Each app"));

    // In the order of ConvertText's letterCase.
    enum class ConvertCase : std::uint8_t {
        Keep     = 0,
        Upper    = 1,
        Lower    = 2,
        Sentence = 3,
        Title    = 4,
    };

    FCITX_CONFIG_ENUM_NAME_WITH_I18N(ConvertCase, N_("Keep"), N_("UPPER CASE"), N_("lower case"), N_("Sentence case"), N_("Title Case"));

    /**
     * @brief Icon theme options.
     */
    enum class IconTheme : std::uint8_t {
        Auto,
        Light,
        Dark,
    };

    FCITX_CONFIG_ENUM_NAME_WITH_I18N(IconTheme, N_("Auto"), N_("Light"), N_("Dark"));

    enum class TrayIconSize : std::uint8_t {
        Normal,
        Large,
    };

    FCITX_CONFIG_ENUM_NAME_WITH_I18N(TrayIconSize, N_("Normal"), N_("Large"));

    // The typing a macro expands in.
    enum class MacroScope : std::uint8_t {
        Both,
        Vietnamese,
        English,
    };

    FCITX_CONFIG_ENUM_NAME_WITH_I18N(MacroScope, N_("Both"), N_("Vietnamese"), N_("English"));

    enum class TrayIconKind : std::uint8_t {
        ColourIcon,
        Letter,
        LanguageCode,
        Image,
    };

    FCITX_CONFIG_ENUM_NAME_WITH_I18N(TrayIconKind, N_("Colour icon"), N_("V / E"), N_("vi / en"), N_("Custom image"));

    // How many times a word is put back before it is kept as typed, for ngosen::Options::keepAfter.
    inline std::uint8_t timesToKeep(int keepAfter) {
        static constexpr std::uint8_t times[] = {1, 2, 3};
        return times[std::clamp(keepAfter, 0, 2)];
    }

    enum class UiLanguage : std::uint8_t {
        Vietnamese,
        English,
    };

    FCITX_CONFIG_ENUM_NAME(UiLanguage, "Vietnamese", "English");

    // Read by the settings window's launcher only. fcitx5 leaves a default value out of the file,
    // so Auto stands for no choice and a picked Qt is still written down.
    enum class SettingsToolkit : std::uint8_t {
        Auto,
        Qt,
        GTK,
    };

    FCITX_CONFIG_ENUM_NAME(SettingsToolkit, "Auto", "Qt", "GTK");

    struct InputMethodConstrain;
    struct InputMethodAnnotation;

    using InputMethodOption = Option<std::string, InputMethodConstrain, DefaultMarshaller<std::string>, InputMethodAnnotation>;

    /**
     * @brief Annotation for string list options in configuration UI.
     */
    struct StringListAnnotation : public EnumAnnotation {
        /**
         * @brief Sets the string list.
         * @param list Vector of strings to set.
         */
        void setList(std::vector<std::string> list) {
            list_ = std::move(list);
        }

        /**
         * @brief Gets the string list.
         * @return Reference to the list.
         */
        const auto& list() {
            return list_;
        }

        /**
         * @brief Dumps description to config.
         * @param config Config to write to.
         */
        void dumpDescription(RawConfig& config) const {
            EnumAnnotation::dumpDescription(config);
            config.setValueByPath("IsEnum", "True");
            for (size_t i = 0; i < list_.size(); ++i) {
                config.setValueByPath("Enum/" + std::to_string(i), list_[i]);
            }
        }

      protected:
        std::vector<std::string> list_; // NOLINT
    };

    struct InputMethodAnnotation : public StringListAnnotation {
        /**
         * @brief Dumps description with sub-config paths.
         * @param config Config to write to.
         */
        void dumpDescription(RawConfig& config) const {
            StringListAnnotation::dumpDescription(config);
            config.setValueByPath("LaunchSubConfig", "True");
        }
    };

    /**
     * @brief Annotation for time format list.
     */
    struct TimeFormatAnnotation : public StringListAnnotation {
        TimeFormatAnnotation() {
            list_ = {"%H:%M", "%H:%M:%S", "%I:%M:%S %p", "%I:%M %p", ""};
        }
    };

    /**
     * @brief Annotation for date format list.
     */
    struct DateFormatAnnotation : public StringListAnnotation {
        DateFormatAnnotation() {
            list_ = {"%d/%m/%Y", "%m/%d/%Y", "%Y-%m-%d", "%d/%m/%y", "%y-%m-%d", ""};
        }
    };

    /**
     * @brief Constraint validator for input method options.
     */
    struct InputMethodConstrain {
        using Type = std::string;

        /**
         * @brief Constructs with option pointer.
         * @param option Pointer to input method option.
         */
        InputMethodConstrain(const InputMethodOption* option) : option_(option) {}

        /**
         * @brief Validates if name is in the allowed list.
         * @param name Name to check.
         * @return True if valid.
         */
        bool check(const std::string& name) const {
            const auto& list = option_->annotation().list();
            if (list.empty()) {
                return true;
            }
            return std::find(list.begin(), list.end(), name) != list.end();
        }

        /**
         * @brief Dumps description (no-op).
         * @param config Unused.
         */
        void dumpDescription(RawConfig& /*unused*/) const {}

      private:
        const InputMethodOption* option_;
    };

    FCITX_CONFIGURATION(ngosenKeymap, Option<std::string> key{this, "Key", _("Key"), ""}; Option<std::string> value{this, "Value", _("Value"), ""};);

    FCITX_CONFIGURATION(ngosenMacro, Option<std::string> key{this, "Key", _("Key"), ""}; Option<std::string> value{this, "Value", _("Value"), ""};
                        OptionWithAnnotation<MacroScope, MacroScopeI18NAnnotation> scope{this, "Scope", _("Used When Typing"), MacroScope::Both};);

    FCITX_CONFIGURATION(ngosenMacroTable,
                        OptionWithAnnotation<std::vector<ngosenMacro>, ListDisplayOptionAnnotation> macros{
                            this, "Macro", _("Macro"), {}, {}, {}, ListDisplayOptionAnnotation("Key")};
                        // Set once the saved macros with a symbol in the key have their scope.
                        HiddenOption<bool> symbolMacrosScoped{this, "SymbolMacrosScoped", _("Symbol Macros Scoped"), false};);

    FCITX_CONFIGURATION(ngosenCustomKeymap,
                        OptionWithAnnotation<std::vector<ngosenKeymap>, ListDisplayOptionAnnotation> customKeymap{
                            this, "CustomKeymap", _("Custom Keymap"), {}, {}, {}, ListDisplayOptionAnnotation("Key")};);

    FCITX_CONFIGURATION(ngosenAppRule, Option<std::string> app{this, "App", _("App"), ""}; Option<int> mode{this, "Mode", _("Mode"), 0};);
    FCITX_CONFIGURATION(ngosenAppRules,
                        OptionWithAnnotation<std::vector<ngosenAppRule>, ListDisplayOptionAnnotation> rules{
                            this, "Rules", _("Rules"), {}, {}, {}, ListDisplayOptionAnnotation("App")};);

    // Where the toggle key last left each app; apart from the rules so a toggle never overwrites a picked mode.
    FCITX_CONFIGURATION(ngosenAppSwitch, Option<std::string> app{this, "App", _("App"), ""}; Option<bool> vietnamese{this, "Vietnamese", _("Vietnamese"), false};);
    FCITX_CONFIGURATION(ngosenAppSwitches,
                        OptionWithAnnotation<std::vector<ngosenAppSwitch>, ListDisplayOptionAnnotation> switches{
                            this, "Switches", _("Switches"), {}, {}, {}, ListDisplayOptionAnnotation("App")};);

    FCITX_CONFIGURATION(ngosenAppName, Option<std::string> app{this, "App", _("App"), ""};);
    FCITX_CONFIGURATION(ngosenAppNames,
                        OptionWithAnnotation<std::vector<ngosenAppName>, ListDisplayOptionAnnotation> apps{
                            this, "Apps", _("Apps"), {}, {}, {}, ListDisplayOptionAnnotation("App")};);

    // Apps with an input method or a charset of their own, one table for each.
    FCITX_CONFIGURATION(ngosenAppChoice, Option<std::string> app{this, "App", _("App"), ""}; Option<std::string> value{this, "Value", _("Value"), ""};);
    FCITX_CONFIGURATION(ngosenAppChoices,
                        OptionWithAnnotation<std::vector<ngosenAppChoice>, ListDisplayOptionAnnotation> apps{
                            this, "Apps", _("Apps"), {}, {}, {}, ListDisplayOptionAnnotation("App")};);

    /**
     * @brief Main configuration structure for the Ngó Sen input method.
     */
    FCITX_CONFIGURATION(
        ngosenConfig,

        OptionWithAnnotation<NgoSenMode, ngosen::ModeI18NAnnotation>                                     mode{this, "Mode", _("Mode"), NgoSenMode::Sen};
        Option<std::string, InputMethodConstrain, DefaultMarshaller<std::string>, InputMethodAnnotation> inputMethod{
            this, "InputMethod", _("Input Method"), ngosen::defaultOptions.inputMethod, InputMethodConstrain(&inputMethod), {}, InputMethodAnnotation()};
        OptionWithAnnotation<std::string, StringListAnnotation> outputCharset{
            this, "OutputCharset", _("Output Charset"), ngosen::defaultOptions.outputCharset, {}, {}, StringListAnnotation()};
        // Ctrl+Shift as in UniKey, pressed in either order; ngosen-engine.cpp keeps Ctrl+Space for older installs.
        KeyListOption toggleKey{this,
                                "ToggleKey",
                                _("Switch Between English and Vietnamese"),
                                {Key("Control+Shift_L"), Key("Control+Shift_R"), Key("Shift+Control_L"), Key("Shift+Control_R")},
                                KeyListConstrain({KeyConstrainFlag::AllowModifierLess, KeyConstrainFlag::AllowModifierOnly})};
        // All apps switch together, as in UniKey.
        OptionWithAnnotation<ToggleScope, ToggleScopeI18NAnnotation> toggleScope{this, "ToggleScope", _("Switch Applies To"), ToggleScope::AllApps};
        // What the toggle key last chose, for apps without a rule of their own.
        HiddenOption<bool> vietnameseOn{this, "VietnameseOn", _("Vietnamese On"), false};
        // Set once the settings were upgraded; fcitx5 leaves defaults out of the file, so nothing else tells.
        HiddenOption<int> settingsVersion{this, "SettingsVersion", _("Settings Version"), 0};
        // Set once the notification that Đoán dấu learns was shown.
        HiddenOption<bool> learningAnnounced{this, "LearningAnnounced", _("Learning Announced"), false};
        // Set once the notification about the first chat abbreviation expanded was shown.
        HiddenOption<bool> chatShorthandAnnounced{this, "ChatShorthandAnnounced", _("Chat Abbreviations Announced"), false};
        // The last feature release (X.Y) whose "What's new" notification was shown.
        HiddenOption<std::string> announcedVersion{this, "AnnouncedVersion", _("Announced Version"), ""}; KeyListOption modeMenuKey{
            this, "ModeMenuKey", _("Mode Menu Hotkey"), {Key("grave")}, KeyListConstrain({KeyConstrainFlag::AllowModifierLess, KeyConstrainFlag::AllowModifierOnly})};
        // No default: every key worth taking is already used by some app.
        KeyListOption                                           convertKey{this, "ConvertKey", _("Convert Selected Text Hotkey"), {}, KeyListConstrain()};
        OptionWithAnnotation<std::string, StringListAnnotation> convertFrom{
            this, "ConvertFrom", _("Convert From"), ngosen::defaultOptions.convertFrom, {}, {}, StringListAnnotation()};
        OptionWithAnnotation<std::string, StringListAnnotation> convertTo{this, "ConvertTo", _("Convert To"), ngosen::defaultOptions.convertTo, {}, {}, StringListAnnotation()};
        OptionWithAnnotation<ConvertCase, ConvertCaseI18NAnnotation> convertCase{this, "ConvertCase", _("Letter Case"),
                                                                                 static_cast<ConvertCase>(ngosen::defaultOptions.convertCase)};
        Option<bool>    convertStripDiacritics{this, "ConvertStripDiacritics", _("Remove Diacritics"), ngosen::defaultOptions.convertStripDiacritics};
        SubConfigOption appRules{this, "AppRules", _("App Rules"), "fcitx://config/addon/ngosen/app_rules"};
        OptionWithAnnotation<W2UMode, W2UModeI18NAnnotation>                           w2u{this, "W2U", _("Type w to Produce ư"), static_cast<W2UMode>(ngosen::defaultOptions.w2u)};
        OptionWithAnnotation<BracketTransformMode, BracketTransformModeI18NAnnotation> bracketTransform{this, "BracketTransform", _("Type [ -> ơ, ] -> ư, { -> Ơ, } -> Ư"),
                                                                                                        static_cast<BracketTransformMode>(ngosen::defaultOptions.bracketTransform)};

        Option<bool>                                                                   enableMacro{this, "EnableMacro", _("Enable Macro"), ngosen::defaultOptions.enableMacro};
        HiddenOption<bool> capitalizeMacro{this, "CapitalizeMacro", _("Capitalize Macro"), ngosen::defaultOptions.capitalizeMacro};
        Option<bool>       chatShorthand{this, "ChatShorthand", _("Expand chat abbreviations"), ngosen::defaultOptions.chatShorthand};

        Option<bool>       chatShorthandInTerminals{this, "ChatShorthandInTerminals", _("Also in terminals, with slip fixes"), ngosen::defaultOptions.chatShorthandInTerminals};
        OptionWithAnnotation<LockWordModifier, LockWordModifierI18NAnnotation> lockWordModifier{this, "LockWordModifier", _("Key to Keep the Word as Typed"),
                                                                                                static_cast<LockWordModifier>(ngosen::defaultOptions.lockWordKey)};
        Option<bool>              autoCapitalizeAfterPunctuation{this, "AutoCapitalizeAfterPunctuation", _("Capitalize the start of a sentence"),
                                                                 ngosen::defaultOptions.autoCapitalizeAfterPunctuation};
        Option<bool>              capitalizeStartOfText{this, "CapitalizeStartOfText", _("Capitalize the start of a line"), ngosen::defaultOptions.capitalizeStartOfText};
        Option<bool>              doubleSpaceToPeriod{this, "DoubleSpaceToPeriod", _("Double Space to Period"), ngosen::defaultOptions.doubleSpaceToPeriod};
        Option<bool>              doubleHyphenToEmDash{this, "DoubleHyphenToEmDash", _("Double Hyphen to Em-Dash (--)"), ngosen::defaultOptions.doubleHyphenToEmDash};
        Option<bool>              shortFinals{this, "ShortFinals", _("One key for ng, nh and ch at the end of a word"), ngosen::defaultOptions.shortFinals};
        Option<bool>              shortOnsets{this, "ShortOnsets", _("One key for đ, ph, gi and qu at the start of a word"), ngosen::defaultOptions.shortOnsets};
        Option<int, IntConstrain> bianLevel{this, "BiAnLevel", _("BiAn level"), ngosen::defaultOptions.bianLevel, IntConstrain(1, 4)};
        OptionWithAnnotation<BiAnHintMode, BiAnHintModeI18NAnnotation> bianHints{this, "BiAnHints", _("Show the keys that can follow"),
                                                                                 static_cast<BiAnHintMode>(ngosen::defaultOptions.bianHints)};
        Option<bool>       bianHintShorter{this, "BiAnHintShorter", _("Remind of the shorter way"), ngosen::defaultOptions.bianHintShorter};
        Option<bool>       bianMendTone{this, "BiAnMendTone", _("Add the tone key a word lacks"), ngosen::defaultOptions.bianMendTone};
        Option<bool>       bianWriteY{this, "BiAnWriteY", _("Write y for i in lý, mỹ, kỹ"), ngosen::defaultOptions.bianWriteY};
        HiddenOption<bool> retypeAfterSwitch{this, "RetypeAfterSwitch", _("Retype text typed before switching on"), ngosen::defaultOptions.retypeAfterSwitch};
        Option<bool>       retoneSelection{this, "RetoneSelection", _("Change the tone of a selected word"), ngosen::defaultOptions.retoneSelection};
        HiddenOption<bool> rawWordAfterSlash{this, "RawWordAfterSlash", _("Type a word that starts with / as is"), ngosen::defaultOptions.rawWordAfterSlash};
        Option<bool>       guessDiacritics{this, "GuessDiacritics", _("Add marks to words typed without them"), ngosen::defaultOptions.guessDiacritics};
        Option<bool>       fixMisspellings{this, "FixMisspellings", _("Fix mixed-up hỏi and ngã"), ngosen::defaultOptions.fixMisspellings};
        Option<bool>       fixTypos{this, "FixTypos", _("Fix mistyped words"), ngosen::defaultOptions.fixTypos};
        HiddenOption<bool> guessInTerminals{this, "GuessInTerminals", _("Guess in terminals too"), ngosen::defaultOptions.guessInTerminals};
        Option<bool>       learnDiacritics{this, "LearnDiacritics", _("Learn from what you type"), ngosen::defaultOptions.learnDiacritics};
        Option<bool>       autoNonVnRestore{this, "AutoNonVnRestore", _("Auto Restore Invalid Words"), ngosen::defaultOptions.autoNonVnRestore};
        Option<bool>       preferEnglish{this, "PreferEnglish", _("Prefer English words with the same keys"), ngosen::defaultOptions.preferEnglish};
        Option<bool>       dropExtraKeys{this, "DropExtraKeys", _("Drop extra keys and add missing spaces"), ngosen::defaultOptions.dropExtraKeys};
        HiddenOption<bool> modernStyle{this, "ModernStyle", _("Use oà, uý (Instead Of òa, úy)"), ngosen::defaultOptions.modernStyle};
        HiddenOption<bool> freeMarking{this, "FreeMarking", _("Allow Type With More Freedom"), ngosen::defaultOptions.freeMarking};
        OptionWithAnnotation<TrayIconSize, TrayIconSizeI18NAnnotation> trayIconSize{this, "TrayIconSize", _("Tray Icon Size"), TrayIconSize::Normal};
        OptionWithAnnotation<TrayIconKind, TrayIconKindI18NAnnotation> trayIconKind{this, "TrayIconKind", _("Tray Icon Shows"), TrayIconKind::ColourIcon};
        // The settings window copies the picked images into the user's icon theme and stores the copies here.
        Option<std::string> trayImageVietnamese{this, "TrayImageVietnamese", _("Tray image for Vietnamese"), ""};
        Option<std::string> trayImageEnglish{this, "TrayImageEnglish", _("Tray image for English"), ""};

        // Settings and Save typing log have no option: without them the menu could not lead back.

        Option<bool> enableDictionary{this, "EnableDictionary", _("Custom Dictionary"), false};
        Option<bool> enableCustomKeymap{this, "EnableCustomKeymap", _("Custom Keymap"), false};

        Option<bool> showModeTeencode{this, "ShowModeTeencode", _("Show teencode"), false}; Option<bool> showModeVim{this, "ShowModeVim", _("Show Vim mode"), false};
        Option<bool>                                                                                     showModeLatex{this, "ShowModeLatex", _("Show LaTeX symbols"), false};
        HiddenOption<bool> enableMacroInOffMode{this, "EnableMacroInOffMode", _("Allow Macro in Off Mode"), ngosen::defaultOptions.enableMacroInOffMode};

        OptionWithAnnotation<std::string, TimeFormatAnnotation> timeFormat{
            this, "TimeFormat", _("Time Format ($TIME in macro)"), ngosen::defaultOptions.timeFormat, {}, {}, TimeFormatAnnotation()};
        OptionWithAnnotation<std::string, DateFormatAnnotation> dateFormat{
            this, "DateFormat", _("Date Format ($DATE in macro)"), ngosen::defaultOptions.dateFormat, {}, {}, DateFormatAnnotation()};

        SubConfigOption                                          macroEditor{this, "MacroEditor", _("Macro"), "fcitx://config/addon/ngosen/ngosen-macro"};
        SubConfigOption                                          customKeymap{this, "CustomKeymap", _("Custom Keymap"), "fcitx://config/addon/ngosen/custom_keymap"};
        OptionWithAnnotation<IconTheme, IconThemeI18NAnnotation> iconTheme{this, "IconTheme", _("Icon Color"), IconTheme::Auto};
        Option<UiLanguage>                                       uiLanguage{this, "UiLanguage", _("Interface Language"), UiLanguage::Vietnamese};
        Option<SettingsToolkit>                                  settingsToolkit{this, "SettingsToolkit", _("Settings Window"), SettingsToolkit::Auto};);

} // namespace fcitx

#endif
