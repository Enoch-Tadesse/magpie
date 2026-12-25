import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';

import {CaretTracker} from './lib/caret.js';
import {ClipboardWatcher} from './lib/clipboardWatcher.js';
import {Daemon} from './lib/daemon.js';
import {PanelWindow} from './lib/panelWindow.js';
import {Service} from './lib/service.js';
import {Shortcut} from './lib/shortcut.js';
import {Typist} from './lib/typist.js';
import {Timers} from './lib/util.js';

/** How long after the panel closes the daemon may still paste. */
const PASTE_WINDOW_MS = 2000;

export default class MagpieExtension extends Extension {
    enable() {
        this._insertions = Promise.resolve();
        this._timers = new Timers();
        this._daemon = new Daemon();
        this._watcher = new ClipboardWatcher(this._daemon, this._timers);
        this._typist = new Typist(this._timers, this._watcher);
        this._caret = new CaretTracker();
        this._panel = new PanelWindow(this._caret, () => this._tell(this._daemon.dismiss()));
        this._shortcut = new Shortcut(this.getSettings(), () => this._tell(this._daemon.toggle()));
        this._service = new Service({
            shortcut: this._shortcut,
            paste: () => this._paste(),
            insertText: text => this._insertText(text),
        });
    }

    disable() {
        this._service.destroy();
        this._shortcut.destroy();
        this._panel.destroy();
        this._caret.destroy();
        this._typist.destroy();
        this._watcher.destroy();
        this._timers.cancelAll();
        this._daemon.destroy();
        this._service = this._shortcut = this._panel = this._caret = null;
        this._typist = this._watcher = this._timers = this._daemon = null;
    }

    /** Called when an entry was chosen, just before or after the panel closes. */
    async _paste() {
        const {_panel: panel, _timers: timers, _typist: typist, _watcher: watcher} = this;
        const closed = await timers.until(() => !panel.isOpen, PASTE_WINDOW_MS);
        if (!closed || !panel.closedWithin(PASTE_WINDOW_MS))
            throw new Error('The panel was not open');
        // Never paste something other than what was chosen.
        if (await timers.until(() => watcher.holdsOwnSelection, PASTE_WINDOW_MS))
            await typist.paste(panel.target);
    }

    /** Each insertion moves the focus back and forth, so they take turns. */
    _insertText(text) {
        const {_panel: panel, _typist: typist} = this;
        const insertion = this._insertions.then(async () => {
            if (!panel.isOpen)
                throw new Error('The panel is not open');
            await panel.holdOpen(async () => {
                await typist.insert(panel.target, text);
                panel.focus();
            });
        });
        this._insertions = insertion.catch(() => {});
        return insertion;
    }

    async _tell(call) {
        try {
            await call;
        } catch (error) {
            console.warn(`Magpie: the daemon did not answer: ${error.message}`);
        }
    }
}
