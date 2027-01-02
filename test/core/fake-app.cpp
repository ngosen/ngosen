/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
#include "fake-app.h"

#include "fake-engine.h"
#include "ngosen-clock.h"
#include "ngosen-globals.h"
#include "ngosen-keysym.h"
#include "ngosen-state.h"
#include "ngosen-utf8.h"

#include <algorithm>

namespace ngosen::test {

    namespace {

        std::string encode(const std::u32string& text) {
            std::string out;
            for (char32_t c : text) {
                if (c < 0x80) {
                    out += static_cast<char>(c);
                } else if (c < 0x800) {
                    out += static_cast<char>(0xc0 | (c >> 6));
                    out += static_cast<char>(0x80 | (c & 0x3f));
                } else if (c < 0x10000) {
                    out += static_cast<char>(0xe0 | (c >> 12));
                    out += static_cast<char>(0x80 | ((c >> 6) & 0x3f));
                    out += static_cast<char>(0x80 | (c & 0x3f));
                } else {
                    out += static_cast<char>(0xf0 | (c >> 18));
                    out += static_cast<char>(0x80 | ((c >> 12) & 0x3f));
                    out += static_cast<char>(0x80 | ((c >> 6) & 0x3f));
                    out += static_cast<char>(0x80 | (c & 0x3f));
                }
            }
            return out;
        }

        constexpr int PreeditTurnMs = 2;

    } // namespace

    std::string telexOutput(const std::vector<uint32_t>& keys, bool reportsText) {
        FakeResources resources;
        return telexOutput(resources, keys, reportsText);
    }

    std::string telexOutput(FakeResources& resources, const std::vector<uint32_t>& keys, bool reportsText) {
        realMode = Mode::Preedit;
        realtextLen.store(0);
        FakeLoop loop;
        Field    field;
        field.frontend    = "wayland";
        field.preedit     = true;
        auto        owned = std::make_unique<FakeHost>(loop, field);
        FakeHost*   host  = owned.get();
        TypingState state(&resources, std::move(owned));
        if (reportsText)
            host->setSurrounding("", 0, 0);
        std::string text;
        size_t      seenCommits = 0;
        for (uint32_t sym : keys) {
            FakeKey down(sym);
            state.keyEvent(down);
            for (; seenCommits < host->commits().size(); ++seenCommits)
                text += host->commits()[seenCommits];
            if (!down.accepted()) {
                if (sym == key::BackSpace)
                    utf8::eraseLastCodepoint(text);
                else
                    text += host->keyText(down.appSym());
            }
            FakeKey up(sym, true);
            state.keyEvent(up);
        }
        return text + host->preedit();
    }

    std::string typeInApp(const Field& field, AppQuirks quirks, const std::vector<uint32_t>& keys, const std::vector<int>& gapsMs, int* slowestCommitMs) {
        FakeResources resources;
        return typeInApp(resources, field, quirks, keys, gapsMs, slowestCommitMs);
    }

    namespace {

        Typed typeKeys(FakeResources& resources, const Field& field, AppQuirks quirks, const std::vector<uint32_t>& keys, const std::vector<int>& gapsMs, int* slowestCommitMs) {
            realMode = Mode::Sen;
            realtextLen.store(0);
            FakeLoop    loop;
            auto        owned = std::make_unique<FakeApp>(loop, field, quirks);
            FakeApp*    app   = owned.get();
            TypingState state(&resources, std::move(owned));
            app->attach(&state);
            if (quirks.reportsOnFocus)
                state.surroundingUpdated();
            for (size_t i = 0; i < keys.size(); ++i) {
                app->type(keys[i]);
                loop.pump(gapsMs[i]);
            }
            loop.pump(300);
            if (slowestCommitMs != nullptr)
                *slowestCommitMs = app->slowestCommitMs();
            return {.text = app->text(), .sent = app->sent(), .shortcuts = app->shortcuts()};
        }
    } // namespace

    std::string typeInApp(FakeResources& resources, const Field& field, AppQuirks quirks, const std::vector<uint32_t>& keys, const std::vector<int>& gapsMs, int* slowestCommitMs) {
        return typeKeys(resources, field, quirks, keys, gapsMs, slowestCommitMs).text;
    }

    Typed typeInAppTraced(FakeResources& resources, const Field& field, AppQuirks quirks, const std::vector<uint32_t>& keys, const std::vector<int>& gapsMs) {
        return typeKeys(resources, field, quirks, keys, gapsMs, nullptr);
    }

    std::vector<std::string> pathMismatches(const Path& sent, const Path& expected) {
        std::vector<std::string> out;
        const auto               expect = [&out](const char* what, int want, int got) {
            if (want >= 0 && want != got)
                out.push_back(std::string(what) + ": want " + std::to_string(want) + ", got " + std::to_string(got));
        };
        expect("surrounding deletions", expected.surroundingDeletes, sent.surroundingDeletes);
        expect("forwarded backspaces", expected.forwardedBackSpaces, sent.forwardedBackSpaces);
        expect("system key presses", expected.systemKeyPresses, sent.systemKeyPresses);
        expect("preedits", expected.preedits, sent.preedits);
        expect("characters deleted through the surrounding text", expected.surroundingChars, sent.surroundingChars);
        return out;
    }

    void FakeApp::type(uint32_t sym) {
        keptForwarded_       = false;
        const auto     time  = static_cast<uint32_t>(monotonicUs() / 1000);
        const uint32_t state = ((sym & WithShift) != 0U ? modifier::Shift : 0U) | ((sym & WithCtrl) != 0U ? modifier::Ctrl : 0U);
        sym &= ~(WithShift | WithCtrl);
        // Apps ignore the locks.
        const uint32_t sent = state | (quirks_.locksOn ? modifier::Locks : 0U);
        FakeKey        down(sym, false, sent, time);
        // The key is down from its press on, so a key forwarded while handling it counts.
        if (quirks_.keyHoldMs > 0)
            heldSym_ = sym;
        if (sym == key::Control_L)
            ctrlDown_ = true;
        // The report held back since a deletion comes right before the next key.
        if (std::exchange(hidesEdit_, false)) {
            showsMovedCursor_ = false;
            inReport_         = true;
            state_->surroundingUpdated();
            inReport_ = false;
        }
        // As the fcitx5 shell does, a terminal hiding input gets the key without the typing logic.
        const bool hidden = state_->passesHiddenInput();
        if (sym == key::BackSpace && quirks_.erasesBeforeIme) {
            lastBackSpaceAt_ = time;
            eraseBefore(1);
        }
        if (!hidden)
            handleKey(down);
        if (std::exchange(showsOnNextKey_, false)) {
            showsMovedCursor_ = false;
            changed();
        }
        if (!down.accepted() && quirks_.keepsLastEditPerTurn)
            endTurn();
        if (!down.accepted())
            cursorPastBy_ = 0;
        if (!hidden && !down.accepted() && quirks_.resendsKeysWithoutText && keyText(sym).empty()) {
            FakeKey again(sym, false, modifier::Repeat, time);
            handleKey(again);
        }
        if (!down.accepted())
            quietUntilUs_ = 0;
        if (!down.accepted()) {
            if (sym == key::Return && quirks_.showsEnter)
                later(keyDelayMs(), [this, soft = state == modifier::Shift] { insert(soft ? U"\u2028" : U"\n", true); });
            else if ((sym == key::Tab || sym == key::ISO_Left_Tab) && quirks_.showsTab)
                later(quirks_.lagMs, [this, back = sym == key::ISO_Left_Tab || (state & modifier::Shift) != 0U] { insert(back ? U"⇤" : U"⇥", true); });
            else if (sym == key::BackSpace && quirks_.erasesBeforeIme)
                noteTypedKey();
            else if (sym == key::BackSpace) {
                lastBackSpaceAt_ = time;
                later(quirks_.lagMs, [this] {
                    noteTypedKey();
                    flushHeldLetters();
                    eraseBefore(backspaceSpan());
                });
            } else if ((state & modifier::Ctrl) != 0U || keyText(sym).empty() || sym == key::Delete || sym == key::Escape) {
                later(quirks_.lagMs, [this, sym, state] { applyFieldKey(sym, state); });
            } else if (const auto text = keyText(down.appSym()); !text.empty() && static_cast<unsigned char>(text[0]) >= 0x20 && text[0] != '\x7f')
                later(quirks_.lagMs, [this, text] {
                    if (std::exchange(cellOpensOnKey_, false)) {
                        text_.clear();
                        cursor_ = anchor_ = 0;
                    }
                    if (quirks_.redrawsSelectionInSteps && anchor_ != cursor_) {
                        typeOverSelection(utf8::decode(text));
                        return;
                    }
                    if (++typedTexts_ == quirks_.dropsTypedTextNumber) {
                        changed();
                        later(110, [this] { changed(); });
                        return;
                    }
                    if (typedTexts_ == quirks_.stallsTypedTextNumber) {
                        oldText_        = text_;
                        oldCursor_      = cursor_;
                        oldTextUntilUs_ = monotonicUs() + 150000;
                        later(50, [this] { changed(); });
                    }
                    if (quirks_.holdsLetters) {
                        noteTypedKey();
                        holdLetters(utf8::decode(text));
                        return;
                    }
                    insert(utf8::decode(text), true);
                });
        }

        if (quirks_.keyHoldMs > 0) {
            loop_.pump(quirks_.keyHoldMs);
            heldSym_ = 0;
        }
        FakeKey up(sym, true, sent);
        handleKey(up);
        // The app learns of the release only once the input method passes it on.
        if (sym == key::Control_L)
            ctrlDown_ = false;
    }

