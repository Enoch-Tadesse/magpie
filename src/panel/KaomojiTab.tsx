import { KAOMOJI } from "./data/kaomoji";
import { SymbolList, SymbolSection } from "./SymbolGrid";

export default function KaomojiTab() {
  return (
    <SymbolList>
      {Object.entries(KAOMOJI).map(([title, faces]) => (
        <SymbolSection key={title} title={title} items={faces.map((text) => ({ text }))} wide />
      ))}
    </SymbolList>
  );
}
