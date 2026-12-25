import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';

import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

/** Enables org.gnome.Shell.Eval and gives the tests input devices to use. */
export default class HelperExtension extends Extension {
    enable() {
        global.context.unsafe_mode = true;
        const seat = global.stage.context.get_backend().get_default_seat();
        const keyboard = seat.create_virtual_device(Clutter.InputDeviceType.KEYBOARD_DEVICE);
        const pointer = seat.create_virtual_device(Clutter.InputDeviceType.POINTER_DEVICE);
        const now = () => GLib.get_monotonic_time();

        globalThis.testInput = {
            /**
             * Whether windows can get the focus yet. The session starts in the
             * overview, which can only be left once its animation is over.
             */
            get ready() {
                if (Main.layoutManager._startingUp || Main.overview.animationInProgress)
                    return false;
                Main.overview.hide();
                return !Main.overview.visible;
            },
            keyDown: code => keyboard.notify_key(now(), code, Clutter.KeyState.PRESSED),
            keyUp: code => keyboard.notify_key(now(), code, Clutter.KeyState.RELEASED),
            click(x, y) {
                pointer.notify_absolute_motion(now(), x, y);
                for (const state of [Clutter.ButtonState.PRESSED, Clutter.ButtonState.RELEASED])
                    pointer.notify_button(now(), Clutter.BUTTON_PRIMARY, state);
            },
            press: () => pointer.notify_button(
                now(), Clutter.BUTTON_PRIMARY, Clutter.ButtonState.PRESSED),
            release: () => pointer.notify_button(
                now(), Clutter.BUTTON_PRIMARY, Clutter.ButtonState.RELEASED),
            move: (x, y) => pointer.notify_absolute_motion(now(), x, y),
        };
    }

    disable() {
        delete globalThis.testInput;
        global.context.unsafe_mode = false;
    }
}
