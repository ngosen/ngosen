// SPDX-License-Identifier: GPL-3.0-or-later
//
// On an X11 session XTEST presses the keys a frontend cannot forward, and the backspaces for XIM clients.
// Clients whose forwarding works keep it; the address bar of Chromium-based clients, which report no surrounding text, selects an inline
// autocompletion, so there the old text is selected with Shift+Left and typed over. Under Xwayland, XIM clients get
// their backspaces as key events sent to their window.
#include "ngosen-engine.h"
#include "ngosen-utils.h"
#include "ngosen-xtest.h"
#include "test-input-context.h"

#include <fcitx/focusgroup.h>

#include <cstdlib>
#include <iostream>
#include <memory>
#include <string>
#include <vector>

namespace {

    void reportFailure(const std::string& step, const std::string& expected, const std::string& actual) {
        std::cerr << "Step: " << step << "\nExpected: " << expected << "\nActual: " << actual << '\n';
    }

    std::string joinCommits(const TestInputContext& context) {
        std::string out;
        for (const auto& commit : context.commits())
            out += "['" + commit + "']";
        return out.empty() ? "(none)" : out;
    }

    std::string joinSent(const TestInputContext& context) {
        std::string out;
        for (const auto& item : context.sent())
            out += (out.empty() || item[0] == '[' || out.back() == ']' ? "" : "|") + item;
        return out.empty() ? "(none)" : out;
    }

    std::string joinCounts(const std::vector<int>& counts) {
        std::string out;
        for (int count : counts)
            out += "[" + std::to_string(count) + "]";
        return out.empty() ? "(none)" : out;
    }

    uint64_t nowUs() {
        return fcitx::now(CLOCK_MONOTONIC);
    }

    // libuv timers count whole milliseconds from the loop's cached time; only lower bounds are checked.
    constexpr uint64_t ClockSlackUs = 3000;
    constexpr uint64_t SettleUs     = 50000;

    struct Harness {
        TestInstance&                     testInstance;
        fcitx::NgoSenEngine&              engine;
        fcitx::InputMethodEntry&          entry;
        std::vector<int>&                 sent;
        fcitx::FocusGroup*                window = nullptr; // the X display new contexts are on

        std::unique_ptr<TestInputContext> open(const std::string& program, const std::string& frontend, fcitx::CapabilityFlags caps, int caretWidth = 0) {
            sent.clear();
            auto context = std::make_unique<TestInputContext>(&testInstance.instance, program, frontend);
            context->setFocusGroup(window);
            context->setCapabilityFlags(caps);
            context->setCursorRect(fcitx::Rect(100, 80, 100 + caretWidth, 97));
            context->focusIn();
            fcitx::InputContextEvent focus(context.get(), fcitx::EventType::InputContextFocusIn);
            engine.activate(entry, focus);
            return context;
        }

        // Feeds a key as the X server would deliver it back to the input method.
        bool key(TestInputContext& context, fcitx::Key key, bool release, bool accepted, int time = 0) {
            fcitx::KeyEvent event(&context, key, release, time);
            engine.keyEvent(entry, event);
            if (event.accepted() != accepted) {
                reportFailure("key " + key.toString() + (release ? " up" : " down"), "accepted=" + std::to_string(accepted), "accepted=" + std::to_string(event.accepted()));
                return false;
            }
            return true;
        }

        // Types "tie", then the second e that replaces it with "tiê".
        bool typeTieE(TestInputContext& context) {
            for (char c : std::string("tie")) {
                if (!key(context, fcitx::Key(static_cast<fcitx::KeySym>(c)), false, false))
                    return false;
            }
            pumpEventLoop(testInstance.instance, 1);
            return key(context, fcitx::Key(FcitxKey_e), false, true);
        }

        // Chromium on X11 drops and regains focus right after our selection keys.
        void bounceFocus(TestInputContext& context) {
            fcitx::InputContextEvent out(&context, fcitx::EventType::InputContextFocusOut);
            engine.reset(entry, out);
            engine.deactivate(entry, out);
            fcitx::InputContextEvent in(&context, fcitx::EventType::InputContextFocusIn);
            engine.activate(entry, in);
        }

