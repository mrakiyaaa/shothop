import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { ScreenshotPanel } from "./ScreenshotPanel";
import { formatTime } from "@/lib/format";
import { copied, pipelineStatus } from "@/test/fixtures";

describe("ScreenshotPanel", () => {
  it("disables Pause until the status arrives", () => {
    render(<ScreenshotPanel status={null} onPauseChange={() => {}} />);
    expect(screen.getByRole("button", { name: "Pause" })).toBeDisabled();
    expect(screen.getByTestId("last-copied")).toHaveTextContent("Nothing yet");
  });

  it("says nothing has been copied yet", () => {
    render(<ScreenshotPanel status={pipelineStatus()} onPauseChange={() => {}} />);
    expect(screen.getByTestId("last-copied")).toHaveTextContent("Nothing yet");
    expect(screen.getByTestId("last-copied-detail")).toHaveTextContent(
      "New screenshots on your phone are copied here automatically.",
    );
    expect(screen.getByRole("button", { name: "Pause" })).toBeEnabled();
    expect(screen.queryByTestId("paused-note")).not.toBeInTheDocument();
  });

  it("shows the last copied file, when and from which phone", () => {
    const last = copied();
    render(
      <ScreenshotPanel status={pipelineStatus({ lastCopied: last })} onPauseChange={() => {}} />,
    );
    expect(screen.getByTestId("last-copied")).toHaveTextContent("Screenshot_20261212-101010.png");
    expect(screen.getByTestId("last-copied")).toHaveAttribute("title", last.file);
    expect(screen.getByTestId("last-copied-detail")).toHaveTextContent(
      `${formatTime(last.time)} from SM S918B. Press Ctrl+V to paste.`,
    );
  });

  it("asks to pause when running", () => {
    const onPauseChange = vi.fn();
    render(<ScreenshotPanel status={pipelineStatus()} onPauseChange={onPauseChange} />);
    fireEvent.click(screen.getByRole("button", { name: "Pause" }));
    expect(onPauseChange).toHaveBeenCalledWith(true);
  });

  it("shows the paused state and asks to resume", () => {
    const onPauseChange = vi.fn();
    render(
      <ScreenshotPanel status={pipelineStatus({ paused: true })} onPauseChange={onPauseChange} />,
    );
    expect(screen.getByTestId("screenshot-panel")).toHaveAttribute("data-paused", "true");
    expect(screen.getByTestId("paused-note")).toHaveTextContent(
      "Paused. Screenshots you take now won't be copied.",
    );
    fireEvent.click(screen.getByRole("button", { name: "Resume" }));
    expect(onPauseChange).toHaveBeenCalledWith(false);
  });

  it("shows the current problem", () => {
    render(
      <ScreenshotPanel
        status={pipelineStatus({ lastError: "Couldn't copy x.png from the phone: device offline" })}
        onPauseChange={() => {}}
      />,
    );
    expect(screen.getByRole("alert")).toHaveTextContent(
      "Couldn't copy x.png from the phone: device offline",
    );
  });

  it("formats times as local clock times", () => {
    const ms = new Date(2026, 11, 12, 14, 5, 9).getTime();
    expect(formatTime(ms)).toMatch(/14:05:09|2:05:09/);
  });
});