    void FakeApp::moveCursor(size_t to) {
        previousText_   = text_;
        previousCursor_ = cursor_;
        cursor_         = to < text_.size() ? to : text_.size();
        anchor_         = cursor_;
        announced_.reset();
        // A click makes Firefox declare its text again.
        surroundingDropped_ = false;
        hidesEdit_          = false;
        if (!quirks_.hidesCursorMoves)
            changed();
    }

    void FakeApp::reportCursorOnItsWay(size_t at) {
        reportedText_   = text_;
        reportedCursor_ = reportedAnchor_ = at;
        holdsUnreported_                  = true;
        later(0, [this] { state_->surroundingUpdated(); });
    }

    void FakeApp::withdrawText() {
        surroundingDropped_ = true;
        changed();
    }

    void FakeApp::copyTextAfterStartCursor() {
        previousText_   = text_;
        previousCursor_ = cursor_;
        text_ += text_;
        cursor_ = 0;
        anchor_ = 0;
        announced_.reset();
        changed();
    }

    void FakeApp::select(size_t anchor, size_t cursor) {
        previousText_   = text_;
        previousCursor_ = cursor_;
        anchor_         = anchor;
        cursor_         = cursor;
        if (quirks_.announcesSelection && anchor != cursor)
            announced_ = encode(text_.substr(std::min(anchor, cursor), anchor > cursor ? anchor - cursor : cursor - anchor));
        if (!quirks_.hidesCursorMoves)
            changed();
    }

    void FakeApp::suggest(const std::string& tail, bool selected) {
        previousText_    = text_;
        previousCursor_  = cursor_;
        const auto added = utf8::decode(tail);
        text_.insert(cursor_, added);
        anchor_ = cursor_;
        if (selected)
            cursor_ += added.size();
        changed();
    }

    void FakeApp::completeWord() {
        for (const auto& candidate : quirks_.completesTo) {
            const std::u32string word = utf8::decode(candidate);
            if (text_.empty() || cursor_ != text_.size() || text_.size() >= word.size() || word.compare(0, text_.size(), text_) != 0)
                continue;
            text_   = word;
            anchor_ = word.size();
            return;
        }
    }

    bool FakeApp::eraseSelection() {
        if (anchor_ == cursor_)
            return false;
        const size_t from = std::min(anchor_, cursor_);
        text_.erase(from, std::max(anchor_, cursor_) - from);
        cursor_ = anchor_ = from;
        return true;
    }

    std::string FakeApp::text() const {
        return encode(quirks_.keepsOwnText || quirks_.keepsOnlyCommits ? ownText_ : text_);
    }

    void FakeApp::showPreedit(const std::string& text, bool /*underline*/) {
        underlined_ = text;
        if (text.empty())
            return;
        preeditCleared_ = false;
        ++sent_.preedits;
        shownPreedit_ = text;
        if (quirks_.erasesOnPreedit && eraseSelection())
            changed();
        if (!quirks_.keepsOnlyCommits || composing_)
            return;
        preeditWaits_ = true;
        if (quirks_.keepsLastEditPerTurn)
            startTurn();
        else
            // WebKitGTK handles the preedit on a later main loop turn; a commit before then starts nothing.
            later(PreeditTurnMs, [this] {
                if (preeditWaits_)
                    startComposition();
            });
    }

    void FakeApp::clearPreedit() {
        preeditCleared_ = true;
    }

    void FakeApp::dropPreedit() {
        // mutter sends the commit of a turn before its preedit.
        if (quirks_.keepsOnlyCommits && quirks_.keepsLastEditPerTurn && turnPending_) {
            clearsPreeditAtTurnEnd_ = true;
            return;
        }
        // An empty preedit ends the composition with nothing in it.
        shownPreedit_.clear();
        preeditWaits_ = false;
        composing_    = false;
    }

    void FakeApp::startComposition() {
        preeditWaits_     = false;
        composing_        = true;
        compositionStart_ = text_.size();
    }

    // fcitx5 holds what a key sends, the commit event too, until the key is handled, for XIM and for a
    // client that fixes the key order.
    void FakeApp::handleKey(KeyPress& key) {
        const bool holds   = field_.frontend == "xim" || (field_.frontend == "dbus" && field_.keyEventOrderFix);
        holdsCommitEvents_ = holds;
        state_->keyEvent(key);
        holdsCommitEvents_ = false;
        for (const std::string& text : std::exchange(heldCommitEvents_, {}))
            state_->noteCommit(text);
    }

