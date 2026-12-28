/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
#pragma once

#include "ngosen-host.h"
#include "ngosen-key.h"
#include "ngosen-program-name.h"

#include <cstdint>
#include <functional>
#include <memory>
#include <vector>

namespace fcitx {
    class CommonCandidateList;
    class InputContext;
    class Instance;
    class KeyEvent;
}

namespace ngosen {

    class FcitxHost final : public Host {
      public:
        // shellDropsKeys, when set, says whether GNOME Shell currently loses the keys we forward;
        // shellFocusedApp, when set, names the app GNOME Shell has focused; focusInUs, when set, is when the
        // engine last saw a field take focus; fcitxNamesShellApps says fcitx5 names the apps GNOME Shell relays;
        // shellPressesKeys, when set, says whether shellPressBackSpace can have GNOME Shell press keys;
        // clientNames, when set, names apps that report no name.
        FcitxHost(fcitx::InputContext* ic, fcitx::Instance* instance, const bool* shellDropsKeys = nullptr, const std::string* shellFocusedApp = nullptr,
                  const uint64_t* focusInUs = nullptr, bool fcitxNamesShellApps = false, const bool* shellPressesKeys = nullptr, std::function<bool(int)> shellPressBackSpace = {},
                  const ClientNames* clientNames = nullptr) :
            ic_(ic), instance_(instance), shell_drops_keys_(shellDropsKeys), shell_focused_app_(shellFocusedApp), focus_in_us_(focusInUs),
            fcitx_names_shell_apps_(fcitxNamesShellApps), shell_presses_keys_(shellPressesKeys), shell_press_backspace_(std::move(shellPressBackSpace)),
            client_names_(clientNames) {}

        void                       commitText(const std::string& text) override;
        void                       commitAfterKey(const std::string& text) override;
        bool                       commitOnItsWay() const override;
        void                       forwardKey(EditKey key, bool release, uint32_t time) override;
        void                       forwardKeyPress(uint32_t sym, uint32_t states, uint32_t code, bool release, uint32_t time) override;
        void                       deleteSurrounding(int offset, unsigned int size) override;
        bool                       pressSystemKeys(int count) override;

        Surrounding                surrounding() const override;
        Field                      field() const override;
        bool                       hasFocus() const override;
        std::optional<std::string> takeSelection() override;
        std::string                primarySelection() const override;

        void                       showPreedit(const std::string& text, bool underline) override;
        void                       clearPreedit() override;
        void                       resetPanel() override;
        void                       refreshPreedit() override;
        void                       refreshPanel() override;

        void                       showCandidates(const std::vector<std::string>& labels, int pageSize, std::function<void(size_t)> onPick) override;
        void                       hideCandidates() override;
        void                       setStatus(const std::string& text) override;
        std::string                translate(const char* text) const override;

        std::unique_ptr<Timer>     startTimer(uint64_t deadlineUs, uint64_t accuracyUs, std::function<bool(Timer&)> onTime) override;

        std::string                keyText(uint32_t sym) const override;

      private:
        bool                     takesOnlyNewerKeys() const;

        fcitx::InputContext*     ic_;
        fcitx::Instance*         instance_;
        const bool*              shell_drops_keys_;
        const std::string*       shell_focused_app_;
        const uint64_t*          focus_in_us_;
        bool                     fcitx_names_shell_apps_;
        const bool*              shell_presses_keys_;
        std::function<bool(int)> shell_press_backspace_;
        const ClientNames*       client_names_;
        // Commits waiting for the key event to end.
        std::vector<std::string> queued_commits_;
        std::unique_ptr<Timer>   queue_timer_;
        // Asked of the X server once per focus change; the field is read many times per key.
        mutable std::optional<uint64_t> window_asked_at_;
        mutable bool                    takes_only_newer_keys_ = false;
        uint64_t                        queue_sent_us_         = 0;
    };

    class FcitxKeyPress final : public KeyPress {
      public:
        explicit FcitxKeyPress(fcitx::KeyEvent& event) : event_(event) {}

        uint32_t    sym() const override;
        uint32_t    states() const override;
        bool        isRelease() const override;
        bool        isModifier() const override;
        bool        isBareShift() const override;
        uint32_t    code() const override;
        uint32_t    time() const override;
        bool        hasModifier() const override;
        bool        isCursorMove() const override;
        std::string name() const override;
        void        replaceSym(uint32_t sym) override;
        void        accept() override;
        bool        accepted() const override;

      private:
        fcitx::KeyEvent& event_;
    };

} // namespace ngosen
