import { SYMBOLS } from "./data/symbols";
import { SymbolList, SymbolSection } from "./SymbolGrid";

export default function SymbolsTab() {
  return (
    <div className="flex h-full flex-col">
      <SymbolList>
        {Object.entries(SYMBOLS).map(([title, characters]) => (
          <SymbolSection
            key={title}
            title={title}
            items={[...characters].map((text) => ({ text }))}
          />
        ))}
      </SymbolList>
    </div>
  );
}
