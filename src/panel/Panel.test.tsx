import { render, screen, waitFor, within } from "@testing-library/react";
import { userEvent } from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import { api, type Entry } from "@/lib/api";
import { emit, givenEntries, givenSettings } from "@/lib/__mocks__/api";

import { Panel } from "./Panel";

const text = (id: number, preview: string, pinned = false): Entry => {
  return { id, pinned, kind: "text", preview };
};
const image = (id: number): Entry => {
  return { id, pinned: false, kind: "image", width: 640, height: 480 };
};

const button = (name: string | RegExp) => screen.getByRole("button", { name });
const card = (name: string) => within(button(name).closest("li")!);
const focused = () => document.activeElement;

async function openPanel(...entries: Entry[]) {
  givenEntries(...entries);
  render(<Panel />);
  await screen.findByRole("tab", { name: "Clipboard history" });
  if (entries.length > 0) await screen.findByRole("list");
  return userEvent.setup();
}

const openThree = () => openPanel(text(3, "third"), text(2, "second"), text(1, "first"));

describe("moving through the history", () => {
  it("focuses the newest entry when the panel opens", async () => {
    await openThree();
    expect(focused()).toBe(button("third"));
  });

  it("moves with the arrow keys and stops at both ends", async () => {
    const user = await openThree();
    await user.keyboard("{ArrowUp}");
    expect(focused()).toBe(button("third"));
    await user.keyboard("{ArrowDown}");
    expect(focused()).toBe(button("second"));
    await user.keyboard("{ArrowDown}{ArrowDown}{ArrowDown}");
    expect(focused()).toBe(button("first"));
    await user.keyboard("{ArrowUp}");
    expect(focused()).toBe(button("second"));
  });

  it("jumps with Home and End", async () => {
    const user = await openThree();
    await user.keyboard("{End}");
    expect(focused()).toBe(button("first"));
    await user.keyboard("{Home}");
    expect(focused()).toBe(button("third"));
  });

  it("reaches the buttons of a card with Tab and with the arrow keys", async () => {
    const user = await openThree();
    await user.tab();
    expect(focused()).toBe(card("third").getByRole("button", { name: "See more" }));
    await user.keyboard("{ArrowRight}");
    expect(focused()).toBe(card("third").getByRole("button", { name: "Pin item" }));
    await user.keyboard("{ArrowLeft}{ArrowLeft}");
    expect(focused()).toBe(button("third"));
  });
});

describe("pasting", () => {
  it("pastes the selected entry with Enter", async () => {
    const user = await openThree();
    await user.keyboard("{ArrowDown}{Enter}");
    expect(api.pasteEntry).toHaveBeenCalledExactlyOnceWith(2);
  });

  it("pastes the clicked entry", async () => {
    const user = await openPanel(text(2, "second"), image(1));
    await user.click(button("Image, 640 by 480 pixels"));
    expect(api.pasteEntry).toHaveBeenCalledExactlyOnceWith(1);
  });
});

describe("deleting", () => {
  it("removes the selected entry and focuses the one that takes its place", async () => {
    const user = await openThree();
    await user.keyboard("{ArrowDown}{Delete}");
    expect(screen.queryByRole("button", { name: "second" })).toBeNull();
    expect(focused()).toBe(button("first"));
  });

  it("focuses the previous entry after the last one is removed", async () => {
    const user = await openThree();
    await user.keyboard("{End}{Delete}");
    expect(focused()).toBe(button("second"));
  });

  it("shows the empty state after the only entry is removed", async () => {
    const user = await openPanel(text(1, "only"));
    await user.keyboard("{Delete}");
    expect(screen.getByText("Nothing here")).toBeTruthy();
  });

  it("clears everything but pinned entries", async () => {
    const user = await openPanel(text(3, "third"), text(2, "kept", true), text(1, "first"));
    await user.click(button("Clear all"));
    expect(screen.getAllByRole("listitem")).toHaveLength(1);
    expect(focused()).toBe(button("kept"));
  });
});

