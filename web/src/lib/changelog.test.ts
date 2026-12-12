import { describe, expect, it } from "vitest";
import { inlineText, parseInline, parseReleaseNotes, safeHref } from "./changelog";

// The body of the real v0.1.0-beta.1 draft release (shortened).
const REAL_BODY =
  "## ShotHop 0.1.0-beta.1\r\n\r\nCopies every new Android screenshot to the Windows clipboard over USB or Wi-Fi.\r\n\r\n### Downloads\r\n- **ShotHop_0.1.0-beta.1_x64-setup.exe**: installer for the current user (no admin rights needed). Recommended; updates itself.\r\n- **latest.json** and **.sig**: used by ShotHop's built-in updater.\r\n\r\nThe installer isn't code-signed yet, so Windows SmartScreen may warn the first time: choose **More info > Run anyway**.\r\n\r\n### Everything so far\r\n- docs: Phase 7 PR body (7c4006b)\n- ci: release workflow drafting a GitHub Release from v* tags (e988ac5)";

describe("parseInline", () => {
  it("reads bold, code and links", () => {
    expect(parseInline("a **b** `c` [d](https://e.example/f)")).toEqual([
      { type: "text", text: "a " },
      { type: "strong", children: [{ type: "text", text: "b" }] },
      { type: "text", text: " " },
      { type: "code", text: "c" },
      { type: "text", text: " " },
      { type: "link", href: "https://e.example/f", children: [{ type: "text", text: "d" }] },
    ]);
  });

  it("keeps unclosed markers and lone stars as text", () => {
    expect(parseInline("v* tags and **open")).toEqual([
      { type: "text", text: "v* tags and **open" },
    ]);
    expect(parseInline("`open")).toEqual([{ type: "text", text: "`open" }]);
    expect(parseInline("[x] done")).toEqual([{ type: "text", text: "[x] done" }]);
  });

  it("turns unsafe links into plain text", () => {
    expect(parseInline("[click](javascript:alert(1))")).toEqual([{ type: "text", text: "click)" }]);
    expect(parseInline("[x](data:text/html,hi)")).toEqual([{ type: "text", text: "x" }]);
  });

  it("nests bold inside links", () => {
    const [link] = parseInline("[**v1**](https://github.com/x)");
    expect(link).toEqual({
      type: "link",
      href: "https://github.com/x",
      children: [{ type: "strong", children: [{ type: "text", text: "v1" }] }],
    });
  });
});

describe("safeHref", () => {
  it("allows http(s) and site paths only", () => {
    expect(safeHref("https://github.com/a")).toBe("https://github.com/a");
    expect(safeHref("http://example.com/")).toBe("http://example.com/");
    expect(safeHref("/setup")).toBe("/setup");
    expect(safeHref("//evil.example")).toBeNull();
    expect(safeHref("/\\evil.example")).toBeNull();
    expect(safeHref("javascript:alert(1)")).toBeNull();
    expect(safeHref("mailto:a@b.c")).toBeNull();
    expect(safeHref("relative")).toBeNull();
  });
});

describe("parseReleaseNotes", () => {
  it("parses the real release body", () => {
    const blocks = parseReleaseNotes(REAL_BODY);
    expect(blocks.map((b) => b.type)).toEqual([
      "heading",
      "paragraph",
      "heading",
      "list",
      "paragraph",
      "heading",
      "list",
    ]);
    const [title, , downloads, list, , , changes] = blocks;
    expect(title).toMatchObject({ type: "heading", level: 2 });
    expect(title?.type === "heading" && inlineText(title.children)).toBe("ShotHop 0.1.0-beta.1");
    expect(downloads).toMatchObject({ type: "heading", level: 3 });
    expect(list?.type === "list" && list.items.length).toBe(2);
    expect(list?.type === "list" && list.items[0]?.[0]).toEqual({
      type: "strong",
      children: [{ type: "text", text: "ShotHop_0.1.0-beta.1_x64-setup.exe" }],
    });
    // Mixed \r\n and \n line endings, and "v* tags" kept as text.
    expect(changes?.type === "list" && changes.items.map(inlineText)).toEqual([
      "docs: Phase 7 PR body (7c4006b)",
      "ci: release workflow drafting a GitHub Release from v* tags (e988ac5)",
    ]);
  });

  it("joins wrapped paragraph lines and continues indented list items", () => {
    expect(parseReleaseNotes("one\ntwo\n\n- a\n  more\n- b")).toEqual([
      { type: "paragraph", children: [{ type: "text", text: "one two" }] },
      {
        type: "list",
        ordered: false,
        items: [[{ type: "text", text: "a more" }], [{ type: "text", text: "b" }]],
      },
    ]);
  });

  it("reads numbered lists and splits lists of different kinds", () => {
    const blocks = parseReleaseNotes("1. first\n2) second\n- bullet");
    expect(blocks).toMatchObject([
      { type: "list", ordered: true, items: [[{ text: "first" }], [{ text: "second" }]] },
      { type: "list", ordered: false, items: [[{ text: "bullet" }]] },
    ]);
  });

  it("ends a list at an unindented line", () => {
    expect(parseReleaseNotes("- a\nafter").map((b) => b.type)).toEqual(["list", "paragraph"]);
  });

  it("strips closing hashes from headings", () => {
    expect(parseReleaseNotes("### Fixes ###")).toEqual([
      { type: "heading", level: 3, children: [{ type: "text", text: "Fixes" }] },
    ]);
  });

  it("gives nothing for empty notes", () => {
    expect(parseReleaseNotes("")).toEqual([]);
    expect(parseReleaseNotes("\r\n  \n")).toEqual([]);
  });

  it("keeps HTML as text", () => {
    expect(parseReleaseNotes("<script>alert(1)</script>")).toEqual([
      { type: "paragraph", children: [{ type: "text", text: "<script>alert(1)</script>" }] },
    ]);
  });
});
