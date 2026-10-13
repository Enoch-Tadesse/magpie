# Cpy: implementation plan

Goal: a Linux clipboard history that looks and behaves like the Windows 11
<kbd>Win</kbd>+<kbd>V</kbd> panel, with a configurable shortcut.

## Constraints

- Primary target: GNOME 50 on Wayland (Ubuntu 26.04). Mutter gives ordinary
  clients no background clipboard access, global shortcut, window placement or
  input injection, so a small GNOME Shell extension has to supply those.
- Other desktops (KDE, wlroots, X11) must be able to reuse everything except
  that extension.

## Architecture

    GNOME Shell extension (GJS)            cpy daemon (Rust, Tauri 2)
    ---------------------------            ------------------------------
    clipboard watcher     -- Ingest() -->  filter, dedupe, history store
    global shortcut       -- Toggle() -->  popup window (React + shadcn/ui)
    popup placement                        settings window
    Ctrl+V injection      <-- Paste() ---  owns the clipboard on selection

- **D-Bus contract.** Daemon: `app.cpy.Cpy` (`Toggle`, `Ingest`,
  `OpenSettings`), D-Bus activated. Extension: `app.cpy.Shell` (`Paste`,
  `InsertText`, `Shortcut`), which only answers the owner of `app.cpy.Cpy`.
  History contents are never readable over D-Bus.
- **Setting the clipboard.** The daemon does it through GTK while the popup has
  focus, so it can offer several formats at once (HTML and plain text).
- **Pasting.** Hide popup, wait until the previous window has focus again, then
  send Ctrl+V (Ctrl+Shift+V for terminals).
- **Placement.** At the text caret when the input method reports one, else at
  the pointer; clamped to the monitor's work area.
- **Storage.** One directory per entry. Unpinned entries live in
  `$XDG_RUNTIME_DIR` (memory-backed, gone at logout, never on disk); pinned
  ones in `$XDG_DATA_HOME`. This gives the Windows restart semantics for free.

## Behaviour to match

| Windows 11 | Cpy |
|---|---|
| 25 entries, oldest unpinned dropped first | same |
| Text, HTML and images; files not recorded | same |
| Item size limit | 4 MB text, 32 MB image |
| Copying a duplicate moves it to the top | same |
| Click or Enter pastes into the focused app and closes | same |
| Pasted entry becomes the current clipboard | same |
| Pin; pinned entries survive Clear all and restart | same |
| "..." menu: paste as text, delete | same |
| Clear all | same |
| Arrows, Enter, Delete, Esc, Tab | same |
| Click outside closes; title bar drags | same |
| Empty state and "history is off" state with Turn on | same |
| Password managers can opt out | `x-kde-passwordManagerHint` |
| Emoji, kaomoji and symbol tabs beside the clipboard tab | same |
| GIF tab | omitted: needs a third-party online service and key |
| Light/dark theme and accent colour | from the desktop portal |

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
