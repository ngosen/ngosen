/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
#pragma once

#include "ngosen-clock.h"
#include "ngosen-key.h"
#include "ngosen-utf8.h"
#include "fake-host.h"
#include "ngosen-mode.h"

#include <cstdint>
#include <functional>
#include <memory>
#include <optional>
#include <string>
#include <utility>
#include <vector>

namespace ngosen {
    class TypingState;
}

namespace ngosen::test {

    class FakeResources;

    // Ways a real app's field departs from an ideal one.
    struct AppQuirks {
        bool reports                = true; // tells the input method when its text changes
        int  reportDelayMs          = 0;
        bool staleReport            = false; // reports the text as it was one change earlier
        int  lagMs                  = 0;     // applies commits, deletions and keys this late, in order
        bool handsBackKeys          = false; // sends forwarded keys back to the input method first, as XIM clients do
        int  keyStepMs              = 0;     // applies forwarded backspaces one per step, reporting after each
        bool dropsCommitsInReport   = false; // drops commits sent while its report is handled, as wlroots does
        int  refocusWhenEmptiedMs   = 0;     // leaves focus this long when its text becomes empty, as Zed does
        bool resendsKeysWithoutText = false; // sends a key that types no text back once more, marked as repeated, as gnome-text-editor does
        bool takesXTest             = false; // gets backspaces as XTEST presses, which come back to the input method first
        int  framesMs               = 0;     // with takesXTest, reads those presses once per frame this long and erases once in it, as Unity games do
        int  redrawAfterEditMs      = 0;     // bounces focus this long after each edit and drops commits until then, as TikTok in Chrome does
        int  bounceOnEditMs         = 0;     // bounces focus this long after a forwarded Backspace or a commit arrives, keeping both, as Brave on GNOME 51 does
        int  awayAfterDeletionMs    = 0;     // leaves focus this long, leavesAfterDeletionMs after each Backspace or deletion,
        int  leavesAfterDeletionMs  = 0;     // as voz.vn's editor in Chrome on GNOME does several times in the 100 ms after one
        int  timesAwayAfterDeletion = 1;     // with awayAfterDeletionMs, leaves this many times in a row,
        int  backBetweenLeavesMs    = 0;     // coming back this long in between
        bool leavesPerDeletedChar   = false; // leaves timesAwayAfterDeletion times for each deleted character, as Froala in Chrome on GNOME does
        bool resetsBeforeLeaving    = false; // resets the context before each of those leaves, as fcitx5 may on focus out
        bool redrawsOnlyOnDeletion  = false; // redraws after deletions but not insertions, as a plain Draft.js box in Chrome on GNOME does
        bool dropsOldKeyPresses     = false; // drops a Backspace press not newer than the last one, as GLFW does under XIM
        bool erasesBeforeIme        = false; // acts on a typed Backspace before the input method sees it, as GLFW does under XIM
        bool keepsOneForwardedKey   = false; // applies only the first of the backspaces forwarded between edits, as LibreOffice's X11 interface does over XIM
        bool hidesSelectionEnd      = false; // reports a selection as the cursor at its start, as Firefox does
        bool erasesOnPreedit        = false; // erases a selection when a preedit shows, as GTK 4 does, not on the commit
        int  commitLagMs            = 0;     // applies commits this late but typed keys at once, as Firefox does over D-Bus
        int  dropsCommitNumber      = 0;     // drops the nth non-empty commit, as voz.vn's editor in Brave drops one amid backspaces
        int  backspaceLagMs         = 0;     // applies forwarded backspaces this late but commits at once, as Antigravity's editor on GNOME sometimes does
        bool backspacesSkipLag      = false; // applies forwarded backspaces ahead of what lagMs holds back, as GNOME Shell's IBus bridge with forward-keys@ngosen.github.io does
        bool deletionsSkipLag       = false; // applies deletions through the text ahead of what lagMs holds back, as Firefox's snap does right after it opens
        // Takes commits at once but holds one-letter ones and typed letters in a buffer its reports and deletions
        // skip, emptied silently a moment later or before a Backspace, as LibreOffice does.
        bool holdsLetters          = false;
        bool hidesCursorMoves      = false; // reports no click and shows the cursor where the last edit left it, as GTK 3 on Plasma does
        bool dropsForwardedKeys    = false; // never gets keys the input method sends, as under GNOME Shell's IBus bridge
        bool takesReleaseAsPress   = false; // acts on a forwarded key again when it is released, as kitty on X11 does
        bool erasesOnDel           = false; // erases the character before the cursor for each DEL committed, as a terminal does
        bool erasesMarksWithLetter = false; // a Backspace erases a letter or emoji together with the marks after it, as bash's readline and GTK 4 do
        bool reportsTextOnceFilled = false; // reports surrounding text only once the field has text, as Qt over IBus does
        bool announcesSelection    = false; // makes a selection the X11 primary selection, as Chromium on X11 does
        bool ignoresSurroundingDel = false; // takes no deletion through its surrounding text, as WPS over D-Bus does
        bool reportsEmptyText      = false; // declares surrounding text but reports none and drops deletions through it, as Konsole does
        bool reportsTrailingNbsp   = false; // reports a space right before the cursor as U+00A0, as Firefox contenteditable does
        bool neverSendsText        = false; // declares surrounding text but never sends any, as WPS's own fcitx4 module does
        int  keyHoldMs             = 0;     // how long each typed key stays down before its release
        bool locksOn               = false; // Caps Lock and Num Lock are on
        // Sends a state update this long after a forwarded Backspace, and loses a commit that crosses it, as an
        // app that redraws does on a wlroots compositor.
        int  updateAfterBackspaceMs = 0;
        bool dropsForwardedHeldKey  = false; // drops a forwarded key while the user holds that key down, as GNOME Shell does
        bool resetsAfterCommit      = false; // resets the context right after each commit, as Firefox over fcitx5-gtk does
        // Shows its own copy of the text, which takes typed text and Backspace but no deletion through the
        // surrounding text, while it reports the browser's copy, which a Backspace leaves alone: Lark Sheets.
        bool keepsOwnText = false;
        // With keepsOwnText, a Backspace also changes the copy it reports, and the report holds a U+200B
        // after the cursor: Lark Base.
        bool backspacesShowInReport = false;
        // With keepsOwnText, empties the field it reports this long after each edit, as Univer's input box does.
        int emptiesAfterEditMs = 0;
        // Turns a deletion of characters into bytes on the text it reported last, as mutter does for
        // text-input-v3 and fcitx5 does on Wayland.
        bool             convertsDeleteOnReportedCopy = false;
        bool             reportsNothingAfterDelete    = false; // reports nothing after a deletion until a typed key, as Qt 6 over text-input-v3 does
        bool             repeatsOldTextAfterDelete    = false; // reports its text from before a deletion until a typed key, as Firefox on GNOME does
        int              keysBeforeNewReport          = 1;     // typed keys it takes to end repeatsOldTextAfterDelete
        bool             silentFromFirstDeletion      = false; // stops reporting at its first deletion through the surrounding text, for good
        bool             deletesOneTooMany            = false; // takes one more character than a deletion through the surrounding text asks for
        bool             deletesOneCharOnly           = false; // takes only the last character of a longer deletion, as a Lark chat box in Chromium
        bool             reportsTextAtChange          = false; // a late report shows the text as it was at that change, not as it is on arrival
        int              emptyCommitsBeforeReport     = 0;     // empty commits it takes to end repeatsOldTextAfterDelete, as Firefox on GNOME
        std::vector<int> ignoresRequestsOnEdits;               // these deletions get no report for empty commits, as Firefox on GNOME now and then
        bool             reportsOnlyWhenAsked      = false;    // after a deletion, reports typed keys only for an empty commit, as Firefox on Plasma now and then
        bool             redrawsSelectionInSteps   = false;    // replaces a selection in steps after bounces: empty, an empty line, the letter, as voz.vn's editor does
        bool             keepsLineBreakAfterCommit = false;    // keeps a line break after a commit with the cursor past it until a typed key, as Ace in Firefox does
        bool             reportsOnFocus            = false;    // reports its field, empty or not, when it gets focus, as Firefox over GTK does
        bool             deletesAtReportedCursor   = false;    // deletes at the cursor of its last report and leaves the cursor there, as Firefox over GTK does
        bool             dropsSurroundingOnDelete  = false;    // stops declaring surrounding after a deletion through it until a key or click, as Firefox over fcitx5-gtk does
        bool             dropsUndeclaredCommits    = false;    // drops the commit after a deletion sent while it declares no surrounding, as Firefox's Flatpak on GNOME does
        int              reportsOnEdit             = 0;        // the nth deletion is reported anyway, as Qt now and then
        bool             showsEnter                = false;    // shows each Enter, typed or forwarded, as a line break, and Shift+Enter as U+2028
        int              keyLagMs                  = 0;        // with busyAfterDeletionMs: takes keys this late but commits at once, as Writer on Wayland does
        int              busyAfterDeletionMs       = 0;        // after a deletion through its text, takes keys and reports only this late
        int              quietAfterDeletionMs      = 0;        // after a deletion through its text, reports only this late or at the next key
        bool             reportsCursorLine         = false;    // reports only the line the cursor is on, as Firefox does
        bool             reportsDeletionOnly       = false;    // reports a deletion on the old text and not its commit until a key or click, as Firefox's snap does
        bool             cutsDeletedText           = false;    // with reportsDeletionOnly, that report shows the text without the deleted part, as Firefox's snap also does
        bool             showsCommitAhead          = false; // with reportsDeletionOnly, that report shows the commit too, the cursor still before it, as Firefox's snap also does
        bool             ctrlBackSpaceDeletesWord  = false; // a BackSpace forwarded before the app saw Ctrl go up deletes the word, as in Chrome
        bool             showsTab                  = false; // shows each Tab key as ⇥ and Shift+Tab as ⇤, unlike a tab character in a commit
        // Applies deletions and commits once per main-loop turn, keeping only the last of each, as a
        // client behind mutter's text-input-v3 does; a key let through ends the turn first.
        bool   keepsLastEditPerTurn = false;
        int    turnMs               = 0; // how long such a turn stays open
        size_t longestCommit        = 0; // closes on a longer commit, as an app does when libwayland gets a message it cannot hold
        // Its cursor stays past the real one after a deletion and a commit in one turn, as Firefox's does,
        // until a typed key corrects it.
        bool cursorStaysPastEdit   = false;
        bool reportsCursorPastEdit = false; // and its report shows it there
        // The first commit whose turn ends this soon after a deletion's leaves the cursor past by the
        // deletion, as Firefox does when the page is busy, until a typed key or another commit moves it.
        int appliesDeletionAfterMs = 0;
        int oldTextAfterDeleteMs   = 0; // for this long after a deletion its reports show the text from before it, as Firefox on GNOME sometimes does
        // Reports the caret one step back after text it shows and leaves it there until the next edit, which
        // still lands after the text, and drops a deletion through the text from then on, as Antigravity's
        // editor does.
        bool leavesCaretOneBack = false;
        int  caretBackAfterMs   = 1; // how long after the text that report comes
        // Reports the cursor moving over a deletion and its commit on the old text before the new text, as
        // Slate in Firefox on Plasma does.
        bool movesCursorBeforeText = false;
        // Sends typed keys to a terminal it draws and keeps only commits in the field it reports, and sends a
        // commit made outside a composition once more with the text since the last composition started, as
        // xterm.js does in WebKitGTK. A commit sent before WebKitGTK has taken its preedit starts none.
        bool keepsOnlyCommits = false;
        // With keepsOnlyCommits, sends its last commit to the terminal again on an empty commit, as xterm.js in
        // VaultID does behind GNOME Shell.
        bool resendsOnEmptyCommit = false;
        // Takes only the first line of a commit of several lines into a line that already has text, and leaves
        // the cursor in front of it, as Lexical does.
        bool keepsFirstLineOnly = false;
        // Moves the cursor on a forwarded key without a report, as Firefox does.
        bool silentCursorMoves = false;
        // Makes a paragraph of each line of a commit and leaves the cursor as many characters early as it
        // reports more line breaks, as Tiptap and Quill in Chrome do.
        bool makesParagraphsOfLines = false;
        // Shows the line breaks of a commit that ends a preedit as spaces, as Firefox does in a page's
        // plain editable box.
        bool joinsLinesOfPreedit = false;
        // This long after a commit, reports it once more after the cursor with the cursor back before it, then
        // the cursor stepping over it on that text, as VS Code does through GNOME Shell's IBus bridge.
        int echoesCommitBehindMs = 0;
        // Reports everything typed or committed once more at the end of the line, first with the cursor back before
        // what was typed, and keeps reporting it there though the line does not show it, as VS Code does on GNOME Wayland.
        bool repeatsTypedText = false;
        // Leaves out the report with the cursor before the repeated text for every third one, and sends the others twice.
        bool skipsSomeRepeatSteps = false;
        // Reports a commit's cursor move first and shows its text this long after, as Firefox does when the
        // page is busy. A commit that comes before then shows only on the next typed key, with the cursor one
        // past the earlier commit until then.
        int showsCommitAfterMs = 0;
        // With movesCursorBeforeText, shows the deletion first with the cursor still past the commit, as
        // CKEditor in Firefox on Plasma does.
        bool                     showsDeletionWithCursorPast = false;
        std::string              textAfterCursor; // text the field starts with, after the cursor
        std::string              frozenText;      // reports only this text, the cursor at frozenCursor, whatever is typed, as herdr-app on Hyprland does
        unsigned                 frozenCursor = 0;
        std::vector<std::string> completesTo;                  // selects the rest of the first of these words the text starts, as LibreOffice Calc's AutoInput does
        bool                     reportsOnlySelection = false; // reports a selection alone with the cursor at its start, and finds deletions out of range then, as LibreOffice does
        // Leaves focus and comes back reporting an empty field for a moment after each forwarded Backspace
        // and each edit, as the voz.vn composer does in Brave on Plasma Wayland.
        bool bouncesEmptyAfterEdit = false;
        // Applies a commit only after the forwarded Backspaces sent before it, and loses it when there were
        // two or more, as the voz.vn composer does in Brave on Plasma Wayland. Needs keyStepMs.
        bool losesCommitAmidBackspaces = false;
        // Puts a U+200B in the field a deletion empties, as the voz.vn composer does.
        bool marksEmptiedLine = false;
        // Never shows the nth text key it gets, though it reports its text then and again a moment later,
        // as voz.vn's editor in Brave did with a key pressed before the last one was up.
        int dropsTypedTextNumber = 0;
        // Shows the nth text key it gets but keeps reporting the text before it for a while.
        int stallsTypedTextNumber = 0;
        // Capitalizes the first word on Space and reports that before the Space, as LibreOffice Writer does.
        bool capitalizesOnSpace = false;
        // Reports its text without the spaces at the end, and a deletion counted from there takes them too, as
        // LibreOffice Writer does.
        bool hidesSpaceAtEnd = false;
    };

