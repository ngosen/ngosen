/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
// TypingState: LaTeX commands typed for their symbol (#1445), in apps where the user turned it on.
// The keys of a command reach the app as typed, so Telex never changes them; Space after \alpha or
// the closing $ of $\alpha$ replaces the command once the field shows it right before the cursor,
// or, in a field that does not report its text, when \alpha came right after a typed Space.
#include "ngosen-app-quirks.h"
#include "ngosen-keysym.h"
#include "ngosen-log.h"
#include "ngosen-state.h"
#include "ngosen-strings.h"
#include "ngosen-utf8.h"

#include <cctype>
#include <string>
#include <utility>

namespace ngosen {

    namespace {
        bool inCommand(const std::string& text) {
            return text.size() == 1 && (std::isalnum(static_cast<unsigned char>(text[0])) != 0 || text == "{" || text == "}");
        }

        // Browsers report a space before the cursor as U+00A0, and French text puts U+202F before : and ».
        bool endsWord(const std::string& text) {
            if (!text.empty() && std::isspace(static_cast<unsigned char>(text.back())) != 0)
                return true;
            for (const char* space : {"\u00a0", "\u2007", "\u202f", "\u3000"}) {
                if (isEndsWith(text, space))
                    return true;
            }
            return false;
        }

        // Not a paste, whose text the field may report only after the next key.
        bool keepsFieldEmpty(const ngosen::KeyPress& keyEvent, uint32_t sym) {
            return key::selectsAll(keyEvent.sym(), keyEvent.states()) || (!keyEvent.hasModifier() && (sym == key::Delete || key::isBackspace(sym)));
        }
    } // namespace

    void TypingState::setLatexOn(bool on) {
        latexOn_ = on;
        latexRun_.clear();
    }

    bool TypingState::handleLatexKey(ngosen::KeyPress& keyEvent, uint32_t currentSym) {
        if (keyEvent.isRelease() || keyEvent.isModifier())
            return false;
        const std::string text = keyEvent.hasModifier() ? "" : host_->keyText(currentSym);
        // An empty field reports nothing after a key such as Delete, which leaves it empty.
        const bool staysEmpty = (latexAfterBreak_ || !keySinceReport_) && keepsFieldEmpty(keyEvent, currentSym) && host_->field().surroundingText &&
            host_->surrounding().isValid() && host_->surrounding().text().empty();
        const bool breaks = text == " " || currentSym == ngosen::key::Return || currentSym == ngosen::key::KP_Enter || currentSym == ngosen::key::Tab || staysEmpty;
        // Vim's normal mode takes \ and $ as commands.
        if (!latexOn_ || rawWord_ || (mode() != ngosen::Mode::Sen && mode() != ngosen::Mode::Preedit) || (vimOn() && vimState_ != VimState::Insert)) {
            latexRun_.clear();
            latexAfterBreak_ = breaks;
            return false;
        }
        if (latexRun_.empty() || latexRun_ == "$") {
            if (text == "\\" && (latexRun_ == "$" ? openWord().empty() : atLatexStart())) {
                // After $ this is false: an editor may have closed the $, which only a report would show.
                latexRunAfterTypedBreak_ = typedWordBreak_;
                latexRun_ += text;
                ResetEngine(bambooEngine_.handle());
                oldPreBuffer_.clear();
                hasHistory_ = false;
                symbolRun_.clear();
                symbolRunMayStart_ = false;
                passLatexKey(keyEvent, currentSym);
                return true;
            }
            latexRun_        = text == "$" && atLatexStart() ? "$" : "";
            latexAfterBreak_ = breaks;
            return false;
        }
        if (inCommand(text)) {
            latexRun_ += text;
            passLatexKey(keyEvent, currentSym);
            return true;
        }
        const std::string run = std::exchange(latexRun_, "");
        latexAfterBreak_      = breaks;
        // Space ends \alpha; only $ ends $\alpha, so a formula such as $\alpha \beta$ stays as typed.
        if (text == " " && run[0] == '\\')
            return replaceLatex(keyEvent, run, run, " ");
        if (text == "$" && isStartsWith(run, "$\\"))
            return replaceLatex(keyEvent, run, run.substr(1), "");
        return false;
    }

    bool TypingState::atLatexStart() {
        if (!openWord().empty())
            return false;
        const Field       field = host_->field();
        const Surrounding s     = host_->surrounding();
        // Writer reports its autocorrection before the Space that set it off: same length, same cursor. An
        // Enter may be kept out of a single-line field.
        const bool beforeSpace = s.isValid() && s.cursor() == reportAtKey_.cursor() && ngosen::utf8::length(s.text()) == ngosen::utf8::length(reportAtKey_.text());
        if (typedWordBreak_ && typedSpace_ && beforeSpace)
            return true;
        if (!field.surroundingText || keySinceReport_ || !s.isValid() || s.cursor() != s.anchor())
            return latexAfterBreak_;
        const std::string before = textBeforeCursor(s);
        return before.empty() || endsWord(before);
    }

    void TypingState::passLatexKey(ngosen::KeyPress& keyEvent, uint32_t currentSym) {
        isPrevSpace_     = false;
        isPrevHyphen_    = false;
        latexAfterBreak_ = false;
        typedSinceFocus_ = true;
        // Firefox applies a key it let through ahead of a commit it already has.
        if (realMode == ngosen::Mode::Sen && typedBeforeCommitArrived(keyEvent, currentSym)) {
            keyEvent.accept();
            commit(host_->keyText(currentSym));
        } else {
            keyEvent.passToApp();
        }
    }

    // As for symbol macros: a field that reports its text shows that the command is still right before
    // the cursor at a word start, after clicks, replayed keys and focus moves. One that does not is
    // trusted only when the command came right after a typed Space or Enter, as its keys then reached
    // the app as typed.
    bool TypingState::replacesLatex(const std::string& run, bool closingDollar) {
        const Field field = host_->field();
        if (!canSendBackspaces() || field.password || stopsReplacing() || ngosen::takesDoubleHyphenLiterally(field))
            return false;
        // The legacy charsets have no math symbols.
        if (engine_->options().outputCharset != "Unicode")
            return false;
        if (!field.surroundingText)
            return latexRunAfterTypedBreak_;
        const Surrounding s = host_->surrounding();
        if (!s.isValid() || s.cursor() != s.anchor())
            return false;
        const std::string before = textBeforeCursor(s);
        if (!isEndsWith(before, run))
            return false;
        // An editor that closed the $ itself would keep its own after the symbol.
        if (closingDollar && isStartsWith(textAfterCursor(s), "$"))
            return false;
        const std::string ahead = before.substr(0, before.size() - run.size());
        return ahead.empty() || endsWord(ahead);
    }

    bool TypingState::replaceLatex(ngosen::KeyPress& keyEvent, const std::string& run, const std::string& command, const std::string& tail) {
        const ngosen::UniqueCPtr<char> symbol(LatexSymbol(command.c_str()));
        if (!symbol || *symbol.get() == 0 || !replacesLatex(run, tail.empty()))
            return false;
        keyEvent.accept();
        dropGuessRun();
        performReplacement(oldPreBuffer_, run, symbol.get() + tail);
        NGOSEN_INFO("Commit: LaTeX symbol");
        isPrevSpace_       = !tail.empty();
        isPrevHyphen_      = false;
        isPrevPunctuation_ = false;
        shouldCapitalize_  = false;
        symbolRun_.clear();
        symbolRunMayStart_ = !tail.empty();
        latexAfterBreak_   = !tail.empty();
        return true;
    }

} // namespace ngosen
