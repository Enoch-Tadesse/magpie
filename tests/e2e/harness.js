// Building blocks for the end-to-end tests: remote control of the isolated
// GNOME Shell, a target application and a look into the recorded history.
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

Gio._promisify(Gio.DBusConnection.prototype, 'call');

const WORK = GLib.getenv('MAGPIE_WORK');
const HISTORY = `${WORK}/run/magpie/history`;
const PINNED = `${WORK}/data/magpie/pinned`;
const TIMEOUT_MS = 5000;
const KEY_HOLD_MS = 40;

/** Codes from linux/input-event-codes.h. */
export const Key = {
    ESC: 1, TAB: 15, ENTER: 28, CTRL: 29, M: 50, V: 47, X: 45, HOME: 102, UP: 103, LEFT: 105, RIGHT: 106,
    END: 107, DOWN: 108, DELETE: 111, SUPER: 125, SHIFT: 42,
};

export const sleep = ms => new Promise(resolve => {
    GLib.timeout_add(GLib.PRIORITY_DEFAULT, ms, () => {
        resolve();
        return GLib.SOURCE_REMOVE;
    });
});

/** Polls until `check` returns something truthy and returns that. */
export async function waitFor(description, check) {
    const deadline = GLib.get_monotonic_time() + TIMEOUT_MS * 1000;
    for (;;) {
        const result = await check();
        if (result)
            return result;
        if (GLib.get_monotonic_time() > deadline)
            throw new Error(`Timed out waiting until ${description}`);
        await sleep(25);
    }
}

export function assertEqual(actual, expected, what) {
    const [actualJson, expectedJson] = [actual, expected].map(value => JSON.stringify(value));
    if (actualJson !== expectedJson)
        throw new Error(`${what}: expected ${expectedJson}, got ${actualJson}`);
}

export async function call(name, path, iface, method, parameters = null) {
    const reply = await Gio.DBus.session.call(
        name, path, iface, method, parameters, null, Gio.DBusCallFlags.NONE, TIMEOUT_MS, null);
    return reply.recursiveUnpack();
}

export const shell = {
    /** Evaluates an expression inside GNOME Shell. */
    async eval(code) {
        const [success, result] = await call('org.gnome.Shell', '/org/gnome/Shell',
            'org.gnome.Shell', 'Eval', new GLib.Variant('(s)', [code]));
        if (!success)
            throw new Error(`Shell.Eval(${code}): ${result}`);
        return result === '' ? undefined : JSON.parse(result);
    },

    /** Presses keys together, holding them about as long as a person does. */
    async press(...codes) {
        for (const code of codes)
            // eslint-disable-next-line no-await-in-loop
            await this.eval(`testInput.keyDown(${code})`);
        await sleep(KEY_HOLD_MS);
        for (const code of codes.reverse())
            // eslint-disable-next-line no-await-in-loop
            await this.eval(`testInput.keyUp(${code})`);
        await sleep(KEY_HOLD_MS);
    },

    focusedWindow() {
        return this.eval('global.display.focus_window?.get_title() ?? null');
    },

    async activate(title) {
        await this.eval(`global.display.list_all_windows()
            .find(w => w.get_title() === '${title}').activate(global.get_current_time())`);
        await waitFor(`${title} has the focus`, async () => await this.focusedWindow() === title);
        await sleep(100);
    },

    clipboardTypes() {
        return this.eval('global.display.get_selection().get_mimetypes(1)');
    },

    async screenshot(name) {
        const directory = GLib.getenv('MAGPIE_SCREENSHOTS');
        if (!directory)
            return;
        await this.eval(`new Promise(resolve => {
            const {Gio, Shell} = imports.gi;
            const stream = Gio.File.new_for_path('${directory}/${name}.png')
                .replace(null, false, Gio.FileCreateFlags.NONE, null);
            new Shell.Screenshot().screenshot(false, stream, () => {
                stream.close(null);
                resolve(true);
            });
        })`);
    },
};

