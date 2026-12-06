import { cleanup } from "@testing-library/react";
import { afterEach, beforeEach, vi } from "vitest";

import { resetBackend } from "@/lib/__mocks__/api";

vi.mock("@/lib/api");

// jsdom has no layout, so these do not exist there.
Element.prototype.scrollIntoView = () => {};
globalThis.ResizeObserver = class {
  observe() {}
  unobserve() {}
  disconnect() {}
};

beforeEach(resetBackend);
afterEach(cleanup);
