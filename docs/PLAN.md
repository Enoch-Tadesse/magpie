# Magpie: implementation plan

Goal: a Linux clipboard history that looks and behaves like the Windows 11
<kbd>Win</kbd>+<kbd>V</kbd> panel, with a configurable shortcut.

## Constraints

- Primary target: GNOME 50 on Wayland (Ubuntu 26.04). Mutter gives ordinary
  clients no background clipboard access, global shortcut, window placement or
  input injection, so a small GNOME Shell extension has to supply those.
- Other desktops (KDE, wlroots, X11) must be able to reuse everything except
  that extension.

## Architecture

    GNOME Shell extension (GJS)            magpie daemon (Rust, Tauri 2)
    ---------------------------            ------------------------------
    clipboard watcher   -- Offer() ----->  picks formats, returns pipes
                        -- Commit() ---->  filter, dedupe, history store
    global shortcut     -- Toggle() ---->  popup window (React + shadcn/ui)
    popup placement                        settings window
    dismissal           -- Dismiss() --->
    key injection       <-- Paste() -----  owns the clipboard on selection
    emoji insertion     <-- InsertText()

The daemon is `app.magpie.Magpie` on the session bus, the extension `app.magpie.Shell`.
History contents are never readable over D-Bus.

## Design decisions

An earlier draft was reviewed against Windows documentation and tested in an
isolated GNOME Shell 50. What that changed, and why:

- **Clipboard data travels through pipes**, not D-Bus arrays. Reading with a
  size cap truncates silently and breaks later pastes from the same source, so
  the extension always transfers everything and the daemon drains the excess.
  Reads carry a timeout, because a hung clipboard owner never answers.
- **Sensitive copies are never transferred.** The daemon rejects them from the
  list of MIME types alone.
- **The daemon sets the clipboard before hiding the popup.** Mutter ignores
  clipboard changes from unfocused clients. The selection carries a private
  marker type: the extension skips it when recording, so pasting does not
  reorder the history, and waits for it before sending Ctrl+V.
- **Ctrl+V is sent by keysym on Latin layouts and by key code on others.**
  Neither works everywhere. Terminals get Ctrl+Shift+V.
- **The extension decides when the popup is dismissed.** The client loses
  keyboard focus while being dragged and while an emoji is inserted.
- **Super+V is taken over at runtime only.** GNOME's own settings are never
  written, so a crash or uninstall cannot leave them changed.
- **`Paste` and `InsertText` only work for a moment after the popup was open**,
  so other programs cannot use the extension to type.
- **Storage** is one directory per entry. Unpinned entries live in
  `$XDG_RUNTIME_DIR` (memory-backed, gone at logout, never on disk); pinned
  ones in `$XDG_DATA_HOME`.
- **Placement** is just below the text caret when the input method reports one,
  else the bottom right of the work area.

### Other desktops

Without the extension the daemon's `platform` module does the work itself:

| | Wayland | X11 |
|---|---|---|
| Clipboard | `ext-data-control-v1`, else `wlr-data-control-unstable-v1` | XFIXES |
| Ctrl+V | `zwp_virtual_keyboard_v1` (not on KDE Plasma) | XTEST |
| Placement | up to the compositor | bottom right of the monitor in use |

- Where no key can be pressed, the chosen entry stays on the clipboard for the
  user to paste.
- Emoji are pasted as well: this replaces the clipboard and closes the panel.
- The panel closes when it loses the focus, except while it is dragged. X11
  takes the focus away as soon as the shortcut is pressed, so a `toggle` just
  after that does not open the panel again.
- The user binds the shortcut to `magpie toggle` in the desktop's settings, and
  the daemon has to be started at login.

## Behaviour to match

| Windows 11 | Magpie |
|---|---|
| 25 entries, oldest unpinned dropped first | same |
| Text, HTML and images; files not recorded | same |
| 4 MB per item | 4 MB text; 32 MB images, so 4K screenshots fit |
| Copying a duplicate moves it to the top | same, if every format matches |
| Pinned entries keep their place in the list | same |
| Click or Enter pastes into the focused app and closes | same |
| Pasted entry becomes the current clipboard but keeps its place | same |
| Pin; pinned entries survive Clear all and restart | same |
| "..." reveals "Paste as text" and "Delete" on the card | same |
| Clear all | same |
| Arrows, Enter, Delete, Esc, Tab | same |
| Click outside closes; title bar drags | same |
| Empty state and "history is off" state with Turn on | same |
| Password managers can opt out | `x-kde-passwordManagerHint` |
| Recent, emoji, kaomoji and symbol tabs beside the clipboard tab | same |
| Inserting an emoji keeps the panel open and the clipboard intact | same |
| GIF tab | omitted: needs a third-party online service and key |
| Light/dark theme and accent colour | from the desktop portal |

The behaviour is the specification; the look is a modern design of its own, not
a pixel copy.

## Stages (one commit each)

1. Project scaffold, tooling, build scripts
2. History core: model, store, retention rules, with unit tests
3. Daemon: D-Bus service, clipboard ownership, popup lifecycle
4. GNOME extension: watcher, shortcut, placement, paste
5. Clipboard panel UI
6. Emoji, kaomoji and symbols tabs
7. Settings window with shortcut recorder
8. End-to-end tests in a headless GNOME session
9. Backends for other desktops (data-control Wayland, X11)
10. Installer, packaging metadata, documentation