    void FakeApp::commitText(const std::string& text) {
        if (quirks_.joinsLinesOfPreedit && !shownPreedit_.empty() && text.find('\n') != std::string::npos) {
            std::string joined = text;
            std::replace(joined.begin(), joined.end(), '\n', ' ');
            shownPreedit_.clear();
            commitText(joined);
            return;
        }
        if (quirks_.longestCommit > 0 && text.size() > quirks_.longestCommit)
            closed_ = true;
        if (closed_)
            return;
        keptForwarded_             = false;
        const std::string reported = std::exchange(rewritesCommitEvent_, false) ? text + "x" : text;
        if (holdsCommitEvents_)
            heldCommitEvents_.push_back(reported);
        else if (state_)
            state_->noteCommit(reported);
        if (quirks_.dropsUndeclaredCommits && surroundingDropped_ && !text.empty() && !std::exchange(commitOfDeletion_, false))
            return;
        if (forwardedAt_ > 0) {
            slowestCommitMs_ = std::max(slowestCommitMs_, static_cast<int>((monotonicUs() - forwardedAt_) / 1000));
            forwardedAt_     = 0;
        }
        if (text.empty() && quirks_.emptyCommitsBeforeReport > 0) {
            const auto& ignored         = quirks_.ignoresRequestsOnEdits;
            const bool  ignoresRequests = std::find(ignored.begin(), ignored.end(), deletions_) != ignored.end();
            if (silentAfterDelete_ && !ignoresRequests && ++emptyCommits_ >= quirks_.emptyCommitsBeforeReport) {
                silentAfterDelete_ = false;
                changed();
            }
            return;
        }
        // mutter keeps one commit per turn, so even an empty one replaces the commit before it.
        if (text.empty() && quirks_.keepsLastEditPerTurn && turnPending_) {
            turnCommit_ = text;
            return;
        }
        // GTK asks for a new copy when a commit arrives, which shows the letters let out by then.
        if (text.empty() && quirks_.holdsLetters) {
            changed();
            return;
        }
        if (text.empty()) {
            if (quirks_.resendsOnEmptyCommit && !lastCommit_.empty())
                later(quirks_.lagMs, [this] {
                    if (focused_)
                        ownText_ += lastCommit_;
                });
            return;
        }
        if (++commits_ == quirks_.dropsCommitNumber)
            return;
        if (quirks_.resetsAfterCommit)
            later(1, [this] {
                // NgoSenEngine::reset ignores a reset while a word is open.
                if (state_ && state_->isEmptyHistory())
                    state_->appReset();
            });
        const size_t lineEnd    = text.find('\n');
        const bool   behindText = cursor_ > 0 && text_[cursor_ - 1] != U'\n' && text.find_first_not_of('\n') != std::string::npos;
        if (quirks_.keepsFirstLineOnly && lineEnd != std::string::npos && behindText) {
            later(quirks_.lagMs, [this, line = utf8::decode(text.substr(0, lineEnd))] {
                // Firefox keeps a U+200B at the cursor until the commit.
                if (cursor_ < text_.size() && text_[cursor_] == U'\u200b')
                    text_.erase(cursor_, 1);
                text_.insert(cursor_, line);
                changed();
            });
            return;
        }
        if (quirks_.makesParagraphsOfLines && lineEnd != std::string::npos) {
            later(quirks_.lagMs, [this, lines = utf8::decode(text)] {
                std::u32string shown;
                for (const char32_t c : lines)
                    shown.append(c == U'\n' ? 2 : 1, c);
                text_.insert(cursor_, shown);
                cursor_ = anchor_ = cursor_ + lines.size();
                changed();
            });
            return;
        }
        const uint64_t nowUs = monotonicUs();
        if (updateDueAt_ > nowUs && updateDueAt_ - nowUs <= CrossingUs)
            return;
        // Focus and redraws are checked again when the app gets to the commit, which can be after a
        // deletion sent just before it has emptied the field.
        if ((quirks_.dropsCommitsInReport && inReport_) || !focused_ || redraws_ > 0)
            return;
        if (quirks_.framesMs > 0) {
            atNextFrame([this, text] { insert(utf8::decode(text)); });
            return;
        }
        if (quirks_.keepsLastEditPerTurn) {
            turnCommit_ = text;
            startTurn();
            return;
        }
        if (heldDelete_) {
            const size_t   cursor  = cursor_;
            const size_t   size    = *heldDelete_;
            const size_t   back    = cursor >= size ? cursor - size : 0;
            const size_t   past    = cursor + utf8::decode(text).size();
            std::u32string deleted = text_;
            deleted.erase(back, cursor - back);
            reportMovedCursor(text_, past);
            if (quirks_.showsDeletionWithCursorPast) {
                later(24, [this, deleted, past] { reportMovedCursor(deleted, past); });
                later(41, [this, deleted, back] { reportMovedCursor(deleted, back); });
                later(42, [this, text] { applyHeldEdit(text); });
                return;
            }
            later(35, [this, back] { reportMovedCursor(text_, back); });
            later(47, [this, text] { applyHeldEdit(text); });
            return;
        }
        if (quirks_.losesCommitAmidBackspaces && queuedKeys_ > 0) {
            heldCommit_ += utf8::decode(text);
            return;
        }
        bounceAfterEdit();
        if (quirks_.holdsLetters && utf8::length(text) == 1) {
            holdLetters(utf8::decode(text));
            return;
        }
        later((quirks_.holdsLetters ? 0 : quirks_.lagMs) + quirks_.commitLagMs, [this, text] {
            if (focused_ && redraws_ == 0) {
                lastCommit_ = utf8::decode(text);
                insert(lastCommit_);
            }
        });
    }

    void FakeApp::forwardKeyPress(uint32_t sym, uint32_t states, uint32_t /*code*/, bool release, uint32_t /*time*/) {
        release = release && !quirks_.takesReleaseAsPress;
        if (!release && !quirks_.dropsForwardedKeys)
            later(quirks_.lagMs, [this, sym, states] { applyFieldKey(sym, states); });
    }

    // Keys that move the cursor, delete after it or run a shortcut; the rest change nothing here.
    bool FakeApp::applyFieldKey(uint32_t sym, uint32_t state) {
        if ((state & (modifier::Ctrl | modifier::Alt)) != 0U) {
            ++shortcuts_;
            if (state == modifier::Ctrl && sym == 'a')
                select(0, text_.size());
            // An Emacs-style binding, as GTK and macOS text fields have.
            if (state == modifier::Ctrl && sym == 'b')
                moveCursor(cursor_ > 0 ? cursor_ - 1 : 0);
            return true;
        }
        switch (sym) {
            case key::Left: moveCursor(cursor_ > 0 ? cursor_ - 1 : 0); return true;
            case key::Right: moveCursor(cursor_ + 1); return true;
            case key::Home: moveCursor(0); return true;
            case key::End: moveCursor(text_.size()); return true;
            case key::Delete:
                eraseAround(0, 1);
                changed();
                return true;
            default: return false;
        }
    }

