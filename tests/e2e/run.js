// End-to-end tests. Run with `make e2e`, or a subset with `make e2e ONLY=paste`.
//
// Usage: run.js [--shard=INDEX/COUNT] [PART_OF_A_TEST_NAME]
import GLib from 'gi://GLib';
import System from 'system';

import {
    Key, Target, assertEqual, call, entries, panel, shell, sleep, texts, waitFor,
} from './harness.js';

const PNG = GLib.base64_decode(
    'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==');
const TEXT = 'text/plain;charset=utf-8';

const target = new Target('Editor');

const tests = {
    async 'records copied text, newest first'() {
        await target.copyText('first');
        await target.copyText('second');
        assertEqual(texts().slice(0, 2), ['second', 'first'], 'history');
    },

    async 'opens below the text caret and out of window lists'() {
        const window = await panel.open();
        const frame = await shell.eval(`(() => {
            const {x, y, height} = global.display.list_all_windows()
                .find(w => w.get_title() === 'Editor').get_frame_rect();
            return {x, y, bottom: y + height};
        })()`);
        await shell.screenshot('panel');
        const nearCaret = window.x > frame.x && window.x < frame.x + 60 && window.y > frame.y;
        assertEqual(nearCaret, true, `panel ${JSON.stringify(window)} near ${JSON.stringify(frame)}`);
        const listed = await shell.eval(
            `global.display.get_tab_list(0, null).map(w => w.get_title())`);
        assertEqual(listed.includes('Magpie Clipboard'), false, 'panel in Alt+Tab');
    },

    async 'Escape and the shortcut both close it'() {
        await panel.open();
        await shell.press(Key.ESC);
        await panel.waitUntilClosed();
        await panel.open();
        await shell.press(Key.SUPER, Key.V);
        await panel.waitUntilClosed();
        assertEqual(await shell.focusedWindow(), 'Editor', 'focused window');
    },

    async 'Enter pastes the newest entry'() {
        await target.copyText('newest');
        await panel.open();
        await shell.press(Key.ENTER);
        await panel.waitUntilClosed();
        await target.waitForText('newest');
    },

    async 'pasting an older entry leaves the order alone'() {
        await target.copyText('older');
        await target.copyText('newer');
        const before = texts();
        await panel.open();
        await shell.press(Key.DOWN);
        await shell.press(Key.ENTER);
        await target.waitForText('older');
        await sleep(300);
        assertEqual(texts(), before, 'history');
        // It is now what Ctrl+V pastes.
        await shell.press(Key.CTRL, Key.V);
        await target.waitForText('olderolder');
    },

    async 'clicking an entry pastes it'() {
        await target.copyText('clicked');
        const {x, y} = await panel.open();
        await shell.eval(`testInput.click(${x + 120}, ${y + 130})`);
        await target.waitForText('clicked');
    },

    async 'copying something again moves it to the top'() {
        await target.copyText('again');
        await target.copyText('other');
        const count = entries().length;
        await target.copyText('again');
        assertEqual(entries().length, count, 'number of entries');
    },

    async '"Paste as text" drops the formatting'() {
        await target.copy({'text/html': '<b>rich</b>', [TEXT]: 'rich'});
        await waitFor('it is recorded', () => entries()[0].payload.text?.has_html);
        await panel.open();
        await shell.press(Key.ENTER);
        await target.waitForText('rich');
        assertEqual((await shell.clipboardTypes()).includes('text/html'), true, 'HTML offered');

        await target.clear();
        await panel.open();
        await shell.press(Key.TAB); // "See more"
        await shell.press(Key.ENTER);
        await sleep(200);
        await shell.screenshot('actions');
        await shell.press(Key.ENTER); // "Paste as text" has the focus
        await target.waitForText('rich');
        assertEqual((await shell.clipboardTypes()).includes('text/html'), false, 'HTML offered');
    },

    async 'records images and puts them back'() {
        await target.copy({'image/png': PNG});
        await waitFor('it is recorded', () => entries()[0].payload.image);
        await panel.open();
        await shell.screenshot('image');
        await shell.press(Key.ENTER);
        await panel.waitUntilClosed();
        assertEqual((await shell.clipboardTypes()).includes('image/png'), true, 'image offered');
    },

    async 'does not record passwords or files'() {
        const before = texts();
        await target.copy({[TEXT]: 'hunter2', 'x-kde-passwordManagerHint': 'secret'});
        await sleep(300);
        await target.copy({[TEXT]: '/etc/hosts', 'text/uri-list': 'file:///etc/hosts\r\n'});
        await sleep(300);
        assertEqual(texts(), before, 'history');
    },

    async 'does not record a password when the password manager quits'() {
        const before = texts();
        const manager = new Target('Secrets');
        await manager.ready();
        await manager.copy({[TEXT]: 'hunter3', 'x-kde-passwordManagerHint': 'secret'});
        await manager.quit();
        await target.ready();
        await sleep(300);
        assertEqual(texts(), before, 'history');
    },

    async 'does not duplicate rich text when its application quits'() {
        const other = new Target('Writer');
        await other.ready();
        await other.copy({'text/html': '<i>kept</i>', [TEXT]: 'kept'});
        await waitFor('it is recorded', () => texts()[0] === 'kept');
        const count = entries().length;
        await other.quit();
        await target.ready();
        await sleep(300);
        assertEqual(entries().length, count, 'number of entries');
    },

    async 'handles large copies'() {
        const text = 'x'.repeat(3 * 1024 * 1024);
        await target.copy({[TEXT]: text});
        await waitFor('it is recorded', () => texts()[0].length === text.length);
        const count = entries().length;
        await target.copy({[TEXT]: `${text}${text}`});
        await sleep(1000);
        assertEqual(entries().length, count, 'number of entries after an oversized copy');
    },

    async 'Delete removes an entry and keeps the panel open'() {
        await target.copyText('delete me');
        await panel.open();
        await shell.press(Key.DELETE);
        await waitFor('it is gone', () => !texts().includes('delete me'));
        assertEqual((await panel.window())?.focused, true, 'panel is open');
    },

    async 'pinned entries survive "Clear all" and stay in place'() {
        await target.copyText('pinned');
        await target.copyText('unpinned');
        await panel.open();
        await shell.press(Key.DOWN);
        await shell.press(Key.TAB); // "See more"
        await shell.press(Key.TAB); // "Pin item"
        await shell.press(Key.ENTER);
        await waitFor('it is pinned', () => entries()[1].pinned);
        await shell.screenshot('pinned');
        for (let i = 0; i < 3; i++)
            // eslint-disable-next-line no-await-in-loop
            await shell.press(Key.SHIFT, Key.TAB); // Shift+Tab back to "Clear all"
        await shell.press(Key.ENTER);
        await waitFor('history is cleared', () => entries().length === 1);
        assertEqual(texts(), ['pinned'], 'history');
    },

    async 'clicking elsewhere closes it'() {
        await panel.open();
        await shell.eval('testInput.click(1270, 60)');
        await panel.waitUntilClosed();
        await shell.activate('Editor');
    },

    async 'can be dragged without closing'() {
        const {x, y} = await panel.open();
        await shell.eval(`testInput.move(${x + 190}, ${y + 24})`);
        await shell.eval('testInput.press()');
        await sleep(100);
        for (const step of [10, 40, 80]) {
            // eslint-disable-next-line no-await-in-loop
            await shell.eval(`testInput.move(${x + 190 + step}, ${y + 24 + step})`);
            // eslint-disable-next-line no-await-in-loop
            await sleep(60);
        }
        await shell.eval('testInput.release()');
        await sleep(200);
        const moved = await panel.window();
        assertEqual(moved && [moved.x - x > 40, moved.y - y > 40], [true, true], 'moved');
    },

    async 'the settings replace the panel'() {
        const visible = title => shell.eval(`global.display.list_all_windows().some(
            w => w.get_title() === '${title}' && w.get_compositor_private()?.visible)`);
        const {x, y} = await panel.open();
        await shell.eval(`testInput.click(${x + 323}, ${y + 45})`);
        await waitFor('the settings are open', () => visible('Magpie Settings'));
        await panel.waitUntilClosed();
        await waitFor('they have the focus',
            async () => await shell.focusedWindow() === 'Magpie Settings');
        await shell.eval(`global.display.focus_window.delete(global.get_current_time())`);
        await waitFor('they are closed', async () => !await visible('Magpie Settings'));
        await shell.activate('Editor');
    },

    async 'inserting symbols keeps the panel open and the clipboard intact'() {
        await target.copyText('untouched');
        await panel.open();
        await openSymbols();
        await shell.press(Key.ENTER);
        await target.waitForText('–');
        await panel.waitUntilOpen();
        await shell.press(Key.ENTER);
        await target.waitForText('––');
        await panel.waitUntilOpen();
        assertEqual(texts()[0], 'untouched', 'newest entry');
        await panel.close();
        await shell.press(Key.CTRL, Key.V);
        await target.waitForText('––untouched');
    },

    async 'pastes with a non-Latin keyboard layout'() {
        await target.copyText('layout');
        await shell.eval(`(() => {
            const settings = new imports.gi.Gio.Settings({
                schema_id: 'org.gnome.desktop.input-sources'});
            settings.set_value('sources',
                new imports.gi.GLib.Variant('a(ss)', [['xkb', 'ru'], ['xkb', 'us']]));
        })()`);
        await sleep(500);
        await panel.open();
        await shell.press(Key.ENTER);
        await target.waitForText('layout');
        await shell.eval(`new imports.gi.Gio.Settings({
            schema_id: 'org.gnome.desktop.input-sources'}).reset('sources')`);
        await sleep(300);
    },

    async 'pastes and inserts into X11 applications'() {
        await target.copyText('for x11');
        const x11 = new Target('Legacy', {GDK_BACKEND: 'x11', ...await xEnvironment()});
        await x11.ready();
        await panel.open();
        await shell.press(Key.ENTER);
        await x11.waitForText('for x11');
        await x11.clear();
        await panel.open();
        await openSymbols();
        await shell.press(Key.ENTER);
        await x11.waitForText('–');
        await panel.waitUntilOpen();
        await shell.press(Key.ENTER);
        await x11.waitForText('––');
        await panel.waitUntilOpen();
        await panel.close();
        await sleep(300);
        await shell.press(Key.CTRL, Key.V);
        await x11.waitForText('––for x11');
        await x11.quit();
        await target.ready();
    },

    async 'gives Super+V back to GNOME when disabled'() {
        const trayOpen = () => shell.eval('Main.panel.statusArea.dateMenu.menu.isOpen');
        await shell.press(Key.SUPER, Key.M);
        assertEqual(await trayOpen(), true, 'Super+M opens the notification list');
        await shell.press(Key.ESC);
        await waitFor('it is closed', async () => !await trayOpen());

        await shell.eval(`Main.extensionManager.disableExtension('magpie@magpie.app')`);
        await sleep(300);
        await shell.press(Key.SUPER, Key.V);
        assertEqual(await trayOpen(), true, 'Super+V opens the notification list');
        await shell.press(Key.ESC);
        await waitFor('it is closed', async () => !await trayOpen());

        await shell.eval(`Main.extensionManager.enableExtension('magpie@magpie.app')`);
        // GNOME also restarts other extensions, which may take the focus.
        await sleep(1000);
        await shell.activate('Editor');
        await panel.open();
    },

    async 'other programs cannot make it type'() {
        const attempt = method => call(
            'app.magpie.Shell', '/app/magpie/Shell', 'app.magpie.Shell1', method).catch(() => 'refused');
        assertEqual(await attempt('Paste'), 'refused', 'Paste');
    },

    async 'recovers when the daemon crashes'() {
        await target.copyText('before the crash');
        const [pid] = await call('org.freedesktop.DBus', '/org/freedesktop/DBus',
            'org.freedesktop.DBus', 'GetConnectionUnixProcessID',
            new GLib.Variant('(s)', ['app.magpie.Magpie']));
        GLib.spawn_command_line_sync(`kill -9 ${pid}`);
        await sleep(300);
        await target.copyText('after the crash');
        assertEqual(texts().slice(0, 2), ['after the crash', 'before the crash'], 'history');
    },
};

