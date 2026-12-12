/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

#ifndef NGOSEN_MACOS_H
#define NGOSEN_MACOS_H

#include <stdbool.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct NgoSenEngine NgoSenEngine;

typedef struct {
    bool     handled;
    uint32_t backspace_count;
    char*    commit_text;
    char*    preedit_text;
} NgoSenKeyResult;

/*
 * Creates a new Ngó Sen typing engine instance.
 * Any path may be NULL if that resource is not used.
 */
NgoSenEngine* ngosen_macos_init(
    const char* dict_path,
    const char* table_path,
    const char* names_path,
    const char* english_path,
    const char* keep_path
);

void ngosen_macos_free(NgoSenEngine* engine);
void ngosen_macos_reset(NgoSenEngine* engine);

/*
 * Processes a single key event (X11/ASCII-compatible key_val and modifier mask).
 * Caller must free returned strings via ngosen_macos_free_result().
 */
NgoSenKeyResult ngosen_macos_process_key(
    NgoSenEngine* engine,
    uint32_t key_val,
    uint32_t modifiers
);

void ngosen_macos_free_result(NgoSenKeyResult result);
void ngosen_macos_free_string(char* s);

#ifdef __cplusplus
}
#endif

#endif /* NGOSEN_MACOS_H */
