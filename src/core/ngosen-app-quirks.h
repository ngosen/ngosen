/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
#pragma once

#include "ngosen-host.h"

// How apps differ in taking text and deletions from the input method. Decided from what the field
// reports where possible; a program name is matched only when nothing reported tells the app apart.
namespace ngosen {

    // True when the frontend can deliver backspaces itself, so XTEST is not needed: the Wayland
    // input-method frontend, GPUI apps and Minecraft over XIM, other XIM clients under Xwayland when GNOME
    // Shell cannot press keys for us, and IBus, D-Bus and fcitx4 clients other than SDL and those
    // takesSentKeyEvents picks.
    bool forwardsBackspaces(const Field& field);

    // True for GPUI apps over XIM (Zed, rusty-teams): they apply forwarded keys before a commit sent
    // right after them and draw both in one frame.
    bool commitsWithForwardedKeys(const Field& field);

    // True for Wine and WordCraft over XIM and WPS over IBus under Xwayland, where XTEST asks
    // the user first: backspaces go as key events sent to the focused X window instead.
    bool takesSentKeyEvents(const Field& field);

    // True for Wine, Proton included, over XIM under Xwayland: it takes a commit before the keys still in its
    // input queue, and reports nothing once they are applied.
    bool commitCanPassSentKeys(const Field& field);

    // True for Wine, Proton included, over XIM: it runs games that take one Backspace per frame, and nothing
    // the field reports tells them from other Windows apps.
    bool mayReadKeysPerFrame(const Field& field);

    // True for GTK4 clients, whose IM modules drop forwarded keys; delete through surrounding text there.
    bool ignoresForwardedKeys(const Field& field);

    // True when a key the app sent before our commit reached it can land ahead of that commit.
    bool appliesEarlyKeysFirst(const Field& field);

    // True for fields that report the terminal purpose (except Alacritty), xterm, and GNOME's VTE terminals
    // (Ptyxis, GNOME Console, GNOME Terminal) where GTK4 or GNOME Shell drops their purpose: they pass committed
    // text to the shell as is, so a DEL in it erases like Backspace.
    bool erasesWithCommittedDel(const Field& field);
    // True for apps that take a commit made during a key event for that key's own text, so a DEL in it or the
    // key itself is lost.
    bool takesCommitAsKeyText(const Field& field);

    // True for fields that report the terminal or URL purpose, xterm and GTK4 VTE terminals, where -- is part
    // of a command or a URL, as in git push --force. Firefox's address bar reports nothing that sets it apart.
    bool takesDoubleHyphenLiterally(const Field& field);

    // True for Sublime Text, which declares surrounding text but reports an empty field whatever is typed. An
    // app that is only slow to report looks the same, so the name has to tell.
    bool reportsNoTypedText(const Field& field);

    // A terminal window whose shell runs on one of the user's ptys, where a password prompt can hide input.
    bool runsShellOnPty(const Field& field);

    // Terminals and XIM clients never report their text, so a guess there cannot be checked or taken back.
    bool showsNoTypedText(const Field& field);

    // True for the address bar of Chromium-based browsers on the D-Bus and fcitx4 frontends: it reports no
    // surrounding text and selects an inline autocompletion after the typed text.
    bool selectsOverAutocompletion(const Field& field);

    // True when a selection tells apart the fields selectsOverAutocompletion matches: the browser's own text
    // fields drop and regain focus, while web pages with a thin caret (Google Docs, Slides) keep focus and do
    // not replace the selection on a commit. Vivaldi's address bar is itself a web page, and nothing shows
    // that the fcitx4 frontend passes the focus change on, so both keep typing over the selection.
    bool focusChangeShowsBrowserField(const Field& field);

    // True for Chromium-based browsers and WPS Office: where they send no surrounding text, as Chromium on
    // X11 and WPS's own fcitx4 module do, a key typed there replaces the selection, which is also the X11
    // primary selection.
    bool typesOverPrimarySelection(const Field& field);

    // True for web pages in Chromium-based browsers over IBus or Wayland text-input. A page can keep its own text and take only key
    // presses (Lark Sheets): a deletion through the surrounding text then changes only the copy reported.
    bool pageMayKeepOwnText(const Field& field);

    // True for web browsers, whose pages each behave their own way.
    bool isWebBrowser(const Field& field);

    // True for apps whose page can hold an xterm.js terminal that never reports what it shows: Firefox and
    // WebKitGTK browsers, Electron code editors, VaultID (a Tauri app), and any app GNOME Shell does not name,
    // as it often leaves VaultID. Other apps that report nothing look the same at first.
    bool mayShowWebTerminal(const Field& field);

    // The settings window, where macros are written: one expanding inside another would be saved with it.
    bool writesMacros(const Field& field);

    // Electron code editors share one input context across normal text fields and an integrated xterm.js terminal.
    bool isElectronCodeEditor(const Field& field);

    // Under GNOME, apps reach fcitx5 through GNOME Shell's IBus bridge, which can relay the client's
    // surrounding text tens of milliseconds late, one edit at a time.
    bool surroundingTextLags(const Field& field);

    // A forwarded key whose release is lost when the field loses focus stays down for the app, and
    // Hyprland drops the next press of a key it still holds down.
    bool mayHoldForwardedKeyDown(const Field& field);