    // An app field that keeps its own text, so a test can compare what the user would see with what
    // was typed.
    // How the typing logic changes the app's text; -1 means not checked.
    struct Path {
        int surroundingDeletes  = -1;
        int forwardedBackSpaces = -1; // presses only
        int systemKeyPresses    = -1; // keys pressed, not calls
        int preedits            = -1;
        int surroundingChars    = -1; // characters the surrounding deletions took
    };

    class FakeApp final : public Host {
      public:
        FakeApp(FakeLoop& loop, Field field, AppQuirks quirks) : loop_(loop), field_(std::move(field)), quirks_(quirks) {
            text_ = utf8::decode(quirks_.textAfterCursor);
        }

        void attach(TypingState* state) {
            state_ = state;
        }
        // Lets a test hold up one stretch of reports, as an app busy for a moment does.
        void setReportDelay(int ms) {
            quirks_.reportDelayMs = ms;
        }
        // Lets a test end a stretch of dropped deletions, as GNOME Shell does once the machine is idle again.
        void setIgnoresSurroundingDel(bool ignores) {
            quirks_.ignoresSurroundingDel = ignores;
        }
        // Lets a test slow down how fast the app applies edits for a stretch, as a starved app does.
        void setLag(int ms) {
            quirks_.lagMs = ms;
        }
        // Renames the app with no focus change, as GNOME Shell does when it names the app late.
        void setProgram(const std::string& program) {
            field_.program = program;
        }
        // Presses and releases a key; the app inserts it when the input method lets it through.
        void        type(uint32_t sym);
        std::string text() const;
        // Ends frozenText: the next change is reported as it is.
        void unfreeze() {
            quirks_.frozenText.clear();
        }
        void freeze(const std::string& text, unsigned cursor) {
            quirks_.frozenText   = text;
            quirks_.frozenCursor = cursor;
        }
        // Moves the cursor to actual but reports text with the cursor at caret, as a report caught mid-edit.
        void replayClick(size_t actual, const std::string& text, size_t caret) {
            const bool hidden        = quirks_.hidesCursorMoves;
            quirks_.hidesCursorMoves = true;
            moveCursor(actual);
            quirks_.hidesCursorMoves = hidden;
            reportMovedCursor(utf8::decode(text), caret);
        }
        // Moves the cursor without an edit, as a click does.
        void moveCursor(size_t to);
        void reportCursorOnItsWay(size_t at); ///< forwarded keys have moved it only that far when the app reports
        void withdrawText();                  ///< the app declares that it reports no text
        // Adds a copy of the text after the cursor and shows the cursor at its start, as VS Code's editor
        // on GNOME does for the first letter of a line.
        void copyTextAfterStartCursor();
        // Selects from anchor to cursor, as Shift+arrows or a double click do; typing replaces it.
        void select(size_t anchor, size_t cursor);
        // Leaves focus for ms and takes it back, as WPS does when it opens a window on a double click.
        void leaveFocus(int ms);
        // GNOME Shell says what kind of field it is after focus comes in.
        void setAddressBar(bool on) {
            field_.url = on;
        }
        void bounceReportingEmpty(int ms);
        // A field can lose its copy for one report or for the rest of the edit.
        void reportNoText(bool keepMissing = false);
        // Commits the preedit itself and resets, as an IBus client does with a preedit sent to be committed;
        // this models xterm.js only.
        void resetCommittingPreedit();
        // True once xterm.js has taken the preedit into a composition.
        bool composesPreedit() const {
            return composing_ && !shownPreedit_.empty();
        }
        // What the panel holds now, unlike the last preedit sent.
        const std::string& underlined() const {
            return underlined_;
        }
        const std::string& shownPreedit() const {
            return shownPreedit_;
        }
        // Leaves focus and comes back after ms with text put at the cursor meanwhile, as a key typed right
        // after Alt+Tab does when both its press and release reach the window before focus-in.
        void returnWithText(const std::string& typed, int ms);
        // The input method sees the key in the window it is leaving, the letter lands here, and focus comes
        // back within ms, as GNOME Shell's IBus bridge does for a key typed right after Alt+Tab.
        void gnomeReturnWithKey(uint32_t sym, int ms);
        // Moves within ms to an empty field of the same page that keeps its own text, as a click from a
        // page's search box into a Lark sheet does.
        void switchToOwnTextField(int ms);
        // Leaves focus for ms and comes back to the same editor, which still shows the last cell until the
        // next typed key replaces it, as a click on another cell in Luckysheet does.
        void clickCellOpenedByKey(int ms);
        // Loses focus and gets it back within ms in a new empty field, with no reset in between, as a
        // browser closed and opened again does under GNOME Shell.
        void focusNewEmptyField(ngosen::Mode mode, int ms);
        // Leaves the field, then within ms focuses a new one that holds text before the cursor.
        void focusNewFieldWith(const std::string& text, int ms);
        // Leaves the field, then after ms focuses an empty field of another app, as GNOME Shell's one IBus
        // context does when the user switches apps.
        void switchToApp(const Field& field, const AppQuirks& quirks, int ms);
        // Puts text around the cursor with no key through the input method, as a paste does.
        // Leaves the cursor `back` characters before where it would be.
        void pageInserts(const std::string& before, const std::string& after, size_t back = 0);
        // The field now holds only this text, cursor at its end, with no key: another cell in the same context.
        void pageShowsCell(const std::string& text);
        // A key whose press reached the page before the field had focus, as the key that opens a sheet's
        // cell editor: the page puts text around the cursor, and the input method gets only the release.
        void pageTakesKey(uint32_t sym, const std::string& before, const std::string& after);
        // Like pageTakesKey, but the field reports the letter only with its next change, as AG Grid does.
        void pageTakesKeyUnreported(uint32_t sym, const std::string& letter);
        // The page takes this letter right after it applies the nth of our edits from now, as voz.vn's
        // editor in Brave does with a key pressed while it refocuses. The letter lands delayMs after that edit.
        void typeAfterEdit(const std::string& letter, int nth, int delayMs = 2);
        // The app missed the release of a Backspace, so it drops the next press of that key.
        void leaveBackspaceDown();
        // Only the release of a key whose press the page took while the field was refocusing.
        void releaseKey(uint32_t sym);
        // fcitx5 reports the next commit as one of its commit filters rewrote it.
        void rewriteNextCommitEvent() {
            rewritesCommitEvent_ = true;
        }
        // Adds text after the cursor with no key, as a browser's autofill does, selected or not.
        void suggest(const std::string& tail, bool selected);
        // How the typing logic asked the app to change its text so far.
        const Path& sent() const {
            return sent_;
        }
        const std::vector<std::string>& labels() const {
            return labels_;
        }
        const std::string& status() const {
            return status_;
        }
        // The longest time from forwarding a replacement's first backspace to its commit.
        int slowestCommitMs() const {
            return slowestCommitMs_;
        }
        int shortcuts() const {
            return shortcuts_;
        }

