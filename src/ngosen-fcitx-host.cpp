/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
#include "ngosen-fcitx-host.h"
#include "ngosen-app-quirks.h"
#include "ngosen-clock.h"
#include "ngosen-engine.h"

#include "ngosen-gnome-apps.h"
#include "ngosen-gnome-shell.h"
#include "ngosen-keysym.h"
#include "ngosen-monitor.h"
#include "ngosen-program-name.h"
#include "ngosen-ui-text.h"
#include "ngosen-utils.h"
#include "ngosen-xtest.h"

#ifdef NGOSEN_HAS_CLIPBOARD
#include <clipboard_public.h>
#endif
#include <fcitx-utils/key.h>
#include <fcitx/addonmanager.h>
#include <fcitx/candidatelist.h>
#include <fcitx/event.h>
#include <fcitx/instance.h>
#include <fcitx-utils/event.h>
#include <fcitx/inputcontext.h>
#include <fcitx/inputpanel.h>
#include <fcitx/text.h>
#include <fcitx/userinterface.h>

#include <algorithm>

namespace ngosen {

    // The typing logic compares keys against its own numbers, so they must match what fcitx5 sends.
    static_assert(key::space == FcitxKey_space);
    static_assert(key::exclam == FcitxKey_exclam);
    static_assert(key::asterisk == FcitxKey_asterisk);
    static_assert(key::plus == FcitxKey_plus);
    static_assert(key::minus == FcitxKey_minus);
    static_assert(key::period == FcitxKey_period);
    static_assert(key::slash == FcitxKey_slash);
    static_assert(key::Digit0 == FcitxKey_0);
    static_assert(key::Digit1 == FcitxKey_1);
    static_assert(key::Digit9 == FcitxKey_9);
    static_assert(key::equal == FcitxKey_equal);
    static_assert(key::question == FcitxKey_question);
    static_assert(key::A == FcitxKey_A);
    static_assert(key::a == FcitxKey_a);
    static_assert(key::z == FcitxKey_z);
    static_assert(key::ISO_Left_Tab == FcitxKey_ISO_Left_Tab);
    static_assert(key::BackSpace == FcitxKey_BackSpace);
    static_assert(key::Tab == FcitxKey_Tab);
    static_assert(key::Return == FcitxKey_Return);
    static_assert(key::Escape == FcitxKey_Escape);
    static_assert(key::Left == FcitxKey_Left);
    static_assert(key::Up == FcitxKey_Up);
    static_assert(key::Right == FcitxKey_Right);
    static_assert(key::Down == FcitxKey_Down);
    static_assert(key::Page_Up == FcitxKey_Page_Up);
    static_assert(key::Page_Down == FcitxKey_Page_Down);
    static_assert(key::KP_Space == FcitxKey_KP_Space);
    static_assert(key::KP_Tab == FcitxKey_KP_Tab);
    static_assert(key::KP_Enter == FcitxKey_KP_Enter);
    static_assert(key::KP_Multiply == FcitxKey_KP_Multiply);
    static_assert(key::KP_Add == FcitxKey_KP_Add);
    static_assert(key::KP_Subtract == FcitxKey_KP_Subtract);
    static_assert(key::KP_Decimal == FcitxKey_KP_Decimal);
    static_assert(key::KP_Divide == FcitxKey_KP_Divide);
    static_assert(key::KP_0 == FcitxKey_KP_0);
    static_assert(key::KP_9 == FcitxKey_KP_9);
    static_assert(key::KP_Equal == FcitxKey_KP_Equal);
    static_assert(key::Shift_L == FcitxKey_Shift_L);
    static_assert(key::Shift_R == FcitxKey_Shift_R);
    static_assert(key::Control_L == FcitxKey_Control_L);
    static_assert(key::Control_R == FcitxKey_Control_R);
    static_assert(key::Alt_L == FcitxKey_Alt_L);
    static_assert(key::Alt_R == FcitxKey_Alt_R);
    static_assert(key::Delete == FcitxKey_Delete);
    static_assert(modifier::Ctrl == static_cast<uint32_t>(fcitx::KeyState::Ctrl));

