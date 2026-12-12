// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: GPL-3.0-or-later

import Cocoa
import InputMethodKit

let connectionName = "NgoSen_Connection"
let bundleIdentifier = Bundle.main.bundleIdentifier ?? "io.github.ngosen.inputmethod.NgoSen"
let server = IMKServer(name: connectionName, bundleIdentifier: bundleIdentifier)

NSApplication.shared.run()
