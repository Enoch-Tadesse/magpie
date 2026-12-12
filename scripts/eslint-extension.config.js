// Lints the GNOME Shell extension and the GJS scripts, which run in GJS
// rather than in a browser. Run with `make check-extension`.
import js from "@eslint/js";

const gjsGlobals = [
  "ARGV",
  "TextDecoder",
  "TextEncoder",
  "console",
  "global",
  "print",
  "printerr",
];

export default [
  js.configs.recommended,
  // The code also carries directives for GNOME's own, stricter rules.
  { linterOptions: { reportUnusedDisableDirectives: "off" } },
  {
    files: ["extension/**/*.js", "scripts/set-extension.js", "tests/e2e/**/*.js"],
    languageOptions: {
      globals: Object.fromEntries(gjsGlobals.map((name) => [name, "readonly"])),
    },
  },
];
