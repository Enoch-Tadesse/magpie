import { useEffect, useState } from "react";

import { Button } from "@/components/ui/button";
import {
  Field,
  FieldContent,
  FieldDescription,
  FieldError,
  FieldGroup,
  FieldLabel,
  FieldSeparator,
  FieldTitle,
} from "@/components/ui/field";
import { Switch } from "@/components/ui/switch";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { api, onEvent, type Settings, type Shortcut, type Theme } from "@/lib/api";

import { ShortcutRecorder } from "./ShortcutRecorder";

export function SettingsPage() {
  const [settings, setSettings] = useState<Settings>();
  const [shortcut, setShortcut] = useState<Shortcut>();
  const [shortcutError, setShortcutError] = useState<string>();
  const [cleared, setCleared] = useState(false);

  useEffect(() => {
    void api.settings().then(setSettings);
    void api.shortcut().then(setShortcut);
    return onEvent("settings-changed", setSettings);
  }, []);

  const loaded = settings !== undefined && shortcut !== undefined;
  useEffect(() => {
    if (loaded) void api.showSettings();
  }, [loaded]);

  if (!settings || !shortcut) return null;

  const change = (changes: Partial<Settings>) =>
    void api.updateSettings({ ...settings, ...changes });

  async function changeShortcut(accelerator: string) {
    try {
      await api.setShortcut(accelerator);
      setShortcut({ accelerator });
      setShortcutError(undefined);
    } catch {
      setShortcutError("That shortcut could not be set. Try a different one.");
    }
  }

  async function clear() {
    await api.clearHistory();
    setCleared(true);
  }

  return (
    <main className="h-screen overflow-y-auto bg-background p-6">
      <FieldGroup>
        <Field orientation="horizontal">
          <FieldContent>
            <FieldLabel htmlFor="shortcut">Shortcut</FieldLabel>
            <FieldDescription>
              {shortcut.accelerator
                ? "Opens the clipboard history. Click it, then press the new keys."
                : "To open the panel with a shortcut, add one that runs “magpie toggle” in your desktop's keyboard settings."}
            </FieldDescription>
            {shortcutError && <FieldError>{shortcutError}</FieldError>}
          </FieldContent>
          {shortcut.accelerator && (
            <ShortcutRecorder
              id="shortcut"
              accelerator={shortcut.accelerator}
              onChange={(accelerator) => void changeShortcut(accelerator)}
            />
          )}
        </Field>
        <FieldSeparator />
        <Field orientation="horizontal">
          <FieldContent>
            <FieldLabel htmlFor="history">Clipboard history</FieldLabel>
            <FieldDescription>
              Remembers the last 25 things you copied until you log out. Pinned items stay.
            </FieldDescription>
          </FieldContent>
          <Switch
            id="history"
            checked={settings.historyEnabled}
            onCheckedChange={(historyEnabled) => change({ historyEnabled })}
          />
        </Field>
        <FieldSeparator />
        <Field orientation="horizontal">
          <FieldTitle id="theme">Theme</FieldTitle>
          <ToggleGroup
            type="single"
            variant="outline"
            aria-labelledby="theme"
            value={settings.theme}
            onValueChange={(theme) => theme && change({ theme: theme as Theme })}
          >
            <ToggleGroupItem value="system">System</ToggleGroupItem>
            <ToggleGroupItem value="light">Light</ToggleGroupItem>
            <ToggleGroupItem value="dark">Dark</ToggleGroupItem>
          </ToggleGroup>
        </Field>
        <FieldSeparator />
        <Field orientation="horizontal">
          <FieldContent>
            <FieldLabel htmlFor="clear">Clear clipboard data</FieldLabel>
            <FieldDescription role="status">
              {cleared ? "Cleared. Pinned items were kept." : "Deletes everything except pinned items."}
            </FieldDescription>
          </FieldContent>
          <Button id="clear" variant="outline" onClick={() => void clear()}>
            Clear
          </Button>
        </Field>
      </FieldGroup>
    </main>
  );
}