        template <typename Done>
        uint64_t pumpUntil(Done done, uint64_t deadlineUs) {
            while (!done() && nowUs() < deadlineUs)
                pumpEventLoop(testInstance.instance, 1);
            return nowUs();
        }
    };

    // The Chromium address bar selects an inline autocompletion after the typed text, so a BackSpace
    // would only remove that. Widening the selection with Shift+Left and typing over it replaces both.
    bool chromiumSelectsAndOvertypes(Harness& h, const std::string& program, const std::string& frontend, fcitx::CapabilityFlags caps, int bounceAfterMs = -1, int caretWidth = 1) {
        const std::string where   = frontend + " " + program + " with focus bounce after " + std::to_string(bounceAfterMs) + " ms: ";
        auto              context = h.open(program, frontend, caps, caretWidth);
        if (!h.typeTieE(*context))
            return false;
        if (h.sent != std::vector<int>{-1}) {
            reportFailure(where + "select one character through XTEST", "[-1]", joinCounts(h.sent));
            return false;
        }
        if (!context->forwarded().empty()) {
            reportFailure(where + "no forwarded key", "(none)", std::to_string(context->forwarded().size()) + " keys");
            return false;
        }
        // The selection keys come back through the input method and must reach the app.
        const auto shiftLeft = fcitx::Key(FcitxKey_Left, fcitx::KeyStates(fcitx::KeyState::Shift));
        if (!h.key(*context, fcitx::Key(FcitxKey_Shift_R), false, false) || !h.key(*context, shiftLeft, false, false) || !h.key(*context, shiftLeft, true, false))
            return false;
        pumpEventLoop(h.testInstance.instance, 5);
        if (!context->commits().empty()) {
            reportFailure(where + "no commit while Shift is still down", "(none)", joinCommits(*context));
            return false;
        }
        if (!h.key(*context, fcitx::Key(FcitxKey_Shift_R, fcitx::KeyStates(fcitx::KeyState::Shift)), true, false))
            return false;
        const uint64_t releasedAt = nowUs();
        if (bounceAfterMs >= 0) {
            h.pumpUntil([] { return false; }, releasedAt + bounceAfterMs * 1000ULL);
            h.bounceFocus(*context);
        }
        const uint64_t committedAt = h.pumpUntil([&] { return !context->commits().empty(); }, releasedAt + 500000);
        if (context->commits() != std::vector<std::string>{"ê"}) {
            reportFailure(where + "type ê over the selection", "['ê']", joinCommits(*context));
            return false;
        }
        if (!context->forwarded().empty()) {
            reportFailure(where + "no backspace in the address bar", "(none)", std::to_string(context->forwarded().size()) + " keys");
            return false;
        }
        // Chromium asks the input method about each key before it handles the key, so the Left presses
        // may still be pending when the Shift release comes back.
        if (committedAt - releasedAt + ClockSlackUs < SettleUs) {
            reportFailure(where + "commit at least 50 ms after Shift is released", ">= 50000 us", std::to_string(committedAt - releasedAt) + " us");
            return false;
        }
        return true;
    }

    bool isTap(const std::vector<fcitx::ForwardKeyEvent>& keys, size_t at, fcitx::KeySym sym) {
        return keys.size() >= at + 2 && keys[at].key().sym() == sym && keys[at + 1].key().sym() == sym;
    }