/** From the focused first entry, goes to the symbols tab and its first symbol. */
async function openSymbols() {
    await shell.press(Key.SHIFT, Key.TAB); // "Clear all"
    await shell.press(Key.SHIFT, Key.TAB); // Close
    await shell.press(Key.SHIFT, Key.TAB); // Settings
    await shell.press(Key.SHIFT, Key.TAB); // Tabs
    await shell.press(Key.LEFT);
    await shell.press(Key.ENTER); // Opens it and focuses its first symbol
    await sleep(300);
}

/** What a program needs to connect to the session's X server. */
const xEnvironment = () => shell.eval(`Object.fromEntries(['DISPLAY', 'XAUTHORITY'].map(
    variable => [variable, imports.gi.GLib.getenv(variable)]))`);

async function main() {
    const shard = ARGV.find(argument => argument.startsWith('--shard='));
    const [index, count] = shard?.slice('--shard='.length).split('/').map(Number) ?? [1, 1];
    const only = ARGV.find(argument => argument !== shard)?.toLowerCase();
    const selected = Object.entries(tests)
        .filter(([name]) => !only || name.toLowerCase().includes(only))
        .filter((_test, position) => position % count === index - 1);
    let failures = 0;
    await target.ready();
    for (const [name, test] of selected) {
        try {
            // Tests share one session, so they run one after the other.
            // eslint-disable-next-line no-await-in-loop
            await target.clear();
            // eslint-disable-next-line no-await-in-loop
            await test();
            print(`ok    ${name}`);
        } catch (error) {
            failures++;
            print(`FAIL  ${name}\n      ${error.message}`);
            // eslint-disable-next-line no-await-in-loop
            await shell.screenshot(`failure-${failures}`);
        }
        // eslint-disable-next-line no-await-in-loop
        await panel.close().catch(() => {});
    }
    target.kill();
    print(`${selected.length - failures} of ${selected.length} passed`);
    return failures === 0 ? 0 : 1;
}

const loop = new GLib.MainLoop(null, false);
let status = 1;
main()
    .then(result => (status = result), error => printerr(`${error.message}\n${error.stack}`))
    .finally(() => loop.quit());
loop.run();
System.exit(status);
