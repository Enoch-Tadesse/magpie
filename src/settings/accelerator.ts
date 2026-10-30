/** GTK names of keys whose DOM name differs. */
const KEY_NAMES: Record<string, string> = {
  " ": "space",
  ArrowUp: "Up",
  ArrowDown: "Down",
  ArrowLeft: "Left",
  ArrowRight: "Right",
  PageUp: "Page_Up",
  PageDown: "Page_Down",
  Enter: "Return",
  "`": "grave",
  "-": "minus",
  "=": "equal",
  "[": "bracketleft",
  "]": "bracketright",
  "\\": "backslash",
  ";": "semicolon",
  "'": "apostrophe",
  ",": "comma",
  ".": "period",
  "/": "slash",
};

const MODIFIER_LABELS: Record<string, string> = {
  super: "Super",
  control: "Ctrl",
  primary: "Ctrl",
  ctrl: "Ctrl",
  alt: "Alt",
  shift: "Shift",
};

type KeyPress = Pick<
  KeyboardEvent,
  "key" | "code" | "metaKey" | "ctrlKey" | "altKey" | "shiftKey"
>;

/**
 * Converts a key press to a GTK accelerator such as `<Super><Shift>v`.
 * Returns null for combinations that cannot serve as a global shortcut:
 * modifiers alone, and keys that would no longer be usable for typing.
 */
export function toAccelerator(press: KeyPress): string | null {
  const isFunctionKey = /^F\d+$/.test(press.key);
  if (!press.metaKey && !press.ctrlKey && !press.altKey && !isFunctionKey) return null;

  const name = keyName(press);
  if (!name) return null;
  const modifiers = [
    press.metaKey && "<Super>",
    press.ctrlKey && "<Control>",
    press.altKey && "<Alt>",
    press.shiftKey && "<Shift>",
  ];
  return modifiers.filter(Boolean).join("") + name;
}

function keyName({ key, code }: KeyPress): string | null {
  // Shift changes `key` but accelerators name the unshifted key.
  const position = /^(?:Key([A-Z])|Digit(\d))$/.exec(code);
  if (position?.[2]) return position[2];
  if (/^[a-z]$/i.test(key)) return key.toLowerCase();
  if (position?.[1]) return position[1].toLowerCase();
  if (KEY_NAMES[key]) return KEY_NAMES[key];
  return /^(F\d+|Home|End|Insert|Delete|Tab|BackSpace|Print|Pause)$/.test(key) ? key : null;
}

/** Splits an accelerator into the labels printed on the keys. */
export function acceleratorKeys(accelerator: string): string[] {
  const modifiers = [...accelerator.matchAll(/<(\w+)>/g)].map(([, name = ""]) => {
    return MODIFIER_LABELS[name.toLowerCase()] ?? name;
  });
  const key = accelerator.replace(/<\w+>/g, "");
  const label = Object.entries(KEY_NAMES).find(([dom, name]) => name === key && dom.length === 1);
  const shown = key === "space" ? "Space" : (label?.[0] ?? key.replace("_", " "));
  return [...modifiers, shown.length === 1 ? shown.toUpperCase() : shown];
}
