import { ClipboardTypeIcon, EllipsisIcon, PinIcon, Trash2Icon } from "lucide-react";
import type { ReactNode } from "react";

import { Button } from "@/components/ui/button";
import { api, type Entry } from "@/lib/api";
import { cn } from "@/lib/utils";

interface EntryCardProps {
  entry: Entry;
  selected: boolean;
  /** Whether the actions behind "See more" are showing. */
  expanded: boolean;
  onSelect: () => void;
  onExpandedChange: (expanded: boolean) => void;
}

export function EntryCard({
  entry,
  selected,
  expanded,
  onSelect,
  onExpandedChange,
}: EntryCardProps) {
  // Tab moves through the selected card only; arrows move between cards.
  const tabIndex = selected ? 0 : -1;

  return (
    <li
      onFocus={onSelect}
      className={cn(
        "flex shrink-0 scroll-my-3 overflow-hidden rounded-lg border bg-card transition-colors",
        "has-[[data-entry]:hover]:bg-accent",
        "focus-within:border-ring focus-within:ring-1 focus-within:ring-ring",
      )}
    >
      <button
        data-entry
        tabIndex={tabIndex}
        onClick={() => void api.pasteEntry(entry.id)}
        className="min-h-19 min-w-0 flex-1 px-3 py-2.5 text-start outline-none"
      >
        {entry.kind === "text" ? (
          <span
            dir="auto"
            className="line-clamp-3 font-sans text-[13px] leading-5 wrap-anywhere whitespace-pre-wrap"
          >
            {entry.preview}
          </span>
        ) : (
          <img
            src={api.thumbnailUrl(entry.id)}
            alt={`Image, ${entry.width} by ${entry.height} pixels`}
            className="max-h-32 min-h-4 max-w-full min-w-4 rounded-sm object-contain"
          />
        )}
      </button>
      {expanded && (
        <div className="flex items-stretch gap-1 py-1.5 duration-150 ease-out animate-in fade-in slide-in-from-right-4">
          {entry.kind === "text" && (
            <Action
              label="Paste as text"
              icon={<ClipboardTypeIcon />}
              autoFocus
              tabIndex={tabIndex}
              onClick={() => void api.pasteEntry(entry.id, true)}
            />
          )}
          <Action
            label="Delete"
            icon={<Trash2Icon />}
            autoFocus={entry.kind === "image"}
            tabIndex={tabIndex}
            onClick={() => void api.removeEntry(entry.id)}
          />
        </div>
      )}
      <div className="flex flex-col justify-between p-1.5">
        <Button
          variant="ghost"
          size="icon-xs"
          className="size-7"
          tabIndex={tabIndex}
          aria-label="See more"
          title="See more"
          aria-expanded={expanded}
          onClick={() => onExpandedChange(!expanded)}
        >
          <EllipsisIcon />
        </Button>
        <Button
          variant="ghost"
          size="icon-xs"
          className="size-7"
          tabIndex={tabIndex}
          aria-label={entry.pinned ? "Unpin item" : "Pin item"}
          title={entry.pinned ? "Unpin item" : "Pin item"}
          onClick={() => void api.setPinned(entry.id, !entry.pinned)}
        >
          <PinIcon className={cn(entry.pinned && "fill-current")} />
        </Button>
      </div>
    </li>
  );
}

function Action(props: {
  label: string;
  icon: ReactNode;
  autoFocus: boolean;
  tabIndex: number;
  onClick: () => void;
}) {
  return (
    <Button
      variant="secondary"
      autoFocus={props.autoFocus}
      tabIndex={props.tabIndex}
      onClick={props.onClick}
      className="h-auto w-16 flex-col gap-1 px-1 text-[11px] leading-tight whitespace-normal"
    >
      {props.icon}
      {props.label}
    </Button>
  );
}
