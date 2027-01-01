/*
 * SPDX-FileCopyrightText: 2026 Ngó Sen contributors
 *
 * SPDX-License-Identifier: LGPL-2.1-or-later
 */

/*
 * The typing core's C interface. Handles are opaque numbers, 0 meaning none; DeleteObject frees
 * any of them. Returned strings and arrays are allocated with malloc and freed by the caller.
 */

#ifndef BAMBOO_CORE_H
#define BAMBOO_CORE_H

#include <stdbool.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef const char cchar;

typedef struct {
    bool        autoNonVnRestore;
    bool        ddFreeStyle;
    bool        macroEnabled;
    bool        autoCapitalizeMacro;
    bool        spellCheckWithDicts;
    const char* outputCharset;
    bool        modernStyle;
    bool        freeMarking;
    int         w2u;
    int         bracketTransform;
    const char* timeFormat;
    const char* dateFormat;
    bool        teencode;
    bool        shortFinals;
    bool        shortOnsets;
    bool        fieldHoldsKeys;
} FcitxBambooEngineOption;

extern void      Init(void);
extern uint8_t   EngineProcessKeyEvent(uintptr_t engine, uint32_t keyVal, uint32_t state);
extern char*     EnginePullPreedit(uintptr_t engine);
extern char*     EnginePullRawText(uintptr_t engine);
extern char*     EnginePullComposed(uintptr_t engine);
extern void      EngineCommitPreedit(uintptr_t engine);
extern char*     EnginePullCommit(uintptr_t engine);
extern uint8_t   EngineCommittedMacro(uintptr_t engine);
extern void      EngineTypeKeysAgain(uintptr_t engine, const char* keys);
extern void      EngineSetBian(uintptr_t engine, uint8_t level, uint8_t addsMissingTone, uint8_t writesY);
extern void      EngineSetBianLearnsWords(uintptr_t engine, uint8_t on);
extern void      EngineSetBianShowsEarly(uintptr_t engine, uint8_t on);
extern char*     EnginePullBianWords(uintptr_t engine);
extern void      EngineBianGoOnAsTyped(uintptr_t engine, const char* keys);
extern void      EngineBianWentBack(uintptr_t engine, const char* keys);
extern char*     EnginePullBianKeptEnglish(uintptr_t engine);
extern char*     EnginePullBianLastEnded(uintptr_t engine);
extern char*     EnginePullBianCutWord(uintptr_t engine);
extern char*     EnginePullBianTail(uintptr_t engine);
extern char*     EnginePullBianShorterWay(uintptr_t engine);
extern char*     EnginePullBianHints(uintptr_t engine);
extern uint8_t   EngineBianKeepsLastWord(uintptr_t engine);
extern char*     EnginePullBianTap(uintptr_t engine);
extern void      EngineBianTelexWord(uintptr_t engine);
extern void      EngineSetOption(uintptr_t engine, FcitxBambooEngineOption* option);
extern uintptr_t NewEngine(cchar* name, uintptr_t dictHandle, uintptr_t tableHandle);
extern uintptr_t NewCustomEngine(char** definition, uintptr_t dictHandle, uintptr_t tableHandle);
extern uintptr_t NewMacroTable(char** definition);
extern uintptr_t NewMacroTableOf(char** definition, const uint8_t* keep);
extern void      EngineSetMacroTable(uintptr_t engine, uintptr_t table);
extern void      DeleteObject(uintptr_t handle);
extern void      ResetEngine(uintptr_t engine);
extern void      EngineRebuildFromText(uintptr_t engine, cchar* text);
extern void      EngineReopenCommitted(uintptr_t engine, cchar* text);
extern char*     EngineSymbolMacro(uintptr_t engine, cchar* key);
extern char*     LatexSymbol(cchar* command);
extern char**    GetCharsetNames(void);
// letterCase: 0 keep, 1 upper, 2 lower, 3 sentence, 4 title. Null for an unknown charset or case.
extern char*  ConvertText(cchar* text, cchar* from, cchar* to, int letterCase, bool stripDiacritics);
extern char** GetInputMethodNames(void);
// Whether the input method takes every symbol of keys as a key of its own, as VIQR takes ^.
extern bool      InputMethodTakesSymbols(cchar* name, cchar* keys);
extern uintptr_t NewDictionary(uintptr_t fd);
extern uintptr_t NewWordList(uintptr_t fd);
extern void      EngineSetEnglishWords(uintptr_t engine, uintptr_t list);
extern void      EngineSetKeepGuard(uintptr_t engine, uintptr_t list);
extern uintptr_t NewShorthand(uintptr_t fd);
extern void      EngineSetShorthand(uintptr_t engine, uintptr_t table);
extern void      ShorthandKeepIn(uintptr_t table, const char* path);
extern char*     ShorthandForget(uintptr_t table);
extern char*     ShorthandRemoveFile(const char* path);
extern char*     ShorthandList(uintptr_t table);
extern char*     ShorthandKeepAsTyped(uintptr_t table, const char* key);
extern char*     ShorthandExpandAgain(uintptr_t table, const char* key);
extern void      ShorthandAwaitUse(uintptr_t table);
extern char*     ShorthandTakeFirstUse(uintptr_t table);
extern void      EngineSetDropKeptTail(uintptr_t engine, uint8_t on);
extern char*     EnginePullDroppedWord(uintptr_t engine);
extern char*     EnginePullChanges(uintptr_t engine);
extern void      EngineSetFixing(uintptr_t engine, uint8_t margin);
extern void      EngineSetFixMarks(uintptr_t engine, uint8_t on);
extern void      EngineSetDropsExtraKeys(uintptr_t engine, uint8_t on);
extern void      EngineSetPrefersEnglish(uintptr_t engine, uint8_t on);
extern void      EngineSetFixMisspellings(uintptr_t engine, uint8_t on, uintptr_t diacritics);
extern void      EngineNoteTextPut(uintptr_t engine, const char* text);
extern void      EngineNoteTextBefore(uintptr_t engine, const char* text);
extern void      EngineSetWideFixing(uintptr_t engine, uint8_t on);
extern void      EngineSetAddingMarks(uintptr_t engine, uint8_t on);
extern void      EngineSetChangesNothing(uintptr_t engine, uint8_t on);
extern void      EngineSetCountingPlainWords(uintptr_t engine, uint8_t on);
extern void      EngineTypedOn(uintptr_t engine);
extern void      EngineErasedBack(uintptr_t engine);
extern void      EngineGuessChanged(uintptr_t engine, const char* word);
extern void      EngineEditDropped(uintptr_t engine);
extern char*     EngineUndoFix(uintptr_t engine);
extern char*     EngineEarlierFixShown(uintptr_t engine);
extern char*     EngineUndoEarlierFix(uintptr_t engine);
extern void      EngineSetMovesSlippedKeys(uintptr_t engine, uint8_t on);
extern void      EngineSetSpaceSlipAtOnce(uintptr_t engine, uint8_t on);
extern uint8_t   EnginePrepareSlips(uintptr_t engine, uint32_t budgetUs);
extern uint8_t   EngineSpaceSlipMoved(uintptr_t engine);
extern char*     EngineSpaceSlipShown(uintptr_t engine);
extern char*     EngineUndoSpaceSlip(uintptr_t engine);
extern void      EngineSetRevertScope(uintptr_t engine, int scope);
extern char*     EngineRevertShown(uintptr_t engine);
extern char*     EngineRevert(uintptr_t engine);
extern char*     EngineRestoreText(uintptr_t engine, cchar* text);
extern void      EngineSetDiacritics(uintptr_t engine, uintptr_t diacritics);
extern void      EngineSetPrivate(uintptr_t engine, uint8_t on);
extern void      EngineSetCorrecting(uintptr_t engine, uint8_t on);
extern void      EngineSetInShell(uintptr_t engine, uint8_t on);
extern void      EngineSetDotJoinsWords(uintptr_t engine, uint8_t on);
extern void      EngineSetShellFixing(uintptr_t engine, uintptr_t diacritics);
extern void      EngineSetWholeRun(uintptr_t engine, uint8_t on);
extern void      EngineEndWord(uintptr_t engine);
extern void      EngineResetAfterWord(uintptr_t engine);
extern void      EngineResetBetweenWords(uintptr_t engine);
extern uintptr_t DiacriticsOpen(const char* table, const char* names, const char* dictionary);
extern char*     DiacriticsProblem(uintptr_t diacritics);
extern uint8_t   DiacriticsSave(uintptr_t diacritics, uint8_t wait);
extern void      DiacriticsSetLearning(uintptr_t diacritics, uint8_t on);
extern void      DiacriticsSetKeptAfter(uintptr_t diacritics, uint8_t times);
extern char*     DiacriticsSaveNow(uintptr_t diacritics, uint8_t* written);
extern char*     DiacriticsForget(uintptr_t diacritics);
extern char*     DiacriticsCorrections(uintptr_t diacritics);
extern char*     DiacriticsDropCorrection(uintptr_t diacritics, const char* typed);
extern char*     DiacriticsNewWords(uintptr_t diacritics);
extern char*     DiacriticsForgetWord(uintptr_t diacritics, const char* word);
extern char*     DiacriticsTakeIn(uintptr_t diacritics, const char* text);
extern char*     DiacriticsLoadMine(uintptr_t diacritics);
extern char*     DiacriticsRemoveFiles(const char* path);
extern uint8_t   EngineKeptAtLastKey(uintptr_t engine);
extern uint8_t   EngineShownAsTyped(uintptr_t engine);
// 1 when the input method can compose a word with the key, as VNI does with digits.
extern uint8_t EngineComposesWith(uintptr_t engine, uint32_t keyVal);
// 1 when text is one correctly spelled Vietnamese syllable exactly as written, marks included.
extern uint8_t IsVietnameseSyllable(cchar* text);

#ifdef __cplusplus
}
#endif

#endif
