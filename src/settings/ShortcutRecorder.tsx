import { useState, type KeyboardEvent } from "react";

import { Button } from "@/components/ui/button";
import { Kbd, KbdGroup } from "@/components/ui/kbd";

import { acceleratorKeys, toAccelerator } from "./accelerator";

interface ShortcutRecorderProps {
  id: string;
  accelerator: string;
  onChange: (accelerator: string) => void;
}

/** Shows the shortcut; click it, then press the new one. */
export function ShortcutRecorder({ id, accelerator, onChange }: ShortcutRecorderProps) {
  const [recording, setRecording] = useState(false);

  function record(event: KeyboardEvent) {
    if (!recording) return;
    event.preventDefault();
    if (event.key === "Escape") {
      setRecording(false);
      return;
    }
    const recorded = toAccelerator(event.nativeEvent);
    if (recorded) {
      setRecording(false);
      onChange(recorded);
    }
  }

  return (
    <Button
      id={id}
      variant="outline"
      onClick={() => setRecording(true)}
      onBlur={() => setRecording(false)}
      onKeyDown={record}
      className="min-w-36"
    >
      {recording ? (
        "Press keys…"
      ) : (
        <KbdGroup>
          {acceleratorKeys(accelerator).map((key) => (
            <Kbd key={key}>{key}</Kbd>
          ))}
        </KbdGroup>
      )}
    </Button>
  );
}
