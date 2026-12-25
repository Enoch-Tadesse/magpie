import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

Gio._promisify(Gio.DBusConnection.prototype, 'call');
Gio._promisify(Gio.DBusConnection.prototype,
    'call_with_unix_fd_list', 'call_with_unix_fd_list_finish');

const BUS_NAME = 'app.magpie.Magpie';
const OBJECT_PATH = '/app/magpie/Magpie';
const INTERFACE = 'app.magpie.Magpie1';
const TIMEOUT_MS = 10_000;

/** Client for the Magpie daemon. The session bus starts it when needed. */
export class Daemon {
    #cancellable = new Gio.Cancellable();

    /** Shows the panel, or hides it if it is open. */
    toggle() {
        return this.#call('Toggle');
    }

    /** Hides the panel. */
    dismiss() {
        return this.#call('Dismiss');
    }

    /**
     * Announces a new clipboard selection.
     *
     * @param {string[]} mimeTypes - the formats it offers
     * @returns {Promise<{token: number, formats: {mimeType: string, fd: number}[]}>}
     *   the formats to transfer and where to; none if it should not be recorded
     */
    async offer(mimeTypes) {
        const [reply, fdList] = await Gio.DBus.session.call_with_unix_fd_list(
            BUS_NAME, OBJECT_PATH, INTERFACE, 'Offer',
            new GLib.Variant('(as)', [mimeTypes]),
            new GLib.VariantType('(ta(sh))'),
            Gio.DBusCallFlags.NONE, TIMEOUT_MS, null, this.#cancellable);
        const [token, formats] = reply.deepUnpack();
        // Not fdList.get(): that duplicates the descriptors and leaves the
        // originals open until garbage collection, so the daemon would keep
        // waiting for more data.
        const fds = fdList?.steal_fds() ?? [];
        return {token, formats: formats.map(([mimeType, index]) => ({mimeType, fd: fds[index]}))};
    }

    /** Reports that every format of an offer was transferred completely. */
    commit(token) {
        return this.#call('Commit', new GLib.Variant('(t)', [token]));
    }

    destroy() {
        this.#cancellable.cancel();
    }

    async #call(method, parameters = null) {
        await Gio.DBus.session.call(BUS_NAME, OBJECT_PATH, INTERFACE, method,
            parameters, null, Gio.DBusCallFlags.NONE, TIMEOUT_MS, this.#cancellable);
    }
}