        void        commitText(const std::string& text) override;
        void        forwardKey(EditKey key, bool release, uint32_t time) override;
        void        forwardKeyPress(uint32_t sym, uint32_t states, uint32_t code, bool release, uint32_t time) override;
        void        deleteSurrounding(int offset, unsigned int size) override;
        bool        pressSystemKeys(int count) override;

        Surrounding surrounding() const override;
        Field       field() const override {
            Field field = field_;
            if (quirks_.reportsTextOnceFilled && text_.empty())
                field.surroundingText = false;
            if (surroundingDropped_)
                field.surroundingText = false;
            return field;
        }
        bool hasFocus() const override {
            return focused_;
        }
        std::optional<std::string> takeSelection() override {
            return std::exchange(announced_, std::nullopt);
        }
        std::string primarySelection() const override {
            return announced_.value_or("");
        }

        void showPreedit(const std::string& text, bool /*underline*/) override;
        void clearPreedit() override;
        void dropPreedit();
        // fcitx5 drops the candidate list along with the rest of the panel.
        void resetPanel() override {
            status_.clear();
            hideCandidates();
            underlined_.clear();
        }
        // fcitx5 sends a cleared preedit to the app only on the next refresh.
        void refreshPreedit() override {
            if (std::exchange(preeditCleared_, false))
                dropPreedit();
        }
        void refreshPanel() override {}