    // Google Docs and Slides report a thin caret like the address bar, but keep focus when Shift+Left
    // selects, and a commit then does not replace the selection (#516).
    bool fieldKeepingFocusDeletesWithBackSpace(Harness& h, const std::string& program, const std::string& frontend, fcitx::CapabilityFlags caps) {
        const std::string where   = frontend + " " + program + " keeping focus: ";
        auto              context = h.open(program, frontend, caps, 2);
        if (!h.typeTieE(*context))
            return false;
        const auto shiftLeft = fcitx::Key(FcitxKey_Left, fcitx::KeyStates(fcitx::KeyState::Shift));
        if (!h.key(*context, fcitx::Key(FcitxKey_Shift_R), false, false) || !h.key(*context, shiftLeft, false, false) || !h.key(*context, shiftLeft, true, false) ||
            !h.key(*context, fcitx::Key(FcitxKey_Shift_R, fcitx::KeyStates(fcitx::KeyState::Shift)), true, false))
            return false;
        h.pumpUntil([&] { return !context->commits().empty(); }, nowUs() + 800000);
        if (context->commits() != std::vector<std::string>{"ê"}) {
            reportFailure(where + "commit ê", "['ê']", joinCommits(*context));
            return false;
        }
        if (context->forwarded().size() != 4 || !isTap(context->forwarded(), 0, FcitxKey_Right) || !isTap(context->forwarded(), 2, FcitxKey_BackSpace)) {
            reportFailure(where + "drop the selection, then delete with a backspace", "[Right][BackSpace]", std::to_string(context->forwarded().size()) + " keys");
            return false;
        }
        // The field has answered: the next replacement goes straight to backspaces.
        h.sent.clear();
        if (!h.key(*context, fcitx::Key(FcitxKey_s), false, true))
            return false;
        h.pumpUntil([&] { return context->commits().size() >= 2; }, nowUs() + 800000);
        if (!h.sent.empty() || context->commits().size() != 2 || context->commits()[1] != "ế" || context->forwarded().size() != 6) {
            reportFailure(where + "no second selection", "no XTEST, ế after one more backspace", joinCounts(h.sent) + ", " + joinCommits(*context));
            return false;
        }
        // Focus may now be in another field, so ask again.
        h.bounceFocus(*context);
        if (!h.key(*context, fcitx::Key(FcitxKey_space), false, false) || !h.typeTieE(*context))
            return false;
        if (h.sent != std::vector<int>{-1}) {
            reportFailure(where + "select again after focus moved", "[-1]", joinCounts(h.sent));
            return false;
        }
        return true;
    }

    // XTEST presses BackSpace like a keyboard, and the last one comes back to the input method as the
    // sentinel. SDL takes neither forwarded keys nor surrounding text; XIM clients can hand a forwarded key
    // back after the commit.
    bool pressesBackSpaceThroughXTest(Harness& h, const std::string& program, const std::string& frontend, fcitx::CapabilityFlags caps,
                                      fcitx::KeyStates sentinelStates = fcitx::KeyStates(), uint64_t holdsCommitUs = 0) {
        const std::string where   = frontend + " " + program + ": ";
        auto              context = h.open(program, frontend, caps);
        if (!h.typeTieE(*context))
            return false;
        if (h.sent != std::vector<int>{2} || !context->forwarded().empty()) {
            reportFailure(where + "press one BackSpace plus the sentinel through XTEST, forward nothing", "[2], 0 forwarded",
                          joinCounts(h.sent) + ", " + std::to_string(context->forwarded().size()) + " forwarded");
            return false;
        }
        // XTEST sends the presses in one burst, so the X server gives them the same time.
        constexpr int CodeBackSpace = 22;
        constexpr int BurstTime     = 5000;
        const auto    backSpace     = fcitx::Key(FcitxKey_BackSpace, fcitx::KeyStates(), CodeBackSpace);
        const auto    sentinel      = fcitx::Key(FcitxKey_BackSpace, sentinelStates, CodeBackSpace);
        if (!h.key(*context, backSpace, false, false, BurstTime))
            return false;
        const uint64_t sentinelAt = nowUs();
        if (!h.key(*context, sentinel, false, true, BurstTime))
            return false;
        h.pumpUntil([&] { return !context->commits().empty(); }, nowUs() + 500000);
        // A stalled machine only makes the measured wait longer.
        const uint64_t waitedUs = nowUs() - sentinelAt;
        if (waitedUs < holdsCommitUs) {
            reportFailure(where + "give the client time to apply the backspace", "at least " + std::to_string(holdsCommitUs) + " us", std::to_string(waitedUs) + " us");
            return false;
        }
        if (context->commits() != std::vector<std::string>{"ê"}) {
            reportFailure(where + "commit once the sentinel is back", "['ê']", joinCommits(*context));
            return false;
        }
        return true;
    }

