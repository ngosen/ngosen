/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
// TypingState: retoning a selected word with the tone key typed over it.
#include "ngosen-app-quirks.h"
#include "ngosen-clock.h"
#include "ngosen-keysym.h"
#include "ngosen-log.h"
#include "ngosen-state.h"
#include "ngosen-strings.h"
#include "ngosen-utf8.h"

#include <algorithm>
#include <iterator>
#include <numeric>
#include <optional>
#include <string>
#include <utility>
#include <vector>

namespace ngosen {

    namespace {
        // Apps report a key they were handed within tens of milliseconds.
        constexpr uint64_t RetoneReportUs = 300000;
        // How often, and how long, keys for the ask box wait for the app to show a change.
        constexpr uint64_t RunAskRecheckUs = 20000;
        constexpr uint64_t RunAskWaitUs    = 1000000;

        std::string        charsOf(const std::string& text, size_t from, size_t count) {
            auto start = text.begin();
            for (size_t i = 0; i < from && start != text.end(); ++i)
                start = utf8::nextChar(start, text.end());
            auto end = start;
            for (size_t i = 0; i < count && end != text.end(); ++i)
                end = utf8::nextChar(end, text.end());
            return {start, end};
        }

        // A bare letter typed over is more often code or a form value than a word.
        bool isRetonable(const std::u32string& word) {
            return !word.empty() && std::all_of(word.begin(), word.end(), isWordChar) && (word.size() > 1 || word[0] >= 0x80);
        }

        // Cứu dấu writes a run back in one go, so a long selection is typed over.
        constexpr size_t MaxRun = 300;

        // Where was held the text that after shows replaced by key, or nothing when after is anything
        // else. Only the text counts: Firefox and others report a selection as a bare cursor, or not at all.
        std::optional<std::pair<size_t, size_t>> replacedSpan(const std::u32string& was, const Surrounding& after, const std::string& key) {
            const std::u32string now    = utf8::decode(after.text());
            const std::u32string typed  = utf8::decode(key);
            const size_t         cursor = after.cursor();
            if (after.anchor() != cursor || cursor < typed.size() || cursor > now.size() || now.compare(cursor - typed.size(), typed.size(), typed) != 0)
                return std::nullopt;
            const size_t start = cursor - typed.size();
            const size_t tail  = now.size() - cursor;
            if (was.size() <= start + tail)
                return std::nullopt;
            const size_t end = was.size() - tail;
            if (was.compare(0, start, now, 0, start) != 0 || was.compare(end, tail, now, cursor, tail) != 0)
                return std::nullopt;
            return std::make_pair(start, end);
        }

        // The word that after shows replaced by key, or nothing when after is anything else.
        std::string replacedWord(const Surrounding& before, const Surrounding& after, const std::string& key) {
            const std::u32string was  = utf8::decode(before.text());
            const auto           span = replacedSpan(was, after, key);
            if (!span)
                return {};
            const auto [start, end]   = *span;
            const std::u32string word = was.substr(start, end - start);
            if (!isRetonable(word) || (start > 0 && isWordChar(was[start - 1])) || (end < was.size() && isWordChar(was[end])))
                return {};
            return charsOf(before.text(), start, word.size());
        }

        // Text a run may hold: letters, ASCII and common punctuation. A field may erase anything else
        // together with what comes before it, so writing the run back could erase more than it wrote.
        bool writesBack(char32_t c) {
            static constexpr char32_t punctuation[] = {0xA0, 0xAB, 0xBB, 0x2013, 0x2014, 0x2018, 0x2019, 0x201C, 0x201D, 0x2026};
            if (c < 0x80)
                return c == U'\t' || (c >= 0x20 && c < 0x7F);
            return isWordChar(c) || std::find(std::begin(punctuation), std::end(punctuation), c) != std::end(punctuation);
        }

        // Text right before a run that has to stay there for the run to be written over again.
        constexpr size_t LeadChars = 40;