    void FakeApp::forwardKey(EditKey key, bool release, uint32_t time) {
        release = release && !quirks_.takesReleaseAsPress;
        if (!release)
            quietUntilUs_ = 0;
        if ((key == EditKey::Tab || key == EditKey::ShiftTab) && !release && quirks_.showsTab && !quirks_.dropsForwardedKeys) {
            later(quirks_.lagMs, [this, key] { insert(key == EditKey::ShiftTab ? U"⇤" : U"⇥", true); });
            return;
        }
        if ((key == EditKey::Return || key == EditKey::ShiftReturn) && !release && quirks_.showsEnter && !quirks_.dropsForwardedKeys) {
            later(keyDelayMs(), [this, key] {
                endTurn();
                insert(key == EditKey::ShiftReturn ? U"\u2028" : U"\n", true);
            });
            return;
        }
        if (key == EditKey::Right && !release && !quirks_.dropsForwardedKeys) {
            later(quirks_.lagMs, [this] {
                if (quirks_.silentCursorMoves)
                    cursor_ = anchor_ = std::min(cursor_ + 1, text_.size());
                else if (quirks_.makesParagraphsOfLines && text_.compare(cursor_, 2, U"\n\n") == 0)
                    moveCursor(cursor_ + 2);
                else
                    moveCursor(cursor_ + 1);
            });
            return;
        }
        if (key == EditKey::BackSpace && backspaceLeftDown_) {
            if (release)
                backspaceLeftDown_ = false;
            else
                ++sent_.forwardedBackSpaces;
            return;
        }
        if (key != EditKey::BackSpace || release)
            return;
        ++sent_.forwardedBackSpaces;
        if (quirks_.keepsOneForwardedKey && std::exchange(keptForwarded_, true))
            return;
        if (quirks_.dropsForwardedKeys || (quirks_.dropsForwardedHeldKey && heldSym_ == key::BackSpace))
            return;
        if (quirks_.ctrlBackSpaceDeletesWord && ctrlDown_) {
            later(quirks_.lagMs, [this] {
                size_t start = cursor_;
                while (start > 0 && text_[start - 1] != U' ')
                    --start;
                eraseBefore(cursor_ - start);
            });
            return;
        }
        if (quirks_.dropsOldKeyPresses) {
            if (lastBackSpaceAt_ != 0 && static_cast<int32_t>(time - lastBackSpaceAt_) <= 0)
                return;
            lastBackSpaceAt_ = time;
        }
        if (forwardedAt_ == 0)
            forwardedAt_ = monotonicUs();
        if (quirks_.updateAfterBackspaceMs > 0)
            updateDueAt_ = monotonicUs() + static_cast<uint64_t>(quirks_.updateAfterBackspaceMs) * 1000;
        bounceAfterEdit();
        bounceEmptyAfterEdit();
        refocusAfterDeletion(1);
        if (quirks_.keyStepMs > 0) {
            ++backspaceBurst_;
            later(quirks_.keyStepMs * ++queuedKeys_, [this] {
                --queuedKeys_;
                eraseBefore(backspaceSpan());
                if (queuedKeys_ > 0)
                    return;
                const bool lost = backspaceBurst_ >= 2;
                backspaceBurst_ = 0;
                if (heldCommit_.empty())
                    return;
                const std::u32string held = std::move(heldCommit_);
                heldCommit_.clear();
                if (!lost)
                    insert(held);
            });
        } else if (quirks_.handsBackKeys)
            later(quirks_.lagMs, [this] { type(key::BackSpace); });
        else
            later((quirks_.backspacesSkipLag ? 0 : quirks_.lagMs) + quirks_.backspaceLagMs, [this] {
                noteTypedKey();
                surroundingDropped_ = false;
                cursorPastBy_       = 0;
                eraseBefore(backspaceSpan());
            });
    }

    void FakeApp::atNextFrame(std::function<void()> action) {
        const uint64_t frame = static_cast<uint64_t>(quirks_.framesMs) * 1000;
        timers_.push_back(loop_.add(openedAt_ + ((monotonicUs() - openedAt_) / frame + 1) * frame, [action = std::move(action)](Timer&) {
            action();
            return false;
        }));
    }

    // The input method sees the press in one frame, and the app gets it back in the next.
    void FakeApp::pressKeyInFrame() {
        const auto time = static_cast<uint32_t>(monotonicUs() / 1000);
        FakeKey    down(key::BackSpace, false, 0, time);
        handleKey(down);
        if (!down.accepted())
            atNextFrame([this] {
                const uint64_t frame = (monotonicUs() - openedAt_) / (static_cast<uint64_t>(quirks_.framesMs) * 1000);
                if (std::exchange(lastEraseFrame_, frame) != frame)
                    eraseBefore(backspaceSpan());
            });
        FakeKey up(key::BackSpace, true, 0, time);
        handleKey(up);
    }

    bool FakeApp::pressSystemKeys(int count) {
        if (!quirks_.takesXTest || count <= 0)
            return false;
        sent_.systemKeyPresses += count;
        if (quirks_.framesMs > 0) {
            for (int i = 0; i < count; ++i)
                atNextFrame([this] { pressKeyInFrame(); });
            return true;
        }
        later(quirks_.lagMs, [this, count] {
            // The X server stamps the burst with one time, and fcitx5's XIM frontend then marks every press after the first as a repeat.
            const auto time = static_cast<uint32_t>(monotonicUs() / 1000);
            for (int i = 0; i < count; ++i) {
                FakeKey down(key::BackSpace, false, i == 0 ? 0 : modifier::Repeat, time);
                handleKey(down);
                if (!down.accepted())
                    eraseBefore(backspaceSpan());
                FakeKey up(key::BackSpace, true, 0, time);
                handleKey(up);
            }
        });
        return true;
    }

    void FakeApp::deleteSurrounding(int offset, unsigned int size) {
        // VS Code drops a deletion while it still handles a letter, and takes as many of the repeated ones along.
        if (repeatsDue_ > 0)
            return;
        if (cursor_ == text_.size() || text_[cursor_] == U'\n')
            repeated_.erase(0, size);
        ++sent_.surroundingDeletes;
        sent_.surroundingChars += static_cast<int>(size);
        ++deletions_;
        if (quirks_.busyAfterDeletionMs > 0)
            busyUntilUs_ = monotonicUs() + static_cast<uint64_t>(quirks_.busyAfterDeletionMs) * 1000;
        if (quirks_.quietAfterDeletionMs > 0)
            quietUntilUs_ = monotonicUs() + static_cast<uint64_t>(quirks_.quietAfterDeletionMs) * 1000;
        refocusAfterDeletion(static_cast<int>(size));
        commitOfDeletion_   = !surroundingDropped_;
        surroundingDropped_ = quirks_.dropsSurroundingOnDelete;
        if (quirks_.oldTextAfterDeleteMs > 0) {
            oldText_        = text_;
            oldCursor_      = cursor_;
            oldTextUntilUs_ = monotonicUs() + static_cast<uint64_t>(quirks_.oldTextAfterDeleteMs) * 1000;
            later(quirks_.oldTextAfterDeleteMs, [this] { changed(); });
        }
        if (quirks_.ignoresSurroundingDel)
            goSilentAfterDelete();
        if (quirks_.reportsOnlySelection && anchor_ != cursor_)
            return;
        // A module whose copy of the text is empty finds every deletion out of range.
        if (quirks_.ignoresSurroundingDel || quirks_.reportsEmptyText || caretBackDue_ || caretOneBack_)
            return;
        if (quirks_.keepsLastEditPerTurn && offset == -static_cast<int>(size)) {
            turnDeleteBytes_ = reportedBytesBefore(size);
            startTurn();
            return;
        }
        if (quirks_.convertsDeleteOnReportedCopy && offset == -static_cast<int>(size)) {
            const size_t bytes = reportedBytesBefore(size);
            later(quirks_.lagMs, [this, bytes] {
                if (quirks_.deletesAtReportedCursor && reportedCursor_ <= text_.size()) {
                    cursor_ = reportedCursor_;
                    anchor_ = cursor_;
                }
                const unsigned int chars = charsForBytesBefore(bytes);
                eraseAround(-static_cast<int>(chars), chars);
            });
            return;
        }
        if (quirks_.movesCursorBeforeText && offset == -static_cast<int>(size)) {
            heldDelete_ = size;
            later(60, [this] { applyHeldEdit(""); });
            return;
        }
        if (quirks_.deletesOneCharOnly && offset == -static_cast<int>(size) && size > 1) {
            offset = -1;
            size   = 1;
        }
        if (quirks_.reportsDeletionOnly && offset == -static_cast<int>(size) && cursor_ >= size) {
            hidesEdit_      = true;
            reportedText_   = text_;
            reportedCursor_ = reportedAnchor_ = cursor_;
            later(18, [this, back = cursor_ - size, size] {
                if (!hidesEdit_)
                    return;
                std::u32string shown = reportedText_;
                if (quirks_.cutsDeletedText)
                    shown.erase(back, size);
                if (quirks_.showsCommitAhead)
                    shown = text_;
                reportMovedCursor(shown, back);
            });
        }
        const int extra = quirks_.deletesOneTooMany ? 1 : quirks_.hidesSpaceAtEnd ? static_cast<int>(hiddenSpaces()) : 0;
        later(quirks_.deletionsSkipLag ? 0 : quirks_.lagMs, [this, offset, size, extra] { eraseAround(offset - extra, size + extra); });
    }