    // An XTEST backspace let through reaches the client as an XIM forward too, and IBus's XIM server
    // sometimes gets it back unprocessed. It is ours: the client must get it again before the commit,
    // and the word must keep its letters.
    bool takesBackAHandedBackBackSpace(Harness& h) {
        auto context = h.open("xim", "xim", fcitx::CapabilityFlags{});
        if (!h.typeTieE(*context))
            return false;
        const auto backSpace = fcitx::Key(FcitxKey_BackSpace);
        if (!h.key(*context, backSpace, false, false) || !h.key(*context, backSpace, false, true))
            return false;
        if (!h.key(*context, backSpace, false, false))
            return false;
        if (!context->commits().empty()) {
            reportFailure("xim: no commit when the backspace comes back", "(none)", joinCommits(*context));
            return false;
        }
        h.pumpUntil([&] { return !context->commits().empty(); }, nowUs() + 500000);
        pumpEventLoop(h.testInstance.instance, 1);
        if (!h.key(*context, fcitx::Key(FcitxKey_s), false, true) || h.sent.size() != 2) {
            reportFailure("xim: press backspaces for s", "2 bursts", joinCounts(h.sent));
            return false;
        }
        for (int i = 1; i < h.sent.back(); ++i) {
            if (!h.key(*context, backSpace, false, false))
                return false;
        }
        if (!h.key(*context, backSpace, false, true))
            return false;
        h.pumpUntil([&] { return context->commits().size() > 1; }, nowUs() + 500000);
        if (context->commits() != std::vector<std::string>{"ê", "ế"}) {
            reportFailure("xim: keep the word after a handed-back backspace", "['ê']['ế']", joinCommits(*context) + " after " + joinCounts(h.sent));
            return false;
        }
        return true;
    }

    enum class Outcome {
        Pass,
        Fail,
        Stalled
    };

    // A handed-back backspace can arrive a few ms after the sentinel, so the commit waits for it.
    Outcome waitsForALateHandBack(Harness& h) {
        auto context = h.open("xim", "xim", fcitx::CapabilityFlags{});
        if (!h.typeTieE(*context))
            return Outcome::Fail;
        const auto backSpace = fcitx::Key(FcitxKey_BackSpace);
        if (!h.key(*context, backSpace, false, false))
            return Outcome::Fail;
        // Timed before the sentinel starts the wait, so a stall anywhere after counts.
        const uint64_t sentinelAt = nowUs();
        if (!h.key(*context, backSpace, false, true))
            return Outcome::Fail;
        constexpr uint64_t LateUs = 10000;
        h.pumpUntil([] { return false; }, sentinelAt + LateUs);
        const bool stalled = nowUs() - sentinelAt > LateUs + 4000;
        if (!context->commits().empty()) {
            if (stalled)
                return Outcome::Stalled;
            reportFailure("xim: no commit before a late hand-back", "(none)", joinCommits(*context));
            return Outcome::Fail;
        }
        if (!h.key(*context, backSpace, false, false))
            return Outcome::Fail;
        h.pumpUntil([&] { return !context->commits().empty(); }, nowUs() + 500000);
        if (context->commits() != std::vector<std::string>{"ê"}) {
            reportFailure("xim: commit after a late hand-back", "['ê']", joinCommits(*context));
            return Outcome::Fail;
        }
        return Outcome::Pass;
    }

    bool waitsForALateHandBackOnce(Harness& h) {
        // A machine that stalls past the wait proves nothing; try again.
        for (int attempt = 0; attempt < 5; ++attempt) {
            const Outcome outcome = waitsForALateHandBack(h);
            if (outcome != Outcome::Stalled)
                return outcome == Outcome::Pass;
        }
        reportFailure("xim: hand a backspace back late", "one of 5 attempts", "machine stalled every time");
        return false;
    }