        // The run of two words or more on one line that after shows replaced by key, cut at word edges;
        // nothing when after is anything else.
        TypingState::RunText replacedRun(const Surrounding& before, const Surrounding& after, const std::string& key) {
            const std::u32string was  = utf8::decode(before.text());
            const auto           span = replacedSpan(was, after, key);
            if (!span)
                return {};
            const auto [start, end]  = *span;
            const std::u32string run = was.substr(start, end - start);
            // A selection erased before the key is reported, right after text like the key, reads as the key
            // typed over that text too, unless the report before the key showed the selection.
            const std::u32string typed    = utf8::decode(key);
            const size_t         from     = std::min(before.anchor(), before.cursor());
            const size_t         to       = std::max(before.anchor(), before.cursor());
            const bool           selected = from != to && start == from && end == to;
            if (!selected && run.compare(0, typed.size(), typed) == 0)
                return {};
            // Any other character right after the run but a line break may be a mark joining its last letter.
            const bool cutsMark = end < was.size() && !writesBack(was[end]) && was[end] != U'\n' && was[end] != U'\r';
            if (run.empty() || run.size() > MaxRun || !std::all_of(run.begin(), run.end(), writesBack) || cutsMark)
                return {};
            if ((start > 0 && isWordChar(run.front()) && isWordChar(was[start - 1])) || (end < was.size() && isWordChar(run.back()) && isWordChar(was[end])))
                return {};
            // Digits stand between words, as Đoán dấu reads them.
            const auto letter = [](char32_t c) { return isWordChar(c) && (c < U'0' || c > U'9'); };
            size_t     words  = 0;
            for (size_t i = 0; i < run.size(); ++i)
                words += letter(run[i]) && (i == 0 || !letter(run[i - 1])) ? 1 : 0;
            if (words < 2)
                return {};
            const size_t leadStart = start > LeadChars ? start - LeadChars : 0;
            return {.text = charsOf(before.text(), start, run.size()), .lead = charsOf(before.text(), leadStart, start - leadStart), .leadWhole = leadStart == 0};
        }

        struct KeyInWord {
            std::string word;     // the word before the key
            std::string shown;    // the word with the key, as the field now has it
            size_t      tail = 0; // letters of the word after the key
        };

        // The word that key was typed into, when after shows before with just key added there; nothing
        // when the key went anywhere else, such as over a selection the app hides. Only a click can put
        // the key inside a word. GTK 3 reports no click, so without one or a backspace the app must have
        // reported after the previous key and the key must land away from that report's cursor.
        KeyInWord wordAroundKey(const Surrounding& before, const Surrounding& after, const std::string& key, bool clicked, bool backspaced, bool reportedSinceKey) {
            if (before.anchor() != before.cursor() || after.anchor() != after.cursor() || after.text().size() != before.text().size() + key.size())
                return {};
            if (!clicked && !backspaced && !reportedSinceKey)
                return {};
            const std::u32string was   = utf8::decode(before.text());
            const std::u32string typed = utf8::decode(key);
            if (after.cursor() < typed.size())
                return {};
            const size_t cursor = after.cursor() - typed.size();
            if (cursor > was.size())
                return {};
            if (!clicked && !backspaced && cursor == before.cursor())
                return {};
            std::u32string expected = was;
            expected.insert(cursor, typed);
            if (utf8::decode(after.text()) != expected)
                return {};
            size_t start = cursor;
            while (start > 0 && isWordChar(was[start - 1]))
                --start;
            size_t end = cursor;
            while (end < was.size() && isWordChar(was[end]))
                ++end;
            if (start == cursor || (end > cursor && !clicked) || (end - start == 1 && was[start] < 0x80))
                return {};
            return {.word = charsOf(before.text(), start, end - start), .shown = charsOf(after.text(), start, end - start + typed.size()), .tail = end - cursor};
        }
    } // namespace