    size_t FakeApp::hiddenSpaces() const {
        size_t spaces = 0;
        while (cursor_ == text_.size() && spaces < cursor_ && text_[cursor_ - 1 - spaces] == U' ')
            ++spaces;
        return spaces;
    }

    size_t FakeApp::reportedBytesBefore(unsigned int size) const {
        const size_t from = reportedCursor_ >= size ? reportedCursor_ - size : 0;
        return encode(reportedText_.substr(from, reportedCursor_ - from)).size();
    }

    // The app finds where the deletion starts by decoding the bytes before it, as Qt's
    // indexFromWayland does; a cut inside a character leaves that character in place.
    unsigned int FakeApp::charsForBytesBefore(size_t bytes) const {
        const std::string before = encode(text_.substr(0, cursor_));
        const size_t      kept   = bytes < before.size() ? before.size() - bytes : 0;
        size_t            start  = 0;
        for (size_t i = 0; i < kept; ++i)
            if ((static_cast<unsigned char>(before[i]) & 0xc0) != 0x80)
                ++start;
        return static_cast<unsigned int>(cursor_ - start);
    }

    void FakeApp::eraseAround(int offset, unsigned int size) {
        const long from = static_cast<long>(cursor_) + offset;
        if (from < 0 || static_cast<size_t>(from) + size > text_.size())
            return;
        goSilentAfterDelete();
        previousText_   = text_;
        previousCursor_ = cursor_;
        text_.erase(static_cast<size_t>(from), size);
        if (cursor_ > static_cast<size_t>(from))
            cursor_ = cursor_ >= static_cast<size_t>(from) + size ? cursor_ - size : static_cast<size_t>(from);
        anchor_ = cursor_;
        if (leaveIfEmptied())
            return;
        changed();
        landStrayLetter();
        bounceEmptyAfterEdit();
        redrawAfterEdit();
    }

    bool FakeApp::leaveIfEmptied() {
        if (!text_.empty() || quirks_.refocusWhenEmptiedMs <= 0)
            return false;
        leaveFocus(quirks_.refocusWhenEmptiedMs);
        return true;
    }

    void FakeApp::leaveFocus(int ms) {
        focused_ = false;
        state_->deactivate(true);
        later(ms, [this] {
            focused_ = true;
            state_->activate(Mode::Sen, true);
            changed();
        });
    }

    void FakeApp::reportNoText(bool keepMissing) {
        reportsNoText_ = true;
        state_->surroundingUpdated();
        reportsNoText_ = keepMissing;
    }

    // Chromium on Wayland resets the context after taking focus back and first reports an empty field.
    void FakeApp::bounceReportingEmpty(int ms) {
        focused_ = false;
        state_->deactivate(true);
        later(ms, [this] {
            focused_ = true;
            state_->activate(Mode::Sen, true);
            reportsEmptyOnce_ = true;
            state_->appReset();
            changed();
            later(5, [this] {
                reportsEmptyOnce_ = false;
                changed();
            });
        });
    }

    void FakeApp::resetCommittingPreedit() {
        // xterm.js takes a composition as typed text when it ends.
        if (composing_)
            ownText_ += utf8::decode(shownPreedit_);
        shownPreedit_.clear();
        preeditWaits_ = false;
        composing_    = false;
        state_->resetAfterAppCommit(false);
    }

    void FakeApp::clickCellOpenedByKey(int ms) {
        cellOpensOnKey_ = true;
        leaveFocus(ms);
    }

    void FakeApp::returnWithText(const std::string& typed, int ms) {
        focused_ = false;
        state_->deactivate(true);
        later(ms, [this, typed] {
            const std::u32string t = utf8::decode(typed);
            text_.insert(cursor_, t);
            cursor_ = anchor_ = cursor_ + t.size();
            focused_          = true;
            state_->activate(Mode::Sen, true);
            changed();
        });
    }

    void FakeApp::gnomeReturnWithKey(uint32_t sym, int ms) {
        const auto time = static_cast<uint32_t>(monotonicUs() / 1000);
        FakeKey    down(sym, false, 0, time);
        handleKey(down);
        FakeKey up(sym, true, 0, time);
        handleKey(up);
        // fcitx5 resets the engine on focus out, which drops the word the key started.
        state_->reset(true);
        returnWithText(keyText(sym), ms);
    }

    void FakeApp::switchToOwnTextField(int ms) {
        focused_ = false;
        state_->deactivate(true);
        later(ms, [this] {
            text_.clear();
            ownText_.clear();
            cursor_ = anchor_ = shownCursor_ = shownAnchor_ = 0;
            quirks_.keepsOwnText                            = true;
            focused_                                        = true;
            state_->activate(Mode::Sen, true);
            changed();
        });
    }

    void FakeApp::focusNewEmptyField(Mode mode, int ms) {
        focused_ = false;
        state_->deactivate(true);
        later(ms, [this, mode] {
            text_.clear();
            cursor_ = anchor_ = shownCursor_ = shownAnchor_ = 0;
            focused_                                        = true;
            state_->activate(mode, true);
            changed();
        });
    }

    void FakeApp::focusNewFieldWith(const std::string& text, int ms) {
        focused_ = false;
        state_->deactivate(true);
        later(ms, [this, text] {
            text_   = utf8::decode(text);
            cursor_ = anchor_ = shownCursor_ = shownAnchor_ = text_.size();
            focused_                                        = true;
            hidesEdit_                                      = false;
            state_->activate(Mode::Sen, true);
            changed();
        });
    }

    void FakeApp::switchToApp(const Field& field, const AppQuirks& quirks, int ms) {
        focused_ = false;
        state_->deactivate(true);
        later(ms, [this, field, quirks] {
            field_  = field;
            quirks_ = quirks;
            text_.clear();
            ownText_.clear();
            cursor_ = anchor_ = shownCursor_ = shownAnchor_ = 0;
            focused_                                        = true;
            state_->activate(Mode::Sen, true);
            changed();
        });
    }

    void FakeApp::pageShowsCell(const std::string& text) {
        text_   = utf8::decode(text);
        cursor_ = anchor_ = text_.size();
        changed();
    }

    void FakeApp::pageInserts(const std::string& before, const std::string& after, size_t back) {
        const std::u32string b = utf8::decode(before);
        text_.insert(cursor_, b + utf8::decode(after));
        cursor_ = anchor_ = cursor_ + b.size() - back;
        changed();
    }

    void FakeApp::pageTakesKey(uint32_t sym, const std::string& before, const std::string& after) {
        pageInserts(before, after);
        FakeKey up(sym, true, 0, static_cast<uint32_t>(monotonicUs() / 1000));
        handleKey(up);
    }

    void FakeApp::pageTakesKeyUnreported(uint32_t sym, const std::string& letter) {
        const std::u32string l = utf8::decode(letter);
        text_.insert(cursor_, l);
        cursor_ = anchor_ = cursor_ + l.size();
        holdsUnreported_  = true;
        FakeKey up(sym, true, 0, static_cast<uint32_t>(monotonicUs() / 1000));
        handleKey(up);
    }

    void FakeApp::typeAfterEdit(const std::string& letter, int nth, int delayMs) {
        strayLetter_      = letter;
        editsBeforeStray_ = nth;
        strayDelayMs_     = delayMs;
    }

    void FakeApp::leaveBackspaceDown() {
        backspaceLeftDown_ = true;
    }

