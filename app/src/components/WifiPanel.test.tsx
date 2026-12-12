import { fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { WifiPanel } from "./WifiPanel";
import { savedPhone, wifiStatus } from "@/test/fixtures";

function panel(overrides: Partial<Parameters<typeof WifiPanel>[0]> = {}) {
  const props = {
    status: wifiStatus(),
    currentReady: false,
    busy: null,
    onModeChange: vi.fn(),
    onPair: vi.fn(),
    onConnect: vi.fn(),
    onForget: vi.fn(),
    ...overrides,
  };
  render(<WifiPanel {...props} />);
  return props;
}

describe("WifiPanel", () => {
  it("shows the mode and switches it", () => {
    const props = panel();
    const usb = screen.getByRole("button", { name: "USB" });
    const wifi = screen.getByRole("button", { name: "Wi-Fi" });
    expect(usb).toHaveAttribute("aria-pressed", "true");
    expect(wifi).toHaveAttribute("aria-pressed", "false");
    fireEvent.click(usb);
    expect(props.onModeChange).not.toHaveBeenCalled();
    fireEvent.click(wifi);
    expect(props.onModeChange).toHaveBeenCalledWith("wifi");
  });

  it("disables the mode switch while loading or switching", () => {
    panel({ status: null });
    expect(screen.getByRole("button", { name: "Wi-Fi" })).toBeDisabled();
  });

  it("opens the pairing dialog", () => {
    const props = panel();
    fireEvent.click(screen.getByRole("button", { name: "Pair over Wi-Fi" }));
    expect(props.onPair).toHaveBeenCalled();
  });

  it("lists saved phones with connect and forget", () => {
    const props = panel({
      status: wifiStatus({
        savedPhones: [
          savedPhone(),
          savedPhone({
            id: "HW1",
            model: "ELS NX9",
            lastAddress: "10.0.0.5:5555",
            method: "cable",
          }),
        ],
      }),
    });
    const items = screen.getAllByTestId("saved-phone");
    expect(items).toHaveLength(2);
    expect(items[1]).toHaveTextContent("10.0.0.5:5555, paired by cable once");
    fireEvent.click(within(items[1]).getByRole("button", { name: "Connect" }));
    expect(props.onConnect).toHaveBeenCalledWith("HW1");
    fireEvent.click(screen.getByRole("button", { name: "Forget SM S918B" }));
    expect(props.onForget).toHaveBeenCalledWith("R5CT1234ABC");
  });

  it("marks the connected phone and hides its Connect button", () => {
    panel({
      status: wifiStatus({
        mode: "wifi",
        savedPhones: [savedPhone()],
        currentPhone: "R5CT1234ABC",
      }),
      currentReady: true,
    });
    const item = screen.getByTestId("saved-phone");
    expect(item).toHaveTextContent("Connected");
    expect(within(item).queryByRole("button", { name: "Connect" })).not.toBeInTheDocument();
  });

  it("disables the buttons while a phone is connecting", () => {
    panel({ status: wifiStatus({ savedPhones: [savedPhone()] }), busy: "R5CT1234ABC" });
    expect(screen.getByRole("button", { name: /Connect/ })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Forget SM S918B" })).toBeDisabled();
  });

  it("shows no list without saved phones", () => {
    panel();
    expect(screen.queryByTestId("saved-phones")).not.toBeInTheDocument();
  });
});
