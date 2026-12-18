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

        fcitx::Key    toFcitxKey(EditKey key) {
            switch (key) {
                case EditKey::BackSpace: return fcitx::Key(FcitxKey_BackSpace, fcitx::KeyStates(), BackSpaceKeycode);
                case EditKey::Right: return fcitx::Key(FcitxKey_Right);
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
        ic_->commitString(text);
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
        if (caps.test(CapabilityFlag::NoAutoUpperCase))
            return true;
        if (!caps.test(CapabilityFlag::Lowercase) || caps.testAny(fcitx::CapabilityFlags{CapabilityFlag::UppercaseWords, CapabilityFlag::UppwercaseSentences}))
            return false;
        // Qt WebEngine asks for lower case in every text box. Wayland adds the wish for capitals it leaves
        // out here, so only a field that also turns spell checking off, as for codes, means it.
        const bool fromQtOrGtkModule = frontend == "dbus" || frontend == "fcitx4";
        return !fromQtOrGtkModule || caps.test(CapabilityFlag::NoSpellCheck);
    }

    Field FcitxHost::field() const {
        const auto& caps = ic_->capabilityFlags();
        Field       f;
        f.frontend         = ic_->frontend();
        f.program          = normalizeProgramName(relayedAppName(ic_->program(), ic_->frontend(), shell_focused_app_));
        f.surroundingText  = caps.test(fcitx::CapabilityFlag::SurroundingText);
        f.preedit          = caps.test(fcitx::CapabilityFlag::Preedit);
        f.formattedPreedit = caps.test(fcitx::CapabilityFlag::FormattedPreedit);
        f.url              = caps.test(fcitx::CapabilityFlag::Url);
        f.keyEventOrderFix = caps.test(fcitx::CapabilityFlag::KeyEventOrderFix);
        f.password         = caps.test(fcitx::CapabilityFlag::Password);
        f.sensitive        = caps.test(fcitx::CapabilityFlag::Sensitive);
        f.noAutoCapital    = asksForNoCapitals(caps, f.frontend);
        f.terminal         = caps.test(fcitx::CapabilityFlag::Terminal);
        f.caretWidth       = ic_->cursorRect().width();
        f.caretHeight      = ic_->cursorRect().height();
        // The panels the emoji hint was tried on; another may show nothing while Tab is held for it.
        const std::string ui = instance_->currentUI();
        f.drawsCandidates =
            (ui == "classicui" || ui == "kimpanel") && fcitx::modeMenuCanDraw(ui, f.frontend, ic_->display(), caps.test(fcitx::CapabilityFlag::ClientSideInputPanel));
        if (f.program != ic_->program())
            f.reportedProgram = ic_->program();
        // A client of fcitx5's own IBus server names itself; one GNOME Shell relays gets GNOME's id for the app.
        f.relayedByShell = f.frontend == "ibus" && (ic_->program() == "gnome-shell" || (fcitx_names_shell_apps_ && isGnomeAppId(ic_->program())));
        // GNOME Shell tells which app has focus a moment after the focus moves.
        f.appNameCurrent = focus_in_us_ != nullptr && monotonicUs() > *focus_in_us_ + 50000;
        // fcitx5 before 5.1.22 names every app GNOME Shell relays after the shell; fixed GNOME versions come with newer fcitx5.
        f.sendsNoKeys = shell_drops_keys_ != nullptr && *shell_drops_keys_ && f.frontend == "ibus" && ic_->program() == "gnome-shell";
        // Keys GNOME Shell presses go to the focused window; only X11 windows need them.
        f.shellPressesKeys = shell_presses_keys_ != nullptr && *shell_presses_keys_ && f.frontend == "xim";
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

    void FcitxHost::showHint(const std::string& text) {
        fcitx::Text hint;
        // DontCommit makes the IBus frontend ask GNOME Shell to drop the hint on focus out rather than commit it.
        if (!text.empty())
            hint.append(text, fcitx::TextFormatFlags{fcitx::TextFormatFlag::Underline, fcitx::TextFormatFlag::DontCommit});
        // The cursor stays at the end of the word, before the hint.
        hint.setCursor(0);
        ic_->inputPanel().setClientPreedit(hint);
        ic_->updatePreedit();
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

    void FcitxHost::showCandidates(const std::vector<std::string>& labels, int pageSize, std::function<void(size_t)> onPick, CandidateLayout layout) {
        const bool row  = layout == ngosen::CandidateLayout::Row;
        auto       list = std::make_unique<fcitx::CommonCandidateList>();
        list->setLayoutHint(row ? fcitx::CandidateLayoutHint::Horizontal : fcitx::CandidateLayoutHint::Vertical);
        list->setPageSize(pageSize);
        for (size_t i = 0; i < labels.size(); ++i) {
            fcitx::Text label;
            label.append(labels[i], fcitx::TextFormatFlag::NoFlag);
            list->append(std::make_unique<PickableCandidate>(std::move(label), onPick, i));
        }
        list->setGlobalCursorIndex(row ? -1 : 0);
        ic_->inputPanel().setCandidateList(std::move(list));
    }

    void FcitxHost::hideCandidates() {
        ic_->inputPanel().setCandidateList(nullptr);
    }

    std::shared_ptr<fcitx::CommonCandidateList> FcitxHost::candidateList() const {
        return std::dynamic_pointer_cast<fcitx::CommonCandidateList>(ic_->inputPanel().candidateList());
    }

    std::optional<CandidatePage> FcitxHost::candidates() const {
        auto list = candidateList();
        if (!list) {
            return std::nullopt;
        }
        CandidatePage page;
        page.total    = list->totalSize();
        page.page     = list->currentPage();
        page.pageSize = list->pageSize();
        page.cursor   = list->globalCursorIndex();
        page.hasNext  = list->hasNext();
        page.hasPrev  = list->hasPrev();
        return page;
    }

    void FcitxHost::highlightCandidate(int index) {
        if (auto list = candidateList())
            list->setGlobalCursorIndex(index);
    }

    void FcitxHost::nextCandidatePage() {
        if (auto list = candidateList())
            list->next();
    }

    void FcitxHost::prevCandidatePage() {
        if (auto list = candidateList())
            list->prev();
    }

    void FcitxHost::pickCandidate(int index) {
        if (auto list = candidateList())
            list->candidateFromAll(index).select(ic_);
    }

    void FcitxHost::setStatus(const std::string& text) {
        ic_->inputPanel().setAuxDown(fcitx::Text(text));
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
