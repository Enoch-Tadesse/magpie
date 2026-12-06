// Enables or disables a GNOME Shell extension in the user's settings. Unlike
// `gnome-extensions enable`, this works before the running shell has noticed
// that the extension was installed.
//
// Usage: gjs -m set-extension.js enable|disable UUID
import Gio from 'gi://Gio';
import System from 'system';

const SCHEMA = 'org.gnome.shell';
const ENABLED = 'enabled-extensions';
const DISABLED = 'disabled-extensions';

const [action, uuid] = System.programArgs;
if (!['enable', 'disable'].includes(action) || !uuid) {
    printerr('Usage: gjs -m set-extension.js enable|disable UUID');
    System.exit(2);
}
// Gio.Settings aborts the process if the schema does not exist.
if (!Gio.SettingsSchemaSource.get_default()?.lookup(SCHEMA, true))
    System.exit(1);

const settings = new Gio.Settings({schema_id: SCHEMA});

/** Writes the list only if that changes it. */
function setListed(key, listed) {
    const uuids = settings.get_strv(key);
    if (uuids.includes(uuid) === listed)
        return;
    settings.set_strv(key, listed ? [...uuids, uuid] : uuids.filter(other => other !== uuid));
}

setListed(ENABLED, action === 'enable');
setListed(DISABLED, false);
Gio.Settings.sync();

if (action === 'enable' && settings.get_boolean('disable-user-extensions'))
    print('Note: extensions are turned off in GNOME. Turn them on in the Extensions app.');
