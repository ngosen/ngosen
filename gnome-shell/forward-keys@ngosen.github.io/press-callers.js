// SPDX-License-Identifier: GPL-3.0-or-later

// Ngó Sen in fcitx5, and its IBus engine, which owns this name on the session bus.
export const PRESS_CALLER_NAMES = ['org.fcitx.Fcitx5', 'io.github.ngosen.IBusEngine'];

// Only the current owner of one of these names may have the shell press keys.
export class PressCallers {
    constructor() {
        this._owners = new Map();
    }

    setOwner(name, owner) {
        if (!PRESS_CALLER_NAMES.includes(name))
            return;
        if (owner)
            this._owners.set(name, owner);
        else
            this._owners.delete(name);
    }

    allows(sender) {
        return !!sender && [...this._owners.values()].includes(sender);
    }
}
