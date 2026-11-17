import { describe, expect, it } from "vitest";

import { acceleratorKeys, toAccelerator } from "./accelerator";

function press(key: string, code: string, ...modifiers: ("meta" | "ctrl" | "alt" | "shift")[]) {
  return {
    key,
    code,
    metaKey: modifiers.includes("meta"),
    ctrlKey: modifiers.includes("ctrl"),
    altKey: modifiers.includes("alt"),
    shiftKey: modifiers.includes("shift"),
  };
}

describe("toAccelerator", () => {
  it.each([
    ["a letter", press("v", "KeyV", "meta"), "<Super>v"],
    ["a shifted letter", press("V", "KeyV", "meta", "shift"), "<Super><Shift>v"],
    ["every modifier", press("V", "KeyV", "meta", "ctrl", "alt", "shift"), "<Super><Control><Alt><Shift>v"],
    ["a digit", press("1", "Digit1", "ctrl"), "<Control>1"],
    ["a shifted digit", press("!", "Digit1", "ctrl", "shift"), "<Control><Shift>1"],
    ["a remapped Latin letter", press("a", "KeyQ", "meta"), "<Super>a"],
    ["a Cyrillic letter", press("м", "KeyV", "meta"), "<Super>v"],
    ["an Arabic letter", press("ر", "KeyV", "ctrl", "alt"), "<Control><Alt>v"],
    ["punctuation", press(".", "Period", "meta"), "<Super>period"],
    ["space", press(" ", "Space", "ctrl"), "<Control>space"],
    ["an arrow", press("ArrowUp", "ArrowUp", "alt"), "<Alt>Up"],
    ["a lone function key", press("F9", "F9"), "F9"],
    ["a function key with a modifier", press("F12", "F12", "shift"), "<Shift>F12"],
  ])("converts %s", (_, keys, accelerator) => {
    expect(toAccelerator(keys)).toBe(accelerator);
  });

  it.each([
    ["Super alone", press("Meta", "MetaLeft", "meta")],
    ["Control alone", press("Control", "ControlLeft", "ctrl")],
    ["Shift alone", press("Shift", "ShiftLeft", "shift")],
    ["a plain letter", press("v", "KeyV")],
    ["a capital letter", press("V", "KeyV", "shift")],
    ["a dead key", press("Dead", "BracketLeft", "ctrl")],
  ])("rejects %s", (_, keys) => {
    expect(toAccelerator(keys)).toBeNull();
  });
});

describe("acceleratorKeys", () => {
  it.each([
    ["<Super>v", ["Super", "V"]],
    ["<Control><Alt><Shift>1", ["Ctrl", "Alt", "Shift", "1"]],
    ["<Primary>space", ["Ctrl", "Space"]],
    ["<Super>period", ["Super", "."]],
    ["<Alt>Page_Up", ["Alt", "Page Up"]],
    ["F9", ["F9"]],
  ])("labels %s", (accelerator, keys) => {
    expect(acceleratorKeys(accelerator)).toEqual(keys);
  });
});