export const panel = {
    /** The panel's window as {x, y, width, height, focused}, or null. */
    window() {
        return shell.eval(`(() => {
            const window = global.display.list_all_windows()
                .find(w => w.get_title() === 'Magpie Clipboard');
            if (!window?.get_compositor_private()?.visible)
                return null;
            const {x, y, width, height} = window.get_frame_rect();
            return {x, y, width, height, focused: window.has_focus()};
        })()`);
    },

    waitUntilOpen: () => waitFor('the panel is open',
        async () => {
            const window = await panel.window();
            return window?.focused ? window : null;
        }),

    waitUntilClosed: () => waitFor('the panel is closed', async () => !await panel.window()),

    async open() {
        await shell.press(Key.SUPER, Key.V);
        const window = await this.waitUntilOpen();
        await sleep(250);
        return window;
    },

    async close() {
        if (await this.window())
            await shell.press(Key.ESC);
        await this.waitUntilClosed();
    },
};

/** Recorded entries, newest first. */
export function entries() {
    return [HISTORY, PINNED].flatMap(listEntries).sort((a, b) => b.copied_at - a.copied_at);
}

function listEntries(path) {
    const names = [];
    try {
        const children = Gio.File.new_for_path(path).enumerate_children(
            'standard::name', Gio.FileQueryInfoFlags.NONE, null);
        for (const info of children)
            names.push(info.get_name());
    } catch {
        return [];
    }
    return names.filter(name => /^\d+$/.test(name)).map(name => {
        const [, json] = GLib.file_get_contents(`${path}/${name}/entry.json`);
        return JSON.parse(new TextDecoder().decode(json));
    });
}

export const texts = () => entries().map(({payload}) => payload.text?.text ?? '<image>');

/** An application window with a text field. */
export class Target {
    #name;
    #output;
    #process;

    constructor(name, environment = {}) {
        this.#name = name;
        this.#output = `${WORK}/${name}.txt`;
        const launcher = new Gio.SubprocessLauncher({flags: Gio.SubprocessFlags.STDERR_SILENCE});
        for (const [variable, value] of Object.entries(environment))
            launcher.setenv(variable, value, true);
        const script = GLib.build_filenamev(
            [GLib.path_get_dirname(import.meta.url.replace('file://', '')), 'target.js']);
        this.#process = launcher.spawnv(['gjs', '-m', script, name, this.#output]);
    }

    async ready() {
        await waitFor(`${this.#name} has the focus`,
            async () => await shell.focusedWindow() === this.#name);
        await sleep(300);
    }

    get text() {
        try {
            return new TextDecoder().decode(GLib.file_get_contents(this.#output)[1]);
        } catch {
            return '';
        }
    }

    async waitForText(expected) {
        try {
            await waitFor('the text arrives', () => this.text === expected);
        } catch {
            assertEqual(this.text, expected, `text in ${this.#name}`);
        }
    }

    /**
     * Copies `formats`, an object of MIME types and their contents. The window
     * must have the focus.
     */
    async copy(formats) {
        // Mutter only lets a window copy in response to input.
        await shell.press(Key.SHIFT);
        const encode = data =>
            GLib.base64_encode(typeof data === 'string' ? new TextEncoder().encode(data) : data);
        const encoded = Object.fromEntries(
            Object.entries(formats).map(([type, data]) => [type, encode(data)]));
        await this.#activate('copy', [new GLib.Variant('a{ss}', encoded)]);
    }

    /** Copies plain text and waits until it is recorded. */
    async copyText(text) {
        await this.copy({'text/plain;charset=utf-8': text});
        await waitFor(`"${text}" is recorded`, () => texts()[0] === text);
    }

    async clear() {
        await this.#activate('clear', []);
        await this.waitForText('');
    }

    quit() {
        return this.#activate('quit', []);
    }

    kill() {
        this.#process.force_exit();
    }

    async #activate(action, parameters) {
        await call(`app.magpie.Test.${this.#name}`, `/app/magpie/Test/${this.#name}`,
            'org.gtk.Actions', 'Activate',
            new GLib.Variant('(sava{sv})', [action, parameters, {}]));
        await sleep(50);
    }
}