    // kitty on X11 handles the release of a forwarded key as a second press.
    bool takesReleaseAsPress(const Field& field);

    // A key passed to the app right after a commit can reach it first: a dbus client gets the commit
    // after the key's reply, and GNOME Shell's IBus bridge relays the two separately.
    bool keyOvertakesCommit(const Field& field);

    // An app that redraws sends a state update about a frame after a forwarded Backspace, and a wlroots
    // compositor drops a commit that crosses it. Terminals send no such update.
    bool commitCanCrossStateUpdate(const Field& field);

    // mutter sends GNOME Shell's text-input edits once per main-loop turn, and the client keeps only the
    // last deletion and commit of a turn.
    bool keepsLastEditPerTurn(const Field& field);

    // Within GNOME Shell's turn limit, whether a deletion and its commit can go out together.
    bool takesJoinedEdit(const Field& field);

    // Firefox and its forks can keep their cursor past such an edit, and would delete from there.
    bool leavesCursorPastJoinedEdit(const Field& field);

    bool namesNoApp(const Field& field);

    // GNOME acts on Tab and Esc in its search box before the input method sees them, so nothing typed
    // there could be taken back; retyping and retoning stay out of it.
    bool isGnomeSearch(const Field& field);

    // The commit reaches the app or the compositor as one Wayland message, which holds 4096 bytes; libwayland
    // closes the connection on a longer one.
    bool limitsCommitSize(const Field& field);

    // Wayland text input delivers a commit only to the field that has focus.
    bool dropsCommitsWithoutFocus(const Field& field);

    // A field that keeps focus when a deletion empties it, so the commit after that deletion is safe.
    bool keepsFocusWhenEmptied(const Field& field);

    // LibreOffice runs Backspace as an async shortcut, so committed text overtakes it.
    bool appliesBackspacesLate(const Field& field);

    // A field on these frontends that also takes keys deletes through its surrounding text when it can.
    // Through GNOME's IBus bridge (#362), fcitx5-gtk and the fcitx4 GTK module in Firefox's snap (#770)
    // forwarded backspaces can land after the commit that follows them.
    bool deletesThroughSurroundingFirst(const Field& field);

    // Firefox's GTK modules count a deletion on the page's own text, so a lagging copy cannot make it
    // wrong, while a backspace sent instead can land after the next commit (#770).
    bool takesDeletionOnStaleCopy(const Field& field);

    // Puts the line breaks of a commit that ends a composition into a page's plain editable box as they are,
    // where they show as spaces.
    bool joinsLinesOfComposition(const Field& field);

    // Firefox over D-Bus can apply a deletion through its text before a key let through just ahead of it.
    bool deletionOvertakesPassedKey(const Field& field);

    // Firefox reports only the line the cursor is on, through its own modules and through GNOME Shell.
    bool reportsCursorLineOnly(const Field& field);

    // Firefox's snap, busy right after it opens, can apply a deletion through its text ahead of keys and
    // commits sent before it, so the deletion takes the wrong letters (#770).
    bool appliesDeletionsEarly(const Field& field);

    // Firefox's snap applies forwarded keys soon after they are sent, but a busy page reports the result
    // much later, so a wait for that report runs to its timeout.
    bool reportsLateAfterForwardedKeys(const Field& field);

    // These frontends turn a surrounding deletion's character count into bytes on their own copy of
    // the text, which can lag behind the app.
    bool countsDeletionOnCopy(const Field& field);

    // LibreOffice keeps letters typed while more keys wait in a buffer of its own, which its copy of
    // the text and a deletion through it both skip.
    bool buffersTypedLetters(const Field& field);

    // LibreOffice reports a selection as the whole surrounding text, the cursor at its start.
    bool reportsSelectionAlone(const Field& field);

    // Writer reports the sentence around the cursor without the space after it, and a deletion through that
    // text counts from its end but takes the space too.
    bool mayHideSpaceAtEnd(const Field& field);

    // LibreOffice Calc over Wayland text-input tells the input method nothing when another cell is
    // selected; it reports the field only when a key reaches it, a lone Shift included.
    bool reportsFieldOnlyOnKey(const Field& field);

    // The address bar of Firefox and its forks sets no Url flag; callers recognise it by the text after the cursor.
    bool hidesAddressBarFlag(const Field& field);
    bool keepsOldCopyAfterEdit(const Field& field);

    // Firefox and its forks outside IBus can report a field holding only the start of the word just typed.
    bool reportsTrailKeys(const Field& field);

    // An app behind IBus may show a replacement in its report only when a later key arrives, so a
    // report that does not come at once says nothing about the deletion.
    bool reportsReplacementsWithLaterKey(const Field& field);

    // Firefox and its forks over fcitx5-gtk send their text after a deletion only with the next key
    // (#1467), so a check there can go unanswered while the field keeps up.
    bool reportsDeletionsWithNextKey(const Field& field);

    // Firefox and its forks on Wayland show a click only in the text they report afterwards, which can
    // come late or look like typing, so a tone key in Sen may change the word typed before the click.
    bool typesInPreeditWithoutClickReports(const std::string& appName);

} // namespace ngosen
