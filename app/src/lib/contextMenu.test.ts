import { describe, expect, it } from "vitest";
import { blockBrowserContextMenu } from "./contextMenu";

function rightClick(target: HTMLElement): boolean {
  const event = new MouseEvent("contextmenu", { bubbles: true, cancelable: true });
  document.body.appendChild(target);
  document.addEventListener("contextmenu", blockBrowserContextMenu);
  target.dispatchEvent(event);
  document.removeEventListener("contextmenu", blockBrowserContextMenu);
  target.remove();
  return event.defaultPrevented;
}

describe("blockBrowserContextMenu", () => {
  it("hides the browser menu on the page", () => {
    expect(rightClick(document.createElement("div"))).toBe(true);
  });

  it("keeps it in text fields", () => {
    expect(rightClick(document.createElement("input"))).toBe(false);
    expect(rightClick(document.createElement("textarea"))).toBe(false);
  });
});