    void FakeApp::landStrayLetter() {
        if (strayLetter_.empty() || --editsBeforeStray_ > 0)
            return;
        later(strayDelayMs_, [this, letter = utf8::decode(std::exchange(strayLetter_, std::string()))] {
            text_.insert(cursor_, letter);
            cursor_ = anchor_ = cursor_ + letter.size();
            changed();
        });
    }

    void FakeApp::typeOverSelection(const std::u32string& letter) {
        const std::u32string rest = text_.substr(std::max(anchor_, cursor_));
        // Each step follows a focus bounce.
        const auto refocus = [this] {
            focused_ = false;
            state_->deactivate(true);
            focused_ = true;
            state_->activate(Mode::Sen, true);
        };
        later(20, [this, refocus] {
            refocus();
            text_.clear();
            cursor_ = anchor_ = 0;
            changed();
        });
        later(33, [this, refocus] {
            refocus();
            text_ = U"\n";
            changed();
        });
        later(50, [this, letter, rest] {
            noteTypedKey();
            text_   = letter + rest;
            cursor_ = anchor_ = letter.size();
            changed();
        });
    }

    void FakeApp::releaseKey(uint32_t sym) {
        FakeKey up(sym, true, 0, static_cast<uint32_t>(monotonicUs() / 1000));
        handleKey(up);
    }

    Surrounding FakeApp::surrounding() const {
        const Surrounding whole = wholeText();
        if (!repeated_.empty() && whole.isValid() && whole.cursor() == whole.anchor()) {
            std::u32string text = utf8::decode(whole.text());
            text.insert(std::min(text.find(U'\n', whole.cursor()), text.size()), repeated_);
            const auto cursor = static_cast<unsigned int>(whole.cursor() - std::min<size_t>(repeatedAhead_, whole.cursor()));
            return Surrounding(encode(text), cursor, cursor);
        }
        if (!quirks_.reportsCursorLine || !whole.isValid() || whole.cursor() != whole.anchor())
            return whole;
        const std::u32string text   = utf8::decode(whole.text());
        const size_t         at     = std::min<size_t>(whole.cursor(), text.size());
        const size_t         before = at == 0 ? std::u32string::npos : text.rfind(U'\n', at - 1);
        const size_t         from   = before == std::u32string::npos ? 0 : before + 1;
        const size_t         end    = text.find(U'\n', at);
        const auto           cursor = static_cast<unsigned int>(at - from);
        return Surrounding(encode(text.substr(from, end == std::u32string::npos ? end : end - from)), cursor, cursor);
    }

    Surrounding FakeApp::wholeText() const {
        if (!field().surroundingText || quirks_.neverSendsText || reportsNoText_)
            return {};
        if (quirks_.reportsEmptyText || reportsEmptyOnce_)
            return Surrounding("", 0, 0);
        if (!quirks_.frozenText.empty())
            return Surrounding(quirks_.frozenText, quirks_.frozenCursor, quirks_.frozenCursor);
        if (quirks_.reportsOnlySelection) {
            const bool            reported = quirks_.reportsTextAtChange;
            const std::u32string& text     = reported ? reportedText_ : text_;
            const size_t          cursor   = reported ? reportedCursor_ : cursor_;
            const size_t          anchor   = reported ? reportedAnchor_ : anchor_;
            if (anchor != cursor) {
                const size_t from     = std::min(anchor, cursor);
                const size_t selected = std::max(anchor, cursor) - from;
                return Surrounding(encode(text.substr(from, selected)), 0, quirks_.hidesSelectionEnd ? 0 : static_cast<unsigned int>(selected));
            }
        }
        if (quirks_.keepsOnlyCommits && !text_.empty() && text_.back() == U' ') {
            // WebKitGTK reports a space at the end as a no-break space.
            std::u32string shown = text_;
            shown.back()         = U'\u00a0';
            return Surrounding(encode(shown), static_cast<unsigned int>(cursor_), static_cast<unsigned int>(anchor_));
        }
        if (silentAfterDelete_ || quirks_.reportsTextAtChange || showsMovedCursor_ || holdsUnreported_ || hidesEdit_)
            return Surrounding(encode(reportedText_), static_cast<unsigned int>(reportedCursor_), static_cast<unsigned int>(reportedAnchor_));
        if (quirks_.staleReport || hidesSpace_)
            return Surrounding(encode(previousText_), static_cast<unsigned int>(previousCursor_), static_cast<unsigned int>(previousCursor_));
        if (quirks_.hidesCursorMoves)
            return Surrounding(encode(text_), static_cast<unsigned int>(shownCursor_), static_cast<unsigned int>(shownAnchor_));
        if (quirks_.hidesSelectionEnd) {
            const auto start = static_cast<unsigned int>(std::min(anchor_, cursor_));
            return Surrounding(encode(text_), start, start);
        }
        if (quirks_.reportsTrailingNbsp && cursor_ > 0 && cursor_ <= text_.size() && text_[cursor_ - 1] == U' ') {
            std::u32string shown = text_;
            shown[cursor_ - 1]   = U'\u00a0';
            return Surrounding(encode(shown), static_cast<unsigned int>(cursor_), static_cast<unsigned int>(anchor_));
        }
        if (quirks_.hidesSpaceAtEnd && cursor_ == text_.size() && anchor_ == cursor_) {
            const auto end = static_cast<unsigned int>(cursor_ - hiddenSpaces());
            return Surrounding(encode(text_.substr(0, end)), end, end);
        }
        const size_t back = caretOneBack_ && cursor_ > 0 && anchor_ == cursor_ ? 1 : 0;
        return Surrounding(encode(text_), static_cast<unsigned int>(cursor_ + cursorPastBy_ - back), static_cast<unsigned int>(anchor_ + cursorPastBy_ - back));
    }

    std::string FakeApp::keyText(uint32_t sym) const {
        // fcitx gives these keys their control characters.
        switch (sym) {
            case key::BackSpace: return "\b";
            case key::Tab: return "\t";
            case key::Return: return "\r";
            case key::Escape: return "\x1b";
            case key::Delete: return "\x7f";
            default: break;
        }
        if (sym < 0x20 || sym > 0xff || (sym >= 0x7f && sym < 0xa0))
            return {};
        return encode(std::u32string(1, static_cast<char32_t>(sym)));
    }

    // The report that comes with the letter shows the field without it.
    void FakeApp::holdLetters(const std::u32string& text) {
        if (heldLetters_.empty())
            later(20, [this] { flushHeldLetters(); });
        heldLetters_ += text;
        changed();
    }

    void FakeApp::flushHeldLetters() {
        if (heldLetters_.empty())
            return;
        text_.insert(cursor_, heldLetters_);
        cursor_ = anchor_ = cursor_ + heldLetters_.size();
        heldLetters_.clear();
    }