        void showCandidates(const std::vector<std::string>& labels, int /*pageSize*/, std::function<void(size_t)> /*onPick*/) override {
            labels_ = labels;
        }
        void hideCandidates() override {
            labels_.clear();
        }
        void setStatus(const std::string& text) override {
            status_ = text;
        }
        std::string translate(const char* text) const override {
            return text;
        }

        std::unique_ptr<Timer> startTimer(uint64_t deadlineUs, uint64_t /*accuracyUs*/, std::function<bool(Timer&)> onTime) override {
            return loop_.add(deadlineUs, std::move(onTime));
        }

        std::string keyText(uint32_t sym) const override;

      private:
        bool                                reportsEmptyOnce_ = false;
        bool                                hidesSpace_       = false;
        bool                                reportsNoText_    = false;
        void                                insert(const std::u32string& text, bool typed = false);
        void                                noteTypedKey();
        void                                goSilentAfterDelete();
        bool                                eraseSelection();
        void                                completeWord();
        void                                eraseBefore(size_t count);
        size_t                              backspaceSpan() const;
        void                                atNextFrame(std::function<void()> action);
        void                                pressKeyInFrame();
        uint64_t                            lastEraseFrame_ = 0;
        uint64_t                            openedAt_       = monotonicUs();
        void                                eraseAround(int offset, unsigned int size);
        bool                                leaveIfEmptied();
        size_t                              reportedBytesBefore(unsigned int size) const;
        size_t                              hiddenSpaces() const;
        unsigned int                        charsForBytesBefore(size_t bytes) const;
        void                                changed();
        void                                bounceAfterEdit();
        void                                refocusAfterDeletion(int chars);
        void                                leaveAgainAfterDeletion();
        void                                redrawAfterEdit();
        void                                bounceEmptyAfterEdit();
        void                                later(int ms, std::function<void()> action);
        void                                startTurn();
        void                                endTurn();
        void                                reportMovedCursor(const std::u32string& text, size_t cursor);
        void                                echoCommitBehind(const std::u32string& commit);
        void                                showCommitLate(const std::u32string& commit);
        void                                showLateCommit();
        Surrounding                         wholeText() const;
        void                                applyHeldEdit(const std::string& text);
        bool                                applyFieldKey(uint32_t sym, uint32_t state);
        void                                handleKey(KeyPress& key);

