import type { KeyboardEvent, ReactNode } from "react";

import { api } from "@/lib/api";
import { cn } from "@/lib/utils";

export interface SymbolItem {
  /** What gets typed. */
  text: string;
  label?: string;
}

/** Types into the application; the panel stays open for more. */
function insert(text: string) {
  void api.insertText(text);
}

/** A scrolling list of sections whose symbols are reachable by arrow keys. */
export function SymbolList({ children }: { children: ReactNode }) {
  return (
    <div onKeyDown={moveFocus} className="min-h-0 flex-1 overflow-y-auto px-3 pb-3">
      {children}
    </div>
  );
}

interface SymbolSectionProps {
  title: string;
  items: SymbolItem[];
  /** Kaomoji need wider cells than single characters. */
  wide?: boolean;
  /** Controls shown next to the title. */
  action?: ReactNode;
}

export function SymbolSection({ title, items, wide = false, action }: SymbolSectionProps) {
  return (
    <section className="[contain-intrinsic-size:auto_400px] [content-visibility:auto]">
      <div className="flex min-h-9 items-center justify-between pt-2 pb-1">
        <h2 className="px-1 text-xs font-medium text-muted-foreground">{title}</h2>
        {action}
      </div>
      <div className={cn("grid", wide ? "grid-cols-2 gap-1.5" : "grid-cols-8")}>
        {items.map(({ text, label }) => (
          <button
            key={text}
            data-symbol
            title={label}
            aria-label={label}
            onClick={() => insert(text)}
            className={cn(
              "flex items-center justify-center rounded-md outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring",
              wide ? "h-10 truncate border bg-card px-1 text-[13px]" : "aspect-square text-xl",
            )}
          >
            {text}
          </button>
        ))}
      </div>
    </section>
  );
}

function moveFocus(event: KeyboardEvent<HTMLElement>) {
  const symbols = [...event.currentTarget.querySelectorAll<HTMLElement>("[data-symbol]")];
  const index = symbols.findIndex((symbol) => symbol === document.activeElement);
  if (index < 0) return;
  const target = findTarget(symbols, index, event.key);
  if (target) {
    target.focus();
    event.preventDefault();
  }
}

function findTarget(symbols: HTMLElement[], index: number, key: string) {
  switch (key) {
    case "ArrowRight":
      return symbols[index + 1];
    case "ArrowLeft":
      return symbols[index - 1];
    case "ArrowDown":
      return nearestInNextRow(symbols.slice(index));
    case "ArrowUp":
      return nearestInNextRow(symbols.slice(0, index + 1).reverse());
    default:
      return undefined;
  }
}

/** Rows end early at section boundaries, so this goes by position on screen. */
function nearestInNextRow([origin, ...others]: HTMLElement[]) {
  if (!origin) return undefined;
  const { left, top } = origin.getBoundingClientRect();
  let best: { element: HTMLElement; top: number; distance: number } | undefined;
  for (const element of others) {
    const rect = element.getBoundingClientRect();
    if (rect.top === top) continue;
    if (best && rect.top !== best.top) break;
    const distance = Math.abs(rect.left - left);
    if (!best || distance < best.distance) best = { element, top: rect.top, distance };
  }
  return best?.element;
}