describe("the actions behind See more", () => {
  const seeMore = (name: string) => card(name).getByRole("button", { name: "See more" });

  it("offers Paste as text, then Delete, for text", async () => {
    const user = await openThree();
    await user.click(seeMore("second"));
    expect(seeMore("second").getAttribute("aria-expanded")).toBe("true");
    expect(focused()).toBe(button("Paste as text"));
    await user.keyboard("{ArrowRight}");
    expect(focused()).toBe(button("Delete"));
    await user.click(button("Paste as text"));
    expect(api.pasteEntry).toHaveBeenCalledExactlyOnceWith(2, true);
  });

  it("offers only Delete for images", async () => {
    const user = await openPanel(image(2), text(1, "first"));
    await user.click(seeMore("Image, 640 by 480 pixels"));
    expect(screen.queryByRole("button", { name: "Paste as text" })).toBeNull();
    expect(focused()).toBe(button("Delete"));
    await user.keyboard("{Enter}");
    expect(screen.getAllByRole("listitem")).toHaveLength(1);
    expect(focused()).toBe(button("first"));
  });

  it("closes them on the first Escape and the panel on the second", async () => {
    const user = await openThree();
    await user.click(seeMore("second"));
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("button", { name: "Delete" })).toBeNull();
    expect(focused()).toBe(button("second"));
    expect(api.hidePanel).not.toHaveBeenCalled();
    await user.keyboard("{Escape}");
    expect(api.hidePanel).toHaveBeenCalledOnce();
  });

  it("closes them when moving to another entry", async () => {
    const user = await openThree();
    await user.click(seeMore("third"));
    await user.keyboard("{ArrowDown}");
    expect(screen.queryByRole("button", { name: "Delete" })).toBeNull();
    expect(focused()).toBe(button("second"));
  });
});

it("pins and unpins an entry without moving it", async () => {
  const user = await openThree();
  await user.click(card("second").getByRole("button", { name: "Pin item" }));
  await user.click(card("second").getByRole("button", { name: "Unpin item" }));
  expect(card("second").getByRole("button", { name: "Pin item" })).toBeTruthy();
  expect(vi.mocked(api.setPinned).mock.calls).toEqual([
    [2, true],
    [2, false],
  ]);
  expect(screen.getAllByRole("listitem")[1]?.textContent).toContain("second");
});