    bool commitsWhenBackspacesFail(Harness& h, const std::string& program, const std::string& frontend, fcitx::CapabilityFlags caps) {
        auto context = h.open(program, frontend, caps);
        if (!h.typeTieE(*context))
            return false;
        h.pumpUntil([&] { return !context->commits().empty(); }, nowUs() + 500000);
        if (context->commits() != std::vector<std::string>{"ê"}) {
            reportFailure(frontend + " " + program + ": commit when the backspaces cannot be sent", "['ê']", joinCommits(*context));
            return false;
        }
        return true;
    }

    // Clients whose forwarded keys already work keep forwarding.
    bool keepsForwarding(Harness& h, const std::string& program, const std::string& frontend, fcitx::CapabilityFlags caps, int caretWidth = 0) {
        const std::string where   = frontend + " " + program + ": ";
        auto              context = h.open(program, frontend, caps, caretWidth);
        if (!h.typeTieE(*context))
            return false;
        pumpEventLoop(h.testInstance.instance, 5);
        if (!h.sent.empty()) {
            reportFailure(where + "no XTEST key", "(none)", joinCounts(h.sent));
            return false;
        }
        const auto& forwarded = context->forwarded();
        if (forwarded.size() != 2 || forwarded[0].key().sym() != FcitxKey_BackSpace) {
            reportFailure(where + "forward the backspace", "[BackSpace down][BackSpace up]", std::to_string(forwarded.size()) + " keys");
            return false;
        }
        return true;
    }

    // A commit sent after its backspaces arrives in the same frame, so the word does not blink empty (#1406).
    bool commitsRightBehindForwardedKeys(Harness& h, const std::string& program) {
        const std::string where   = "xim " + program + ": ";
        auto              context = h.open(program, "xim", fcitx::CapabilityFlags{});
        if (!h.typeTieE(*context))
            return false;
        h.pumpUntil([&] { return !context->forwarded().empty(); }, nowUs() + 500000);
        if (!h.sent.empty()) {
            reportFailure(where + "no XTEST key", "(none)", joinCounts(h.sent));
            return false;
        }
        const auto& forwarded = context->forwarded();
        if (forwarded.size() != 2 || forwarded[0].key().sym() != FcitxKey_BackSpace) {
            reportFailure(where + "forward the backspace", "[BackSpace down][BackSpace up]", std::to_string(forwarded.size()) + " keys");
            return false;
        }
        if (context->sent() != std::vector<std::string>{"[BackSpace]", "[BackSpace up]", "ê"}) {
            reportFailure(where + "commit right behind the backspace", "[BackSpace][BackSpace up]ê", joinSent(*context));
            return false;
        }
        return true;
    }

    // A busy client sends the next key before our backspaces have gone out; they and the commit go out before it.
    bool forwardsBeforeTheNextKey(Harness& h, const std::string& program, bool bounce = false) {
        const std::string where   = "xim " + program + (bounce ? " after a focus bounce: " : ": ");
        auto              context = h.open(program, "xim", fcitx::CapabilityFlags{});
        if (!h.typeTieE(*context))
            return false;
        if (bounce)
            h.bounceFocus(*context);
        if (!h.key(*context, fcitx::Key(FcitxKey_n), false, false))
            return false;
        if (joinSent(*context) != "[BackSpace][BackSpace up]ê") {
            reportFailure(where + "forward the backspace and commit before the next key", "[BackSpace][BackSpace up]ê", joinSent(*context));
            return false;
        }
        return true;
    }

    // Focus left before the backspaces went out: they still go to that field, but the commit waits as before,
    // since the deletion flag is shared with the next field.
    bool waitsAfterFocusOut(Harness& h, const std::string& program) {
        const std::string where   = "xim " + program + ": ";
        auto              context = h.open(program, "xim", fcitx::CapabilityFlags{});
        if (!h.typeTieE(*context))
            return false;
        fcitx::InputContextEvent out(context.get(), fcitx::EventType::InputContextFocusOut);
        h.engine.deactivate(h.entry, out);
        h.pumpUntil([&] { return !context->forwarded().empty(); }, nowUs() + 500000);
        if (joinSent(*context) != "[BackSpace][BackSpace up]") {
            reportFailure(where + "forward without committing after focus out", "[BackSpace][BackSpace up]", joinSent(*context));
            return false;
        }
        return true;
    }

