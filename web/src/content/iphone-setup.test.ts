import { readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { describe, expect, it } from "vitest";
import { iphoneSetupMarkdown, iphoneSetupSteps, sectionStarts } from "./iphone-setup";

const docPath = path.resolve(__dirname, "../../../docs/iphone-shortcut.md");
const START = "<!-- iphone-setup:start";
const END = "<!-- iphone-setup:end -->";

function generatedPart(doc: string): { before: string; body: string; after: string } {
  const start = doc.indexOf(START);
  const end = doc.indexOf(END);
  if (start < 0 || end < start) throw new Error("docs/iphone-shortcut.md lost its markers");
  const bodyStart = doc.indexOf("\n", start) + 1;
  return {
    before: doc.slice(0, bodyStart),
    body: doc.slice(bodyStart, end),
    after: doc.slice(end),
  };
}

describe("iPhone setup steps", () => {
  it("docs/iphone-shortcut.md matches the steps word for word", () => {
    const doc = readFileSync(docPath, "utf8").replace(/\r\n/g, "\n");
    const { before, body, after } = generatedPart(doc);
    const expected = "\n" + iphoneSetupMarkdown() + "\n";
    if (process.env.UPDATE_IPHONE_DOC && body !== expected) {
      writeFileSync(docPath, before + expected + after);
      return;
    }
    expect(body).toBe(expected);
  });

  it("has the seven steps of the guide", () => {
    expect(iphoneSetupSteps.map((s) => s.title)).toEqual([
      "Create the shortcut",
      "Add the actions",
      "Show it in the Share sheet",
      "Run it once and pair",
      "Turn on Back Tap",
      "Test it",
      "Troubleshooting",
    ]);
    for (const step of iphoneSetupSteps) expect(step.screenAlt.length).toBeGreaterThan(20);
  });

  it("numbers the actions of step 2 straight through", () => {
    const step = iphoneSetupSteps[1];
    expect(sectionStarts(step)).toEqual([1, 6, 21, 32, 38]);
    const md = iphoneSetupMarkdown([step]);
    expect(md).toContain("6. Add **Get File from Folder**");
    expect(md).toContain("45. In its **Otherwise** part");
    expect(md).toContain("    - Headers: add three:\n      - `Authorization`");
  });
});
