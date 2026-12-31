/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
#pragma once

#include <cstdint>
#include <functional>
#include <string>

// Presses keys through the X server's XTEST extension. They travel like real keys, through the input
// method and then to the focused window, so the backspace bookkeeping applies unchanged. Only on an X11
// session: Xwayland either drops XTEST input or asks the user first.

// True on an X11 session once libxcb-xtest is loaded and the display is reachable.
bool xtestAvailable();

// count > 0 presses BackSpace count times; count < 0 selects -count characters with Shift+Left.
bool xtestSendKeys(int count);

// Tests replace the X server with a recorder; an empty function restores it.
void setXTestSenderForTest(std::function<bool(int)> sender);

// Under Xwayland: presses BackSpace count times as key events sent to the focused X window. Clients
// that read keys through XInput2 (GTK3) ignore them; core-event clients take them like typed keys.
bool xsendAvailable();
bool xsendKeys(int count);
void setXSendSenderForTest(std::function<bool(int)> sender);

// Under Xwayland: the WM_CLASS instance of the focused X window or the nearest window around it, or "".
std::string xFocusedWindowClass();
void        setXFocusedClassForTest(std::function<std::string()> source);

// On X11 and Xwayland alike: the focused window is Minecraft Java, whose GLFW drops a key press that is not
// newer than the last press of that key. Only its window class tells it from other Java programs.
bool xFocusTakesOnlyNewerKeys();

// Sends one key event, stamped later than every key before it, to Minecraft. False when another window
// has focus. code counts X11 keycodes. The event comes back through the input method carrying XSentKeyState.
bool xsendTimedKey(uint8_t code, uint16_t state, bool release);
void setXTimedSenderForTest(std::function<bool(int, int, bool)> sender);

// Button5Mask: the wheel never stays down, so no typed key carries it.
constexpr uint16_t XSentKeyState = 1U << 12;
