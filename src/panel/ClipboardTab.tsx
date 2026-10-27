import { ClipboardIcon, HistoryIcon } from "lucide-react";
import { useLayoutEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";

import { Button } from "@/components/ui/button";
import {
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@/components/ui/empty";
import { api, type PanelState } from "@/lib/api";

import { EntryCard } from "./EntryCard";

export function ClipboardTab({ state }: { state: PanelState }) {
  const { historyEnabled, entries } = state;

  if (!historyEnabled) {
    return (
      <Message
        icon={<HistoryIcon />}
        title="Let's get started"
        description="Turn on clipboard history to copy and view multiple items."
      >
        <Button autoFocus onClick={() => void turnOnHistory()}>
          Turn on
        </Button>
      </Message>
    );
  }
  if (entries.length === 0) {
    return (
      <Message
        icon={<ClipboardIcon />}
        title="Nothing here"
        description="You'll see your clipboard history here once you've copied something."
      />
    );
  }
  return <EntryList entries={entries} />;
}

async function turnOnHistory() {
  await api.updateSettings({ ...(await api.settings()), historyEnabled: true });
}

function Message(props: {
  icon: ReactNode;
  title: string;
  description: string;
  children?: ReactNode;
}) {
  return (
    <Empty className="h-full md:p-6">
      <EmptyHeader>
        <EmptyMedia variant="icon">{props.icon}</EmptyMedia>
        <EmptyTitle>{props.title}</EmptyTitle>
        <EmptyDescription>{props.description}</EmptyDescription>
      </EmptyHeader>
      {props.children && <EmptyContent>{props.children}</EmptyContent>}
    </Empty>
  );
}

function EntryList({ entries }: Pick<PanelState, "entries">) {
  const list = useRef<HTMLUListElement>(null);
  const [selected, setSelected] = useState(0);
  const [expandedId, setExpandedId] = useState<number | null>(null);
  const current = Math.min(selected, entries.length - 1);
  const currentId = entries[current]?.id;

  // Focus follows the selection, also when the selected entry was deleted.
  useLayoutEffect(() => {
    const card = list.current?.children[current];
    if (!card?.contains(document.activeElement)) {
      card?.querySelector("button")?.focus();
    }
    card?.scrollIntoView({ block: "nearest" });
  }, [current, currentId]);

  function handleKey(event: KeyboardEvent) {
    const last = entries.length - 1;
    const targets: Partial<Record<string, number>> = {
      ArrowDown: Math.min(current + 1, last),
      ArrowUp: Math.max(current - 1, 0),
      Home: 0,
      End: last,
    };
    const target = targets[event.key];
    if (target !== undefined) {
      setSelected(target);
      setExpandedId(null);
    } else if (event.key === "Delete" && currentId !== undefined) {
      void api.removeEntry(currentId);
    } else if (event.key === "Escape" && expandedId !== null) {
      setExpandedId(null);
      list.current?.children[current]?.querySelector("button")?.focus();
    } else if (event.key === "ArrowLeft" || event.key === "ArrowRight") {
      moveWithinCard(list.current?.children[current], event.key === "ArrowRight" ? 1 : -1);
    } else {
      return;
    }
    event.preventDefault();
  }

  return (
    <section className="flex h-full flex-col">
      <div className="flex items-center justify-between py-1 pr-3 pl-4">
        <h1 className="text-sm font-semibold">Clipboard</h1>
        <Button variant="ghost" size="sm" onClick={() => void api.clearHistory()}>
          Clear all
        </Button>
      </div>
      <ul
        ref={list}
        onKeyDown={handleKey}
        className="flex min-h-0 flex-1 flex-col gap-2 overflow-y-auto px-3 pt-1 pb-3"
      >
        {entries.map((entry, index) => (
          <EntryCard
            key={entry.id}
            entry={entry}
            selected={index === current}
            expanded={entry.id === expandedId}
            onSelect={() => setSelected(index)}
            onExpandedChange={(expanded) => setExpandedId(expanded ? entry.id : null)}
          />
        ))}
      </ul>
    </section>
  );
}

function moveWithinCard(card: Element | undefined, step: 1 | -1) {
  const buttons = [...(card?.querySelectorAll("button") ?? [])];
  const index = buttons.findIndex((button) => button === document.activeElement);
  buttons[index + step]?.focus();
}
