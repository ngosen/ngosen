// SPDX-License-Identifier: GPL-3.0-or-later
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import IBus from 'gi://IBus';
import Shell from 'gi://Shell';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Config from 'resource:///org/gnome/shell/misc/config.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {ClickWatch, RESTING_INTERVAL_MS} from './click-watch.js';
import {KeptPreedit, endsBeforeCursor} from './kept-preedit.js';
import {PendingKeys} from './pending-keys.js';
import {PRESS_CALLER_NAMES, PressCallers} from './press-callers.js';

const PASS_THROUGH = Symbol('pass through');

const FCITX_SERVICE = 'org.fcitx.Fcitx5';
const OBJECT_PATH = '/io/github/ngosen/AppName';
const INTERFACE = 'io.github.ngosen.AppName';
const INTERFACE_XML = `<node>
  <interface name="${INTERFACE}">
    <method name="Sync"/>
    <signal name="FocusedApp"><arg type="s"/></signal>
    <method name="WatchClicks"><arg type="b" direction="out" name="touchesToo"/></method>
    <signal name="PointerPressed"><arg type="x"/></signal>
    <method name="PressBackSpace"><arg type="u" direction="in"/></method>
  </interface>
</node>`;
// Ngó Sen's name for the overview's search box; fcitx5 itself calls it gnome-shell.
const OVERVIEW_APP = 'gnome-shell-overview';
const BUTTONS = Clutter.ModifierType.BUTTON1_MASK | Clutter.ModifierType.BUTTON2_MASK | Clutter.ModifierType.BUTTON3_MASK;
// Matches fcitx5's limit; a stray call cannot erase a document.
const MAX_BACKSPACES = 256;

// mutter 50.0-50.3 drop the key events the stock forward_key builds (mutter#4853).
function shellDropsForwardedKeys() {
    return /^50\.[0-3](\D|$)/.test(Config.PACKAGE_VERSION);
}

// An app without surrounding text reports nothing; the word then goes in as before.
const TEXT_REPORT_WAIT_MS = 150;

// mutter 48 commits the preedit at a window switch only after the window is gone (mutter#4293).
function shellLosesPreeditAtSwitch() {
    return parseInt(Config.PACKAGE_VERSION) >= 48;
}

export default class ForwardKeys extends Extension {
    enable() {
        if (shellDropsForwardedKeys())
            this._enableKeyForwarding();
        this._enableAppNames();
        if (shellLosesPreeditAtSwitch())
            this._enableKeptPreedit();
    }

    disable() {
        if (this._kept)
            this._disableKeptPreedit();
        this._disableAppNames();
        if (this._im)
            this._disableKeyForwarding();
    }

    // A word still underlined when the user switches windows is lost (ibus/ibus#2466).
    _enableKeptPreedit() {
        const im = Main.inputMethod;
        const proto = Object.getPrototypeOf(im);
        this._kept = new KeptPreedit();
        // vfunc_reset calls this before it forgets the preedit; a vfunc cannot be replaced on one object.
        im._emitRequestSurrounding = () => {
            if (im._currentFocus) {
                // The Shell's own entries, such as the overview search, are in no window.
                const inWindow = im._currentFocus.constructor.$gtype.name === 'MetaWaylandTextInputFocus';
                this._kept.seen(inWindow && im.hasPreedit() ? im._preeditStr : null,
                    im._preeditCommitMode === IBus.PreeditFocusMode.COMMIT,
                    global.display.focus_window, GLib.get_monotonic_time());
            }
            proto._emitRequestSurrounding.call(im);
        };
        im.commit = text => {
            this._kept.committed();
            proto.commit.call(im, text);
        };
        this._keptFocusSignal = global.display.connect('notify::focus-window', () => {
            this._leftWhileWaiting();
            this._kept.focusMoved(global.display.focus_window, GLib.get_monotonic_time());
        });
        // vfunc_focus_in calls this once the new focus is set.
        im.update = () => {
            proto.update.call(im);
            const text = im._currentFocus ? this._kept.take(global.display.focus_window) : null;
            if (text)
                this._commitUnlessHeld(im, text);
        };
    }