        FakeLoop&                           loop_;
        Field                               field_;
        AppQuirks                           quirks_;
        TypingState*                        state_          = nullptr;
        int                                 queuedKeys_     = 0;
        int                                 redraws_        = 0;
        int                                 backspaceBurst_ = 0; // forwarded Backspaces queued since the queue was last empty
        std::u32string                      heldCommit_;         // commits waiting for queued Backspaces
        bool                                emptyBouncePending_ = false;
        int                                 leavesLeft_         = 0;
        std::string                         strayLetter_;
        int                                 editsBeforeStray_ = 0;
        int                                 strayDelayMs_     = 0;
        void                                landStrayLetter();
        void                                typeOverSelection(const std::u32string& letter);
        std::u32string                      ownText_;
        bool                                inReport_          = false;
        bool                                focused_           = true;
        uint64_t                            forwardedAt_       = 0;
        uint64_t                            updateDueAt_       = 0;
        static constexpr uint64_t           CrossingUs         = 3000; ///< how close to the update a commit is lost
        uint32_t                            lastBackSpaceAt_   = 0;
        bool                                keptForwarded_     = false;
        uint32_t                            heldSym_           = 0;
        bool                                backspaceLeftDown_ = false;
        int                                 slowestCommitMs_   = 0;
        int                                 shortcuts_         = 0;

