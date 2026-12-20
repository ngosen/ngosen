/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
#pragma once

#include <cstdint>
#include <string_view>

// The keys and modifiers the typing logic checks for, as X11 keysym numbers and modifier bits.
// fcitx5 and IBus both use these numbers, so the typing logic needs no framework header.
namespace ngosen::key {

    inline constexpr uint32_t space        = 0x0020;
    inline constexpr uint32_t exclam       = 0x0021;
    inline constexpr uint32_t asterisk     = 0x002a;
    inline constexpr uint32_t plus         = 0x002b;
    inline constexpr uint32_t minus        = 0x002d;
    inline constexpr uint32_t period       = 0x002e;
    inline constexpr uint32_t slash        = 0x002f;
    inline constexpr uint32_t Digit0       = 0x0030;
    inline constexpr uint32_t Digit1       = 0x0031;
    inline constexpr uint32_t Digit9       = 0x0039;
    inline constexpr uint32_t semicolon    = 0x003b;
    inline constexpr uint32_t equal        = 0x003d;
    inline constexpr uint32_t question     = 0x003f;
    inline constexpr uint32_t A            = 0x0041;
    inline constexpr uint32_t C            = 0x0043;
    inline constexpr uint32_t Z            = 0x005a;
    inline constexpr uint32_t bracketleft  = 0x005b;
    inline constexpr uint32_t a            = 0x0061;
    inline constexpr uint32_t c            = 0x0063;
    inline constexpr uint32_t z            = 0x007a;
    inline constexpr uint32_t ISO_Left_Tab = 0xfe20;
    inline constexpr uint32_t BackSpace    = 0xff08;
    inline constexpr uint32_t Tab          = 0xff09;
    inline constexpr uint32_t Return       = 0xff0d;
    inline constexpr uint32_t Escape       = 0xff1b;
    inline constexpr uint32_t Home         = 0xff50;
    inline constexpr uint32_t Left         = 0xff51;
    inline constexpr uint32_t Up           = 0xff52;
    inline constexpr uint32_t Right        = 0xff53;
    inline constexpr uint32_t Down         = 0xff54;
    inline constexpr uint32_t Page_Up      = 0xff55;
    inline constexpr uint32_t Page_Down    = 0xff56;
    inline constexpr uint32_t End          = 0xff57;
    inline constexpr uint32_t KP_Space     = 0xff80;
    inline constexpr uint32_t KP_Tab       = 0xff89;
    inline constexpr uint32_t KP_Enter     = 0xff8d;
    inline constexpr uint32_t KP_Multiply  = 0xffaa;
    inline constexpr uint32_t KP_Add       = 0xffab;
    inline constexpr uint32_t KP_Subtract  = 0xffad;
    inline constexpr uint32_t KP_Decimal   = 0xffae;
    inline constexpr uint32_t KP_Divide    = 0xffaf;
    inline constexpr uint32_t KP_0         = 0xffb0;
    inline constexpr uint32_t KP_9         = 0xffb9;
    inline constexpr uint32_t KP_Equal     = 0xffbd;
    inline constexpr uint32_t Shift_L      = 0xffe1;
    inline constexpr uint32_t Shift_R      = 0xffe2;
    inline constexpr uint32_t Control_L    = 0xffe3;
    inline constexpr uint32_t Control_R    = 0xffe4;
    inline constexpr uint32_t Alt_L        = 0xffe9;
    inline constexpr uint32_t Alt_R        = 0xffea;
    inline constexpr uint32_t Caps_Lock    = 0xffe5;
    inline constexpr uint32_t Num_Lock     = 0xff7f;
    inline constexpr uint32_t AltGr        = 0xfe03; // ISO_Level3_Shift
    inline constexpr uint32_t Delete       = 0xffff;
    inline constexpr uint32_t KP_Delete    = 0xff9f;

    // Some apps report BackSpace as the ASCII control code instead of the keysym.
    inline bool isBackspace(uint32_t sym) {
        return sym == BackSpace || sym == 8;
    }

    inline bool isEnter(uint32_t sym) {
        return sym == Return || sym == KP_Enter;
    }

    // The keys after a word that fix a word kept as typed, as the engine's WORD_ENDS lists them.
    inline bool endsWord(uint32_t sym) {
        constexpr std::string_view punctuation = ".,;:!?)]}\"";
        return sym == space || (sym < 0x80 && punctuation.find(static_cast<char>(sym)) != std::string_view::npos);
    }

    // They only change the next key's character, yet fcitx5 does not count them as modifiers.
    inline bool isLockOrAltGr(uint32_t sym) {
        return sym == Caps_Lock || sym == Num_Lock || sym == AltGr;
    }

} // namespace ngosen::key

namespace ngosen::modifier {

    inline constexpr uint32_t Shift = 1U << 0;
    inline constexpr uint32_t Ctrl  = 1U << 2;
    inline constexpr uint32_t Alt   = 1U << 3;
    inline constexpr uint32_t Super = 1U << 6;
    // Caps Lock and Num Lock being on, which every key then carries.
    inline constexpr uint32_t Locks = (1U << 1) | (1U << 4);
    // Not a modifier: fcitx5 marks a key the keyboard repeats while it is held down.
    inline constexpr uint32_t Repeat = 1U << 31;

} // namespace ngosen::modifier

namespace ngosen::key {

    inline bool selectsAll(uint32_t sym, uint32_t states) {
        constexpr uint32_t held = modifier::Shift | modifier::Ctrl | modifier::Alt | modifier::Super;
        return (states & held) == modifier::Ctrl && (sym == 'a' || sym == 'A');
    }

} // namespace ngosen::key
