import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { UpdateBanner } from "./UpdateBanner";
import type { UpdateStatus } from "@/lib/api";
import { showUpdateBanner } from "@/lib/updates";

const base = { currentVersion: "0.1.0", dismissed: false, autoCheck: true };
const available = { ...base, state: "available", update: { version: "0.2.0" } } as UpdateStatus;

function setup(status: UpdateStatus | null) {
  const onInstall = vi.fn();
  const onLater = vi.fn();
  const onNotes = vi.fn();
  render(
    <UpdateBanner status={status} onInstall={onInstall} onLater={onLater} onNotes={onNotes} />,
  );
  return { onInstall, onLater, onNotes };
}

describe("UpdateBanner", () => {
  it("asks before installing", () => {
    const { onInstall, onLater, onNotes } = setup(available);
    expect(screen.getByTestId("update-banner")).toHaveTextContent("ShotHop 0.2.0 is available");
    expect(screen.getByText(/You have 0.1.0/)).toBeInTheDocument();
    expect(onInstall).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "What's new" }));
    expect(onNotes).toHaveBeenCalledWith("0.2.0");
    fireEvent.click(screen.getByRole("button", { name: "Later" }));
    expect(onLater).toHaveBeenCalledOnce();
    fireEvent.click(screen.getByRole("button", { name: "Install and restart" }));
    expect(onInstall).toHaveBeenCalledOnce();
  });

  it("shows download progress and installing", () => {
    setup({ ...base, state: "downloading", update: { version: "0.2.0" }, percent: 40 });
    expect(screen.getByRole("progressbar", { name: "Downloading ShotHop 0.2.0" })).toHaveAttribute(
      "value",
      "40",
    );
    expect(screen.queryByRole("button")).not.toBeInTheDocument();
  });

  it("shows nothing when there's no update or it was put off", () => {
    setup({ ...available, dismissed: true });
    expect(screen.queryByTestId("update-banner")).not.toBeInTheDocument();
  });

  it("knows when to show", () => {
    expect(showUpdateBanner(null)).toBe(false);
    expect(showUpdateBanner(available)).toBe(true);
    expect(showUpdateBanner({ ...available, dismissed: true })).toBe(false);
    for (const state of ["idle", "checking", "upToDate"] as const) {
      expect(showUpdateBanner({ ...base, state })).toBe(false);
    }
    expect(showUpdateBanner({ ...base, state: "error", message: "x" })).toBe(false);
    expect(showUpdateBanner({ ...base, state: "installing", update: { version: "0.2.0" } })).toBe(
      true,
    );
  });
});