        std::u32string                      text_;
        std::u32string                      repeated_;
        size_t                              repeatedAhead_ = 0;
        int                                 repeats_       = 0;
        int                                 repeatsDue_    = 0;
        void                                repeatTyped(const std::u32string& typed);
        std::optional<std::string>          announced_;
        size_t                              cursor_      = 0;
        size_t                              anchor_      = 0;
        size_t                              shownCursor_ = 0;
        size_t                              shownAnchor_ = 0;
        std::vector<std::string>            labels_;
        std::string                         status_;
        std::u32string                      previousText_;
        size_t                              previousCursor_ = 0;
        std::u32string                      reportedText_;
        size_t                              reportedCursor_ = 0;
        std::u32string                      oldText_;
        size_t                              oldCursor_      = 0;
        uint64_t                            oldTextUntilUs_ = 0;
        uint64_t                            busyUntilUs_    = 0;
        uint64_t                            quietUntilUs_   = 0;
        int                                 keyDelayMs() const;
        int                                 quietMs() const;
        size_t                              reportedAnchor_     = 0;
        bool                                silentAfterDelete_  = false;
        bool                                surroundingDropped_ = false;
        bool                                commitOfDeletion_   = false; // the next commit goes with the last deletion
        int                                 keysSinceDelete_    = 0;
        bool                                turnPending_        = false;
        std::optional<size_t>               turnDeleteBytes_;
        std::optional<std::string>          turnCommit_;
        size_t                              cursorPastBy_      = 0;
        uint64_t                            deletionTurnAtUs_  = 0;
        size_t                              deletionTurnChars_ = 0;
        std::optional<unsigned int>         heldDelete_;
        bool                                showsMovedCursor_ = false;
        bool                                hidesEdit_        = false;
        bool                                caretOneBack_     = false;
        bool                                caretBackDue_     = false;
        bool                                holdsUnreported_  = false;
        bool                                cellOpensOnKey_   = false;
        bool                                ctrlDown_         = false;
        int                                 typedTexts_       = 0;
        int                                 emptyCommits_     = 0;
        int                                 commits_          = 0;     ///< non-empty commits that reached the app
        bool                                closed_           = false; ///< a commit longer than longestCommit came
        int                                 deletions_        = 0;
        Path                                sent_{.surroundingDeletes = 0, .forwardedBackSpaces = 0, .systemKeyPresses = 0, .preedits = 0, .surroundingChars = 0};
        std::vector<std::unique_ptr<Timer>> timers_;
        bool                                holdsCommitEvents_   = false;
        bool                                rewritesCommitEvent_ = false;
        std::vector<std::string>            heldCommitEvents_;

