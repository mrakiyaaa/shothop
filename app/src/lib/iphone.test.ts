import { describe, expect, it } from "vitest";
import { iphoneSummary } from "./iphone";
import { iphoneStatus, listening } from "@/test/fixtures";

describe("iphoneSummary", () => {
  it("describes each state", () => {
    expect(iphoneSummary(null)).toBe("Checking...");
    expect(iphoneSummary(iphoneStatus())).toBe("Off");
    expect(iphoneSummary(listening())).toBe("Waiting for a screenshot (port 47800)");
    expect(iphoneSummary(listening({ port: 47801 }))).toBe("Waiting for a screenshot (port 47801)");
    expect(
      iphoneSummary(listening({ lastReceived: { time: Date.now(), phone: "iPhone 14 Pro" } })),
    ).toMatch(/^Last received .+ from iPhone 14 Pro$/);
    expect(iphoneSummary(iphoneStatus({ state: "error", message: "Ports in use." }))).toBe(
      "Ports in use.",
    );
  });
});