    // A mutter with mutter!4618 commits the word at the switch itself. An app that reports its text once the
    // focus is back shows which mutter this is; until one has, the word goes in only if it is not there.
    _commitUnlessHeld(im, text) {
        this._stopWaitingForText();
        if (this._kept.mutterDelivers === false) {
            im.commit(text);
            return;
        }
        this._waiting = {text, window: global.display.focus_window};
        const decide = held => {
            this._stopWaitingForText();
            if (!held)
                im.commit(text);
        };
        this._textSignal = im.connect('surrounding-text-set', () => {
            // Qt reports no text here and its text only once it changes, so it cannot tell.
            if (im._surroundingText === null)
                return;
            const held = endsBeforeCursor(text, im._surroundingText, im._surroundingTextCursor);
            this._kept.learn(held);
            decide(held);
        });
        this._textTimeout = GLib.timeout_add(GLib.PRIORITY_DEFAULT, TEXT_REPORT_WAIT_MS, () => {
            this._textTimeout = 0;
            decide(false);
            return GLib.SOURCE_REMOVE;
        });
    }

    // A commit now would reach the window the user went to.
    _leftWhileWaiting() {
        const waiting = this._waiting;
        if (!waiting || global.display.focus_window === waiting.window)
            return;
        this._stopWaitingForText();
        this._kept.putBack(waiting.text, waiting.window);
    }

    _stopWaitingForText() {
        this._waiting = null;
        if (this._textSignal) {
            Main.inputMethod.disconnect(this._textSignal);
            this._textSignal = 0;
        }
        if (this._textTimeout) {
            GLib.source_remove(this._textTimeout);
            this._textTimeout = 0;
        }
    }

    _disableKeptPreedit() {
        const im = Main.inputMethod;
        this._stopWaitingForText();
        global.display.disconnect(this._keptFocusSignal);
        this._keptFocusSignal = 0;
        delete im._emitRequestSurrounding;
        delete im.commit;
        delete im.update;
        this._kept = null;
    }

    _enableKeyForwarding() {
        const seat = global.stage.context.get_backend().get_default_seat();
        this._keyboard = seat.create_virtual_device(Clutter.InputDeviceType.KEYBOARD_DEVICE);
        this._pending = new PendingKeys();

        // The stock forward_key builds a key event without a source device, which mutter 50.0-50.3 drops.
        this._im = Main.inputMethod;
        this._im.forward_key = (keyval, keycode, _state, _time, press) => this._press(keyval, press);

        // Every IBus reconnect replaces the context, so wrap each one as it is stored.
        let context = this._im._context;
        Object.defineProperty(this._im, '_context', {
            configurable: true,
            get: () => context,
            set: value => {
                context = value;
                this._wrap(value);
            },
        });
        this._wrap(context);
    }

    _disableKeyForwarding() {
        const context = this._im._context;
        delete this._im._context;
        this._im._context = context;
        this._unwrap(context);
        delete this._im.forward_key;
        this._im = null;
        this._keyboard = null;
        this._pending = null;
    }

    _press(keyval, press) {
        const now = GLib.get_monotonic_time();
        this._pending.add(keyval, press, now);
        this._keyboard.notify_keyval(now, keyval, press ? Clutter.KeyState.PRESSED : Clutter.KeyState.RELEASED);
    }

    _wrap(context) {
        if (!context || context._ngosenProcess)
            return;
        context._ngosenProcess = context.process_key_event_async;
        context._ngosenFinish = context.process_key_event_async_finish;
        context.process_key_event_async = (keyval, keycode, state, timeout, cancellable, callback) => {
            const press = (state & IBus.ModifierType.RELEASE_MASK) === 0;
            if (this._pending.take(keyval, press, GLib.get_monotonic_time())) {
                // Reporting "not handled" makes GNOME Shell deliver the key to the app.
                callback(context, PASS_THROUGH);
                return;
            }
            context._ngosenProcess.call(context, keyval, keycode, state, timeout, cancellable, callback);
        };
        context.process_key_event_async_finish = result =>
            result === PASS_THROUGH ? false : context._ngosenFinish.call(context, result);
    }