    void TypingState::noteRetoneKey(uint32_t sym, uint32_t states, const std::string& keyUtf8, const std::optional<Surrounding>& preeditBefore) {
        // A lagging report is fine here: only the text is compared, and the wait allows for it.
        const Field field = host_->field();
        if (!engine_->options().retoneSelection || engine_->options().outputCharset != "Unicode" || field.password || ngosen::isGnomeSearch(field))
            return;
        // Only a key the engine keeps as typed goes to the app, which then types it over the selection.
        UniqueCPtr<char>  preedit(EnginePullPreedit(bambooEngine_.handle()));
        const bool        runKey = marksRun(sym);
        const std::string shown  = preedit ? preedit.get() : "";
        // Telex shows w alone as ư.
        if (shown.empty() || (keyUtf8 != shown && !(runKey && (shown == "ư" || shown == "Ư"))))
            return;
        // WPS's own fcitx4 module declares surrounding text but never sends any.
        const bool        inPreedit = preeditBefore.has_value();
        const Surrounding before    = !field.surroundingText ? Surrounding() : inPreedit ? *preeditBefore : host_->surrounding();
        if (!before.isValid() || before.text().empty()) {
            if (!inPreedit && ngosen::typesOverPrimarySelection(field))
                retoneAnnounced(sym, states, keyUtf8);
            return;
        }
        retoneKey_    = RetoneKey{.before           = before,
                                  .text             = shown,
                                  .sym              = sym,
                                  .states           = states,
                                  .afterClick       = clickBeforeKey_,
                                  .afterBackspace   = backspaceBeforeKey_,
                                  .reportedSinceKey = !keySinceReport_,
                                  .inPreedit        = inPreedit,
                                  .marksRun         = runKey};
        retone_timer_ = host_->startTimer(monotonicUs() + RetoneReportUs, 0, [this](Timer&) {
            retoneKey_.reset();
            return false;
        });
    }

    void TypingState::dropSelectedGuesses(const Surrounding& before, bool deletesForward) {
        if (!before.isValid() || (before.anchor() == before.cursor() && !deletesForward))
            return;
        const std::u32string text = utf8::decode(before.text());
        size_t               from = std::min<size_t>(std::min(before.anchor(), before.cursor()), text.size());
        size_t               to   = std::min<size_t>(std::max(before.anchor(), before.cursor()), text.size());
        if (from == to && to < text.size())
            ++to;
        // Part of a word changed is the whole word changed.
        while (from > 0 && isWordChar(text[from - 1]))
            --from;
        while (to < text.size() && isWordChar(text[to]))
            ++to;
        EngineGuessChanged(bambooEngine_.handle(), charsOf(before.text(), from, to - from).c_str());
    }

    void TypingState::retoneAnnounced(uint32_t sym, uint32_t states, const std::string& keyUtf8) {
        // The field cannot show which word the key replaced; the X server says what was selected.
        std::optional<std::string> word = std::exchange(selectedBeforeKey_, std::nullopt);
        if (!word)
            return;
        // A double click in WPS also selects the space after the word.
        const size_t end   = word->find_last_not_of(' ');
        std::string  after = end == std::string::npos ? std::string() : word->substr(end + 1);
        word->resize(word->size() - after.size());
        EngineGuessChanged(bambooEngine_.handle(), word->c_str());
        if (isRetonable(utf8::decode(*word)))
            offerRetone(*word, keyUtf8, 0, sym, states, keyUtf8, std::move(after));
    }

    void TypingState::forgetSelection() {
        selectedBeforeKey_.reset();
        host_->takeSelection();
    }

    void TypingState::offerRetone(const std::string& word, std::string typed, size_t tail, uint32_t sym, uint32_t states, const std::string& key, std::string after) {
        const std::string toned = retoned(word, sym, states);
        if (toned.empty() || toned == word || withoutToneMark(toned) != withoutToneMark(word))
            return;
        NGOSEN_INFO("Retone: " + logged(word) + " -> " + logged(toned));
        Retype retype{.typed = std::move(typed), .marked = toned, .atOnce = true, .retone = true, .inWord = tail > 0, .key = key, .after = std::move(after)};
        if (tail > 0) {
            retoneAtWordEnd(tail, std::move(retype));
            return;
        }
        retype_ = std::move(retype);
        applyRetypeSoon(host_->translate("Tab or Esc: put back the key"));
    }

    void TypingState::dropRetoneKey() {
        retoneKey_.reset();
        retoneMove_.reset();
        retone_timer_.reset();
    }

    void TypingState::retoneAtWordEnd(size_t tail, Retype retype) {
        const Surrounding at = host_->surrounding();
        retoneMove_          = RetoneMove{.text = at.text(), .cursor = at.cursor() + tail, .retype = std::move(retype)};
        for (size_t i = 0; i < tail; ++i)
            forwardTap(EditKey::Right);
        // A field that never shows the cursor there keeps the key as typed.
        retone_timer_ = host_->startTimer(monotonicUs() + RetoneReportUs, 0, [this](Timer&) {
            NGOSEN_DEBUG("Retone: the cursor never reached the word's end");
            retoneMove_.reset();
            return false;
        });
    }

