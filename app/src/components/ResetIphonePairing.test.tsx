import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { ResetIphonePairing } from "./ResetIphonePairing";

describe("ResetIphonePairing", () => {
  it("asks before resetting", () => {
    const onReset = vi.fn();
    render(<ResetIphonePairing busy={false} onReset={onReset} />);
    fireEvent.click(screen.getByRole("button", { name: "Reset iPhone pairing..." }));
    expect(screen.getByTestId("reset-iphone-confirm")).toHaveTextContent(
      "scan the new pairing code",
    );
    expect(onReset).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Reset pairing" }));
    expect(onReset).toHaveBeenCalledOnce();
    expect(screen.queryByTestId("reset-iphone-confirm")).not.toBeInTheDocument();
  });

  it("can be cancelled", () => {
    const onReset = vi.fn();
    render(<ResetIphonePairing busy={false} onReset={onReset} />);
    fireEvent.click(screen.getByRole("button", { name: "Reset iPhone pairing..." }));
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(onReset).not.toHaveBeenCalled();
    expect(screen.getByRole("button", { name: "Reset iPhone pairing..." })).toBeInTheDocument();
  });

  it("is disabled while a reset runs", () => {
    render(<ResetIphonePairing busy onReset={() => {}} />);
    expect(screen.getByRole("button", { name: "Reset iPhone pairing..." })).toBeDisabled();
  });
});
