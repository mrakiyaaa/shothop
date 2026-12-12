import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { ScreenshotGrid } from "./ScreenshotGrid";
import { copied } from "@/test/fixtures";

function setup(
  items = [copied({ id: 1, file: "a.png" }), copied({ id: 2, file: "b.png", thumbnail: null })],
) {
  const onCopy = vi.fn();
  const onShowInFolder = vi.fn();
  render(
    <ScreenshotGrid
      items={items}
      notice={null}
      error={null}
      onCopy={onCopy}
      onShowInFolder={onShowInFolder}
    />,
  );
  return { onCopy, onShowInFolder };
}

describe("ScreenshotGrid", () => {
  it("explains the empty grid", () => {
    setup([]);
    expect(screen.getByTestId("grid-empty")).toHaveTextContent("will show up here");
    expect(screen.queryByTestId("grid-item")).not.toBeInTheDocument();
  });

  it("shows a button per screenshot, with its preview", () => {
    setup();
    const items = screen.getAllByTestId("grid-item");
    expect(items).toHaveLength(2);
    expect(items[0]).toHaveAccessibleName(/^Copy a\.png again/);
    expect(items[0].querySelector("img")).toHaveAttribute("src", "data:image/jpeg;base64,AAAA");
    // No preview: a placeholder icon instead of a broken image.
    expect(items[1].querySelector("img")).toBeNull();
  });

  it("a click copies again", () => {
    const { onCopy } = setup();
    fireEvent.click(screen.getAllByTestId("grid-item")[1]);
    expect(onCopy).toHaveBeenCalledWith(expect.objectContaining({ id: 2 }));
  });

  it("right-click and Shift+F10 open the folder", () => {
    const { onShowInFolder, onCopy } = setup();
    const first = screen.getAllByTestId("grid-item")[0];
    const event = new MouseEvent("contextmenu", { bubbles: true, cancelable: true });
    first.dispatchEvent(event);
    expect(event.defaultPrevented).toBe(true);
    expect(onShowInFolder).toHaveBeenCalledWith(expect.objectContaining({ id: 1 }));

    fireEvent.keyDown(first, { key: "F10", shiftKey: true });
    expect(onShowInFolder).toHaveBeenCalledTimes(2);
    fireEvent.keyDown(first, { key: "F10" });
    expect(onShowInFolder).toHaveBeenCalledTimes(2);
    expect(onCopy).not.toHaveBeenCalled();
  });

  it("is keyboard reachable", () => {
    setup();
    const first = screen.getAllByTestId("grid-item")[0];
    first.focus();
    expect(first).toHaveFocus();
    expect(first.tagName).toBe("BUTTON");
  });

  it("announces notices and shows errors", () => {
    render(
      <ScreenshotGrid
        items={[copied()]}
        notice="Copied a.png again. Press Ctrl+V to paste."
        error="The file for a.png is gone."
        onCopy={() => {}}
        onShowInFolder={() => {}}
      />,
    );
    expect(screen.getByRole("status")).toHaveTextContent("Copied a.png again");
    expect(screen.getByRole("alert")).toHaveTextContent("The file for a.png is gone.");
  });
});