    void TypingState::checkRetoneReport() {
        if (retoneMove_) {
            const Surrounding at = host_->surrounding();
            if (at.text() != retoneMove_->text || at.cursor() != retoneMove_->cursor || at.anchor() != at.cursor())
                return;
            retype_ = std::move(retoneMove_->retype);
            dropRetoneKey();
            applyRetypeSoon(host_->translate("Tab or Esc: put back the key"));
            return;
        }
        if (!retoneKey_)
            return;
        const Surrounding after = host_->surrounding();
        // Firefox repeats the old state before the new one.
        if (after == retoneKey_->before)
            return;
        if (retype_)
            return;
        if (retoneKey_->inPreedit) {
            retonePreedit(after);
            return;
        }
        // The replaced word is at least two bytes and the key one, so the text has to get shorter.
        // An app may report the deletion and the key separately.
        const bool  shorter = after.text().size() < retoneKey_->before.text().size();
        std::string word    = shorter ? replacedWord(retoneKey_->before, after, retoneKey_->text) : std::string();
        if (word.empty() && shorter && retoneKey_->marksRun) {
            if (const RunText run = replacedRun(retoneKey_->before, after, retoneKey_->text); !run.text.empty()) {
                const std::string shown = retoneKey_->text;
                const uint32_t    sym   = retoneKey_->sym;
                dropRetoneKey();
                offerRun(run, shown, host_->keyText(sym));
                return;
            }
        }
        std::string typed = retoneKey_->text;
        size_t      tail  = 0;
        // A click or backspace leaves nothing selected, so the key lands in the word.
        if (word.empty()) {
            const KeyInWord found = wordAroundKey(retoneKey_->before, after, retoneKey_->text, retoneKey_->afterClick, retoneKey_->afterBackspace, retoneKey_->reportedSinceKey);
            word                  = found.word;
            typed                 = found.shown;
            tail                  = found.tail;
        }
        if (word.empty())
            return;
        // Retoned or typed over, the word no longer shows as Đoán dấu left it.
        EngineGuessChanged(bambooEngine_.handle(), word.c_str());
        const RetoneKey key = std::move(*retoneKey_);
        dropRetoneKey();
        offerRetone(word, typed, tail, key.sym, key.states, key.text);
    }

    // GTK 4 erases a selection once the preedit shows, so the report tells which word the key went over,
    // whatever the report before the key showed.
    void TypingState::retonePreedit(const Surrounding& after) {
        const std::string word = replacedWord(retoneKey_->before, after, "");
        if (word.empty())
            return;
        EngineGuessChanged(bambooEngine_.handle(), word.c_str());
        const RetoneKey key = std::move(*retoneKey_);
        dropRetoneKey();
        const std::string toned = retoned(word, key.sym, key.states);
        if (toned.empty() || toned == word || withoutToneMark(toned) != withoutToneMark(word))
            return;
        // Not from inside the report being handled, which the app may still be waiting on.
        // Any key, reset or focus change drops the timer, so the preedit still shows the key alone.
        retone_timer_ = host_->startTimer(monotonicUs(), 0, [this, key, word, toned](Timer&) {
            // Typed again over the word, so the tone key once more undoes it as it would have.
            EngineRebuildFromText(bambooEngine_.handle(), word.c_str());
            EngineProcessKeyEvent(bambooEngine_.handle(), key.sym, key.states);
            UniqueCPtr<char> shown(EnginePullPreedit(bambooEngine_.handle()));
            if (!shown || toned != shown.get()) {
                EngineRebuildFromText(bambooEngine_.handle(), key.text.c_str());
                return false;
            }
            NGOSEN_INFO("Retone in the preedit: " + logged(word) + " -> " + logged(toned));
            preeditRetone_ = PreeditRetone{.sym = key.sym, .key = key.text, .toned = toned};
            host_->showPreedit(toned, false);
            host_->refreshPreedit();
            host_->setStatus(host_->translate("The tone key again: put back the key"));
            host_->refreshPanel();
            return false;
        });
    }