    // A shortcut reaches the app with its modifiers, after the backspaces and the commit.
    bool sendsBackspacesBeforeAShortcut(Harness& h, const std::string& program) {
        const std::string where   = "xim " + program + ": ";
        auto              context = h.open(program, "xim", fcitx::CapabilityFlags{});
        if (!h.typeTieE(*context))
            return false;
        if (!h.key(*context, fcitx::Key(FcitxKey_BackSpace, fcitx::KeyState::Ctrl), false, false))
            return false;
        if (joinSent(*context) != "[BackSpace][BackSpace up]ê") {
            reportFailure(where + "forward the backspace and commit before Ctrl+BackSpace", "[BackSpace][BackSpace up]ê", joinSent(*context));
            return false;
        }
        return true;
    }

    // Only our backspaces take the GPUI path; in Preedit the Enter that commits a word still goes straight to the app.
    bool passesPreeditEnter(Harness& h, const std::string& program) {
        const std::string where   = "xim " + program + " in Preedit: ";
        auto              context = h.open(program, "xim", fcitx::CapabilityFlags{fcitx::CapabilityFlag::Preedit});
        for (char c : std::string("tie")) {
            if (!h.key(*context, fcitx::Key(static_cast<fcitx::KeySym>(c)), false, true))
                return false;
        }
        if (!h.key(*context, fcitx::Key(FcitxKey_Return), false, false))
            return false;
        if (context->commits() != std::vector<std::string>{"tie"}) {
            reportFailure(where + "commit the word", "['tie']", joinCommits(*context));
            return false;
        }
        return true;
    }

    bool erasesWithCommittedDel(Harness& h, const std::string& program, const std::string& frontend, fcitx::CapabilityFlags caps) {
        const std::string where   = frontend + " " + program + ": ";
        auto              context = h.open(program, frontend, caps);
        if (!h.typeTieE(*context))
            return false;
        pumpEventLoop(h.testInstance.instance, 5);
        if (!h.sent.empty() || !context->forwarded().empty()) {
            reportFailure(where + "no key sent", "(none)", joinCounts(h.sent) + ", " + std::to_string(context->forwarded().size()) + " forwarded");
            return false;
        }
        if (context->commits() != std::vector<std::string>{"\x7fê"}) {
            reportFailure(where + "one commit erases e and types ê", "['<DEL>ê']", joinCommits(*context));
            return false;
        }
        return true;
    }

} // namespace

