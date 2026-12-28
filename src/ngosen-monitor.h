/*
 * SPDX-FileCopyrightText: 2025 Võ Ngô Hoàng Thành <thanhpy2009@gmail.com>
 * SPDX-FileCopyrightText: 2026 Nguyễn Hoàng Kỳ  <nhktmdzhg@gmail.com>
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 *
 */

/**
 * @file ngosen-monitor.h
 * @brief Input monitoring and timing utilities for Ngó Sen.
 */

#ifndef _FCITX5_NGOSEN_MONITOR_H_
#define _FCITX5_NGOSEN_MONITOR_H_

#include "ngosen-pointer.h"

#include <atomic>
#include <functional>
#include <thread>

extern std::thread          mouse_thread;
extern ngosen::X11Selection x11_selection;
extern std::atomic<bool>    x11_clicks_watched; ///< Whether the monitor thread sees clicks on X11 windows

/**
 * @brief Thread function for mouse press detection and reset.
 *
 * Monitors mouse events to reset input state when needed.
 */
void mousePressResetThread();

/**
 * @brief Starts the mouse reset monitoring.
 * @param onClick Called on the monitor thread after each click.
 */
void startMouseReset(std::function<void()> onClick);

#endif // _FCITX5_NGOSEN_MONITOR_H_
