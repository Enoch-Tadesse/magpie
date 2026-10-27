import { SearchIcon } from "lucide-react";
import { useDeferredValue, useEffect, useMemo, useState } from "react";

import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { api } from "@/lib/api";

import categories from "./data/emoji.json";
import { SymbolList, SymbolSection, type SymbolItem } from "./SymbolGrid";

interface Emoji {
  char: string;
  label: string;
  tags?: string;
  /** Variants from light to dark skin. */
  tones?: string[];
}

const CATEGORIES: { name: string; emojis: Emoji[] }[] = categories;
const PEOPLE = "People";
const HANDS = ["✋", "✋🏻", "✋🏼", "✋🏽", "✋🏾", "✋🏿"];
const TONE_NAMES = ["Default", "Light", "Medium-light", "Medium", "Medium-dark", "Dark"];

/** Emoji whose name or keywords contain every word of `query`. */
export function searchEmoji(query: string): Emoji[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  return CATEGORIES.flatMap(({ emojis }) => emojis).filter(({ label, tags = "" }) => {
    const haystack = `${label} ${tags}`.toLowerCase();
    return words.every((word) => haystack.includes(word));
  });
}

export default function EmojiTab() {
  const [query, setQuery] = useState("");
  const [skinTone, setSkinTone] = useState(0);
  const search = useDeferredValue(query.trim());
  const results = useMemo(() => (search ? searchEmoji(search) : null), [search]);

  useEffect(() => void api.settings().then((settings) => setSkinTone(settings.skinTone)), []);

  const changeSkinTone = async (tone: number) => {
    setSkinTone(tone);
    await api.updateSettings({ ...(await api.settings()), skinTone: tone });
  };
  const toItem = ({ char, label, tones }: Emoji): SymbolItem => ({
    text: (skinTone > 0 && tones?.[skinTone - 1]) || char,
    label,
  });

  return (
    <div className="flex h-full flex-col">
      <label className="mx-3 mt-1 flex h-9 items-center gap-2 rounded-md border border-input bg-card px-2.5 focus-within:border-ring focus-within:ring-1 focus-within:ring-ring">
        <SearchIcon className="size-4 text-muted-foreground" />
        <input
          autoFocus
          type="search"
          value={query}
          onChange={(event) => setQuery(event.target.value)}
          placeholder="Search emoji"
          aria-label="Search emoji"
          className="min-w-0 flex-1 bg-transparent text-sm outline-none select-text placeholder:text-muted-foreground"
        />
      </label>
      <SymbolList>
        {results ? (
          <SymbolSection
            title={results.length > 0 ? "Results" : `No emoji match "${search}"`}
            items={results.map(toItem)}
          />
        ) : (
          CATEGORIES.map(({ name, emojis }) => (
            <SymbolSection
              key={name}
              title={name}
              items={emojis.map(toItem)}
              action={
                name === PEOPLE && <SkinTones value={skinTone} onChange={changeSkinTone} />
              }
            />
          ))
        )}
      </SymbolList>
    </div>
  );
}

function SkinTones(props: { value: number; onChange: (tone: number) => void }) {
  return (
    <ToggleGroup
      type="single"
      size="sm"
      aria-label="Skin tone"
      value={String(props.value)}
      onValueChange={(value) => value && props.onChange(Number(value))}
    >
      {HANDS.map((hand, tone) => (
        <ToggleGroupItem
          key={hand}
          value={String(tone)}
          aria-label={TONE_NAMES[tone]}
          title={TONE_NAMES[tone]}
          className="h-7 min-w-7 px-0"
        >
          {hand}
        </ToggleGroupItem>
      ))}
    </ToggleGroup>
  );
}
