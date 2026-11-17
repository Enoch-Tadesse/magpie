import {
  ClipboardListIcon,
  ClockIcon,
  OmegaIcon,
  SettingsIcon,
  SmileIcon,
  XIcon,
} from "lucide-react";
import { lazy, Suspense, useEffect, useState, type MouseEvent, type ReactNode } from "react";

import { Button } from "@/components/ui/button";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { api, onEvent, type PanelState } from "@/lib/api";

import { ClipboardTab } from "./ClipboardTab";
import { RecentTab } from "./RecentTab";

// The symbol tables are large and most visits never look at them.
const EmojiTab = lazy(() => import("./EmojiTab"));
const KaomojiTab = lazy(() => import("./KaomojiTab"));
const SymbolsTab = lazy(() => import("./SymbolsTab"));

const TABS: { value: string; label: string; icon: ReactNode }[] = [
  { value: "recent", label: "Recently used", icon: <ClockIcon /> },
  { value: "emoji", label: "Emoji", icon: <SmileIcon /> },
  { value: "kaomoji", label: "Kaomoji", icon: <span className="text-xs">;-)</span> },
  { value: "symbols", label: "Symbols", icon: <OmegaIcon /> },
  { value: "clipboard", label: "Clipboard history", icon: <ClipboardListIcon /> },
];

/** Lets the window be moved by any part of the header that is not a control. */
function dragWindow(event: MouseEvent) {
  const onControl = event.target instanceof Element && event.target.closest("button");
  if (event.button === 0 && !onControl) void api.startDrag();
}

export function Panel() {
  const [state, setState] = useState<PanelState>();
  const [tab, setTab] = useState("clipboard");
  // Changing the key discards all state left over from the last visit.
  const [visit, setVisit] = useState(0);

  useEffect(() => {
    void api.panelState().then(setState);
    const subscriptions = [
      onEvent("history-changed", setState),
      onEvent("panel-shown", () => {
        setTab("clipboard");
        setVisit((count) => count + 1);
      }),
    ];
    const closeOnEscape = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.defaultPrevented) return;
      // WebKitGTK hands unhandled keys back to the window. This one would be
      // gone by then, and the next key press would get lost instead.
      event.preventDefault();
      void api.hidePanel();
    };
    window.addEventListener("keydown", closeOnEscape);
    return () => {
      subscriptions.forEach((unsubscribe) => unsubscribe());
      window.removeEventListener("keydown", closeOnEscape);
    };
  }, []);

  // Tabs open on click, not through onValueChange: that fires on press, whose
  // default action would then take focus back from the content.
  return (
    <Tabs
      key={visit}
      value={tab}
      className="panel-surface fixed inset-4 gap-0 overflow-hidden rounded-xl border bg-background"
    >
      <header onMouseDown={dragWindow} className="relative flex items-center gap-1 px-3 pt-4 pb-2">
        <div className="absolute top-1.5 left-1/2 h-1 w-8 -translate-x-1/2 rounded-full bg-input" />
        <TabsList variant="line" className="flex-1 justify-start p-0">
          {TABS.map(({ value, label, icon }) => (
            <TabsTrigger
              key={value}
              value={value}
              aria-label={label}
              title={label}
              onClick={() => setTab(value)}
            >
              {icon}
            </TabsTrigger>
          ))}
        </TabsList>
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label="Settings"
          title="Settings"
          onClick={() => void api.openSettings()}
        >
          <SettingsIcon />
        </Button>
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label="Close"
          title="Close"
          onClick={() => void api.hidePanel()}
        >
          <XIcon />
        </Button>
      </header>
      <Suspense>
        <TabsContent value="recent" tabIndex={-1} className="min-h-0">
          <RecentTab />
        </TabsContent>
        <TabsContent value="emoji" tabIndex={-1} className="min-h-0">
          <EmojiTab />
        </TabsContent>
        <TabsContent value="kaomoji" tabIndex={-1} className="min-h-0">
          <KaomojiTab />
        </TabsContent>
        <TabsContent value="symbols" tabIndex={-1} className="min-h-0">
          <SymbolsTab />
        </TabsContent>
        <TabsContent value="clipboard" tabIndex={-1} className="min-h-0">
          {state && <ClipboardTab state={state} />}
        </TabsContent>
      </Suspense>
    </Tabs>
  );
}
