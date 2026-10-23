import Gio from 'gi://Gio';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

const PANEL = 'toggle-panel';
const MESSAGE_TRAY = 'toggle-message-tray';

/**
 * The shortcut that opens the panel.
 *
 * GNOME binds Super+V to its notification list. When the panel's shortcut is
 * one of those, GNOME's binding is replaced by one with the remaining
 * shortcuts. This never writes GNOME's settings, so nothing is left behind if
 * the shell crashes or the extension is removed.
 */
export class Shortcut {
    #settings;
    #shellSettings = new Gio.Settings({schema_id: 'org.gnome.shell.keybindings'});
    #replacedMessageTray = false;

    constructor(settings, handler) {
        this.#settings = settings;
        this.#settings.connectObject(`changed::${PANEL}`, () => this.#sync(), this);
        this.#shellSettings.connectObject(`changed::${MESSAGE_TRAY}`, () => this.#sync(), this);
        this.#sync();
        Main.wm.addKeybinding(PANEL, this.#settings, Meta.KeyBindingFlags.IGNORE_AUTOREPEAT,
            Shell.ActionMode.NORMAL | Shell.ActionMode.OVERVIEW, handler);
    }

    get accelerator() {
        return this.#settings.get_strv(PANEL)[0] ?? '';
    }

    set accelerator(accelerator) {
        const [valid] = Meta.accelerator_parse?.(accelerator) ?? [true];
        if (!valid)
            throw new Error(`Invalid shortcut: ${accelerator}`);
        this.#settings.set_strv(PANEL, [accelerator]);
    }

    destroy() {
        this.#settings.disconnectObject(this);
        this.#shellSettings.disconnectObject(this);
        Main.wm.removeKeybinding(PANEL);
        this.#bindMessageTray(null);
    }

    #sync() {
        const normalize = accelerator => accelerator.toLowerCase();
        const taken = normalize(this.accelerator);
        const original = this.#shellSettings.get_strv(MESSAGE_TRAY);
        const remaining = original.filter(accelerator => normalize(accelerator) !== taken);
        this.#bindMessageTray(remaining.length < original.length ? remaining : null);
    }

    /** Binds the notification list to `accelerators`, or as GNOME does if null. */
    #bindMessageTray(accelerators) {
        if (accelerators)
            this.#settings.set_strv(MESSAGE_TRAY, accelerators);
        const replace = accelerators !== null;
        if (replace === this.#replacedMessageTray)
            return;

        Main.wm.removeKeybinding(MESSAGE_TRAY);
        // Same arguments as in GNOME's own windowManager.js.
        Main.wm.addKeybinding(MESSAGE_TRAY, replace ? this.#settings : this.#shellSettings,
            Meta.KeyBindingFlags.IGNORE_AUTOREPEAT,
            Shell.ActionMode.NORMAL | Shell.ActionMode.OVERVIEW | Shell.ActionMode.POPUP,
            () => Main.panel.toggleCalendar());
        this.#replacedMessageTray = replace;
    }
}