    // As after a retone in Sen; the engine would instead undo the tone and keep the key after the word.
    bool TypingState::putBackPreeditKey(ngosen::KeyPress& keyEvent, uint32_t sym) {
        if (keyEvent.isRelease() || keyEvent.isModifier())
            return false;
        const std::optional<PreeditRetone> retone = std::exchange(preeditRetone_, std::nullopt);
        // Ctrl+S is Save, not the tone key again.
        if (!retone || sym != retone->sym || keyEvent.hasModifier())
            return false;
        UniqueCPtr<char> preedit(EnginePullPreedit(bambooEngine_.handle()));
        if (!preedit || retone->toned != preedit.get())
            return false;
        NGOSEN_INFO("Put back the key in the preedit");
        EngineRebuildFromText(bambooEngine_.handle(), retone->key.c_str());
        keyEvent.accept();
        host_->resetPanel();
        host_->showPreedit(retone->key, false);
        host_->refreshPreedit();
        host_->refreshPanel();
        return true;
    }

    bool TypingState::handleKeyAfterRetone(ngosen::KeyPress& keyEvent) {
        // Another tone key fixes the tone again; s, r and x also start words, so any other letter
        // means the selection was being typed over and the key goes back.
        const bool deleting = is_deleting_.load(std::memory_order_acquire);
        // The tone key twice undoes it, as typing it twice does in a word.
        const std::string key = host_->keyText(keyEvent.sym());
        if (!deleting && !key.empty() && key == retype_->key && (!retype_->run || runStillShown())) {
            keyEvent.accept();
            applyRetype();
            return true;
        }
        // A run has no one tone to change again.
        if (retype_->run) {
            if (runOrKeyShown())
                reopenTypedKey();
            else
                dropRetype();
            return false;
        }
        const std::string& shown = retype_->marked;
        const std::string  toned = deleting ? std::string() : retoned(shown, keyEvent.sym(), keyEvent.states());
        if (!toned.empty() && toned != shown && withoutToneMark(toned) == withoutToneMark(shown)) {
            keyEvent.accept();
            NGOSEN_INFO("Retone: " + logged(shown) + " -> " + logged(toned));
            if (replaceRetyped(shown + retype_->after, toned + retype_->after))
                retype_->marked = toned;
            return true;
        }
        reopenTypedKey();
        return false;
    }

    // w in Telex, 7 and 8 in VNI give a word a horn or a breve, never a tone, so typed over several
    // words they can only mean the words' marks.
    bool TypingState::marksRun(uint32_t sym) const {
        if (sym <= 0x20 || sym >= 0x100)
            return false;
        if (const auto known = runKeys_.find(sym); known != runKeys_.end())
            return known->second;
        // The word stays open, as a macro would expand when it ends.
        const auto composed = [this, sym](const char* word) {
            CGoObject engine(newBambooEngine());
            setOption(engine.handle());
            EngineRebuildFromText(engine.handle(), word);
            EngineProcessKeyEvent(engine.handle(), sym, 0);
            UniqueCPtr<char> preedit(EnginePullPreedit(engine.handle()));
            return std::string(preedit ? preedit.get() : "");
        };
        const std::string horn  = composed("tu");
        const std::string breve = composed("an");
        const bool        marks = horn == "tư" || horn == "tƯ" || breve == "ăn" || breve == "Ăn";
        runKeys_.emplace(sym, marks);
        return marks;
    }

    // The field still shows, before the cursor, the text that was before the selection and then text, so that
    // text can be replaced; a dropped commit or a moved cursor would make that remove other text.
    bool TypingState::runShows(const std::string& text) const {
        const Surrounding now = host_->surrounding();
        if (!now.isValid() || now.anchor() != now.cursor())
            return false;
        const std::string before   = charsOf(now.text(), 0, now.cursor());
        const std::string expected = retype_->lead + text;
        return retype_->leadWhole ? before == expected : isEndsWith(before, expected);
    }

    bool TypingState::runStillShown() const {
        return runShows(retype_->marked);
    }

    // A letter typed while the run is on its way replaces the run once it is written.
    bool TypingState::runOrKeyShown() const {
        return runShows(retype_->marked) || (pickWaits() && runShows(retype_->typed));
    }