    void FakeApp::insert(const std::u32string& text, bool typed) {
        if (typed)
            showLateCommit();
        if (typed) {
            noteTypedKey();
            surroundingDropped_ = false;
        }
        if (quirks_.keepsOnlyCommits && typed) {
            // A key reaching xterm.js during a composition sends the composition first.
            if (composing_)
                ownText_ += utf8::decode(shownPreedit_);
            composing_ = false;
            ownText_ += text;
            // xterm.js leaves a space in the field; other keys it takes, and WebKitGTK sends no report.
            if (text != U" ")
                return;
            text_.insert(cursor_, text);
            cursor_ = anchor_ = cursor_ + 1;
            changed();
            return;
        }
        if (quirks_.erasesOnDel && !text.empty() && text[0] == U'\x7f') {
            const size_t dels = text.find_first_not_of(U'\x7f');
            eraseBefore(dels == std::u32string::npos ? text.size() : dels);
            if (dels != std::u32string::npos)
                insert(text.substr(dels));
            return;
        }
        previousText_   = text_;
        previousCursor_ = cursor_;
        eraseSelection();
        if (quirks_.keepsLineBreakAfterCommit && cursor_ > 0 && cursor_ == text_.size() && text_.back() == U'\n') {
            text_.pop_back();
            --cursor_;
        }
        text_.insert(cursor_, text);
        cursor_ += text.size();
        if (quirks_.keepsOnlyCommits && !typed && !composing_)
            ownText_ += text_.substr(std::min(compositionStart_, text_.size()));
        else
            ownText_ += text;
        if (!typed)
            composing_ = false;
        if (quirks_.keepsLineBreakAfterCommit && !typed && text_.back() != U'\n') {
            text_.push_back(U'\n');
            ++cursor_;
        }
        anchor_ = cursor_;
        completeWord();
        changed();
        if (quirks_.repeatsTypedText && !text.empty())
            repeatTyped(text);
        hidesSpace_ = quirks_.capitalizesOnSpace && !text.empty() && text.back() == U' ';
        if (hidesSpace_ && !text_.empty() && text_[0] >= U'a' && text_[0] <= U'z') {
            text_[0] -= U'a' - U'A';
            if (!previousText_.empty())
                previousText_[0] = text_[0];
        }
        if (quirks_.leavesCaretOneBack) {
            caretBackDue_ = true;
            later(quirks_.caretBackAfterMs, [this, shown = text_] {
                if (text_ != shown)
                    return;
                changed();
                caretOneBack_ = true;
            });
        }
        if (!typed)
            landStrayLetter();
        if (!typed && quirks_.echoesCommitBehindMs > 0 && !text.empty())
            echoCommitBehind(text);
        bounceEmptyAfterEdit();
        if (!quirks_.redrawsOnlyOnDeletion)
            redrawAfterEdit();
        if (quirks_.emptiesAfterEditMs > 0)
            later(quirks_.emptiesAfterEditMs, [this] {
                text_.clear();
                cursor_ = anchor_ = 0;
                changed();
            });
    }

    void FakeApp::repeatTyped(const std::u32string& typed) {
        ++repeatsDue_;
        later(quirks_.reportDelayMs + 5, [this, typed] {
            // At the end of the line, whatever its last letters are.
            const size_t end = std::min(text_.find(U'\n', cursor_), text_.size());
            repeated_.insert(0, text_.substr(end - std::min(end, typed.size()), typed.size()));
            const bool skips = ++repeats_ % 3 == 0 && quirks_.skipsSomeRepeatSteps;
            for (const size_t ahead : {skips ? size_t{0} : typed.size(), size_t{0}}) {
                repeatedAhead_ = ahead;
                state_->surroundingUpdated();
                if (quirks_.skipsSomeRepeatSteps)
                    state_->surroundingUpdated();
            }
            --repeatsDue_;
        });
    }

    void FakeApp::noteTypedKey() {
        if (!quirks_.silentFromFirstDeletion && ++keysSinceDelete_ >= quirks_.keysBeforeNewReport)
            silentAfterDelete_ = false;
    }

    void FakeApp::goSilentAfterDelete() {
        silentAfterDelete_ = (quirks_.reportsNothingAfterDelete && deletions_ != quirks_.reportsOnEdit) || quirks_.repeatsOldTextAfterDelete || quirks_.silentFromFirstDeletion;
        keysSinceDelete_   = 0;
        emptyCommits_      = 0;
    }

    void FakeApp::bounceAfterEdit() {
        if (quirks_.bounceOnEditMs <= 0)
            return;
        later(quirks_.bounceOnEditMs, [this] {
            state_->deactivate(true);
            state_->activate(Mode::Sen, true);
            changed();
        });
    }

    void FakeApp::refocusAfterDeletion(int chars) {
        if (quirks_.awayAfterDeletionMs <= 0)
            return;
        if (quirks_.timesAwayAfterDeletion > 1 || quirks_.leavesPerDeletedChar) {
            const int leaves = quirks_.timesAwayAfterDeletion * (quirks_.leavesPerDeletedChar ? chars : 1);
            // A deletion during the departures does not start another round, but its characters add leaves.
            if (leavesLeft_ > 0) {
                if (quirks_.leavesPerDeletedChar)
                    leavesLeft_ += leaves;
                return;
            }
            leavesLeft_ = leaves;
            later(quirks_.leavesAfterDeletionMs, [this] { leaveAgainAfterDeletion(); });
            return;
        }
        later(quirks_.leavesAfterDeletionMs, [this] {
            if (focused_)
                leaveFocus(quirks_.awayAfterDeletionMs);
        });
    }

    void FakeApp::leaveAgainAfterDeletion() {
        --leavesLeft_;
        focused_ = false;
        if (quirks_.resetsBeforeLeaving)
            state_->reset(true);
        state_->deactivate(true);
        later(quirks_.awayAfterDeletionMs, [this] {
            focused_ = true;
            state_->activate(Mode::Sen, true);
            changed();
            if (leavesLeft_ > 0)
                later(quirks_.backBetweenLeavesMs, [this] { leaveAgainAfterDeletion(); });
        });
    }

    void FakeApp::bounceEmptyAfterEdit() {
        // Edits that come together share one bounce, as in the app's own log; nested ones never happen there.
        if (!quirks_.bouncesEmptyAfterEdit || emptyBouncePending_)
            return;
        emptyBouncePending_ = true;
        later(1, [this] {
            emptyBouncePending_ = false;
            focused_            = false;
            state_->deactivate(true);
            later(1, [this] {
                focused_ = true;
                state_->activate(Mode::Sen, true);
                reportsEmptyOnce_ = true;
                changed();
                later(1, [this] {
                    reportsEmptyOnce_ = false;
                    changed();
                });
            });
        });
    }

    void FakeApp::redrawAfterEdit() {
        if (quirks_.redrawAfterEditMs <= 0)
            return;
        ++redraws_;
        later(quirks_.redrawAfterEditMs, [this] {
            state_->deactivate(true);
            state_->activate(Mode::Sen, true);
            --redraws_;
            changed();
        });
    }

    size_t FakeApp::backspaceSpan() const {
        if (!quirks_.erasesMarksWithLetter || anchor_ != cursor_)
            return 1;
        size_t     marks = 0;
        const auto joins = [](char32_t c) {
            return (c >= 0x0300 && c <= 0x036F) || (c >= 0x1AB0 && c <= 0x1AFF) || (c >= 0x1DC0 && c <= 0x1DFF) || c == 0xFE0F || (c >= 0x1F3FB && c <= 0x1F3FF);
        };
        while (marks < cursor_ && joins(text_[cursor_ - marks - 1]))
            ++marks;
        return marks < cursor_ ? marks + 1 : std::max<size_t>(marks, 1);
    }

    void FakeApp::eraseBefore(size_t count) {
        if (quirks_.keepsOnlyCommits) {
            ownText_.erase(ownText_.size() - std::min(count, ownText_.size()));
            return;
        }
        if (quirks_.keepsOwnText) {
            ownText_.erase(ownText_.size() - std::min(count, ownText_.size()));
            if (!quirks_.backspacesShowInReport)
                return;
        }
        if (anchor_ != cursor_) {
            previousText_   = text_;
            previousCursor_ = cursor_;
            eraseSelection();
            changed();
            if (--count == 0)
                return;
        }
        count = count < cursor_ ? count : cursor_;
        if (count == 0)
            return;
        previousText_   = text_;
        previousCursor_ = cursor_;
        text_.erase(cursor_ - count, count);
        cursor_ -= count;
        if (quirks_.marksEmptiedLine && cursor_ == 0) {
            text_.insert(0, 1, U'\u200b');
            cursor_ = 1;
        }
        anchor_ = cursor_;
        if (leaveIfEmptied())
            return;
        changed();
        landStrayLetter();
        bounceEmptyAfterEdit();
        redrawAfterEdit();
    }

