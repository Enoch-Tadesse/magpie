import { KAOMOJI } from "./data/kaomoji";
import { SymbolList, SymbolSection } from "./SymbolGrid";

export default function KaomojiTab() {
  return (
    <div className="flex h-full flex-col">
      <SymbolList>
        {Object.entries(KAOMOJI).map(([title, faces]) => (
          <SymbolSection key={title} title={title} items={faces.map((text) => ({ text }))} wide />
        ))}
      </SymbolList>
    </div>
  );
}
