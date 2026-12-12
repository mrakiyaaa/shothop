import { fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { UpdateBanner } from "./UpdateBanner";
import type { UpdateInfo, UpdateStatus } from "@/lib/api";
import { showUpdateBanner } from "@/lib/updates";

const base = { currentVersion: "1.1.0", dismissed: false, skipped: false, autoCheck: true };
const info: UpdateInfo = { version: "1.2.0", notes: "- Faster copies\n- Fixes", critical: null };
const critical: UpdateInfo = {
  version: "1.2.0",
  notes: "[critical] Fixes a crash when the phone disconnects.",
  critical: "Fixes a crash when the phone disconnects.",
};

function status(s: Record<string, unknown>): UpdateStatus {
  return { ...base, ...s } as UpdateStatus;
}

const available = status({ state: "available", update: info });

function setup(value: UpdateStatus | null) {
  const actions = {
    onUpdate: vi.fn(),
    onRestart: vi.fn(),
    onLater: vi.fn(),
    onSkip: vi.fn(),
    onOpenPage: vi.fn(),
  };
  render(<UpdateBanner status={value} {...actions} />);
  return actions;
}

describe("UpdateBanner", () => {
  it("is hidden with no update, while checking, and after Later or Skip", () => {
    for (const value of [
      null,
      status({ state: "idle" }),
      status({ state: "checking" }),
      status({ state: "upToDate" }),
      status({ state: "error", message: "Couldn't reach GitHub." }),
      { ...available, dismissed: true },
      { ...available, dismissed: true, skipped: true },
    ]) {
      const { unmount } = render(
        <UpdateBanner
          status={value}
          onUpdate={vi.fn()}
          onRestart={vi.fn()}
          onLater={vi.fn()}
          onSkip={vi.fn()}
          onOpenPage={vi.fn()}
        />,
      );
      expect(screen.queryByTestId("update-banner")).not.toBeInTheDocument();
      unmount();
    }
  });

  it("offers an update and does nothing until a button is clicked", () => {
    const actions = setup(available);
    const banner = screen.getByTestId("update-banner");
    expect(banner).toHaveTextContent("ShotHop 1.2.0 is available");
    expect(banner).toHaveTextContent("You have 1.1.0");
    for (const fn of Object.values(actions)) expect(fn).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Later" }));
    expect(actions.onLater).toHaveBeenCalledOnce();
    fireEvent.click(screen.getByRole("button", { name: "Update now" }));
    expect(actions.onUpdate).toHaveBeenCalledOnce();
    expect(actions.onRestart).not.toHaveBeenCalled();
  });

  it("shows the release notes in What's new, with Skip this version", () => {
    const actions = setup(available);
    fireEvent.click(screen.getByRole("button", { name: "What's new" }));
    const dialog = screen.getByRole("dialog", { name: "What's new in ShotHop 1.2.0" });
    expect(within(dialog).getByTestId("release-notes")).toHaveTextContent("- Faster copies");
    fireEvent.click(within(dialog).getByRole("button", { name: "Release page" }));
    expect(actions.onOpenPage).toHaveBeenCalledWith("1.2.0");
    fireEvent.click(within(dialog).getByRole("button", { name: "Skip this version" }));
    expect(actions.onSkip).toHaveBeenCalledOnce();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("says so when a release has no notes", () => {
    setup(status({ state: "available", update: { ...info, notes: "" } }));
    fireEvent.click(screen.getByRole("button", { name: "What's new" }));
    expect(screen.getByRole("dialog")).toHaveTextContent("This release has no notes.");
    fireEvent.click(screen.getByRole("button", { name: "Close" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("shows download progress", () => {
    setup(status({ state: "downloading", update: info, percent: 40 }));
    const banner = screen.getByTestId("update-banner");
    expect(banner).toHaveTextContent("Downloading ShotHop 1.2.0...");
    expect(screen.getByRole("progressbar", { name: "Downloading ShotHop 1.2.0" })).toHaveAttribute(
      "value",
      "40",
    );
    expect(banner).toHaveTextContent("40%");
    expect(screen.queryByRole("button")).not.toBeInTheDocument();
  });

  it("shows a progress bar without a number when the size is unknown", () => {
    setup(status({ state: "downloading", update: info, percent: null }));
    expect(screen.getByRole("progressbar")).not.toHaveAttribute("value");
    expect(screen.getByTestId("update-banner")).not.toHaveTextContent("%");
  });

  it("waits for Restart now once downloaded", () => {
    const actions = setup(status({ state: "ready", update: info }));
    expect(screen.getByTestId("update-banner")).toHaveTextContent("Restart to finish updating");
    expect(screen.queryByRole("button", { name: "Later" })).not.toBeInTheDocument();
    expect(actions.onRestart).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Restart now" }));
    expect(actions.onRestart).toHaveBeenCalledOnce();
  });

  it("shows installing", () => {
    setup(status({ state: "installing", update: info }));
    expect(screen.getByTestId("update-banner")).toHaveTextContent(
      "Installing ShotHop 1.2.0. ShotHop will reopen in a moment.",
    );
    expect(screen.queryByRole("button")).not.toBeInTheDocument();
  });

  it("explains a failure with Try again and the release page", () => {
    const actions = setup(
      status({ state: "failed", update: info, message: "The download stopped." }),
    );
    expect(screen.getByTestId("update-banner")).toHaveTextContent(
      "ShotHop 1.2.0 couldn't be installed",
    );
    expect(screen.getByTestId("update-failed")).toHaveTextContent("The download stopped.");
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(actions.onUpdate).toHaveBeenCalledOnce();
    fireEvent.click(screen.getByRole("button", { name: "Download it from the release page" }));
    expect(actions.onOpenPage).toHaveBeenCalledWith("1.2.0");
  });

  it("can't put off a critical update and says why", () => {
    setup(status({ state: "available", update: critical }));
    expect(screen.getByTestId("update-critical")).toHaveTextContent(
      "Important update: Fixes a crash when the phone disconnects.",
    );
    expect(screen.queryByRole("button", { name: "Later" })).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "What's new" }));
    expect(screen.queryByRole("button", { name: "Skip this version" })).not.toBeInTheDocument();
  });

  it("knows when to show", () => {
    expect(showUpdateBanner(null)).toBe(false);
    expect(showUpdateBanner(available)).toBe(true);
    expect(showUpdateBanner({ ...available, dismissed: true })).toBe(false);
    for (const state of ["idle", "checking", "upToDate"]) {
      expect(showUpdateBanner(status({ state }))).toBe(false);
    }
    expect(showUpdateBanner(status({ state: "error", message: "x" }))).toBe(false);
    for (const state of ["downloading", "ready", "installing"]) {
      expect(showUpdateBanner(status({ state, update: info, percent: null }))).toBe(true);
    }
    expect(showUpdateBanner(status({ state: "failed", update: info, message: "x" }))).toBe(true);
  });
});