    namespace {
        // XKB keycode of BackSpace: evdev KEY_BACKSPACE (14) + 8.
        constexpr int BackSpaceKeycode = 22;
        // XKB keycode of left Shift: evdev KEY_LEFTSHIFT (42) + 8.
        constexpr int ShiftKeycode = 50;
        // XKB keycode of Return: evdev KEY_ENTER (28) + 8.
        constexpr int ReturnKeycode = 36;
        // XKB keycode of Tab: evdev KEY_TAB (15) + 8.
        constexpr int TabKeycode = 23;
        // XKB keycode of Right: evdev KEY_RIGHT (106) + 8. GNOME Shell ignores a forwarded key without one.
        constexpr int RightKeycode = 114;

        fcitx::Key    toFcitxKey(EditKey key) {
            switch (key) {
                case EditKey::BackSpace: return fcitx::Key(FcitxKey_BackSpace, fcitx::KeyStates(), BackSpaceKeycode);
                case EditKey::Right: return fcitx::Key(FcitxKey_Right, fcitx::KeyStates(), RightKeycode);
                case EditKey::Shift: return fcitx::Key(FcitxKey_Shift_L, fcitx::KeyStates(), ShiftKeycode);
                case EditKey::Return: return fcitx::Key(FcitxKey_Return, fcitx::KeyStates(), ReturnKeycode);
                case EditKey::ShiftReturn: return fcitx::Key(FcitxKey_Return, fcitx::KeyState::Shift, ReturnKeycode);
                case EditKey::Tab: return fcitx::Key(FcitxKey_Tab, fcitx::KeyStates(), TabKeycode);
                case EditKey::ShiftTab: return fcitx::Key(FcitxKey_ISO_Left_Tab, fcitx::KeyState::Shift, TabKeycode);
            }
            return fcitx::Key();
        }

        class FcitxTimer : public Timer {
          public:
            void rearm(uint64_t deadlineUs) override {
                source_->setTime(deadlineUs);
                source_->setOneShot();
            }

            std::unique_ptr<fcitx::EventSourceTime> source_;
        };

        // STX and ETX mark what is bold.
        fcitx::Text withBoldKeys(const std::string& text) {
            fcitx::Text marked;
            for (size_t at = 0; at < text.size();) {
                const bool   bold = text[at] == '\x02';
                const size_t from = at + (bold ? 1 : 0);
                const size_t end  = std::min(text.find(bold ? '\x03' : '\x02', from), text.size());
                marked.append(text.substr(from, end - from), bold ? fcitx::TextFormatFlag::Bold : fcitx::TextFormatFlag::NoFlag);
                at = bold ? end + 1 : end;
            }
            return marked;
        }

        class PickableCandidate : public fcitx::CandidateWord {
          public:
            PickableCandidate(fcitx::Text text, std::function<void(size_t)> onPick, size_t index) :
                fcitx::CandidateWord(std::move(text)), onPick_(std::move(onPick)), index_(index) {}

            void select(fcitx::InputContext* /*inputContext*/) const override {
                onPick_(index_);
            }

          private:
            std::function<void(size_t)> onPick_;
            size_t                      index_;
        };
    } // namespace

    void FcitxHost::commitText(const std::string& text) {
        if (queued_commits_.empty())
            ic_->commitString(text);
        else
            queued_commits_.push_back(text);
    }

    void FcitxHost::commitAfterKey(const std::string& text) {
        if (!takesCommitAsKeyText(field())) {
            commitText(text);
            return;
        }
        queued_commits_.push_back(text);
        if (queued_commits_.size() > 1)
            return;
        queue_timer_ = startTimer(monotonicUs(), 0, [this](Timer&) {
            for (const std::string& queued : std::exchange(queued_commits_, {}))
                ic_->commitString(queued);
            queue_sent_us_ = monotonicUs();
            return false;
        });
    }

