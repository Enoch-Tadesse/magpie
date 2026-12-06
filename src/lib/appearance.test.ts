import { expect, it } from "vitest";

import { applyAppearance } from "./appearance";

const { classList, style } = document.documentElement;

it("follows the theme and accent colour, with readable text on the accent", () => {
  applyAppearance({ dark: true, accent: "rgb(200, 136, 0)" });
  expect(classList.contains("dark")).toBe(true);
  expect(style.getPropertyValue("--accent-color")).toBe("rgb(200, 136, 0)");
  expect(style.getPropertyValue("--primary-foreground")).toBe("#000");

  applyAppearance({ dark: false, accent: "rgb(145, 65, 172)" });
  expect(classList.contains("dark")).toBe(false);
  expect(style.getPropertyValue("--primary-foreground")).toBe("#fff");
});

it("returns to the default accent when the desktop has none", () => {
  applyAppearance({ dark: false, accent: "rgb(200, 136, 0)" });
  applyAppearance({ dark: false, accent: null });
  expect(style.getPropertyValue("--accent-color")).toBe("");
  expect(style.getPropertyValue("--primary-foreground")).toBe("");
});
