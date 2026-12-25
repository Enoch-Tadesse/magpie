/** Typed access to the Rust side. Nothing else calls `invoke` or `listen`. */
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export interface TextEntry {
  id: number;
  pinned: boolean;
  kind: "text";
  /** The beginning of the text; long entries are cut for display. */
  preview: string;
}

export interface ImageEntry {
  id: number;
  pinned: boolean;
  kind: "image";
  width: number;
  height: number;
}

export type Entry = TextEntry | ImageEntry;

export interface PanelState {
  historyEnabled: boolean;
  entries: Entry[];
}

export type Theme = "system" | "light" | "dark";

export interface Settings {
  historyEnabled: boolean;
  theme: Theme;
  skinTone: number;
}

export interface Appearance {
  dark: boolean;
  /** CSS colour, or null when the desktop does not define an accent. */
  accent: string | null;
}

export interface Shortcut {
  /** GTK accelerator such as `<Super>v`; null when the desktop owns it. */
  accelerator: string | null;
}

export const api = {
  panelState: () => invoke<PanelState>("panel_state"),
  pasteEntry: (id: number, plain = false) => invoke<void>("paste_entry", { id, plain }),
  setPinned: (id: number, pinned: boolean) => invoke<void>("set_pinned", { id, pinned }),
  removeEntry: (id: number) => invoke<void>("remove_entry", { id }),
  clearHistory: () => invoke<void>("clear_history"),
  hidePanel: () => invoke<void>("hide_panel"),
  startDrag: () => invoke<void>("start_drag"),
  insertText: (text: string) => invoke<void>("insert_text", { text }),
  recentSymbols: () => invoke<string[]>("recent_symbols"),
  openSettings: () => invoke<void>("open_settings"),
  showSettings: () => invoke<void>("show_settings"),
  settings: () => invoke<Settings>("settings"),
  updateSettings: (settings: Settings) => invoke<void>("update_settings", { settings }),
  appearance: () => invoke<Appearance>("appearance"),
  shortcut: () => invoke<Shortcut>("shortcut"),
  setShortcut: (accelerator: string) => invoke<void>("set_shortcut", { accelerator }),
  thumbnailUrl: (id: number) => `magpie-thumbnail://localhost/${id}`,
};

interface Events {
  "history-changed": PanelState;
  "panel-shown": null;
  "settings-changed": Settings;
  "appearance-changed": Appearance;
}

/** Subscribes to an event; returns the function that unsubscribes. */
export function onEvent<Name extends keyof Events>(
  name: Name,
  handler: (payload: Events[Name]) => void,
): () => void {
  const subscription = listen<Events[Name]>(name, (event) => handler(event.payload));
  return () => void subscription.then((unlisten) => unlisten());
}
