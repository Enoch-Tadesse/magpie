# Cpy

A clipboard history panel for GNOME that works like <kbd>Win</kbd>+<kbd>V</kbd>
in Windows 11. Press <kbd>Super</kbd>+<kbd>V</kbd>, pick something you copied
earlier, and it is pasted into the window you were using.

## Compared with Windows

The same:

- The last 25 items: text, formatted text and images. Copying something again
  moves it to the top.
- Pinned items survive "Clear all", logging out and restarting.
- "Paste as text" removes formatting.
- Emoji, kaomoji, symbols and recently used tabs. Inserting an emoji keeps the
  panel open and your clipboard unchanged.
- The rest of the history is cleared when you log out.

Different:

- There is no GIF tab, because it needs an online service.
- There is no cloud sync between devices.
- Text is limited to 4 MB as on Windows, but images may have up to 32 MB.
- The look is its own. It follows the desktop's light or dark style.

## Requirements

Cpy needs GNOME 50. It has been tested on GNOME 50 on Wayland (Ubuntu 26.04)
and nowhere else. GNOME does not let ordinary programs watch the clipboard,
set global shortcuts or paste into other windows, so a GNOME Shell extension
does that. Without the extension nothing is recorded; other desktops are not
supported yet.

## Install from source

You need Rust 1.88 or later, Node.js 20.19, 22.13 or 24, and these packages:

| Distribution | Command |
|---|---|
| Ubuntu | `sudo apt install build-essential pkg-config libgtk-3-dev libwebkit2gtk-4.1-dev libglib2.0-bin` |
| Fedora | `sudo dnf install gcc make pkgconf-pkg-config gtk3-devel webkit2gtk4.1-devel glib2` |
| Arch | `sudo pacman -S --needed base-devel gtk3 webkit2gtk-4.1 glib2` |

Then:

    make build
    make install

**Without root**, on Ubuntu or Debian: run `scripts/setup-sysroot.sh` instead of
installing the packages. It unpacks the WebKitGTK development files into
`.sysroot`, and `make build` finds them there. A compiler, `libgtk-3-dev` and
the WebKitGTK runtime library must already be installed.

`make install` installs for your user only and needs no root. **Log out and
back in once afterwards**, since GNOME on Wayland loads new extensions only at
login. To upgrade, run both commands again.

`make uninstall` removes everything except your pinned items and settings. To
delete those too, run `scripts/uninstall.sh --purge`.

`make package` builds a deb and an rpm in `target/release/bundle`. After
installing one, log out and in, then turn the extension on with
`gnome-extensions enable cpy@cpy.app`.

## Use

| Key | Action |
|---|---|
| <kbd>Super</kbd>+<kbd>V</kbd> | Open or close the panel |
| <kbd>Up</kbd> / <kbd>Down</kbd>, <kbd>Home</kbd> / <kbd>End</kbd> | Choose an item |
| <kbd>Enter</kbd> | Paste it |
| <kbd>Left</kbd> / <kbd>Right</kbd>, <kbd>Tab</kbd> | Reach the item's buttons |
| <kbd>Delete</kbd> | Delete the item |
| <kbd>Esc</kbd> | Close the panel |

Clicking an item pastes it. Clicking outside the panel closes it, and dragging
its top edge moves it. Terminals receive <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>V</kbd>.

**To change the shortcut**, open Cpy from the app grid (or the gear in the
panel), click the shortcut and press the new keys. GNOME uses
<kbd>Super</kbd>+<kbd>V</kbd> for its notification list; Cpy takes it over only
while the extension runs and does not change GNOME's settings.

The `cpy` command has `cpy toggle` to open the panel and `cpy settings`.

## Privacy

- Nothing leaves your machine. Cpy makes no network connections.
- Items that are not pinned are kept only in `$XDG_RUNTIME_DIR/cpy`, which is
  in memory and emptied at logout. Like all memory, it can be swapped to disk.
- Pinned items are stored unencrypted in `~/.local/share/cpy`.
- Copies that a password manager marks as secret (`x-kde-passwordManagerHint`)
  are never read. Password managers that do not set this mark are recorded like
  any other program.
- Other programs cannot read the history over D-Bus.

## How it works

- `extension/`: the GNOME Shell extension. It watches the clipboard, handles
  the shortcut, places the panel and sends the paste keystroke.
- `src-tauri/`: the `cpy` program. Its daemon (Rust, Tauri) stores the history
  and shows the windows. It starts at login, or when the extension calls it.
- `crates/cpy-core/`: the history's rules and storage, independent of any
  desktop.
- `src/`: the panel and the settings window (React).

The extension and the daemon talk over D-Bus. [docs/PLAN.md](docs/PLAN.md)
explains the design.

## Development

    make check             # everything below
    make check-frontend    # tsc, eslint, vitest
    make check-rust        # rustfmt, clippy, cargo test
    make check-extension   # eslint and the settings schema
    make check-scripts     # install scripts and desktop entries

After changing the extension, run `make install` and log out and in.

## Troubleshooting

**The shortcut does nothing.** Check the extension with
`gnome-extensions info cpy@cpy.app`; its state should be ACTIVE. If GNOME does
not know the extension, log out and in. Its errors are in
`journalctl --user -b -o cat /usr/bin/gnome-shell`.

**The panel does not open or loses items.** Read the daemon's messages with
`journalctl --user -b | grep -i cpy`. For more detail, end the running daemon
and start it in a terminal:

    pkill -xu "$USER" cpy
    CPY_LOG=debug ~/.local/bin/cpy daemon

## License

[MIT](LICENSE)