    _unwrap(context) {
        if (!context || !context._ngosenProcess)
            return;
        delete context.process_key_event_async;
        delete context.process_key_event_async_finish;
        delete context._ngosenProcess;
        delete context._ngosenFinish;
    }

    // fcitx5 before 5.1.22 names every app GNOME Shell relays after the shell; this tells it the focused one.
    _enableAppNames() {
        this._tracker = Shell.WindowTracker.get_default();
        this._trackerSignal = this._tracker.connect('notify::focus-app', () => this._updateApp());
        this._focusSignal = global.display.connect('notify::focus-window', () => this._updateApp());
        this._overviewSignals = ['showing', 'hiding'].map(name => Main.overview.connect(name, () => this._updateApp()));
        this._dbus = Gio.DBusExportedObject.wrapJSObject(INTERFACE_XML, this);
        this._dbus.export(Gio.DBus.session, OBJECT_PATH);
        this._fcitxRuns = false;
        this._clicks = new ClickWatch();
        this._pointerTimer = 0;
        this._touchSignal = global.stage.connect('captured-event::touch', (stage, event) => {
            // Not the Shell's own on-screen keyboard and its popups, which type into the field.
            const inApp = actor => global.window_group.contains(actor) || global.top_window_group.contains(actor);
            if (event.type() === Clutter.EventType.TOUCH_BEGIN && inApp(stage.get_event_actor(event)))
                this._tellPress(this._clicks.touchCallers(GLib.get_monotonic_time()), GLib.get_monotonic_time());
            return Clutter.EVENT_PROPAGATE;
        });
        // A caller that leaves the bus asks no more, and its unique name is never used again.
        this._ownerSignal = Gio.DBus.session.signal_subscribe('org.freedesktop.DBus', 'org.freedesktop.DBus',
            'NameOwnerChanged', '/org/freedesktop/DBus', null, Gio.DBusSignalFlags.NONE,
            (_connection, _sender, _path, _interface, _signal, params) => {
                const [name, , owner] = params.deepUnpack();
                if (!owner && name.startsWith(':'))
                    this._clicks.stop(name);
            });
        // A message to a stopped fcitx5's name makes D-Bus start it, and fcitx5 then takes over from IBus.
        this._fcitxWatch = Gio.bus_watch_name(Gio.BusType.SESSION, FCITX_SERVICE, Gio.BusNameWatcherFlags.NONE,
            (_connection, _name, owner) => {
                this._fcitxRuns = true;
            },
            () => {
                this._fcitxRuns = false;
            });
        this._pressCallers = new PressCallers();
        this._pressCallerWatches = PRESS_CALLER_NAMES.map(name => Gio.bus_watch_name(Gio.BusType.SESSION, name,
            Gio.BusNameWatcherFlags.NONE,
            (_connection, _name, owner) => this._pressCallers.setOwner(name, owner),
            () => this._pressCallers.setOwner(name, null)));
        this._updateApp();
    }

    _disableAppNames() {
        this._stopClickWatch();
        global.stage.disconnect(this._touchSignal);
        this._touchSignal = 0;
        Gio.DBus.session.signal_unsubscribe(this._ownerSignal);
        this._ownerSignal = 0;
        this._dbus.unexport();
        this._dbus = null;
        this._overviewSignals.forEach(id => Main.overview.disconnect(id));
        this._overviewSignals = null;
        global.display.disconnect(this._focusSignal);
        this._tracker.disconnect(this._trackerSignal);
        this._tracker = null;
        this._sendApp('');
        this._sentApp = null;
        Gio.bus_unwatch_name(this._fcitxWatch);
        this._fcitxWatch = 0;
        this._pressCallerWatches.forEach(id => Gio.bus_unwatch_name(id));
        this._pressCallerWatches = null;
        this._pressCallers = null;
        this._backspaceKeyboard = null;
    }

    // Called when fcitx5 starts after the shell, which is what happens at every login.
    Sync() {
        this._sendApp(this._focusedApp());
    }

