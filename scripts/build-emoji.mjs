// Regenerates src/panel/data/emoji.json from emojibase-data: just the fields
// the panel uses, in the categories it shows. Run with `npm run emoji`.
import { writeFileSync } from "node:fs";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const emojis = require("emojibase-data/en/data.json");

// Newer emoji are missing from the fonts of current stable distributions.
const NEWEST_VERSION = 15.1;

/** Category name to the emojibase group numbers it covers. */
const CATEGORIES = {
  "Smileys and animals": [0, 3],
  People: [1],
  "Celebrations and objects": [6, 7],
  "Food and plants": [4],
  "Transportation and places": [5],
  Symbols: [8],
  Flags: [9],
};

const categories = Object.entries(CATEGORIES).map(([name, groups]) => ({
  name,
  emojis: groups.flatMap((group) =>
    emojis
      .filter((emoji) => emoji.group === group && emoji.version <= NEWEST_VERSION)
      .sort((a, b) => a.order - b.order)
      .map((emoji) => {
        // Only uniform skin tones: couples also come in mixed pairs.
        const tones = (emoji.skins ?? []).filter((skin) => typeof skin.tone === "number");
        return {
          char: emoji.emoji,
          label: emoji.label,
          ...(emoji.tags && { tags: emoji.tags.join(" ") }),
          ...(tones.length === 5 && { tones: tones.map((skin) => skin.emoji) }),
        };
      }),
  ),
}));

const target = new URL("../src/panel/data/emoji.json", import.meta.url);
writeFileSync(target, `${JSON.stringify(categories)}\n`);
console.log(categories.map(({ name, emojis }) => `${name}: ${emojis.length}`).join("\n"));