        // With showsCommitAfterMs: the commit not shown yet, and whether the next typed key shows them all.
        std::optional<std::u32string> lateCommit_;
        int                           lateCommitTurn_ = 0;
        bool                          showsOnNextKey_ = false;

        // A preedit cleared but not sent to the app yet.
        bool preeditCleared_ = false;

        // With keepsOnlyCommits: the composition xterm.js tracks, and a preedit that has not started one yet.
        bool           composing_ = false;
        std::u32string lastCommit_;
        std::u32string heldLetters_;
        void           holdLetters(const std::u32string& text);
        void           flushHeldLetters();
        size_t         compositionStart_ = 0;
        std::string    shownPreedit_;
        std::string    underlined_;
        bool           preeditWaits_           = false;
        bool           clearsPreeditAtTurnEnd_ = false;
        void           startComposition();
    };

    // The text the keys give in Preedit mode, where the app only ever gets finished text.
    // reportsText: the field reports its text, which Space needs to fix a kept word.
    std::string telexOutput(const std::vector<uint32_t>& keys, bool reportsText = false);
    // The same with the given settings and macro table.
    std::string telexOutput(FakeResources& resources, const std::vector<uint32_t>& keys, bool reportsText = false);

    // What the app shows after typing, and what the typing logic sent it to get there.
    struct Typed {
        std::string text;
        Path        sent;
        int         shortcuts = 0; // Ctrl or Alt keys that reached the app
    };

    // The ways what was sent departs from the expected path, empty when they match.
    std::vector<std::string> pathMismatches(const Path& sent, const Path& expected);

    Typed                    typeInAppTraced(FakeResources& resources, const Field& field, AppQuirks quirks, const std::vector<uint32_t>& keys, const std::vector<int>& gapsMs);

    // Or this into a key for typeInApp to press it with Shift held.
    inline constexpr uint32_t WithShift = 1U << 30;
    // Or this in to press it with Ctrl held.
    inline constexpr uint32_t WithCtrl = 1U << 29;

    // The app's text after typing the keys in Gõ Sen mode, waiting gapsMs[i] after key i.
    std::string typeInApp(const Field& field, AppQuirks quirks, const std::vector<uint32_t>& keys, const std::vector<int>& gapsMs, int* slowestCommitMs = nullptr);
    // The same with the given settings and macro table.
    std::string typeInApp(FakeResources& resources, const Field& field, AppQuirks quirks, const std::vector<uint32_t>& keys, const std::vector<int>& gapsMs,
                          int* slowestCommitMs = nullptr);

} // namespace ngosen::test