    void FakeApp::echoCommitBehind(const std::u32string& commit) {
        later(quirks_.echoesCommitBehindMs, [this, commit, shown = text_, cursor = cursor_] {
            if (text_ != shown || cursor_ != cursor || cursor < commit.size())
                return;
            const std::u32string echoed = shown.substr(0, cursor) + commit + shown.substr(cursor);
            reportMovedCursor(echoed, cursor - commit.size());
            reportMovedCursor(echoed, cursor);
        });
    }

    int FakeApp::quietMs() const {
        const uint64_t now = monotonicUs();
        return quietUntilUs_ > now ? static_cast<int>((quietUntilUs_ - now + 999) / 1000) : 0;
    }

    int FakeApp::keyDelayMs() const {
        const uint64_t now = monotonicUs();
        return quirks_.lagMs + quirks_.keyLagMs + (busyUntilUs_ > now ? static_cast<int>((busyUntilUs_ - now + 999) / 1000) : 0);
    }

    void FakeApp::changed() {
        hidesSpace_ = false;
        // A real change shows the field's own text again.
        if (quirks_.echoesCommitBehindMs > 0)
            showsMovedCursor_ = false;
        caretOneBack_    = false;
        caretBackDue_    = false;
        holdsUnreported_ = false;
        shownCursor_     = cursor_;
        shownAnchor_     = anchor_;
        if ((silentAfterDelete_ && !quirks_.repeatsOldTextAfterDelete) || hidesEdit_)
            return;
        showsMovedCursor_ = showsMovedCursor_ && !quirks_.reportsDeletionOnly;
        // A field that stopped declaring its text sends no report either.
        if (field_.surroundingText && !surroundingDropped_ && quirks_.reports)
            later(std::max({quirks_.reportDelayMs, keyDelayMs() - quirks_.lagMs - quirks_.keyLagMs, quietMs()}), [this, text = text_, cursor = cursor_, anchor = anchor_] {
                if (monotonicUs() < oldTextUntilUs_) {
                    reportedText_   = oldText_;
                    reportedCursor_ = oldCursor_;
                    reportedAnchor_ = oldCursor_;
                } else if (quirks_.reportsTextAtChange) {
                    reportedText_   = text;
                    reportedCursor_ = cursor;
                    reportedAnchor_ = anchor;
                } else if (!silentAfterDelete_) {
                    reportedText_   = text_;
                    reportedCursor_ = cursor_;
                    reportedAnchor_ = anchor_;
                }
                inReport_ = true;
                state_->surroundingUpdated();
                inReport_ = false;
                if (quirks_.reportsOnlyWhenAsked && deletions_ > 0) {
                    silentAfterDelete_ = true;
                    emptyCommits_      = 0;
                }
            });
    }

    void FakeApp::reportMovedCursor(const std::u32string& text, size_t cursor) {
        reportedText_   = text;
        reportedCursor_ = reportedAnchor_ = std::min(cursor, text.size());
        showsMovedCursor_                 = true;
        inReport_                         = true;
        state_->surroundingUpdated();
        inReport_ = false;
    }

    // Firefox takes events in order, so a commit not shown yet is in before a key or deletion after it.
    void FakeApp::showLateCommit() {
        if (!lateCommit_)
            return;
        ++lateCommitTurn_;
        showsMovedCursor_ = false;
        insert(*std::exchange(lateCommit_, std::nullopt));
    }

    void FakeApp::showCommitLate(const std::u32string& commit) {
        if (lateCommit_) {
            hidesEdit_ = true;
            insert(*std::exchange(lateCommit_, std::nullopt));
            const std::u32string shown  = text_;
            const size_t         cursor = cursor_;
            insert(commit);
            hidesEdit_ = false;
            ++lateCommitTurn_;
            showsOnNextKey_ = true;
            reportMovedCursor(shown, cursor + 1);
            return;
        }
        if (showsOnNextKey_) {
            insert(commit);
            return;
        }
        lateCommit_ = commit;
        reportMovedCursor(text_, cursor_ + commit.size());
        later(quirks_.showsCommitAfterMs, [this, turn = ++lateCommitTurn_] {
            if (turn != lateCommitTurn_ || !lateCommit_)
                return;
            showsMovedCursor_ = false;
            insert(*std::exchange(lateCommit_, std::nullopt));
        });
    }

    void FakeApp::applyHeldEdit(const std::string& text) {
        if (!heldDelete_)
            return;
        const unsigned int size = *heldDelete_;
        heldDelete_.reset();
        showsMovedCursor_ = false;
        eraseAround(-static_cast<int>(size), size);
        if (!text.empty() && focused_)
            insert(utf8::decode(text));
    }

    void FakeApp::startTurn() {
        if (turnPending_)
            return;
        turnPending_ = true;
        later(quirks_.turnMs, [this] { endTurn(); });
    }

    void FakeApp::endTurn() {
        if (!turnPending_)
            return;
        turnPending_           = false;
        const bool oneTurnEdit = quirks_.cursorStaysPastEdit && turnDeleteBytes_ && turnCommit_ && !turnCommit_->empty();
        const bool commitOnly  = !turnDeleteBytes_ && turnCommit_ && !turnCommit_->empty();
        const bool overtakes = commitOnly && quirks_.appliesDeletionAfterMs > 0 && monotonicUs() < deletionTurnAtUs_ + static_cast<uint64_t>(quirks_.appliesDeletionAfterMs) * 1000;
        if (turnDeleteBytes_) {
            showLateCommit();
            cursor_ += cursorPastBy_;
            anchor_                  = cursor_;
            cursorPastBy_            = 0;
            const unsigned int chars = charsForBytesBefore(*turnDeleteBytes_);
            eraseAround(-static_cast<int>(chars), chars);
            deletionTurnAtUs_  = monotonicUs();
            deletionTurnChars_ = chars;
        }
        if (commitOnly && quirks_.appliesDeletionAfterMs > 0 && !overtakes)
            cursorPastBy_ = 0;
        if (overtakes) {
            cursorPastBy_     = deletionTurnChars_;
            deletionTurnAtUs_ = 0;
        }
        // mutter sends a preedit and a commit of one turn together, which starts no composition.
        if (preeditWaits_ && !turnCommit_)
            startComposition();
        preeditWaits_ = false;
        if (turnCommit_ && focused_ && quirks_.showsCommitAfterMs > 0 && !turnCommit_->empty()) {
            lastCommit_ = utf8::decode(*turnCommit_);
            showCommitLate(lastCommit_);
        } else if (turnCommit_ && focused_) {
            if (!turnCommit_->empty())
                lastCommit_ = utf8::decode(*turnCommit_);
            insert(utf8::decode(*turnCommit_));
        }
        if (std::exchange(clearsPreeditAtTurnEnd_, false))
            dropPreedit();
        if (oneTurnEdit) {
            cursorPastBy_ = utf8::decode(*turnCommit_).size();
            if (quirks_.reportsCursorPastEdit)
                changed();
        }
        turnDeleteBytes_.reset();
        turnCommit_.reset();
    }

    void FakeApp::later(int ms, std::function<void()> action) {
        timers_.push_back(loop_.add(monotonicUs() + static_cast<uint64_t>(ms) * 1000, [action = std::move(action)](Timer&) {
            action();
            return false;
        }));
    }

} // namespace ngosen::test
