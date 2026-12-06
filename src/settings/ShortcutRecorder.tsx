import { useRef, useState, type KeyboardEvent } from "react";

import { Button } from "@/components/ui/button";
import { Kbd, KbdGroup } from "@/components/ui/kbd";

import { acceleratorKeys, toAccelerator } from "./accelerator";

interface ShortcutRecorderProps {
  id: string;
  accelerator: string;
  onChange: (accelerator: string) => void;
}

const isSuper = ({ code }: KeyboardEvent) => /^(?:Meta|OS)(?:Left|Right)$/.test(code);

/** Shows the shortcut; click it, then press the new one. */
export function ShortcutRecorder({ id, accelerator, onChange }: ShortcutRecorderProps) {
  const [recording, setRecording] = useState(false);
  // WebKitGTK reports the Super key itself but never sets `metaKey` for it.
  const superHeld = useRef(false);
  const keys = acceleratorKeys(accelerator);

  function stop() {
    setRecording(false);
    superHeld.current = false;
  }

  function record(event: KeyboardEvent) {
    if (!recording) return;
    event.preventDefault();
    if (isSuper(event)) superHeld.current = true;
    if (event.key === "Escape") {
      stop();
      return;
    }
    const { key, code, ctrlKey, altKey, shiftKey } = event;
    const metaKey = event.metaKey || superHeld.current;
    const recorded = toAccelerator({ key, code, metaKey, ctrlKey, altKey, shiftKey });
    if (recorded) {
      stop();
      onChange(recorded);
    }
  }

  return (
    <Button
      id={id}
      variant="outline"
      aria-label={`Shortcut: ${recording ? "press keys" : keys.join(" ")}`}
      onClick={() => setRecording(true)}
      onBlur={stop}
      onKeyDown={record}
      onKeyUp={(event) => {
        if (isSuper(event)) superHeld.current = false;
      }}
      className="min-w-36"
    >
      {recording ? (
        "Press keys…"
      ) : (
        <KbdGroup>
          {keys.map((key) => (
            <Kbd key={key}>{key}</Kbd>
          ))}
        </KbdGroup>
      )}
    </Button>
  );
}
