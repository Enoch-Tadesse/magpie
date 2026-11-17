import { SYMBOLS } from "./data/symbols";
import { SymbolList, SymbolSection } from "./SymbolGrid";

export default function SymbolsTab() {
  return (
    <SymbolList>
      {Object.entries(SYMBOLS).map(([title, characters]) => (
        <SymbolSection
          key={title}
          title={title}
          items={[...characters].map((text) => ({ text }))}
        />
      ))}
    </SymbolList>
  );
}
