import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

const APP_ID = 'app.magpie.Magpie';
const TITLE = 'Magpie Clipboard';

/** Distance from the caret, and from the edges of the work area. */
const CARET_GAP = 8;
const EDGE_GAP = 12;

/**
 * The daemon's panel as a window: places it, keeps it above others and out of
 * window lists, and decides when it should close.
 */
export class PanelWindow {
    #caret;
    #onDismiss;
    #window = null;
    #target = null;
    #anchor = null;
    #workArea = null;
    #holds = 0;
    #closedAt = -Infinity;

    /**
     * @param {CaretTracker} caret - where to open the panel
     * @param {Function} onDismiss - called when the panel should be closed
     */
    constructor(caret, onDismiss) {
        this.#caret = caret;
        this.#onDismiss = onDismiss;

        global.display.connectObject(
            'window-created', (_display, window) => this.#watch(window),
            'notify::focus-window', () => this.#dismissIfUnfocused(), this);
        global.workspace_manager.connectObject('workspace-switched', () => this.#dismiss(), this);
        global.stage.connectObject(
            // Shell menus take the keyboard without changing the focused window.
            'notify::key-focus', () => {
                if (global.stage.key_focus)
                    this.#dismiss();
            },
            // Neither does a click on the desktop background or the top bar.
            'captured-event', (_stage, event) => {
                if (this.#window && this.#isPressOutside(event))
                    this.#dismiss();
                return Clutter.EVENT_PROPAGATE;
            }, this);
        Main.overview.connectObject('showing', () => this.#dismiss(), this);
    }

    get isOpen() {
        return this.#window !== null;
    }

    /** The window that was focused when the panel opened, if it still exists. */
    get target() {
        return this.#target;
    }

    /** Whether the panel closed less than `ms` ago. */
    closedWithin(ms) {
        return GLib.get_monotonic_time() - this.#closedAt < ms * 1000;
    }

    focus() {
        this.#window?.focus(global.get_current_time());
    }

    /** Runs `action`, keeping the panel open even if it loses the focus. */
    async holdOpen(action) {
        this.#holds++;
        try {
            return await action();
        } finally {
            this.#holds--;
        }
    }

    destroy() {
        this.#dismiss();
        this.#window?.disconnectObject(this);
        this.#setTarget(null);
        global.display.disconnectObject(this);
        global.workspace_manager.disconnectObject(this);
        global.stage.disconnectObject(this);
        Main.overview.disconnectObject(this);
    }

    /** Waits until a new window says what it is, which it does before mapping. */
    #watch(window) {
        const identify = () => {
            if (window.get_wm_class() !== APP_ID || window.get_title() !== TITLE)
                return;
            window.disconnectObject(this);
            this.#adopt(window);
        };
        window.connectObject(
            'notify::wm-class', identify,
            'notify::title', identify,
            'shown', () => window.disconnectObject(this),
            'unmanaged', () => window.disconnectObject(this), this);
        identify();
    }

    #adopt(window) {
        this.#window = window;
        const target = global.display.focus_window;
        this.#setTarget(target);
        this.#anchor = this.#caret.locate(target);
        this.#workArea = Main.layoutManager.getWorkAreaForMonitor(
            target?.get_monitor() ?? global.display.get_current_monitor());

        window.hide_from_window_list();
        window.stick();
        Main.wm.skipNextEffect(window.get_compositor_private());

        let placed = false;
        window.connectObject(
            'size-changed', () => {
                if (!placed)
                    placed = this.#place();
            },
            'shown', () => {
                if (!placed)
                    placed = this.#place();
                window.make_above();
                window.activate(global.get_current_time());
            },
            'unmanaging', () => {
                window.disconnectObject(this);
                Main.wm.skipNextEffect(window.get_compositor_private());
                this.#window = null;
                this.#closedAt = GLib.get_monotonic_time();
            }, this);
    }

    #setTarget(target) {
        this.#target?.disconnectObject(this);
        this.#target = target;
        this.#target?.connectObject('unmanaged', () => this.#setTarget(null), this);
    }

    /** Below the caret, above it if there is no room, else bottom right. */
    #place() {
        const {width, height} = this.#window.get_frame_rect();
        if (width === 0 || height === 0)
            return false;

        const area = this.#workArea;
        const right = area.x + area.width - width - EDGE_GAP;
        const bottom = area.y + area.height - height - EDGE_GAP;
        let [x, y] = [right, bottom];
        if (this.#anchor) {
            x = this.#anchor.x;
            y = this.#anchor.y + this.#anchor.height + CARET_GAP;
            if (y > bottom)
                y = this.#anchor.y - height - CARET_GAP;
        }
        const clamp = (value, min, max) => Math.max(min, Math.min(value, max));
        this.#window.move_frame(true,
            clamp(x, area.x + EDGE_GAP, right), clamp(y, area.y + EDGE_GAP, bottom));
        return true;
    }

    #dismissIfUnfocused() {
        // While it is being mapped the panel does not have the focus yet.
        if (this.#window?.get_compositor_private()?.visible && !this.#window.has_focus())
            this.#dismiss();
    }

    #isPressOutside(event) {
        const type = event.type();
        if (type !== Clutter.EventType.BUTTON_PRESS && type !== Clutter.EventType.TOUCH_BEGIN)
            return false;
        const actor = global.stage.get_event_actor(event);
        return !this.#window.get_compositor_private()?.contains(actor) &&
            !Main.layoutManager.keyboardBox.contains(actor);
    }

    #dismiss() {
        if (this.#window && this.#holds === 0)
            this.#onDismiss();
    }
}