it("explains an empty history", async () => {
  await openPanel();
  expect(await screen.findByText("Nothing here")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Clear all" })).toBeNull();
});

it("offers to turn on the history when it is off", async () => {
  givenSettings({ historyEnabled: false, theme: "dark", skinTone: 2 });
  const user = await openPanel();
  await waitFor(() => expect(focused()).toBe(button("Turn on")));
  await user.keyboard("{Enter}");
  expect(await screen.findByText("Nothing here")).toBeTruthy();
  expect(api.updateSettings).toHaveBeenCalledWith({
    historyEnabled: true,
    theme: "dark",
    skinTone: 2,
  });
});

describe("the panel", () => {
  it("forgets the last visit when it is shown again", async () => {
    const user = await openThree();
    await user.keyboard("{End}");
    await user.click(screen.getByRole("tab", { name: "Kaomoji" }));
    await screen.findByRole("heading", { name: "Classic" });
    emit("panel-shown", null);
    const tab = screen.getByRole("tab", { name: "Clipboard history" });
    expect(tab.getAttribute("aria-selected")).toBe("true");
    expect(focused()).toBe(button("third"));
  });

  it("lets arrow keys pass over tabs without opening them", async () => {
    const user = await openThree();
    screen.getByRole("tab", { name: "Clipboard history" }).focus();
    await user.keyboard("{ArrowRight}");
    const recent = screen.getByRole("tab", { name: "Recently used" });
    await waitFor(() => expect(focused()).toBe(recent));
    expect(recent.getAttribute("aria-selected")).toBe("false");
    expect(button("third")).toBeTruthy();
  });

  it.each(["click", "keyboard"])("moves focus into a tab opened by %s", async (method) => {
    const user = await openThree();
    const open = async (name: string) => {
      const tab = screen.getByRole("tab", { name });
      if (method === "click") return user.click(tab);
      tab.focus();
      await user.keyboard("{Enter}");
    };
    await open("Emoji");
    await screen.findByRole("searchbox", { name: "Search emoji" });
    await open("Clipboard history");
    expect(focused()).toBe(button("third"));
    await open("Emoji");
    expect(focused()).toBe(screen.getByRole("searchbox", { name: "Search emoji" }));
    expect(api.pasteEntry).not.toHaveBeenCalled();
  });

  it("moves focus to the first symbol, ready to be inserted", async () => {
    const user = await openThree();
    screen.getByRole("tab", { name: "Symbols" }).focus();
    await user.keyboard("{Enter}{Enter}");
    expect(api.insertText).toHaveBeenCalledExactlyOnceWith("–");
  });

  it("is dragged by its header but not by the buttons in it", async () => {
    const user = await openThree();
    await user.click(screen.getByRole("tab", { name: "Symbols" }));
    expect(api.startDrag).not.toHaveBeenCalled();
    await user.click(screen.getByRole("banner"));
    expect(api.startDrag).toHaveBeenCalledOnce();
  });

  it("has buttons for the settings and for closing", async () => {
    const user = await openThree();
    await user.click(button("Settings"));
    expect(api.openSettings).toHaveBeenCalledOnce();
    await user.click(button("Close"));
    expect(api.hidePanel).toHaveBeenCalledOnce();
  });
});

describe("emoji and symbols", () => {
  async function openEmoji() {
    const user = await openThree();
    await user.click(screen.getByRole("tab", { name: "Emoji" }));
    await screen.findByRole("searchbox", { name: "Search emoji" });
    return user;
  }

  it("finds emoji by several keywords and inserts them without closing", async () => {
    const user = await openEmoji();
    await user.keyboard("RED heart");
    await screen.findByRole("heading", { name: "Results" });
    expect(screen.queryByRole("button", { name: "grinning face" })).toBeNull();
    await user.click(button("red heart"));
    await user.click(button("red heart"));
    expect(vi.mocked(api.insertText).mock.calls).toEqual([["❤️"], ["❤️"]]);
    expect(api.hidePanel).not.toHaveBeenCalled();
    expect(button("red heart")).toBeTruthy();
  });

  it("moves from the search field into the results with the keyboard", async () => {
    const user = await openEmoji();
    await user.keyboard("red heart");
    await screen.findByRole("heading", { name: "Results" });
    await user.keyboard("{ArrowDown}{Enter}");
    expect(api.insertText).toHaveBeenCalledOnce();
  });

  it("says when no emoji matches", async () => {
    const user = await openEmoji();
    await user.keyboard("zzzz");
    expect(await screen.findByText('No emoji match "zzzz"')).toBeTruthy();
  });

  it("remembers the skin tone and applies it", async () => {
    const user = await openEmoji();
    await user.click(screen.getByRole("radio", { name: "Dark" }));
    await user.click(button("thumbs up"));
    expect(api.insertText).toHaveBeenCalledExactlyOnceWith("👍🏿");
    expect((await api.settings()).skinTone).toBe(5);
  });

  it("closes on Escape", async () => {
    const user = await openEmoji();
    await user.keyboard("{Escape}");
    expect(api.hidePanel).toHaveBeenCalledOnce();
  });

  it("inserts kaomoji and symbols", async () => {
    const user = await openThree();
    await user.click(screen.getByRole("tab", { name: "Kaomoji" }));
    await user.click(await screen.findByRole("button", { name: ":-)" }));
    await user.click(screen.getByRole("tab", { name: "Symbols" }));
    await user.click(await screen.findByRole("button", { name: "€" }));
    expect(vi.mocked(api.insertText).mock.calls).toEqual([[":-)"], ["€"]]);
  });

  it("lists recently used symbols", async () => {
    vi.mocked(api.recentSymbols).mockResolvedValue(["1️⃣", "(^_^)/"]);
    const user = await openThree();
    await user.click(screen.getByRole("tab", { name: "Recently used" }));
    const sectionOf = async (name: string) =>
      (await screen.findByRole("button", { name })).closest("section")?.querySelector("h2");
    expect((await sectionOf("1️⃣"))?.textContent).toBe("Recently used");
    expect((await sectionOf("(^_^)/"))?.textContent).toBe("Recent kaomoji");
  });
});
