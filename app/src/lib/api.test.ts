import { describe, expect, it } from "vitest";
import { errorMessage } from "./api";

describe("errorMessage", () => {
  it("passes Rust error strings through", () => {
    expect(errorMessage("adb did not finish within 15 s")).toBe("adb did not finish within 15 s");
  });

  it("uses an Error's message", () => {
    expect(errorMessage(new Error("boom"))).toBe("boom");
  });

  it("falls back for unknown values", () => {
    expect(errorMessage({ code: 1 })).toBe("Unknown error");
  });
});
