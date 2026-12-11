import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';

import {getInputSourceManager} from 'resource:///org/gnome/shell/ui/status/keyboard.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

Gio._promisify(Meta.Selection.prototype, 'transfer_async');

const CLIPBOARD = Meta.SelectionType.SELECTION_CLIPBOARD;

/** Key codes from linux/input-event-codes.h. */
const KEY_LEFTCTRL = 29;
const KEY_LEFTSHIFT = 42;
const KEY_V = 47;

/** XKB layouts that cannot type a Latin "v". */
const NON_LATIN_LAYOUTS = new Set([
    'af', 'am', 'ara', 'bd', 'bg', 'bt', 'by', 'et', 'ge', 'gr', 'il', 'in', 'iq', 'ir', 'jo',
    'kg', 'kh', 'kz', 'la', 'lk', 'ma', 'me', 'mk', 'mm', 'mn', 'mv', 'np', 'pk', 'rs', 'ru',
    'sy', 'th', 'tj', 'ua',
]);

const HELD_MODIFIERS =
    Clutter.ModifierType.SHIFT_MASK | Clutter.ModifierType.CONTROL_MASK |
    Clutter.ModifierType.MOD1_MASK | Clutter.ModifierType.MOD4_MASK |
    Clutter.ModifierType.SUPER_MASK;

const FOCUS_TIMEOUT_MS = 1000;
const MODIFIER_TIMEOUT_MS = 500;
/** Time for an application to act on input before the focus moves away. */
const REACTION_MS = 50;
/** Time for Mutter to deliver committed text. */
const COMMIT_MS = 20;
/** Time for an application to fetch the clipboard after Ctrl+V. */
const PASTE_MS = 250;

/** Types into other applications. */
export class Typist {
    #timers;
    #watcher;
    #clipboardRestored = Promise.resolve();
    #keyboard = global.stage.context.get_backend().get_default_seat()
        .create_virtual_device(Clutter.InputDeviceType.KEYBOARD_DEVICE);

    constructor(timers, watcher) {
        this.#timers = timers;
        this.#watcher = watcher;
    }

    /** Focuses `window` and has it paste the clipboard. */
    async paste(window) {
        if (await this.#focus(window))
            this.#pressPaste(window);
    }

    /**
     * Types `text` into `window`, leaving the clipboard as it was. Returns as
     * soon as the focus may move on: until then, keys the user presses to pick
     * the next symbol go to the wrong window.
     *
     * @param {Meta.Window} window - the receiving window
     * @param {string} text - what to type
     * @returns {Promise<void>}
     */
    async insert(window, text) {
        if (!await this.#focus(window))
            return;
        // Present once the application's text field is ready for input. X11
        // applications and some Wayland ones never provide it.
        const hasTextInput = () => Main.inputMethod.currentFocus !== null;
        if (window.get_client_type() === Meta.WindowClientType.WAYLAND) {
            if (await this.#timers.until(hasTextInput, REACTION_MS)) {
                Main.inputMethod.commit(text);
                await this.#timers.sleep(COMMIT_MS);
                return;
            }
        }
        await this.#insertWithClipboard(window, text);
    }

    destroy() {
        this.#keyboard.run_dispose();
    }

    async #focus(window) {
        if (!window)
            return false;
        if (!window.has_focus())
            window.focus(global.get_current_time());
        const modifiersReleased = () => (global.get_pointer()[2] & HELD_MODIFIERS) === 0;
        if (!await this.#timers.until(() => window.has_focus(), FOCUS_TIMEOUT_MS))
            return false;
        await this.#timers.until(modifiersReleased, MODIFIER_TIMEOUT_MS);
        return true;
    }

    async #insertWithClipboard(window, text) {
        await this.#clipboardRestored;
        await new Promise(resolve => {
            this.#clipboardRestored = this.#watcher.withoutRecording(async () => {
                const previous = await this.#readClipboard();
                this.#setClipboard('text/plain;charset=utf-8', new TextEncoder().encode(text));
                this.#pressPaste(window);
                resolve(this.#timers.sleep(REACTION_MS));
                await this.#timers.sleep(PASTE_MS);
                // Unless the user has chosen an entry from the history since.
                if (previous && !this.#watcher.holdsOwnSelection)
                    this.#setClipboard(previous.mimeType, previous.data);
            });
        });
    }

    /** Reads the best single format; Mutter can only offer one on our behalf. */
    async #readClipboard() {
        const selection = global.display.get_selection();
        const available = selection.get_mimetypes(CLIPBOARD);
        const mimeType = ['text/plain;charset=utf-8', 'UTF8_STRING', 'text/plain', 'image/png']
            .find(type => available.includes(type));
        if (!mimeType)
            return null;

        const stream = Gio.MemoryOutputStream.new_resizable();
        const cancellable = new Gio.Cancellable();
        const timeout = this.#timers.sleep(FOCUS_TIMEOUT_MS).then(() => cancellable.cancel());
        try {
            await Promise.race([
                selection.transfer_async(CLIPBOARD, mimeType, -1, stream, cancellable),
                timeout,
            ]);
            if (cancellable.is_cancelled())
                return null;
            stream.close(null);
            return {mimeType, data: stream.steal_as_bytes()};
        } catch {
            return null;
        }
    }

    #setClipboard(mimeType, data) {
        global.display.get_selection().set_owner(CLIPBOARD,
            Meta.SelectionSourceMemory.new(mimeType, new GLib.Bytes(data)));
    }

    #pressPaste(window) {
        const modifiers = isTerminal(window) ? [KEY_LEFTCTRL, KEY_LEFTSHIFT] : [KEY_LEFTCTRL];
        for (const modifier of modifiers)
            this.#key(modifier, Clutter.KeyState.PRESSED);
        this.#pressV(Clutter.KeyState.PRESSED);
        this.#pressV(Clutter.KeyState.RELEASED);
        for (const modifier of modifiers.reverse())
            this.#key(modifier, Clutter.KeyState.RELEASED);
    }

    /**
     * Applications look at the key's symbol on Latin layouts, where V may be
     * elsewhere (Dvorak), and fall back to its position on others.
     */
    #pressV(state) {
        const [layout] = getInputSourceManager().currentSource?.xkbId.split('+') ?? ['us'];
        if (NON_LATIN_LAYOUTS.has(layout))
            this.#key(KEY_V, state);
        else
            this.#keyboard.notify_keyval(GLib.get_monotonic_time(), Clutter.KEY_v, state);
    }

    #key(code, state) {
        this.#keyboard.notify_key(GLib.get_monotonic_time(), code, state);
    }
}

function isTerminal(window) {
    const app = Shell.WindowTracker.get_default().get_window_app(window);
    const categories = app?.get_app_info()?.get_categories() ?? '';
    return categories.split(';').includes('TerminalEmulator');
}
