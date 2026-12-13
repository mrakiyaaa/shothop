import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { WifiReminder } from "./WifiReminder";

describe("WifiReminder", () => {
  it("asks to turn off Wireless debugging", () => {
    render(<WifiReminder onDismiss={vi.fn()} onNever={vi.fn()} />);
    expect(screen.getByRole("heading", { name: "Turn off Wireless debugging" })).toBeVisible();
    expect(screen.getByTestId("wifi-reminder")).toHaveTextContent("Developer options");
  });

  it("tells cable-once users to restart the phone", () => {
    render(<WifiReminder onDismiss={vi.fn()} onNever={vi.fn()} />);
    const reminder = screen.getByTestId("wifi-reminder");
    expect(reminder).toHaveTextContent("Use cable once");
    expect(reminder).toHaveTextContent("Restart the phone");
  });

  it("can be dismissed or turned off for good", () => {
    const onDismiss = vi.fn();
    const onNever = vi.fn();
    render(<WifiReminder onDismiss={onDismiss} onNever={onNever} />);
    fireEvent.click(screen.getByRole("button", { name: "Got it" }));
    fireEvent.click(screen.getByRole("button", { name: "Don't remind me again" }));
    expect(onDismiss).toHaveBeenCalledOnce();
    expect(onNever).toHaveBeenCalledOnce();
  });

  it("disables Don't remind me again while saving", () => {
    render(<WifiReminder onDismiss={vi.fn()} onNever={vi.fn()} busy />);
    expect(screen.getByRole("button", { name: "Don't remind me again" })).toBeDisabled();
  });
});