int main() {
    setenv("XDG_CURRENT_DESKTOP", "XFCE", 1);
    setenv("DISPLAY", ":0", 1);
    unsetenv("WAYLAND_DISPLAY");

    std::vector<int> sent;
    setXTestSenderForTest([&sent](int count) {
        sent.push_back(count);
        return true;
    });

    configureTestPaths("ngosen-x11-xtest-replacement");
    TestInstance        testInstance;
    fcitx::NgoSenEngine engine(&testInstance.instance);
    fcitx::RawConfig    config;
    config.setValueByPath("Mode", "Sen");
    config.setValueByPath("VietnameseOn", "True");
    config.setValueByPath("InputMethod", "Telex");
    engine.setConfig(config);

    fcitx::InputMethodEntry entry("ngosen", "Ngó Sen", "vi", "ngosen");
    Harness                 h{testInstance, engine, entry, sent};

    const auto              chromeCaps = fcitx::CapabilityFlags{fcitx::CapabilityFlag::Preedit, fcitx::CapabilityFlag::FormattedPreedit, fcitx::CapabilityFlag::KeyEventOrderFix};
    if (!chromiumSelectsAndOvertypes(h, "microsoft-edge", "dbus", chromeCaps, 0))
        return 1;
    // A busy machine delays the focus change past the usual settling time.
    if (!chromiumSelectsAndOvertypes(h, "microsoft-edge", "dbus", chromeCaps, 100))
        return 1;
    if (!chromiumSelectsAndOvertypes(h, "chromium", "fcitx4", fcitx::CapabilityFlags{fcitx::CapabilityFlag::Preedit, fcitx::CapabilityFlag::FormattedPreedit}))
        return 1;
    // Vivaldi's address bar is a web page field, which keeps focus while Shift+Left selects.
    if (!chromiumSelectsAndOvertypes(h, "vivaldi-bin", "dbus", chromeCaps, -1, 73))
        return 1;
    // Google Docs in Vivaldi reports a thin caret, and a commit there does not replace a selection.
    if (!keepsForwarding(h, "vivaldi-bin", "dbus", chromeCaps, 2))
        return 1;
    if (!fieldKeepingFocusDeletesWithBackSpace(h, "microsoft-edge", "dbus", chromeCaps))
        return 1;
    if (!pressesBackSpaceThroughXTest(h, "Medieval2", "dbus", fcitx::CapabilityFlags{fcitx::CapabilityFlag::Preedit, fcitx::CapabilityFlag::FormattedPreedit}))
        return 1;
    // fcitx5's XIM frontend marks a press as a repeat when the same key was released at the same time.
    if (!pressesBackSpaceThroughXTest(h, "wordcraft", "xim", fcitx::CapabilityFlags{}, fcitx::KeyStates(fcitx::KeyState::Repeat)))
        return 1;
    // ibus-x11 names no program.
    if (!takesBackAHandedBackBackSpace(h) || !waitsForALateHandBackOnce(h))
        return 1;
    // GPUI apps: rusty-teams and Zed.
    if (!commitsRightBehindForwardedKeys(h, "teams") || !commitsRightBehindForwardedKeys(h, "zed-editor") || !commitsRightBehindForwardedKeys(h, ".zed-editor-wrapped") ||
        !commitsRightBehindForwardedKeys(h, "zed"))
        return 1;
    if (!forwardsBeforeTheNextKey(h, "teams") || !sendsBackspacesBeforeAShortcut(h, "teams") || !waitsAfterFocusOut(h, "teams") || !forwardsBeforeTheNextKey(h, "teams", true))
        return 1;
    config.setValueByPath("Mode", "Preedit");
    engine.setConfig(config);
    if (!passesPreeditEnter(h, "teams"))
        return 1;
    config.setValueByPath("Mode", "Sen");
    engine.setConfig(config);
    // Fields inside a web page have no autocompletion, and Google Sheets moves the text under a Shift+Left selection.
    if (!keepsForwarding(h, "microsoft-edge", "dbus", chromeCaps))
        return 1;
    // A selection in a page field, such as Google Sheets autocompletion, is reported instead of the caret.
    if (!keepsForwarding(h, "microsoft-edge", "dbus", chromeCaps, 239))
        return 1;
    // VTE terminals report no surrounding text either, but print Shift+Left as an escape sequence.
    if (!keepsForwarding(h, "gnome-terminal-server", "dbus", chromeCaps))
        return 1;
    if (!keepsForwarding(h, "xfce4-terminal", "dbus", chromeCaps))
        return 1;
    // XTEST backspaces share one time, so Minecraft takes one of them.
    setXFocusedClassForTest([] { return "Minecraft* 1.21.4"; });
    fcitx::FocusGroup screen("x11::0", testInstance.instance.inputContextManager());
    fcitx::FocusGroup otherScreen("x11::1", testInstance.instance.inputContextManager());
    h.window = &screen;
    if (!keepsForwarding(h, "java", "xim", fcitx::CapabilityFlags{}))
        return 1;
    h.window = &otherScreen;
    if (!pressesBackSpaceThroughXTest(h, "java", "xim", fcitx::CapabilityFlags{}, fcitx::KeyStates(fcitx::KeyState::Repeat)))
        return 1;
    h.window = &screen;
    setXFocusedClassForTest([] { return "jetbrains-idea"; });
    if (!pressesBackSpaceThroughXTest(h, "java", "xim", fcitx::CapabilityFlags{}, fcitx::KeyStates(fcitx::KeyState::Repeat)))
        return 1;
    setXFocusedClassForTest({});
    h.window = nullptr;
    // XTEST would work for xterm too, but a DEL in the commit needs no wait.
    if (!erasesWithCommittedDel(h, "xterm", "xim", fcitx::CapabilityFlags{}))
        return 1;
    if (!keepsForwarding(h, "gtk3app", "dbus", fcitx::CapabilityFlags{fcitx::CapabilityFlag::SurroundingText, fcitx::CapabilityFlag::KeyEventOrderFix}))
        return 1;

    // WPS over IBus is only known to ignore forwarded keys under Xwayland.
    const auto wpsCaps = fcitx::CapabilityFlags{fcitx::CapabilityFlag::SurroundingText};
    if (!keepsForwarding(h, "wps", "ibus", wpsCaps))
        return 1;

    // Under Xwayland XTEST asks the user first, so clients that apply forwarded keys late get key events
    // sent to their window.
    unsetenv("DISPLAY");
    setXTestSenderForTest({});
    setXSendSenderForTest([&sent](int count) {
        sent.push_back(count);
        return true;
    });
    // Wine takes a commit before the keys still in its input queue; Proton names its program wine64-preloader.
    constexpr uint64_t WineHoldUs = 20000;
    for (const char* wine : {"wine-preloader", "wine64-preloader"}) {
        if (!pressesBackSpaceThroughXTest(h, wine, "xim", fcitx::CapabilityFlags{}, fcitx::KeyStates(fcitx::KeyState::Repeat), WineHoldUs))
            return 1;
    }
    if (!pressesBackSpaceThroughXTest(h, "wordcraft", "xim", fcitx::CapabilityFlags{}, fcitx::KeyStates(fcitx::KeyState::Repeat)))
        return 1;
    // WPS over IBus ignores forwarded keys and deletions through the surrounding text it claims to support,
    // and a spreadsheet cell can apply a sent backspace after a commit that follows it closely.
    constexpr uint64_t WpsHoldUs = 10000;
    if (!pressesBackSpaceThroughXTest(h, "wps", "ibus", wpsCaps, fcitx::KeyStates(), WpsHoldUs))
        return 1;
    if (!pressesBackSpaceThroughXTest(h, "et", "ibus", wpsCaps, fcitx::KeyStates(), WpsHoldUs))
        return 1;
    if (!pressesBackSpaceThroughXTest(h, "wpp", "ibus", wpsCaps, fcitx::KeyStates(), WpsHoldUs))
        return 1;
    if (!pressesBackSpaceThroughXTest(h, "wpsoffice", "ibus", wpsCaps, fcitx::KeyStates(), WpsHoldUs))
        return 1;
    if (!keepsForwarding(h, "qt5app", "ibus", wpsCaps))
        return 1;
    // With no sentinel coming, the word must not wait for one.
    setXSendSenderForTest([](int) { return false; });
    if (!commitsWhenBackspacesFail(h, "wps", "ibus", wpsCaps))
        return 1;
    setXSendSenderForTest([&sent](int count) {
        sent.push_back(count);
        return true;
    });
    // xterm drops sent events but runs a committed DEL like Backspace.
    if (!erasesWithCommittedDel(h, "xterm", "xim", fcitx::CapabilityFlags{}))
        return 1;
    // Emacs and XInput2 clients drop sent events too.
    if (!keepsForwarding(h, "emacs", "xim", fcitx::CapabilityFlags{}))
        return 1;
    if (!keepsForwarding(h, "gtk3app", "dbus", fcitx::CapabilityFlags{fcitx::CapabilityFlag::SurroundingText, fcitx::CapabilityFlag::KeyEventOrderFix}))
        return 1;
    setXSendSenderForTest({});
    return 0;
}