    bool FcitxHost::commitOnItsWay() const {
        // The app reads a key's answer at once but a commit only on its next turn.
        constexpr uint64_t OvertakeUs = 50000;
        return !queued_commits_.empty() || (queue_sent_us_ != 0 && monotonicUs() < queue_sent_us_ + OvertakeUs);
    }

    void FcitxHost::forwardKey(EditKey key, bool release, uint32_t time) {
        ic_->forwardKey(toFcitxKey(key), release, static_cast<int>(time));
    }

    void FcitxHost::forwardKeyPress(uint32_t sym, uint32_t states, uint32_t code, bool release, uint32_t time) {
        ic_->forwardKey(fcitx::Key(static_cast<fcitx::KeySym>(sym), fcitx::KeyStates(states), static_cast<int>(code)), release, static_cast<int>(time));
    }

    void FcitxHost::deleteSurrounding(int offset, unsigned int size) {
        ic_->deleteSurroundingText(offset, size);
    }

    bool FcitxHost::pressSystemKeys(int count) {
        if (xtestAvailable()) {
            return xtestSendKeys(count);
        }
        const Field f = field();
        if (ngosen::takesSentKeyEvents(f))
            return xsendKeys(count);
        return f.shellPressesKeys && count > 0 && shell_press_backspace_ && shell_press_backspace_(count);
    }

    Surrounding FcitxHost::surrounding() const {
        const auto& s = ic_->surroundingText();
        if (!s.isValid()) {
            return {};
        }
        return {s.text(), s.cursor(), s.anchor()};
    }

    static bool asksForNoCapitals(const fcitx::CapabilityFlags& caps, const std::string& frontend) {
        using fcitx::CapabilityFlag;
        if (caps.testAny(fcitx::CapabilityFlags{CapabilityFlag::NoAutoUpperCase, CapabilityFlag::Email}))
            return true;
        if (!caps.test(CapabilityFlag::Lowercase) || caps.testAny(fcitx::CapabilityFlags{CapabilityFlag::UppercaseWords, CapabilityFlag::UppwercaseSentences}))
            return false;
        // Qt WebEngine asks for lower case in every text box. Wayland adds the wish for capitals it leaves
        // out here, so only a field that also turns spell checking off, as for codes, means it.
        const bool fromQtOrGtkModule = frontend == "dbus" || frontend == "fcitx4";
        return !fromQtOrGtkModule || caps.test(CapabilityFlag::NoSpellCheck);
    }

    bool FcitxHost::takesOnlyNewerKeys() const {
        const uint64_t focusedAt = focus_in_us_ != nullptr ? *focus_in_us_ : 0;
        if (window_asked_at_ != focusedAt) {
            window_asked_at_       = focusedAt;
            takes_only_newer_keys_ = xFocusTakesOnlyNewerKeys();
        }
        return takes_only_newer_keys_;
    }

