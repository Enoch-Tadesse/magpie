import Gio from 'gi://Gio';
import GioUnix from 'gi://GioUnix';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';

Gio._promisify(Gio.OutputStream.prototype, 'close_async');
Gio._promisify(Meta.Selection.prototype, 'transfer_async');

/** Offered by the daemon with everything it puts on the clipboard. */
const OWN_MARKER = 'application/x-cpy-selection';

/** Applications often announce one copy several times in quick succession. */
const SETTLE_MS = 50;
const TRANSFER_TIMEOUT_MS = 3000;

/** Sends everything that is copied to the daemon. */
export class ClipboardWatcher {
    #selection = global.display.get_selection();
    #daemon;
    #timers;
    #signalId;

    #read = null;
    #mimeTypes = [];
    #ownerVanished = false;
    #paused = false;

    constructor(daemon, timers) {
        this.#daemon = daemon;
        this.#timers = timers;
        this.#signalId = this.#selection.connect('owner-changed',
            (_selection, type, source) => {
                if (type === Meta.SelectionType.SELECTION_CLIPBOARD)
                    this.#onOwnerChanged(source);
            });
    }

    /** Whether the daemon owns the clipboard. */
    get holdsOwnSelection() {
        return this.#selection
            .get_mimetypes(Meta.SelectionType.SELECTION_CLIPBOARD)
            .includes(OWN_MARKER);
    }

    /** Runs `action` without recording the clipboard changes it causes. */
    async withoutRecording(action) {
        this.#paused = true;
        try {
            return await action();
        } finally {
            this.#paused = false;
        }
    }

    destroy() {
        this.#selection.disconnect(this.#signalId);
        this.#read?.cancellable.cancel();
    }

    #onOwnerChanged(source) {
        // When an owner exits, Mutter first reports no owner and then offers
        // its own plain-text copy of what was there.
        const isRestoredCopy = this.#ownerVanished && source instanceof Meta.SelectionSourceMemory;
        this.#ownerVanished = source === null;
        if (source === null || this.#paused)
            return;

        const available = source.get_mimetypes();
        if (isRestoredCopy) {
            // Unless the owner was gone before we got to read it, that copy is
            // old news. If it was, judge it by what the owner had offered: the
            // copy no longer tells that it is, say, a password.
            if (this.#read === null)
                return;
        } else {
            this.#mimeTypes = available;
        }

        this.#read?.cancellable.cancel();
        this.#read = null;
        if (available.includes(OWN_MARKER))
            return;

        const read = {cancellable: new Gio.Cancellable()};
        this.#read = read;
        this.#capture(this.#mimeTypes, available, read.cancellable)
            .catch(error => {
                if (!read.cancellable.is_cancelled())
                    console.warn(`Cpy: cannot record clipboard: ${error.message}`);
            })
            .finally(() => {
                if (this.#read === read)
                    this.#read = null;
            });
    }

    async #capture(offered, available, cancellable) {
        if (!await this.#timers.sleep(SETTLE_MS) || cancellable.is_cancelled())
            return;

        const {token, formats} = await this.#daemon.offer(offered);
        const streams = formats.map(({mimeType, fd}) =>
            [mimeType, new GioUnix.OutputStream({fd, close_fd: true})]);
        if (streams.length === 0)
            return;

        let timeoutId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, TRANSFER_TIMEOUT_MS, () => {
            timeoutId = 0;
            cancellable.cancel();
            return GLib.SOURCE_REMOVE;
        });
        try {
            // One at a time: some owners cannot serve requests in parallel.
            for (const [mimeType, stream] of streams) {
                if (available.includes(mimeType)) {
                    // Always read to the end; stopping early breaks the
                    // selection for whoever pastes it next.
                    // eslint-disable-next-line no-await-in-loop
                    await this.#selection.transfer_async(
                        Meta.SelectionType.SELECTION_CLIPBOARD, mimeType, -1, stream, cancellable);
                }
                // eslint-disable-next-line no-await-in-loop
                await stream.close_async(GLib.PRIORITY_DEFAULT, null);
            }
        } finally {
            if (timeoutId)
                GLib.source_remove(timeoutId);
            for (const [, stream] of streams) {
                if (!stream.is_closed())
                    stream.close_async(GLib.PRIORITY_DEFAULT, null).catch(() => {});
            }
        }
        await this.#daemon.commit(token);
    }
}
