/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
// TypingState: a word that starts with '/' goes to the app as typed.
#include "ngosen-keysym.h"
#include "ngosen-state.h"
#include "ngosen-utf8.h"

#include <string>
#include <string_view>
#include <utility>

namespace ngosen {

    namespace {
        bool continuesRawWord(uint32_t sym) {
            return sym > ' ' && sym < 0x7f;
        }

        bool endsWord(uint32_t sym) {
            return sym == key::space || sym == key::KP_Space || sym == key::Return || sym == key::KP_Enter || sym == key::Tab || sym == key::KP_Tab;
        }

        // May come before the '/' of a path or command: ./x, ../x, ~/x, `/cost`, (/x).
        bool leadsRawWord(char32_t c) {
            return c == '.' || c == '~' || c == '`' || c == '(' || c == '"' || c == '\'';
        }
    } // namespace

    bool TypingState::atRawWordStart() const {
        // A '/' inside a word, as in và/hoặc or km/h, is still Vietnamese.
        const UniqueCPtr<char> word(EnginePullPreedit(bambooEngine_.handle()));
        if (word && *word.get() != 0)
            return false;
        const Field       field = host_->field();
        const Surrounding s     = host_->surrounding();
        if (!field.surroundingText || keySinceReport_ || !s.isValid() || s.cursor() != s.anchor())
            return afterWordEnd_;
        const std::string& t  = s.text();
        auto               it = t.begin();
        bool               at = true;
        for (unsigned int i = 0; i < s.cursor() && it != t.end(); ++i) {
            const auto next = utf8::nextChar(it, t.end());
            const char c    = next - it == 1 ? *it : '\0';
            // Firefox contenteditable reports a trailing space as U+00A0.
            const bool nbsp = std::string_view(&*it, static_cast<size_t>(next - it)) == "\u00a0";
            at              = c == ' ' || c == '\t' || c == '\n' || nbsp || (at && leadsRawWord(static_cast<char32_t>(c)));
            it              = next;
        }
        return at;
    }

    bool TypingState::inRawWord(const std::u32string& before) const {
        size_t start = before.find_last_of(U" \t\n\u00a0");
        start        = start == std::u32string::npos ? 0 : start + 1;
        while (start < before.size() && leadsRawWord(before[start]))
            ++start;
        return engine_->options().rawWordAfterSlash && start < before.size() && before[start] == U'/';
    }

    // An app may open its location bar on '/' and put the '/' there itself (Nautilus). The word's first key can
    // come before the app reports that, so the keys after it look too.
    bool TypingState::followsUnseenSlash() const {
        const Field       field = host_->field();
        const Surrounding s     = host_->surrounding();
        if (!field.url || !field.surroundingText || !s.isValid())
            return false;
        const UniqueCPtr<char> shown(EnginePullPreedit(bambooEngine_.handle()));
        const std::string      word = shown ? shown.get() : "";
        if (word != keysInEngine())
            return false;
        const bool inPreedit = mode() == Mode::Preedit;
        return textBeforeCursor(s) == (inPreedit ? "/" : "/" + word);
    }

    void TypingState::startWordAfterUnseenSlash(ngosen::KeyPress& keyEvent, uint32_t currentSym) {
        const std::string word = keysInEngine();
        slashWord_             = true;
        slashWordLen_          = static_cast<int>(utf8::length(word)) + 1;
        // BiAn keeps its open word through a reset between words.
        if (bian())
            ResetEngine(bambooEngine_.handle());
        else
            EngineResetBetweenWords(bambooEngine_.handle());
        oldPreBuffer_.clear();
        hasHistory_ = false;
        if (mode() != Mode::Preedit || word.empty())
            return;
        // One commit, as GNOME Shell can lose the first of two in a row.
        host_->resetPanel();
        keyEvent.accept();
        commit(word + host_->keyText(currentSym));
        host_->refreshPanel();
        host_->refreshPreedit();
    }

    // Commands and paths filter as they are typed, so each key must reach the app unchanged.
    bool TypingState::handleRawWordKey(ngosen::KeyPress& keyEvent, uint32_t currentSym) {
        if (keyEvent.isRelease() || keyEvent.isModifier())
            return false;
        const bool afterSelectAll = std::exchange(selectedAll_, false);
        // Outside insert mode Vim reads the keys itself; its search may be Vietnamese.
        if (!engine_->options().rawWordAfterSlash || keyEvent.hasModifier() || (vimOn() && vimState_ != VimState::Insert)) {
            slashWord_   = false;
            selectedAll_ = key::selectsAll(keyEvent.sym(), keyEvent.states());
            return false;
        }
        if (slashWord_) {
            if (key::isBackspace(currentSym)) {
                if (slashWordLen_ == 0)
                    slashWord_ = false;
                else
                    --slashWordLen_;
            } else if (continuesRawWord(currentSym)) {
                ++slashWordLen_;
            } else {
                slashWord_    = false;
                afterWordEnd_ = endsWord(currentSym);
                return false;
            }
        } else if (currentSym == '/' && atRawWordStart()) {
            slashWord_    = true;
            slashWordLen_ = 0;
            EngineResetBetweenWords(bambooEngine_.handle());
            oldPreBuffer_.clear();
            hasHistory_ = false;
        } else if (continuesRawWord(currentSym) && followsUnseenSlash()) {
            startWordAfterUnseenSlash(keyEvent, currentSym);
        } else if (key::isBackspace(currentSym) && !typedSinceFocus_) {
            // Nothing typed here yet, so it deletes none of the user's text and the field still starts a word.
            return false;
        } else if (key::isBackspace(currentSym) && afterSelectAll) {
            // A field that reports nothing cannot show it is now empty.
            afterWordEnd_ = true;
            return false;
        } else {
            afterWordEnd_    = endsWord(currentSym) || (afterWordEnd_ && leadsRawWord(currentSym));
            typedSinceFocus_ = true;
            return false;
        }
        isPrevSpace_     = false;
        isPrevHyphen_    = false;
        typedSinceFocus_ = true;
        if (keyEvent.accepted())
            return true;
        // Firefox applies a key it let through ahead of a commit it already has.
        if (realMode == ngosen::Mode::Sen && typedBeforeCommitArrived(keyEvent, currentSym)) {
            keyEvent.accept();
            commit(host_->keyText(currentSym));
        } else {
            keyEvent.passToApp();
        }
        return true;
    }

} // namespace ngosen
