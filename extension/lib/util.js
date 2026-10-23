import GLib from 'gi://GLib';

const POLL_INTERVAL_MS = 10;

/**
 * Timers and waits that end together when the extension is disabled.
 */
export class Timers {
    #sources = new Map();

    /** Resolves to true after `ms`, or to false if cancelled first. */
    sleep(ms) {
        return new Promise(resolve => {
            const id = GLib.timeout_add(GLib.PRIORITY_DEFAULT, ms, () => {
                this.#sources.delete(id);
                resolve(true);
                return GLib.SOURCE_REMOVE;
            });
            this.#sources.set(id, resolve);
        });
    }

    /** Waits for `condition`; resolves to whether it became true in time. */
    async until(condition, timeoutMs) {
        const deadline = GLib.get_monotonic_time() + timeoutMs * 1000;
        while (!condition()) {
            if (GLib.get_monotonic_time() > deadline || !await this.sleep(POLL_INTERVAL_MS))
                return false;
        }
        return true;
    }

    cancelAll() {
        for (const [id, resolve] of this.#sources) {
            GLib.source_remove(id);
            resolve(false);
        }
        this.#sources.clear();
    }
}
