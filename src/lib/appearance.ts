import { api, onEvent, type Appearance } from "@/lib/api";

/** Relative luminance above which dark text reads better than white. */
const LIGHT_ACCENT = 0.42;

function luminance(accent: string): number {
  const [red = 0, green = 0, blue = 0] = (accent.match(/\d+/g) ?? []).map((component) => {
    const value = Number(component) / 255;
    return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
}

export function applyAppearance({ dark, accent }: Appearance) {
  const { classList, style } = document.documentElement;
  classList.toggle("dark", dark);
  if (accent) {
    style.setProperty("--accent-color", accent);
    style.setProperty("--primary-foreground", luminance(accent) > LIGHT_ACCENT ? "#1b1b1f" : "#fff");
  } else {
    style.removeProperty("--accent-color");
    style.removeProperty("--primary-foreground");
  }
}

/** Makes the page follow the desktop's theme and accent colour. */
export async function followAppearance() {
  onEvent("appearance-changed", applyAppearance);
  applyAppearance(await api.appearance());
}
