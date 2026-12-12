import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { DevicePicker } from "./DevicePicker";
import { phone } from "@/test/fixtures";

const samsung = phone();
const pixel = phone({ serial: "192.168.1.20:5555", transport: "wifi", model: "Pixel 8" });
const huawei = phone({ serial: "HW1", state: "unauthorized", model: null });
const stale = phone({ serial: "OLD", state: "offline", model: "ELS NX9" });

describe("DevicePicker", () => {
  it("lists every phone with its connection and state", () => {
    render(
      <DevicePicker
        devices={[samsung, pixel, huawei, stale]}
        activeSerial={samsung.serial}
        onSelect={() => {}}
      />,
    );
    const select = screen.getByLabelText("Phone to use");
    expect(select).toHaveValue(samsung.serial);
    const labels = screen.getAllByRole("option").map((o) => o.textContent);
    expect(labels).toEqual([
      "SM S918B (USB)",
      "Pixel 8 (Wi-Fi)",
      "Your phone (USB), needs Allow",
      "ELS NX9 (USB), not responding",
    ]);
  });

  it("reports the chosen phone", () => {
    const onSelect = vi.fn();
    render(
      <DevicePicker devices={[samsung, pixel]} activeSerial={samsung.serial} onSelect={onSelect} />,
    );
    fireEvent.change(screen.getByLabelText("Phone to use"), { target: { value: pixel.serial } });
    expect(onSelect).toHaveBeenCalledWith(pixel.serial);
  });

  it("asks for a choice when no phone is active", () => {
    render(<DevicePicker devices={[samsung, pixel]} activeSerial={null} onSelect={() => {}} />);
    expect(screen.getByLabelText("Phone to use")).toHaveValue("");
    expect(screen.getByRole("option", { name: "Choose a phone" })).toBeDisabled();
  });
});
