import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

const BUS_NAME = 'app.magpie.Shell';
const DAEMON_NAME = 'app.magpie.Magpie';
const OBJECT_PATH = '/app/magpie/Shell';

/** Raised whenever this interface or the daemon's changes incompatibly. */
const PROTOCOL_VERSION = 1;

const INTERFACE = `
<node>
  <interface name="app.magpie.Shell1">
    <property name="ProtocolVersion" type="u" access="read"/>
    <property name="Shortcut" type="s" access="read"/>
    <method name="SetShortcut"><arg name="accelerator" type="s" direction="in"/></method>
    <method name="Paste"/>
    <method name="InsertText"><arg name="text" type="s" direction="in"/></method>
  </interface>
</node>`;

/** What the extension does for the daemon. Other callers are turned away. */
export class Service {
    #actions;
    #object;
    #nameId;

    /**
     * @param {object} actions - what the methods do
     * @param {Shortcut} actions.shortcut - the panel's shortcut
     * @param {Function} actions.paste - pastes into the target window
     * @param {Function} actions.insertText - types into the target window
     */
    constructor(actions) {
        this.#actions = actions;
        this.#object = Gio.DBusExportedObject.wrapJSObject(INTERFACE, this);
        this.#object.export(Gio.DBus.session, OBJECT_PATH);
        this.#nameId = Gio.bus_own_name_on_connection(
            Gio.DBus.session, BUS_NAME, Gio.BusNameOwnerFlags.NONE, null, null);
    }

    get ProtocolVersion() {
        return PROTOCOL_VERSION;
    }

    get Shortcut() {
        return this.#actions.shortcut.accelerator;
    }

    SetShortcutAsync([accelerator], invocation) {
        this.#answer(invocation, () => {
            this.#actions.shortcut.accelerator = accelerator;
        });
    }

    PasteAsync(_parameters, invocation) {
        this.#answer(invocation, () => this.#actions.paste());
    }

    InsertTextAsync([text], invocation) {
        this.#answer(invocation, () => this.#actions.insertText(text));
    }

    destroy() {
        Gio.bus_unown_name(this.#nameId);
        this.#object.unexport();
    }

    async #answer(invocation, action) {
        try {
            if (!await isDaemon(invocation.get_sender()))
                throw new Error('Only the Magpie daemon may call this');
            await action();
            invocation.return_value(null);
        } catch (error) {
            invocation.return_dbus_error('app.magpie.Shell1.Error', error.message);
        }
    }
}

async function isDaemon(sender) {
    const reply = await Gio.DBus.session.call(
        'org.freedesktop.DBus', '/org/freedesktop/DBus', 'org.freedesktop.DBus', 'GetNameOwner',
        new GLib.Variant('(s)', [DAEMON_NAME]), null, Gio.DBusCallFlags.NONE, -1, null);
    return reply.deepUnpack()[0] === sender;
}