    Field FcitxHost::field() const {
        const auto& caps = ic_->capabilityFlags();
        Field       f;
        f.frontend = ic_->frontend();
        f.program  = normalizeProgramName(relayedAppName(client_names_ != nullptr ? clientProgram(ic_, *client_names_) : ic_->program(), ic_->frontend(), shell_focused_app_));
        f.surroundingText  = caps.test(fcitx::CapabilityFlag::SurroundingText);
        f.preedit          = caps.test(fcitx::CapabilityFlag::Preedit);
        f.formattedPreedit = caps.test(fcitx::CapabilityFlag::FormattedPreedit);
        f.url              = caps.test(fcitx::CapabilityFlag::Url);
        f.keyEventOrderFix = caps.test(fcitx::CapabilityFlag::KeyEventOrderFix);
        f.password         = caps.test(fcitx::CapabilityFlag::Password);
        f.sensitive        = caps.test(fcitx::CapabilityFlag::Sensitive);
        f.noAutoCapital    = asksForNoCapitals(caps, f.frontend);
        f.terminal         = caps.test(fcitx::CapabilityFlag::Terminal);
        // The settings window asks for both cases at once, as no other app does: fcitx5-qt reports it as python3.
        f.macroTextBox = caps.test(fcitx::CapabilityFlag::Uppercase) && caps.test(fcitx::CapabilityFlag::Lowercase);
        f.x11Window    = ic_->display() == "x11:" + getEnv("DISPLAY");
        f.caretWidth   = ic_->cursorRect().width();
        f.caretHeight  = ic_->cursorRect().height();
        if (f.program != ic_->program())
            f.reportedProgram = ic_->program();
        // A client of fcitx5's own IBus server names itself; one GNOME Shell relays gets GNOME's id for the app.
        f.relayedByShell = f.frontend == "ibus" && (ic_->program() == "gnome-shell" || (fcitx_names_shell_apps_ && isGnomeAppId(ic_->program())));
        f.unnamedClient  = f.frontend == "ibus" && ic_->program().empty();
        // GNOME Shell tells which app has focus a moment after the focus moves.
        f.appNameCurrent = focus_in_us_ != nullptr && monotonicUs() > *focus_in_us_ + 50000;
        // fcitx5 before 5.1.22 names every app GNOME Shell relays after the shell; fixed GNOME versions come with newer fcitx5.
        f.sendsNoKeys = shell_drops_keys_ != nullptr && *shell_drops_keys_ && f.frontend == "ibus" && ic_->program() == "gnome-shell";
        // Keys GNOME Shell presses go to the focused window; only X11 windows need them.
        f.shellPressesKeys = shell_presses_keys_ != nullptr && *shell_presses_keys_ && f.frontend == "xim";
        // fcitx5 names the program, which is java for every Java game.
        f.newerKeysOnly = f.frontend == "xim" && f.x11Window && takesOnlyNewerKeys();
        return f;
    }

    bool FcitxHost::hasFocus() const {
        return ic_->hasFocus();
    }

    std::optional<std::string> FcitxHost::takeSelection() {
        return x11_selection.take();
    }

    std::string FcitxHost::primarySelection() const {
#ifdef NGOSEN_HAS_CLIPBOARD
        if (auto* clipboard = instance_->addonManager().addon("clipboard", true))
            return clipboard->call<fcitx::IClipboard::primary>(ic_);
#endif
        return {};
    }

    void FcitxHost::showPreedit(const std::string& text, bool underline) {
        fcitx::Text preedit;
        if (!text.empty())
            preedit.append(text, underline ? fcitx::TextFormatFlag::Underline : fcitx::TextFormatFlag::NoFlag);
        preedit.setCursor(static_cast<int>(preedit.textLength()));
        if (ic_->capabilityFlags().test(fcitx::CapabilityFlag::Preedit))
            ic_->inputPanel().setClientPreedit(preedit);
        else
            ic_->inputPanel().setPreedit(preedit);
    }

    void FcitxHost::clearPreedit() {
        ic_->inputPanel().setClientPreedit(fcitx::Text());
        ic_->inputPanel().setPreedit(fcitx::Text());
    }

    void FcitxHost::resetPanel() {
        ic_->inputPanel().reset();
    }

    void FcitxHost::refreshPreedit() {
        ic_->updatePreedit();
    }

    void FcitxHost::refreshPanel() {
        ic_->updateUserInterface(fcitx::UserInterfaceComponent::InputPanel);
    }

    void FcitxHost::showCandidates(const std::vector<std::string>& labels, int pageSize, std::function<void(size_t)> onPick) {
        auto list = std::make_unique<fcitx::CommonCandidateList>();
        list->setLayoutHint(fcitx::CandidateLayoutHint::Vertical);
        list->setPageSize(pageSize);
        for (size_t i = 0; i < labels.size(); ++i) {
            fcitx::Text label;
            label.append(labels[i], fcitx::TextFormatFlag::NoFlag);
            list->append(std::make_unique<PickableCandidate>(std::move(label), onPick, i));
        }
        list->setGlobalCursorIndex(0);
        ic_->inputPanel().setCandidateList(std::move(list));
    }