    // Ngó Sen learns of a click in an app only from what the app reports afterwards, which can come late or not
    // at all. Called while keys are typed; the signal says only that a button went down, and after which time,
    // and goes only to the callers still watching.
    WatchClicksAsync(_params, invocation) {
        const caller = invocation.get_sender();
        if (caller) {
            const [x, y, state] = global.get_pointer();
            this._clicks.renew(caller, x, y, (state & BUTTONS) !== 0, GLib.get_monotonic_time());
            // A watch that ended keeps its timer until the next reading, which then goes on with the new watch.
            if (!this._pointerTimer)
                this._readPointerEvery(RESTING_INTERVAL_MS);
        }
        // An extension from before touches were told answers nothing.
        invocation.return_value(new GLib.Variant('(b)', [true]));
    }

    _tellPress(callers, upAt) {
        for (const caller of callers)
            Gio.DBus.session.emit_signal(caller, OBJECT_PATH, INTERFACE, 'PointerPressed', new GLib.Variant('(x)', [upAt]));
    }

    // XIM clients under Xwayland can drop keys an input method forwards (LibreOffice keeps one of several),
    // and XTEST there asks the user first. Keys from a virtual keyboard reach them like typed ones.
    PressBackSpaceAsync([count], invocation) {
        if (!this._pressCallers.allows(invocation.get_sender())) {
            invocation.return_dbus_error('org.freedesktop.DBus.Error.AccessDenied', 'Only Ngó Sen may press keys');
            return;
        }
        // Pressing fewer than asked would leave the caller waiting for the rest.
        if (count > MAX_BACKSPACES) {
            invocation.return_dbus_error('org.freedesktop.DBus.Error.InvalidArgs', `At most ${MAX_BACKSPACES} keys`);
            return;
        }
        if (!this._backspaceKeyboard) {
            const seat = global.stage.context.get_backend().get_default_seat();
            this._backspaceKeyboard = seat.create_virtual_device(Clutter.InputDeviceType.KEYBOARD_DEVICE);
        }
        for (let i = 0; i < count; i++) {
            this._backspaceKeyboard.notify_keyval(GLib.get_monotonic_time(), Clutter.KEY_BackSpace, Clutter.KeyState.PRESSED);
            this._backspaceKeyboard.notify_keyval(GLib.get_monotonic_time(), Clutter.KEY_BackSpace, Clutter.KeyState.RELEASED);
        }
        invocation.return_value(null);
    }

    _readPointerEvery(interval) {
        this._pointerTimer = GLib.timeout_add(GLib.PRIORITY_DEFAULT, interval, () => {
            const [x, y, state] = global.get_pointer();
            const reading = this._clicks.read(x, y, (state & BUTTONS) !== 0, GLib.get_monotonic_time());
            this._tellPress(reading.callers, reading.upAt);
            if (reading.interval === interval)
                return GLib.SOURCE_CONTINUE;
            this._pointerTimer = 0;
            if (reading.interval > 0)
                this._readPointerEvery(reading.interval);
            return GLib.SOURCE_REMOVE;
        });
    }

    _stopClickWatch() {
        if (this._pointerTimer)
            GLib.source_remove(this._pointerTimer);
        this._pointerTimer = 0;
        this._clicks.stopAll();
    }

    _updateApp() {
        const app = this._focusedApp();
        if (app !== this._sentApp)
            this._sendApp(app);
    }

    _focusedApp() {
        if (Main.overview.visibleTarget)
            return OVERVIEW_APP;
        const id = this._tracker.focus_app?.get_id();
        // GNOME numbers an app without a desktop file anew each session, so a rule could not stick to it.
        if (id && !id.startsWith('window:'))
            return id;
        return global.display.focus_window?.get_wm_class() ?? '';
    }

    // Sent only to fcitx5: GNOME keeps the focused app from other clients on the session bus.
    _sendApp(app) {
        this._sentApp = app;
        if (!this._fcitxRuns)
            return;
        Gio.DBus.session.emit_signal(FCITX_SERVICE, OBJECT_PATH, INTERFACE, 'FocusedApp', new GLib.Variant('(s)', [app]));
    }
}
