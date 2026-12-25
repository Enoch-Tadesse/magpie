import { fireEvent, render, screen } from "@testing-library/react";
import { userEvent } from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import { api } from "@/lib/api";
import { givenEntries } from "@/lib/__mocks__/api";

import { SettingsPage } from "./SettingsPage";

async function openSettings() {
  render(<SettingsPage />);
  await screen.findByRole("switch", { name: "Clipboard history" });
  return userEvent.setup();
}

const recorder = (keys: string) => screen.getByRole("button", { name: `Shortcut: ${keys}` });

it("has the window shown once there is something to see", async () => {
  render(<SettingsPage />);
  expect(api.showSettings).not.toHaveBeenCalled();
  await screen.findByRole("switch", { name: "Clipboard history" });
  expect(api.showSettings).toHaveBeenCalledOnce();
});

describe("the shortcut", () => {
  it("is replaced by the next key combination", async () => {
    const user = await openSettings();
    await user.click(recorder("Super V"));
    await user.keyboard("{Control>}{Alt>}c{/Alt}{/Control}");
    expect(api.setShortcut).toHaveBeenCalledExactlyOnceWith("<Control><Alt>c");
    expect(recorder("Ctrl Alt C")).toBeTruthy();
  });

  it("can use the Super key, which WebKitGTK does not report as a modifier", async () => {
    const user = await openSettings();
    await user.click(recorder("Super V"));
    fireEvent.keyDown(recorder("press keys"), { key: "Super", code: "OSLeft" });
    fireEvent.keyDown(recorder("press keys"), { key: "k", code: "KeyK" });
    expect(api.setShortcut).toHaveBeenCalledExactlyOnceWith("<Super>k");
    expect(await screen.findByRole("button", { name: "Shortcut: Super K" })).toBeTruthy();
  });

  it("forgets the Super key once it is released", async () => {
    const user = await openSettings();
    await user.click(recorder("Super V"));
    fireEvent.keyDown(recorder("press keys"), { key: "Super", code: "OSLeft" });
    fireEvent.keyUp(recorder("press keys"), { key: "Super", code: "OSLeft" });
    await user.keyboard("{Control>}k{/Control}");
    expect(api.setShortcut).toHaveBeenCalledExactlyOnceWith("<Control>k");
  });

  it("keeps recording until a usable combination is pressed", async () => {
    const user = await openSettings();
    await user.click(recorder("Super V"));
    await user.keyboard("v{Enter}{Shift>}{/Shift}");
    expect(recorder("press keys")).toBeTruthy();
    expect(api.setShortcut).not.toHaveBeenCalled();
  });

  it("stays the same when recording is cancelled", async () => {
    const user = await openSettings();
    await user.click(recorder("Super V"));
    await user.keyboard("{Escape}");
    expect(recorder("Super V")).toBeTruthy();
    expect(api.setShortcut).not.toHaveBeenCalled();
  });

  it("reports a combination that cannot be used, until another one works", async () => {
    vi.mocked(api.setShortcut).mockRejectedValueOnce(new Error("taken"));
    const user = await openSettings();
    await user.click(recorder("Super V"));
    await user.keyboard("{Control>}c{/Control}");
    expect((await screen.findByRole("alert")).textContent).toContain("could not be set");
    await user.click(recorder("Super V"));
    await user.keyboard("{F9}");
    expect(recorder("F9")).toBeTruthy();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("is left to the desktop where it cannot be set", async () => {
    vi.mocked(api.shortcut).mockResolvedValue({ accelerator: null });
    await openSettings();
    expect(screen.getByText(/magpie toggle/)).toBeTruthy();
    expect(screen.queryByRole("button", { name: /Shortcut/ })).toBeNull();
  });
});

it("turns the history off and on", async () => {
  const user = await openSettings();
  const history = screen.getByRole("switch", { name: "Clipboard history" });
  await user.click(history);
  expect(history.getAttribute("aria-checked")).toBe("false");
  await user.click(screen.getByText("Clipboard history"));
  expect(history.getAttribute("aria-checked")).toBe("true");
});

it("changes the theme and keeps one selected", async () => {
  const user = await openSettings();
  const dark = () => screen.getByRole("radio", { name: "Dark" });
  await user.click(dark());
  await user.click(dark());
  expect(dark().getAttribute("aria-checked")).toBe("true");
  expect((await api.settings()).theme).toBe("dark");
});

it("clears the history and says so", async () => {
  givenEntries({ id: 1, pinned: false, kind: "text", preview: "secret" });
  const user = await openSettings();
  await user.click(screen.getByRole("button", { name: "Clear clipboard data" }));
  expect((await api.panelState()).entries).toEqual([]);
  expect(screen.getByRole("status").textContent).toContain("Cleared");
});