    void FcitxHost::hideCandidates() {
        ic_->inputPanel().setCandidateList(nullptr);
    }

    void FcitxHost::setStatus(const std::string& text) {
        // The window gives the status one line only, so the lines after it are rows of a list.
        const size_t             lineEnd = std::min(text.find('\n'), text.size());
        std::vector<fcitx::Text> rows;
        for (size_t at = lineEnd; at < text.size();) {
            const size_t end = std::min(text.find('\n', at + 1), text.size());
            rows.push_back(withBoldKeys(text.substr(at + 1, end - at - 1)));
            at = end;
        }
        ic_->inputPanel().setAuxDown(withBoldKeys(text.substr(0, lineEnd)));
        if (rows.empty())
            return;
        auto list = std::make_unique<fcitx::DisplayOnlyCandidateList>();
        list->setLayoutHint(fcitx::CandidateLayoutHint::Vertical);
        list->setContent(std::move(rows));
        ic_->inputPanel().setCandidateList(std::move(list));
    }

    // Hints follow Ngó Sen's interface language, like the tray menu, not the desktop's.
    std::string FcitxHost::translate(const char* text) const {
        return uiText(text);
    }

    std::unique_ptr<Timer> FcitxHost::startTimer(uint64_t deadlineUs, uint64_t accuracyUs, std::function<bool(Timer&)> onTime) {
        auto  timer = std::make_unique<FcitxTimer>();
        auto* self  = timer.get();
        // sd-event reads an accuracy of 0 as its default of 250 ms; 1 µs is the closest it gets to exact.
        timer->source_ = instance_->eventLoop().addTimeEvent(CLOCK_MONOTONIC, deadlineUs, std::max<uint64_t>(accuracyUs, 1),
                                                             [self, onTime = std::move(onTime)](fcitx::EventSourceTime*, uint64_t) { return onTime(*self); });
        return timer;
    }

    std::string FcitxHost::keyText(uint32_t sym) const {
        return fcitx::Key::keySymToUTF8(static_cast<fcitx::KeySym>(sym));
    }

    uint32_t FcitxKeyPress::sym() const {
        return event_.rawKey().sym();
    }

    uint32_t FcitxKeyPress::states() const {
        return event_.rawKey().states();
    }

    bool FcitxKeyPress::isRelease() const {
        return event_.isRelease();
    }

    bool FcitxKeyPress::isModifier() const {
        return event_.rawKey().isModifier();
    }

    bool FcitxKeyPress::isBareShift() const {
        // check() compares these states too, though they only choose the next key's character.
        const auto       states = event_.rawKey().states().unset(fcitx::KeyState::CapsLock).unset(fcitx::KeyState::NumLock).unset(fcitx::KeyState::Mod5);
        const fcitx::Key key(event_.rawKey().sym(), states);
        return key.check(FcitxKey_Shift_L) || key.check(FcitxKey_Shift_R);
    }

    uint32_t FcitxKeyPress::code() const {
        return static_cast<uint32_t>(event_.rawKey().code());
    }

    uint32_t FcitxKeyPress::time() const {
        return static_cast<uint32_t>(event_.time());
    }

    bool FcitxKeyPress::hasModifier() const {
        return event_.key().hasModifier();
    }

    bool FcitxKeyPress::isCursorMove() const {
        return event_.key().isCursorMove();
    }

    std::string FcitxKeyPress::name() const {
        return event_.key().toString();
    }

    void FcitxKeyPress::replaceSym(uint32_t sym) {
        event_.setKey(fcitx::Key(static_cast<fcitx::KeySym>(sym), event_.rawKey().states()));
    }

    void FcitxKeyPress::accept() {
        event_.filterAndAccept();
    }

    bool FcitxKeyPress::accepted() const {
        return event_.filtered();
    }

} // namespace ngosen