    void TypingState::offerRun(const RunText& found, const std::string& typed, const std::string& key) {
        const std::string& run = found.text;
        if (host_->field().hidesText())
            return;
        const uintptr_t diacritics = engine_->selectionDiacritics();
        if (diacritics == 0)
            return;
        // Its own engine, as for Cứu chữ, so the run is guessed without the words typed before it.
        CGoObject engine(newBambooEngine());
        setOption(engine.handle());
        EngineSetDiacritics(engine.handle(), diacritics);
        const std::vector<std::string> pieces = takeStrings(EngineRestoreSelection(engine.handle(), run.c_str()));
        // Six strings to a piece: its kind, the text as selected, the text to write, three spellings.
        // An unsure word changes only where the box can ask about it; elsewhere it stays as typed.
        const bool ask     = host_->field().drawsCandidates;
        const auto inStyle = [this](const std::string& word) {
            CGoObject engine(newBambooEngine());
            setOption(engine.handle());
            EngineRebuildFromText(engine.handle(), word.c_str());
            UniqueCPtr<char> preedit(EnginePullPreedit(engine.handle()));
            return std::string(preedit ? preedit.get() : "");
        };
        std::vector<std::string> parts;
        std::vector<RunAsk>      asks;
        std::string              marked;
        for (size_t i = 0; i + 6 <= pieces.size(); i += 6) {
            const bool unsure = ask && pieces[i] == "a";
            parts.push_back(pieces[i] == "s" || unsure ? pieces[i + 2] : pieces[i + 1]);
            marked += parts.back();
            if (!unsure)
                continue;
            RunAsk word{.part = parts.size() - 1};
            std::copy_if(pieces.begin() + static_cast<std::ptrdiff_t>(i + 3), pieces.begin() + static_cast<std::ptrdiff_t>(i + 6), std::back_inserter(word.choices),
                         [](const std::string& choice) { return !choice.empty(); });
            auto shown = std::find(word.choices.begin(), word.choices.end(), parts.back());
            // The box spells words in the configured style, which may put the tone on another vowel.
            if (shown == word.choices.end())
                shown = std::find(word.choices.begin(), word.choices.end(), inStyle(parts.back()));
            if (shown == word.choices.end()) {
                word.choices.insert(word.choices.begin(), parts.back());
            } else {
                *shown      = parts.back();
                word.chosen = static_cast<size_t>(shown - word.choices.begin());
            }
            if (word.choices.size() > 1)
                asks.push_back(std::move(word));
        }
        if (marked.empty() || (marked == run && asks.empty()))
            return;
        NGOSEN_INFO("Retone a run: " + logged(run) + " -> " + logged(marked) + ", asking about " + std::to_string(asks.size()) + " words");
        retype_ = Retype{.typed     = typed,
                         .marked    = marked,
                         .atOnce    = true,
                         .retone    = true,
                         .key       = key,
                         .run       = true,
                         .lead      = found.lead,
                         .leadWhole = found.leadWhole,
                         .parts     = std::move(parts),
                         .asks      = std::move(asks)};
        applyRetypeSoon(host_->translate("Tab or Esc: put back the key"));
    }

    bool TypingState::asksRun() const {
        return retype_ && retype_->run && retype_->applied && retype_->asking < retype_->asks.size();
    }

    void TypingState::showRunAsk() {
        const RunAsk& ask   = retype_->asks[retype_->asking];
        const auto&   parts = retype_->parts;
        // The asked word between its neighbours, so the user sees which one it is.
        const auto isWord = [](const std::string& part) {
            const std::u32string chars = utf8::decode(part);
            return !chars.empty() && isWordChar(chars.front());
        };
        std::string context = "‹" + parts[ask.part] + "›";
        for (size_t i = ask.part; i-- > 0;)
            if (isWord(parts[i])) {
                context = parts[i] + " " + context;
                break;
            }
        for (size_t i = ask.part + 1; i < parts.size(); ++i)
            if (isWord(parts[i])) {
                context += " " + parts[i];
                break;
            }
        host_->showCandidates(
            ask.choices, static_cast<int>(ask.choices.size()),
            [this](size_t index) {
                // The click was on our own panel, not in the field.
                g_mouse_clicked.store(false, std::memory_order_release);
                needEngineReset.store(false, std::memory_order_release);
                if (!asksRun())
                    return;
                // A click picks the spelling and moves on, as Enter does.
                retype_->moved    = true;
                const size_t word = retype_->asking;
                queueRunAskStep({.pick = index, .word = word});
                if (asksRun())
                    queueRunAskStep({.sym = ngosen::key::Return, .word = word});
            },
            ngosen::CandidateLayout::Row);
        host_->highlightCandidate(static_cast<int>(ask.chosen));
        host_->setStatus(context + " · " + std::to_string(retype_->asking + 1) + "/" + std::to_string(retype_->asks.size()) + " · " +
                         host_->translate("← →: change, Enter: keep, Tab or Esc: put back the key"));
        host_->refreshPanel();
    }

