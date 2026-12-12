// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: GPL-3.0-or-later

import Carbon
import Cocoa
import InputMethodKit

@objc(NgoSenInputController)
final class NgoSenInputController: IMKInputController {
    private var engine: OpaquePointer?
    private var currentPreedit: String = ""

    override init!(server: IMKServer!, delegate: Any!, client inputClient: Any!) {
        super.init(server: server, delegate: delegate, client: inputClient)
        let res = Bundle.main.resourcePath ?? ""
        let dict = (res as NSString).appendingPathComponent("data/dictionaries/vi.dic")
        let table = (res as NSString).appendingPathComponent("data/diacritics.timsen")
        let names = (res as NSString).appendingPathComponent("data/diacritics.names")
        let english = (res as NSString).appendingPathComponent("data/english-common.txt")
        let keep = (res as NSString).appendingPathComponent("data/keep-words.txt")

        let fm = FileManager.default
        self.engine = ngosen_macos_init(
            fm.fileExists(atPath: dict) ? dict : nil,
            fm.fileExists(atPath: table) ? table : nil,
            fm.fileExists(atPath: names) ? names : nil,
            fm.fileExists(atPath: english) ? english : nil,
            fm.fileExists(atPath: keep) ? keep : nil
        )
    }

    deinit {
        if let engine = engine {
            ngosen_macos_free(engine)
        }
    }

    override func activateServer(_ sender: Any!) {
        super.activateServer(sender)
        currentPreedit = ""
        if let engine = engine {
            ngosen_macos_reset(engine)
        }
    }

    override func deactivateServer(_ sender: Any!) {
        currentPreedit = ""
        if let engine = engine {
            ngosen_macos_reset(engine)
        }
        super.deactivateServer(sender)
    }

    override func commitComposition(_ sender: Any!) {
        currentPreedit = ""
        if let engine = engine {
            ngosen_macos_reset(engine)
        }
        super.commitComposition(sender)
    }

    override func recognizedEvents(_ sender: Any!) -> Int {
        return Int(NSEvent.EventTypeMask.keyDown.rawValue)
    }

    override func handle(_ event: NSEvent!, client sender: Any!) -> Bool {
        guard let event = event,
              event.type == .keyDown,
              let client = sender as? IMKTextInput,
              let engine = engine else {
            return false
        }

        // Bypass Vietnamese composition when Secure Event Input is active (e.g. sudo password in Terminal).
        if IsSecureEventInputEnabled() {
            currentPreedit = ""
            ngosen_macos_reset(engine)
            return false
        }

        // Let Command/Control shortcuts pass through untouched.
        let flags = event.modifierFlags
        if flags.contains(.command) || flags.contains(.control) {
            if !currentPreedit.isEmpty {
                client.insertText(currentPreedit, replacementRange: NSRange(location: NSNotFound, length: NSNotFound))
                currentPreedit = ""
            }
            ngosen_macos_reset(engine)
            return false
        }

        // Commit pending preedit with newline on Enter/Return so Terminal/apps execute in one press.
        if event.keyCode == 36 || event.keyCode == 76 {
            if !currentPreedit.isEmpty {
                client.insertText(currentPreedit + "\n", replacementRange: NSRange(location: NSNotFound, length: NSNotFound))
                currentPreedit = ""
                ngosen_macos_reset(engine)
                return true
            }
            ngosen_macos_reset(engine)
            return false
        }

        let keyVal: UInt32
        if event.keyCode == 51 { // BackSpace
            keyVal = 0xff08
        } else if let chars = event.characters, let scalar = chars.unicodeScalars.first {
            keyVal = scalar.value
        } else {
            return false
        }

        let result = ngosen_macos_process_key(engine, keyVal, 0)
        defer { ngosen_macos_free_result(result) }

        let commitStr = result.commit_text != nil ? String(cString: result.commit_text!) : "<nil>"
        let preeditStr = result.preedit_text != nil ? String(cString: result.preedit_text!) : "<nil>"
        NSLog("NgoSen key=%u handled=%d commit=%@ preedit=%@", keyVal, result.handled ? 1 : 0, commitStr, preeditStr)

        if !result.handled {
            if !currentPreedit.isEmpty {
                client.insertText(currentPreedit, replacementRange: NSRange(location: NSNotFound, length: NSNotFound))
                currentPreedit = ""
                ngosen_macos_reset(engine)
            }
            return false
        }

        if let commitPtr = result.commit_text {
            let commit = String(cString: commitPtr)
            client.insertText(commit, replacementRange: NSRange(location: NSNotFound, length: NSNotFound))
        }

        if let preeditPtr = result.preedit_text {
            let preedit = String(cString: preeditPtr)
            currentPreedit = preedit
            let notFound = NSRange(location: NSNotFound, length: NSNotFound)
            client.setMarkedText(preedit, selectionRange: NSRange(location: preedit.utf16.count, length: 0), replacementRange: notFound)
        } else {
            currentPreedit = ""
            let notFound = NSRange(location: NSNotFound, length: NSNotFound)
            client.setMarkedText("", selectionRange: NSRange(location: 0, length: 0), replacementRange: notFound)
        }

        return true
    }
}
