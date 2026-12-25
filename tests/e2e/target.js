// Stands in for the application the user works in: a window with a text field.
//
// Usage: gjs -m target.js NAME OUTPUT_FILE
//
// Writes the field's text to OUTPUT_FILE whenever it changes. The tests drive
// it through GActions on the bus name app.magpie.Test.NAME.
import Gdk from 'gi://Gdk?version=4.0';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Gtk from 'gi://Gtk?version=4.0';

const [name, outputPath] = ARGV;
const app = new Gtk.Application({application_id: `app.magpie.Test.${name}`});

app.connect('activate', () => {
    const view = new Gtk.TextView({top_margin: 20, left_margin: 20});
    view.buffer.connect('changed', () => {
        const text = view.buffer.get_text(...view.buffer.get_bounds(), true);
        GLib.file_set_contents(outputPath, text);
    });
    const window = new Gtk.ApplicationWindow({
        application: app, title: name, child: view, default_width: 500, default_height: 300,
    });

    const addAction = (actionName, type, handler) => {
        const action = new Gio.SimpleAction({
            name: actionName, parameter_type: type && new GLib.VariantType(type),
        });
        action.connect('activate', (_action, parameter) => handler(parameter?.deepUnpack()));
        app.add_action(action);
    };
    // Offers exactly the given formats, each as {MIME type: base64 data}.
    addAction('copy', 'a{ss}', formats => {
        const providers = Object.entries(formats).map(([mimeType, data]) =>
            Gdk.ContentProvider.new_for_bytes(mimeType, new GLib.Bytes(GLib.base64_decode(data))));
        window.get_clipboard().set_content(Gdk.ContentProvider.new_union(providers));
    });
    addAction('clear', null, () => view.buffer.set_text('', -1));
    addAction('quit', null, () => app.quit());

    window.present();
    view.grab_focus();
});
app.run([]);
