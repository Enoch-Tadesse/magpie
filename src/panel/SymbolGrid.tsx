import { useEffect, useRef, type KeyboardEvent, type ReactNode } from "react";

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

interface SymbolListProps {
  /** Stays in place above the scrolling sections. */
  header?: ReactNode;
  children: ReactNode;
}

/** A scrolling list of sections whose symbols are reachable by arrow keys. */
export function SymbolList({ header, children }: SymbolListProps) {
  const list = useRef<HTMLDivElement>(null);
  useEffect(() => {
    // Unless a control in the header has already taken it.
    if (list.current?.contains(document.activeElement)) return;
    list.current?.querySelector<HTMLElement>("[data-symbol]")?.focus();
  }, []);
  return (
    <div ref={list} onKeyDown={moveFocus} className="flex h-full flex-col">
      {header}
      <div className="min-h-0 flex-1 overflow-y-auto px-3 pb-3">{children}</div>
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
        {items.map(({ text, label }, index) => (
          <button
            key={text}
            data-symbol
            // Tab moves between sections; arrows move between symbols.
            tabIndex={index === 0 ? 0 : -1}
            title={label}
            aria-label={label}
            onClick={() => insert(text)}
            className={cn(
              "flex items-center justify-center rounded-md outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-inset",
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
  if (event.defaultPrevented) return;
  const symbols = [...event.currentTarget.querySelectorAll<HTMLElement>("[data-symbol]")];
  const index = symbols.findIndex((symbol) => symbol === document.activeElement);
  const target = findTarget(symbols, index, event.key);
  if (target) {
    target.focus();
    event.preventDefault();
  }
}

function findTarget(symbols: HTMLElement[], index: number, key: string) {
  if (index < 0) return key === "ArrowDown" ? symbols[0] : undefined;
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
