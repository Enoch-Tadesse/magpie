import { ClockIcon } from "lucide-react";
import { useEffect, useState } from "react";

import {
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@/components/ui/empty";
import { api } from "@/lib/api";

import { SymbolList, SymbolSection } from "./SymbolGrid";

/** Longer texts are kaomoji and need more room. */
const isWide = (text: string) => [...text].length > 2 && !/\p{Emoji_Presentation}/u.test(text);

export function RecentTab() {
  const [recent, setRecent] = useState<string[]>();
  useEffect(() => void api.recentSymbols().then(setRecent), []);

  if (!recent) return null;
  if (recent.length === 0) {
    return (
      <Empty className="h-full md:p-6">
        <EmptyHeader>
          <EmptyMedia variant="icon">
            <ClockIcon />
          </EmptyMedia>
          <EmptyTitle>Nothing used yet</EmptyTitle>
          <EmptyDescription>Emoji and symbols you insert will show up here.</EmptyDescription>
        </EmptyHeader>
      </Empty>
    );
  }
  const items = recent.map((text) => ({ text }));
  const symbols = items.filter(({ text }) => !isWide(text));
  const kaomoji = items.filter(({ text }) => isWide(text));
  return (
    <div className="flex h-full flex-col">
      <SymbolList>
        {symbols.length > 0 && <SymbolSection title="Recently used" items={symbols} />}
        {kaomoji.length > 0 && <SymbolSection title="Recent kaomoji" items={kaomoji} wide />}
      </SymbolList>
    </div>
  );
}
