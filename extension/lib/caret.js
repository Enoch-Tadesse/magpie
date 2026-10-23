import Mtk from 'gi://Mtk';

import {getIBusManager} from 'resource:///org/gnome/shell/misc/ibusManager.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

/** Some applications report their whole text area instead of the caret. */
const MAX_CARET_HEIGHT = 64;

/** Remembers where the text caret of the focused window is. */
export class CaretTracker {
    #ibusManager = getIBusManager();
    #rect = null;
    #window = null;

    constructor() {
        // Wayland clients.
        Main.inputMethod.connectObject('cursor-location-changed', (_method, rect) =>
            this.#update(rect.get_x(), rect.get_y(), rect.get_width(), rect.get_height()), this);
        // X11 clients.
        this.#ibusManager.connectObject('set-cursor-location', (_manager, rect) => {
            if (!Main.inputMethod.currentFocus)
                this.#update(rect.x, rect.y, rect.width, rect.height);
        }, this);
    }

    /**
     * The caret in `window`, in stage coordinates, or null if unknown.
     *
     * @param {Meta.Window} window - the focused window
     * @returns {Mtk.Rectangle|null}
     */
    locate(window) {
        if (!window || window !== this.#window)
            return null;
        const [visible] = window.get_frame_rect().intersect(this.#rect);
        return visible ? this.#rect : null;
    }

    destroy() {
        Main.inputMethod.disconnectObject(this);
        this.#ibusManager.disconnectObject(this);
        this.#window = null;
    }

    #update(x, y, width, height) {
        this.#window = global.display.focus_window;
        this.#rect = new Mtk.Rectangle({
            x: Math.round(x),
            y: Math.round(y),
            width: Math.max(1, Math.round(width)),
            height: Math.min(MAX_CARET_HEIGHT, Math.max(1, Math.round(height))),
        });
    }
}
