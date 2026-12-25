/** In-memory stand-in for the Rust side, used by every test. */
import { act } from "@testing-library/react";
import { vi } from "vitest";

import type * as real from "../api";
import type { Appearance, Entry, PanelState, Settings } from "../api";

interface Events {
  "history-changed": PanelState;
  "panel-shown": null;
  "settings-changed": Settings;
  "appearance-changed": Appearance;
}
type Handler = (payload: never) => void;

const handlers = new Map<string, Set<Handler>>();
let entries: Entry[];
let settings: Settings;

export function resetBackend() {
  handlers.clear();
  entries = [];
  settings = { historyEnabled: true, theme: "system", skinTone: 0 };
}

export function givenEntries(...given: Entry[]) {
  entries = given;
}

export function givenSettings(given: Partial<Settings>) {
  settings = { ...settings, ...given };
}

export function emit<Name extends keyof Events>(name: Name, payload: Events[Name]) {
  act(() => handlers.get(name)?.forEach((handler) => handler(payload as never)));
}

const panelState = (): PanelState => ({ historyEnabled: settings.historyEnabled, entries });

function changeEntries(changed: Entry[]) {
  entries = changed;
  emit("history-changed", panelState());
}

export const api: typeof real.api = {
  panelState: vi.fn(async () => panelState()),
  pasteEntry: vi.fn(async () => {}),
  setPinned: vi.fn(async (id, pinned) =>
    changeEntries(entries.map((entry) => (entry.id === id ? { ...entry, pinned } : entry))),
  ),
  removeEntry: vi.fn(async (id) => changeEntries(entries.filter((entry) => entry.id !== id))),
  clearHistory: vi.fn(async () => changeEntries(entries.filter(({ pinned }) => pinned))),
  hidePanel: vi.fn(async () => {}),
  startDrag: vi.fn(async () => {}),
  insertText: vi.fn(async () => {}),
  recentSymbols: vi.fn(async () => []),
  openSettings: vi.fn(async () => {}),
  showSettings: vi.fn(async () => {}),
  settings: vi.fn(async () => settings),
  updateSettings: vi.fn(async (changed) => {
    settings = changed;
    emit("settings-changed", settings);
    emit("history-changed", panelState());
  }),
  appearance: vi.fn(async () => ({ dark: false, accent: null })),
  shortcut: vi.fn(async () => ({ accelerator: "<Super>v" })),
  setShortcut: vi.fn(async () => {}),
  thumbnailUrl: (id) => `magpie-thumbnail://localhost/${id}`,
};

export const onEvent: typeof real.onEvent = (name, handler) => {
  const subscribed = handlers.get(name) ?? new Set();
  handlers.set(name, subscribed.add(handler));
  return () => void subscribed.delete(handler);
};