    void TypingState::chooseRunSpelling(size_t index) {
        RunAsk& ask = retype_->asks[retype_->asking];
        if (index >= ask.choices.size() || index == ask.chosen)
            return;
        auto&      parts = retype_->parts;
        const auto tail  = [&parts, &ask] {
            std::string text;
            for (size_t i = ask.part; i < parts.size(); ++i)
                text += parts[i];
            return text;
        };
        const std::string from = tail();
        const std::string was  = std::exchange(parts[ask.part], ask.choices[index]);
        // Only the text from the asked word to the cursor is written again.
        if (!replaceRetyped(from, tail())) {
            parts[ask.part] = was;
            return;
        }
        ask.chosen      = index;
        retype_->moved  = true;
        retype_->marked = std::accumulate(parts.begin(), parts.end(), std::string());
        showRunAsk();
    }

    void TypingState::queueRunAskStep(const RunAskStep& step) {
        if (retype_->queued.empty())
            retype_->waitUntil = ngosen::monotonicUs() + RunAskWaitUs;
        retype_->queued.push_back(step);
        if (runAskArmed_ || !runQueuedAsks())
            return;
        // Rearmed from inside rather than replaced, as fcitx5 before 5.1.7 cannot free a running timer.
        runAskArmed_ = true;
        runAskTimer_ = host_->startTimer(ngosen::monotonicUs() + RunAskRecheckUs, RunAskRecheckUs, [this](ngosen::Timer& timer) {
            if (!asksRun() || !runQueuedAsks()) {
                runAskArmed_ = false;
                return false;
            }
            if (ngosen::monotonicUs() > retype_->waitUntil) {
                runAskArmed_ = false;
                dropRetype();
                return false;
            }
            timer.rearm(ngosen::monotonicUs() + RunAskRecheckUs);
            return true;
        });
    }

    // Applies the queued keys while the field shows the last change; true while one waits for it. A
    // field may show the old text, or neither, until the app has taken the whole change.
    bool TypingState::runQueuedAsks() {
        while (asksRun() && !retype_->queued.empty()) {
            if (pickWaits() || !runStillShown())
                return true;
            const RunAskStep step = retype_->queued.front();
            retype_->queued.erase(retype_->queued.begin());
            applyRunAskStep(step);
            if (retype_)
                retype_->waitUntil = ngosen::monotonicUs() + RunAskWaitUs;
        }
        return false;
    }

    void TypingState::applyRunAskStep(const RunAskStep& step) {
        // A click meant the word the box showed then.
        if (step.word && *step.word != retype_->asking)
            return;
        const RunAsk& ask   = retype_->asks[retype_->asking];
        const size_t  count = ask.choices.size();
        if (step.pick)
            chooseRunSpelling(*step.pick);
        else if (step.sym == ngosen::key::Right)
            chooseRunSpelling((ask.chosen + 1) % count);
        else if (step.sym == ngosen::key::Left)
            chooseRunSpelling((ask.chosen + count - 1) % count);
        else if (!ngosen::key::isEnter(step.sym))
            applyRetype();
        else if (++retype_->asking < retype_->asks.size())
            showRunAsk();
        else
            closeRunAsk();
    }

    // The engine still holds the key, which the next one could otherwise join.
    void TypingState::closeRunAsk() {
        dropRetype();
        clearAllBuffers();
    }

    std::string TypingState::retoned(const std::string& word, uint32_t sym, uint32_t states) const {
        // Its own engine, so the one typing in the field keeps the key whatever the user does next.
        CGoObject engine(newBambooEngine());
        setOption(engine.handle());
        EngineRebuildFromText(engine.handle(), word.c_str());
        EngineProcessKeyEvent(engine.handle(), sym, states);
        UniqueCPtr<char> early(EnginePullCommit(engine.handle()));
        if (early && *early.get() != 0)
            return {};
        // Ending the word applies the user's restore of invalid words, as typing it would.
        EngineProcessKeyEvent(engine.handle(), key::space, 0);
        UniqueCPtr<char> commit(EnginePullCommit(engine.handle()));
        std::string      toned = commit ? commit.get() : "";
        if (toned.empty() || toned.back() != ' ')
            return {};
        toned.pop_back();
        return toned;
    }

} // namespace ngosen
